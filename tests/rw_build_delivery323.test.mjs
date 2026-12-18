import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,writeFileSync,readFileSync,rmSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {DXC_PIN,compilerBundle,bundleIdentity,createToolchainReceipt,validateToolchainReceipt,selectedDxc} from '../scripts/rw_build_toolchain.mjs';
import {inputDigest,jobKey} from '../scripts/rw_build_shader_identity.mjs';
import {makeShaderCache,commonDxilJobs,runPool} from '../scripts/bpo_dxc_pool.mjs';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const raster='engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat';
const fixture=fn=>{const dir=mkdtempSync(join(tmpdir(),'rw323-'));try{return fn(dir);}finally{rmSync(dir,{recursive:true,force:true});}};
const bytes=Buffer.concat([Buffer.from('DXBC'),Buffer.alloc(32,7)]);
function bundle(dir){mkdirSync(dir,{recursive:true});const exe=join(dir,'dxc.exe');for(const p of compilerBundle(exe))writeFileSync(p,'fixture '+p);return exe;}
test('pinned official DXC archive identity, version and URL are exact',()=>{
 assert.equal(DXC_PIN.version,'v1.8.2505.1');assert.equal(DXC_PIN.sha256,'9ad895a6b039e3a8f8c22a1009f866800b840a74b50db9218d13319e215ea8a4');assert.equal(DXC_PIN.url,'https://github.com/microsoft/DirectXShaderCompiler/releases/download/v1.8.2505.1/dxc_2025_07_14.zip');
});
test('session receipt rejects tampered companion, missing validator, other compiler path and absent receipt',()=>fixture(dir=>{
 const exe=bundle(join(dir,'a')),other=bundle(join(dir,'b'));const receipt=createToolchainReceipt(exe,'PINNED_OFFICIAL_ARCHIVE'),path=join(dir,'receipt.json');writeFileSync(path,JSON.stringify(receipt));const env={RW_BUILD_DXC_EXE:exe,RW_BUILD_TOOLCHAIN_RECEIPT:path};assert.equal(selectedDxc(env).exe,exe);assert.equal(selectedDxc({}),null);assert.throws(()=>selectedDxc({RW_BUILD_DXC_EXE:exe}),/RECEIPT_REQUIRED/);assert.throws(()=>validateToolchainReceipt(receipt,other),/MISMATCH/);writeFileSync(join(dirname(exe),'dxcompiler.dll'),'changed');assert.throws(()=>selectedDxc(env),/MISMATCH/);rmSync(join(dirname(exe),'dxil.dll'));assert.throws(()=>bundleIdentity(exe),/COMPILER_INPUT_MISSING/);
}));
test('Raster and RT use exact shared key semantics with domain isolation and all DLL inputs',()=>fixture(dir=>{
 const exe=bundle(join(dir,'tool')),src=join(dir,'src');mkdirSync(src);writeFileSync(join(src,'shader.hlsl'),'source');const spec={roots:[src],compilerFiles:compilerBundle(exe),toolContext:{sdk:'fixture'}};const a=inputDigest({...spec,domain:'raster'}),b=inputDigest({...spec,domain:'rt'});assert.notEqual(a,b);writeFileSync(join(dirname(exe),'dxil.dll'),'modified validator');assert.notEqual(a,inputDigest({...spec,domain:'raster'}));assert.notEqual(b,inputDigest({...spec,domain:'rt'}));const cmd={exe,args:['-Fo','a/output.dxil','source.hlsl']};assert.equal(jobKey(a,cmd,'output.dxil'),jobKey(a,{...cmd,args:['-Fo','b/output.dxil','source.hlsl']},'output.dxil'));assert.notEqual(jobKey(a,cmd,'output.dxil'),jobKey(a,{...cmd,args:['-D','X=1',...cmd.args]},'output.dxil'));
}));
test('Raster cache validates payload and receipt, refuses incomplete compiler and detects source mutation',()=>fixture(dir=>{
 const exe=bundle(join(dir,'tool')),src=join(dir,'src'),out=join(dir,'out'),cas=join(dir,'cas');mkdirSync(src);mkdirSync(out);writeFileSync(join(src,'shader.hlsl'),'source');const job=commonDxilJobs(read(raster))[0];const opts={sourceDir:src,compiler:exe,outDir:out,cacheDir:cas};const cache=makeShaderCache(opts);writeFileSync(join(out,job.output),bytes);cache.store(job);rmSync(join(out,job.output));assert.equal(cache.restore(job),true);assert.deepEqual(readFileSync(join(out,job.output)),bytes);writeFileSync(join(src,'shader.hlsl'),'changed');assert.throws(()=>cache.verify(),/INPUTS_CHANGED/);assert.equal(makeShaderCache(opts).restore(job),false);rmSync(join(dirname(exe),'dxil.dll'));assert.equal(makeShaderCache(opts),null);
}));
test('PREPARE selects only on incremental actual build, revalidates before publishing, all application shader commands use selected absolute executable',()=>{
 const entry=read('PREPARE_FOR_RW_PILOT.bat').replaceAll('\r\n','\n');const resolve=entry.indexOf('rw_build_toolchain.mjs" resolve');assert.ok(resolve>entry.indexOf('\n:build'));assert.ok(resolve>entry.indexOf('RW_BD_INCREMENTAL%"=="1" goto :bd_toolchain_ready'));assert.ok(entry.indexOf('verify_source_identity.mjs')<resolve);assert.ok(entry.indexOf('rw_build_toolchain.mjs" verify',entry.indexOf(':raster_release\n'))<entry.indexOf('binary_provenance.mjs" --write'));assert.match(entry,/BD_INCREMENTAL_DEV_ONLY/);
 for(const path of [raster,'engine/rw_kernel_gpu/backends/dxr/build_dxr_plugin.bat'])assert.match(read(path),/if defined RW_BUILD_DXC_EXE set "DXC_EXE=%RW_BUILD_DXC_EXE%"/);
 for(const path of ['scripts/bpo_dxc_pool.mjs','scripts/bpo_rt_dxc_cache.mjs','scripts/bpo_native_base_cache.mjs','scripts/bpo_common_handoff.mjs','scripts/build_incremental_target.mjs'])assert.match(read(path),/selectedDxc\(/,path);
});
test('installer refuses offline download, checks archive before ZIP access, validates extracted and existing bytes, atomically publishes directory',()=>{
 const ps=read('scripts/rw_build_install_dxc.ps1');assert.ok(ps.indexOf('RW_BUILD_DXC_OFFLINE_ARCHIVE_MISSING')<ps.indexOf('Invoke-WebRequest'));assert.ok(ps.indexOf('RW_BUILD_DXC_ARCHIVE_HASH_MISMATCH')<ps.indexOf('ZipFile]::OpenRead'));assert.match(ps,/RW_BUILD_DXC_INSTALLED_HASH_MISMATCH/);assert.match(ps,/RW_BUILD_DXC_EXTRACT_HASH_MISMATCH/);assert.match(ps,/FileShare\]::None/);assert.match(ps,/Directory\]::Move\(\$stage,\$target\)/);
});
test('Native completeness is checked before tree traversal and DEV no longer narrows syntax or lacks initialized MSVC',()=>{
 const native=read('scripts/bpo_native_base_cache.mjs');assert.ok(native.indexOf('const dxc=bundleIdentity')<native.indexOf('for(const dir of dirs)'));const base=read('scripts/prepare_windows_release.bat');assert.ok(base.indexOf('call "%VSROOT%\\VC\\Auxiliary\\Build\\vcvars64.bat"')<base.indexOf('run_source_preflight.mjs" --fast'));assert.doesNotMatch(read('scripts/verify_ui_syntax.mjs'),/includes\('--dev'\)/);assert.match(read('scripts/run_source_preflight.mjs'),/file==='verify_ui_syntax\.mjs'&&mode==='fast'&&process\.env\.RW_BD_INCREMENTAL==='1'\?\['--cache'\]/); // RC324 retains full inventory, permits only exact DEV receipts; behavior covered by rw_build_delivery324.test.mjs
});
