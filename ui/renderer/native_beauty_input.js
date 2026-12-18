/** II4-M1 transient, viewer-only Beauty DTO. No production Surface or document edits.
 * Pass material definitions by semantic object ID; Rust resolves per-instance order.
 */
import {validateUserStudioLights} from '../modules/rw-lighting/studio_user_lights.js';
const range=(v,min,max)=>typeof v==='number'&&Number.isFinite(v)&&v>=min&&v<=max;
const id=s=>typeof s==='string'&&s.length>0&&s.length<=128&&!/[\x00-\x1f]/.test(s);
export function validateNativeBeautyAppearance(input){
 if(!input||typeof input!=='object'||!Array.isArray(input.materials)||
    input.materials.length<1||input.materials.length>256||
    !input.assignments||typeof input.assignments!=='object'||Array.isArray(input.assignments)||
    !input.lighting||typeof input.lighting!=='object')
  throw Error('RW08_II4_APPEARANCE_INVALID');
 const ids=new Set();
 for(const m of input.materials){
  if(!id(m?.id)||ids.has(m.id)||!Array.isArray(m.baseColorLinear)||
     m.baseColorLinear.length!==3||!m.baseColorLinear.every(v=>range(v,0,1))||
     (m.emissionColorLinear!==undefined&&(!Array.isArray(m.emissionColorLinear)||m.emissionColorLinear.length!==3||!m.emissionColorLinear.every(v=>range(v,0,1))))||
     !range(m.metallic,0,1)||!range(m.roughness,0.04,1)||!range(m.clearcoat,0,1)||!range(m.emissionStrength===undefined?0:m.emissionStrength,0,16))
   throw Error('RW08_II4_MATERIAL_INVALID');
  ids.add(m.id);
 }
 const pairs=Object.entries(input.assignments);
 if(pairs.length>20000||pairs.some(([objectId,matId])=>!id(objectId)||!ids.has(matId)))
  throw Error('RW08_II4_ASSIGNMENT_INVALID');
 const l=input.lighting;
 const badDetails=l.studioLightDetails!==undefined&&(!Array.isArray(l.studioLightDetails)||
  l.studioLightDetails.length!==3||l.studioLightDetails.some(d=>
   !Array.isArray(d?.colorLinear)||d.colorLinear.length!==3||
   !d.colorLinear.every(v=>range(v,0,1))||!range(d.widthScale,.25,3)||!range(d.heightScale,.25,3)));
 let badUser=false;try{validateUserStudioLights(l.userStudioLights??[],
  Math.max(1,...(l.userStudioLights??[]).map(v=>Number(v?.lightUid?.match(/^studio:user-(\d+)$/)?.[1]??0)+1)));}catch{badUser=true;}
 const badPoses=l.studioLightPoses!==undefined&&(!Array.isArray(l.studioLightPoses)||
  l.studioLightPoses.length!==3||l.studioLightPoses.some(p=>
   !Array.isArray(p?.offsetR)||p.offsetR.length!==3||!p.offsetR.every(v=>range(v,-3,3))||
   !Array.isArray(p.rotationDegXYZ)||p.rotationDegXYZ.length!==3||
   !p.rotationDegXYZ.every(v=>range(v,-180,180))));
 if(!['HDRI','STUDIO','STUDIO_HDRI','LIGHTS'].includes(l.mode)||!range(l.exposure,.25,4)||
   !range(l.ambient,0,2)||!range(l.environment,0,3)||
   !range(l.key,0,8)||!range(l.fill,0,8)||!range(l.rim,0,8)||
   !range(l.keySize??1,.25,3)||!range(l.fillSize??1,.25,3)||!range(l.rimSize??1,.25,3)||
   !['CAMERA_FOLLOW','WORLD_LOCKED'].includes(l.studioRigMode??'CAMERA_FOLLOW')||
   !range(l.studioRigAzimuthDeg??0,0,360)||badDetails||badPoses||badUser)
  throw Error('RW08_II4_LIGHTING_INVALID');
 return input;
}
