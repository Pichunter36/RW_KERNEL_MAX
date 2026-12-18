// RW_TW-VED TW5: pure UI intent classification. Not document authority.
// A visible point gesture changes its coordinate/expression; a dimension edits
// its unique source parameter (or a literal), never both in one gesture.
import {classifyCoordinateBinding} from './profile_binding_model.js';
const loops=p=>p.elements;

export function describeVertexIntent(profile,selection,inputs={},relationMode='offset'){
 if(!['offset','scale'].includes(relationMode))throw Error('TWVED_INTENT_MODE_INVALID');
 const counts={literal:0,affine:0,complex:0,zeroSource:0};
 const keys=selection instanceof Set?[...selection]:[...(selection||[])];
 for(const key of keys){
  const pos=key.lastIndexOf(':'),loopUid=key.slice(0,pos),pointUid=key.slice(pos+1);
  const point=pos>=0?loops(profile).find(l=>l.loopUid===loopUid)?.points.find(p=>p.pointUid===pointUid):null;
  if(!point)throw Error('TWVED_INTENT_POINT_MISSING');
  for(const axis of ['u','v']){
   const binding=classifyCoordinateBinding(point[axis]);
   if(binding.kind==='FREE')counts.literal++;
   else if(binding.kind==='COMPLEX')counts.complex++;
   else{
    counts.affine++;
    const source=inputs[binding.portUid];
    if(source?.type!=='length'||!Number.isFinite(source.value)||Math.abs(source.value)<1e-12)counts.zeroSource++;
   }
  }
 }
 const canScale=counts.affine>0&&counts.complex===0&&counts.zeroSource===0;
 const blocked=counts.complex>0||(relationMode==='scale'&&counts.zeroSource>0);
 const operation=blocked?'READ ONLY':counts.affine===0?'MOVE VERTEX':relationMode==='scale'?'SCALE RELATIONSHIP':'EDIT OFFSET';
 const explanation=counts.complex?'Complex expression: use Advanced Expression; drag does not rewrite it.'
  :relationMode==='scale'&&counts.zeroSource?'SCALE needs a non-zero Length source; use OFFSET.'
  :counts.affine===0?'Drag changes literal U/V coordinates only.'
  :relationMode==='scale'?'Drag changes the coefficient; local offset and source parameter stay fixed.'
  :'Drag changes local offsets; coefficients and source parameters stay fixed.';
 return {operation,explanation,blocked,canScale,counts,selected:keys.length};
}

export function describeDimensionIntent(annotation){
 if(!annotation)return {operation:'DIMENSION',explanation:'Select a dimension on Canvas.'};
 if(annotation.readonly||!annotation.edit)return {operation:'READ ONLY',explanation:'No unique editable source parameter. Inspect the expression.'};
 if(annotation.edit.kind==='literal')return {operation:'EDIT COORDINATE',explanation:'Changing this dimension edits a free coordinate.'};
 if(annotation.edit.kind==='parameter')return {operation:'EDIT PARAMETER',explanation:`Changing this dimension updates ${annotation.edit.name}, including every dependent point.`,source:annotation.edit.name};
 return {operation:'READ ONLY',explanation:'Unsupported dimension source.'};
}
