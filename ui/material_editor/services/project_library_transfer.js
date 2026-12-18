import {isCompositionMaterial,emptyComposition,normalizeComposition} from '../../material_composition.js';
/** Main Host authoring candidate only. Native repository has already validated
 * the exact closure and staged immutable source records. No source resolution,
 * filesystem access, renderer execution or separate document authority here. */
import {emptyGeneratorSources,normalizeGeneratorSources} from '../../scene_generator_sources.js';
import {emptyTextureDrafts,normalizeTextureDrafts,sameTextureAsset} from '../../material_texture_drafts.js';
import {normalizePreviewMaterial} from '../../preview_materials.js';
const fail=code=>{throw Error(code)};
const hex64=v=>typeof v==='string'&&/^[a-f0-9]{64}$/.test(v);
const random=()=>Array.from(globalThis.crypto.getRandomValues(new Uint8Array(32)),v=>v.toString(16).padStart(2,'0')).join('');
const by=(rows,key)=>new Map(rows.map(r=>[r[key],r]));
function token(map,id,copy){const v=map?.[id];if(!hex64(v))fail('RW_PROJECT_LIBRARY_STAGE_RECEIPT');return copy?random():v;}
export function buildProjectLibraryCandidate(project,receipt,{copy=false}={}){
 if(receipt?.schema!=='rw.projectLibrary.stage/1'||!['material','generator'].includes(receipt.kind)||!/^le_[a-f0-9]{64}$/.test(receipt.entryId)||!hex64(receipt.revision)||!hex64(receipt.materialToken)||typeof copy!=='boolean')fail('RW_PROJECT_LIBRARY_STAGE_RECEIPT');
 const payload=receipt.payload,kind=receipt.kind,graph=receipt.remappedComposition;
 if(!!payload?.materialComposition!==!!graph||graph&&(copy?!hex64(receipt.copyNonce):receipt.copyNonce!==undefined))fail('RW_PROJECT_LIBRARY_STAGE_RECEIPT');
 const randomCopy=copy&&!graph;
 if(!Array.isArray(payload?.userMaterials)||payload.userMaterials.length!==(kind==='material'?1:0))fail('RW_PROJECT_LIBRARY_STAGE_RECEIPT');
 const srcUsers=new Set(payload.userMaterials.map(m=>m.id));
 const srcDrafts=normalizeTextureDrafts(payload.textureDrafts,srcUsers,{requireReferenced:true});
 const srcSources=normalizeGeneratorSources(payload.generatorSources,srcUsers,srcDrafts.bindings);
 if(kind==='generator'&&(srcSources.instances.length!==1||srcSources.connections.length||srcDrafts.assets.length))fail('RW_PROJECT_LIBRARY_STAGE_RECEIPT');
 const next=structuredClone(project),drafts=next.textureDrafts??emptyTextureDrafts(),sources=next.generatorSources??emptyGeneratorSources();
 const materialId=kind==='material'?'user:lib-'+(randomCopy?random():receipt.materialToken):null;
 const generatorIds=new Map(srcSources.instances.map(i=>[i.id,'gi_'+token(receipt.generatorTokens,i.id,randomCopy).slice(0,32)]));
 const textureIds=new Map(srcDrafts.assets.map(a=>[a.id,'texw_'+token(receipt.textureTokens,a.id,randomCopy)+'_'+a.descriptor.colorEncoding]));
 const remappedMaterial=materialId?normalizePreviewMaterial({...payload.userMaterials[0],id:materialId}):null;
 const remappedGenerators=srcSources.instances.map(i=>({...i,id:generatorIds.get(i.id)}));
 const remappedAssets=srcDrafts.assets.map(a=>{if(!a.workspaceSource||a.libraryFollow||a.folderId||a.dataBase64)fail('RW_PROJECT_LIBRARY_STAGE_RECEIPT');return {...a,id:textureIds.get(a.id)};});
 const remappedBindings=srcDrafts.bindings.map(b=>({...b,materialId,assetId:textureIds.get(b.assetId)}));
 const remappedConnections=srcSources.connections.map(c=>({...c,materialId,instanceId:generatorIds.get(c.instanceId)}));
 const collision=()=>fail('RW_PROJECT_LIBRARY_LOCAL_COPY_CHANGED: use Add Independent Copy');
 function compatible(existing,incoming){const lookup=by(existing,'id');for(const r of incoming){const old=lookup.get(r.id);if(old&&!sameTextureAsset(old,r))collision();}}
 compatible(next.userMaterials,remappedMaterial?[remappedMaterial]:[]);compatible(sources.instances,remappedGenerators);compatible(drafts.assets,remappedAssets);
 const instanceId=kind==='generator'?remappedGenerators[0].id:null;
 const sameRows=(a,b)=>sameTextureAsset([...a].sort((x,y)=>x.input.localeCompare(y.input)),[...b].sort((x,y)=>x.input.localeCompare(y.input)));
 // The native stage remaps all authored IDs and typed references. Main merges
 // its exact closed candidate; never interprets or rewrites PCS controls.
 const existingGraph=next.materialComposition??emptyComposition();
 const pairs=graph?[[existingGraph.nodes,graph.nodes],[existingGraph.controls.nodes,graph.controls.nodes],[existingGraph.controls.parameters,graph.controls.parameters],[existingGraph.moduleCalls??[],graph.moduleCalls??[]]]:[];
 const targetNodes=graph?new Set([...graph.nodes.map(n=>'operator/'+n.id),...(graph.moduleCalls??[]).map(n=>'module/'+n.id),...(materialId?['material/'+materialId]:[])]):new Set();
 const targetSlots=graph?new Set([...graph.nodes.map(n=>n.id),...graph.controls.nodes.map(n=>n.id),...(graph.moduleCalls??[]).map(n=>n.id),...remappedGenerators.map(i=>i.id)]):new Set();
 const canonicalRows=(a,key)=>[...a].sort((x,y)=>key(x).localeCompare(key(y)));
 const pin=r=>JSON.stringify([r.entryId,r.revision]);
 const snapshots=graph?.moduleRevisions??[],existingSnapshots=existingGraph.moduleRevisions??[];
 // Shared immutable revisions may be deduplicated; a different payload under
 // the same pin is never silently replaced. Calls remain independent.
 for(const r of snapshots){const old=existingSnapshots.find(o=>pin(o)===pin(r));if(old&&!sameTextureAsset(old,r))collision();}
 if(graph&&!sameTextureAsset(payload.materialComposition.moduleRevisions??[],snapshots))fail('RW_PROJECT_LIBRARY_STAGE_RECEIPT');
 const graphMatches=()=>{
  if(!graph||snapshots.some(r=>!existingSnapshots.some(o=>pin(o)===pin(r)&&sameTextureAsset(o,r))))return false;
  if(pairs.some(([old,rows])=>rows.some(r=>!old.some(o=>o.id===r.id&&sameTextureAsset(o,r)))))return false;
  const edges=existingGraph.edges.filter(e=>targetNodes.has(e.to.node)),slots=existingGraph.controls.slots.filter(s=>targetSlots.has(s.target.nodeId));
  const edgeKey=e=>JSON.stringify([e.to.node,e.to.port]),slotKey=s=>JSON.stringify([s.target.nodeId,s.target.portId]);
  return sameTextureAsset(canonicalRows(edges,edgeKey),canonicalRows(graph.edges,edgeKey))&&sameTextureAsset(canonicalRows(slots,slotKey),canonicalRows(graph.controls.slots,slotKey));
 };
 if(graph)normalizeComposition(graph,{userMaterials:remappedMaterial?[remappedMaterial]:[],generatorSources:{instances:remappedGenerators,connections:remappedConnections},textureDrafts:{assets:remappedAssets,bindings:remappedBindings},assignments:[]});
 if(materialId&&next.userMaterials.some(m=>m.id===materialId)){
  if(graph?!graphMatches():isCompositionMaterial(next.materialComposition,materialId)||remappedGenerators.some(i=>existingGraph.controls.slots.some(s=>s.target.nodeId===i.id)))collision();
  // Existing local material is reusable only if its complete source projection
  // still matches the immutable library revision. Never repair/replace it.
  if(!sameRows(drafts.bindings.filter(b=>b.materialId===materialId),remappedBindings)||!sameRows(sources.connections.filter(c=>c.materialId===materialId),remappedConnections)||remappedGenerators.some(i=>!sources.instances.some(x=>x.id===i.id))||remappedAssets.some(a=>!drafts.assets.some(x=>x.id===a.id)))collision();
  return {project,materialId,instanceId,reused:true,sources,drafts};
 }
 if(instanceId&&sources.instances.some(i=>i.id===instanceId)){if(graph?!graphMatches():existingGraph.controls.slots.some(s=>s.target.nodeId===instanceId))collision();return {project,materialId,instanceId,reused:true,sources,drafts};}
 if(graph&&(pairs.some(([old,rows])=>rows.some(r=>old.some(o=>o.id===r.id)))||existingGraph.edges.some(e=>targetNodes.has(e.to.node))||existingGraph.controls.slots.some(s=>targetSlots.has(s.target.nodeId))||remappedGenerators.some(i=>sources.instances.some(o=>o.id===i.id))))collision();
 function appendMissing(existing,incoming){const ids=new Set(existing.map(r=>r.id));for(const r of incoming)if(!ids.has(r.id)){existing.push(r);ids.add(r.id);}}
 if(remappedMaterial)next.userMaterials.push(remappedMaterial);
 if(next.userMaterials.length>128)fail('PROJECT_MATERIALS_INVALID');
 appendMissing(sources.instances,remappedGenerators);appendMissing(drafts.assets,remappedAssets);
 sources.connections.push(...remappedConnections);drafts.bindings.push(...remappedBindings);
 const users=new Set(next.userMaterials.map(m=>m.id));
 const nd=normalizeTextureDrafts(drafts,users),ns=normalizeGeneratorSources(sources,users,nd.bindings);
 if(nd.assets.length||nd.sceneSets?.length)next.textureDrafts=nd;else delete next.textureDrafts;
 if(ns.instances.length)next.generatorSources=ns;else delete next.generatorSources;
 if(graph){const merged=structuredClone(existingGraph);merged.nodes.push(...graph.nodes);merged.edges.push(...graph.edges);for(const k of ['nodes','slots','parameters'])merged.controls[k].push(...graph.controls[k]);if(graph.moduleCalls?.length){merged.moduleCalls??=[];merged.moduleRevisions??=[];merged.moduleCalls.push(...graph.moduleCalls);for(const r of snapshots)if(!merged.moduleRevisions.some(o=>pin(o)===pin(r)))merged.moduleRevisions.push(r);}next.materialComposition=normalizeComposition(merged,next);}
 return {project:next,materialId,instanceId,reused:false,sources:ns,drafts:nd};
}
