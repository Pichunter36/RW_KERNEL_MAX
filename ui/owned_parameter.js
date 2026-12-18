// RW_KERNEL_MAX 0.5 F0.1 — a primitive owns its authored value.
// Typed incoming wires override evaluation only; they never write the owner.
import {PRIMITIVE_FIELDS} from './primitive_registry.generated.js';
export {PRIMITIVE_FIELDS} from './primitive_registry.generated.js';
export function ownedParameterUid(nodeId,fieldId){return `gp_${nodeId}_${fieldId}`}
export function addOwnedPrimitiveParameters(graph,nodeId){
 const node=graph.nodes.find(n=>n.id===nodeId);
 const fields=PRIMITIVE_FIELDS[node?.operationId]||[];
 if(!fields.length)return graph;
 graph.interfaceParameters??=[];
 for(const spec of fields){
  if(graph.interfaceParameters.some(p=>p.owner?.nodeId===nodeId&&p.owner?.parameterId===spec.id))continue;
  if(graph.interfaceParameters.length>=128)throw Error('GRAPH_INTERFACE_LIMIT');
  const uid=ownedParameterUid(nodeId,spec.id);
  if(graph.interfaceParameters.some(p=>p.uid===uid))throw Error('GRAPH_PARAMETER_UID_CONFLICT');
  const value=node.parameters?.[spec.id]??spec.initial;
  const valueType=spec.valueType||'length';
  graph.interfaceParameters.push({uid,label:spec.label,valueType,unit:valueType==='angle'?'deg':valueType==='integer'?'':'mm',defaultValue:value,
   min:spec.min??0.001,max:spec.max??1e8,animatable:true,visibility:'public',editable:true,
   owner:{nodeId,parameterId:spec.id},directHandle:spec.direct===false?null:{axis:spec.axis,extentFactor:spec.extentFactor,sign:1,dimensionAxes:spec.dimensionAxes},bindings:[]});
 }
 return graph;
}
export function authoredParameterValue(object,param){
 const owner=param?.owner;
 if(owner){const node=object?.construction?.nodes?.find(n=>n.id===owner.nodeId);
  if(!node||!Object.hasOwn(node.parameters||{},owner.parameterId))throw Error('GRAPH_PARAMETER_OWNER_MISSING');
  return node.parameters[owner.parameterId];}
 return object?.graphParameterValues?.[param.uid]??param.defaultValue;
}
export function isParameterDriven(graph,param){return Boolean(param?.owner&&graph?.connections?.some(c=>c.toNode===param.owner.nodeId&&c.toPort===param.owner.parameterId));}
export function setAuthoredParameter(graph,values,uid,value){
 const param=graph.interfaceParameters?.find(p=>p.uid===uid);if(!param)throw Error('GRAPH_PARAMETER_NOT_FOUND');
 if(!param.owner){values[uid]=value;return;}
 const node=graph.nodes.find(n=>n.id===param.owner.nodeId);if(!node)throw Error('GRAPH_PARAMETER_OWNER_MISSING');
 node.parameters[param.owner.parameterId]=value;
 param.defaultValue=value; // descriptor copy is metadata only; the node literal is authoritative.
 delete values[uid];
}
export function parameterNode(graph,uid){return graph.nodes.find(n=>n.operationId==='rw.operation.input.parameter'&&n.parameters?.parameterUid===uid)}
export function exposeOwnedParameter(graph,uid){
 const next=structuredClone(graph),p=next.interfaceParameters?.find(x=>x.uid===uid);
 if(!p?.owner)throw Error('GRAPH_PARAMETER_NOT_OWNED');
 const existing=parameterNode(next,uid);
 if(existing){existing.hiddenInGraph=!existing.hiddenInGraph;return next;}
 const target=next.nodes.find(n=>n.id===p.owner.nodeId);if(!target)throw Error('GRAPH_PARAMETER_OWNER_MISSING');
 let i=1,nodeId;do{nodeId=`parameter_${String(i++).padStart(4,'0')}`}while(next.nodes.some(n=>n.id===nodeId));
 next.nodes.push({id:nodeId,operationId:'rw.operation.input.parameter',parameters:{parameterUid:uid},position:[Math.max(0,target.position[0]-235),target.position[1]+24],hiddenInGraph:false});
 return next;
}

// A presentation link is NOT a typed graph connection. Creating a real wire
// from a parameter to its own source would form an evaluation cycle.
// The link is derived from ownership and a visible Parameter reference node.
export function ownedPresentationLinks(graph){
 const links=[];
 for(const p of graph?.interfaceParameters||[]){
  if(!p.owner)continue;
  const ref=parameterNode(graph,p.uid),owner=graph.nodes?.find(n=>n.id===p.owner.nodeId);
  if(!ref||ref.hiddenInGraph||!owner||owner.hiddenInGraph)continue;
  links.push({uid:p.uid,fromNode:ref.id,toNode:owner.id,toParameter:p.owner.parameterId});
 }
 return links;
}
// Resolve the displayed effective value for an owned parameter driven by an
// independent Parameter node. The local authored literal remains unchanged.
export function effectiveParameterValue(object,param,active=new Set()){
 if(!param)return undefined;
 if(active.has(param.uid))throw Error('GRAPH_PARAMETER_OWNER_CYCLE');
 active.add(param.uid);
 try{
  if(!param.owner)return authoredParameterValue(object,param);
  const graph=object?.construction,owner=param.owner;
  const wire=graph?.connections?.find(c=>c.toNode===owner.nodeId&&c.toPort===owner.parameterId);
  if(!wire)return authoredParameterValue(object,param);
  const from=graph.nodes.find(n=>n.id===wire.fromNode);
  if(from?.operationId!=='rw.operation.input.parameter')throw Error('GRAPH_PARAMETER_NONPARAMETER_OVERRIDE_UNRESOLVED');
  const upstream=graph.interfaceParameters?.find(p=>p.uid===from.parameters?.parameterUid);
  if(!upstream)throw Error('GRAPH_PARAMETER_REFERENCE_MISSING');
  return effectiveParameterValue(object,upstream,active);
 }finally{active.delete(param.uid);}
}
