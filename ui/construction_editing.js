import {remapPathInputs} from './path2d_model.js';
import {ownedParameterUid} from './owned_parameter.js';
// Graph selection/clipboard protocol: editor-only clipboard, graph-owned mutations.
// Clipboard excludes output and external links. Every paste gets new stable node/port IDs.
export function copyGraphSelection(graph,ids){
 const selected=new Set(ids);selected.delete(graph.outputNode);
 // An owned Parameter reference is a view of its owner. It cannot be
 // duplicated as a free-standing second representation of the same UID.
 for(const node of graph.nodes){
  if(!selected.has(node.id)||node.operationId!=='rw.operation.input.parameter')continue;
  const p=graph.interfaceParameters?.find(p=>p.uid===node.parameters?.parameterUid&&p.owner);
  if(p&&!selected.has(p.owner.nodeId))selected.delete(node.id);
 }
 const nodes=graph.nodes.filter(n=>selected.has(n.id)).map(n=>structuredClone(n));
 const connections=graph.connections.filter(c=>selected.has(c.fromNode)&&selected.has(c.toNode)).map(c=>structuredClone(c));
 const dynamicPorts=(graph.dynamicPorts||[]).filter(p=>selected.has(p.nodeId)).map(p=>structuredClone(p));
 return {version:1,nodes,connections,dynamicPorts};
}
// Mirrors RW_KERNEL's Profile2D clipboard remap. Only expression AST inputs
// are changed, not point UIDs, literal coordinates or unrelated node payload.
export function remapProfile2DInputs(profile,ports){
 const copied=structuredClone(profile);
 const visit=v=>{
  if(!v||typeof v!=='object'||Array.isArray(v))return v;
  if(Object.hasOwn(v,'input')){
   if(typeof v.input!=='string')throw Error('GRAPH_CLIPBOARD_PROFILE_PORT_INVALID');
   if(!ports.has(v.input))throw Error('GRAPH_CLIPBOARD_PROFILE_PORT_MISSING');
   v.input=ports.get(v.input);
  }
  if(Object.hasOwn(v,'args')){
   if(!Array.isArray(v.args))throw Error('GRAPH_CLIPBOARD_PROFILE_AST_INVALID');
   v.args.forEach(visit);
  }
  return v;
 };
 if(copied.mirror)visit(copied.mirror.coordinate);
 for(const r of copied.junctionTreatments||[]){visit(r.radiusMm);visit(r.setbackMm);}
 for(const loop of copied.elements){if(loop.cornerTreatment)visit(loop.cornerTreatment.radiusMm??loop.cornerTreatment.distanceMm);if(loop.mirror)visit(loop.mirror.coordinate);if(loop.repeat){for(const field of ['count','spacing','stepAngle','centerU','centerV'])if(Object.hasOwn(loop.repeat,field))visit(loop.repeat[field]);}for(const pt of loop.points){visit(pt.u);visit(pt.v);if(pt.treatment){visit(pt.treatment.radiusMm);visit(pt.treatment.setbackMm)}}if(loop.shape)for(const field of ['centerU','centerV','radius','radiusU','radiusV','width','height','sides','size','rotation'])if(Object.hasOwn(loop.shape,field))visit(loop.shape[field]);}
 return copied;
}
export function pasteGraphSelection(graph,clipboard,at){
 if(!clipboard||clipboard.version!==1||!Array.isArray(clipboard.nodes)||clipboard.nodes.length===0||clipboard.nodes.length>128)throw Error('GRAPH_CLIPBOARD_INVALID');
 const selectedIds=new Set(clipboard.nodes.map(n=>n.id));
 for(const node of clipboard.nodes){
  if(node.operationId!=='rw.operation.input.parameter')continue;
  const owned=graph.interfaceParameters?.find(p=>p.uid===node.parameters?.parameterUid&&p.owner);
  if(owned&&!selectedIds.has(owned.owner.nodeId))throw Error('GRAPH_CLIPBOARD_OWNED_REFERENCE_REQUIRES_OWNER');
 }
 const next=structuredClone(graph),ids=new Map(),portIds=new Map();
 let serial=1;const reserve=()=>{let id;do{id='node_'+String(serial++).padStart(4,'0')}while(next.nodes.some(n=>n.id===id));return id};
 const x0=Math.min(...clipboard.nodes.map(n=>n.position[0])),y0=Math.min(...clipboard.nodes.map(n=>n.position[1]));
 for(const item of clipboard.nodes){if(item.id===graph.outputNode||item.operationId==='rw.operation.output.geometry')throw Error('RESERVED_GRAPH_NODE');if(ids.has(item.id))throw Error('DUPLICATE_GRAPH_NODE');
  const n=structuredClone(item);n.id=reserve();ids.set(item.id,n.id);n.position=[Math.max(0,Math.round(at[0]+item.position[0]-x0)),Math.max(0,Math.round(at[1]+item.position[1]-y0))];
  if(n.position.some(v=>!Number.isFinite(v)||v>100000))throw Error('INVALID_NODE_POSITION');next.nodes.push(n);
 }
 let portSerial=Math.max(1,next.nextDynamicPortId||1);
 for(const item of clipboard.dynamicPorts||[]){if(!ids.has(item.nodeId))continue;
  let portUid;do{if(portSerial>1000000)throw Error('GRAPH_PORT_ID_EXHAUSTED');portUid='port_'+String(portSerial++).padStart(4,'0')}while(next.dynamicPorts?.some(p=>p.nodeId===ids.get(item.nodeId)&&p.portUid===portUid));portIds.set(item.nodeId+'|'+item.portUid,portUid);
  next.dynamicPorts??=[];next.dynamicPorts.push({...structuredClone(item),nodeId:ids.get(item.nodeId),portUid});
 }
 for(const [oldId,newId] of ids){const node=next.nodes.find(n=>n.id===newId);
  // An exposed internal parameter pasted together with its owning Primitive
  // must refer to the clone, never back to the original Primitive.
  if(node?.operationId==='rw.operation.input.parameter'){
   const uid=node.parameters?.parameterUid;
   const original=graph.interfaceParameters?.find(p=>p.uid===uid);
   if(original?.owner&&ids.has(original.owner.nodeId))
    node.parameters.parameterUid=ownedParameterUid(ids.get(original.owner.nodeId),original.owner.parameterId);
  }
  if(node?.operationId==='rw.operation.profile.2d'){
   const local=new Map([...portIds].filter(([key])=>key.startsWith(oldId+'|')).map(([key,v])=>[key.slice(oldId.length+1),v]));
   node.parameters.profile2d=remapProfile2DInputs(node.parameters.profile2d,local);
  } else if(node.operationId==='rw.operation.path.2d'){
   const local=new Map([...portIds].filter(([key])=>key.startsWith(oldId+'|')).map(([key,v])=>[key.slice(oldId.length+1),v]));
   node.parameters.path2d=remapPathInputs(node.parameters.path2d,local);
  }
 }
 next.nextDynamicPortId=portSerial;
 for(const c of clipboard.connections||[]){if(!ids.has(c.fromNode)||!ids.has(c.toNode))throw Error('GRAPH_CLIPBOARD_EXTERNAL_CONNECTION');
  next.connections.push({...c,fromNode:ids.get(c.fromNode),toNode:ids.get(c.toNode),fromPort:portIds.get(c.fromNode+'|'+c.fromPort)||c.fromPort,toPort:portIds.get(c.toNode+'|'+c.toPort)||c.toPort});
 }
 return {graph:next,selected:[...ids.values()]};
}
export function removeGraphSelection(graph,ids){
 const selected=new Set(ids);selected.delete(graph.outputNode);
 const next=structuredClone(graph),hadInterface=Object.hasOwn(graph,'interfaceParameters');
 // Removing the displayed reference of an owned parameter collapses it;
 // only deleting the actual owner removes its authored parameters.
 for(const n of next.nodes){
  if(!selected.has(n.id)||n.operationId!=='rw.operation.input.parameter')continue;
  if(next.interfaceParameters?.some(p=>p.uid===n.parameters?.parameterUid&&p.owner)){
   n.hiddenInGraph=true;selected.delete(n.id);
  }
 }
 next.nodes=next.nodes.filter(n=>!selected.has(n.id));
 next.connections=next.connections.filter(c=>!selected.has(c.fromNode)&&!selected.has(c.toNode));
 next.dynamicPorts=(next.dynamicPorts||[]).filter(p=>!selected.has(p.nodeId));
 next.interfaceParameters=(next.interfaceParameters||[]).filter(p=>!p.owner||!selected.has(p.owner.nodeId));
 const active=new Set(next.interfaceParameters.map(p=>p.uid));
 const orphans=new Set(next.nodes.filter(n=>n.operationId==='rw.operation.input.parameter'&&!active.has(n.parameters?.parameterUid)).map(n=>n.id));
 next.nodes=next.nodes.filter(n=>!orphans.has(n.id));
 next.connections=next.connections.filter(c=>!orphans.has(c.fromNode)&&!orphans.has(c.toNode));
 if(!hadInterface)delete next.interfaceParameters;
 return next;
}
