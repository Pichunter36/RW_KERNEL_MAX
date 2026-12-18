/** R8-RC73 / AA2-S3-UI: exclusive user-facing Beauty AA policy.
 * A capability handshake is NOT evidence of a working DLAA/DLSS output.
 * DLAA is a selectable renderer path; its successful application is independently
 * acknowledged by native frame receipt. DLSS SR Quality uses SDK optimal internal resolution and native output; GPU receipt remains required.
 */
export const BEAUTY_AA_MODES=Object.freeze([
 Object.freeze({id:'OFF',label:'Off',description:'No geometric MSAA or Beauty edge AA'}),
 Object.freeze({id:'SPATIAL',label:'Spatial AA',description:'Native D3D12 4× MSAA + coverage-aware Beauty edge reconstruction'}),
 Object.freeze({id:'NVIDIA_DLAA',label:'NVIDIA DLAA',description:'Native 1x NVIDIA HDR path; available after SDK installation, requires NVIDIA RTX GPU; orthographic support is verified per SDK frame'}),
 Object.freeze({id:'NVIDIA_DLSS_SR',label:'NVIDIA DLSS SR · Quality',description:'Reduced-resolution HDR + NVIDIA Quality upscaling to native viewport; available on supported RTX GPUs'}),
]);
export const AVAILABLE_BEAUTY_AA_MODES=Object.freeze(['OFF','SPATIAL','NVIDIA_DLAA','NVIDIA_DLSS_SR']);
export function isWorkingBeautyAaMode(mode){return AVAILABLE_BEAUTY_AA_MODES.includes(mode);}
export function beautyAaOptions({nativeReady=false,beautySupported=false}={}){
 const native=Boolean(nativeReady&&beautySupported);
 return BEAUTY_AA_MODES.map(item=>Object.freeze({
  ...item,enabled:native&&isWorkingBeautyAaMode(item.id),
  reason:!isWorkingBeautyAaMode(item.id)?item.description:
   !native?'Native Beauty viewport not active':item.description,
 }));
}
export function assertWorkingBeautyAaMode(mode){
 if(!isWorkingBeautyAaMode(mode))throw Error('RW08_RC73_BEAUTY_AA_NOT_IMPLEMENTED:'+String(mode));
 return mode;
}
