/** Renderer-neutral camera matrices for RW08. Right-handed Z-up world,
 * WebGL NDC → D3D depth [0,1] only at the provider transport boundary.
 * All pixel arithmetic uses clientWidth/clientHeight from the same viewport.
 */
import {computeViewportProjection,orthoDepthHalfExtent,perspectiveClipPlanes} from '../viewport_projection.js';
import {RENDER_CONTRACT,assertViewportState} from './render_contracts.generated.js';
const dot=(a,b)=>a.reduce((s,v,i)=>s+v*b[i],0);
export function multiplyColumnMajor(A,B){
 const out=new Array(16).fill(0);
 for(let c=0;c<4;c++)for(let row=0;row<4;row++)
  for(let k=0;k<4;k++)out[4*c+row]+=A[4*k+row]*B[4*c+k];
 return out;
}
export function glToD3DProjection(clip){
 const out=[...clip];for(let c=0;c<4;c++)out[4*c+2]=.5*(clip[4*c+2]+clip[4*c+3]);
 return out;
}
export function nativeViewportCameraMatrices(view){
 const {matrix,info}=computeViewportProjection(view);
 const {right,up,depth,focus,k,w,h}=info;
 const eye=info.origin;
 const v=[right[0],up[0],depth[0],0,
          right[1],up[1],depth[1],0,
          right[2],up[2],depth[2],0,
          -dot(right,eye),-dot(up,eye),-dot(depth,eye),1];
 let p;
 if(info.projection==='ortho'){
  const zScale=1/orthoDepthHalfExtent(info);
  // Same orthographic Draw VP as before, but with a physical near/far
  // interval entirely in FRONT of the camera.  H=half depth extent,
  // eye=focus-1.5*H*depth, near=0.5*H, far=2.5*H.
  // The GL z-bias -1.5 cancels the moved eye exactly.
  p=[2*k/w,0,0,0, 0,2*k/h,0,0, 0,0,zScale,0,
    0,0,-1.5,1];
 }else{
  const tan=info.tanHalfFov,x=1/(tan*w/h),y=1/tan;
  const {near,far}=perspectiveClipPlanes(info.distance);
  const z=(far+near)/(far-near),bias=-2*far*near/(far-near);
  p=[x,0,0,0, 0,y,0,0, 0,0,z,1, 0,0,bias,0];
 }
 const rebuilt=multiplyColumnMajor(p,v);
 // Regression/contract assertion: projection has exactly one source of truth.
 for(let i=0;i<16;i++)if(Math.abs(rebuilt[i]-matrix[i])>1e-4*Math.max(1,Math.abs(matrix[i])))
  throw Error('RW08_I5_CAMERA_PROJECTION_PARITY_FAILED');
 return {view:v,projection:p,viewProjectionD3D:glToD3DProjection(matrix),info};
}
export function nativeViewportState(host,viewport,epoch,{deviceScale=1,viewportId='main'}={}){
 const rect=host.getBoundingClientRect();
 const dpr=Number(deviceScale);
 if(!Number.isFinite(dpr)||dpr<=0||dpr>4||!Number.isFinite(rect.width)||rect.width<1||
    !Number.isFinite(rect.height)||rect.height<1)throw Error('RW08_I5_VIEWPORT_NOT_PRESENTABLE');
 const cssWidth=Math.max(1,host.clientWidth||rect.width),cssHeight=Math.max(1,host.clientHeight||rect.height);
 const camera=nativeViewportCameraMatrices({...viewport.getView(),width:cssWidth,height:cssHeight});
 const state={contract:RENDER_CONTRACT,viewportId,epoch,
  rect:{x:Math.round(rect.left*dpr),y:Math.round(rect.top*dpr),
    width:Math.round(rect.width*dpr),height:Math.round(rect.height*dpr)},
  dpr,camera:{kind:camera.info.projection==='persp'?'perspective':'ortho',view:camera.view,
    projection:camera.projection,viewProjectionD3D:camera.viewProjectionD3D},
  frame:{units:'mm',handedness:'RH',up:'Z'}};
 return assertViewportState(state);
}
