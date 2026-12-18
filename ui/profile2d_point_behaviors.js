// P5.2 / Profile2D per-point behavior. Authored points retain their stable pointUid.
// The cubic controls and rounded/chamfered boundary vertices are derived only.
import {buildCurve2D,sampleCurve2D} from './curve2d.js';
import {cornerValue} from './profile2d_corners.js';
import {evaluateExpression,validateExpressionAst} from './typed_expression.js';
export const POINT_BEHAVIORS=Object.freeze(['corner','sharp','smooth','fillet','chamfer']);
const ERR='PROFILE2D_POINT_';
const xy=p=>[p.u,p.v];
const distance=(a,b)=>Math.hypot(a.u-b.u,a.v-b.v);
const dot=(a,b)=>a[0]*b[0]+a[1]*b[1];
const cross=(a,b)=>a[0]*b[1]-a[1]*b[0];
export function validatePointBehavior(t){
 if(!t||typeof t!=='object'||Array.isArray(t)||!POINT_BEHAVIORS.includes(t.kind))throw Error(ERR+'BEHAVIOR_INVALID');
 const fields={corner:['kind'],sharp:['kind'],smooth:['kind'],fillet:['kind','radiusMm'],chamfer:['kind','setbackMm']}[t.kind];
 if(Object.keys(t).some(k=>!fields.includes(k)))throw Error(ERR+'FIELD_INVALID');
 const size=t.kind==='fillet'?t.radiusMm:t.kind==='chamfer'?t.setbackMm:null;
 if(size!==null){if(typeof size==='number'){if(!Number.isFinite(size)||size<=0||size>1e9)throw Error(ERR+'SIZE_INVALID');}else validateExpressionAst(size);}
 return true;
}
export function setPointBehavior(profile,pointUid,kind,size){
 if(!POINT_BEHAVIORS.includes(kind)||kind==='corner')throw Error(ERR+'BEHAVIOR_INVALID');
 const next=structuredClone(profile),element=next.elements.find(e=>e.points?.some(p=>p.pointUid===pointUid));
 if(!element||element.shape)throw Error(ERR+'SOURCE_NOT_FOUND');
 const point=element.points.find(p=>p.pointUid===pointUid);
 const old=point.treatment;
 point.treatment=kind==='fillet'?{kind,radiusMm:size??(old?.kind===kind?old.radiusMm:2)}:
  kind==='chamfer'?{kind,setbackMm:size??(old?.kind===kind?old.setbackMm:2)}:{kind};
 validatePointBehavior(point.treatment);
 return next;
}
// Called only when an authored polygon has local overrides. The legacy uniform path
// is untouched, preserving its mesh order and the accepted DIRECT profile behavior.
export function resolvePointBehaviors(points,uniform=null,inputs={},options={closed:true}){
 const closed=options.closed!==false;
 if(points.length<(closed?3:2))throw Error(ERR+'SOURCE_INVALID');
 const effective=points.map(p=>{
  const t=p.treatment||{kind:'corner'};
  validatePointBehavior(t);
  return t.kind!=='corner'?t:uniform?{kind:uniform.kind,...(uniform.kind==='fillet'?{radiusMm:cornerValue(uniform,inputs)}:{setbackMm:cornerValue(uniform,inputs)})}:{kind:'sharp'};
 });
 const corner=[];
 for(let i=0;i<points.length;i++){
  const p=points[i],t=effective[i];
  if(!closed&&(i===0||i===points.length-1)&&['fillet','chamfer'].includes(t.kind))throw Error(ERR+'ENDPOINT_TREATMENT');
  if(!['fillet','chamfer'].includes(t.kind)){corner.push({setback:0,points:[{pointUid:p.pointUid,u:p.u,v:p.v,behavior:t.kind==='smooth'?'smooth':'sharp'}]});continue;}
  const prev=points[(i+points.length-1)%points.length],next=points[(i+1)%points.length];
  const la=distance(prev,p),lb=distance(next,p);
  if(la<1e-7||lb<1e-7)throw Error(ERR+'DEGENERATE_EDGE');
  const a=[(prev.u-p.u)/la,(prev.v-p.v)/la],b=[(next.u-p.u)/lb,(next.v-p.v)/lb];
  const angle=Math.acos(Math.max(-1,Math.min(1,dot(a,b))));
  if(angle<1e-5)throw Error(ERR+'DEGENERATE_TURN');
  if(Math.PI-angle<1e-5){corner.push({setback:0,points:[{pointUid:p.pointUid,u:p.u,v:p.v,behavior:'sharp'}]});continue;}
  const rawSize=t.kind==='fillet'?t.radiusMm:t.setbackMm;
  const evaluated=typeof rawSize==='number'?{type:'length',value:rawSize}:evaluateExpression(rawSize,inputs);
  if(evaluated.type!=='length'||!Number.isFinite(evaluated.value)||evaluated.value<=0||evaluated.value>1e9)throw Error(ERR+'SIZE_DIMENSION');
  const size=evaluated.value;
  const setback=t.kind==='fillet'?size/Math.tan(angle/2):size;
  if(!Number.isFinite(setback)||setback<=0)throw Error(ERR+'SIZE_INVALID');
  const start=[p.u+a[0]*setback,p.v+a[1]*setback],end=[p.u+b[0]*setback,p.v+b[1]*setback];
  const emitted=[start];
  if(t.kind==='fillet'){
   const bis=[a[0]+b[0],a[1]+b[1]],bl=Math.hypot(...bis);
   if(bl<1e-9)throw Error(ERR+'DEGENERATE_TURN');
   const center=[p.u+bis[0]/bl*size/Math.sin(angle/2),p.v+bis[1]/bl*size/Math.sin(angle/2)];
   const initial=Math.atan2(start[1]-center[1],start[0]-center[0]);
   const sweep=(cross([-a[0],-a[1]],b)>0?1:-1)*(Math.PI-angle);
   const maxSweep=2*Math.acos(Math.max(-1,Math.min(1,1-0.05/size)));
   const count=Math.max(2,Math.min(64,Math.ceil(Math.abs(sweep)/Math.max(maxSweep,1e-5))));
   for(let j=1;j<count;j++){const theta=initial+sweep*j/count;emitted.push([center[0]+size*Math.cos(theta),center[1]+size*Math.sin(theta)]);}
  }
  emitted.push(end);
  corner.push({setback,points:emitted.map(([u,v],j)=>({pointUid:`${p.pointUid}__corner_${j}`,u,v,behavior:'sharp'}))});
 }
 for(let i=0;i<(closed?points.length:points.length-1);i++)if(corner[i].setback+corner[(i+1)%points.length].setback>=distance(points[i],points[(i+1)%points.length])-1e-6)throw Error(ERR+'OVERLAPPING_SETBACKS');
 const splinePoints=corner.flatMap(c=>c.points);
 if(splinePoints.length>8192)throw Error(ERR+'POINT_LIMIT');
 // For a mixed boundary, smooth portions use the same deterministic Curve2D
 // evaluator as future Path2D; corner samples stay sharp/linear.
 const derived=buildCurve2D(splinePoints,{closed,derived:true});
 if(options.returnCurve===true)return derived;
 return sampleCurve2D(derived,{chordErrorMm:0.05,maxPoints:8192}).map(p=>({...p,treatment:{kind:'corner'}}));
}
