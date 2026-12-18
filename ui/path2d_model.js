// RW_2D_PRECONSTRUCTION C2 — canonical authoring contract for open/closed Path2D.
// Shares the established Curve2D evaluator, Typed AST and Document Authority.
// Never aliases Profile2D regions or creates a second persisted geometry model.
import {evaluateExpression,validateExpressionAst} from './typed_expression.js';
import {buildCurve2D,sampleCurve2D} from './curve2d.js';
import {validatePointBehavior,resolvePointBehaviors} from './profile2d_point_behaviors.js';
import {validateMirrorRule,mirrorAxisValue} from './profile2d_mirror.js';
import {semanticShape,validateShape2D,resolveShape2D} from './semantic_shape2d.js';
export const PATH2D_CONTRACT='RW_KERNEL_PATH2D_1.0';
export const PATH2D_SEMANTIC_CONTRACT='RW_KERNEL_PATH2D_1.1';
export const isPath2DContract=c=>c===PATH2D_CONTRACT||c===PATH2D_SEMANTIC_CONTRACT;
export const defaultPath2D=()=>({contract:PATH2D_CONTRACT,pathUid:'path_0001',units:'mm',coordinateFrame:'LOCAL_UV',closed:false,points:[
 {pointUid:'path_point_0001',u:-40,v:-20,treatment:{kind:'sharp'}},
 {pointUid:'path_point_0002',u:-5,v:15,treatment:{kind:'smooth'}},
 {pointUid:'path_point_0003',u:30,v:20,treatment:{kind:'smooth'}},
 {pointUid:'path_point_0004',u:60,v:-15,treatment:{kind:'sharp'}}
]});
const finite=n=>typeof n==='number'&&Number.isFinite(n)&&Math.abs(n)<=1e9;
const astCoord=c=>typeof c==='number'?(finite(c)?c:(()=>{throw Error('PATH2D_NONFINITE')})()):validateExpressionAst(c);
export function validatePath2D(path){
 if(!path||typeof path!=='object'||Array.isArray(path)||Object.keys(path).some(k=>!['contract','pathUid','units','coordinateFrame','closed','points','mirror','shape'].includes(k)))throw Error('PATH2D_FIELDS_INVALID');
 if(!isPath2DContract(path.contract)||path.shape&&path.contract!==PATH2D_SEMANTIC_CONTRACT||path.units!=='mm'||path.coordinateFrame!=='LOCAL_UV'||typeof path.pathUid!=='string'||!path.pathUid.trim()||typeof path.closed!=='boolean')throw Error('PATH2D_CONTRACT_INVALID');
 const pts=path.points,min=path.closed?3:2;
 if(!Array.isArray(pts)||(!path.shape&&(pts.length<min||pts.length>256)))throw Error('PATH2D_POINT_COUNT');
 const uids=new Set([path.pathUid]);
 if(path.shape){if(!path.closed||pts.length||!['circle','ellipse'].includes(path.shape.kind)||path.mirror?.enabled)throw Error('PATH2D_SEMANTIC_SHAPE_CONFLICT');validateShape2D(path.shape,uids);}
 if(path.mirror){validateMirrorRule(path.mirror,uids);if(path.mirror.enabled&&(path.closed||pts.length>128))throw Error('PATH2D_MIRROR_OPEN_PATH_REQUIRED');}
 for(const [i,p] of pts.entries()){
  if(!p||typeof p!=='object'||Object.keys(p).some(k=>!['pointUid','u','v','treatment'].includes(k)))throw Error('PATH2D_POINT_FIELDS');
  if(typeof p.pointUid!=='string'||!p.pointUid||uids.has(p.pointUid))throw Error('PATH2D_POINT_UID');uids.add(p.pointUid);
  astCoord(p.u);astCoord(p.v);
  if(!p.treatment||!['sharp','smooth','fillet','chamfer'].includes(p.treatment.kind))throw Error('PATH2D_POINT_BEHAVIOR');
  validatePointBehavior(p.treatment);
  if(!path.closed&&(i===0||i===pts.length-1)&&['fillet','chamfer'].includes(p.treatment.kind))throw Error('PATH2D_ENDPOINT_TREATMENT');
 }
 return path;
}
export function evaluatePath2D(path,inputs={}){
 validatePath2D(path);
 const coord=value=>{const q=typeof value==='number'?{value,type:'length'}:evaluateExpression(value,inputs);if(q.type!=='length'||!finite(q.value))throw Error('PATH2D_COORDINATE_DIMENSION');return q.value};
 const authored=path.shape?resolveShape2D(path.shape,inputs).map(p=>({pointUid:p.pointUid,u:p.u,v:p.v,behavior:'sharp',treatment:{kind:'sharp'}})):
   path.points.map(p=>({pointUid:p.pointUid,u:coord(p.u),v:coord(p.v),behavior:p.treatment.kind,treatment:p.treatment}));
 const pointsForCurve=expandPathMirror(authored,path.mirror,inputs);
 const hasTreatments=pointsForCurve.some(p=>['fillet','chamfer'].includes(p.treatment.kind));
 const curve=hasTreatments?resolvePointBehaviors(pointsForCurve,null,inputs,{closed:path.closed,returnCurve:true}):buildCurve2D(pointsForCurve,{closed:path.closed});
 const points=sampleCurve2D(curve,{chordErrorMm:.05,maxPoints:8192});
 return {pathUid:path.pathUid,closed:path.closed,curve,points};
}
// Path symmetry is a JOINED continuation of one open path, not a second path or a region.
// The last authored point lies on the mirror axis; the mirrored reverse excludes that
// seam point. Virtual point UIDs and samples remain strictly derived.
export function expandPathMirror(points,mirror,inputs={}){
 if(!mirror?.enabled)return points;
 const axis=mirrorAxisValue(mirror,inputs),key=mirror.axis==='U'?'u':'v';
 if(Math.abs(points.at(-1)[key]-axis)>1e-6)throw Error('PATH2D_MIRROR_SEAM_OFF_AXIS');
 const suffix='__mirror__'+mirror.ruleUid;
 return [...points,...points.slice(0,-1).reverse().map(p=>({...p,pointUid:p.pointUid+suffix,
  u:key==='u'?2*axis-p.u:p.u,v:key==='v'?2*axis-p.v:p.v}))];
}
export function togglePathMirror(path){
 const next=structuredClone(path);if(next.mirror?.enabled)next.mirror.enabled=false;
 else if(next.closed||next.shape)throw Error('PATH2D_MIRROR_OPEN_PATH_REQUIRED');
 else if(next.mirror){next.mirror.enabled=true;next.mirror.coordinate=structuredClone(next.points.at(-1)[next.mirror.axis==='U'?'u':'v']);}
 else next.mirror={ruleUid:'mirror_'+next.pathUid,axis:'U',coordinate:structuredClone(next.points.at(-1).u),enabled:true};
 return validatePath2D(next);
}
export function setPathMirrorAxis(path,axis){
 if(!['U','V'].includes(axis))throw Error('PATH2D_MIRROR_AXIS');
 const next=structuredClone(path);if(!next.mirror)throw Error('PATH2D_MIRROR_MISSING');
 next.mirror.axis=axis;next.mirror.coordinate=structuredClone(next.points.at(-1)[axis==='U'?'u':'v']);
 return validatePath2D(next);
}
export function setPathMirrorCoordinate(path,value){
 const next=structuredClone(path);if(!next.mirror)throw Error('PATH2D_MIRROR_MISSING');
 const key=next.mirror.axis==='U'?'u':'v';next.mirror.coordinate=structuredClone(value);
 next.points.at(-1)[key]=structuredClone(value);return validatePath2D(next);
}
// Draw tools create ONE authoring trajectory in the Path2D source. They do not
// create Boolean regions or persist an additional, competing shape model.
export function replacePathWithPrimitive(path,kind,start,end,{sides=6}={}){
 if(!['rectangle','circle','ellipse','regularPolygon'].includes(kind))throw Error('PATH2D_DRAW_PRIMITIVE_UNKNOWN');
 const [a,b]=[start,end];if(![...a,...b].every(v=>finite(v)))throw Error('PATH2D_DRAW_COORDINATE');
 let positions=[];
 if(kind==='rectangle'){
  if(Math.abs(a[0]-b[0])<1e-3||Math.abs(a[1]-b[1])<1e-3)throw Error('PATH2D_DRAW_DEGENERATE');
  positions=[[a[0],a[1]],[b[0],a[1]],[b[0],b[1]],[a[0],b[1]]];
 }else if(kind==='regularPolygon'){
  if(!Number.isInteger(sides)||sides<3||sides>64)throw Error('PATH2D_REGULAR_SIDES_RANGE');
  const r=Math.hypot(b[0]-a[0],b[1]-a[1]);if(r<.001)throw Error('PATH2D_DRAW_DEGENERATE');
  positions=Array.from({length:sides},(_,i)=>[a[0]+r*Math.cos(i*2*Math.PI/sides),a[1]+r*Math.sin(i*2*Math.PI/sides)]);
 }else{
  const cx=kind==='circle'?a[0]:(a[0]+b[0])/2,cy=kind==='circle'?a[1]:(a[1]+b[1])/2;
  const ru=kind==='circle'?Math.hypot(b[0]-a[0],b[1]-a[1]):Math.abs(b[0]-a[0])/2;
  const rv=kind==='circle'?ru:Math.abs(b[1]-a[1])/2;
  if(ru<.001||rv<.001)throw Error('PATH2D_DRAW_DEGENERATE');
  // Circle/Ellipse is authored exclusively as center + radii below.
  // Tessellation is derived by the existing semantic shape evaluator.
 }
 if(path.mirror?.enabled)throw Error('PATH2D_MIRROR_DISABLE_BEFORE_CLOSED_PRIMITIVE');
 const next=structuredClone(path);next.closed=true;next.contract=PATH2D_CONTRACT;delete next.shape;
 if(kind==='circle'||kind==='ellipse'){const radius=kind==='circle'?Math.hypot(b[0]-a[0],b[1]-a[1]):null;
  next.contract=PATH2D_SEMANTIC_CONTRACT;next.points=[];next.shape=semanticShape(kind,next.pathUid+'_shape',kind==='circle'?{centerU:a[0],centerV:a[1],radius}:{centerU:(a[0]+b[0])/2,centerV:(a[1]+b[1])/2,radiusU:Math.abs(b[0]-a[0])/2,radiusV:Math.abs(b[1]-a[1])/2});return validatePath2D(next);}
 next.points=positions.map(([u,v],i)=>({pointUid:`${next.pathUid}_primitive_${i+1}`,u,v,treatment:{kind:'sharp'}}));
 return validatePath2D(next);
}
export function setPathShapeField(path,field,value){
 const next=structuredClone(path);if(!next.shape||!['centerU','centerV','radius','radiusU','radiusV'].includes(field)||!(field in next.shape))throw Error('PATH2D_SHAPE_FIELD');
 next.shape[field]=value;return validatePath2D(next);
}
export function offsetPathShape(path,du,dv){
 const next=structuredClone(path);if(!next.shape||!Number.isFinite(du)||!Number.isFinite(dv))throw Error('PATH2D_SHAPE_MOVE');
 for(const [field,delta] of [['centerU',du],['centerV',dv]]){const value=next.shape[field];if(Math.abs(delta)>1e-12)next.shape[field]=typeof value==='number'?value+delta:{op:'add',args:[value,{const:delta,type:'length'}]};}
 return validatePath2D(next);
}
export function setPathPoint(path,uid,field,value){
 if(!['u','v'].includes(field))throw Error('PATH2D_FIELD_INVALID');
 const next=structuredClone(path),p=next.points.find(p=>p.pointUid===uid);if(!p)throw Error('PATH2D_POINT_NOT_FOUND');p[field]=value;if(next.mirror?.enabled&&p===next.points.at(-1)&&field===(next.mirror.axis==='U'?'u':'v'))next.mirror.coordinate=structuredClone(value);return validatePath2D(next);
}
export function setPathPointBehavior(path,uid,kind,size){
 if(!['sharp','smooth','fillet','chamfer'].includes(kind))throw Error('PATH2D_POINT_BEHAVIOR');
 const next=structuredClone(path),p=next.points.find(p=>p.pointUid===uid);if(!p)throw Error('PATH2D_POINT_NOT_FOUND');
 const old=p.treatment;
 p.treatment=kind==='fillet'?{kind,radiusMm:size??(old.kind===kind?old.radiusMm:2)}:kind==='chamfer'?{kind,setbackMm:size??(old.kind===kind?old.setbackMm:2)}:{kind};
 return validatePath2D(next);
}
export function setPathClosed(path,closed){
 if(path.shape)throw Error('PATH2D_SEMANTIC_SHAPE_CLOSED');if(typeof closed!=='boolean')throw Error('PATH2D_CLOSED_INVALID');const next=structuredClone(path);next.closed=closed;return validatePath2D(next);
}
export function insertPathPoint(path,afterUid,point){
 const next=structuredClone(path);if(next.shape)throw Error('PATH2D_SHAPE_CONVERT_REQUIRED');const idx=next.points.findIndex(p=>p.pointUid===afterUid);if(idx<0)throw Error('PATH2D_POINT_NOT_FOUND');next.points.splice(idx+1,0,point);return validatePath2D(next);
}
export function removePathPoint(path,uid){
 const next=structuredClone(path);if(next.shape)throw Error('PATH2D_SHAPE_CONVERT_REQUIRED');const idx=next.points.findIndex(p=>p.pointUid===uid);if(idx<0)throw Error('PATH2D_POINT_NOT_FOUND');next.points.splice(idx,1);return validatePath2D(next);
}
export function offsetPathPoint(path,uid,du,dv){
 if(!finite(du)||!finite(dv))throw Error('PATH2D_DELTA_INVALID');
 const next=structuredClone(path),p=next.points.find(p=>p.pointUid===uid);if(!p)throw Error('PATH2D_POINT_NOT_FOUND');
 for(const [key,delta] of [['u',du],['v',dv]])if(Math.abs(delta)>1e-12){
  if(typeof p[key]==='number')p[key]+=delta;
  else p[key]={op:'add',args:[p[key],{const:delta,type:'length'}]};
  if(next.mirror?.enabled&&p===next.points.at(-1)&&key===(next.mirror.axis==='U'?'u':'v'))next.mirror.coordinate=structuredClone(p[key]);
 }
 return validatePath2D(next);
}
export function remapPathInputs(path,mapping){
 const next=structuredClone(path);
 const visit=v=>{if(!v||typeof v!=='object'||Array.isArray(v))return;if(Object.hasOwn(v,'input')){if(!mapping.has(v.input))throw Error('PATH2D_CLIPBOARD_INPUT_MISSING');v.input=mapping.get(v.input)}if(Array.isArray(v.args))v.args.forEach(visit)};
 for(const p of next.points){visit(p.u);visit(p.v);visit(p.treatment.radiusMm);visit(p.treatment.setbackMm)}
 if(next.shape)for(const field of ['centerU','centerV','radius','radiusU','radiusV'])visit(next.shape[field]);if(next.mirror)visit(next.mirror.coordinate);return validatePath2D(next);
}
