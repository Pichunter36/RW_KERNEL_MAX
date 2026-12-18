import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {verifyView0B2RustPath} from '../scripts/view0b2_rust_module_path_s80_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
test('S80 GPU capture is reachable through editor_adapter::managed',()=>assert.deepEqual(verifyView0B2RustPath(read),[]));
for(const [name,path,before,after,issue] of [
 ['old broken crate-root path','src-tauri/src/render_viewer/screenshot.rs','crate::rw_gpu_editor_adapter::managed::capture_viewer_gpu_sdr','crate::rw_gpu_managed_viewport::capture_viewer_gpu_sdr','S80_CALL_RESOLVES_TO_DECLARING_MODULE'],
 ['missing crate adapter declaration','src-tauri/src/main.rs','mod rw_gpu_editor_adapter;','//mod rw_gpu_editor_adapter;','S80_ADAPTER_DECLARED_IN_CRATE'],
 ['missing managed submodule','src-tauri/src/rw_gpu_editor_adapter.rs','pub(crate) mod managed;','mod managed;','S80_MANAGED_DECLARED_UNDER_ADAPTER'],
 ['unsized byte slice return','src-tauri/src/rw_gpu_managed_viewport.rs','Result<(u32,u32,Vec<u8>),String>','Result<(u32,u32,[u8]),String>','S80_SIZED_CAPTURE_SIGNATURE'],
 ['missing Tauri GPU capture command','src-tauri/src/main.rs','render_viewer::screenshot::rw_render_viewer_capture_gpu_viewport,','// render_viewer gpu capture removed,','S80_TAURI_COMMAND_REGISTERED'],
])test('S80 detects '+name,()=>{
 const original=read(path);
 assert(original.includes(before),name+': fixture missing');
 const issues=verifyView0B2RustPath(p=>p===path?original.replace(before,after):read(p));
 assert(issues.includes(issue),`${name}: ${issues}`);
});
