/** RW 0.6: viewer-only lighting preferences. No dependency on materials or Document.
 * Legacy COMBINED preference migrates to HDRI; no hidden mixing.
 */
import {validateUserStudioLights,applyUserStudioLightCommand} from './modules/rw-lighting/studio_user_lights.js';
import {canonicalLightingMode} from './lighting_mode.js';
import {legacyLightingToDocument,STUDIO_PRESET_LEVELS,SYSTEM_STUDIO_COLORS,studioLightPosesDefault} from './modules/rw-lighting/index.js';
export const DEFAULT_STUDIO_LIGHT_DETAILS=Object.freeze(SYSTEM_STUDIO_COLORS.map(color=>Object.freeze({colorLinear:Object.freeze([...color]),widthScale:1,heightScale:1})));
export const studioLightDetailsDefault=()=>DEFAULT_STUDIO_LIGHT_DETAILS.map(d=>({colorLinear:[...d.colorLinear],widthScale:1,heightScale:1}));
const normalizeDetails=details=>DEFAULT_STUDIO_LIGHT_DETAILS.map((fallback,i)=>{
 const d=Array.isArray(details)?details[i]:null;return {colorLinear:[0,1,2].map(c=>finite(d?.colorLinear?.[c],0,1,fallback.colorLinear[c])),
 widthScale:finite(d?.widthScale,.25,3,1),heightScale:finite(d?.heightScale,.25,3,1)};
});
const normalizePoses=poses=>studioLightPosesDefault().map((fallback,i)=>{
 const p=Array.isArray(poses)?poses[i]:null;
 return {offsetR:[0,1,2].map(j=>finite(p?.offsetR?.[j],-3,3,fallback.offsetR[j])),
  rotationDegXYZ:[0,1,2].map(j=>finite(p?.rotationDegXYZ?.[j],-180,180,fallback.rotationDegXYZ[j]))};
});
export const isDefaultStudioPoses=poses=>JSON.stringify(normalizePoses(poses))===JSON.stringify(studioLightPosesDefault());
export const isDefaultStudioDetails=details=>JSON.stringify(normalizeDetails(details))===JSON.stringify(studioLightDetailsDefault());
export const PREVIEW_LIGHTING_KEY='rw.kernel.max.preview.lighting.v1';
export const DEFAULT_LIGHTING=Object.freeze({studioLightPoses:Object.freeze(studioLightPosesDefault()),studioLightDetails:DEFAULT_STUDIO_LIGHT_DETAILS,userStudioLights:Object.freeze([]),userStudioNextOrdinal:1,mode:'STUDIO_HDRI',preset:'Studio',exposure:1,ambient:.38,key:2.2,fill:.95,rim:1.35,keySize:1,fillSize:1,rimSize:1,studioRigMode:'CAMERA_FOLLOW',studioRigAzimuthDeg:0,environment:.9,environmentRotationDeg:0,environmentAssetId:'',ao:.38,aoRadius:18,shadows:true,softShadows:true,pathTracing:false,background:'#17191c',clay:false});
const finite=(v,min,max,fallback)=>typeof v==='number'&&Number.isFinite(v)?Math.max(min,Math.min(max,v)):fallback;
export function normalizeLighting(input){
 const p=input&&typeof input==='object'?input:{};
 return {mode:canonicalLightingMode(p.mode),preset:['Studio','Technical','Soft','Contrast'].includes(p.preset)?p.preset:'Studio',exposure:finite(p.exposure,.25,4,1),ambient:finite(p.ambient,0,2,.38),
  key:finite(p.key,0,8,2.2),fill:finite(p.fill,0,8,.95),rim:finite(p.rim,0,8,1.35),
  keySize:finite(p.keySize,.25,3,1),fillSize:finite(p.fillSize,.25,3,1),rimSize:finite(p.rimSize,.25,3,1),
  studioLightDetails:normalizeDetails(p.studioLightDetails),studioLightPoses:normalizePoses(p.studioLightPoses),
  userStudioLights:validateUserStudioLights(p.userStudioLights??[],p.userStudioNextOrdinal??1),
  userStudioNextOrdinal:p.userStudioNextOrdinal??1,
  studioRigMode:p.studioRigMode==='WORLD_LOCKED'?'WORLD_LOCKED':'CAMERA_FOLLOW',
  studioRigAzimuthDeg:finite(p.studioRigAzimuthDeg,0,360,0),environment:finite(p.environment,0,3,.9),
  environmentRotationDeg:finite(p.environmentRotationDeg,0,360,0),
  environmentAssetId:typeof p.environmentAssetId==='string'&&/^(?:rwib_[a-f0-9]{16})?$/.test(p.environmentAssetId)?p.environmentAssetId:'',ao:finite(p.ao,0,1,.38),aoRadius:finite(p.aoRadius,6,40,18),shadows:p.shadows!==false,softShadows:p.softShadows!==false,pathTracing:p.pathTracing===true||(p.beauty===true&&p.pathTracing!==false),
  background:/^#[0-9a-f]{6}$/i.test(p.background)?p.background:'#17191c',clay:p.clay===true};
}
export const LIGHT_PRESETS=Object.freeze({
 ...Object.fromEntries(Object.entries(STUDIO_PRESET_LEVELS).map(([preset,values])=>
  [preset,{...DEFAULT_LIGHTING,preset,...values}])),
});
export function createPreviewLightingStore(storage=null){
 let initial=null;try{initial=JSON.parse(storage?.getItem(PREVIEW_LIGHTING_KEY)||'null')}catch{}
 let lighting=normalizeLighting(initial);
 let appearanceRevision=0;
 let projectManaged=false;
 const save=()=>{if(projectManaged)return;try{storage?.setItem(PREVIEW_LIGHTING_KEY,JSON.stringify(lighting))}catch{}};
 return {
  getLighting(){return {...lighting,studioLightDetails:normalizeDetails(lighting.studioLightDetails),studioLightPoses:normalizePoses(lighting.studioLightPoses),userStudioLights:validateUserStudioLights(lighting.userStudioLights,lighting.userStudioNextOrdinal)}},
  // Host compatibility boundary: pure Lighting Document, not a second persisted authority.
  getLightingDocument(){return legacyLightingToDocument(lighting)},
  setLighting(value){const next=normalizeLighting({...lighting,...value});
   if(JSON.stringify(next)!==JSON.stringify(lighting)){lighting=next;appearanceRevision++;save()}return {...lighting}},
  studioLightCommand(command){return this.setLighting(applyUserStudioLightCommand(lighting,command))},
  projectRevision(){return appearanceRevision},
  loadProjectState(value){projectManaged=true;lighting=normalizeLighting(value);appearanceRevision++;return {...lighting}},
  setPreset(name){if(!LIGHT_PRESETS[name])throw Error('PREVIEW_LIGHTING_PRESET_UNKNOWN');return this.setLighting({...LIGHT_PRESETS[name],mode:lighting.mode,
   environmentAssetId:lighting.environmentAssetId,environmentRotationDeg:lighting.environmentRotationDeg,
   keySize:lighting.keySize,fillSize:lighting.fillSize,rimSize:lighting.rimSize,
   studioRigMode:lighting.studioRigMode,studioRigAzimuthDeg:lighting.studioRigAzimuthDeg,
   studioLightDetails:lighting.studioLightDetails,studioLightPoses:lighting.studioLightPoses,
   userStudioLights:lighting.userStudioLights,userStudioNextOrdinal:lighting.userStudioNextOrdinal})},
 };
}
