// DIRECT preview is derived from exactly the same authored graph/AST as commit.
// Never apply an extra dimensions-based scale to an already regenerated mesh.
import {previewProfilePoints,OP_PROFILE2D,OP_PROFILE2D_TO_RZ,OP_REVOLVE,OP_OUTPUT} from './construction_model.js';
import {previewRevolveMesh,profileBounds} from './profile_geometry.js';
// The runtime snapshot is a BodySet, even for a single Revolve output.
// Dispatch by the authored construction and the actual output graph, never by
// the resolved top-level geometry.kind alone. A uniform mesh-scale fallback is
// semantically wrong for unconstrained vertices in an edited Profile2D.
export function hasProfile2DConstruction(object){
 return Boolean(object?.construction?.nodes?.some(n=>n.operationId===OP_PROFILE2D));
}
export function supportsDirectProfilePreview(object){
 const graph=object?.construction;
 if(!graph||!hasProfile2DConstruction(object))return false;
 const nodes=graph.nodes||[],connections=graph.connections||[];
 const find=id=>nodes.find(n=>n.operationId===id);
 const source=find(OP_PROFILE2D),adapter=find(OP_PROFILE2D_TO_RZ),revolve=find(OP_REVOLVE),output=find(OP_OUTPUT);
 if(!source||!adapter||!revolve||!output)return false;
 const from=(toNode,toPort,fromNode,fromPort)=>connections.some(c=>c.toNode===toNode&&c.toPort===toPort&&c.fromNode===fromNode&&c.fromPort===fromPort);
 if(!from(adapter.id,'profile2d',source.id,'profile2d')||!from(revolve.id,'profile',adapter.id,'profile'))return false;
 // The output may transport one geometry, not a multi-body assembly or a
 // transformed Body. Other graph compositions need their own preview adapter.
 const outputs=connections.filter(c=>c.toNode===output.id);
 if(outputs.length!==1||outputs[0].fromNode!==revolve.id||outputs[0].fromPort!=='geometry')return false;
 if(object.kind==='revolve')return true; // browser-only fallback snapshot
 if(object.kind!=='body_set')return false;
 const bodies=object.bodies;
 if(!Array.isArray(bodies)||bodies.length!==1||object.bodyCount!==1)return false;
 const body=bodies[0];
 return body?.visible!==false&&body?.geometry?.kind==='revolve'&&
  Array.isArray(body.position)&&body.position.length===3&&body.position.every(v=>Number(v)===0);
}
export function previewDirectProfile(object,parameterUid,value){
 if(!supportsDirectProfilePreview(object))throw Error('DIRECT_PROFILE_PREVIEW_UNSUPPORTED');
 if(!Number.isFinite(value))throw Error('DIRECT_VALUE_NONFINITE');
 const p=object.construction.interfaceParameters?.find(p=>p.uid===parameterUid);
 if(!p||p.valueType!=='length'||p.editable===false)throw Error('DIRECT_PARAMETER_UNAVAILABLE');
 if(p.min!=null&&value<p.min||p.max!=null&&value>p.max)throw Error('DIRECT_PARAMETER_OUT_OF_RANGE');
 const next={...object,graphParameterValues:{...(object.graphParameterValues||{}),[parameterUid]:value}};
 const points=previewProfilePoints(next);if(!points)throw Error('DIRECT_PROFILE_UNRESOLVED');
 const revolve=next.construction.nodes.find(n=>n.operationId==='rw.operation.geometry.revolve');
 return {mesh:previewRevolveMesh(points,revolve?.parameters?.segments||48),dimensions:profileBounds(points)};
}
