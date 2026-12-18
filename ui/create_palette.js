import {PRIMITIVE_PREVIEW_TYPES} from './primitive_registry.generated.js';
// RW_KERNEL_MAX 0.5 / CREATE — catalog projection, not a second Geometry Provider.
import {describeObjectType} from './definition_catalog.js';
import {toolbarIcon} from './toolbar_icons.js';
const TABS=[
 {id:'Primitives',label:'PRIMITIVES'},
 {id:'Workpieces',label:'WORKPIECES'},
 {id:'Scene',label:'SCENE'},
 {id:'Other',label:'OTHER'}
];
let currentTab='Primitives';
export const PREVIEW_TYPES=[
 ...PRIMITIVE_PREVIEW_TYPES,
 {typeId:'rw.geometry.swept_handle',providerId:'rw.provider.profiles',label:'Parametric Door Handle',capabilities:['geometry.mesh','geometry.profile'],previewKind:'sweep2d',previewDimensions:[134,14,59]},
 {typeId:'rw.geometry.revolved_profile',providerId:'rw.provider.profiles',label:'Revolved Profile',capabilities:['geometry.mesh','geometry.profile'],previewKind:'revolve',previewDimensions:[24,24,60]},
 {typeId:'rw.scene.group',providerId:'rw.provider.scene',label:'Group',capabilities:['hierarchy'],previewKind:'group',previewDimensions:null}
];
// Tabs are views of the existing Definition Catalog, not new operation kinds.
export function mountCreatePalette(element,descriptors){
 const list=descriptors.filter(t=>t.available!==false).map(t=>({...t,...describeObjectType(t)}));
 const populated=TABS.filter(t=>list.some(v=>v.category===t.id));
 if(!populated.some(t=>t.id===currentTab))currentTab=populated[0]?.id||'Primitives';
 element.replaceChildren();
 const tabs=document.createElement('div');tabs.className='rw-create-tabs';tabs.setAttribute('role','tablist');tabs.setAttribute('aria-label','Create categories');
 const cards=document.createElement('div');cards.className='rw-create-items';
 const render=()=>{
  cards.replaceChildren();
  for(const category of TABS){const b=tabs.querySelector(`[data-create-tab="${category.id}"]`);
   if(b){const active=currentTab===category.id;b.classList.toggle('is-active',active);b.setAttribute('aria-selected',String(active));b.tabIndex=active?0:-1;}}
  for(const entry of list.filter(t=>t.category===currentTab)){
   const b=document.createElement('button');b.type='button';b.className='rw-create-entry';b.dataset.command='object.create';b.dataset.typeId=entry.typeId;
   b.title='Create '+entry.label;b.setAttribute('aria-label','Create '+entry.label);
   b.innerHTML=toolbarIcon(entry.icon);
   const name=document.createElement('span');name.textContent=entry.label;b.append(name);cards.append(b);
  }
 };
 for(const tab of populated){const b=document.createElement('button');b.type='button';b.className='rw-create-tab';b.dataset.createTab=tab.id;
  b.setAttribute('role','tab');b.textContent=tab.label;
  b.addEventListener('click',()=>{currentTab=tab.id;render()});tabs.append(b);}
 tabs.addEventListener('keydown',e=>{if(!['ArrowLeft','ArrowRight','Home','End'].includes(e.key))return;
  const names=populated.map(x=>x.id);let i=names.indexOf(currentTab);
  if(e.key==='Home')i=0;else if(e.key==='End')i=names.length-1;
  else i=(i+(e.key==='ArrowRight'?1:-1)+names.length)%names.length;
  currentTab=names[i];render();tabs.querySelector(`[data-create-tab="${currentTab}"]`)?.focus();e.preventDefault();});
 element.append(tabs,cards);render();
}
