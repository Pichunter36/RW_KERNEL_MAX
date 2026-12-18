import {createPhotometricDiagnosticPanel,createPhotometricDiagnosticState,photometricSceneRequest} from './photometric_scene_diagnostic.js';
import {createOpticalDiagnosticPanel,createOpticalDiagnosticState} from './material_optical_diagnostic.js';
import {createMaterialGeometryDiagnosticPanel,createMaterialGeometryDiagnosticState} from './material_geometry_diagnostic.js';
import {readAuthoredUvFile} from './authored_uv_source.js';
import {createGeometryQaPanel} from './geometry_qa_panel.js';
import {LOG_FILTERS,filterRuntimeLines,runtimeLogReport} from './renderer/runtime_diagnostics.js';
import {nativeGpuShortcut} from './renderer/native_gpu_hotkeys.js';
import {createRc14EditorBridge} from './rc14_editor_bridge.js';
import {watchWryDeviceScale} from './native_wry_viewport_lifecycle.js';
import {createNativeWryCompositionBridge} from './native_wry_composition_bridge.js';
import {createRwGpuManagedViewportBridge as createRw08NativeViewportBridge} from './renderer/native_managed_viewport_bridge.js';
import {runTemporalAutoQa} from './renderer/temporal_auto_qa.js';
import {pfc2cPointFromViewport,pfc2cReportHealth,pfc2cKeyChannels} from './renderer/pfc2c_diagnostic_capture.js';
import {createApplicationViewportController} from './renderer/application_viewport_controller.js';
import {createEditorViewportGateway} from './renderer/editor_viewport_gateway.js';
import {mountNativeViewportToolbar} from './renderer/viewport_toolbar_ui.js';
import {classifyCanonicalGeometryBatch} from './renderer/canonical_geometry_delivery.js';
import {effectiveSceneVisibility} from './interaction/scene_visibility.js';
import {createNativeBeautyAppearance} from './native_beauty_bridge.js';
import {createPreviewDocumentDispatcher} from './preview_document.js';
import {gpuBackends,requireHardwareGpuBackend,nativeGpuBuildScene,nativeGpuDebugFrame,startNativeGpuSession,nextNativeGpuSessionFrame,cancelNativeGpuSession,nativeGpuIncrementalDiagnostic} from './native_gpu_backend_bridge.js';
import {orderSceneObjects} from './scene_tree_order.js';
import {objectInspectorMarkup} from './object_inspector.js';
import {SELECTION_DELTA_SCHEMA,applySelectionDelta} from './selection_delta.js';
import {verifyCompiledSourceIdentity} from './runtime_source_identity.js';
import {EXPECTED_APP_VERSION,EXPECTED_SOURCE_BUILD} from './runtime_build_identity.generated.js';
import {authoredParameterValue,parameterNode} from './owned_parameter.js';
import {mountCreatePalette,PREVIEW_TYPES} from './create_palette.js';
import {activeTypes,providerCounts,providerDiagnostics,PREVIEW_REGISTRY} from './provider_panel.js';
import {attachViewportViews} from './viewport_views.js';
import {createSelectionManager} from './selection_manager.js';
import {createContextMenu} from './context_menu.js';
import {createViewport} from "./viewport3d.js";
import {createConstructionView} from './construction_view.js';
import {readConstructionFile,saveConstructionFile,safeConstructionFileName,chooseConstructionJson,requestConstructionSaveTarget,reviewConstructionImport} from './construction_file_transfer.js';
import {graphParameterInspector,setOwnerGroupCollapsed} from './graph_parameters.js';
import {PREVIEW_OPERATIONS,previewEvaluatedDimensions,previewProfilePoints} from './construction_model.js';
import {PIPE_PROFILE,previewRevolveMesh} from './profile_geometry.js';
import {previewDirectProfile,supportsDirectProfilePreview,hasProfile2DConstruction} from './direct_preview_model.js';
import {compareDirectMesh} from './direct_geometry_consistency.js';
import {createLiveParameterPreview} from './live_parameter_preview.js';
import {createDirectGeometryGate} from './direct_geometry_gate.js';
import {createNativeDirectFormTransactionC3} from './interaction/native_direct_form_transaction_c3.js';
import {createShelvesDock} from './shelves_dock.js';
import {createPreviewMaterialStore} from './preview_materials.js';
import {isCompositionMaterial,compositionAssignmentCandidate} from './material_composition.js';
import {createPreviewLightingStore} from './preview_lighting.js';
import {normalizeProjectAppearance,exportProjectAppearance} from './project_appearance.js';
import {createViewportEffectsStore} from './viewport_effects.js';
import {createWorkspaceWindowManager} from './workspace_windows.js';
import {createViewportSettingsHost} from './viewport_settings/host.js';
import {bindRenderViewerLauncher} from './render_viewer/launcher.js';
import {attachRenderViewerViewportBridge} from './render_viewer/viewport_bridge.js';
import {toolbarIcon} from './toolbar_icons.js';
import {createWorkspaceDock} from './workspace_dock.js';
import {createLightingPanel} from './lighting_panel.js';
import {mountVisualSettingsShortcut} from './visual_settings_shortcut.js';
import {mountViewportSunModes} from './renderer/viewport_sun_modes.js';
import {createMaterialEditor} from './material_editor.js';
import {createMaterialWindowHost} from './material_window/host.js';
import {hasLibraryFollowers,stageLibraryFollowers} from './material_editor/library_follow.js';
import {createViewportAppearanceBridge} from './viewport_appearance_bridge.js';
import {createNativeBeautyWorkspace} from './native_beauty_workspace.js';
import {createShortcutManager} from './shortcut_manager.js';
import {attachNumericScrub} from './scrub_fields.js';
import {createContextNavigation} from './context_navigation.js';
import {createProfileEditor2D,profileForNode} from './profile_editor_2d.js';
import {createFocusedWorkspaceService} from './focused_workspace.js';
const VERSION=EXPECTED_APP_VERSION;
const BUILD=EXPECTED_SOURCE_BUILD;
const $=id=>document.getElementById(id);
const invoke=window.__TAURI__?.core?.invoke;
let uvQaNativeEnabled=false;
// A composition host without a Rust authority must fail closed, never silently
// transition to browser-preview mutations of the project document.
if(typeof location!=='undefined'&&location.pathname.endsWith('/rc15_composition_editor.html')&&!invoke)
 throw Error('RC15_RUST_DOCUMENT_AUTHORITY_REQUIRED');
let compiledBuild='Browser preview';
let pilotContext=null;
let pilotSavedRevision=null;
let pilotSavedAppearanceSnapshot=null;
let pilotSaveBusy=false;
async function savePilotDocument(){
 if(!invoke||!pilotContext?.managed){message('SAVE AVAILABLE ONLY IN RW_PILOT MANAGED PROJECT',true);return;}
 if(pilotSaveBusy)return;
 pilotSaveBusy=true;const button=$('pilot-save');if(button)button.disabled=true;
 try{
  const appearance=exportProjectAppearance(materialStore,lightingStore,state.scene.objects);
  const snapshot=JSON.stringify(appearance);
  const reply=await invoke('rw_pilot_document_save',{appearance});
  pilotSavedRevision=reply.revision;
  pilotSavedAppearanceSnapshot=snapshot;
  message(`RW_PILOT · saved revision ${reply.revision}`);
  updatePilotSaveState();
 }catch(error){message('PILOT SAVE FAILED · '+String(error),true);}
 finally{pilotSaveBusy=false;updatePilotSaveState();}
}
function updatePilotSaveState(){
 const button=$('pilot-save');if(button)button.disabled=pilotSaveBusy||!pilotContext?.managed||pilotContext.documentWritable!==true;
 const indicator=$('dirty-indicator');
 if(indicator&&pilotContext?.managed){
  const current=JSON.stringify(exportProjectAppearance(materialStore,lightingStore,state.scene.objects));
  const clean=pilotSavedRevision===state.scene.revision&&pilotSavedAppearanceSnapshot===current;
  indicator.textContent=clean?'Saved':`Revision ${state.scene.revision} · unsaved`;
 }
}

let nativeGpuCatalog=null;
let nativeGpuBuildStatus=null;
let nativeGpuBuildBusy=false;
let nativeGpuFrameBusy=false;
let nativeGpuFrameStatus=null;
let nativeGpuSessionBusy=false;
let nativeGpuSessionCancelRequested=false;
let nativeGpuSessionInfo=null;
let nativeGpuSessionFrame=null;
let nativeGpuIncrementalBusy=false;
let nativeGpuIncrementalStatus=null;
let rc14CompositionBridge=null;
let nativeWryCompositionBridge=null;
let pfc2cPick=false,pfc2cBusy=false,pfc2cReport=null,pfc2cError='',pfc2cSize=128;

let rw08NativeViewportBridge=null;
let applicationViewport=null;
let viewportGateway=null;
let viewportToolbarUi=null;
let wryDxrSmokeMode=false;
let wryDxrVisualReviewMode=false;
let wryDxrSmokeCompletionSent=false;
async function abortWryDxrSmoke(reason){
 if(!wryDxrSmokeMode||!invoke)return;
 try{await invoke('rc18_wry_smoke_abort',{reason:String(reason).slice(0,180)});}catch(error){console.error('RC18 smoke abort failed',error);}
}
const state={scene:{objects:[],objectNodes:[],selected:null,selectedIds:[],revision:0},tree:'scene',inspect:'object',tool:'select',layout:{left:280,right:302,asset:32,create:135},pendingCommit:null};
function message(s,error=false){$('message').textContent=s;$('message').style.color=error?'var(--rw-error)':'';}
const CommandRegistry=new Map(), ToolRegistry=new Map(), InspectorRegistry=new Map();
let typeCatalog=PREVIEW_TYPES;
let providerRegistry={...PREVIEW_REGISTRY,types:PREVIEW_TYPES};
let operationCatalog=structuredClone(PREVIEW_OPERATIONS), constructionView=null;
let profileEditor=null,libraryBrowser=null;
const uiPreferenceStorage=typeof localStorage==='undefined'?null:localStorage;
// Save always goes through authenticated Host DOMAIN_FILE_IO, never browser downloads.
document.getElementById('pilot-save')?.addEventListener('click',()=>{void savePilotDocument();});
const viewerLaunchButton=document.getElementById('render-viewer-open');
if(viewerLaunchButton) {
 viewerLaunchButton.innerHTML=toolbarIcon('rv-viewer');
 bindRenderViewerLauncher(viewerLaunchButton,invoke,{onError:s=>message(s,true)});
 attachRenderViewerViewportBridge(invoke,$('viewport'));
}
window.addEventListener('keydown',event=>{
 if(event.key.toLowerCase()==='s'&&(event.ctrlKey||event.metaKey)&&!event.altKey){
  event.preventDefault();event.stopImmediatePropagation();void savePilotDocument();
 }
},true);
const materialStore=createPreviewMaterialStore(uiPreferenceStorage);
const lightingStore=createPreviewLightingStore(uiPreferenceStorage);
const effectsStore=createViewportEffectsStore(uiPreferenceStorage);
let temporalQaEffects=null;
let materialPanel=null,lightingWindow=null,viewportSettingsHost=null,workspaceDock=null,nativeBeautyWorkspace=null;
function applyCatalog(registry){providerRegistry=registry;typeCatalog=activeTypes(registry);mountCreatePalette($('create-palette'),typeCatalog);libraryBrowser?.setTypes(typeCatalog);}
async function setProviderEnabled(providerId,enabled){
 try{
  if(invoke){const result=await invoke('provider_set_enabled',{providerId,enabled});applyCatalog(result.registry);state.scene=result.scene;}
  else {const providers=providerRegistry.providers.map(p=>p.providerId===providerId?{...p,enabled}:p);const types=providerRegistry.types.map(t=>t.providerId===providerId?{...t,available:enabled}:t);applyCatalog({...providerRegistry,revision:providerRegistry.revision+1,providers,types});for(const o of state.scene.objects){if(o.providerId===providerId){o.providerAvailable=enabled;o.providerStatus=enabled?'available':'disabled';o.kind=enabled?(typeCatalog.find(t=>t.typeId===o.typeId)?.previewKind||'unavailable'):'unavailable';}}state.scene.revision++;}
  renderAll();message('PROVIDER '+providerId+' · '+(enabled?'ENABLED':'DISABLED'));
 }catch(e){message('PROVIDER ERROR · '+String(e),true);}
}

async function setOperationEnabled(providerId,enabled){
 try{
  if(invoke){const result=await invoke('operation_set_enabled',{providerId,enabled});operationCatalog=result.registry;state.scene=result.scene;}
  else{operationCatalog={...operationCatalog,providers:operationCatalog.providers.map(p=>p.providerId===providerId?{...p,enabled}:p),operations:operationCatalog.operations.map(o=>o.providerId===providerId?{...o,available:enabled}:o)};
   for(const o of state.scene.objects){if(!o.construction)continue;o.constructionError=enabled?null:'OPERATION_PROVIDER_DISABLED';o.dimensions=enabled?previewEvaluatedDimensions(o):null;o.kind=enabled?(typeCatalog.find(t=>t.typeId===o.typeId)?.previewKind||'unavailable'):'unavailable';}}
  renderAll();message('OPERATION PROVIDER '+providerId+' · '+(enabled?'ENABLED':'DISABLED'));
 }catch(e){message('OPERATION PROVIDER ERROR · '+String(e),true)}
}

const ViewportBridge={selection:null,geometryAdapter:null,setSelection(id){this.selection=id;viewport3d.setSelection(id);},setAdapter(adapter){this.geometryAdapter=adapter;},requestRender(){viewport3d.render();}};
function registerCommand(id,handler){if(CommandRegistry.has(id))throw Error('DUPLICATE_COMMAND '+id);CommandRegistry.set(id,handler);}
let historyTail=Promise.resolve();
let selectionTail=Promise.resolve();
async function dispatch(id,target=null,payload=null){
 const handler=CommandRegistry.get(id);if(!handler){message('COMMAND NOT AVAILABLE · '+id,true);return;}
 const history=id==='history.undo'||id==='history.redo';
 const selectionOnly=id==='object.select'||id==='selection.set';
 const execute=async()=>{try{
  if(history&&profileEditor?.isOpen())await profileEditor.whenIdle();
  const res=await handler({id,target,payload});
  if(res?.schema===SELECTION_DELTA_SCHEMA){
   const merged=applySelectionDelta(state.scene,res);
   if(merged){state.scene=merged;renderSelectionOnly();}
   else {state.scene=await invoke('scene_snapshot');renderAll();}
  }else if(res?.objects){
   // A fresh document can reuse previous object IDs: clear derived geometry before
   // any new scene placement/picking, even when its first mesh build is asynchronous.
   if(id==='document.new')viewportGateway?.scene.clearForNewDocument();
   state.scene=res;if(id==='graph.expose_parameter'||id==='graph.define_parameter'||id==='graph.bind_parameter')state.inspect='geometry';renderAll();}
  return res;
 }catch(e){message(String(e),true);}};
 // Rapid consecutive Undo/Redo commands must not apply their returned snapshots out of order.
 if(selectionOnly){
  // Order rapid selection requests so an older response cannot overwrite a newer click.
  const queued=selectionTail.then(execute);selectionTail=queued.then(()=>{},()=>{});return queued;
 }
 if(!history)return execute();
 const queued=historyTail.then(execute);historyTail=queued.then(()=>{},()=>{});
 return queued;
}
// Native command authority remains in Rust; browser preview is a disposable adapter.
const nativeOrFallback=createPreviewDocumentDispatcher({
 getScene:()=>state.scene,getTypeCatalog:()=>typeCatalog,getOperationCatalog:()=>operationCatalog,invoke
});
for(const id of ['object.create','object.select','object.delete','object.duplicate','object.rename','object.set_position','object.toggle_visibility','object.set_rotation','object.set_scale','object.set_parent','object.set_pivot','object.set_transform','document.new','history.undo','history.redo','selection.set','object.transform_batch','object.duplicate_batch','object.set_display_color','object.uv_qa_a','object.uv_qa_b','object.uv_qa_clear','object.uv_authored_template','object.uv_authored_set','object.uv_authored_clear','object.uv_mikk_generate','construction.import_json','construction.add_node','construction.remove_node','construction.remove_nodes','construction.paste_nodes','construction.connect','construction.disconnect','construction.add_port','construction.remove_port','construction.set_parameter','construction.move_node','construction.move_nodes','construction.reset','graph.expose_parameter','graph.set_parameter','graph.direct_primitive_form','graph.remove_parameter','graph.define_parameter','graph.rename_parameter','graph.bind_parameter','graph.set_presentation','graph.configure_parameter'])registerCommand(id,nativeOrFallback);
function registerTool(id,def){if(ToolRegistry.has(id))throw Error('DUPLICATE_TOOL');ToolRegistry.set(id,def);}
for(const id of ['select','move','rotate','scale','direct'])registerTool(id,{id,label:id.toUpperCase(),activate(){state.tool=id;viewportToolbarUi?.syncTool(id);viewport3d.setTool(id);message(id==='move'?'MOVE TOOL · drag gizmo axis in viewport':id==='direct'&&viewport3d.getBackend()==='RW_KERNEL_GPU_NATIVE_08'?'DIRECT 2.0 · FORM/MOVE/ROTATE (C2) · native geometry preview':`TOOL · ${id.toUpperCase()} · geometry handles`);}});
function registerInspector(id,fn){InspectorRegistry.set(id,fn);} const safe=s=>String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
registerInspector('object',o=>objectInspectorMarkup(o,state.scene.objects));
registerInspector('geometry',o=>`${graphParameterInspector(o,safe)}<h3>GEOMETRY</h3>${o?`<div class="field"><label>Display color</label><div class="display-swatches">${DISPLAY_PRESETS.map((c,i)=>`<button class="display-swatch" data-color-preset="${i}" title="Display color ${c.name}" aria-label="${c.name}" style="--swatch:${c.hex}"><svg viewBox="0 0 24 24" aria-hidden="true"><rect x="4" y="4" width="16" height="16" rx="1" fill="${c.hex}" stroke="currentColor" stroke-width=".7"/></svg></button>`).join('')}</div></div>`:''}<div class="kv"><span>Dimensions mm</span><span>${o?.providerAvailable!==false&&o?.dimensions?o.dimensions.map(x=>Number(x).toFixed(1)).join(" × "):"—"}</span></div><div class="kv"><span>Renderer</span><span>RW_KERNEL + WebGL2</span></div><div class="kv"><span>Shading</span><span>Default studio light</span></div><div class="kv"><span>Picking</span><span>Triangle ray test</span></div><p class="placeholder">${o?o.providerAvailable===false?'The data provider is unavailable. Original payload is retained.':`Selected: ${safe(o.name)}. Mesh is generated in Rust and rendered in GPU viewport.`:'No object selected.'}</p>`);
registerInspector('modifiers',o=>`<h3>CONSTRUCTION</h3>${o?.construction?`<div class="kv"><span>Nodes</span><span>${o.construction.nodes.length}</span></div><div class="kv"><span>Connections</span><span>${o.construction.connections.length}</span></div><div class="kv"><span>Output</span><span>${safe(o.construction.outputNode)}</span></div>${o.constructionError?`<div class="provider-warning">${safe(o.constructionError)}</div>`:''}<button class="inspector-action construction-open-action" data-construction-open><svg viewBox="0 0 24 24" width="15" height="15" stroke="currentColor" fill="none"><rect x="2" y="6" width="8" height="12"/><rect x="14" y="6" width="8" height="12"/><path d="M10 12h4"/></svg>OPEN CONSTRUCTION VIEW</button>`:'<p class="placeholder">This object has no construction graph. Graphs are optional, not a requirement of Universal Object.</p>'}<p class="placeholder">Operations are provider-defined and validated by RW_KERNEL. Missing operation modules preserve the complete graph.</p>`);
registerInspector('diagnostics',()=>`<h3>EDITOR DIAGNOSTICS</h3><div class="kv"><span>Version</span><span>${VERSION} · ${BUILD}</span></div><div class="kv"><span>Renderer</span><span>${viewport3d?.getBackend?.()||'UNAVAILABLE'}</span></div><div class="kv"><span>Scene revision</span><span>${state.scene.revision}</span></div><div class="kv"><span>Scene objects</span><span>${state.scene.objects.length}</span></div><div class="kv"><span>Operation providers</span><span>${operationCatalog.providers.filter(p=>p.enabled).length} / ${operationCatalog.providers.length}</span></div><div class="kv"><span>Active providers</span><span>${providerCounts(providerRegistry).enabled} / ${providerCounts(providerRegistry).total}</span></div><div class="kv"><span>Missing providers</span><span>${state.scene.objects.filter(o=>o.providerAvailable===false).length}</span></div><div class="kv"><span>Command Registry</span><span>${CommandRegistry.size}</span></div><div class="kv"><span>Tool Registry</span><span>${ToolRegistry.size}</span></div><div class="kv"><span>Inspector Registry</span><span>${InspectorRegistry.size}</span></div><div class="kv"><span>Tauri</span><span>${invoke?'Connected':'Browser preview'}</span></div><div class="kv"><span>Native source</span><span>${safe(compiledBuild)}</span></div><div class="kv"><span>Viewport</span><span>Default lighting · exact picking · XYZ gizmo</span></div>`);

const selection=createSelectionManager(()=>{});
function selectedObject(){return state.scene.objects.find(o=>o.id===state.scene.selected) || null;}
let liveParameterPreview=null;
let lastGeometryKey=null;
function renderAll(){viewport3d?.setInteractionContext?.(state.scene.revision);materialStore.prune(state.scene.objects);materialPanel?.refresh();directGeometryGate?.reconcile(state.scene.objects);selection.sync(state.scene);profileEditor?.syncDocument(state.scene);renderTrees();renderInspector();constructionView?.render(selectedObject(),operationCatalog);$('scene-rev').textContent='REV '+state.scene.revision;$('dirty-indicator').textContent=state.scene.objects.length+' objects';updatePilotSaveState();viewportGateway.scene.setSelections(state.scene.selectedIds|| (state.scene.selected?[state.scene.selected]:[]));viewportGateway.scene.setObjectPositions(state.scene.objects);
 nativeBeautyWorkspace?.notifyDocument(state.scene.revision);
 // Geometry invalidation is capability-driven. Never maintain a hard-coded whitelist
 // of primitive kinds here: a newly registered mesh shape must render on creation.
 const effectiveVisibility=effectiveSceneVisibility(state.scene.objects);
 const nextKey=state.scene.objects.filter(o=>(o.capabilities||[]).includes('geometry.mesh'))
  .map(o=>o.id+':'+(effectiveVisibility.get(o.id)&&o.providerAvailable!==false?'visible':'hidden')+':'+o.kind+':'+o.geometryAsset+':'+(o.dimensions||[]).join(',')+':'+JSON.stringify(o.construction?.nodes?.map(n=>[n.id,n.operationId,n.parameters]))+':'+JSON.stringify(o.construction?.connections)).join('|');
 if(nextKey!==lastGeometryKey){lastGeometryKey=nextKey;refreshGeometry();}
 rc14CompositionBridge?.scheduleScene();
 applicationViewport?.schedule();
}
// Selection is UI-only: avoid rebuilding the entire Scene Tree and re-hashing
// all geometry when its authored revision is unchanged.
function renderSelectionOnly(){
 materialPanel?.refresh();
 selection.sync(state.scene);
 profileEditor?.syncDocument(state.scene);
 const selected=new Set(state.scene.selectedIds||[]);
 for(const row of $('scene-tree').querySelectorAll('[data-scene-object-id]')){
  const active=selected.has(row.dataset.sceneObjectId);
  row.classList.toggle('selected',active);row.setAttribute('aria-selected',String(active));
 }
 renderObjectTree();renderInspector();constructionView?.render(selectedObject(),operationCatalog);
 viewportGateway.scene.setSelections(state.scene.selectedIds||[]);
 // Selection/cage is entirely post-AA. setSelections emits an overlay-only
 // event when the selection really changes; never restart DLAA here.
}
let treeLastClick=null;
function renderTrees(){const s=$('scene-tree');s.replaceChildren();const ordered=orderSceneObjects(state.scene.objects);const parents=new Map(state.scene.objects.map(x=>[x.id,x.parent]));const selected=new Set(state.scene.selectedIds||[]);const group=inGroup?.();
 if(group){const back=document.createElement('button');back.className='tree-row rw-tree-back';back.textContent='← '+(group.label||'GROUP')+'  ·  Esc';back.addEventListener('click',backOneLevel);s.appendChild(back);}
 for(const item of ordered){
  if(group){let parent=item.parent,inside=false;const visited=new Set();while(parent&&!visited.has(parent)){if(parent===group.id){inside=true;break;}visited.add(parent);parent=parents.get(parent);}if(!inside)continue;}
  const row=document.createElement('button');row.dataset.sceneObjectId=item.id;row.className='tree-row'+(selected.has(item.id)?' selected':'');let depth=0,up=item.parent;const seen=new Set([item.id]);while(up && depth<12 && !seen.has(up)){seen.add(up);depth++;up=parents.get(up);}row.style.paddingLeft=(11+depth*16)+'px';row.setAttribute('role','treeitem');row.setAttribute('aria-selected',String(selected.has(item.id)));row.innerHTML=`<span class="item-icon">${item.providerAvailable===false?'◇':(item.capabilities||[]).includes('hierarchy')?'▤':item.kind==='cylinder'?'◉':'▣'}</span><span class="tree-name">${safe(item.name)}${item.providerAvailable===false?' <span class="missing-provider-mark" title="Missing provider">!</span>':''}</span><span class="uid">${safe(item.id)}</span>`;row.addEventListener('click',e=>{const now=performance.now();if(!e.ctrlKey&&!e.shiftKey&&treeLastClick?.id===item.id&&now-treeLastClick.time<400){treeLastClick=null;void enterObjectDepth(item.id);return;}treeLastClick={id:item.id,time:now};void changeSelection([item.id],e.ctrlKey?(e.shiftKey?'remove':'toggle'):'replace');});const eye=document.createElement('span');eye.className='eye';eye.title='Toggle visibility';eye.textContent=item.visible?'◉':'○';eye.addEventListener('click',ev=>{ev.stopPropagation();dispatch('object.toggle_visibility',item.id)});row.appendChild(eye);s.appendChild(row);}
 renderObjectTree();
}
function renderObjectTree(){const s=$('scene-tree'),o=$('object-tree');o.replaceChildren();const sel=state.scene.selected;if(sel){for(const n of state.scene.objectNodes.filter(n=>n.id.startsWith(sel+':'))){const el=document.createElement('div');el.className='tree-row';el.style.paddingLeft=n.parent?'26px':'11px';el.innerHTML=`<span class="item-icon">${n.kind==='source'?'◇':'▦'}</span><span class="tree-name">${safe(n.name)}</span>`;el.addEventListener('dblclick',()=>{const obj=selectedObject();const nodeId=n.id.slice(sel.length+1);const node=obj?.construction?.nodes?.find(v=>v.id===nodeId);if(node){const valid=Boolean(profileForNode(node));if(valid)constructionView.show();if(valid&&profileEditor.open({objectId:sel,node,object:obj})){navigation.enter({kind:'profile',id:node.id,objectId:sel,label:'Profile 2D'});}}});o.appendChild(el);}}else{o.innerHTML='<div class="placeholder" style="padding:12px">Select an object in Scene Tree.</div>';}$('tree-count').textContent=state.tree==='scene'?state.scene.objects.length+' SCENE OBJECTS':(sel?'OBJECT · '+sel:'NO OBJECT');s.classList.toggle('hidden',state.tree!=='scene');o.classList.toggle('hidden',state.tree!=='object');document.querySelectorAll('[data-tree]').forEach(b=>b.classList.toggle('active',b.dataset.tree===state.tree));}
const DISPLAY_PRESETS=[
 {name:'Neutral',hex:'#94999f'},{name:'Graphite',hex:'#515961'},
 {name:'Steel blue',hex:'#6489a7'},{name:'Moss',hex:'#6f967f'},
 {name:'Oxide',hex:'#b16b55'},{name:'Sand',hex:'#b9a582'},
 {name:'Plum',hex:'#88728e'},{name:'White',hex:'#d1d5d9'}];
const rgbToHex=c=>"#"+c.map(x=>Math.round(Math.max(0,Math.min(1,x))*255).toString(16).padStart(2,"0")).join("");
async function refreshNativeGpuCatalog(){
 if(!invoke)return;
 try{nativeGpuCatalog=await gpuBackends(invoke);}catch(error){nativeGpuCatalog={error:String(error),backends:[]};}
 if(state.inspect==='diagnostics')renderInspector();
}
const materialGeometryDiagnosticState=createMaterialGeometryDiagnosticState();
const photometricDiagnosticState=createPhotometricDiagnosticState();
const materialOpticalDiagnosticState=createOpticalDiagnosticState();
let runtimeLogSnapshot=null,runtimeLogBusy=false,runtimeLogLive=false,runtimeLogFilter='ALL';
let diagnosticIntent=()=>null,diagnosticSelection={backend:'',view:'BEAUTY'};
function activeDebugDescriptor(){
 const status=rw08NativeViewportBridge?.getStatus?.();
 const intent=diagnosticIntent();
 if(status?.renderMode!=='beauty-progressive'||!intent)return null;
 return status.unavailableReconstructions?.find(item=>item.selectable&&item.id===intent.reconstruction&&item.debugViews?.length)||null;
}
function debugViewMarkup(){
 const descriptor=activeDebugDescriptor();
 if(!descriptor)return '<h3>GPU BUFFER VIEWS</h3><p class="placeholder">Select an active reconstruction backend with GPU buffer views.</p>';
 const selected=diagnosticSelection.backend===descriptor.id?diagnosticSelection.view:'BEAUTY';
 return `<h3>GPU BUFFER VIEWS</h3><p class="placeholder">${safe(descriptor.label)} · nearest source texels · display only</p><div class="rw-pfc2c-controls">${descriptor.debugViews.map(item=>`<button class="inspector-action ${item.id===selected?'rw-log-active':''}" data-gpu-debug-view="${safe(item.id)}" aria-pressed="${item.id===selected}">${safe(item.label)}</button>`).join('')}</div><p class="placeholder">Depth / hit T: log(mm), motion: RG signed px (0.5 = zero), validity: R hit / G motion / B sky or specular. Select BEAUTY to return.</p>`;
}
let temporalCapture=null,temporalCaptureBusy=false,temporalCaptureFull=false,temporalCaptureX=50,temporalCaptureY=50;
function temporalCaptureMarkup(){
 const active=activeDebugDescriptor(),ready=!!active&&(!diagnosticSelection.backend||diagnosticSelection.backend!==active.id||diagnosticSelection.view==='BEAUTY');
 const pending=temporalCaptureBusy||['REQUESTED','RECORDING'].includes(temporalCapture?.state);
 return `<h3>TEMPORAL CAPTURE</h3><p class="placeholder">16 consecutive frames · GPU inputs / HDR output / display · BEAUTY only</p>
 <div class="rw-log-controls"><button class="inspector-action ${!temporalCaptureFull?'rw-log-active':''}" data-gpu-capture-region="roi" ${pending?'disabled':''}>ROI 128</button><button class="inspector-action ${temporalCaptureFull?'rw-log-active':''}" data-gpu-capture-region="full" ${pending?'disabled':''}>FULL</button></div>
 <div class="kv"><span>ROI center X / Y (%)</span><span><input type="number" min="0" max="100" data-gpu-capture-x style="width:48px" value="${temporalCaptureX}" ${pending||temporalCaptureFull?'disabled':''}> <input type="number" min="0" max="100" data-gpu-capture-y style="width:48px" value="${temporalCaptureY}" ${pending||temporalCaptureFull?'disabled':''}></span></div>
 <button class="inspector-action" data-gpu-capture-start ${!invoke||!ready||pending?'disabled':''}>CAPTURE SEQUENCE</button>
 <p class="placeholder">${safe(temporalCapture?.state||'IDLE')} · ${pending?'keep viewport in BEAUTY':temporalCapture?.state?.startsWith('FAILED_')?'capture failed — copy report and runtime log':ready?'ready for capture':'select BEAUTY with active GPU reconstruction'}</p>
 <div class="rw-log-controls"><button class="inspector-action" data-gpu-capture-report ${!temporalCapture?.report&&!temporalCapture?.state?.startsWith('FAILED_')?'disabled':''}>COPY REPORT</button><button class="inspector-action" data-gpu-capture-path ${temporalCapture?.state!=='COMPLETE'?'disabled':''}>COPY FILE PATH</button></div>
 <p class="rw-gpu-runtime-path">${safe(temporalCapture?.capturePath||'Capture saved by GPU runtime')}</p>`;
}
function updateTemporalCapture(){const p=document.querySelector('[data-gpu-temporal-capture]');if(p)p.innerHTML=temporalCaptureMarkup();}
async function refreshTemporalCapture(){if(!invoke||state.inspect!=='diagnostics'||temporalCaptureBusy)return;try{const next=await invoke('rw_gpu_temporal_capture_status');if(JSON.stringify(next)!==JSON.stringify(temporalCapture)){temporalCapture=next;updateTemporalCapture();}}catch(error){temporalCapture={state:String(error)};updateTemporalCapture();}}
if(invoke)setInterval(()=>{if(state.inspect==='diagnostics')void refreshTemporalCapture();},500);
function gpuRuntimeLogMarkup(){
 const snapshot=runtimeLogSnapshot;
 const lines=filterRuntimeLines(snapshot,runtimeLogFilter);
 const status=!invoke?'Native host required.':runtimeLogBusy?'Reading runtime log…':snapshot?.error?snapshot.error:
  snapshot?`${lines.length} / ${snapshot.lines.length} events · PID ${snapshot.processId}${snapshot.truncated?' · bounded tail':''}`:'Reading runtime log…';
 return `<h3>GPU RUNTIME LOG</h3>
 <div class="rw-log-controls">${LOG_FILTERS.map(mode=>`<button type="button" class="inspector-action ${runtimeLogFilter===mode?'rw-log-active':''}" data-gpu-log-filter="${mode}" aria-pressed="${runtimeLogFilter===mode}">${mode}</button>`).join('')}</div>
 <div class="rw-log-controls"><button type="button" class="inspector-action ${runtimeLogLive?'rw-log-active':''}" data-gpu-log-live aria-pressed="${runtimeLogLive}" ${!invoke?'disabled':''}>${runtimeLogLive?'PAUSE':'LIVE'}</button><button type="button" class="inspector-action" data-gpu-log-refresh ${!invoke||runtimeLogBusy?'disabled':''}>REFRESH</button><button type="button" class="inspector-action" data-gpu-log-copy ${!snapshot?.lines?.length?'disabled':''}>COPY REPORT</button></div>
 <p class="placeholder">${safe(status)}</p>
 <pre class="rw-gpu-runtime-log" tabindex="0" aria-label="GPU runtime events">${safe(lines.join('\n')||'No matching events.')}</pre>
 <p class="rw-gpu-runtime-path" title="${safe(snapshot?.path||'')}">${safe(snapshot?.path||'LOCALAPPDATA / RW_KERNEL_GPU / logs')}</p>`;
}
function updateGpuRuntimeLog(){
 const panel=document.querySelector('[data-gpu-runtime-log]');if(!panel)return;
 const previous=panel.querySelector('pre');const top=previous?.scrollTop||0;
 const atEnd=!previous||previous.scrollHeight-previous.clientHeight-top<20;
 panel.innerHTML=gpuRuntimeLogMarkup();const next=panel.querySelector('pre');
 if(next)next.scrollTop=atEnd?next.scrollHeight:top;
}
async function refreshGpuRuntimeLog(){
 if(!invoke||runtimeLogBusy||state.inspect!=='diagnostics')return;
 runtimeLogBusy=true;
 try{runtimeLogSnapshot=await invoke('rw_gpu_runtime_log');}
 catch(error){runtimeLogSnapshot={error:String(error),lines:[]};}
 finally{runtimeLogBusy=false;updateGpuRuntimeLog();}
}
// Read-only polling only while the diagnostics panel is visible and LIVE selected.
if(invoke)setInterval(()=>{if(runtimeLogLive&&state.inspect==='diagnostics')void refreshGpuRuntimeLog();},1500);
function nativeGpuDiagnosticsMarkup(){
 const status=nativeGpuCatalog;
 const backends=!status?'<p class="placeholder">GPU probe not run yet.</p>':status.error?
  `<p class="placeholder">${safe(status.error)}</p>`:
  status.backends.map(b=>`<div class="kv"><span>${safe(b.label)}</span><span>${b.pipelineReady?'READY':b.hardwareRtSupported?'DXR AVAILABLE':safe(b.diagnostic)}</span></div>${b.adapterName?`<div class="kv"><span>Adapter</span><span>${safe(b.adapterName)}</span></div>`:''}`).join('');
 const trace=nativeBeautyWorkspace?.getTrace?.();
 const last=trace?.frames?.at(-1),presentation=nativeBeautyWorkspace?.getPresentationMetrics?.();
 const ms=v=>Number.isFinite(v)?Number(v).toFixed(2)+' ms':'—';
 return `${backends||'<p class="placeholder">No native GPU modules.</p>'}
 <h3>RT FRAME TRACE</h3>
 <p class="placeholder">Read-only CPU wall timings; not D3D12 residency or GPU timestamps.</p>
 <div class="kv"><span>Samples / frame</span><span>${last?safe(`${last.samples} / ${last.batchSamples}`):'—'}</span></div>
 <div class="kv"><span>Camera → present</span><span>${ms(last?.inputToPresentMs)}</span></div>
 <div class="kv"><span>GPU call / CPU fence wait</span><span>${ms(last?.kernelGpu?.gpuCallWallMs)} / ${ms(last?.dxrCpuStages?.fenceWaitCpuMs)}</span></div>
 <div class="kv"><span>Render size</span><span>${presentation?.renderWidth?safe(`${presentation.renderWidth}×${presentation.renderHeight}`):'—'}</span></div>
 <div class="kv"><span>Native presents / dropped</span><span>${trace?.stats?safe(`${trace.stats.framesPresentedExact} / ${trace.stats.supersededFramesDiscarded}`):'—'}</span></div>
 <button class="inspector-action" data-gpu-trace-refresh>REFRESH TRACE</button>
 <button class="inspector-action" data-gpu-trace-copy>COPY FRAME TRACE JSON (${trace?.frames?.length??0})</button>
 ${trace?.error?`<p class="placeholder">ERROR: ${safe(trace.error)}</p>`:''}`;
}
function renderInspector(){const obj=selectedObject(),fn=InspectorRegistry.get(state.inspect);$('inspector').innerHTML=fn?fn(obj):'';
 if(uvQaNativeEnabled&&obj&&state.inspect==='object'&&((obj.capabilities||[]).includes('geometry.mesh')||Object.hasOwn(obj,'rwAuthoredUvSource'))){
  const row=document.createElement('div');row.className='kv';
  const label=document.createElement('span');const hasSource=Object.hasOwn(obj,'rwAuthoredUvSource');
  label.textContent=hasSource?(obj.rwAuthoredUvSource?.frames?'UV + N/T · ATTACHED':'UV · ATTACHED'):'UV · SOURCE';
  label.title='Explicit per-corner UV for the exact evaluated mesh. Clear before editing geometry.';
  const button=(text,action)=>{const el=document.createElement('button');el.type='button';el.className='inspector-action';el.textContent=text;el.addEventListener('click',action);return el;};
  const template=button('COPY TEMPLATE',async()=>{try{
   if(!navigator.clipboard?.writeText)throw Error('Clipboard unavailable');
   const result=await dispatch('object.uv_authored_template',obj.id);
   if(result){await navigator.clipboard.writeText(JSON.stringify(result,null,2));message('UV · template copied');}
  }catch(e){message(String(e),true);}});
  const importButton=button('IMPORT UV / N/T',()=>{
   const revision=state.scene.revision;const target=obj.id;
   const input=document.createElement('input');input.type='file';input.accept='.json,application/json';
   input.addEventListener('change',async()=>{try{
    if(!input.files?.length)return;
    const source=await readAuthoredUvFile(input.files[0]);
    if(state.scene.revision!==revision||state.scene.selected!==target)throw Error('RW_UV182_STALE_SELECTION_OR_REVISION');
    const result=await dispatch('object.uv_authored_set',target,{source,expectedRevision:revision});
    if(result?.objects)message(source.frames?'UV + N/T · source attached':'UV · source attached');
   }catch(e){message(String(e),true);}});input.click();
  });
  row.append(label,template,importButton);
  if(hasSource)row.append(button('CLEAR',()=>void dispatch('object.uv_authored_clear',obj.id)));
  $('inspector').appendChild(row);

 }
 for(const summary of $('inspector').querySelectorAll('[data-owner-group] > summary'))summary.addEventListener('click',e=>{e.preventDefault();const group=summary.parentElement;const collapsed=group.open;group.open=!collapsed;if(obj)setOwnerGroupCollapsed(obj.id,group.dataset.ownerGroup,collapsed);});
 for(const input of $('inspector').querySelectorAll('[data-graph-param]'))input.addEventListener('change',()=>{
  if(!obj)return;const entry=obj.construction?.interfaceParameters?.find(p=>p.uid===input.dataset.graphParam);if(!entry)return;
  const value=entry.valueType==='boolean'?input.checked:Number(input.value);
  void dispatch('graph.set_parameter',obj.id,{parameterUid:input.dataset.graphParam,value});
 });
 for(const label of $('inspector').querySelectorAll('[data-scrub-for]'))label.addEventListener('pointerdown',e=>{
  if(e.button!==0||!obj)return;const input=$('inspector').querySelector(`[data-graph-param="${label.dataset.scrubFor}"]`);if(!input||input.disabled)return;
  const p=obj.construction.interfaceParameters.find(p=>p.uid===label.dataset.scrubFor);
  if(!p)return;const start=Number(input.value),x=e.clientX;label.setPointerCapture(e.pointerId);
  if(invoke)liveParameterPreview?.start({objectId:obj.id,parameterUid:p.uid,startValue:start});
  let value=start,moved=false;
  const move=ev=>{if(Math.abs(ev.clientX-x)<3)return;moved=true;const step=p.valueType==='integer'?1:ev.shiftKey?.01:.1;
   value=Math.max(p.min??-1e12,Math.min(p.max??1e12,start+Math.round((ev.clientX-x)*step*1000)/1000));if(p.valueType==='integer')value=Math.round(value);input.value=String(value);
   if(invoke&&liveParameterPreview?.active)liveParameterPreview.request(value);};
  const finish=ev=>{label.removeEventListener('pointermove',move);label.removeEventListener('pointerup',finish);label.removeEventListener('pointercancel',finish);
   const cancelled=ev.type==='pointercancel';const finalValue=value;
   void (async()=>{try{
    if(cancelled||!moved||finalValue===start){input.value=String(start);liveParameterPreview?.cancel();if(invoke&&moved)await restorePreviewMesh(obj.id);return;}
    if(invoke){const result=await liveParameterPreview.finish();
     if(!result?.mesh||Math.abs(result.value-finalValue)>1e-7)throw Error('LIVE_SCRUB_PREVIEW_NOT_ACCEPTED');}
    await dispatch('graph.set_parameter',obj.id,{parameterUid:p.uid,value:finalValue});
   }catch(err){input.value=String(start);message('LIVE SCRUB · '+String(err),true);if(invoke)await restorePreviewMesh(obj.id)}
   finally{liveParameterPreview?.cancel();refreshGeometry();}
   })();};
  label.addEventListener('pointermove',move);label.addEventListener('pointerup',finish);label.addEventListener('pointercancel',finish);
 });
 if(state.inspect==='diagnostics'){
 if(uvQaNativeEnabled&&invoke)$('inspector').appendChild(createGeometryQaPanel({document,object:obj,getScene:()=>state.scene,isVisible:()=>state.inspect==='diagnostics',dispatch,confirm:prompt=>window.confirm(prompt),message}));
 if(invoke)$('inspector').appendChild(createMaterialGeometryDiagnosticPanel({document,state:materialGeometryDiagnosticState,invoke,refresh:()=>{if(state.inspect==='diagnostics')renderInspector();},clipboard:navigator.clipboard}));
 if(invoke)$('inspector').appendChild(createPhotometricDiagnosticPanel({document,state:photometricDiagnosticState,getSceneRequest:()=>photometricSceneRequest(state.scene,materialStore.list(),materialStore.exportProjectState().assignments),getProject:()=>materialStore.exportProjectState(),getProjectRevision:()=>materialStore.projectRevision(),invoke,refresh:()=>{if(state.inspect==='diagnostics')renderInspector();}}));
 if(invoke)$('inspector').appendChild(createOpticalDiagnosticPanel({document,state:materialOpticalDiagnosticState,invoke,refresh:()=>{if(state.inspect==='diagnostics')renderInspector();},clipboard:navigator.clipboard}));
 const gpuPanel=document.createElement('div');gpuPanel.className='rw-provider-list';
 gpuPanel.innerHTML=`<h3>RW_KERNEL_GPU</h3>
 <p class="placeholder">Native runtime · backend capabilities and frame diagnostics.</p>
 <button class="inspector-action" data-gpu-probe>PROBE GPU</button>
 ${nativeGpuDiagnosticsMarkup()}
 ${debugViewMarkup()}`;
 $('inspector').appendChild(gpuPanel);
 const capturePanel=document.createElement('section');capturePanel.dataset.gpuTemporalCapture='';capturePanel.innerHTML=temporalCaptureMarkup();$('inspector').appendChild(capturePanel);
 const runtimePanel=document.createElement('section');runtimePanel.dataset.gpuRuntimeLog='';runtimePanel.innerHTML=gpuRuntimeLogMarkup();$('inspector').appendChild(runtimePanel);
 if(!runtimeLogSnapshot&&!runtimeLogBusy)void refreshGpuRuntimeLog();
 const hdrPanel=document.createElement('section');hdrPanel.className='rw-pfc2c-panel';
 hdrPanel.innerHTML=`<h3>PROGRESSIVE · HDR ROI CAPTURE</h3>
 <p class="placeholder">Текущая сцена RW_PILOT. Нажмите «Выбрать и снять», затем один раз укажите объект в viewport. PowerShell не нужен.</p>
 <div class="kv"><span>Source</span><span>${rw08NativeViewportBridge?.getStatus?.().active&&rw08NativeViewportBridge.getStatus().renderMode==='beauty-progressive'&&rw08NativeViewportBridge.getStatus().progressiveFrameState==='PRESENTED'?'RW08 MANAGED DXR · LIVE':'RW08 MANAGED DXR · PROGRESSIVE REQUIRED'}</span></div>
 <div class="rw-pfc2c-controls">
 <button class="inspector-action" data-pfc2c-start ${pfc2cBusy?'disabled':''}>${pfc2cPick?'ВЫБЕРИТЕ ТОЧКУ…':'ВЫБРАТЬ И СНЯТЬ ROI'}</button>
 ${pfc2cPick?'<button class="inspector-action" data-pfc2c-cancel>ОТМЕНА</button>':''}
 </div>
 <div class="kv"><span>ROI size</span><span>${pfc2cSize} × ${pfc2cSize} px</span></div>
 <div class="rw-pfc2c-controls">${[64,128,256].map(n=>`<button class="inspector-action ${pfc2cSize===n?'rw-pfc2c-active':''}" data-pfc2c-size="${n}" ${pfc2cBusy?'disabled':''}>${n}</button>`).join('')}</div>
 <p class="placeholder">${pfc2cBusy?'GPU fence / capture…':pfc2cError?`ERROR · ${safe(pfc2cError)}`:pfc2cReport?`${pfc2cReportHealth(pfc2cReport)} · ${pfc2cReport.spp} SPP · QA${pfc2cReport.qa}`:'Нет захвата'}</p>
 ${pfc2cReport?`<div class="kv"><span>ROI</span><span>${safe(pfc2cReport.roi?.join(', ')||'—')}</span></div>
 ${pfc2cKeyChannels(pfc2cReport).map(c=>`<div class="rw-pfc2c-row"><strong>${safe(c.name)}</strong><span>p99 ${safe(c.p99)} · max ${safe(c.max)} · nonfinite ${safe(c.nonfinite)}</span></div>`).join('')}
 <button class="inspector-action" data-pfc2c-copy>КОПИРОВАТЬ JSON</button>
 <div class="rw-pfc2c-location" title="GPU capture output folder">${safe(pfc2cReport.outputDirectory||'')}</div>`:''}`;
 $('inspector').appendChild(hdrPanel);
 $('inspector').appendChild(providerDiagnostics(providerRegistry));
 const panel=document.createElement('div');panel.className='rw-provider-list';panel.innerHTML='<h3>OPERATION PROVIDERS</h3>';
 for(const provider of operationCatalog.providers){const row=document.createElement('div');row.className='rw-provider-row';
  row.innerHTML=`<span class="rw-provider-name"><strong>${safe(provider.providerId)}</strong><small>${provider.enabled?'AVAILABLE':'DISABLED'}</small></span><button class="rw-provider-toggle" data-operation-provider-toggle="${safe(provider.providerId)}" data-enabled="${!provider.enabled}" aria-pressed="${provider.enabled}" title="${provider.enabled?'Disable':'Enable'} operation provider"><svg viewBox="0 0 24 24"><path d="M7 12l4 4 7-8"/></svg></button>`;panel.appendChild(row);}
 $('inspector').appendChild(panel);
}document.querySelectorAll('[data-inspect]').forEach(b=>b.classList.toggle('active',b.dataset.inspect===state.inspect));if(obj)for(const b of document.querySelectorAll('[data-color-preset]'))b.addEventListener('click',()=>{const hex=DISPLAY_PRESETS[Number(b.dataset.colorPreset)].hex;const rgb=[1,3,5].map(i=>parseInt(hex.slice(i,i+2),16)/255);dispatch('object.set_display_color',obj.id,{color:rgb});});const name=$('obj-rename');if(name){name.addEventListener('change',()=>dispatch('object.rename',obj.id,{name:name.value}));for(const [prefix,key,base] of [['pos','position',[0,0,0]],['rot','rotation',[0,0,0]],['sca','scale',[1,1,1]],['piv','pivot',[0,0,0]]])for(let i=0;i<3;i++)$(''+prefix+'-'+i)?.addEventListener('change',()=>{const xyz=[0,1,2].map(j=>Number($(prefix+'-'+j).value));dispatch('object.set_'+key,obj.id,{[key]:xyz});});}}
function syncPositionInputs(id,position){if(state.scene.selected!==id)return;for(let i=0;i<3;i++){const el=$('pos-'+i);if(el && document.activeElement!==el) el.value=String(position[i]);}}
function previewObjectPosition(id,position){const obj=state.scene.objects.find(o=>o.id===id); if(!obj) return; obj.position=[...position]; viewportGateway.scene.setObjectPositions(state.scene.objects); syncPositionInputs(id,obj.position); $('dirty-indicator').textContent=state.scene.objects.length+' objects';rc14CompositionBridge?.scheduleScene();}
async function commitObjectPosition(id,position){if(state.pendingCommit && state.pendingCommit.id===id && JSON.stringify(state.pendingCommit.position)===JSON.stringify(position))return; state.pendingCommit={id,position:[...position]}; await dispatch('object.set_position',id,{position}); state.pendingCommit=null;}

const limits={left:[205,500],right:[220,520],asset:[15,65],create:[100,300]}, clamp=(x,a,b)=>Math.min(b,Math.max(a,x));
const focusedWorkspace=createFocusedWorkspaceService({workspace:$('workspace'),storage:localStorage,onLayoutChange:()=>applyLayout()});
function applyLayout(){
 const w=$('workspace'),focused=focusedWorkspace.getLayout();
 w.style.setProperty('--left',(focused?.left??state.layout.left)+'px');
 w.style.setProperty('--right',(focused?.right??state.layout.right)+'px');
 w.style.setProperty('--asset',state.layout.asset+'%');
 w.style.setProperty('--create',state.layout.create+'px');
}
function saveLayout(){try{localStorage.setItem('rw_kernel_max.layout.'+VERSION,JSON.stringify(state.layout));}catch(_){}}
try{const s=JSON.parse(localStorage.getItem('rw_kernel_max.layout.'+VERSION)||'null');if(s&&typeof s==='object')for(const k of Object.keys(limits))if(Number.isFinite(s[k]))state.layout[k]=clamp(s[k],...limits[k]);}catch(_){} applyLayout();
for(const split of document.querySelectorAll('[data-split]')){split.addEventListener('pointerdown',e=>{e.preventDefault();split.setPointerCapture(e.pointerId);split.classList.add('dragging');const focused=focusedWorkspace.getActiveEditor(),fl=focusedWorkspace.getLayout();const origin={x:e.clientX,y:e.clientY,left:fl?.left??state.layout.left,right:fl?.right??state.layout.right,asset:state.layout.asset,create:state.layout.create};const move=ev=>{const k=split.dataset.split,dy=ev.clientY-origin.y,dx=ev.clientX-origin.x;if(focused&&focusedWorkspace.getActiveEditor()===focused){if(k==='left')focusedWorkspace.setLayout(focused,{left:origin.left+dx});if(k==='right')focusedWorkspace.setLayout(focused,{right:origin.right-dx});}else{if(k==='left')state.layout.left=clamp(origin.left+dx,...limits.left);if(k==='right')state.layout.right=clamp(origin.right-dx,...limits.right);if(k==='left-top'){const px=$('workspace').clientHeight;state.layout.asset=clamp(origin.asset+dy/Math.max(1,px)*100,...limits.asset)}if(k==='left-bottom')state.layout.create=clamp(origin.create+dy,...limits.create);}applyLayout();if(!focused)viewport3d.render();};const end=()=>{split.removeEventListener('pointermove',move);split.classList.remove('dragging');saveLayout();};split.addEventListener('pointermove',move);split.addEventListener('pointerup',end,{once:true});split.addEventListener('pointercancel',end,{once:true});});}

function previewObjectTransform(id,values){const o=state.scene.objects.find(x=>x.id===id);if(!o)return;Object.assign(o,values);syncPositionInputs(id,o.position);message('TRANSFORM · '+o.position.map(v=>v.toFixed(2)).join(' / ')+' mm');rc14CompositionBridge?.scheduleScene();}
async function commitObjectTransform(id,values){await dispatch('object.set_transform',id,{position:values.position,rotation:values.rotation,scale:values.scale});}
async function changeSelection(ids,mode='replace'){
 const current=state.scene.selectedIds|| (state.scene.selected?[state.scene.selected]:[]);
 let next=mode==='replace'?[...ids]:[...current];if(mode==='toggle')for(const id of ids)next=next.includes(id)?next.filter(x=>x!==id):[...next,id];if(mode==='remove')next=next.filter(x=>!ids.includes(x));if(mode==='add')next=[...new Set([...next,...ids])];if(next.length===current.length&&next.every((id,i)=>id===current[i]))return;await dispatch('selection.set',null,{ids:next});}
const contextMenu=createContextMenu($('viewport'),(command,id,typeId)=>{if(command==='object.create')dispatch(command,null,{typeId});else if(command==='object.set_parent')dispatch(command,id,{parent:null});else dispatch(command,id)},()=>typeCatalog);
// A gesture owns its GPU mesh until the authoritative commit has completed.
let directPreviewSession=null;
const directGeometryGate=createDirectGeometryGate();
let directSessionSerial=0;
const directFormTransaction=createNativeDirectFormTransactionC3();
const viewport3d=createViewport($('view-canvas'),$('viewport'),{onPick:id=>{if(id)changeSelection([id]);},onSelection:({ids,mode})=>changeSelection(ids,mode),onSelectionBox:({ids,mode})=>changeSelection(ids,mode),onCadSelection:hit=>{
  if(!hit){message('CAD · feature selection cleared');return;}
  message(`CAD ${hit.kind.toUpperCase()} · ${hit.role} · ${hit.objectId} · UID ${hit.featureUid}`);
 },onContext:({x,y,id})=>contextMenu.open(x,y,id),onDuplicateDrag:async ids=>{const snap=await dispatch('object.duplicate_batch',null,{ids});return snap;},onDoubleClick:({id})=>{if(id)void enterObjectDepth(id);},onTransformPreview:({items})=>{for(const t of items)previewObjectTransform(t.id,t);viewportGateway?.presentation.setTransformPreview(items);},onTransformCommit:async ({items})=>{try{await dispatch('object.transform_batch',null,{items});}finally{viewportGateway?.presentation.clearTransformPreview();}},onTransformCancel:({id,start}={})=>{viewportGateway?.presentation.clearTransformPreview();const o=state.scene.objects.find(v=>v.id===id);if(o&&start){Object.assign(o,{position:start.position,rotation:start.rotation,scale:start.scale,dimensions:start.dimensions});}viewportGateway.scene.setObjectPositions(state.scene.objects);refreshGeometry();},onNativeDirectFormStart:({objectId,baseRevision,parameterUid})=>{
  // A pending async commit owns the session until the authoritative ACK.
  // Never allow a second drag to overwrite an in-flight preview.
  if(!invoke||!viewportGateway?.presentation.isNativeReady()||
     state.scene.revision!==baseRevision||directFormTransaction.current)return false;
  const source=state.scene.objects.find(o=>o.id===objectId);
  if(!source?.construction?.interfaceParameters?.some(p=>p.uid===parameterUid))return false;
  return Boolean(directFormTransaction.start({objectId,baseRevision,parameterUid}));
 },onNativeDirectFormPreview:({objectId,baseRevision,plan})=>{
  const session=directFormTransaction.current;
  if(!session||session.phase!=='DRAG'||session.objectId!==objectId||session.baseRevision!==baseRevision||
     state.scene.revision!==baseRevision)return false;
  try{
   if(!plan){viewportGateway?.presentation.clearDirectFormPreview();return true;}
   if(plan.source.objectId!==objectId||plan.command.payload.parameterUid!==session.parameterUid||
       plan.command.payload.baseRevision!==baseRevision)return false;
   const src=state.scene.objects.find(o=>o.id===objectId);if(!src)return false;
   viewportGateway.presentation.setDirectFormPreview({objectId,parameterUid:session.parameterUid,
     baseRevision,value:plan.newValue},[{id:objectId,position:[...plan.newPosition],
     rotation:[...src.rotation],scale:[...src.scale]}]);
   return true;
  }catch(error){message('DIRECT FORM PREVIEW · '+String(error),true);return false;}
 },onNativeDirectFormCancel:({objectId})=>{
  if(directFormTransaction.cancelDrag(objectId))
   viewportGateway?.presentation.clearDirectFormPreview();
 },onNativeDirectFormCommit:async ({objectId,baseRevision,plan})=>{
  const session=directFormTransaction.current;
  // Never clear somebody else's native preview from a stale callback.
  if(!session||session.phase!=='DRAG'||session.objectId!==objectId||
     session.baseRevision!==baseRevision||session.parameterUid!==plan?.command?.payload?.parameterUid||
     !directFormTransaction.beginCommit(session))return;
  try{
   if(state.scene.revision!==baseRevision)throw Error('DIRECT_C2_DOCUMENT_STALE');
   const result=await dispatch('graph.direct_primitive_form',objectId,plan.command.payload);
   if(!result?.objects)throw Error('DIRECT_C2_COMMIT_REJECTED');
   const updated=result.objects.find(o=>o.id===objectId);
   const value=updated?.construction?.nodes?.find(n=>n.id===plan.source.sourceNodeId)?.parameters?.[plan.field];
   if(!Number.isFinite(value)||Math.abs(value-plan.newValue)>1e-6)
    throw Error('DIRECT_C2_COMMIT_PARITY_MISMATCH');
  }catch(error){message('DIRECT C2 COMMIT · '+String(error),true);
   if(directFormTransaction.owns(session)){
    viewportGateway.scene.setObjectPositions(state.scene.objects);refreshGeometry();
   }
  }finally{
   if(directFormTransaction.finishCommit(session))
    viewportGateway?.presentation.clearDirectFormPreview();
  }
 },onDirectStart:({id,parameterUid})=>{
  const source=state.scene.objects.find(o=>o.id===id);
  const parameter=source?.construction?.interfaceParameters?.find(p=>p.uid===parameterUid);
  const startValue=parameter?Number(authoredParameterValue(source,parameter)):NaN;
  const serial=++directSessionSerial;
  directPreviewSession={id,parameterUid,serial,startValue,lastValue:startValue,lastMesh:null};
  // Cancel the consumer of any old async generation; its late poll is ignored.
  clearTimeout(asyncTimer);asyncRequested=false;asyncBusy=false;asyncAwaited=++asyncGeneration;
  if(invoke){
   const baseline=viewportGateway.scene.getGeometrySnapshot(id);
   liveParameterPreview.start({objectId:id,parameterUid,startValue});
   directGeometryGate.start(id,baseline);
   directPreviewSession.lastMesh=baseline;directPreviewSession.native=true;
   return true;
  }
  // Establish one common AST-derived geometry basis BEFORE the first mousemove.
  // Otherwise the first move switches from a cached native mesh to a JS preview.
  if(hasProfile2DConstruction(source)&&!supportsDirectProfilePreview(source)){
   message('DIRECT_PROFILE_PREVIEW_UNSUPPORTED · output requires a geometry-specific preview adapter',true);
   directPreviewSession=null;return false;
  }
  if(supportsDirectProfilePreview(source)&&Number.isFinite(startValue))try{
   const {mesh}=previewDirectProfile(source,parameterUid,startValue);
   const currentlyRendered=viewportGateway.scene.getGeometrySnapshot(id);
   if(currentlyRendered){
    const parity=compareDirectMesh(mesh,currentlyRendered);
    if(!parity.match){
     // An outdated or different native shape is not a valid DIRECT baseline.
     // Stop before pointer capture instead of jumping on the first mousemove.
     message('DIRECT_START_SOURCE_MISMATCH · '+JSON.stringify(parity),true);
     console.error('DIRECT_START_SOURCE_MISMATCH',parity);
     directPreviewSession=null;return false;
    }
   }
   // Do not swap the baseline mesh on pointerdown. With arbitrary 5+ vertex
   // profiles, reallocating GPU buffers even for matching geometry can flash.
   directGeometryGate.start(id,currentlyRendered||mesh);
   directPreviewSession.lastMesh=currentlyRendered||mesh;
  }catch(e){message('DIRECT START · '+String(e),true);directGeometryGate.cancel(id);directPreviewSession=null;return false} 
 },onDirectCancel:({id})=>{
  if(directPreviewSession?.id===id)directPreviewSession=null;
  liveParameterPreview?.cancel();
  directGeometryGate.cancel(id);
  if(invoke){void restorePreviewMesh(id);return;}
  // The GPU preview may have changed even though the document did not.
  const o=state.scene.objects.find(v=>v.id===id);
  if(supportsDirectProfilePreview(o))try{const points=previewProfilePoints(o);if(points){const r=o.construction.nodes.find(n=>n.operationId==='rw.operation.geometry.revolve');viewportGateway.scene.applyTransientMeshDelta({meshes:[{objectId:id,...previewRevolveMesh(points,r?.parameters?.segments||48)}],removed:[]});}}catch(e){message('DIRECT CANCEL · '+String(e),true)}
  refreshGeometry();
 },onDirectPreview:({id,dimensions,position,parameterUid,label,value})=>{
  if(parameterUid){
   if(directPreviewSession?.id===id&&directPreviewSession.native){
    liveParameterPreview.request(value);
    return 'mesh'; // Native asynchronous replacement, NEVER a scale fallback.
   }
   const source=state.scene.objects.find(o=>o.id===id);
   if(supportsDirectProfilePreview(source)){
    try{const {mesh}=previewDirectProfile(source,parameterUid,value);
     viewportGateway.scene.applyTransientMeshDelta({meshes:[{objectId:id,...mesh}],removed:[]});
     if(directPreviewSession?.id===id){directPreviewSession.lastMesh=mesh;directPreviewSession.lastValue=value;directGeometryGate.preview(id,mesh);}
     message('DIRECT · '+label+' = '+Number(value).toFixed(2)+' mm · preview');return 'mesh';
    }catch(e){message('DIRECT PREVIEW · '+String(e),true);return false}
   }
   // Never silently turn a Profile2D parameter edit into uniform mesh scaling.
   // Literal coordinates must remain stationary while driven ones recompute.
   if(hasProfile2DConstruction(source)){
    message('DIRECT_PROFILE_PREVIEW_UNSUPPORTED · refusing uniform scale',true);return false;
   }
   message('DIRECT_SEMANTIC_PREVIEW_UNSUPPORTED · '+label,true);return false;
  }
  message('DIRECT_REQUIRES_PARAMETER_HANDLE',true);return false;
 },onDirectCommit:async payload=>{
  if(!payload.parameterUid)throw Error('DIRECT_REQUIRES_PARAMETER_HANDLE')
  const session=directPreviewSession;
  try{
   if(!session||session.id!==payload.id||session.parameterUid!==payload.parameterUid)throw Error('DIRECT_SESSION_LOST');
   if(session.native){
    if(Math.abs(payload.value-session.startValue)<1e-9){directGeometryGate.cancel(payload.id);liveParameterPreview.cancel();directPreviewSession=null;return;}
    const preview=await liveParameterPreview.finish();
    if(!preview?.mesh||Math.abs(preview.value-payload.value)>1e-7)throw Error('DIRECT_NATIVE_PREVIEW_NOT_ACCEPTED');
    session.lastMesh=preview.mesh;
   }
   const result=await dispatch('graph.set_parameter',payload.id,{parameterUid:payload.parameterUid,value:payload.value});
   if(!result?.objects)throw Error('DIRECT_COMMIT_REJECTED');
   const authoritative=result.objects.find(o=>o.id===payload.id);
   const committed=authoritative?.construction?.interfaceParameters?.find(p=>p.uid===payload.parameterUid);
   if(Math.abs(Number(committed?authoredParameterValue(authoritative,committed):NaN)-payload.value)>1e-7)
    throw Error('DIRECT_COMMIT_VALUE_MISMATCH');
   if(invoke){
    // Exact evaluation of committed authoring state, not an incremental delta
    // (which may legitimately contain zero meshes when the native cache reuses it).
    const nativeMesh=await invoke('scene_geometry_exact',{objectId:payload.id});
    if(directPreviewSession?.serial!==session.serial)return;
    const parity=compareDirectMesh(session.lastMesh,nativeMesh);
    if(!parity.match){
     message('DIRECT_NATIVE_PREVIEW_MISMATCH · expected '+parity.expected.join('×')+' native '+parity.actual.join('×'),true);
     console.error('DIRECT_NATIVE_PREVIEW_MISMATCH',parity);
     // Preserve the last preview; never replace it with unchecked geometry.
     // Retain last safe preview, but close the mouse transaction. A DIFFERENT
     // canonical geometry edit will release this mismatch guard for recovery.
     directGeometryGate.holdFailed(payload.id,session.lastMesh,authoritative);
     directPreviewSession=null;liveParameterPreview?.cancel();
     return;
    }
    // Native geometry has been verified, but the already visible preview is
    // geometrically equivalent. Do not replace GPU buffers at pointerup.
    // Keep exactly the last displayed mesh guarded against late transports.
    directGeometryGate.confirm(payload.id,session.lastMesh,authoritative);
    directPreviewSession=null;liveParameterPreview?.cancel();
   }else {directGeometryGate.cancel(payload.id);directPreviewSession=null;liveParameterPreview?.cancel();}
  }catch(e){
   if(directPreviewSession?.serial===session?.serial)directPreviewSession=null;
   liveParameterPreview?.cancel();directGeometryGate.cancel(payload.id);
   message('DIRECT COMMIT FAILED · '+String(e),true);
   if(invoke)await restorePreviewMesh(payload.id);
   const source=state.scene.objects.find(o=>o.id===payload.id);
   if(supportsDirectProfilePreview(source))try{const points=previewProfilePoints(source);if(points){const r=source.construction.nodes.find(n=>n.operationId==='rw.operation.geometry.revolve');viewportGateway.scene.applyTransientMeshDelta({meshes:[{objectId:payload.id,...previewRevolveMesh(points,r?.parameters?.segments||48)}],removed:[]})}}catch{}
  }
  refreshGeometry();
 }});
 viewportGateway=createEditorViewportGateway({getController:()=>applicationViewport,geometrySink:viewport3d,toolbarStorage:uiPreferenceStorage});
 viewportToolbarUi=mountNativeViewportToolbar({root:$('main-toolbar'),toolbar:viewportGateway.presentation.toolbar,
  onTool:id=>ToolRegistry.get(id)?.activate(),onConstruction:()=>workspaceDock?.toggle('construction'),onMessage:message});
 // Viewer-only appearance has separate domain stores and window shells; never Document authority.
 const appearanceBridge=createViewportAppearanceBridge(viewport3d,lightingStore,materialStore);
 function syncPreviewAppearance(){libraryBrowser?.refreshMaterials();appearanceBridge.sync();nativeBeautyWorkspace?.notifyAppearance();rw08NativeViewportBridge?.schedule();
  materialPanel?.lightingChanged();
  viewportSettingsHost?.schedule(300);
  viewportGateway?.presentation.schedule();updatePilotSaveState();}
 // Floating Appearance and the two bottom editors have separate, domain-neutral hosts.
 const windowManager=createWorkspaceWindowManager($('viewport'),{storage:uiPreferenceStorage});
 workspaceDock=createWorkspaceDock(document.querySelector('main.center'),{storage:uiPreferenceStorage});
 workspaceDock.register({id:'construction',root:$('construction-view'),gripSelector:'.construction-resize',defaultHeight:300});
 const lightingPanel=createLightingPanel(lightingStore,{onChange:syncPreviewAppearance,toolbar:viewportGateway.presentation.toolbar,invoke,effectsStore,uiStorage:uiPreferenceStorage,
   onQualityChange:()=>{rw08NativeViewportBridge?.schedule();if(state.inspect==='diagnostics')renderInspector();},
   onFinalChange:()=>viewportSettingsHost?.schedule(50),onFinalProgress:()=>viewportSettingsHost?.syncProgress()});
 diagnosticIntent=()=>lightingPanel.getRtInteractiveIntent();
 if(invoke&&window.__TAURI__?.event){
  materialPanel=createMaterialWindowHost({store:materialStore,events:window.__TAURI__.event,invoke,
   getLighting:()=>lightingStore.getLighting(),getSelection:()=>state.scene.selectedIds||[],getSceneRevision:()=>state.scene.revision,
   onChange:syncPreviewAppearance,onLibraryChange:()=>libraryBrowser?.refreshMaterials(),
   onViewportDraft:()=>rw08NativeViewportBridge?.schedule(),selectObjects:ids=>dispatch('selection.set',null,{ids}),onPresentationChange:updatePilotSaveState,message});
 }else{
  // Browser-only development preview; native applications have one detached editor.
  materialPanel=createMaterialEditor(materialStore,{invoke,getLighting:()=>lightingStore.getLighting(),
   getSelection:()=>state.scene.selectedIds||[],onChange:syncPreviewAppearance,onLibraryChange:()=>libraryBrowser?.refreshMaterials(),message,
   onClose:()=>workspaceDock.close('material')});
  $('shelf').before(materialPanel.element);
  workspaceDock.register({id:'material',root:materialPanel.element,gripSelector:'.rw-dock-resize',defaultHeight:348,onShow:()=>materialPanel.show(),onHide:()=>materialPanel.hide()});
 }
 function openMaterialEditor(id=null){
  if(materialPanel?.open){void materialPanel.open(id).catch(error=>message('MATERIAL EDITOR · '+String(error),true));return;}
  if(id)materialPanel?.setEditingMaterial(id);workspaceDock.open('material');
 }
 let visualSettingsShortcut=null;
 lightingWindow=windowManager.register({id:'viewport-lighting',title:'VIEW MODES / LIGHTING',content:lightingPanel.element,width:366,defaultRight:12,defaultTop:54,
  onVisibilityChange:visible=>visualSettingsShortcut?.setExpanded(visible)});
 lightingWindow.element.id='rw-visual-settings-window';
 // WINDOWS-1: the original panel remains the sole state/GPU owner.
 // Detached window mirrors its controls; no duplicate Lighting/RT Quality stores.
 if(invoke&&window.__TAURI__?.event){
  try{viewportSettingsHost=createViewportSettingsHost({
   panel:lightingPanel.element,events:window.__TAURI__.event,invoke,
   onHidden:()=>visualSettingsShortcut?.setExpanded(false),
   onDock:()=>lightingWindow.show(),
   onError:error=>message('VIEWPORT SETTINGS LINK · '+String(error),true),
  });}catch(error){message('VIEWPORT SETTINGS · '+String(error),true)}
 }
 function openRenderSettings({toggle=false}={}){
  if(!viewportSettingsHost){if(toggle)lightingWindow.toggle();else lightingWindow.show();return}
  lightingWindow.hide();
  void viewportSettingsHost.open().then(()=>visualSettingsShortcut?.setExpanded(true))
   .catch(error=>{visualSettingsShortcut?.setExpanded(false);lightingWindow.show();
    message('DETACHED SETTINGS UNAVAILABLE · '+String(error),true)});
 }
 visualSettingsShortcut=mountVisualSettingsShortcut($('viewport'),{onToggle:()=>openRenderSettings({toggle:true})});
 const materialLaunchButton=$('material-editor-open');
 if(materialLaunchButton){materialLaunchButton.innerHTML=toolbarIcon('material-editor');materialLaunchButton.addEventListener('click',()=>openMaterialEditor());}
 const settingsLaunchButton=$('render-settings-open');
 if(settingsLaunchButton){settingsLaunchButton.innerHTML=toolbarIcon('render-settings');settingsLaunchButton.addEventListener('click',()=>openRenderSettings());}
 // VSM-01: the ONLY visual mode selector is the sun's hover labels; GPU mode state stays in ViewportToolbarState.
 const viewportSunModes=mountViewportSunModes({viewport:$('viewport'),trigger:visualSettingsShortcut.element,
  toolbar:viewportGateway.presentation.toolbar,onMessage:message});
 let lastSettingsMode='';
 viewportGateway.presentation.toolbar.subscribe(()=>{
  const snapshot=viewportGateway.presentation.toolbar.snapshot();
  const key=JSON.stringify([snapshot.mode,snapshot.projection,snapshot.nativeReady,snapshot.supportedModes]);
  if(key!==lastSettingsMode){lastSettingsMode=key;viewportSettingsHost?.schedule(130)}
 });
 // II3-TOOLBAR: the old REALTIME/NATIVE, DXR AUTO, legacy WebGL modes
 // and redundant projection buttons are not mounted. One native state owner.
 nativeBeautyWorkspace=createNativeBeautyWorkspace($('viewport'),{invoke,viewport:viewport3d,
  lightingStore,materialStore,message,onModeChange:()=>{}});
 syncPreviewAppearance();
 document.querySelector('[data-material-editor-toggle]')?.addEventListener('click',e=>{e.stopPropagation();openMaterialEditor()});
// One-authority ephemeral Rust evaluation for DIRECT and Geometry Inspector scrub.
// UI requests are coalesced; only the most recent completed native mesh is installed.
liveParameterPreview=createLiveParameterPreview({
 evaluate:({objectId,parameterUid,value})=>invoke('scene_geometry_preview',{objectId,parameterUid,value}),
 install:(mesh,session)=>{
  viewportGateway.scene.applyTransientMeshDelta({meshes:[mesh],removed:[]});
  if(directPreviewSession?.native&&directPreviewSession.id===session.objectId){
   directPreviewSession.lastMesh=mesh;directPreviewSession.lastValue=session.lastValue;
   directGeometryGate.preview(session.objectId,mesh);
  }
 },
 onError:(error)=>message('NATIVE PREVIEW · '+error,true),
});
async function restorePreviewMesh(id){
 if(!invoke)return;
 try{const mesh=await invoke('scene_geometry_exact',{objectId:id});
  if(!liveParameterPreview?.active&&!directPreviewSession)viewportGateway.scene.applyMeshDelta({meshes:[mesh],removed:[]});
 }catch(e){message('PREVIEW RESTORE · '+String(e),true)}
}
function draw(){viewport3d.render();}
const viewControls=attachViewportViews($('viewport'),viewport3d,name=>message('VIEW · '+name.toUpperCase()),null,{selectCameraView:name=>viewportGateway.presentation.toolbar.setCameraView(name)});
// R4 RC3: native scheduler is active with Tauri; each delta is acknowledged only
// after its actual GPU installation. A stale or blocked delta is NOT acknowledged.
// Recovery and scheduler share exactly one acknowledged native evaluation base.
let geometrySerial=0, geometryInFlight=false, geometryDirty=false;
let asyncEnabled=Boolean(invoke)&&!window.__RW_RC15_SYNC_GEOMETRY__, asyncBusy=false, asyncPollBusy=false;
let asyncGeneration=0, asyncAwaited=0, asyncRequested=false;
let asyncStartedAt=0, asyncTimer=null, asyncRequestSerial=0;
async function installGeometryBatch(batch,transport,requestSerial=geometrySerial){
 const classification=classifyCanonicalGeometryBatch(batch,{
  requestSerial,currentSerial:geometrySerial,documentRevision:state.scene.revision});
 if(classification==='SUPERSEDED'){
  console.debug('GEOMETRY_STALE_REVISION_DROPPED',{transport,requestSerial,currentSerial:geometrySerial});
  return false;
 }
 if(classification==='STALE_DOCUMENT'){
  console.debug('GEOMETRY_DOCUMENT_STALE_DROPPED',{transport,source:batch.documentRevision,current:state.scene.revision});
  return 'STALE_DOCUMENT';
 }
 const start=performance.now();
 const drawable=directGeometryGate.filter(batch);
 if(drawable.meshes.length!==batch.meshes.length||drawable.removed.length!==batch.removed.length)
  console.debug('DIRECT_STALE_GEOMETRY_DROPPED',{transport,requested:batch.meshes.map(m=>m.objectId),accepted:drawable.meshes.map(m=>m.objectId),serial:geometrySerial});
 viewportGateway.scene.applyMeshDelta(drawable);
 // RC15: the DXR scene DTO must follow the *authoritative* Rust mesh install.
 // Never publish the browser preview mesh before the native evaluator finishes.
 rc14CompositionBridge?.scheduleScene();
 viewportGateway.scene.setSelections(state.scene.selectedIds||(state.scene.selected?[state.scene.selected]:[]));
 if(!directPreviewSession)viewportGateway.scene.setObjectPositions(state.scene.objects);
 // Only a completely installed revision may advance the evaluator's delivered base.
 // Rejected DIRECT preview deltas remain pending for future re-delivery.
 const complete=drawable.meshes.length===batch.meshes.length&&drawable.removed.length===batch.removed.length;
 if(complete&&invoke&&requestSerial===geometrySerial&&batch.documentRevision===state.scene.revision)
  await invoke('scene_geometry_ack',{revision:batch.revision});
 $('engine-status').textContent=transport+' · Δ'+batch.meshes.length+' | built '+batch.built+' | cache '+batch.cacheHits+' | reused '+batch.reused+' · CPU '+Number(batch.buildMs||0).toFixed(1)+' ms · GPU/JS '+(performance.now()-start).toFixed(1)+' ms';
 return complete;
}
async function pullGeometrySync(){
 if(geometryInFlight){geometryDirty=true;return;}
 geometryInFlight=true;
 try{do{geometryDirty=false;const before=geometrySerial;const batch=await invoke('scene_geometry');if(before!==geometrySerial){geometryDirty=true;continue;}const installed=await installGeometryBatch(batch,'RECOVERY',before);
  if(before!==geometrySerial||(installed==='STALE_DOCUMENT'&&!directPreviewSession&&!liveParameterPreview?.active))geometryDirty=true;}while(geometryDirty);}
 catch(e){message('GEOMETRY RECOVERY FAILED · '+String(e),true);console.error(e);}
 finally{geometryInFlight=false;}
}
function scheduleAsync(){
 if(!asyncEnabled || !invoke)return;
 asyncRequested=true;
 clearTimeout(asyncTimer);
 asyncTimer=setTimeout(()=>void submitNext(),35);
}
async function submitNext(){
 if(!asyncEnabled||asyncBusy||!asyncRequested)return;
 asyncRequested=false;asyncBusy=true;
 const generation=++asyncGeneration;
 asyncAwaited=generation;asyncRequestSerial=geometrySerial;asyncStartedAt=performance.now();
 try{await invoke('scheduler_submit_scene',{generation});}
 catch(e){asyncBusy=false;await asyncRecovery('SUBMIT '+String(e));}
}
async function asyncRecovery(reason){
 if(!asyncEnabled)return;
 asyncEnabled=false;clearTimeout(asyncTimer);
 message('SCHEDULER RECOVERY · '+reason,true);console.error('Geometry scheduler:',reason);
 await pullGeometrySync();
}
async function pollGeometry(){
 if(!invoke||!asyncEnabled||!asyncBusy||asyncPollBusy)return;
 asyncPollBusy=true;
 try{
  const entries=await invoke('scheduler_poll');
  for(const entry of entries){
   if(entry.key!=='production.scene'||entry.generation!==asyncAwaited)continue;
   if(entry.status!=='ready')throw Error('TASK '+entry.status+' '+(entry.error||''));
   if(!Array.isArray(entry.payload))throw Error('INVALID_SCHEDULER_PAYLOAD');
   const batch=JSON.parse(new TextDecoder().decode(new Uint8Array(entry.payload)));
   const installed=await installGeometryBatch(batch,'SCHEDULER',asyncRequestSerial);
   asyncBusy=false;
   if(installed==='STALE_DOCUMENT'&&!directPreviewSession&&!liveParameterPreview?.active)asyncRequested=true;
   if(asyncRequestSerial!==geometrySerial)asyncRequested=true;
   if(asyncRequested) scheduleAsync();
  }
  if(asyncBusy&&performance.now()-asyncStartedAt>30000)throw Error('TASK_TIMEOUT');
 }catch(e){asyncBusy=false;await asyncRecovery(String(e));}
 finally{asyncPollBusy=false;}
}
if(invoke)setInterval(()=>void pollGeometry(),80);
function refreshGeometry(){
 geometrySerial++;
 if((directPreviewSession||liveParameterPreview?.active)&&invoke)return;
 if(!invoke){
  viewportGateway.scene.setMeshes(state.scene.objects.filter(o=>o.visible&&['box','cylinder','revolve','body_set'].includes(o.kind)).map(o=>{
   if(o.kind==='revolve'){const r=o.construction?.nodes.find(n=>n.operationId==='rw.operation.geometry.revolve');
    const points=previewProfilePoints(o)||PIPE_PROFILE;
    return {objectId:o.id,...previewRevolveMesh(points,r?.parameters?.segments||48)};}
   const positions=[];for(const [a,b,c] of [[-1,-1,-1],[1,-1,-1],[1,1,-1],[-1,1,-1],[-1,-1,1],[1,-1,1],[1,1,1],[-1,1,1]])positions.push(a*10,b*6.5,c*4);
   return {objectId:o.id,positions,indices:[0,3,2,0,2,1,4,5,6,4,6,7,0,1,5,0,5,4,3,7,6,3,6,2,0,4,7,0,7,3,1,2,6,1,6,5]};
  }));viewportGateway.scene.setObjectPositions(state.scene.objects);rc14CompositionBridge?.scheduleScene();return;
 }
 if(asyncEnabled)scheduleAsync();else void pullGeometrySync();
}

async function constructionTransfer({action,objectId,objectName}){
 if(!invoke){message('J1 · Native RW_KERNEL required for Import/Export',true);return;}
 const name=safeConstructionFileName(objectName,action==='export-glb'?'glb':'json');
 const expectedRevision=state.scene.revision;
 // Open native browser Save dialog in the initial click activation, not after async Rust IPC.
 let saveTarget=null;
 try{
  saveTarget=action==='import-json'?null:requestConstructionSaveTarget(name);
  if(action==='import-json'){
   const file=await chooseConstructionJson();if(!file)return;
   const document=await readConstructionFile(file);
   const approved=await reviewConstructionImport($('construction-view'),objectName,document);
   if(!approved)return;
   const result=await dispatch('construction.import_json',objectId,{document,expectedRevision});
   if(result?.objects)message('CONSTRUCTION · JSON IMPORTED · one Undo');
   return;
  }
  if(action==='export-json'){
   const document=await invoke('construction_export_json',{objectId});
   const result=await saveConstructionFile(name,JSON.stringify(document,null,2)+'\n','application/json',saveTarget);
   if(result==='saved')message('CONSTRUCTION · JSON SAVED');
   else if(result==='requested')message('CONSTRUCTION · JSON DOWNLOAD REQUESTED');
   return;
  }
  if(action==='export-glb'){
   const bytes=await invoke('construction_export_glb',{objectId});
   const result=await saveConstructionFile(name,Uint8Array.from(bytes),'model/gltf-binary',saveTarget);
   if(result==='saved')message('CONSTRUCTION · GLB SAVED');
   else if(result==='requested')message('CONSTRUCTION · GLB DOWNLOAD REQUESTED');
  }
 }catch(e){message('CONSTRUCTION TRANSFER · '+String(e),true)}
}
constructionView=createConstructionView($('construction-view'),{dispatch,message,onTransfer:constructionTransfer,
 onOpen:()=>workspaceDock.open('construction'),onHide:()=>workspaceDock.close('construction'),onClose:()=>{if(navigation.current().kind==='construction')backOneLevel();else constructionView.hide();}});
const navigation=createContextNavigation({onChange:()=>{if(typeof renderTrees==='function')renderTrees()}});
const inGroup=()=>[...navigation.frames()].reverse().find(f=>f.kind==='group');
async function enterObjectDepth(id){const obj=state.scene.objects.find(o=>o.id===id);if(!obj)return;
 await changeSelection([id]);
 if((obj.capabilities||[]).includes('hierarchy')||obj.typeId==='rw.scene.group'){
  navigation.enter({kind:'group',id,label:obj.name});message('GROUP · '+obj.name+' · Esc to exit');return;
 }
 if(obj.construction){navigation.enter({kind:'construction',id,label:obj.name});constructionView.show();message('CONSTRUCTION · '+obj.name+' · Esc to return');}
 else message('OBJECT · no Construction provider for '+obj.typeId);
}
function backOneLevel(){if(workspaceDock?.isOpen('material')){workspaceDock.close('material');return;}if(libraryBrowser?.isOpen()){libraryBrowser.hide();return;}
 if(!navigation.back()){if(profileEditor?.isOpen()){profileEditor.hide();return;}if(constructionView?.isOpen())constructionView.hide();return;}
 const frame=navigation.current();profileEditor?.hide();if(frame.kind==='construction'){constructionView.show();}
 else constructionView.hide();message('CONTEXT · '+frame.kind.toUpperCase());
}
profileEditor=createProfileEditor2D({
 onCommit:(objectId,nodeId,profile)=>dispatch('construction.set_parameter',objectId,{nodeId,parameter:'profile2d',value:profile}),
 onPathCommit:(objectId,nodeId,path)=>dispatch('construction.set_parameter',objectId,{nodeId,parameter:'path2d',value:path}),
 onRemovePathNode:(objectId,nodeId)=>dispatch('construction.remove_node',objectId,{nodeId}),
 onParameterCommit:(objectId,parameterUid,value)=>dispatch('graph.set_parameter',objectId,{parameterUid,value}),
 onBack:backOneLevel,message,workspaceHost:focusedWorkspace,previewViewport:$('viewport'),previewRenderer:viewport3d
});
constructionView.setProfileHandler(({objectId,node})=>{
 if(profileEditor.open({objectId,node,object:state.scene.objects.find(o=>o.id===objectId)})){const path=Boolean(node.parameters?.path2d);navigation.enter({kind:'profile',id:node.id,objectId,label:path?'Path 2D':'Profile 2D'});message((path?'PATH EDITOR · ':'PROFILE EDITOR · ')+node.id);}
});
attachNumericScrub($('inspector'));
// Construction numeric labels use the same coalesced native Preview path as
// Inspector and DIRECT when the edited field has a stable parameterUid.
// Generic operator literals still use the established one-commit scrub path.
attachNumericScrub($('construction-view'),{
 onBegin:({input,initial})=>{
  if(!invoke||!liveParameterPreview)return null;
  const obj=selectedObject();if(!obj?.construction)return null;
  let uid=input.dataset.parameterConfig==='currentValue'?input.dataset.parameterUid:null;
  if(!uid&&input.dataset.parameterNode){const nodeId=input.dataset.parameterNode,field=input.dataset.parameterId;
   uid=obj.construction.interfaceParameters?.find(p=>p.owner?.nodeId===nodeId&&p.owner?.parameterId===field)?.uid;
  }
  const param=obj.construction.interfaceParameters?.find(p=>p.uid===uid);
  if(!param||param.editable===false)return null;
  const driven=param.owner&&obj.construction.connections.some(c=>c.toNode===param.owner.nodeId&&c.toPort===param.owner.parameterId);
  if(driven)return null;
  liveParameterPreview.start({objectId:obj.id,parameterUid:uid,startValue:initial});
  return {objectId:obj.id,parameterUid:uid};
 },
 onPreview:({context,value})=>{if(context&&liveParameterPreview?.active)liveParameterPreview.request(value);},
 onCancel:({context,moved})=>{if(!context)return;liveParameterPreview.cancel();if(moved)void restorePreviewMesh(context.objectId);},
 onCommit:({context,input,initial,value})=>{
  if(!context)return false;
  void (async()=>{try{
   const result=await liveParameterPreview.finish();
   if(!result?.mesh||Math.abs(result.value-value)>1e-7)throw Error('LIVE_SCRUB_PREVIEW_NOT_ACCEPTED');
   await dispatch('graph.set_parameter',context.objectId,{parameterUid:context.parameterUid,value});
  }catch(error){input.value=String(initial);message('CONSTRUCTION SCRUB · '+String(error),true);liveParameterPreview.cancel();await restorePreviewMesh(context.objectId);}
  finally{liveParameterPreview.cancel();refreshGeometry();}
  })();return true;
 }
});
libraryBrowser=createShelvesDock($('shelf'),{
 onShape:async typeId=>{const result=await dispatch('object.create',null,{typeId});if(!result)throw Error('SHAPE_CREATE_FAILED');return result;},
 onMaterial:async materialId=>{const ids=[...(state.scene.selectedIds||[])];if(!ids.length){message('PREVIEW MATERIAL · select an object to apply',true);return;}
   try{if(isCompositionMaterial(materialStore.materialComposition(),materialId)){const revision=materialStore.projectRevision(),sceneRevision=state.scene.revision,project=compositionAssignmentCandidate(materialStore.exportProjectState(),ids,materialId);const receipt=await invoke('rw_material_composition_validate',{project});if(receipt?.schema!=='rw.materialComposition.candidate/2'||receipt.accepted!==true||revision!==materialStore.projectRevision()||sceneRevision!==state.scene.revision||JSON.stringify(ids)!==JSON.stringify(state.scene.selectedIds||[]))throw Error('MAT_GRAPH_ASSIGNMENT_STALE');materialStore.restoreHistoryState(project);}else materialStore.assign(ids,materialId);syncPreviewAppearance();message('PREVIEW MATERIAL · assigned to '+ids.length+' selected');}catch(error){message('MATERIAL ASSIGN · '+String(error),true);}},
 onMaterialEdit:materialId=>openMaterialEditor(materialId),
 materialLibrary:()=>materialStore.list(),materialRevision:()=>materialStore.projectRevision(),
 materialDrafts:()=>materialStore.sourceDrafts(),materialLighting:()=>lightingStore.getLighting(),invoke,message});
libraryBrowser.setTypes(typeCatalog);

function setupToolbarScroller(){
 const toolbar=$('main-toolbar');if(!toolbar||toolbar.dataset.scrollerReady==='true')return;
 toolbar.dataset.scrollerReady='true';
 const rail=document.createElement('div');rail.className='toolbar-scroll';
 while(toolbar.firstChild)rail.appendChild(toolbar.firstChild);
 const mk=(dir)=>{const b=document.createElement('button');b.type='button';b.className='toolbar-scroll-button';b.dataset.scrollDir=dir;b.innerHTML=dir==='left'?'<svg viewBox="0 0 24 24"><path d="M15 5 8 12l7 7"/></svg>':'<svg viewBox="0 0 24 24"><path d="m9 5 7 7-7 7"/></svg>';b.setAttribute('aria-label',dir==='left'?'Scroll toolbar left':'Scroll toolbar right');b.addEventListener('click',()=>rail.scrollBy({left:(dir==='left'?-180:180),behavior:'smooth'}));return b;};
 const left=mk('left'),right=mk('right');
 const refresh=()=>{const max=Math.max(0,rail.scrollWidth-rail.clientWidth);left.classList.toggle('is-disabled',rail.scrollLeft<=2);right.classList.toggle('is-disabled',rail.scrollLeft>=max-2);const compressed=max>2;left.style.visibility=right.style.visibility=compressed?'visible':'hidden';};
 rail.addEventListener('scroll',refresh,{passive:true});
 window.addEventListener('resize',refresh,{passive:true});
 toolbar.replaceChildren(left,rail,right);
 requestAnimationFrame(refresh);
}
setupToolbarScroller();

document.addEventListener('click',e=>{
 const debugView=e.target.closest('[data-gpu-debug-view]');
 if(debugView){const descriptor=activeDebugDescriptor();const selected=debugView.dataset.gpuDebugView;
  if(descriptor?.debugViews.some(item=>item.id===selected)){
   diagnosticSelection={backend:descriptor.id,view:selected};rw08NativeViewportBridge?.schedule();renderInspector();
  }return;}
 const captureRegion=e.target.closest('[data-gpu-capture-region]');
 if(captureRegion){const x=Number(document.querySelector('[data-gpu-capture-x]')?.value),y=Number(document.querySelector('[data-gpu-capture-y]')?.value);if(Number.isInteger(x)&&x>=0&&x<=100)temporalCaptureX=x;if(Number.isInteger(y)&&y>=0&&y<=100)temporalCaptureY=y;temporalCaptureFull=captureRegion.dataset.gpuCaptureRegion==='full';updateTemporalCapture();return;}
 if(e.target.closest('[data-gpu-capture-start]')){
  if(!invoke||temporalCaptureBusy)return;
  const x=Number(document.querySelector('[data-gpu-capture-x]')?.value??temporalCaptureX),y=Number(document.querySelector('[data-gpu-capture-y]')?.value??temporalCaptureY);
  if(!Number.isInteger(x)||!Number.isInteger(y)||x<0||x>100||y<0||y>100){message('CAPTURE · ROI coordinates 0–100',true);return;}
  temporalCaptureX=x;temporalCaptureY=y;temporalCaptureBusy=true;updateTemporalCapture();
  void invoke('rw_gpu_temporal_capture_start',{full:temporalCaptureFull,x,y}).then(()=>{temporalCapture={state:'REQUESTED'};rw08NativeViewportBridge?.schedule();}).catch(error=>{temporalCapture={state:String(error)};}).finally(()=>{temporalCaptureBusy=false;updateTemporalCapture();void refreshTemporalCapture();});return;
 }
 if(e.target.closest('[data-gpu-capture-report]')||e.target.closest('[data-gpu-capture-path]')){
  const value=e.target.closest('[data-gpu-capture-report]')?([temporalCapture?.state,temporalCapture?.report].filter(Boolean).join('\n')):temporalCapture?.capturePath;
  if(value&&navigator.clipboard?.writeText)void navigator.clipboard.writeText(value).then(()=>message('CAPTURE · copied')).catch(error=>message(String(error),true));return;
 }
 const logFilter=e.target.closest('[data-gpu-log-filter]');
 if(logFilter){const filter=logFilter.dataset.gpuLogFilter;if(LOG_FILTERS.includes(filter)){runtimeLogFilter=filter;updateGpuRuntimeLog();}return;}
 if(e.target.closest('[data-gpu-log-live]')){runtimeLogLive=!runtimeLogLive;updateGpuRuntimeLog();if(runtimeLogLive)void refreshGpuRuntimeLog();return;}
 if(e.target.closest('[data-gpu-log-refresh]')){void refreshGpuRuntimeLog();return;}
 if(e.target.closest('[data-gpu-log-copy]')){
  const report=runtimeLogReport(runtimeLogSnapshot,compiledBuild);if(!report)return;
  if(!navigator.clipboard?.writeText){message('GPU LOG · clipboard unavailable',true);return;}
  void navigator.clipboard.writeText(report).then(()=>message('GPU LOG · report copied')).catch(error=>message('GPU LOG COPY · '+String(error),true));return;
 }
 if(e.target.closest('[data-gpu-probe]')){void refreshNativeGpuCatalog();return;}
 if(e.target.closest('[data-gpu-session-cancel]')){
  nativeGpuSessionCancelRequested=true;
  if(invoke)void cancelNativeGpuSession(invoke).catch(error=>message('DXR CANCEL · '+String(error),true));
  if(state.inspect==='diagnostics')renderInspector();return;
 }
 const pfcSize=e.target.closest('[data-pfc2c-size]');
 if(pfcSize){pfc2cSize=Number(pfcSize.dataset.pfc2cSize);renderInspector();return;}
 if(e.target.closest('[data-pfc2c-start]')){
   if(pfc2cBusy)return;
   if(!(rw08NativeViewportBridge?.getStatus?.().active &&
       rw08NativeViewportBridge.getStatus().renderMode==='beauty-progressive' &&
       rw08NativeViewportBridge.getStatus().progressiveFrameState==='PRESENTED')){
      pfc2cError='Откройте Progressive RT в текущем RW_PILOT viewport';renderInspector();return;
   }
   pfc2cPick=true;pfc2cError='';renderInspector();message('HDR ROI · click object in the viewport');return;
 }
 if(e.target.closest('[data-pfc2c-cancel]')){pfc2cPick=false;renderInspector();return;}
 if(e.target.closest('[data-pfc2c-copy]')){
   if(pfc2cReport && navigator.clipboard?.writeText)
     void navigator.clipboard.writeText(JSON.stringify(pfc2cReport,null,2))
       .then(()=>message('PFC-2B · HDR report copied'))
       .catch(e=>message('PFC-2B · clipboard: '+String(e),true));
   return;
 }
 if(e.target.closest('[data-gpu-incremental]')){
  if(nativeGpuIncrementalBusy||nativeGpuSessionBusy||!invoke)return;
  nativeGpuIncrementalBusy=true;nativeGpuIncrementalStatus=null;renderInspector();
  void (async()=>{try{
   const catalog=await gpuBackends(invoke);nativeGpuCatalog=catalog;
   const backend=requireHardwareGpuBackend(catalog,'dxr');
   nativeGpuIncrementalStatus=await nativeGpuIncrementalDiagnostic(invoke,backend.id);
   message('DXR INCREMENTAL · BLAS REBUILDS 0 · TLAS BUILDS 2 · CAMERA NO REBUILD');
  }catch(error){nativeGpuIncrementalStatus={error:String(error)};message('DXR INCREMENTAL · '+String(error),true);}
  finally{nativeGpuIncrementalBusy=false;if(state.inspect==='diagnostics')renderInspector();}
  })();return;
 }
 if(e.target.closest('[data-gpu-session-start]')){
  if(nativeGpuSessionBusy||!invoke)return;
  nativeGpuSessionBusy=true;nativeGpuSessionCancelRequested=false;
  nativeGpuSessionInfo=null;nativeGpuSessionFrame=null;renderInspector();
  void (async()=>{try{
   const catalog=await gpuBackends(invoke);
   const backend=requireHardwareGpuBackend(catalog,'dxr');
   nativeGpuSessionInfo=await startNativeGpuSession(invoke,backend.id,16);
   if(nativeGpuSessionCancelRequested)await cancelNativeGpuSession(invoke);
   while(!nativeGpuSessionCancelRequested){
    const frame=await nextNativeGpuSessionFrame(invoke,nativeGpuSessionInfo);
    if(nativeGpuSessionCancelRequested)break;
    nativeGpuSessionFrame=frame;
    if(state.inspect==='diagnostics')renderInspector();
    if(frame.completed){message('DXR SESSION · '+frame.samples+' samples completed');break;}
   }
  }catch(error){if(!nativeGpuSessionCancelRequested)message('DXR SESSION · '+String(error),true);}
  finally{nativeGpuSessionBusy=false;
   if(nativeGpuSessionCancelRequested)message('DXR SESSION · CANCELLED');
   if(state.inspect==='diagnostics')renderInspector();}})();return;
 }
 if(e.target.closest('[data-gpu-trace-refresh]')){renderInspector();return;}
 if(e.target.closest('[data-gpu-trace-copy]')){
  const snapshot=nativeBeautyWorkspace?.getTrace?.();
  if(!snapshot){message('NATIVE TRACE · not initialized',true);return;}
  if(!navigator.clipboard?.writeText){message('NATIVE TRACE · clipboard not available',true);return;}
  void navigator.clipboard.writeText(JSON.stringify(snapshot,null,2))
    .then(()=>message('NATIVE GPU TRACE · copied JSON'))
    .catch(err=>message('NATIVE TRACE COPY · '+String(err),true));
  return;
 }
 if(e.target.closest('[data-gpu-frame]')){if(nativeGpuFrameBusy||!invoke)return;
  nativeGpuFrameBusy=true;nativeGpuFrameStatus=null;renderInspector();
  void (async()=>{try{
   const catalog=await gpuBackends(invoke);
   const backend=requireHardwareGpuBackend(catalog,'dxr');
   nativeGpuFrameStatus=await nativeGpuDebugFrame(invoke,backend.id);
   message('DXR FRAME · '+nativeGpuFrameStatus.width+'×'+nativeGpuFrameStatus.height+' · fence '+nativeGpuFrameStatus.fenceCompletedValue);
  }catch(error){nativeGpuFrameStatus={error:String(error)};message('DXR FRAME · '+String(error));}
  finally{nativeGpuFrameBusy=false;if(state.inspect==='diagnostics')renderInspector();}})();return;}
 if(e.target.closest('[data-gpu-build]')){if(nativeGpuBuildBusy||!invoke)return;
  nativeGpuBuildBusy=true;nativeGpuBuildStatus=null;renderInspector();
  void (async()=>{try{
   const catalog=await gpuBackends(invoke);nativeGpuCatalog=catalog;
   const backend=requireHardwareGpuBackend(catalog,'dxr');
   nativeGpuBuildStatus=await nativeGpuBuildScene(invoke,backend.id);
   message('GPU AS BUILT · '+nativeGpuBuildStatus.uniqueBlas+' BLAS · '+nativeGpuBuildStatus.tlasInstances+' TLAS instances');
  }catch(error){nativeGpuBuildStatus={error:String(error)};message('GPU AS BUILD · '+String(error));}
  finally{nativeGpuBuildBusy=false;if(state.inspect==='diagnostics')renderInspector();}})();return;}const showGraph=e.target.closest('[data-construction-open]');if(showGraph){constructionView.show();return;}const opToggle=e.target.closest('[data-operation-provider-toggle]');if(opToggle){void setOperationEnabled(opToggle.dataset.operationProviderToggle,opToggle.dataset.enabled==='true');return;}const toggle=e.target.closest('[data-provider-toggle]');if(toggle){void setProviderEnabled(toggle.dataset.providerToggle,toggle.dataset.enabled==='true');return;}const future=e.target.closest('[data-future]'); if(future){message(future.dataset.future+' · RESERVED FOR NEXT STAGE'); return;} const parentBtn=e.target.closest('[data-parent-target]');if(parentBtn){dispatch('object.set_parent',state.scene.selected,{parent:parentBtn.dataset.parentTarget});return;}const cmd=e.target.closest('[data-command]'); if(cmd){const id=cmd.dataset.command; const target=id==='object.create'?null:state.scene.selected; dispatch(id,target,id==='object.create'?{typeId:cmd.dataset.typeId}:id==='object.set_parent'?{parent:null}:null); return;} const tool=e.target.closest('[data-tool]'); if(tool){ToolRegistry.get(tool.dataset.tool)?.activate(); return;} const tab=e.target.closest('[data-tree]'); if(tab){state.tree=tab.dataset.tree; renderTrees(); return;} const it=e.target.closest('[data-inspect]'); if(it){state.inspect=it.dataset.inspect; renderInspector(); if(state.inspect==='diagnostics')void refreshGpuRuntimeLog(); return;} const at=e.target.closest('[data-asset-tab]'); if(at){document.querySelectorAll('[data-asset-tab]').forEach(b=>b.classList.toggle('active',b===at)); message('ASSET SOURCE · '+at.dataset.assetTab.toUpperCase()+' · reserved');}});
// Diagnostic ROI is selected from the ACTUAL Wry-native viewport. One click
// never mutates the managed Document, selection or production scene.
$('viewport').addEventListener('pointerdown',event=>{
 if(!pfc2cPick||event.button!==0)return;
 event.preventDefault();event.stopImmediatePropagation();
 pfc2cPick=false;
 let point;
 try{point=pfc2cPointFromViewport(event,$('viewport').getBoundingClientRect());}
 catch(error){pfc2cError=String(error);renderInspector();return;}
 pfc2cBusy=true;pfc2cReport=null;pfc2cError='';renderInspector();
 void rw08NativeViewportBridge.captureHdrRoi({...point,size:pfc2cSize})
   .then(report=>{pfc2cReport=report;message('HDR ROI · '+pfc2cReportHealth(report)+' · '+report.spp+' SPP');})
   .catch(error=>{pfc2cError=String(error);message('HDR ROI · '+pfc2cError,true);})
   .finally(()=>{pfc2cBusy=false;if(state.inspect==='diagnostics')renderInspector();});
},true);
// Dedicated capture-phase router blocks WebView shortcuts before browser defaults.
const shortcuts=createShortcutManager(window,{escape:()=>{
 if(!focusedWorkspace.getActiveEditor()&&viewport3d?.cancelInteraction?.())return;
 if(profileEditor?.isOpen())profileEditor.escape();else backOneLevel();},reserved:shortcut=>message('SHORTCUT '+shortcut+' · project IO not yet available'),
 invoke:action=>{
  // Focused editors own all local shortcuts; hidden 3D tools must not run.
  if(focusedWorkspace.getActiveEditor()){
   if(action==='history.undo'||action==='history.redo'){void dispatch(action);return;}
   if(action==='object.delete'){profileEditor?.deleteSelection();return;}
   if(action==='construction.frame_all'){profileEditor?.frameAll();return;}
   if(action==='tool.select'){profileEditor?.setTool('select');return;}
   return;
  }
  if(action.startsWith('tool.')){ToolRegistry.get(action.slice(5))?.activate();return;}
  if(action==='history.undo'||action==='history.redo'){void dispatch(action);return;}
  if(action==='object.delete'){if(profileEditor?.isOpen()){profileEditor.deleteSelection();return;}if(constructionView.isOpen()&&constructionView.deleteSelected())return;if(state.scene.selected&&!constructionView.isOpen())void dispatch('object.delete',state.scene.selected);return;}
  if(action==='construction.copy'){if(constructionView.isOpen())constructionView.copySelected();return;}
  if(action==='construction.paste'){if(constructionView.isOpen())constructionView.pasteClipboard();return;}
  if(action==='construction.frame_all'){if(profileEditor?.isOpen())profileEditor.frameAll();else if(constructionView.isOpen())constructionView.frameAll();}
 }});
for(const [key,action] of Object.entries({'Mod+Z':'history.undo','Mod+Shift+Z':'history.redo','Mod+Y':'history.redo',
 'Q':'tool.select','W':'tool.move','E':'tool.rotate','R':'tool.scale','D':'tool.direct',
 'Delete':'object.delete','Backspace':'object.delete','Mod+C':'construction.copy','Mod+V':'construction.paste','F':'construction.frame_all'}))shortcuts.register(key,action);

let fpsCounter={frames:0,last:performance.now()};
function fpsTick(now){
 fpsCounter.frames++;
 if(now-fpsCounter.last>=500){
  const uiHz=Math.round(fpsCounter.frames*1000/(now-fpsCounter.last));
  const native=nativeBeautyWorkspace?.isOpen?.();
  if(native){
   const m=nativeBeautyWorkspace.getPresentationMetrics();
   const resolution=m.renderWidth?`${m.renderWidth}×${m.renderHeight}`:'—';
   const dxrFps=m.idle?'idle':m.fps==null?'…':Math.round(m.fps)+' FPS';
   $('fps').textContent=`DXR ${dxrFps} · ${resolution} · UI ${uiHz} Hz`;
   $('fps').title=m.renderWidth?`Actual DXR frames presented per second (not GPU ray rate). Render ${resolution} px; Viewport ${m.viewportWidth}×${m.viewportHeight} CSS px; DPR ${m.dpr}. UI Hz is requestAnimationFrame.`:
    'Native DXR is starting; FPS counts displayed GPU frames, not UI ticks.';
  }else if(rw08NativeViewportBridge?.getStatus().active){
   const nativeMetrics=rw08NativeViewportBridge.getStatus();
   const perf=nativeMetrics.perf;
   const bench=perf?.benchmark;
   const liveFps=Number.isFinite(perf?.fullFps)?perf.fullFps.toFixed(1):'—';
   const latency=Number.isFinite(perf?.meanMs)?perf.meanMs.toFixed(1):
     Number.isFinite(perf?.lastFullMs)?perf.lastFullMs.toFixed(1):'—';
   const live=perf?.idle?'IDLE':`${liveFps} FPS`;
   const phase=bench?.phaseAverages||{};
   const fmt=(key,label)=>Number.isFinite(phase[key])&&phase[key]>=0?`${label} ${phase[key].toFixed(1)}`:null;
   const gpuPhase=fmt('beautyGpuMs','GPU')||
    (!bench?.running&&Number.isFinite(bench?.fps)?'GPU n/a':null);
   const phaseSummary=[fmt('rustSceneCpuMs','SCENE'),fmt('nativePrepareCpuMs','NATIVE'),
    gpuPhase,fmt('nativeRecordCpuMs','RECORD'),
    fmt('rasterFenceWaitCpuMs','FENCE'),fmt('producerCopyWaitCpuMs','COPY-WAIT'),
    fmt('dxgiPresentCallMs','PRESENT'),fmt('nativePresentCallMs','PRESENT-CALL')]
    .filter(Boolean).join(' · ');
   const benchText=bench?.running?` · BENCH ${bench.frames} frames`:
    Number.isFinite(bench?.fps)?` · BENCH E2E ${bench.aa} ${bench.fps.toFixed(1)} FPS`:
    bench?.error?` · ${bench.error.startsWith('NVIDIA FALLBACK')?'NVIDIA FALLBACK':'BENCH CANCELED'}`:'';
   $('fps').textContent=`RENDER ${live} · ${latency} ms${benchText}${!bench?.running&&phaseSummary?' · '+phaseSummary+' ms':''}`;
   $('fps').title=`RC81-HF5: GPU=D3D12 hardware timestamps for main Beauty list only (not CAD/grid/presenter); RECORD=CPU from draw entry through recording (includes CPU mesh upload), FENCE=CPU wait for main raster fence, SCENE=Rust geometry+wire CPU, NATIVE=native prepare including fence, COPY-WAIT=presenter synchronization, PRESENT=DXGI call. CPU phases overlap; do not sum. PRESENT-CALL=RC82-S4A native CPU Present callback wall time, not DXGI scanout latency; GPU unavailability is shown as n/a (never 0.0). ${phaseSummary} ${fmt('wryStaMs','WRY-STA')} ${fmt('rustTotalMs','RUST-TOTAL')} ${fmt('rustPublishMs','RUST-PUBLISH')}. Native render FPS = ACK-confirmed full GPU-presented frames, excluding cage/hover overlay-only frames. BENCH E2E is the last measured run for the CURRENT scene/AA/viewport only and is invalidated on changes. Native frame ms = end-to-end JS/IPC + native scene/GPU fence + VSync Present(1,0) + Present/ACK latency, NOT GPU-only timestamp. Idle is expected in event-driven viewport. ${bench?.scope||''} ${bench?.aa||''} ${bench?.error||''} ${Number.isFinite(bench?.p95Ms)?`P95 ${bench.p95Ms.toFixed(1)} ms.`:''} UI ${uiHz} Hz (requestAnimationFrame, unrelated).`;
   const benchmarkButton=$('native-fps-benchmark');
   if(benchmarkButton){benchmarkButton.disabled=!!bench?.running||nativeMetrics.mode!=='beauty';
    benchmarkButton.textContent=bench?.running?'MEASURING…':'BENCH 3s';}
  }else if(nativeWryCompositionBridge?.getStatus().active){
   const metrics=nativeWryCompositionBridge.getStatus();
   const presentHz=metrics.presentHz==null?'…':metrics.presentHz.toFixed(1);
   const ms=metrics.hardwareGpuMs;
   const wallMs=metrics.lastFrame?.gpuSubmitMs;
   const size=metrics.lastFrame?.gpu;
   const res=size?`${size.width}×${size.height}`:'—';
   $('fps').textContent=`WRY DXR ${presentHz} FPS · ${res} · ${metrics.qualityMode.toUpperCase()}${metrics.interactive?' LIVE':''} · GPU ${Number.isFinite(ms)?ms.toFixed(1)+'ms':'n/a'} · ${size?.samples??1} spp · UI ${uiHz} Hz`;
   $('fps').title=`D3D12 hardware DispatchRays timestamps (GPU ms), or n/a when unavailable. Native worker submit/fence/Present wall time: ${Number.isFinite(wallMs)?wallMs.toFixed(1)+'ms':'—'}. Last IPC round trip: ${metrics.invokeMs??'—'} ms. Swapchain dimensions stay fixed during interaction.`;
  }else{
   $('fps').textContent=`UI ${uiHz} Hz`;
   $('fps').title='requestAnimationFrame frequency; this is not actual GPU renderer FPS.';
  }
  if(!rw08NativeViewportBridge?.getStatus().active){
   const benchmarkButton=$('native-fps-benchmark');if(benchmarkButton)benchmarkButton.disabled=true;
  }
  fpsCounter.frames=0;fpsCounter.last=now;
 }
 requestAnimationFrame(fpsTick);
}
requestAnimationFrame(fpsTick);
async function init(){let libraryFollowWarning=null;try{
 if(invoke){
  const proof=await invoke('compiled_source_identity');
  compiledBuild=verifyCompiledSourceIdentity(proof);
 }
 applyCatalog(invoke?await invoke('provider_catalog'):{...PREVIEW_REGISTRY,types:PREVIEW_TYPES});operationCatalog=invoke?await invoke('operation_catalog'):structuredClone(PREVIEW_OPERATIONS);

 if(invoke){
  pilotContext=await invoke('rw_pilot_session_status');
  if(pilotContext?.contract!=='rw.kernel.max.pilot-session/0.1')throw Error('PILOT_SESSION_STATUS_CONTRACT_INVALID');
  const name=$('project-name');
  if(name)name.textContent=pilotContext.managed?
   `${pilotContext.workspace?.name||'Project'} · RW_PILOT`:'Standalone · no Pilot Project';
 }
 if(invoke)state.scene=await invoke('scene_snapshot');else state.scene={objects:[],objectNodes:[],selected:null,selectedIds:[],revision:0};
 if(pilotContext?.managed){
  // The Rust SESSION-0 bridge loaded canonical geometry; appearance is restored
  // before the first Beauty GPU frame. No project state leaks from localStorage.
  const appearance=normalizeProjectAppearance(pilotContext.appearance,
    state.scene.objects.map(o=>o.id));
  materialStore.loadProjectState(appearance);
  lightingStore.loadProjectState(appearance.lighting);
  libraryBrowser?.refresh();
 }
 pilotSavedRevision=pilotContext?.managed&&pilotContext?.documentLoaded?state.scene.revision:null;
 pilotSavedAppearanceSnapshot=pilotSavedRevision===null?null:
  JSON.stringify(exportProjectAppearance(materialStore,lightingStore,state.scene.objects));
 if(pilotContext?.managed&&hasLibraryFollowers(materialStore.textureDrafts())){
  try{const before=materialStore.textureDrafts();const next=await stageLibraryFollowers(invoke,before);materialStore.commitLibraryDrafts(next);libraryBrowser?.refresh();}
  catch(error){console.warn('RW_TX_LIBRARY_FOLLOW_RETAINED',error);libraryFollowWarning='LIBRARY · kept saved revisions: '+String(error);}
 }
 updatePilotSaveState();
 let rw08ReviewStatus=null;
 // This exact same editor_dispatch command creates the diagnostic primitive;
 // there is no second Rust Document, renderer-local scene, or RC17 sidecar.
 if(invoke){
  const wryStatus=await invoke('rc18_wry_native_status');
  wryDxrSmokeMode=wryStatus?.smokeMode===true;
  wryDxrVisualReviewMode=wryStatus?.smokeHold===true;
  if(wryDxrSmokeMode){
   if(state.scene.objects.length)throw Error('RC18_WRY_SMOKE_REQUIRES_EMPTY_DOCUMENT');
   // The public provider catalog uses stable semantic type IDs, NOT the
   // preview mesh kind (`box`). Keep this smoke on the ordinary editor path.
   const smokeBoxTypeId='rw.geometry.box';
   if(!typeCatalog.some(t=>t.typeId===smokeBoxTypeId&&t.available!==false))
    throw Error('RC18_WRY_SMOKE_BOX_PROVIDER_UNAVAILABLE');
   state.scene=await invoke('editor_dispatch',{command:{id:'object.create',target:null,
    payload:{typeId:smokeBoxTypeId,name:'RC18 native DXR smoke box'}}});
  }
  // II2-B: an empty authoring document is a valid empty native GPU scene.
  // Review startup must never insert diagnostic geometry into DocumentState.
  // Hardware smoke can explicitly create a Box using the normal editor tool.
  rw08ReviewStatus=await invoke('rw08_viewport_status');
  uvQaNativeEnabled=rw08ReviewStatus?.review===true;
 }
 renderAll();
 if(invoke){
  const rw08Status=rw08ReviewStatus;
  if(rw08Status.review){
   const started=await applicationViewport?.start({nativeReview:true});
   if(!started)throw Error('RW08_I5_NATIVE_VIEWPORT_NOT_READY');
   viewportGateway.presentation.toolbar.hydrateNative();
   libraryBrowser?.enableMaterialPreview();
   // RC68: only an explicitly opted-in Windows QA process runs this fixture.
   void runTemporalAutoQa({invoke,dispatch,viewport:viewport3d,bridge:rw08NativeViewportBridge,
     setQaEffects:values=>{temporalQaEffects=values;},
     setQaMaterial:id=>materialStore.assign([id],'builtin:steel-polished'),sourceTypes:typeCatalog,
     onError:error=>{console.error('[RC68_AUTO_QA_FAIL]',error);message('RC68 QA ERROR · '+error,true);}});
   message('RW_KERNEL_GPU · native viewport ready · modes 1–9 · Grid G');
  }else{
   const started=await applicationViewport?.start({nativeReview:false});
   if(wryDxrSmokeMode&&!started)throw Error('RC18_WRY_DXR_SMOKE_CONTROLLER_NOT_READY');
  }
 }
 ToolRegistry.get('select').activate(); message(libraryFollowWarning??(invoke?'READY · exact picking and move transforms connected':'BROWSER PREVIEW · modular mouse interaction'),!!libraryFollowWarning);}catch(e){message('INITIALIZATION ERROR · '+e,true);void abortWryDxrSmoke(e);} draw();}
if(window.chrome?.webview?.postMessage && (location.pathname.endsWith('/rc14_composition_editor.html')||location.pathname.endsWith('/rc15_composition_editor.html'))){
 rc14CompositionBridge=createRc14EditorBridge({
  viewport:viewport3d,readObjects:()=>state.scene.objects,
  postMessage:wire=>window.chrome.webview.postMessage(wire),
 });
 const notifyNative=()=>rc14CompositionBridge?.scheduleScene();
 // RC14 used a preview document; RC15 routes the same app.js commands to
 // the authoritative Rust Document via the WebView2 sidecar bridge.
 rc14CompositionBridge.sendCamera();
 window.addEventListener('resize',()=>{rc14CompositionBridge?.sendCamera();rc14CompositionBridge?.scheduleLayout();});
 window.addEventListener('beforeunload',()=>rc14CompositionBridge?.dispose());
 const status=$('engine-status');if(status)status.textContent=window.__RW_RC15_RUST_AUTHORITY__?'RC15 · RUST DOCUMENT / NATIVE DXR':'RC14 · NATIVE DXR COMPOSITION HOST';
 const tag=$('project-name');if(tag)tag.textContent=window.__RW_RC15_RUST_AUTHORITY__?'RUST DOCUMENT · COMPOSITION':'LIVE EDITOR · TEST HOST';
}

if(invoke){
 // RC82-S4B: the production editor imports exactly one GPU viewport adapter.
 // C++ RW_KERNEL_GPU owns frame timing/Present/ACK; JS sends state changes only.
 rw08NativeViewportBridge=createRw08NativeViewportBridge({
  invoke,host:$('viewport'),viewport:viewport3d,
  selection:()=>state.scene.selectedIds||(state.scene.selected?[state.scene.selected]:[]),
  getAppearance:draft=>createNativeBeautyAppearance(lightingStore,materialStore,draft),
  getMaterialPreview:()=>materialPanel?.viewportDraft?.()??null,
  getTextureDrafts:()=>materialStore.sourceDrafts(),
  getEnvironmentRotation:()=>lightingStore.getLighting().environmentRotationDeg,
  getEnvironmentAssetId:()=>lightingStore.getLighting().environmentAssetId,
  getEffects:mode=>mode==='beauty'&&temporalQaEffects?temporalQaEffects:effectsStore.get(mode),
  getRtQualityPreset:()=>lightingPanel.getRtQualityPreset(),
  getRtQualityDepth:()=>lightingPanel.getRtQualityDepth(),
  getRtQualityScale:()=>lightingPanel.getRtQualityScale(),
  getRtQualityTargetSpp:()=>lightingPanel.getRtQualityTargetSpp(),
  getRtDiagnosticView:()=>lightingPanel.getRtDiagnosticView(),
  getRtInteractiveIntent:()=>{
   const intent=lightingPanel.getRtInteractiveIntent();
   if(!intent||diagnosticSelection.backend!==intent.reconstruction){diagnosticSelection={backend:'',view:'BEAUTY'};return intent;}
   return diagnosticSelection.view==='BEAUTY'?intent:{...intent,debugView:diagnosticSelection.view};
  },
  getRtRenderProfile:()=>lightingPanel.getRtRenderProfile(),
  onNativeOnlyDeployment:()=>lightingPanel.enableNativeOnlyRt(),
  getSmoothAngle:()=>lightingPanel.getSmoothAngle(),
  onStatus:({reason,last,lastError,active,mode,progressiveRasterFallback,progressiveRasterFailure,perf,unavailableReconstructions})=>{
    lightingPanel.setUnavailableReconstructions(unavailableReconstructions);
    lightingPanel.updateRtQualityTelemetry(perf?.rtTelemetry,mode);
    viewportSettingsHost?.syncProgress();
    lightingPanel.updateRtProfileReceipt(perf?.rtAppliedProfile,perf?.rtAppliedProfileSequence);
    viewportGateway?.presentation.toolbar.refresh();
    if(reason==='PRESENT_OK'){
      lightingPanel.updateNativeEffects(last?.effectsApplied,mode,last?.frameSequence,last?.nvidiaDlaaApplied===true,last?.nvidiaSrApplied===true);
      const tag=$('engine-status');
      if(tag)tag.textContent='RW_KERNEL_GPU 0.8 · '+(progressiveRasterFallback?'RT FAILED · RASTER SAFETY · '+(progressiveRasterFailure||'RESELECT PROGRESSIVE TO RETRY'):mode.toUpperCase())+
        (mode==='beauty-progressive'?' · RT6 STUDIO AREA (CAMERA FOLLOW) · COAT: RELAX / REBLUR / RR / RW SPATIAL / RAW FP32 / FINAL · OTHER RT OFF':'')+
        ' · NATIVE WRY · '+last.drawCalls+' draw';
      $('fps').title='I5: native DXGI/DComp GPU frame, no CPU readback. Independent raster renderer.';
    }else if(reason==='RT_PENDING'){
      const tag=$('engine-status');if(tag)tag.textContent='RW_KERNEL_GPU · RT5 WAITING FOR FIRST DXR PRESENT · COAT: RELAX / REBLUR / RR / RW SPATIAL / RAW FP32 / FINAL · OTHER RT OFF';
    }else if(reason==='GPU_ERROR'){
      const tag=$('engine-status');if(tag)tag.textContent='RW08 I5 · GPU ERROR';
      message('RW08 I5 NATIVE HOST ERROR · '+lastError,true);
    }
  },
 });
 const gpuBenchmarkButton=$('native-fps-benchmark');
 if(gpuBenchmarkButton)gpuBenchmarkButton.addEventListener('click',()=>{
  try{rw08NativeViewportBridge.startBenchmark();}
  catch(error){message('GPU BENCHMARK · '+String(error?.message||error),true);}
 });
 nativeWryCompositionBridge=createNativeWryCompositionBridge({
  invoke,viewport:viewport3d,host:$('viewport'),currentRevision:()=>state.scene.revision,
  getAppearance:()=>createNativeBeautyAppearance(lightingStore,materialStore),
  onStatus:({active,reason,lastFrame})=>{
   const tag=$('engine-status');
   if(tag&&reason==='PRESENT_OK'){
    const beauty=lastFrame?.shadingMode==='pbr-lights'?'PBR LIGHTS':'PBR STUDIO';
    const adaptive=lastFrame?.viewportWidth>lastFrame?.gpu?.width ||
     lastFrame?.viewportHeight>lastFrame?.gpu?.height;
    const suffix=adaptive?' · DXR UPSCALED':'';
    if(adaptive)tag.title=`DXR ${lastFrame.gpu.width}×${lastFrame.gpu.height} → VIEW ${lastFrame.viewportWidth}×${lastFrame.viewportHeight}`;
    tag.textContent=wryDxrVisualReviewMode?
     `WRY · ${beauty}${suffix} VISUAL REVIEW / RUST DOCUMENT`:
     `WRY · ${beauty}${suffix} / RUST DOCUMENT`;
   }
   if(wryDxrVisualReviewMode&&reason==='PRESENT_OK')
    message('DXR PBR REVIEW · inspect material, light, camera and resize · close the window when finished');
   if(wryDxrSmokeMode&&reason==='PRESENT_OK'&&!wryDxrSmokeCompletionSent){
    wryDxrSmokeCompletionSent=true;
    // Two actual browser animation frames after DXR Present, before reporting
    // smoke completion. This remains a PRESENT test, not pixel visibility QA.
    requestAnimationFrame(()=>requestAnimationFrame(()=>{
     void invoke('rc18_wry_smoke_complete',{revision:lastFrame.documentRevision})
      .catch(error=>{message('DXR SMOKE COMPLETE FAILED · '+error,true);void abortWryDxrSmoke(error);});
    }));
   }
   if(reason==='VIEWPORT_BUDGET_LIMITED'){
    if(tag)tag.textContent='WRY · 2MP DXR LIMIT / WEBGL PREVIEW';
    message('DXR viewport exceeds current 2 MP output budget · WebGL preview until resized');
   }
   if(reason.startsWith('GPU_ERROR:')){
    void abortWryDxrSmoke(reason);
    if(tag)tag.textContent='WRY DXR FAILED';
    message(reason,true);
   }
  },
 });
 applicationViewport=createApplicationViewportController({
  native:rw08NativeViewportBridge,compatibility:nativeWryCompositionBridge,
 });
 // One active viewport owner handles both camera and physical-size invalidation.
 viewport3d.subscribeCameraChange(()=>{viewportGateway?.presentation.scheduleCamera();viewportGateway?.presentation.toolbar.refreshCamera();});
 // RC79-HF1: a cage/hover update must never supersede a DLAA temporal ACK.
 viewport3d.subscribeOverlayChange(()=>rw08NativeViewportBridge?.scheduleOverlay());
 const notifyViewportSize=()=>viewportGateway?.presentation.scheduleResize();
 new ResizeObserver(notifyViewportSize).observe($('viewport'));
 window.addEventListener('resize',notifyViewportSize);
 // DPI can change physical pixels without changing CSS dimensions.
 const viewportDpiWatch=watchWryDeviceScale(window,notifyViewportSize);
 document.addEventListener('visibilitychange',notifyViewportSize);
 window.addEventListener('focus',notifyViewportSize);
 document.addEventListener('keydown',event=>{
  if(!viewportGateway?.presentation.isNativeReady()||
     event.ctrlKey||event.altKey||event.metaKey||event.target?.closest?.('input,textarea,select,[contenteditable]'))return;
  const shortcut=nativeGpuShortcut(event);
  if(shortcut?.type==='grid'||shortcut?.type==='mode'){
   if(focusedWorkspace.getActiveEditor())return;
   event.preventDefault();
   try{
    if(shortcut.type==='grid')viewportGateway.presentation.toolbar.setGridVisible(!viewportGateway.presentation.toolbar.snapshot().gridVisible);
    else viewportGateway.presentation.toolbar.setMode(shortcut.value);
   }catch(error){message(String(error),true);}
  }
 });
 window.addEventListener('beforeunload',()=>{libraryBrowser?.dispose();materialPanel?.dispose();viewportDpiWatch.dispose();viewControls.dispose();viewportToolbarUi?.dispose();void applicationViewport?.dispose();});
}
init();

// II3-TOOLBAR: CAD selection, grid, snap, space, pivot and projection are
// delegated to ViewportGateway.toolbar. Do not install duplicate DOM handlers.

