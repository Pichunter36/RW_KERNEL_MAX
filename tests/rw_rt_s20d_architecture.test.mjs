import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync,mkdtempSync,rmSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {stageNative,verifyNative,NATIVE_ASSETS} from '../scripts/stage_rt_native_viewport.mjs';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const ray=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
const gpu=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
const vendor=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_vendor_pack.hlsl');
const native=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_native_compose.hlsl');
const build=read('engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat');

test('S20D path tracer has no NVIDIA include or vendor packing/normalization; compute adapter owns vendor conversion',()=>{
 assert.doesNotMatch(ray,/^[ \t]*#include\s+["<](NRD|NRI)/m);
 for(const token of ['RELAX_FrontEnd_PackRadianceAndHitDist','REBLUR_FrontEnd_GetNormHitDist',
                    'NRD_FrontEnd_PackNormalAndRoughness','NRD_MaterialFactors'])assert.doesNotMatch(ray,new RegExp('\\b'+token+'\\s*\\('));
 for(const token of ['RW_RT6_SampleDiffuse','RW_RT6_SampleSpecular','RW_RT6_SampleGuide'])assert.match(ray,new RegExp(token+'\\[pixel\\]'));
 assert.match(vendor,/#include "NRD.hlsli"/);
 for(const token of ['RELAX_FrontEnd_PackRadianceAndHitDist','REBLUR_FrontEnd_GetNormHitDist',
 'REBLUR_FrontEnd_PackRadianceAndNormHitDist','NRD_FrontEnd_PackNormalAndRoughness'])assert.ok(vendor.includes(token),token);
 assert.match(gpu,/record_vendor_pack\(list.Get\(\),diagnosticView\)/);
 assert.match(gpu,/if\(!finalReference && !rr1dActive && rw_rt_reconstruction::external\(rtBackend\)\)/);
 assert.match(gpu,/rt6_samples_\[i\]=create/);
 assert.match(gpu,/rt6_coverage_=create/);
});
test('S20D native shader is vendor-independent and canonical; public ABI remains unchanged',()=>{
 assert.doesNotMatch(native,/#include\s*["<]NRD/);
 for(const id of ['SpecMean : register(t10)','DiffMean : register(t12)','Coverage : register(t17)',
 'IdentityAnchor : register(t18)','PhysicalMeanHDR : register(t19)'])assert.ok(native.includes(id),id);
 assert.match(native,/if\(mixed\(p\)\)return max\(PhysicalMeanHDR/);
 assert.match(native,/if\(DebugView!=106u && DebugView!=107u &&/);
 assert.match(gpu,/const uint32_t composeDebug=/);
 assert.match(gpu,/r.NumDescriptors=rt3c2b_enabled_\?24u/);
 assert.match(gpu,/ranges\[1\].NumDescriptors=25/);
 assert.match(read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_private_bridge.h'),/kAbi=0x83c2b00cu/);
 assert.match(read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h'),/sizeof\(RwRasterBeautyRequestRt6V11\)==280/);
});
test('S20D native compiler and release avoid NRD build and vendor staging',()=>{
 assert.match(build,/RW_GPU_RT_NATIVE_BUILD/);
 assert.match(build,/rw_raster_rt3c2b_compose.dxil" "%SRC%..\\rt_beauty\\rt3c2b_native_compose.hlsl"/);
 const prep=read('scripts/prepare_rt_native_release.bat');
 assert.doesNotMatch(prep,/(?:ensure_nrd_sdk|build_nrd_release|prepare_rt3c2b_agility_runtime)\.ps1/);
 assert.match(prep,/RW_GPU_RT_NATIVE_BUILD=1/);
 assert.match(read('PREPARE_FOR_RW_PILOT.bat'),/--native-only/);
 assert.match(read('STANDALONE_RUN.BAT'),/rw_rt_native_only_assets.json/);
 const rt=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
 assert.match(read('engine/rw_kernel_gpu/backends/rt_beauty/rt_canonical_init_policy.h'),/rw_raster_rt3c2b_vendor_pack.dxil/);
 assert.match(rt,/rw_raster_rt3c2b_compose.dxil/);
 assert.match(rt,/rw_raster_rt3c2b_pathtrace.dxil/);
});
test('S20D jitter: sample index, accepted fence, MV and identity-coverage gate all owned by GPU',()=>{
 const h=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_subpixel_contract.h');
 assert.match(h,/radical_inverse\(i,2u\)-0.5f/);
 assert.match(h,/radical_inverse\(i,3u\)-0.5f/);
 assert.match(h,/qa>=105u\&\&qa<=152u/);
 assert.match(gpu,/previous_jitter_=pending_jitter_/);
 assert.match(gpu,/current_jitter_=rw_rt_subpixel::sample\(samples_/);
 assert.match(gpu,/frame.cameraJitterPrev\[0\]/);
 assert.match(ray,/RW_RT3B_CurrentJitter/);
 assert.match(ray,/RW_RT6_IdentityAnchor\[pixel\]=anchor/);
 assert.match(ray,/RW_RT6_Coverage\[pixel\]=realtime\?float2\(hitSample,1\.0f\):coverage/);
 assert.match(ray,/RW_RT3B_MotionVectors\[pixel\]=0.0f/);
});
test('S20D native asset manifest stages clean deployment, rejects vendor presence and tampering',()=>{
 const tmp=mkdtempSync(join(tmpdir(),'RW S20D native test '));
 try{
  const src=join(tmp,'Source with spaces'),build=join(tmp,'Build with spaces'),bin=join(tmp,'Bin with spaces');
  for(const p of [src,build,bin])mkdirSync(p,{recursive:true});
  writeFileSync(join(src,'SOURCE_IDENTITY.json'),JSON.stringify({contract:'RW_KERNEL_MAX_SOURCE_IDENTITY_0.1',build:'0.7.0-dev.17/R8-RC88-S20D_1'}));
  const pe=Buffer.alloc(256,0);pe.write('MZ',0);
  const dxil=Buffer.alloc(256,0);dxil.write('DXBC',0);
  for(const p of ['RW_KERNEL_MAX.exe','rw08_viewport_host.dll','rw_gpu_dcomp_session.dll'])writeFileSync(join(bin,p),pe);
  for(const [file] of NATIVE_ASSETS){const path=join(build,file);mkdirSync(join(path,'..'),{recursive:true});writeFileSync(path,file.endsWith('dxil')?dxil:pe);}
  writeFileSync(join(bin,'NRD.dll'),pe);writeFileSync(join(bin,'NRI.dll'),pe);
  const status=stageNative({root:src,buildDir:build,binDir:bin});
  assert.equal(status.files,6);assert.equal(verifyNative({root:src,binDir:bin}).files,6);
  writeFileSync(join(bin,'NRD.dll'),pe);
  assert.throws(()=>verifyNative({root:src,binDir:bin}),/S20D_NRD_FREE_DEPLOYMENT_VIOLATION/);
  rmSync(join(bin,'NRD.dll'));
  const corrupt=join(bin,'rw08_shaders','rw_raster_rt3c2b_pathtrace.dxil');
  const bytes=readFileSync(corrupt);bytes[80]^=1;writeFileSync(corrupt,bytes);
  assert.throws(()=>verifyNative({root:src,binDir:bin}),/S20D_ASSET_HASH_MISMATCH/);
 }finally{rmSync(tmp,{recursive:true,force:true});}
});

test('S20D native-only startup selects QA106 before the first progressive GPU update',()=>{
 const rust=read('src-tauri/src/rw_gpu_managed_viewport.rs');
 const bridge=read('ui/renderer/native_managed_viewport_bridge.js');
 const panel=read('ui/modules/rw-rt-quality/panel.js');
 const lighting=read('ui/lighting_panel.js');
 const app=read('ui/app.js');
 assert.match(rust,/native_only:bool/);
 assert.match(rust,/rw_rt_native_only_assets\.json/);
 assert.match(rust,/native_only,/);
 assert.match(bridge,/if\(probe\.nativeOnly===true\)onNativeOnlyDeployment\(\)/);
 assert.ok(bridge.indexOf('onNativeOnlyDeployment();') < bridge.indexOf('enabled=true;',bridge.indexOf('async function start()')));
 assert.match(panel,/enableNativeOnlyRt\(\)/);
 assert.match(panel,/nativeOnly=true;debugView=106/);
 assert.match(panel,/nativeOnly&&!\(\[106,107,125,126,132\]\.includes\(id\)\)/);
 assert.match(lighting,/enableNativeOnlyRt:\(\)=>\{rtQuality\.enableNativeOnlyRt\(\)/);
 assert.match(app,/onNativeOnlyDeployment:\(\)=>lightingPanel\.enableNativeOnlyRt\(\)/);
});
