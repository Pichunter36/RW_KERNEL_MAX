import {browserSearchRow} from './browser_chrome.js';
/** Scene/System browser: catalog metadata, filters and explicit artist actions.
 * No store mutation, filesystem or renderer authority. */
import {rwSegment} from '../../appearance_controls.js';
import {btn,el,resourceScopes} from './property_controls.js';
import {emptyMaterialCatalog,materialCatalogEntry,materialFolderPaths,materialMatchesCatalog} from '../../scene_material_catalog.js';
export function createMaterialBrowser(section,{listMaterials,selectedId,image,onSelect,onApply,onViewChange,getCatalog=emptyMaterialCatalog,onNew=()=>{},onFolder=()=>{},onOrganize=()=>{},onRemoveFolder=()=>{},canEdit=()=>true,onProjectLibrary=null,onDuplicate=()=>{},onClear=()=>{},onSave=null,onDelete=()=>{},onScopeChange=()=>{}}){
 section.innerHTML='<div class="rw-material-categories" role="group" aria-label="Material scopes"></div><div class="rw-material-catalog-toolbar" role="toolbar" aria-label="Catalog actions"></div><div class="rw-material-folder-tree" role="group" aria-label="Material folders"></div><div class="rw-material-cards" role="listbox" aria-label="Preview material library"></div>';
 const list=section.querySelector('.rw-material-cards'),categoryHost=section.querySelector('.rw-material-categories'),tree=section.querySelector('.rw-material-folder-tree'),tools=section.querySelector('.rw-material-catalog-toolbar'),search=el('input');search.type='search';search.placeholder='Search materials…';search.setAttribute('aria-label','Find preview materials');
 const modes=el('div','rw-browser-view-modes'),searchRow=browserSearchRow(search,modes);section.insertBefore(searchRow,tools);
 let scope=selectedId()?.startsWith('user:')?'SCENE':'SYSTEM',systemGroup='BASIC MATERIALS',category='All',folder='all',mode='cards',busy=false;
 const cards=()=>[...list.querySelectorAll('[data-preview-material-id]')],catalog=()=>getCatalog()??emptyMaterialCatalog();
 function paintThumbnail(id){for(const card of cards())if(card.dataset.previewMaterialId===id){const img=card.querySelector('img'),url=image(id);if(url){if(img.getAttribute('src')!==url)img.src=url;}else img.removeAttribute('src');}}
 function refresh(){drawCategories();drawList();onViewChange();}
 function syncScopeSelection(){const rows=rowsForScope();if(!rows.some(m=>m.id===selectedId())&&rows.length)onSelect(rows[0].id);onScopeChange(scope);}
 function setScope(name){scope=name;refresh();syncScopeSelection();}
 function drawCategories(){categoryHost.replaceChildren(resourceScopes(['SYSTEM','SCENE'],scope,setScope,onProjectLibrary,false,'Material Library'));
  tree.replaceChildren();tools.replaceChildren();modes.replaceChildren();const c=catalog(),paths=materialFolderPaths(c),all=listMaterials(),editingId=selectedId();
  if(folder!=='all'&&folder!==null&&!paths.some(p=>p.id===folder))folder='all';
  const enabled=canEdit()&&!busy, selectedFolder=paths.find(f=>f.id===folder),selectedUser=scope==='SCENE'&&editingId?.startsWith('user:');
  const selected=rowsForScope().some(m=>m.id===editingId);
  if(scope==='SCENE')tools.append(btn('New material',()=>void onNew(folder==='all'?null:folder),!enabled,'add'));
  tools.append(btn('Duplicate Material',onDuplicate,!enabled||!selected,'copy'),btn('Apply material to selection',onApply,busy||!selected,'apply'),btn('Clear object material assignment',onClear,!enabled,'reset'));
  if(scope==='SCENE'){
   tools.append(btn('Organize selected material',()=>onOrganize(editingId),!enabled||!selectedUser,'folderMove'));
   if(onSave)tools.append(btn('Save to Material Library',onSave,!enabled||!selectedUser,'save'));
   tools.append(btn('Delete scene material',onDelete,!enabled||!selectedUser,'trash'));
  }
  for(const [v,label,icon] of [['compact','Compact list','list'],['detail','List with previews','view2d'],['cards','Preview cards','grid']]){const b=btn(label,()=>{mode=v;refresh()},false,icon);b.classList.toggle('active',mode===v);b.setAttribute('aria-pressed',String(mode===v));modes.append(b);}
  if(scope==='SYSTEM'){
   tree.append(resourceScopes(['BASIC MATERIALS','PROFESSIONAL MATERIALS'],systemGroup,v=>{systemGroup=v;category='All';refresh();syncScopeSelection();}));
   const names=['All',...new Set(all.filter(m=>m.id.startsWith('builtin:')&&(m.librarySection??'BASIC MATERIALS')===systemGroup).map(m=>m.category))];if(!names.includes(category))category='All';
   for(const name of names)tree.append(rwSegment(name,()=>{category=name;refresh()},name===category));
   return;
  }
  const user=all.filter(m=>m.id.startsWith('user:'));
  function folderButton(id,label,depth,count){const b=btn('',()=>{folder=id;refresh()});b.classList.add('rw-material-folder-row');b.style.paddingLeft=(6+depth*11)+'px';b.textContent=label+' · '+count;b.title=label;b.setAttribute('aria-label',label+', '+count+' materials');b.classList.toggle('active',folder===id);b.setAttribute('aria-pressed',String(folder===id));tree.append(b);}
  const folderTools=el('div','rw-browser-folder-actions');folderTools.append(el('span','rw-browser-folder-caption','Folders'),btn('New folder',()=>onFolder('createFolder',folder==='all'?null:folder),!enabled,'folderPlus'),btn('Rename or move folder',()=>onFolder('editFolder',selectedFolder.id),!enabled||!selectedFolder,'edit'),btn('Delete empty folder',()=>onRemoveFolder(selectedFolder.id),!enabled||!selectedFolder,'trash'));tree.append(folderTools);
  folderButton('all','All scene materials',0,user.length);folderButton(null,'Unfiled',0,user.filter(m=>materialCatalogEntry(c,m.id).folderId===null).length);
  for(const f of paths)folderButton(f.id,f.name,f.path.split(' / ').length-1,user.filter(m=>materialCatalogEntry(c,m.id).folderId===f.id).length);
 }
 function rowsForScope(){return listMaterials().filter(m=>scope==='SCENE'?m.id.startsWith('user:'):m.id.startsWith('builtin:')&&(m.librarySection??'BASIC MATERIALS')===systemGroup);}
 function drawList(){const top=list.scrollTop;list.replaceChildren();list.dataset.mode=mode;const all=listMaterials(),editingId=selectedId(),c=catalog(),paths=materialFolderPaths(c),q=search.value.trim().toLowerCase();
  const rows=all.filter(m=>scope==='SCENE'?m.id.startsWith('user:')&&materialMatchesCatalog(m,c,q,q?'all':folder):m.id.startsWith('builtin:')&&(m.librarySection??'BASIC MATERIALS')===systemGroup&&(category==='All'||m.category===category)&&(!q||[m.name,m.category].join(' ').toLowerCase().includes(q))).sort((a,b)=>a.name.localeCompare(b.name)||a.id.localeCompare(b.id));
  if(!rows.length)list.append(el('div','rw-material-catalog-empty',scope==='SCENE'?'No matching scene materials. Use + to create one.':systemGroup==='PROFESSIONAL MATERIALS'?'Professional materials will be added with Material Composition.':'No matching system presets.'));
  for(const m of rows){const card=el('button','rw-material-card');card.type='button';card.dataset.previewMaterialId=m.id;card.setAttribute('role','option');card.setAttribute('aria-selected',String(m.id===editingId));if(m.id===editingId)card.classList.add('selected');
   const frame=el('div','rw-material-card-image');frame.style.backgroundColor=m.color;const img=el('img');img.alt='';img.loading='lazy';const url=mode==='compact'?null:image(m.id);if(url)img.src=url;frame.append(img);
   const title=el('strong','',m.name),e=materialCatalogEntry(c,m.id),tag=el('small','',scope==='SYSTEM'?m.category:paths.find(f=>f.id===e.folderId)?.path??'Unfiled');card.title=[m.name,tag.textContent,...e.tags,e.description].filter(Boolean).join('\n');card.append(frame,title,tag);
   card.addEventListener('click',()=>onSelect(m.id));card.addEventListener('dblclick',()=>onApply());list.append(card);
  }list.scrollTop=top;
 }
 const onSearch=()=>{drawList();onViewChange()};search.addEventListener('input',onSearch);let scrollFrame=0;const onScroll=()=>{if(!scrollFrame)scrollFrame=requestAnimationFrame(()=>{scrollFrame=0;onViewChange();});};list.addEventListener('scroll',onScroll);
 return {drawCategories,drawList,paintThumbnail,setScope,getScope:()=>scope,selectionInScope:()=>rowsForScope().some(m=>m.id===selectedId()),revealMaterial(id){scope=id?.startsWith('user:')?'SCENE':'SYSTEM';systemGroup=listMaterials().find(m=>m.id===id)?.librarySection??'BASIC MATERIALS';category='All';folder=id?.startsWith('user:')?materialCatalogEntry(catalog(),id).folderId:'all';search.value='';},
  visibleIds:()=>{if(mode==='compact')return [];const bounds=list.getBoundingClientRect();return cards().filter(c=>{const r=c.getBoundingClientRect();return r.bottom>=bounds.top&&r.top<=bounds.bottom;}).map(c=>c.dataset.previewMaterialId);},setBusy(value){busy=value;list.inert=value;tools.inert=value;searchRow.inert=value;tree.inert=value;categoryHost.inert=value;},
  updateCard(m){const card=cards().find(c=>c.dataset.previewMaterialId===m.id);if(card){card.querySelector('.rw-material-card-image').style.backgroundColor=m.color;card.querySelector('strong').textContent=m.name;}},
  dispose(){if(scrollFrame)cancelAnimationFrame(scrollFrame);list.removeEventListener('scroll',onScroll);search.removeEventListener('input',onSearch);categoryHost.replaceChildren();tools.replaceChildren();modes.replaceChildren();tree.replaceChildren();list.replaceChildren();}
 };
}
