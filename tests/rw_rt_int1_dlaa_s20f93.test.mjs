import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {INTERACTIVE_QA,resolveInteractiveRequest,interactiveCaptureContext,AA_TEST_CANDIDATE} from '../ui/modules/rw-rt-quality/interactive_modes.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(resolve(root,p),'utf8');
const b='engine/rw_kernel_gpu/backends/rt_beauty/';
const host=read(b+'rt1b_shared_device.h');
const raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
const compose=read(b+'rt3c2b_compose.hlsl');

test('separate AA TEST maps to Streamline native DLAA for BOTH accepted Reconstruction modes',()=>{
 assert.equal(AA_TEST_CANDIDATE,'NVIDIA_DLAA_STATIC_COVERAGE_JITTER_GATED');
 assert.deepEqual(INTERACTIVE_QA.NVIDIA_RELAX,{OFF:154,ADAPTIVE:0,TEMPORAL:153,DLAA:169,PRIMARY:164,TEST:171});
 assert.deepEqual(INTERACTIVE_QA.NVIDIA_REBLUR,{OFF:166,ADAPTIVE:167,TEMPORAL:165,DLAA:170,PRIMARY:168,TEST:172});
 for(const [recon,qa] of [['NVIDIA_RELAX',169],['NVIDIA_REBLUR',170]]){
  const request=resolveInteractiveRequest(recon,'DLAA');
  assert.equal(request.qa,qa);
  assert.equal(request.temporal,'NVIDIA_DLAA_HISTORY');
  assert.equal(interactiveCaptureContext(request).captureTruth,'REQUESTED_NOT_FENCED');
 }
 assert.equal(resolveInteractiveRequest('NVIDIA_RELAX','TEMPORAL').qa,153);
});

test('all native boundaries accept QA169/170 and only GPU RT AA TEST routes Streamline',()=>{
 const rust=read('src-tauri/src/rw_gpu_editor_adapter.rs');
 const dcomp=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const policy=read(b+'rt_interactive_modes_policy.h');
 assert.match(rust,/rt_diagnostic_view>175/);
 assert.match(dcomp,/diagnostic_view>rw_rt_modes::kRrLastDebug/);
 assert.match(host,/transportView>rw_rt_modes::kRrLastDebug/);
 assert.match(policy,/constexpr bool dlaa\(uint32_t qa\)/);
 assert.match(raster,/rw_rt_modes::dlaa\(rtDiagnostic->diagnostic_view\)/);
 assert.match(raster,/rtDlaaTest\?beauty_hdr\.Get\(\):nullptr/);
 assert.match(raster,/if\(rtDlaaTest\)\{/);
 assert.doesNotMatch(read('ui/modules/rw-rt-quality/panel.js'),/MAIN\s*\/\s*TEST/);
});

test('native FP16 DXR HDR exported from correct live compositor, with heap owned by each pass',()=>{
 assert.match(host,/record_compose\(list\.Get\(\),draw,beauty,view,diagnosticView\)/);
 assert.match(host,/if\(rtDlaaTest\)record_rt_dlaa_hdr\(list\.Get\(\),rtDlaaHdr\)/);
 const section=host.slice(host.indexOf('void record_rt_linear_hdr('),host.indexOf('void record_rt_taa_hdr('));
 assert.match(section,/hdrHeap->GetGPUDescriptorHandleForHeapStart\(\)/);
 assert.doesNotMatch(section,/rt_taa_hdr_heap_->GetGPUDescriptorHandleForHeapStart\(\)/);
 assert.match(host,/DXGI_FORMAT_R16G16B16A16_FLOAT/);
 assert.match(host,/list->CopyResource\(rasterHdr,rt_dlaa_hdr_input_\.Get\(\)\)/);
 const shader=compose.slice(compose.indexOf('void rtAaHdrExport('),compose.indexOf('void viewerHdrBeautyExport('));
 assert.match(shader,/DebugView!=0u && DebugView!=165u && DebugView!=169u && DebugView!=170u && DebugView!=171u && DebugView!=172u/);
 assert.match(shader,/rwReconstructionLinear\(int2\(pixel\)\)/);
 const c=host.slice(host.indexOf('const uint32_t composeDebug='),host.indexOf('std::array<uint32_t,40> composeParams{}'));
 assert.match(c,/diagnosticView==rw_rt_modes::kRelaxDlaaTest/);
 assert.doesNotMatch(c,/rw_rt_modes::dlaa\(diagnosticView\)/);
 assert.match(compose,/DebugView==170u/);
});

test('RT SDK evaluates linear HDR with same frame velocity, depth, jitter; no stacked RT temporal or silent success',()=>{
 assert.match(raster,/aa1_velocity_rendered && aa1_jitter_applied/);
 assert.match(raster,/prepared_dlaa_camera->host_sequence==prepared_temporal->sequence/);
 assert.match(raster,/nvidia_streamline\.evaluate_frame\(list\.Get\(\),beauty_hdr\.Get\(\)/);
 assert.match(raster,/nvidia_dlaa_frame_output=true/);
 assert.match(raster,/RW_RT_INT1_DLAA_SDK_INPUT_GATE_REJECTED/);
 assert.match(raster,/RW_RT_INT1_DLAA_SDK_OR_PRESENT_UNAVAILABLE/);
 assert.match(host,/if\(!rtDlaaTest && !rr1dActive\)\{/);
 const lane=read(b+'rt_aa0e3_lane_policy.h');
 assert.doesNotMatch(lane,/temporal_lane\(169u\)|temporal_lane\(170u\)/);
 const rust=read('src-tauri/src/rw_pilot_session.rs');
 assert.doesNotMatch(rust,/RW_NVIDIA_DLAA_EXECUTE/);
 assert.match(raster,/nvidia_dlaa_execute=nvidia_dlaa_requested/);
 assert.doesNotMatch(rust,/RW_VS4_AA1_VELOCITY/);
 assert.doesNotMatch(rust,/RW_VS4_AA1_JITTER/);
 assert.match(host,/RW_RT_INT1_DLAA_NATIVE_EXTENT_REQUIRED/);
});

test('RELAX QA169 current-packet and REBLUR QA170 metric packet remain separated',()=>{
 const policy=read(b+'rt_int2_adaptive_primary_policy.h');
 const pack=read(b+'rt3c2b_vendor_pack.hlsl');
 assert.match(policy,/vendor_pack_qa\(169u\)==153u && vendor_pack_qa\(170u\)==170u/);
 assert.match(pack,/DiagnosticQa==170u/);
 assert.match(host,/rw_rt_modes::reblur\(diagnosticView\)/);
});
