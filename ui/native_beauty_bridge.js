/** Viewer-only Native Beauty bridge. No Mesh serialization through WebView2.
 * Material definitions and object assignments are small appearance metadata;
 * geometry remains exclusively in Rust RW_KERNEL.
 * Native DXR/OptiX dispatch is deliberately not enabled before GPU acceptance.
 */
import {hexToLinear,editMaterialDefinition,normalizePreviewMaterial} from './preview_materials.js';
import {materialBaseColorLinear} from './material_definition.js';

export function createNativeBeautyAppearance(lightingStore,materialStore,draft=null){
 const lighting=lightingStore.getLighting();
 const materials=materialStore.list().map(m=>draft?.id===m.id&&!draft.changes?.texture?normalizePreviewMaterial(editMaterialDefinition(m,draft.changes)):m).map(m=>({
  id:m.id,baseColorLinear:materialBaseColorLinear(m),metallic:m.metallic,
  roughness:m.roughness,clearcoat:m.clearcoat,
  ...(m.emissionStrength>0?{emissionStrength:m.emissionStrength}:{}),
  ...(m.opticalProfile?{opticalProfile:structuredClone(m.opticalProfile)}:{}),
  ...(m.emissionColor?{emissionColorLinear:hexToLinear(m.emissionColor)}:{}),
 }));
 const assignments=Object.fromEntries(materialStore.getAssignments());
 return {
  materials,assignments,
  lighting:{mode:lighting.mode,exposure:lighting.exposure,
   environment:lighting.environment,key:lighting.key,fill:lighting.fill,
   rim:lighting.rim,ambient:lighting.ambient,
   keySize:lighting.keySize,fillSize:lighting.fillSize,rimSize:lighting.rimSize,
   studioRigMode:lighting.studioRigMode,studioRigAzimuthDeg:lighting.studioRigAzimuthDeg,
   studioLightDetails:lighting.studioLightDetails,studioLightPoses:lighting.studioLightPoses,
   userStudioLights:lighting.userStudioLights},
 };
}

/** Explicit diagnostic/prepare path only; never runs during ordinary startup. */
export async function prepareNativeBeautyScene(invoke,lightingStore,materialStore){
 if(typeof invoke!=='function')throw Error('NATIVE_BEAUTY_INVOKE_REQUIRED');
 const prepared=await invoke('native_beauty_prepare_scene');
 const appearance=createNativeBeautyAppearance(lightingStore,materialStore);
 const applied=await invoke('native_beauty_set_appearance',{appearance});
 return {prepared,applied};
}
