/** RW_KERNEL_MAX I6-C/C1 — renderer-neutral Direct 2.0 control frames.
 * Adapted from RW_GEOM 0.5.0-alpha.24 U3-A3 (direct-micro-controls.js):
 * stableDirectOctant / stableRotateEdgeFlips / camera-sector grammar.
 * RW_KERNEL/MAX canonical objects: millimetres, RH +Z, Cylinder axis +Z.
 * Absolutely NO WebGL/Three.js/HSSM data ownership or document mutations.
 * The C1 layout is reused by the C2 authoring gesture coordinator.
 */
import {resolveDirectPrimitiveC0} from './direct_primitive_c0.js';
import {worldMatrices,matInverse,matPoint,matVector,norm} from '../transform_math.js';
const valid3=a=>Array.isArray(a)&&a.length===3&&a.every(Number.isFinite);
const expect=(ok,code)=>{if(!ok)throw Error(code);};
const UNIT=a=>[0,1,2].map(i=>i===a?1:0);

/** U3-A3 hysteresis: near-face signs stay stable close to a camera-sector boundary.
 * Input coordinates and extents must be in the SAME semantic local millimetres.
 */
export function stableDirectOctant(viewLocal,previous=null,halfExtents=[1,1,1],deadband=.14){
 expect(valid3(viewLocal),'DIRECT_C1_CAMERA_INVALID');
 expect(valid3(halfExtents)&&halfExtents.every(v=>v>0),'DIRECT_C1_CAGE_INVALID');
 expect(Number.isFinite(deadband)&&deadband>=0&&deadband<=.5,'DIRECT_C1_SECTOR_HYSTERESIS_INVALID');
 expect(previous===null||(valid3(previous)&&previous.every(v=>v===1||v===-1)),'DIRECT_C1_OCTANT_INVALID');
 const distance=Math.hypot(...viewLocal);
 return viewLocal.map((v,i)=>{
  const natural=v<0?-1:1;
  if(!previous)return natural;
  const margin=Math.max(halfExtents[i]*deadband,distance*.10);
  return natural!==previous[i]&&Math.abs(v)>margin?natural:previous[i];
 });
}
/** Rotate handles occupy DIFFERENT adjacent edges from Move handles. */
export function stableRotateEdgeFlips(viewLocal,halfExtents,previous=null){
 expect(valid3(viewLocal),'DIRECT_C1_CAMERA_INVALID');
 expect(valid3(halfExtents)&&halfExtents.every(v=>v>0),'DIRECT_C1_CAGE_INVALID');
 return [0,1,2].map(axis=>{
  const [a,b]=[0,1,2].filter(i=>i!==axis);
  const score=i=>Math.abs(viewLocal[i])*halfExtents[i];
  const initial=score(a)<=score(b)?a:b,prior=previous?.[axis];
  if(prior!==a&&prior!==b)return initial;
  const alternate=prior===a?b:a;
  return score(prior)>score(alternate)*1.45?alternate:prior;
 });
}
export function advanceDirectCameraPlacement(viewLocal,halfExtents,{octant=null,edgeFlips=null}={}){
 const next=stableDirectOctant(viewLocal,octant,halfExtents);
 const changed=!octant||next.some((sign,axis)=>sign!==octant[axis]);
 return Object.freeze({octant:Object.freeze(next),
  edgeFlips:Object.freeze(changed||!edgeFlips?stableRotateEdgeFlips(viewLocal,halfExtents):[...edgeFlips]),
  sectorChanged:changed});
}
const coordinate=(source,field)=>{
 const entry=source.parameters.find(p=>p.field===field);
 expect(entry,'DIRECT_C1_PARAMETER_UNAVAILABLE');return entry;
};
function centerForMicro(kind,axis,signs,flips,ext,shape){
 const loc=ext.map((half,i)=>half*signs[i]);loc[axis]=0;
 if(kind==='ROTATE')loc[flips[axis]]*=-1;
 if(shape==='CYLINDER'){
  // RW_KERNEL Cylinder's axis is Z, unlike RW_GEOM's Y.
  // Intersect the virtual edge with the analytical circular sidewall.
  const radius=ext[0];
  const n=Math.hypot(loc[0],loc[1]);
  if(n>1e-9){loc[0]*=radius/n;loc[1]*=radius/n;}
 }
 return loc;
}
const freezingHandle=entry=>Object.freeze({...entry,
 center:Object.freeze(entry.center),end:Object.freeze(entry.end),dir:Object.freeze(entry.dir),
 color:Object.freeze(entry.color),semantic:Object.freeze(entry.semantic)});

/** Pure C1 frame from canonical semantic fields and ONE parent/world transform.
 * Camera values are from computeViewportProjection.info, never a WebGL camera.
 * previousPlacement is optional view-only state; no document/mesh topology writes.
 */
export function buildDirectPrimitiveControlFrameC1({object,objects,camera,previousPlacement=null}={}){
 expect(camera&&valid3(camera.origin)&&valid3(camera.depth)&&Number.isFinite(camera.k)&&camera.k>0,'DIRECT_C1_CAMERA_INVALID');
 expect(Array.isArray(objects)&&objects.length>0,'DIRECT_C1_SCENE_INVALID');
 expect(object&&typeof object.id==='string'&&objects.some(o=>o.id===object.id),'DIRECT_C1_TARGET_INVALID');
 expect(object.visible!==false&&object.locked!==true,'DIRECT_C1_TARGET_UNAVAILABLE');
 const source=resolveDirectPrimitiveC0(object);
 const w=worldMatrices(objects).get(object.id);expect(w,'DIRECT_C1_TARGET_INVALID');
 const inv=matInverse(w);
 // camera.origin is in WORLD mm; inverse(world) converts it to LOCAL mm.
 const eyeLocal=matPoint(inv,camera.origin);
 const ext=source.kind==='BOX'?
  ['width','depth','height'].map(f=>coordinate(source,f).value/2):
  [coordinate(source,'radius').value,coordinate(source,'radius').value,coordinate(source,'height').value/2];
 const placement=advanceDirectCameraPlacement(eyeLocal,ext,previousPlacement||{});
 const form=[];
 const modes=source.kind==='BOX'?
  [0,1,2].flatMap(axis=>[-1,1].map(side=>({axis,side,mode:'BOX_FACE'}))):
  [{axis:2,side:-1,mode:'CYL_CAP'},{axis:2,side:1,mode:'CYL_CAP'},
   ...[0,1].flatMap(axis=>[-1,1].map(side=>({axis,side,mode:'RADIUS'})))];
 for(const {axis,side,mode} of modes){
  const field=source.kind==='BOX'?['width','depth','height'][axis]:axis===2?'height':'radius';
  const parameter=coordinate(source,field),local=[0,0,0];local[axis]=side*ext[axis];
  const dir=norm(matVector(w,UNIT(axis))).map(v=>v*side),center=matPoint(w,local);
  form.push(freezingHandle({id:`form_${mode}_${axis}_${side>0?'plus':'minus'}`,kind:'direct_form',
   targetRef:object.id,center,end:[...center],dir,color:[.79,.81,.80],axis,side,mode,
   parameterUid:parameter.parameterUid,sourceNodeId:source.sourceNodeId,
   priority:40,hitRadiusCss:10,gestureEnabled:true,
   semantic:{family:'DIMENSION',verb:'FORM',authority:'TYPED_PARAMETER',parameterRef:parameter.parameterUid}}));
 }
 const micro=[];
 for(let axis=0;axis<3;axis++)for(const kind of ['MOVE','ROTATE']){
  const local=centerForMicro(kind,axis,placement.octant,placement.edgeFlips,ext,source.kind);
  const center=matPoint(w,local),dir=norm(matVector(w,UNIT(axis))).map(v=>v*(kind==='MOVE'?-placement.octant[axis]:1));
  micro.push(freezingHandle({id:`micro_${kind.toLowerCase()}_${axis}`,kind:kind==='MOVE'?'direct_micro_move':'direct_micro_rotate',
   targetRef:object.id,center,end:[...center],dir,axis,side:kind==='MOVE'?-placement.octant[axis]:0,
   priority:15,hitRadiusCss:9,color:kind==='MOVE'?[.55,.68,.52]:[.47,.58,.71],
   gestureEnabled:true,semantic:{family:'SPATIAL',verb:kind,authority:'TRANSFORM',parameterRef:null}}));
 }
 return Object.freeze({objectId:object.id,source,placement,halfExtentsMM:Object.freeze(ext),
  viewLocalMM:Object.freeze(eyeLocal),handles:Object.freeze([...form,...micro])});
}
