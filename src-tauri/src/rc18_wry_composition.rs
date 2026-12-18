//! RC18 P4: standard Tauri/Wry controller -> Wry-owned DComp visual -> native
//! RW_KERNEL_GPU persistent DXR session. No second WebView, host or Document.
//!
//! Windows native compilation and DXR first-frame acceptance are still required.
//! Scene preparation and GPU submission use bounded off-STA tasks. The one
//! Wry STA still owns controller/visual attachment and DComp Commit.
//! Off-thread DXGI Present and close/resize fencing require Windows QA.
use std::sync::{Mutex,OnceLock,atomic::{AtomicBool,AtomicU8,AtomicU64,Ordering}};
use std::time::Instant;
#[cfg(all(windows,feature="native-composition-wry"))]
use std::time::Duration;
use serde::Serialize;
use tauri::{AppHandle,Manager,State};
use crate::editor_document::{DocumentState,geometry::NativeTransformPreview};
use rw_kernel_gpu::{GpuCamera,GpuCompositionPresentReport,PersistentGpuScene};
#[cfg(all(windows,feature="native-composition-wry"))]
use rw_kernel_gpu::GpuModuleRegistry;

struct ActiveGpuScene {
    revision:u64,width:u32,height:u32,scene:PersistentGpuScene,
    // Reused for appearance-only updates; never a second Document authority.
    render_scene:rw_render_contracts::legacy_gpu_scene::NativeRenderScene,
    preview_applied:bool,transform_revision:u64,visual_slot:u32,
    appearance:rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance,
}
// A Document revision is not a topology revision. Compare read-only canonical
// geometry inputs against the EXACT GPU instance order before permitting an
// in-place commit. Any difference (including appearance source colour, asset
// revision, instance count/order, or unresolved geometry) forces normal rebuild.
// This is intentionally conservative: an uncertain revision must never reuse
// stale BLAS/TLAS or publish geometry from the wrong Document revision.
fn same_gpu_topology_for_transform_commit(
    scene:&rw_render_contracts::legacy_gpu_scene::NativeRenderScene,
    inputs:&[rw_kernel::render_scene::RenderObjectInput],
    issues:&[rw_kernel::render_scene::NativeRenderIssue],
)->bool {
    if !issues.is_empty() || !scene.issues.is_empty() ||
        scene.instances.len()!=inputs.len() {return false;}
    scene.instances.iter().zip(inputs.iter()).all(|(old,new)|{
        let geometry=&new.geometry;
        old.object_id==geometry.object_id &&
        old.geometry_key==geometry.geometry_key() &&
        old.geometry_revision==geometry.asset_revision() &&
        old.display_color==new.display_color
    })
}
// A frame request is an intent, not permission to repaint indefinitely.
// A newer intent revokes older scene compilation and queued STA callbacks.
// In particular, older snapshots must never detach a newer DComp swapchain.
#[derive(Default)]
pub(crate) struct WryGpuPresentationState {
    active:Mutex<Option<ActiveGpuScene>>,
    // P18 double-buffered topology handoff: only the staging visual receives
    // the new swapchain until its first successful GPU Present and STA commit.
    staged:Mutex<Option<ActiveGpuScene>>,
    newest_request:AtomicU64,
    // Only one expensive topology/BLAS preparation may run at a time.
    preparing:AtomicBool,
    // One native GPU submit at a time. All scene replace/detach commands
    // must fail BUSY instead of blocking the Wry message pump on the mutex.
    presenting:AtomicBool,
    // Window resize is a burst of WM_SIZE/DPI events. Do not attach, detach,
    // resize swapchains or launch new DXR submissions until it has settled.
    resize_quiet_until_ms:AtomicU64,
    // WM_SIZE(0,0) means the window cannot accept a native DXGI frame.
    // Keep the GPU session alive until a nonzero window size is reported.
    window_zero_extent:AtomicBool,
    closing:AtomicBool,
}
fn monotonic_ms()->u64 {
    static START:OnceLock<Instant>=OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis().min(u128::from(u64::MAX-1)) as u64+1
}
impl WryGpuPresentationState {
    fn mark_resize(&self){
        if self.closing.load(Ordering::Acquire){return;}
        // A queued STA callback or preparation worker must not replace the
        // visual after the viewport's size has changed.
        self.newest_request.fetch_add(1,Ordering::AcqRel);
        self.resize_quiet_until_ms.fetch_max(monotonic_ms().saturating_add(300),Ordering::AcqRel);
    }
    fn assert_resize_quiet(&self)->Result<(),String>{
        if self.window_zero_extent.load(Ordering::Acquire){
            return Err("RC18_WRY_VIEWPORT_SUSPENDED".into());
        }
        if monotonic_ms()<self.resize_quiet_until_ms.load(Ordering::Acquire){
            return Err("RC18_WRY_RESIZE_SETTLING".into());
        }
        Ok(())
    }
    fn begin_request(&self)->Result<u64,String>{
        if self.closing.load(Ordering::Acquire) {
            return Err("RC18_WRY_GPU_SESSION_CLOSING".into());
        }
        if self.presenting.load(Ordering::Acquire) {
            return Err("RC18_WRY_GPU_PRESENT_BUSY".into());
        }
        self.assert_resize_quiet()?;
        let request=self.newest_request.fetch_add(1,Ordering::AcqRel)+1;
        self.assert_current(request)?;
        Ok(request)
    }
    fn assert_current(&self,request:u64)->Result<(),String>{
        if self.closing.load(Ordering::Acquire) {
            return Err("RC18_WRY_GPU_SESSION_CLOSING".into());
        }
        if self.newest_request.load(Ordering::Acquire)!=request {
            return Err("RC18_WRY_FRAME_SUPERSEDED_BEFORE_PRESENT".into());
        }
        self.assert_resize_quiet()?;
        Ok(())
    }
    fn begin_close(&self){
        self.closing.store(true,Ordering::Release);
        self.newest_request.fetch_add(1,Ordering::AcqRel);
    }
    fn cancel_request(&self,request:u64){
        let _=self.newest_request.compare_exchange(request,request.saturating_add(1),
            Ordering::AcqRel,Ordering::Acquire);
    }
    fn reserve_present(&self,app:AppHandle)->Result<PresentLease,String>{
        self.presenting.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire)
            .map_err(|_|"RC18_WRY_GPU_PRESENT_BUSY".to_string())?;
        let lease=PresentLease{app,sta_thread:std::thread::current().id()};
        if self.closing.load(Ordering::Acquire){
            return Err("RC18_WRY_GPU_SESSION_CLOSING".into());
        }
        Ok(lease)
    }
}
// The lease starts in the UI callback, moves to the bounded GPU worker and
// releases ONLY after the D3D12 fence/Present call has returned. If the UI
// callback cannot deliver its lease, Drop still reopens the gate safely.
struct PresentLease{app:AppHandle,sta_thread:std::thread::ThreadId}
impl Drop for PresentLease {
    fn drop(&mut self){
        self.app.state::<WryGpuPresentationState>()
            .presenting.store(false,Ordering::Release);
    }
}


// Each tokio blocking-pool thread may be reused independently. Native DXGI
// work must have a real MTA COM apartment, even when no WebView2 COM pointer
// is passed from the STA. This guard pairs both S_OK and S_FALSE with one
// CoUninitialize on the SAME worker thread.
#[cfg(all(windows,feature="native-composition-wry"))]
#[link(name="ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved:*mut std::ffi::c_void,coinit:u32)->i32;
    fn CoUninitialize();
}
#[cfg(all(windows,feature="native-composition-wry"))]
struct GpuWorkerComApartment;
#[cfg(all(windows,feature="native-composition-wry"))]
impl GpuWorkerComApartment {
    fn enter()->Result<Self,String>{
        // COINIT_MULTITHREADED == 0. Negative HRESULT values are errors.
        let hr=unsafe{CoInitializeEx(std::ptr::null_mut(),0)};
        if hr<0{return Err(format!("RC18_DXGI_WORKER_COM_INIT_FAILED_0x{:08X}",hr as u32));}
        Ok(Self)
    }
}
#[cfg(all(windows,feature="native-composition-wry"))]
impl Drop for GpuWorkerComApartment {
    fn drop(&mut self){unsafe{CoUninitialize();}}
}

// Only an actual Wry UI-thread callback can transition this proof to READY.
// A compile-time feature, vendor source patch or a marker file is not proof.
// 0=pending, 1=ready, 2=controller unavailable, 3=closing.
#[derive(Default)]
pub(crate) struct WryCompositionProof {
    status:AtomicU8,
    last_presented_revision:AtomicU64,
}
impl WryCompositionProof {
    pub(crate) fn is_verified(&self)->bool {self.status()==1}
    fn status(&self)->u8 {self.status.load(Ordering::Acquire)}
    fn mark_result(&self,ready:bool){
        let desired=if ready {1}else{2};
        let _=self.status.compare_exchange(0,desired,Ordering::AcqRel,Ordering::Acquire);
    }
    fn mark_presented(&self,revision:u64){
        if self.status()==1 {self.last_presented_revision.store(revision,Ordering::Release);}
    }
    fn last_presented_revision(&self)->u64 {self.last_presented_revision.load(Ordering::Acquire)}
    fn close(&self){
        self.status.store(3,Ordering::Release);
        self.last_presented_revision.store(0,Ordering::Release);
    }
}

/// Development-only request. A controller-only smoke is not GPU evidence.
fn visual_review_requested()->bool {
    cfg!(all(windows,feature="native-composition-wry")) &&
    std::env::args_os().any(|a|a.as_os_str()==std::ffi::OsStr::new("--wry-dxr-visual-review"))
}
fn first_frame_smoke_requested()->bool {
    cfg!(all(windows,feature="native-composition-wry")) &&
    (visual_review_requested() || std::env::args_os().any(|a|
        a.as_os_str()==std::ffi::OsStr::new("--wry-dxr-first-frame-smoke")))
}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct WryNativeStatus {
    pub contract:&'static str,
    pub enabled:bool,
    pub compiled:bool,
    pub controller_ready:bool,
    pub smoke_mode:bool,
    pub smoke_hold:bool,
    pub controller_state:&'static str,
    pub controller:&'static str,
    pub source:&'static str,
}
#[tauri::command]
pub fn rc18_wry_native_status(proof:State<'_,WryCompositionProof>)->WryNativeStatus{
    let compiled=cfg!(all(windows,feature="native-composition-wry"));
    let state=proof.status();
    WryNativeStatus {
        contract:"rw.kernel.max.wry-native-status/0.1",
        compiled,
        enabled:compiled&&state==1,
        controller_ready:compiled&&state==1,
        smoke_mode:first_frame_smoke_requested(),
        smoke_hold:visual_review_requested(),
        controller_state:if !compiled {"NOT_COMPILED"}else{match state{
            0=>"PENDING",1=>"VERIFIED",2=>"FAILED",_=>"CLOSING"}},
        controller:"Wry-owned CompositionController",
        source:"single Tauri DocumentState",
    }
}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct WryNativeFrameReport {
    #[serde(skip_serializing_if="Option::is_none")]
    pub capture_report:Option<serde_json::Value>,
    pub contract:&'static str,
    pub document_revision:u64,
    pub gpu:GpuCompositionPresentReport,
    // These are native backend state, not user-supplied claims from JS.
    pub shading_mode:&'static str,
    pub appearance_revision:u64,
    pub gpu_submit_ms:f64,
    pub viewport_width:u32,
    pub viewport_height:u32,
}

// PFC-2C: developer-only capture in the CURRENT Pilot-managed Wry viewport.
// Input is a normalized viewport point, never a filesystem path or arbitrary
// environment variable. No second GPU scene, camera or document is created.
#[derive(Clone,serde::Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Pfc2cCaptureRequest {
    request_id:u64,
    center_u:f64,
    center_v:f64,
    size:u32,
}
impl Pfc2cCaptureRequest {
    fn validate(&self)->Result<(),String>{
        if self.request_id==0 || self.size!=64 && self.size!=128 && self.size!=256 ||
            !self.center_u.is_finite() || !self.center_v.is_finite() ||
            !(0.0..=1.0).contains(&self.center_u) ||
            !(0.0..=1.0).contains(&self.center_v) {
            return Err("RW_PFC2C_CAPTURE_REQUEST_INVALID".into());
        }
        Ok(())
    }
    fn roi(&self,w:u32,h:u32)->(u32,u32,u32,u32){
        let cw = self.size.min(w);
        let ch = self.size.min(h);
        let cx=(self.center_u*f64::from(w)).floor().max(0.0) as u32;
        let cy=(self.center_v*f64::from(h)).floor().max(0.0) as u32;
        let x=cx.saturating_sub(cw/2).min(w-cw);
        let y=cy.saturating_sub(ch/2).min(h-ch);
        (x,y,cw,ch)
    }
}

#[cfg(all(windows,feature="native-composition-wry"))]
struct Pfc2cCaptureEnv {
    // Only this frame has permission to arm the native PFC2 readback. Restore
    // inherited settings after the fenced GPU call, even on error.
    previous:Vec<(&'static str,Option<std::ffi::OsString>)>,
    directory:std::path::PathBuf,
    _gate:std::sync::MutexGuard<'static,()>,
}
#[cfg(all(windows,feature="native-composition-wry"))]
impl Pfc2cCaptureEnv {
    fn arm(app:&AppHandle,req:&Pfc2cCaptureRequest,w:u32,h:u32)->Result<Self,String>{
        static LOCK:OnceLock<Mutex<()>>=OnceLock::new();
        let gate=LOCK.get_or_init(||Mutex::new(())).lock()
            .map_err(|_|"RW_PFC2C_CAPTURE_ENV_LOCK_POISONED")?;
        let root=app.path().app_local_data_dir()
            .map_err(|_|"RW_PFC2C_CAPTURE_APPDATA_UNAVAILABLE")?
            .join("diagnostics").join("pfc2b");
        let epoch=std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_|"RW_PFC2C_CAPTURE_CLOCK_INVALID")?.as_nanos();
        let directory=root.join(format!("request_{}_{}_{}",std::process::id(),epoch,req.request_id));
        std::fs::create_dir_all(&directory)
            .map_err(|e|format!("RW_PFC2C_CAPTURE_DIRECTORY_CREATE:{e}"))?;
        let (x,y,width,height)=req.roi(w,h);
        let token=format!("ui-{}-{}",req.request_id,epoch);
        let vars:[(&'static str,std::ffi::OsString);4]=[
            ("RW_GPU_PFC2B_CAPTURE_DIR",directory.clone().into_os_string()),
            ("RW_GPU_PFC2B_CAPTURE_SPP","NEXT".into()),
            ("RW_GPU_PFC2B_CAPTURE_ROI",format!("{x},{y},{width},{height}").into()),
            ("RW_GPU_PFC2B_CAPTURE_TOKEN",token.into()),
        ];
        let mut previous=Vec::with_capacity(vars.len());
        for (key,value) in vars {
            previous.push((key,std::env::var_os(key)));
            std::env::set_var(key,value);
        }
        Ok(Self{previous,directory,_gate:gate})
    }
    fn read_report(&self,document_revision:u64)->serde_json::Value{
        let entries=std::fs::read_dir(&self.directory);
        let mut found=Vec::new();
        if let Ok(entries)=entries {
            for item in entries.flatten(){
                if item.path().extension().is_some_and(|x|x=="json") {
                    found.push(item.path());
                }
            }
        }
        if found.len()!=1 {
            return serde_json::json!({"status":"CAPTURE_MISSING",
                "error":"RW_PFC2C_CAPTURE_REPORT_NOT_WRITTEN",
                "outputDirectory":self.directory.to_string_lossy()});
        }
        match std::fs::read_to_string(&found[0])
            .ok().and_then(|v|serde_json::from_str::<serde_json::Value>(&v).ok()) {
            Some(mut report)=>{
                if let Some(obj)=report.as_object_mut(){
                    obj.insert("outputDirectory".into(),serde_json::json!(self.directory.to_string_lossy()));
                    obj.insert("documentRevision".into(),serde_json::json!(document_revision));
                }
                report
            },
            None=>serde_json::json!({"status":"CAPTURE_INVALID",
                "error":"RW_PFC2C_CAPTURE_REPORT_INVALID",
                "outputDirectory":self.directory.to_string_lossy()}),
        }
    }
}
#[cfg(all(windows,feature="native-composition-wry"))]
impl Drop for Pfc2cCaptureEnv {
    fn drop(&mut self){
        for (key,value) in self.previous.drain(..){
            if let Some(value)=value {std::env::set_var(key,value)}
            else {std::env::remove_var(key)}
        }
    }
}

/// Creates a native DXR frame from the SAME authoritative DocumentState used
/// by all existing Tauri commands. Geometry/pointers never enter JS/IPC.
/// The only JS values are presentation state: pixel dimensions, viewport
/// offset and camera. All pointer borrowing happens in Wry's with_webview.
#[tauri::command]
pub async fn rc18_wry_native_frame(
    app:AppHandle,
    width:u32,height:u32,left:f32,top:f32,camera:GpuCamera,
    view_width:Option<u32>,view_height:Option<u32>,
    sample_count:Option<u32>,
    capture_request:Option<Pfc2cCaptureRequest>,
    appearance:rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance,
    preview_items:Option<Vec<NativeTransformPreview>>,
    document:State<'_,Mutex<DocumentState>>,
    _evaluator:State<'_,std::sync::Arc<Mutex<rw_kernel::evaluation::GeometryEvaluator>>>,
) -> Result<WryNativeFrameReport,String> {
    #[cfg(not(all(windows,feature="native-composition-wry")))]
    {
        let _=(&app,width,height,left,top,camera,view_width,view_height,sample_count,capture_request,appearance,preview_items,document,_evaluator);
        return Err("RC18_WRY_NATIVE_MODE_NOT_COMPILED".into());
    }
    #[cfg(all(windows,feature="native-composition-wry"))]
    {
        let proof=app.state::<WryCompositionProof>();
        if proof.status()!=1 {
            return Err(format!("RC18_WRY_COMPOSITION_NOT_VERIFIED: {}",match proof.status(){
                0=>"PENDING",2=>"CONTROLLER_UNAVAILABLE",_=>"CLOSING"}));
        }
        use std::sync::mpsc;
        use rw_kernel::render_scene::assemble_render_scene_with;
        let viewport_width=view_width.unwrap_or(width);
        let viewport_height=view_height.unwrap_or(height);
        // 4K is displayed through Wry's scaled DirectComposition visual.
        // Only the internal D3D12 render target is constrained to 2 MP.
        if width==0||height==0||width>2048||height>2048||
            u64::from(width)*u64::from(height)>2_073_600 ||
            viewport_width==0||viewport_height==0||
            viewport_width>8192||viewport_height>8192||
            viewport_width<width||viewport_height<height||
            (viewport_width as f32/width as f32)>8.0||
            (viewport_height as f32/height as f32)>8.0||
            !left.is_finite()||!top.is_finite()||left.abs()>16384.0||top.abs()>16384.0 {
            return Err("RC18_WRY_VIEWPORT_BOUNDS_INVALID".into());
        }
        if !camera.valid_for_native_presentation() {
            return Err("RC18_WRY_CAMERA_INVALID".into());
        }
        if let Some(ref capture)=capture_request {capture.validate()?;}
        let sample_count=sample_count.unwrap_or(1);
        if !(1..=4).contains(&sample_count) {
            return Err("RC18_WRY_SAMPLE_COUNT_INVALID".into());
        }
        // The request serial is reserved BEFORE expensive geometry work.
        // Only the most recent request may modify the native visual tree.
        let existing=app.state::<WryGpuPresentationState>();
        let request=existing.begin_request()?;
        let revision=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?
            .data.document.revision;
        // A superseded/erroring first Present may leave an invisible staging
        // session in the backend. The DXR DLL supports at most TWO concurrent
        // persistent sessions (published + staging). Reclaim an orphan on
        // Wry STA BEFORE opening another GPU scene, otherwise the next open
        // would hit RW_GPU_DXR_PERSISTENT_SESSION_LIMIT and never recover.
        let has_orphan=existing.staged.lock().map_err(|_|"RC18_GPU_STATE_POISONED")?
            .is_some();
        if has_orphan {
            let webview=app.get_webview_window("main")
                .ok_or("RC18_MAIN_TAURI_WEBVIEW_MISSING")?;
            let (clear_tx,clear_rx)=mpsc::channel();
            let clear_app=app.clone();
            webview.with_webview(move |platform|{
                let cleared=(||->Result<(),String>{
                    let state=clear_app.state::<WryGpuPresentationState>();
                    state.assert_current(request)?;
                    let mut staged=state.staged.try_lock()
                        .map_err(|_|"RC18_WRY_GPU_PRESENT_BUSY")?;
                    if let Some(mut orphan)=staged.take(){
                        orphan.scene.detach_composition()?;
                        if !wry::rw_commit_gpu_composition(&platform.controller()){
                            return Err("RC18_WRY_DCOMP_ORPHAN_CLEANUP_FAILED".into());
                        }
                        if first_frame_smoke_requested(){
                            eprintln!("[RC18] WRY_GPU_STAGED_ORPHAN_RECLAIMED; oldVisualPreserved=1");
                        }
                    }
                    Ok(())
                })();
                let _=clear_tx.send(cleared);
            }).map_err(|e|format!("RC18_WRY_ORPHAN_CLEANUP_DISPATCH:{e}"))?;
            let cleared=tauri::async_runtime::spawn_blocking(move ||
                clear_rx.recv_timeout(Duration::from_secs(20)))
                .await.map_err(|e|format!("RC18_WRY_ORPHAN_CLEANUP_JOIN:{e}"))?;
            match cleared{
                Ok(Ok(()))=>{},
                Ok(Err(reason))=>return Err(reason),
                Err(_)=>{
                    existing.cancel_request(request);
                    return Err("RC18_WRY_ORPHAN_CLEANUP_TIMEOUT".into());
                },
            }
            existing.assert_current(request)?;
        }
        // Same authoritative topology => keep the same attached swapchain.
        // A viewport-only resize must NOT detach/reattach DComp content or
        // build another DXR BLAS/TLAS while the window is being resized.
        let same_revision=existing.active.lock().map_err(|_|"RC18_GPU_STATE_POISONED")?
            .as_ref().is_some_and(|s|s.revision==revision);
        // Pointerup produces a new authoritative Document revision even when
        // only the instance matrices changed. Keep the already attached DXGI
        // swapchain and promote its revision using update_instances (TLAS only).
        // Snapshot geometry WITHOUT holding the GPU mutex or a Wry COM pointer.
        let transform_only_promotion=if same_revision {false}else{
            let capture={
                let doc=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?;
                doc.native_beauty_inputs()?
            };
            if capture.0!=revision {return Err("RC18_WRY_DOCUMENT_CHANGED_DURING_SNAPSHOT".into());}
            existing.active.lock().map_err(|_|"RC18_GPU_STATE_POISONED")?
                .as_ref().is_some_and(|s|same_gpu_topology_for_transform_commit(
                    &s.render_scene,&capture.1,&capture.2))
        };
        let reusable=same_revision || transform_only_promotion;
        let replacement=if reusable {None}else{
            // Bound expensive scene evaluation / BLAS construction to ONE
            // worker instead of blocking an async Tauri runtime executor.
            // No Wry COM pointer or visual leaves the Wry STA callback.
            if existing.preparing.compare_exchange(false,true,
                Ordering::AcqRel,Ordering::Acquire).is_err(){
                return Err("RC18_WRY_SCENE_PREPARATION_BUSY".into());
            }
            let app_worker=app.clone();
            let worker_appearance=appearance.clone();
            let prepared=tauri::async_runtime::spawn_blocking(move || {
                // Even when preparing a scene fails, the gate is released.
                struct ReleasePreparation<'a>(&'a AtomicBool);
                impl Drop for ReleasePreparation<'_> {
                    fn drop(&mut self){self.0.store(false,Ordering::Release);}
                }
                let state=app_worker.state::<WryGpuPresentationState>();
                let _gate=ReleasePreparation(&state.preparing);
                state.assert_current(request)?;
                let (snapshot,inputs,issues)={
                    let doc=app_worker.state::<Mutex<DocumentState>>();
                    let doc=doc.lock().map_err(|_|"SCENE_LOCK_POISONED")?;
                    doc.native_beauty_inputs()?
                };
                if snapshot!=revision {
                    return Err("RC18_WRY_DOCUMENT_CHANGED_DURING_SNAPSHOT".to_string());
                }
                let scene={
                    let evaluator=app_worker.state::<std::sync::Arc<Mutex<rw_kernel::evaluation::GeometryEvaluator>>>();
                    let mut eval=evaluator.lock().map_err(|_|"EVALUATOR_LOCK_POISONED")?;
                    crate::render_scene_adapter::kernel_to_gpu_scene(
                        assemble_render_scene_with(snapshot,inputs,issues,|input|eval.native_mesh(input))?)?
                };
                if scene.instances.is_empty(){
                    return Err("RC18_WRY_NO_RENDERABLE_OBJECTS".to_string());
                }
                worker_appearance.validate(&scene)?;
                if app_worker.state::<Mutex<DocumentState>>()
                    .lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision!=revision{
                    return Err("RC18_WRY_DOCUMENT_STALE_BEFORE_OPEN".to_string());
                }
                state.assert_current(request)?;
                let registry=GpuModuleRegistry::from_executable();
                let mut gpu=registry.open_persistent_scene("dxr",&scene,width,height)?;
                gpu.set_appearance(&scene,&worker_appearance)?;
                if !gpu.gpu_hdr_enabled() || gpu.appearance_revision()==0 {
                    return Err("RC18_WRY_PBR_APPEARANCE_NOT_ACTIVE".to_string());
                }
                state.assert_current(request)?;
                if !gpu.composition_visual_supported(){
                    return Err("RC18_WRY_DXR_V4_EXPORT_NOT_AVAILABLE".to_string());
                }
                Ok::<_,String>((gpu,scene))
            }).await.map_err(|e|format!("RC18_WRY_PREPARE_WORKER_JOIN:{e}"))??;
            existing.assert_current(request)?;
            Some(prepared)
        };
        let webview=app.get_webview_window("main")
            .ok_or("RC18_MAIN_TAURI_WEBVIEW_MISSING")?;
        let (tx,rx)=mpsc::channel();
        let app_ui=app.clone();
        // The STA closure must own its own copy. The original appearance is
        // required later by the off-STA GPU worker for appearance-only updates.
        // Do not move the same non-Copy value into both closures (Rust E0382).
        let sta_appearance=appearance.clone();
        webview.with_webview(move |platform| {
            // Only the Wry STA ever touches the CompositionController, the
            // borrowed IDCompositionVisual or the owning DComp device.
            // Render/fence waits MUST NOT execute in this callback.
            let result=(|| -> Result<PresentLease,String> {
                if app_ui.state::<WryCompositionProof>().status()!=1 {
                    return Err("RC18_WRY_COMPOSITION_CLOSING_OR_UNVERIFIED".into());
                }
                let state=app_ui.state::<WryGpuPresentationState>();
                state.assert_current(request)?;
                let lease=state.reserve_present(app_ui.clone())?;
                let controller=platform.controller();
                // Nonblocking acquire on STA: the GPU worker may own the
                // scene lock. Never wait for a DXGI Present under this lock.
                let active=state.active.try_lock()
                    .map_err(|_|"RC18_WRY_GPU_PRESENT_BUSY")?;
                state.assert_current(request)?;
                let replacement_slot=if replacement.is_some(){Some(())}else{None};
                if let Some((mut fresh,source_scene))=replacement{
                    // The previously published visual must stay intact during
                    // scene build, attach, first GPU Present and fence wait.
                    // Recycle ONLY the hidden stage slot, never active.
                    let next_slot=active.as_ref().map_or(0,|s|1-s.visual_slot);
                    let mut staged=state.staged.try_lock()
                        .map_err(|_|"RC18_WRY_GPU_PRESENT_BUSY")?;
                    if let Some(mut orphan)=staged.take(){
                        // Orphan from an earlier failed/superseded stage.
                        orphan.scene.detach_composition()?;
                        if !wry::rw_commit_gpu_composition(&controller){
                            return Err("RC18_WRY_DCOMP_STAGING_CLEANUP_FAILED".into());
                        }
                    }
                    let attached=unsafe{
                        wry::rw_with_composition_gpu_visual_slot(&controller,next_slot,|visual|{
                            fresh.attach_composition_visual(visual)
                        })
                    }.ok_or("RC18_WRY_COMPOSITION_CONTROLLER_NOT_ACTIVE")?;
                    attached?;
                    if !wry::rw_commit_gpu_composition(&controller){
                        let _=fresh.detach_composition();
                        return Err("RC18_WRY_DCOMP_STAGING_ATTACH_FAILED".into());
                    }
                    *staged=Some(ActiveGpuScene{revision,width,height,scene:fresh,
                        render_scene:source_scene,appearance:sta_appearance.clone(),
                        preview_applied:false,transform_revision:0,visual_slot:next_slot});
                }
                // Only layout the visual targeted by THIS frame. The old
                // published visual may have another output size and must
                // remain pixel-stable until atomic staging activation.
                let target_slot=if replacement_slot.is_some(){
                    state.staged.try_lock().map_err(|_|"RC18_WRY_GPU_PRESENT_BUSY")?
                        .as_ref().ok_or("RC18_WRY_STAGE_MISSING")?.visual_slot
                }else{
                    active.as_ref().ok_or("RC18_WRY_DXR_SCENE_UNAVAILABLE")?.visual_slot
                };
                // P20: Never commit the NEXT resolution's scale on a
                // currently visible swapchain whose ResizeBuffers has not
                // completed. The off-STA worker will resize first, then
                // synchronously request the STA layout/Commit and ONLY THEN
                // call DXR Present. This prevents interactive 4K shrink/drift.
                let resize_pending=replacement_slot.is_none() && active.as_ref()
                    .is_some_and(|s|s.width!=width || s.height!=height);
                if !resize_pending {
                    if !wry::rw_layout_composition_gpu_visual_slot(&controller,target_slot,
                        left,top,viewport_width as f32/width as f32,
                        viewport_height as f32/height as f32){
                        return Err("RC18_WRY_DCOMP_VIEWPORT_LAYOUT_FAILED".into());
                    }
                    if first_frame_smoke_requested() &&
                        (viewport_width!=width||viewport_height!=height){
                        eprintln!("[RC18] WRY_GPU_VISUAL_LAYOUT_SLOT_OK; slot={}; output={}x{}; viewport={}x{}; left={:.1}; top={:.1}; stage={}",
                            target_slot,width,height,viewport_width,viewport_height,left,top,replacement_slot.is_some() as u8);
                    }
                }
                state.assert_current(request)?;
                Ok(lease)
            })();
            let _=tx.send(result);
        }).map_err(|e|format!("RC18_WRY_WEBVIEW_DISPATCH:{e}"))?;
        // Waiting for the STA callback never blocks the WebView message pump.
        // Invalidate a timed-out request: a queued callback cannot attach its
        // scene after the caller has already abandoned the frame.
        let delivered=tauri::async_runtime::spawn_blocking(move ||
            rx.recv_timeout(Duration::from_secs(20)))
            .await.map_err(|e|format!("RC18_WRY_STA_REPLY_JOIN:{e}"))?;
        let lease=match delivered {
            Ok(Ok(lease))=>lease,
            Ok(Err(error))=>return Err(error),
            Err(_)=>{
                app.state::<WryGpuPresentationState>().cancel_request(request);
                return Err("RC18_WRY_STA_ATTACH_TIMEOUT".into());
            }
        };
        let app_worker=app.clone();
        let output=tauri::async_runtime::spawn_blocking(move || {
            // The exclusive lease is acquired on STA and held through the
            // entire GPU submit/fence/Present operation. All expensive GPU
            // calls below execute off the Wry UI thread.
            let sta_thread=lease.sta_thread;
            if std::thread::current().id()==sta_thread {
                return Err("RC18_WRY_GPU_WORKER_THREAD_NOT_DISTINCT".into());
            }
            let _com=GpuWorkerComApartment::enter()?;
            let state=app_worker.state::<WryGpuPresentationState>();
            state.assert_current(request)?;
            let mut staged=state.staged.lock().map_err(|_|"RC18_GPU_STATE_POISONED")?;
            let mut active=state.active.lock().map_err(|_|"RC18_GPU_STATE_POISONED")?;
            let is_staged=staged.is_some();
            let current=if let Some(stage)=staged.as_mut(){stage}
                else {active.as_mut().ok_or("RC18_WRY_DXR_SCENE_UNAVAILABLE")?};
            // Only this exclusive off-STA worker resizes the native DXGI
            // output. No DComp detach/re-attach or GPU scene reconstruction.
            if current.width!=width || current.height!=height {
                state.assert_current(request)?;
                current.scene.resize_output(width,height)?;
                current.width=width;
                current.height=height;
                // The worker holds the exclusive PresentLease and the GPU
                // mutex; the STA callback touches ONLY its Wry-owned visual
                // and lock-free request serial. No COM pointer crosses STA.
                let slot=current.visual_slot;
                let (layout_tx,layout_rx)=mpsc::channel();
                let layout_app=app_worker.clone();
                let layout_webview=app_worker.get_webview_window("main")
                    .ok_or("RC18_MAIN_TAURI_WEBVIEW_MISSING")?;
                layout_webview.with_webview(move |platform|{
                    let laid_out=(||->Result<(),String>{
                        layout_app.state::<WryGpuPresentationState>()
                            .assert_current(request)?;
                        if !wry::rw_layout_composition_gpu_visual_slot(&platform.controller(),slot,
                            left,top,viewport_width as f32/width as f32,
                            viewport_height as f32/height as f32){
                            return Err("RC18_WRY_DCOMP_POST_RESIZE_LAYOUT_FAILED".into());
                        }
                        if first_frame_smoke_requested(){
                            eprintln!("[RC18] WRY_GPU_LAYOUT_AFTER_RESIZE_OK; slot={}; output={}x{}; viewport={}x{}; beforePresent=1",slot,width,height,viewport_width,viewport_height);
                        }
                        Ok(())
                    })();
                    let _=layout_tx.send(laid_out);
                }).map_err(|e|format!("RC18_WRY_POST_RESIZE_LAYOUT_DISPATCH:{e}"))?;
                match layout_rx.recv_timeout(Duration::from_secs(10)){
                    Ok(Ok(()))=>{},
                    Ok(Err(error))=>return Err(error),
                    Err(_)=>{
                        state.cancel_request(request);
                        return Err("RC18_WRY_POST_RESIZE_LAYOUT_TIMEOUT".into());
                    },
                }
                state.assert_current(request)?;
                if first_frame_smoke_requested() {
                    eprintln!("[RC18] WRY_GPU_RESIZE_IN_PLACE_OK; {}x{}; noSceneRebuild=1",width,height);
                }
            }
            let document_now=app_worker.state::<Mutex<DocumentState>>()
                .lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
            if document_now!=revision {
                return Err("RC18_WRY_DOCUMENT_STALE_BEFORE_PRESENT".into());
            }
            if current.revision!=revision {
                if !transform_only_promotion {
                    return Err("RC18_WRY_DOCUMENT_STALE_BEFORE_PRESENT".into());
                }
                // The commit completed after the transient gizmo preview.
                // Promote the SAME GPU scene on the worker. Do not detach or
                // replace the DComp surface, which caused a blank-frame flash.
                let ids=current.render_scene.instances.iter()
                    .map(|i|i.object_id.clone()).collect::<Vec<_>>();
                let matrices=app_worker.state::<Mutex<DocumentState>>()
                    .lock().map_err(|_|"SCENE_LOCK_POISONED")?
                    .preview_world_matrices(&[],&ids)?;
                state.assert_current(request)?;
                let next=current.transform_revision.checked_add(1)
                    .ok_or("RC18_PREVIEW_TRANSFORM_REVISION_EXHAUSTED")?;
                let transforms=matrices.iter().enumerate().map(|(index,m)|
                    rw_kernel_gpu::GpuInstanceTransform{
                        instance_id:index as u32,world_transform:*m,
                    }).collect::<Vec<_>>();
                current.scene.update_instances(&transforms,next)?;
                for (instance,matrix) in current.render_scene.instances.iter_mut()
                    .zip(matrices.iter()) {instance.world_transform=*matrix;}
                current.render_scene.document_revision=revision;
                current.revision=revision;
                current.transform_revision=next;
                current.preview_applied=false;
                if first_frame_smoke_requested() {
                    eprintln!("[RC18] WRY_GPU_TRANSFORM_COMMIT_IN_PLACE_OK; revision={}; noSceneRebuild=1; noDCompDetach=1",revision);
                }
            }
            let do_preview=preview_items.as_ref().is_some_and(|items|!items.is_empty());
            if do_preview || current.preview_applied {
                let ids=current.render_scene.instances.iter().map(|i|i.object_id.clone())
                    .collect::<Vec<_>>();
                let world=app_worker.state::<Mutex<DocumentState>>()
                    .lock().map_err(|_|"SCENE_LOCK_POISONED")?
                    .preview_world_matrices(preview_items.as_deref().unwrap_or(&[]),&ids)?;
                let transforms=world.into_iter().enumerate().map(|(index,m)|
                    rw_kernel_gpu::GpuInstanceTransform{instance_id:index as u32,world_transform:m})
                    .collect::<Vec<_>>();
                state.assert_current(request)?;
                let next=current.transform_revision.checked_add(1)
                    .ok_or("RC18_PREVIEW_TRANSFORM_REVISION_EXHAUSTED")?;
                current.scene.update_instances(&transforms,next)?;
                current.transform_revision=next;
                current.preview_applied=do_preview;
            }
            if current.appearance!=appearance {
                appearance.validate(&current.render_scene)?;
                state.assert_current(request)?;
                current.scene.set_appearance(&current.render_scene,&appearance)?;
                current.appearance=appearance.clone();
            }
            if !current.scene.gpu_hdr_enabled() || current.scene.appearance_revision()==0 {
                return Err("RC18_WRY_PBR_APPEARANCE_NOT_ACTIVE".into());
            }
            state.assert_current(request)?;
            let gpu_started=Instant::now();
            // Scope the capture to exactly this native GPU submission. The
            // existing render path performs the copy and GPU fence before
            // returning; no extra GPU session or fullscreen readback.
            let mut capture_setup_error=None;
            let capture_env=match capture_request.as_ref(){
                Some(req)=>match Pfc2cCaptureEnv::arm(&app_worker,req,width,height){
                    Ok(env)=>Some(env),
                    Err(error)=>{capture_setup_error=Some(error);None}
                },
                None=>None,
            };
            let gpu=current.scene.render_composition_with_camera(0,sample_count,&camera)?;
            let capture_report=capture_env.as_ref().map(|env|env.read_report(current.revision))
                .or_else(||capture_setup_error.map(|error|serde_json::json!({
                    "status":"CAPTURE_INVALID","error":error
                })));
            drop(capture_env);
            let gpu_submit_ms=gpu_started.elapsed().as_secs_f64()*1000.;
            if gpu.transferred_pixel_bytes!=0 {
                return Err("RC18_WRY_UNEXPECTED_CPU_PIXEL_TRANSFER".into());
            }
            let document_after=app_worker.state::<Mutex<DocumentState>>()
                .lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
            if document_after!=current.revision {
                return Err("RC18_WRY_DOCUMENT_CHANGED_DURING_PRESENT".into());
            }
            state.assert_current(request)?;
            // Staged scene is not published until the STA atomic z-order
            // commit below. Never mark a hidden Present as visible evidence.
            if !is_staged {
                app_worker.state::<WryCompositionProof>().mark_presented(current.revision);
            }
            if first_frame_smoke_requested() {
                eprintln!("[RC18] WRY_GPU_WORKER_PRESENT_OK; offSta=1; fence={}; zeroReadback=1; revision={}; viewport={}x{}; offset={},{}; gpuMs={}; spp={}",
                    gpu.fence_completed_value,current.revision,width,height,left,top,
                    gpu.gpu_dispatch_ms.map(|ms|format!("{ms:.3}"))
                        .unwrap_or_else(||"n/a".to_string()),gpu.samples);
            }
            if first_frame_smoke_requested() &&
                (viewport_width!=width||viewport_height!=height) {
                eprintln!("[RC18] WRY_GPU_ADAPTIVE_VIEWPORT_OK; output={}x{}; viewport={}x{}; zeroReadback=1",
                    width,height,viewport_width,viewport_height);
            }
            let report=WryNativeFrameReport{
                capture_report,
                contract:"rw.kernel.max.wry-native-frame/0.1",
                document_revision:current.revision,gpu,
                shading_mode:if current.appearance.lighting.mode=="HDRI" {
                    "pbr-studio-hdr"
                }else{"pbr-lights"},
                appearance_revision:current.scene.appearance_revision(),
                gpu_submit_ms,viewport_width,viewport_height,
            };
            // Move PresentLease back to async executor. Gate stays acquired
            // until Wry publishes the staged visual or aborts handoff.
            Ok::<(WryNativeFrameReport,bool,PresentLease),String>((report,is_staged,lease))
        }).await.map_err(|e|format!("RC18_WRY_GPU_WORKER_JOIN:{e}"));
        let resolved=output.and_then(|result|result);
        if resolved.is_err() && app.state::<WryGpuPresentationState>()
            .closing.load(Ordering::Acquire){let _=webview.close();}
        let (report,is_staged,lease)=resolved?;
        let published:Result<(),String>=async {
        if is_staged {
            // Run the ONLY visibility switch on Wry STA, after successful
            // native Present. The old scene is retained until the atomic
            // DComp z-order commit succeeds, with zero blank intermediate
            // commits. No GPU fence wait is performed on the UI thread.
            let (commit_tx,commit_rx)=mpsc::channel();
            let commit_app=app.clone();
            let published_revision=report.document_revision;
            webview.with_webview(move |platform|{
                let outcome=(||->Result<(),String>{
                    let state=commit_app.state::<WryGpuPresentationState>();
                    state.assert_current(request)?;
                    let controller=platform.controller();
                    let mut staged=state.staged.try_lock()
                        .map_err(|_|"RC18_WRY_GPU_PRESENT_BUSY")?;
                    // The swap atomically moves the current scene out of the guard.
                    // Keep this lock mutable; the earlier frame staging lock is read-only.
                    let mut active=state.active.try_lock()
                        .map_err(|_|"RC18_WRY_GPU_PRESENT_BUSY")?;
                    let slot=staged.as_ref().ok_or("RC18_WRY_STAGE_MISSING")?.visual_slot;
                    if !wry::rw_activate_composition_gpu_visual(&controller,slot){
                        return Err("RC18_WRY_DCOMP_ATOMIC_ACTIVATE_FAILED".into());
                    }
                    let retired=active.take();
                    *active=staged.take();
                    if let Some(mut old)=retired{
                        // Detach ONLY the now-hidden old slot. If a best-effort
                        // cleanup fails, the already-committed new frame stays
                        // visible; do not invalidate a successful frame.
                        let _=old.scene.detach_composition();
                        let _=wry::rw_commit_gpu_composition(&controller);
                    }
                    commit_app.state::<WryCompositionProof>()
                        .mark_presented(published_revision);
                    if first_frame_smoke_requested(){
                        eprintln!("[RC18] WRY_GPU_SCENE_SWAP_ATOMIC_OK; revision={}; slot={}; oldKeptUntilPresent=1; zeroReadback=1",
                            published_revision,slot);
                    }
                    Ok(())
                })();
                let _=commit_tx.send(outcome);
            }).map_err(|e|format!("RC18_WRY_DCOMP_ACTIVATE_DISPATCH:{e}"))?;
            let activation=tauri::async_runtime::spawn_blocking(move ||
                commit_rx.recv_timeout(Duration::from_secs(20)))
                .await.map_err(|e|format!("RC18_WRY_DCOMP_ACTIVATE_JOIN:{e}"))?;
            match activation{
                Ok(Ok(()))=>{},
                Ok(Err(reason))=>return Err(reason),
                Err(_)=>{
                    // The queued STA callback must not publish this stage
                    // after the caller has abandoned its PresentLease.
                    app.state::<WryGpuPresentationState>().cancel_request(request);
                    return Err("RC18_WRY_DCOMP_ACTIVATE_TIMEOUT".into());
                },
            }
        }
            Ok(())
        }.await;
        // The lease is released ONLY after staged visibility was committed.
        drop(lease);
        if app.state::<WryGpuPresentationState>().closing.load(Ordering::Acquire){
            let _=webview.close();
        }
        published?;
        Ok(report)
    }
}

/// Developer-only first-frame evidence. Called by the *existing* HTML/Tauri
/// UI after two animation frames, using the exact revision returned by native
/// Present. This is a DXR Present smoke, NOT photographic proof of visible
/// pixels and NEVER a release acceptance marker.
#[tauri::command]
pub fn rc18_wry_smoke_complete(
    app:AppHandle,revision:u64,
    document:State<'_,Mutex<DocumentState>>,
    proof:State<'_,WryCompositionProof>,
)->Result<(),String>{
    if !first_frame_smoke_requested(){return Err("RC18_WRY_SMOKE_NOT_REQUESTED".into())}
    let current=document.lock().map_err(|_|"SCENE_LOCK_POISONED")?.data.document.revision;
    if proof.status()!=1 || revision==0 || current!=revision ||
        proof.last_presented_revision()!=revision {
        return Err("RC18_WRY_DXR_PRESENT_PROOF_INCOMPLETE".into());
    }
    // A successful flip-chain Present alone could still be the debug shader.
    // Probe the real native GPU session, never client-provided JS metadata.
    let presentation=app.state::<WryGpuPresentationState>();
    let active=presentation.active.lock().map_err(|_|"RC18_GPU_STATE_POISONED")?;
    let gpu=active.as_ref().ok_or("RC18_WRY_PBR_SCENE_MISSING")?;
    if gpu.revision!=revision || !gpu.scene.gpu_hdr_enabled() ||
       gpu.scene.appearance_revision()==0 {
        return Err("RC18_WRY_PBR_RUNTIME_PROOF_INCOMPLETE".into());
    }
    let shading=if gpu.appearance.lighting.mode=="HDRI" {"pbr-studio-hdr"} else {"pbr-lights"};
    let appearance_rev=gpu.scene.appearance_revision();
    eprintln!("[PASS] RC18_WRY_DXR_PRESENT_RUNTIME_SMOKE revision={revision}; singleDocument=1; zeroReadback=1; shadingMode={shading}; appearanceRevision={appearance_rev}; visibility=NOT_ACCEPTED");
    if visual_review_requested() {
        // A developer visually inspects the SAME ordinary Tauri editor, with
        // the attached DXR swapchain still alive. No second controller/host.
        // This never certifies visibility automatically: manual review needed.
        eprintln!("[RC18] WRY_DXR_VISUAL_REVIEW_OPEN; window held until user closes; visibility=NOT_ACCEPTED");
    } else {
        // The legacy automated smoke is intentionally short and deterministic.
        app.exit(0);
    }
    Ok(())
}
/// Fail the developer-only smoke explicitly rather than hanging until timeout.
#[tauri::command]
pub fn rc18_wry_smoke_abort(app:AppHandle,reason:String)->Result<(),String>{
    if !first_frame_smoke_requested(){return Err("RC18_WRY_SMOKE_NOT_REQUESTED".into())}
    let safe:String=reason.chars().take(180)
        .map(|c|if c.is_ascii_alphanumeric()||"_:- .".contains(c){c}else{'_'})
        .collect();
    eprintln!("[RC18][ERROR] WRY_DXR_SMOKE_ABORT {safe}");
    app.exit(36);
    Ok(())
}

/// A Wry main-window resize invalidates queued GPU intentions without ever
/// waiting on a GPU fence in the Tauri/UI thread. The JS bridge waits for
/// layout to settle before submitting one new frame of the final dimensions.
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn window_resized(app:&AppHandle){
    app.state::<WryGpuPresentationState>().mark_resize();
}

#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn window_extent_changed(app:&AppHandle,width:u32,height:u32){
    // A native minimize can produce zero extent even when Chromium retains
    // its previous CSS box. Do not resize the live swapchain to 1x1.
    let suspended=width==0||height==0;
    let was_suspended=app.state::<WryGpuPresentationState>().window_zero_extent
        .swap(suspended,Ordering::AcqRel);
    if first_frame_smoke_requested() && was_suspended!=suspended {
        eprintln!("[RC18] WRY_VIEWPORT_{}; physical={}x{}; gpuSessionPreserved=1",
            if suspended {"SUSPENDED"} else {"RESTORED"},width,height);
    }
}

/// Do not allow the WebView2 CompositionController to be destroyed while
/// DXGI is presenting from another thread. Tauri closes the window again
/// after the worker has released its exclusive PresentLease.
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn defer_close_if_presenting(app:&AppHandle)->bool{
    let state=app.state::<WryGpuPresentationState>();
    if state.presenting.load(Ordering::Acquire){
        state.begin_close();
        eprintln!("[RC18] WRY_GPU_CLOSE_DEFERRED_UNTIL_PRESENT_FENCE");
        return true;
    }
    false
}

/// Only runs while the matching Wry-owned WebView is still alive.
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn shutdown(app:&AppHandle){
    // A late queued callback must never reactivate a closing controller.
    if visual_review_requested() {
        eprintln!("[RC18] WRY_DXR_VISUAL_REVIEW_WINDOW_CLOSED; visibility=NOT_ACCEPTED");
    }
    app.state::<WryCompositionProof>().close();
    let state=app.state::<WryGpuPresentationState>();
    // Invalidates in-flight CPU scene evaluation and queued with_webview callbacks.
    state.begin_close();
    // Since CloseRequested was deferred while PresentLease was held, this
    // acquire cannot wait on a GPU fence. Never block STA as a fallback.
    if let Ok(mut staged)=state.staged.try_lock(){
        if let Some(stage)=staged.as_mut(){let _=stage.scene.detach_composition();}
        staged.take();
    }else{eprintln!("[RC18][ERROR] GPU_CLOSE_STAGE_STILL_LOCKED");}
    if let Ok(mut current)=state.active.try_lock(){
        if let Some(active)=current.as_mut(){let _=active.scene.detach_composition();}
        current.take();
    }else{
        eprintln!("[RC18][ERROR] GPU_CLOSE_SCENE_STILL_LOCKED");
    };
}

/// Runtime proof is asynchronous on the existing Wry STA. Never block Tauri
/// setup waiting for a callback that may require that same message pump.
/// The native-frame command is gated on this exact proof, not on feature flags.
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn verify_main_webview_on_ui_thread(
    app:&mut tauri::App,
)->Result<(),Box<dyn std::error::Error>>{
    let main=app.get_webview_window("main")
        .ok_or("RC18_MAIN_TAURI_WEBVIEW_MISSING")?;
    let app_ui=app.handle().clone();
    let preflight=std::env::args_os().any(|a|
        a.as_os_str()==std::ffi::OsStr::new("--wry-composition-preflight"));
    main.with_webview(move |platform|{
        let controller=platform.controller();
        // Also validates that this is the base controller registered by the
        // Wry CompositionController factory for the single main WebView.
        let available=unsafe{
            wry::rw_with_composition_gpu_visual(&controller,|visual|!visual.is_null())
        }==Some(true);
        let transparent=available && wry::rw_is_composition_background_transparent(&controller);
        let verified=available && transparent;
        app_ui.state::<WryCompositionProof>().mark_result(verified);
        if verified {
            crate::startup_log("WRY_COMPOSITION_OK","visual ready");
            eprintln!("[RC18] WRY_COMPOSITION_VISUAL_ACCESS_READY controller=Wry; document=Tauri; gpuAttached=0");
            if preflight {
                // Controller-only smoke. This deliberately does NOT claim a
                // DXR Present, visible pixels or production acceptance.
                eprintln!("[PASS] RC18_WRY_CONTROLLER_RUNTIME_PREFLIGHT");
                app_ui.exit(0);
            }
        }else{
            let code=if !available {"WRY_COMPOSITION_VISUAL_NOT_AVAILABLE"}
                     else {"WRY_WEBVIEW2_ALPHA_NOT_TRANSPARENT"};
            crate::startup_log("WRY_COMPOSITION_FAILED",code);
            eprintln!("[RC18][ERROR] {code}; no DXR backend claimed");
            if preflight{app_ui.exit(34);}
        }
    })?;
    Ok(())
}

/// In an installed RW_PILOT session, startup must not treat a missing or stale
/// wry-native policy as ordinary legacy Tauri. Dev target-dir builds are exempt.
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn verify_noarg_pilot_policy()->Result<(),String>{
    if std::env::args_os().skip(1).next().is_some(){return Ok(())}
    let exe=std::env::current_exe().map_err(|e|format!("RC18_PILOT_EXE_PATH:{e}"))?;
    let Some(bin)=exe.parent() else{return Err("RC18_PILOT_EXE_PARENT_MISSING".into())};
    if !bin.file_name().is_some_and(|n|n.to_string_lossy().eq_ignore_ascii_case("bin")){
        return Ok(());
    }
    let raw=std::fs::read_to_string(bin.join("RW_KERNEL_MAX.presentation.json"))
        .map_err(|e|format!("RC18_WRY_PILOT_POLICY_MISSING_OR_UNREADABLE:{e}"))?;
    let policy:serde_json::Value=serde_json::from_str(&raw)
        .map_err(|_|"RC18_WRY_PILOT_POLICY_JSON_INVALID".to_string())?;
    let identity:serde_json::Value=serde_json::from_str(include_str!("../../SOURCE_IDENTITY.json"))
        .map_err(|_|"RC18_COMPILED_IDENTITY_INVALID".to_string())?;
    let build=identity.get("build").and_then(|v|v.as_str())
        .ok_or("RC18_COMPILED_BUILD_MISSING")?;
    if policy.get("contract").and_then(|v|v.as_str())!=Some("RW_KERNEL_MAX_PILOT_PRESENTATION_0.1") ||
       policy.get("mode").and_then(|v|v.as_str())!=Some("wry-native") ||
       policy.get("build").and_then(|v|v.as_str())!=Some(build){
       return Err("RC18_WRY_PILOT_POLICY_SOURCE_MISMATCH".into());
    }
    Ok(())
}

#[cfg(test)]
mod p13_presentation_gate_tests {
    use super::*;
    #[test]
    fn busy_render_never_increments_generation_or_blocks_sta() {
        let state=WryGpuPresentationState::default();
        let first=state.begin_request().unwrap();
        state.presenting.store(true,Ordering::Release);
        assert_eq!(state.begin_request().unwrap_err(),"RC18_WRY_GPU_PRESENT_BUSY");
        assert_eq!(state.newest_request.load(Ordering::Acquire),first);
        state.presenting.store(false,Ordering::Release);
        assert_eq!(state.begin_request().unwrap(),first+1);
    }
    #[test]
    fn close_and_cancel_invalidate_queued_callbacks() {
        let state=WryGpuPresentationState::default();
        let first=state.begin_request().unwrap();
        state.cancel_request(first);
        assert_eq!(state.assert_current(first).unwrap_err(),
                   "RC18_WRY_FRAME_SUPERSEDED_BEFORE_PRESENT");
        let next=state.begin_request().unwrap();
        state.begin_close();
        assert_eq!(state.assert_current(next).unwrap_err(),"RC18_WRY_GPU_SESSION_CLOSING");
        assert_eq!(state.begin_request().unwrap_err(),"RC18_WRY_GPU_SESSION_CLOSING");
    }
}
