// P3 — semantic mirror rules, no authored point duplication and no second Boolean evaluator.
// Both shape-level and profile-level symmetry are derived from typed Profile2D source.
import {evaluateExpression,validateExpressionAst} from './typed_expression.js';
export const MIRROR_AXES=Object.freeze(['U','V']);
export function validateMirrorRule(rule,seen=null){
 if(!rule||typeof rule!=='object'||Array.isArray(rule)||Object.keys(rule).some(k=>!['ruleUid','axis','coordinate','enabled'].includes(k)))throw Error('PROFILE2D_MIRROR_RULE_INVALID');
 if(typeof rule.ruleUid!=='string'||!rule.ruleUid.trim()||!MIRROR_AXES.includes(rule.axis)||typeof rule.enabled!=='boolean')throw Error('PROFILE2D_MIRROR_RULE_INVALID');
 if(seen){if(seen.has(rule.ruleUid))throw Error('PROFILE2D_DUPLICATE_UID');seen.add(rule.ruleUid)}
 if(typeof rule.coordinate==='number'){if(!Number.isFinite(rule.coordinate))throw Error('PROFILE2D_MIRROR_COORDINATE_INVALID')}
 else if(rule.coordinate&&typeof rule.coordinate==='object'&&!Array.isArray(rule.coordinate))validateExpressionAst(rule.coordinate);
 else throw Error('PROFILE2D_MIRROR_COORDINATE_INVALID');
 return rule;
}
export function mirrorAxisValue(rule,inputs={}){
 validateMirrorRule(rule);
 const q=typeof rule.coordinate==='number'?{type:'length',value:rule.coordinate}:evaluateExpression(rule.coordinate,inputs);
 if(q.type!=='length'||!Number.isFinite(q.value)||Math.abs(q.value)>1e9)throw Error('PROFILE2D_MIRROR_DIMENSION');
 return q.value;
}
export function mirrorResolvedElement(element,rule,inputs={}){
 const axis=mirrorAxisValue(rule,inputs),uAxis=rule.axis==='U';
 const suffix='__mirror__'+rule.ruleUid;
 // Reverse to preserve contour winding under reflection. All IDs are derived,
 // never persisted as authored UIDs or a second copy of the shape.
 return {...element,loopUid:element.loopUid+suffix,elementUid:element.elementUid+suffix,
  points:element.points.slice().reverse().map(p=>({...p,pointUid:p.pointUid+suffix,
   u:uAxis?2*axis-p.u:p.u,v:uAxis?p.v:2*axis-p.v}))};
}
export function expandMirrorElements(elements,profileMirror,inputs={}){
 const expanded=[];
 for(const element of elements){expanded.push(element);if(element.mirror?.enabled)expanded.push(mirrorResolvedElement(element,element.mirror,inputs))}
 if(profileMirror?.enabled){for(const element of [...expanded])expanded.push(mirrorResolvedElement(element,profileMirror,inputs))}
 if(expanded.length>256)throw Error('PROFILE2D_MIRROR_ELEMENT_LIMIT');
 return expanded;
}
export function toggleElementMirror(profile,elementUid,axis='U'){
 const next=structuredClone(profile),element=next.elements.find(e=>e.elementUid===elementUid);
 if(!element)throw Error('PROFILE2D_ELEMENT_NOT_FOUND');
 if(!element.mirror)element.mirror={ruleUid:'mirror_'+elementUid,axis,coordinate:0,enabled:true};
 else element.mirror.enabled=!element.mirror.enabled;
 return next;
}
export function toggleProfileMirror(profile,axis='U'){
 const next=structuredClone(profile);
 if(!next.mirror)next.mirror={ruleUid:'mirror_'+next.profileUid,axis,coordinate:0,enabled:true};
 else next.mirror.enabled=!next.mirror.enabled;
 return next;
}
export function setMirrorAxisOrCoordinate(profile,elementUid,field,value){
 if(!['axis','coordinate'].includes(field))throw Error('PROFILE2D_MIRROR_FIELD_INVALID');
 const next=structuredClone(profile),holder=elementUid?next.elements.find(e=>e.elementUid===elementUid):next;
 if(!holder?.mirror)throw Error('PROFILE2D_MIRROR_RULE_MISSING');
 holder.mirror[field]=value;return next;
}
