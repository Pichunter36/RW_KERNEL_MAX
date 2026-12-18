/** Editor-scoped authoring services, independent of any workspace. */
import {createEditorContext} from './editor_context.js';
import {createEditorCommands} from './editor_commands.js';
import {createAuthoringSessions} from '../texture_graph/generator_session.js';
import {createUnifiedOutput} from '../texture_graph/unified_output.js';
import {ensureSavedGeneratorThumbnail} from './components/recipe_thumbnail_cache.js';
export function createEditorServices(store,options={},hooks={}){
 const context=createEditorContext(store),authoring=createAuthoringSessions(),outputSession=createUnifiedOutput(options.invoke);
 let presentation=null;
 const call=(name,...args)=>presentation?.[name]?.(...args);
 const view={redraw(){call('redraw');hooks.refresh?.();},setBusy(value){call('setBusy',value);hooks.busy?.(value);},customCategory:()=>call('customCategory'),drawCategories:()=>call('drawCategories'),invalidatePreview:()=>call('invalidatePreview'),syncPreview:m=>call('syncPreview',m),draft:(...args)=>call('draft',...args)??false,optimistic:(...args)=>call('optimistic',...args),localEdit:(...args)=>call('localEdit',...args),afterEdit:()=>call('afterEdit')};
 const commands=createEditorCommands(store,context,{getSelection:options.getSelection??(()=>[]),remoteIntent:options.remoteIntent??null,remotePreview:options.remotePreview??(()=>{}),onChange:options.onChange??(()=>{}),onLibraryChange:options.onLibraryChange??(()=>{}),message:options.message??(()=>{}),view});
 const drafts=()=>store.textureDrafts?.()??{assets:[],bindings:[]},sourceDrafts=()=>store.sourceDrafts?.()??drafts();
 async function propagate(row,seed=0){
  let update={ok:true,count:0};
  if(store.generatorSources?.()?.instances.some(i=>i.definition.kind==='project'&&i.definition.id===row.recipeId&&i.definition.revision!==row.revisionKey)){
   const result=await commands.performRemote('propagateGeneratorSource',{definitionId:row.recipeId,expectedRevision:row.revisionKey});
   update=result?{ok:true,count:result.updatedInstances??0}:{ok:false,count:0,error:commands.lastError||'Scene update deferred'};
  }
  try{const status=await ensureSavedGeneratorThumbnail(options.invoke,row,seed);if(status==='not persisted')update.previewWarning='Preview could not be persisted';}
  catch(e){update.previewWarning=String(e);}
  if(update.previewWarning)options.message?.('GENERATOR PREVIEW · '+update.previewWarning+' · use Build Missing Previews to retry.',true);
  return update;
 }
 return {context,commands,authoring,outputSession,drafts,sourceDrafts,propagate,refresh(){if(!commands.busy)commands.redraw();else call('refreshSwatches');},attachParametersView(view){presentation=view;return ()=>{if(presentation===view)presentation=null;};},dispose(){commands.dispose();presentation=null;outputSession.dispose();authoring.clear();}};
}
