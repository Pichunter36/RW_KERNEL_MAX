import {surfaceDefinition} from "../material_definition.js";
import {normalizeOpticalProfile} from "../material_optical_profile.js";
import {generatorControlSlots,materialUsesGeneratorControls,hasComposition,emptyComposition,buildCompositionCandidate,isCompositionMaterial,normalizeComposition,compositionAssignmentCandidate,hasAssignedComposition,compositionAfterDirectEdit,isMaterialPcs,materialPcsSlot,materialPcsTransaction,materialCopyIntent,materialPasteIntent,materialPcsReadout} from '../material_composition.js';
import {graphPresentationDomain,editGraphPresentation,pruneGraphPresentation,emptyGraphPresentation,hasGraphPresentation} from '../material_graph_presentation.js';
import {buildProjectLibraryCandidate} from '../material_editor/services/project_library_transfer.js';
import {affectedMaterialIds,buildGraphCandidate,buildGraphMaterialCandidate,textureConnectionCandidate,assignGeneratorBundleCandidate} from '../material_editor/services/scene_material_graph.js';
import {MAX_COMPILED_IMAGES} from '../material_source_limits.js';
import {normalizeGeneratorSources,emptyGeneratorSources,sourceRevisionCandidate,assertExistingDefinitionsUnchanged,assignGeneratorToMaterial} from '../scene_generator_sources.js';
import {nativeBaseColorInput,nativeTextureTransport} from '../renderer/native_base_color_input.js';
import {libraryPolicyDraft,stageLibraryFollowers} from '../material_editor/library_follow.js';
import {sameTextureAsset,sameTextureReceipt,texturePresentation,validTextureName,validTextureFolder,resolveLogicalTextureAsset,freshLogicalTextureAsset} from '../material_texture_drafts.js';
import {validWorkspaceReference,validWorkspaceSource,workspaceSourceMatchesDescriptor,workspaceSceneChannels} from '../material_editor/workspace_textures.js';
import {createViewportDraftHost} from '../material_viewport_draft.js';
import {createPreviewMaterialStore,editMaterialDefinition} from '../preview_materials.js';
import {createMaterialOperationHistory} from '../material_operation_history.js';
/** MAT-1B: one project authority in main. The detached window receives a
 * read-only snapshot and sends bounded semantic intents, not DOM or project writes. */
export const MATERIAL_WINDOW='material-editor';
export const MAT_EVENTS=Object.freeze({state:'rw-material-editor-state',request:'rw-material-editor-request',intent:'rw-material-editor-intent',hidden:'rw-material-editor-hidden',preview:'rw-material-editor-preview'});
const fail=code=>{throw Error(code)};
const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
const materialId=id=>typeof id==='string'&&id.length<=128&&/^(builtin|user):[a-z0-9-]+$/.test(id);
export function materialAuthorityStamp(store,sceneRevision,selection){return JSON.stringify([sceneRevision,store.projectRevision(),selection]);}
export function applyMaterialIntent(store,intent,{stamp,selection}){
 if(!intent||intent.stamp!==stamp)fail('MATERIAL_EDITOR_STALE_STATE');
 if(!materialId(intent.id)||!store.resolve(intent.id))fail('MATERIAL_EDITOR_UNKNOWN_MATERIAL');
 const current=store.resolve(intent.id);
 if(intent.kind==='edit'){
  const c=intent.changes;
  if(!c||typeof c!=='object'||Array.isArray(c)||Object.keys(c).length!==1)fail('MATERIAL_EDITOR_INVALID_EDIT');
  const [key]=Object.keys(c),v=c[key];
  const limits={metallic:[0,1],roughness:[.04,1],clearcoat:[0,1],emissionStrength:[0,16]};
  if(key==='name'){if(typeof v!=='string'||!v.trim()||v.length>64)fail('MATERIAL_EDITOR_INVALID_NAME');}
  else if(key==='surface'){if(!intent.id.startsWith('user:'))fail('RW_PBR_USER_ONLY');surfaceDefinition(v);}
  else if(key==='opticalProfile'){if(!intent.id.startsWith('user:'))fail('RW_PBR_USER_ONLY');if(v!==null)normalizeOpticalProfile(v);}
  else if(key==='emissionColor'){if(v!==null&&(typeof v!=='string'||!/^#[0-9a-f]{6}$/i.test(v)))fail('MATERIAL_EDITOR_INVALID_COLOR');}
  else if(key==='color'){if(typeof v!=='string'||!/^#[0-9a-f]{6}$/i.test(v))fail('MATERIAL_EDITOR_INVALID_COLOR');}
  else if(!Object.hasOwn(limits,key)||typeof v!=='number'||!Number.isFinite(v)||v<limits[key][0]||v>limits[key][1])fail('MATERIAL_EDITOR_INVALID_VALUE');
  if(intent.id.startsWith('builtin:')){
   if(store.exportProjectState().userMaterials.length>=128)fail('MATERIAL_EDITOR_LIBRARY_FULL');
   const created=store.createUser({...editMaterialDefinition(current,c),name:(current.name+' (custom)').slice(0,64)});
   return {id:created.id,libraryChanged:true};
  }
  store.editUser(intent.id,c);return {id:intent.id,libraryChanged:key==='name'};
 }
 if(intent.kind==='forkTextureForMaterial'){
  store.forkTextureForMaterial(intent.assetId,intent.id);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='deleteLogicalTexture'){
  store.deleteLogicalTexture(intent.assetId,{removeBindings:intent.removeBindings===true,materialId:intent.scope==='MATERIAL'?intent.id:null});return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='editTexturePresentation'){
  store.editTexturePresentation(intent.assetId,intent.changes);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='deleteSceneTextureSet'){
  store.deleteSceneTextureSet(intent.bundleKey);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='deleteTextureAsset'){
  store.deleteTextureAsset(intent.assetId);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='setTextureMappingMembership'){
  store.setTextureMappingMembership(intent.id,intent.input,intent.linked);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='setTextureAddressMode'){
  store.setTextureAddressMode(intent.id,intent.input,intent.mode);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='setTextureUvTransform'){
  store.setTextureUvTransform(intent.id,intent.input,intent.transform);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='setTextureNormalStrength'){
  store.setTextureNormalStrength(intent.id,intent.input,intent.strength);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='setTextureValueTransform'){
  store.setTextureValueTransform(intent.id,intent.input,intent.transform);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='setTextureRepeatAxes'){
  store.setTextureRepeatAxes(intent.id,intent.input,intent.repeatMm,intent.repeatVMm);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='setTextureRepeat'){
  store.setTextureRepeat(intent.id,intent.input,intent.repeatMm);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='setAllTextureRepeats'){
  store.setAllTextureRepeats(intent.id,intent.repeatMm,intent.repeatVMm);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='removeTexture'){
  if(!intent.id.startsWith("user:"))fail("MATERIAL_TEXTURE_CUSTOM_REQUIRED");
  store.removeTextureDraft(intent.id,intent.input);return {id:intent.id,libraryChanged:true};
 }
 if(intent.kind==='duplicate'){
  if(store.exportProjectState().userMaterials.length>=128)fail('MATERIAL_EDITOR_LIBRARY_FULL');
  return {id:store.createUser({...current,name:(current.name+' copy').slice(0,64)}).id,libraryChanged:true};
 }
 if(intent.kind==='delete'){
  if(!intent.id.startsWith('user:'))fail('MATERIAL_EDITOR_BUILTIN_IMMUTABLE');
  store.removeUser(intent.id);return {id:null,libraryChanged:true};
 }
 if(intent.kind==='assign'||intent.kind==='clear'){
  if(!selection.length||!same(selection,intent.selection))fail('MATERIAL_EDITOR_SELECTION_CHANGED');
  if(intent.kind==='assign'){
   const targets=new Set([...store.getAssignments().keys(),...selection]);
   if(targets.size>2048)fail('MATERIAL_EDITOR_ASSIGNMENT_LIMIT');
   store.assign(selection,intent.id);
  }else store.unassign(selection);
  return {id:intent.id,libraryChanged:false};
 }
 fail('MATERIAL_EDITOR_INVALID_INTENT');
}
export function createMaterialWindowHost({store,getSelection,getSceneRevision,getLighting,events,invoke,onChange,onLibraryChange,message,onViewportDraft=()=>{},selectObjects=null,onPresentationChange=()=>{}}){
 let visible=false,sequence=0,focusEpoch=0,windowEpoch=0,focusId=null,lastKey='',disposed=false,importBusy=false;
 const history=createMaterialOperationHistory(store,{sceneRevision:getSceneRevision});
 const selection=()=>[...new Set(getSelection())];
 const stamp=()=>materialAuthorityStamp(store,getSceneRevision(),selection());
 const viewportDraft=createViewportDraftHost({store,stamp,windowEpoch:()=>windowEpoch,visible:()=>visible&&!disposed,onChange:onViewportDraft});
 const snapshot=()=>{const selected=selection();return {stamp:materialAuthorityStamp(store,getSceneRevision(),selected),materials:store.list(),assignments:[...store.getAssignments()].map(([objectId,materialId])=>({objectId,materialId})),selection:selected,graphPresentation:store.graphPresentation?.(),materialComposition:store.materialComposition?.(),materialCatalog:store.materialCatalog?.(),lighting:getLighting(),textureDrafts:store.textureDrafts(),...(store.generatorSources?.().instances.length?{generatorSources:store.generatorSources()}:{}),focusId,focusEpoch,windowEpoch,history:history.status()};};
 // Common admission for all source relationship candidates. The caller commits
 // only after the current stamp/window fence and native receipt both pass.
 async function admitSourceCandidate(p,state,candidate,drafts,extraOwners=[],definitionUpdate=null,candidateUsers=null,compositionProject=null){
  const users=candidateUsers??state.materials.filter(m=>m.id.startsWith('user:')).map(m=>m.id),userSet=new Set(users);
  const affected=affectedMaterialIds({sources:state.generatorSources??emptyGeneratorSources(),drafts:state.textureDrafts},{sources:candidate,drafts});
  const owners=[...new Set([...store.getAssignments().values(),...extraOwners,...affected])].filter(id=>userSet.has(id));
  const slots=state.materialComposition?.controls?.slots?.filter(s=>s.target.portId.startsWith('parameter:')&&!state.materialComposition.moduleCalls?.some(c=>c.id===s.target.nodeId))??[];
  for(const s of slots){const old=state.generatorSources?.instances.find(i=>i.id===s.target.nodeId),i=candidate.instances.find(i=>i.id===s.target.nodeId),id=s.target.portId.slice(10);
   if(!old||!i||!sameTextureAsset(old.definition,i.definition)||Object.hasOwn(old.overrides,id)!==Object.hasOwn(i.overrides,id)||Object.hasOwn(old.overrides,id)&&!sameTextureAsset(old.overrides[id],i.overrides[id])||definitionUpdate?.definitionId===i.definition.id)fail('PCS_GENERATOR_CONTROL_IN_USE');
  }
  const context=compositionProject??{...store.exportProjectState(),generatorSources:candidate,textureDrafts:drafts};const exactProject=context.materialComposition?.controls?.slots?.some(s=>s.target.portId.startsWith('parameter:')&&!context.materialComposition.moduleCalls?.some(c=>c.id===s.target.nodeId))?context:null;
  const staticTransport=nativeTextureTransport(nativeBaseColorInput(drafts,{assignments:Object.fromEntries(owners.map(id=>[id,id]))}));
  if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;
  let receipt;try{if(hasComposition(context.materialComposition)){const project=compositionProject??{...store.exportProjectState(),generatorSources:candidate,textureDrafts:drafts};if(project.materialComposition)normalizeComposition(project.materialComposition,project);const proof=await invoke('rw_material_composition_validate',{project});if(proof?.accepted!==true||proof.schema!=='rw.materialComposition.candidate/2')fail('MAT_GRAPH_CANDIDATE_RECEIPT');}receipt=await invoke('rw_uss_prepare_candidate',{sources:candidate,users,owners,staticDrafts:staticTransport.workspaceTextures??null,...(definitionUpdate?{definitionUpdate}:{}),...(exactProject?{project:exactProject}:{})});}finally{importBusy=false;}
  if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp())fail('MATERIAL_EDITOR_STALE_STATE');
  if(receipt?.schema!=='rw.uss.candidate/1'||receipt.accepted!==true||!Number.isInteger(receipt.images)||receipt.images<0||receipt.images>MAX_COMPILED_IMAGES||!Number.isInteger(receipt.records)||receipt.records<0||receipt.records>owners.length)fail('USS_CANDIDATE_RECEIPT');
  return receipt;
 }
 const publish=async(force=false,reply=null)=>{
  if(disposed||!visible)return;
  const state=snapshot(),key=JSON.stringify(state);
  if(!force&&key===lastKey)return;lastKey=key;
  await events.emitTo(MATERIAL_WINDOW,MAT_EVENTS.state,{...state,sequence:++sequence,reply});
 };
 const report=error=>message('MATERIAL EDITOR · '+String(error),true);
 const unlisteners=[];
 const listen=async(name,fn)=>{unlisteners.push(await events.listen(name,fn))};
 const ready=Promise.all([
  listen(MAT_EVENTS.request,()=>{void publish(true).catch(report)}),
  listen(MAT_EVENTS.hidden,()=>{visible=false;lastKey='';viewportDraft.clear()}),
  listen(MAT_EVENTS.preview,e=>{try{viewportDraft.accept(e.payload)}catch(error){report(error)}}),
  listen(MAT_EVENTS.intent,async e=>{
   const p=e.payload;
   if(!visible||disposed||!p||p.windowEpoch!==windowEpoch||!Number.isSafeInteger(p.requestId)||p.requestId<1)return;
   if(p.stamp===stamp())viewportDraft.barrier(p.previewSequence);
   let reply;
   try{
    let state=snapshot(),result;
    if(p.kind==='compositionInspect'){
     if(p.stamp!==state.stamp||!isMaterialPcs(state.materialComposition)||typeof p.nodeId!=='string')fail('MATERIAL_EDITOR_STALE_STATE');
     if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;let values;
     try{values=await materialPcsReadout(invoke,store.exportProjectState(),p.nodeId);}finally{importBusy=false;}
     if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp())fail('MATERIAL_EDITOR_STALE_STATE');
     result={presentationOnly:true,readOnly:true,readout:{nodeId:p.nodeId,values}};
    }else if(p.kind==='compositionEdit'){
     if(p.stamp!==state.stamp||!store.materialComposition)fail('MATERIAL_EDITOR_STALE_STATE');
     const original=store.exportProjectState(),existing=original.materialComposition;
     // All structural edits use the same /4 native admission; no legacy migration.
     let pcsAction=null,next,extract=null,published=null;
     if(p.action?.kind==='pasteSelection'){
      const paste=materialPasteIntent(original,p.action);next={project:structuredClone(original),placements:[],copyPlacements:paste.placements};next.project.materialComposition??=emptyComposition();pcsAction={kind:'edit',command:paste.command};
     }else if(p.action?.kind==='copySelection'){
      const copy=materialCopyIntent(original,p.action);next={project:structuredClone(original),placements:[],copyPlacements:copy.placements};next.project.materialComposition??=emptyComposition();pcsAction={kind:'edit',command:copy.command};
     }else if(p.action?.kind==='extractModule'){
      extract=p.action;if(!Array.isArray(extract.selection)||!extract.selection.length||extract.selection.length>1024||typeof extract.newId!=='string'||typeof extract.expected!=='string'||!Array.isArray(extract.position)||extract.position.length!==2||extract.position.some(v=>!Number.isFinite(v)||Math.abs(v)>1000000))fail('PCS_EDIT_INVALID');
      next={project:structuredClone(original),placements:[],copyPlacements:[{key:'module/'+extract.newId,position:extract.position}],nodeId:extract.newId};
     }else if(p.action?.kind==='moduleEdit'){
      const command=p.action.command;if(!command||typeof command.kind!=='string')fail('PCS_EDIT_INVALID');
      next={project:structuredClone(original),placements:[]};next.project.materialComposition??=emptyComposition();pcsAction={kind:'moduleEdit',command};
      if(['insert','duplicate'].includes(command.kind)){const id=command.kind==='insert'?command.call?.id:command.newId;if(typeof id!=='string'||!Array.isArray(p.action.position)||p.action.position.length!==2||p.action.position.some(v=>!Number.isFinite(v)||Math.abs(v)>1000000))fail('PCS_EDIT_INVALID');next.copyPlacements=[{key:'module/'+id,position:p.action.position}];next.nodeId=id;}
     }else if(p.action?.kind==='pcsControl'){
      if(Object.keys(p.action).length!==2||!isMaterialPcs(existing)&&!(existing===undefined&&p.action.command?.portId?.startsWith('parameter:')))fail('PCS_EDIT_INVALID');next={project:structuredClone(original),placements:[]};next.project.materialComposition??=emptyComposition();pcsAction={kind:'edit',command:p.action.command};
     }else if(p.action?.kind==='setLocal'&&materialPcsSlot(existing,p.action.node,p.action.port)){
      next={project:structuredClone(original),placements:[]};pcsAction={kind:'edit',command:{kind:'setLocal',nodeId:p.action.node,portId:p.action.port,local:{kind:'literal',value:p.action.value}}};
     }else{
      next=buildCompositionCandidate(original,p.action);
      if(next.project.materialComposition)pcsAction={kind:'complete'};
     }
     const domain=graphPresentationDomain(next.project,state.materials.filter(m=>m.id.startsWith('builtin:')));
     let presentation=pruneGraphPresentation(next.project.graphPresentation??emptyGraphPresentation(),domain);
     if(next.placements.length)presentation=editGraphPresentation(presentation,domain,{kind:'move',positions:next.placements});
     if(hasGraphPresentation(presentation))next.project.graphPresentation=presentation;else delete next.project.graphPresentation;
     if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;let receipt;
     try{
      if(extract){
       // Publication and scene mutation have separate authorities. The CAS
       // snapshot identifies exactly one new entry; never use a later HEAD.
       const listed=await invoke('rw_project_library_list');if(listed.etag!==extract.expected||p.stamp!==stamp())fail('MATERIAL_EDITOR_STALE_STATE');
       const documentJson=JSON.stringify(existing),documentSha256=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode(documentJson))),x=>x.toString(16).padStart(2,'0')).join('');
       if(p.stamp!==stamp())fail('MATERIAL_EDITOR_STALE_STATE');
       const saved=await invoke('rw_project_library_module_save_selection',{expected:extract.expected,replace:null,metadata:extract.metadata,documentJson,documentSha256,selection:extract.selection,extractCallId:extract.newId,generatorIds:(original.generatorSources?.instances??[]).map(i=>i.id),generatorSources:original.generatorSources??emptyGeneratorSources()});
       const added=saved.catalog.entries.filter(e=>!listed.catalog.entries.some(old=>old.id===e.id));
       if(added.length!==1||added[0].kind!=='materialModule')fail('MAT_MODULE_PUBLICATION_RECEIPT');published=added[0];
       if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp())fail('MATERIAL_EDITOR_STALE_STATE');
       pcsAction={kind:'moduleEdit',command:{kind:'extract',call:{id:extract.newId,name:published.metadata.name,entryId:published.id,revision:published.revision,overrides:{}},selection:extract.selection}};
      }
      if(pcsAction){next.project.materialComposition=await materialPcsTransaction(invoke,next.project,pcsAction);receipt={schema:'rw.materialComposition.candidate/2',accepted:true};}
      else receipt=await invoke('rw_material_composition_validate',{project:next.project});
     }catch(error){if(published)fail('MODULE_SAVED_SCENE_UNCHANGED · '+published.id+' · '+String(error));throw error;}finally{importBusy=false;}
     if(!hasComposition(next.project.materialComposition))delete next.project.materialComposition;
     if(next.copyPlacements?.length){const acceptedDomain=graphPresentationDomain(next.project,state.materials.filter(m=>m.id.startsWith('builtin:')));const accepted=editGraphPresentation(pruneGraphPresentation(next.project.graphPresentation??emptyGraphPresentation(),acceptedDomain),acceptedDomain,{kind:'move',positions:next.copyPlacements});next.project.graphPresentation=accepted;}
     if(next.project.graphPresentation){const acceptedLayout=pruneGraphPresentation(next.project.graphPresentation,graphPresentationDomain(next.project,state.materials.filter(m=>m.id.startsWith('builtin:'))));if(hasGraphPresentation(acceptedLayout))next.project.graphPresentation=acceptedLayout;else delete next.project.graphPresentation;}
     if(new TextEncoder().encode(JSON.stringify({contract:'rw.kernel.max.appearance/1.0',...next.project,lighting:state.lighting})).length>(next.project.textureDrafts?1536:512)*1024)fail(published?'MODULE_SAVED_SCENE_UNCHANGED · '+published.id+' · MAT_GRAPH_APPEARANCE_BUDGET':'MAT_GRAPH_APPEARANCE_BUDGET');
     if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp()||receipt?.schema!=='rw.materialComposition.candidate/2'||receipt.accepted!==true)fail(published?'MODULE_SAVED_SCENE_UNCHANGED · '+published.id:'MATERIAL_EDITOR_STALE_STATE');
     const tx=history.begin();store.restoreHistoryState(next.project);history.record(tx,{libraryChanged:true});result={libraryChanged:true,nodeId:next.nodeId,nodeKeys:next.copyPlacements?.map(p=>p.key)};
    }else if(p.kind==='assign'&&(isCompositionMaterial(state.materialComposition,p.id)||materialUsesGeneratorControls(state.materialComposition,state.generatorSources,p.id))){
     if(p.stamp!==state.stamp||!state.selection.length||!same(state.selection,p.selection))fail('MATERIAL_EDITOR_STALE_STATE');
     const project=compositionAssignmentCandidate(store.exportProjectState(),state.selection,p.id);
     if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;let receipt;try{receipt=await invoke('rw_material_composition_validate',{project});}finally{importBusy=false;}
     if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp()||receipt?.schema!=='rw.materialComposition.candidate/2'||receipt.accepted!==true)fail('MATERIAL_EDITOR_STALE_STATE');
     const tx=history.begin();store.restoreHistoryState(project);history.record(tx,{beforeId:p.id,afterId:p.id,libraryChanged:false});result={id:p.id,libraryChanged:false};
    }else if(p.kind==='projectLibraryModuleSave'){
     if(p.stamp!==state.stamp||!Array.isArray(p.selection)||!p.selection.length||p.selection.length>1024)fail('MATERIAL_EDITOR_STALE_STATE');
     const project=store.exportProjectState(),doc=project.materialComposition;if(!doc)fail('MAT_MODULE_SELECTION');
     const documentJson=JSON.stringify(doc),documentSha256=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode(documentJson))),x=>x.toString(16).padStart(2,'0')).join('');
     if(p.stamp!==stamp()||importBusy)fail('MATERIAL_EDITOR_STALE_STATE');importBusy=true;
     try{await invoke('rw_project_library_module_save_selection',{expected:p.expected,replace:p.replace??null,metadata:p.metadata,documentJson,documentSha256,selection:p.selection,...(project.generatorSources?.instances.some(i=>p.selection.includes(i.id))?{generatorSources:project.generatorSources}:{})});}finally{importBusy=false;}
     result={libraryChanged:false,presentationOnly:true};
    }else if(p.kind==='projectLibrarySave'){
     if(p.stamp!==state.stamp||!['material','generator'].includes(p.resourceKind)||typeof p.sourceId!=='string')fail('MATERIAL_EDITOR_STALE_STATE');
     if(p.resourceKind==='material'?!state.materials.some(m=>m.id===p.sourceId&&m.id.startsWith('user:')):!state.generatorSources?.instances.some(i=>i.id===p.sourceId))fail('RW_PROJECT_LIBRARY_ROOT_MISSING');
     if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;
     try{await invoke('rw_project_library_save',{kind:p.resourceKind,sourceId:p.sourceId,expected:p.expected,replace:p.replace??null,metadata:p.metadata,project:store.exportProjectState()});}finally{importBusy=false;}
     // Library publication is independent of scene history and GPU state.
     result={id:p.id,libraryChanged:false,presentationOnly:true};
    }else if(p.kind==='projectLibraryAdd'){
     if(p.stamp!==state.stamp||typeof p.entryId!=='string'||typeof p.revision!=='string'||typeof p.copy!=='boolean')fail('MATERIAL_EDITOR_STALE_STATE');
     if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;let receipt;
     const copyNonce=p.copy?Array.from(crypto.getRandomValues(new Uint8Array(32)),b=>b.toString(16).padStart(2,'0')).join(''):undefined;
     try{receipt=await invoke('rw_project_library_stage',{entryId:p.entryId,revision:p.revision,...(copyNonce?{copyNonce}:{})});}finally{importBusy=false;}
     if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp()||receipt?.entryId!==p.entryId||receipt?.revision!==p.revision)fail('MATERIAL_EDITOR_STALE_STATE');
     if(receipt?.remappedComposition&&receipt.copyNonce!==copyNonce)fail('RW_PROJECT_LIBRARY_STAGE_RECEIPT');
     const next=buildProjectLibraryCandidate(store.exportProjectState(),receipt,{copy:p.copy});
     if(!next.reused){
      if(receipt.remappedComposition){if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;let proof;try{proof=await invoke('rw_material_composition_validate',{project:next.project});}finally{importBusy=false;}if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp()||proof?.schema!=='rw.materialComposition.candidate/2'||proof.accepted!==true)fail('MAT_GRAPH_CANDIDATE_RECEIPT');}
      await admitSourceCandidate(p,state,next.sources,next.drafts,next.materialId?[next.materialId]:[],null,next.project.userMaterials.map(m=>m.id),next.project);
      const tx=history.begin();store.restoreHistoryState(next.project);history.record(tx,{beforeId:p.id,afterId:next.materialId??p.id,libraryChanged:true});
     }
     result={id:next.materialId??p.id,instanceId:next.instanceId,libraryChanged:!next.reused,presentationOnly:next.reused};
    }else if(p.kind==='materialCatalog'){
     if(p.stamp!==state.stamp||!materialId(p.id)||!store.resolve(p.id)||!store.editMaterialCatalog)fail('MATERIAL_EDITOR_STALE_STATE');
     const tx=history.begin();store.editMaterialCatalog(p.action);history.record(tx,{beforeId:p.id,afterId:p.id,libraryChanged:false,presentationOnly:true});result={id:p.id,libraryChanged:false,presentationOnly:true};
    }else if(p.kind==='graphPresentation'){
     if(p.stamp!==state.stamp||!store.editGraphPresentation)fail('MATERIAL_EDITOR_STALE_STATE');
     const tx=history.begin();store.editGraphPresentation(p.action);history.record(tx,{beforeId:p.id,afterId:p.id,libraryChanged:false,presentationOnly:true});result={id:p.id,libraryChanged:false,presentationOnly:true};
    }else if(p.kind==='graphSelectObjects'){
     if(p.stamp!==state.stamp||!store.resolve(p.materialId)||!selectObjects)fail('MATERIAL_EDITOR_STALE_STATE');
     const ids=state.assignments.filter(a=>a.materialId===p.materialId).map(a=>a.objectId);await selectObjects(ids);result={id:p.id,libraryChanged:false,presentationOnly:true};
    }else if(p.kind==='graphMaterial'){
     if(p.stamp!==state.stamp||!materialId(p.id)||!store.resolve(p.id))fail('MATERIAL_EDITOR_STALE_STATE');
     const next=buildGraphMaterialCandidate(store.exportProjectState(),state.materials,p.action);
     await admitSourceCandidate(p,state,next.sources,next.drafts,next.createdMaterialId?[next.createdMaterialId]:[],null,next.project.userMaterials.map(m=>m.id),next.project);
     const transaction=history.begin();store.restoreHistoryState(next.project);
     result={id:next.createdMaterialId??(store.resolve(p.id)?p.id:null),libraryChanged:true,instanceId:next.createdInstanceId};
     history.record(transaction,{beforeId:p.id,afterId:result.id,libraryChanged:true});
    }else if(p.kind==='graphEdit'){
     if(p.stamp!==state.stamp||!materialId(p.id)||!store.resolve(p.id))fail('MATERIAL_EDITOR_STALE_STATE');
     const before=state.generatorSources??emptyGeneratorSources(),users=new Set(state.materials.filter(m=>m.id.startsWith('user:')).map(m=>m.id));
     const action=p.action,next=buildGraphCandidate(before,state.textureDrafts,users,action,{composition:state.materialComposition});
     const project=hasComposition(state.materialComposition)?compositionAfterDirectEdit(store.exportProjectState(),next.sources,next.drafts,action):null;
     const graphChanged=project&&!sameTextureAsset(project.materialComposition,state.materialComposition);
     if(graphChanged||!sameTextureAsset(before,next.sources)||!sameTextureAsset(state.textureDrafts,next.drafts)){
      await admitSourceCandidate(p,state,next.sources,next.drafts,[],null,null,project);
      const transaction=history.begin();if(graphChanged)store.restoreHistoryState(project);else store.commitSourceAssignment(next.sources,next.drafts);history.record(transaction,{beforeId:p.id,afterId:p.id,libraryChanged:true});
     }
     result={id:p.id,libraryChanged:true,instanceId:next.createdInstanceId};
    }else if(p.kind==='assignGeneratorBundle'){
     if(p.stamp!==state.stamp||!materialId(p.id)||!p.id.startsWith('user:')||!store.resolve(p.id))fail('MATERIAL_EDITOR_STALE_STATE');
     const project=assignGeneratorBundleCandidate(store.exportProjectState(),p.id,p.instance);
     if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;
     try{const proof=await invoke('rw_material_composition_validate',{project});if(proof?.accepted!==true||proof.schema!=='rw.materialComposition.candidate/2')fail('MAT_GRAPH_CANDIDATE_RECEIPT');}finally{importBusy=false;}
     if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp())fail('MATERIAL_EDITOR_STALE_STATE');
     const transaction=history.begin();store.restoreHistoryState(project);result={id:p.id,libraryChanged:true,instanceId:p.instance.id};history.record(transaction,{beforeId:p.id,afterId:p.id,libraryChanged:true});
    }else if(p.kind==='commitGeneratorSources'||p.kind==='propagateGeneratorSource'||p.kind==='assignGeneratorSource'){
     const propagation=p.kind==='propagateGeneratorSource',assignment=p.kind==='assignGeneratorSource';
     if(p.stamp!==state.stamp||!materialId(p.id)||!store.resolve(p.id)||!propagation&&!p.id.startsWith('user:')||typeof store.commitGeneratorSources!=='function')fail('MATERIAL_EDITOR_STALE_STATE');
     const users=state.materials.filter(m=>m.id.startsWith('user:')).map(m=>m.id),userSet=new Set(users),before=state.generatorSources??emptyGeneratorSources();
     const assigned=assignment?assignGeneratorToMaterial(before,state.textureDrafts,p.sources,p.id,userSet):null;
     if(assignment&&typeof store.commitSourceAssignment!=='function')fail('USS_ASSIGNMENT_UNAVAILABLE');
     let candidate=assigned?assigned.sources:normalizeGeneratorSources(propagation?before:p.sources,userSet,state.textureDrafts.bindings);
     if(propagation){if(typeof p.definitionId!=='string'||!/^graph_[a-f0-9]{32}$/.test(p.definitionId)||p.expectedRevision!==undefined&&!/^[a-f0-9]{64}$/.test(p.expectedRevision))fail('USS_DEFINITION_UPDATE_INVALID');}
     else assertExistingDefinitionsUnchanged(before,candidate);
     const extraOwners=[p.id,...(propagation?candidate.connections.filter(c=>candidate.instances.some(i=>i.id===c.instanceId&&i.definition.kind==='project'&&i.definition.id===p.definitionId)).map(c=>c.materialId):[])];
     const receipt=await admitSourceCandidate(p,state,candidate,assigned?.drafts??state.textureDrafts,extraOwners,propagation?{definitionId:p.definitionId,expectedRevision:p.expectedRevision??null}:null);
     if(propagation){const update=receipt.propagation;if(!update||p.expectedRevision!==undefined&&update.revision!==p.expectedRevision)fail('USS_PROPAGATION_RECEIPT');const next=sourceRevisionCandidate(before,p.definitionId,update.revision);if(next.count!==update.updatedInstances)fail('USS_PROPAGATION_RECEIPT');candidate=normalizeGeneratorSources(next.sources,userSet,state.textureDrafts.bindings);if(hasComposition(state.materialComposition)){const project={...store.exportProjectState(),generatorSources:candidate};normalizeComposition(project.materialComposition,project);if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;try{const proof=await invoke('rw_material_composition_validate',{project});if(proof?.accepted!==true||proof.schema!=='rw.materialComposition.candidate/2')fail('MAT_GRAPH_CANDIDATE_RECEIPT');}finally{importBusy=false;}if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp())fail('MATERIAL_EDITOR_STALE_STATE');}}
     const transaction=history.begin();if(assigned)store.commitSourceAssignment(candidate,assigned.drafts);else store.commitGeneratorSources(candidate);result={id:p.id,libraryChanged:true,...(assigned?{replacedInputs:assigned.replaced}:{}),...(propagation?{updatedInstances:receipt.propagation.updatedInstances}:{})};history.record(transaction,{beforeId:p.id,afterId:p.id,libraryChanged:true});
    }else if(p.kind==='addSceneTextureSet'){
     if(p.stamp!==state.stamp||!validWorkspaceReference({bundleKey:p.bundleKey,output:'set'}))fail('MATERIAL_EDITOR_STALE_STATE');
     if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;try{await invoke('rw_material_texture_verify_set',{key:p.bundleKey});}finally{importBusy=false;}
     if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp())fail('MATERIAL_EDITOR_STALE_STATE');
     const transaction=history.begin();store.addSceneTextureSet(p.bundleKey);result={id:p.id,libraryChanged:true};history.record(transaction,{beforeId:p.id,afterId:p.id,libraryChanged:true});
    }else if(p.kind==='deleteTextureSource'){
     if(p.stamp!==state.stamp||!validWorkspaceReference({bundleKey:p.bundleKey,output:'image'})||!['EMBEDDED','LINKED'].includes(p.storage))fail('MATERIAL_EDITOR_STALE_STATE');
     if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');
     if(state.textureDrafts.assets.some(a=>a.workspaceSource?.bundleKey===p.bundleKey)||(state.textureDrafts.sceneSets??[]).includes(p.bundleKey)||history.usesTextureSource(p.bundleKey))fail('RW_TX_DELETE_REFERENCED');
     importBusy=true;try{await invoke('rw_texture_delete_source',{key:p.bundleKey,storage:p.storage});}finally{importBusy=false;}
     result={id:p.id,libraryChanged:true};
    }else if(p.kind==='applyTextureSet'){
     if(p.stamp!==state.stamp||!materialId(p.id)||!p.id.startsWith('user:')||!store.resolve(p.id)||Object.hasOwn(p,'dataBase64')||Object.hasOwn(p,'assetId')||!validWorkspaceReference({bundleKey:p.bundleKey,output:'set'}))fail('MATERIAL_TEXTURE_CUSTOM_OR_STALE');
     if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;
     const repeats=Object.fromEntries(state.textureDrafts.bindings.filter(b=>b.materialId===p.id).map(b=>[b.input,[b.repeatMm,b.repeatVMm??b.repeatMm]]));let receipt;
     try{receipt=await invoke('rw_material_texture_import_set',{key:p.bundleKey,existingRepeats:repeats});}finally{importBusy=false;}
     if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp())fail('MATERIAL_EDITOR_STALE_STATE');
     if(receipt?.bundleKey!==p.bundleKey||!Array.isArray(receipt.maps)||!receipt.maps.length||receipt.maps.length>6||!Array.isArray(receipt.skipped))fail('PT_SET_RECEIPT_INVALID');
     const seen=new Set();for(const m of receipt.maps){const a=m.asset,s=a?.workspaceSource,axes=m.repeatSizeMm;if(seen.has(m.input)||!a||Object.hasOwn(a,'dataBase64')||!validWorkspaceSource(s)||s.bundleKey!==p.bundleKey||!workspaceSourceMatchesDescriptor(s,a.descriptor)||!workspaceSceneChannels(s,m.input).includes(m.channels)||!Array.isArray(axes)||axes.length!==2||!axes.every(v=>Number.isFinite(v)&&v>=1&&v<=10000)||(repeats[m.input]&&!same(axes,repeats[m.input])))fail('PT_SET_RECEIPT_INVALID');seen.add(m.input);}
     if(p.libraryId!==undefined){
      importBusy=true;try{const candidate={assets:receipt.maps.map(m=>({...m.asset,libraryFollow:p.libraryId})),bindings:receipt.maps.map(m=>({materialId:p.id,input:m.input,assetId:m.asset.id,channels:m.channels,repeatMm:m.repeatSizeMm[0]}))};
       if(typeof p.libraryId!=='string'||!/^library_[0-9a-f]{64}$/.test(p.libraryId))fail('RW_TX_LIBRARY_FOLLOW_ID');
       const staged=await stageLibraryFollowers(invoke,candidate);receipt.maps=receipt.maps.map((m,i)=>({...m,asset:staged.assets[i]}));
      }finally{importBusy=false;}
      if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp())fail('MATERIAL_EDITOR_STALE_STATE');
     }
     const transaction=history.begin();store.applyTextureSet(p.id,receipt.maps);result={id:p.id,libraryChanged:true};history.record(transaction,{beforeId:p.id,afterId:p.id,libraryChanged:true});
     message('TEXTURE SET · '+receipt.maps.length+' assigned · '+receipt.skipped.length+' outputs not assigned');
    }else if(['setLibraryFollow','syncLibraryFollowers'].includes(p.kind)){
     if(p.stamp!==state.stamp||!materialId(p.id)||!store.resolve(p.id))fail('MATERIAL_EDITOR_STALE_STATE');
     if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;
     let candidate;
     try{candidate=p.kind==='setLibraryFollow'?libraryPolicyDraft(state.textureDrafts,p.assetId,p.libraryId):state.textureDrafts;if(p.kind!=='setLibraryFollow'||p.libraryId!==null)candidate=await stageLibraryFollowers(invoke,candidate);}finally{importBusy=false;}
     if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp())fail('MATERIAL_EDITOR_STALE_STATE');
     const transaction=history.begin();store.commitLibraryDrafts(candidate);result={id:p.id,libraryChanged:true};history.record(transaction,{beforeId:p.id,afterId:p.id,libraryChanged:true});
    }else if(p.kind==='replaceTextureSource'){
     if(p.stamp!==state.stamp||!validWorkspaceReference(p.reference)||!materialId(p.id)||!store.resolve(p.id)||Object.hasOwn(p,'dataBase64'))fail('MATERIAL_EDITOR_STALE_STATE');
     const old=state.textureDrafts.assets.find(a=>a.id===p.assetId);if(!old?.workspaceSource)fail('MATERIAL_TEXTURE_NOT_FOUND');
     if(p.expectedSource!==undefined&&(!validWorkspaceReference(p.expectedSource)||old.workspaceSource.bundleKey!==p.expectedSource.bundleKey||old.workspaceSource.output!==p.expectedSource.output))fail('RW_TX_EDIT_SOURCE_CHANGED');
     if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;
     // Compile each distinct required slot/lane before committing the new active receipt.
     const uses=state.textureDrafts.bindings.filter(b=>b.assetId===old.id);
     const variants=new Map([[p.input+':'+p.channels,[p.input,p.channels]],...uses.map(b=>[b.input+':'+b.channels,[b.input,b.channels]])]);
     let asset=null;
     try{for(const [input,channels] of variants.values()){
       const r=await invoke('rw_material_texture_import_workspace',{reference:p.reference,input,channels,existingRepeat:null});const a=r?.asset,s=a?.workspaceSource;
       if(!a||Object.hasOwn(a,'dataBase64')||!validWorkspaceSource(s)||s.bundleKey!==p.reference.bundleKey||s.output!==p.reference.output||!workspaceSourceMatchesDescriptor(s,a.descriptor)||!workspaceSceneChannels(s,input).includes(channels)||a.descriptor.colorEncoding!==old.descriptor.colorEncoding||(asset&&!sameTextureAsset(asset,a)))fail('PT_REPLACE_SOURCE_RECEIPT_INVALID');asset=a;
     }}finally{importBusy=false;}
     if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp())fail('MATERIAL_EDITOR_STALE_STATE');
     const transaction=history.begin();store.replaceTextureSource(old.id,{...asset,...(!old.displayName&&validTextureName(p.displayName)?{displayName:p.displayName}:{})});result={id:p.id,libraryChanged:true};history.record(transaction,{beforeId:p.id,afterId:p.id,libraryChanged:true});
    }else if(['attachTexture','importTextureAsset','assignTextureAsset','assignWorkspaceTexture','graphConnectTexture'].includes(p.kind)){
     if(p.stamp!==state.stamp||!materialId(p.id)||(p.kind!=='importTextureAsset'&&!p.id.startsWith('user:'))||!store.resolve(p.id))fail('MATERIAL_TEXTURE_CUSTOM_OR_STALE');
     const existing=['assignTextureAsset','graphConnectTexture'].includes(p.kind)?store.textureDrafts().assets.find(a=>a.id===p.assetId):null;
     if(['assignTextureAsset','graphConnectTexture'].includes(p.kind)&&!existing)fail('MATERIAL_TEXTURE_NOT_FOUND');
     const workspace=p.kind==='assignWorkspaceTexture'||p.kind==='importTextureAsset'||!!existing?.workspaceSource;
     const reference=existing?.workspaceSource?{bundleKey:existing.workspaceSource.bundleKey,output:existing.workspaceSource.output}:p.reference;
     if(!workspace||!validWorkspaceReference(reference)||p.dataBase64!==undefined||(!existing&&p.assetId!==undefined)||(!existing&&!['assignWorkspaceTexture','importTextureAsset'].includes(p.kind)))fail('RW_TEXTURE_SOURCE_ONLY_REQUIRED');
     if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');
     importBusy=true;const started=performance.now();let asset,repeat=p.repeatMm,repeatV;
     try{
       const old=state.textureDrafts.bindings.find(b=>b.materialId===p.id&&b.input===p.input);
       const existingRepeat=old?[old.repeatMm,old.repeatVMm??old.repeatMm]:null;
       const result=await invoke('rw_material_texture_import_workspace',{reference,input:p.input,channels:p.channels,existingRepeat});
       const axes=result?.repeatSizeMm;
       if(!result?.asset||typeof result.asset.id!=='string'||!Array.isArray(axes)||axes.length!==2||!axes.every(v=>Number.isFinite(v)&&v>=1&&v<=10000)||(existingRepeat&&!same(axes,existingRepeat)))fail('PT_SCENE_MAP_RECEIPT_INVALID');
       asset=result.asset;const origin=asset.workspaceSource;
       if(Object.hasOwn(asset,'dataBase64')||!validWorkspaceSource(origin)||origin.bundleKey!==reference.bundleKey||origin.output!==reference.output||!workspaceSourceMatchesDescriptor(origin,asset.descriptor)||!workspaceSceneChannels(origin,p.input).includes(p.channels))fail('PT_WORKSPACE_SOURCE_RECEIPT_INVALID');
       if(existing&&!sameTextureReceipt(existing,{...asset,id:existing.id,...(existing.libraryFollow?{libraryFollow:existing.libraryFollow}:{})}))fail('PT_WORKSPACE_SOURCE_RECEIPT_MISMATCH');
       [repeat,repeatV]=axes;
       if(!existing&&p.libraryId!==undefined){
        if(typeof p.libraryId!=='string'||!/^library_[0-9a-f]{64}$/.test(p.libraryId))fail('RW_TX_LIBRARY_FOLLOW_ID');
        const staged=await stageLibraryFollowers(invoke,{assets:[{...asset,libraryFollow:p.libraryId}],bindings:[{materialId:p.id,input:p.input,assetId:asset.id,channels:p.channels,repeatMm:repeat}]});asset=staged.assets[0];
       }
      }finally{importBusy=false;}
     if(performance.now()-started>170000)fail('MATERIAL_TEXTURE_IMPORT_TIMEOUT');
     state=snapshot();
     if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==state.stamp)fail('MATERIAL_EDITOR_STALE_STATE');
     asset=existing??(p.kind==='importTextureAsset'&&p.independent===true?freshLogicalTextureAsset(state.textureDrafts,asset):resolveLogicalTextureAsset(state.textureDrafts,asset));
     if(!existing&&!state.textureDrafts.assets.some(a=>a.id===asset.id)){if(validTextureName(p.displayName))asset={...asset,displayName:p.displayName};if(p.folderId&&validTextureFolder(p.folderId))asset={...asset,folderId:p.folderId};}
     const live=state.generatorSources??emptyGeneratorSources();
     const replaceLive=p.kind!=='importTextureAsset'&&live.connections.some(c=>c.materialId===p.id&&c.input===p.input);
     // A graph wire or static-over-live replacement is a full combined candidate.
     // Other legacy static-only calls keep the established import/commit path.
     let combined=null,compositionProject=null;
     if(replaceLive||p.kind==='graphConnectTexture'){
      const users=new Set(state.materials.filter(m=>m.id.startsWith('user:')).map(m=>m.id));
      combined=textureConnectionCandidate(live,state.textureDrafts,users,{materialId:p.id,input:p.input,asset,channels:p.channels,repeatMm:repeat,repeatVMm:repeatV});
      if(p.kind==='graphConnectTexture'&&hasComposition(state.materialComposition))compositionProject=compositionAfterDirectEdit(store.exportProjectState(),combined.sources,combined.drafts,{kind:'graphConnectTexture',materialId:p.id,input:p.input});
      await admitSourceCandidate(p,state,combined.sources,combined.drafts,[p.id],null,null,compositionProject);
     }
     const transaction=history.begin();
     if(compositionProject&&!sameTextureAsset(compositionProject.materialComposition,state.materialComposition))store.restoreHistoryState(compositionProject);else if(combined)store.commitSourceAssignment(combined.sources,combined.drafts);else if(p.kind==='importTextureAsset')store.importTextureAsset(asset);else store.attachTextureDraft(p.id,p.input,asset,p.channels,repeat,repeatV);result={id:p.id,libraryChanged:true,assetId:asset.id};
     history.record(transaction,{beforeId:p.id,afterId:result.id,libraryChanged:result.libraryChanged});
    }else if(p.kind==='undoOptical'||p.kind==='redoOptical'){
     if(p.stamp!==state.stamp)fail('MATERIAL_EDITOR_STALE_STATE');
     // Validate the exact existing history checkpoint before restoration, just
     // as for composition edits. No history mutation or second authoring store.
     const prepared=history.prepareStep(p.kind==='undoOptical'?'undo':'redo');
     if(!prepared.presentationOnly&&hasComposition(prepared.project.materialComposition)){
      if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;let receipt;
      try{receipt=await invoke('rw_material_composition_validate',{project:prepared.project});}finally{importBusy=false;}
      if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp()||receipt?.schema!=='rw.materialComposition.candidate/2'||receipt.accepted!==true)fail('MATERIAL_EDITOR_STALE_STATE');
     }
     result=prepared.commit();
    }else{
     if(p.stamp!==state.stamp)fail('MATERIAL_EDITOR_STALE_STATE');
     if((hasAssignedComposition(store.exportProjectState())&&!['assign','clear'].includes(p.kind))||(p.kind==='edit'&&(Object.hasOwn(p.changes??{},'surface')||Object.hasOwn(p.changes??{},'opticalProfile')||store.resolve(p.id)?.opticalProfile))){
      const shadow=createPreviewMaterialStore();shadow.loadProjectState(store.exportProjectState());result=applyMaterialIntent(shadow,p,state);const project=shadow.exportProjectState();
      if(importBusy)fail('MATERIAL_TEXTURE_IMPORT_BUSY');importBusy=true;let receipt;try{receipt=await invoke('rw_material_composition_validate',{project});}finally{importBusy=false;}
      if(!visible||disposed||p.windowEpoch!==windowEpoch||p.stamp!==stamp()||receipt?.schema!=='rw.materialComposition.candidate/2'||receipt.accepted!==true)fail('MATERIAL_EDITOR_STALE_STATE');
      const transaction=history.begin();store.restoreHistoryState(project);history.record(transaction,{beforeId:p.id,afterId:result.id,libraryChanged:result.libraryChanged});
     }else{const transaction=history.begin();result=applyMaterialIntent(store,p,state);history.record(transaction,{beforeId:p.id,afterId:result.id,libraryChanged:result.libraryChanged});}
    }
    reply={requestId:p.requestId,ok:true,id:result.id,...(result.presentationOnly?{presentationOnly:true}:{}),...(result.assetId?{assetId:result.assetId}:{}),...(result.instanceId?{instanceId:result.instanceId}:{}),...(result.nodeId?{nodeId:result.nodeId}:{}),...(result.nodeKeys?{nodeKeys:result.nodeKeys}:{}),...(result.readout?{readout:result.readout}:{}),...(result.updatedInstances!==undefined?{updatedInstances:result.updatedInstances}:{})};
    try{if(result.readOnly){}else if(result.presentationOnly)onPresentationChange();else{if(result.libraryChanged)onLibraryChange();onChange();}}catch(error){report(error);}
   }catch(error){reply={requestId:p.requestId,ok:false,error:String(error)};}
   void publish(true,reply).catch(report);
  }),
 ]);
 // Handle listener registration failure even before first explicit open.
 void ready.catch(report);
 return {
  async open(id=null){await ready;if(disposed)return;
   if(id&&store.resolve(id)){focusId=id;focusEpoch++;}
   if(!visible){windowEpoch++;viewportDraft.reset();}else viewportDraft.clear();visible=true;lastKey='';try{await invoke('rw_material_editor_open');await publish(true)}catch(error){visible=false;viewportDraft.clear();throw error}
  },
  viewportDraft:()=>viewportDraft.read(),
  refresh(){viewportDraft.read();void publish().catch(report)},lightingChanged(){viewportDraft.read();void publish().catch(report)},
  async dispose(){disposed=true;visible=false;viewportDraft.clear();try{await ready;for(const fn of unlisteners)fn()}catch{}}
 };
}
