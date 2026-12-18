// RW_SEMANTIC_PROFILE_2D A1. Pure parametric authoring geometry; no DOM or second expression engine.
import {evaluateExpression,validateExpressionAst} from './typed_expression.js';
export const REGULAR_POLYGON_SIZE_MODES=Object.freeze(['circumradius','inradius','edge','acrossFlats']);
export const shapeFieldDimension=field=>field==='sides'?'scalar':field==='rotation'?'angle':'length';
export const SHAPE_FIELDS=Object.freeze({circle:['centerU','centerV','radius'],ellipse:['centerU','centerV','radiusU','radiusV'],rectangle:['centerU','centerV','width','height'],regularPolygon:['centerU','centerV','sides','size','rotation']});
export const shapeFields=shape=>SHAPE_FIELDS[shape?.kind]||[];
export function semanticShape(kind,shapeUid,values={}){
 if(!SHAPE_FIELDS[kind]||typeof shapeUid!=='string'||!shapeUid.trim())throw Error('PROFILE2D_SHAPE_KIND');
 const defaults={centerU:0,centerV:0,radius:10,radiusU:10,radiusV:6,width:20,height:20,sides:6,size:10,rotation:0};
 return {shapeUid,kind,...Object.fromEntries(SHAPE_FIELDS[kind].map(name=>[name,values[name]??defaults[name]])),...(kind==='regularPolygon'?{sizeMode:values.sizeMode||'circumradius'}:{})};
}
export function validateShape2D(shape,seen=new Set()){
 const fields=shapeFields(shape);if(!fields.length)throw Error('PROFILE2D_SHAPE_KIND');
 if(typeof shape.shapeUid!=='string'||!shape.shapeUid.trim()||seen.has(shape.shapeUid))throw Error('PROFILE2D_SHAPE_UID');seen.add(shape.shapeUid);
 if(Object.keys(shape).some(k=>!['shapeUid','kind',...fields,...(shape.kind==='regularPolygon'?['sizeMode']:[])].includes(k)))throw Error('PROFILE2D_SHAPE_FIELD_UNKNOWN');
 if(shape.kind==='regularPolygon'&&!REGULAR_POLYGON_SIZE_MODES.includes(shape.sizeMode))throw Error('PROFILE2D_REGULAR_SIZE_MODE');
 for(const name of fields){const expr=shape[name];if(typeof expr==='number'){if(!Number.isFinite(expr))throw Error('PROFILE2D_SHAPE_NONFINITE');}else if(expr&&typeof expr==='object'&&!Array.isArray(expr)){validateExpressionAst(expr)}else throw Error('PROFILE2D_SHAPE_EXPRESSION_INVALID');}
 return shape;
}
export function resolveShapeProperties(shape,inputs={}){
 validateShape2D(shape);const result={};
 const typedInputs=Object.fromEntries(Object.entries(inputs).map(([id,q])=>[id,q?.type==='integer'?{...q,type:'scalar'}:q]));
 for(const name of shapeFields(shape)){const expr=shape[name],type=shapeFieldDimension(name),q=typeof expr==='number'?{type,value:expr}:evaluateExpression(expr,typedInputs);
  if((q.type==='integer'?'scalar':q.type)!==type||!Number.isFinite(q.value)||Math.abs(q.value)>1e9)throw Error('PROFILE2D_SHAPE_DIMENSION');
  result[name]=name==='sides'&&typeof expr!=='number'?Math.floor(q.value+0.5):q.value;}
 if(shape.kind==='regularPolygon'){if(!Number.isInteger(result.sides)||result.sides<3||result.sides>64)throw Error('PROFILE2D_REGULAR_SIDES_RANGE');if(result.size<=.001)throw Error('PROFILE2D_SHAPE_SIZE');if(shape.sizeMode==='acrossFlats'&&result.sides%2)throw Error('PROFILE2D_REGULAR_ACROSS_FLATS_EVEN_ONLY');}
 for(const field of ['radius','radiusU','radiusV','width','height'])if(Object.hasOwn(result,field)&&result[field]<=.001)throw Error('PROFILE2D_SHAPE_SIZE');
 return result;
}
export function resolveShape2D(shape,inputs={}){
 const p=resolveShapeProperties(shape,inputs),uid=shape.shapeUid;
 if(shape.kind==='regularPolygon'){const n=p.sides,a=Math.PI/n;const r=shape.sizeMode==='circumradius'?p.size:shape.sizeMode==='inradius'?p.size/Math.cos(a):shape.sizeMode==='edge'?p.size/(2*Math.sin(a)):p.size/(2*Math.cos(a));
  if(!Number.isFinite(r)||r<=.001||r>1e9)throw Error('PROFILE2D_SHAPE_SIZE');
  return Array.from({length:n},(_,i)=>{const theta=(p.rotation+i*360/n)*Math.PI/180;return {pointUid:uid+'_sample_'+i,u:p.centerU+r*Math.cos(theta),v:p.centerV+r*Math.sin(theta),treatment:{kind:'corner'}}});}
 if(shape.kind==='rectangle'){const {centerU:u,centerV:v,width:w,height:h}=p;
  return [[u-w/2,v-h/2],[u+w/2,v-h/2],[u+w/2,v+h/2],[u-w/2,v+h/2]].map(([a,b],i)=>({pointUid:uid+'_sample_'+i,u:a,v:b,treatment:{kind:'corner'}}));}
 const ru=shape.kind==='circle'?p.radius:p.radiusU,rv=shape.kind==='circle'?p.radius:p.radiusV;
 // Chord error <= .05 mm, minimum 16, cap 256; tessellation is NEVER serialized.
 const radius=Math.max(ru,rv),maxError=.05;const step=2*Math.acos(Math.max(-1,Math.min(1,1-maxError/radius)));
 const count=Math.max(16,Math.min(256,Math.ceil(2*Math.PI/step)));
 return Array.from({length:count},(_,i)=>{const t=i*2*Math.PI/count;return {pointUid:uid+'_sample_'+i,u:p.centerU+ru*Math.cos(t),v:p.centerV+rv*Math.sin(t),treatment:{kind:'corner'}}});
}
export function makeShapeLoop(loopUid,kind,values){return {loopUid,points:[],shape:semanticShape(kind,loopUid+'_shape',values)};}
export function convertShapeToPath(loop,inputs={}){if(!loop?.shape)throw Error('PROFILE2D_SHAPE_REQUIRED');const points=resolveShape2D(loop.shape,inputs);return {loopUid:loop.loopUid,points:points.map(p=>({...p}))};}
