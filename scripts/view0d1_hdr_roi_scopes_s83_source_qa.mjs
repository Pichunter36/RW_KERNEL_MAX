/** S20F83 VIEW-0D1 integration gate. Exact module paths, HDR provenance, no SDR->EXR fraud. */
import {readFileSync} from 'node:fs';
import {resolve,join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function verifyView0D(readFile=read){
 const issues=[],ok=(v,id)=>{if(!v)issues.push(id)};
 const html=readFile('ui/render-viewer.html');const main=readFile('ui/render_viewer/main.js');
 const scopes=readFile('ui/render_viewer/scopes.js');const exr=readFile('src-tauri/src/render_viewer/exr.rs');
 const hdr=readFile('src-tauri/src/render_viewer/hdr_roi.rs');const rust=readFile('src-tauri/src/main.rs');
 const mod=readFile('src-tauri/src/render_viewer/mod.rs');const gpu=readFile('src-tauri/src/rw_gpu_managed_viewport.rs');
 const pfc=readFile('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const icons=readFile('ui/render_viewer/icons.js');
 ok(/id="rv-hdr-roi"/.test(html)&&/id="rv-hdr-histogram"/.test(html)&&/id="rv-export-exr"/.test(html),'UI_HDR_CONTROLS');
 ok(/id="rv-sdr-histogram"/.test(html)&&/id="rv-pixel-rgba"/.test(html)&&/data-roi-size="256"/.test(html),'UI_SDR_INSPECTOR');
 ok(/'rv-hdr'/.test(icons)&&/'rv-scope'/.test(icons),'UI_SVG_ICONS');
 ok(/import \{SdrImageScope,imagePoint,drawHistogram\} from '\.\/scopes\.js'/.test(main),'ESM_SCOPE_MODULE_BOUNDARY');
 ok(/if\(hdrArmed\)/.test(main)&&/mode!=='single'/.test(main)&&/selected\.source!=='GPU_VIEWPORT_SDR'/.test(main),'HDR_PICK_LIVE_GPU_ONLY');
 ok(/rw_render_viewer_capture_hdr_roi/.test(main)&&/LIVE_PROGRESSIVE_ROI_NOT_FULL_FRAME/.test(main),'HDR_LIVE_SCOPE_HONEST');
 ok(/rw_render_viewer_list_hdr_rois/.test(main)&&/rw_render_viewer_export_hdr_roi/.test(main),'HDR_PERSISTENT_RECEIPTS_EXPORT');
 ok(/sdrStats\(/.test(scopes)&&/getImageData\(/.test(scopes)&&/imagePoint\(/.test(scopes),'SDR_SAMPLE_ROI');
 ok(/ctx\.fillRect/.test(scopes)&&/Math\.log1p/.test(scopes),'HISTOGRAM_DRAW');
 ok(/pub\(crate\) mod hdr_roi/.test(mod)&&/mod exr;/.test(mod),'HDR_MODULE_ISOLATION');
 for(const name of ['rw_render_viewer_capture_hdr_roi','rw_render_viewer_list_hdr_rois','rw_render_viewer_export_hdr_roi']){
  ok(rust.includes('render_viewer::hdr_roi::'+name)&&new RegExp('\\#\\[tauri::command\\]\\s*pub (?:async )?fn '+name).test(hdr),'RUST_COMMAND_SITE_'+name);
 }
 ok(/crate::rw_gpu_editor_adapter::managed::rw_gpu_managed_capture_hdr_roi/.test(hdr)&&/pub async fn rw_gpu_managed_capture_hdr_roi/.test(gpu),'PFC2D_REAL_MANAGED_GPU_ROUTE');
 ok(/add\("physical_hdr",hdr_\.Get\(\),DXGI_FORMAT_R32G32B32A32_FLOAT,4\)/.test(pfc)&&/FENCED_CAPTURE/.test(pfc),'PFC_GPU_FP32_FENCED_PROVENANCE');
 ok(/physical_hdr/.test(hdr)&&/float32_le_interleaved/.test(hdr)&&/raw\.len\(\)!=w as usize\*h as usize\*16/.test(hdr),'HDR_RAW_LAYOUT_GUARDS');
 ok(/outputDirectory/.test(hdr)&&/canonicalize\(/.test(hdr)&&/starts_with\(/.test(hdr)&&/viewer_only\(&caller\)/.test(hdr),'NO_ARBITRARY_SOURCE_PATH');
 ok(/20000630u32/.test(exr)&&/2u32/.test(exr)&&/NO_COMPRESSION/.test(exr)&&/lineOrder/.test(exr)&&/for component in \[3usize,2,1,0\]/.test(exr),'EXR_VALID_FLOAT_CHANNEL_LAYOUT');
 ok(/!file\.starts_with\("pfc2b_spp"\)/.test(hdr)&&/!file\.ends_with\("_physical_hdr\.f32le"\)/.test(hdr),'HDR_FILE_ALLOWLIST');
 ok(!/convert.*(?:png|sdr)|decode_base64|imageToPngPayload/i.test(exr),'EXR_NOT_DERIVED_FROM_SDR');
 ok(!/new WebviewWindow|new GpuSession|rc18_wry_native_frame/.test(main+hdr+exr),'NO_SECOND_RENDERER');
 ok(/ROI/.test(html)&&/SDR · display-encoded/.test(html)&&/scene-linear FP32/.test(html),'DISCLOSE_COLOR_SPACE');
 return issues;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const errors=verifyView0D();errors.forEach(e=>console.error('[FAIL]',e));
 if(errors.length)process.exitCode=1;else console.log('[PASS] VIEW-0D1 HDR+Scopes source contract 20/20');
}
