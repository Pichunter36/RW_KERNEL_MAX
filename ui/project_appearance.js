import {assertCanonicalCarrier} from "./material_definition.js";
import {validateOpticalProject,normalizeOpticalProfile} from "./material_optical_profile.js";
import {hasComposition,normalizeComposition} from './material_composition.js';
import {normalizeMaterialCatalog,hasMaterialCatalog} from './scene_material_catalog.js';
import {normalizeGraphPresentation,graphPresentationDomain,hasGraphPresentation} from './material_graph_presentation.js';
import {normalizeGeneratorSources} from './scene_generator_sources.js';
/** Project appearance is versioned, belongs to the Pilot document, not the geometry kernel. */
import {normalizeTextureDrafts} from './material_texture_drafts.js';
import {BUILTIN_PREVIEW_MATERIALS,normalizePreviewMaterial} from './preview_materials.js';
import {normalizeLighting} from './preview_lighting.js';
import {validateStudioLightDetails,validateStudioLightPoses,validateUserStudioLights} from './modules/rw-lighting/index.js';
export const PROJECT_APPEARANCE_CONTRACT='rw.kernel.max.appearance/1.0';
const studioDetailsKey='studioLightDetails';
const studioPosesKey='studioLightPoses';
const exactKeys=(value,keys)=>value&&typeof value==='object'&&!Array.isArray(value)&&
 Object.keys(value).every(key=>keys.includes(key));
export function normalizeProjectAppearance(value,objectIds=null){
 if(value==null)value={contract:PROJECT_APPEARANCE_CONTRACT,userMaterials:[],assignments:[],lighting:normalizeLighting({})};
 const textured=Object.hasOwn(value,'textureDrafts'),live=Object.hasOwn(value,'generatorSources'),layout=Object.hasOwn(value,'graphPresentation');
 if(value.contract!==PROJECT_APPEARANCE_CONTRACT||!exactKeys(value,['contract','userMaterials','assignments','lighting','textureDrafts','generatorSources','graphPresentation','materialCatalog','materialComposition'])||!Array.isArray(value.userMaterials)||!Array.isArray(value.assignments)||value.userMaterials.length>128||value.assignments.length>2048)throw Error('PROJECT_APPEARANCE_SCHEMA_INVALID');
 const ids=new Set(BUILTIN_PREVIEW_MATERIALS.map(m=>m.id));
 const userMaterials=value.userMaterials.map(item=>{
  if(!exactKeys(item,['id','name','category','color','metallic','roughness','clearcoat','emissionStrength','emissionColor','opticalProfile','surface']))throw Error('PROJECT_MATERIAL_FIELDS_INVALID');
  if(Object.hasOwn(item,'emissionStrength')&&(!Number.isFinite(item.emissionStrength)||item.emissionStrength<0||item.emissionStrength>16))throw Error('PROJECT_MATERIAL_EMISSION_INVALID');
  if(Object.hasOwn(item,'emissionColor')&&(typeof item.emissionColor!=='string'||!/^#[0-9a-f]{6}$/i.test(item.emissionColor)))throw Error('PROJECT_MATERIAL_EMISSION_COLOR_INVALID');
  if(Object.hasOwn(item,'opticalProfile'))normalizeOpticalProfile(item.opticalProfile);
  assertCanonicalCarrier(item);const material=normalizePreviewMaterial(item);
  if(!material.id.startsWith('user:')||ids.has(material.id))throw Error('PROJECT_MATERIAL_ID_INVALID');
  ids.add(material.id);return material;
 });
 const seen=new Set();const validObjects=objectIds===null?null:new Set(objectIds);
 const assignments=value.assignments.map(item=>{
  if(!exactKeys(item,['objectId','materialId'])||typeof item.objectId!=='string'||
     !item.objectId||item.objectId.length>256||!ids.has(item.materialId)||
     seen.has(item.objectId)||(validObjects&&!validObjects.has(item.objectId)))
      throw Error('PROJECT_MATERIAL_ASSIGNMENT_INVALID');
  seen.add(item.objectId);return {objectId:item.objectId,materialId:item.materialId};
 }).sort((a,b)=>a.objectId.localeCompare(b.objectId));
 const allowed=Object.keys(normalizeLighting({}));
 if(!exactKeys(value.lighting,allowed)||![studioDetailsKey,studioPosesKey,'userStudioLights','userStudioNextOrdinal'].every(key=>Object.hasOwn(value.lighting,key)))throw Error('PROJECT_LIGHTING_FIELDS_INVALID');
 validateStudioLightDetails(value.lighting.studioLightDetails);
 validateStudioLightPoses(value.lighting.studioLightPoses);
 validateUserStudioLights(value.lighting.userStudioLights,value.lighting.userStudioNextOrdinal);
 const lighting=normalizeLighting(value.lighting);
 const textureDrafts=textured?normalizeTextureDrafts(value.textureDrafts,new Set(userMaterials.map(m=>m.id))):null;
 if(textured&&!textureDrafts.assets.length&&!textureDrafts.sceneSets?.length)throw Error('PROJECT_TEXTURE_DRAFT_EMPTY');
 const generatorSources=live?normalizeGeneratorSources(value.generatorSources,new Set(userMaterials.map(m=>m.id)),textureDrafts?.bindings??[]):null;
 if(live&&!generatorSources.instances.length)throw Error('USS_EMPTY_SOURCE_DOCUMENT');
 const base={contract:PROJECT_APPEARANCE_CONTRACT,userMaterials,assignments,lighting,...(textured?{textureDrafts}:{}),...(live?{generatorSources}:{})};
 if(Object.hasOwn(value,'materialComposition')){const c=normalizeComposition(value.materialComposition,base);if(!hasComposition(c))throw Error('MAT_GRAPH_EMPTY_DOCUMENT');base.materialComposition=c;}
 validateOpticalProject(base);
 if(Object.hasOwn(value,'materialCatalog')){const c=normalizeMaterialCatalog(value.materialCatalog,new Set(userMaterials.map(m=>m.id)));if(!hasMaterialCatalog(c))throw Error('MATERIAL_CATALOG_EMPTY');base.materialCatalog=c;}
 if(layout){const graphPresentation=normalizeGraphPresentation(value.graphPresentation,graphPresentationDomain(base,BUILTIN_PREVIEW_MATERIALS));if(!hasGraphPresentation(graphPresentation))throw Error('MATERIAL_GRAPH_LAYOUT_EMPTY');return {...base,graphPresentation};}
 return base;
}
export function exportProjectAppearance(materialStore,lightingStore,objects){
 return normalizeProjectAppearance({contract:PROJECT_APPEARANCE_CONTRACT,...materialStore.exportProjectState(),lighting:lightingStore.getLighting()},objects.map(o=>o.id));
}
