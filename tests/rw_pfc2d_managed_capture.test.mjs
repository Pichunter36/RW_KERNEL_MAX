import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {pfc2cPointFromViewport} from '../ui/renderer/pfc2c_diagnostic_capture.js';
const source=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
test('viewport ROI picks normalized coordinates and rejects outside',()=>{
 assert.deepEqual(pfc2cPointFromViewport({clientX:300,clientY:200},{left:100,top:100,width:400,height:200,right:500,bottom:300}),{u:.5,v:.5});
 assert.throws(()=>pfc2cPointFromViewport({clientX:600,clientY:200},{left:100,top:100,width:400,height:200,right:500,bottom:300}),/POINT_INVALID/);
});
test('source switch: current managed viewer drives panel status and command',()=>{
 const ui=source('ui/app.js'),managed=source('ui/renderer/native_managed_viewport_bridge.js');
 assert.match(ui,/RW08 MANAGED DXR · LIVE/);
 assert.match(ui,/rw08NativeViewportBridge\.captureHdrRoi/);
 assert.doesNotMatch(ui,/nativeWryCompositionBridge\.captureHdrRoi/);
 assert.match(managed,/rw_gpu_managed_capture_hdr_roi/);
 assert.match(managed,/progressiveFrameState!=='PRESENTED'/);
});
test('native request uses existing RW08 renderer, no new scene or legacy native frame',()=>{
 const cpp=source('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const rust=source('src-tauri/src/rw_gpu_managed_viewport.rs');
 const capture=rust.slice(rust.indexOf('pub async fn rw_gpu_managed_capture_hdr_roi'),rust.indexOf('pub fn rw_gpu_managed_benchmark'));
 assert.match(cpp,/rw_gpu_session_request_frame_v1\(h->scheduler\)/);
 assert.match(cpp,/ScopedRoiEnvironment env\(\*roi\)/);
 assert.match(cpp,/~ScopedRoiEnvironment\(\)\{restore\(\);\}/);
 assert.match(capture,/app_local_data_dir/);
 assert.doesNotMatch(capture,/editor_dispatch\(|rc18_wry_native_frame|app\.state::<Mutex<crate::editor_document/);
 assert.match(capture,/spawn_blocking/);
});
test('PFC2D capture respects real internal target and existing post-fence completion',()=>{
 const cpp=source('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 assert.match(cpp,/GetEnvironmentVariableW\(L"RW_GPU_PFC2B_CAPTURE_CENTER"/);
 assert.match(cpp,/width=std::min\(size,w_\)/);
 assert.match(cpp,/height=std::min\(size,h_\)/);
 assert.match(cpp,/pfc2_finish_capture\(\)/);
 assert.match(cpp,/captureSpp=converged\?samples_:samples_\+1u/);
});
