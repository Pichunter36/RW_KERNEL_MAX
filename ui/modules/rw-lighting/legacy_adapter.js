/** Read-only compatibility for strict Project Appearance 0.1.
 * No new persistent fields and no foreign migrations on Open/Save.
 */
import {defaultLightingDocument,makeStudioLight,validateLightingDocument} from './model.js';
export function legacyLightingToDocument(flat){
 const p=flat||{};
 const d=defaultLightingDocument();
 d.activeSource='STUDIO'; // Legacy combined/HDRI selection is an environment setting, not Scene ownership.
 d.studioRig.mode=p.studioRigMode==='WORLD_LOCKED'?'WORLD_LOCKED':'CAMERA_FOLLOW';
 d.studioRig.azimuthDeg=p.studioRigAzimuthDeg??0;
 d.environment.enabled=p.mode!=='STUDIO';
 d.environment.intensity=p.environment??.9;
 d.environment.rotationDeg=p.environmentRotationDeg??0;
 d.environment.assetId=p.environmentAssetId??'';
 const power=[p.key??2.2,p.fill??.95,p.rim??1.35];
 const size=[p.keySize??1,p.fillSize??1,p.rimSize??1];
 const detail=p.studioLightDetails??[];
 const poses=p.studioLightPoses??[];
 const custom=p.userStudioLights??[];
 d.lights=power.map((value,i)=>makeStudioLight(i,{intensity:value,sizeScale:size[i],
   widthFactor:detail[i]?.widthScale??1,heightFactor:detail[i]?.heightScale??1,
   colorLinear:detail[i]?.colorLinear??null}));
 for(let i=0;i<3;i++){
  const pose=poses[i];if(!pose||[...pose.offsetR,...pose.rotationDegXYZ].every(x=>x===0))continue;
  // Studio remains RIG_LOCAL; offsets are expressed in rig-radius units.
  d.lights[i].studioPose={offsetR:[...pose.offsetR],rotationDegXYZ:[...pose.rotationDegXYZ]};
 }
 for(const l of custom){
  d.lights.push({lightUid:l.lightUid,name:l.name,ownership:'USER_STUDIO',role:'USER',enabled:l.enabled,
   type:'RECTANGLE',emission:{intensity:l.intensity,colorLinear:[...l.colorLinear]},
   shape:{widthScale:l.widthScale,heightScale:l.heightScale},
   transform:{positionMM:[0,0,0],rotationQuatXYZW:[0,0,0,1]},frame:'RIG_LOCAL',shadowEnabled:true,
   studioOffsetR:[...l.offsetR],studioRotationDegXYZ:[...l.rotationDegXYZ]});
 }
 d.nextLightOrdinal=p.userStudioNextOrdinal??1;
 return validateLightingDocument(d);
}
export const STUDIO_PRESET_LEVELS=Object.freeze({
 Studio:{key:2.2,fill:.95,rim:1.35,ambient:.38,environment:.9},
 Technical:{key:1.65,fill:1.4,rim:.55,ambient:.55,environment:.4},
 Soft:{key:1.35,fill:1.2,rim:.8,ambient:.6,environment:.8},
 Contrast:{key:3,fill:.25,rim:2.3,ambient:.16,environment:1.1},
});
