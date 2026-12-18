import {browserSearchRow} from './browser_chrome.js';
/** Distinct Material/Generator library workspaces over the same project repository.
 * Selection is read-only. Add/Save remain explicit stamped Main Host commands. */
import {el,btn,note,statusNote,labelled,resourceScopes,segments,PROPERTY_ICONS} from './property_controls.js';
import {createUniversal3DViewer} from './universal_3d_viewer.js';
import {DEFAULT_LIGHTING} from '../../preview_lighting.js';
import {nativeBaseColorInput} from '../../renderer/native_base_color_input.js';
import {generatorFieldPreviewRequest,validateGeneratorFieldPreview} from '../services/generator_field_preview.js';
import {generatorInterface,generatorPreviewProjection} from '../services/material_graph_view.js';
export function libraryFolderPaths(folders){
 const index=new Map(folders.map(f=>[f.id,f]));
 return folders.map(f=>{let path=f.name,p=f.parentId,seen=new Set([f.id]);while(p!==null){if(seen.has(p)||!index.has(p)||seen.size>=8)throw Error('RW_PROJECT_LIBRARY_FOLDER');seen.add(p);const parent=index.get(p);path=parent.name+' / '+path;p=parent.parentId;}return {...f,path};}).sort((a,b)=>a.path.localeCompare(b.path)||a.id.localeCompare(b.id));
}
export function libraryRows(catalog,{kind='All',folder='all',query=''}={}){
 const paths=new Map(libraryFolderPaths(catalog.folders).map(f=>[f.id,f.path])),q=query.trim().toLowerCase();
 return catalog.entries.filter(e=>(kind==='All'||e.kind===kind)&&(q||folder==='all'||e.metadata.folderId===folder)&&(!q||[e.metadata.name,paths.get(e.metadata.folderId)??'Unfiled',e.kind,e.metadata.description,...e.metadata.tags].join(' ').toLowerCase().includes(q))).sort((a,b)=>a.metadata.name.localeCompare(b.metadata.name)||a.id.localeCompare(b.id));
}

export const PROJECT_LIBRARY_VIEWS=Object.freeze({
 material:Object.freeze({title:'MATERIAL LIBRARY',label:'Material Library',scopes:['SYSTEM','SCENE'],glyph:'slot',noun:'material',empty:'No materials in this folder. Save a scene material to the library.'}),
 generator:Object.freeze({title:'GENERATOR LIBRARY',label:'Generator Library',scopes:['SYSTEM','MY GENERATORS'],glyph:'procedural',noun:'generator',empty:'No generators in this folder. Save a configured scene Generator from Material Graph.'})
});
export function libraryPreviewPayload(receipt,entry){
 if(receipt?.schema!=='rw.projectLibrary.preview/1'||receipt.entryId!==entry.id||receipt.revision!==entry.revision||receipt.kind!==entry.kind)throw Error('RW_PROJECT_LIBRARY_PREVIEW_RECEIPT');
 const p=receipt.payload;
 if(!Array.isArray(p?.userMaterials)||!Array.isArray(p?.generatorSources?.instances)||!Array.isArray(p?.generatorSources?.connections)||!Array.isArray(p?.textureDrafts?.assets)||!Array.isArray(p?.textureDrafts?.bindings))throw Error('RW_PROJECT_LIBRARY_PREVIEW_PAYLOAD');
 const project=p.materialComposition?{...structuredClone(p),assignments:[]}:null;
 if(entry.kind==='material'&&p.userMaterials.length===1)return {material:p.userMaterials[0],drafts:{...p.textureDrafts,generatorSources:p.generatorSources,...(project?{materialComposition:project.materialComposition,compositionProject:project}:{})}};
 if(entry.kind==='generator'&&p.userMaterials.length===0&&p.generatorSources.instances.length===1)return {instance:p.generatorSources.instances[0],...(project?{project}:{})};
 throw Error('RW_PROJECT_LIBRARY_PREVIEW_PAYLOAD');
}
const activeViews=new WeakMap();
// Bounded session cache, scoped by project and exact library revision.
const thumbs=new Map();
const field=(value,max,label)=>{const n=el('input');n.value=value;n.maxLength=max;n.setAttribute('aria-label',label);return n;};
// Explicit folder choices, no path selector or native dropdown. Shared metadata only.
function folderChoice(value,paths,{exclude=null}={}){
 const host=el('div','rw-library-folder-choice');let selected=value??null;
 const rows=[{id:null,path:'Unfiled / Root'},...paths.filter(f=>f.id!==exclude)];
 function paint(){host.replaceChildren();for(const f of rows){const b=btn(f.path,()=>{selected=f.id;paint();});b.classList.toggle('active',f.id===selected);b.setAttribute('aria-pressed',String(f.id===selected));host.append(b);}}
 paint();return {host,get value(){return selected;}};
}
export function openMaterialProjectLibrary(root,options){return openTypedLibrary(root,{...options,kind:'material'});}
export function openGeneratorProjectLibrary(root,options){return openTypedLibrary(root,{...options,kind:'generator'});}
export function closeProjectLibrary(root){activeViews.get(root)?.close();}
export function projectLibraryOpen(root){return activeViews.has(root);}
function openTypedLibrary(root,{invoke,commands,report=()=>{},source=null,kind,getLighting=()=>null,onScope=()=>{},onClose=()=>{},onAdded=()=>{},startSave=false}){
 if(!invoke||!commands||commands.busy||!root?.isConnected)return null;
 const existing=activeViews.get(root);if(existing){existing.close();return null;}
 const config=PROJECT_LIBRARY_VIEWS[kind],panes=[...root.querySelectorAll(':scope > section')];if(panes.length!==3)throw Error('RW_PROJECT_LIBRARY_LAYOUT');
 if(source?.kind!==kind)source=null;
 let snapshot=null,selected=null,folder='all',query='',viewMode='cards',working=false,mode=startSave&&source?'save':null,closed=false,previewEpoch=0,previewKey=null,projection=null,previewMode=kind==='generator'?'2D':'3D PBR',outputId=null,job=null,imageUrl=null;
 const slots=panes.map((pane,i)=>{const s=el('div','rw-project-library-slot rw-project-library-'+kind+' rw-project-library-slot-'+i);pane.append(s);return s;});
 root.classList.add('rw-project-library-active');
 const [left,center,right]=slots;
 const previous=document.activeElement;
 const close=(nextScope=null)=>{if(closed)return;closed=true;stopPreview('');viewer.dispose();activeViews.delete(root);root.classList.remove('rw-project-library-active');for(const s of slots)s.remove();onClose();if(nextScope)onScope(nextScope);else if(previous?.isConnected)previous.focus();};
 activeViews.set(root,{close});
 const header=(title)=>{const h=el('header');h.append(el('strong','',title));return h;};
 left.append(resourceScopes(config.scopes,null,v=>close(v),()=>close(),true,config.label));
 const toolbar=el('div','rw-material-catalog-toolbar rw-project-library-toolbar'),search=field('',160,'Search '+kind+' library'),folders=el('div','rw-material-folder-tree rw-library-folders'),list=el('div','rw-material-cards rw-project-library-cards');
 search.type='search';search.placeholder='Search '+config.noun+'s…';search.classList.add('rw-library-search');list.setAttribute('role','listbox');list.setAttribute('aria-label',config.title);const viewModes=el('div','rw-browser-view-modes');left.append(browserSearchRow(search,viewModes),toolbar,folders,list);
 const summary=el('div','rw-library-summary');left.append(summary);
 const previewHeader=header('LIBRARY PREVIEW'),previewStatus=statusNote('Select a library '+config.noun+'.');previewStatus.classList.add('rw-library-preview-status');
 let viewer;viewer=createUniversal3DViewer({invoke,getLighting:()=>getLighting?.()??DEFAULT_LIGHTING,initialShape:kind==='generator'?'plane':'sphere',getTextures:m=>nativeBaseColorInput(projection?.drafts,{assignments:{preview:m.id}}),onError:why=>{if(closed||!projection)return;viewer?.renderer.clearFrame();previewStatus.textContent='Preview unavailable · '+why+' · Add to Scene validates and restores required dependencies.';},onSuccess:()=>{
  if(closed||!projection||!previewKey)return;previewStatus.textContent='Native preview · exact root · import validates complete closure';
  if(thumbs.has(previewKey))return;
  try{const c=el('canvas');c.width=c.height=128;const a=viewer.canvas,w=a.width,h=a.height,scale=Math.min(128/w,128/h),ctx=c.getContext('2d');ctx.drawImage(a,(128-w*scale)/2,(128-h*scale)/2,w*scale,h*scale);const url=c.toDataURL('image/png');if(!thumbs.has(previewKey)&&thumbs.size>=64)thumbs.delete(thumbs.keys().next().value);thumbs.set(previewKey,url);paintThumbs();}catch{}
 }});
 const imagePane=el('div','rw-library-field-preview'),fieldImage=el('img');fieldImage.alt='Generator output preview';imagePane.append(fieldImage);const outputBar=el('div','rw-library-output-bar');
 const modeBar=el('div','rw-library-mode-bar');
 function syncMode(){modeBar.replaceChildren();if(kind==='generator')modeBar.append(segments(['2D','3D PBR'],previewMode,v=>{if(v===previewMode)return;previewMode=v;syncMode();stopPreview('Loading preview…');void requestPreview();}));viewer.shapes.hidden=previewMode==='2D';viewer.surface.hidden=previewMode==='2D';imagePane.hidden=previewMode!=='2D';outputBar.hidden=previewMode!=='2D';}
 previewHeader.append(modeBar,viewer.shapes);center.append(previewHeader,outputBar,viewer.surface,imagePane,previewStatus);syncMode();
 const inspectorHeader=header(kind==='material'?'MATERIAL DETAILS':'GENERATOR DETAILS'),details=el('div','rw-library-details'),status=statusNote('Loading project library…'),actions=el('div','rw-library-actions');right.append(inspectorHeader,details,status,actions);
 const alive=()=>!closed&&root.isConnected&&activeViews.has(root);
 function reportError(e){if(alive()){status.textContent=String(e);report(config.title+' · '+String(e),true);}}
 function accept(next){if(!/^[a-f0-9]{64}$/.test(next?.etag)||next.catalog?.schema!=='rw.projectLibrary.catalog/1'||!/^([a-f0-9]{64})$/.test(next.catalog.projectKey)||!Array.isArray(next.catalog.entries)||!Array.isArray(next.catalog.folders))throw Error('RW_PROJECT_LIBRARY_CATALOG_RECEIPT');snapshot=next;}
 const chosen=()=>snapshot?.catalog.entries.find(e=>e.id===selected&&e.kind===kind)??null;
 const paths=()=>libraryFolderPaths(snapshot?.catalog.folders??[]);
 const key=e=>snapshot.catalog.projectKey+':'+e.id+':'+e.revision;
 function paintThumbs(){for(const card of list.querySelectorAll('[data-library-key]')){const url=thumbs.get(card.dataset.libraryKey),image=card.querySelector('img');if(url&&image.getAttribute('src')!==url){image.src=url;card.classList.add('has-preview');}}}
 function renderRows(){const top=list.scrollTop;list.replaceChildren();list.dataset.mode=viewMode;const c=snapshot?.catalog;if(!c){list.append(note('Loading catalog…'));return;}const rows=libraryRows(c,{kind,folder,query});if(!rows.length)list.append(note(config.empty));const folderPaths=new Map(paths().map(f=>[f.id,f.path]));
  for(const e of rows){const b=el('button','rw-material-card rw-project-library-card');b.type='button';b.dataset.libraryKey=key(e);b.setAttribute('role','option');b.setAttribute('aria-selected',String(e.id===selected));b.classList.toggle('selected',e.id===selected);b.disabled=working;const frame=el('div','rw-material-card-image rw-library-card-image');const glyph=el('span','rw-library-card-glyph');glyph.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true">${PROPERTY_ICONS[config.glyph]}</svg>`;const image=el('img');image.alt='';image.loading='lazy';frame.append(glyph,image);const path=folderPaths.get(e.metadata.folderId)??'Unfiled';b.append(frame,el('strong','',e.metadata.name),el('small','',path));b.title=[e.metadata.name,path,...e.metadata.tags,e.metadata.description].filter(Boolean).join('\n');b.addEventListener('click',()=>{if(selected!==e.id)outputId=null;selected=e.id;mode=null;render();void requestPreview();});list.append(b);}
  list.scrollTop=top;paintThumbs();summary.textContent=rows.length+' / '+c.entries.filter(e=>e.kind===kind).length+' '+config.noun+'s · one project library';
 }
 function stopPreview(text){previewEpoch++;previewKey=null;projection=null;if(job){void invoke('rw_pt_cancel',{jobId:job}).catch(()=>{});job=null;}if(imageUrl){URL.revokeObjectURL(imageUrl);imageUrl=null;}fieldImage.removeAttribute('src');outputBar.replaceChildren();viewer.renderer.setVisible(false);viewer.renderer.clearFrame();previewStatus.textContent=text;}
 async function requestPreview(){const e=chosen();if(!e){stopPreview('Select a library '+config.noun+'.');return;}const id=key(e);if(previewKey===id)return;stopPreview('Loading exact revision…');const epoch=previewEpoch;previewKey=id;
  try{const receipt=await invoke('rw_project_library_peek',{entryId:e.id,revision:e.revision});if(!alive()||epoch!==previewEpoch)return;let p=libraryPreviewPayload(receipt,e);
   if(p.instance){const result=await invoke('rw_uss_instance_interface',{instance:p.instance,...(p.project?{project:p.project}:{})});if(!alive()||epoch!==previewEpoch)return;const outputs=generatorInterface(result,p.instance);if(previewMode==='2D'){
     if(!outputs.length)throw Error('No public outputs');const i=p.instance;const output=outputs.find(o=>o.id===outputId)??outputs[0];outputId=output.id;
     outputBar.append(segments(outputs.map(o=>o.id),outputId,v=>{if(v===outputId)return;outputId=v;stopPreview('Loading output…');void requestPreview();}));
     const jobId='lib-'+Array.from(crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,'0')).join(''),request=generatorFieldPreviewRequest(i,result,output.id,jobId),{width,height}=request;job=jobId;previewStatus.textContent='Generating native field preview…';
     let raw;try{raw=await invoke(...request.invocation);}finally{if(job===jobId)job=null;}
     if(!alive()||epoch!==previewEpoch)return;const bytes=validateGeneratorFieldPreview(raw,request);imageUrl=URL.createObjectURL(new Blob([bytes],{type:'image/png'}));
     fieldImage.onload=()=>{if(!alive()||epoch!==previewEpoch)return;previewStatus.textContent='Native 2D · '+output.id+' · '+output.encoding+' · '+width+' × '+height;try{const c=el('canvas');c.width=c.height=128;const ctx=c.getContext('2d'),scale=Math.min(128/width,128/height);ctx.drawImage(fieldImage,(128-width*scale)/2,(128-height*scale)/2,width*scale,height*scale);if(!thumbs.has(id)&&thumbs.size>=64)thumbs.delete(thumbs.keys().next().value);thumbs.set(id,c.toDataURL('image/png'));paintThumbs();}catch{}};
     fieldImage.onerror=()=>{if(alive()&&epoch===previewEpoch)previewStatus.textContent='Preview unavailable · image decode failed';};fieldImage.src=imageUrl;return;
    }p=generatorPreviewProjection(p.instance,outputs,p.project??null);if(!p)throw Error('No compatible PBR outputs in this Generator');}
   projection=p;previewStatus.textContent='Preparing native preview…';viewer.renderer.setMaterial(p.material);viewer.renderer.setVisible(true);viewer.renderer.render();
  }catch(e){if(alive()&&epoch===previewEpoch){previewStatus.textContent='Preview unavailable · '+String(e)+' · source dependencies must be available in the active domain.';projection=null;previewKey=null;}}
 }
 async function load(){if(working)return;stopPreview('Loading project library…');working=true;render();try{accept(await invoke('rw_project_library_list'));if(!alive())return;status.textContent='';}catch(e){reportError(e);}finally{working=false;if(alive()){render();void requestPreview();}}}
 async function edit(action){if(working||!snapshot)return;working=true;render();try{const next=await invoke('rw_project_library_edit',{expected:snapshot.etag,edit:action});if(!alive())return;accept(next);mode=null;status.textContent='Saved';}catch(e){reportError(e);}finally{working=false;if(alive()){render();void requestPreview();}}}
 function action(text,fn,disabled=false,icon=null){const b=btn(text,fn,disabled,icon);if(icon){b.append(el('span','',text));b.classList.add('rw-me-action-row');}return b;}
 function changeFolder(id){folder=id;selected=null;mode=null;render();stopPreview('Select a library '+config.noun+'.');}
 function render(){if(!alive())return;toolbar.replaceChildren();viewModes.replaceChildren();folders.replaceChildren();details.replaceChildren();actions.replaceChildren();
  const c=snapshot?.catalog,allPaths=paths(),e=chosen(),f=allPaths.find(x=>x.id===folder);if(folder!=='all'&&folder!==null&&!f)folder='all';
  if(['editFolder','deleteFolder'].includes(mode)&&!f)mode=null;if(['organize','deleteEntry','update'].includes(mode)&&!e)mode=null;
  const folderTools=el('div','rw-browser-folder-actions');folderTools.append(el('span','rw-browser-folder-caption','Folders'));folders.append(folderTools);const tool=(label,fn,disabled,icon)=>folderTools.append(btn(label,fn,working||disabled,icon));
  tool('New folder',()=>{mode='newFolder';render();},!c,'folderPlus');tool('Rename or move folder',()=>{mode='editFolder';render();},!f,'edit');tool('Delete empty folder',()=>{mode='deleteFolder';render();},!f,'trash');toolbar.append(btn('Refresh library',load,working,'refresh'));
  for(const [v,label,icon] of [['compact','Compact list','list'],['detail','List with previews','view2d'],['cards','Preview cards','grid']]){const b=btn(label,()=>{viewMode=v;renderRows();for(const b of viewModes.querySelectorAll('[data-view-mode]')){const active=b.dataset.viewMode===v;b.classList.toggle('active',active);b.setAttribute('aria-pressed',String(active));}},working,icon);b.dataset.viewMode=v;b.classList.toggle('active',viewMode===v);b.setAttribute('aria-pressed',String(viewMode===v));viewModes.append(b);}
  search.disabled=working||!c;
  if(c){for(const row of [{id:'all',name:'All '+config.noun+'s',path:''},{id:null,name:'Unfiled',path:''},...allPaths]){const count=c.entries.filter(x=>x.kind===kind&&(row.id==='all'||x.metadata.folderId===row.id)).length;const b=btn(row.name+' · '+count,()=>changeFolder(row.id),working);b.classList.add('rw-material-folder-row');b.style.paddingLeft=(6+Math.max(0,row.path.split(' / ').length-1)*11)+'px';b.title=row.path||row.name;b.classList.toggle('active',folder===row.id);b.setAttribute('aria-pressed',String(folder===row.id));folders.append(b);}}
  renderRows();if(!c){details.append(note('Project catalog is not available.'));return;}
  if(e)details.append(el('strong','rw-library-entry-title',e.metadata.name),note('Revision '+e.revision.slice(0,12)+' · '+e.previous.length+' retained'),note(e.metadata.description||'No description'),note(e.metadata.tags.join(' · ')));
  if(mode==='newFolder'||mode==='editFolder'){
   const editing=mode==='editFolder',name=field(editing?f.name:'New Folder',64,'Folder name'),parent=folderChoice(editing?f.parentId:folder==='all'?null:folder,allPaths,{exclude:editing?folder:null});details.append(labelled('Name',name),note('Parent folder'),parent.host);
   if(editing)actions.append(action('Rename',()=>void edit({kind:'renameFolder',id:folder,name:name.value.trim()}),working),action('Move',()=>void edit({kind:'moveFolder',id:folder,parentId:parent.value}),working));else actions.append(action('Create folder',()=>void edit({kind:'createFolder',parentId:parent.value,name:name.value.trim()}),working));
  }else if(mode==='deleteFolder'){details.append(note('Delete '+f.name+'? Only an empty folder can be deleted.'));actions.append(action('Delete folder',()=>void edit({kind:'deleteFolder',id:folder}),working));}
  else if(mode==='deleteEntry'){details.append(note('Remove this entry? Existing scene copies are not affected.'));actions.append(action('Remove entry',()=>void edit({kind:'deleteEntry',id:e.id}),working));}
  else if(['save','update','organize'].includes(mode)){
   const updating=mode==='update',organizing=mode==='organize',old=updating||organizing?e.metadata:null;
   const name=field(old?.name??Array.from(source.name).slice(0,64).join(''),64,'Resource name'),target=folderChoice(old?old.folderId:folder==='all'?null:folder,allPaths),tags=field(old?.tags.join(', ')??'',396,'Tags'),description=field(old?.description??'',256,'Description');details.append(labelled('Name',name),note('Folder'),target.host,labelled('Tags',tags),labelled('Description',description),note(organizing?'Catalog metadata only.':updating?'New immutable revision. Scene copies do not update.':'Save exact authoring data and supported dependencies.'));
   actions.append(action(organizing?'Save metadata':updating?'Update entry':'Save as new',async()=>{if(working)return;const metadata={name:name.value.trim(),folderId:target.value,tags:[...new Set(tags.value.split(',').map(s=>s.trim()).filter(Boolean))],description:description.value.trim()};if(organizing){void edit({kind:'organizeEntry',id:e.id,metadata});return;}working=true;render();const result=await commands.performRemote('projectLibrarySave',{resourceKind:kind,sourceId:source.id,expected:snapshot.etag,replace:updating?e.id:null,metadata});working=false;if(!alive())return;if(result){mode=null;await load();}else{status.textContent=commands.lastError||'Save failed';render();}},working));
  }else{
   if(!e)details.append(note('Select a '+config.noun+' to inspect its exact revision.'));
   if(source)actions.append(action('Save scene '+config.noun,()=>{mode='save';render();},working,'save'));
   if(e){actions.append(action('Add to Scene',()=>void add(false),working,'add'),action('Add Independent Copy',()=>void add(true),working,'copy'),action('Organize entry',()=>{mode='organize';render();},working,'folderMove'),action('Remove entry',()=>{mode='deleteEntry';render();},working,'trash'));if(source)actions.append(action('Update from scene',()=>{mode='update';render();},working,'save'));}
  }
  if(mode)actions.append(action('Back',()=>{mode=null;render();},working,'left'));
  async function add(copy){if(!e||working)return;working=true;render();const r=await commands.performRemote('projectLibraryAdd',{entryId:e.id,revision:e.revision,copy});working=false;if(!alive())return;if(r){close();onAdded(kind,r);}else{status.textContent=commands.lastError||'Add failed';render();}}
 }
 search.addEventListener('input',()=>{query=search.value;renderRows();});
 for(const slot of slots)slot.addEventListener('keydown',e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();close();}});
 void load();return {close:()=>closeProjectLibrary(root),refresh:load};
}
