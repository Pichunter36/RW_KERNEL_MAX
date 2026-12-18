// P5.1 — editor adapter; one canonical Profile2D element-level corner treatment.
// Reuses the same typed expression inputs and document transaction as Shape properties.
import {cornerValue} from './profile2d_corners.js';
import {resolveProfile2D,validateDefinition} from './profile2d_model.js';

export const cornerField=t=>t?.kind==='fillet'?'radiusMm':'distanceMm';
export function setCornerMode(profile,elementUid,kind,inputs={}){
 if(!['none','fillet','chamfer'].includes(kind))throw Error('PROFILE2D_CORNER_KIND_INVALID');
 const p=structuredClone(profile),e=p.elements.find(l=>l.elementUid===elementUid);
 if(!e)throw Error('PROFILE2D_ELEMENT_NOT_FOUND');
 if(e.shape&&['circle','ellipse'].includes(e.shape.kind))throw Error('PROFILE2D_CORNER_NOT_APPLICABLE');
 if(kind==='none')delete e.cornerTreatment;
 else {
  const prior=e.cornerTreatment;
  const value=prior?cornerValue(prior,inputs):0.5;
  e.cornerTreatment={kind,[kind==='fillet'?'radiusMm':'distanceMm']:value};
 }
 validateDefinition(p);resolveProfile2D(p,inputs);return p;
}
export function setCornerSize(profile,elementUid,value,inputs={}){
 const p=structuredClone(profile),e=p.elements.find(l=>l.elementUid===elementUid);
 if(!e?.cornerTreatment)throw Error('PROFILE2D_CORNER_REQUIRED');
 e.cornerTreatment[cornerField(e.cornerTreatment)]=structuredClone(value);
 validateDefinition(p);resolveProfile2D(p,inputs);return p;
}
export function unbindCornerSize(profile,elementUid,inputs={}){
 const t=profile.elements.find(l=>l.elementUid===elementUid)?.cornerTreatment;
 if(!t)throw Error('PROFILE2D_CORNER_REQUIRED');
 return setCornerSize(profile,elementUid,cornerValue(t,inputs),inputs);
}
export function bindCornerSize(profile,elementUid,symbol,inputs={}){
 if(!symbol?.connected||symbol.type!=='length'||!Number.isFinite(Number(symbol.value)))throw Error('PROFILE2D_CORNER_BIND_DIMENSION');
 const t=profile.elements.find(l=>l.elementUid===elementUid)?.cornerTreatment;
 if(!t)throw Error('PROFILE2D_CORNER_REQUIRED');
 const before=cornerValue(t,inputs),offset=before-Number(symbol.value);
 const ast=Math.abs(offset)<1e-9?{input:symbol.portUid}:{op:'add',args:[{input:symbol.portUid},{const:offset,type:'length'}]};
 return setCornerSize(profile,elementUid,ast,inputs);
}
