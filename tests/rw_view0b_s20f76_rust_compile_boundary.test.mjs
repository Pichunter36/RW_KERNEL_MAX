import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {dirname,join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {verifyView0BRustBoundary} from '../scripts/view0b_rust_compile_boundary_s76_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
const testMutation=(name,path,mutate,code)=>test(name,()=>{
 const revised=p=>p===path?mutate(read(p)):read(p);
 assert(verifyView0BRustBoundary(revised).some(x=>x.includes(code)),code);
});
test('actual module-qualified Tauri macro registration and Send-safe capture pass',()=>{
 assert.deepEqual(verifyView0BRustBoundary(read),[]);
});
testMutation('detect original S20F75 macro reexport error',
 'src-tauri/src/main.rs',s=>s.replace('render_viewer::window::rw_render_viewer_open','render_viewer::rw_render_viewer_open'),
 'VIEW0B_COMMAND_MACRO_ORIGIN_rw_render_viewer_open');
testMutation('detect missing Tauri command attribute',
 'src-tauri/src/render_viewer/snapshots.rs',s=>s.replace('#[tauri::command]\npub fn rw_render_viewer_list','pub fn rw_render_viewer_list'),
 'VIEW0B_COMMAND_MACRO_ORIGIN_rw_render_viewer_list');
testMutation('detect inaccessible command owner module',
 'src-tauri/src/render_viewer/mod.rs',s=>s.replace('pub(crate) mod screenshot;','mod screenshot;'),
 'VIEW0B_MODULE_VISIBILITY');
testMutation('detect S20F75 pointer created on UI thread',
 'src-tauri/src/render_viewer/screenshot.rs',s=>s.replace('let hwnd=native_handle.0 as usize;','let hwnd=native_handle.0 as *mut std::ffi::c_void;'),
 'VIEW0B_HWND_MUST_BE_USIZE_BEFORE_WORKER');
testMutation('detect raw pointer cast inside blocking closure',
 'src-tauri/src/render_viewer/screenshot.rs',s=>s.replace('platform::capture(hwnd,rect)','platform::capture(hwnd as *mut std::ffi::c_void,rect)'),
 'VIEW0B_WORKER_MUST_NOT_CAPTURE_RAW_HWND');
testMutation('detect loss of platform pointer reconstruction',
 'src-tauri/src/render_viewer/screenshot.rs',s=>s.replace('let hwnd=hwnd_usize as H;','let hwnd=std::ptr::null_mut();'),
 'VIEW0B_HWND_RECONSTRUCTED_INSIDE_WINDOWS_PLATFORM');
testMutation('detect duplicate command registration',
 'src-tauri/src/main.rs',s=>s.replace('render_viewer::window::rw_render_viewer_open,','render_viewer::window::rw_render_viewer_open,render_viewer::window::rw_render_viewer_open,'),
 'VIEW0B_EXACT_COMMAND_SET');
