/** VIEW-0D3: real post-RELAX linear FP32 capture + historical RAW compatibility. */
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function verifyView0D3(reader=read){
 const errors=[];const gate=(ok,name)=>{if(!ok)errors.push(name)};
 const h=reader('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const shader=reader('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_compose.hlsl');
 const build=reader('engine/rw_kernel_gpu/backends/d3d12_raster/build_raster.bat');
 const native=reader('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
 const stage=reader('scripts/stage_rt4_native_viewport.mjs');
 const dcomp=reader('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
 const api=reader('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session_v1.h');
 const rust=reader('src-tauri/src/rw_gpu_managed_viewport.rs');
 const repo=reader('src-tauri/src/render_viewer/hdr_full.rs');
 const main=reader('src-tauri/src/main.rs');
 const html=reader('ui/render-viewer.html');const ui=reader('ui/render_viewer/main.js');
 const icons=reader('ui/render_viewer/icons.js');
 gate(/void viewerHdrBeautyExport\(/.test(shader)&&/rwReconstructionLinear\(int2\(pixel\)\)/.test(shader),'BEAUTY_USES_ACCEPTED_LINEAR_COMPOSITOR');
 gate(/viewerHdrBeautyExport[\s\S]*?OutColor\[pixel\]=float4\(sceneRadiance,1\.0f\)/.test(shader)&&
      !/void viewerHdrBeautyExport[\s\S]*?encode\(/.test(shader),'BEAUTY_PRE_TONEMAP_NOT_SDR');
 gate(/-E viewerHdrBeautyExport/.test(build)&&/rw_raster_viewer_hdr_beauty\.dxil/.test(build),'DEDICATED_DXC_ENTRYPOINT');
 gate(stage.includes("'rw_raster_viewer_hdr_beauty.dxil','rw08_shaders/rw_raster_viewer_hdr_beauty.dxil'"),'BEAUTY_DXIL_NATIVE_STAGING_REQUIRED');
 const init=reader('engine/rw_kernel_gpu/backends/rt_beauty/rt_canonical_init_policy.h');
 gate((native.match(/initialize_canonical_rt\(/g)||[]).length===3&&init.includes('rw_raster_viewer_hdr_beauty.dxil')&&init.includes('ptr(a.viewerBeauty),a.viewerBeauty.size()'),'BOTH_GPU_INIT_ROUTES');
 gate(/viewer_beauty_dxil_\.empty\(\)/.test(h)&&/VIEW0D3_BEAUTY_DXIL_MISSING/.test(h),'MISSING_DXIL_FAIL_CLOSED');
 gate(/void record_viewer_beauty\(/.test(h)&&/DXGI_FORMAT_R32G32B32A32_FLOAT/.test(h)&&
      /params\[0\]=w_;params\[1\]=h_;params\[4\]=w_;params\[5\]=h_;/.test(h),'TRUE_INTERNAL_FP32_EXPORT');
 gate(/viewer_beauty_heap_=heap;/.test(h)&&/viewer_beauty_texture_\.Reset\(\);viewer_beauty_heap_\.Reset\(\);/.test(h),'DESCRIPTOR_LIFETIME_FENCED');
 gate(/if\(beauty\)\{\s*record_viewer_beauty\(list\);/.test(h)&&/add\("beauty_hdr",viewer_beauty_texture_\.Get\(\)/.test(h),'BEAUTY_CAPTURE_GPU_ROUTING');
 gate(/else add\("physical_hdr",hdr_\.Get\(\)/.test(h),'RAW_SOURCE_UNMODIFIED');
 gate(/RW_GPU_PFC2B_CAPTURE_BEAUTY/.test(dcomp)&&/ScopedRoiEnvironment/.test(dcomp)&&
      /previous\.rbegin\(\)/.test(dcomp),'SCOPED_WORKER_ENV_RESTORED');
 gate(/rw_gpu_dcomp_session_request_hdr_beauty_v1/.test(dcomp)&&/rw_gpu_dcomp_session_request_hdr_beauty_v1/.test(api)&&
      /rw_rt5::progressive/.test(dcomp),'ADDITIVE_BEAUTY_ABI_PROGRESSIVE_ONLY');
 gate(/capture_hdr_beauty:Option<CaptureHdrFull>/.test(rust)&&
      /capture_viewer_hdr_beauty\(/.test(rust)&&/capture_viewer_hdr_kind\(app,true\)/.test(rust),'RUST_NATIVE_BRIDGE');
 gate(/#\[tauri::command\]\s*pub async fn rw_render_viewer_capture_hdr_beauty/.test(repo)&&
      /render_viewer::hdr_full::rw_render_viewer_capture_hdr_beauty/.test(main),'TAURI_MACRO_DEFINED_IN_ORIGIN');
 gate(/VIEW0D3_CAPTURE_VARIANT_MISMATCH/.test(repo)&&/HDR_CHANNEL_FILENAME_MISMATCH/.test(repo)&&
      /canonicalize/.test(repo),'NO_MISLABELED_EXR');
 gate(/FULL_INTERNAL_DXR_PROGRESSIVE_BEAUTY_HDR/.test(repo)&&
      (repo.match(/FULL_INTERNAL_DXR_PROGRESSIVE_PHYSICAL_HDR/g)||[]).length>=2,'OLD_RAW_HISTORY_COMPATIBLE');
 gate(/rw_render_viewer_list_hdr_full/.test(ui)&&/source:'HDR_FULL_FP32'/.test(ui)&&
      /isBeauty\(meta\)/.test(ui),'UNIFIED_RAW_BEAUTY_HISTORY');
 gate(/id="rv-hdr-full"/.test(html)&&/id="rv-hdr-beauty"/.test(html)&&
      /id="rv-hdr-roi"/.test(html)&&html.indexOf('id="rv-hdr-full"')<html.indexOf('id="rv-hdr-beauty"')&&
      html.indexOf('id="rv-hdr-beauty"')<html.indexOf('id="rv-hdr-roi"'),'CAPTURE_GROUP_ORDER');
 gate(/'rv-hdr-beauty':/.test(icons)&&/viewerIcon/.test(icons),'SVG_BUTTON_DEFINED');
 gate(/hdrBeautyButton\.addEventListener\('click'/.test(ui)&&
      /rw_render_viewer_capture_hdr_beauty/.test(ui)&&/await refreshHistory\(report.id\)/.test(ui),'BEAUTY_AUTO_DISPLAY_AND_EXR_HISTORY');
 gate(!/new GpuSession|new WebviewWindow/.test(ui+repo+rust),'NO_SECOND_GPU_RENDERER');
 return errors;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const problems=verifyView0D3();problems.forEach(x=>console.error('[FAIL] '+x));
 console.log(`[${problems.length?'FAIL':'PASS'}] VIEW-0D3 post-RELAX HDR Beauty source QA: ${21-problems.length}/21`);
 if(problems.length)process.exitCode=1;
}
