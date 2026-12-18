import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_VIEWS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const read = p => readFileSync(new URL('../'+p,import.meta.url),'utf8');
const adapter=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_vendor_pack.hlsl');
test('S19M geometry bridge only changes plane-distance weight; all normal/material/BRDF uses remain',()=>{
 const ps=read('scripts/build_nrd_release.ps1');
 for(const s of ['rwBridgePlaneGate','rwBridgeProtected','rwBridgeNormal','rwFaceDot','rwFaceSum',
 'rwMidDepthValid','rwTwoFacePlanes','rwAdjacentNormals','GetPlaneDistanceWeight_Atrous(centerWorldPos, rwPlaneNormal',
 'wSpecular *= exp(-specularLuminanceW)','geometryW *= float(isInside && IsInDenoisingRange',
 'RC88_S20E10_RELAX_GUARDED_E4','RW_S19I_VENDOR_RELAX_ATROUS_SOURCE_RESTORED','1537.0f']) {
  assert.ok(ps.includes(s),s);
 }
 assert.match(ps,/rwBridgePlaneGate \? rwBridgeNormal/);
 assert.match(ps,/rwDualFaceGate \? rwCenterFace : centerNormal/);
 assert.match(ps,/rwFaceSum \* rsqrt\(rwFaceSumSq\)/);
 assert.match(ps,/rwBridgeProtected\)/);
 assert.match(ps,/0xE6000000u/);
 const sh=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
 assert.match(adapter,/DiagnosticQa>=97u && DiagnosticQa<=104u/);
 assert.match(adapter,/rwS19LPackDualNormal\(n,geometry.xyz\)/);
});
test('S19M QA-only marker & vendor bridge version cannot run in FINAL',()=>{
 const p=read('engine/rw_kernel_gpu/backends/rt_beauty/rt6_nrd_atrous_probe.h');
 const h=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_private_bridge.h');
 const c=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_compose.hlsl');
 assert.match(p,/kMinView=84u,kMaxView=104u,kMaxProbe=22u/);
 assert.match(p,/if\(!p\)return frame/);
 for(const tag of ['0xE4000000u','0xE5000000u','0xE6000000u'])assert.ok(p.includes(tag));
 assert.match(p,/return p>=14u && p<=21u/);
 assert.match(h,/kAbi=0x83c2b00cu/);
 assert.match(c,/DebugView==104u/);
 assert.match(c,/proof\.a-1537\.0f/);
 assert.match(c,/DebugView>=102u&&DebugView<=103u/);
 const b=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_nrd_bridge.cpp');
 assert.match(b,/settings\.frameIndex=rw_rt6_atrous_probe::frame_tag/);
});
test('S19M native vendor cache staging aligns across build entrypoints',()=>{
 for(const f of ['scripts/build_nrd_release.ps1','scripts/prepare_rt_beauty_release.bat',
  'engine/rw_kernel_gpu/backends/rt_beauty/build_rt3d_shared.bat']) {
  assert.match(read(f),/RC88_S20E10_RELAX_GUARDED_E4/,f);
 }
 assert.doesNotMatch(read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h'),/rwBridgeNormal|vendorAtrousProbe/);
});
