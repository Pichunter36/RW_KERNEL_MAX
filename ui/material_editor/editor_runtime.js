/** Composition root: lifecycle, navigation and adapter wiring only. */
import {createEditorServices} from './editor_services.js';
import {createMaterialEditorShell} from './shell.js';
import {createParametersWorkspace} from './parameters_workspace.js';
import {createTexturesWorkspace} from './textures_workspace.js';
import {createGeneratorLibraryWorkspace} from './generator_library_workspace.js';
import {openMaterialSettings} from './components/material_settings.js';
import {createImageToolsWorkspace} from '../image_tools/workspace.js';
import {createTextureGraphWorkspace} from '../texture_graph/workspace.js';
import {createRecipeThumbnailCoordinator} from './components/recipe_thumbnail_cache.js';
import {resolveGeneratorSource} from './services/generator_source_navigation.js';
import {openEditorDialog} from './components/editor_dialog.js';
import {btn,note} from './components/property_controls.js';
import {createGraphWorkspace} from './graph_workspace.js';
export function createEditorRuntime(store,options={}){
 let shell;const views=new Map();
 const services=createEditorServices(store,options,{refresh:()=>shell?.refreshAuxiliary(),busy:value=>{shell?.setAuxiliaryBusy(value);syncHistory();}});
 const {context,commands,authoring,outputSession,drafts,sourceDrafts,propagate}=services;
 const get=id=>views.get(id),remember=(id,view)=>{views.set(id,view);return view;};
 const activate=(id,after,opts)=>shell.activate(id,()=>after?.(get(id)),opts);
 const syncHistory=()=>shell?.setHistory(options.getHistory?.()??{},commands.busy);
 const report=options.message??(()=>{}),remote=!!options.remoteIntent;
 const thumbnailCoordinator=createRecipeThumbnailCoordinator(options.invoke);
 const common={thumbnailCoordinator,current:context.current,drafts,sourceDrafts,commands,invoke:options.invoke,report,remote,getLighting:options.getLighting};
 const openRecipe=result=>activate('textureGraph',view=>void view.openRecipe(result),{bypass:true});
 const libraryAdded=(kind,r)=>activate('graph',view=>view.selectCreated(kind,kind==='material'?r.id:r.instanceId),{bypass:true});
 const goProjectLibrary=(kind,source,startSave)=>activate(kind==='material'?'parameters':'procedural',view=>view.showProjectLibrary(source,libraryAdded,startSave));
 const workspaces={
  parameters:root=>remember('parameters',createParametersWorkspace(root,store,context,{...options,services,revealTexture:id=>activate('textures',view=>view.reveal(id))},()=>shell?.isRunning('parameters')===true)),
  textures:root=>remember('textures',createTexturesWorkspace(root,{...common,revealInput:input=>activate('parameters',view=>view.revealInput(input)),openTools:id=>activate('tools',view=>view.openSource(id)),openGraph:result=>activate('textureGraph',view=>view.openBakedCopy(result)),openSavedRecipe:result=>activate('textureGraph',view=>void view.openRecipe(result))})),
  tools:root=>remember('tools',createImageToolsWorkspace(root,{...common,onHistory:()=>shell?.updateHistory(),goTextures:()=>activate('textures')})),
  procedural:root=>remember('procedural',createGeneratorLibraryWorkspace(root,{...common,authoring,outputSession,onPropagate:propagate,openRecipe,onAdd:async instance=>{const result=await commands.performRemote('graphEdit',{action:{kind:'addGenerator',instance}});if(result?.instanceId&&shell.isRunning('procedural'))activate('graph',view=>view.selectCreated('generator',result.instanceId),{bypass:true});},onCancelAdd:()=>activate('graph'),onLibraryAdded:libraryAdded})),
  textureGraph:root=>remember('textureGraph',createTextureGraphWorkspace(root,{...common,authoring,outputSession,onPropagate:propagate,commands:remote?commands:null,onShowGenerator:id=>activate('procedural',view=>view.showSavedGenerator(id),{bypass:true}),onHistory:()=>shell?.updateHistory()})),
  graph:root=>remember('graph',createGraphWorkspace(root,{...common,store,getSelection:options.getSelection,goParameters:()=>activate('parameters'),goTextures:()=>activate('textures'),goGeneratorLibrary:()=>activate('procedural',view=>view.pickForGraph()),goProjectLibrary,openTexture:id=>activate('textures',view=>view.reveal(id)),openGenerator:i=>activate('procedural',view=>i.definition.kind==='project'?view.showSavedGenerator(i.definition.id):view.showSystemGenerator(i.definition.id)),openSource:async (i,isCurrent=()=>true)=>{const capture=commands.guard(),definition=structuredClone(i.definition);try{const result=await resolveGeneratorSource(options.invoke,definition);if(!capture()||!isCurrent()||!shell.isRunning('graph'))return;if(!result.asCopy){openRecipe(result);return;}openEditorDialog(root,'OPEN EXACT GENERATOR',({body,actions,close})=>{body.append(note(result.reason),note(definition.id+' · '+definition.revision.slice(0,12)));actions.append(btn('Cancel',close),btn('Open exact copy',()=>{if(!capture()||!isCurrent()||!shell.isRunning('graph'))return;close();openRecipe(result);}));});}catch(e){if(capture())report('Generator source unavailable · '+String(e),true);}}}))
 };
 function beforeActivate(from,to,go){if(commands.busy||outputSession.state().phase){report('Finish the current operation before changing workspace.',true);return false;}
  const view=get(from);if(from==='graph'&&to==='parameters'){const id=view.editingMaterial();if(go()&&id)get('parameters')?.setEditingMaterial(id);return;}if(from==='textureGraph'){const id=to==='procedural'?view.currentGeneratorId():null;return view.requestLeave(()=>{if(go()&&id)get('procedural')?.showSavedGenerator(id);});}if(from==='procedural')return view.requestLeave(go);go();}
 function onClose(){const st=outputSession.state();if(commands.busy||st.phase){report('Finish or cancel the current operation before closing.',true);return;}if(st.orphan||st.result&&!st.result.saved){activate('textureGraph');report('Save or discard the staged Texture Set in Construction OUTPUT before closing.',true);return;}
  const finish=()=>{const graph=get('textureGraph');if(graph?.hasUnsavedChanges())activate('textureGraph',view=>view.requestClose(options.onClose??(()=>{})));else options.onClose?.();};
  const tools=get('tools');const closeTools=()=>{if(tools?.hasUnsavedChanges())activate('tools',view=>view.requestClose(finish));else finish();};if(shell.active==='procedural')get('procedural').requestLeave(closeTools);else closeTools();}
 shell=createMaterialEditorShell({workspaces,beforeActivate,onClose,onSettings:(root,anchor)=>openMaterialSettings(root,{anchor,invoke:options.invoke,remote,report}),onHistory:remote?kind=>commands.performRemote(kind):null});syncHistory();
 return {element:shell.element,refresh(){services.refresh();syncHistory();},show(){shell.show();syncHistory();},hide:shell.hide,cancelGesture:()=>commands.gesture.cancel(),lightingChanged(){for(const view of views.values())view.lightingChanged?.();},setEditingMaterial(id){if(!context.has(id))return false;return activate('parameters',view=>view.setEditingMaterial(id));},editingMaterial:()=>context.id,dispose(){shell.dispose();thumbnailCoordinator.dispose();views.clear();services.dispose();}};
}
