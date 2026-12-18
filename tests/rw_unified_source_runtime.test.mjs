import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
import {exportProjectAppearance} from '../ui/project_appearance.js';
import {createMaterialWindowHost,MAT_EVENTS} from '../ui/material_window/host.js';
import {emptyGeneratorSources,connectGenerator,normalizeGeneratorSources,detachGenerator,setGeneratorMappingOrigin} from '../ui/scene_generator_sources.js';
import {nativeBaseColorInput,nativeTextureTransport} from '../ui/renderer/native_base_color_input.js';
import {generatorLibraryCommandGroups} from '../ui/material_editor/components/generator_library_toolbar.js';
const fixture={id:'checker',thumbnailIdentity:'a'.repeat(64),presentation:{name:'Panel'},outputs:[{id:'color',semantic:'baseColor',encoding:'srgb8.rgb'},{id:'height',semantic:'height',encoding:'data16.r'}]};
const config={overrides:{ramp:[{position:0,color:[0,0,0]},{position:1,color:[1,1,1]}]},seed:3,tile:[100,200]};
const candidate=id=>connectGenerator(emptyGeneratorSources(),fixture,config,id,'gi_'+'b'.repeat(32),128,256);
const make=()=>{const store=createPreviewMaterialStore();return {store,m:store.createUser(store.resolve('builtin:steel-polished'))};};
test('USS typed source instance contains no generated assets and rejects occupied slots',()=>{const {m}=make(),d=candidate(m.id),users=new Set([m.id]);assert.deepEqual(normalizeGeneratorSources(d,users),d);assert.equal(d.connections.length,1);assert.throws(()=>normalizeGeneratorSources(d,users,[{materialId:m.id,input:'base_color'}]));const bad=structuredClone(d);bad.instances[0].dataBase64='invalid';assert.throws(()=>normalizeGeneratorSources(bad,users));});
test('USS Appearance 1.0 round trip and material duplication share instance',()=>{const {store,m}=make();assert.equal(exportProjectAppearance(store,createPreviewLightingStore(),[]).generatorSources,undefined);store.commitGeneratorSources(candidate(m.id));const copy=store.createUser(m);assert.equal(store.generatorSources().instances.length,1);assert.equal(store.generatorSources().connections.length,2);const p=exportProjectAppearance(store,createPreviewLightingStore(),[]);assert.equal(p.contract,'rw.kernel.max.appearance/1.0');assert.equal(p.textureDrafts,undefined);const next=createPreviewMaterialStore();next.loadProjectState(p);assert.deepEqual(next.generatorSources(),store.generatorSources());next.commitGeneratorSources(detachGenerator(next.generatorSources(),copy.id,p.generatorSources.instances[0].id));assert.equal(next.generatorSources().connections.length,1);});
test('USS live projection uses assigned owners without a synthetic texture asset',()=>{const {store,m}=make();store.commitGeneratorSources(candidate(m.id));assert.equal(nativeBaseColorInput(store.sourceDrafts(),{assignments:{}}),null);const d=nativeBaseColorInput(store.sourceDrafts(),{assignments:{body:m.id}});assert.deepEqual(nativeTextureTransport(d),{generatorSources:store.generatorSources()});assert.deepEqual(nativeTextureTransport({assets:[],bindings:[]}),{workspaceTextures:{assets:[],bindings:[]}});});
test('USS candidate host validates before committing, history restores exact state',async()=>{const {store,m}=make();const sent=[],listeners=new Map();let reject=true,req=0;const host=createMaterialWindowHost({store,getSelection:()=>['body'],getSceneRevision:()=>1,getLighting:()=>({}),events:{listen:async(n,f)=>{listeners.set(n,f);return()=>listeners.delete(n)},emitTo:async(_w,_n,p)=>sent.push(p)},invoke:async(n,args)=>{if(n==='rw_uss_prepare_candidate'){assert.equal(store.generatorSources().instances.length,0);assert.equal(args.sources.instances.length,1);if(reject)throw Error('USS_TEST_REJECT');return {schema:'rw.uss.candidate/1',accepted:true,images:1,records:1};}},message:()=>{}});try{await host.open(m.id);const send=async(kind,extra={})=>{const p=sent.at(-1);await listeners.get(MAT_EVENTS.intent)({payload:{kind,id:m.id,stamp:p.stamp,windowEpoch:p.windowEpoch,requestId:++req,...extra}});return sent.at(-1);};const initial=store.exportProjectState();assert.equal((await send('commitGeneratorSources',{sources:candidate(m.id)})).reply.ok,false);assert.deepEqual(store.exportProjectState(),initial);reject=false;assert.equal((await send('commitGeneratorSources',{sources:candidate(m.id)})).reply.ok,true);const saved=store.exportProjectState();assert.equal((await send('undoOptical')).reply.ok,true);assert.deepEqual(store.exportProjectState(),initial);assert.equal((await send('redoOptical')).reply.ok,true);assert.deepEqual(store.exportProjectState(),saved);}finally{await host.dispose();}});
test('Use action is contextual and retains existing export path during transition',()=>{assert.equal(generatorLibraryCommandGroups({scope:'SYSTEM',recipe:true}).flat().some(c=>c.id==='recipe.use'),false);assert.equal(generatorLibraryCommandGroups({scope:'SYSTEM',recipe:true,liveUse:true}).flat().filter(c=>c.id==='recipe.use').length,1);});

test('USS: Save/Open authorizes generators only through managed Pilot verification',async()=>{
 const {readFileSync}=await import('node:fs');
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const source=read('src-tauri/src/material_workspace_persistence.rs');
 const raw=source.slice(source.indexOf('pub(crate) fn verify('),source.indexOf('pub(crate) fn fetch_bundle('));
 const managed=source.slice(source.indexOf('pub(crate) fn verify_managed('));
 assert.match(raw,/if value.get\("generatorSources"\).is_some\(\)\{\s*return Err\("USS_MANAGED_SOURCE_REQUIRED"\.into\(\)\);/);
 assert.doesNotMatch(raw,/\bclient\b|verify_document\(|verify_managed\(/);
 const live=managed.indexOf('if let Some(source)=value.get("generatorSources")');
 const fallback=managed.indexOf('if value["contract"]!=CONTRACT');
 assert.ok(live>=0&&fallback>=0&&fallback<live);
 const branch=managed.slice(live);
 assert.match(branch,/d\.validate\(&users,&bindings\)\?/);
 assert.match(branch,/USS_EMPTY_SOURCE_DOCUMENT/);
 assert.match(managed,/material_definition::hydrate_appearance\(&value\)/);assert.match(managed,/crate::material_composition_host::verify\(&hydrated,client\)\?;/);
 const composed=read('src-tauri/src/material_composition_host.rs');assert.match(composed,/let \(graph,s\)=validate_authorized_cached\(p,pilot,cache\)\?;/);assert.match(composed,/crate::live_generator_runtime::verify_document_cached\(pilot,&s,cache\)\?;/);
 assert.doesNotMatch(branch,/verify_managed\(old|baseContract/);
 const session=read('src-tauri/src/rw_pilot_session.rs');
 assert.ok(session.indexOf('verify_managed(a,&mut client)')>0&&session.indexOf('verify_managed(a,&mut client)')<session.indexOf('document.import_authoritative_document(document_raw)'));
 assert.ok(session.indexOf('verify_managed(appearance,client)')>0&&session.indexOf('verify_managed(appearance,client)')<session.indexOf('client.put_file(DOCUMENT_PATH'));
});

test('USS HF2 prepared source cache is exact and independent of geometry drag',async()=>{
 const {readFileSync}=await import('node:fs');
 const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const runtime=read('src-tauri/src/live_generator_runtime.rs');
 const key=runtime.slice(runtime.indexOf('struct SceneMaterialKey'),runtime.indexOf('struct PreparedEntry'));
 for(const field of ['session_id','workspace_uid','live','static_drafts','users','owners'])assert.match(key,new RegExp('\\b'+field+'\\s*:'));
 assert.doesNotMatch(key,/preview_transforms|scene_revision|camera|geometry|matrix/);
 const cache=runtime.slice(runtime.indexOf('fn get_or_prepare'),runtime.indexOf('/// UMP stage II.1:'));
 assert.match(cache,/e\.key==key/);assert.match(cache,/return Ok\(\(entry\.packet\.clone\(\),true,entry\.hits\)\)/);
 assert.ok(cache.indexOf('self.clear();')<cache.indexOf('prepare()?'));
 const route=runtime.slice(runtime.indexOf('pub(crate) fn prepare_cached_material_scene'),runtime.indexOf('/// UMP interactive graph preview'));
 assert.match(route,/owners=scene\.instances\.iter\(\)\.map\(\|i\|appearance\.assignments\.get\(&i\.id\)\.cloned\(\)\)\.collect/);
 assert.match(route,/cache\.get_or_prepare\(key,\|\|\{/);assert.match(route,/UMP_SCENE_PREPARED_PACKET/);
 for(const source of ['ScenePreparation::Static','ScenePreparation::Live','ScenePreparation::Composition'])assert.ok(route.includes(source));
 assert.ok(route.indexOf('MAT_GRAPH_RENDER_ASSIGNMENT_MISMATCH')<route.indexOf('cache.get_or_prepare'));
 const host=read('src-tauri/src/rw_gpu_managed_viewport.rs');
 assert.match(host,/material_cache:crate::live_generator_runtime::MaterialSceneCache/);
 assert.match(host,/material_cache:Default::default\(\)/);
 const prepare=host.slice(host.indexOf('let request=crate::live_generator_runtime::ScenePreparation::from_sources'),host.indexOf('// All prepared ordinary bindings'));
 assert.ok(prepare.indexOf('production_connection()?')>=0&&prepare.indexOf('production_connection()?')<prepare.indexOf('prepare_cached_material_scene'));
 assert.match(prepare,/prepare_cached_material_scene\(&mut session\.material_cache,/);
 assert.doesNotMatch(prepare,/prepare_cached_static_scene|prepare_cached_scene|prepare_cached_composition_scene/);
 assert.match(prepare,/else\{session\.material_cache\.clear\(\);None\}/);
 assert.match(host,/if let Err\(e\)=update\{session\.material_cache\.clear\(\);session\.final_composition_ready=false;session\.module\.abort/);
 assert.match(host,/c\.packet\(\)\?\.with_host_request\(\|r\|submit_scene/);
});


test('USS HF3 metric origin is per shared instance, persistent and not a generated image',()=>{
 const {store,m}=make(),initial=candidate(m.id);store.commitGeneratorSources(initial);const copy=store.createUser(m);
 const d=store.generatorSources(),instance=d.instances[0],users=new Set([m.id,copy.id]);
 const corner=setGeneratorMappingOrigin(d,instance.id,'uvOrigin');assert.equal(corner.instances[0].mappingOrigin,'uvOrigin');
 assert.equal(d.instances[0].mappingOrigin,undefined);assert.deepEqual(corner.connections,d.connections);
 assert.deepEqual(setGeneratorMappingOrigin(corner,instance.id,'centered'),d);
 assert.throws(()=>setGeneratorMappingOrigin(d,instance.id,'fit'));
 assert.throws(()=>normalizeGeneratorSources({...d,instances:[{...instance,mappingOrigin:null}]},users));
 assert.throws(()=>normalizeGeneratorSources({...d,instances:[{...instance,mappingOrigin:'invalid'}]},users));
 store.commitGeneratorSources(corner);const saved=exportProjectAppearance(store,createPreviewLightingStore(),[]);const next=createPreviewMaterialStore();next.loadProjectState(saved);
 assert.deepEqual(next.generatorSources(),corner);
 assert.equal(nativeTextureTransport(nativeBaseColorInput(next.sourceDrafts(),{assignments:{a:m.id,b:copy.id}})).generatorSources.instances[0].mappingOrigin,'uvOrigin');
});
test('USS HF3 interactive PARAMETERS uses sealed resident packet, not cold preparation on orbit',async()=>{
 const {readFileSync}=await import('node:fs');const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const s=read('src-tauri/src/rw08_material_preview.rs');const branch=s.slice(s.indexOf('if let Some(live)=input.generator_sources.as_ref()'),s.indexOf('if let Some(d)=input.workspace_textures.as_ref()'));
 const interactive=branch.slice(branch.indexOf('if matches!(input.request_class,PreviewRequestClass::Interactive)'),branch.indexOf('let compiler=published::service'));
 assert.match(interactive,/session|client\.lock/);assert.match(interactive,/prepare_cached_graph_preview\(/);assert.match(interactive,/resident_preview_packet\(\)/);assert.match(interactive,/native::render_resident\(input,selected,r,prepared\.token\)/);
 assert.doesNotMatch(interactive,/prepare_combined\(|render_compiled\(/);assert.match(branch,/USS_PREVIEW_MAPPING_SCOPE/);
 assert.match(s,/\*GRAPH_PREVIEW.lock\(\).*?=None;\*PROCEDURAL_DRAFT.lock\(\).*?=None;native::close/);
 const runtime=read('src-tauri/src/live_generator_runtime.rs');const fn=runtime.slice(runtime.indexOf('pub(crate) fn prepare_cached_graph_preview'),runtime.indexOf('#[cfg(test)]\nmod prepared_scene_cache_tests'));
 assert.match(fn,/cache\.get_or_prepare\(key,\|\|\{/);assert.match(fn,/prepare_combined[\s\S]*?next_token\(\)\?/);assert.match(fn,/UMP_PREVIEW_PREPARED_PACKET/);
 assert.doesNotMatch(fn,/input\.angle|input\.pitch|input\.zoom|camera/);
 const carrier=read('src-tauri/src/material_workspace_compiled.rs');assert.match(carrier,/fn resident_preview_packet[\s\S]*?self\.records\.len\(\)!=1[\s\S]*?TypedMaterialPacket::new_indexed_scene\(&self.images,&self.records,BUDGET,true,self.execution.as_ref\(\),self.indexed.as_deref\(\)\)/);
 assert.match(runtime,/builder\.bind\(i,c,&r\.interface\.boundary,index\)/);
 assert.match(carrier,/let uv=i\.uv_transform\(\)\.unwrap_or_default\(\)/);
 assert.match(carrier,/offset_u:uv\.offset_u as f32,offset_v:uv\.offset_v as f32/);
 const native=read('engine/rw_material_system/src/generator_sources.rs');assert.match(native,/Self::Centered=>Some\(TextureUvTransform\{rotation_deg:0\.0,offset_u:0\.5,offset_v:0\.5\}\)/);
 assert.match(native,/Self::UvOrigin=>None/);
});

test('II MAS/GAS authored attachment stays in existing Document transaction and legacy transports fail closed',async()=>{
 const {readFileSync}=await import('node:fs');const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const host=read('src-tauri/src/editor_document/material_geometry.rs'),doc=read('src-tauri/src/editor_document.rs'),cmd=read('src-tauri/src/editor_document/commands.rs'),pilot=read('src-tauri/src/rw_pilot_session.rs');
 assert.match(host,/const SCHEMA:&str="rw.scene.materialGeometry\/1"/);
 assert.match(host,/GAS_REPROJECT_REQUIRED/);assert.match(host,/GAS_REVISION_CONFLICT/);assert.match(host,/payload_hash\(&self.values\)!=d.payload_sha256/);
 assert.match(host,/core::SectionPlan::from_sections/);assert.match(host,/bindingSha256/);assert.match(host,/attributeLayoutSha256/);assert.match(host,/attributePayloadSha256/);
 assert.match(doc,/material_geometry::collect\(&next.objects\)\?/);assert.match(doc,/material_geometry::remap_copy\(self,&original.id,&id\)\?/);
 const setter=cmd.slice(cmd.indexOf('"object.material_geometry_set"|"object.material_geometry_clear"'),cmd.indexOf('"object.uv_authored_set"|"object.uv_authored_clear"'));
 assert.match(setter,/MG_STALE_REVISION/);assert.ok(setter.indexOf('mg::candidate')<setter.indexOf('object.extensions.insert'));assert.match(setter,/mg::collect\(s.objects\(\)\)\?/);
 assert.ok(cmd.indexOf('object.material_geometry_inspect')<cmd.indexOf('let before=s.data.clone()'));
 assert.match(pilot,/validate_document_material_refs\(document,&known\)\?/);assert.ok(pilot.indexOf('validate_project_appearance_context\(&appearance,&raw')<pilot.indexOf('client.put_file(DOCUMENT_PATH'));
 assert.match(read('src-tauri/src/editor_document/geometry.rs'),/MG_GPU_TRANSPORT_REQUIRED/);assert.match(read('src-tauri/src/editor_document/interchange.rs'),/MG_GLB_TRANSPORT_REQUIRED/);
});

test('II.2 regional staging preserves semantic object identity and uses shared owner preparation with dedicated managed GPU submission',async()=>{
 const {readFileSync}=await import('node:fs');const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const host=read('src-tauri/src/editor_document/material_geometry.rs'),cmd=read('src-tauri/src/editor_document/commands.rs'),gpu=read('engine/rw_kernel_gpu/src/regional_material.rs'),core=read('engine/rw_kernel/src/material_geometry.rs'),ump=read('src-tauri/src/live_generator_runtime.rs'),glb=read('engine/rw_kernel/src/glb_export.rs');
 assert.ok(cmd.indexOf('scene.material_geometry_prepare')<cmd.indexOf('let before=s.data.clone()'));
 assert.match(host,/native_material_geometry_inputs\(\)\?/);assert.match(host,/assemble_render_scene_with\(revision,inputs,issues,\|i\|eval\.native_mesh\(i\)\)/);assert.match(host,/eval\.native_geometry\(input\)\?/);assert.match(host,/MG_REGIONAL_MESH_ORDER_MISMATCH/);assert.match(host,/RegionalScenePlan::admit/);assert.match(host,/CANDIDATE_NATIVE_STAGING_NOT_GPU/);
 assert.match(gpu,/wire\.id!=source\.object_uid\|\|wire\.mesh_id!=source\.mesh_uid/);assert.match(gpu,/next!=primitive_count/);assert.match(gpu,/geometry_first\.checked_add\(geometry_count\)/);assert.match(gpu,/attribute_payload_hash\(&a\.values\)!=a\.payload_sha256/);assert.match(gpu,/scene:Arc<WireSceneSnapshot>/);
 assert.match(core,/WorldShadingTransform/);assert.match(core,/handedness\*self\.orientation/);assert.match(host,/transform\.frame\(f\.normal,f\.tangent,f\.handedness\)/);
 assert.match(ump,/prepare_ordered_materials\(cache,service,pilot,request,appearance,owners\)/);assert.match(ump,/prepare_project_scene_for_owners\(service,d,&users,&rows,pilot\)/);
 assert.match(glb,/encode_glb_regional_uniform/);assert.ok(glb.indexOf('shade_mesh(m)?')<glb.indexOf('let primitives=if let Some'));assert.match(glb,/GLB_REGIONAL_MATERIAL_MISSING/);
 const managed=read('src-tauri/src/rw_gpu_managed_viewport.rs');assert.match(managed,/prepare_managed_regional_scene/);assert.match(managed,/scene_v5/);assert.doesNotMatch(managed,/native_material_geometry_inputs/);
 assert.match(read('engine/rw_kernel_gpu/src/compiled_material_packet.rs'),/MATERIAL_PACKET_ABI:u32=0x00030004/);
});

test('D27 S129 indexed packet remains attached through native owner admission and RAW107 shader consumption',async()=>{
 const {readFileSync}=await import('node:fs');const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const g='engine/rw_kernel_gpu/',rt=g+'backends/rt_beauty/';
 const compiled=read('src-tauri/src/material_workspace_compiled.rs'),bound=read('engine/rw_texture_compiler/src/authoring_graph.rs');
 assert.match(bound,/prepare_property_resources_impl\(owners,&inputs/);assert.match(bound,/bank\.into_authored_batch/);
 assert.match(bound,/BoundMaterialPacket::from_resources\(images,maps,execution,if properties.unique_count\(\)==0\{None\}else\{Some\(properties.clone\(\)\)\}/);
 assert.match(read('engine/rw_texture_compiler/src/execution_poc.rs'),/let out=Self\{images,maps,execution,budget,indexed\};out.packet\(\)\?;Ok\(out\)/);assert.match(compiled,/TypedMaterialPacket::new_indexed_scene\(&self.images,&self.records,BUDGET,true,self.execution.as_ref\(\),self.indexed.as_deref\(\)\)/);assert.match(compiled,/remap_images\(remap,table.images.len\(\)/);
 const native=read(g+'contracts/texture/rw_compiled_material_packet_v1.h'),snapshot=read(g+'runtime/dcomp/rw_owned_compiled_material.h');
 assert.match(native,/!collect_indexed_references\(r,used,roots\)\|\|!indexed_projection\(r\)/);assert.match(native,/if\(bound\)continue/);assert.match(native,/program!=expected\.slots\.programs\[slot\]/);assert.match(native,/compatibility_slot\(id\)/);assert.match(native,/compatibility_slot\(semantic\)/);assert.match(snapshot,/project_indexed_owner\(indexed_->data\(\),indexed_->size\(\),owner/);assert.match(snapshot,/if\(full&&source->indexed\)/);assert.match(snapshot,/pi::project_resources\(\*source->indexed,pi::reduced_exclusions,remap,/);assert.match(snapshot,/pi::select_resources\(\*source->indexed,pi::reduced_exclusions\)/);assert.match(snapshot,/project_selected\(use.programs/);
 const host=read(rt+'rt1b_shared_device.h'),maps=read(rt+'rw_rt_material_maps.hlsli'),index=read(rt+'rw_rt_property_index.hlsli');
 assert.match(host,/indexedRaw=compiled&&compiled->indexed_size!=0u/);assert.match(host,/add\(compiled->indexed,size_t\(compiled->indexed_size\)\)/);assert.match(host,/iv.Buffer.Flags=D3D12_BUFFER_SRV_FLAG_RAW/);
 assert.match(maps,/RW_RT_PropertyIndex : register\(t135\)/);for(const n of [1,2,6,21])assert.ok(maps.includes(`rwRtIndexedEvaluate(instance,${n}u,f,dv)`));
 assert.match(maps,/rwRtIndexedNormalMap\(instance,map\)/);assert.match(maps,/rwRtIndexedEvaluate\(instance,RW_INDEX_LEGACY_EMISSION_COLOR,f,dv\)/);
 assert.match(index,/rwDynamicEvaluateProgram\(source.index,/);assert.match(index,/rwRtMaterialSample\(m,f\)/);assert.match(index,/RW_INDEX_EVALUATE\(owner,semantic,/);
});

test('S195 semantic carriers and ordinary owners use one native bank, with selected lease and program preflight before Fixed compilation',async()=>{
 const {readFileSync}=await import('node:fs');const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const c=read('engine/rw_texture_compiler/src/authoring_graph.rs'),p=read('engine/rw_material_system/src/material_ir/planner.rs'),h=read('src-tauri/src/material_workspace_compiled.rs');
 assert.match(c,/pub fn prepare_property_resources_with_physical_ranges/);
 assert.match(c,/self\.prepare_property_resources_impl\(owners,inputs,sources,ranges,profile,pixel_budget,budget,false,None,cancel\)/);
 assert.match(c,/self\.prepare_property_resources_impl\(&owners,inputs,sources,ranges,profile,pixel_budget,budget,graph_aux,Some\(scene\),cancel\)/);
 const owner=read('engine/rw_texture_compiler/src/owner_preparation.rs');
 assert.match(h,/rw_texture_compiler::complete_owner_table\(scene.indexed.take\(\),&scene.records,&scene.uniforms,scene.execution.as_ref\(\),scene.images.len\(\),profiles\)/);
 assert.match(owner,/crate::uniform_property_bindings\(&surface\)/);
 assert.doesNotMatch(h,/rw_texture_compiler::uniform_property_bindings\(&surface\)/);
 assert.match(c,/input\.plan\.verify_selected_sources\(&selected,sources,&mut cancel\)/);
 assert.ok(c.indexOf('let packed_programs=')<c.indexOf('self.compile_physical_fixed_property('));
 assert.ok(c.indexOf('let packed_programs=')<c.indexOf('self.compile_fixed_property('));
 assert.match(p,/pub fn verify_selected_sources/);assert.match(p,/checked_source\(src,&dep.output,dep.projection/);
 assert.match(c,/fixed_root_key\(p.id,identity,Some\(\*range\)\)/);assert.match(c,/input\.plan\.same_root_as\(root,prior,prior_root\)/);
 assert.match(p,/x\.detail!=y\.detail/);assert.match(p,/x\.dependency!=y\.dependency/);
 assert.match(c,/stage\(table\.validate_resource_bank\(&images,&records,&spans,&program_source_images\)\)/);
});
