import {PRIMITIVE_TYPE_DETAILS} from './primitive_registry.generated.js';
// RW_KERNEL_MAX 0.5: one semantic Definition Catalog projection across CREATE, ADD and Shelf.
// Operation providers own executable operations; object providers own scene creation.
// Presets/Workpieces are configured recipes, never new mesh algorithms.
const BUILTIN=Object.freeze({
 ...PRIMITIVE_TYPE_DETAILS,
 'rw.geometry.extruded_panel':{kind:'workpiece',icon:'view-3d',category:'Workpieces',tags:['panel','extrude']},
 'rw.geometry.swept_handle':{kind:'workpiece',icon:'draw-path',category:'Workpieces',tags:['handle','sweep']},
 'rw.geometry.revolved_profile':{kind:'workpiece',icon:'view-3d',category:'Workpieces',tags:['revolve','profile']},
 'rw.scene.group':{kind:'scene',icon:'view-split',category:'Scene',tags:['group']}
});
const TYPES=Object.freeze(new Set(['primitive','source','operator','source-preset','workpiece','scene']));
export function describeObjectType(type){
 const entry=BUILTIN[type.typeId]||{kind:'scene',icon:'view-3d',category:'Other',tags:[]};
 return {definitionId:'type:'+type.typeId,kind:entry.kind,label:type.label||type.typeId,
  typeId:type.typeId,providerId:type.providerId,category:entry.category,icon:entry.icon,tags:[...entry.tags],available:type.available!==false};
}
export function describeOperation(op){
 return {definitionId:'operation:'+op.operationId,kind:op.category==='Primitive'?'primitive':op.category==='Source'?'source':'operator',
  label:op.label,operationId:op.operationId,providerId:op.providerId,category:op.category,
  available:op.available!==false};
}
export function buildDefinitionCatalog({types=[],operations=[]}={}){
 const entries=[...types.map(describeObjectType),...operations.map(describeOperation)];
 const ids=new Set();for(const item of entries){
  if(!TYPES.has(item.kind)||ids.has(item.definitionId))throw Error('DEFINITION_DUPLICATE_OR_UNKNOWN_KIND');ids.add(item.definitionId);
 }
 return Object.freeze(entries);
}
export function createEntries(catalog){return catalog.filter(d=>d.definitionId.startsWith('type:')&&d.available);}
export function constructionEntries(catalog){return catalog.filter(d=>d.definitionId.startsWith('operation:')&&d.available);}
export function shelfEntries(catalog){return catalog.filter(d=>d.definitionId.startsWith('type:')&&(d.kind==='workpiece'||d.kind==='primitive')); }
