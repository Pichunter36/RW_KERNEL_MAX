#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod editor_document;
mod render_viewer;
mod material_window;
mod material_texture_import;
mod material_image_decoder;
mod material_texture_storage;
mod material_texture_library;
mod material_published_preview;
mod material_workspace_texture;
mod material_workspace_compiled;
mod live_generator_runtime;
mod material_composition_host;
mod material_workspace_persistence;
mod project_library;
mod procedural_texture_preview;
mod recipe_thumbnail;
mod preview_disk_cache;
mod texture_graph;
mod generator_storage;
mod generator_usage;
mod texture_recipe_catalog;
mod texture_composite_host;
mod procedural_texture_production;
#[cfg(test)]
mod procedural_texture_registry;
mod viewport_settings;
#[cfg(all(windows, feature="native-composition-inprocess"))]
#[path="bin/rw_kernel_document_bridge.rs"]
mod rc17_inline_document;
#[cfg(all(windows, feature="native-composition-inprocess"))]
mod rc17_inprocess_composition;
#[cfg(all(windows, feature="native-composition-launch"))]
mod rc16_composition_entry;
mod rc18_wry_composition;
mod native_beauty;
mod render_scene_adapter;
mod rw_gpu_editor_adapter;
mod rw08_temporal_auto_qa;
mod rw_pilot_session;
#[cfg(all(windows,feature="native-composition-wry"))]
mod rw08_material_preview;
#[cfg(all(windows,feature="native-composition-wry"))]
mod material_gpu_admission;
mod rw08_hdri_library;
use std::sync::{Arc, Mutex};
use serde::Serialize;
use tauri::State;
use tauri::Manager;
use editor_document::{DocumentState,SharedRegistry,SharedOperations};
use rw_kernel::provider_registry::ProviderRegistry;
use rw_kernel::operation_graph::OperationRegistry;
use std::sync::RwLock;

// Compiled-in source identity links the running native EXE to its exact
// pre-Cargo source manifest. The installed EXE/lock hashes are verified by
// scripts/binary_provenance.mjs after publication (not by this command).
#[tauri::command]
fn compiled_source_identity()->Result<serde_json::Value,String>{
 let identity:serde_json::Value=serde_json::from_str(include_str!("../../SOURCE_IDENTITY.json"))
  .map_err(|_|"COMPILED_SOURCE_IDENTITY_INVALID".to_string())?;
 Ok(serde_json::json!({"contract":"RW_KERNEL_MAX_COMPILED_SOURCE_0.1",
  "version":env!("CARGO_PKG_VERSION"),"sourceIdentity":identity}))
}

#[tauri::command]
fn rw_gpu_runtime_log()->Result<rw_kernel_gpu::diagnostics::RuntimeLogSnapshot,String>{
    rw_kernel_gpu::diagnostics::runtime_log_snapshot()
}

#[tauri::command]
fn rw_gpu_temporal_capture_start(full:bool,x:u32,y:u32)->Result<(),String>{
    rw_kernel_gpu::diagnostics::request_temporal_capture(full,x,y)
}
#[tauri::command]
fn rw_gpu_temporal_capture_status()->Result<rw_kernel_gpu::diagnostics::TemporalCaptureSnapshot,String>{
    rw_kernel_gpu::diagnostics::temporal_capture_snapshot()
}

#[derive(Serialize)]#[serde(rename_all="camelCase")]
struct ViewMesh{object_id:String,positions:Vec<f32>,indices:Vec<u32>,revision:u64,topology:rw_kernel::semantic_topology::EvaluatedTopology}
#[derive(Serialize)]#[serde(rename_all="camelCase")]
struct GeometryBatch {revision:u64,document_revision:u64,meshes:Vec<ViewMesh>,removed:Vec<String>,topology_exits:Vec<rw_kernel::topology_provenance::TopologyPublicationExit>,build_ms:f64,cache_hits:usize,built:usize,reused:usize}
#[tauri::command]
fn scene_geometry(state:State<'_,Mutex<DocumentState>>,evaluator:State<'_,Arc<Mutex<rw_kernel::evaluation::GeometryEvaluator>>>)->Result<GeometryBatch,String>{
 let (inputs,document_revision)={let s=state.lock().map_err(|_|"SCENE_LOCK_POISONED".to_string())?;
  (s.geometry_inputs(),s.data.document.revision)};
 evaluate_snapshot(inputs,document_revision,&evaluator)
}
// Geometry delivery is acknowledged only after the WebView actually applies the delta.
// A skipped scheduler result is never counted as published, and will be re-sent.
#[tauri::command]
fn scene_geometry_ack(revision:u64,evaluator:State<'_,Arc<Mutex<rw_kernel::evaluation::GeometryEvaluator>>>)->Result<(),String>{
 evaluator.lock().map_err(|_|"EVALUATION_LOCK_POISONED".to_string())?.acknowledge(revision)
}

// VC5: evaluate the currently committed Object directly, bypassing the incremental
// delta cache. A reused/empty delta is NOT proof that native geometry matches
// the JS DIRECT preview at pointerup.
#[tauri::command]
fn scene_geometry_exact(object_id:String,state:State<'_,Mutex<DocumentState>>)->Result<ViewMesh,String>{
 let input={let doc=state.lock().map_err(|_|"SCENE_LOCK_POISONED")?;
  doc.geometry_input_for(&object_id)?};
 if !input.visible{return Err("DIRECT_OBJECT_NOT_VISIBLE".into())}
 // Read the native geometry revision before transferring ownership of input.object_id.
 // This avoids E0382 (partial move followed by a borrow of input).
 let revision=input.asset_revision();
 let mesh=rw_kernel::evaluation::build_primitive(&input)?;
 let mut positions=Vec::with_capacity(mesh.vertices.len()*3);
 for vertex in mesh.vertices {positions.extend_from_slice(&[vertex.x as f32,vertex.y as f32,vertex.z as f32]);}
 let mut indices=Vec::with_capacity(mesh.faces.len()*3);
 for face in mesh.faces {indices.extend_from_slice(&face);}
 let topology=input.topology_snapshot()?;
 Ok(ViewMesh{object_id:input.object_id,positions,indices,revision,topology})
}
// V2 live authoring: evaluate an ephemeral typed parameter override through
// the SAME Rust construction/geometry path as committed scene_geometry_exact.
// No Document Command, no Undo noise, no mutation of live DocumentState.
#[tauri::command]
fn scene_geometry_preview(object_id:String,parameter_uid:String,value:serde_json::Value,
 state:State<'_,Mutex<DocumentState>>)->Result<ViewMesh,String>{
 let input={let doc=state.lock().map_err(|_|"SCENE_LOCK_POISONED")?;
  doc.preview_parameter_input(&object_id,&parameter_uid,value)?};
 if !input.visible{return Err("DIRECT_OBJECT_NOT_VISIBLE".into())}
 let revision=input.asset_revision();
 let mesh=rw_kernel::evaluation::build_primitive(&input)?;
 let mut positions=Vec::with_capacity(mesh.vertices.len()*3);
 for vertex in mesh.vertices{positions.extend_from_slice(&[vertex.x as f32,vertex.y as f32,vertex.z as f32]);}
 let mut indices=Vec::with_capacity(mesh.faces.len()*3);
 for face in mesh.faces{indices.extend_from_slice(&face);}
 let topology=input.topology_snapshot()?;
 Ok(ViewMesh{object_id:input.object_id,positions,indices,revision,topology})
}
fn evaluate_snapshot(inputs:Vec<rw_kernel::evaluation::GeometryInput>,document_revision:u64,evaluator:&Mutex<rw_kernel::evaluation::GeometryEvaluator>)->Result<GeometryBatch,String>{
 let start=std::time::Instant::now();
 let mut cache=evaluator.lock().map_err(|_|"EVALUATION_LOCK_POISONED".to_string())?;
 let delta=cache.evaluate(&inputs)?;
 let mut meshes=Vec::with_capacity(delta.changed.len());
 for changed in delta.changed {let mut positions=Vec::with_capacity(changed.mesh.vertices.len()*3);for v in changed.mesh.vertices {positions.extend_from_slice(&[v.x as f32,v.y as f32,v.z as f32]);}
  let mut indices=Vec::with_capacity(changed.mesh.faces.len()*3);for f in changed.mesh.faces {indices.extend_from_slice(&f);}
  meshes.push(ViewMesh{object_id:changed.object_id,positions,indices,revision:changed.asset_revision,topology:changed.topology});}
 Ok(GeometryBatch{revision:delta.revision,document_revision,meshes,removed:delta.removed,topology_exits:delta.topology_exits,build_ms:start.elapsed().as_secs_f64()*1000.,cache_hits:delta.cache_hits,built:delta.built,reused:delta.reused})
}


#[derive(Serialize)]#[serde(rename_all="camelCase")]
struct AssetInfo {id:String,kind:String,dimensions:[f64;3],revision:u64,instances:Vec<String>}
#[tauri::command]
fn asset_registry_snapshot(state:State<'_,Mutex<DocumentState>>,registry:State<'_,Mutex<rw_kernel::asset_registry::AssetRegistry>>,providers:State<'_,SharedRegistry>)->Result<Vec<AssetInfo>,String>{
 use rw_kernel::asset_registry::AssetDescriptor;
 let objects={state.lock().map_err(|_|"SCENE_LOCK_POISONED".to_string())?.objects().to_vec()};
 let provider_guard=providers.read().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED".to_string())?;
 let mut reg=registry.lock().map_err(|_|"ASSET_REGISTRY_LOCK_POISONED".to_string())?;
 let mut present=std::collections::BTreeSet::new();
 for o in &objects {
  if let Some(g)=provider_guard.geometry(o).ok().flatten(){
   if let Some(id)=g.asset_id {present.insert(o.id.clone());reg.upsert(AssetDescriptor{id:id.clone(),kind:g.kind,dimensions:g.dimensions})?;reg.bind(&o.id,&id)?;}
  }
 }
 let stale:Vec<String>=reg.bound_objects().into_iter().filter(|id|!present.contains(id)).collect();
 for id in stale {reg.unbind(&id);}
 let mut ids=std::collections::BTreeSet::new();
 for o in &objects{if let Some(g)=provider_guard.geometry(o).ok().flatten(){if let Some(id)=g.asset_id{ids.insert(id);}}}
 let mut result=Vec::new();
 for id in ids {if let Some(r)=reg.record(&id){result.push(AssetInfo{id,kind:r.descriptor.kind.clone(),dimensions:r.descriptor.dimensions,revision:r.revision,instances:r.instances.iter().filter(|x|present.contains(*x)).cloned().collect()});}}
 Ok(result)
}

// S2.4 production async geometry delta evaluation. Only the newest generation is published.
#[tauri::command]
fn scheduler_submit_scene(generation:u64,state:State<'_,Mutex<DocumentState>>,
 evaluator:State<'_,Arc<Mutex<rw_kernel::evaluation::GeometryEvaluator>>>,
 scheduler:State<'_,rw_kernel::scheduler::GeometryScheduler>)->Result<u64,String>{
 let (inputs,document_revision)={
   let doc=state.lock().map_err(|_|"SCENE_LOCK_POISONED".to_string())?;
   (doc.geometry_inputs(),doc.data.document.revision)
 };
 let evaluator=Arc::clone(evaluator.inner());
 scheduler.submit("production.scene".to_string(),generation,
  rw_kernel::scheduler::Priority::Interactive,Box::new(move |token|{
   if token.is_cancelled(){return Err("CANCELLED".into())}
   let result=evaluate_snapshot(inputs,document_revision,&evaluator)?;
   if token.is_cancelled(){return Err("CANCELLED".into())}
   serde_json::to_vec(&result).map_err(|e|format!("GEOMETRY_SERIALIZE:{e}"))
 }))?;
 Ok(generation)
}

// S2.3 asynchronous execution boundary. The existing scene_geometry remains stable until
// async delta publication is integrated; providers can submit arbitrary serialized outputs.
#[derive(serde::Deserialize)]
#[serde(rename_all="camelCase")]
struct SchedulerRequest { key:String, generation:u64, priority:String, payload:Vec<u8> }
#[derive(serde::Serialize)]
#[serde(rename_all="camelCase")]
struct SchedulerResult {key:String,generation:u64,status:String,payload:Option<Vec<u8>>,error:Option<String>}
#[tauri::command]
fn scheduler_submit(request:SchedulerRequest, state:State<'_,rw_kernel::scheduler::GeometryScheduler>)->Result<(),String>{
 use rw_kernel::scheduler::Priority;
 if request.key.is_empty() || request.key.len()>256{return Err("INVALID_SCHEDULER_KEY".into())}
 if request.payload.len()>16*1024*1024{return Err("SCHEDULER_PAYLOAD_TOO_LARGE".into())}
 let priority=match request.priority.as_str(){"interactive"=>Priority::Interactive,"background"=>Priority::Background,_=>Priority::Normal};
 state.submit(request.key,request.generation,priority,Box::new(move |token|{
  if token.is_cancelled(){return Err("CANCELLED".into())}
  // Transport smoke test: future providers install real geometry evaluation closures here.
  Ok(request.payload)
 }))
}
#[derive(serde::Deserialize)]
#[serde(rename_all="camelCase")]
struct GeometryJobRequest {object_id:String,asset_id:String,kind:String,dimensions:[f64;3],generation:u64,priority:String}
#[tauri::command]
fn scheduler_submit_geometry(request:GeometryJobRequest,state:State<'_,rw_kernel::scheduler::GeometryScheduler>)->Result<(),String>{
 use rw_kernel::scheduler::Priority;
 use rw_kernel::evaluation::{GeometryInput,build_primitive};
 if request.object_id.is_empty() || request.object_id.len()>256{return Err("INVALID_OBJECT_UID".into())}
 let priority=match request.priority.as_str(){"interactive"=>Priority::Interactive,"background"=>Priority::Background,_=>Priority::Normal};
 let key=request.object_id.clone();let generation=request.generation;
 let input=GeometryInput{object_id:request.object_id,asset_id:request.asset_id,kind:request.kind,dimensions:request.dimensions,visible:true,profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive:None,topology_scope:None,operation_origin:None};
 state.submit(key,generation,priority,Box::new(move |token|{
  if token.is_cancelled(){return Err("CANCELLED".into())}
  let mesh=build_primitive(&input)?;
  if token.is_cancelled(){return Err("CANCELLED".into())}
  serde_json::to_vec(&mesh).map_err(|e|format!("MESH_SERIALIZATION:{e}"))
 }))
}
#[tauri::command]
fn scheduler_cancel(key:String, state:State<'_,rw_kernel::scheduler::GeometryScheduler>)->Result<(),String>{state.cancel(&key)}
#[tauri::command]
fn scheduler_poll(state:State<'_,rw_kernel::scheduler::GeometryScheduler>)->Vec<SchedulerResult>{
 use rw_kernel::scheduler::CompletionStatus;
 state.drain(64).into_iter().map(|r|{
  let (status,error)=match r.status {CompletionStatus::Ready=>("ready".to_string(),None),CompletionStatus::Cancelled=>("cancelled".to_string(),None),CompletionStatus::Failed(e)=>("failed".to_string(),Some(e))};
  SchedulerResult{key:r.key,generation:r.generation,status,payload:r.payload,error}
 }).collect()
}
#[derive(serde::Serialize)]#[serde(rename_all="camelCase")]
struct SchedulerStatus {queued:usize,running:usize,completed:usize,submitted:u64,cancelled:u64,obsolete:u64,workers:usize}
#[tauri::command]
fn scheduler_status(state:State<'_,rw_kernel::scheduler::GeometryScheduler>)->SchedulerStatus{
 let s=state.stats(); SchedulerStatus{queued:s.queued,running:s.running,completed:s.completed,submitted:s.submitted,cancelled:s.cancelled,obsolete:s.obsolete,workers:s.workers}
}

#[tauri::command]
fn provider_catalog(providers:State<'_,SharedRegistry>)->Result<rw_kernel::provider_registry::RegistrySnapshot,String>{
 Ok(providers.read().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED")?.snapshot())
}
#[tauri::command]
fn provider_set_enabled(provider_id:String,enabled:bool,providers:State<'_,SharedRegistry>,state:State<'_,Mutex<DocumentState>>)->Result<serde_json::Value,String>{
 if provider_id.len()>128||provider_id.trim().is_empty(){return Err("INVALID_PROVIDER_ID".into())}
 providers.write().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED")?.set_enabled(&provider_id,enabled)?;
 let mut document=state.lock().map_err(|_|"SCENE_LOCK_POISONED")?;
 document.touch_registry();
 Ok(serde_json::json!({"scene":document.current_snapshot(),"registry":providers.read().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED")?.snapshot()}))
}
#[tauri::command]
fn operation_catalog(operations:State<'_,SharedOperations>)->Result<rw_kernel::operation_graph::OperationRegistrySnapshot,String>{
 Ok(operations.read().map_err(|_|"OPERATION_REGISTRY_LOCK_POISONED")?.snapshot())
}
#[tauri::command]
fn operation_set_enabled(provider_id:String,enabled:bool,operations:State<'_,SharedOperations>,state:State<'_,Mutex<DocumentState>>)->Result<serde_json::Value,String>{
 if provider_id.is_empty()||provider_id.len()>128{return Err("INVALID_OPERATION_PROVIDER_ID".into())}
 operations.write().map_err(|_|"OPERATION_REGISTRY_LOCK_POISONED")?.set_enabled(&provider_id,enabled)?;
 let mut doc=state.lock().map_err(|_|"SCENE_LOCK_POISONED")?;doc.touch_registry();
 Ok(serde_json::json!({"scene":doc.current_snapshot(),"registry":operations.read().map_err(|_|"OPERATION_REGISTRY_LOCK_POISONED")?.snapshot()}))
}
// RC83-RT4A-HF3: the Agility DATA exports are now defined in a dedicated
// MSVC C object (agility_exports.c) using __declspec(dllexport). The Rust
// linker must retain the object through this real symbol dependency.
// Never rely on #[used], #[no_mangle], or /EXPORT flags alone for the PE table.
#[cfg(all(windows, feature = "native-composition-wry"))]
#[link(name = "rw_rt4_agility_exports", kind = "static")]
extern "C" {
    fn rw_rt4_agility_exports_anchor() -> u32;
}

// Early startup diagnostics must survive Pilot's discarded stdout/stderr.
// Local log only; never dump environment, launch tokens or document payloads.
pub(crate) fn startup_log(stage:&str,detail:&str){
    use std::io::Write;
    let Some(root)=std::env::var_os("LOCALAPPDATA") else{return;};
    let dir=std::path::PathBuf::from(root).join("RW_KERNEL_MAX").join("logs");
    if std::fs::create_dir_all(&dir).is_err(){return;}
    let path=dir.join("startup.log");
    let mut detail=detail.replace('\r'," ").replace('\n'," ");
    for key in ["RW_PILOT_LAUNCH_TOKEN","RW_PILOT_IPC_ENDPOINT"]{
        if let Ok(value)=std::env::var(key){if !value.is_empty(){detail=detail.replace(value.as_str(),"[redacted]");}}
    }
    let detail:String=detail.chars().take(2048).collect();
    let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d|d.as_secs()).unwrap_or(0);
    if let Ok(mut file)=std::fs::OpenOptions::new().create(true).append(true).open(path){
        let _=writeln!(file,"{stamp} pid={} {stage}: {detail}",std::process::id());
    }
}
fn main(){
 let build:serde_json::Value=serde_json::from_str(include_str!("../../SOURCE_IDENTITY.json")).unwrap_or_default();
 startup_log("START",&format!("build={} args_present={} pilot_env_present={}",build["build"].as_str().unwrap_or("UNKNOWN"),std::env::args_os().skip(1).next().is_some(),std::env::var_os("RW_PILOT_LAUNCH_TOKEN").is_some()));
 let previous_hook=std::panic::take_hook();
 std::panic::set_hook(Box::new(move|info|{
    // The payload can contain private user data; log only the code location.
    if let Some(location)=info.location(){startup_log("PANIC",&format!("{}:{}",location.file(),location.line()));}
    else{startup_log("PANIC","location unavailable");}
    previous_hook(info);
 }));
 // This is an actual external call, not a compile-time assertion. It forces
 // link.exe to pull the COFF member containing both exported DATA symbols.
 #[cfg(all(windows, feature = "native-composition-wry"))]
 if unsafe { rw_rt4_agility_exports_anchor() } != 620 {
     startup_log("AGILITY_FAILED","host export anchor invalid");
     eprintln!("[RC83-RT4A][ERROR] Agility SDK host export anchor invalid");
     std::process::exit(36);
 }
 #[cfg(all(windows,feature="native-composition-wry"))]
 if let Err(error)=rc18_wry_composition::verify_noarg_pilot_policy(){
  startup_log("PRESENTATION_POLICY_FAILED",&error);
  eprintln!("[RC18][ERROR] {error}");
  std::process::exit(35);
 }
 // RC17: one EXE owns Rust Document, WebView2 CompositionController and DXR.
 // The native visual tree is created in this process BEFORE any Tauri WebView.
 #[cfg(all(windows, feature="native-composition-inprocess"))]
 if let Some(code)=rc17_inprocess_composition::dispatch(){std::process::exit(code);}
 // RC16: explicit Windows native composition mode, BEFORE Tauri/Wry startup.
 // Normal launch and --legacy-tauri continue unchanged with legacy windowed WebView2.
 #[cfg(all(windows, feature="native-composition-launch"))]
 if let Some(exit_code)=rc16_composition_entry::dispatch(){std::process::exit(exit_code);}
 startup_log("POLICY_OK","begin document and provider initialization");
 startup_log("TEXTURE_PROFILE","saved source profile; transient drafts HIGH");
 let providers:SharedRegistry=Arc::new(RwLock::new(ProviderRegistry::with_builtins()));
 let operations:SharedOperations=Arc::new(RwLock::new(OperationRegistry::with_builtins()));
 let mut pilot_document=DocumentState::with_registry(Arc::clone(&providers),Arc::clone(&operations));
 startup_log("PILOT_BOOTSTRAP_BEGIN","connect and load authoritative document");
 let pilot_session=match rw_pilot_session::PilotSessionState::bootstrap(&mut pilot_document){
  Ok(s)=>s,Err(e)=>{startup_log("PILOT_BOOTSTRAP_FAILED",&e);eprintln!("[ERROR] {e}");std::process::exit(36)}
 };
 startup_log("PILOT_BOOTSTRAP_OK","begin Tauri/Wry");
 // Compile exactly the same common command list for both feature configurations.
 macro_rules! commands { ($($module:ident::$command:ident),*) => { tauri::generate_handler![
  rw_gpu_runtime_log,rw_gpu_temporal_capture_start,rw_gpu_temporal_capture_status,
  project_library::rw_project_library_list,project_library::rw_project_library_peek,project_library::rw_project_library_edit,project_library::rw_project_library_save,project_library::rw_project_library_stage,project_library::rw_project_library_module_interface,project_library::rw_project_library_module_save,project_library::rw_project_library_module_save_selection,
  material_composition_host::rw_smart_surface_inspect,material_composition_host::rw_smart_surface_graph_inspect,material_composition_host::rw_scene_photometric_stage,material_composition_host::rw_scene_photometric_surface,material_composition_host::rw_material_composition_validate,material_composition_host::rw_material_composition_pcs_transaction,material_composition_host::rw_material_field_preview,live_generator_runtime::rw_uss_prepare_candidate,live_generator_runtime::rw_uss_instance_interface,
  render_viewer::window::rw_render_viewer_open,
  material_window::rw_material_editor_open,material_window::rw_material_editor_hide,
  material_texture_import::rw_material_texture_import,material_texture_import::rw_texture_pick_image_path,material_texture_import::rw_texture_pick_import_image,material_texture_storage::rw_texture_import_selected,material_texture_storage::rw_texture_project_settings,material_texture_storage::rw_texture_source_info,material_texture_storage::rw_texture_delete_source,material_texture_library::rw_texture_library_edit,material_texture_storage::rw_texture_stage_source_conversion,material_texture_storage::rw_texture_open_edit_source,material_texture_storage::rw_texture_preview_image_edit,material_texture_storage::rw_texture_commit_image_edit,material_texture_storage::rw_texture_image_histogram,material_texture_storage::rw_texture_export_png,material_texture_storage::rw_texture_export_height_png,material_texture_storage::rw_texture_preview_derived_image,material_texture_storage::rw_texture_commit_derived_image,material_texture_storage::rw_texture_inspect_compiled_mip,material_workspace_texture::rw_material_texture_import_workspace,material_workspace_texture::rw_material_texture_import_set,material_workspace_texture::rw_material_texture_sync_library,
  texture_recipe_catalog::rw_generator_recipe_list,texture_recipe_catalog::rw_generator_recipe_visibility,texture_recipe_catalog::rw_generator_recipe_source,texture_recipe_catalog::rw_generator_recipe_publish,texture_recipe_catalog::rw_generator_recipe_preview,texture_recipe_catalog::rw_generator_recipe_bake,
  generator_usage::rw_generator_usage_snapshot,texture_graph::rw_generator_graph_registry,texture_graph::rw_generator_graph_builtin,texture_graph::rw_generator_graph_preview,texture_graph::rw_generator_graph_pcs_edit,texture_graph::rw_generator_graph_pcs_example,texture_graph::rw_generator_graph_catalog,texture_graph::rw_generator_graph_save,texture_graph::rw_generator_graph_delete_generator,texture_graph::rw_generator_graph_bake,
  recipe_thumbnail::rw_pt_recipe_thumbnail,procedural_texture_preview::rw_pt_builtin_catalog,procedural_texture_preview::rw_pt_preview,procedural_texture_preview::rw_pt_bake_draft,procedural_texture_preview::rw_pt_cancel,
  procedural_texture_production::rw_pt_production_bake,procedural_texture_production::rw_pt_production_discard,procedural_texture_production::rw_pt_production_pending,procedural_texture_production::rw_pt_production_save,procedural_texture_production::rw_pt_production_list,procedural_texture_production::rw_pt_production_open,procedural_texture_production::rw_pt_workspace_catalog,procedural_texture_production::rw_material_texture_verify_set,procedural_texture_production::rw_pt_production_inspect,procedural_texture_production::rw_pt_edit_generator,procedural_texture_production::rw_pt_catalog_presentation,
  viewport_settings::rw_viewport_settings_open,viewport_settings::rw_viewport_settings_hide,
  render_viewer::screenshot::rw_render_viewer_set_viewport_rect,render_viewer::screenshot::rw_render_viewer_capture_visible_viewport,
  render_viewer::screenshot::rw_render_viewer_capture_gpu_viewport,
  render_viewer::hdr_roi::rw_render_viewer_capture_hdr_roi,render_viewer::hdr_roi::rw_render_viewer_list_hdr_rois,render_viewer::hdr_roi::rw_render_viewer_export_hdr_roi,
  render_viewer::hdr_full::rw_render_viewer_final_render,render_viewer::hdr_full::rw_render_viewer_final_status,render_viewer::hdr_full::rw_render_viewer_final_cancel,render_viewer::hdr_full::rw_render_viewer_final_live,
  render_viewer::hdr_full::rw_render_viewer_capture_hdr_full,render_viewer::hdr_full::rw_render_viewer_capture_hdr_beauty,render_viewer::hdr_full::rw_render_viewer_list_hdr_full,render_viewer::hdr_full::rw_render_viewer_export_hdr_full,render_viewer::hdr_full::rw_render_viewer_inspect_hdr_full,
  render_viewer::hdr_full::rw_render_viewer_preview_hdr_full,render_viewer::hdr_full::rw_render_viewer_delete_hdr_full,
  render_viewer::snapshots::rw_render_viewer_store_png,render_viewer::snapshots::rw_render_viewer_list,
  render_viewer::snapshots::rw_render_viewer_load_png,render_viewer::snapshots::rw_render_viewer_export_png,render_viewer::snapshots::rw_render_viewer_delete,
  rw_pilot_session::rw_pilot_session_status,rw_pilot_session::rw_pilot_document_save,
  rw08_temporal_auto_qa::rw08_temporal_auto_status,rw08_temporal_auto_qa::rw08_temporal_auto_control,
  rw_gpu_editor_adapter::rw08_viewport_status,
  rw_gpu_editor_adapter::managed::rw_gpu_managed_status,rw_gpu_editor_adapter::managed::rw_gpu_managed_rt_status,
  rw_gpu_editor_adapter::managed::rw_gpu_managed_update,
  rw_gpu_editor_adapter::managed::rw_gpu_managed_stats,rw_gpu_editor_adapter::managed::rw_gpu_managed_capture_hdr_roi,rw_gpu_editor_adapter::managed::rw_gpu_managed_benchmark,
  rw_gpu_editor_adapter::managed::rw_gpu_managed_stop,
  $($module::$command,)*
  rw08_hdri_library::rw08_hdri_library_list,rw08_hdri_library::rw08_hdri_library_import,
  rw08_hdri_library::rw08_hdri_library_activate,rw08_hdri_library::rw08_hdri_library_remove,
  rc18_wry_composition::rc18_wry_native_status,rc18_wry_composition::rc18_wry_native_frame,
  rc18_wry_composition::rc18_wry_smoke_complete,rc18_wry_composition::rc18_wry_smoke_abort,
  editor_document::scene_snapshot,editor_document::editor_dispatch,editor_document::construction_export_json,editor_document::construction_export_glb,
  provider_catalog,provider_set_enabled,operation_catalog,operation_set_enabled,scene_geometry,scene_geometry_ack,scene_geometry_exact,scheduler_submit_scene,scene_geometry_preview,
  asset_registry_snapshot,compiled_source_identity,native_beauty::native_beauty_status,native_beauty::native_beauty_prepare_scene,native_beauty::native_beauty_set_appearance,native_beauty::native_gpu_backends,native_beauty::native_gpu_select_backend,native_beauty::native_gpu_scene_plan,native_beauty::native_gpu_build_scene,native_beauty::native_gpu_render_debug_frame,native_beauty::native_gpu_incremental_diagnostic,native_beauty::native_gpu_session_start,native_beauty::native_gpu_session_step,native_beauty::native_gpu_session_cancel,native_beauty::native_gpu_beauty_session_start,native_beauty::native_gpu_beauty_session_step,native_beauty::native_gpu_beauty_session_step_binary,scheduler_submit,scheduler_submit_geometry,scheduler_cancel,scheduler_poll,scheduler_status] }; }
 #[cfg(all(windows,feature="native-composition-wry"))]
 let commands: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = commands!(rw08_material_preview::rw08_material_preview_frame,rw08_material_preview::rw08_material_preview_procedural_frame,rw08_material_preview::rw08_image_edit_pbr_frame,rw08_material_preview::rw08_texture_viewer_pbr_frame,rw08_material_preview::rw08_material_preview_close,rw08_material_preview::rw08_material_preview_workspace_frame);
 #[cfg(not(all(windows,feature="native-composition-wry")))]
 let commands: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = commands!();
 let result=tauri::Builder::default()
 .setup(|app| {
   startup_log("TAURI_SETUP_BEGIN","main WebView");
   #[cfg(all(windows, feature="native-composition-wry"))]
   rc18_wry_composition::verify_main_webview_on_ui_thread(app)?;
   startup_log("MAIN_WEBVIEW_SETUP_OK","composition proof requested");
   // A tool-window failure must never make the accepted main editor unlaunchable.
   if let Err(error)=render_viewer::setup(app){
     eprintln!("[VIEW0A][WARN] Render Viewer window unavailable: {error}");
   }
   if let Err(error)=viewport_settings::setup(app){
     eprintln!("[WINDOWS1][WARN] Detached Viewport Settings unavailable: {error}");
   }
   if let Err(error)=material_window::setup(app){
     eprintln!("[MAT1B][WARN] Material Editor unavailable: {error}");
   }
   startup_log("TAURI_SETUP_OK","tool window setup complete");
   Ok(())
 })
 .manage(rc18_wry_composition::WryGpuPresentationState::default())
 .manage(rc18_wry_composition::WryCompositionProof::default())
 .manage(rw_gpu_editor_adapter::RwGpuManagedState::default())
 .manage(Mutex::new(pilot_document))
 .manage(pilot_session)
 .manage(render_viewer::ViewerCaptureState::default())
 .manage(providers)
 .manage(operations)
 .manage(Arc::new(Mutex::new(rw_kernel::evaluation::GeometryEvaluator::new())))
 .manage(Mutex::new(rw_kernel::asset_registry::AssetRegistry::new()))
 .manage(Mutex::new(native_beauty::NativeBeautySession::default()))
 .manage(native_beauty::NativeGpuStepGate::default())
 .manage(Mutex::new(rw_kernel_gpu::GpuModuleRegistry::from_executable()))
 .manage(rw_kernel::scheduler::GeometryScheduler::new(std::thread::available_parallelism().map(|n|n.get().min(4)).unwrap_or(2),256))
 .invoke_handler(commands)
 .on_window_event(|window,event|{
   if window.label()==material_window::MATERIAL_LABEL {
     material_window::handle_event(window,event); return;
   }
   if window.label()==viewport_settings::SETTINGS_LABEL {
     viewport_settings::handle_event(window,event);
     return;
   }
   if window.label()==render_viewer::VIEWER_LABEL {
     render_viewer::handle_viewer_event(window,event);
     return;
   }
   #[cfg(all(windows,feature="native-composition-wry"))]
   if window.label()=="main" {
     if let tauri::WindowEvent::Resized(size)=event {
       rc18_wry_composition::window_extent_changed(window.app_handle(),size.width,size.height);
     }
     if matches!(event,tauri::WindowEvent::Resized(_)|tauri::WindowEvent::ScaleFactorChanged{..}) {
       rc18_wry_composition::window_resized(window.app_handle());
     }
     if let tauri::WindowEvent::CloseRequested{api,..}=event {
       if rw_gpu_editor_adapter::managed::defer_close(window.app_handle()) ||
          rc18_wry_composition::defer_close_if_presenting(window.app_handle()) {
         api.prevent_close();
       }else{
         rc18_wry_composition::shutdown(window.app_handle());
         render_viewer::close_with_main(window.app_handle());
         viewport_settings::close_with_main(window.app_handle());
         material_window::close_with_main(window.app_handle());
       }
     }
   }
   #[cfg(not(all(windows,feature="native-composition-wry")))]
   if window.label()=="main" && matches!(event,tauri::WindowEvent::CloseRequested{..}) {
     render_viewer::close_with_main(window.app_handle());
     viewport_settings::close_with_main(window.app_handle());
         material_window::close_with_main(window.app_handle());
   }
 })
 .run(tauri::generate_context!());
 if let Err(error)=&result{startup_log("TAURI_RUN_FAILED",&error.to_string());}
 else{startup_log("EXIT","Tauri run returned normally");}
 result.expect("RW_KERNEL_MAX failed");
}
