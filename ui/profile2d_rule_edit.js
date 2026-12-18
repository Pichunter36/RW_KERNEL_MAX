// P4.5: common parameter-authoring adapter for local Mirror and Repeat.
// Same typed AST and canonical Document Commit as ordinary Shape properties.
import {evaluateExpression} from './typed_expression.js';
import {resolveRepeatRule,setRepeatField,parseRepeatField,repeatFieldToText} from './profile2d_repeat.js';
import {setMirrorAxisOrCoordinate} from './profile2d_mirror.js';
import {parseCoordinate,coordinateToText} from './profile2d_expressions.js';
import {resolveShapeProperties} from './semantic_shape2d.js';
import {resolveProfile2D} from './profile2d_model.js';

export const ruleFieldType=(kind,field)=>kind==='mirror'?'length':field==='count'?'scalar':field==='stepAngle'?'angle':'length';
export const matchingRuleSymbols=(symbols,kind,field)=>symbols.filter(s=>s.connected&&(
  ruleFieldType(kind,field)==='scalar'?['scalar','integer'].includes(s.type):s.type===ruleFieldType(kind,field)));
export const ruleFieldText=(value,kind,field,symbols)=>kind==='mirror'?coordinateToText(value,symbols):repeatFieldToText(value,field,symbols);
export function parseRuleField(text,kind,field,symbols,inputs){return kind==='mirror'?parseCoordinate(text,symbols):parseRepeatField(text,field,symbols,inputs);}
export function evaluatedRuleField(value,kind,field,inputs){
 if(typeof value==='number')return value;
 const q=evaluateExpression(value,Object.fromEntries(Object.entries(inputs).map(([k,v])=>[k,{...v,type:v.type==='integer'?'scalar':v.type}])));
 const expected=ruleFieldType(kind,field);
 if(q.type!==expected||!Number.isFinite(q.value))throw Error('PROFILE2D_RULE_BIND_DIMENSION');
 return q.value;
}
export function setLocalRuleField(profile,elementUid,kind,field,value,inputs={}){
 const next=kind==='mirror'?setMirrorAxisOrCoordinate(profile,elementUid,field,value):setRepeatField(profile,elementUid,field,value);
 resolveProfile2D(next,inputs);return next;
}
export function unbindLocalRuleField(profile,elementUid,kind,field,inputs={}){
 const owner=profile.elements.find(e=>e.elementUid===elementUid),rule=owner?.[kind];
 if(!rule)throw Error('PROFILE2D_RULE_MISSING');
 const raw=evaluatedRuleField(rule[field],kind,field,inputs);
 // Discrete Count exposes an integer on unbind, just like its resolved instances.
 const value=kind==='repeat'&&field==='count'?resolveRepeatRule(rule,inputs).count:raw;
 return setLocalRuleField(profile,elementUid,kind,field,value,inputs);
}
// Preserve the source AST while applying a LOCAL offset for a direct canvas drag.
// At most one additive constant is modified when the prior expression already ends
// with the same-dimension additive constant. No source parameter gets rewritten.
export function withLocalRuleOffset(value,delta,type){
 if(!Number.isFinite(delta))throw Error('PROFILE2D_RULE_DRAG_NONFINITE');
 if(Math.abs(delta)<1e-10)return structuredClone(value);
 if(typeof value==='number')return value+delta;
 if(value?.op==='add'&&value.args?.[1]?.type===type&&typeof value.args[1].const==='number'){
  const out=structuredClone(value);out.args[1].const+=delta;return out;
 }
 return {op:'add',args:[structuredClone(value),{const:delta,type}]};
}
export function repeatHandleGeometry(element,inputs={}){
 if(!element?.repeat?.enabled)throw Error('PROFILE2D_REPEAT_HANDLE_DISABLED');
 const rule=resolveRepeatRule(element.repeat,inputs);
 const center=element.shape?(()=>{const p=resolveShapeProperties(element.shape,inputs);return [p.centerU,p.centerV]})():
  Array.isArray(element.points)&&element.points.length?(()=>{
   const coord=v=>{if(typeof v==='number')return v;const q=evaluateExpression(v,inputs);if(q.type!=='length')throw Error('PROFILE2D_REPEAT_HANDLE_DIMENSION');return q.value};
   const pts=element.points.map(p=>[coord(p.u),coord(p.v)]);return pts.reduce((a,p)=>[a[0]+p[0]/pts.length,a[1]+p[1]/pts.length],[0,0]);
  })():null;
 if(!center)throw Error('PROFILE2D_REPEAT_HANDLE_SOURCE_REQUIRED');
 if(rule.kind==='linear'){
  const at=[...center];at[rule.axis==='U'?0:1]+=rule.spacing;
  return {kind:'linear',origin:center,handle:at,axis:rule.axis,spacing:rule.spacing};
 }
 const pivot=[rule.centerU,rule.centerV];let vx=center[0]-pivot[0],vy=center[1]-pivot[1];
 const radius=Math.hypot(vx,vy);
 if(radius<1e-5){vx=25;vy=0;} // UI-only fallback; never changes profile authoring.
 const angle=rule.stepAngle*Math.PI/180;
 return {kind:'radial',origin:pivot,source:[pivot[0]+vx,pivot[1]+vy],
  handle:[pivot[0]+vx*Math.cos(angle)-vy*Math.sin(angle),pivot[1]+vx*Math.sin(angle)+vy*Math.cos(angle)],
  stepAngle:rule.stepAngle};
}
export function dragRepeatHandle(profile,elementUid,target,inputs={}){
 const element=profile.elements.find(e=>e.elementUid===elementUid);
 if(!element?.repeat?.enabled||!Array.isArray(target)||target.length!==2||target.some(v=>!Number.isFinite(v)))throw Error('PROFILE2D_REPEAT_HANDLE_INVALID');
 const geometry=repeatHandleGeometry(element,inputs),rule=element.repeat;
 if(geometry.kind==='linear'){
  const next=target[geometry.axis==='U'?0:1]-geometry.origin[geometry.axis==='U'?0:1];
  const value=withLocalRuleOffset(rule.spacing,next-geometry.spacing,'length');
  return setLocalRuleField(profile,elementUid,'repeat','spacing',value,inputs);
 }
 const a=Math.atan2(geometry.source[1]-geometry.origin[1],geometry.source[0]-geometry.origin[0]);
 const b=Math.atan2(target[1]-geometry.origin[1],target[0]-geometry.origin[0]);
 const wrapped=(b-a)*180/Math.PI;
 // Unwrap to the nearest continuous angle to avoid jumps when dragging past 180°.
 const degrees=wrapped+360*Math.round((geometry.stepAngle-wrapped)/360);
 const angle=withLocalRuleOffset(rule.stepAngle,degrees-geometry.stepAngle,'angle');
 return setLocalRuleField(profile,elementUid,'repeat','stepAngle',angle,inputs);
}
