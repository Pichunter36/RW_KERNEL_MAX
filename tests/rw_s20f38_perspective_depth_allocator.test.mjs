import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {computeViewportProjection,perspectiveClipPlanes} from '../ui/viewport_projection.js';
import {nativeViewportCameraMatrices,multiplyColumnMajor,glToD3DProjection} from '../ui/renderer/native_viewport_camera.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const source=p=>readFileSync(resolve(root,p),'utf8');
const f32=x=>Math.fround(x);
const bits=new DataView(new ArrayBuffer(4));
const next32=(value,sign)=>{
 bits.setFloat32(0,f32(value),true);
 bits.setUint32(0,bits.getUint32(0,true)+sign,true);
 return bits.getFloat32(0,true);
};
function doublePrecisionD32Step(z,near,far){
 const depth=(far/(far-near))*(1-near/z);
 const current=f32(depth);
 const reconstruct=d=>near*far/(far-d*(far-near));
 return reconstruct(next32(current,1))-reconstruct(next32(current,-1));
}
const camera=(zoom,fov=40)=>({yaw:.62,pitch:.55,zoom,pan:[.1,-.2],
 projection:'persp',perspectiveFovDeg:fov,width:946,height:550});

test('S20F38 AO: adaptive near improves native D32 focus precision without clipping target',()=>{
 for(const zoom of [.6,1,2.3,12])for(const fov of [35,40,50,62]){
  const projection=computeViewportProjection(camera(zoom,fov));
  const distance=projection.info.distance;
  const {near,far}=perspectiveClipPlanes(distance);
  assert.ok(near>=.01&&near<=distance*.011,`${zoom}/${fov} near ${near}`);
  assert.equal(far,100000);
  const oldStep=doublePrecisionD32Step(distance,.01,far);
  const newStep=doublePrecisionD32Step(distance,near,far);
  assert.ok(newStep<oldStep*.31,`${zoom}/${fov}: ${oldStep} -> ${newStep}`);
 }
});
test('S20F38 AO: invalid distances fail closed and extreme zoom is bounded',()=>{
 for(const distance of [0,-1,Infinity,NaN])
  assert.throws(()=>perspectiveClipPlanes(distance),/DISTANCE_INVALID/);
 assert.equal(perspectiveClipPlanes(.1).near,.01);
 assert.equal(perspectiveClipPlanes(1e9).near,1000);
});
test('S20F38: D3D and editor perspective VP parity stays exact across lenses',()=>{
 for(const zoom of [.6,1,2.3,12])for(const fov of [35,40,50,62]){
  const view=camera(zoom,fov);
  const c=nativeViewportCameraMatrices(view);
  const d3d=glToD3DProjection(multiplyColumnMajor(c.projection,c.view));
  for(let i=0;i<16;++i)
   assert.ok(Math.abs(d3d[i]-c.viewProjectionD3D[i])<1e-3,`${zoom}/${fov}: ${i}`);
 }
});
test('S20F38: allocator has abandoned-list recovery and device removal reason',()=>{
 const cpp=source('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
 assert.match(cpp,/bool command_list_recording=false/);
 assert.match(cpp,/HRESULT discard_abandoned_recording\(\) noexcept/);
 assert.match(cpp,/const HRESULT closed=discard_abandoned_recording\(\);/);
 assert.match(cpp,/const HRESULT removed=device->GetDeviceRemovedReason\(\);/);
 assert.match(cpp,/ResetAllocator failed HRESULT=0x%08X deviceReason=0x%08X/);
 assert.match(cpp,/session->close_recording\("RW_RT_NOOP_CLOSE_LIST"\);/);
 assert.ok((cpp.match(/session->discard_abandoned_recording\(\)/g)||[]).length>=2);
 assert.doesNotMatch(cpp,/\(void\)session->list->Close\(\);/);
});
