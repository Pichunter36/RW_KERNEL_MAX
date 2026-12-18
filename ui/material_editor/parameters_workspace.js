import {isCompositionMaterial} from '../material_composition.js';
import {openMaterialProjectLibrary,closeProjectLibrary,projectLibraryOpen} from './components/project_library_panel.js';
import {mountGeneratorInstanceEditor} from './components/generator_instance_editor.js';
import {closeEditorDialog,openEditorDialog} from './components/editor_dialog.js';
import {detachGenerator,setGeneratorMappingOrigin} from '../scene_generator_sources.js';
import {el,segments,labelled,note,btn} from './components/property_controls.js';
/** Existing Parameters composition; shell owns navigation and split layout. */
import {createMaterialProperties} from '../material_properties.js';
import {emptyMaterialCatalog,materialCatalogEntry,materialFolderPaths} from '../scene_material_catalog.js';
import {DEFAULT_PREVIEW_MATERIAL_ID} from '../preview_materials.js';
import {createMaterialBrowser} from './components/material_browser.js';
import {createMaterialPreview} from './components/material_preview.js';
import {materialIconButton as button} from './components/material_editor_controls.js';
import {createMaterialSwatches} from './services/material_swatches.js';
export function createParametersWorkspace(root,store,context,{getSelection=()=>[],getLighting=()=>null,
 invoke=null,onChange=()=>{},onLibraryChange=()=>{},message=()=>{},remoteIntent=null,remotePreview=()=>{},services,revealTexture=()=>{}}={},isActive=()=>false){
 const inspector=root.querySelector('.rw-material-properties');
 inspector.innerHTML='<header><strong>PROPERTIES</strong><span class="rw-material-kind"></span></header><div class="rw-material-inspector-tabs"></div><div class="rw-material-property-fields"></div><div class="rw-material-generator-fields hidden"></div>';
 const emptySelection=note('Select a material in this scope.');emptySelection.classList.add('rw-material-empty-selection');emptySelection.hidden=true;inspector.append(emptySelection);
 const generatorFields=inspector.querySelector('.rw-material-generator-fields'),tabs=inspector.querySelector('.rw-material-inspector-tabs');
 let inspectorTab='MATERIAL PROPERTIES',selectedInstance=null,disposeInstance=null;
 function stopInstance(){disposeInstance?.();disposeInstance=null;}
 function selectInspector(v){if(v===inspectorTab)return;stopInstance();inspectorTab=v;drawFields();} 
 const fields=root.querySelector('.rw-material-property-fields'),actions=document.createElement('div');actions.className='rw-material-property-actions rw-me-material-actions';
 const current=context.current;
 const getDrafts=()=>store.sourceDrafts?.()??store.textureDrafts?.();
 const swatches=createMaterialSwatches({invoke,getLighting,getDrafts,listMaterials:()=>store.list(),getShape:()=>previewView.getShape(),
  getVisibleIds:()=>isActive()&&!projectLibraryOpen(root)?browser.visibleIds():[],onChange:id=>browser.paintThumbnail(id),message});
 const previewView=createMaterialPreview(root.querySelector('.rw-material-preview'),{invoke,getLighting,getDrafts,getContextRevision:()=>store.previewContextRevision?.()??null,message,onInteraction:()=>swatches.pause(),onShapeChange:()=>refreshSwatches()});
 const library=root.querySelector('.rw-material-library');
 const browser=createMaterialBrowser(library,{listMaterials:()=>store.list(),selectedId:()=>context.id,image:id=>swatches.image(id),onSelect:id=>commands.select(id),onApply:()=>commands.apply(),onViewChange:()=>refreshSwatches(),getCatalog:()=>store.materialCatalog?.()??emptyMaterialCatalog(),onNew:newMaterial,onFolder:folderPanel,onOrganize:organizePanel,onRemoveFolder:removeFolder,canEdit:()=>!!remoteIntent||!!store.editMaterialCatalog,onProjectLibrary:remoteIntent?()=>showProjectLibrary():null,onDuplicate:()=>commands.duplicate(),onClear:()=>commands.clear(),onSave:remoteIntent?()=>showProjectLibrary(undefined,()=>{},true):null,onDelete:()=>commands.remove(),onScopeChange:()=>redraw()});
 root.querySelector('.rw-material-library').append(actions);
 const refreshSwatches=()=>{if(isActive()&&!projectLibraryOpen(root))swatches.refresh();};
 const redraw=()=>{if(!isActive()||projectLibraryOpen(root))return;browser.drawCategories();browser.drawList();drawFields();if(browser.selectionInScope()){previewView.setVisible(true);previewView.sync(current());}else previewView.clear();refreshSwatches();};
 const commands=services.commands;const detachView=services.attachParametersView({
  redraw,refreshSwatches,setBusy(value){fields.inert=value;generatorFields.inert=value;tabs.inert=value;actions.inert=value;browser.setBusy(value);},
  customCategory:()=>browser.revealMaterial(context.id),drawCategories:()=>{if(isActive())browser.drawCategories();},
  invalidatePreview:()=>previewView.invalidate(),syncPreview:m=>{if(isActive()&&!projectLibraryOpen(root)&&browser.selectionInScope())previewView.sync(m);},
  draft:(m,changes)=>previewView.draft(m,changes),optimistic:(m,changes)=>previewView.optimistic(m,changes),
  localEdit(m,created){swatches.pause();if(created){browser.revealMaterial(m.id);browser.drawCategories();browser.drawList();}else browser.updateCard(m);},
  afterEdit(){if(isActive()&&!projectLibraryOpen(root)){refreshSwatches();drawFields();}},
 });
 const {gesture,performRemote}=commands;
 const properties=createMaterialProperties(fields,{current,drafts:()=>store.textureDrafts?.()??{assets:[],bindings:[]},remote:!!remoteIntent,commit:commands.changeMaterial,preview:commands.previewDraft,gesture,invoke,report:message,guard:commands.guard,graphProject:()=>{const d=getDrafts();return d?.compositionProject??d?.surfaceProject;},changeTexture:performRemote,revealTexture,generatorSources:()=>store.generatorSources?.(),previewSources:sources=>previewView.previewGenerator(current(),sources),cancelSources:()=>previewView.cancelGeneratorDraft(current()),revealGenerator:id=>{selectedInstance=id;if(inspectorTab==='GENERATOR PROPERTIES')drawFields();else selectInspector('GENERATOR PROPERTIES');},previewPublished:(value)=>previewView.setPublished(current(),value)});

 function showProjectLibrary(source=undefined,onAdded=()=>{},startSave=false){
  if(projectLibraryOpen(root)){closeProjectLibrary(root);return;}
  if(commands.busy||!invoke||!isActive())return;
  const m=current();if(source===undefined)source=browser.selectionInScope()&&m?.id.startsWith('user:')?{kind:'material',id:m.id,name:m.name}:null;
  stopInstance();closeEditorDialog(root);swatches.suspend();previewView.setVisible(false);
  return openMaterialProjectLibrary(root,{invoke,commands,report:message,source,getLighting,startSave,onAdded:(kind,r)=>{if(r?.id?.startsWith('user:')){browser.revealMaterial(r.id);commands.select(r.id);redraw();}onAdded(kind,r);},onScope:v=>browser.setScope(v),onClose:()=>{if(isActive()){previewView.setVisible(true);previewView.invalidate();redraw();swatches.retry();}}});
 }
 const catalog=()=>store.materialCatalog?.()??emptyMaterialCatalog();
 const commitCatalog=async action=>{if(remoteIntent)return performRemote('materialCatalog',{action});try{store.editMaterialCatalog(action);onLibraryChange();redraw();}catch(e){message(String(e),true);}};
 async function newMaterial(folderId){
  const names=new Set(store.list().map(m=>m.name));let i=1,name;do{name='Material '+String(i++).padStart(2,'0');}while(names.has(name));
  if(remoteIntent){await performRemote('graphMaterial',{action:{kind:'createMaterial',name,folderId}});return;}
  try{const m=store.createUser({...store.resolve(DEFAULT_PREVIEW_MATERIAL_ID),name},{folderId});browser.revealMaterial(m.id);commands.select(m.id);onLibraryChange();onChange();}catch(e){message(String(e),true);}
 }
 function folderPicker(value,exclude=null){const select=el('select');select.setAttribute('aria-label','Destination folder');const rows=materialFolderPaths(catalog());for(const f of [{id:null,path:'Unfiled / Root'},...rows]){if(f.id===exclude&&exclude!==null)continue;const option=el('option','',f.path);option.value=f.id??'';select.append(option);}select.value=value??'';return select;}
 function folderPanel(kind,id){const guard=commands.guard(),c=catalog(),existing=c.folders.find(f=>f.id===id);openEditorDialog(library,kind==='createFolder'?'NEW FOLDER':'EDIT FOLDER',({body,actions,close})=>{
  const name=el('input');name.maxLength=64;name.value=kind==='createFolder'?'New Folder':existing?.name??'';name.setAttribute('aria-label','Folder name');body.append(labelled('Name',name));
  const parent=folderPicker(kind==='createFolder'?id:existing?.parentId,kind==='editFolder'?id:null);body.append(labelled('Parent',parent));
  const submit=action=>{if(!guard())return;close();void commitCatalog(action);};actions.append(btn('Cancel',close));
  if(kind==='createFolder')actions.append(btn('Create',()=>submit({kind:'createFolder',parentId:parent.value||null,name:name.value.trim()})));
  else actions.append(btn('Rename',()=>submit({kind:'renameFolder',id,name:name.value.trim()})),btn('Move',()=>submit({kind:'moveFolder',id,parentId:parent.value||null})));queueMicrotask(()=>name.focus());
 });}
 function organizePanel(id){const guard=commands.guard(),m=store.resolve(id),e=materialCatalogEntry(catalog(),id);if(!m?.id.startsWith('user:'))return;openEditorDialog(library,'ORGANIZE MATERIAL',({body,actions,close})=>{
  const folder=folderPicker(e.folderId),tags=el('input'),description=el('input');tags.value=e.tags.join(', ');tags.maxLength=396;description.value=e.description;description.maxLength=256;tags.setAttribute('aria-label','Tags separated by commas');description.setAttribute('aria-label','Description');body.append(note(m.name),labelled('Folder',folder),labelled('Tags',tags),labelled('Description',description),note('Separate tags with commas. Organization does not change material execution.'));
  actions.append(btn('Cancel',close),btn('Save',()=>{if(!guard())return;close();void commitCatalog({kind:'organizeMaterial',materialId:id,folderId:folder.value||null,tags:[...new Set(tags.value.split(',').map(t=>t.trim()).filter(Boolean))],description:description.value.trim()});}));
 });}
 function removeFolder(id){const guard=commands.guard(),f=catalog().folders.find(f=>f.id===id);if(!f)return;openEditorDialog(library,'DELETE FOLDER',({body,actions,close})=>{body.append(note('Delete '+f.name+'? Only empty folders can be deleted.'));actions.append(btn('Cancel',close),btn('Delete',()=>{if(!guard())return;close();void commitCatalog({kind:'deleteFolder',id});}));});}
 function drawFields(){actions.replaceChildren();const material=current();const scroll=generatorFields.scrollTop;stopInstance();if(!material)return;
  const hasSelection=browser.selectionInScope();root.classList.toggle('rw-no-material-selection',!hasSelection);emptySelection.hidden=hasSelection;
  root.querySelector('.rw-material-kind').textContent=hasSelection?(context.id.startsWith('builtin:')?'BUILT-IN / IMMUTABLE':'SCENE / EDITABLE'):'NO SELECTION';
  tabs.replaceChildren(segments(['MATERIAL PROPERTIES','GENERATOR PROPERTIES'],inspectorTab,selectInspector));
  fields.classList.toggle('hidden',inspectorTab!=='MATERIAL PROPERTIES');generatorFields.classList.toggle('hidden',inspectorTab!=='GENERATOR PROPERTIES');

  if(hasSelection)properties.refresh();generatorFields.replaceChildren();
  const live=store.generatorSources?.(),ids=new Set(live?.connections.filter(c=>c.materialId===material.id).map(c=>c.instanceId)??[]),composition=store.materialComposition?.(),visited=new Set(),pending=['material/'+material.id];
  while(pending.length){const key=pending.pop();if(visited.has(key))continue;visited.add(key);for(const e of composition?.edges??[]){if(e.to.node!==key)continue;if(e.from.node.startsWith('generator/'))ids.add(e.from.node.slice(10));else pending.push(e.from.node);}}
  const instances=live?.instances.filter(i=>ids.has(i.id))??[];
  if(hasSelection&&inspectorTab==='MATERIAL PROPERTIES'&&instances.length){const shortcut=btn('Generator Properties · '+instances.length,()=>selectInspector('GENERATOR PROPERTIES'),false);shortcut.title='Edit the assigned Generator Instance parameters';fields.append(shortcut);}
  if(hasSelection&&inspectorTab==='GENERATOR PROPERTIES'){
   if(!instances.length)generatorFields.append(note('No Generator assigned. Choose a Generator in GENERATOR and select Assign.'));
   else{
    if(!ids.has(selectedInstance))selectedInstance=instances[0].id;
    if(instances.length>1){const chooser=el('div','rw-uss-instance-list');for(const i of instances){const b=btn(i.name,()=>{selectedInstance=i.id;drawFields();});b.classList.toggle('active',i.id===selectedInstance);b.setAttribute('aria-pressed',String(i.id===selectedInstance));chooser.append(b);}generatorFields.append(chooser);}
    const instance=instances.find(i=>i.id===selectedInstance),row=el('div','rw-uss-instance-actions');
    const origin=instance.mappingTransform?'CUSTOM':instance.mappingOrigin==='uvOrigin'?'UV ORIGIN':'CENTERED';
    const mapping=segments(['CENTERED','UV ORIGIN'],origin,v=>{if(v!==origin)void performRemote('commitGeneratorSources',{sources:setGeneratorMappingOrigin(live,instance.id,v==='CENTERED'?'centered':'uvOrigin')});},!remoteIntent);
    mapping.title='Center tile on local UV zero, or keep the UV corner origin. Physical tile size does not change.';
    const count=new Set(live.connections.filter(c=>c.instanceId===instance.id).map(c=>c.materialId)).size;
    const title=el('div','rw-uss-instance-heading',instance.name);title.title=instance.name;row.append(title);const bundleEdge=composition?.edges.find(e=>e.from.node==='generator/'+instance.id&&e.from.port==='bundle'&&e.to.node==='material/'+material.id&&e.to.port==='bundle');if(bundleEdge)row.append(button('Disconnect Bundle','trash',()=>void performRemote('compositionEdit',{action:{kind:'disconnect',edge:{from:bundleEdge.from,to:bundleEdge.to}}})));else if(live.connections.some(c=>c.instanceId===instance.id&&c.materialId===material.id))row.append(button('Detach this Generator from the selected material','trash',()=>void performRemote('commitGeneratorSources',{sources:detachGenerator(live,material.id,instance.id)})));else row.append(note('Connected through Material Graph')); generatorFields.append(row);
    generatorFields.append(note(count>1?'Shared by '+count+' materials · changes update all consumers.':'Assigned to this material.'),labelled('Tile origin',mapping));
    if(instance.mappingTransform)generatorFields.append(note('Custom UV transform · selecting an origin resets rotation and offsets.'));
    if(remoteIntent&&invoke){if(instance.definition.kind==='project'){const update=btn('Update Source',()=>void performRemote('propagateGeneratorSource',{definitionId:instance.definition.id}));update.title='Accept the current local source revision for compatible scene instances';generatorFields.append(update);}
     const snapshot=JSON.stringify(live),selectedId=material.id,body=el('div','rw-uss-instance-fields');generatorFields.append(body);
     disposeInstance=mountGeneratorInstanceEditor(body,{invoke,instance,sources:live,pcsDocument:store.materialComposition?.(),pcsProject:getDrafts()?.compositionProject,commitPcs:command=>performRemote('compositionEdit',{action:{kind:'pcsControl',command}}),isCurrent:()=>isActive()&&!commands.busy&&context.id===selectedId&&inspectorTab==='GENERATOR PROPERTIES'&&selectedInstance===instance.id&&JSON.stringify(store.generatorSources())===snapshot,commit:sources=>performRemote('commitGeneratorSources',{sources}),preview:sources=>previewView.previewGenerator(material,sources),cancelPreview:()=>previewView.cancelGeneratorDraft(current()),onReady:()=>{generatorFields.scrollTop=scroll;},report:message});
    }else generatorFields.append(note('Live Generator editing requires the managed editor.'));
   }
  }
  generatorFields.scrollTop=scroll;
  const primary=document.createElement('button');primary.className='rw-material-apply' ;primary.type='button';primary.textContent='APPLY TO SELECTION';primary.disabled=!browser.selectionInScope();primary.title=primary.disabled?'Select a material in this scope':'Assign selected material to selected objects';primary.addEventListener('click',commands.apply);actions.append(primary);

 }
 browser.drawCategories();browser.drawList();drawFields();
 return {showProjectLibrary,revealInput(input,opts){selectInspector('MATERIAL PROPERTIES');return properties.revealInput(input,opts);},refresh(){if(isActive()){browser.drawCategories();redraw();}},
  resume(){previewView.setVisible(true);previewView.invalidate();browser.drawCategories();redraw();swatches.retry();},
  suspend(){closeProjectLibrary(root);stopInstance();closeEditorDialog(root);properties.suspend();previewView.setVisible(false);swatches.suspend();commands.suspend();previewView.invalidate();},
  cancelGesture(){gesture.cancel();},lightingChanged(){if(isActive()&&!projectLibraryOpen(root)&&swatches.lightingChanged()){
   if(gesture.active)previewView.render();else previewView.sync(current());refreshSwatches();}},
  setEditingMaterial:id=>{browser.revealMaterial(id);return commands.select(id);},editingMaterial:()=>context.id,dispose(){closeProjectLibrary(root);stopInstance();closeEditorDialog(root);properties.suspend();detachView();swatches.dispose();browser.dispose();previewView.dispose();}
 };
}
