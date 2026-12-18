// R1: the sole editable catalog for Primitive metadata is
// engine/rw_kernel/src/primitive_definitions.json.
// This generator produces an offline-browser projection; native Rust reads the same JSON.
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const input=resolve(root,'engine/rw_kernel/src/primitive_definitions.json');
const output=resolve(root,'ui/primitive_registry.generated.js');
const doc=JSON.parse(readFileSync(input,'utf8'));
if(doc.schema!=='RW_PRIMITIVE_DEFINITION_REGISTRY_0.5'||!Array.isArray(doc.definitions))throw Error('R1_MANIFEST_SCHEMA');
const opIds=new Set(),typeIds=new Set();
for(const def of doc.definitions){
 if(opIds.has(def.operationId))throw Error('R1_DUPLICATE_OPERATION');opIds.add(def.operationId);
 if(!Array.isArray(def.fields)||!def.fields.length)throw Error('R1_MISSING_FIELDS');
 const fields=new Set();
 for(const field of def.fields){
  if(fields.has(field.id)||!Number.isFinite(field.initial)||!Number.isFinite(field.min)||!Number.isFinite(field.max)||field.min>field.initial||field.initial>field.max)throw Error('R1_INVALID_FIELD:'+def.operationId+'/'+field.id);
  fields.add(field.id);
  if(!['length','integer','angle'].includes(field.valueType))throw Error('R1_UNKNOWN_FIELD_TYPE');
  if(field.valueType==='integer'&&!Number.isInteger(field.initial))throw Error('R1_INTEGER_DEFAULT');
  if(field.direct && (field.direct.axis<0||field.direct.axis>2||!Array.isArray(field.direct.dimensionAxes)))throw Error('R1_INVALID_DIRECT');
 }
 for(const type of def.objectTypes){
  if(typeIds.has(type.typeId))throw Error('R1_DUPLICATE_OBJECT_TYPE');typeIds.add(type.typeId);
  if(!type.icon?.startsWith('primitive-'))throw Error('R1_ICON_MISSING:'+type.typeId);
  if(!Array.isArray(type.previewDimensions)||type.previewDimensions.length!==3)throw Error('R1_PREVIEW_DIMENSIONS_MISSING');
  for(const [id,value] of Object.entries(type.overrides||{}))if(!fields.has(id)||!Number.isFinite(value))throw Error('R1_PRESET_OVERRIDE_UNKNOWN:'+id);
 }
}
if(!doc.definitions.length||!typeIds.size)throw Error('R1_PRIMITIVE_REGISTRY_EMPTY');
const body=`// GENERATED FILE — do not edit. Source: engine/rw_kernel/src/primitive_definitions.json\n`+
`// Regenerate: node scripts/generate_primitive_registry.mjs\n`+
`export const PRIMITIVE_DEFINITIONS=Object.freeze(${JSON.stringify(doc.definitions,null,2)});\n`+
`export const PRIMITIVE_DEFINITION_BY_OPERATION=Object.freeze(Object.fromEntries(PRIMITIVE_DEFINITIONS.map(d=>[d.operationId,d])));\n`+
`export const PRIMITIVE_FIELDS=Object.freeze(Object.fromEntries(PRIMITIVE_DEFINITIONS.map(d=>[d.operationId,Object.freeze(d.fields.map(f=>Object.freeze({id:f.id,label:f.label,initial:f.initial,min:f.min,max:f.max,valueType:f.valueType,...(f.direct?{axis:f.direct.axis,extentFactor:f.direct.extentFactor,dimensionAxes:f.direct.dimensionAxes}:{direct:false})})))])));\n`+
`export const PRIMITIVE_OBJECT_TYPES=Object.freeze(PRIMITIVE_DEFINITIONS.flatMap(d=>d.objectTypes.map(t=>Object.freeze({...t,operationId:d.operationId}))));\n`+
`export const PRIMITIVE_OPERATION_BY_TYPE=Object.freeze(Object.fromEntries(PRIMITIVE_OBJECT_TYPES.map(t=>[t.typeId,t.operationId])));\n`+
`export const PRIMITIVE_ICON_BY_OPERATION=Object.freeze(Object.fromEntries(PRIMITIVE_DEFINITIONS.map(d=>[d.operationId,d.objectTypes[0].icon])));\n`+
`export const PRIMITIVE_TYPE_DETAILS=Object.freeze(Object.fromEntries(PRIMITIVE_OBJECT_TYPES.map(t=>[t.typeId,Object.freeze({kind:'primitive',icon:t.icon,category:'Primitives',tags:t.tags})])));\n`+
`export const PRIMITIVE_PREVIEW_TYPES=Object.freeze(PRIMITIVE_OBJECT_TYPES.map(t=>Object.freeze({typeId:t.typeId,providerId:'rw.provider.primitives',label:t.label,capabilities:['geometry.mesh','geometry.direct'],previewKind:t.previewKind,previewDimensions:t.previewDimensions})));\n`+
`export const PRIMITIVE_PREVIEW_OPERATIONS=Object.freeze(PRIMITIVE_DEFINITIONS.map(d=>Object.freeze({operationId:d.operationId,providerId:'rw.provider.operations.primitives',label:d.label,category:'Primitive',inputs:[],outputs:[{id:'geometry',typeId:'rw.data.geometry.source'}],available:true,parameters:[...d.fields.map(f=>({id:f.id,label:f.label+' · '+(f.valueType==='integer'?'count':f.valueType==='angle'?'°':'mm'),kind:'number',defaultValue:f.initial,min:f.min,max:f.max,valueType:f.valueType})),...(d.extraParameters||[]).map(p=>({id:p.id,label:p.label,kind:p.kind,defaultValue:p.defaultValue}))]})));\n`;
if(process.argv.includes('--check')){
 if(readFileSync(output,'utf8')!==body)throw Error('R1_GENERATED_REGISTRY_OUT_OF_DATE');
 console.log('[PASS] R1 generated primitive registry matches native manifest');
}else{writeFileSync(output,body);console.log(`[GENERATED] ${doc.definitions.length} Primitive operations / ${typeIds.size} Create types`);}
