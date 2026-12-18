import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {verifyView0B2} from '../scripts/view0b2_gpu_capture_source_qa.mjs';
import {isSdrCapture} from '../ui/render_viewer/codec.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
test('VIEW-0B2 full GPU-to-Viewer bridge and no second renderer',()=>assert.deepEqual(verifyView0B2(read),[]));
test('VIEW-0B2 GPU source is distinct from screenshot and HDR',()=>{
 const good={contract:'RW_VIEWER_GPU_SDR_0.1',source:'GPU_VIEWPORT_SDR',width:128,height:128,rgbaBase64:'x'};
 assert(isSdrCapture(good));
 assert(!isSdrCapture({...good,source:'GPU_LINEAR_HDR'}));
 assert(!isSdrCapture({...good,contract:'RW_VIEWER_VISIBLE_SDR_0.1'}));
 assert(!isSdrCapture({...good,width:8192}));
});
for(const [title,path,from,to,expected] of [
 ['fails if GPU readback becomes screen read','engine/rw_kernel_gpu/presentation/wry_dcomp/wry_dcomp_present.cpp','commands->CopyTextureRegion(&dst,0,0,0,&src,nullptr);','// missing GPU copy','VIEW0B2_REAL_GPU_COPY'],
 ['fails if new readback is not fenced','engine/rw_kernel_gpu/presentation/wry_dcomp/wry_dcomp_present.cpp','if(captured_on_this_frame)capture_ready=true;','// premature capture','VIEW0B2_ONE_SHOT_READY'],
 ['fails if source is no longer distinct','src-tauri/src/render_viewer/snapshots.rs','|"GPU_VIEWPORT_SDR"','', 'VIEW0B2_PROVENANCE_DISTINCT'],
 ['fails if toolbar loses GPU action','ui/render_viewer/main.js',"call('rw_render_viewer_capture_gpu_viewport')","call('rw_render_viewer_capture_visible_viewport')",'VIEW0B2_TWO_CAPTURE_ACTIONS'],
 ['fails if Rust FFI count is unbounded','src-tauri/src/rw_gpu_managed_viewport.rs','info.byte_count!=u64::from(info.width)*u64::from(info.height)*4','false','VIEW0B2_RUST_BOUNDS'],
])test(title,()=>{
 const issues=verifyView0B2(p=>p===path?read(p).replace(from,to):read(p));
 assert(issues.includes(expected),JSON.stringify(issues));
});
