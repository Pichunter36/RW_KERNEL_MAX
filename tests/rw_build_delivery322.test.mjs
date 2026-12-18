import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,readFileSync,writeFileSync,rmSync,existsSync,readdirSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {PassThrough} from 'node:stream';
import {artifactSha,restoreArtifact,publishArtifact} from '../scripts/bpo_verified_artifacts.mjs';
import {resolveCompilerBundle,inputDigest,jobKey,runJobs,vendorJobs} from '../scripts/bpo_rt_dxc_cache.mjs';
import {acquire,settle,buildKey} from '../scripts/build_incremental_target.mjs';
import {baseOutputs,nativeKey,nativeSourceInputs,publishBase,restoreBase} from '../scripts/bpo_native_base_cache.mjs';
import {decodeBuildLine,observeByteLines,reportedTiming} from '../scripts/profile_prepare.mjs';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
function fixture(fn){const dir=mkdtempSync(join(tmpdir(),'bd322-'));try{return fn(dir);}finally{rmSync(dir,{recursive:true,force:true});}}
const dxbc=Buffer.alloc(40,7);dxbc.write('DXBC');
const pe=Buffer.alloc(80,3);pe.write('MZ');
const key=artifactSha('key');
function bundle(dir,exe='same'){mkdirSync(dir,{recursive:true});for(const [n,b] of [['dxc.exe',exe],['dxcompiler.dll','compiler'],['dxil.dll','validator']])writeFileSync(join(dir,n),b);return join(dir,'dxc.exe');}
test('RT compiler discovery uses complete exact copy or selected SDK; missing companion is explicit',()=>fixture(dir=>{
 const primary=bundle(join(dir,'primary')),copy=bundle(join(dir,'copy')),other=bundle(join(dir,'sdk'),'other');
 assert.equal(resolveCompilerBundle(primary,[copy]).reason,'PRIMARY_BUNDLE');rmSync(join(dirname(primary),'dxil.dll'));
 assert.equal(resolveCompilerBundle(primary,[copy,other]).exe,copy);
 assert.equal(resolveCompilerBundle(primary,[other],null,other).reason,'SELECTED_WINDOWS_SDK_BUNDLE');
 assert.equal(resolveCompilerBundle(primary,[other],dirname(other)).reason,'EXPLICIT_BUNDLE');
 assert.equal(resolveCompilerBundle(primary,[other]).reason,'INCOMPLETE_BUNDLE');
 assert.throws(()=>resolveCompilerBundle(primary,[],dirname(primary)),/INCOMPLETE/);
 const why=[];assert.equal(inputDigest({roots:[dir],compilerFiles:[primary,join(dirname(primary),'dxil.dll')],onDisabled:x=>why.push(x)}),null);assert.match(why[0],/COMPILER_INPUT_MISSING.*dxil.dll/);
}));
test('RT job identity excludes output directory but includes exact compiler/flags/source',()=>{
 const cmd={exe:'dxc.exe',args:['-T','cs_6_0','-Fo','A/out.dxil','source.hlsl']};
 const digest='fixture';assert.equal(jobKey(digest,cmd,'out.dxil'),jobKey(digest,{...cmd,args:['-T','cs_6_0','-Fo','B/out.dxil','source.hlsl']},'out.dxil'));
 for(const c of [{...cmd,exe:'other.exe'},{...cmd,args:['-T','cs_6_5','-Fo','A/out.dxil','source.hlsl']},{...cmd,args:['-T','cs_6_0','-Fo','A/out.dxil','other.hlsl']}])assert.notEqual(jobKey(digest,c,'out.dxil'),jobKey(digest,cmd,'out.dxil'));
 assert.throws(()=>jobKey(digest,{...cmd,args:[...cmd.args,'-Zi']},'out.dxil'),/UNSUPPORTED/);
});
test('derived artifact store checks receipt, key, content and output bytes; incomplete or corrupt entries miss',()=>fixture(dir=>{
 const source=join(dir,'src'),dest=join(dir,'dest'),root=join(dir,'cas');writeFileSync(source,dxbc);const valid=b=>b.subarray(0,4).toString()==='DXBC';const spec={root,key,ext:'dxil',maxBytes:100,valid};
 assert.equal(restoreArtifact({...spec,dest}).reason,'NOT_FOUND');assert.equal(publishArtifact({...spec,source}).stored,true);assert.equal(restoreArtifact({...spec,dest}).hit,true);assert.deepEqual(readFileSync(dest),dxbc);
 const blob=join(root,key+'.dxil'),receipt=blob+'.json';writeFileSync(blob,Buffer.alloc(40,8));assert.equal(restoreArtifact({...spec,dest}).hit,false);publishArtifact({...spec,source});const row=JSON.parse(readFileSync(receipt));row.key='0'.repeat(64);writeFileSync(receipt,JSON.stringify(row));assert.equal(restoreArtifact({...spec,dest}).reason,'RECEIPT_INVALID');rmSync(receipt);assert.equal(restoreArtifact({...spec,dest}).hit,false);
}));
test('RT cache admits all thirteen jobs, warm hit after restart, digest mutation cannot publish',()=>fixture(dir=>{
 const outDir=join(dir,'out'),cacheDir=join(dir,'cas'),src=join(dir,'src'),vendor=join(dir,'vendor');for(const p of [outDir,src,vendor])mkdirSync(p);const exe=bundle(join(dir,'compiler'));
 const jobs=vendorJobs(read('engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat'));writeFileSync(join(vendor,'NRD.hlsli'),'a');const digest=()=>inputDigest({roots:[src,vendor],compilerFiles:[exe,join(dirname(exe),'dxcompiler.dll'),join(dirname(exe),'dxil.dll')]});const env={DXC_EXE:exe,SRC:src,OUT:outDir,RW_NRD_SHADER_DIR:vendor};let calls=0;
 const launch=({args})=>{calls++;writeFileSync(args[args.indexOf('-Fo')+1].replaceAll('\\','/'),dxbc);return 0;};const run=extra=>{const d=digest();return runJobs({jobs,outDir,cacheDir,digest:d,env,launch,verifyInputs:()=>digest()===d,...extra});};
 assert.deepEqual(run(),{hits:0,compiled:13});assert.deepEqual(run(),{hits:13,compiled:0});assert.equal(calls,13);
 writeFileSync(join(vendor,'NRD.hlsli'),'b');assert.throws(()=>run({verifyInputs:()=>false}),/INPUTS_CHANGED/);assert.equal(readdirSync(cacheDir).filter(x=>x.endsWith('.json')).length,13);
}));
test('exact Host receipt skips clean only for matching source and EXE bytes; other cases refresh',()=>fixture(dir=>{
 let s={checkout:'fixture',profile:'dev-fast',files:{'Cargo.lock':'l','Cargo.toml':'m','ui/app.js':'a'},toolchain:{rust:'one'},sourceIdentity:'source-a'};const clean=[];const opts={snapshotProvider:()=>s,cleaner:(target,profile,reuse,exact)=>{clean.push([reuse,exact]);mkdirSync(join(target,profile),{recursive:true});if(!exact)writeFileSync(join(target,profile,'RW_KERNEL_MAX.exe'),pe);}};const finish={snapshotProvider:()=>s,checkout:s.checkout};
 const target=acquire(dir,s.profile,opts);settle(target,s.profile,true,finish);acquire(dir,s.profile,opts);assert.deepEqual(clean.at(-1),[true,true]);settle(target,s.profile,true,finish);
 writeFileSync(join(target,s.profile,'RW_KERNEL_MAX.exe'),'corrupt');acquire(dir,s.profile,opts);assert.deepEqual(clean.at(-1),[true,false]);settle(target,s.profile,true,finish);
 s={...s,sourceIdentity:'source-b'};acquire(dir,s.profile,opts);assert.deepEqual(clean.at(-1),[true,false]);settle(target,s.profile,false,finish);acquire(dir,s.profile,opts);assert.deepEqual(clean.at(-1),[false,false]);settle(target,s.profile,false,finish);
}));
test('native base cache validates complete bundle before staging, rejects corruption and path injection',()=>fixture(dir=>{
 const names=['a.dll','b.dxil','c.lib'];const outDir=join(dir,'out'),store=join(dir,'store');mkdirSync(outDir);for(const [n,b] of [[names[0],pe],[names[1],dxbc],[names[2],Buffer.from('!<arch>\nfixture')]])writeFileSync(join(outDir,n),b);const spec={store,key,names,outDir};assert.equal(publishBase(spec).stored,true);
 for(const n of names)rmSync(join(outDir,n));assert.deepEqual(restoreBase(spec),{hit:true,count:3});assert.deepEqual(readFileSync(join(outDir,'a.dll')),pe);
 writeFileSync(join(store,key,'b.dxil'),Buffer.alloc(40,9));writeFileSync(join(outDir,'a.dll'),'sentinel');assert.equal(restoreBase(spec).hit,false);assert.equal(readFileSync(join(outDir,'a.dll'),'utf8'),'sentinel');assert.throws(()=>restoreBase({...spec,names:['../bad.dll']}),/SPEC_INVALID/);
 const all=baseOutputs(read('engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat'));assert.equal(all.length,64);assert.equal(new Set(all).size,64);
}));
test('native input projection ignores UI/Markdown but changes key for source, scripts, SDK and toolchain',()=>{
 const f={'engine/a.cpp':'a','sdk/a.h':'b','scripts/build.mjs':'c','ui/a.js':'d','doc/current/HANDOFF.md':'e','tests/native/a.cpp':'f'};const k=files=>nativeKey({sources:nativeSourceInputs(files),tool:'t'});assert.equal(k(f),k({...f,'ui/a.js':'changed','doc/current/HANDOFF.md':'changed'}));for(const p of ['engine/a.cpp','sdk/a.h','scripts/build.mjs','tests/native/a.cpp'])assert.notEqual(k(f),k({...f,[p]:'changed'}));assert.notEqual(k(f),nativeKey({sources:nativeSourceInputs(f),tool:'new'}));
 const bat=read('scripts/prepare_windows_release.bat');assert.match(bat,/if \/I "%RW_BUILD_MODE%"=="dev" if "%RW_BD_INCREMENTAL%"=="1" goto :bd_native_cached/);assert.ok(bat.indexOf('bpo_native_base_cache.mjs')<bat.indexOf('bpo_common_handoff.mjs" mark'));
});
test('profiler preserves split UTF-8/CP866 line bytes and separately captures child-reported durations',async()=>{
 const s=new PassThrough(),rows=[];observeByteLines(s,b=>rows.push(decodeBuildLine(b)));const utf=Buffer.from('Привет\r\n');s.write(utf.subarray(0,3));s.write(utf.subarray(3));s.end(Buffer.from([0x8f,0xe0,0xa8,0xa2,0xa5,0xe2]));await new Promise(r=>s.once('end',r));assert.deepEqual(rows,['Привет','Привет']);assert.match(reportedTiming('[BPO] END cmd.exe exit=0 elapsed=175.0s log=x'),/175.0s/);assert.match(reportedTiming('    Finished `dev-fast` profile [unoptimized] target(s) in 46.16s'),/46.16s/);assert.equal(reportedTiming('[BPO] RUNNING elapsed=15s'),null);
});
test('warning cleanup preserves production authority, retired functions are test-only, atomic counter checks overflow',()=>{
 const names={'material_published_preview.rs':['pub(crate) enum PublishedPreviewProfile','const MAX_EXTENT','const ARTIFACT','pub(crate) const NATIVE_BUDGET','fn settings','pub(crate) fn admit','pub(crate) fn compile'],'material_workspace_texture.rs':['pub(crate) fn resolve(','pub(crate) fn verify_scene_asset('],'material_workspace_persistence.rs':['fn resolve(','pub(crate) fn verify('],'material_workspace_compiled.rs':['pub(crate) fn prepare_preview('],'procedural_texture_production.rs':['fn catalog_row(']};
 for(const [f,markers] of Object.entries(names)){const s=read('src-tauri/src/'+f);for(const marker of markers){const i=s.indexOf(marker);assert.ok(i>=0,marker);assert.match(s.slice(Math.max(0,i-120),i),/#\[cfg\(test\)\]/,marker);}}
 const host=read('src-tauri/src/rw08_material_preview.rs');assert.match(host,/current\.checked_add\(1\)\.ok_or\("RW08_MP_TOKEN_EXHAUSTED"\)/);assert.match(host,/compare_exchange_weak\(current,next,Relaxed,Relaxed\)/);assert.doesNotMatch(host,/NEXT_PREVIEW_TOKEN\.fetch_update\(/);
 assert.match(read('src-tauri/src/material_workspace_persistence.rs'),/pub\(crate\) fn verify_managed/);assert.match(read('src-tauri/src/material_published_preview.rs'),/pub\(crate\) fn service/);
});

test('JS QA registry has one active declaration per file, explicit complete DEV ranks and no retired reactivation',async()=>{
 const {JS_QA_REGISTRY,jsDevSuites,jsReleaseSuites,validateJsRegistry}=await import('../scripts/qa_js_registry.mjs');
 const {smokePaths}=await import('../scripts/run_smoke_js_tests.mjs');
 assert.equal(validateJsRegistry(),true);assert.equal(new Set(jsReleaseSuites).size,jsReleaseSuites.length);assert.ok(jsDevSuites.every(f=>jsReleaseSuites.includes(f)));assert.equal(smokePaths().length,JS_QA_REGISTRY.length);
 assert.equal(smokePaths(undefined,{dev:true}).length,jsDevSuites.length);assert.throws(()=>validateJsRegistry([JS_QA_REGISTRY[0],JS_QA_REGISTRY[0]]),/DUPLICATE/);assert.throws(()=>validateJsRegistry([{file:'fake.test.mjs',devOrder:1}]),/RANK/);
});
