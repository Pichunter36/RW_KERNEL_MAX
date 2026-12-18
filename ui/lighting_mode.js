/** VS2-L2B: camera-relative studio lamps and independent world-locked HDRI.
 * Analytic directions are resolved from the active viewport camera frame.
 * Never persist camera-space directions as world-space authored geometry.
 */
export const LIGHTING_MODES=Object.freeze(['STUDIO','STUDIO_HDRI','HDRI']);
// Native D3D12 ABI enum (inside existing POD): 0 HDRI, 1 Studio, 2 combined.
// LIGHTS is accepted only to migrate persisted preferences / historical clients.
export const LIGHTING_MODE_CODE=Object.freeze({HDRI:0,STUDIO:1,STUDIO_HDRI:2,LIGHTS:1});
export const canonicalLightingMode=mode=>mode==='LIGHTS'?'STUDIO':LIGHTING_MODES.includes(mode)?mode:'STUDIO_HDRI';
export const studioEnabled=mode=>mode==='STUDIO'||mode==='STUDIO_HDRI'||mode==='LIGHTS';
export const hdriEnabled=mode=>mode==='HDRI'||mode==='STUDIO_HDRI';
const CAMERA_RIG=Object.freeze({
 key:Object.freeze([-.55,.75,1.05]),
 fill:Object.freeze([.86,.18,.65]),
 rim:Object.freeze([.20,.68,-.85]),
});
const normalize=v=>{const d=Math.hypot(...v)||1;return v.map(x=>x/d)};
export function cameraStudioLightDirections({right,up,depth}){
 if(![right,up,depth].every(a=>Array.isArray(a)&&a.length===3&&a.every(Number.isFinite)))
  throw Error('LIGHT_CAMERA_FRAME_INVALID');
 const toWorld=components=>normalize([0,1,2].map(i=>
  right[i]*components[0]+up[i]*components[1]-depth[i]*components[2]));
 return {key:toWorld(CAMERA_RIG.key),fill:toWorld(CAMERA_RIG.fill),rim:toWorld(CAMERA_RIG.rim)};
}
export const lightModeCode=mode=>LIGHTING_MODE_CODE[mode]??LIGHTING_MODE_CODE.STUDIO_HDRI;
