import {ROOT_BATCH_ROLES,rootBatchIssues} from '../scripts/verify_batch_entrypoints.mjs';
import {findBrokenQuotedLiterals,validateVendorSmoke} from '../scripts/verify_rt_vendor_smoke_cpp.mjs';
import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,readFileSync,writeFileSync,rmSync,readdirSync,existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {RT4_ASSETS,RT4_AGILITY_VERSION,stageRT4,verifyRT4} from '../scripts/stage_rt4_native_viewport.mjs';
const root=resolve(fileURLToPath(new URL('..',import.meta.url)));
const source=p=>readFileSync(join(root,p),'utf8');
const prep=source('PREPARE_FOR_RW_PILOT.bat');
const run=source('STANDALONE_RUN.BAT');
const build=source('scripts/prepare_rt_beauty_release.bat');
const rtBuild=source('engine/rw_kernel_gpu/backends/rt_beauty/build_rt3d_shared.bat');
function fixture(f){
 const dir=mkdtempSync(join(tmpdir(),'rw-prod-rt-'));
 try{
  const project=join(dir,'RW KERNEL MAX'),qa=join(dir,'rt quality'),bin=join(project,'bin');
  for(const p of [project,qa,bin])mkdirSync(p,{recursive:true});
  writeFileSync(join(project,'SOURCE_IDENTITY.json'),JSON.stringify({contract:'RW_KERNEL_MAX_SOURCE_IDENTITY_0.1',build:'0.7.0-dev.17/R8-RC83-S12_1'}));
  for(const n of ['RW_KERNEL_MAX.exe','rw08_viewport_host.dll','rw_gpu_dcomp_session.dll'])writeFileSync(join(bin,n),Buffer.alloc(256,9));
  writeFileSync(join(qa,'rt3c2b_agility_version.h'),'#define RW_RT3C2B_AGILITY_VERSION 620u\n');
  writeFileSync(join(qa,'rt3d_vendor_gpu_proof.log'),'[PASS] RC83_RT3D_8_FRAME_TEMPORAL_REPROJECTION_QA\n[INFO] RC83_RT3D_NATIVE_CANDIDATE; vendorLogGate=PENDING\n');
  writeFileSync(join(qa,'rt3d_quality.csv'),'frame,samples,gpu_ms\n0,1,1\n');
  for(const [name] of RT4_ASSETS){
   const path=join(qa,name);mkdirSync(join(path,'..'),{recursive:true});
   const buf=Buffer.alloc(256,1);buf.write(name.endsWith('.dxil')?'DXBC':'MZ',0,'ascii');writeFileSync(path,buf);
  }
  f({project,qa,bin});
 }finally{rmSync(dir,{recursive:true,force:true});}
}
test('public BATs are strictly allowlisted and no special RR launch route exists',()=>{
 const bats=readdirSync(root);
 assert.deepEqual(rootBatchIssues(bats),[]);assert.equal(ROOT_BATCH_ROLES['STANDALONE_RUN.BAT'],'launch');assert.equal(ROOT_BATCH_ROLES['RUN_CHECKPOINT_QA.bat'],'qualification');
 assert(!existsSync(join(root,'RUN_RR_PILOT.BAT')));assert.doesNotMatch(run,/--rr-pilot/);
 assert.match(prep,/call "%ROOT%\\scripts\\prepare_windows_release\.bat"/);
 assert.match(prep,/call "%ROOT%\\scripts\\prepare_rt_beauty_release\.bat"/);
 assert.match(prep,/stage_rt4_native_viewport\.mjs" verify/);
 assert.match(prep,/rc18_pilot_verify_entry\.mjs/);
 assert.match(prep,/--offline/);assert.match(prep,/--build/);assert.match(prep,/--raster-only/);
 assert.match(prep,/if not exist.*rt3c_runtime_gate_portable\.cpp/);
 assert.match(prep,/if not exist.*rt3c_vendor_smoke\.cpp/);
 assert.match(run,/call "%ROOT%\\PREPARE_FOR_RW_PILOT\.bat" %PREP_FLAGS%/);
 assert.match(run,/RW_GPU_RT3D_EXPERIMENTAL=1/);
 assert.match(run,/--raster/);
 assert.match(run,/PREP_FLAGS=%PREP_FLAGS% --raster-only/);
 assert.match(run,/--rw08-native-viewport-review/);
 for(const s of [prep,run,build]){
  assert.ok(s.includes('\r\n'),'BAT must use CRLF');
  assert.equal((s.match(/(?<!\r)\n/g)||[]).length,0);
 }
});
test('production GPU stage retains Streamline, pinned Agility and exact vendor proof',()=>{
 for(const flag of ['-RequireAgility','-NvidiaDir','-Offline','build_rt3d_shared.bat','stage_rt4_native_viewport.mjs" stage','stage_rt4_native_viewport.mjs" verify','RW_NRD_VENDOR_BIN','RW_STREAMLINE_SDK_ROOT','D3D12SDKVersion','D3D12SDKPath'])
  assert.ok(build.includes(flag),flag);
 for(const flag of ['RW_GPU_RT3D_EXPERIMENTAL=1','rt3d_vendor_gpu_proof.log','RC83_RT3D_NRI_GPU_PIPELINE_ERROR','RC83_RT3D_TEMPORAL_POLICY_TEST','RC83_RT3D_QA_METRICS_TEST'])assert.ok(rtBuild.includes(flag),flag);
 assert.match(source('src-tauri/agility_exports.c'),/__declspec\(dllexport\) const unsigned int D3D12SDKVersion = 620u;/);
 assert.match(source('src-tauri/src/main.rs'),/rw_rt4_agility_exports_anchor\(\)/);
 assert.equal(RT4_AGILITY_VERSION,620);
 assert.match(source('src-tauri/src/rw_gpu_managed_viewport.rs'),/RW_GPU_RT3D_EXPERIMENTAL/);
 assert.doesNotMatch(source('src-tauri/src/rw_pilot_session.rs'),/RW_NVIDIA_DLAA_EXECUTE/);
});
test('staging and verification work on paths with spaces and detect modified GPU DLL',()=>fixture(({project,qa,bin})=>{
 const receipt=stageRT4({root:project,qaDir:qa,exeDir:bin});
 assert.equal(receipt.files,RT4_ASSETS.length);
 assert.equal(verifyRT4({root:project,exeDir:bin}).version,620);
 const file=join(bin,'rw_kernel_gpu_raster.dll');const b=readFileSync(file);b[100]^=1;writeFileSync(file,b);
 assert.throws(()=>verifyRT4({root:project,exeDir:bin}),/RT4A_STAGE_ASSET_MISMATCH/);
}));
test('vendor errors fail closed even if a QA image exists',()=>fixture(({project,qa,bin})=>{
 writeFileSync(join(qa,'rt3d_vendor_gpu_proof.log'),'[PASS] RC83_RT3D_8_FRAME_TEMPORAL_REPROJECTION_QA\n[INFO] RC83_RT3D_NATIVE_CANDIDATE; vendorLogGate=PENDING\nERROR (PipelineLayoutD3D12.hpp:301) failed\n');
 writeFileSync(join(qa,'rt3d_static_frame.ppm'),'test');
 assert.throws(()=>stageRT4({root:project,qaDir:qa,exeDir:bin}),/RT4A_HARDWARE_PROOF_VENDOR_ERROR/);
 assert.equal(existsSync(join(bin,'rw_rt4_native_viewport.json')),false);
}));
test('temporal policy remains GPU-owned and public C ABI unchanged',()=>{
 const gpu=source('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const raster=source('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
 assert.match(gpu,/nrd_temporal_\.commit/);
 assert.match(gpu,/on_gpu_fence_completed/);
 assert.match(raster,/RW_GPU_RT3D_EXPERIMENTAL/);
 assert.match(source('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_rt3d_diagnostic.h'),/rt3dSamples=%u;nrdFrameIndex=%u;nrdHistoryReset=%u/);
 assert.doesNotMatch(source('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h'),/RT3D/);
});

test('vendor build source references are shipped and readiness is fail-closed',()=>{
 const vendor=source('scripts/build_nrd_release.ps1');
 const policy='engine/rw_kernel_gpu/backends/rt_beauty/tests/rt3c_runtime_gate_portable.cpp';
 const smoke='engine/rw_kernel_gpu/backends/rt_beauty/rt3c_vendor_smoke.cpp';
 for(const file of [policy,smoke])assert.ok(existsSync(join(root,file)),`missing shipped source: ${file}`);
 assert.match(vendor,/Assert-Exists \$nativeTest 'VENDOR_INSTANCE_TEST_SOURCE'/);
 assert.match(vendor,/Assert-Exists \$policySrc 'RUNTIME_GATE_TEST_SOURCE'/);
 assert.match(source(policy),/!rw_rt3c::fullNrdReady/);
 assert.match(source(smoke),/nrd::CreateInstance/);
});

test('native session-open error carries the actual GPU failure through additive ABI',()=>{
 const cpp=source('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const hdr=source('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session_v1.h');
 const rust=source('src-tauri/src/rw_gpu_managed_viewport.rs');
 assert.match(cpp,/set_open_error\(opened\.diagnostic/);
 assert.match(hdr,/rw_gpu_dcomp_session_last_open_error_v1/);
 assert.match(rust,/RW_GPU_S3_SESSION_OPEN_FAILED:rc=/);
 assert.match(rust,/last_open_error:Option<LastOpenError>/);
});


test('RC84-HF3 rejects physical newline inside Windows-only C++ vendor diagnostics',()=>{
 assert.deepEqual(validateVendorSmoke(root),[]);
 assert.deepEqual(findBrokenQuotedLiterals('std::fputs("[FAIL]\\n", stderr);'),[]);
 assert.ok(findBrokenQuotedLiterals('std::fputs("[FAIL]\n", stderr);').length>0);
 assert.deepEqual(findBrokenQuotedLiterals('// "unterminated in a comment\nstd::puts("ok");'),[]);
});
