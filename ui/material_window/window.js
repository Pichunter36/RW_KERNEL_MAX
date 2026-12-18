import {hasComposition} from '../material_composition.js';
/** Detached editor: transient read mirror only. Main applies all project mutations. */
import {createMaterialEditor} from '../material_editor.js';
import {createViewportDraftSender} from '../material_viewport_draft.js';
import {MAT_EVENTS} from './host.js';
const events=window.__TAURI__?.event,invoke=window.__TAURI__?.core?.invoke;
const status=document.getElementById('mat-status'),selectionLine=document.getElementById('mat-selection');
let state=null,focusEpoch=-1,hiddenEpoch=0,sequence=0,requestId=0,pending=null,editor=null;
const message=(text,error=false)=>{status.textContent=text;status.dataset.error=String(error);status.title=text;};
const store=Object.freeze({previewContextRevision:()=>state?.stamp??null,list:()=>state?.materials.map(m=>({...m}))??[],resolve:id=>state?.materials.find(m=>m.id===id)??null,textureDrafts:()=>state?.textureDrafts??{assets:[],bindings:[]},generatorSources:()=>state?.generatorSources??null,materialComposition:()=>state?.materialComposition??null,graphPresentation:()=>state?.graphPresentation??null,materialCatalog:()=>state?.materialCatalog??null,getAssignments:()=>new Map((state?.assignments??[]).map(a=>[a.objectId,a.materialId])),sourceDrafts:()=>{const surfaceProject={userMaterials:(state?.materials??[]).filter(m=>m.id.startsWith('user:')),assignments:state?.assignments??[],textureDrafts:state?.textureDrafts??{assets:[],bindings:[]},...(state?.generatorSources?{generatorSources:state.generatorSources}:{}),...(hasComposition(state?.materialComposition)?{materialComposition:state.materialComposition}:{})};return {...surfaceProject.textureDrafts,surfaceProject,...(state?.generatorSources?{generatorSources:state.generatorSources}:{}),...(hasComposition(state?.materialComposition)?{materialComposition:state.materialComposition,compositionProject:surfaceProject}:{})}}});
const viewportDraft=createViewportDraftSender({send:p=>events.emitTo('main',MAT_EVENTS.preview,p),context:()=>state&&state.windowEpoch>hiddenEpoch?{stamp:state.stamp,windowEpoch:state.windowEpoch}:null,onError:e=>message('LIVE VIEWPORT · '+String(e),true)});
function rejectPending(reason){if(pending){const p=pending;pending=null;clearTimeout(p.timer);viewportDraft.clear(true);p.reject(Error(reason));}}
function sendIntent(intent){
 if(!state||state.windowEpoch<=hiddenEpoch||pending)return Promise.reject(Error('MATERIAL_EDITOR_NOT_READY'));
 return new Promise((resolve,reject)=>{
  const previewSequence=viewportDraft.seal();
  const id=++requestId;
  pending={id,resolve,reject,timer:setTimeout(()=>{rejectPending('MATERIAL_EDITOR_REPLY_TIMEOUT');void request()},['projectLibrarySave','projectLibraryAdd','attachTexture','importTextureAsset','assignTextureAsset','assignWorkspaceTexture','applyTextureSet','deleteTextureSource','addSceneTextureSet','replaceTextureSource','setLibraryFollow','syncLibraryFollowers','commitGeneratorSources','propagateGeneratorSource','assignGeneratorBundle','assignGeneratorSource','graphEdit','graphMaterial','graphConnectTexture','compositionEdit','assign','edit','clear','duplicate','delete','rename'].includes(intent.kind)?180000:5000)};
  events.emitTo('main',MAT_EVENTS.intent,{...intent,stamp:state.stamp,windowEpoch:state.windowEpoch,requestId:id,previewSequence}).catch(error=>{if(pending?.id===id)rejectPending(String(error))});
 });
}
const request=()=>events.emitTo('main',MAT_EVENTS.request,{kind:'snapshot'}).catch(e=>message(String(e),true));
function install(next){
 if(!next||!Number.isSafeInteger(next.sequence)||!Number.isSafeInteger(next.windowEpoch)||next.windowEpoch<=hiddenEpoch||!Array.isArray(next.materials)||next.materials.length>172||!Array.isArray(next.selection)||typeof next.stamp!=='string')return;
 if(next.sequence>sequence){
  const authorityChanged=state?.stamp!==next.stamp||state?.windowEpoch!==next.windowEpoch;
  const historyChanged=JSON.stringify(state?.history)!==JSON.stringify(next.history);
  const libraryChanged=JSON.stringify([state?.materials,state?.textureDrafts])!==JSON.stringify([next.materials,next.textureDrafts]),wasHidden=!editor||editor.element.classList.contains('hidden');
  if(authorityChanged)viewportDraft.clear();
  state=next;sequence=next.sequence;
  selectionLine.textContent=next.selection.length+' SELECTED';
  if(!editor){editor=createMaterialEditor(store,{getSelection:()=>state.selection,getLighting:()=>state.lighting,invoke,remoteIntent:sendIntent,remotePreview:(id,changes)=>changes?viewportDraft.update(id,changes):viewportDraft.clear(),getHistory:()=>state.history,message,onClose:()=>void invoke('rw_material_editor_hide').catch(e=>message(String(e),true))});document.getElementById('material-root').append(editor.element);}
  editor.element.classList.remove('hidden');
  if(next.focusEpoch!==focusEpoch){focusEpoch=next.focusEpoch;if(next.focusId)editor.setEditingMaterial(next.focusId);}
  if(authorityChanged)editor.cancelGesture();
  if(libraryChanged||wasHidden||authorityChanged||historyChanged)editor.refresh();
  editor.lightingChanged();if(wasHidden)editor.show();
  if(wasHidden)message('LIVE · PROJECT MATERIALS');
 }
 if(pending&&next.reply?.requestId===pending.id){const p=pending;pending=null;clearTimeout(p.timer);if(next.reply.ok)p.resolve(next.reply);else {viewportDraft.clear(true);p.reject(Error(next.reply.error||'MATERIAL_EDITOR_REJECTED'));}}
}
if(events?.listen&&events?.emitTo&&invoke){
 Promise.all([events.listen(MAT_EVENTS.state,e=>install(e.payload)),events.listen(MAT_EVENTS.hidden,()=>{
  viewportDraft.clear();hiddenEpoch=state?.windowEpoch??hiddenEpoch;editor?.hide();rejectPending('MATERIAL_EDITOR_HIDDEN');
 })]).then(request).catch(e=>message(String(e),true));
}else message('NATIVE MATERIAL EDITOR REQUIRED',true);
window.addEventListener('beforeunload',()=>{viewportDraft.dispose();editor?.dispose();rejectPending('MATERIAL_EDITOR_CLOSED')});
