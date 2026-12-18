// RW_2D_PRECONSTRUCTION P5.1 — deterministic uniform corner treatments.
// Authored vertices/shapes are immutable; only resolved boundary points are replaced.
import {evaluateExpression,validateExpressionAst} from './typed_expression.js';

export const CORNER_MODES=Object.freeze(['none','fillet','chamfer']);
export const CORNER_MAX_POINTS=8192;
const ERR='PROFILE2D_CORNER_';
const finite=v=>Number.isFinite(v)&&Math.abs(v)<=1e9;
export function validateCornerTreatment(t){
 if(t===undefined||t===null)return;
 if(!t||typeof t!=='object'||Array.isArray(t)||!['fillet','chamfer'].includes(t.kind))throw Error(ERR+'KIND_INVALID');
 const field=t.kind==='fillet'?'radiusMm':'distanceMm';
 if(Object.keys(t).some(k=>!['kind',field].includes(k))||!(field in t))throw Error(ERR+'FIELD_INVALID');
 const raw=t[field];if(typeof raw==='number'){if(!finite(raw)||raw<=0)throw Error(ERR+'SIZE_INVALID')}
 else if(raw&&typeof raw==='object'&&!Array.isArray(raw))validateExpressionAst(raw);
 else throw Error(ERR+'EXPRESSION_INVALID');
}
export function cornerValue(t,inputs={}){
 if(!t)return null;validateCornerTreatment(t);
 const field=t.kind==='fillet'?'radiusMm':'distanceMm',raw=t[field];
 const normalized=Object.fromEntries(Object.entries(inputs).map(([id,q])=>[id,q?.type==='integer'?{...q,type:'scalar'}:q]));
 const q=typeof raw==='number'?{type:'length',value:raw}:evaluateExpression(raw,normalized);
 if(q.type!=='length'||!finite(q.value))throw Error(ERR+'DIMENSION');
 if(q.value<=1e-5)throw Error(ERR+'SIZE_INVALID');
 return q.value;
}
const dist=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
const cross=(a,b)=>a[0]*b[1]-a[1]*b[0];
const clamp=(x,a,b)=>Math.max(a,Math.min(b,x));
// Both concave and convex corners use the minor wedge between adjacent edge rays.
// This builds a tangent circle between the two edges, preserving winding.
export function applyUniformCornerTreatment(points,t,inputs={}){
 if(!t)return points;
 const size=cornerValue(t,inputs),n=points.length;
 if(n<3)throw Error(ERR+'SOURCE_INVALID');
 if(points.some(p=>p.treatment?.kind&&p.treatment.kind!=='corner'))throw Error(ERR+'VERTEX_OVERRIDE_CONFLICT');
 const geometry=[];
 for(let i=0;i<n;i++){
  const prev=points[(i+n-1)%n],p=points[i],next=points[(i+1)%n];
  const a=[prev.u-p.u,prev.v-p.v],b=[next.u-p.u,next.v-p.v];
  const la=Math.hypot(...a),lb=Math.hypot(...b);
  if(la<1e-7||lb<1e-7)throw Error(ERR+'DEGENERATE_EDGE');
  const v=[a[0]/la,a[1]/la],w=[b[0]/lb,b[1]/lb];
  const angle=Math.acos(clamp(v[0]*w[0]+v[1]*w[1],-1,1));
  if(angle<1e-5)throw Error(ERR+'DEGENERATE_TURN');
  if(Math.PI-angle<1e-5){geometry.push({corner:true,d:0,start:[p.u,p.v],end:[p.u,p.v]});continue;}
  const d=t.kind==='fillet'?size/Math.tan(angle/2):size;
  if(!finite(d)||d<=0)throw Error(ERR+'SIZE_INVALID');
  const start=[p.u+v[0]*d,p.v+v[1]*d],end=[p.u+w[0]*d,p.v+w[1]*d];
  const out={d,start,end};
  if(t.kind==='fillet'){
   const bis=[v[0]+w[0],v[1]+w[1]],bl=Math.hypot(...bis);
   if(bl<1e-9)throw Error(ERR+'DEGENERATE_TURN');
   const centerDistance=size/Math.sin(angle/2);
   const center=[p.u+bis[0]/bl*centerDistance,p.v+bis[1]/bl*centerDistance];
   const startAngle=Math.atan2(start[1]-center[1],start[0]-center[0]);
   const sweep=(cross([-v[0],-v[1]],w)>0?1:-1)*(Math.PI-angle);
   const maxSweep=2*Math.acos(clamp(1-0.05/size,-1,1));
   const count=Math.max(2,Math.min(64,Math.ceil(Math.abs(sweep)/Math.max(maxSweep,1e-5))));
   Object.assign(out,{center,startAngle,sweep,count});
  }
  geometry.push(out);
 }
 for(let i=0;i<n;i++){
  const edge=dist([points[i].u,points[i].v],[points[(i+1)%n].u,points[(i+1)%n].v]);
  if(geometry[i].d+geometry[(i+1)%n].d>=edge-1e-6)throw Error(ERR+'OVERLAPPING_SETBACKS');
 }
 const out=[];
 const emit=(base,i,j,xy)=>{if(!xy.every(finite))throw Error(ERR+'COORDINATE_LIMIT');out.push({pointUid:base+'_corner_'+i+'_'+j,u:xy[0],v:xy[1],treatment:{kind:'corner'}});
  if(out.length>CORNER_MAX_POINTS)throw Error(ERR+'POINT_LIMIT');};
 for(let i=0;i<n;i++){
  const g=geometry[i],uid=points[i].pointUid;
  if(g.corner){emit(uid,i,0,g.start);continue;}
  emit(uid,i,0,g.start);
  if(t.kind==='fillet'){
   for(let j=1;j<g.count;j++){const a=g.startAngle+g.sweep*j/g.count;
    emit(uid,i,j,[g.center[0]+size*Math.cos(a),g.center[1]+size*Math.sin(a)]);}
  }
  emit(uid,i,g.count??1,g.end);
 }
 return out;
}
