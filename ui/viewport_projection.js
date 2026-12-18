/** Renderer-neutral viewport projection. Coordinate system: RW +Z up.
 * Both the WebGL matrix and the Native GPU orbit DTO use the same screen
 * scale: k=min(width,height)*0.018*zoom pixels per world unit at target.
 * Perspective uses a selectable CAD-oriented lens; scale at the focus plane is invariant.
 */
export const DEFAULT_PERSPECTIVE_FOV_DEG=40;
export const PERSPECTIVE_FOV_PRESETS=Object.freeze([35,40,50,62]);
export const PERSPECTIVE_TAN_HALF_FOV=Math.tan(DEFAULT_PERSPECTIVE_FOV_DEG*Math.PI/360);
// S20F38 / AO-P1: D32 perspective Z needs a near plane tied to orbit
// distance. The previous fixed 0.01 / 100000 range lost most effective
// depth precision at the focus plane, creating high-frequency self AO.
// Keep the far clip and coordinate convention unchanged. A 1% near plane
// stays comfortably in front of the target even when zooming tightly.
export function perspectiveClipPlanes(distance){
 if(!Number.isFinite(distance)||distance<=0)throw Error('RW_VIEWPORT_PERSPECTIVE_DISTANCE_INVALID');
 const far=100000;
 const near=Math.max(0.01,Math.min(1000,distance*0.01));
 return {near,far};
}
export function perspectiveTanHalfFov(degrees=DEFAULT_PERSPECTIVE_FOV_DEG){
 if(!Number.isFinite(degrees)||degrees<25||degrees>75)
  throw Error('RW_VIEWPORT_PERSPECTIVE_FOV_INVALID');
 return Math.tan(degrees*Math.PI/360);
}
export const DEFAULT_SMOOTHING_DEGREES=24;
/** Symmetric, focus-centred orthographic depth range in millimetres. Do not
 * clip the working plane to the historical +/-500 mm when zooming out.
 * Depend on zoom and viewport size, never on orbit pitch/yaw.
 */
export function orthoDepthHalfExtent(info){
 const halfWorld=Math.max(info.w,info.h)/(2*info.k);
 return Math.min(10_000_000,Math.max(10_000,32*halfWorld));
}
const dot=(a,b)=>a[0]*b[0]+a[1]*b[1]+a[2]*b[2];
const mul=(v,s)=>v.map(x=>x*s);
const add=(a,b)=>a.map((x,i)=>x+b[i]);
const normalize=v=>{const len=Math.hypot(...v);return v.map(x=>x/Math.max(len,1e-9));};
export function computeViewportProjection({yaw,pitch,zoom,pan,width,height,projection='ortho',perspectiveFovDeg=DEFAULT_PERSPECTIVE_FOV_DEG}){
 if(!['ortho','persp'].includes(projection)||!Number.isFinite(zoom)||zoom<=0||
  !Number.isFinite(width)||!Number.isFinite(height)||width<=0||height<=0)throw Error('RW_VIEWPORT_CAMERA_INVALID');
 const tanHalfFov=perspectiveTanHalfFov(perspectiveFovDeg);
 const w=width,h=height,k=Math.min(w,h)*0.018*zoom;
 const right=[Math.cos(yaw),-Math.sin(yaw),0];
 const up=[Math.sin(yaw)*Math.sin(pitch),Math.cos(yaw)*Math.sin(pitch),Math.cos(pitch)];
 const depth=[Math.sin(yaw)*Math.cos(pitch),Math.cos(yaw)*Math.cos(pitch),-Math.sin(pitch)];
 const focus=add(mul(right,-pan[0]*w/(2*k)),mul(up,-pan[1]*h/(2*k)));
 const verticalHalfSpan=h/(2*k);
 const distance=h/(2*k*tanHalfFov);
 // `depth` points INTO the scene. The eye must be behind the focal plane.
 // Prior native code positioned the eye on +depth, i.e. the opposite side.
 const orthoHalf=orthoDepthHalfExtent({w,h,k});
 const origin=add(focus,mul(depth,-(projection==='ortho'?1.5*orthoHalf:distance)));
 const info={w,h,k,right,up,depth,projection,focus,origin,distance,verticalHalfSpan,tanHalfFov,perspectiveFovDeg};
 if(projection==='ortho') {
  const zScale=1/orthoDepthHalfExtent(info);
  return {info,matrix:[right[0]*2*k/w,up[0]*2*k/h,depth[0]*zScale,0,
   right[1]*2*k/w,up[1]*2*k/h,depth[1]*zScale,0,
   right[2]*2*k/w,up[2]*2*k/h,depth[2]*zScale,0,
   pan[0],pan[1],-zScale*dot(depth,focus),1]};
 }
 const xFactor=1/(tanHalfFov*w/h);
 const yFactor=1/tanHalfFov;
 const {near,far}=perspectiveClipPlanes(distance);
 const zFactor=(far+near)/(far-near),zBias=-2*far*near/(far-near);
 const wBase=distance-dot(focus,depth);
 return {info,matrix:[
  xFactor*right[0],yFactor*up[0],zFactor*depth[0],depth[0],
  xFactor*right[1],yFactor*up[1],zFactor*depth[1],depth[1],
  xFactor*right[2],yFactor*up[2],zFactor*depth[2],depth[2],
  -xFactor*dot(focus,right),-yFactor*dot(focus,up),zFactor*wBase+zBias,wBase]};
}
export function viewportScreenRay(info,x,y){
 const screenX=(2*x/info.w-1),screenY=(1-2*y/info.h);
 if(info.projection==='ortho'){
  return {origin:add(info.origin,add(mul(info.right,screenX*info.w/(2*info.k)),
    mul(info.up,screenY*info.h/(2*info.k)))),dir:info.depth};
 }
 const half=info.tanHalfFov;
 const vector=add(info.depth,add(mul(info.right,screenX*half*info.w/info.h),mul(info.up,screenY*half)));
 return {origin:info.origin,dir:normalize(vector)};
}
export function viewportWorldToScreen(info,p){
 const relative=p.map((v,i)=>v-info.focus[i]);
 const scale=info.projection==='ortho'?info.k:
  info.h/(2*info.tanHalfFov*(info.distance+dot(relative,info.depth)));
 return [info.w/2+dot(relative,info.right)*scale,info.h/2-dot(relative,info.up)*scale];
}
/** Native preview is pixel-budgeted but keeps the Viewport's aspect ratio. */
export function nativeViewportFrameSize(width,height,{maxWidth=640,maxHeight=480,maxPixels=307200,roundDown=false}={}){
 const w=Math.max(1,Number(width)||1),h=Math.max(1,Number(height)||1);
 const scale=Math.min(1,maxWidth/w,maxHeight/h,Math.sqrt(maxPixels/(w*h)));
 const quantize=roundDown?Math.floor:Math.round;
 return {width:Math.max(1,quantize(w*scale)),height:Math.max(1,quantize(h*scale))};
}

/** Native GPU independent interactive/quality policy: same scene and camera,
 * only the target render buffer changes. No WebGL substitution.
 * In motion stay below 307k; at rest allow up to 1080p (DPR=1 budget).
 * The GPU module will resize output resources without rebuilding AS/RTPSO.
 */
export function nativeGpuQualityFrameSize(width,height,moving=true){
 return moving?
  nativeViewportFrameSize(width,height,{maxWidth:640,maxHeight:480,maxPixels:307200}):
  nativeViewportFrameSize(width,height,{maxWidth:1920,maxHeight:1080,maxPixels:2073600});
}
