import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {INTERACTIVE_QA,resolveInteractiveRequest,interactiveCaptureContext,AA_TEST_CANDIDATE} from '../ui/modules/rw-rt-quality/interactive_modes.js';
const read=p=>readFileSync(resolve(import.meta.dirname,'..',p),'utf8');
const B='engine/rw_kernel_gpu/backends/rt_beauty/';
test('accepted NVIDIA DLAA and experimental TEST are separate for BOTH denoisers',()=>{
 assert.equal(INTERACTIVE_QA.NVIDIA_RELAX.DLAA,169);
 assert.equal(INTERACTIVE_QA.NVIDIA_REBLUR.DLAA,170);
 assert.equal(INTERACTIVE_QA.NVIDIA_RELAX.TEST,171);
 assert.equal(INTERACTIVE_QA.NVIDIA_REBLUR.TEST,172);
 assert.equal(AA_TEST_CANDIDATE,'NVIDIA_DLAA_STATIC_COVERAGE_JITTER_GATED');
 for(const reconstruction of ['NVIDIA_RELAX','NVIDIA_REBLUR']){
  const prod=resolveInteractiveRequest(reconstruction,'DLAA');
  const exp=resolveInteractiveRequest(reconstruction,'TEST');
  assert.equal(prod.aaCandidate,null);assert.equal(exp.aaCandidate,AA_TEST_CANDIDATE);
  assert.notEqual(prod.qa,exp.qa);
  assert.equal(prod.temporal,'NVIDIA_DLAA_HISTORY');
  assert.equal(exp.temporal,'NVIDIA_DLAA_HISTORY');
  assert.equal(interactiveCaptureContext(exp).captureTruth,'REQUESTED_NOT_FENCED');
 }
});
test('artist UI retains accepted DLAA, archives TEST without visible buttons',()=>{
 const panel=read('ui/modules/rw-rt-quality/panel.js');
 assert.match(panel,/\['DLAA','NVIDIA DLAA','Accepted NVIDIA DLAA/);
 assert.doesNotMatch(panel,/\['PRIMARY','ADAPTIVE PRIMARY-RAY'/);
 assert.doesNotMatch(panel,/NVIDIA_DLSS_RR/);
 assert.doesNotMatch(panel,/\['TEST','TEST'|reconstructionTest=/);
 assert.match(panel,/interactiveAaButtons/);
 assert.doesNotMatch(panel,/MAIN\s*\/\s*TEST/);
});
test('GPU routes 171/172 through correct RELAX/REBLUR FP16 export, never magenta',()=>{
 const p=read(B+'rt_interactive_modes_policy.h');
 const h=read(B+'rt1b_shared_device.h');
 const s=read(B+'rt3c2b_compose.hlsl');
 const v=read(B+'rt3c2b_vendor_pack.hlsl');
 const pack=read(B+'rt_int2_adaptive_primary_policy.h');
 assert.match(p,/dlaa_test\(uint32_t qa\)/);assert.match(p,/kRelaxDlaaTest=171u/);
 assert.match(h,/transportView>rw_rt_modes::kRrLastDebug/);
 assert.match(h,/diagnosticView==rw_rt_modes::kRelaxDlaaTest/);
 assert.match(h,/diagnosticView==171u/);
 assert.match(s,/DebugView!=171u && DebugView!=172u/);
 assert.match(s,/DebugView==170u \|\| DebugView==172u/);
 assert.match(v,/DiagnosticQa==170u \|\| DiagnosticQa==172u/);
 assert.match(pack,/vendor_pack_qa\(171u\)==153u/);
 assert.match(pack,/vendor_pack_qa\(172u\)==172u/);
});
test('experimental TEST preserves phase gating; RT DLAA corrects raster projection sign without changing SDK sample offset',()=>{
 const r=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
 const rt=read(B+'rt1b_shared_device.h');
 const gate=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_rt_dlaa_stability.h');
 assert.match(r,/const bool rtDlaaStableTest=/);
 assert.match(r,/allow_subpixel_jitter\(/);
 assert.match(r,/rt_dlaa_raster_displacement_px=aligned.raster_projection_px/);
 assert.match(r,/beauty_vp=rw_raster_temporal::jitter_projection/);
 assert.match(r,/aa1_jitter_px=testAllowsJitter\?/);
 assert.match(r,/rtDlaaTest\?&aa1_jitter_px:nullptr/);
 assert.match(r,/sdkCamera.reset=true/);
 assert.match(r,/last_rt_dlaa_qa=selectedQa/);
 assert.match(r,/rtDlaaTest\?rt_dlaa_raster_displacement_px:aa1_jitter_px/);
 assert.match(r,/use_msaa,rtDlaaTest/);
 assert.match(rt,/if\(rtDlaaTest\)current_jitter_=\*rtDlaaJitter/);
 assert.match(gate,/stable_geometry/);
 assert.match(gate,/nearly_equal\(camera->current_view/);
});
test('Progressive SPP consumes native progress receipt, not unverified dispatch counter',()=>{
 const ui=read('ui/modules/rw-rt-quality/panel.js');
 const bridge=read('ui/renderer/native_managed_viewport_bridge.js');
 assert.match(ui,/createProgressiveProgress/);
 assert.match(ui,/nativeProgress.accept\(telemetry\)/);
 assert.match(ui,/invalidateProgress\(\);activeProfile=id/);
 assert.match(bridge,/stats\?\.rtProgress\?\?null/);
 assert.doesNotMatch(ui,/let latestProgressiveSpp=null/);
});
