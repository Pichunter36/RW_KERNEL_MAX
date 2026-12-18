/** Reusable presentation-only operator browser. Registry/dispatch injected by workspace.
 * Never edits document, selects canvas nodes, requests native previews, or owns graph state. */
import {el,btn,note} from './property_controls.js';
import {bindGraphPaletteDrag,bindPaletteActivation} from '../../graph_ui/palette_gestures.js';
import {browserSearchRow} from './browser_chrome.js';
export const NODE_BROWSER_MODES=Object.freeze(['compact','detailed','visual']);
export function sanitizeNodeBrowserPreferences(raw,ids){
 const valid=Array.isArray(ids)?new Set(ids):ids;
 const filter=v=>Array.isArray(v)?[...new Set(v.filter(id=>typeof id==='string'&&valid.has(id)))].slice(0,64):[];
 return {mode:NODE_BROWSER_MODES.includes(raw?.mode)?raw.mode:'detailed',favorites:filter(raw?.favorites),recent:filter(raw?.recent).slice(0,12),collapsed:Array.isArray(raw?.collapsed)?[...new Set(raw.collapsed.filter(v=>typeof v==='string'&&v.length<=64))].slice(0,64):[],roadmap:raw?.roadmap===true};
}
export function createNodeBrowser({registry,categories,find,svg,availability,insert,dropPoint,storageKey,storage=typeof localStorage==='undefined'?null:localStorage}){
 const ids=new Set(registry.map(r=>r.id));let raw;try{raw=JSON.parse(storage?.getItem(storageKey)??'null');}catch{}
 const state=sanitizeNodeBrowserPreferences(raw,ids);let selected=null,filter='all',compatible=false,rememberedScroll=null,inserting=false;const drags=new Set();const cancelDrag=()=>{for(const stop of drags)stop();};
 const save=()=>{try{storage?.setItem(storageKey,JSON.stringify(state));}catch{}};
 const root=el('div','rw-node-browser'),search=el('input','rw-tg-search'),modes=el('div','rw-browser-view-modes'),tools=el('div','rw-browser-command-row rw-node-tools'),list=el('div','rw-mg-list rw-node-list'),footer=el('div','rw-node-footer'),summary=note('Choose a node or action.');
 search.type='search';search.placeholder='Find node…';search.setAttribute('aria-label','Find node');
 root.append(browserSearchRow(search,modes),tools,list,footer);footer.append(summary);
 function toggle(label,fn,icon,active){const b=btn(label,fn,false,icon);b.classList.toggle('active',active);b.setAttribute('aria-pressed',String(active));return b;}
 const entry=id=>registry.find(r=>r.id===id);
 const reason=r=>r.availability==='active'?availability(r):r.availability==='internal'?'Native building block only · graph authoring not enabled.':'Planned · no executable authoring contract.';
 function paintFooter(){const r=entry(selected);summary.textContent=r?`${r.name} · ${reason(r)||'Double-click or drag to graph.'}`:'Double-click or drag a node to the graph.';}
 async function activate(id,position=null){const r=entry(id);if(!r||reason(r)||inserting)return;inserting=true;try{if(await insert(r,position)!==true)return;state.recent=[id,...state.recent.filter(x=>x!==id)].slice(0,12);save();paintFooter();}finally{inserting=false;paint();}}
 function pick(id){selected=id;for(const b of list.querySelectorAll('[data-node-id]')){const active=b.dataset.nodeId===id;b.classList.toggle('active',active);b.setAttribute('aria-pressed',String(active));}paintFooter();paintTools();}
 function paintTools(){tools.replaceChildren(toggle('Favorites',()=>{filter=filter==='favorites'?'all':'favorites';paint();},'star',filter==='favorites'),toggle('Recent actions',()=>{filter=filter==='recent'?'all':'recent';paint();},'history',filter==='recent'),toggle('Available in current scene',()=>{compatible=!compatible;paint();},'filter',compatible),toggle('Show roadmap (reference only)',()=>{state.roadmap=!state.roadmap;save();paint();},'layers',state.roadmap));const fav=btn(selected&&state.favorites.includes(selected)?'Remove selected from favorites':'Favorite selected',()=>{if(!selected)return;state.favorites=state.favorites.includes(selected)?state.favorites.filter(x=>x!==selected):[selected,...state.favorites].slice(0,64);save();paint();},!selected,'pin');fav.classList.toggle('active',!!selected&&state.favorites.includes(selected));fav.setAttribute('aria-pressed',String(!!selected&&state.favorites.includes(selected)));tools.append(fav,btn('Collapse / expand categories',()=>{state.collapsed=state.collapsed.length?[]:[...categories];save();paint();},false,'chevron'));}
 function paint(){cancelDrag();drags.clear();const top=rememberedScroll??list.scrollTop;rememberedScroll=null;const focus=document.activeElement?.dataset?.nodeId;const rows=find(search.value,{roadmap:state.roadmap,allowed:compatible?r=>!reason(r):null,favorites:filter==='favorites'?state.favorites:null,recent:filter==='recent'?state.recent:null});if(!rows.some(r=>r.id===selected))selected=null;
  modes.replaceChildren(...[['compact','List','list'],['detailed','Detailed List','listDetails'],['visual','Visual Operators','grid']].map(([mode,label,icon])=>toggle(label,()=>{state.mode=mode;save();paint();},icon,state.mode===mode)));
  paintTools();list.replaceChildren();list.dataset.mode=state.mode;
  for(const category of categories){const members=rows.filter(r=>r.category===category);if(!members.length)continue;const expanded=!!search.value.trim()||!state.collapsed.includes(category);const head=btn('',()=>{state.collapsed=state.collapsed.includes(category)?state.collapsed.filter(c=>c!==category):[...state.collapsed,category];save();paint();});head.classList.add('rw-node-category');head.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${expanded?'M6 9L12 15L18 9':'M9 6L15 12L9 18'}"/></svg>`;head.append(el('span','',category.toUpperCase()+' · '+members.length));head.setAttribute('aria-expanded',String(expanded));list.append(head);if(!expanded)continue;
   const group=el('div','rw-mg-browser-group');list.append(group);
   for(const r of members){const why=reason(r);const card=btn('',null);card.classList.add('rw-node-card');card.dataset.nodeId=r.id;card.classList.toggle('active',selected===r.id);card.classList.toggle('rw-node-unavailable',!!why);card.setAttribute('aria-pressed',String(selected===r.id));card.setAttribute('aria-label',r.name+(why?' · '+why:''));card.title=r.description+(why?' · '+why:'');const icon=el('span','rw-node-glyph');icon.innerHTML=svg(r.id);const text=el('span','rw-node-text');text.append(el('span','rw-node-name',r.name));if(state.mode==='detailed')text.append(el('small','rw-node-description',r.description));if(why&&state.mode!=='compact')text.append(el('small','rw-node-status',r.availability==='active'?'Unavailable':r.availability==='internal'?'Native only':'Planned'));card.append(icon,text);card.draggable=false;bindPaletteActivation(card,{select:()=>pick(r.id),activate:()=>void activate(r.id)});if(!why&&dropPoint)drags.add(bindGraphPaletteDrag(card,{label:r.name,canStart:()=>!inserting&&!reason(r),dropPoint,onDrop:p=>void activate(r.id,p)}));group.append(card);}
  }
  if(!rows.length)list.append(note('No matching items.'));list.scrollTop=top;paintFooter();if(focus){const b=[...list.querySelectorAll('[data-node-id]')].find(n=>n.dataset.nodeId===focus);b?.focus({preventScroll:true});}
 }
 search.addEventListener('input',paint);paint();return {element:root,refresh:paint,cancelDrag,rememberScroll(){cancelDrag();rememberedScroll=list.scrollTop;}};
}

export {bindGraphPaletteDrag} from '../../graph_ui/palette_gestures.js';
