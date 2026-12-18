import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {resolve,dirname} from 'node:path';
import {computeViewportProjection,viewportWorldToScreen,DEFAULT_PERSPECTIVE_FOV_DEG,perspectiveTanHalfFov}
 from '../ui/viewport_projection.js';
import {nativeViewportCameraMatrices,multiplyColumnMajor,glToD3DProjection}
 from '../ui/renderer/native_viewport_camera.js';
import {createViewportToolbarState} from '../ui/renderer/viewport_toolbar_state.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const source=p=>readFileSync(resolve(root,p),'utf8');
const close=(a,b,epsilon=2e-5)=>Math.abs(a-b)<=epsilon*Math.max(1,Math.abs(a),Math.abs(b));
const fixture=(kind,fov,w=946,h=550,zoom=2.3)=>({yaw:.62,pitch:.55,zoom,pan:[.1,-.2],
 projection:kind,perspectiveFovDeg:fov,width:w,height:h});

test('RC79: 40-degree CAD perspective has a selectable bounded physical FOV',()=>{
 assert.equal(DEFAULT_PERSPECTIVE_FOV_DEG,40);
 for(const fov of [35,40,50,62]){
  const q=computeViewportProjection(fixture('persp',fov));
  assert.ok(close(q.info.tanHalfFov,perspectiveTanHalfFov(fov)));
  assert.ok(close(q.info.distance*q.info.tanHalfFov,q.info.h/(2*q.info.k)));
 }
 for(const invalid of [0,24,76,181,NaN,Infinity])
  assert.throws(()=>perspectiveTanHalfFov(invalid),/FOV_INVALID/);
});

test('RC79: D3D combined Draw matrices match factored unjittered view/projection for 4 lenses and both projections',()=>{
 for(const kind of ['ortho','persp'])for(const fov of [35,40,50,62])
  for(const [w,h,zoom] of [[946,550,.6],[1920,1080,2.3],[3840,2160,12]]){
   const camera=nativeViewportCameraMatrices(fixture(kind,fov,w,h,zoom));
   const glVP=multiplyColumnMajor(camera.projection,camera.view);
   const d3d=glToD3DProjection(glVP);
   for(let i=0;i<16;i++)assert.ok(close(d3d[i],camera.viewProjectionD3D[i]),`${kind} ${fov} ${i}`);
   const rebuilt=computeViewportProjection(fixture(kind,fov,w,h,zoom)).matrix;
   for(let i=0;i<16;i++)assert.ok(close(glVP[i],rebuilt[i]),`${kind} draw ${fov} ${i}`);
   if(kind==='ortho'){
    const p=glToD3DProjection(camera.projection);
    const near=-p[14]/p[10],far=near+1/p[10];
    assert.ok(near>0&&far>near&&close(far/near,5));
    assert.ok(close(camera.projection[14],-1.5));
   }
  }
});

test('RC79: changing FOV retains screen pixels/unit at focus and keeps orthographic image unchanged',()=>{
 for(const kind of ['ortho','persp']){
  const points=[];
  for(const fov of [35,40,50,62]){
   const {info,matrix}=computeViewportProjection(fixture(kind,fov));
   points.push({screen:viewportWorldToScreen(info,info.focus.map((x,i)=>x+info.right[i]*3)),matrix});
  }
  for(const p of points)assert.ok(close(p.screen[0],points[0].screen[0])&&close(p.screen[1],points[0].screen[1]));
  if(kind==='ortho')for(let i=0;i<16;i++)for(const p of points)assert.ok(close(p.matrix[i],points[0].matrix[i]));
 }
});

test('RC79: toolbar FOV cycles the existing viewport camera, does not create document state',()=>{
 let fov=40;
 const actions={setSnap(){},setCadSelectionMode(){},setSpace(){},getProjection:()=> 'persp',
  getPerspectiveFov:()=>fov,setPerspectiveFov:x=>{fov=x;}};
 const toolbar=createViewportToolbarState({getStatus:()=>({active:false,kind:'NULL'}),
  setNativeMode(){},setNativeGridVisible(){},interaction:actions});
 assert.equal(toolbar.snapshot().perspectiveFovDeg,40);
 toolbar.setPerspectiveFov(35);assert.equal(fov,35);
 assert.throws(()=>toolbar.setPerspectiveFov(24),/FOV_INVALID/);
});

test('RC79: Streamline accepts calibrated orthographic camera path and no longer forces Perspective UI',()=>{
 const nvidia=source('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_nvidia_streamline.h');
 const raster=source('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
 const camera=source('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_nvidia_camera.h');
 assert.match(camera,/sdk_orthographic=true/);
 assert.match(camera,/near_plane>0.f/);
 assert.match(nvidia,/constants\.orthographicProjection=camera\.sdk_orthographic/);
 assert.match(raster,/sdk_supported_projection\(\)/);
 assert.doesNotMatch(source('ui/lighting_panel.js'),/Switch to Perspective for DLAA/);
});
