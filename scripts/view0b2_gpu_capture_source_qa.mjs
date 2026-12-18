/** VIEW-0B2: one GPU-fenced native SDR capture, one managed RW08 renderer. */
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function verifyView0B2(readText=read){
 const errors=[];
 const d=readText('engine/rw_kernel_gpu/presentation/wry_dcomp/wry_dcomp_present.cpp');
 const abi=readText('engine/rw_kernel_gpu/presentation/wry_dcomp/rw_present_dcomp_abi_v1.h');
 const host=readText('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp');
 const hAbi=readText('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host_abi.h');
 const sess=readText('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const sAbi=readText('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session_v1.h');
 const rust=readText('src-tauri/src/rw_gpu_managed_viewport.rs');
 const cap=readText('src-tauri/src/render_viewer/screenshot.rs');
 const main=readText('src-tauri/src/main.rs');
 const js=readText('ui/render_viewer/main.js');
 const html=readText('ui/render-viewer.html');
 const codec=readText('ui/render_viewer/codec.js');
 const snapshots=readText('src-tauri/src/render_viewer/snapshots.rs');
 const check=(ok,id)=>{if(!ok)errors.push(id);};
 check(/RW_VIEWER_SDR_CAPTURE_ABI_V1/.test(abi)&&/sizeof\(RwViewerSdrCaptureV1\)==40/.test(abi),'VIEW0B2_TYPED_POD');
 check(/rw_present_dcomp_capture_request_v1/.test(abi)&&/rw_present_dcomp_capture_read_v1/.test(abi),'VIEW0B2_PRESENTER_ABI');
 check(/RW_PRESENT_FORMAT_RGBA8_UNORM/.test(d)&&/CopyTextureRegion\(/.test(d),'VIEW0B2_REAL_GPU_COPY');
 check(/D3D12_HEAP_TYPE_READBACK/.test(d)&&/GetCopyableFootprints/.test(d),'VIEW0B2_ROW_PITCH_READBACK');
 check(/WaitSharedProducerFence/.test(d)&&/wait_idle\(\)/.test(d),'VIEW0B2_FENCE_ORDER');
 check(/if\(capture_armed\)/.test(d)&&/if\(captured_on_this_frame\)capture_ready=true/.test(d),'VIEW0B2_ONE_SHOT_READY');
 check(/std::memcpy\(pixels\+size_t\(row\)\*stride,src\+size_t\(row\)\*pitch,stride\)/.test(d),'VIEW0B2_PITCHED_RGBA_ROWS');
 check(/catch\(const std::exception& e\)[\s\S]*?capture_staging\.Reset\(\);capture_failed=true/.test(d)&&
       /catch\(\.\.\.\)[\s\S]*?capture_staging\.Reset\(\);capture_failed=true/.test(d),'VIEW0B2_OPTIONAL_CAPTURE_NO_PRESENT_FAILURE');
 check(/rw08_host_viewer_capture_request_v1/.test(host)&&/rw08_host_viewer_capture_read_v1/.test(host)&&/rw08_host_viewer_capture_read_v1/.test(hAbi),'VIEW0B2_HOST_BRIDGE');
 check(/rw_gpu_dcomp_session_request_viewer_sdr_v1/.test(sess)&&/rw_gpu_dcomp_session_read_viewer_sdr_v1/.test(sess)&&/rw_gpu_dcomp_session_request_viewer_sdr_v1/.test(sAbi),'VIEW0B2_MANAGED_BRIDGE');
 check(/rw_gpu_session_request_frame_v1\(h->scheduler\)/.test(sess),'VIEW0B2_CONVERGED_REPUBLISH');
 check(/type ViewerRead=unsafe extern "C"/.test(rust)&&/pub const VIEWER_ABI:u32=0x0008_0502/.test(rust),'VIEW0B2_RUST_FFI_ABI');
 check(/capture_viewer_gpu_sdr/.test(rust)&&/spawn_blocking/.test(rust),'VIEW0B2_NO_SECOND_SESSION');
 check(/info.byte_count!=u64::from\(info.width\)\*u64::from\(info.height\)\*4/.test(rust),'VIEW0B2_RUST_BOUNDS');
 check(/rw_render_viewer_capture_gpu_viewport/.test(cap)&&/caller.label\(\)!="render-viewer"/.test(cap)&&/render_viewer::screenshot::rw_render_viewer_capture_gpu_viewport/.test(main),'VIEW0B2_TAURI_REGISTRATION');
 check(/GPU_VIEWPORT_SDR/.test(snapshots)&&/RW_VIEWER_GPU_SDR_0.1/.test(cap),'VIEW0B2_PROVENANCE_DISTINCT');
 check(/rw_render_viewer_capture_gpu_viewport/.test(js)&&/rw_render_viewer_capture_visible_viewport/.test(js)&&/id="rv-screen"/.test(html),'VIEW0B2_TWO_CAPTURE_ACTIONS');
 check(/RW_VIEWER_GPU_SDR_0.1/.test(codec)&&/GPU_VIEWPORT_SDR/.test(codec),'VIEW0B2_CLIENT_CONTRACT');
 check(!/new WebviewWindow|CreateStateObject\(/.test(cap+js),'VIEW0B2_NO_NEW_GPU_RENDERER');
 return errors;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const errors=verifyView0B2();for(const e of errors)console.error('[FAIL]',e);
 console.log(`[${errors.length?'FAIL':'PASS'}] VIEW-0B2 managed GPU SDR capture: ${19-errors.length}/19`);
 if(errors.length)process.exitCode=1;
}
