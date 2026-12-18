import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {sdrStats,imagePoint} from '../ui/render_viewer/scopes.js';
import {verifyView0D} from '../scripts/view0d1_hdr_roi_scopes_s83_source_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
test('VIEW-0D1 source: true FP32 -> EXR route and narrow module registration',()=>{
 assert.deepEqual(verifyView0D(),[]);
});
test('VIEW-0D1 SDR 2x2 region produces exact luminance histogram and center pixel',()=>{
 const raw=new Uint8ClampedArray([0,0,0,255, 255,255,255,255, 64,64,64,255, 128,128,128,255]);
 const r=sdrStats(raw,2,2,1,0,2);
 assert.deepEqual(r.center,[255,255,255,255]);assert.equal(r.count,4);
 assert.equal(r.bins.reduce((a,b)=>a+b,0),4);assert.equal(r.clipped,1);
 assert.equal(r.maximum,255);assert.equal(r.minimum,0);
 assert.equal(r.kind,'SDR_RGBA8');
});
test('VIEW-0D1 SDR ROI rejects sizes, invalid pointer and byte count',()=>{
 for(const [w,h,x,y,size] of [[2,2,2,0,2],[2,2,1,1,512],[2,2,-1,1,2],[0,2,0,0,2]]){
  assert.throws(()=>sdrStats(new Uint8ClampedArray(16),w,h,x,y,size),/VIEW0D_SDR_ROI_INVALID/);
 }
});
test('VIEW-0D1 imagePoint accounts for common canvas scale and pan',()=>{
 const view={active:()=>({width:400,height:200}),canvas:{clientWidth:800,clientHeight:400},
  currentScale:()=>1,panX:10,panY:20,mode:'single'};
 const p=imagePoint(view,410,220);
 assert.equal(p.x,200);assert.equal(p.y,100);
 assert(Math.abs(p.u-200.5/400)<1e-8);
 assert.equal(imagePoint(view,0,0),null);
});
test('VIEW-0D1 rejects fake SDR->EXR encoding path',()=>{
 const issues=verifyView0D(p=>p==='src-tauri/src/render_viewer/exr.rs'?read(p)+'\n// convert SDR PNG to exr' :read(p));
 assert(issues.includes('EXR_NOT_DERIVED_FROM_SDR'));
});
test('VIEW-0D1 blocks injected external HDR input path',()=>{
 const issues=verifyView0D(p=>p==='src-tauri/src/render_viewer/hdr_roi.rs'?read(p).replaceAll('canonicalize()','to_path_buf()'):read(p));
 assert(issues.includes('NO_ARBITRARY_SOURCE_PATH'));
});
test('VIEW-0D1 reports missing actual managed GPU ROI source',()=>{
 const issues=verifyView0D(p=>p==='src-tauri/src/render_viewer/hdr_roi.rs'?read(p).replace('crate::rw_gpu_editor_adapter::managed::rw_gpu_managed_capture_hdr_roi','crate::legacy_fake::capture_hdr_roi'):read(p));
 assert(issues.includes('PFC2D_REAL_MANAGED_GPU_ROUTE'));
});
test('VIEW-0D1 catches invalid Tauri macro registration',()=>{
 const issues=verifyView0D(p=>p==='src-tauri/src/main.rs'?read(p).replace('render_viewer::hdr_roi::rw_render_viewer_export_hdr_roi','render_viewer::rw_render_viewer_export_hdr_roi'):read(p));
 assert(issues.includes('RUST_COMMAND_SITE_rw_render_viewer_export_hdr_roi'));
});
