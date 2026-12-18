// SP2D-B2: pure candidate authoring against canonical Profile2D/2.0 elements[].
// Native B3 clips the completed candidate; editor creates only authored shapes.
// No second document, custom geometry authority, or hidden source mutation.
import {makeShapeLoop} from './semantic_shape2d.js';
import {validateDefinition,resolveProfile2D} from './profile2d_model.js';

export const BOOLEAN_OPERATIONS=Object.freeze(['ADD','SUBTRACT']);
export const SHAPE_TOOLS=Object.freeze(['polygon','rectangle','circle','ellipse','regularPolygon']);

export function createBooleanDrawCandidate(profile,{kind,operation,loopUid,start,end,points,pointUids}={}){
 if(!BOOLEAN_OPERATIONS.includes(operation))throw Error('REGION_OPERATION_INVALID');
 if(!SHAPE_TOOLS.includes(kind))throw Error('REGION_SHAPE_TOOL_INVALID');
 if(typeof loopUid!=='string'||!loopUid.trim())throw Error('REGION_LOOP_UID_REQUIRED');
 const next=structuredClone(profile);
 let loop;
 if(kind==='polygon'){
  if(!Array.isArray(points)||points.length<3||points.length>256||!Array.isArray(pointUids)||pointUids.length!==points.length)throw Error('REGION_POLYGON_POINTS_INVALID');
  loop={loopUid,points:points.map(([u,v],i)=>({pointUid:pointUids[i],u,v,treatment:{kind:'corner'}}))};
 }else{
  if(!Array.isArray(start)||!Array.isArray(end)||!start.every(Number.isFinite)||!end.every(Number.isFinite))throw Error('REGION_DRAW_COORDINATES_INVALID');
  const [u0,v0]=start,[u1,v1]=end;
  const width=Math.abs(u1-u0),height=Math.abs(v1-v0),radius=Math.hypot(u1-u0,v1-v0);
  if(['circle','regularPolygon'].includes(kind)?radius<=.001:width<=.001||height<=.001)throw Error('REGION_SHAPE_SIZE_INVALID');
  loop=makeShapeLoop(loopUid,kind,{centerU:['circle','regularPolygon'].includes(kind)?u0:(u0+u1)/2,centerV:['circle','regularPolygon'].includes(kind)?v0:(v0+v1)/2,
   radius,width,height,radiusU:width/2,radiusV:height/2,sides:6,size:radius,rotation:0,sizeMode:'circumradius'});
 }
 if(next.elements.some(e=>e.loopUid===loopUid)&&!(operation==='ADD'&&next.elements[0].loopUid===loopUid))throw Error('REGION_ELEMENT_UID_CONFLICT');
 if(operation==='ADD'&&next.elements[0].loopUid===loopUid){
  // Explicitly targeting the same loop UID replaces that shape; a fresh UID appends another ADD.
  const old=next.elements[0];next.elements[0]={...loop,elementUid:old.elementUid,operation:'ADD'};
 }else {
  const elementUid='element_'+loopUid;
  next.elements.push({...loop,elementUid,operation});
 }
 // Reject malformed source definitions; native Region2D evaluates the resulting Boolean.
 validateDefinition(next);
 return next;
}

/** B3 geometry preview validator; source definitions remain canonical. */
export function validateNestedRegionCandidate(candidate,inputs={}){
 return resolveProfile2D(candidate,inputs);
}
