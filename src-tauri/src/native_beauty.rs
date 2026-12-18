//! Native Beauty service boundary.
//!
//! The Tauri IPC never receives the triangle arrays. The scene is assembled
//! on the Rust side from authoritative geometry and stored natively, ready for
//! DXR (primary) and a separately loadable OptiX backend (optional).
//!
//! R6-RC11 implements scene preparation and typed diagnostics, NOT a GPU
//! pipeline. It fails closed: no misleading "RTX available" result is emitted.
use std::sync::{Arc,Mutex};
use serde::Serialize;
use tauri::{Manager,State};
use crate::editor_document::DocumentState;
use rw_kernel::render_scene::assemble_render_scene_with;
use rw_render_contracts::legacy_gpu_scene::{NativeRenderScene,NativeRenderSceneInfo,NativeRenderAppearance};
use crate::render_scene_adapter::kernel_to_gpu_scene;
use rw_kernel_gpu::{encode_binary_frame,GpuBackendInfo, GpuBuildReport, GpuDebugFrame, GpuModuleRegistry, GpuProgressiveSession, GpuSessionFrame, GpuIncrementalDiagnostic, GpuOrbitView};

/// Serializes all Native GPU step calls without keeping the session state
/// mutex locked while a D3D12 fence is pending. Camera changes are coalesced
/// by the client; concurrent diagnostic calls cannot steal the GPU session.
#[derive(Default)]
pub struct NativeGpuStepGate(pub Mutex<()>);

#[derive(Default)]
pub struct NativeBeautySession {
    prepared:Option<Arc<NativeRenderScene>>,
    sequence:u64,
    appearance:Option<NativeRenderAppearance>,
    appearance_epoch:u64,
    applied_appearance_epoch:u64,
    // Only an opaque session token and kernel-owned scene live here.
    // The render algorithm/session accumulation belongs to rw_kernel_gpu.
    render_sequence:u64,
    render_session:Option<GpuProgressiveSession>,
}

#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct NativeBeautyStatus {
    contract:&'static str,
    phase:&'static str,
    native_scene:Option<NativeRenderSceneInfo>,
    generation:u64,
    preview_material_count:usize,
    assigned_objects:usize,
}
impl NativeBeautySession {
    fn status(&self)->NativeBeautyStatus {
        NativeBeautyStatus{
            contract:"rw.kernel.max.native-beauty.service/0.1",
            phase:if self.prepared.is_some(){"scene-prepared"}else{"idle"},
            native_scene:self.prepared.as_ref().map(|s|s.info()),
            generation:self.sequence,
            preview_material_count:self.appearance.as_ref().map(|a|a.materials.len()).unwrap_or(0),
            assigned_objects:self.appearance.as_ref().map(|a|a.assignments.len()).unwrap_or(0),
        }
    }
}

#[tauri::command]
pub fn native_beauty_status(
    session:State<'_,Mutex<NativeBeautySession>>,
)->Result<NativeBeautyStatus,String>{
    Ok(session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?.status())
}

/// Builds a self-contained scene in Rust without copying Mesh through WebView2.
/// It does NOT claim a hardware DXR/OptiX render has occurred.
#[tauri::command]
pub fn native_beauty_prepare_scene(
    document:State<'_,Mutex<DocumentState>>,
    session:State<'_,Mutex<NativeBeautySession>>,
    evaluator:State<'_,Arc<Mutex<rw_kernel::evaluation::GeometryEvaluator>>>,
)->Result<NativeBeautyStatus,String>{
    let (revision,items,issues)={
        let state=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?;
        state.native_beauty_inputs()?
    };
    let mut cache=evaluator.lock().map_err(|_|"EVALUATION_LOCK_POISONED")?;
    let scene=kernel_to_gpu_scene(assemble_render_scene_with(revision,items,issues,|input|cache.native_mesh(input))?)?;
    drop(cache);
    // Do not publish a scene built from a superseded Document revision.
    let still_current=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision==revision;
    if !still_current{return Err("NATIVE_BEAUTY_SCENE_STALE".into())}
    let mut target=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
    target.sequence=target.sequence.checked_add(1).ok_or("NATIVE_BEAUTY_GENERATION_EXHAUSTED")?;
    target.prepared=Some(Arc::new(scene));
    target.render_sequence=target.render_sequence.wrapping_add(1);
    target.render_session=None; // Explicit prepare is a scene rebase, never a material-only update.
    target.appearance=None; // Old assignments may refer to removed instances.
    target.applied_appearance_epoch=0;
    Ok(target.status())
}

/// Compact PBR appearance is captured independently of RW Document; this is
/// the only UI-side material payload that the future native renderer needs.
#[tauri::command]
pub fn native_beauty_set_appearance(
    appearance:NativeRenderAppearance,
    session:State<'_,Mutex<NativeBeautySession>>,
)->Result<NativeBeautyStatus,String>{
    let mut target=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
    let scene=target.prepared.as_ref().ok_or("NATIVE_BEAUTY_SCENE_NOT_PREPARED")?;
    appearance.validate(scene)?;appearance.reject_assigned_optics()?;
    let next=target.appearance_epoch.checked_add(1)
        .ok_or("RW_GPU_BEAUTY_APPEARANCE_EPOCH_EXHAUSTED")?;
    if let Some(render)=target.render_session.as_mut(){
        render.set_appearance(Arc::new(appearance.clone()))?;
        target.applied_appearance_epoch=next;
    }
    // If DXR is in flight, the next step applies the latest authoring value.
    target.appearance=Some(appearance);
    target.appearance_epoch=next;
    Ok(target.status())
}

/// Renderer-independent catalog: the host sees IDs and capabilities only,
/// never DirectX COM objects, OptiX handles, or SDK-specific state.
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct NativeGpuCatalog {
    contract: &'static str,
    preferred_backend: String,
    backends: Vec<GpuBackendInfo>,
}
#[tauri::command]
pub fn native_gpu_backends(
    modules:State<'_,Mutex<GpuModuleRegistry>>,
)->Result<NativeGpuCatalog,String>{
    let modules=modules.lock().map_err(|_|"RW_GPU_REGISTRY_LOCK_POISONED")?;
    Ok(NativeGpuCatalog{contract:"rw.kernel.gpu.registry/1",
        preferred_backend:modules.preferred().into(),backends:modules.probe_all()})
}
#[tauri::command]
pub fn native_gpu_select_backend(
    backend_id:String,modules:State<'_,Mutex<GpuModuleRegistry>>,
)->Result<NativeGpuCatalog,String>{
    let mut modules=modules.lock().map_err(|_|"RW_GPU_REGISTRY_LOCK_POISONED")?;
    modules.select(&backend_id)?;
    Ok(NativeGpuCatalog{contract:"rw.kernel.gpu.registry/1",
        preferred_backend:modules.preferred().into(),backends:modules.probe_all()})
}
/// A read-only GPU upload plan is available to external hosts and tests;
/// the current N1 DXR probe does not claim BLAS/TLAS construction.
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct NativeGpuScenePlanStatus {
    document_revision:u64,
    blas_candidates:usize,
    tlas_instances:usize,
    geometry_bytes:usize,
    hardware_upload_complete:bool,
}
#[tauri::command]
pub fn native_gpu_scene_plan(
    session:State<'_,Mutex<NativeBeautySession>>,
    modules:State<'_,Mutex<GpuModuleRegistry>>,
)->Result<NativeGpuScenePlanStatus,String>{
    let session=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
    let scene=session.prepared.as_ref().ok_or("NATIVE_BEAUTY_SCENE_NOT_PREPARED")?;
    let appearance=session.appearance.as_ref().ok_or("NATIVE_BEAUTY_APPEARANCE_NOT_PREPARED")?;
    let registry=modules.lock().map_err(|_|"RW_GPU_REGISTRY_LOCK_POISONED")?;
    let plan=registry.prepare_scene(scene,appearance)?;
    Ok(NativeGpuScenePlanStatus{document_revision:plan.document_revision,
        blas_candidates:plan.blas.len(),tlas_instances:plan.tlas.len(),
        geometry_bytes:plan.payload_bytes,hardware_upload_complete:false})
}

/// N1.1 explicit hardware diagnostic: builds BLAS/TLAS in an independent GPU
/// module. Never promotes a capability-only backend to a renderer and never
/// sends geometry across the WebView2 boundary.
#[tauri::command]
pub fn native_gpu_build_scene(
    backend_id:String,
    session:State<'_,Mutex<NativeBeautySession>>,
    modules:State<'_,Mutex<GpuModuleRegistry>>,
    document:State<'_,Mutex<DocumentState>>,
)->Result<GpuBuildReport,String>{
    let scene={
        let stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
        Arc::clone(stored.prepared.as_ref().ok_or("NATIVE_BEAUTY_SCENE_NOT_PREPARED")?)
    };
    let current=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
    if current!=scene.document_revision {return Err("RW_GPU_SCENE_STALE_BEFORE_BUILD".into());}
    let report=modules.lock().map_err(|_|"RW_GPU_REGISTRY_LOCK_POISONED")?
        .build_hardware_scene(&backend_id,&scene)?;
    let current=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
    if current!=scene.document_revision {return Err("RW_GPU_SCENE_STALE_AFTER_BUILD".into());}
    Ok(report)
}

/// N1.2a — explicit hardware DXR debug image, NOT automatic Beauty activation.
/// Only a compact RGBA8 result crosses IPC; Mesh remains inside Rust/GPU.
#[tauri::command]
pub fn native_gpu_render_debug_frame(
    backend_id:String,
    session:State<'_,Mutex<NativeBeautySession>>,
    modules:State<'_,Mutex<GpuModuleRegistry>>,
    document:State<'_,Mutex<DocumentState>>,
)->Result<GpuDebugFrame,String>{
    let scene={
        let stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
        Arc::clone(stored.prepared.as_ref().ok_or("NATIVE_BEAUTY_SCENE_NOT_PREPARED")?)
    };
    let current=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
    if current!=scene.document_revision{return Err("RW_GPU_SCENE_STALE_BEFORE_RENDER".into());}
    let result=modules.lock().map_err(|_|"RW_GPU_REGISTRY_LOCK_POISONED")?
        .render_debug_frame(&backend_id,&scene,320,240)?;
    let current=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
    if current!=scene.document_revision{return Err("RW_GPU_SCENE_STALE_AFTER_RENDER".into());}
    Ok(result)
}

/// N1.3a — an explicit transform-only TLAS update hardware diagnostic.
/// Preserves canonical document and does not select/activate a Beauty backend.
/// The independent GPU module owns all acceleration structures and images.
#[tauri::command]
pub fn native_gpu_incremental_diagnostic(
    backend_id:String,
    session:State<'_,Mutex<NativeBeautySession>>,
    modules:State<'_,Mutex<GpuModuleRegistry>>,
    document:State<'_,Mutex<DocumentState>>,
)->Result<GpuIncrementalDiagnostic,String>{
    let scene={
        let stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
        Arc::clone(stored.prepared.as_ref().ok_or("NATIVE_BEAUTY_SCENE_NOT_PREPARED")?)
    };
    let current=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
    if current!=scene.document_revision{return Err("RW_GPU_SCENE_STALE_BEFORE_INCREMENTAL".into());}
    let result=modules.lock().map_err(|_|"RW_GPU_REGISTRY_LOCK_POISONED")?
        .test_incremental_scene(&backend_id,&scene,320,240)?;
    let current=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
    if current!=scene.document_revision{return Err("RW_GPU_SCENE_STALE_AFTER_INCREMENTAL".into());}
    Ok(result)
}

// N1.2b: independent RW_KERNEL_GPU progressive session, deliberately not yet
// replacing the accepted WebGL2/WebGPU viewport or authored Beauty settings.
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct NativeGpuRenderSessionStatus {
    contract:&'static str,
    backend_id:String,
    generation:u64,
    document_revision:u64,
    width:u32,
    height:u32,
    target_samples:u32,
    phase:&'static str,
}

#[tauri::command]
pub fn native_gpu_session_start(
    backend_id:String,
    target_samples:u32,
    session:State<'_,Mutex<NativeBeautySession>>,
    modules:State<'_,Mutex<GpuModuleRegistry>>,
    document:State<'_,Mutex<DocumentState>>,
)->Result<NativeGpuRenderSessionStatus,String>{
    let scene={
        let stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
        Arc::clone(stored.prepared.as_ref().ok_or("NATIVE_BEAUTY_SCENE_NOT_PREPARED")?)
    };
    let revision=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
    if revision!=scene.document_revision{return Err("RW_GPU_SCENE_STALE_BEFORE_SESSION".into());}
    {
        let registry=modules.lock().map_err(|_|"RW_GPU_REGISTRY_LOCK_POISONED")?;
        // A diagnostic module is not automatically selected as Beauty backend.
        let backend=registry.probe_all().into_iter().find(|b|b.id==backend_id)
            .ok_or("RW_GPU_BACKEND_UNKNOWN")?;
        if !backend.module_loaded||!backend.hardware_rt_supported {
            return Err("RW_GPU_SESSION_HARDWARE_UNAVAILABLE".into());
        }
    }
    let mut stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
    if stored.prepared.as_ref().map(|s|s.document_revision)!=Some(scene.document_revision){
        return Err("RW_GPU_SESSION_SCENE_SUPERSEDED".into());
    }
    stored.render_sequence=stored.render_sequence.checked_add(1)
        .ok_or("RW_GPU_SESSION_GENERATION_EXHAUSTED")?;
    let generation=stored.render_sequence;
    stored.render_session=Some(GpuProgressiveSession::new(&backend_id,
        Arc::clone(&scene),generation,320,240,target_samples)?);
    Ok(NativeGpuRenderSessionStatus{contract:"rw.kernel.gpu.session/1",
        backend_id,generation,document_revision:scene.document_revision,
        width:320,height:240,target_samples,phase:"running"})
}

#[tauri::command]
pub fn native_gpu_session_step(
    session:State<'_,Mutex<NativeBeautySession>>,
    modules:State<'_,Mutex<GpuModuleRegistry>>,
    document:State<'_,Mutex<DocumentState>>,
)->Result<GpuSessionFrame,String>{
    // Take the session OUT of the shared mutex: a GPU fence must never block
    // a cancellation request or another Tauri command needing this lock.
    let mut task={
        let mut stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
        stored.render_session.take().ok_or("RW_GPU_SESSION_NOT_RUNNING")?
    };
    let generation=task.generation();
    let revision=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
    if revision!=task.document_revision(){return Err("RW_GPU_SESSION_SCENE_STALE".into());}
    let frame={
        let registry=modules.lock().map_err(|_|"RW_GPU_REGISTRY_LOCK_POISONED")?;
        task.render_next(&registry)?
    };
    let revision=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
    if revision!=frame.document_revision{return Err("RW_GPU_SESSION_SCENE_STALE_AFTER_RENDER".into());}
    let mut stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
    if stored.render_sequence!=generation {
        return Err("RW_GPU_SESSION_CANCELLED_OR_SUPERSEDED".into());
    }
    if !frame.completed {stored.render_session=Some(task);}
    Ok(frame)
}

#[tauri::command]
pub fn native_gpu_session_cancel(
    session:State<'_,Mutex<NativeBeautySession>>,
)->Result<(),String>{
    let mut stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
    stored.render_sequence=stored.render_sequence.wrapping_add(1);
    stored.render_session=None;
    Ok(())
}


/// R6-RC18: real Native Beauty entrypoint. The editor only supplies Document
/// authority and a viewport orbit; all geometry and GPU scene state remain
/// inside RW_KERNEL / RW_KERNEL_GPU. Diagnostic sessions are preserved.
#[tauri::command]
pub fn native_gpu_beauty_session_start(
    backend_id:String,
    target_samples:u32,
    width:u32,
    height:u32,
    session:State<'_,Mutex<NativeBeautySession>>,
    modules:State<'_,Mutex<GpuModuleRegistry>>,
    document:State<'_,Mutex<DocumentState>>,
)->Result<NativeGpuRenderSessionStatus,String>{
    let scene={
        let stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
        if stored.appearance.is_none(){return Err("RW_GPU_BEAUTY_APPEARANCE_NOT_PREPARED".into());}
        Arc::clone(stored.prepared.as_ref().ok_or("RW_GPU_BEAUTY_SCENE_NOT_PREPARED")?)
    };
    let revision=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
    if revision!=scene.document_revision{return Err("RW_GPU_BEAUTY_SCENE_STALE".into());}
    {
        let registry=modules.lock().map_err(|_|"RW_GPU_REGISTRY_LOCK_POISONED")?;
        let backend=registry.probe_all().into_iter().find(|b|b.id==backend_id)
            .ok_or("RW_GPU_BACKEND_UNKNOWN")?;
        if !backend.module_loaded||!backend.hardware_rt_supported {
            return Err("RW_GPU_BEAUTY_BACKEND_UNAVAILABLE".into());
        }
    }
    let mut stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
    if stored.prepared.as_ref().map(|s|s.document_revision)!=Some(scene.document_revision){
        return Err("RW_GPU_BEAUTY_PREPARE_SUPERSEDED".into());
    }
    stored.render_sequence=stored.render_sequence.checked_add(1)
        .ok_or("RW_GPU_SESSION_GENERATION_EXHAUSTED")?;
    let generation=stored.render_sequence;
    if width<1||height<1||width>2048||height>2048||u64::from(width)*u64::from(height)>2_073_600 {
        return Err("RW_GPU_BEAUTY_FRAME_SIZE_INVALID".into());
    }
    let appearance=stored.appearance.as_ref()
        .ok_or("RW_GPU_BEAUTY_APPEARANCE_NOT_PREPARED")?.clone();
    let mut render=GpuProgressiveSession::new(&backend_id,
        Arc::clone(&scene),generation,width,height,target_samples)?;
    render.set_appearance(Arc::new(appearance))?;
    stored.applied_appearance_epoch=stored.appearance_epoch;
    stored.render_session=Some(render);
    Ok(NativeGpuRenderSessionStatus{contract:"rw.kernel.gpu.session/1",
        backend_id,generation,document_revision:scene.document_revision,
        width,height,target_samples,phase:"running"})
}

/// A single serial GPU step. Scene changes are evaluated from the authoritative
/// Rust document, never from a JS mesh snapshot. Transform-only changes update
/// TLAS; camera-only changes keep BLAS and TLAS intact. The session remains
/// open after its last sample to support subsequent live view/document edits.
/// 0.7: a synchronous GPU fence must never run on the Tauri main thread.
/// `spawn_blocking` is stage-one off-main isolation; a long-lived dedicated
/// render worker / asynchronous GPU presentation is a separate engineering gate.
#[tauri::command]
pub async fn native_gpu_beauty_session_step(
    view:GpuOrbitView,
    max_samples:Option<u32>,
    app:tauri::AppHandle,
)->Result<GpuSessionFrame,String>{
    view.validate()?;
    let budget=max_samples.unwrap_or(1);
    if !(1..=4).contains(&budget){return Err("RW_GPU_BATCH_BUDGET_INVALID".into());}
    tauri::async_runtime::spawn_blocking(move || {
        native_gpu_step_serialized(view,budget,None,None,&app)
    }).await.map_err(|_|"RW_GPU_RENDER_WORKER_JOIN_FAILED".to_string())?

}

/// Binary presentation path. This command is used by the interactive
/// viewport; JSON RGBA remains an explicit legacy diagnostic command only.
/// Frame encoding also runs off the UI thread and only the final batch image
/// is transferred over Tauri as ArrayBuffer rather than JSON number arrays.
#[tauri::command]
pub async fn native_gpu_beauty_session_step_binary(
    view:GpuOrbitView,
    max_samples:Option<u32>,
    generation:u64,
    render_width:Option<u32>,
    render_height:Option<u32>,
    app:tauri::AppHandle,
)->Result<tauri::ipc::Response,String>{
    view.validate()?;
    let budget=max_samples.unwrap_or(1);
    if !(1..=4).contains(&budget){return Err("RW_GPU_BATCH_BUDGET_INVALID".into());}
    if generation==0{return Err("RW_GPU_BEAUTY_GENERATION_INVALID".into());}
    let dims=match (render_width,render_height){
        (Some(w),Some(h))=>Some((w,h)),(None,None)=>None,
        _=>return Err("RW_GPU_OUTPUT_SIZE_PAIR_REQUIRED".into()),
    };
    let bytes=tauri::async_runtime::spawn_blocking(move || {
        let frame=native_gpu_step_serialized(view,budget,Some(generation),dims,&app)?;
        encode_binary_frame(&frame)
    }).await.map_err(|_|"RW_GPU_RENDER_WORKER_JOIN_FAILED".to_string())??;
    Ok(tauri::ipc::Response::new(bytes))
}

fn native_gpu_step_serialized(
    view:GpuOrbitView,
    budget:u32,
    expected_generation:Option<u64>,
    output_dimensions:Option<(u32,u32)>,
    app:&tauri::AppHandle,
)->Result<GpuSessionFrame,String>{
    let gate=app.state::<NativeGpuStepGate>();
    // A second worker waits here rather than finding an empty session slot.
    // Guard does NOT hold the Document/Session mutex while DXR blocks.
    let _serial=gate.0.lock().map_err(|_|"RW_GPU_RENDER_STEP_GATE_POISONED")?;
    let session=app.state::<Mutex<NativeBeautySession>>();
    if let Some(expected)=expected_generation {
        let stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
        if stored.render_sequence!=expected ||
            stored.render_session.as_ref().map(|task|task.generation())!=Some(expected) {
            return Err("RW_GPU_BEAUTY_GENERATION_SUPERSEDED".into());
        }
    }
    let modules=app.state::<Mutex<GpuModuleRegistry>>();
    let document=app.state::<Mutex<DocumentState>>();
    let evaluator=app.state::<Arc<Mutex<rw_kernel::evaluation::GeometryEvaluator>>>();
    native_gpu_beauty_session_step_blocking(view,budget,output_dimensions,
        &session,&modules,&document,&evaluator)
}

fn native_gpu_beauty_session_step_blocking(
    view:GpuOrbitView,
    budget:u32,
    output_dimensions:Option<(u32,u32)>,
    session:&Mutex<NativeBeautySession>,
    modules:&Mutex<GpuModuleRegistry>,
    document:&Mutex<DocumentState>,
    evaluator:&Arc<Mutex<rw_kernel::evaluation::GeometryEvaluator>>,
)->Result<GpuSessionFrame,String>{
    let (mut task,appearance_epoch,applied_appearance_epoch,appearance)={
        let mut stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
        let task=stored.render_session.take().ok_or("RW_GPU_BEAUTY_SESSION_NOT_RUNNING")?;
        (task,stored.appearance_epoch,stored.applied_appearance_epoch,stored.appearance.clone())
    };
    let generation=task.generation();
    // Always put the GPU session back after a recoverable error. Only explicit
    // cancellation/supersession is allowed to drop the old resident resources.
    let result=(||->Result<GpuSessionFrame,String>{
        let revision=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
        if revision!=task.document_revision(){
            let (next_revision,items,issues)={
                document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.native_beauty_inputs()?
            };
            let mut evaluator=evaluator.lock().map_err(|_|"EVALUATION_LOCK_POISONED")?;
            let next=kernel_to_gpu_scene(assemble_render_scene_with(next_revision,items,issues,
                |item|evaluator.native_mesh(item))?)?;
            drop(evaluator);
            let now=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
            if now!=next_revision{return Err("RW_GPU_BEAUTY_DOCUMENT_CHANGED_WHILE_EVALUATING".into());}
            task.sync_scene(Arc::new(next))?;
        }
        if appearance_epoch!=applied_appearance_epoch {
            let latest=appearance.ok_or("RW_GPU_BEAUTY_APPEARANCE_NOT_PREPARED")?;
            task.set_appearance(Arc::new(latest))?;
        }
        if let Some((width,height))=output_dimensions{
            task.resize_output(width,height)?;
        }
        task.set_orbit_view(view)?;
        let frame={
            let registry=modules.lock().map_err(|_|"RW_GPU_REGISTRY_LOCK_POISONED")?;
            task.render_batch(&registry,budget)?
        };
        let now=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
        if now!=frame.document_revision{return Err("RW_GPU_BEAUTY_DOCUMENT_CHANGED_WHILE_RENDERING".into());}
        Ok(frame)
    })();
    let mut stored=session.lock().map_err(|_|"NATIVE_BEAUTY_SESSION_LOCK_POISONED")?;
    if stored.render_sequence!=generation{return Err("RW_GPU_BEAUTY_CANCELLED_OR_SUPERSEDED".into());}
    if result.is_ok() && stored.appearance_epoch==appearance_epoch {
        stored.applied_appearance_epoch=appearance_epoch;
    }
    stored.render_session=Some(task);
    if stored.appearance_epoch!=appearance_epoch {
        return Err("RW_GPU_BEAUTY_APPEARANCE_SUPERSEDED".into());
    }
    result
}
