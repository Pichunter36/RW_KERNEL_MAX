// RW_TW-VED TW4 — geometry-driven relationship authoring.
// Pure planning only. No mutation, parameter editing, document IO or second solver.
// During a gesture the original authored AST and input snapshot remain fixed.
import {classifyCoordinateBinding,buildQuickBindAst} from './profile_binding_model.js';
import {evaluateExpression} from './typed_expression.js';
import {resolveProfile2D} from './profile2d_model.js';

const find=(profile,loopUid,pointUid)=>profile.elements
 .find(l=>l.loopUid===loopUid)?.points.find(p=>p.pointUid===pointUid);
const finite=(value)=>typeof value==='number'&&Number.isFinite(value)&&Math.abs(value)<=1e9;
const equal=(a,b)=>Math.abs(a-b)<=Math.max(1e-7,Math.max(Math.abs(a),Math.abs(b))*1e-11);

// OFFSET (default) freezes the coefficient; explicit SCALE freezes local Offset.
// Neither mode re-infers the relationship per frame or edits source parameters.
// Complex/multi-source ASTs remain read-only; no silent expression rewrite.
export function planRelationshipDrag(profile,selection,inputs,{deltaU=0,deltaV=0,relationMode='offset'}={}){
 if(!['offset','scale'].includes(relationMode))throw Error('TWVED_DRAG_RELATION_MODE_INVALID');
 if(!finite(deltaU)||!finite(deltaV))throw Error('TWVED_DRAG_DELTA_INVALID');
 const keys=[...selection];if(!keys.length)throw Error('TWVED_DRAG_SELECTION_EMPTY');
 const next=structuredClone(profile),entries=[],seen=new Set();
 for(const key of keys){
  if(typeof key!=='string'||!key.includes(':')||seen.has(key))throw Error('TWVED_DRAG_SELECTION_INVALID');
  seen.add(key);const split=key.lastIndexOf(':'),loopUid=key.slice(0,split),pointUid=key.slice(split+1);
  const original=find(profile,loopUid,pointUid),target=find(next,loopUid,pointUid);
  if(!original||!target)throw Error('TWVED_DRAG_POINT_MISSING');
  for(const [axis,delta] of [['u',deltaU],['v',deltaV]]){
   if(delta===0)continue; // untouched AST must remain byte-for-byte unchanged
   const before=original[axis];const descriptor=classifyCoordinateBinding(before);
   if(descriptor.kind==='COMPLEX')throw Error('TWVED_COMPLEX_EXPRESSION_READ_ONLY');
   const beforeValue=typeof before==='number'?before:evaluateExpression(before,inputs).value;
   if(!finite(beforeValue)||!finite(beforeValue+delta))throw Error('TWVED_DRAG_COORDINATE_INVALID');
   if(descriptor.kind==='FREE'){
    target[axis]=before+delta;
    entries.push({loopUid,pointUid,axis,kind:'LITERAL',beforeMM:beforeValue,afterMM:target[axis]});
   }else{
    if(inputs[descriptor.portUid]?.type!=='length')throw Error('TWVED_DRAG_SOURCE_LENGTH_REQUIRED');
    const sourceValue=inputs[descriptor.portUid].value;
    if(relationMode==='scale'&&(!finite(sourceValue)||Math.abs(sourceValue)<1e-12))throw Error('TWVED_SCALE_ZERO_SOURCE');
    const multiplier=relationMode==='scale'?descriptor.multiplier+delta/sourceValue:descriptor.multiplier;
    const offsetMM=relationMode==='scale'?descriptor.offsetMM:descriptor.offsetMM+delta;
    target[axis]=buildQuickBindAst({portUid:descriptor.portUid,multiplier,offsetMM});
    const after=evaluateExpression(target[axis],inputs);
    if(after.type!=='length'||!equal(after.value,beforeValue+delta))throw Error('TWVED_DRAG_EVALUATION_MISMATCH');
    entries.push({loopUid,pointUid,axis,kind:relationMode==='scale'?'SCALE':'OFFSET',portUid:descriptor.portUid,
     beforeMultiplier:descriptor.multiplier,multiplier,
     beforeOffsetMM:descriptor.offsetMM,afterOffsetMM:offsetMM,beforeMM:beforeValue,afterMM:after.value});
   }
  }
 }
 // Reject self intersections, degenerate edges, displaced holes, invalid AST etc.
 // Do this once for the whole selection so multi-point edits are atomic.
 resolveProfile2D(next,inputs);
 return {profile:next,entries,changed:entries.length>0,drivenCount:entries.filter(e=>e.kind==='OFFSET'||e.kind==='SCALE').length};
}
