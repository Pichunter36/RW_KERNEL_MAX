import {toolbarIcon} from './toolbar_icons.js';
// One bottom Dock, typed Sources, user-only preferences. No resource copies or scene state.
import {ShelfSourceRegistry,shapeItems,filterShelfItems} from './shelf_sources.js';
import {createMaterialPreviewRenderer} from './material_preview_renderer.js';
import {materialThumbnailJob,thumbnailLighting,createMaterialThumbnailCache} from './material_thumbnail_cache.js';
const STORAGE_KEY='rw.kernel.max.shelves.v2';
const ICON={
 shape:'<svg viewBox="0 0 24 24"><path d="M12 3 4 8v9l8 4 8-4V8zM12 12 4 8M12 12l8-4M12 12v9"/></svg>'
};
const DEFAULT_PREFS=()=>({version:1,expanded:true,heightPx:212,activeShelfId:'builtin-shapes',shelves:[{id:'builtin-shapes',title:'Shapes',sourceId:'shapes',view:'M',scrollLeft:0},{id:'builtin-materials',title:'Materials',sourceId:'materials',view:'M',scrollLeft:0}]});
export const DEFAULT_SHELVES_PREFS=DEFAULT_PREFS();
const clamp=(x,a,b)=>Math.max(a,Math.min(x,b));
export function normalizeShelvesPrefs(raw,knownSources=['shapes','materials']){
 const start=DEFAULT_PREFS();if(!raw||raw.version!==1||!Array.isArray(raw.shelves))return start;
 const seen=new Set(),shelves=[];for(const s of raw.shelves.slice(0,16)){if(typeof s.id!=='string'||seen.has(s.id)||!knownSources.includes(s.sourceId))continue;seen.add(s.id);
  shelves.push({id:s.id,title:String(s.title||s.sourceId).slice(0,64),sourceId:s.sourceId,view:['S','M','L','List'].includes(s.view)?s.view:'M',scrollLeft:clamp(Number(s.scrollLeft)||0,0,1e6)});}
 return {version:1,expanded:raw.expanded!==false,heightPx:clamp(Number(raw.heightPx)||212,125,1600),activeShelfId:shelves.some(s=>s.id===raw.activeShelfId)?raw.activeShelfId:shelves[0]?.id||null,shelves};
}
const svg=id=>{try{return toolbarIcon(id)}catch{return ICON[id]||ICON.shape}};
export function createShelvesDock(root,{onShape,onMaterial,onMaterialEdit,materialLibrary=()=>[],materialRevision=()=>null,materialDrafts=()=>null,materialLighting=()=>null,invoke=null,message}={}){
 const registry=new ShelfSourceRegistry();let shapes=[],prefs,selectedKey=null,query='',category='All',menuOpen=false,suppressClick=false,removeArmed=0;
 registry.register({id:'shapes',title:'Shapes',list:()=>shapeItems(shapes),place:item=>onShape?.(item.typeId)});
 registry.register({id:'materials',title:'Materials',list:()=>materialLibrary().map(m=>({...m,key:m.id,label:m.name,subtitle:m.category,category:m.category,available:true,tags:[m.name,m.category]})),place:item=>onMaterial?.(item.id)});
 try{prefs=normalizeShelvesPrefs(JSON.parse(localStorage.getItem(STORAGE_KEY)),registry.list().map(s=>s.id))}catch{prefs=DEFAULT_PREFS()}
 if(!prefs.shelves.some(s=>s.sourceId==='materials')){prefs.shelves.push({id:'builtin-materials',title:'Materials',sourceId:'materials',view:'M',scrollLeft:0});}
 root.className='shelf rw-shelves-dock';root.innerHTML='<div class="rw-shelves-grip" role="separator" tabindex="0" aria-label="Resize shelves height"></div><div class="rw-shelves-tabs"><span class="rw-shelves-label">SHELVES</span><div class="rw-shelves-tablist" role="tablist"></div><button data-shelves-add title="Add shelf" aria-label="Add shelf">+</button><button data-shelves-collapse title="Collapse shelves" aria-label="Collapse shelves"><svg viewBox="0 0 24 24"><path d="m6 9 6 6 6-6"/></svg></button></div><div class="rw-shelves-inner"><div class="rw-shelves-toolbar"><span data-shelves-caption></span><input data-shelves-search type="search" placeholder="Find in shelf" aria-label="Search shelf"><div class="rw-shelves-views"></div><button data-shelves-refresh title="Refresh" aria-label="Refresh"><svg viewBox="0 0 24 24"><path d="M20 11a8 8 0 1 0-2 6M20 4v7h-7"/></svg></button><button data-shelves-remove title="Remove shelf" aria-label="Remove shelf"><svg viewBox="0 0 24 24"><path d="M5 7h14M8 7v12h8V7M9 4h6"/></svg></button></div><div class="rw-shelves-categories"></div><div class="rw-shelves-items" role="listbox"></div></div><div class="rw-shelves-menu hidden"></div>';
 const $=selector=>root.querySelector(selector),tabs=$('.rw-shelves-tablist'),items=$('.rw-shelves-items'),categories=$('.rw-shelves-categories'),menu=$('.rw-shelves-menu');
 const active=()=>prefs.shelves.find(s=>s.id===prefs.activeShelfId)||null;
 // Material preview jobs are derived from the main authority, not a second store.
 const thumbnailCanvas=document.createElement('canvas');thumbnailCanvas.width=128;thumbnailCanvas.height=128;
 const thumbnailRenderer=createMaterialPreviewRenderer(thumbnailCanvas,{invoke,fixedSize:{width:128,height:128}});
 let previewEnabled=false,previewRevision=null,previewLight='',previewJobs=[],previewMeta='',pauseUntil=0;
 const swatchColor=color=>`radial-gradient(ellipse at 30% 24%,rgba(255,255,255,.52),transparent 34%),radial-gradient(ellipse at 35% 30%,${color} 0%,${color} 38%,rgb(24,26,29) 91%)`;
 const paintThumb=id=>{const job=previewJobs.find(j=>j.id===id);if(!job)return;
  for(const card of items.querySelectorAll('[data-shelf-key]'))if(card.dataset.shelfKey===id){
   const ico=card.querySelector('.rw-material-swatch');if(!ico)continue;
   const url=thumbs.image(id);ico.classList.toggle('rw-material-swatch-native',!!url);const background=url?`center / cover no-repeat url("${url}")`:swatchColor(job.material.color);
   if(ico.dataset.thumbnailBackground!==background){ico.style.background=background;ico.dataset.thumbnailBackground=background;}
   const status=url?'Native material preview':!previewEnabled||!thumbnailRenderer.available||thumbs.status(id)==='failed'?'Native preview unavailable · color only':'Color only · native preview pending';
   if(card.title!==status)card.title=status;
  }
 };
 const thumbs=createMaterialThumbnailCache({render:job=>thumbnailRenderer.snapshot(job.material,job),onChange:paintThumb,
  // Low-priority idle window after a committed material/lighting change.
  delay:()=>Math.max(0,pauseUntil-Date.now())});
 function collectMaterialJobs(){
  const rev=materialRevision(),light=materialLighting(),lightKey=JSON.stringify(thumbnailLighting(light??{}));
  if(rev===null||rev!==previewRevision||lightKey!==previewLight){
   const materials=materialLibrary(),drafts=materialDrafts();previewRevision=rev;previewLight=lightKey;
   previewJobs=materials.map(m=>materialThumbnailJob(m,drafts,light));pauseUntil=Date.now()+160;
   const nextMeta=JSON.stringify(materials.map(({id,name,category})=>[id,name,category]));
   const changed=nextMeta!==previewMeta;previewMeta=nextMeta;return changed;
  }return false;
 }
 function refreshThumbs(){collectMaterialJobs();
  const ids=active()?.sourceId==='materials'&&prefs.expanded?[...items.querySelectorAll('[data-shelf-key]')].map(c=>c.dataset.shelfKey):[];
  thumbs.update(previewJobs,previewEnabled&&thumbnailRenderer.available?ids:[]);for(const id of ids)paintThumb(id);
 }
 function refreshMaterials(){const metadataChanged=collectMaterialJobs();
  if(metadataChanged&&active()?.sourceId==='materials')render();else refreshThumbs();
 }

 const save=()=>{try{localStorage.setItem(STORAGE_KEY,JSON.stringify(prefs))}catch{}};
 const maxHeight=()=>Math.max(125,Math.min(1600,root.parentElement.clientHeight*.78,root.parentElement.clientHeight-180));
 function layout(){const h=clamp(prefs.heightPx,125,maxHeight());root.classList.toggle('is-collapsed',!prefs.expanded);root.style.height=prefs.expanded?h+'px':'26px';const cfg=active();if(!cfg)return;
  const dims={S:[96,94],M:[128,119],L:[168,140],List:[185,44]}[cfg.view];const available=Math.max(40,items.clientHeight-14);const rows=Math.max(1,Math.floor((available+7)/(dims[1]+7)));items.style.setProperty('--shelf-rows',String(rows));items.style.setProperty('--shelf-card-width',dims[0]+'px');items.style.setProperty('--shelf-card-height',dims[1]+'px');}
 function switchTab(id){if(prefs.activeShelfId===id)return;const old=active();if(old)old.scrollLeft=items.scrollLeft;prefs.activeShelfId=id;query='';category='All';selectedKey=null;$('.rw-shelves-toolbar input').value='';render();save();}
 function render(){const a=active();root.classList.toggle('is-collapsed',!prefs.expanded);tabs.replaceChildren();
  for(const s of prefs.shelves){const b=document.createElement('button');b.className='rw-shelves-tab'+(s.id===a?.id?' active':'');b.textContent=s.title;b.setAttribute('role','tab');b.setAttribute('aria-selected',String(s.id===a?.id));b.addEventListener('click',()=>switchTab(s.id));tabs.appendChild(b)}
  const src=a&&registry.get(a.sourceId),all=src?src.list():[];$('.rw-shelves-label').classList.toggle('hidden',prefs.shelves.length>0);$('.rw-shelves-tabs [data-shelves-collapse]').title=prefs.expanded?'Collapse shelves':'Expand shelves';
  const categoriesSet=['All',...new Set(all.map(i=>i.category).filter(Boolean))];if(!categoriesSet.includes(category))category='All';categories.replaceChildren();
  if(categoriesSet.length>1){for(const c of categoriesSet){const b=document.createElement('button');b.textContent=c;b.className=c===category?'active':'';b.addEventListener('click',()=>{category=c;render()});categories.appendChild(b)}}
  const filtered=filterShelfItems(all,{query,category});$('.rw-shelves-toolbar [data-shelves-caption]').textContent=`${src?.title||'NO SHELF'} · ${filtered.length} items`;
  root.dataset.shelvesView=a?.view||'M';
  const viewBar=$('.rw-shelves-views');viewBar.replaceChildren();for(const v of ['S','M','L','List']){const b=document.createElement('button');b.textContent=v==='List'?'≡':v;b.className=a?.view===v?'active':'';b.title=`${v} cards`;b.setAttribute('aria-pressed',String(a?.view===v));b.disabled=!a;b.addEventListener('click',()=>{a.view=v;render();save()});viewBar.appendChild(b)}
  items.replaceChildren();if(!a){const empty=document.createElement('div');empty.className='rw-shelves-empty';empty.textContent='No shelves. Use + to add a source.';items.appendChild(empty)}
  else if(!src){items.textContent='Source unavailable';}
  else if(!filtered.length){const empty=document.createElement('div');empty.className='rw-shelves-empty';empty.textContent='No matching items';items.appendChild(empty)}
  else for(const item of filtered){const card=document.createElement('div');card.className='rw-shelves-item'+(selectedKey===item.key?' selected':'')+(item.available===false?' disabled':'');card.tabIndex=item.available===false?-1:0;card.setAttribute('role','option');card.setAttribute('aria-selected',String(selectedKey===item.key));card.dataset.shelfKey=item.key;
   const ico=document.createElement('div');ico.className='rw-shelves-icon';if(a.sourceId==='materials'){ico.classList.add('rw-material-swatch');ico.style.background=swatchColor(item.color);ico.setAttribute('aria-hidden','true');}else ico.innerHTML=svg(item.icon);const text=document.createElement('div');text.className='rw-shelves-card-label';const title=document.createElement('strong');title.textContent=item.label;const sub=document.createElement('small');sub.textContent=item.subtitle||item.reason||'';text.append(title,sub);
   const add=document.createElement('button');add.className='rw-shelves-place';if(a.sourceId==='materials')add.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 12l5 5 11-11" fill="none" stroke="currentColor" stroke-width="1.7"/></svg>';else add.textContent='+';add.title=item.available===false?(item.reason||'Unavailable'):(a.sourceId==='materials'?'Apply to selected objects':'Add to scene');add.setAttribute('aria-label',(a.sourceId==='materials'?'Apply ':'Add ')+item.label);add.disabled=item.available===false;add.addEventListener('click',e=>{e.stopPropagation();void place(item.key,a.sourceId)});
   card.append(ico,text,add);if(a.sourceId==='materials')card.addEventListener('dblclick',()=>onMaterialEdit?.(item.id));card.addEventListener('click',()=>{if(suppressClick){suppressClick=false;return;}selectedKey=item.key;items.querySelectorAll('.rw-shelves-item').forEach(c=>{c.classList.toggle('selected',c.dataset.shelfKey===selectedKey);c.setAttribute('aria-selected',String(c.dataset.shelfKey===selectedKey))});});card.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();void place(item.key,a.sourceId)}});
   card.addEventListener('pointerdown',e=>startDrag(e,card,item,a.sourceId));items.appendChild(card);
  }
  layout();if(a)items.scrollLeft=a.scrollLeft;refreshThumbs();
 }
 async function place(key,sourceId){try{await registry.place(sourceId,key);message?.('SHELVES · '+key)}catch(e){message?.('SHELF PLACE · '+String(e),true)}}
 // PointerEvent drag: starts only after threshold; no optimistic scene modification.
 function startDrag(e,card,item,sourceId){if(e.button!==0||e.target.closest('button')||item.available===false)return;
  const start=[e.clientX,e.clientY],id=e.pointerId;let moved=false,preview=null;card.setPointerCapture(id);
  const move=ev=>{if(ev.pointerId!==id)return;const distance=Math.hypot(ev.clientX-start[0],ev.clientY-start[1]);if(!moved&&distance<7)return;
   if(!moved){moved=true;preview=document.createElement('div');preview.className='rw-shelves-drag-preview';preview.textContent='+'+' '+item.label;document.body.appendChild(preview)}
   preview.style.left=(ev.clientX+13)+'px';preview.style.top=(ev.clientY+11)+'px';const target=document.elementFromPoint(ev.clientX,ev.clientY);preview.classList.toggle('invalid',!target?.closest('.viewport'));
  };
  const end=ev=>{card.removeEventListener('pointermove',move);card.removeEventListener('pointerup',end);card.removeEventListener('pointercancel',end);preview?.remove();if(moved){suppressClick=true;queueMicrotask(()=>{suppressClick=false});if(ev.type==='pointerup'&&document.elementFromPoint(ev.clientX,ev.clientY)?.closest('.viewport'))void place(item.key,sourceId);}};
  card.addEventListener('pointermove',move);card.addEventListener('pointerup',end);card.addEventListener('pointercancel',end);
 }
 const hideMenu=()=>{menu.classList.add('hidden');menuOpen=false};
 $('[data-shelves-add]').addEventListener('click',()=>{if(prefs.shelves.length>=16){message?.('SHELVES LIMIT · 16',true);return;}menu.replaceChildren();for(const src of registry.list()){const button=document.createElement('button');button.textContent=src.title;button.addEventListener('click',()=>{const id='shelf-'+Date.now()+'-'+Math.floor(Math.random()*10000);prefs.shelves.push({id,title:src.title,sourceId:src.id,view:'M',scrollLeft:0});prefs.shelves=prefs.shelves.slice(0,16);prefs.activeShelfId=id;prefs.expanded=true;hideMenu();render();save()});menu.appendChild(button)}menu.classList.toggle('hidden');menuOpen=!menu.classList.contains('hidden');});
 $('[data-shelves-collapse]').addEventListener('click',()=>{prefs.expanded=!prefs.expanded;hideMenu();render();save()});
 $('[data-shelves-remove]').addEventListener('click',()=>{const a=active();if(!a)return;if(performance.now()-removeArmed>4000){removeArmed=performance.now();message?.('REMOVE SHELF · press Remove again to confirm');return;}removeArmed=0;prefs.shelves=prefs.shelves.filter(s=>s.id!==a.id);prefs.activeShelfId=prefs.shelves[0]?.id||null;render();save()});
 $('[data-shelves-refresh]').addEventListener('click',()=>{render();thumbs.retry()});$('.rw-shelves-toolbar input').addEventListener('input',e=>{query=e.target.value;render()});
 items.addEventListener('scroll',()=>{const s=active();if(s){s.scrollLeft=items.scrollLeft;save()}},{passive:true});
 items.addEventListener('wheel',e=>{if(items.scrollWidth<=items.clientWidth)return;if(Math.abs(e.deltaY)>Math.abs(e.deltaX)){e.preventDefault();items.scrollLeft+=e.deltaY}},{passive:false});
 const grip=$('.rw-shelves-grip');grip.addEventListener('pointerdown',e=>{if(e.button!==0)return;const initial=prefs.heightPx,startY=e.clientY;grip.setPointerCapture(e.pointerId);
  const move=v=>{prefs.heightPx=clamp(initial+startY-v.clientY,125,maxHeight());layout()};const end=()=>{grip.removeEventListener('pointermove',move);grip.removeEventListener('pointerup',end);grip.removeEventListener('pointercancel',end);save()};grip.addEventListener('pointermove',move);grip.addEventListener('pointerup',end);grip.addEventListener('pointercancel',end);
 });grip.addEventListener('dblclick',()=>{prefs.heightPx=212;layout();save()});
 if(typeof ResizeObserver!=='undefined')new ResizeObserver(layout).observe(root.parentElement);
 render();
 return {setTypes(next){shapes=next||[];render()},refresh(){render()},refreshMaterials,enableMaterialPreview(){previewEnabled=true;refreshThumbs()},dispose(){thumbs.dispose();thumbnailRenderer.dispose()},selectSource(id){const match=prefs.shelves.find(s=>s.sourceId===id);if(match)switchTab(match.id)},isOpen(){return menuOpen},hide:hideMenu,registry, getPrefs:()=>structuredClone(prefs)};
}
