import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,readFileSync,writeFileSync,rmSync,existsSync,readdirSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {vendorJobs,inputDigest,runJobs} from '../scripts/bpo_rt_dxc_cache.mjs';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat');
const win=read('scripts/prepare_windows_release.bat');
const jobs=vendorJobs(raster);
const dxbc=Buffer.alloc(40,7);dxbc.write('DXBC');
function fixture(fn){const root=mkdtempSync(join(tmpdir(),'RW RT cache '));try{
 const out=join(root,'out'),cache=join(root,'cache'),src=join(root,'src'),vendor=join(root,'vendor');for(const p of [out,cache,src,vendor])mkdirSync(p);
 const compiler=join(root,'dxc.exe'),lib=join(root,'dxcompiler.dll'),dxil=join(root,'dxil.dll');for(const p of [compiler,lib,dxil])writeFileSync(p,'compiler');
 const include=join(vendor,'NRD.hlsli');writeFileSync(include,'v1');writeFileSync(join(src,'shader.hlsl'),'a');
 const env={DXC_EXE:compiler,SRC:src,OUT:out,RW_NRD_SHADER_DIR:vendor};const digest=()=>inputDigest({roots:[src,vendor],compilerFiles:[compiler,lib,dxil]});
 let calls=0;const launch=({args})=>{calls++;writeFileSync(args[args.indexOf('-Fo')+1].replaceAll('\\','/'),dxbc);return 0;};
 const run=opts=>runJobs({jobs:jobs.slice(0,1),outDir:out,cacheDir:cache,digest:digest(),env,launch,...opts});
 fn({out,cache,src,include,lib,digest,run,calls:()=>calls});
 }finally{rmSync(root,{recursive:true,force:true});}}
test('S207 exact eleven vendor shader commands and separate release route',()=>{
 assert.equal(jobs.length,13);assert.match(raster,/if \/I "%RW_BUILD_MODE%"=="dev" if not "%RW_BPO_DISABLE_DXC_CACHE%"=="1" set "RW_RT_CACHE_DEV=1"/);
 assert.match(raster,/if "%RW_RT_CACHE_DEV%"=="1" \([\s\S]*?bpo_rt_dxc_cache\.mjs[\s\S]*?\) else \([\s\S]*?RT3C2BPathTrace/);
 assert.throws(()=>vendorJobs(raster.replace(jobs[0].command,'REM removed')),/MANIFEST/);
});
test('S207 cold cache, warm reuse and vendor/compiler invalidation',()=>fixture(f=>{
 assert.deepEqual(f.run(),{hits:0,compiled:1});assert.deepEqual(f.run(),{hits:1,compiled:0});assert.equal(f.calls(),1);
 writeFileSync(f.include,'v2');assert.deepEqual(f.run(),{hits:0,compiled:1});writeFileSync(f.lib,'compiler2');assert.deepEqual(f.run(),{hits:0,compiled:1});
 rmSync(f.lib);assert.equal(f.digest(),null);assert.deepEqual(f.run(),{hits:0,compiled:1});
}));
test('S207 corrupted cache and failed compilation never reuse stale output',()=>fixture(f=>{
 f.run();const name=readdirSync(f.cache).find(n=>n.endsWith('.dxil'));writeFileSync(join(f.cache,name),'bad');
 assert.deepEqual(f.run(),{hits:0,compiled:1});
 assert.throws(()=>f.run({digest:null,launch:()=>3}),/RT_DXC_FAILED/);assert.equal(existsSync(join(f.out,jobs[0].output)),false);
 assert.throws(()=>f.run({digest:null,launch:()=>0}),/RT_DXC_OUTPUT_INVALID/);
}));
test('S207 DEV skips historical native and Rust test binaries but strict release retains them',()=>{
 assert.match(raster,/if \/I "%RW_BUILD_MODE%"=="dev" goto :bpo_common_complete\r?\nrem S179/);
 assert.match(raster,/rw_mat202_native_v8_portable\.cpp/);assert.match(win,/if \/I "%RW_BUILD_MODE%"=="dev" goto :rust_host_qa_done/);
 assert.match(win,/mat205_/);assert.match(win,/cargo test .*reconstruction_public_api/);assert.match(win,/cargo test .*--test public_api/);
});
