/** Appearance /0.17 extension: authoring layout only, exact typed node IDs.
 * This module is deliberately independent of renderer / generation identity. */
import {compositionKey,materialPcsEdges} from './material_composition.js';
import {generatorNodeKey} from './scene_generator_sources.js';
import {validAnnotation} from './texture_graph/graph_layout.js';
export const GRAPH_PRESENTATION_SCHEMA='rw.scene.materialGraphPresentation/3';
export const emptyGraphPresentation=()=>({schema:GRAPH_PRESENTATION_SCHEMA,positions:[],annotations:[],routes:[],portModes:[]});
const exact=(v,ks)=>v&&typeof v==='object'&&!Array.isArray(v)&&Object.keys(v).length===ks.length&&ks.every(k=>Object.hasOwn(v,k));
const bounded=v=>Number.isFinite(v)&&Math.abs(v)<=1000000;
const posOk=p=>Array.isArray(p)&&p.length===2&&p.every(bounded);
export function graphPresentationDomain(project,builtins=[]){
 const keys=new Set([...builtins,...project.userMaterials??[]].map(m=>'material/'+m.id));
 for(const a of project.textureDrafts?.assets??[])keys.add('texture/'+a.id);
 for(const i of project.generatorSources?.instances??[])keys.add(generatorNodeKey(i.id));
 for(const c of project.materialComposition?.moduleCalls??[])keys.add('module/'+c.id);
 const routes=new Map();for(const b of project.textureDrafts?.bindings??[])routes.set(JSON.stringify(['material/'+b.materialId,b.input]),['texture/'+b.assetId,'image']);
 for(const c of project.generatorSources?.connections??[])routes.set(JSON.stringify(['material/'+c.materialId,c.input]),[generatorNodeKey(c.instanceId),c.outputId]);
 for(const n of [...(project.materialComposition?.nodes??[]),...(project.materialComposition?.controls?.nodes??[])])keys.add(compositionKey(n.id));for(const e of project.materialComposition?.edges??[])routes.set(JSON.stringify([e.to.node,e.to.port]),[e.from.node,e.from.port]);
 if(project.materialComposition)for(const e of materialPcsEdges(project.materialComposition))routes.set(JSON.stringify([e.to,e.input]),[e.from,e.output]);
 return {keys,routes};
}
const routeKey=r=>JSON.stringify([r.target,r.port]);
const matchRoute=(r,domain)=>{const a=domain.routes.get(routeKey(r));return a&&a[0]===r.source&&a[1]===r.sourcePort;};
export function normalizeGraphPresentation(value,domain){
 if(!exact(value,['schema','positions','annotations','routes','portModes'])||value.schema!==GRAPH_PRESENTATION_SCHEMA||!Array.isArray(value.positions)||value.positions.length>1500||!Array.isArray(value.annotations)||value.annotations.length>64||!Array.isArray(value.routes)||value.routes.length>3840||!Array.isArray(value.portModes)||value.portModes.length>172)throw Error('MATERIAL_GRAPH_LAYOUT_INVALID');
 const seen=new Set(),aSeen=new Set(),rSeen=new Set();
 for(const p of value.positions){if(!exact(p,['key','position'])||!domain.keys.has(p.key)||seen.has(p.key)||!posOk(p.position))throw Error('MATERIAL_GRAPH_POSITION_INVALID');seen.add(p.key);}
 for(const a of value.annotations){if(!validAnnotation(a)||aSeen.has(a.id))throw Error('MATERIAL_GRAPH_ANNOTATION_INVALID');aSeen.add(a.id);}
 for(const r of value.routes){if(!exact(r,['target','port','source','sourcePort','x','y'])||!matchRoute(r,domain)||rSeen.has(routeKey(r))||!bounded(r.x)||!bounded(r.y))throw Error('MATERIAL_GRAPH_ROUTE_INVALID');rSeen.add(routeKey(r));}
 const modeSeen=new Set();for(const r of value.portModes){if(!exact(r,['key','input','output'])||!domain.keys.has(r.key)||!r.key.startsWith('material/')||modeSeen.has(r.key)||!['bundle','split'].includes(r.input)||!['bundle','split'].includes(r.output)||r.key.startsWith('material/builtin:')&&r.input!=='bundle')throw Error('MATERIAL_GRAPH_PORT_MODE_INVALID');modeSeen.add(r.key);}
 return {schema:GRAPH_PRESENTATION_SCHEMA,portModes:structuredClone(value.portModes).sort((a,b)=>a.key.localeCompare(b.key)),positions:structuredClone(value.positions).sort((a,b)=>a.key.localeCompare(b.key)),annotations:structuredClone(value.annotations),routes:structuredClone(value.routes).sort((a,b)=>routeKey(a).localeCompare(routeKey(b)))};
}
export function pruneGraphPresentation(value,domain){return normalizeGraphPresentation({...value,positions:value.positions.filter(p=>domain.keys.has(p.key)),routes:value.routes.filter(r=>matchRoute(r,domain)),portModes:value.portModes.filter(r=>domain.keys.has(r.key))},domain);}
export const hasGraphPresentation=p=>!!(p?.positions.length||p?.annotations.length||p?.routes.length||p?.portModes.length);
/** Host-only bounded intent, derived from current authoritative domain. */
export function editGraphPresentation(value,domain,action){const next=structuredClone(value);if(!action||typeof action!=='object')throw Error('MATERIAL_GRAPH_LAYOUT_INVALID');
 if(action.kind==='move'){
  if(!exact(action,['kind','positions'])||!Array.isArray(action.positions)||!action.positions.length||action.positions.length>1500)throw Error('MATERIAL_GRAPH_POSITION_INVALID');
  const checked=normalizeGraphPresentation({...emptyGraphPresentation(),positions:action.positions},domain).positions,byKey=new Map(next.positions.map(p=>[p.key,p]));for(const p of checked)byKey.set(p.key,p);next.positions=[...byKey.values()];
 }else if(action.kind==='portMode'){
  if(!exact(action,['kind','key','input','output']))throw Error('MATERIAL_GRAPH_PORT_MODE_INVALID');next.portModes=next.portModes.filter(r=>r.key!==action.key);next.portModes.push({key:action.key,input:action.input,output:action.output});
 }else if(action.kind==='annotation'){
  if(!exact(action,['kind','annotation']))throw Error('MATERIAL_GRAPH_ANNOTATION_INVALID');const a=action.annotation;const i=next.annotations.findIndex(p=>p.id===a?.id);if(i<0)next.annotations.push(a);else next.annotations[i]=a;
 }else if(action.kind==='removeAnnotation'){
  if(!exact(action,['kind','id'])||!next.annotations.some(a=>a.id===action.id))throw Error('MATERIAL_GRAPH_ANNOTATION_INVALID');next.annotations=next.annotations.filter(a=>a.id!==action.id);
 }else if(action.kind==='route'){
  if(!exact(action,['kind','target','port','source','sourcePort','position','replace'])||typeof action.replace!=='boolean'||!posOk(action.position)||!matchRoute(action,domain))throw Error('MATERIAL_GRAPH_ROUTE_INVALID');
  const i=next.routes.findIndex(r=>routeKey(r)===routeKey(action));if(i>=0&&!action.replace)next.routes.splice(i,1);else{const r={target:action.target,port:action.port,source:action.source,sourcePort:action.sourcePort,x:action.position[0],y:action.position[1]};if(i>=0)next.routes[i]=r;else next.routes.push(r);}
 }else throw Error('MATERIAL_GRAPH_LAYOUT_INVALID');
 return normalizeGraphPresentation(next,domain);
}
