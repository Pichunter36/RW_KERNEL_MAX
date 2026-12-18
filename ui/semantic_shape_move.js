// SP2D-B2: one semantic movement operation, preserving shape identity and input AST.
// No sampled control vertices, geometry authority, or document side effects.
import {classifyCoordinateBinding,buildQuickBindAst} from './profile_binding_model.js';
import {resolveProfile2D} from './profile2d_model.js';
const finite=n=>typeof n==='number'&&Number.isFinite(n)&&Math.abs(n)<=1e9;
function translateCoordinate(before,delta,inputs){
 if(delta===0)return structuredClone(before);
 if(typeof before==='number')return before+delta;
 const binding=classifyCoordinateBinding(before);
 if(binding.kind==='SIMPLE')return buildQuickBindAst({portUid:binding.portUid,multiplier:binding.multiplier,offsetMM:binding.offsetMM+delta});
 // Complex AST stays read-only until an explicit advanced relationship operation.
 throw Error('SEMANTIC_MOVE_COMPLEX_EXPRESSION_READ_ONLY');
}
export function moveSemanticShape(profile,elementUid,deltaU,deltaV,inputs={}){
 if(!finite(deltaU)||!finite(deltaV))throw Error('SEMANTIC_MOVE_DELTA_INVALID');
 const next=structuredClone(profile);
 const target=next.elements.find(l=>l.loopUid===elementUid);
 if(!target?.shape)throw Error('SEMANTIC_MOVE_SHAPE_REQUIRED');
 for(const [axis,delta] of [['centerU',deltaU],['centerV',deltaV]])target.shape[axis]=translateCoordinate(target.shape[axis],delta,inputs);
 resolveProfile2D(next,inputs);
 return next;
}
