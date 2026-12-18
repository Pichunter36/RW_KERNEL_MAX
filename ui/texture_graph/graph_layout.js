import {pcsDraft,pcsControl} from './pcs_editor.js';
/** Generator document graph projection and layout mutations. */
export * from '../graph_ui/layout.js';
import {wireKey,validRoute,validAnnotation,upstreamSet} from '../graph_ui/layout.js';
export function indexGraph(d,signature,outputType){
 const nodes=new Map(),edges=new Map(),incident=new Map(),parents=new Map(),children=new Map();
 for(const n of [...d.recipe.nodes,...d.recipe.outputs]){
  const sig=n.op?signature(n):null;
  const ins=n.op?(sig?.inputs??[]).filter(p=>p.type.startsWith('F.')||['S.shape2','S.instances2'].includes(p.type)||pcsDraft(d)&&pcsControl(d,n.id,p.id)):[{id:'source',type:outputType(n)??'any'}];
  const outs=sig?.outputs??[];
  nodes.set(n.id,{node:n,sig,ins,outs,inRows:new Map(ins.map((p,i)=>[p.id,i])),outRows:new Map(outs.map((p,i)=>[p.id,i]))});incident.set(n.id,new Set());parents.set(n.id,new Set());children.set(n.id,new Set());
 }
 function link(source,target,port){if(!source?.node||!nodes.has(source.node)||!nodes.has(target))return;const key=wireKey(target,port);edges.set(key,{key,source,target,port});incident.get(source.node).add(key);incident.get(target).add(key);parents.get(target).add(source.node);children.get(source.node).add(target);}
 for(const n of d.recipe.nodes)for(const [port,source] of Object.entries(n.inputs)){
  const control=pcsDraft(d)?source.control?.source:null;
  if(control?.kind==='edge'&&!control.component)link({node:control.nodeId,port:control.portId},n.id,port);
  else if(!source.control)link(source,n.id,port);
 }
 for(const o of d.recipe.outputs)link(o.source,o.id,'source');
 return {nodes,edges,incident,parents,children};
}
export function setAnnotation(d,a){if(!validAnnotation(a))throw Error('Invalid graph annotation');const list=d.graphAnnotations??=[];const i=list.findIndex(n=>n.id===a.id);if(i<0){if(list.length>=64)throw Error('Annotation limit (64)');list.push({...a});}else list[i]={...a};}
export function routeSource(d,target,port){const n=d.recipe.nodes.find(n=>n.id===target),link=n?n.inputs[port]:port==='source'?d.recipe.outputs.find(o=>o.id===target)?.source:null;if(link?.control){const src=link.control.source;return src?.kind==='edge'&&!Object.hasOwn(src,'component')?{node:src.nodeId,port:src.portId}:null;}return link;}
export function pruneGraphRoutes(d){if(!Array.isArray(d.graphRoutes))return;d.graphRoutes=d.graphRoutes.filter(r=>{if(!validRoute(r))return false;const source=routeSource(d,r.target,r.port);return source?.node===r.source&&source.port===r.sourcePort;});if(!d.graphRoutes.length)delete d.graphRoutes;}
export function setWireRoute(d,target,port,point,replace=false){const s=routeSource(d,target,port);if(!s?.node)throw Error('Wire no longer exists');const list=d.graphRoutes??=[];const i=list.findIndex(r=>r.target===target&&r.port===port);if(i>=0&&!replace){list.splice(i,1);pruneGraphRoutes(d);return;}const r={target,port,source:s.node,sourcePort:s.port,x:point[0],y:point[1]};if(!validRoute(r))throw Error('Invalid wire route');if(i>=0)list[i]=r;else{if(list.length>=1024)throw Error('Wire route limit');list.push(r);}}
export function compatibleTargets(index,source,autoOutputAllowed,compatible=(a,b)=>a===b){const type=index.nodes.get(source.node)?.outs.find(p=>p.id===source.port)?.type,allowed=new Set();if(!type)return allowed;const upstream=upstreamSet(index,source.node);for(const [id,n] of index.nodes){if(!n.node.op){if(n.ins[0]?.type==='any'?autoOutputAllowed(type):compatible(type,n.ins[0]?.type))allowed.add(wireKey(id,'source'));continue;}if(upstream.has(id))continue;for(const p of n.ins)if(compatible(type,p.type))allowed.add(wireKey(id,p.id));}return allowed;}
