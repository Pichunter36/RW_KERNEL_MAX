import {MAX_MATERIAL_CONNECTIONS} from './material_source_limits.js';
// USS authoring DTO only. Native admission owns recipe/dependency/type authority.
// GENERATORS clean cutover: canonical scene codec; no Surface alias.
export const generatorNodeKey=id=>'generator/'+id;
export const GENERATOR_SOURCES_SCHEMA='rw.scene.generatorSources/1';
export const emptyGeneratorSources=()=>({schema:GENERATOR_SOURCES_SCHEMA,instances:[],connections:[]});
const exact=(v,ks)=>v&&typeof v==='object'&&!Array.isArray(v)&&Object.keys(v).length===ks.length&&ks.every(k=>Object.hasOwn(v,k));
const id=v=>typeof v==='string'&&/^[a-zA-Z][a-zA-Z0-9_.-]{0,63}$/.test(v);
const text=v=>typeof v==='string'&&!/[\x00-\x1f\x7f-\x9f]/.test(v);
const scalar=v=>typeof v==='number'&&Number.isFinite(v);
const value=v=>scalar(v)||typeof v==='boolean'||text(v)&&new TextEncoder().encode(v).length<=256||Array.isArray(v)&&((v.length>=1&&v.length<=4&&v.every(scalar))||(v.length>=2&&v.length<=64&&v.every(x=>exact(x,['position','color'])&&scalar(x.position)&&x.position>=0&&x.position<=1&&Array.isArray(x.color)&&x.color.length===3&&x.color.every(scalar))));
const uint=(v,max)=>Number.isInteger(v)&&v>=0&&v<=max;
export function validMappingTransform(m){return exact(m,['rotationDeg','offsetU','offsetV'])&&scalar(m.rotationDeg)&&Math.abs(m.rotationDeg)<=180&&[m.offsetU,m.offsetV].every(v=>scalar(v)&&Math.abs(v)<=1);}
export function generatorMapping(instance){return {transform:instance.mappingTransform??{rotationDeg:0,offsetU:instance.mappingOrigin==='uvOrigin'?0:.5,offsetV:instance.mappingOrigin==='uvOrigin'?0:.5},address:instance.mappingAddress??'source'};}
export function setGeneratorMapping(d,instanceId,transform,address){
 if(!d.instances.some(i=>i.id===instanceId)||!validMappingTransform(transform)||!['source','wrap','clamp','mirror'].includes(address))throw Error('USS_MAPPING_INVALID');
 return {...d,instances:d.instances.map(i=>{if(i.id!==instanceId)return i;const next={...i};
  const base=generatorMapping({...i,mappingTransform:undefined}).transform;
  if(base.rotationDeg===transform.rotationDeg&&base.offsetU===transform.offsetU&&base.offsetV===transform.offsetV)delete next.mappingTransform;else next.mappingTransform={...transform};
  if(address==='source')delete next.mappingAddress;else next.mappingAddress=address;
  return next;
 })};
}
const color=new Set(['base_color','geometry_normal','emission_color']);
const data=new Set(['base_metalness','specular_roughness','coat_weight']);
export function normalizeGeneratorSources(d,users,staticBindings=[]){
 if(!exact(d,['schema','instances','connections'])||d.schema!==GENERATOR_SOURCES_SCHEMA||!Array.isArray(d.instances)||!Array.isArray(d.connections)||d.instances.length>128||d.connections.length+staticBindings.length>MAX_MATERIAL_CONNECTIONS)throw Error('USS_SCENE_SOURCE_BUDGET');
 const ids=new Set(),occupied=new Set(staticBindings.map(b=>JSON.stringify([b.materialId,b.input])));
 for(const i of d.instances){
  if(!exact(i,['id','name','definition','overrides','seed','tileSizeMm','width','height',...(i&&Object.hasOwn(i,'mappingOrigin')?['mappingOrigin']:[]),...(i&&Object.hasOwn(i,'mappingTransform')?['mappingTransform']:[]),...(i&&Object.hasOwn(i,'mappingAddress')?['mappingAddress']:[])])||Object.hasOwn(i,'mappingOrigin')&&!['centered','uvOrigin'].includes(i.mappingOrigin)||typeof i.id!=='string'||!/^gi_[a-f0-9]{32}$/.test(i.id)||ids.has(i.id)||!text(i.name)||!i.name.trim()||[...i.name].length>160||!exact(i.definition,['kind','id','revision'])||!['system','project'].includes(i.definition.kind)||!id(i.definition.id)||i.definition.kind==='project'&&!/^graph_[a-f0-9]{32}$/.test(i.definition.id)||typeof i.definition.revision!=='string'||!/^[a-f0-9]{64}$/.test(i.definition.revision)||!i.overrides||typeof i.overrides!=='object'||Array.isArray(i.overrides)||Object.keys(i.overrides).length>128||!Object.entries(i.overrides).every(([k,v])=>id(k)&&value(v))||!uint(i.seed,4294967295)||!Array.isArray(i.tileSizeMm)||i.tileSizeMm.length!==2||!i.tileSizeMm.every(v=>scalar(v)&&v>=1&&v<=10000)||!uint(i.width,1024)||!i.width||!uint(i.height,1024)||!i.height)throw Error('USS_INSTANCE_INVALID');
  if(Object.hasOwn(i,'mappingTransform')&&!validMappingTransform(i.mappingTransform)||Object.hasOwn(i,'mappingAddress')&&!['wrap','clamp','mirror'].includes(i.mappingAddress))throw Error('USS_MAPPING_INVALID');
  ids.add(i.id);
 }
 for(const c of d.connections){
  if(!exact(c,['instanceId','outputId','materialId','input','channels'])||!ids.has(c.instanceId)||!users.has(c.materialId)||!c.materialId.startsWith('user:')||!id(c.outputId)||!(color.has(c.input)?c.channels==='rgb':data.has(c.input)&&['r','g','b'].includes(c.channels)))throw Error('USS_CONNECTION_INVALID_OR_OCCUPIED');
  const key=JSON.stringify([c.materialId,c.input]);if(occupied.has(key))throw Error('USS_CONNECTION_INVALID_OR_OCCUPIED');occupied.add(key);
 }
 return JSON.parse(JSON.stringify(d));
}
export function projectGeneratorSources(d,owners,inputs){
 if(!d)return null;
 const connections=d.connections.filter(c=>owners.has(c.materialId)&&inputs.includes(c.input));
 if(!connections.length)return null;
 const ids=new Set(connections.map(c=>c.instanceId));
 return {schema:GENERATOR_SOURCES_SCHEMA,instances:d.instances.filter(i=>ids.has(i.id)),connections};
}
// Build a candidate using only unambiguous canonical typed output roles.
// The native planner, not the catalog metadata, authorizes the result.
export function generatorInstanceFromRecipe(row,config,width,height){
 if((row.authoringSchema==='rw.texture.recipe/0.4'||row.recipeSchema==='rw.texture.recipe/0.4')&&Object.keys(config.overrides).some(key=>!row.parameters.some(p=>p.id===key&&p.visibility==='public')))throw Error('USS_OVERRIDE_NOT_PUBLIC');
 const definition=row.id.startsWith('custom_')?{kind:'project',id:row.recipeId,revision:row.revisionKey}:{kind:'system',id:row.id,revision:row.thumbnailIdentity};
 return {name:row.presentation?.name??row.id,definition,overrides:structuredClone(config.overrides),seed:config.seed,tileSizeMm:[...config.tile],width,height};
}
export function connectGenerator(d,row,config,materialId,instanceId,width,height){
 const instance={id:instanceId,...generatorInstanceFromRecipe(row,config,width,height)};
 const slots={baseColor:['base_color','rgb','srgb8.rgb'],color:['base_color','rgb','srgb8.rgb'],normalTS:['geometry_normal','rgb','normal8.rgb'],roughness:['specular_roughness','r','data8.r'],metalness:['base_metalness','r','data8.r'],coat:['coat_weight','r','data8.r'],emissionColor:['emission_color','rgb','srgb8.rgb']};
 const connections=[];for(const o of row.outputs){if(!Object.hasOwn(slots,o.semantic))continue;const [input,channels,encoding]=slots[o.semantic];if(o.encoding!==encoding)continue;if(connections.some(c=>c.input===input))throw Error('USS_AMBIGUOUS_OUTPUT_ROLE');connections.push({instanceId,outputId:o.id,materialId,input,channels});}
 if(!connections.length)throw Error('USS_NO_SUPPORTED_OUTPUTS');
 return {...d,instances:[...d.instances,instance],connections:[...d.connections,...connections]};
}
// Shared across every output and consumer of the same instance; does not
// change its generation identity. Centered is the default, no migration write.
export function setGeneratorMappingOrigin(d,instanceId,origin){
 if(!['centered','uvOrigin'].includes(origin)||!d.instances.some(i=>i.id===instanceId))throw Error('USS_MAPPING_ORIGIN_INVALID');
 return {...d,instances:d.instances.map(i=>{if(i.id!==instanceId)return i;const next={...i};delete next.mappingTransform;if(origin==='centered')delete next.mappingOrigin;else next.mappingOrigin=origin;return next;})};
}
export function detachGenerator(d,materialId,instanceId){
 const connections=d.connections.filter(c=>!(c.materialId===materialId&&c.instanceId===instanceId));
 if(connections.length===d.connections.length)throw Error('USS_CONNECTION_NOT_FOUND');
 return {...d,connections,instances:d.instances.filter(i=>i.id!==instanceId||connections.some(c=>c.instanceId===i.id))};
}

/** Change only the selected instance context; inherited defaults are represented
 * by absence from overrides. No synthetic texture or source revision change. */
export function configureGeneratorInstance(d,instanceId,{overrides,seed,tileSizeMm,resolution}){
 const old=d.instances.find(i=>i.id===instanceId);if(!old)throw Error('USS_INSTANCE_MISSING');
 if(!Array.isArray(tileSizeMm)||tileSizeMm.length!==2||!tileSizeMm.every(v=>Number.isFinite(v)&&v>=1&&v<=10000)||!Number.isInteger(resolution)||resolution<1||resolution>1024)throw Error('USS_INSTANCE_INVALID');
 const [x,y]=tileSizeMm,[width,height]=x>=y?[resolution,Math.max(1,Math.round(resolution*y/x))]:[Math.max(1,Math.round(resolution*x/y)),resolution];
 const sameTile=JSON.stringify(tileSizeMm)===JSON.stringify(old.tileSizeMm),sameResolution=resolution===Math.max(old.width,old.height);
 return {...d,instances:d.instances.map(i=>i.id===instanceId?{...i,overrides:structuredClone(overrides),seed,tileSizeMm:tileSizeMm.slice(),width:sameTile&&sameResolution?old.width:width,height:sameTile&&sameResolution?old.height:height}:i)};
}
export function sourceRevisionCandidate(d,definitionId,revision){
 if(!/^graph_[a-f0-9]{32}$/.test(definitionId)||!/^[a-f0-9]{64}$/.test(revision))throw Error('USS_DEFINITION_UPDATE_INVALID');
 let count=0;const instances=d.instances.map(i=>{if(i.definition.kind!=='project'||i.definition.id!==definitionId||i.definition.revision===revision)return i;count++;return {...i,definition:{...i.definition,revision}};});
 return {sources:{...d,instances},count};
}
export function assertExistingDefinitionsUnchanged(before,after){
 const old=new Map(before.instances.map(i=>[i.id,i.definition]));
 for(const i of after.instances){const d=old.get(i.id);if(d&&(d.kind!==i.definition.kind||d.id!==i.definition.id||d.revision!==i.definition.revision))throw Error('USS_DEFINITION_UPDATE_REQUIRES_PROPAGATION');}
}

/** Assignment replaces only matching material inputs. Other consumers and image
 * assets remain intact. The host derives this candidate from its own snapshot. */
export function assignGeneratorToMaterial(before,staticDrafts,incoming,materialId,users){
 const fresh=normalizeGeneratorSources(incoming,users,[]);
 if(fresh.instances.length!==1||!fresh.connections.length||fresh.connections.some(c=>c.materialId!==materialId||c.instanceId!==fresh.instances[0].id)||before.instances.some(i=>i.id===fresh.instances[0].id))throw Error('USS_ASSIGNMENT_INVALID');
 const slots=new Set(fresh.connections.map(c=>c.input));
 const replaced=c=>c.materialId===materialId&&slots.has(c.input);
 const remaining=before.connections.filter(c=>!replaced(c));
 const removedIds=new Set(before.connections.filter(replaced).map(c=>c.instanceId));
 const instances=before.instances.filter(i=>!removedIds.has(i.id)||remaining.some(c=>c.instanceId===i.id));
 const drafts={...staticDrafts,bindings:staticDrafts.bindings.filter(c=>!replaced(c))};
 const sources=normalizeGeneratorSources({...before,instances:[...instances,...fresh.instances],connections:[...remaining,...fresh.connections]},users,drafts.bindings);
 return {sources,drafts,replaced:before.connections.filter(replaced).length+staticDrafts.bindings.filter(replaced).length};
}
