import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,writeFileSync,readFileSync,readdirSync,rmSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {spawnSync} from 'node:child_process';
import {checkSyntax,checkSyntaxParallel} from '../scripts/verify_ui_syntax.mjs';
import {buildKey,coreInputs} from '../scripts/build_incremental_target.mjs';
import {nativeSourceInputs,nativeKey} from '../scripts/bpo_native_base_cache.mjs';
const fixture=fn=>{const dir=mkdtempSync(join(tmpdir(),'rw324-'));try{return fn(dir);}finally{rmSync(dir,{recursive:true,force:true});}};
test('ESM exact reuse, changed file and parser context, corrupt receipt, strict fresh check',()=>fixture(dir=>{
 const base=join(dir,'source'),store=join(dir,'cache');mkdirSync(join(base,'ui'),{recursive:true});mkdirSync(join(base,'scripts'));
 const ui=join(base,'ui','x.js'),script=join(base,'scripts','a.mjs');writeFileSync(ui,'export const a=1;');writeFileSync(script,'export const b=2;');writeFileSync(join(base,'package.json'),'{"type":"module"}');
 const opts={base,store,context:{compiler:'test'},check:file=>spawnSync(process.execPath,['--check',join(base,file)],{encoding:'utf8'}),report:()=>{}};
 assert.deepEqual(checkSyntax(opts),{total:2,failed:0,hits:0,checked:2});assert.deepEqual(checkSyntax(opts),{total:2,failed:0,hits:2,checked:0});
 writeFileSync(ui,'export const a=3;');assert.deepEqual(checkSyntax(opts),{total:2,failed:0,hits:1,checked:1});
 writeFileSync(ui,'export const =;');assert.equal(checkSyntax(opts).failed,1);assert.equal(checkSyntax(opts).failed,1);
 writeFileSync(ui,'export const a=3;');assert.equal(checkSyntax(opts).hits,2);
 writeFileSync(join(base,'package.json'),'{"type":"commonjs"}');assert.equal(checkSyntax(opts).failed,1);writeFileSync(join(base,'package.json'),'{"type":"module"}');
 writeFileSync(join(store,readdirSync(store)[0]),'{corrupt');assert.equal(checkSyntax(opts).hits,0);
 assert.equal(checkSyntax({...opts,context:{compiler:'other'}}).hits,0);assert.equal(checkSyntax({...opts,store:null}).checked,2);
}));
test('ESM refuses source mutation and checks newly discovered files',()=>fixture(dir=>{
 const base=join(dir,'source'),store=join(dir,'cache');mkdirSync(join(base,'ui'),{recursive:true});mkdirSync(join(base,'scripts'));const p=join(base,'ui','a.mjs');writeFileSync(p,'export const a=1;');
 const opts={base,store,context:{node:'test'},report:()=>{}};
 assert.throws(()=>checkSyntax({...opts,check:()=>{writeFileSync(p,'export const a=2;');return {status:0};}}),/ESM_INPUTS_CHANGED/);
 assert.equal(checkSyntax(opts).checked,1);writeFileSync(join(base,'scripts','new.mjs'),'export const x=1;');assert.deepEqual(checkSyntax(opts),{total:2,failed:0,hits:1,checked:1});
}));
test('actual HF2/RC324 manifest classification: UI-only variant retains core/native keys, changes to core, shader, SDK and lock invalidate relevant key',()=>{
 const files=JSON.parse(readFileSync(new URL('../SOURCE_IDENTITY.json',import.meta.url))).files;
 const context={checkout:'C:/checkout',profile:'dev-fast',toolchain:{compiler:'one'},files};const n=f=>nativeKey({sources:nativeSourceInputs(f),tool:'one'});
 const ui={...files,'ui/runtime_build_identity.generated.js':'different'};assert.deepEqual(coreInputs(ui),coreInputs(files));assert.equal(buildKey({...context,files:ui}),buildKey(context));assert.equal(n(ui),n(files));
 for(const path of ['engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_compose.hlsl','sdk/rw_render_contracts_0_8/rust/Cargo.toml','Cargo.lock','engine/rw_kernel/src/provider_registry.rs']){assert.ok(files[path],path);const next={...files,[path]:'different'};assert.notEqual(buildKey({...context,files:next}),buildKey(context));if(path!=='Cargo.lock')assert.notEqual(n(next),n(files));}
 assert.notEqual(buildKey({...context,toolchain:{compiler:'two'}}),buildKey(context));assert.notEqual(nativeKey({sources:nativeSourceInputs(files),tool:'two'}),n(files));
});
import {mandatoryRuntimeFiles,stageCandidate,verifyCandidate,CANDIDATE_META} from '../scripts/stage_runtime_candidate.mjs';
import {RT4_ASSETS} from '../scripts/stage_rt4_native_viewport.mjs';
import {artifactSha as sha} from '../scripts/bpo_verified_artifacts.mjs';
test('local runtime candidate stages exact allowlist, rejects incomplete, wrong profile, corrupt and extra bytes; no compiler or Pilot writes',()=>fixture(dir=>{
 const src=join(dir,'src'),dst=join(dir,'candidate');const put=(p,b)=>{mkdirSync(join(src,p,'..'),{recursive:true});writeFileSync(join(src,p),b);};const j=(p,x)=>put(p,JSON.stringify(x));
 const ibl=readFileSync(new URL('../engine/rw_kernel_gpu/backends/dxr/assets/studio_ibl.rwib',import.meta.url));
 for(const p of mandatoryRuntimeFiles){put(p,p.endsWith('.rwib')?ibl:p.endsWith('.dxil')?Buffer.concat([Buffer.from('DXBC'),Buffer.alloc(124)]):/\.(dll|exe)$/.test(p)?Buffer.concat([Buffer.from('MZ'),Buffer.alloc(126)]):'fixture');}
 const build='0.7.0-dev.17/R8-RC324';const exe=readFileSync(join(src,'bin/RW_KERNEL_MAX.exe'));
 j('SOURCE_IDENTITY.json',{contract:'RW_KERNEL_MAX_SOURCE_IDENTITY_0.1',build,files:{}});
 j('rw_tool.manifest.json',{documentType:'RW_TOOL',schemaVersion:'0.4',toolId:'rw_kernel_max',version:'0.7.0-dev.17',launch:{strategy:'MANAGED_PROCESS',entry:'bin/RW_KERNEL_MAX.exe'},session:{contractVersion:'0.1'}});
 j('bin/RW_KERNEL_MAX.presentation.json',{contract:'RW_KERNEL_MAX_PILOT_PRESENTATION_0.1',mode:'wry-native',build});
 const prov={contract:'RW_KERNEL_MAX_BINARY_PROVENANCE_0.1',sourceBuild:build,profile:'dev-fast',sourceIdentitySha256:sha(readFileSync(join(src,'SOURCE_IDENTITY.json'))),executableSha256:sha(exe),executableSize:exe.length};j('bin/RW_KERNEL_MAX.build.json',prov);
 const assets=RT4_ASSETS.map(([,dest])=>{const b=readFileSync(join(src,'bin',dest));return {dest,size:b.length,sha256:sha(b)};});j('bin/rw_rt4_native_viewport.json',{contract:'RW_KERNEL_GPU_RT4A_NATIVE_VIEWPORT_ASSETS_0.1',sourceBuild:build,buildProfile:'dev-fast',hardwareAcceptance:'NOT_RUN',agilitySdkVersion:620,hardwareProofLogSha256:null,assets,debugLayer:null});
 assert.throws(()=>stageCandidate(src,join(src,'bad')),/EXTERNAL/);
 j('bin/RW_KERNEL_MAX.build.json',{...prov,profile:'release'});assert.throws(()=>stageCandidate(src,dst),/IDENTITY_MISMATCH/);j('bin/RW_KERNEL_MAX.build.json',prov);
 const snapshot=stageCandidate(src,dst);assert.deepEqual(verifyCandidate(dst),snapshot);assert.equal(snapshot.hardwareAcceptance,'NOT_RUN');assert.equal(snapshot.oidn,'NOT_STAGED');assert.equal(snapshot.files.length,mandatoryRuntimeFiles.length);
 assert.throws(()=>stageCandidate(src,dst),/EXTERNAL_DIRECTORY/);writeFileSync(join(dst,'extra.dll'),'not allowed');assert.throws(()=>verifyCandidate(dst),/MISMATCH/);rmSync(join(dst,'extra.dll'));writeFileSync(join(dst,'bin/RW_KERNEL_MAX.exe'),'broken');assert.throws(()=>verifyCandidate(dst),/PROVENANCE/);
 rmSync(join(src,'bin/rw_kernel_gpu_dxr.dll'));assert.throws(()=>stageCandidate(src,join(dir,'missing')));assert.ok(readFileSync(join(dst,CANDIDATE_META),'utf8').includes('NOT_FOR_DISTRIBUTION'));
}));
import {inventory} from '../scripts/build_cache_inventory.mjs';
test('cache inventory counts bytes and leases without mutation and reports bounded traversal',()=>fixture(dir=>{
 mkdirSync(join(dir,'lease'));writeFileSync(join(dir,'complete.json'),'abc');writeFileSync(join(dir,'lease','pending.json'),'12345');const before=inventory(dir);assert.equal(before.files,2);assert.equal(before.bytes,8);assert.equal(before.completeReceipts,1);assert.equal(before.leases.length,1);assert.equal(inventory(dir,{limit:1}).truncated,true);assert.equal(readFileSync(join(dir,'complete.json'),'utf8'),'abc');
}));

// S114: the DEV pool must check every miss, preserve the serial receipt contract,
// never cache rejected syntax and reject source mutation even with parallel work.
test('parallel DEV syntax checks bounded, exact cache parity and fail-closed',async()=>{
 const dir=mkdtempSync(join(tmpdir(),'rw114-esm-'));
 try{
  const base=join(dir,'source'),store=join(dir,'cache');mkdirSync(join(base,'ui'),{recursive:true});mkdirSync(join(base,'scripts'));
  for(let i=0;i<6;i++)writeFileSync(join(base,'ui',`n${i}.mjs`),'export const n='+i+';');
  const opts={base,store,context:{node:'S114'},jobs:2,report:()=>{}};
  let inFlight=0,peak=0,calls=0;
  const check=async file=>{calls++;inFlight++;peak=Math.max(peak,inFlight);await new Promise(r=>setImmediate(r));inFlight--;return spawnSync(process.execPath,['--check',join(base,file)],{encoding:'utf8'});};
  assert.deepEqual(await checkSyntaxParallel({...opts,check}),{total:6,failed:0,hits:0,checked:6});assert.equal(calls,6);assert.equal(peak,2);
  assert.deepEqual(checkSyntax(opts),{total:6,failed:0,hits:6,checked:0});
  const p=join(base,'ui','n0.mjs');writeFileSync(p,'export const =;');
  assert.deepEqual(await checkSyntaxParallel(opts),{total:6,failed:1,hits:5,checked:1});
  assert.equal((await checkSyntaxParallel(opts)).failed,1);
  writeFileSync(p,'export const n=10;');
  await assert.rejects(checkSyntaxParallel({...opts,check:async()=>{writeFileSync(p,'export const n=11;');return {status:0};}}),/ESM_INPUTS_CHANGED/);
  assert.equal((await checkSyntaxParallel(opts)).checked,1);
  await assert.rejects(checkSyntaxParallel({...opts,jobs:0}),/WORKER_COUNT/);
  writeFileSync(p,'export const n=12;');await assert.rejects(checkSyntaxParallel({...opts,check:async()=>{throw Error('SPAWN_FAILURE');}}),/SPAWN_FAILURE/);
  assert.equal((await checkSyntaxParallel(opts)).checked,1);
 }finally{rmSync(dir,{recursive:true,force:true});}
});
test('S114 PREPARE optional OIDN acquisition is explicit, offline-safe and absent from verify-only',()=>{
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const prepare=read('PREPARE_FOR_RW_PILOT.bat'),standalone=read('STANDALONE_RUN.BAT'),profile=read('scripts/profile_prepare.mjs');
 const ready=prepare.slice(prepare.indexOf('\n:ready'),prepare.indexOf('\n:verify'));
 assert.match(ready,/if "%VERIFY_ONLY%"=="1" goto :oidn_done/);
 assert.match(ready,/if "%RASTER_ONLY%"=="1" goto :oidn_done/);
 assert.match(ready,/if \/I "%RW_BUILD_MODE%"=="release" goto :oidn_acquire/);
 assert.match(ready,/if "%WITH_OIDN%"=="1" goto :oidn_acquire/);
 assert.match(ready,/stage_oidn_final\.ps1" -ProjectRoot "%ROOT%" -Offline/);
 assert.match(ready,/FINAL OIDN unavailable - RAW remains usable/);
 assert.match(prepare,/set "RW_PILOT_PACKAGES_OFFLINE=1"/);
 assert.match(read('scripts/rw_pilot_vendor_cache.ps1'),/\$Offline -or \$env:RW_PILOT_PACKAGES_OFFLINE -eq '1'/);
 assert.match(profile,/'--with-oidn'/);assert.match(standalone,/set "PREP_FLAGS=%PREP_FLAGS% --with-oidn"/);
 // Vendor CMake still resolves its own DXC on PATH; application DXC receipt is separate.
 assert.match(read('scripts/prepare_rt_beauty_release.bat'),/where dxc\.exe/);
 const vendor=read('scripts/rw_pilot_vendor_cache.ps1');
 assert.match(vendor,/SHARED_CACHE_HIT; vendor=\$Vendor; sha256=\$actualHash/);
 assert.match(vendor,/SHARED_CACHE_MIGRATED; vendor=\$Vendor; sha256=\$copiedHash/);
 assert.match(vendor,/SHARED_CACHE_FILLED; vendor=\$Vendor; sha256=\$downloadHash/);
 assert.match(vendor,/\$ProgressPreference = 'SilentlyContinue'[\s\S]*?Invoke-WebRequest[\s\S]*?finally \{ \$ProgressPreference = \$savedProgress \}/);
 assert.match(read('scripts/ensure_nrd_sdk.ps1'),/if \(Test-VendorVersion \$component \(Get-ExpandedVersion \$canonical \$component\)\) \{ \$already = \$canonical \}\s*else \{ \$already = Find-ExistingSdk/);
});
