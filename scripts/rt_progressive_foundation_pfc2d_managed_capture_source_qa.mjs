/** PFC2D: enforce capture ownership by LIVE RW08 managed DXR, not legacy rc18.
 * Source-only checks; actual Windows MSVC / NVIDIA GPU acceptance is separate.
 */
import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(resolve(root,p),'utf8');
const x={ui:read('ui/app.js'),managed:read('ui/renderer/native_managed_viewport_bridge.js'),
 rust:read('src-tauri/src/rw_gpu_managed_viewport.rs'),main:read('src-tauri/src/main.rs'),
 cpp:read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),
 header:read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session_v1.h'),
 gpu:read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h')};
const checks=[
 ['panel truth uses managed DXR',v=>v.ui.includes('RW08 MANAGED DXR · LIVE')&&v.ui.includes("progressiveFrameState==='PRESENTED'")],
 ['panel cannot route to inactive rc18',v=>!v.ui.includes('nativeWryCompositionBridge.captureHdrRoi')&&!v.ui.includes('!nativeWryCompositionBridge?.getStatus?.().active')],
 ['captures managed scene instead of standalone',v=>v.ui.includes('rw08NativeViewportBridge.captureHdrRoi')],
 ['bridge explicitly checks real progressive present',v=>v.managed.includes('function captureHdrRoi(')&&v.managed.includes("progressiveFrameState!=='PRESENTED'")],
 ['managed Tauri command invoked',v=>v.managed.includes("invoke('rw_gpu_managed_capture_hdr_roi'")&&v.main.includes('managed::rw_gpu_managed_capture_hdr_roi')],
 ['native DLL symbol loaded optionally with typed signature',v=>v.rust.includes('type CaptureHdrRoi=unsafe extern "C"')&&v.rust.includes('GetProcAddress(lib,b"rw_gpu_dcomp_session_request_hdr_roi_v1')],
 ['UI cannot choose file path',v=>v.rust.includes('.app_local_data_dir()')&&v.rust.includes('.join("pfc2d_managed")')&&!v.managed.includes('captureDirectory')],
 ['capture request is bounded',v=>v.rust.includes('matches!(size,64|128|256)')&&v.rust.includes('RW_PFC2D_CAPTURE_INPUT_INVALID')],
 ['native session export is published',v=>v.header.includes('rw_gpu_dcomp_session_request_hdr_roi_v1')&&v.cpp.includes('rw_gpu_dcomp_session_request_hdr_roi_v1(')],
 ['capture schedules only its existing GPU worker',v=>v.cpp.includes('rw_gpu_session_request_frame_v1(h->scheduler)')&&v.cpp.includes('h->roi_request.armed=false')],
 ['scope environment only around real temporal prepare',v=>v.cpp.includes('ScopedRoiEnvironment env(*roi)')&&v.cpp.includes('rw08_host_prepare_temporal_v3')&&v.cpp.includes('~ScopedRoiEnvironment(){restore();}')],
 ['internal target maps normalized ROI',v=>v.gpu.includes('RW_GPU_PFC2B_CAPTURE_CENTER')&&v.gpu.includes('width=std::min(size,w_)')&&v.gpu.includes('height=std::min(size,h_)')],
 ['fenced completion remains canonical',v=>v.gpu.includes('pfc2_finish_capture()')&&v.gpu.includes('on_gpu_fence_completed()')],
 ['existing fixed SPP readback stays unchanged',v=>v.gpu.includes('captureSpp=converged?samples_:samples_+1u')],
 ['bounded async report response',v=>v.rust.includes('for _ in 0..200')&&v.rust.includes('RW_PFC2D_CAPTURE_TIMEOUT_OR_GPU_REPORT_MISSING')],
 ['no scene mutation/standalone bootstrap',v=>{const part=v.rust.slice(v.rust.indexOf('pub async fn rw_gpu_managed_capture_hdr_roi('),v.rust.indexOf('pub fn rw_gpu_managed_benchmark('));return !part.includes('editor_dispatch(')&&!part.includes('app.state::<Mutex<crate::editor_document')&&!part.includes('STANDALONE_RUN');}],
];
let passed=0;
for(const [name,ok]of checks){if(ok(x)){console.log('[PASS] PFC2D '+name);++passed;}else{console.error('[FAIL] PFC2D '+name);process.exitCode=1;}}
const test=spawnSync(process.execPath,['--test','tests/rw_pfc2d_managed_capture.test.mjs'],{cwd:root,encoding:'utf8'});
if(test.status!==0){console.error(test.stdout,test.stderr);process.exitCode=1;}
else{console.log('[PASS] PFC2D JS regression');++passed;}
console.log(`[PFC2D] ${passed}/${checks.length+1}`);
