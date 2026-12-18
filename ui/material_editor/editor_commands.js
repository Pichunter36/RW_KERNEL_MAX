/** Command and gesture owner for both clients. The detached Host remains
 * the only project mutation authority in remote mode. UI effects are callbacks.
 */
import {isTextureDraft} from '../material_texture_live.js';
import {createOpticalGesture} from '../material_live_edit.js';
export function createEditorCommands(store,context,{getSelection,remoteIntent,remotePreview,onChange,onLibraryChange,message,view}){
 let busy=false,disposed=false,lastError='';
 const current=context.current;
 function select(id){if(disposed||!context.has(id))return false;gesture.cancel();context.select(id);view.redraw();return true;}
 function redraw(){if(disposed)return;gesture.cancel();context.reconcile();context.invalidate();view.redraw();}
 async function performRemote(kind,extra={}){
  if(busy||disposed||!remoteIntent)return;
  lastError='';gesture.cancel();
  const originalId=context.id;
  context.invalidate();
  // Capture the new operation epoch; a later selection/refresh wins.
  const operationCurrent=context.capture();
  busy=true;view.setBusy(true);let presentationOnly=kind==='materialCatalog'||kind==='projectLibrarySave'||kind==='projectLibraryModuleSave'||kind==='compositionInspect';
  try{
   const result=await remoteIntent({kind,id:originalId,...extra});
   if(disposed)return;
   presentationOnly=presentationOnly||result.presentationOnly===true;
   if(operationCurrent()&&result.id&&context.has(result.id)){
    if(result.id!==originalId){context.select(result.id);if(context.id.startsWith('user:'))view.customCategory();}
   }else context.reconcile();
   if(kind!=='compositionInspect')message(kind==='projectLibrarySave'?'PROJECT LIBRARY · saved exact authoring closure':kind==='projectLibraryAdd'?'PROJECT LIBRARY · added to scene without assignment':kind==='propagateGeneratorSource'?'GENERATOR · '+(result.updatedInstances??0)+' scene instances updated':kind==='assignGeneratorBundle'?'GENERATOR · Bundle connected in Material Graph':kind==='assignGeneratorSource'?'GENERATOR · assigned to active material · '+(result.replacedInputs??0)+' inputs replaced':kind==='commitGeneratorSources'?'GENERATOR · working scene updated':kind==='deleteLogicalTexture'?(extra.scope==='MATERIAL'?'TEXTURE · assignments removed':'TEXTURE · removed; data retained for Undo'):kind==='deleteSceneTextureSet'?'TEXTURE SET · removed from scene; individual maps retained':kind==='deleteTextureSource'?'TEXTURE SOURCE · removed from project':kind==='applyTextureSet'?'TEXTURE SET · applied in one material operation':['attachTexture','assignWorkspaceTexture','assignTextureAsset'].includes(kind)?'TEXTURE · binding updated in working project':kind==='removeTexture'?'TEXTURE · draft removed':kind==='assign'?'MATERIAL · applied to selection':kind==='clear'?'MATERIAL · assignment cleared':'MATERIAL · working project updated');return result;
  }catch(error){lastError=String(error);if(!disposed)message('MATERIAL EDITOR · '+lastError,true);}
  finally{busy=false;if(!disposed){view.setBusy(false);if(!presentationOnly)view.invalidatePreview();view.drawCategories();redraw();}}
 }
 function previewMaterial(id,changes){if(!disposed&&!busy&&id?.startsWith('user:')&&store.resolve(id))remotePreview(id,changes);}
 function clearMaterialPreview(id){if(!disposed)remotePreview(id,null);}
 function previewDraft(changes){const m=current();if(!disposed&&m&&!busy&&view.draft(m,changes)&&m.id.startsWith('user:'))remotePreview(m.id,changes);}
 const gesture=createOpticalGesture({preview:previewDraft,commit:changeMaterial,cancel:()=>{remotePreview(context.id,null);view.invalidatePreview();view.syncPreview(current());}});
 function changeMaterial(changes){
  if(disposed||busy)return;
  if(isTextureDraft(changes)){const {kind,...args}=changes.texture;void performRemote(kind,args);return;}
  if(remoteIntent){const m=current();if(m)view.optimistic(m,changes);void performRemote('edit',{changes});return;}
  try{
   let created=false;
   if(!context.id.startsWith('user:')){
    const original=current();const user=store.createUser({...original,name:original.name+' (custom)'});
    context.select(user.id);created=true;
   }
   store.editUser(context.id,changes);context.invalidate();
   view.localEdit(current(),created);onLibraryChange();view.syncPreview(current());onChange();view.afterEdit();
  }catch(e){message('PREVIEW MATERIAL · '+String(e),true);}
 }
 function apply(){if(disposed||busy)return;const ids=getSelection();if(!ids.length){message('PREVIEW MATERIAL · select an object',true);return;}
  if(remoteIntent){void performRemote('assign',{selection:ids});return;}
  store.assign(ids,context.id);onChange();message('PREVIEW MATERIAL · '+current().name+' applied to '+ids.length+' selected');}
 function duplicate(){if(disposed||busy)return;if(remoteIntent){void performRemote('duplicate');return;}
  const copy=store.createUser({...current(),name:current().name+' copy'});onLibraryChange();view.drawCategories();context.select(copy.id);view.customCategory();select(copy.id);}
 function clear(){if(disposed||busy)return;const ids=getSelection();if(remoteIntent){void performRemote('clear',{selection:ids});return;}
  store.unassign(ids);onChange();message('PREVIEW MATERIAL · cleared for '+ids.length+' selected');}
 function remove(){if(disposed||busy||!context.id.startsWith('user:'))return;if(remoteIntent){void performRemote('delete');return;}
  store.removeUser(context.id);context.reset();onLibraryChange();onChange();redraw();}
 return {select,redraw,performRemote,changeMaterial,previewDraft,previewMaterial,clearMaterialPreview,gesture,apply,duplicate,clear,remove,
  get busy(){return busy;},get lastError(){return lastError;},guard(){const captured=context.capture();return ()=>!disposed&&!busy&&captured();},
  suspend(){if(disposed)return;gesture.cancel();context.invalidate();},
  dispose(){if(disposed)return;gesture.cancel();context.invalidate();disposed=true;},
 };
}
