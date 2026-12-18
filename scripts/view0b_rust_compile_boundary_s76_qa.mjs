/**
 * S20F76: protect against two Windows Cargo compile regressions:
 * 1. Tauri #[command] companion macros are generated in the defining submodule;
 *    re-exported functions cannot be passed to tauri::generate_handler!.
 * 2. Raw HWND pointers are !Send; a blocking task may only capture a usize.
 * This is a source-level gate, NOT a substitute for a real Windows Cargo build.
 */
import {readFileSync} from 'node:fs';
import {dirname,join,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
const routes=Object.freeze({
 rw_render_viewer_open:'window',
 rw_render_viewer_set_viewport_rect:'screenshot',
 rw_render_viewer_capture_visible_viewport:'screenshot',
 rw_render_viewer_capture_gpu_viewport:'screenshot',
 rw_render_viewer_store_png:'snapshots',
 rw_render_viewer_list:'snapshots',
 rw_render_viewer_load_png:'snapshots',
 rw_render_viewer_export_png:'snapshots',
 rw_render_viewer_delete:'snapshots',
 rw_render_viewer_capture_hdr_roi:'hdr_roi',
 rw_render_viewer_list_hdr_rois:'hdr_roi',
 rw_render_viewer_export_hdr_roi:'hdr_roi',
 rw_render_viewer_capture_hdr_full:'hdr_full',
 rw_render_viewer_capture_hdr_beauty:'hdr_full',
 rw_render_viewer_final_render:'hdr_full',
 rw_render_viewer_final_status:'hdr_full',
 rw_render_viewer_final_cancel:'hdr_full',
 rw_render_viewer_final_live:'hdr_full',
 rw_render_viewer_list_hdr_full:'hdr_full',
 rw_render_viewer_export_hdr_full:'hdr_full',
 rw_render_viewer_inspect_hdr_full:'hdr_full',
 rw_render_viewer_preview_hdr_full:'hdr_full',
 rw_render_viewer_delete_hdr_full:'hdr_full',
});
export function verifyView0BRustBoundary(read){
 const errors=[];
 const guard=(pass,id)=>{if(!pass)errors.push(id)};
 const mod=read('src-tauri/src/render_viewer/mod.rs');
 const main=read('src-tauri/src/main.rs');
 const shot=read('src-tauri/src/render_viewer/screenshot.rs');
 guard(['window','screenshot','snapshots','hdr_roi','hdr_full'].every(m=>new RegExp(`\\bpub\\(crate\\) mod ${m};`).test(mod)),'VIEW0B_MODULE_VISIBILITY');
 const direct=main.match(/\.invoke_handler\(tauri::generate_handler!\[([\s\S]*?)\]\)/);
 // S152: the same shared command list now accepts native-only additions.
 const shared=main.match(/macro_rules! commands \{[^\n]*tauri::generate_handler!\[([\s\S]*?)\] \}; \}/);
 const matched=direct??(main.includes('.invoke_handler(commands)')&&main.includes('let commands: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = commands!();')?shared:null);
 guard(Boolean(matched),'VIEW0B_TAURI_COMMAND_REGISTRATION_EXISTS');
 const handler=matched?.[1]??'';
 const commandNames=new Set(Object.keys(routes));
 const references=[...handler.matchAll(/render_viewer::(?:[a-z_]+::)?(rw_render_viewer_[a-z_]+)/g)];
 guard(references.length===commandNames.size &&
    references.every(m=>commandNames.has(m[1])) &&
    new Set(references.map(m=>m[1])).size===commandNames.size,'VIEW0B_EXACT_COMMAND_SET');
 for(const [name,owner] of Object.entries(routes)){
   const def=read(`src-tauri/src/render_viewer/${owner}.rs`);
   // Both the entry in generate_handler! and the command macro definition must match.
   const invoke=new RegExp(`\\brender_viewer::${owner}::${name}\\b`);
   const macro=new RegExp(`#\\[tauri::command\\]\\s*pub\\s+(?:async\\s+)?fn\\s+${name}\\s*\\(`);
   guard(invoke.test(handler)&&macro.test(def),`VIEW0B_COMMAND_MACRO_ORIGIN_${name}`);
   guard(!new RegExp(`\\bpub use (?:window|screenshot|snapshots|hdr_roi|hdr_full)::[^;]*\\b${name}\\b`).test(mod),
     `VIEW0B_COMMAND_NOT_REEXPORTED_${name}`);
 }
 guard(/let hwnd\s*=\s*native_handle\.0 as usize\s*;/.test(shot),
   'VIEW0B_HWND_MUST_BE_USIZE_BEFORE_WORKER');
 const blocking=shot.match(/spawn_blocking\(move\s*\|\|\s*\{([\s\S]*?)\}\)/)?.[1]??'';
 guard(Boolean(blocking) && /platform::capture\(hwnd,\s*rect\)/.test(blocking) &&
   !/native_handle|\*mut|\*const|\.0 as|as \*mut|as \*const/.test(blocking),
   'VIEW0B_WORKER_MUST_NOT_CAPTURE_RAW_HWND');
 guard(/pub fn capture\(hwnd_usize:usize,rect:ViewportRect\)/.test(shot) &&
   /let hwnd\s*=\s*hwnd_usize as H;/.test(shot),
   'VIEW0B_HWND_RECONSTRUCTED_INSIDE_WINDOWS_PLATFORM');
 return errors;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const errors=verifyView0BRustBoundary(read);
 for(const error of errors)console.error('[FAIL] '+error);
 console.log(`[${errors.length?'FAIL':'PASS'}] VIEW0B S20F76 Rust compiler boundary: ${36-errors.length}/36`);
 if(errors.length)process.exitCode=1;
}
