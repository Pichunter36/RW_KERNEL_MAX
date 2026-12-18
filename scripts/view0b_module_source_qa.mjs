/** VIEW-0B1: no cross-module GPU leaks or generated mocks, bounded capture and storage. */
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function verifyView0B(read){
 const errors=[];
 const mod=read('src-tauri/src/render_viewer/mod.rs'),cap=read('src-tauri/src/render_viewer/screenshot.rs');
 const files=read('src-tauri/src/render_viewer/snapshots.rs'),main=read('src-tauri/src/main.rs');
 const js=read('ui/render_viewer/main.js'),bridge=read('ui/render_viewer/viewport_bridge.js');
 const html=read('ui/render-viewer.html'),app=read('ui/app.js');
 const icons=read('ui/render_viewer/icons.js');
 const check=(okay,id)=>{if(!okay)errors.push(id)};
 check(/mod window;/.test(mod)&&/mod screenshot;/.test(mod)&&/mod snapshots;/.test(mod),'VIEWER_MODULE_OWNERSHIP');
 check(/mod render_viewer;/.test(main)&&!main.includes('mod view0a_window;'),'VIEWER_SINGLE_RUST_ENTRYPOINT');
 check(/render_viewer::screenshot::rw_render_viewer_capture_visible_viewport/.test(main)&&/render_viewer::snapshots::rw_render_viewer_store_png/.test(main),'VIEWER_COMMAND_REGISTRY');
 check(/\.manage\(render_viewer::ViewerCaptureState::default\(\)\)/.test(main),'VIEWER_CAPTURE_STATE_OWNED');
 const visibleCapture=cap.split('pub async fn rw_render_viewer_capture_visible_viewport')[1]?.split('// VIEW-0B2:')[0]??'';
 check(/caller\.label\(\)!="main"/.test(cap)&&/caller\.label\(\)!="render-viewer"/.test(visibleCapture),'VIEWER_CAPTURE_CALLER_GATES');
 check(/rect\.valid\(\)/.test(cap)&&/(?:canvas|surface)\.width\*(?:canvas|surface)\.height>8400000/.test(js.replace(/\s/g,'')),'VIEWER_BOUNDED_CAPTURE');
 check(/BitBlt\(/.test(cap)&&/VISIBLE_VIEWPORT_SDR_NOT_GPU_HDR/.test(cap),'VIEWER_VISIBLE_SDR_NOT_GPU');
 check(/caller\.hide\(\)/.test(cap)&&/caller\.show\(\)/.test(cap),'VIEWER_WINDOW_VISIBILITY_RESTORED');
 check(/png_base64:String/.test(files)&&/check_png\(&png,width,height\)/.test(files),'VIEWER_PNG_VALIDATE');
 check(/create_new\(true\)/.test(files)&&/app_local_data_dir\(\)/.test(files),'VIEWER_APP_LOCAL_SNAPSHOTS');
 check(/viewer_only\(&caller\)/.test(files)&&/id_valid\(&id\)/.test(files),'VIEWER_STORAGE_PERMISSIONS_AND_IDS');
 check(/frames\.truncate\(128\)/.test(files)&&/MAX_PNG/.test(files),'VIEWER_HISTORY_BOUNDS');
 check(/rw_render_viewer_capture_visible_viewport/.test(js)&&/rw_render_viewer_store_png/.test(js),'VIEWER_REAL_CAPTURE_PATH');
 check(/rw_render_viewer_load_png/.test(js)&&/rw_render_viewer_list/.test(js),'VIEWER_PERSISTENT_HISTORY');
 check(/clipboard\.write/.test(js)&&/rw_render_viewer_export_png/.test(js),'VIEWER_COPY_AND_EXPORT');
 check(/attachRenderViewerViewportBridge/.test(bridge)&&/attachRenderViewerViewportBridge\(invoke,\$\('viewport'\)\)/.test(app),'VIEWER_ISOLATED_MAIN_ATTACHMENT');
 check(/viewerIcon/.test(js)&&!js.includes('toolbar_icons.js')&&/const PATHS=Object.freeze/.test(icons),'VIEWER_ISOLATED_ICON_REGISTRY');
 check(/id="rv-history-strip"/.test(html)&&/id="rv-capture"/.test(html)&&/id="rv-import"/.test(html),'VIEWER_LAYOUT_CONTROLS');
 check(!/new WebviewWindow|new GPU|CreateStateObject/.test(js+files+cap),'VIEWER_NO_SECOND_RENDERER');
 return errors;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const errors=verifyView0B(read);for(const s of errors)console.error('[FAIL] '+s);
 console.log(`[${errors.length?'FAIL':'PASS'}] VIEW-0B1 module boundaries/source: ${18-errors.length}/18`);
 if(errors.length)process.exitCode=1;
}
