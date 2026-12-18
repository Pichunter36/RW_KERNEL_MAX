import {generatorSceneChannels} from '../workspace_textures.js';
import {opticalKind} from '../../material_optical_profile.js';
import {materialNode} from './material_node_registry.js';
import {materialModuleInterface,moduleKey,generatorControlSlots,hasComposition,compositionKey,materialPcsEdges,emptyComposition,normalizeComposition,buildCompositionCandidate,removeCompositionMaterial,duplicateCompositionMaterial} from '../../material_composition.js';
import {emptyMaterialCatalog,hasMaterialCatalog,pruneMaterialCatalog,copyMaterialCatalogEntry,editMaterialCatalog} from '../../scene_material_catalog.js';
import {pruneGraphPresentation,graphPresentationDomain,hasGraphPresentation,emptyGraphPresentation,editGraphPresentation} from '../../material_graph_presentation.js';
/** USS II: semantic graph adapter over Scene Appearance. Never stores nodes or
 * evaluates images. All mutations are candidates, accepted only by main Host. */
import {generatorNodeKey,emptyGeneratorSources,normalizeGeneratorSources,assertExistingDefinitionsUnchanged,configureGeneratorInstance,setGeneratorMapping} from '../../scene_generator_sources.js';
import {normalizeTextureDrafts,replaceDraft,sameTextureAsset} from '../../material_texture_drafts.js';
import {DEFAULT_PREVIEW_MATERIAL_ID,normalizePreviewMaterial,newMaterialDefinition} from '../../preview_materials.js';
import {MAP_INPUTS} from '../property_registry.js';
const fail=code=>{throw Error(code)};
const inputs=new Set(MAP_INPUTS.map(p=>p.id));
const slot=(materialId,input)=>JSON.stringify([materialId,input]);
const clone=structuredClone;
const validKeys=(v,keys)=>v&&typeof v==='object'&&!Array.isArray(v)&&Object.keys(v).length===keys.length&&keys.every(k=>Object.hasOwn(v,k));
const emptyDrafts=()=>({assets:[],bindings:[]});
const nodeKey=(type,id)=>`${type}/${id}`;
export const graphEdgeKey=(materialId,input)=>slot(materialId,input);
const newGeneratorId=()=> 'gi_'+Array.from(globalThis.crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,'0')).join('');
/** The native public interface supplies additional output metadata on demand.
 * Connected outputs here are observations, not a fabricated port catalog. */
export function projectMaterialGraph({materials,textureDrafts=emptyDrafts(),generatorSources=emptyGeneratorSources(),assignments=[],activeMaterialId=null,composition=emptyComposition(),presentation=null}){
 const assigned=new Set(assignments.map(a=>a.materialId));const shown=new Set([...composition.edges.flatMap(e=>[e.from.node,e.to.node]),...(presentation?.positions??[]).map(p=>p.key)]);
 const nodes=[...materials.filter(m=>m.id.startsWith('user:')||assigned.has(m.id)||m.id===activeMaterialId||shown.has(nodeKey('material',m.id))).map(m=>({key:nodeKey('material',m.id),type:'material',id:m.id,name:m.name,editable:m.id.startsWith('user:'),...(m.surface?{surface:m.surface}:{}),...(m.opticalProfile?{opticalKind:opticalKind(m.opticalProfile),...(m.opticalProfile.contract==='rw.pbr.surface/2'?{canonicalSurface:true}:{})}:{}),inputs: m.id.startsWith('user:')?MAP_INPUTS.map(p=>p.id):[],uses:assignments.filter(a=>a.materialId===m.id).map(a=>a.objectId)})),
 ...textureDrafts.assets.map(a=>({key:nodeKey('texture',a.id),type:'texture',id:a.id,name:a.displayName??'Texture',editable:!!a.workspaceSource})),
 ...generatorSources.instances.map(i=>({key:generatorNodeKey(i.id),type:'generator',id:i.id,name:i.name,editable:true})),...composition.nodes.map(n=>({key:compositionKey(n.id),type:'operator',id:n.id,operation:n.operation,locals:n.locals,pcsSlots:composition.controls.slots.filter(s=>s.target.nodeId===n.id),name:materialNode(n.operation.operator)?.name??n.operation.operator,editable:true})),...(composition.moduleCalls??[]).map(c=>({key:moduleKey(c.id),type:'module',id:c.id,name:c.name,editable:true,call:c,interface:materialModuleInterface(composition,c)})),...composition.controls.nodes.map(n=>({key:compositionKey(n.id),type:'control',id:n.id,op:n.op,inputs:n.inputs,...(n.descriptor?{descriptor:n.descriptor}:{}),name:n.op==='control.alias@1'?'Parameter Alias':materialNode(n.op)?.name??n.op,editable:true}))];
 const edges=[...textureDrafts.bindings.map(b=>({key:slot(b.materialId,b.input),from:nodeKey('texture',b.assetId),to:nodeKey('material',b.materialId),output:'image',input:b.input,channels:b.channels})),...generatorSources.connections.map(c=>({key:slot(c.materialId,c.input),from:generatorNodeKey(c.instanceId),to:nodeKey('material',c.materialId),output:c.outputId,input:c.input,channels:c.channels})),...composition.edges.map(e=>({key:JSON.stringify([e.to.node,e.to.port]),from:e.from.node,to:e.to.node,output:e.from.port,input:e.to.port,composition:true,...(e.conversion?{conversion:e.conversion}:{})})),...materialPcsEdges(composition)];
 const ids=new Set(nodes.map(n=>n.key));if(ids.size!==nodes.length||new Set(edges.map(e=>e.key)).size!==edges.length||edges.some(e=>!ids.has(e.from)||!ids.has(e.to)))fail('MG_PROJECTION_INVALID');
 return {nodes,edges};
}
export function graphUsages(graph,key){return [...new Set(graph.edges.filter(e=>e.from===key).map(e=>e.to))];}
/** Reachable consumers, not only immediate wires. Presentation only; an
 * indirect consumer does not authorize per-slot source replacement. */
export function graphConsumers(graph,key){
 const adjacency=new Map();for(const e of graph.edges){if(!adjacency.has(e.from))adjacency.set(e.from,new Set());adjacency.get(e.from).add(e.to);}
 const seen=new Set([key]),queue=[key];for(let i=0;i<queue.length;i++)for(const next of adjacency.get(queue[i])??[]){if(!seen.has(next)){seen.add(next);queue.push(next);}}
 return queue.slice(1);
}
export function graphMaterialConsumers(graph,key){return graphConsumers(graph,key).filter(k=>k.startsWith('material/'));}
/** Make Unique currently rewires direct Generator bindings only. Do not offer
 * this action for a composition consumer whose path is not a direct binding. */
export function directGeneratorMaterialConsumers(graph,key){return [...new Set(graph.edges.filter(e=>e.from===key&&!e.composition&&e.to.startsWith('material/')).map(e=>e.to))];}

/** Derive affected owners from BOTH relations and source changes, not active UI
 * material. Native receives assigned owners plus changed unassigned owners. */
export function affectedMaterialIds(before,after){
 const old=before.sources,newer=after.sources;
 const oldInstances=new Map(old.instances.map(i=>[i.id,i])),newInstances=new Map(newer.instances.map(i=>[i.id,i]));
 const instanceIds=new Set([...oldInstances.keys(),...newInstances.keys()].filter(id=>!sameTextureAsset(oldInstances.get(id),newInstances.get(id))));
 const oldAssets=new Map(before.drafts.assets.map(a=>[a.id,a])),newAssets=new Map(after.drafts.assets.map(a=>[a.id,a]));
 const assetIds=new Set([...oldAssets.keys(),...newAssets.keys()].filter(id=>!sameTextureAsset(oldAssets.get(id),newAssets.get(id))));
 const rows=x=>new Map([...x.sources.connections.map(c=>[slot(c.materialId,c.input),{kind:'generator',...c}]),...x.drafts.bindings.map(b=>[slot(b.materialId,b.input),{kind:'texture',...b}])]);
 const a=rows(before),b=rows(after),result=new Set();
 for(const k of new Set([...a.keys(),...b.keys()])){const prev=a.get(k),next=b.get(k);if(!sameTextureAsset(prev,next)||[prev,next].some(c=>c&&(c.kind==='generator'?instanceIds.has(c.instanceId):assetIds.has(c.assetId))))result.add((next??prev).materialId);}
 return result;
}
/** Single input replacement in either direction. A texture has already passed
 * the existing workspace import receipt path before this function is called. */
export function textureConnectionCandidate(before,drafts,users,{materialId,input,asset,channels,repeatMm,repeatVMm}){
 if(!users.has(materialId)||!inputs.has(input)||!asset?.workspaceSource)fail('MG_TEXTURE_TARGET_INVALID');
 const nextDrafts=replaceDraft(drafts,materialId,input,asset,channels,repeatMm,users,repeatVMm);
 const sources=normalizeGeneratorSources({...before,connections:before.connections.filter(c=>c.materialId!==materialId||c.input!==input)},users,nextDrafts.bindings);
 return {sources,drafts:nextDrafts};
}
/** Semantic intent only: never accept a UI-supplied replacement document. Native
 * verifies exact definition refs and output type/encoding; no JS recipe math. */
export function buildGraphCandidate(before,drafts,users,action,{allocateId=newGeneratorId,composition=null}={}){
 let sources=clone(before),nextDrafts=clone(drafts),createdInstanceId=null;
 const requireMaterial=id=>{if(!users.has(id))fail('MG_MATERIAL_NOT_EDITABLE');};
 const instance=id=>sources.instances.find(i=>i.id===id)??fail('MG_GENERATOR_NOT_FOUND');
 const fresh=()=>{const id=allocateId();if(sources.instances.some(i=>i.id===id))fail('MG_ID_COLLISION');return id;};
 if(!action||typeof action!=='object')fail('MG_ACTION_INVALID');
 switch(action.kind){
 case 'connectGenerator':{
  if(!validKeys(action,['kind','instanceId','materialId','mode','links'])||!['fillEmpty','replaceMatching'].includes(action.mode)||!Array.isArray(action.links)||action.links.length<1||action.links.length>6)fail('MG_CONNECT_INVALID');
  requireMaterial(action.materialId);instance(action.instanceId);
  const seen=new Set();for(const link of action.links){if(!validKeys(link,['outputId','input','channels'])||!inputs.has(link.input)||seen.has(link.input))fail('MG_CONNECT_AMBIGUOUS');seen.add(link.input);}
  // Validate even skipped links structurally; native validates admitted links.
  const incoming=action.links.map(link=>({instanceId:action.instanceId,materialId:action.materialId,...link}));
  normalizeGeneratorSources({...sources,connections:incoming},users,[]);
  const occupied=new Set([...sources.connections,...nextDrafts.bindings].filter(c=>c.materialId===action.materialId).map(c=>c.input));for(const e of composition?.edges??[])if(e.to.node==='material/'+action.materialId)occupied.add(e.to.port);
  const accepted=incoming.filter(c=>action.mode==='replaceMatching'||!occupied.has(c.input));
  const replacement=new Set(accepted.map(c=>c.input));const keep=c=>c.materialId!==action.materialId||!replacement.has(c.input);
  // Preserve order on exact no-op, useful for history and runtime identity.
  const existing=new Map(sources.connections.map(c=>[slot(c.materialId,c.input),c]));
  const changed=accepted.filter(c=>!sameTextureAsset(existing.get(slot(c.materialId,c.input)),c));
  const changedSlots=new Set(changed.map(c=>c.input));
  sources.connections=[...sources.connections.filter(c=>c.materialId!==action.materialId||!changedSlots.has(c.input)),...changed];
  nextDrafts.bindings=nextDrafts.bindings.filter(keep);break;
 }
 case 'disconnect':{
  if(!validKeys(action,['kind','materialId','input','sourceKey','output','channels'])||!inputs.has(action.input))fail('MG_DISCONNECT_INVALID');requireMaterial(action.materialId);
  const match=c=>c.materialId===action.materialId&&c.input===action.input;
  const s=sources.connections.find(match),t=nextDrafts.bindings.find(match);
  if(!(s&&action.sourceKey===generatorNodeKey(s.instanceId)&&action.output===s.outputId&&action.channels===s.channels||t&&action.sourceKey===nodeKey('texture',t.assetId)&&action.output==='image'&&action.channels===t.channels))fail('MG_CONNECTION_CHANGED');
  sources.connections=sources.connections.filter(c=>!match(c));nextDrafts.bindings=nextDrafts.bindings.filter(c=>!match(c));break;
 }
 case 'addGenerator':{
  if(!validKeys(action,['kind','instance'])||!action.instance||Object.hasOwn(action.instance,'id'))fail('MG_ADD_INVALID');
  createdInstanceId=fresh();sources.instances.push({...clone(action.instance),id:createdInstanceId});break;
 }
 case 'duplicateGenerator':case 'makeUnique':{
  const unique=action.kind==='makeUnique';if(!validKeys(action,['kind','instanceId',...(unique?['materialId']:[])]))fail('MG_DUPLICATE_INVALID');
  const original=instance(action.instanceId);if(generatorControlSlots(composition,original.id).length)fail('PCS_GENERATOR_COPY_PENDING');
  if(unique){requireMaterial(action.materialId);const uses=sources.connections.filter(c=>c.instanceId===original.id);if(!uses.some(c=>c.materialId===action.materialId))fail('MG_CONNECTION_CHANGED');if(!uses.some(c=>c.materialId!==action.materialId))break;}
  const id=fresh();createdInstanceId=id;sources.instances.push({...clone(original),id,name:[...(original.name+' copy')].slice(0,160).join('')});
  if(unique)sources.connections=sources.connections.map(c=>c.instanceId===original.id&&c.materialId===action.materialId?{...c,instanceId:id}:c);break;
 }
 case 'configureGenerator':{
  if(!validKeys(action,['kind','instanceId','configuration','mapping'])||!validKeys(action.configuration,['overrides','seed','tileSizeMm','resolution'])||!validKeys(action.mapping,['transform','address']))fail('MG_CONFIGURE_INVALID');
  instance(action.instanceId);
  sources=configureGeneratorInstance(sources,action.instanceId,action.configuration);
  sources=setGeneratorMapping(sources,action.instanceId,action.mapping.transform,action.mapping.address);break;
 }
 case 'removeUnusedGenerators':{
  if(!validKeys(action,['kind','instanceIds'])||!Array.isArray(action.instanceIds)||action.instanceIds.length<1||action.instanceIds.length>128||new Set(action.instanceIds).size!==action.instanceIds.length)fail('MG_REMOVE_INVALID');
  const ids=new Set(action.instanceIds);for(const id of ids){instance(id);if(sources.connections.some(c=>c.instanceId===id)||composition?.edges.some(e=>e.from.node==='generator/'+id))fail('MG_GENERATOR_IN_USE');}
  sources.instances=sources.instances.filter(i=>!ids.has(i.id));break;
 }
 case 'removeGenerator':{
  if(!validKeys(action,['kind','instanceId','disconnect'])||typeof action.disconnect!=='boolean')fail('MG_REMOVE_INVALID');instance(action.instanceId);
  if(!action.disconnect&&(sources.connections.some(c=>c.instanceId===action.instanceId)||composition?.edges.some(e=>e.from.node==='generator/'+action.instanceId)))fail('MG_GENERATOR_IN_USE');
  sources.connections=sources.connections.filter(c=>c.instanceId!==action.instanceId);sources.instances=sources.instances.filter(i=>i.id!==action.instanceId);break;
 }
 default:fail('MG_ACTION_UNSUPPORTED');
 }
 nextDrafts=normalizeTextureDrafts(nextDrafts,users);sources=normalizeGeneratorSources(sources,users,nextDrafts.bindings);assertExistingDefinitionsUnchanged(before,sources);
 return {sources,drafts:nextDrafts,...(createdInstanceId?{createdInstanceId}:{})};
}

/** Conservative automatic suggestions from exact native interface metadata.
 * Generic outputs and duplicate exact roles require manual selection. */
export function suggestGeneratorLinks(outputs){
 if(!Array.isArray(outputs))fail('MG_INTERFACE_INVALID');
 const roles={baseColor:['base_color','rgb','srgb8.rgb'],metalness:['base_metalness','r','data8.r'],roughness:['specular_roughness','r','data8.r'],coat:['coat_weight','r','data8.r'],normalTS:['geometry_normal','rgb','normal8.rgb'],emissionColor:['emission_color','rgb','srgb8.rgb']};
 const candidates=outputs.flatMap(o=>{const r=Object.hasOwn(roles,o.semantic)?roles[o.semantic]:null;return r&&(o.encoding===r[2]||r[2]==='data8.r'&&o.encoding==='data16.r')&&generatorSceneChannels(o,r[0]).includes(r[1])?[{outputId:o.id,input:r[0],channels:r[1]}]:[];});
 return candidates.filter(c=>candidates.filter(o=>o.input===c.input).length===1);
}
const newMaterialId=()=> 'user:mg-'+Array.from(globalThis.crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,'0')).join('');
/** Full appearance candidate only for material creation/deletion, using the
 * existing history restoration validator, never a second material store. */
export function buildGraphMaterialCandidate(project,materials,action,{allocateMaterialId=newMaterialId,allocateGeneratorId=newGeneratorId}={}){
 if(!action||typeof action!=='object')fail('MG_ACTION_INVALID');
 const placement=Object.hasOwn(action,'position')?action.position:null;
 if(Object.hasOwn(action,'position')){if(!['createMaterial','createMaterialFromGenerator'].includes(action.kind)||!Array.isArray(placement)||placement.length!==2||!placement.every(v=>Number.isFinite(v)&&Math.abs(v)<=1000000))fail('MATERIAL_GRAPH_POSITION_INVALID');const {position,...semantic}=action;action=semantic;}
 const next=clone(project);let sources=next.generatorSources??emptyGeneratorSources(),drafts=next.textureDrafts??emptyDrafts(),createdMaterialId=null,createdInstanceId=null;
 const create=(base,name)=>{if(next.userMaterials.length>=128||typeof name!=='string'||!name.trim()||name.length>64||/[\x00-\x1f\x7f]/.test(name))fail('MG_MATERIAL_INVALID');const id=allocateMaterialId();if(!/^user:[a-z0-9-]+$/.test(id)||materials.some(m=>m.id===id))fail('MG_ID_COLLISION');next.userMaterials.push(normalizePreviewMaterial({...newMaterialDefinition(base),id,name,category:'Scene'}));createdMaterialId=id;return id;};
 const find=id=>materials.find(m=>m.id===id)??fail('MG_MATERIAL_NOT_FOUND');
 const users=()=>new Set(next.userMaterials.map(m=>m.id));
 switch(action.kind){
 case 'createMaterial':{
  if(!validKeys(action,Object.hasOwn(action,'folderId')?['kind','name','folderId']:['kind','name']))fail('MG_MATERIAL_INVALID');const id=create(find(DEFAULT_PREVIEW_MATERIAL_ID),action.name);if(Object.hasOwn(action,'folderId'))next.materialCatalog=editMaterialCatalog(next.materialCatalog??emptyMaterialCatalog(),users(),{kind:'organizeMaterial',materialId:id,folderId:action.folderId,tags:[],description:''});break;}
 case 'duplicateMaterial':{
  if(!validKeys(action,['kind','materialId']))fail('MG_MATERIAL_INVALID');const base=find(action.materialId),id=create(base,(base.name+' copy').slice(0,64));if(next.materialCatalog)next.materialCatalog=copyMaterialCatalogEntry(next.materialCatalog,base.id,id,users());
  if(next.materialComposition)next.materialComposition=duplicateCompositionMaterial(next.materialComposition,base.id,id);
  sources={...sources,connections:[...sources.connections,...sources.connections.filter(c=>c.materialId===base.id).map(c=>({...c,materialId:id}))]};
  drafts={...drafts,bindings:[...drafts.bindings,...drafts.bindings.filter(b=>b.materialId===base.id).map(b=>({...b,materialId:id}))]};break;
 }
 case 'createMaterialFromGenerator':{
  const existing=Object.hasOwn(action,'instanceId');if(!validKeys(action,['kind','name',existing?'instanceId':'instance']))fail('MG_MATERIAL_INVALID');
  const id=create(find(DEFAULT_PREVIEW_MATERIAL_ID),action.name);
  let instanceId=action.instanceId;
  if(!existing){const added=buildGraphCandidate(sources,drafts,users(),{kind:'addGenerator',instance:action.instance},{allocateId:allocateGeneratorId});sources=added.sources;instanceId=added.createdInstanceId;createdInstanceId=instanceId;}
  if(!sources.instances.some(i=>i.id===instanceId))fail('MG_GENERATOR_NOT_FOUND');next.materialComposition??=emptyComposition();next.materialComposition.edges.push(generatorBundleEdge(instanceId,id));break;
 }
 case 'deleteMaterial':{
  if(!validKeys(action,['kind','materialId','clearAssignments'])||typeof action.clearAssignments!=='boolean'||!users().has(action.materialId))fail('MG_MATERIAL_NOT_EDITABLE');
  if(!action.clearAssignments&&next.assignments.some(a=>a.materialId===action.materialId))fail('MG_MATERIAL_IN_USE');
  if(next.materialComposition)next.materialComposition=removeCompositionMaterial(next.materialComposition,action.materialId);
  next.userMaterials=next.userMaterials.filter(m=>m.id!==action.materialId);next.assignments=next.assignments.filter(a=>a.materialId!==action.materialId);
  sources={...sources,connections:sources.connections.filter(c=>c.materialId!==action.materialId)};drafts={...drafts,bindings:drafts.bindings.filter(b=>b.materialId!==action.materialId)};break;
 }
 default:fail('MG_ACTION_UNSUPPORTED');
 }
 drafts=normalizeTextureDrafts(drafts,users());sources=normalizeGeneratorSources(sources,users(),drafts.bindings);
 // Same omission policy as store export. Preserve unconnected logical assets.
 delete next.generatorSources;delete next.textureDrafts;
 if(sources.instances.length)next.generatorSources=sources;
 if(drafts.assets.length||drafts.sceneSets?.length)next.textureDrafts=drafts;
 if(next.materialComposition){next.materialComposition=normalizeComposition(next.materialComposition,next);if(!hasComposition(next.materialComposition))delete next.materialComposition;}
 if(next.materialCatalog){next.materialCatalog=pruneMaterialCatalog(next.materialCatalog,users());if(!hasMaterialCatalog(next.materialCatalog))delete next.materialCatalog;}
 if(next.graphPresentation){next.graphPresentation=pruneGraphPresentation(next.graphPresentation,graphPresentationDomain(next,materials.filter(m=>m.id.startsWith('builtin:'))));if(!hasGraphPresentation(next.graphPresentation))delete next.graphPresentation;}
 if(placement&&createdMaterialId){const domain=graphPresentationDomain(next,materials.filter(m=>m.id.startsWith('builtin:')));next.graphPresentation=editGraphPresentation(next.graphPresentation??emptyGraphPresentation(),domain,{kind:'move',positions:[{key:nodeKey('material',createdMaterialId),position:placement}]});}
 return {project:next,sources,drafts,createdMaterialId,createdInstanceId};
}

/** Assignment is an ordinary saved graph edge, not a set of hidden USS bindings. */
export function generatorBundleEdge(instanceId,materialId){return {from:{node:'generator/'+instanceId,port:'bundle'},to:{node:'material/'+materialId,port:'bundle'}};}
export function assignGeneratorBundleCandidate(project,materialId,instance){
 const next=structuredClone(project),users=new Set(next.userMaterials.map(m=>m.id));
 if(!users.has(materialId))fail('MG_MATERIAL_NOT_EDITABLE');
 const sources=next.generatorSources??emptyGeneratorSources();
 if(sources.instances.some(i=>i.id===instance?.id))fail('MG_GENERATOR_ID_COLLISION');
 next.generatorSources=normalizeGeneratorSources({...sources,instances:[...sources.instances,instance]},users,next.textureDrafts?.bindings??[]);
 return buildCompositionCandidate(next,{kind:'connect',edge:generatorBundleEdge(instance.id,materialId),replace:true}).project;
}
