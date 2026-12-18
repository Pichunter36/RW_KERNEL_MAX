/** Scene-owned catalog metadata. Never part of the execution packet. */
export const MATERIAL_CATALOG_SCHEMA='rw.scene.materialCatalog/1';
export const emptyMaterialCatalog=()=>({schema:MATERIAL_CATALOG_SCHEMA,folders:[],entries:[]});
const fail=()=>{throw Error('MATERIAL_CATALOG_INVALID');};
const exact=(v,keys)=>v&&typeof v==='object'&&!Array.isArray(v)&&Object.keys(v).length===keys.length&&keys.every(k=>Object.hasOwn(v,k));
const text=(v,max,empty=false)=>typeof v==='string'&&[...v].length<=max&&(empty||v.length>0)&&v===v.trim()&&!/[\x00-\x1f\x7f]/.test(v)&&!/[\uD800-\uDFFF]/u.test(v);
const folderId=v=>typeof v==='string'&&/^mf_[0-9a-f]{32}$/.test(v);
const cmp=(a,b)=>a<b?-1:a>b?1:0;
export const hasMaterialCatalog=c=>c.folders.length>0||c.entries.length>0;
export function normalizeMaterialCatalog(value,users){
 if(!exact(value,['schema','folders','entries'])||value.schema!==MATERIAL_CATALOG_SCHEMA||!Array.isArray(value.folders)||value.folders.length>128||!Array.isArray(value.entries)||value.entries.length>128)fail();
 const folders=new Map(),siblings=new Set();
 for(const row of value.folders){if(!exact(row,['id','parentId','name'])||!folderId(row.id)||row.parentId!==null&&!folderId(row.parentId)||!text(row.name,64)||/[\\/]/.test(row.name)||row.name==='.'||row.name==='..'||folders.has(row.id))fail();const key=JSON.stringify([row.parentId,row.name]);if(siblings.has(key))fail();siblings.add(key);folders.set(row.id,{id:row.id,parentId:row.parentId,name:row.name});}
 for(const f of folders.values()){let id=f.id;const seen=new Set();while(id!==null){if(!folders.has(id)||seen.has(id)||seen.size>=8)fail();seen.add(id);id=folders.get(id).parentId;}}
 const entries=new Map();for(const e of value.entries){if(!exact(e,['materialId','folderId','tags','description'])||!users.has(e.materialId)||entries.has(e.materialId)||e.folderId!==null&&!folders.has(e.folderId)||!Array.isArray(e.tags)||e.tags.length>12||!e.tags.every(t=>text(t,32))||new Set(e.tags).size!==e.tags.length||!text(e.description,256,true)||e.folderId===null&&!e.tags.length&&!e.description)fail();entries.set(e.materialId,{materialId:e.materialId,folderId:e.folderId,tags:[...e.tags].sort(cmp),description:e.description});}
 return {schema:MATERIAL_CATALOG_SCHEMA,folders:[...folders.values()].sort((a,b)=>cmp(a.id,b.id)),entries:[...entries.values()].sort((a,b)=>cmp(a.materialId,b.materialId))};
}
export function materialCatalogEntry(c,id){return c.entries.find(e=>e.materialId===id)??{materialId:id,folderId:null,tags:[],description:''};}
export function pruneMaterialCatalog(c,users){return normalizeMaterialCatalog({...c,entries:c.entries.filter(e=>users.has(e.materialId))},users);}
export function copyMaterialCatalogEntry(c,sourceId,id,users){const e=materialCatalogEntry(c,sourceId);return e.folderId!==null||e.tags.length||e.description?normalizeMaterialCatalog({...c,entries:[...c.entries,{...e,materialId:id}]},users):normalizeMaterialCatalog(c,users);}
const newFolderId=()=> 'mf_'+Array.from(globalThis.crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,'0')).join('');
export function editMaterialCatalog(c,users,action,{allocateId=newFolderId}={}){
 const n=normalizeMaterialCatalog(c,users);const folders=n.folders,entries=n.entries;
 const find=id=>folders.find(f=>f.id===id)??fail();
 switch(action?.kind){
 case 'createFolder':{if(!exact(action,['kind','parentId','name']))fail();const id=allocateId();if(folders.some(f=>f.id===id))fail();folders.push({id,parentId:action.parentId,name:action.name});break;}
 case 'renameFolder':if(!exact(action,['kind','id','name']))fail();find(action.id).name=action.name;break;
 case 'moveFolder':if(!exact(action,['kind','id','parentId']))fail();find(action.id).parentId=action.parentId;break;
 case 'deleteFolder':{if(!exact(action,['kind','id']))fail();find(action.id);if(folders.some(f=>f.parentId===action.id)||entries.some(e=>e.folderId===action.id))throw Error('MATERIAL_CATALOG_FOLDER_NOT_EMPTY');n.folders=folders.filter(f=>f.id!==action.id);break;}
 case 'organizeMaterial':{if(!exact(action,['kind','materialId','folderId','tags','description'])||!users.has(action.materialId)||action.folderId!==null&&!folders.some(f=>f.id===action.folderId)||!Array.isArray(action.tags))fail();n.entries=entries.filter(e=>e.materialId!==action.materialId);const {kind,...entry}=action;if(entry.folderId!==null||entry.tags.length||entry.description!=='' )n.entries.push(entry);break;}
 default:fail();
 }
 return normalizeMaterialCatalog(n,users);
}
export function materialFolderPaths(c){const byId=new Map(c.folders.map(f=>[f.id,f]));const path=f=>f.parentId===null?f.name:path(byId.get(f.parentId))+' / '+f.name;return c.folders.map(f=>({...f,path:path(f)})).sort((a,b)=>cmp(a.path,b.path)||cmp(a.id,b.id));}
export function materialMatchesCatalog(m,c,query,folder='all'){
 const e=materialCatalogEntry(c,m.id),path=materialFolderPaths(c).find(f=>f.id===e.folderId)?.path??'';
 return (folder==='all'||e.folderId===folder)&&[m.name,path,...e.tags,e.description].join(' ').toLowerCase().includes(query.trim().toLowerCase());
}
