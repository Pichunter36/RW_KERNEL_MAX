/** I6-C/C2: pure renderer-independent Direct 2.0 gestures (mm, RH Z-up).
 * Gesture measurements come from a frozen pointer ray / analytic work plane.
 * All deltas are absolute from pointerdown, never accumulated preview deltas.
 * No WebGL/Three/DX12, no document writes, no authoring history.
 */
import {planDirectPrimitiveFormC0} from './direct_primitive_c0.js';
import {viewportScreenRay} from '../viewport_projection.js';
import {worldMatrices,matVector,matPoint,matInverse,vsub,vadd,vmul,dot,cross,norm,qmul,qaxis,qfromEuler,qeuler} from '../transform_math.js';
const valid3=v=>Array.isArray(v)&&v.length===3&&v.every(Number.isFinite);
const assert=(ok,code)=>{if(!ok)throw Error(code);};
const clamp=(n,a,b)=>Math.min(b,Math.max(a,n));
const signedAngle=(axis,from,to)=>Math.atan2(dot(axis,cross(from,to)),dot(from,to))*180/Math.PI;
const normalized=v=>{const l=Math.hypot(...v);assert(Number.isFinite(l)&&l>1e-8,'DIRECT_C2_DEGENERATE_AXIS');return vmul(v,1/l);};
function intersect(ray,plane){const denom=dot(ray.dir,plane.normal);
 if(Math.abs(denom)<.08)return null;
 const t=dot(vsub(plane.anchor,ray.origin),plane.normal)/denom;
 if(!Number.isFinite(t)||Math.abs(t)>1e8)return null;
 return vadd(ray.origin,vmul(ray.dir,t));
}
const normalizeMode=s=>['OFF','STEP','GRID'].includes(s?.mode)?s.mode:s?.enabled?'STEP':'OFF';
export function snapDirectC2(value,{mode='OFF',spacingMM=1,rotationStepDeg=15}={},type='FORM'){
 assert(Number.isFinite(value)&&Number.isFinite(spacingMM)&&spacingMM>0&&Number.isFinite(rotationStepDeg)&&rotationStepDeg>0,'DIRECT_C2_SNAP_INVALID');
 assert(['OFF','STEP','GRID'].includes(mode),'DIRECT_C2_SNAP_INVALID');
 if(mode==='OFF'||(mode==='GRID'&&type==='FORM'))return value;
 // GRID is world-space absolute snapping for position, not a second geometry field origin.
 const step=type==='ROTATE'?rotationStepDeg:spacingMM;
 return Math.sign(value)*Math.floor(Math.abs(value)/step+0.5+1e-12)*step;
}
export function startDirectGestureC2({object,objects,handle,camera,pointer,baseRevision,placement=null}={}){
 assert(object&&object.id===handle?.targetRef&&Array.isArray(objects)&&objects.some(o=>o.id===object.id),'DIRECT_C2_TARGET_INVALID');
 assert(handle.gestureEnabled===true&&['direct_form','direct_micro_move','direct_micro_rotate'].includes(handle.kind),'DIRECT_C2_HANDLE_UNAVAILABLE');
 assert(Number.isSafeInteger(baseRevision)&&baseRevision>=0,'DIRECT_C2_REVISION_REQUIRED');
 assert(camera&&valid3(camera.depth)&&valid3(camera.origin)&&Number.isFinite(pointer?.x)&&Number.isFinite(pointer?.y),'DIRECT_C2_CAMERA_INVALID');
 const world=worldMatrices(objects).get(object.id);
 const axis=normalized(matVector(world,[0,1,2].map(i=>i===handle.axis?1:0)));
 const outward=handle.kind==='direct_form'?vmul(axis,handle.side):axis;
 const anchor=handle.kind==='direct_micro_rotate'?matPoint(world,object.pivot||[0,0,0]):[...handle.center];
 // FORM/MOVE require a plane containing the edit axis, almost facing the camera.
 // For ROTATE, the work plane is normal to the local rotation axis.
 const viewToward=normalized(vmul(camera.depth,-1));
 const projected=vsub(viewToward,vmul(axis,dot(viewToward,axis)));
 if(handle.kind!=='direct_micro_rotate')assert(Math.hypot(...projected)>.1,'DIRECT_C2_ORBIT_TO_EDIT_AXIS');
 const plane={anchor,normal:handle.kind==='direct_micro_rotate'?axis:normalized(projected)};
 const start=intersect(viewportScreenRay(camera,pointer.x,pointer.y),plane);
 assert(start,'DIRECT_C2_RAY_PLANE_DEGENERATE');
 if(handle.kind==='direct_micro_rotate')assert(Math.hypot(...vsub(start,anchor))>1e-5,'DIRECT_C2_ROTATE_CENTRE_DEGENERATE');
 const frozen=structuredClone(object);
 const base={kind:handle.kind,objectId:object.id,handle:Object.freeze({...handle}),baseRevision,
  startObject:frozen,objectsSnapshot:objects.map(o=>o.id===object.id?frozen:structuredClone(o)),
  axis:Object.freeze(axis),outward:Object.freeze(outward),plane:Object.freeze(plane),start:Object.freeze(start),
  camera:Object.freeze({...camera}),placement,previousDelta:0};
 return Object.freeze(base);
}
export function updateDirectGestureC2(session,{x,y},snap={}){
 assert(session&&Number.isFinite(x)&&Number.isFinite(y),'DIRECT_C2_POINTER_INVALID');
 const point=intersect(viewportScreenRay(session.camera,x,y),session.plane);
 if(!point)return null;
 const s=session,kind=s.kind,source=s.startObject;
 const mode=normalizeMode(snap);
 if(kind==='direct_form'){
  const deltaRaw=dot(vsub(point,s.start),s.outward);
  const param=source.construction?.interfaceParameters?.find(p=>p.uid===s.handle.parameterUid);
  const node=source.construction?.nodes?.find(n=>n.id===s.handle.sourceNodeId);
  const field=param?.owner?.parameterId;
  const current=node?.parameters?.[field],axisLength=Math.hypot(...matVector(worldMatrices(s.objectsSnapshot).get(source.id),[0,1,2].map(i=>i===s.handle.axis?1:0)));
  assert(Number.isFinite(current)&&axisLength>1e-8,'DIRECT_C2_SOURCE_CHANGED');
  const wanted=snapDirectC2(deltaRaw,{mode,spacingMM:snap.spacingMM??snap.move??1,rotationStepDeg:snap.rotate??15},'FORM');
  const min=Math.max(.001,Number(param.min??.001));const max=Number(param.max??1e8);
  const delta=clamp(wanted,(min-current)*axisLength,(max-current)*axisLength);
  if(Math.abs(delta)<1e-7)return {kind:'FORM',delta:0,plan:null};
  const plan=planDirectPrimitiveFormC0({object:source,objects:s.objectsSnapshot,
   parameterUid:s.handle.parameterUid,axis:s.handle.axis,side:s.handle.side,deltaMM:delta,baseRevision:s.baseRevision});
  return {kind:'FORM',delta,plan};
 }
 if(kind==='direct_micro_move'){
  const raw=dot(vsub(point,s.start),s.axis);
  let delta=snapDirectC2(raw,{mode,spacingMM:snap.spacingMM??snap.move??1,rotationStepDeg:snap.rotate??15},'MOVE');
  if(mode==='GRID'){
   const origin=matPoint(worldMatrices(s.objectsSnapshot).get(source.id),source.pivot||[0,0,0]);
   const startScalar=dot(origin,s.axis),step=snap.spacingMM??snap.move??1;
   const snapped=Math.sign(startScalar+raw)*Math.floor(Math.abs(startScalar+raw)/step+.5+1e-12)*step;
   delta=snapped-startScalar;
  }
  const parent=source.parent?worldMatrices(s.objectsSnapshot).get(source.parent):null;
  const translate=parent?matVector(matInverse(parent),vmul(s.axis,delta)):vmul(s.axis,delta);
  const position=vadd(source.position,translate);
  assert(valid3(position)&&position.every(v=>Math.abs(v)<=1e8),'DIRECT_C2_POSITION_RANGE');
  return {kind:'MOVE',delta,transform:{id:source.id,position,rotation:[...source.rotation],scale:[...source.scale]}};
 }
 const to=vsub(point,s.plane.anchor),from=vsub(s.start,s.plane.anchor);
 let angle=signedAngle(s.axis,normalized(from),normalized(to));
 angle=snapDirectC2(angle,{mode,spacingMM:snap.spacingMM??snap.move??1,rotationStepDeg:snap.rotate??15},'ROTATE');
 const rotation=qeuler(qmul(qfromEuler(source.rotation),qaxis([0,1,2].map(i=>i===s.handle.axis?1:0),angle*Math.PI/180)));
 assert(valid3(rotation),'DIRECT_C2_ROTATION_INVALID');
 return {kind:'ROTATE',delta:angle,transform:{id:source.id,position:[...source.position],rotation,scale:[...source.scale]}};
}
