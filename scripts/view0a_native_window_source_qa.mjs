/** VIEW-0A: executable source contract for native OS-window lifecycle and UI isolation. */
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const base=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(base,p),'utf8');
export function verifyView0A(read){
 const errors=[];
 const rust=read('src-tauri/src/render_viewer/window.rs');
 const main=read('src-tauri/src/main.rs');
 const html=read('ui/render-viewer.html');
 const js=read('ui/render_viewer/main.js');
 const css=read('ui/render_viewer/viewer.css');
 const app=read('ui/app.js');
 const index=read('ui/index.html');
 const capability=JSON.parse(read('src-tauri/capabilities/render-viewer.json'));
 const master=read('doc/modules/RW_KERNEL_MAX_RENDER_VIEWER_MODULE_BOUNDARY_0_1_RU.md');
 const check=(pass,code)=>{if(!pass)errors.push(code)};
 check(/WebviewWindowBuilder::new\(app,\s*VIEWER_LABEL/.test(rust),'VIEWER_MUST_BE_NATIVE_WEBVIEW_WINDOW');
 check(/WebviewUrl::App\("render-viewer.html"/.test(rust),'VIEWER_MUST_USE_APP_LOCAL_PAGE');
 check(/\.visible\(false\)/.test(rust)&&/\.min_inner_size\(760\.0,\s*480\.0\)/.test(rust),'VIEWER_HIDDEN_RESIZABLE_INIT');
 check(/pub fn rw_render_viewer_open\(caller: tauri::WebviewWindow\)/.test(rust),'VIEWER_INVOKER_MUST_BE_IDENTIFIED');
 check(/caller.label\(\) != "main"/.test(rust),'VIEWER_INVOKE_MAIN_ONLY');
 check(/VIEWER_LABEL/.test(rust)&&/get_webview_window\(VIEWER_LABEL\)/.test(rust),'VIEWER_SINGLETON_LABEL');
 check(/api.prevent_close\(\)/.test(rust)&&/window.hide\(\)/.test(rust),'VIEWER_CLOSE_MUST_HIDE');
 check(/window.destroy\(\)/.test(rust)&&/close_with_main/.test(main),'VIEWER_MAIN_CLOSED_MUST_DESTROY');
 check(/visible_on\(&monitors\)/.test(rust)&&/render-viewer-window-0.1.json/.test(rust),'VIEWER_PERSIST_AND_MONITOR_FALLBACK');
 check(/render_viewer::setup\(app\)/.test(main)&&/render_viewer::window::rw_render_viewer_open/.test(main),'VIEWER_NATIVE_SETUP_REGISTERED');
 check(/if let Err\(error\)=render_viewer::setup\(app\)/.test(main),'VIEWER_FAILURE_MUST_NOT_BLOCK_MAIN');
 check(/if window.label\(\)==render_viewer::VIEWER_LABEL/.test(main),'VIEWER_LIFECYCLE_DISPATCH');
 check(capability.windows.length===1&&capability.windows[0]==='render-viewer','VIEWER_CAPABILITY_SCOPE');
 check(capability.permissions.length===1&&capability.permissions[0]==='core:default','VIEWER_NO_PRIVILEGED_PERMISSIONS');
 check(/id="render-viewer-open"/.test(index)&&/bindRenderViewerLauncher\(viewerLaunchButton,invoke/.test(app),'VIEWER_MAIN_UI_LAUNCH');
 check(/id="rv-root"/.test(html)&&html.includes('render_viewer/main.js')&&/tokens.css/.test(html),'VIEWER_SELF_CONTAINED_HTML');
 check(/rv-image-canvas/.test(html)&&/rv-assign-a/.test(html)&&!/rw_gpu_managed_capture_hdr_roi|rc18_wry_native_frame/.test(js),'VIEWER_NO_SECOND_GPU_COMPARE_CANVAS');
 check(/id="rv-inspector-toggle"/.test(html)&&/id="rv-history-toggle"/.test(html)&&/inspectorOpen=!inspectorOpen/.test(js)&&/historyOpen=!historyOpen/.test(js),'VIEWER_FUNCTIONAL_PANELS');
 check(/grid-template-rows:38px minmax\(0,1fr\) 92px 25px/.test(css)&&/248px/.test(css),'VIEWER_APPROVED_LAYOUT');
 check(/Render Viewer/i.test(master),'VIEWER_MODULE_CONTRACT');
 return errors;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const errors=verifyView0A(read);
 errors.forEach(x=>console.error('[FAIL] '+x));
 console.log(`[${errors.length?'FAIL':'PASS'}] VIEW-0A Native Tool Window source checks: ${22-errors.length}/22`);
 if(errors.length)process.exitCode=1;
}
