import {canonicalCarrier,assertCanonicalCarrier,surfaceFromCarrierInput,patchSurface,surfaceDefinition} from "./material_definition.js";
import {normalizeOpticalProfile,validateOpticalMaterial} from "./material_optical_profile.js";
import {hasComposition,emptyComposition,normalizeComposition,removeCompositionMaterial,duplicateCompositionMaterial,isCompositionMaterial} from './material_composition.js';
import {emptyMaterialCatalog,normalizeMaterialCatalog,hasMaterialCatalog,editMaterialCatalog,pruneMaterialCatalog,copyMaterialCatalogEntry} from './scene_material_catalog.js';
import {emptyGraphPresentation,graphPresentationDomain,normalizeGraphPresentation,pruneGraphPresentation,hasGraphPresentation,editGraphPresentation} from './material_graph_presentation.js';
import {emptyGeneratorSources,normalizeGeneratorSources} from './scene_generator_sources.js';
/** RW_KERNEL_MAX 0.6 Preview Appearance: disposable viewer data, never RW_SURFACE identity.
 * Built-in materials are immutable; user-defined variants are stored separately.
 * The authoritative RW_KERNEL geometry/document and MESH/GLB data never depend on this module.
 */
import {sceneSetState,sceneSetKeys,validTextureName,validTextureFolder,sameTextureAsset,emptyTextureDrafts,normalizeTextureDrafts,replaceDraft,replaceTextureSource,forkTextureForMaterial,resolveLogicalTextureAsset,pruneDrafts,setMappingMembership,setMappingRepeat,setMappingRepeatAxes,withRepeatAxes,setValueTransform,setNormalStrength,setUvTransform,setAddressMode} from './material_texture_drafts.js';
import {BUILTIN_MATERIAL_CATALOG} from './material_catalog.generated.js';
export const BUILTIN_PREVIEW_MATERIALS=BUILTIN_MATERIAL_CATALOG;
export const DEFAULT_PREVIEW_MATERIAL_ID='builtin:default-neutral';
export const PREVIEW_USER_MATERIALS_KEY='rw.kernel.max.preview.materials.v1';
const PREVIEW_CATALOG_KEY='rw.kernel.max.preview.materialCatalog.v1';
const finite=(v,min,max,fallback)=>typeof v==='number'&&Number.isFinite(v)?Math.max(min,Math.min(max,v)):fallback;
export function normalizePreviewMaterial(input){
 if(!input||typeof input!=='object')throw Error('PREVIEW_MATERIAL_INVALID');
 const color=/^#[0-9a-f]{6}$/i.test(input.color)?input.color.toLowerCase():'#b9bdc1';
 const emissionStrength=finite(input.emissionStrength,0,16,0);
 const id=String(input.id||'');
 if(!/^(builtin:[a-z0-9-]+|user:[a-z0-9-]+)$/.test(id))throw Error('PREVIEW_MATERIAL_ID_INVALID');
 const material={id,name:String(input.name||'Material').trim().slice(0,64)||'Material',category:String(input.category||(id.startsWith('user:')?'Scene':'Other')).slice(0,32),color,
  metallic:finite(input.metallic,0,1,0),roughness:finite(input.roughness,.04,1,.45),clearcoat:finite(input.clearcoat,0,1,0),
  ...(emissionStrength>0?{emissionStrength}:{}),
  ...(/^#[0-9a-f]{6}$/i.test(input.emissionColor)?{emissionColor:input.emissionColor.toLowerCase()}:{}),...(input.opticalProfile!=null?{opticalProfile:normalizeOpticalProfile(input.opticalProfile)}:{})};if(input.surface)return canonicalCarrier({...material,surface:surfaceDefinition(input.surface)});validateOpticalMaterial(material);return material;
}
// All new ordinary authoring uses one sparse Surface. Historical native test
// DTOs still have an explicit compatibility boundary, not a second UI path.
export function newMaterialDefinition(input){
 if(input.surface||(!input.opticalProfile&&!(input.emissionStrength>0)&&input.emissionColor==null))return {...input,surface:input.surface??surfaceFromCarrierInput(input)};
 if(input.opticalProfile?.contract==='rw.pbr.surface/2')return {...input,surface:surfaceDefinition(input.opticalProfile)};
 return input;
}
export function editMaterialDefinition(current,change){
 const merged={...current,...change};
 if(Object.hasOwn(change,'surface'))return {...merged,surface:surfaceDefinition(change.surface),opticalProfile:null,metallic:0,clearcoat:0,emissionStrength:0,emissionColor:null};
 if(Object.hasOwn(change,'opticalProfile')){
  // Old internal candidate/diagnostic calls, not visible authoring options.
  delete merged.surface;
  if(change.opticalProfile?.contract==='rw.pbr.surface/2'){merged.surface=surfaceDefinition(change.opticalProfile);merged.opticalProfile=null;merged.metallic=0;merged.clearcoat=0;merged.emissionStrength=0;merged.emissionColor=null;}
  return merged;
 }
 if(current.surface){
  // Legacy emission controls have no physical unit conversion. Retain the
  // historical engineering DTO only for old internal commands until II-B.
  if(Object.hasOwn(change,'emissionStrength')||Object.hasOwn(change,'emissionColor')){delete merged.surface;return merged;}
  merged.surface=patchSurface(current.surface,change);merged.opticalProfile=null;merged.metallic=0;merged.clearcoat=0;
 }
 return merged;
}
export function hexToLinear(color){const source=/^#[0-9a-f]{6}$/i.test(color)?color:'#b9bdc1';return [1,3,5].map(i=>{const s=parseInt(source.slice(i,i+2),16)/255;return s<=.04045?s/12.92:((s+.055)/1.055)**2.4});}
export function createPreviewMaterialStore(storage=null){
 const read=(key)=>{try{return JSON.parse(storage?.getItem(key)||'null')}catch{return null}};
 let user=[];for(const item of (Array.isArray(read(PREVIEW_USER_MATERIALS_KEY))?read(PREVIEW_USER_MATERIALS_KEY):[]).slice(0,128)){
  try{const m=normalizePreviewMaterial(item);if(m.id.startsWith('user:')&&!user.some(v=>v.id===m.id))user.push(m)}catch{}
 }
 const assignments=new Map(); // View-layer state; Pilot persists it through a separate project envelope.
 let appearanceRevision=0,textureDrafts=emptyTextureDrafts(),generatorSources=emptyGeneratorSources(),presentation=emptyGraphPresentation(),catalog=emptyMaterialCatalog(),composition=emptyComposition();
 const layoutDomain=()=>graphPresentationDomain({userMaterials:user,textureDrafts,generatorSources:generatorSources,materialComposition:composition},BUILTIN_PREVIEW_MATERIALS);
 const userIds=()=>new Set(user.map(m=>m.id));
 const checkComposition=(nextSources=generatorSources,nextDrafts=textureDrafts)=>normalizeComposition(composition,{userMaterials:user,assignments:[...assignments].map(([objectId,materialId])=>({objectId,materialId})),generatorSources:nextSources,textureDrafts:nextDrafts});
 const assertOrdinary=id=>{if(isCompositionMaterial(composition,id))throw Error('MAT_GRAPH_EDIT_IN_MATERIAL_GRAPH');};
 // Only the existing standalone preview preference cache. Managed documents never use it.
 try{const saved=read(PREVIEW_CATALOG_KEY);if(saved)catalog=normalizeMaterialCatalog(saved,userIds());}catch{}
 let projectManaged=false;
 const touched=()=>{presentation=pruneGraphPresentation(presentation,layoutDomain());appearanceRevision++};
 const save=(key,data)=>{if(projectManaged)return;try{storage?.setItem(key,JSON.stringify(data))}catch{}};
 const saveCatalog=()=>save(PREVIEW_CATALOG_KEY,catalog);
 return {
  list(){return [...BUILTIN_PREVIEW_MATERIALS,...user].map(m=>structuredClone(m))},
  resolve(id){return structuredClone([...BUILTIN_PREVIEW_MATERIALS,...user].find(m=>m.id===id)||null)},
  createUser(source,{folderId=undefined}={}){if(user.length>=128)throw Error('PROJECT_MATERIALS_INVALID');const seed=normalizePreviewMaterial({...newMaterialDefinition(source),id:'user:mat-'+Array.from(globalThis.crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,'0')).join(''),category:'Scene'});
   if(user.some(m=>m.id===seed.id))throw Error('MATERIAL_ID_COLLISION');
   const nextUser=[...user,seed];
   const copied=textureDrafts.bindings.filter(b=>b.materialId===source.id).map(b=>({...b,materialId:seed.id}));
   const nextDrafts=normalizeTextureDrafts({...textureDrafts,assets:textureDrafts.assets,bindings:[...textureDrafts.bindings,...copied]},new Set(nextUser.map(m=>m.id)));
   const nextSources=normalizeGeneratorSources({...generatorSources,connections:[...generatorSources.connections,...generatorSources.connections.filter(c=>c.materialId===source.id).map(c=>({...c,materialId:seed.id}))]},new Set(nextUser.map(m=>m.id)),nextDrafts.bindings);
   let nextCatalog=copyMaterialCatalogEntry(catalog,source.id,seed.id,new Set(nextUser.map(m=>m.id)));
   if(folderId!==undefined){const e=nextCatalog.entries.find(e=>e.materialId===seed.id);nextCatalog=editMaterialCatalog(nextCatalog,new Set(nextUser.map(m=>m.id)),{kind:'organizeMaterial',materialId:seed.id,folderId,tags:e?.tags??[],description:e?.description??''});}
   const nextComposition=duplicateCompositionMaterial(composition,source.id,seed.id);normalizeComposition(nextComposition,{userMaterials:nextUser,textureDrafts:nextDrafts,generatorSources:nextSources,assignments:[...assignments].map(([objectId,materialId])=>({objectId,materialId}))});
   composition=nextComposition;catalog=nextCatalog;user=nextUser;textureDrafts=nextDrafts;generatorSources=nextSources;save(PREVIEW_USER_MATERIALS_KEY,user);saveCatalog();touched();return structuredClone(seed)},
  editUser(id,change){const current=user.find(m=>m.id===id);if(!current)throw Error('PREVIEW_BUILTIN_IMMUTABLE');const next=normalizePreviewMaterial({...editMaterialDefinition(current,change),id,category:current.category});
   const nextUser=user.map(m=>m.id===id?next:m);normalizeComposition(composition,{userMaterials:nextUser,textureDrafts,generatorSources});user=nextUser;save(PREVIEW_USER_MATERIALS_KEY,user);touched();return structuredClone(next)},
  removeUser(id){if(!user.some(m=>m.id===id))return false;const nextComposition=removeCompositionMaterial(composition,id);composition=nextComposition;user=user.filter(m=>m.id!==id);catalog=pruneMaterialCatalog(catalog,userIds());textureDrafts=pruneDrafts(textureDrafts,userIds());generatorSources={...generatorSources,connections:generatorSources.connections.filter(c=>c.materialId!==id)};save(PREVIEW_USER_MATERIALS_KEY,user);saveCatalog();for(const [objectId,matId] of assignments)if(matId===id)assignments.delete(objectId);touched();return true},
  assign(ids,materialId){if(isCompositionMaterial(composition,materialId))throw Error('MAT_GRAPH_DRAFT_NOT_ASSIGNABLE');if(!this.resolve(materialId))throw Error('PREVIEW_MATERIAL_UNKNOWN');for(const id of ids)if(typeof id==='string'&&id&&assignments.get(id)!==materialId){assignments.set(id,materialId);touched()}},
  unassign(ids){for(const id of ids)if(assignments.delete(id))touched()},
  materialFor(objectId){return this.resolve(assignments.get(objectId)||DEFAULT_PREVIEW_MATERIAL_ID)},
  assignedId(objectId){return assignments.get(objectId)||DEFAULT_PREVIEW_MATERIAL_ID},
  prune(objects){const valid=new Set(objects.map(o=>o.id));for(const id of assignments.keys())if(!valid.has(id)){assignments.delete(id);touched()}},
  getAssignments(){return new Map(assignments)},
  materialComposition(){return structuredClone(composition)},
  generatorSources(){return JSON.parse(JSON.stringify(generatorSources))},
  sourceDrafts(){const surfaceProject={userMaterials:user.map(m=>structuredClone(m)),assignments:[...assignments].map(([objectId,materialId])=>({objectId,materialId})),textureDrafts:this.textureDrafts(),generatorSources:this.generatorSources(),...(hasComposition(composition)?{materialComposition:this.materialComposition()}: {})};return {...this.textureDrafts(),surfaceProject,...(hasComposition(composition)?{materialComposition:surfaceProject.materialComposition,compositionProject:surfaceProject}:{}),...(generatorSources.instances.length?{generatorSources:this.generatorSources()}:{} )}},
  commitSourceAssignment(candidate,drafts){const nextDrafts=normalizeTextureDrafts(drafts,userIds());const nextSources=normalizeGeneratorSources(candidate,userIds(),nextDrafts.bindings);checkComposition(nextSources,nextDrafts);textureDrafts=nextDrafts;generatorSources=nextSources;touched();},
  commitGeneratorSources(candidate){const next=normalizeGeneratorSources(candidate,userIds(),textureDrafts.bindings);checkComposition(next);if(JSON.stringify(next)!==JSON.stringify(generatorSources)){generatorSources=next;touched();}},
  textureDrafts(){return JSON.parse(JSON.stringify(textureDrafts))},
  importTextureAsset(asset){if(textureDrafts.assets.some(a=>a.id===asset.id))return;textureDrafts=normalizeTextureDrafts({...textureDrafts,assets:[...textureDrafts.assets,asset],bindings:textureDrafts.bindings},userIds());touched();},
  forkTextureForMaterial(assetId,materialId){textureDrafts=forkTextureForMaterial(textureDrafts,assetId,materialId,userIds());touched();},
  commitLibraryDrafts(candidate){const next=normalizeTextureDrafts(candidate,userIds());normalizeGeneratorSources(generatorSources,userIds(),next.bindings);checkComposition(generatorSources,next);if(!sameTextureAsset(next,textureDrafts)){textureDrafts=next;touched();}},
  replaceTextureSource(assetId,receipt){textureDrafts=replaceTextureSource(textureDrafts,assetId,receipt,userIds());touched();},
  addSceneTextureSet(key){const next=sceneSetKeys(textureDrafts);if(next.includes(key))return;textureDrafts=normalizeTextureDrafts(sceneSetState(textureDrafts,[...next,key]),userIds());touched();},
  deleteSceneTextureSet(key){if(!sceneSetKeys(textureDrafts).includes(key))throw Error('MATERIAL_TEXTURE_SET_NOT_FOUND');textureDrafts=normalizeTextureDrafts(sceneSetState(textureDrafts,sceneSetKeys(textureDrafts).filter(k=>k!==key)),userIds());touched();},
  editTexturePresentation(assetId,changes){const a=textureDrafts.assets.find(a=>a.id===assetId);if(!a?.workspaceSource||!changes||Object.keys(changes).length!==1)throw Error('MATERIAL_TEXTURE_NOT_FOUND');const {displayName,folderId}=changes;if(Object.hasOwn(changes,'displayName')?!validTextureName(displayName):!Object.hasOwn(changes,'folderId')||!validTextureFolder(folderId))throw Error('MATERIAL_TEXTURE_PRESENTATION_INVALID');const next={...a,...changes};if(next.folderId===null)delete next.folderId;textureDrafts=normalizeTextureDrafts({...textureDrafts,assets:textureDrafts.assets.map(x=>x.id===assetId?next:x)},userIds());touched();},
  deleteLogicalTexture(assetId,{removeBindings=false,materialId=null}={}){const a=textureDrafts.assets.find(x=>x.id===assetId);if(!a)throw Error('MATERIAL_TEXTURE_NOT_FOUND');const uses=textureDrafts.bindings.filter(b=>b.assetId===assetId);if(materialId!==null){if(!userIds().has(materialId)||!uses.some(b=>b.materialId===materialId))throw Error('MATERIAL_TEXTURE_NOT_ASSIGNED');textureDrafts=normalizeTextureDrafts({...textureDrafts,bindings:textureDrafts.bindings.filter(b=>!(b.assetId===assetId&&b.materialId===materialId))},userIds());}else{if(uses.length&&!removeBindings)throw Error('MATERIAL_TEXTURE_IN_USE');textureDrafts=normalizeTextureDrafts({...textureDrafts,assets:textureDrafts.assets.filter(x=>x.id!==assetId),bindings:textureDrafts.bindings.filter(b=>b.assetId!==assetId)},userIds());}touched();},
  deleteTextureAsset(assetId){if(!textureDrafts.assets.some(a=>a.id===assetId))throw Error('MATERIAL_TEXTURE_NOT_FOUND');if(textureDrafts.bindings.some(b=>b.assetId===assetId))throw Error('MATERIAL_TEXTURE_IN_USE');textureDrafts=normalizeTextureDrafts({...textureDrafts,assets:textureDrafts.assets.filter(a=>a.id!==assetId),bindings:textureDrafts.bindings},userIds());touched();},
  setAllTextureRepeats(id,repeatMm,repeatVMm=repeatMm){if(!userIds().has(id)||!textureDrafts.bindings.some(b=>b.materialId===id))throw Error('MATERIAL_TEXTURE_DRAFT_NOT_FOUND');textureDrafts=normalizeTextureDrafts({...textureDrafts,assets:textureDrafts.assets,bindings:textureDrafts.bindings.map(b=>b.materialId===id?withRepeatAxes(b,repeatMm,repeatVMm):b)},userIds());touched();},
  setTextureMappingMembership(id,input,linked){textureDrafts=setMappingMembership(textureDrafts,id,input,linked,userIds());touched();},
  setTextureAddressMode(id,input,mode){textureDrafts=setAddressMode(textureDrafts,id,input,mode,userIds());touched();},
  setTextureUvTransform(id,input,transform){textureDrafts=setUvTransform(textureDrafts,id,input,transform,userIds());touched();},
  setTextureNormalStrength(id,input,strength){textureDrafts=setNormalStrength(textureDrafts,id,input,strength,userIds());touched();},
  setTextureValueTransform(id,input,transform){textureDrafts=setValueTransform(textureDrafts,id,input,transform,userIds());touched();},
  setTextureRepeatAxes(id,input,repeatMm,repeatVMm){textureDrafts=setMappingRepeatAxes(textureDrafts,id,input,repeatMm,repeatVMm,userIds());touched();},
  setTextureRepeat(id,input,repeatMm){textureDrafts=setMappingRepeat(textureDrafts,id,input,repeatMm,userIds());touched();},
  attachTextureDraft(id,input,asset,channels,repeatMm,repeatVMm){assertOrdinary(id);if(!userIds().has(id))throw Error("MATERIAL_TEXTURE_CUSTOM_REQUIRED");const next=replaceDraft(textureDrafts,id,input,asset,channels,repeatMm,userIds(),repeatVMm);normalizeGeneratorSources(generatorSources,userIds(),next.bindings);textureDrafts=next;touched();},
  applyTextureSet(id,maps){assertOrdinary(id);if(!userIds().has(id)||!Array.isArray(maps)||!maps.length||maps.length>6)throw Error('PT_SET_INVALID');
   let next=textureDrafts;const seen=new Set();for(const m of maps){if(seen.has(m.input))throw Error('PT_SET_DUPLICATE_SLOT');seen.add(m.input);next=replaceDraft(next,id,m.input,resolveLogicalTextureAsset(next,m.asset),m.channels,m.repeatSizeMm[0],userIds(),m.repeatSizeMm[1]);}normalizeGeneratorSources(generatorSources,userIds(),next.bindings);textureDrafts=next;touched();},
  removeTextureDraft(id,input){if(!textureDrafts.bindings.some(b=>b.materialId===id&&b.input===input))throw Error("MATERIAL_TEXTURE_DRAFT_NOT_FOUND");textureDrafts=replaceDraft(textureDrafts,id,input,null,"",0,userIds());touched();},
  materialCatalog(){return normalizeMaterialCatalog(catalog,userIds());},
  editMaterialCatalog(action){const next=editMaterialCatalog(catalog,userIds(),action);if(!sameTextureAsset(next,catalog)){catalog=next;saveCatalog();touched();}},
  graphPresentation(){return pruneGraphPresentation(presentation,layoutDomain());},
  editGraphPresentation(action){const next=editGraphPresentation(this.graphPresentation(),layoutDomain(),action);if(!sameTextureAsset(next,this.graphPresentation())){presentation=next;touched();}},
  projectRevision(){return appearanceRevision},
  exportProjectState(){const layout=this.graphPresentation();return {...(hasComposition(composition)?{materialComposition:this.materialComposition()}:{}),...(hasMaterialCatalog(catalog)?{materialCatalog:this.materialCatalog()}:{}),...(hasGraphPresentation(layout)?{graphPresentation:layout}:{}),userMaterials:user.map(m=>structuredClone(m)),...(generatorSources.instances.length?{generatorSources:this.generatorSources()}:{}),...(textureDrafts.assets.length||sceneSetKeys(textureDrafts).length?{textureDrafts:this.textureDrafts()}:{}),assignments:[...assignments]
   .sort(([a],[b])=>a.localeCompare(b)).map(([objectId,materialId])=>({objectId,materialId}))}},
  restoreHistoryState(project){this.loadProjectState(project,{preserveManagement:true});},
  loadProjectState(project,{preserveManagement=false}={}){
   // The complete candidate is validated before mutating the live store.
   if(!project||!Array.isArray(project.userMaterials)||!Array.isArray(project.assignments)||
      project.userMaterials.length>128||project.assignments.length>2048)throw Error('PROJECT_MATERIALS_INVALID');
   const nextUser=[],seen=new Set();
   for(const item of project.userMaterials){assertCanonicalCarrier(item);const material=normalizePreviewMaterial(item);
    if(!material.id.startsWith('user:')||seen.has(material.id))throw Error('PROJECT_MATERIAL_ID_INVALID');
    seen.add(material.id);nextUser.push(material);
   }
   const available=new Set([...BUILTIN_PREVIEW_MATERIALS,...nextUser].map(m=>m.id));
   const nextAssignments=new Map();
   for(const item of project.assignments){
    if(typeof item?.objectId!=='string'||!item.objectId||item.objectId.length>256||
       typeof item.materialId!=='string'||!available.has(item.materialId)||
       nextAssignments.has(item.objectId))throw Error('PROJECT_MATERIAL_ASSIGNMENT_INVALID');
    nextAssignments.set(item.objectId,item.materialId);
   }
   const nextDrafts=normalizeTextureDrafts(project.textureDrafts??emptyTextureDrafts(),seen);
   const nextSources=normalizeGeneratorSources(project.generatorSources??emptyGeneratorSources(),seen,nextDrafts.bindings);
   const nextComposition=normalizeComposition(project.materialComposition??emptyComposition(),{userMaterials:nextUser,assignments:project.assignments,textureDrafts:nextDrafts,generatorSources:nextSources});
   const nextCatalog=normalizeMaterialCatalog(project.materialCatalog??emptyMaterialCatalog(),seen);
   const nextPresentation=normalizeGraphPresentation(project.graphPresentation??emptyGraphPresentation(),graphPresentationDomain({userMaterials:nextUser,textureDrafts:nextDrafts,generatorSources:nextSources,materialComposition:nextComposition},BUILTIN_PREVIEW_MATERIALS));
   if(!preserveManagement)projectManaged=true;composition=nextComposition;catalog=nextCatalog;presentation=nextPresentation;user=nextUser;textureDrafts=nextDrafts;generatorSources=nextSources;assignments.clear();for(const [id,mat] of nextAssignments)assignments.set(id,mat);
   // Project material definitions are NOT mirrored into global localStorage.
   if(preserveManagement){save(PREVIEW_USER_MATERIALS_KEY,user);saveCatalog();}
   touched();
  },
 };
}

// Compatibility facade for 0.6-dev.1 consumers; new editors receive separate stores.
import {createPreviewLightingStore} from './preview_lighting.js';
export {DEFAULT_LIGHTING,LIGHT_PRESETS,PREVIEW_LIGHTING_KEY,normalizeLighting} from './preview_lighting.js';
export function createPreviewAppearanceStore(storage=null){
 return {...createPreviewMaterialStore(storage),...createPreviewLightingStore(storage)};
}
