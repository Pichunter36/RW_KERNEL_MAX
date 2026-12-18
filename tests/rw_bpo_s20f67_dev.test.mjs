import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,readFileSync,writeFileSync,rmSync,existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {checks} from '../scripts/bpo_dev_mode_source_qa.mjs';
import {stageRT4,verifyRT4,RT4_ASSETS,GAS_CANDIDATE_ASSETS} from '../scripts/stage_rt4_native_viewport.mjs';
const root=new URL('../',import.meta.url);
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
test('DEV route preserves fast and strict release branch',()=>assert.deepEqual(checks(),[]));
test('DEV branch removal is detected, not silently treated as release',()=>{
 assert.ok(checks(p=>p==='PREPARE_FOR_RW_PILOT.bat'?read(p).replace(/^set "RW_BUILD_MODE=dev"$/m,'set "RW_BUILD_MODE=release"'):read(p)).includes('DEV_DEFAULT'));
});
test('shared target stale public API protection is mandatory for DEV and RELEASE',()=>{
 for(const token of ['cargo clean --profile','cargo test --profile']){
  const broken=checks(p=>p==='scripts/prepare_windows_release.bat'?read(p).replace(token,'REM '+token.replace('cargo ','missing ')):read(p));
  assert.ok(broken.length>0,token);
 }
 const material=checks(p=>p==='scripts/prepare_windows_release.bat'?read(p).replace('-p rw_material_system --test public_api','-p rw_material_system --test missing'):read(p));
 assert.ok(material.includes('MATERIAL_PUBLIC_API_COMPILED_BEFORE_NATIVE_BUILD'));
 for(const file of ['engine/rw_kernel_gpu/src/lib.rs','sdk/rw_render_contracts_0_8/rust/src/lib.rs']){
  const broken=checks(p=>p===file?read(p).replace('pub mod reconstruction;','mod reconstruction;'):read(p));
  assert.ok(broken.includes('PUBLIC_RECONSTRUCTION_EXPORT:'+file));
 }
});
test('DEV RT staging is explicitly NOT_RUN; release refuses absent GPU proof',()=>{
 const tmp=mkdtempSync(join(tmpdir(),'rw_dev_stage_'));
 try{
  const project=join(tmp,'src'),qa=join(tmp,'gpu'),bin=join(tmp,'bin');
  for(const d of [project,qa,bin])mkdirSync(d);
  writeFileSync(join(project,'SOURCE_IDENTITY.json'),JSON.stringify({contract:'RW_KERNEL_MAX_SOURCE_IDENTITY_0.1',build:'0.7.0-dev.17/R8-RC88-S20F_67'}));
  const pe=Buffer.alloc(256);pe.write('MZ');const dxil=Buffer.alloc(256);dxil.write('DXBC');
  for(const name of ['RW_KERNEL_MAX.exe','rw08_viewport_host.dll','rw_gpu_dcomp_session.dll'])writeFileSync(join(bin,name),pe);
  for(const [src] of RT4_ASSETS){const path=join(qa,src);mkdirSync(join(path,'..'),{recursive:true});writeFileSync(path,src.endsWith('.dxil')?dxil:pe);}
  writeFileSync(join(qa,'rt3c2b_agility_version.h'),'#define RW_RT3C2B_AGILITY_VERSION 620u\n');
  const status=stageRT4({root:project,qaDir:qa,exeDir:bin,dev:true});
  assert.equal(status.files,RT4_ASSETS.length);
  const receiptPath=join(bin,'rw_rt4_native_viewport.json');const data=JSON.parse(readFileSync(receiptPath));
  assert.equal(data.buildProfile,'dev-fast');assert.equal(data.hardwareAcceptance,'NOT_RUN');
  assert.equal(data.hardwareProofLogSha256,null);
  assert.throws(()=>stageRT4({root:project,qaDir:qa,exeDir:bin}),/ENOENT|RT4A/);
  data.buildProfile='release';data.hardwareAcceptance='PASS';writeFileSync(receiptPath,JSON.stringify(data));
  assert.throws(()=>verifyRT4({root:project,exeDir:bin}),/RT4A_RELEASE_GPU_PROOF_REQUIRED/);
 }finally{rmSync(tmp,{recursive:true,force:true});}
});

test('S236 matched GAS staging admits exactly three private shaders and pinned managed DLLs; ordinary removes stale payload',()=>{
 const tmp=mkdtempSync(join(tmpdir(),'rw_gas_stage_'));
 try{
  const project=join(tmp,'src'),qa=join(tmp,'gpu'),bin=join(tmp,'bin');
  for(const d of [project,qa,bin])mkdirSync(d);
  writeFileSync(join(project,'SOURCE_IDENTITY.json'),JSON.stringify({contract:'RW_KERNEL_MAX_SOURCE_IDENTITY_0.1',build:'test-build'}));
  const pe=Buffer.alloc(256);pe.write('MZ');const dxil=Buffer.alloc(256);dxil.write('DXBC');
  for(const name of ['RW_KERNEL_MAX.exe','rw08_viewport_host.dll','rw_gpu_dcomp_session.dll'])writeFileSync(join(bin,name),pe);
  for(const [src] of RT4_ASSETS){const path=join(qa,src);mkdirSync(join(path,'..'),{recursive:true});writeFileSync(path,src.endsWith('.dxil')?dxil:pe);}
  writeFileSync(join(qa,'rt3c2b_agility_version.h'),'#define RW_RT3C2B_AGILITY_VERSION 620u\n');
  const input={root:project,qaDir:qa,exeDir:bin,dev:true};
  const verifyMode=(gas,probe=false)=>spawnSync(process.execPath,[fileURLToPath(new URL('../scripts/stage_rt4_native_viewport.mjs',import.meta.url)),'verify',project,bin,'--match-build-mode',...(probe?['--reuse-probe']:[])],{env:{...process.env,RW_GPU_GAS_CANDIDATE_BUILD:gas?'1':'0'},encoding:'utf8'});
  const expectMode=(gas,status)=>{const r=verifyMode(gas);assert.equal(r.status,status,r.stderr);if(status)assert.match(r.stderr,/RT4A_RUNTIME_VARIANT_MISMATCH/);};
  stageRT4(input);expectMode(false,0);expectMode(true,1);
  assert.throws(()=>verifyRT4({...input,expectedGas:true}),/RT4A_RUNTIME_VARIANT_MISMATCH/);
  const old=readFileSync(join(bin,'rw_rt4_native_viewport.json'));
  assert.throws(()=>stageRT4({...input,gas:true}),/ENOENT/);assert.deepEqual(readFileSync(join(bin,'rw_rt4_native_viewport.json')),old);
  for(const [src] of GAS_CANDIDATE_ASSETS){mkdirSync(join(qa,src,'..'),{recursive:true});writeFileSync(join(qa,src),dxil);}
  assert.throws(()=>stageRT4({...input,gas:true,dev:false}),/GAS_ENGINEERING_DEV_ONLY/);
  const staged=stageRT4({...input,gas:true});assert.equal(staged.gasCandidate,true);assert.equal(staged.files,RT4_ASSETS.length+3);
  expectMode(true,0);expectMode(false,1);assert.throws(()=>verifyRT4({...input,expectedGas:false}),/RT4A_RUNTIME_VARIANT_MISMATCH/);
  const switchProbe=verifyMode(false,true);assert.equal(switchProbe.status,1);assert.match(switchProbe.stdout,/\[REBUILD_REQUIRED\] RT4A_RUNTIME_VARIANT_MISMATCH/);assert.doesNotMatch(switchProbe.stderr,/\[FAIL\]/);assert.equal(verifyMode(true,true).status,0);
  const receiptPath=join(bin,'rw_rt4_native_viewport.json'),receipt=JSON.parse(readFileSync(receiptPath));assert.equal(receipt.gasCandidate.hardwareAcceptance,'NOT_RUN');assert.equal(receipt.assets.length,RT4_ASSETS.length);
  const damaged=Buffer.from(dxil);damaged[25]=1;
  writeFileSync(join(bin,GAS_CANDIDATE_ASSETS[1][1]),damaged);assert.throws(()=>verifyRT4(input),/GAS_STAGE_ASSET_MISMATCH/);
  const corruptProbe=verifyMode(false,true);assert.equal(corruptProbe.status,1);assert.match(corruptProbe.stderr,/\[FAIL\] RT4A_GAS_STAGE_ASSET_MISMATCH/);assert.doesNotMatch(corruptProbe.stdout,/REBUILD_REQUIRED/);
  writeFileSync(join(bin,GAS_CANDIDATE_ASSETS[1][1]),dxil);
  const changed=Buffer.from(pe);changed[30]=1;writeFileSync(join(bin,'rw_gpu_dcomp_session.dll'),changed);assert.throws(()=>verifyRT4(input),/GAS_HOST_MISMATCH/);
  writeFileSync(join(bin,'rw_gpu_dcomp_session.dll'),pe);
  receipt.gasCandidate.hardwareAcceptance='PASS';writeFileSync(receiptPath,JSON.stringify(receipt));assert.throws(()=>verifyRT4(input),/GAS_RECEIPT_INVALID/);
  stageRT4(input);expectMode(false,0);expectMode(true,1);assert.equal(verifyRT4(input).gasCandidate,undefined);assert.equal(existsSync(join(bin,'rw08_shaders','gas_candidate')),false);
  mkdirSync(join(bin,'rw08_shaders','gas_candidate'),{recursive:true});assert.throws(()=>verifyRT4(input),/GAS_UNRECEIPTED_PAYLOAD/);
 }finally{rmSync(tmp,{recursive:true,force:true});}
});

test('PREPARE exact reuse and post-build verification both require requested RT4 runtime variant',()=>{
 for(const path of ['PREPARE_FOR_RW_PILOT.bat','scripts/prepare_rt_beauty_release.bat']){
  const source=read(path).replaceAll('\r\n','\n');
  assert.match(source,/stage_rt4_native_viewport\.mjs" verify "%ROOT%\\\." "%ROOT%\\bin" --match-build-mode\n\s*if errorlevel 1/);
 }
 const entry=read('PREPARE_FOR_RW_PILOT.bat').replaceAll('\r\n','\n');
 assert.match(entry,/call :verify --reuse-probe\nif errorlevel 1 goto :build\necho \[BUILD\] EXACT_RUNTIME_REUSE/);
 assert.match(entry,/if "%VERIFY_ONLY%"=="1" \(\n call :verify\n if errorlevel 1 goto :failed/);
});


test('ordinary SSS smoke includes WinAPI before optional GAS/Agility branches',()=>{
 const s=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 assert.ok(s.indexOf('#include <windows.h>')>=0&&s.indexOf('#include <windows.h>')<s.indexOf('#ifdef RW_GPU_GAS_CANDIDATE_BUILD'));
 assert.match(s,/SetEnvironmentVariableW\(name,value\)/);
 const bad=checks(p=>p.endsWith('/raster_smoke.cpp')?s.replace('#include <windows.h>','// removed windows include'):read(p));assert.ok(bad.includes('ORDINARY_RASTER_SMOKE_WINAPI'));
});
