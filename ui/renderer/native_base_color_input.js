import {editMaterialDefinition,normalizePreviewMaterial} from '../preview_materials.js';
import {isCompositionMaterial,materialUsesGeneratorControls} from '../material_composition.js';
import {projectGeneratorSources} from '../scene_generator_sources.js';
// S177: full six-slot snapshot for standard renderer routes; legacy RT projects four slots.
// Keep authored assets independent of this transient projection.
export const BEAUTY_MAP_INPUTS=Object.freeze(['base_color','base_metalness','specular_roughness','coat_weight','geometry_normal','emission_color']);
export const PROGRESSIVE_MAP_INPUTS=Object.freeze(BEAUTY_MAP_INPUTS.filter(input=>input!=='coat_weight'&&input!=='emission_color'));
export const FINAL_SNAPSHOT_MAP_INPUTS=BEAUTY_MAP_INPUTS;
export const PROGRESSIVE_TEXTURE_VIEWS=Object.freeze([0,105,106,107,158]);
export const progressiveTextureView=view=>PROGRESSIVE_TEXTURE_VIEWS.includes(view);
export const INTERACTIVE_TEXTURE_VIEWS=Object.freeze([0,153,154,164,165,166,167,168,169,170]);
// Actual artist request is neutral; its numeric diagnostic transport is zero.
export function rtTextureView(profile,view,intent=null){
 if(profile==='PROGRESSIVE_RT')return !intent&&progressiveTextureView(view);
 if(profile!=='INTERACTIVE_RT')return false;
 if(intent){
  if(view!==0)return false;
  if(intent.reconstruction==='NVIDIA_DLSS_RR')return intent.aa==='OFF'&&(!intent.debugView||['BEAUTY','RAW_INPUT','LINEAR_DEPTH','NORMALS','ROUGHNESS','DIFFUSE_ALBEDO','SPECULAR_ALBEDO','MOTION_VECTORS','SPECULAR_HIT_T','PRIMARY_ID','VALIDITY'].includes(intent.debugView));
  return !intent.debugView&&['NVIDIA_RELAX','NVIDIA_REBLUR'].includes(intent.reconstruction)&&['OFF','TEMPORAL','DLAA'].includes(intent.aa);
 }
 return INTERACTIVE_TEXTURE_VIEWS.includes(view);
}
export function nativeTextureTransport(drafts){
 if(!drafts)return {};
 if(drafts.compositionPreview)return {compositionPreview:drafts.compositionPreview};
 if(drafts.compositionScene)return {compositionProject:drafts.compositionScene};
 for(const a of drafts.assets){if(!a.workspaceSource)throw Error('RW_TEXTURE_SOURCE_ONLY_REQUIRED');if(Object.hasOwn(a,'dataBase64'))throw Error('PT_WORKSPACE_SOURCE_DUAL');}
 return {...(!drafts.generatorSources||drafts.bindings.length?{workspaceTextures:{bindings:drafts.bindings,assets:drafts.assets.map(({libraryFollow,displayName,folderId,...exact})=>exact)}}:{}),...(drafts.generatorSources?{generatorSources:drafts.generatorSources}:{})};
}
export function nativeBaseColorInput(drafts,appearance,inputs=BEAUTY_MAP_INPUTS,draft=null){
 const assigned=new Set(Object.values(appearance?.assignments??{}));
 const graph=[...assigned].filter(id=>isCompositionMaterial(drafts?.materialComposition,id)||materialUsesGeneratorControls(drafts?.materialComposition,drafts?.generatorSources,id));
 if(graph.length){if(graph.length!==1||assigned.size!==1||!drafts.compositionProject)throw Error('MAT_GRAPH_PREVIEW_SCOPE');return {assets:[],bindings:[],compositionPreview:{materialId:graph[0],project:compositionSnapshot(drafts,draft)}};}
 const bindings=(drafts?.bindings??[]).filter(b=>inputs.includes(b.input)&&assigned.has(b.materialId)).map(({mappingSet,...resolved})=>resolved);
 const generatorSources=projectGeneratorSources(drafts?.generatorSources,assigned,inputs);
 if(!bindings.length&&!generatorSources)return null;
 const used=new Set(bindings.map(b=>b.assetId));
 return {bindings,assets:(drafts?.assets??[]).filter(a=>used.has(a.id)),...(generatorSources?{generatorSources}:{})};
}

// One semantic source snapshot, not a preview-specific graph. Presentation is
// absent, so port-mode/layout changes cannot invalidate the renderer packet.
function compositionSnapshot(drafts,draft=null){
 const p=drafts?.compositionProject??drafts?.surfaceProject;if(!p)throw Error('MAT_GRAPH_SCENE_TRANSPORT');
 const project={...(p.materialComposition?{materialComposition:p.materialComposition}:{}),userMaterials:p.userMaterials.map(m=>draft?.id===m.id&&!draft.changes?.texture?normalizePreviewMaterial(editMaterialDefinition(m,draft.changes)):m),assignments:p.assignments,textureDrafts:{assets:drafts.assets??p.textureDrafts?.assets??[],bindings:drafts.bindings??p.textureDrafts?.bindings??[]},generatorSources:drafts.generatorSources??p.generatorSources};
 return project;
}
export const requiresComposition=(drafts,appearance)=>Object.values(appearance?.assignments??{}).some(id=>isCompositionMaterial(drafts?.materialComposition,id)||materialUsesGeneratorControls(drafts?.materialComposition,drafts?.generatorSources,id));
export function nativeSceneMaterialInput(drafts,appearance,inputs=BEAUTY_MAP_INPUTS,draft=null,canonical=false){
 if((canonical&&drafts?.surfaceProject)||requiresComposition(drafts,appearance)||drafts?.compositionProject?.userMaterials?.some(m=>m.opticalProfile&&isCompositionMaterial(drafts.materialComposition,m.id)))return {compositionScene:compositionSnapshot(drafts,draft)};
 return nativeBaseColorInput(drafts,appearance,inputs);
}

// Canonical foreground material preview uses the same scene snapshot. Library
// sample/bake and background thumbnail callers retain their explicit policies.
export function nativeForegroundMaterialInput(drafts,material,draft=null){
 const old=nativeBaseColorInput(drafts,{assignments:{preview:material.id}},BEAUTY_MAP_INPUTS,draft);
 if(old?.compositionPreview||!drafts?.surfaceProject||!material.surface||material.opticalProfile)return old;
 if(!material.id.startsWith('builtin:')&&!drafts.surfaceProject.userMaterials.some(m=>m.id===material.id))return old;
 return {assets:[],bindings:[],canonicalStandalone:true,compositionPreview:{materialId:material.id,project:compositionSnapshot(drafts,draft)}};
}
