import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';
import {resolve} from 'node:path';
import {findReservedHlslIdentifiers,scanHlslIdentifiers} from '../scripts/verify_dxr_hlsl_identifiers.mjs';
import {runPortableCppQa} from '../scripts/portable_cpp_qa.mjs';
const root=fileURLToPath(new URL('../',import.meta.url)),read=p=>readFileSync(resolve(root,p),'utf8');
const host=read('src-tauri/src/rw_gpu_managed_viewport.rs'),native=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp');
test('III-PERF native transform block checks owner order and generation; immutable old snapshot',t=>{
 if(runPortableCppQa({root,source:resolve(root,'tests/native/rw_perf_scene_update_portable.cpp'),label:'III-PERF transform block'})!=='PASS')t.skip('portable compiler unavailable');
});
test('III-PERF managed drag is admitted only on exact base, mode, canonical owner set and generation',()=>{
 const eligibility=host.split('let transform_only=')[1].split('let change_scene=')[0];
 for(const x of ['session.bound','!restore_material','!input.material_preview_active','matches!(mode,10|11)','input.preview_geometry.is_none()','session.transform_base_key==base_key','session.native_scene_revision!=0','w.revision<=session.revision','session.revision<=revision','session.preview_matrices.is_some()'])assert(eligibility.includes(x),x);
 const branch=host.split('if transform_only{')[1].split('// No geometry evaluation')[0];
 assert.match(branch,/production_connection\(\)/);assert.match(branch,/preview_world_matrices/);assert.doesNotMatch(branch,/prepare_cached_material_scene|assemble_authoritative_wire_scene|scene_to_draw|with_request/);
 assert.match(host,/let change_scene=scene_changed&&!transform_only/);assert.match(host,/next_native_revision=session.module.transforms/);assert.match(host,/session.module.abort\(session.id\);session.scene_key.clear\(\);session.transform_base_key.clear\(\)/);
});
test('III-PERF DComp transform ingress shares geometry and retains last-presented and FINAL owner rows',()=>{
 const b=native.split('rw_gpu_dcomp_session_set_transforms_v1(uint64_t')[1].split('rw_gpu_dcomp_session_set_camera_v1')[0];
 for(const x of ['h->batching','state.scene_revision!=expected','rw_scene_transform_update::prepare','std::make_shared<Snapshot>(*h->current)','next->transform_instances','++next->state.scene_revision','h->publish'])assert(b.includes(x),x);
 assert.doesNotMatch(b,/Snapshot::capture|make_shared<Geometry>|compiled_material/);assert.match(native,/return s.transform_instances\?\*s.transform_instances:s.geometry->instances/);assert.match(native,/View finalCompiled\(geo.compiled_material.get\(\)\)/);
});
test('UMP scene cache retains static/live/composition discrimination and exact authority',()=>{
 const s=read('src-tauri/src/live_generator_runtime.rs'),b=s.split('pub(crate) enum ScenePreparation')[1].split('/// UMP interactive graph preview')[0];
 for(const x of ['Self::Static(d)=>(None,true,SceneGeneratorSources::default(),Some(d.clone()))','Self::Live(l,d)=>(None,false,l.clone(),d.cloned())','Self::Composition(p)=>(Some(p.clone()),false,SceneGeneratorSources::default(),None)','(Some(_),_,_)=>Err','pilot.session().session_id.clone()','pilot.session().workspace.uid.clone()','owners=scene.instances.iter()','cache.get_or_prepare','material_workspace_compiled::prepare_project_scene_for_owners','prepare_combined(service,pilot,d,drafts,&users,&rows)','material_composition_host::prepare_scene'])assert(b.includes(x),x);
 assert.match(b,/return Err\("MAT_GRAPH_RENDER_ASSIGNMENT_MISMATCH"/);assert.equal((b.match(/if let Err\(e\)=validate_scene_assignment_parity[^\n]*\{cache.clear\(\);return Err\(e\);\}/g)||[]).length,2);
 assert.doesNotMatch(b,/camera_key|preview_world_matrices|scene_revision/);
});
test('III-PERF resident projection is private native and cold hash/budget gates stay active',()=>{
 assert.match(native,/next_material_projection/);assert.match(native,/compiled_full_token/);assert.match(native,/compiled_live_token/);assert.match(native,/rw08_host_prepare_compiled_scene_resident_v1/);
 const b=raster.split('void prepare_compiled_material(')[1].split('void draw(')[0];
 for(const x of ['compiled_resident_token==token','compiled_instance_count==packet.instance_count','!base_color_images[i]','compiled_resident_token=0','!verified&&!rw_artifact_stage::d3d12::verify_payload_sha256','GetCopyableFootprints','GetResourceAllocationInfo','compiled_resident_token=token'])assert(b.includes(x),x);
 assert.match(raster,/session->resident_preview_session\|\|!token/);assert.match(raster,/!session->resident_preview_session\|\|!r/);assert.match(raster,/resident_token&&\(!compiled\|\|finalReference\|\|finalAdaptive\)/);
});

test('III-PERF-B commit lineage is derived only from successful authoritative transforms and exact Undo/Redo comparison',()=>{
 const doc=read('src-tauri/src/editor_document.rs'),cmd=read('src-tauri/src/editor_document/commands.rs');
 assert.match(doc,/transform_span\.filter\(\|\(_,end\)\|\*end==current\)/);
 assert.match(doc,/eligible&&from\.checked_add\(1\)==Some\(to\)/);
 assert.match(doc,/touch_registry\(&mut self\).*transform_span=None/);
 const comparison=doc.split('fn same_non_transform_document')[1].split('pub fn objects')[0];
 for(const field of ['d.revision=0','o.position=[0.;3]','o.rotation=[0.;3]','o.scale=[1.;3]','o.pivot=[0.;3]','serde_json::to_vec(&d)','(Some(a),Some(b))=>a==b'])assert(comparison.includes(field),field);
 assert.match(cmd,/let eligible=matches!\(command.id.as_str\(\),"object.transform_batch"\|"object.set_position"\|"object.set_rotation"\|"object.set_scale"\|"object.set_pivot"\|"object.set_transform"\)/);
 assert.equal((cmd.match(/DocumentState::same_non_transform_document/g)||[]).length,2);
 assert.match(host,/let base_key=format!\([^\n]*geometry_revision/);
 assert.match(host,/let key=format!\([^\n]*revision,base_key,input.preview_transforms/);
 assert.match(host,/guard.execution_geometry_revision\(\)!=geometry_revision/);
 assert.match(host,/let matrices=guard.preview_world_matrices\(&input.preview_transforms,&ids\)\?/);
 assert.match(host,/session.preview_matrices=Some\(matrices\);\s*session.revision=revision/);
 assert.match(host,/FINAL_DOCUMENT_LOCK[^\n]*\n\s*if doc.data.document.revision!=session.revision/);
 assert.match(host,/let job=session.module.start_final[\s\S]*?drop\(doc\);job/);
 assert.match(host,/let committed=\(\|\|[\s\S]*?doc.execution_geometry_revision\(\)!=geometry_revision[\s\S]*?session.module.commit\(session.id\)\?;[\s\S]*?drop\(doc\)/);
});
test('III-PERF-B exact-revision material-only Wire reuse and sealed artifacts preserve cold native admission',()=>{
 const packet=read('engine/rw_kernel_gpu/src/compiled_material_packet.rs'),artifact=read('engine/rw_kernel_gpu/src/compiled_texture.rs');
 const scene=read('src-tauri/src/material_workspace_compiled.rs');
 assert.match(host,/let reuse_wire=!regional_transition&&\(mode==10\|\|mode==11\)&&canonical&&session.scene_canonical&&\s*session.scene.as_ref\(\).is_some_and\(\|wire\|wire.revision==revision\)/);
 assert.match(scene,/impl CompiledWorkspaceScene\{\s*pub\(crate\) fn packet[\s\S]*?TypedMaterialPacket::new_indexed_scene\(&self.images,&self.records,BUDGET,true,self.execution.as_ref\(\),self.indexed.as_deref\(\)\)/);
 assert.match(packet,/pub fn new_verified_scene[\s\S]*?Self::build\(images,maps,budget,true,None,None\)/);
 assert.match(packet,/validate_carrier\(s.header\(\),s.mips\(\)/);
 assert.match(packet,/!compatible\(slot,a\)/);assert.match(artifact,/validate_artifact\(&request,&descriptor,&payload,budget\)\?/);
 assert.match(raster,/!verified&&!rw_artifact_stage::d3d12::verify_payload_sha256/);
});
test('III-PERF-B derived RT streams use exact mesh proof and bounded memory; RT tables use verified actual GPU binding generation',()=>{
 const rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 assert.match(raster,/const bool stream_hit=retain_streams&&mesh_cache_hit&&rt_stream_cache.valid/);
 assert.match(raster,/stream_bytes<=kRtDerivedCacheBytes/);assert.match(raster,/kRtDerivedCacheBytes=32ull\*1024\*1024/);
 assert.match(raster,/if\(use_rt_scene&&!stream_hit\)/);assert.match(raster,/streams.generation=\+\+rt_stream_serial/);
 assert.match(raster,/compiled_rt_binding_generation=0;\s*compiled_resident_token=0/);
 assert.match(raster,/verified&&!heap_changed&&!records_changed&&!dynamic_changed&&!index_changed&&previous_rt_generation/);
 assert.match(rt,/derivedHashHit=derivedStreamGeneration&&derived_stream_generation_==derivedStreamGeneration/);
 assert.match(rt,/boundsHit=derivedStreamGeneration&&cached_bounds_generation_==derivedStreamGeneration/);
 assert.match(rt,/bound_material_generation_=0; \/\/ a new heap/);
 assert.match(rt,/tableHit=compiled&&materialBindingGeneration&&bound_material_generation_==materialBindingGeneration/);
 assert.match(rt,/!tableHit&&i<rw_rt_material_maps::image_limit/);
 assert.match(rt,/if\(!tableHit\|\|cornerChanged\)device_->CreateShaderResourceView/);
});
test('III-PERF-B rolling native timing quantiles reject missing GPU timings and distinguish update kinds',t=>{
 if(runPortableCppQa({root,source:resolve(root,'tests/native/rw_perf_frame_window_portable.cpp'),label:'III-PERF bounded timing window'})!=='PASS')t.skip('portable compiler unavailable');
 assert.match(native,/RW_PERF_WINDOW/);assert.match(native,/prior->geometry!=s->geometry/);assert.match(native,/prior->state.scene_revision!=s->state.scene_revision/);assert.match(native,/kind!=PerfKind::Steady/);
 const publication=native.split('int32_t present(void*')[1].split('void settle(')[0];
 assert(publication.indexOf('rw08_host_publish_v1')<publication.indexOf('lane.queue.push'));
 assert.match(publication,/gpu_n=%u/);assert.match(publication,/lane.total%32u==0u/);
});

test('III-PERF-C bounded priority telemetry and exact descriptor table sharing portable oracle',t=>{
 if(runPortableCppQa({root,source:resolve(root,'tests/native/rw_perf_resource_lifecycle_portable.cpp'),label:'III-PERF-C resource lifecycle'})!=='PASS')t.skip('portable compiler unavailable');
});
test('III-PERF-C telemetry producer never performs synchronous file or stderr I/O and worker holds module lifetime',()=>{
 const log=read('engine/rw_kernel_gpu/runtime/rw_gpu_runtime_log.h');
 const producer=log.split('inline void write(')[1],worker=log.split('inline bool sink(')[1].split('inline void write(')[0];
 assert.match(producer,/std::try_to_lock/);assert.match(producer,/GetModuleHandleExW\(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS/);
 assert.match(producer,/TrySubmitThreadpoolCallback\(drain,work,nullptr\)/);assert.match(producer,/if\(s.active\)return/);
 assert.doesNotMatch(producer,/std::fputs|WaitForSingleObject|fs::|ofstream|Sleep\(/);
 assert.match(worker,/FreeLibraryWhenCallbackReturns\(instance,work.module\)/);
 assert.match(worker,/while\(count<64&&s.queue.pop/);assert.match(worker,/RW_PERF_TELEMETRY_LOSS/);
 assert.match(log,/Queue<Event,512,64>/);assert.match(worker,/fs::rename\(path,previous,ec\)/);
});
test('III-PERF-C AS pool retires only on confirmed submission, exact capacities and private mesh proof',()=>{
 const as=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_unified_rt.h');
 assert.match(as,/kRetiredPoolLimit=64ULL\*1024ULL\*1024ULL/);assert.match(as,/bytes!=required\|\|bytes>kRetiredPoolLimit/);
 assert.match(as,/scene.tlas_action==2&&committed_.tlas&&committed_.tlas.Get\(\)!=scene.tlas.Get\(\)/);
 assert.match(as,/retired_tlas_=std::move\(committed_.tlas\)/);assert.match(as,/retired_scratch_=std::move\(scene.completed_scratch\)/);
 assert.match(as,/take_retired\(retired_scratch_/);assert.match(as,/if\(can_refit\)next.tlas=take_retired\(retired_tlas_/);
 assert.match(as,/mesh_generation&&mesh_generation==committed_.mesh_generation/);assert.match(as,/if\(mesh_proven\)reused=committed_.meshes\[m\];\s*else/);
 assert.match(raster,/unified_rt.record\(list.Get\(\),rt_request,mesh_cache_valid\?mesh_cache_generation:0\)/);
 assert.match(raster,/staging.emplace\(session->unified_rt.record\(session->list.Get\(\),\*scene\)\)/);
 assert.match(raster,/auto& reflection_stage=rt_pending_stage/);assert.match(raster,/if\(SUCCEEDED\(closed\)&&!recording_transaction.in_flight\(\)\)rt_pending_stage.reset/);
 assert.match(raster,/unified_rt.commit\(std::move\(reflection_stage->scene\)\);[\s\S]*?RW_PERF_RTAS_POOL[\s\S]*?reflection_stage.reset/);
});
test('III-PERF-C descriptor generation and primary exact table sharing leave full owner buffer intact',()=>{
 const b=raster.split('void prepare_compiled_material(')[1].split('void draw(')[0];
 assert.match(raster,/beauty_bound_ibl.Get\(\)==ibl&&beauty_bound_shadow.Get\(\)==shadow/);
 assert.match(b,/if\(!verified\)compiled_table_layout=rw_compiled_binding_layout::build\(binding_maps.data\(\),packet.instance_count\)/);
 assert.match(b,/hd.NumDescriptors=rw_raster_material_records::heap_count\(table_count\)/);
 assert.match(b,/const bool copy_common=compiled_common_generation!=beauty_common_generation\|\|heap_changed/);
 assert.match(b,/material_record_buffer=upload\(device.Get\(\),binding_maps.data\(\),bytes\)/);
 assert.match(b,/record.Buffer.FirstElement=i;record.Buffer.NumElements=1/);
 assert.match(raster,/descriptor_offset\(compiled\?compiled_table_layout.owner_to_table\[material_owner\]:i\)/);
 assert.match(raster,/reflected_map_buffer=gas_reflection\?gas_frame->disabled_maps:material_record_buffer/);
 assert.match(raster,/actual_record_hit=compiled\?!perf_compiled_record_upload:primary_map_hit/);
});
test('III-PERF-C sampled scheduler and GPU receipts report actual work separately from display latency',()=>{
 const sched=read('engine/rw_kernel_gpu/runtime/rw_gpu_session.cpp'),rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 assert.match(sched,/if\(p->pending_beauty_update\)\+\+p->coalesced_beauty/);
 assert.match(sched,/pending_beauty_update=false;pending_overlay_update=false;\s*auto fps/);
 assert.match(sched,/if\(generation!=request_generation\)\{\+\+superseded_frames;if\(presented==0\)\+\+published_stale/);
 assert.match(sched,/RW_PERF_SCHEDULER/);assert.match(rt,/last_material_srv_writes_=tableHit\?0u:rw_rt_material_maps::image_limit\+1u/);
 for(const name of ['RW_PERF_RASTER_COST','RW_PERF_RT_BINDINGS','RW_PERF_MATERIAL_BINDINGS'])assert(raster.includes(name));
});

test('III-PERF closure material-only ingress retains only exact accepted geometry and packet identity',()=>{
 const eligibility=host.split('let material_only=')[1].split('let mut transform_rows')[0];
 for(const x of ['input.preview_geometry.is_none()','input.preview_transforms.is_empty()','session.scene_canonical','session.material_base_key==material_base_key','session.revision==revision','session.native_scene_revision!=0'])assert(eligibility.includes(x),x);
 assert.match(host,/scene_to_draw_materials\(wire,&input,mode,&mut session.geometry_pod,session.preview_matrices.as_deref\(\)\)/);
 assert.match(host,/Weak::upgrade.*Arc::ptr_eq\(c,&p\)/);assert.match(host,/if retain_compiled\{submit_scene\(std::ptr::null\(\),None\)/);
 assert(host.indexOf('session.module.commit(session.id)')<host.indexOf('session.accepted_compiled=next_compiled'));
 const pod=read('src-tauri/src/rw_gpu_scene_pod.rs');assert.match(pod,/if retain_geometry\{Arc::new\(GeometryPodBacking\{meshes:Vec::new\(\)\}\)\}else\{cache.prepare\(scene\)\?\}/);
 assert.match(pod,/if !retain_geometry&&/);assert.match(pod,/meshes:if meshes.is_empty\(\)\{ptr::null\(\)\}/);
 for(const x of ['h->current->state.scene_revision!=expected_material_base','d.meshes||d.mesh_count!=prior->meshes.size()','rw_scene_transform_update::same_rows','g->meshes=prior->meshes','g->authored_uv=prior->authored_uv','g->authored_frames=prior->authored_frames','h->current!=material_base','geometry_ingress_bytes=0','g->compiled_full_token=prior->compiled_full_token'])assert(native.includes(x),x);
 assert.match(native,/PerfKind::Material/);
});
test('III-PERF closure FINAL has its own immutable job identity and cold admission remains',()=>{
 assert.match(native,/const uint64_t final_token=finalCompiled.get\(\)\?material_projection_token\(\):0/);
 assert.match(native,/rw08_host_final_resident_scene_v1\([^\n]*final_token\)/);
 assert.match(raster,/compiled_resident_final==final_scope/);assert.match(raster,/compiled_resident_token=token;compiled_resident_final=final_scope/);
 assert.match(raster,/if\(final_resident_scope\)/);assert.match(raster,/resident_token&&\(!compiled\|\|finalReference\|\|finalAdaptive\)/);
 assert.match(raster,/!verified&&!rw_artifact_stage::d3d12::verify_payload_sha256/);
});
test('III-A1 live compiler bypasses temporary bundle; persisted bundle lease remains private and exact',()=>{
 const texture=read('src-tauri/src/material_workspace_texture.rs'),compiler=read('src-tauri/src/material_workspace_compiled.rs'),live=read('src-tauri/src/live_generator_runtime.rs');
 assert.match(texture,/struct VerifiedWorkspaceBundle<B:AsRef<\[u8\]>>\{bytes:B,key:String,manifest:serde_json::Value,base:usize\}/);
 assert.match(texture,/read_bundle\(bytes.as_ref\(\),key\)\?/);assert.match(texture,/!self.matches_key\(&reference.bundle_key\)/);assert.match(texture,/png.len\(\)>max_encoded/);
 assert.match(compiler,/VerifiedWorkspaceBundle::new\(fetch\(&source.bundle_key\)\?,&source.bundle_key\)\?/);
 assert.match(live,/compile_material_lanes\(&r.plan/);assert.match(live,/NativeSceneBuilder::new\(owners\)/);
 assert.doesNotMatch(live,/pack_transient_graph|evaluate_admitted_source|WorkspacePreviewAsset|prepare_live_scene_for_owners/);
 assert.match(live,/RW_PERF_GENERATOR_NATIVE/);assert.match(compiler,/struct ArtifactTable/);
});
test('III-PERF closure completed instance upload joins bounded RTAS pool; pacing captures latest state',()=>{
 const as=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_unified_rt.h'),sched=read('engine/rw_kernel_gpu/runtime/rw_gpu_session.cpp');
 assert.match(as,/retired_instances_=std::move\(scene.completed_instances\)/);assert.match(as,/take_retired\(retired_instances_,instance_bytes,stage,false,next.instance_upload_reused\)/);
 assert.match(as,/bytes\(retired_instances_\)>cap-bytes\(retired_scratch_\)-bytes\(retired_tlas_\)/);
 assert.match(raster,/instance_upload_hit=/);
 assert(sched.indexOf('cv.wait_until(lock,next_frame')<sched.indexOf('auto snapshot=state'));
 assert.match(sched,/return stop\|\|queued_task\|\|!has_state\|\|benchmark_duration_ms\|\|stats.target_fps!=paced_fps/);
 assert.match(sched,/if\(generation!=request_generation\)/);
});

test('interactive material runtime: demand and exact output closure, sealed memory reuse, cadence and timing',()=>{
 const host=read('src-tauri/src/live_generator_runtime.rs'),compiler=read('engine/rw_texture_compiler/src/material_fields.rs'),plan=read('engine/rw_texture_engine/src/plan.rs'),admission=read('engine/rw_texture_engine/src/field_admission.rs'),artifact=read('engine/rw_kernel_gpu/src/compiled_texture.rs'),ui=read('ui/material_editor/components/generator_instance_editor.js');
 assert.match(host,/resolve_outputs\(pilot,i,Some\(&demand\),cache,cancel\)/);assert.match(host,/selected_output_execution_key\(&c.output_id\)/);assert.match(host,/extent=\{\}x\{\} demand=\{\}/);
 assert.match(plan,/rw.pt.outputExecution.local\/1/);assert.match(plan,/keys\[o.field\]/);assert.match(compiler,/validate_lane\(semantic,encoding,ty/);assert.match(compiler,/MAX_RESIDENT_BYTES:u64=64\*1024\*1024/);assert.match(compiler,/None=>self.lookup_artifact\(&request\)\?/);assert.match(compiler,/evaluate_admitted_fields_cached/);assert.match(admission,/checked_add\(cache.limit\(\)\)/);assert.match(artifact,/payload: std::sync::Arc<Vec<u8>>/);assert.match(ui,/function queue\(\)\{if\(controlled\|\|timer!==null/);assert.match(ui,/setTimeout\([\s\S]+?,16\)/);
});

// RC358: source-level regressions. The GPU pixel oracle and native compile
// remain separate Windows acceptance gates, not inferred from these tests.
test('RC358 composition preview uses admitted exact snapshot and resident token, not camera-time compilation',()=>{
 const h=read('src-tauri/src/rw08_material_preview.rs'),cache=read('src-tauri/src/live_generator_runtime.rs');
 const b=h.split('if let Some(graph)=input.composition_preview.take(){')[1].split('if let Some(live)=input.generator_sources.as_ref()')[0];
 for(const x of ['production_connection()','prepare_cached_graph_preview','resident_preview_packet()','native::render_resident(input,selected,r,prepared.token)','prepared_hit=Some(hit)','prepare_ms=Some(prepare_ms)'])assert(b.includes(x),x);
 assert.doesNotMatch(b,/material_composition_host::prepare\(/);
 const k=cache.split('pub(crate) fn prepare_cached_graph_preview')[1].split('#[cfg(test)]')[0];
 for(const x of ['pilot.session().session_id.clone()','pilot.session().workspace.uid.clone()','ScenePreparation::Composition(&preview.project)','vec![Some(preview.material_id.clone())]','cache.get_or_prepare(key','material_composition_host::prepare_preview(preview,pilot,&service)','next_token()?','PT_BUSY'])assert(k.includes(x),x);
 assert.doesNotMatch(k,/angle|pitch|zoom|lighting/);
 assert.match(h,/GRAPH_PREVIEW.lock\(\).map_err\(\|_\|"PT_WORKER_FAILED"\)\?=None;\*PROCEDURAL_DRAFT.lock\(\).map_err\(\|_\|"PT_WORKER_FAILED"\)\?=None;native::close/);
});
test('RC358 dynamic-only RT materials use actual metric corner UV; ordinary untextured path stays guarded',()=>{
 const shader=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_material_maps.hlsli'),exec=read('engine/rw_kernel_gpu/backends/d3d12_raster/material_execution/rw_material_execution_dynamic.hlsli'),packet=read('engine/rw_kernel_gpu/contracts/texture/rw_material_execution_packet.h');
 const f=shader.split('RW_RT_MaterialFootprint rwRtMaterialFootprint(')[1].split('float4 rwRtMaterialSample')[0];
 assert.match(f,/if\(!rwIndexedOwnerSpatial\(instance,spatial\)\)[\s\S]*?maps.slots\[5\].repeatMM>0\|\|\s*rwDynamicOwnerHasPrograms\(instance\)/);
 assert.match(f,/if\(count>=3u&&corner<=count-3u\)/);assert.match(f,/a.uvMetric\*bary.x\+b.uvMetric\*bary.y\+c.uvMetric\*bary.z/);
 const d=exec.split('bool rwDynamicOwnerHasPrograms(')[1].split('bool rwDynamicEvaluate(')[0];
 for(const x of ['owner==0xffffffffu','rwDynamicReadHeader(h)!=RW_VM_ACTIVE','owner>=h.x','16u+owner*24u','Load4(offset)','Load2(offset+16u)','0xffffffffu'])assert(d.includes(x),x);
 assert.match(packet,/sizeof\(Slots\)==24/);assert.match(packet,/out\[0\]=legacy_owners/);assert.match(packet,/canonical_only\?0u:e->owner_count/);
 assert.match(raster,/collect_rt_corners=use_rt1b&&\(textures\|\|compiled\|\|frames\|\|gas\)/);
 // S236: contextual mixed texture/GAS programs require the same metric corners.
 // With gas absent the ordinary untextured guard is unchanged.
 assert.match(raster,/collect_material_corners=collect_rt_corners\|\|collect_reflected_corners/);
 assert.match(raster,/if\(collect_rt_corners\)reflection_material_corners\.push_back/);
 assert.match(shader,/rwDynamicEvaluate\(instance,0u,f.uvMetric,f.dx,f.dy/);
});

// S236 source routing only. The actual D3D12/DXC and pixel oracle stay separate.
test('S236 GAS execution carries authored corner UV/frame into actual Raster and RAW107 hits',()=>{
 const rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const shader=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_material_maps.hlsli');
 const hit=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 assert.match(raster,/rw_gpu_raster_draw_captured_gas_workbench_v1[\s\S]*?draw_beauty_sample\(id,draw,beauty,out,false,false,nullptr,uv,uv_uids,frames,nullptr,nullptr,nullptr,0,false,regional,&gas\)/);
 assert.match(raster,/!regional_v2&&!compiled&&!gas&&\(uv\|\|uv_uids\|\|frames\)/);
 assert.match(raster,/rw_authored_uv_cache::prepare\(\*uv,request,uv_uids/);
 assert.match(raster,/rw_authored_frame_cache::prepare\(\*frames,\*uv,request,frame_uv/);
 assert.match(rt,/if\(authoredFrames&&\(!rt3c2b_enabled_\|\|!rw_rt_material_maps::rt_view/);
 assert.match(shader,/rwHitCornerSpanValid\(gasCornerCount,corner\)/);
 assert.match(hit,/materialFootprint.gasHit.mesh==0xffffffffu\|\|rwIndexedOwnerStatus\(materialOwner\)!=RW_INDEX_OWNER_ACTIVE/);
 assert.match(smoke,/RW_GAS_QA_AUTHORED_FRAME_PARITY/);
 assert.match(smoke,/RW_GAS_QA_STALE_FRAME_ADMITTED/);
 // WB17: ambient-only color isolation cannot prove an authored normal change.
 const fixture=read('engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_gas_raster_qa.h');
 assert.match(fixture,/void enable_frame_lighting\(\)\{beauty.lighting_mode=1u;beauty.ambient=\.15f;beauty.environment=0.f;beauty.key=1.5f;beauty.fill=0.f;beauty.rim=0.f;\}/);
 assert.match(smoke,/if\(!dxr\)f.enable_frame_lighting\(\);[\s\S]*?const auto ordinary=capture\(false,/);
 assert.match(smoke,/if\(uniform_frame_changed<64u\)throw std::runtime_error\("RW_GAS_QA_UNIFORM_FRAME_NOT_EXECUTED"\)/);
 assert.match(smoke,/if\(frame_changed<64u\)throw std::runtime_error\("RW_GAS_QA_AUTHORED_FRAME_NOT_EXECUTED"\)/);
 assert.match(smoke,/if\(frame_parity_errors\)throw std::runtime_error\("RW_GAS_QA_AUTHORED_FRAME_PARITY"\)/);
});

// S236 independent Coat direction is consumed by both actual shading targets.
// This complements the native scalar/admission oracle; it is not GPU evidence.
test('S236 independent Coat shares frame, support and projected measure across actual consumers',()=>{
 const sh='engine/rw_kernel_gpu/backends/shared/';
 const lobes=read(sh+'rw_opaque_lobes.hlsli'),frame=read(sh+'rw_property_index_read.hlsli');
 const rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
 const pixel=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster.hlsl');
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 assert.match(frame,/bool rwIndexedIndependentCoatFrame\(/);
 assert.match(pixel,/rwIndexedIndependentCoatFrame\(dynamicRow,normalize\(input.worldNormal\)/);
 assert.match(rt,/rwIndexedIndependentCoatFrame\(materialOwner,originalN/);
 assert.equal([...rt.matchAll(/rwOpaqueCoatDirection\(n,v,coatParams,/g)].length,4);
 assert.match(lobes,/rwOpaqueCoatProjectedRatio\(nv,nl,cv,cl\)/);
 assert.equal([...lobes.matchAll(/rwOpaqueCoatSupported\(/g)].length,3);
 assert.match(smoke,/RW_GAS_QA_COAT_CONTEXT_PARITY/);
 assert.match(smoke,/RW_GAS_QA_COAT_FRAME_NOT_EXECUTED/);
});

test('S236 GAS regional Beauty Reflection consumes exact MAS hit and canonical VM in existing post pass',()=>{
 const post=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_post.hlsl');
 const maps=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_beauty_reflection_maps.hlsli');
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 for(const x of ['ReflectionRegionalSurfaces : register(t135)','rwRtResolveRegional(','rwGasDxrHit(','query.CommittedGeometryIndex()','query.CommittedPrimitiveIndex()','query.CommittedTriangleBarycentrics()'])assert(post.includes(x),x);
 for(const x of ['RW_ReflectionGas : register(t136)','rwDynamicEvaluateGasProgram('])assert(maps.includes(x),x);
 for(const x of ['rw_rt_regional_surfaces::append(','gas_reflection?gas_post_root.Get():post_root.Get()','gas_reflection?gas_post_pso.Get():','RW_GAS_REFLECTION_NOT_RECORDED','target_opaque_context_admitted','reflected_maps.recorded&&!gas_reflection'])assert(raster.includes(x),x);
 assert(smoke.includes('--gas-reflection-workbench'));
});

// Actual consumers, not a second frame-only evaluator. Keep the receiver guide
// on the same normal as the existing primary Beauty calculation.
test('S236 explicit World Base uses same admitted frame in Raster guide, RAW107 and regional Reflection',()=>{
 const sh='engine/rw_kernel_gpu/backends/shared/';
 const frame=read(sh+'rw_property_index_read.hlsli'),gate=read(sh+'rw_property_index_table.h');
 const pixel=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster.hlsl');
 const rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
 const reflected=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_beauty_reflection_maps.hlsli');
 assert.match(gate,/world_base=independent_frames&&tangent\(37u\)&&world_ts/);
 assert.match(gate,/world_ts=lookup[\s\S]*?ts.kind==5u[\s\S]*?ts.tag==2u/);
 assert.match(frame,/normalTS.tag==2u\|\|/);
 assert.match(frame,/rwIndexedIndependentFrame\(owner,37u,38u,/);
 assert.match(frame,/if\(baseNormal.tag==1u\)\{[\s\S]*?return rwIndexedStrictTangent\(n,source.uniformValue.xyz,t\)/);
 assert.match(frame,/return rwIndexedStrictTangent\(n,preferred,t\);/);
 for(const source of [pixel,rt,reflected]){assert.match(source,/rwIndexedExplicitBaseNormal\(/);assert.match(source,/rwIndexedIndependentBaseFrame\(/);}
 assert.match(pixel,/o\.normalOct=rwOctEncode\(resolvedN\)/);
 assert.match(rt,/n=resolvedN;explicitT=resolvedT/);
 assert.match(reflected,/n=resolvedN;explicitT=resolvedT/);
 const rtMaps=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_material_maps.hlsli');
 for(const source of [pixel,rtMaps,reflected])assert.match(source,/rwMaterialComposeWorldNormal\(/);
 assert.match(rt,/if\(worldBase\)baseSpec.tangent=explicitT/);
 assert.match(pixel,/baseSpec.tangent=explicitT/);
 assert.match(reflected,/baseSpec.tangent=explicitT/);
});

// The production Host must not use a caller-provided fixture or re-capture
// the immutable GAS bank on every worker frame. Source-level integration only.
test('S236 authorized graph installs a pinned native contextual scene and worker consumes it',()=>{
 const host=read('src-tauri/src/rw_gpu_managed_viewport.rs'),compose=read('src-tauri/src/material_composition_host.rs');
 const dcomp=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),adapter=read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp');
 assert.match(compose,/fn prepare_context_scene[\s\S]*?validate_authorized[\s\S]*?lower_batch_semantic[\s\S]*?prepare_regional_authored_surfaces/);
 assert.match(host,/context.with_pinned_candidate_request/);assert.match(host,/std::ptr::eq\(plan,pinned\)/);
 assert.match(host,/RW_GPU_GAS_CANDIDATE_DLL_REQUIRED/);
 assert.match(dcomp,/if\(gas\)\{[\s\S]*?pinned.scene_revision=next->state.scene_revision\+1u/);
 assert.match(dcomp,/g->gas=std::shared_ptr<void>\(handle,rw08_host_release_gas_workbench_v1\)/);
 assert.match(dcomp,/geo.gas.get\(\)/);assert.match(adapter,/rw_gpu_raster_draw_captured_gas_workbench_v1/);
 assert.match(raster,/rw_gpu_raster_draw_gas_workbench_v2[\s\S]*?rw_gpu_raster_capture_gas_workbench_v1[\s\S]*?rw_gpu_raster_draw_captured_gas_workbench_v1/);
});

// The same immutable managed snapshot must survive a FINAL job. A source-route
// assertion is not a hardware receipt; actual physical HDR is checked by smoke.
test('S236 captured GAS FINAL uses existing exclusive worker and bounded canonical dispatch',()=>{
 const host=read('src-tauri/src/rw_gpu_managed_viewport.rs'),compose=read('src-tauri/src/material_composition_host.rs');
 const dcomp=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp'),adapter=read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp');
 const rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h'),smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 assert.match(dcomp,/FinalJob job;job.source=h->current/);
 assert.match(dcomp,/const auto& source=\*job.source;const auto& geo=\*source.geometry/);
 assert.match(dcomp,/rw_final_job::regional_admitted\(bool\(geo.regional\),gas,raw,/);
 assert.match(dcomp,/rw08_host_final_gas_workbench_v2\(h.backend,&draw,&b.base,&info,&regional,geo.gas.get\(\)/);
 assert.match(dcomp,/if\(geo.gas\)return -4;/);
 assert.match(adapter,/rw_gpu_raster_final_captured_gas_workbench_v1/);
 assert.match(raster,/draw_beauty_sample\(id,draw,beauty,out,true,false,[^;]*regional,&gas\)/);
 assert.match(rt,/gas_final_supported\(maxIndirectDepth,finalAdaptive\)/);
 assert.match(host,/session.final_composition_ready=next_context_final\|\|/);
 assert.match(compose,/MAT_PREVIEW_REQUIRES_ASSIGNED_SCENE_GEOMETRY/);
 for(const token of ['--gas-final-workbench','RW_GAS_FINAL_QA_PIN_CHANGED','RW_GAS_FINAL_QA_ATTRIBUTE_NOT_EXECUTED','RW_GAS_FINAL_QA_INVALID_DEPTH_ADMITTED','_physical_hdr.f32le','RW_GAS_FINAL_QA_ADAPTIVE_NOT_EXECUTED','RW_GAS_FINAL_QA_GUIDE_WITNESS'])assert(smoke.includes(token),token);
});

// Actual document/authoring route, not a swatch with fabricated attributes.
test('S236 assigned GAS Preview shares authorized UMP and native Raster preview session',()=>{
 const host=read('src-tauri/src/rw08_material_preview.rs'),compose=read('src-tauri/src/material_composition_host.rs'),pod=read('src-tauri/src/rw_gpu_editor_adapter.rs');
 const native=read('engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host.cpp'),smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp'),ui=read('ui/material_editor/components/material_preview.js');
 assert.match(host,/capture_photometric_scene\(&doc,revision,&graph.project\)/);
 assert.match(host,/prepare_context_scene\(&graph.project,&plan,/);
 assert.match(host,/with_pinned_candidate_request\(\|packet,gas,pinned\|/);
 assert.match(host,/fresh\(\)\?;crate::rw_gpu_editor_adapter::managed::material_preview_final_check/);
 assert.match(host,/fresh\(\)\?;if let Some\(p\)=frame.performance/);
 assert.match(compose,/validate_scene_assignment_parity\(&crate::live_generator_runtime::ScenePreparation::Composition\(project\)/);
 assert.match(pod,/scene_to_draw\(&wire,&input,10,&mut cache\)/);
 assert.match(native,/assigned_camera\(draw,\*regional,owner,angle,pitch,zoom/);
 assert.match(native,/rw_gpu_raster_draw_captured_gas_workbench_v1\(preview_raster,/);
 assert.match(native,/if\(preview_context&&!preview_close_unlocked\(\)\)/);
 assert.match(raster,/resident_preview_session&&\(gas_dxr\|\|gas_reflection\|\|finalReference\)/);
 assert.match(ui,/NATIVE GPU · ASSIGNED GEOMETRY · GAS/);
 assert.match(smoke,/--gas-preview-workbench/);assert.match(smoke,/RW_GAS_PREVIEW_QA_ATTRIBUTE_NOT_EXECUTED/);
});

// DEV_57 candidate DXC stopped at the private shared GAS reader, which was
// not scanned by the previous top-level .hlsl-only lexical check.
test('S236 GAS HLSL keyword guard covers private shared includes and all render consumers',()=>{
 const bad='uint f(uint triangle){return triangle;}\nstruct Hit {uint instance,mesh,triangle,owner;};\nuint g(Hit h){return h.triangle;}';
 assert.deepEqual(findReservedHlslIdentifiers(bad).map(x=>[x.keyword,x.line]),[['triangle',1],['triangle',1],['triangle',2],['triangle',3]]);
 assert.deepEqual(findReservedHlslIdentifiers('void GS(triangle Vertex vertices[3]){} // uint triangle;\nstruct Hit{uint originalPrimitive;};'),[]);
 const reader=read('engine/rw_kernel_gpu/backends/shared/rw_gas_read.hlsli');
 assert.match(reader,/struct RWGasHit \{uint instance,mesh,originalPrimitive,owner;/);
 assert.match(reader,/hit\.originalPrimitive=first\+primitive/);
 assert.match(reader,/hit\.originalPrimitive=primitive/);
 const scanned=scanHlslIdentifiers(root);assert.ok(scanned.files>12);assert.deepEqual(scanned.issues,[]);
});

// Actual upload authority is SHA-256 over all tight mips, not a synthetic key.
test('S236 GAS Fixed NormalTS fixture has an exact payload digest and explicit stage diagnostics',()=>{
 const fixture=read('engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_gas_raster_qa.h');
 const digest=fixture.match(/normal_hash\[32\]=\{([^}]+)\}/)[1].split(',').map(x=>Number(x.trim()));
 const pixels=fixture.match(/normal_pixels\[p\]=(\d+)u;normal_pixels\[p\+1u\]=(\d+)u;normal_pixels\[p\+2u\]=(\d+)u;normal_pixels\[p\+3u\]=(\d+)u;/).slice(1).map(Number);
 assert.match(fixture,/plan_layout\(3u,4u,4u,/);assert.match(fixture,/normal_layout.count==3u&&normal_layout.tight_bytes==84u/);
 assert.equal(Buffer.from(digest).toString('hex'),createHash('sha256').update(Buffer.from(Array.from({length:21},()=>pixels).flat())).digest('hex'));
 assert.match(raster,/!rw_artifact_stage::d3d12::verify_payload_sha256\(rw_artifact_ffi::view\(a\)\)\)throw std::runtime_error\("RW_GAS_STAGE_IMAGE_HASH"\)/);
});
test('S236 GAS frame derivatives precede divergent hit validation and preserve context normal identity',()=>{
 const pixel=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster.hlsl');
 const frame=read('engine/rw_kernel_gpu/backends/shared/rw_property_index_read.hlsli');
 const entry=pixel.split('GasBeautyHDRTargets PSBeautyHDRGas(')[1].split('#endif')[0];
 assert.ok(entry.indexOf('const float3 geometricCross=cross(ddx(input.worldPosition),ddy(input.worldPosition))')<entry.indexOf('if(cameraPosition.w'));
 assert.match(entry,/rwBeautyLinear\(input,hit,geometricCross,o.reflectionFrames,o.reflectionWeights\)/);
 assert.equal([...pixel.matchAll(/float3 geomN=geometricCross;/g)].length,2);
 const independent=frame.split('bool rwIndexedIndependentFrame(')[1].split('bool rwIndexedIndependentCoatFrame(')[0];
 assert.match(independent,/if\(normalSource.tag==4u\)n=contextN;/);
 assert.match(independent,/if\(normalSource.tag==1u\)n=normalize\(n\);/);
});
test('S236 GAS failure receipts preserve HRESULT and fence, diagnostics restricted to hardware QA',()=>{
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 assert.match(raster,/RW_GPU_FENCE_NOT_CONFIRMED_SESSION_REOPEN_REQUIRED;hr=0x%08X;exp=%llu;obs=%llu/);
 assert.match(raster,/GetEnvironmentVariableW\(L"RW_GPU_GAS_QA_DIAGNOSTICS"/);
 assert.match(raster,/GetAutoBreadcrumbsOutput/);assert.match(raster,/GetPageFaultAllocationOutput/);
 assert.match(smoke,/rfind\(L"--gas-",0\)==0/);
 assert.match(smoke,/SetAutoBreadcrumbsEnablement\(D3D12_DRED_ENABLEMENT_FORCED_ON\)/);
 assert.match(smoke,/if\(coat_parity_errors\)throw std::runtime_error\("RW_GAS_QA_COAT_CONTEXT_PARITY"\)/);
 assert.match(smoke,/if\(d>1\)\+\+coat_parity_errors/);
});

test('S236 GAS DXR candidate state is deferred until a validated contextual ray draw',()=>{
 const rt=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_property_index.hlsli');
 const state=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const init=state.split('void initialize(ID3D12Device*')[1].split('ComPtr<ID3D12Resource> make_trace_sbt(')[0];
 const ensure=state.split('void ensure_gas_state(){')[1].split('void ensure_final_long_path_pso(){')[0];
 assert.doesNotMatch(rt,/\[noinline\]/);
 assert.doesNotMatch(init,/gas_state_\s*=/);
 assert.equal((init.match(/CreateStateObject\(/g)||[]).length,1);
 assert.match(init,/sbt_=make_trace_sbt\(state_\)/);
 assert.match(state,/heap_count\+\(gas_root_\?1u:0u\)/);
 assert.match(raster,/beauty->lighting_mode==0u&&rt1b.gas_configured\(\)/);
 assert.match(raster,/if\(gas_dxr\)rt1b.ensure_gas_state\(\)/);
 assert.match(ensure,/if\(gas_available\(\)\)return/);
 assert.match(ensure,/auto table=gas_probe_\?make_trace_sbt\(state,symbols\[0\],symbols\[1\]\):make_trace_sbt\(state\);[\s\S]*gas_state_=std::move\(state\);gas_sbt_=std::move\(table\)/);
 for(const x of ['[GAS DXR STATE BEGIN]','[GAS DXR STATE CREATED]','[GAS DXR STATE READY]','[GAS DXR RECORD]'])assert(state.includes(x),x);
 assert.doesNotMatch(ensure,/Get(?:Pipeline|Shader)StackSize/);
});
test('S236 GAS independent Coat display witness keeps both parity and world-frame thresholds',()=>{
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 const fixture=read('engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_gas_raster_qa.h');
 assert.match(smoke,/f.activate_coat\(!dxr\)/);
 assert.match(smoke,/coat_witness_direction\(\)/);
 assert.match(fixture,/frame_witness\?append_uniform\(\*bank,\{2.5f,0.f,0.f,0.f\}\)/);
 assert.match(smoke,/if\(coat_world_diagnostic\)throw std::runtime_error\("RW_GAS_QA_COAT_WORLD_DIAGNOSTIC"\)/);
 assert.match(smoke,/if\(coat_changed_right<64u\|\|\(!dxr&&coat_changed_left<64u\)\)/);
 assert.match(smoke,/if\(coat_parity_errors\)throw std::runtime_error\("RW_GAS_QA_COAT_CONTEXT_PARITY"\)/);
});

test('S236 DXR isolation uses separate QA-only SBT exports and actual reader witnesses',()=>{
 const state=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const ray=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 const tail=ray.split('// S236 WB22: engineering-only isolated DXR exports.')[1];
 assert.ok(tail);assert.match(state,/RW_GPU_GAS_DXR_QA_PROBE/);assert.match(state,/RW_GAS_DXR_QA_PROBE_RAW107_ONLY/);
 assert.match(state,/if\(!gas_probe_\)hit.AnyHitShaderImport=symbols\[3\]/);
 assert.match(tail,/TraceRay\(Scene,RAY_FLAG_FORCE_OPAQUE/);assert.match(tail,/RW_RT6_Coverage\[pixel\]=float2\(0,0\)/);
 assert.match(tail,/rwGasSample\(RW_RT_Gas/);assert.match(tail,/rwRtIndexedEvaluate\(owner,1u,f,value\)/);
 assert.match(smoke,/RW_GAS_DXR_QA_PROBE_PIXEL_WITNESS/);assert.match(smoke,/if\(left\|\|right<64u\)/);assert.match(smoke,/RW_GAS_DXR_QA_SMALL_PARITY/);
 assert.match(smoke,/f.draw.width=64u;f.draw.height=32u/);
});

test('S236 GAS full closest-hit resolves canonical properties through one bounded VM dispatch loop',()=>{
 const maps=read('engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_material_maps.hlsli');
 const ray=read('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
 const batch=maps.split('bool rwRtGasResolveMaterial(')[1].split('#endif')[0];
 const ids=batch.match(/const uint ids\[15\]=\{([^}]+)\}/)[1].split(',').map(s=>s.trim());
 assert.deepEqual(ids,['1u','2u','6u','RW_INDEX_BASE_WEIGHT','RW_INDEX_DIFFUSE_ROUGHNESS','RW_INDEX_SPECULAR_COLOR','RW_INDEX_SPECULAR_WEIGHT','RW_INDEX_SPECULAR_IOR','RW_INDEX_SPECULAR_ANISOTROPY','21u','RW_INDEX_COAT_ROUGHNESS','RW_INDEX_COAT_IOR','RW_INDEX_COAT_COLOR','RW_INDEX_COAT_DARKENING','RW_INDEX_COAT_ANISOTROPY']);
 assert.equal((batch.match(/rwRtIndexedEvaluate\(/g)||[]).length,1);
 assert.match(batch,/\[loop\] for\(uint k=0u;k<15u;\+\+k\)/);
 assert.match(batch,/if\(\(k==9u&&!sampleCoat\)\|\|\(k>9u&&coatWeight<=0.0f\)\)continue/);
 assert.match(batch,/if\(!rwRtIndexedEvaluate\(owner,ids\[k\],f,value\)\|\|!rwIndexedEvaluatedValid\(value\)\)return false/);
 assert.match(batch,/if\(k==9u\)coatWeight=saturate\(value.x\)/);
 assert.match(batch,/rwIndexedBaseSpecParameters\(samples\[4\],samples\[5\],samples\[6\],samples\[7\]\)/);
 assert.match(batch,/rwCanonicalCoat\(samples\[10\],samples\[11\]\)/);
 assert.match(batch,/rwCoatLayerParameters\(coat,samples\[12\],samples\[13\]\)/);
 assert.doesNotMatch(batch,/rwDynamicEvaluate\(|RW_RT_Maps\[/);
 const hit=ray.split('void RW_RT_ClosestHit(')[1].split('// S236 WB22: engineering-only isolated DXR exports.')[0];
 assert.equal((hit.match(/rwRtGasResolveMaterial\(/g)||[]).length,1);
 assert.match(hit,/base=rwIndexedWeightedBase\(base,gasBaseWeight\)/);
 assert.match(hit,/rwAnisoValid\(gasBaseAniso\)/);assert.match(hit,/rwAnisoValid\(gasCoatAniso\)/);
 assert.match(hit,/#ifdef RW_EXEC_ENABLE_GAS_CONTEXT\s*if\(surf.roughCoat.z!=0.0f\)/);
 const probe=ray.split('void RW_GAS_ProbeBatch(')[1];assert.match(probe,/rwRtGasResolveMaterial\(owner,f,true/);assert.match(probe,/coatWeight<=0.0f/);
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');assert.match(smoke,/if\(dxrProbe==4u\)f.activate_coat\(\)/);
});


test('S236 independent Reflection receiver/hit Coat and private guide lifetime',()=>{
 const sh='engine/rw_kernel_gpu/backends/d3d12_raster/';
 const post=read(sh+'raster_post.hlsl'),pixel=read(sh+'raster.hlsl'),maps=read(sh+'rw_beauty_reflection_maps.hlsli'),smoke=read(sh+'raster_smoke.cpp');
 const ray=post.split('float3 rwDxrSceneReflection(')[1].split('float3 rwComposeDxrRadiance(')[0];
 assert.match(ray,/ReflectionLobeWeights.Load/);assert.match(ray,/ReflectionLobeFrames.Load/);assert.match(ray,/lobe==0u\?n:coatNormal/);assert.match(ray,/delta\+=weight\*/);
 assert.doesNotMatch(post.split('float3 rwSceneReflection(')[1].split('float3 rwDxrReflectionSample(')[0],/ReflectionLobeWeights.Load/);
 assert.match(pixel,/reflectionFrames=float4\(rwOctEncode\(cn\),rwOctEncode\(gn\)\)/);
 assert.match(maps,/rwIndexedIndependentCoatFrame\(instanceId,originalN,contextT,worldGeom,hitView/);
 for(const x of ['gas_desc.NumRenderTargets=4','reflection_post_count','gas_reflection_frames.Reset()','gas_reflection_weights.Reset()','RW_GAS_REFLECTION_GUIDE_VRAM_BUDGET','OMSetRenderTargets(4,targets,FALSE,&dsv)','transition(gas_reflection_frames.Get(),D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE)','transition(gas_reflection_weights.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_RENDER_TARGET)'])assert.ok(raster.includes(x),x);
 assert.doesNotMatch(raster,/RW_GAS_REFLECTION_COAT_UNSUPPORTED/);
 for(const x of ['coat_case(true);coat_case(false)','RW_GAS_REFLECTION_QA_COAT_TARGET_OWNER_ISOLATION','RW_GAS_REFLECTION_QA_COAT_RECEIVER_NOT_EXECUTED','RW_GAS_REFLECTION_QA_COAT_TARGET_NOT_EXECUTED','depth=2u;depth<=12u','RW_GAS_FINAL_QA_DEPTH_EMPTY'])assert.ok(smoke.includes(x),x);
});

test('S236 extended FINAL uses matched GAS long state and signed numeric QA remains isolated',()=>{
 const rt='engine/rw_kernel_gpu/backends/rt_beauty/';
 const state=read(rt+'rt1b_shared_device.h'),ray=read(rt+'rt3c2_pathtrace.hlsl');
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 const long=state.split('void ensure_gas_final_long_state(){')[1].split('void ensure_aa33_compose_pso(){')[0];
 assert.match(long,/gas_trace_dxil_\.data\(\)/);assert.match(long,/global\{gas_root_\.Get\(\)\}/);
 assert.match(long,/final_recursion_depth\(rw_rt6_quality::kFinalMaxDepth\)/);
 assert.match(long,/auto table=make_trace_sbt\(state\);[\s\S]*gas_long_state_=std::move\(state\);gas_long_sbt_=std::move\(table\)/);
 assert.match(state,/if\(finalLongPath\)\{if\(gas\)ensure_gas_final_long_state\(\);else ensure_final_long_path_pso\(\);\}/);
 assert.match(state,/gas\?\(finalLongPath\?gas_long_sbt_\.Get\(\):gas_sbt_\.Get\(\)\)/);
 assert.match(ray,/LinearHDRAccum\[pixel\]=float4\(payload.color,asfloat\(payload.rayDepth\)\)/);
 assert.match(state,/gasNumeric\?"diagnostic-FP32":"scene-linear-FP32"/);
 for(const token of ['RW_GAS_NumericOwnerUv','RW_GAS_NumericAttribute','RW_GAS_NumericNormal','RW_GAS_NumericTangent','RW_GAS_NumericBitangent']){assert.ok(ray.includes(token));assert.ok(state.includes(token));}
 for(const token of ['RW_GAS_NUMERIC_CPU_PARITY','RW_GAS_NUMERIC_MISS','RW_GAS_FINAL_QA_CAVITY_DEPTH_NOT_EXECUTED','RW_GAS_FINAL_QA_SAMPLE_RECEIPT','RW_GAS_FINAL_QA_GUIDE_COVERAGE'])assert.ok(smoke.includes(token));
 assert.match(smoke,/maximum>2.e-4f/);assert.match(smoke,/total>=uint64_t\(draw.width\)\*draw.height\*spp/);
});

// Windows RPC headers define small as char; keep the exact two guide draw calls.
test('S236 FINAL guide QA avoids Windows RPC small macro collision',()=>{
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 assert.doesNotMatch(smoke,/\b(?:auto|RwRasterDrawRequestV1)\s+small\b/);
 assert.match(smoke,/auto guideDraw=f\.draw;guideDraw\.width=64u;guideDraw\.height=32u;/);
 assert.match(smoke,/render\(changed\.get\(\),guideDraw,f\.uv_set,f\.frame_set,L"gas_final_long_guides",16u,false,true\)/);
 assert.match(smoke,/render\(changed\.get\(\),guideDraw,f\.uv_set,f\.frame_set,L"gas_final_adaptive_guides",256u,true,true\)/);
});

test('WB27 primary guide proof is private, frame-bound and reads actual MRT resources',()=>{
 const qa=raster.split('void read_gas_primary_qa(')[1].split('void readback(')[0];
 for(const x of ['draw_fence!=gas_qa_primary_fence','revision!=scene_revision','gas_qa_frame_sequence!=frame_sequence','gas_qa_coat_guides','RW_GPU_GAS_QA_DIAGNOSTICS','beauty_normals.Get()','gas_reflection_frames.Get()','gas_reflection_weights.Get()','GetCopyableFootprints','CopyTextureRegion','submit();','gas_qa_readback_pending.Reset()'])assert.ok(qa.includes(x),x);
 assert.match(qa,/D3D12_RESOURCE_STATE_RENDER_TARGET[\s\S]*D3D12_RESOURCE_STATE_COPY_SOURCE/);
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 for(const mode of ['raster','dxr','reflection','preview','final'])assert.ok(smoke.includes('--gas-'+mode+'-cross'));
 assert.match(smoke,/verify_final_numeric_guides/);assert.match(smoke,/verify_domain_hdr/);assert.match(smoke,/verify_domain_display/);
 const authority=read('src-tauri/src/material_composition_host.rs').split('pub async fn rw_material_composition_pcs_transaction(')[1].split('fn hex(')[0];
 assert.ok(authority.indexOf('verify_module_snapshots(pilot,doc)')<authority.indexOf('generator_context_cached('));
 assert.ok(authority.indexOf('verify_module_snapshots(pilot,doc)')<authority.indexOf('if inspect{return Ok(receipt);}'));
});

test('WB28 secondary diagnostics trace actual hit point, preserve ordinary route and share Managed context admission',()=>{
 const load=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
 const shader=load('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl');
 const probe=shader.slice(shader.indexOf('void RW_GAS_SecondaryRayGen()'),shader.indexOf('void RW_GAS_SecondaryOwnerUv('));
 assert.equal((probe.match(/TraceRay\(/g)||[]).length,2);
 assert.match(probe,/hitPoint=ray\.Origin\+distance\*ray\.Direction/);assert.match(probe,/reflect\(ray\.Direction,first\.color\)/);
 assert.match(probe,/InstanceID\(\)==1u/);assert.match(probe,/RayTCurrent\(\)/);
 const native=load('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');assert.match(native,/RW_GPU_GAS_QA_DIAGNOSTICS/);assert.match(native,/gas_probe_>=11u\?L"RW_GAS_SecondaryRayGen"/);
 const fixture=load('engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_gas_raster_qa.h');assert.match(fixture,/inline bool secondary_reference/);assert.match(fixture,/numeric_context\(\);reflection_scene\(\);activate_coat\(true\)/);
 const host=load('src-tauri/src/material_composition_host.rs');assert.match(host,/prepare_context_scene[\s\S]*?seal_context_scene\(&doc,scene/);assert.match(host,/wb28_context_ump_fixture[\s\S]*?material_module_closure[\s\S]*?seal_context_scene\(&doc,original/);assert.match(host,/prepare!\(absent,\|\|false\)/);
 const doc=load('src-tauri/src/editor_document/material_geometry.rs');assert.match(doc,/s236_gas_managed_document_payload_edit_undo_reopen[\s\S]*?wb28_context_ump_fixture\(&plan,&changed,&reopened_plan,&undo,&redo,&restored,&absent\)/);
});

test('WB32 exact captured binding residency publishes only after the actual common fence',()=>{
 const slot=read('engine/rw_kernel_gpu/backends/shared/rw_gas_fenced_binding_slot.h');
 const acquire=raster.split('acquire_gas_binding(const GasDrawContext& gas)')[1].split('void prepare_compiled_material(')[0];
 for(const token of ['recording_transaction.in_flight()','fence->GetCompletedValue()','observed==UINT64_MAX','device->GetDeviceRemovedReason()','gas_resident.find(gas.source,observed)','gas_resident.retire(observed)','stage_gas_binding(gas.source)'])assert.ok(acquire.includes(token),token);
 assert.ok(acquire.indexOf('gas_resident.retire(observed)')<acquire.indexOf('stage_gas_binding(gas.source)'));
 assert.match(slot,/source==source_/);assert.match(slot,/completed!=UINT64_MAX&&completed>=fence_/);assert.match(slot,/completed>fence_/);
 assert.match(raster,/submit\(\);\s*if\(gas\)\{\s*gas_resident\.commit\(gas->source,gas_frame->binding,completed_fence\)/);
 assert.match(raster,/gas_frame\.reset\(\);\s*\}else if\(gas_resident\.retire\(completed_fence\)\)/);
 const binding=read('engine/rw_kernel_gpu/backends/shared/rw_gas_execution_d3d12.h');assert.match(binding,/source_->matches_scene[\s\S]*?source_->matches_native_draw/);
 const smoke=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_smoke.cpp');
 for(const token of ['RW_GAS_RESIDENCY_QA_STALE_ADMITTED','RW_GAS_RESIDENCY_QA_EQUAL_CAPTURE','RW_GAS_RESIDENCY_QA_RT_RESTORE','RW_GAS_RESIDENCY_QA_REFLECTION_RESTORE'])assert.ok(smoke.includes(token));
});
