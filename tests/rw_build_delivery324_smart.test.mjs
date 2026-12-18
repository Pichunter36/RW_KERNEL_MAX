import {ROOT_BATCH_ROLES,rootBatchIssues} from '../scripts/verify_batch_entrypoints.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync,mkdtempSync,rmSync,readdirSync,copyFileSync,existsSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {tmpdir} from 'node:os';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {profileArguments,profileChildEnvironment,stageLabel} from '../scripts/profile_prepare.mjs';
import {batchInvocation} from '../scripts/bpo_run_logged.mjs';
import {checks} from '../scripts/bpo_dev_mode_source_qa.mjs';
import {buildKey,acquire,settle} from '../scripts/build_incremental_target.mjs';
import {nativeKey,nativeSourceInputs} from '../scripts/bpo_native_base_cache.mjs';
const root=resolve(fileURLToPath(new URL('../',import.meta.url)));
const read=p=>readFileSync(join(root,p),'utf8');
const entry=read('PREPARE_FOR_RW_PILOT.bat').replaceAll('\r\n','\n');
const fixture=fn=>{const dir=mkdtempSync(join(tmpdir(),'rw324smart-'));try{return fn(dir);}finally{rmSync(dir,{recursive:true,force:true});}};
test('double-click PREPARE defaults to Smart DEV; explicit release and legacy isolate incremental mode',()=>{
 assert.match(entry,/^set "RW_BUILD_MODE=dev"$/m);assert.match(entry,/^set "RW_BD_INCREMENTAL=1"$/m);
 assert.match(entry,/if \/I "%RW_BUILD_MODE%"=="release" set "RW_BD_INCREMENTAL=0"/);
 assert.match(entry,/if "%RW_BD_LEGACY%"=="1" set "RW_BD_INCREMENTAL=0"/);
 assert.match(entry,/if \/I "%RW_BUILD_MODE%"=="release" if "%RW_BD_EXPLICIT_INCREMENTAL%"=="1" \(echo \[FAIL\] BD_INCREMENTAL_DEV_ONLY & exit \/b 2\)/);
 assert.match(entry,/BD_CONFLICTING_BUILD_ROUTES/);
 assert.deepEqual(checks(),[]);
 for(const [from,to,guard] of [['set "RW_BD_INCREMENTAL=1"','set "RW_BD_INCREMENTAL=0"','BD_SMART_DEV_DEFAULT'],['if /I "%RW_BUILD_MODE%"=="release" set "RW_BD_INCREMENTAL=0"','rem no release isolation','BD_RELEASE_ISOLATION'],['if "%RW_BD_LEGACY%"=="1" set "RW_BD_INCREMENTAL=0"','rem no legacy','BD_EXPLICIT_LEGACY_ONLY']])
  assert.ok(checks(p=>p==='PREPARE_FOR_RW_PILOT.bat'?entry.replace(from,to):read(p)).includes(guard),guard);
});
test('verify-only and exact existing runtime precede compiler resolution; force-build remains a real preparation',()=>{
 const verify=entry.indexOf('if "%VERIFY_ONLY%"=="1" (');const build=entry.indexOf('\n:build\n');const dxc=entry.indexOf('rw_build_toolchain.mjs" resolve');
 assert.ok(verify<build&&build<dxc);
 assert.match(entry.slice(verify,build),/if "%VERIFY_ONLY%"=="1" \(\n call :verify\n if errorlevel 1 goto :failed\n goto :ready\n\)/);
 assert.match(entry.slice(verify,build),/if \/I "%RW_BUILD_MODE%"=="release" goto :build\nif "%FORCE_BUILD%"=="1" goto :build\ncall :verify --reuse-probe\nif errorlevel 1 goto :build\necho \[BUILD\] EXACT_RUNTIME_REUSE - no compilation required\ngoto :ready/);
 assert.ok(entry.indexOf('RW_BUILD_TOOLCHAIN_SESSION')===-1); // no fabricated receipt marker in BAT
 assert.match(read('STANDALONE_RUN.BAT'),/call "%ROOT%\\PREPARE_FOR_RW_PILOT\.bat" %PREP_FLAGS%\r?\nif errorlevel 1 goto :failed/);
 assert.doesNotMatch(entry,/"%ROOT%\\bin\\RW_KERNEL_MAX\.exe" --/);
});
test('automatic profiler delegates exactly once, passes flags and propagates child exit; no second production prepare BAT',()=>{
 const wrap=entry.indexOf('if "%RW_BD_PROFILE_CHILD%"=="1" goto :prepare');
 assert.ok(wrap>0&&wrap<entry.indexOf('\n:prepare\n'));
 assert.match(entry.slice(wrap),/node "%ROOT%\\scripts\\profile_prepare\.mjs" %\*\nset "EXIT_CODE=%ERRORLEVEL%"\ngoto :finish\n:prepare/);
 assert.deepEqual(profileArguments([]),['--no-pause']);assert.deepEqual(profileArguments(['--BUILD','--legacy-build','--NO-PAUSE']),['--build','--legacy-build','--no-pause']);
 assert.throws(()=>profileArguments(['--unknown']),/PROFILE_PREPARE_UNKNOWN_ARGUMENT/);
 const env={Path:'fixture',RW_BD_PROFILE_CHILD:'0',RW_PILOT_PACKAGES_OFFLINE:'1'};
 assert.deepEqual(profileChildEnvironment(env),{...env,RW_BD_PROFILE_CHILD:'1'});assert.equal(env.RW_BD_PROFILE_CHILD,'0');
 assert.match(read('scripts/profile_prepare.mjs'),/env:profileChildEnvironment\(\)/);
 assert.match(entry,/endlocal & exit \/b %EXIT_CODE%/);
 assert.equal(stageLabel('[BUILD] EXACT_RUNTIME_REUSE - no compilation required'),'[BUILD] EXACT_RUNTIME_REUSE - no compilation required');
 assert.deepEqual(rootBatchIssues(readdirSync(root)),[]);assert.equal(ROOT_BATCH_ROLES['RUN_CHECKPOINT_QA.bat'],'qualification');
});
test('cache namespace survives deletion/recreation of source at the same path; UI-only update refreshes host; changed core or checkout separates key',()=>fixture(dir=>{
 const checkout=join(dir,'RW_KERNEL_MAX'),store=join(dir,'external-cargo');mkdirSync(checkout);
 let snapshot={checkout,profile:'dev-fast',files:{'Cargo.lock':'l','Cargo.toml':'m','engine/core.rs':'a','ui/app.js':'b'},toolchain:{dxc:'pin'},sourceIdentity:'source-a'};
 const baseKey=buildKey(snapshot),nk=s=>nativeKey({sources:nativeSourceInputs(s.files),checkout:s.checkout,toolchain:s.toolchain});const baseNative=nk(snapshot);
 const seen=[];const opts={snapshotProvider:()=>snapshot,cleaner:(target,profile,reuse,exact)=>{seen.push([reuse,exact]);mkdirSync(join(target,profile),{recursive:true});writeFileSync(join(target,profile,'RW_KERNEL_MAX.exe'),'fixture exe '+snapshot.sourceIdentity);}};const finish={snapshotProvider:()=>snapshot,checkout};
 let target=acquire(store,'dev-fast',opts);settle(target,'dev-fast',true,finish);assert.deepEqual(seen,[[false,false]]);
 rmSync(checkout,{recursive:true});mkdirSync(checkout);assert.equal(existsSync(target),true);
 assert.equal(acquire(store,'dev-fast',opts),target);assert.deepEqual(seen.at(-1),[true,true]);settle(target,'dev-fast',true,finish);
 snapshot={...snapshot,sourceIdentity:'source-b',files:{...snapshot.files,'ui/app.js':'c'}};
 assert.equal(buildKey(snapshot),baseKey);assert.equal(nk(snapshot),baseNative);assert.equal(acquire(store,'dev-fast',opts),target);assert.deepEqual(seen.at(-1),[true,false]);settle(target,'dev-fast',true,finish);
 assert.notEqual(buildKey({...snapshot,checkout:join(dir,'different')}),baseKey);
 snapshot={...snapshot,files:{...snapshot.files,'engine/core.rs':'changed'}};assert.notEqual(buildKey(snapshot),baseKey);assert.notEqual(nk(snapshot),baseNative);
}));
// Actual cmd.exe + actual profiler handoff, but fake verification and build body.
// This integration test never compiles or installs anything; Windows only.
test('Windows batch/profile fixture: default build then verify reuse, failure propagates, no recursion',{skip:process.platform!=='win32'},()=>fixture(dir=>{
 const src=join(dir,'RW MAX fixture');mkdirSync(join(src,'scripts'),{recursive:true});
 for(const p of ['profile_prepare.mjs','bpo_run_logged.mjs'])copyFileSync(join(root,'scripts',p),join(src,'scripts',p));
 // Keep actual argument parsing, profile wrapper, branch decisions, exit/pause.
 const bat=entry.replace(/\n:build\n[\s\S]*?\n:ready\n/,`\n:build\necho [FIXTURE] BUILD mode=%RW_BUILD_MODE% incremental=%RW_BD_INCREMENTAL%\nif exist fail.txt goto :failed\necho ready>ready.txt\ngoto :ready\n:ready\n`).replace(/^if "%VERIFY_ONLY%"=="0" if "%RASTER_ONLY%"=="0" powershell\.exe.*\n/m,'').replace(/\n:verify\n[\s\S]*?\n:failed\n/,'\n:verify\nif not exist ready.txt exit /b 1\nexit /b 0\n:failed\n');
 writeFileSync(join(src,'PREPARE_FOR_RW_PILOT.bat'),bat.replaceAll('\n','\r\n'));
 const env=Object.fromEntries(Object.entries(process.env).filter(([k])=>k.toUpperCase()!=='RW_BD_PROFILE_CHILD'));
 const call=(...args)=>{const invocation=batchInvocation(join(src,'PREPARE_FOR_RW_PILOT.bat'),['--no-pause',...args]);return spawnSync(invocation.cmd,invocation.args,{cwd:src,env,windowsVerbatimArguments:invocation.windowsVerbatimArguments,encoding:'utf8',timeout:30000,windowsHide:true});};
 let r=call();assert.equal(r.status,0,r.stderr);assert.match(r.stdout,/\[FIXTURE\] BUILD mode=dev incremental=1/);assert.equal((r.stdout.match(/\[PROFILE\] exit=/g)||[]).length,1);
 r=call();assert.equal(r.status,0,r.stderr);assert.match(r.stdout,/EXACT_RUNTIME_REUSE/);assert.doesNotMatch(r.stdout,/\[FIXTURE\] BUILD/);
 r=call('--build','--legacy-build');assert.equal(r.status,0,r.stderr);assert.match(r.stdout,/\[FIXTURE\] BUILD mode=dev incremental=0/);
 r=call('--release');assert.equal(r.status,0,r.stderr);assert.match(r.stdout,/\[FIXTURE\] BUILD mode=release incremental=0/);
 rmSync(join(src,'ready.txt'));r=call('--verify-only');assert.equal(r.status,1,r.stderr);assert.doesNotMatch(r.stdout,/\[FIXTURE\] BUILD/);
 writeFileSync(join(src,'fail.txt'),'fail');r=call();assert.equal(r.status,1,r.stderr);assert.match(r.stdout,/\[PROFILE\] exit=1/);assert.doesNotMatch(r.stdout,/RW_KERNEL_MAX_PILOT_READY/);
 const reports=readdirSync(join(src,'logs','build_profile')).filter(p=>p.endsWith('.json'));assert.equal(reports.length,6);
}));
