import {describeObjectType} from './definition_catalog.js';
// Typed Shelf source adapters: UI-only; source providers own their data and revisions.
// No dependency on Scene, WebGL, Tauri, or RW_KERNEL internals.
export class ShelfSourceRegistry {
 #sources=new Map();
 register(source){if(!source?.id||typeof source.list!=='function'||typeof source.place!=='function')throw Error('SHELF_SOURCE_INVALID');if(this.#sources.has(source.id))throw Error('SHELF_SOURCE_DUPLICATE');this.#sources.set(source.id,source);return this;}
 get(id){return this.#sources.get(id)||null}
 list(){return [...this.#sources.values()]}
 resolve(sourceId,itemKey){const s=this.get(sourceId);if(!s)return {available:false,reason:'SOURCE_UNAVAILABLE'};
  const item=s.list().find(i=>i.key===itemKey);return item||{available:false,reason:'ITEM_UNAVAILABLE'};}
 async place(sourceId,itemKey){const source=this.get(sourceId);if(!source)throw Error('SOURCE_UNAVAILABLE');const item=this.resolve(sourceId,itemKey);if(item.available===false)throw Error(item.reason||'ITEM_UNAVAILABLE');return source.place(item);}
}
export function shapeItems(types){return types.map(t=>{const d=describeObjectType(t);return {key:t.typeId,label:t.label||t.name||t.typeId,subtitle:d.kind.toUpperCase()+' · '+t.providerId,available:t.available!==false,reason:t.available===false?'PROVIDER_UNAVAILABLE':null,typeId:t.typeId,icon:d.icon,category:d.category,tags:d.tags};});}
export function filterShelfItems(items,{query='',category='All'}={}){const q=String(query).trim().toLocaleLowerCase();return items.filter(i=>(category==='All'||i.category===category)&&(!q||[i.label,i.key,i.subtitle,...(i.tags||[])].some(v=>String(v).toLocaleLowerCase().includes(q))));}
