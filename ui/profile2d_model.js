import {validatePointBehavior,resolvePointBehaviors} from './profile2d_point_behaviors.js';
import {clipRegion2D} from './region2d_clipping.js';
import {validateJunctionTreatments,detectBooleanJunctions,applyBooleanJunctionTreatments} from './profile2d_junctions.js';
import {validateCornerTreatment,applyUniformCornerTreatment} from './profile2d_corners.js';
// RW_KERNEL Profile2D/2.0 canonical semantic elements, preview and authoring model.
// Data and validation parity for the native profile2d.rs contract, no DOM/scene ownership.
import {evaluateExpression,validateExpressionAst} from './typed_expression.js';
export const PROFILE2D_CONTRACT='RW_KERNEL_PROFILE2D_2.0';
export const PROFILE2D_P6_CONTRACT='RW_KERNEL_PROFILE2D_2.1';
export const isProfile2DContract=c=>c===PROFILE2D_CONTRACT||c===PROFILE2D_P6_CONTRACT;
export const point=(uid,u,v,treatment={kind:'corner'})=>({pointUid:uid,u,v,treatment});
export {semanticShape,shapeFields,resolveShape2D} from './semantic_shape2d.js';
import {shapeFields,resolveShape2D,validateShape2D} from './semantic_shape2d.js';
import {validateMirrorRule} from './profile2d_mirror.js';
import {validateRepeatRule,expandPreconstructionElements} from './profile2d_repeat.js';
export const profile2D=(vertices,subtractions=[])=>({contract:PROFILE2D_CONTRACT,profileUid:'profile_0001',units:'mm',coordinateFrame:'LOCAL_UV',elements:[{elementUid:'element_outer_0001',operation:'ADD',loopUid:'outer_0001',points:vertices},...subtractions.map((e,i)=>({...e,elementUid:e.elementUid||'element_sub_'+String(i+1).padStart(4,'0'),operation:'SUBTRACT'}))]});
export const profileElements=p=>p.elements;
export const isProfileElementEnabled=e=>e.enabled!==false;
export function setProfileElementEnabled(profile,elementUid,enabled){
 if(typeof enabled!=='boolean')throw Error('PROFILE2D_ELEMENT_ENABLED_INVALID');
 const next=structuredClone(profile),e=next.elements.find(e=>e.elementUid===elementUid);
 if(!e)throw Error('PROFILE2D_ELEMENT_NOT_FOUND');
 if(enabled)delete e.enabled;else e.enabled=false;
 validateDefinition(next);return next;
}
export const primaryElement=p=>p.elements?.find(e=>e.operation==='ADD');
export const subtractElements=p=>p.elements?.filter(e=>e.operation==='SUBTRACT')||[];
export function setElementOperation(profile,elementUid,operation){
 if(!['ADD','SUBTRACT'].includes(operation))throw Error('PROFILE2D_OPERATION_INVALID');
 const next=structuredClone(profile),e=next.elements.find(v=>v.elementUid===elementUid);
 if(!e)throw Error('PROFILE2D_ELEMENT_NOT_FOUND');
 if(e.operation==='ADD'&&operation!=='ADD'&&next.elements.filter(v=>v.operation==='ADD').length===1)throw Error('PROFILE2D_PRIMARY_ADD_REQUIRED');
 e.operation=operation;validateDefinition(next);return next;
}
export function removeProfileElement(profile,elementUid){
 const next=structuredClone(profile),i=next.elements.findIndex(v=>v.elementUid===elementUid);
 if(i<0)throw Error('PROFILE2D_ELEMENT_NOT_FOUND');if(i===0)throw Error('PROFILE2D_PRIMARY_ADD_REQUIRED');
 next.elements.splice(i,1);validateDefinition(next);return next;
}
// Selection deletion is one canonical Document transaction; preserve ADD invariant.
export function removeSelectedProfileElements(profile,loopUids){
 const ids=new Set(loopUids);
 if(!ids.size)throw Error('PROFILE2D_ELEMENT_SELECTION_EMPTY');
 const next=structuredClone(profile);
 const current=next.elements.length;
 next.elements=next.elements.filter(e=>!ids.has(e.loopUid));
 if(next.elements.length!==current-ids.size)throw Error('PROFILE2D_ELEMENT_NOT_FOUND');
 validateDefinition(next);
 return next;
}
export const defaultProfile2D=()=>profile2D([point('point_0001',12,-30),point('point_0002',12,30),point('point_0003',8,30),point('point_0004',8,-30)]);
export const isDrivenCoord=v=>typeof v==='object'&&v!==null&&!Array.isArray(v);
export const isDrivenPoint=p=>isDrivenCoord(p.u)||isDrivenCoord(p.v);
function treatment(t){
 if(!t)return;
 if(['corner','sharp','smooth','chamfer'].includes(t.kind)){try{validatePointBehavior(t)}catch(error){throw Error('PROFILE2D_TREATMENT_INVALID: '+error.message)}return;}
 if(t.kind==='fillet'){try{validatePointBehavior(t)}catch(error){throw Error('PROFILE2D_TREATMENT_INVALID: '+error.message)}return;}
 if(t.kind==='bevel'&&Number.isFinite(t.setbackMm)&&t.setbackMm>0)return;
 if(t.kind==='round'&&Number.isFinite(t.softness)&&t.softness>=0&&t.softness<=1&&Number.isFinite(t.setbackMm)&&t.setbackMm>0)return;
 throw Error('PROFILE2D_TREATMENT_INVALID');
}
export function validateDefinition(p){
 if(p&&('outerLoop' in p||'holes' in p))throw Error('PROFILE2D_LEGACY_STRUCTURE_UNSUPPORTED');
 if(!isProfile2DContract(p?.contract)||p.junctionTreatments?.length&&p.contract!==PROFILE2D_P6_CONTRACT||(p.units!=='mm'||p.coordinateFrame!=='LOCAL_UV'))throw Error('PROFILE2D_CONTRACT_UNSUPPORTED');
 if(Object.keys(p).some(k=>!['contract','profileUid','units','coordinateFrame','elements','mirror','junctionTreatments'].includes(k)))throw Error('PROFILE2D_UNKNOWN_FIELD');
 const loops=p.elements,seen=new Set([p.profileUid]);
 if(typeof p.profileUid!=='string'||!p.profileUid.trim()||!Array.isArray(loops)||loops.length<1||loops.length>64)throw Error('PROFILE2D_UID_OR_ELEMENTS_INVALID');
 if(!loops.some(e=>e.operation==='ADD'))throw Error('PROFILE2D_PRIMARY_ADD_REQUIRED');
 if(p.mirror)validateMirrorRule(p.mirror,seen);
 validateJunctionTreatments(p,seen);
 for(const loop of loops){
  if(Object.keys(loop||{}).some(k=>!['elementUid','operation','loopUid','points','shape','mirror','repeat','enabled','cornerTreatment'].includes(k)))throw Error('PROFILE2D_ELEMENT_UNKNOWN_FIELD');
  if(!loop?.elementUid||seen.has(loop.elementUid)||!['ADD','SUBTRACT'].includes(loop.operation))throw Error('PROFILE2D_ELEMENT_ID_OR_OPERATION_INVALID');seen.add(loop.elementUid);
  if(!loop?.loopUid||seen.has(loop.loopUid))throw Error('PROFILE2D_DUPLICATE_UID');seen.add(loop.loopUid);
  if('enabled' in loop&&typeof loop.enabled!=='boolean')throw Error('PROFILE2D_ELEMENT_ENABLED_INVALID');
  if(loop.cornerTreatment){if(loop.shape&&['circle','ellipse'].includes(loop.shape.kind))throw Error('PROFILE2D_CORNER_NOT_APPLICABLE');validateCornerTreatment(loop.cornerTreatment);}
  if(loop.mirror)validateMirrorRule(loop.mirror,seen);
  if(loop.repeat)validateRepeatRule(loop.repeat,seen);
  if(loop.shape){if(!Array.isArray(loop.points)||loop.points.length)throw Error('PROFILE2D_SHAPE_POINTS_CONFLICT');validateShape2D(loop.shape,seen);}else if(!Array.isArray(loop.points)||loop.points.length<3||loop.points.length>256)throw Error('PROFILE2D_POINT_COUNT');
  for(const v of loop.points){
   if(typeof v.pointUid!=='string'||!v.pointUid.trim()||seen.has(v.pointUid))throw Error('PROFILE2D_DUPLICATE_UID');seen.add(v.pointUid);
   for(const coord of [v.u,v.v]){if(typeof coord==='number'){if(!Number.isFinite(coord))throw Error('PROFILE2D_NONFINITE');}else if(coord&&typeof coord==='object'){validateExpressionAst(coord)}else throw Error('PROFILE2D_COORDINATE_INVALID');}
   treatment(v.treatment);
  }
 }return p;
}
const cross=(a,b,c)=>(b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0]);
const on=(a,b,p,tol)=>Math.abs(cross(a,b,p))<=tol&&p[0]>=Math.min(a[0],b[0])-tol&&p[0]<=Math.max(a[0],b[0])+tol&&p[1]>=Math.min(a[1],b[1])-tol&&p[1]<=Math.max(a[1],b[1])+tol;
const intersect=(a,b,c,d,tol)=>{
 const x=cross(a,b,c),y=cross(a,b,d),z=cross(c,d,a),w=cross(c,d,b);
 return x*y< -tol&&z*w< -tol||on(a,b,c,tol)||on(a,b,d,tol)||on(c,d,a,tol)||on(c,d,b,tol);
};
const area=pts=>pts.reduce((total,p,i)=>{const n=pts[(i+1)%pts.length];return total+p[0]*n[1]-n[0]*p[1]},0)/2;
function validatePolygon(pts){
 const extent=Math.max(1,...pts.flat().map(Math.abs)),tol=Math.max(.001,1e-9*extent);
 for(let i=0;i<pts.length;i++){
  const a=pts[i],b=pts[(i+1)%pts.length];
  if(!a.every(v=>Number.isFinite(v)&&Math.abs(v)<=1e9)||Math.hypot(a[0]-b[0],a[1]-b[1])<=tol)throw Error('PROFILE2D_DEGENERATE_EDGE');
  for(let j=i+1;j<pts.length;j++){
   if(j===i+1||i===0&&j===pts.length-1)continue;
   if(intersect(a,b,pts[j],pts[(j+1)%pts.length],tol*tol))throw Error('PROFILE2D_SELF_INTERSECTION');
  }
 }
 if(Math.abs(area(pts))<=tol*tol)throw Error('PROFILE2D_ZERO_AREA');
}
const inside=(poly,p)=>poly.reduce((state,a,i)=>{const b=poly[(i+1)%poly.length];return a[1]>p[1]!==b[1]>p[1]&&p[0]<(b[0]-a[0])*(p[1]-a[1])/(b[1]-a[1])+a[0]?!state:state},false);
export function resolveProfile2D(profile,inputs={}){
 validateDefinition(profile);
 const coord=v=>{const q=typeof v==='number'?{value:v,type:'length'}:evaluateExpression(v,inputs);if(q.type!=='length'||!Number.isFinite(q.value))throw Error('PROFILE2D_COORDINATE_DIMENSION');return q.value};
 const resolve=loop=>{const raw=loop.shape?resolveShape2D(loop.shape,inputs):loop.points.map(p=>({...p,u:coord(p.u),v:coord(p.v)}));validatePolygon(raw.map(p=>[p.u,p.v]));const localOverride=!loop.shape&&!raw.some(p=>['bevel','round'].includes(p.treatment?.kind))&&raw.some(p=>p.treatment?.kind&&p.treatment.kind!=='corner');const vertices=localOverride?resolvePointBehaviors(raw,loop.cornerTreatment,inputs):applyUniformCornerTreatment(raw,loop.cornerTreatment,inputs);validatePolygon(vertices.map(p=>[p.u,p.v]));return {loopUid:loop.loopUid,points:vertices}};
 // B3: resolve authoring elements independently, then derive native-equivalent
 // Boolean regions. The original sampled elements remain available for controls;
 // computed intersections never become authored points or stable source UIDs.
 const elements=profile.elements.filter(isProfileElementEnabled).map(e=>({...resolve(e),operation:e.operation,elementUid:e.elementUid,mirror:e.mirror,repeat:e.repeat}));
 if(!elements.some(e=>e.operation==='ADD'))return {profileUid:profile.profileUid,regions:[],elements,evaluatedElements:[],outerLoop:null,holes:[]};
 const evaluated=expandPreconstructionElements(elements,profile.mirror,inputs);
 const adds=evaluated.filter(e=>e.operation==='ADD'),subtracts=evaluated.filter(e=>e.operation==='SUBTRACT');
 let regions;
 if(adds.length===1){
  const outerLoop=adds[0],holes=subtracts,outer=outerLoop.points.map(p=>[p.u,p.v]);
  const safelyNested=holes.every((h,i)=>{const hp=h.points.map(p=>[p.u,p.v]);
   if(hp.some(p=>!inside(outer,p)))return false;
   for(let k=0;k<outer.length;k++)for(let j=0;j<hp.length;j++)if(intersect(outer[k],outer[(k+1)%outer.length],hp[j],hp[(j+1)%hp.length],1e-12))return false;
   for(const other of holes.slice(i+1)){const op=other.points.map(p=>[p.u,p.v]);
    for(let k=0;k<hp.length;k++)for(let j=0;j<op.length;j++)if(intersect(hp[k],hp[(k+1)%hp.length],op[j],op[(j+1)%op.length],1e-12))return false;
    if(inside(hp,op[0])||inside(op,hp[0]))return false;}
   return true;
  });
  if(safelyNested)regions=[{outerLoop,holes}];
 }
 if(!regions){
  const clipped=clipRegion2D(evaluated.map(e=>({operation:e.operation,points:e.points.map(p=>[p.u,p.v])})));
  const derive=(points,uid)=>({loopUid:uid,points:points.map(([u,v],i)=>({pointUid:uid+'_p_'+String(i).padStart(4,'0'),u,v,treatment:{kind:'corner'}}))});
  regions=clipped.map((r,i)=>({outerLoop:derive(r.outer,'region_'+String(i).padStart(4,'0')+'_outer'),holes:r.holes.map((h,j)=>derive(h,'region_'+String(i).padStart(4,'0')+'_hole_'+String(j).padStart(4,'0')))}));
 }
 const straightShapeUids=new Set(profile.elements.filter(e=>['rectangle','regularPolygon'].includes(e.shape?.kind)).map(e=>e.shape.shapeUid));
 const junctions=detectBooleanJunctions(evaluated,regions,profile.junctionTreatments||[],straightShapeUids);
 regions=applyBooleanJunctionTreatments(regions,junctions,inputs);
 for(const r of regions){
  const outer=r.outerLoop.points.map(p=>[p.u,p.v]);validatePolygon(outer);
  const holes=r.holes.map(h=>{const points=h.points.map(p=>[p.u,p.v]);validatePolygon(points);return points;});
  for(const [i,hole] of holes.entries()){
   if(hole.some(q=>!inside(outer,q)))throw Error('PROFILE2D_HOLE_OUTSIDE');
   for(let a=0;a<outer.length;a++)for(let b=0;b<hole.length;b++)if(intersect(outer[a],outer[(a+1)%outer.length],hole[b],hole[(b+1)%hole.length],1e-12))throw Error('PROFILE2D_HOLE_INTERSECTION');
   for(const other of holes.slice(i+1)){
    for(let a=0;a<hole.length;a++)for(let b=0;b<other.length;b++)if(intersect(hole[a],hole[(a+1)%hole.length],other[b],other[(b+1)%other.length],1e-12))throw Error('PROFILE2D_HOLES_OVERLAP');
    if(inside(hole,other[0])||inside(other,hole[0]))throw Error('PROFILE2D_HOLES_NESTED');
   }
  }
 }
 return {profileUid:profile.profileUid,regions,elements,evaluatedElements:evaluated,junctions,outerLoop:regions[0]?.outerLoop??null,holes:regions[0]?.holes??[]};
}
export function insertVertex(profile,loopUid,index,u,v){const p=structuredClone(profile),lp=p.elements.find(l=>l.loopUid===loopUid);if(!lp)throw Error('PROFILE2D_LOOP_NOT_FOUND');if(lp.shape)throw Error('PROFILE2D_CONVERT_TO_PATH_REQUIRED');
 const ids=new Set([p.profileUid,...p.elements.flatMap(l=>[l.elementUid,l.loopUid,...l.points.map(pt=>pt.pointUid)])]);
 let n=1,uid;do{uid='point_'+String(n++).padStart(4,'0')}while(ids.has(uid));lp.points.splice(index+1,0,point(uid,u,v));validateDefinition(p);return p;
}
export function deleteVertex(profile,pointUid){const p=structuredClone(profile),lp=p.elements.find(l=>l.points.some(pt=>pt.pointUid===pointUid));if(!lp)throw Error('PROFILE2D_POINT_NOT_FOUND');if(lp.shape)throw Error('PROFILE2D_CONVERT_TO_PATH_REQUIRED');if(lp.points.length<=3)throw Error('PROFILE2D_POINT_MINIMUM');lp.points=lp.points.filter(pt=>pt.pointUid!==pointUid);validateDefinition(p);return p;}
export function moveVertex(profile,pointUid,u,v){const p=structuredClone(profile),vertex=p.elements.flatMap(l=>l.points).find(v=>v.pointUid===pointUid);if(!vertex)throw Error('PROFILE2D_POINT_NOT_FOUND');if(isDrivenPoint(vertex))throw Error('PROFILE2D_POINT_DRIVEN');vertex.u=u;vertex.v=v;validateDefinition(p);return p;}
