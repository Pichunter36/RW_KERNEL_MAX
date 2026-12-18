/** S20F84 VIEW-0D2 + VIEW-0B2 readback repair. Source-only Windows compile gates. */
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function verifyView0D2(readFile=read){
 const errors=[];const check=(test,id)=>{if(!test)errors.push(id)};
 const presenter=readFile('engine/rw_kernel_gpu/presentation/wry_dcomp/wry_dcomp_present.cpp');
 const presH=readFile('engine/rw_kernel_gpu/presentation/wry_dcomp/rw_present_dcomp_abi_v1.h');
 const host=readFile('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp');
 const hostH=readFile('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host_abi.h');
 const session=readFile('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const sessionH=readFile('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session_v1.h');
 const pfc=readFile('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const rust=readFile('src-tauri/src/rw_gpu_managed_viewport.rs');
 const hdr=readFile('src-tauri/src/render_viewer/hdr_full.rs');
 const exr=readFile('src-tauri/src/render_viewer/exr.rs');
 const main=readFile('src-tauri/src/main.rs');const mod=readFile('src-tauri/src/render_viewer/mod.rs');
 const html=readFile('ui/render-viewer.html'),js=readFile('ui/render_viewer/main.js');
 check(/capture_footprint\.Footprint\.RowPitch\)\*\(capture_height-1u\)/.test(presenter)&&
       /capture_allocation=required/.test(presenter)&&/end>capture_allocation/.test(presenter),'B2_EXACT_LAST_SCANLINE_MAP_RANGE');
 check(!/D3D12_RANGE read_range=\{0,SIZE_T\(capture_footprint\.Footprint\.RowPitch\)\*capture_height\}/.test(presenter),'B2_NO_PITCH_TIMES_HEIGHT');
 check([presH,hostH,sessionH].every(s=>s.includes('capture_error_v1'))&&
       [presenter,host,session].every(s=>s.includes('capture_error_v1')),'B2_NATIVE_ERROR_CHAIN');
 check(/viewer_capture_error\(id\)/.test(rust)&&/VIEW0B2_CAPTURE_READ:\{rc\}:/.test(rust),'B2_RUST_DIAGNOSTIC_PROPAGATION');
 check(/request_hdr_full_v1/.test(session)&&/request_hdr_full_v1/.test(sessionH),'D2_NATIVE_ADDITIVE_ABI');
 check(/RoiRequest[\s\S]*?bool full_hdr=false;/.test(session)&&
   /RW_GPU_PFC2B_CAPTURE_FULL_HDR/.test(session),'D2_SCOPED_WORKER_ONLY_ENV');
 check(/rw_rt5::progressive\(h->current->mode\)/.test(session)&&
   /h->current->rt_profile!=0u/.test(session),'D2_PROGRESSIVE_ONLY');
 check(/rw_gpu_session_request_frame_v1\(h->scheduler\)/.test(session),'D2_SCHEDULER_ONE_FRAME');
 check(/GetEnvironmentVariableW\(L"RW_GPU_PFC2B_CAPTURE_FULL_HDR"/.test(pfc)&&
   /const bool full=/.test(pfc)&&/uint64_t\(w_\)\*h_>8400000ull/.test(pfc),'D2_GPU_EXTENT_GUARD');
 check(/if\(full\)\{x=0u;y=0u;width=w_;height=h_;\}/.test(pfc)&&
   /if\(!full\)\{/.test(pfc)&&/add\("physical_hdr",hdr_\.Get\(\),DXGI_FORMAT_R32G32B32A32_FLOAT,4\)/.test(pfc),'D2_SINGLE_FULL_PHYSICAL_HDR_CHANNEL');
 check(/if\(pfc2_full_hdr_\)/.test(pfc)&&/FENCED_CAPTURE/.test(pfc)&&
   /viewer_full_spp/.test(pfc)&&/physical_hdr\.f32le/.test(pfc),'D2_GPU_FENCED_SOURCE');
 check(/capture_hdr_full:Option<CaptureHdrFull>/.test(rust)&&
   /pub\(crate\) async fn capture_viewer_hdr_full/.test(rust)&&/hdr_full_managed/.test(rust),'D2_NATIVE_MANAGED_ROUTE');
 check(/VIEW0D2_NATIVE_GPU_UNAVAILABLE/.test(rust)&&/SOURCE_HASH/.test(hdr.toUpperCase()),'D2_NO_FAKE_FALLBACK');
 check(/pub\(crate\) mod hdr_full;/.test(mod)&&/mod exr;/.test(mod),'D2_MODULAR_OWNERSHIP');
 for(const command of ['rw_render_viewer_capture_hdr_full','rw_render_viewer_list_hdr_full','rw_render_viewer_export_hdr_full','rw_render_viewer_inspect_hdr_full']){
  check(main.includes('render_viewer::hdr_full::'+command)&&
   new RegExp('\\#\\[tauri::command\\]\\s*pub (?:async )?fn '+command).test(hdr),'D2_TAURI_MACRO_'+command);
 }
 check(/validated_source\(/.test(hdr)&&/canonicalize\(/.test(hdr)&&
   /starts_with\(&allowed\)/.test(hdr)&&/viewer_only\(&caller\)/.test(hdr),'D2_SAFE_PATH_OWNER');
 check(/valid_full_extent/.test(exr)&&/write_full_rgba32f/.test(exr)&&
   /read_full_pixel/.test(exr)&&/\[3usize,2,1,0\]/.test(exr),'D2_EXR_FLOAT_STREAMING_AND_RANDOM_PIXEL');
 check(/id="rv-hdr-full"/.test(html)&&/id="rv-full-pixel"/.test(html)&&
   /rw_render_viewer_capture_hdr_full/.test(js)&&/rw_render_viewer_inspect_hdr_full/.test(js),'D2_UI_CAPTURE_STATS_INSPECT');
 check(!/new WebviewWindow|new GpuSession|rc18_wry_native_frame/.test(hdr+exr+js),'D2_NO_SECOND_RENDERER');
 return errors;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const errors=verifyView0D2();for(const e of errors)console.error('[FAIL]',e);
 console.log(`[${errors.length?'FAIL':'PASS'}] VIEW-0D2 HDR full / SDR Map repair source: ${23-errors.length}/23`);
 if(errors.length)process.exitCode=1;
}
