/** VIEW-0C: A/B interaction + snapshot deletion source/ABI acceptance. */
import {readFileSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function verifyView0C(reader=read){
 const issues=[],check=(ok,id)=>{if(!ok)issues.push(id)};
 const main=reader('ui/render_viewer/main.js'),compare=reader('ui/render_viewer/compare.js');
 const html=reader('ui/render-viewer.html'),css=reader('ui/render_viewer/viewer.css');
 const snapshots=reader('src-tauri/src/render_viewer/snapshots.rs');
 const deleteFn=snapshots.split('pub fn rw_render_viewer_delete(')[1]?.split('#[tauri::command]')[0]??'';
 const rustMain=reader('src-tauri/src/main.rs');
 const icons=reader('ui/render_viewer/icons.js');
 check(/import \{RenderCompareCanvas,matchingResolution\} from '\.\/compare\.js'/.test(main)&&
  /new RenderCompareCanvas\(canvas\)/.test(main),'VIEW0C_COMPARE_MODULE_BOUNDARY');
 check(/MODES=Object\.freeze\(\['single','wipe','split','blink','overlay','difference'\]\)/.test(compare),'VIEW0C_COMPARISON_MODES');
 check(/globalCompositeOperation='difference'/.test(compare)&&/globalAlpha=0\.5/.test(compare)&&
  /this\.mode==='split'/.test(compare)&&/this\.mode==='wipe'/.test(compare),'VIEW0C_COMPOSITION_PATHS');
 check(/if\(e\.button===1&&this\.active\(\)\)/.test(compare)&&/this\.panX\+=/.test(compare)&&/setPointerCapture/.test(compare),'VIEW0C_MMB_PAN');
 check(/addEventListener\('wheel'/.test(compare)&&/e\.preventDefault\(\)/.test(compare)&&
  /this\.panX=.*after\/before/.test(compare)&&/zoomForWheel/.test(compare),'VIEW0C_CURSOR_ZOOM');
 check(/this\.blinkTimer=setInterval/.test(compare)&&/clearInterval\(this\.blinkTimer\)/.test(compare), 'VIEW0C_BLINK_TIMER_LIFECYCLE');
 check(/matchingResolution\(frame\(pairA\),frame\(pairB\)\)/.test(main)&&
  /COMPARE · A\/B NEED MATCHING RESOLUTION/.test(main),'VIEW0C_PIXEL_COMPATIBILITY_GUARD');
 check(/id="rv-image-canvas"/.test(html)&&/id="rv-assign-a"/.test(html)&&/id="rv-assign-b"/.test(html), 'VIEW0C_CANVAS_A_B_UI');
 for(const id of ['rv-wipe','view-split','rv-blink','rv-overlay','rv-diff'])
  check(html.includes(`data-icon="${id}"`)&&icons.includes(`'${id}'`),'VIEW0C_TOOLBAR_ICON_'+id);
 check(/addEventListener\('contextmenu'/.test(main)&&/id="rv-thumb-menu"/.test(html)&&
  /data-action="delete"/.test(html)&&/data-action="copy"/.test(html)&&/data-action="save"/.test(html),'VIEW0C_THUMB_CONTEXT_MENU');
 check(/id="rv-delete-confirm"/.test(html)&&/id="rv-confirm-delete"/.test(html)&&
  /id="rv-cancel-delete"/.test(html)&&/await call\(isHdr\(frame\(id\)\)\?'rw_render_viewer_delete_hdr_full':'rw_render_viewer_delete',\{id\}\)/.test(main),'VIEW0C_DELETE_WITH_CONFIRMATION');
 check(/if\(pairA===id\)pairA=null;if\(pairB===id\)pairB=null/.test(main)&&
  /await refreshHistory\(next\)/.test(main),'VIEW0C_DELETED_PAIR_RECONCILE');
 check(/pub fn rw_render_viewer_delete\(caller:WebviewWindow,id:String\)->Result<\(\),String>/.test(snapshots)&&
  /viewer_only\(&caller\)/.test(deleteFn)&&/if !id_valid\(&id\)/.test(deleteFn),'VIEW0C_DELETE_COMMAND_GUARD');
 check(/meta\.id!=id/.test(deleteFn)&&/std::fs::remove_file\(&image\)/.test(deleteFn)&&
  /std::fs::remove_file\(&meta_path\)/.test(deleteFn)&&!/remove_dir_all/.test(snapshots),'VIEW0C_DELETE_BOUNDED_FILES');
 check(/render_viewer::snapshots::rw_render_viewer_delete/.test(rustMain)&&
  /\#\[tauri::command\]\s*pub fn rw_render_viewer_delete/.test(snapshots),'VIEW0C_TAURI_COMMAND_MACRO_ORIGIN');
 check(/VIEWER_COMPARISON_SDR/.test(snapshots)&&/storeCanvas\(surface,'VIEWER_COMPARISON_SDR'/.test(main),'VIEW0C_COMPARED_PNG_TYPED');
 check(/\.rv-thumb-menu\[hidden\]/.test(css)&&/\.rv-image-canvas/.test(css),'VIEW0C_QUIET_CAD_STYLE');
 check(!/rc18_wry_native_frame|rw_gpu_managed_capture_hdr_roi|new WebviewWindow/.test(main+compare),'VIEW0C_NO_SECOND_RENDERER');
 return issues;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const issues=verifyView0C();issues.forEach(i=>console.error('[FAIL]',i));
 console.log(`[${issues.length?'FAIL':'PASS'}] VIEW-0C compare+context/delete source: ${issues.length?'FAIL':'PASS'}`);
 if(issues.length)process.exitCode=1;
}
