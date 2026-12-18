/** VIEW-0B2 S20F80: compile-oriented Rust module topology and sized GPU pixels. */
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function verifyView0B2RustPath(readText=read){
 const errors=[];
 const main=readText('src-tauri/src/main.rs');
 const adapter=readText('src-tauri/src/rw_gpu_editor_adapter.rs');
 const managed=readText('src-tauri/src/rw_gpu_managed_viewport.rs');
 const screenshot=readText('src-tauri/src/render_viewer/screenshot.rs');
 const check=(ok,name)=>{if(!ok)errors.push(name);};
 check(/^\s*mod rw_gpu_editor_adapter;/m.test(main),'S80_ADAPTER_DECLARED_IN_CRATE');
 check(/#\[path\s*=\s*"rw_gpu_managed_viewport\.rs"\]\s*pub\(crate\)\s+mod managed;/.test(adapter),'S80_MANAGED_DECLARED_UNDER_ADAPTER');
 check(/pub\(crate\)\s+async\s+fn\s+capture_viewer_gpu_sdr\s*\(\s*app\s*:\s*AppHandle\s*\)\s*->\s*Result<\s*\(\s*u32\s*,\s*u32\s*,\s*Vec<u8>\s*\)\s*,\s*String\s*>/.test(managed),'S80_SIZED_CAPTURE_SIGNATURE');
 check(/crate::rw_gpu_editor_adapter::managed::capture_viewer_gpu_sdr\s*\(\s*caller\.app_handle\(\)\.clone\(\)\s*\)\.await\?/.test(screenshot),'S80_CALL_RESOLVES_TO_DECLARING_MODULE');
 check(!/crate::rw_gpu_managed_viewport::capture_viewer_gpu_sdr/.test(screenshot),'S80_NO_UNDECLARED_CRATE_ROOT');
 check(/render_viewer::screenshot::rw_render_viewer_capture_gpu_viewport/.test(main),'S80_TAURI_COMMAND_REGISTERED');
 return errors;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const errors=verifyView0B2RustPath();
 for(const e of errors)console.error('[FAIL]',e);
 console.log(`[${errors.length?'FAIL':'PASS'}] VIEW-0B2 Rust module path: ${6-errors.length}/6`);
 if(errors.length)process.exitCode=1;
}
