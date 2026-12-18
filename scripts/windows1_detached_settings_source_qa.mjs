/** WINDOWS-1 native detached settings + one-authority mirror source gate. */
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function verifyWindows1(read){
 const errors=[];
 const check=(ok,id)=>{if(!ok)errors.push(id)};
 const rust=read('src-tauri/src/viewport_settings/mod.rs');
 const main=read('src-tauri/src/main.rs');
 const host=read('ui/viewport_settings/host.js');
 const remote=read('ui/viewport_settings/window.js');
 const app=read('ui/app.js');
 const html=read('ui/viewport-settings.html');
 const css=read('ui/viewport_settings/window.css');
 const cap=JSON.parse(read('src-tauri/capabilities/viewport-settings.json'));
 const defaultCap=JSON.parse(read('src-tauri/capabilities/default.json'));
 check(/SETTINGS_LABEL: &str = "viewport-settings"/.test(rust)&&/WebviewWindowBuilder::new\(app,SETTINGS_LABEL/.test(rust),'WINDOWS1_NATIVE_ISOLATED_WINDOW');
 check(/WebviewUrl::App\("viewport-settings.html"/.test(rust),'WINDOWS1_LOCAL_HTML');
 check(/\.visible\(false\)/.test(rust)&&/\.min_inner_size\(340\.0,480\.0\)/.test(rust),'WINDOWS1_HIDDEN_INIT');
 check(/visible_on\(&monitors\)/.test(rust)&&/viewport-settings-window-0\.1\.json/.test(rust),'WINDOWS1_GEOMETRY_RESTORE');
 check(/pub fn rw_viewport_settings_open\(caller:tauri::WebviewWindow\)/.test(rust)&&/caller.label\(\)!="main"/.test(rust),'WINDOWS1_MAIN_ONLY_NATIVE_COMMAND');
 check(/api.prevent_close\(\)/.test(rust)&&/window.hide\(\)/.test(rust)&&/pub fn close_with_main/.test(rust),'WINDOWS1_LIFECYCLE');
 check(/mod viewport_settings;/.test(main)&&/viewport_settings::setup\(app\)/.test(main)&&/viewport_settings::rw_viewport_settings_open/.test(main),'WINDOWS1_REGISTERED');
 check(/viewport_settings::handle_event\(window,event\)/.test(main)&&/viewport_settings::close_with_main\(window.app_handle\(\)\)/.test(main),'WINDOWS1_EVENTS_REGISTERED');
 check(cap.windows.length===1&&cap.windows[0]==='viewport-settings'&&!cap.permissions.some(p=>p.includes('fs:')||p.includes('shell:')),'WINDOWS1_NARROW_CAPABILITY');
 check(['core:event:allow-listen','core:event:allow-emit-to'].every(p=>cap.permissions.includes(p)&&defaultCap.permissions.includes(p)),'WINDOWS1_EVENT_PERMISSION');
 check(/snapshotControls\(element,revision\)/.test(host)&&/cloneNode\(true\)/.test(host),'WINDOWS1_ONE_PANEL_DOM_MIRROR');
 check(/applyRemoteControl\(controls,payload\)/.test(host)&&/control\.click\(\)/.test(host)&&/dispatchEvent\(new Event/.test(host),'WINDOWS1_EVENT_PROXY');
 check(/e\.payload\.revision!==revision/.test(host)&&/controls\.get\(payload\.id\)/.test(host),'WINDOWS1_STALE_INPUT_REJECTED');
 check(/emitTo\(VIEWPORT_SETTINGS_LABEL,STATE_EVENT/.test(host)&&/emitTo\('main',name,payload\)/.test(remote),'WINDOWS1_TARGETED_EVENTS');
 check(/dragging=true/.test(remote)&&/queued=state/.test(remote)&&/window\.addEventListener\('pointerup',endDrag\)/.test(remote),'WINDOWS1_SLIDER_DRAG_STABLE');
 check(/viewportSettingsHost=createViewportSettingsHost/.test(app)&&/panel:lightingPanel\.element/.test(app),'WINDOWS1_MAIN_AUTHORITY');
 check(/onDock:\(\)=>lightingWindow\.show\(\)/.test(app)&&/rw_viewport_settings_hide/.test(rust),'WINDOWS1_DOCK_FALLBACK');
 check(/if\(!viewportSettingsHost\)\{if\(toggle\)lightingWindow\.toggle\(\);else lightingWindow\.show\(\);return\}/.test(app),'WINDOWS1_LEGACY_FALLBACK');
 check(/id="vps-panel"/.test(html)&&/viewport_settings\/window\.js/.test(html)&&/tokens\.css/.test(html),'WINDOWS1_INDEPENDENT_UI');
 check(/export const VIEWPORT_SETTINGS_LABEL/.test(host)&&/import \{VIEWPORT_SETTINGS_LABEL\} from '.\/host\.js';/.test(remote),'WINDOWS1_NAMED_ESM_MODULE_LINK');
 check(/#vps-root/.test(css)&&/rw-visual-settings/.test(css)&&/var\(--rw-panel\)/.test(css),'WINDOWS1_QUIET_CAD_THEME');
 check(!/createNativeBeautyWorkspace|createRw08NativeViewportBridge|rw_gpu_managed_capture|new GPUDevice/.test(host+remote+rust),'WINDOWS1_NO_SECOND_RENDERER');
 check(read('doc/current/BUILD.md').includes('WINDOWS-1'),'WINDOWS1_DOCUMENTED');
 return errors;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const failures=verifyWindows1(read);
 for(const err of failures)console.error('[FAIL]',err);
 console.log(`[${failures.length?'FAIL':'PASS'}] WINDOWS-1 source gate: ${22-failures.length}/22`);
 if(failures.length)process.exitCode=1;
}
