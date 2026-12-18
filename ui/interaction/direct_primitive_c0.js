/** I6-C/C0: immutable semantic source resolution and absolute FORM plan.
 * Pure authoring math (mm, RH Z-up), no WebGL/Three/DX12 dependency.
 * RW_KERNEL/MAX document is authority; these previews are not mutations.
 */
import {matVector,worldMatrices,qfromEuler,qrotate} from '../transform_math.js';
const SPEC=Object.freeze({
 'rw.geometry.box':{op:'rw.operation.primitive.box',kind:'BOX',fields:['width','depth','height']},
 'rw.geometry.cylinder':{op:'rw.operation.primitive.cylinder',kind:'CYLINDER',fields:['radius','radius','height']},
});
const finiteVector=(a)=>Array.isArray(a)&&a.length===3&&a.every(v=>Number.isFinite(v));
const invariant=(condition,code)=>{if(!condition)throw Error(code)};
const singleNode=(graph,spec)=>{
 invariant(Array.isArray(graph?.nodes)&&graph.nodes.length===2&&
   Array.isArray(graph?.connections)&&graph.connections.length===1,'DIRECT_C0_COMPLEX_GRAPH');
 const nodes=graph.nodes.filter(n=>n.operationId===spec.op);
 invariant(nodes.length===1,'DIRECT_C0_SOURCE_AMBIGUOUS');
 const n=nodes[0],c=graph.connections[0];
 invariant(graph.nodes.some(x=>x.id===graph.outputNode&&x.operationId==='rw.operation.output.geometry')&&
   c.fromNode===n.id&&c.toNode===graph.outputNode&&c.fromPort==='geometry','DIRECT_C0_COMPLEX_GRAPH');
 return n;
};
export function resolveDirectPrimitiveC0(object){
 const spec=SPEC[object?.typeId];invariant(spec,'DIRECT_C0_PRIMITIVE_UNSUPPORTED');
 const graph=object?.construction;
 const n=singleNode(graph,spec);
 invariant(finiteVector(object.position)&&finiteVector(object.rotation)&&finiteVector(object.scale)&&
  object.scale.every(v=>v>=.0001)&&finiteVector(object.pivot||[0,0,0]),'DIRECT_C0_TRANSFORM_INVALID');
 const parameters=[];
 for(const field of new Set(spec.fields)){
  const candidates=(graph.interfaceParameters||[]).filter(p=>p.owner?.nodeId===n.id&&p.owner?.parameterId===field);
  invariant(candidates.length===1,'DIRECT_C0_OWNER_AMBIGUOUS');
  const p=candidates[0];
  invariant(p.editable===true&&p.valueType==='length'&&p.unit==='mm'&&p.directHandle&&
    (p.visibility==='public'||p.visibility==='advanced')&&
    (p.directHandle.axis===(spec.kind==='CYLINDER'&&field==='radius'?0:spec.fields.indexOf(field)))&&
    !graph.connections.some(c=>c.toNode===n.id&&c.toPort===field),'DIRECT_C0_AUTHORITY_UNAVAILABLE');
  const value=n.parameters?.[field];
  invariant(Number.isFinite(value)&&value>0,'DIRECT_C0_DIMENSION_INVALID');
  parameters.push(Object.freeze({field,parameterUid:p.uid,value,min:p.min??.001,max:p.max??1e8}));
 }
 return Object.freeze({objectId:object.id,kind:spec.kind,sourceNodeId:n.id,
  parameters:Object.freeze(parameters),operationId:spec.op});
}
export function planDirectPrimitiveFormC0({object,objects,parameterUid,axis,side,deltaMM,baseRevision}){
 const source=resolveDirectPrimitiveC0(object);
 invariant(Number.isInteger(axis)&&axis>=0&&axis<3&&[-1,1].includes(side)&&
  Number.isFinite(deltaMM)&&deltaMM!==0&&Math.abs(deltaMM)<=1e8,'DIRECT_C0_HANDLE_INVALID');
 invariant(Number.isSafeInteger(baseRevision)&&baseRevision>=0,'DIRECT_C0_REVISION_REQUIRED');
 const field=source.kind==='BOX'?['width','depth','height'][axis]:axis===2?'height':'radius';
 const p=source.parameters.find(p=>p.field===field);
 invariant(p&&p.parameterUid===parameterUid,'DIRECT_C0_PARAMETER_MISMATCH');
 const mode=source.kind==='BOX'?'BOX_FACE':axis===2?'CYL_CAP':'RADIUS';
 const byId=new Map(objects.map(o=>[o.id,o]));
 invariant(byId.get(object.id)===object,'DIRECT_C0_OBJECT_NOT_IN_SCENE');
 for(let p=object.parent,seen=new Set([object.id]);p;){
  invariant(!seen.has(p)&&byId.has(p),'DIRECT_C0_PARENT_INVALID');
  seen.add(p);p=byId.get(p).parent;
 }
 const world=worldMatrices(objects).get(object.id);
 invariant(world,'DIRECT_C0_OBJECT_NOT_IN_SCENE');
 const unit=[0,0,0];unit[axis]=1;
 const worldAxis=matVector(world,unit),worldAxisLength=Math.hypot(...worldAxis);
 invariant(Number.isFinite(worldAxisLength)&&worldAxisLength>1e-8,'DIRECT_C0_SINGULAR_AXIS');
 const nextValue=p.value+deltaMM/worldAxisLength;
 invariant(Number.isFinite(nextValue)&&nextValue>=Math.max(p.min,.001)&&nextValue<=p.max,'DIRECT_C0_DIMENSION_RANGE');
 const position=[...object.position];
 if(mode!=='RADIUS'){
  const local=[0,0,0];local[axis]=side*(nextValue-p.value)*object.scale[axis]/2;
  const shift=qrotate(qfromEuler(object.rotation),local);
  for(let i=0;i<3;i++)position[i]+=shift[i];
 }
 invariant(finiteVector(position)&&position.every(v=>Math.abs(v)<=1e8),'DIRECT_C0_POSITION_RANGE');
 return Object.freeze({source,mode,field,oldValue:p.value,newValue:nextValue,
  newPosition:Object.freeze(position),
  command:Object.freeze({id:'graph.direct_primitive_form',target:object.id,
   payload:Object.freeze({baseRevision,parameterUid,axis,side,deltaMM,mode})})});
}
