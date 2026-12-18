// VC5: pure dimension provenance and inverse, no solver, DOM or document authority.
import {classifyCoordinateBinding} from './profile_binding_model.js';
import {resolveProfile2D} from './profile2d_model.js';
const EPS=1e-10;
function affine(coordinate,symbols){
 const c=classifyCoordinateBinding(coordinate,symbols);
 if(c.kind==='FREE')return {portUid:null,a:0,b:c.valueMM};
 if(c.kind==='SIMPLE')return {portUid:c.portUid,a:c.multiplier,b:c.offsetMM};
 return null;
}
const authored=(profile,loopUid,pointUid)=>profile.elements.find(l=>l.loopUid===loopUid)?.points.find(p=>p.pointUid===pointUid);
function provenance(terms,symbols){
 if(terms.some(t=>!t.expr))return null;
 const ports=new Set(terms.map(t=>t.expr.portUid).filter(Boolean));
 if(ports.size!==1)return null;
 const portUid=[...ports][0];let a=0,b=0;
 for(const {expr,sign} of terms){a+=sign*expr.a;b+=sign*expr.b;}
 if(!Number.isFinite(a)||!Number.isFinite(b)||Math.abs(a)<EPS)return null;
 const source=symbols.find(s=>s.portUid===portUid);
 // Only a connected, writable, single-length graph parameter can be inverted.
 if(!source?.connected||source.type!=='length'||source.editable!==true||!source.parameterUid||!Number.isFinite(Number(source.value)))return null;
 return {kind:'parameter',parameterUid:source.parameterUid,portUid,name:source.name,a,b,min:source.min,max:source.max};
}
export function dimensionEditPlan(annotation,profile,symbols=[]){
 if(annotation.kind==='coordinate'){
  const c=authored(profile,annotation.loopUid,annotation.pointUid)?.[annotation.axis];
  if(typeof c==='number')return {kind:'literal',loopUid:annotation.loopUid,pointUid:annotation.pointUid,axis:annotation.axis};
  return provenance([{expr:affine(c,symbols),sign:1}],symbols);
 }
 if(!Array.isArray(annotation.pointUids)||annotation.pointUids.length!==2)return null;
 const [pUid,qUid]=annotation.pointUids;
 const source=profile.elements.flatMap(l=>l.points);
 // Point UIDs are globally unique in the canonical Profile2D.
 const p=source.find(v=>v.pointUid===pUid),q=source.find(v=>v.pointUid===qUid);
 if(!p||!q)return null;
 let axis=annotation.kind==='delta-u'?'u':annotation.kind==='delta-v'?'v':null;
 let sign=1;
 if(annotation.kind==='length'){
  const du=annotation.b[0]-annotation.a[0],dv=annotation.b[1]-annotation.a[1];
  if(Math.abs(du)>EPS&&Math.abs(dv)>EPS)return null;
  if(Math.abs(du)<=EPS&&Math.abs(dv)<=EPS)return null;
  axis=Math.abs(du)>EPS?'u':'v';sign=Math.sign(axis==='u'?du:dv);
 }
 if(!axis)return null;
 const first=affine(p[axis],symbols),second=affine(q[axis],symbols);
 const plan=provenance([{expr:second,sign},{expr:first,sign:-sign}],symbols);
 return plan?{...plan,dimensionKind:annotation.kind}:null;
}
export function calculateDimensionEdit(plan,requestedMM,profile,inputs,symbols){
 if(typeof requestedMM!=='number'||!Number.isFinite(requestedMM)||Math.abs(requestedMM)>1e9)throw Error('DIMENSION_VALUE_INVALID');
 if(!plan)throw Error('DIMENSION_READ_ONLY');
 if(plan.dimensionKind==='length'&&requestedMM<0)throw Error('DIMENSION_LENGTH_NEGATIVE');
 if(plan.kind==='literal'){
  const candidate=structuredClone(profile);
  const target=authored(candidate,plan.loopUid,plan.pointUid);
  if(!target||typeof target[plan.axis]!=='number')throw Error('DIMENSION_TARGET_CHANGED');
  target[plan.axis]=requestedMM;
  resolveProfile2D(candidate,inputs);
  return {kind:'profile',profile:candidate};
 }
 if(plan.kind!=='parameter'||!Number.isFinite(plan.a)||Math.abs(plan.a)<EPS)throw Error('DIMENSION_NOT_INVERTIBLE');
 const symbol=symbols.find(s=>s.parameterUid===plan.parameterUid&&s.portUid===plan.portUid);
 if(!symbol?.connected||symbol.editable!==true||symbol.type!=='length')throw Error('DIMENSION_PARAMETER_UNAVAILABLE');
 const nextValue=(requestedMM-plan.b)/plan.a;
 if(!Number.isFinite(nextValue)||(plan.min!=null&&nextValue<plan.min)||(plan.max!=null&&nextValue>plan.max))throw Error('DIMENSION_PARAMETER_OUT_OF_RANGE');
 const nextInputs={...inputs,[plan.portUid]:{type:'length',value:nextValue}};
 resolveProfile2D(profile,nextInputs); // including hole and self-intersection checks
 return {kind:'parameter',parameterUid:plan.parameterUid,value:nextValue};
}
