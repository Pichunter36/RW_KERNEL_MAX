/** S20F85 HDR native preview + consolidated toolbar, source-level boundaries only. */
import {readFileSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function verifyPreview(reader=read){
 const failures=[];const check=(value,name)=>{if(!value)failures.push(name)};
 const exr=reader('src-tauri/src/render_viewer/exr.rs');
 const tm=reader('src-tauri/src/render_viewer/hdr_preview.rs');
 const hdr=reader('src-tauri/src/render_viewer/hdr_full.rs');
 const modules=reader('src-tauri/src/render_viewer/mod.rs');
 const main=reader('src-tauri/src/main.rs');
 const html=reader('ui/render-viewer.html');
 const ui=reader('ui/render_viewer/main.js');
 check(/pub\(super\) fn full_header/.test(exr)&&/mod hdr_preview;/.test(modules),'NATIVE_PREVIEW_MODULE');
 check(/MAX_PREVIEW_PIXELS:u64=1_600_000/.test(tm)&&/MAX_PREVIEW_EDGE:u32=1600/.test(tm),'BOUNDED_PREVIEW_EXTENT');
 check(/if !exr::valid_full_extent/.test(tm)&&/if found!=header/.test(tm)&&/EXR_HEADER_INVALID/.test(tm)&&/ROW_INVALID/.test(tm),'VALIDATE_EXR_BEFORE_READ');
 check(/\[3usize,2,1\]/.test(tm)&&/f32::from_le_bytes/.test(tm)&&/ACES-fitted/.test(tm),'FLOAT_EXR_ABGR_SOURCE_AND_DISPLAY_MAP');
 check(/is_finite/.test(tm)&&/clamp\(0\.0,65_536\.0\)/.test(tm),'PREVIEW_NUMERIC_SAFETY');
 check(/exposure\.exp2\(\)/.test(tm)&&/\(-8\.0\.\.=8\.0\)/.test(tm),'EXPOSURE_ONLY_ON_PREVIEW');
 check(/\#\[tauri::command\]\s*pub async fn rw_render_viewer_preview_hdr_full/.test(hdr)&&/render_viewer::hdr_full::rw_render_viewer_preview_hdr_full/.test(main),'PREVIEW_TAURI_ORIGIN');
 check(/\#\[tauri::command\]\s*pub fn rw_render_viewer_delete_hdr_full/.test(hdr)&&/render_viewer::hdr_full::rw_render_viewer_delete_hdr_full/.test(main),'HDR_DELETE_TAURI_ORIGIN');
 check(/viewer_only\(&caller\)/.test(hdr)&&/read_receipt\(&dir,&id\)/.test(hdr)&&/remove_file\(&exr\)/.test(hdr),'HDR_DELETE_OWNED_DATA_GUARD');
 check(/spawn_blocking\(move\|\|/.test(hdr)&&/encode_base64\(&rgba\)/.test(hdr),'ASYNC_PREVIEW_AND_TRANSFER');
 check(/RW_VIEWER_HDR_PREVIEW_0\.1/.test(hdr)&&/sRGB-ACES-preview-not-linear/.test(hdr),'PREVIEW_TRUTHFUL_COLOR_SPACE');
 check(/source:'HDR_FULL_FP32'/.test(ui)&&/rw_render_viewer_list_hdr_full/.test(ui)&&/hdrThumbnail\(/.test(ui),'PERSISTENT_COMBINED_HISTORY');
 check(/async function selectFrame\(id\)/.test(ui)&&!ui.includes("if(isHdr(next)&&mode!=='single'){mode='single'"),'HDR_SELECTION_PRESERVES_AB');
 check((ui.match(/await refreshHistory\(report.id\)/g)||[]).length===2&&/showHdr\(selected.hdr\)/.test(ui),'CAPTURE_OPENS_IMAGE_AND_INSPECTOR');
 check(/rw_render_viewer_preview_hdr_full/.test(ui)&&/decodeRgbaBase64/.test(ui)&&/new ImageData/.test(ui),'PREVIEW_IMAGE_DECODE');
 check(/rw_render_viewer_inspect_hdr_full/.test(ui)&&/id:selected.id,x,y/.test(ui),'PIXEL_FROM_SELECTED_EXR');
 check(/rw_render_viewer_export_hdr_full/.test(ui)&&/rw_render_viewer_delete_hdr_full/.test(ui),'HDR_EXPORT_AND_DELETE');
 check(/isHdr\(selected\)\?'rw_render_viewer_export_hdr_full'/.test(ui)||/if\(isHdr\(selected\)\)\{const path=await call\('rw_render_viewer_export_hdr_full'/.test(ui),'SAVE_AS_ORIGINAL_EXR');
 check(/id="rv-hdr-exposure"/.test(html)&&/id="rv-hdr-exposure-value"/.test(html)&&/exposureControl.addEventListener\('input'/.test(ui),'EXPOSURE_INSPECTOR_CONTROL');
 check((html.match(/id="rv-inspector-toggle"/g)||[]).length===1&&!html.includes('id="rv-scope-toggle"'),'ONE_INSPECTOR_TOGGLE');
 const groups=[...html.matchAll(/<div class="rv-group[^>]*" role="group" aria-label="([^"]+)"/g)].map(m=>m[1]);
 check(groups[0]==='Capture'&&groups.includes('Image files')&&groups.includes('Viewer panels'),'ROLE_GROUPED_TOOLBAR');
 check(html.indexOf('id="rv-hdr-full"')<html.indexOf('id="rv-assign-a"')&&
  html.indexOf('id="rv-import"')<html.indexOf('id="rv-copy"')&&html.indexOf('id="rv-copy"')<html.indexOf('id="rv-save"'),'CAPTURE_AND_FILE_GROUP_ORDER');
 check(!/new WebviewWindow|new GpuSession/.test(hdr+tm+ui),'NO_SECOND_GPU_SESSION');
 return failures;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const issues=verifyPreview();issues.forEach(e=>console.error('[FAIL]',e));
 console.log(`[${issues.length?'FAIL':'PASS'}] S20F85 HDR preview / toolbar source: ${23-issues.length}/23`);
 if(issues.length)process.exitCode=1;
}
