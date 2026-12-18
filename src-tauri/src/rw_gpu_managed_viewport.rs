//! RC82-S3 native session adapter. The editor sends immutable scene / camera /
//! overlay changes; an independent C++ RW_KERNEL_GPU scheduler owns EVERY frame,
//! GPU fence, DComp Present and temporal ACK. JS never requests a frame here.
use super::*;
use std::sync::atomic::AtomicBool;
#[cfg(all(windows,feature="native-composition-wry"))]
use std::sync::{atomic::Ordering,Mutex};
use tauri::AppHandle;
#[cfg(all(windows,feature="native-composition-wry"))]
use tauri::Manager;

#[derive(Default)]
pub struct RwGpuManagedState {
    busy:AtomicBool,
    closing:AtomicBool,
    #[cfg(all(windows,feature="native-composition-wry"))]
    native:Mutex<Option<ManagedSession>>,
}

#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct ManagedStatus {
    contract:&'static str,enabled:bool,compiled:bool,reason:&'static str,
    progressive_available:bool,startup_progressive:bool,startup_beauty:bool,
    native_only:bool,
}
#[tauri::command]
pub fn rw_gpu_managed_status(app:AppHandle)->ManagedStatus {
    let compiled=cfg!(all(windows,feature="native-composition-wry"));
    #[cfg(all(windows,feature="native-composition-wry"))]
    let enabled=compiled&&super::review_requested()&&
      app.state::<crate::rc18_wry_composition::WryCompositionProof>().is_verified()&&
      std::env::current_exe().ok().and_then(|exe|exe.parent().map(|p|p.join("rw_gpu_dcomp_session.dll")))
        .is_some_and(|dll|dll.is_file());
    #[cfg(not(all(windows,feature="native-composition-wry")))]
    let enabled=false;
    let _=app;
    // S20D: deployment receipt selects the standalone native reconstruction
    // policy BEFORE the first GPU update; this is not an NRD fallback.
    let native_only=std::env::current_exe().ok()
        .and_then(|exe|exe.parent().map(|dir|dir.join("rw_rt_native_only_assets.json")))
        .is_some_and(|receipt|receipt.is_file());
    // RT5-B: selectable in an enabled native session without env opt-in.
    // This says NOTHING about DXR/NRD READY: the exact runtime query below
    // returns READY/CAN_INITIALIZE/UNSUPPORTED/FAILED after session creation.
    let progressive_requested=std::env::var("RW_GPU_RT3D_EXPERIMENTAL")
        .ok().is_some_and(|v|v=="1");
    let startup_progressive=progressive_requested&&std::env::args_os()
        .any(|arg|arg.as_os_str()==std::ffi::OsStr::new("--rw-beauty-progressive"));
    let startup_beauty=std::env::args_os()
        .any(|arg|arg.as_os_str()==std::ffi::OsStr::new("--rw-beauty-interactive"));
    ManagedStatus{contract:"rw.gpu.managed-status/1",compiled,enabled,
       progressive_available:enabled,
       startup_progressive:enabled&&startup_progressive,startup_beauty:enabled&&startup_beauty,
       native_only,
       reason:if enabled{"READY"}else{"LEGACY_OR_NOT_READY"}}
}

// Explicit read-only RT readiness, never fabricated from environment opt-in.
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct ManagedRtStatus {
    contract:&'static str,state:&'static str,selectable:bool,diagnostic:String,
    unavailable_reconstructions:Vec<rw_render_contracts::reconstruction::ReconstructionAvailability>,
}
#[tauri::command]
pub fn rw_gpu_managed_rt_status(app:AppHandle)->ManagedRtStatus {
    #[cfg(not(all(windows,feature="native-composition-wry")))] {
        let _=app;
        return ManagedRtStatus{unavailable_reconstructions:rw_kernel_gpu::reconstruction::unavailable_reconstructions(),contract:"rw.gpu.rt5-status/1",state:"UNSUPPORTED",
            selectable:false,diagnostic:"RW_RT5_B_NATIVE_NOT_COMPILED".into()};
    }
    #[cfg(all(windows,feature="native-composition-wry"))] {
        let s=app.state::<RwGpuManagedState>();
        let guard=match s.native.lock(){Ok(guard)=>guard,Err(_)=>return ManagedRtStatus{
            unavailable_reconstructions:rw_kernel_gpu::reconstruction::unavailable_reconstructions(),
            contract:"rw.gpu.rt5-status/1",state:"FAILED",selectable:false,
            diagnostic:"RW_RT5_B_STATUS_LOCK_POISONED".into()}};
        let Some(session)=guard.as_ref() else{return ManagedRtStatus{
            unavailable_reconstructions:rw_kernel_gpu::reconstruction::unavailable_reconstructions(),
            contract:"rw.gpu.rt5-status/1",state:"NOT_OPEN",selectable:false,
            diagnostic:"RW_RT5_B_SESSION_NOT_OPEN".into()}};
        let (code,detail)=session.module.progressive_status(session.id);
        let (state,selectable)=match code{0=>("READY",true),1=>("CAN_INITIALIZE",true),
            2=>("UNSUPPORTED",false),3=>("FAILED",false),_=>("FAILED",false)};
        let (reconstruction_code,reconstruction_detail)=session.module.reconstruction_status(session.id);
        ManagedRtStatus{unavailable_reconstructions:rw_kernel_gpu::reconstruction::reconstruction_availability(reconstruction_code,reconstruction_detail),contract:"rw.gpu.rt5-status/1",state,selectable,diagnostic:detail}
    }
}

#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct ManagedUpdateReceipt {
    contract:&'static str,scene_revision:u64,mesh_count:u32,instance_count:u32,
    update_kind:&'static str,visual_bound:bool,
}

#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct ManagedStatsReceipt {
    contract:&'static str,
    accepted_frames:u64,overlay_frames:u64,rejected_frames:u64,
    failures:u32,benchmark_active:bool,benchmark_done:bool,
    benchmark_cancelled:bool,benchmark_fps:f64,benchmark_frames:u64,
    last_frame_ms:f64,average_gpu_ms:Option<f64>,average_present_ms:Option<f64>,
    nvidia_dlaa_frames:u64,nvidia_sr_frames:u64,
    last_dlaa:bool,last_sr:bool,visual_committed:bool,
    // RT5-B2: actual DComp frame evidence, not just DXR/NRD READY.
    progressive_frame_state:&'static str,progressive_frame_diagnostic:String,
    // RT6-0: from a physically presented RT frame only. NOT verified SPP.
    rt_dispatch_samples:Option<u32>,rt_nrd_frame_index:Option<u32>,
    rt_nrd_history_reset:Option<bool>,rt_present_sequence:Option<u64>,
    rt_applied_profile:Option<String>,rt_applied_profile_sequence:Option<u64>,
    // PROG-SPP-1: real current-state DComp progress; no fabricated SPP from
    // the generic frame counter. Absence means old DLL/unavailable.
    rt_progress:Option<ManagedRtProgressReceipt>,
}

#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct ManagedRtProgressReceipt {
    state:&'static str,epoch:u64,present_sequence:u64,
    presented_spp:u32,target_spp:u32,
}

#[cfg(all(windows,feature="native-composition-wry"))]
mod ffi {
    use std::{ffi::{c_char,c_void},mem,ptr};
    #[link(name="kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(path:*const u16)->*mut c_void;
        fn GetProcAddress(h:*mut c_void,name:*const c_char)->*mut c_void;
        fn FreeLibrary(h:*mut c_void)->i32;
    }
    pub const ABI:u32=0x0001_0000;
    #[repr(C)]
    pub struct Scene {
        pub size:u32,pub abi:u32,pub draw:*const c_void,pub beauty:*const c_void,
        pub grid:*const c_void,pub instance_uids:*const u64,pub mesh_uids:*const u64,
        pub base_color_textures:*const c_void,
    }
    #[repr(C)]
    pub struct SceneV3 {pub base:Scene,pub authored_uv:*const c_void}
    #[repr(C)]
    pub struct SceneV4 {pub v3:SceneV3,pub authored_frames:*const c_void}
    #[repr(C)]
    pub struct SceneV5 {pub v4:SceneV4,pub regional:*const c_void}
    #[repr(C)]
    #[derive(Clone,Copy)]
    pub struct RegionalV1 {pub size:u32,pub abi:u32,pub instance_count:u32,pub span_count:u32,pub owner_count:u32,pub reserved:u32,pub instances:*const c_void,pub spans:*const c_void,pub owners:*const c_void}
    #[repr(C)]
    #[derive(Clone,Copy)]
    pub struct RegionalV2 {pub base:RegionalV1,pub emission_colors:*const c_void}
    #[repr(C)]
    pub struct RegionalV3 {pub v2:RegionalV2,pub optics:*const c_void}
    const _:()=assert!(mem::size_of::<RegionalV3>()==64);
    const _:()={assert!(mem::size_of::<SceneV4>()==72);assert!(mem::size_of::<SceneV5>()==80);assert!(mem::size_of::<RegionalV1>()==48);assert!(mem::size_of::<RegionalV2>()==56);};
    const _:()={assert!(mem::size_of::<Scene>()==56);assert!(mem::size_of::<SceneV3>()==64);};
    #[repr(C)]
    pub struct Camera {
        pub size:u32,pub abi:u32,pub flags:u32,pub reserved:u32,
        pub view:[f32;16],pub projection:[f32;16],pub vp:[f32;16],pub position:[f32;3],
    }
    #[repr(C)]
    pub struct Effects {
        pub size:u32,pub abi:u32,pub mode:u32,pub flags:u32,
        pub ao_strength:f32,pub ao_radius_px:f32,pub contact_strength:f32,
        pub shadows_enabled:u32,pub reflections_enabled:u32,pub reflection_steps:u32,
        pub shadow_strength:f32,pub reflection_strength:f32,
        pub reflection_max_distance:f32,pub reflection_max_roughness:f32,
    }
    #[repr(C)]
    #[derive(Default,Copy,Clone)]
    pub struct SchedulerStats {
        pub size:u32,pub abi:u32,
        pub accepted:u64,pub rejected:u64,pub overlay:u64,pub bench_frames:u64,
        pub bench_active:u32,pub bench_done:u32,pub bench_cancelled:u32,
        pub failures:u32,pub target_fps:u32,
        pub frame_ms:f64,pub gpu_ms:f64,pub present_ms:f64,pub bench_fps:f64,
    }
    #[repr(C)]
    #[derive(Default)]
    pub struct Stats {
        pub size:u32,pub abi:u32,pub scheduler:SchedulerStats,
        pub presented:u64,pub dlaa:u64,pub sr:u64,
        pub visual_ready:u32,pub visual_bound:u32,pub visual_committed:u32,
        pub last_dlaa:u32,pub last_sr:u32,
    }
    type Abi=unsafe extern "C" fn()->u32;
    type Open=unsafe extern "C" fn(*const u16,*mut u64)->i32;
    type Close=unsafe extern "C" fn(u64)->i32;
    type SetScene=unsafe extern "C" fn(u64,*const Scene)->i32;
    type SetMaterials=unsafe extern "C" fn(u64,u64,*const Scene,u32)->i32;
    type SceneRevision=unsafe extern "C" fn(u64,*mut u64)->i32;
    type SetTransforms=unsafe extern "C" fn(u64,u64,u32,*const u64,*const f32,*mut u64)->i32;
    type SetRtProfile=unsafe extern "C" fn(u64,u32)->i32;
    type RtProfileReceipt=unsafe extern "C" fn(u64,*mut u32,*mut u64)->i32;
    type SetCamera=unsafe extern "C" fn(u64,*const Camera)->i32;
    type SetEffects=unsafe extern "C" fn(u64,*const Effects)->i32;
    type SetEnvironment=unsafe extern "C" fn(u64,*const u16,f32)->i32;
    type SetOverlay=unsafe extern "C" fn(u64,*const c_void)->i32;
    type Wait=unsafe extern "C" fn(u64,u32)->i32;
    type Visual=unsafe extern "C" fn(u64,*mut c_void)->i32;
    type StatsFn=unsafe extern "C" fn(u64,*mut Stats)->i32;
    type Benchmark=unsafe extern "C" fn(u64,u32)->i32;
    type CaptureHdrRoi=unsafe extern "C" fn(u64,*const u16,f32,f32,u32)->i32;
    type CaptureHdrFull=unsafe extern "C" fn(u64,*const u16)->i32;
    type FinalStart=unsafe extern "C" fn(u64,*const u16,u32,u32,u32,u32,u32,u32,*mut u64)->i32;
    type FinalQuery=unsafe extern "C" fn(u64,*mut NativeFinalStatus)->i32;
    type FinalCancel=unsafe extern "C" fn(u64,u64)->i32;
    #[repr(C)]
    pub struct NativeFinalStatus {
        size:u32,abi:u32,state:u32,samples:u32,target_spp:u32,width:u32,height:u32,depth:u32,
        job_id:u64,fence:u64,diagnostic:[u8;192],
    }
    impl NativeFinalStatus {
        fn new()->Self{Self{size:std::mem::size_of::<Self>() as u32,abi:0,state:0,samples:0,target_spp:0,width:0,height:0,depth:0,job_id:0,fence:0,diagnostic:[0;192]}}
    }
    type ViewerError=unsafe extern "C" fn(u64,*mut c_char,u32)->i32;
    #[repr(C)]
    #[derive(Default)]
    pub struct ViewerSdrInfo {
        pub size:u32,pub abi:u32,pub width:u32,pub height:u32,
        pub frame_sequence:u64,pub byte_count:u64,pub state:u32,pub reserved:u32,
    }
    pub const VIEWER_ABI:u32=0x0008_0502;
    type ViewerArm=unsafe extern "C" fn(u64)->i32;
    type ViewerRead=unsafe extern "C" fn(u64,*mut ViewerSdrInfo,*mut u8,u64)->i32;
    type LastOpenError=unsafe extern "C" fn(*mut c_char,u32)->i32;
    // Read-only status of the CURRENT native session, not an RT initialization call.
    type RtStatus=unsafe extern "C" fn(u64,*mut c_char,u32)->i32;
    type FrameHealth=unsafe extern "C" fn(u64,*mut c_char,u32)->i32;
    #[repr(C)]
    #[derive(Default)]
    pub struct Rt6Telemetry {
        pub size:u32,pub abi:u32,pub valid:u32,pub mode:u32,pub present_sequence:u64,
        pub rt_dispatch_samples:u32,pub nrd_frame_index:u32,pub nrd_history_reset:u32,pub reserved:u32,
    }
    type Rt6Query=unsafe extern "C" fn(u64,*mut Rt6Telemetry)->i32;
    #[repr(C)]
    #[derive(Default)]
    pub struct RtProgress {
        pub size:u32,pub abi:u32,pub state:u32,pub reserved:u32,
        pub epoch:u64,pub present_sequence:u64,
        pub presented_spp:u32,pub target_spp:u32,
    }
    type RtProgressQuery=unsafe extern "C" fn(u64,*mut RtProgress)->i32;
    pub struct Module {
        lib:*mut c_void,open:Open,close:Close,
        scene:SetScene,materials:SetMaterials,scene_revision:SceneRevision,transforms:SetTransforms,rt_profile:SetRtProfile,profile_receipt:RtProfileReceipt,camera:SetCamera,effects:SetEffects,environment:SetEnvironment,
        overlay:SetOverlay,wait:Wait,bind:Visual,unbind:Visual,confirm:Close,
        begin:Close,commit:Close,abort:Close,quiesce:Close,
        stats:StatsFn,benchmark:Benchmark,last_open_error:Option<LastOpenError>,
        reconstruction_status:Option<RtStatus>,rt_status:Option<RtStatus>,frame_health:Option<FrameHealth>,rt6_query:Option<Rt6Query>,rt_progress_query:Option<RtProgressQuery>,capture_hdr_roi:Option<CaptureHdrRoi>,
        viewer_arm:Option<ViewerArm>,viewer_read:Option<ViewerRead>,viewer_error:Option<ViewerError>,
        capture_hdr_full:Option<CaptureHdrFull>,capture_hdr_beauty:Option<CaptureHdrFull>,
        final_start:Option<FinalStart>,final_query:Option<FinalQuery>,final_cancel:Option<FinalCancel>,
    }
    // All API calls are serialized through the Rust session mutex (apart from
    // worker-owned stats and visual readiness). The DLL is retained until close.
    unsafe impl Send for Module {}
    unsafe impl Sync for Module {}
    impl Module {
        pub fn load()->Result<Self,String>{
            use std::os::windows::ffi::OsStrExt;
            let dll=std::env::current_exe().map_err(|e|e.to_string())?
                .parent().ok_or("RW_GPU_S3_EXE_PARENT")?.join("rw_gpu_dcomp_session.dll");
            if !dll.is_file(){return Err("RW_GPU_S3_DCOMP_DLL_MISSING".into());}
            let wide:Vec<u16>=dll.as_os_str().encode_wide().chain([0]).collect();
            let lib=unsafe{LoadLibraryW(wide.as_ptr())};
            if lib.is_null(){return Err("RW_GPU_S3_DCOMP_DLL_LOAD_FAILED".into());}
            unsafe fn symbol<T:Copy>(lib:*mut c_void,name:&'static [u8])->Result<T,String>{
                let p=unsafe{GetProcAddress(lib,name.as_ptr().cast())};
                if p.is_null(){return Err(format!("RW_GPU_S3_SYMBOL_MISSING:{}",String::from_utf8_lossy(name)));}
                Ok(unsafe{mem::transmute_copy::<*mut c_void,T>(&p)})
            }
            let symbols=(||unsafe{Ok::<_,String>((
                symbol::<Abi>(lib,b"rw_gpu_dcomp_session_abi_v1\0")?,
                symbol::<Open>(lib,b"rw_gpu_dcomp_session_open_v1\0")?,
                symbol::<Close>(lib,b"rw_gpu_dcomp_session_close_v1\0")?,
                symbol::<SetScene>(lib,b"rw_gpu_dcomp_session_set_scene_v1\0")?,
                symbol::<SetRtProfile>(lib,b"rw_gpu_dcomp_session_set_rt_profile_v1\0")?,
                symbol::<RtProfileReceipt>(lib,b"rw_gpu_dcomp_session_rt_profile_receipt_v1\0")?,
                symbol::<SetCamera>(lib,b"rw_gpu_dcomp_session_set_camera_v1\0")?,
                symbol::<SetEffects>(lib,b"rw_gpu_dcomp_session_set_effects_v1\0")?,
                symbol::<SetEnvironment>(lib,b"rw_gpu_dcomp_session_set_environment_v1\0")?,
                symbol::<SetOverlay>(lib,b"rw_gpu_dcomp_session_set_overlay_v1\0")?,
                symbol::<Wait>(lib,b"rw_gpu_dcomp_session_wait_visual_ready_v1\0")?,
                symbol::<Visual>(lib,b"rw_gpu_dcomp_session_bind_visual_v1\0")?,
                symbol::<Visual>(lib,b"rw_gpu_dcomp_session_unbind_visual_v1\0")?,
                symbol::<Close>(lib,b"rw_gpu_dcomp_session_confirm_visual_committed_v1\0")?,
                symbol::<Close>(lib,b"rw_gpu_dcomp_session_begin_update_v1\0")?,
                symbol::<Close>(lib,b"rw_gpu_dcomp_session_commit_update_v1\0")?,
                symbol::<Close>(lib,b"rw_gpu_dcomp_session_abort_update_v1\0")?,
                symbol::<Close>(lib,b"rw_gpu_dcomp_session_quiesce_v1\0")?,
                symbol::<StatsFn>(lib,b"rw_gpu_dcomp_session_stats_v1\0")?,
                symbol::<Benchmark>(lib,b"rw_gpu_dcomp_session_benchmark_v1\0")?,
            ))})();
            match symbols {
                Ok((abi,open,close,scene,rt_profile,profile_receipt,camera,effects,environment,overlay,wait,bind,unbind,
                    confirm,begin,commit,abort,quiesce,stats,benchmark))=>{
                    if unsafe{abi()}!=ABI{unsafe{FreeLibrary(lib)};return Err("RW_GPU_S3_DCOMP_ABI_MISMATCH".into());}
                    // Older DLLs may lack this additive diagnostic export; never
                    // fail loading an otherwise compatible native session.
                    let last_open_error=unsafe{
                        let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_last_open_error_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,LastOpenError>(&p))}
                    };
                    let reconstruction_status=unsafe{
                        let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_reconstruction_status_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,RtStatus>(&p))}
                    };
                    let rt_status=unsafe{
                        let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_rt_progressive_status_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,RtStatus>(&p))}
                    };
                    let frame_health=unsafe{
                        let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_rt_frame_health_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,FrameHealth>(&p))}
                    };
                    let rt6_query=unsafe{
                        let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_rt_telemetry_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,Rt6Query>(&p))}
                    };
                    let rt_progress_query=unsafe{
                        let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_rt_accumulation_progress_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,RtProgressQuery>(&p))}
                    };
                    let capture_hdr_roi=unsafe{
                        let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_request_hdr_roi_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,CaptureHdrRoi>(&p))}
                    };
                    let capture_hdr_full=unsafe{
                        let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_request_hdr_full_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,CaptureHdrFull>(&p))}
                    };
                    let capture_hdr_beauty=unsafe{
                        let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_request_hdr_beauty_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,CaptureHdrFull>(&p))}
                    };
                    let final_start=unsafe{let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_final_start_v3\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,FinalStart>(&p))}};
                    let final_query=unsafe{let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_final_status_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,FinalQuery>(&p))}};
                    let final_cancel=unsafe{let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_final_cancel_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,FinalCancel>(&p))}};
                    let viewer_error=unsafe{
                        let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_viewer_capture_error_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,ViewerError>(&p))}
                    };
                    let viewer_arm=unsafe{
                        let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_request_viewer_sdr_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,ViewerArm>(&p))}
                    };
                    let viewer_read=unsafe{
                        let p=GetProcAddress(lib,b"rw_gpu_dcomp_session_read_viewer_sdr_v1\0".as_ptr().cast());
                        if p.is_null(){None}else{Some(mem::transmute_copy::<*mut c_void,ViewerRead>(&p))}
                    };
                    let scene_revision=match unsafe{symbol::<SceneRevision>(lib,b"rw_gpu_dcomp_session_scene_revision_v1\0")}{Ok(v)=>v,Err(e)=>{unsafe{FreeLibrary(lib)};return Err(e);}};
                    let transforms=match unsafe{symbol::<SetTransforms>(lib,b"rw_gpu_dcomp_session_set_transforms_v1\0")}{Ok(v)=>v,Err(e)=>{unsafe{FreeLibrary(lib)};return Err(e);}};
                    let materials=match unsafe{symbol::<SetMaterials>(lib,b"rw_gpu_dcomp_session_set_materials_v1\0")}{Ok(v)=>v,Err(e)=>{unsafe{FreeLibrary(lib)};return Err(e);}};
                    Ok(Self{lib,open,close,scene,materials,scene_revision,transforms,rt_profile,profile_receipt,camera,effects,environment,overlay,wait,bind,unbind,
                        confirm,begin,commit,abort,quiesce,stats,benchmark,last_open_error,reconstruction_status,rt_status,frame_health,rt6_query,rt_progress_query,capture_hdr_roi,capture_hdr_full,capture_hdr_beauty,viewer_arm,viewer_read,viewer_error,final_start,final_query,final_cancel})
                }
                Err(e)=>{unsafe{FreeLibrary(lib)};Err(e)}
            }
        }
        pub fn open(&self)->Result<u64,String>{
            let shader=super::super::native::shader_directory()?;
            let mut id=0;
            let rc=unsafe{(self.open)(shader.as_ptr(),&mut id)};
            if rc!=0||id==0{
                let mut detail=String::new();
                if let Some(read_error)=self.last_open_error{
                    let mut buffer=[0i8;256];
                    if unsafe{read_error(buffer.as_mut_ptr(),buffer.len() as u32)}==0{
                        detail=unsafe{std::ffi::CStr::from_ptr(buffer.as_ptr())}
                            .to_string_lossy().into_owned();
                    }
                }
                return Err(format!("RW_GPU_S3_SESSION_OPEN_FAILED:rc={rc}:{}",
                    if detail.is_empty(){"NATIVE_DIAGNOSTIC_UNAVAILABLE"}else{&detail}));
            }
            Ok(id)
        }
        pub fn begin(&self,id:u64)->Result<(),String>{self.call("BEGIN",unsafe{(self.begin)(id)})}
        pub fn commit(&self,id:u64)->Result<(),String>{self.call("COMMIT",unsafe{(self.commit)(id)})}
        pub fn abort(&self,id:u64){let _=unsafe{(self.abort)(id)};}
        pub fn scene_revision(&self,id:u64)->Result<u64,String>{
            let mut out=0;self.call("SCENE_REVISION",unsafe{(self.scene_revision)(id,&mut out)})?;Ok(out)
        }
        pub fn transforms(&self,id:u64,expected:u64,uids:&[u64],matrices:&[[f32;16]])->Result<u64,String>{
            if uids.len()!=matrices.len()||uids.is_empty()||uids.len()>20000{return Err("RW_PERF_TRANSFORM_COUNT".into());}
            let mut out=0;self.call("TRANSFORMS",unsafe{(self.transforms)(id,expected,uids.len() as u32,uids.as_ptr(),matrices.as_ptr().cast::<f32>(),&mut out)})?;Ok(out)
        }
        pub fn materials(&self,id:u64,expected:u64,scene:&Scene,retain:bool)->Result<(),String>{self.call("MATERIALS",unsafe{(self.materials)(id,expected,scene,u32::from(retain))})}
        pub fn scene(&self,id:u64,scene:&Scene)->Result<(),String>{self.call("SCENE",unsafe{(self.scene)(id,scene)})}
        pub fn scene_v5(&self,id:u64,scene:&SceneV5)->Result<(),String>{self.call("SCENE",unsafe{(self.scene)(id,ptr::from_ref(scene).cast::<Scene>())})}
        pub fn scene_gas(&self,id:u64,scene:&SceneV5,gas:&rw_kernel_gpu::gas_transport::GasBank,plan:&rw_kernel_gpu::regional_material::RegionalScenePlan)->Result<(),String>{
            type Install=unsafe extern "C" fn(u64,*const Scene, *const u32,usize,*const u8,*const *const std::ffi::c_char,*const *const std::ffi::c_char)->i32;
            let address=unsafe{GetProcAddress(self.lib,b"rw_gpu_dcomp_session_set_scene_gas_workbench_v1\0".as_ptr().cast())};if address.is_null(){return Err("RW_GPU_GAS_CANDIDATE_DLL_REQUIRED".into());}
            let install=unsafe{mem::transmute_copy::<*mut c_void,Install>(&address)};
            let instances=plan.scene().instances.iter().map(|i|std::ffi::CString::new(i.id.as_str())).collect::<Result<Vec<_>,_>>().map_err(|_|"MG_REGIONAL_INSTANCE_UID")?;
            let meshes=plan.scene().meshes.iter().map(|m|std::ffi::CString::new(m.id.as_str())).collect::<Result<Vec<_>,_>>().map_err(|_|"MG_REGIONAL_MESH_UID")?;
            let instance_uids=instances.iter().map(|i|i.as_ptr()).collect::<Vec<_>>();let mesh_uids=meshes.iter().map(|m|m.as_ptr()).collect::<Vec<_>>();
            let digest=gas.identity_bytes();self.call("GAS_SCENE",unsafe{install(id,ptr::from_ref(scene).cast::<Scene>(),gas.words().as_ptr(),gas.words().len(),digest.as_ptr(),instance_uids.as_ptr(),mesh_uids.as_ptr())})
        }
        pub fn scene_v4(&self,id:u64,scene:&SceneV4)->Result<(),String>{self.call("SCENE",unsafe{(self.scene)(id,ptr::from_ref(scene).cast::<Scene>())})}
        pub fn scene_v3(&self,id:u64,scene:&SceneV3)->Result<(),String>{self.call("SCENE",unsafe{(self.scene)(id,ptr::from_ref(scene).cast::<Scene>())})}
        pub fn set_rt_profile(&self,id:u64,profile:u32)->Result<(),String>{
            self.call("RT_PROFILE",unsafe{(self.rt_profile)(id,profile)})
        }
        pub fn rt_applied_profile(&self,id:u64)->(Option<&'static str>,Option<u64>){
            let mut value=u32::MAX;let mut sequence=0u64;
            let rc=unsafe{(self.profile_receipt)(id,&mut value,&mut sequence)};
            if rc!=0||sequence==0{return (None,None);}
            (match value{0=>Some("PROGRESSIVE_RT"),1=>Some("INTERACTIVE_RT"),_=>None},Some(sequence))
        }
        pub fn camera(&self,id:u64,camera:&Camera)->Result<(),String>{self.call("CAMERA",unsafe{(self.camera)(id,camera)})}
        pub fn arm_viewer_sdr(&self,id:u64)->Result<(),String>{
            let arm=self.viewer_arm.ok_or("VIEW0B2_NATIVE_CAPTURE_EXPORT_MISSING")?;
            self.call("VIEWER_GPU_ARM",unsafe{arm(id)})
        }
        pub fn poll_viewer_sdr(&self,id:u64)->Result<Option<(u32,u32,Vec<u8>)>,String>{
            let read=self.viewer_read.ok_or("VIEW0B2_NATIVE_READ_EXPORT_MISSING")?;
            let mut info=ViewerSdrInfo{size:mem::size_of::<ViewerSdrInfo>() as u32,
                abi:VIEWER_ABI,..ViewerSdrInfo::default()};
            let rc=unsafe{read(id,&mut info,ptr::null_mut(),0)};
            if rc==1{return Ok(None)}
            if rc!=0{return Err(format!("VIEW0B2_CAPTURE_QUERY:{rc}"))}
            if info.abi!=VIEWER_ABI||info.size!=mem::size_of::<ViewerSdrInfo>() as u32||
                info.state!=0||info.frame_sequence==0||info.width==0||info.height==0||
                info.width>4096||info.height>4096||
                u64::from(info.width)*u64::from(info.height)>8_400_000||
                info.byte_count!=u64::from(info.width)*u64::from(info.height)*4{
                return Err("VIEW0B2_CAPTURE_INVALID_POD".into());
            }
            let mut rgba=vec![0u8;info.byte_count as usize];
            let rc=unsafe{read(id,&mut info,rgba.as_mut_ptr(),rgba.len() as u64)};
            if rc!=0{return Err(format!("VIEW0B2_CAPTURE_READ:{rc}:{}",self.viewer_capture_error(id)))}
            Ok(Some((info.width,info.height,rgba)))
        }
        pub fn reconstruction_status(&self,id:u64)->(i32,String){
            let Some(status)=self.reconstruction_status else{return (2,"RW_RECONSTRUCTION_STATUS_SYMBOL_MISSING".into())};
            let mut text=[0i8;256];
            let code=unsafe{status(id,text.as_mut_ptr(),text.len() as u32)};
            let detail=unsafe{std::ffi::CStr::from_ptr(text.as_ptr())}.to_string_lossy().into_owned();
            (code,detail)
        }
        pub fn progressive_status(&self,id:u64)->(i32,String){
            let Some(status)=self.rt_status else{return (2,"RW_RT5_B_NATIVE_STATUS_SYMBOL_MISSING".into())};
            let mut text=[0i8;256];
            let code=unsafe{status(id,text.as_mut_ptr(),text.len() as u32)};
            let detail=unsafe{std::ffi::CStr::from_ptr(text.as_ptr())}.to_string_lossy().into_owned();
            (code,detail)
        }
        pub fn frame_health(&self,id:u64)->(&'static str,String){
            let Some(query)=self.frame_health else{
                return ("UNKNOWN","RW_RT5_FRAME_HEALTH_SYMBOL_MISSING".into());
            };
            let mut text=[0i8;256];
            let code=unsafe{query(id,text.as_mut_ptr(),text.len() as u32)};
            let detail=unsafe{std::ffi::CStr::from_ptr(text.as_ptr())}.to_string_lossy().into_owned();
            let state=match code{0=>"PRESENTED",1=>"PENDING",2=>"FAILED",_=>"UNKNOWN"};
            (state,detail)
        }
        pub fn rt6_telemetry(&self,id:u64)->Option<Rt6Telemetry>{
            let query=self.rt6_query?;
            let mut out=Rt6Telemetry::default();
            out.size=mem::size_of::<Rt6Telemetry>() as u32;out.abi=ABI;
            if unsafe{query(id,&mut out)}!=0 ||out.valid!=1 ||out.mode!=11{return None;}
            Some(out)
        }
        pub fn rt_accumulation_progress(&self,id:u64)->Option<RtProgress>{
            let query=self.rt_progress_query?;
            let mut out=RtProgress::default();
            out.size=mem::size_of::<RtProgress>() as u32;out.abi=ABI;
            if unsafe{query(id,&mut out)}!=0 ||out.state>4{return None;}
            Some(out)
        }
        pub fn effects(&self,id:u64,effects:&Effects)->Result<(),String>{
            let rc=unsafe{(self.effects)(id,effects)};
            if rc!=0 && effects.mode==11 {
                let (state,detail)=self.progressive_status(id);
                return Err(format!("RW_GPU_S3_RT5_B_PROGRESSIVE_REJECTED:rc={rc}:state={state}:{detail}"));
            }
            self.call("EFFECTS",rc)
        }
        pub fn overlay(&self,id:u64,overlay:&super::super::native::Overlay)->Result<(),String>{
            self.call("OVERLAY",unsafe{(self.overlay)(id,ptr::from_ref(overlay).cast::<c_void>())})
        }
        pub fn environment(&self,id:u64,path:Option<&std::path::Path>,deg:f32)->Result<(),String>{
            use std::os::windows::ffi::OsStrExt;
            let wide=path.map(|p|p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>());
            self.call("ENV",unsafe{(self.environment)(id,wide.as_ref().map_or(ptr::null(),|v|v.as_ptr()),deg)})
        }
        pub fn wait(&self,id:u64)->Result<(),String>{
            if unsafe{(self.wait)(id,10000)}!=1 {return Err("RW_GPU_S3_VISUAL_NOT_READY".into());}Ok(())
        }
        pub fn bind(&self,id:u64,visual:*mut c_void)->Result<(),String>{self.call("BIND",unsafe{(self.bind)(id,visual)})}
        pub fn confirm(&self,id:u64)->Result<(),String>{self.call("CONFIRM",unsafe{(self.confirm)(id)})}
        pub fn unbind(&self,id:u64,visual:*mut c_void)->Result<(),String>{self.call("UNBIND",unsafe{(self.unbind)(id,visual)})}
        pub fn quiesce(&self,id:u64)->Result<(),String>{self.call("QUIESCE",unsafe{(self.quiesce)(id)})}
        pub fn close(&self,id:u64)->Result<(),String>{self.call("CLOSE",unsafe{(self.close)(id)})}
        pub fn start_final(&self,id:u64,directory:&std::path::Path,settings:super::FinalSettings,guides:bool)->Result<u64,String>{
            use std::os::windows::ffi::OsStrExt;
            let native=self.final_start.ok_or("FINAL_NATIVE_START_MISSING")?;
            if self.final_query.is_none()||self.final_cancel.is_none(){return Err("FINAL_NATIVE_LIFECYCLE_MISSING".into());}
            let wide=directory.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
            let mut job=0u64;
            self.call("FINAL_START",unsafe{native(id,wide.as_ptr(),settings.width,settings.height,settings.spp,settings.depth,if settings.adaptive{1u32}else{0u32},if guides{1u32}else{0u32},&mut job)})?;
            if job==0{return Err("FINAL_JOB_ID_INVALID".into());}Ok(job)
        }
        pub fn final_status(&self,id:u64)->Result<super::FinalStatus,String>{
            let native=self.final_query.ok_or("FINAL_NATIVE_STATUS_MISSING")?;
            let mut s=NativeFinalStatus::new();self.call("FINAL_STATUS",unsafe{native(id,&mut s)})?;
            if s.abi!=0x0001_0000||s.state>5{return Err("FINAL_STATUS_ABI_INVALID".into());}
            let end=s.diagnostic.iter().position(|&x|x==0).unwrap_or(s.diagnostic.len());
            Ok(super::FinalStatus{job_id:s.job_id,state:s.state,samples:s.samples,target_spp:s.target_spp,
                width:s.width,height:s.height,depth:s.depth,fence:s.fence,diagnostic:String::from_utf8_lossy(&s.diagnostic[..end]).into_owned()})
        }
        pub fn cancel_final(&self,id:u64,job:u64)->Result<(),String>{
            let native=self.final_cancel.ok_or("FINAL_NATIVE_CANCEL_MISSING")?;
            self.call("FINAL_CANCEL",unsafe{native(id,job)})
        }
        pub fn capture_hdr_full(&self,id:u64,directory:&std::path::Path)->Result<(),String>{
            use std::os::windows::ffi::OsStrExt;
            let native=self.capture_hdr_full.ok_or("VIEW0D2_NATIVE_EXPORT_MISSING")?;
            let wide=directory.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
            self.call("HDR_FULL_CAPTURE",unsafe{native(id,wide.as_ptr())})
        }
        pub fn capture_hdr_beauty(&self,id:u64,directory:&std::path::Path)->Result<(),String>{
            use std::os::windows::ffi::OsStrExt;
            let native=self.capture_hdr_beauty.ok_or("VIEW0D3_NATIVE_EXPORT_MISSING")?;
            let wide=directory.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
            self.call("HDR_BEAUTY_CAPTURE",unsafe{native(id,wide.as_ptr())})
        }
        pub fn viewer_capture_error(&self,id:u64)->String{
            let Some(native)=self.viewer_error else{return "DIAGNOSTIC_NOT_EXPORTED".into()};
            let mut buffer=[0i8;160];
            if unsafe{native(id,buffer.as_mut_ptr(),buffer.len() as u32)}!=0{
                return "DIAGNOSTIC_UNAVAILABLE".into();
            }
            let bytes=unsafe{std::ffi::CStr::from_ptr(buffer.as_ptr())}.to_string_lossy();
            if bytes.is_empty(){"NO_CAPTURE_ERROR_DETAIL".into()}else{bytes.into_owned()}
        }
        pub fn capture_hdr_roi(&self,id:u64,directory:&std::path::Path,u:f32,v:f32,size:u32)->Result<(),String>{
            use std::os::windows::ffi::OsStrExt;
            let native=self.capture_hdr_roi.ok_or("RW_PFC2D_MANAGED_CAPTURE_EXPORT_MISSING")?;
            let wide=directory.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
            self.call("HDR_ROI_CAPTURE",unsafe{native(id,wide.as_ptr(),u,v,size)})
        }
        pub fn benchmark(&self,id:u64)->Result<(),String>{self.call("BENCHMARK",unsafe{(self.benchmark)(id,3000)})}
        pub fn stats(&self,id:u64)->Result<Stats,String>{
            let mut out=Stats::default();out.size=mem::size_of::<Stats>() as u32;out.abi=ABI;
            out.scheduler.size=mem::size_of::<SchedulerStats>() as u32;
            out.scheduler.abi=ABI;
            self.call("STATS",unsafe{(self.stats)(id,&mut out)})?;Ok(out)
        }
        fn call(&self,what:&str,rc:i32)->Result<(),String>{
            if rc!=0 {Err(format!("RW_GPU_S3_{}:{}",what,rc))}else{Ok(())}
        }
    }
    impl Drop for Module {fn drop(&mut self){unsafe{FreeLibrary(self.lib)};}}
}

#[cfg(all(windows,feature="native-composition-wry"))]
struct ManagedSession {
    module:ffi::Module,id:u64,bound:bool,
    scene:Option<std::sync::Arc<rw_render_contracts::wire::WireSceneSnapshot>>,
    regional:Option<std::sync::Arc<rw_kernel_gpu::regional_material::RegionalScenePlan>>,
    geometry_pod:super::native::GeometryPodCache,
    // Geometry epoch excludes only proven contiguous transform commands.
    // Retained Wire remains the full-capture baseline; effective matrices are
    // stored separately for both committed and transient transform updates.
    transform_base_key:String,material_base_key:String,native_scene_revision:u64,
    preview_matrices:Option<Vec<[f32;16]>>, // effective matrices, even after commit
    beauty_overlay:Option<super::native::BeautyOverlayCache>,
    scene_key:String,effects_key:String,camera_key:String,overlay_key:String,environment_key:String,
    left:f32,top:f32,revision:u64,mesh_count:u32,instance_count:u32,
    material_preview_pending:bool, // S193: fail-closed until committed scene restoration
    scene_canonical:bool, // no transient geometry or transforms
    material_cache:crate::live_generator_runtime::MaterialSceneCache,
    final_composition_ready:bool,
    final_sss_only:bool,
    final_optical_present:bool,
    accepted_compiled:Option<std::sync::Weak<crate::material_workspace_compiled::CompiledWorkspaceScene>>,
}
#[cfg(all(windows,feature="native-composition-wry"))]
impl ManagedSession {
    fn open()->Result<Self,String>{
        let module=ffi::Module::load()?;let id=module.open()?;
        Ok(Self{module,id,bound:false,scene:None,regional:None,geometry_pod:Default::default(),scene_key:String::new(),transform_base_key:String::new(),material_base_key:String::new(),native_scene_revision:0,preview_matrices:None,beauty_overlay:None,effects_key:String::new(),
           camera_key:String::new(),overlay_key:String::new(),environment_key:String::new(),
           left:f32::NAN,top:f32::NAN,revision:0,mesh_count:0,instance_count:0,material_preview_pending:false,scene_canonical:false,material_cache:Default::default(),final_composition_ready:true,final_sss_only:false,final_optical_present:false,accepted_compiled:None})
    }
}

#[cfg(all(windows,feature="native-composition-wry"))]
fn camera_packet(input:&Rw08FrameInput)->Result<ffi::Camera,String>{
    let v=input.camera_view.ok_or("RW_GPU_S3_CAMERA_VIEW_MISSING")?;
    let gl=input.camera_projection.ok_or("RW_GPU_S3_CAMERA_PROJECTION_MISSING")?;
    let mut p=gl;
    for c in 0..4{let i=c*4;p[i+2]=0.5*(gl[i+2]+gl[i+3]);}
    let position=input.camera_position.unwrap_or_else(||{
        [0,1,2].map(|i|-(v[4*i]*v[12]+v[4*i+1]*v[13]+v[4*i+2]*v[14]))
    });
    Ok(ffi::Camera{size:std::mem::size_of::<ffi::Camera>() as u32,abi:ffi::ABI,
      flags:u32::from(input.camera_cut),reserved:0,view:v,projection:p,
      vp:input.view_projection,position})
}
#[cfg(all(windows,feature="native-composition-wry"))]
fn effects_packet(input:&Rw08FrameInput,mode:u32)->Result<ffi::Effects,String>{
    let f=&input.effects;
    Ok(ffi::Effects{size:std::mem::size_of::<ffi::Effects>() as u32,abi:ffi::ABI,
       mode,flags:f.flags(&input.mode)?,ao_strength:f.ao_strength,
       ao_radius_px:f.ao_radius,contact_strength:f.contact_strength,
       shadows_enabled:u32::from(f.shadows),reflections_enabled:u32::from(f.reflections),
       reflection_steps:f.reflection_quality,shadow_strength:f.shadow_strength,
       reflection_strength:f.reflection_strength,reflection_max_distance:f.reflection_distance,
       reflection_max_roughness:f.reflection_roughness})
}

// Each UI interaction submits one STATE update. The C++ worker renders only
// when its revisions change and runs an entire benchmark internally.
#[tauri::command]
pub async fn rw_gpu_managed_update(app:AppHandle,input:Rw08FrameInput)->Result<ManagedUpdateReceipt,String>{
    let _mode=input.validate()?;
    #[cfg(not(all(windows,feature="native-composition-wry")))]{
        let _=(app,input);return Err("RW_GPU_S3_NOT_COMPILED".into());
    }
    #[cfg(all(windows,feature="native-composition-wry"))]{
        if !rw_gpu_managed_status(app.clone()).enabled{return Err("RW_GPU_S3_NOT_ENABLED".into());}
        let state=app.state::<RwGpuManagedState>();
        if state.closing.load(Ordering::Acquire){return Err("RW_GPU_S3_CLOSING".into());}
        if state.busy.swap(true,Ordering::AcqRel){return Err("RW_GPU_S3_UPDATE_BUSY".into());}
        struct Busy<'a>(&'a RwGpuManagedState);
        impl Drop for Busy<'_>{fn drop(&mut self){self.0.busy.store(false,Ordering::Release);}}
        let _busy=Busy(&state);
        let _material_admission=crate::material_gpu_admission::admission().viewport()?;
        let app_worker=app.clone();
        let prepared=tauri::async_runtime::spawn_blocking(move||{
            let _com=super::native::ComWorker::enter()?;
            let mode=match input.validate(){Ok(mode)=>mode,Err(e)=>{if input.composition_required||input.composition_project.is_some(){let state=app_worker.state::<RwGpuManagedState>();if let Ok(mut guard)=state.native.lock(){if let Some(session)=guard.as_mut(){session.scene_key.clear();session.transform_base_key.clear();session.final_composition_ready=false;}};}return Err(e);}};
            let mut input=input;
            if let Some(selection)=input.rt_reconstruction.as_ref(){
                input.rt_diagnostic_view=rw_kernel_gpu::reconstruction::resolve_interactive(&selection)?;
            }
            let document=app_worker.state::<Mutex<crate::editor_document::DocumentState>>();
            let key_started=std::time::Instant::now();
            let (revision,geometry_revision,regional_required)={let doc=document.lock().map_err(|_|"RW_GPU_S3_DOCUMENT_LOCK")?;
                (doc.data.document.revision,doc.execution_geometry_revision(),doc.objects().iter().any(|o|o.extensions.contains_key(crate::editor_document::material_geometry::KEY)))};
            let assigned_optics=input.appearance.as_ref().is_some_and(|a|a.has_assigned_optics());
            let context_requested=input.composition_project.as_ref().is_some_and(crate::material_composition_host::may_use_geometry_context);
            let regional_required=regional_required||context_requested||(matches!(mode,10|11)&&assigned_optics);
            // S20F54: reconstruction choice is native Scene/Beauty V11 state.
            // It must invalidate the managed snapshot immediately on click,
            // even when Document revision, camera, and transforms are identical.
            let base_key=format!("{}|{}x{}|{}|{}|{:?}|{:?}",geometry_revision,input.width,input.height,
                mode,input.grid,input.appearance,(input.workspace_textures.as_ref(),input.generator_sources.as_ref(),input.composition_project.as_ref(),input.composition_required,input.preview_geometry.as_ref(),&input.rt_render_profile,&input.rt_quality_preset,input.rt_quality_target_spp,input.rt_quality_depth,input.rt_quality_scale_percent,input.smooth_angle_degrees,input.rt_diagnostic_view));
            let key=format!("{}|{}|{:?}",revision,base_key,input.preview_transforms);
            let material_base_key=format!("{}|{}x{}|{}|{}|{:?}",geometry_revision,input.width,input.height,mode,input.grid,
                (input.appearance.as_ref().map(|a|&a.lighting),&input.rt_render_profile,&input.rt_quality_preset,input.rt_quality_target_spp,input.rt_quality_depth,input.rt_quality_scale_percent,input.smooth_angle_degrees,input.rt_diagnostic_view));
            let effect_key=format!("{:?}|{}",input.effects,mode);
            let camera_key=format!("{:?}|{:?}|{:?}|{}",input.camera_view,
                input.camera_projection,input.view_projection,input.camera_cut);
            let overlay_key=format!("{:?}|{:?}|{:?}|{:?}",input.selection_ids,
                input.gizmo_lines,input.preview_transforms,input.view_projection);
            let environment_key=format!("{}|{}",input.environment_asset_id,input.environment_rotation_deg);
            let key_ms=key_started.elapsed().as_secs_f64()*1000.;
            let state=app_worker.state::<RwGpuManagedState>();
            let mut guard=state.native.lock().map_err(|_|"RW_GPU_S3_LOCK_POISONED")?;
            if guard.is_none(){*guard=Some(ManagedSession::open()?);}
            let session=guard.as_mut().ok_or("RW_GPU_S3_SESSION_MISSING")?;
            // No silent feature downgrade or stale FINAL authority on regional scenes.
            if regional_required{
                let regional_raw=mode==11&&input.rt_render_profile=="PROGRESSIVE_RT"&&input.rt_diagnostic_view==107&&input.rt_quality_scale_percent==100;
                if (assigned_optics&&!regional_raw)||(mode!=10&&!regional_raw)||(input.effects.reflections&&(!context_requested||mode!=10))||input.effects.dlaa||input.effects.dlss_sr||(context_requested&&(assigned_optics||input.effects.aa||input.effects.ao||input.effects.contact))||input.preview_geometry.is_some()||!input.preview_transforms.is_empty(){
                    session.final_composition_ready=false;session.scene_key.clear();session.transform_base_key.clear();
                    return Err("MG_MANAGED_REGIONAL_REQUIRES_OPAQUE_RASTER_OR_RAW107".into());
                }
            }
            let regional_transition=regional_required||session.regional.is_some();
            if let Some(selection)=input.rt_reconstruction.take(){
                if rw_kernel_gpu::reconstruction::requires_runtime_readiness(&selection){
                    let (code,detail)=session.module.reconstruction_status(session.id);
                    if code!=0{return Err(detail);}
                }
            }
            // S193: latch before touching native or cached scene state. A failed
            // preview/restore must not make FINAL eligible. Force a real scene
            // restore even if a failed preview left the old key unchanged.
            let restore_material=session.material_preview_pending&&!input.material_preview_active;
            if input.material_preview_active{session.material_preview_pending=true;}
            let update_started=std::time::Instant::now();
            let scene_changed=session.scene.is_none()||session.scene_key!=key||restore_material;
            let transform_only=!regional_transition&&scene_changed&&session.bound&&!session.scene_key.is_empty()&&!restore_material&&!input.material_preview_active&&
                matches!(mode,10|11)&&input.preview_geometry.is_none()&&session.transform_base_key==base_key&&
                session.native_scene_revision!=0&&session.beauty_overlay.is_some()&&
                session.scene.as_ref().is_some_and(|w|w.revision<=session.revision&&session.revision<=revision&&!w.instances.is_empty())&&
                (session.revision!=revision||!input.preview_transforms.is_empty()||session.preview_matrices.is_some());
            let change_scene=scene_changed&&!transform_only;
            // No geometry proof by appearance hash alone. Only an unchanged canonical
            // Wire geometry lineage and exact native base, without a transient transform, admit.
            let material_only=!regional_transition&&change_scene&&session.bound&&!session.scene_key.is_empty()&&matches!(mode,10|11)&&
                input.preview_geometry.is_none()&&input.preview_transforms.is_empty()&&
                session.scene_canonical&&session.beauty_overlay.is_some()&&session.native_scene_revision!=0&&session.material_base_key==material_base_key&&
                session.revision==revision&&session.scene.as_ref().is_some_and(|w|w.revision<=revision&&!w.instances.is_empty()&&(w.revision==revision||session.preview_matrices.is_some()));
            let mut transform_rows=None;
            if transform_only{
                // The same authorized managed scope is required even on the cheap path.
                if input.workspace_textures.is_some()||input.generator_sources.is_some()||input.composition_project.is_some(){
                    let pilot=app_worker.state::<crate::rw_pilot_session::PilotSessionState>();
                    let client=pilot.production_connection()?;
                    if client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?.is_none(){return Err("PILOT_SESSION_NOT_CONNECTED".into());}
                }
                let wire=session.scene.as_ref().ok_or("RW_GPU_S3_SCENE_CACHE_MISSING")?;
                let ids=wire.instances.iter().map(|i|i.id.clone()).collect::<Vec<_>>();
                let guard=document.lock().map_err(|_|"RW_GPU_S3_DOCUMENT_LOCK")?;
                if guard.data.document.revision!=revision||guard.execution_geometry_revision()!=geometry_revision{return Err("RW_GPU_S3_STALE_DOCUMENT".into());}
                // An empty override set means current AUTHORITATIVE matrices,
                // not the old full-capture Wire transforms (commit/undo/cancel).
                let matrices=guard.preview_world_matrices(&input.preview_transforms,&ids)?;
                transform_rows=Some((ids.iter().map(|id|super::native::stable_temporal_uid(id)).collect::<Vec<_>>(),matrices));
            }
            // No geometry evaluation on camera orbit, hover, or BENCH frames.
            let mut change_label="UNCHANGED";
            if change_scene {
                // S195: cache only canonical Wire geometry for optical draft
                // and restore. The document revision includes registry edits.
                // Never reuse geometry generated by direct/transform preview.
                // The native Scene key is committed only after successful IPC.
                session.final_composition_ready=false;session.scene_key.clear();session.transform_base_key.clear();if !material_only{session.preview_matrices=None;}
                let canonical=input.preview_geometry.is_none()&&input.preview_transforms.is_empty();
                let reuse_wire=!regional_transition&&(mode==10||mode==11)&&canonical&&session.scene_canonical&&
                    session.scene.as_ref().is_some_and(|wire|wire.revision==revision);
                if regional_required{
                    let appearance=input.appearance.as_mut().ok_or("RW08_II4_APPEARANCE_MISSING")?;
                    let plan={let doc=document.lock().map_err(|_|"RW_GPU_S3_DOCUMENT_LOCK")?;
                        let eval=app_worker.state::<std::sync::Arc<Mutex<rw_kernel::evaluation::GeometryEvaluator>>>();
                        let mut eval=eval.lock().map_err(|_|"RW08_I5_EVALUATOR_LOCK_POISONED")?;
                        if context_requested{crate::editor_document::material_geometry::prepare_managed_regional_context(&doc,revision,appearance,&mut eval)?}else{crate::editor_document::material_geometry::prepare_managed_regional_scene(&doc,revision,appearance,&mut eval)?}};
                    let wire=plan.scene_arc();
                    let visible=wire.instances.iter().map(|i|i.id.as_str()).collect::<std::collections::BTreeSet<_>>();
                    appearance.assignments.retain(|id,_|visible.contains(id.as_str()));
                    appearance.validate_for_instance_ids(&visible)?;
                    session.geometry_pod.clear();session.mesh_count=wire.meshes.len() as u32;session.instance_count=wire.instances.len() as u32;
                    session.revision=revision;session.scene_canonical=true;
                    session.beauty_overlay=Some(super::native::BeautyOverlayCache::new(&wire)?);
                    session.regional=if wire.instances.is_empty(){None}else{Some(std::sync::Arc::new(plan))};
                    session.scene=Some(wire);
                }else if material_only||reuse_wire {
                    let wire=session.scene.as_ref().ok_or("RW_GPU_S3_SCENE_CACHE_MISSING")?;
                    let visible=wire.instances.iter().map(|i|i.id.as_str()).collect::<std::collections::BTreeSet<_>>();
                    let viewer=input.appearance.as_mut().ok_or("RW08_II4_APPEARANCE_MISSING")?;
                    viewer.assignments.retain(|id,_|visible.contains(id.as_str()));
                    viewer.validate_for_instance_ids(&visible)?;
                }else{
                    let (scene,mc,ic,_issues)=assemble_authoritative_wire_scene(&app_worker,&mut input,mode)?;
                    if scene.revision!=revision{return Err("RW_GPU_S3_STALE_DOCUMENT".into());}
                    session.regional=None;session.geometry_pod.clear();session.scene=Some(std::sync::Arc::new(scene));session.mesh_count=mc as u32;
                    session.instance_count=ic as u32;session.revision=revision;
                    session.scene_canonical=canonical;
                    session.beauty_overlay=if matches!(mode,10|11){Some(super::native::BeautyOverlayCache::new(session.scene.as_ref().ok_or("RW_GPU_S3_SCENE_CACHE_MISSING")?)?)}else{None};
                }
                if matches!(mode,10|11)&&session.beauty_overlay.is_none(){session.beauty_overlay=Some(super::native::BeautyOverlayCache::new(session.scene.as_ref().ok_or("RW_GPU_S3_SCENE_CACHE_MISSING")?)?);}
                if app_worker.state::<Mutex<crate::editor_document::DocumentState>>()
                    .lock().map_err(|_|"RW_GPU_S3_DOCUMENT_LOCK")?.data.document.revision!=revision {
                    return Err("RW_GPU_S3_STALE_DOCUMENT".into());
                }
                change_label=if material_only{"MATERIAL"}else{"SCENE"};
            }
            let changed_camera=change_scene||session.camera_key!=camera_key;
            let changed_effects=change_scene||session.effects_key!=effect_key;
            let changed_env=change_scene||session.environment_key!=environment_key;
            let changed_overlay=change_scene||transform_only||changed_camera||session.overlay_key!=overlay_key;
            if !change_scene&&changed_camera{change_label="CAMERA";}
            if !change_scene&&!changed_camera&&changed_effects{change_label="EFFECTS";}
            if !change_scene&&!changed_camera&&!changed_effects&&changed_overlay{change_label="OVERLAY";}
            if transform_only{change_label=if session.revision!=revision{"TRANSFORM_COMMIT"}else{"TRANSFORM"};}
            let mut next_native_revision=session.native_scene_revision;
            let mut next_compiled=None;
            let mut next_context_final=false;
            let mut next_sss_final=false;
            let mut next_optical_present=false;
            if change_scene||transform_only||changed_camera||changed_effects||changed_env {
                if transform_only{session.scene_key.clear();}
                session.module.begin(session.id)?;
                let update=(||->Result<(),String>{
                    let wire=session.scene.as_ref().ok_or("RW_GPU_S3_SCENE_CACHE_MISSING")?;
                    // Transient descriptors borrow immutable FP32 geometry backing.
                    // Native retains only its own copy-owned / exact reused bytes.
                    if change_scene {
                        let uids=wire.instances.iter().map(|i|super::native::stable_temporal_uid(&i.id))
                            .collect::<Vec<_>>();
                        let mesh_uids=wire.instances.iter().map(|i|super::native::stable_temporal_uid(&i.mesh_id))
                            .collect::<Vec<_>>();
                        if uids.iter().copied().collect::<std::collections::BTreeSet<_>>().len()!=uids.len(){
                            return Err("RW_GPU_S3_INSTANCE_UID_COLLISION".into());
                        }
                        let request=crate::live_generator_runtime::ScenePreparation::from_sources(input.composition_project.as_ref(),input.generator_sources.as_ref(),input.workspace_textures.as_ref())?;
                        // Keep the exact scene alive until synchronous native capture.
                        let context_plan=session.regional.clone();let mut contextual=None;
                        let compiled=if let Some(request)=request{
                            let session_state=app_worker.state::<crate::rw_pilot_session::PilotSessionState>();
                            let client=session_state.production_connection()?;
                            let root=app_worker.path().app_local_data_dir().map_err(|e|format!("RW_TX_SCENE_LOCAL:{e}"))?.join("compiled_texture_cas").join("v1");
                            let service=crate::material_published_preview::service(&root)?;
                            let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;
                            let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
                            let appearance=input.appearance.as_mut().ok_or("RW_TX_SCENE_APPEARANCE")?;
                            if context_requested&&!wire.instances.is_empty(){
                                let plan=context_plan.as_ref().ok_or("MG_MANAGED_REGIONAL_PLAN_MISSING")?;
                                let crate::live_generator_runtime::ScenePreparation::Composition(project)=&request else{return Err("MAT_GRAPH_CONTEXT_PROJECT_REQUIRED".into());};
                                crate::live_generator_runtime::validate_scene_assignment_parity(&request,appearance,plan.scene())?;
                                if plan.owners().iter().any(|id|appearance.materials.iter().any(|m|m.id==id.as_deref().unwrap_or("builtin:default-neutral")&&m.optical_profile.is_some())){return Err("RW_GAS_OPTICS_SCOPE".into());}
                                contextual=crate::material_composition_host::prepare_context_scene(project,plan,pilot,&service)?;
                                if let Some((_,prepared))=&contextual{prepared.apply(appearance)?;session.material_cache.clear();}
                                // None is an authorized no-effective-demand result. Keep the
                                // scene pin, but omit unused attribute rows from ordinary ABI.
                            }
                            if contextual.is_some(){None}else{
                            if context_requested&&input.effects.reflections{return Err("MG_MANAGED_REGIONAL_REQUIRES_OPAQUE_RASTER_OR_RAW107".into());}
                            let prepared=if let Some(plan)=&session.regional{
                                crate::live_generator_runtime::prepare_cached_regional_material_scene(&mut session.material_cache,&service,pilot,request,appearance,plan)?
                            }else{crate::live_generator_runtime::prepare_cached_material_scene(&mut session.material_cache,&service,pilot,request,appearance,wire)?};
                            prepared.apply(appearance)?;prepared.packet.clone()}
                        }else{session.material_cache.clear();None};
                        // All prepared ordinary bindings (including in a mixed composition
                        // scene) contribute to the same optical rows before any draw submission.
                        if let Some(c)=&compiled{let appearance=input.appearance.as_mut().ok_or("RW_TX_SCENE_APPEARANCE")?;
                            if let Some(plan)=&session.regional{c.apply_owner_uniforms(appearance,plan.owners())?;}else{c.apply_scene_uniforms(appearance,wire)?;}}
                        let compiled=compiled.filter(|c|c.has_gpu_packet());
                        let resources=if material_only{super::native::scene_to_draw_materials(wire,&input,mode,&mut session.geometry_pod,session.preview_matrices.as_deref())?}
                            else{super::native::scene_to_draw(wire,&input,mode,&mut session.geometry_pod)?};
                        let regional_rows=session.regional.as_ref().map(|plan|super::native::regional_material_rows(plan,input.appearance.as_ref().ok_or("RW_TX_SCENE_APPEARANCE")?)).transpose()?;
                        let optical_packet=session.regional.as_ref().map(|plan|super::native::regional_optical_packet(plan,input.appearance.as_ref().ok_or("RW_TX_SCENE_APPEARANCE")?)).transpose()?.flatten();
                        // V3 optics and indexed Uniform owners share one execution snapshot.
                        // Exact parity is checked before FFI; spatial optics remain closed.
                        if optical_packet.is_some(){
                            if compiled.as_ref().is_some_and(|c|!c.is_indexed_only()){return Err("RW_PBR_OPTICAL_REQUIRES_RAW107_HDRI_UNIFORM".into());}
                            let plan=session.regional.as_ref().ok_or("MG_MANAGED_REGIONAL_PLAN_MISSING")?;
                            let appearance=input.appearance.as_ref().ok_or("RW_TX_SCENE_APPEARANCE")?;
                            for (owner,id) in plan.owners().iter().enumerate(){
                                let material=appearance.materials.iter().find(|m|m.id==id.as_deref().unwrap_or("builtin:default-neutral")).ok_or("MG_MANAGED_MATERIAL_OWNER_MISSING")?;
                                if let Some(profile)=&material.optical_profile{
                                    if let Some(c)=&compiled{c.verify_optical_owner(owner,profile)?;}
                                    else if profile["contract"].as_str()==Some(rw_material_system::smart_bundle::SURFACE_CONTRACT){return Err("RW_TX_PROPERTY_BINDING_MISSING".into());}
                                }
                            }
                        }
                        // Exact Arc identity of the last successfully committed packet,
                        // not a caller hash or address. Weak proof cannot pin payloads.
                        let retain_compiled=material_only&&compiled.as_ref().is_some_and(|c|session.accepted_compiled.as_ref().and_then(std::sync::Weak::upgrade).is_some_and(|p|std::sync::Arc::ptr_eq(c,&p)));
                        next_compiled=compiled.as_ref().map(std::sync::Arc::downgrade);
                        if optical_packet.is_some()&&(mode!=11||input.rt_render_profile!="PROGRESSIVE_RT"||input.rt_diagnostic_view!=107||input.rt_quality_scale_percent!=100||compiled.as_ref().is_some_and(|c|!c.is_indexed_only())||!input.appearance.as_ref().is_some_and(|a|a.lighting.mode=="HDRI")){return Err("RW_PBR_OPTICAL_REQUIRES_RAW107_HDRI_UNIFORM".into());}
                        let ordinary_context_free=if context_requested&&contextual.is_none(){session.regional.as_deref().map(|p|p.geometry_only_projection())}else{None};
                        let submit_scene=|compiled_ptr:*const std::ffi::c_void,gas:Option<(&rw_kernel_gpu::gas_transport::GasBank,&rw_kernel_gpu::regional_material::RegionalScenePlan)>|->Result<(),String>{
                        let packet=ffi::Scene{size:if !compiled_ptr.is_null(){std::mem::size_of::<ffi::Scene>() as u32}else{(std::mem::size_of::<ffi::Scene>()-std::mem::size_of::<*const std::ffi::c_void>()) as u32},abi:ffi::ABI,
                            draw:std::ptr::from_ref(&resources.draw).cast::<std::ffi::c_void>(),
                            beauty:resources.beauty.as_ref().map_or(std::ptr::null(),
                                |v|std::ptr::from_ref(v).cast::<std::ffi::c_void>()),
                            grid:if input.grid{
                                std::ptr::from_ref(&resources.grid).cast::<std::ffi::c_void>()
                            }else{std::ptr::null()},
                            instance_uids:if uids.is_empty(){std::ptr::null()}else{uids.as_ptr()},
                            mesh_uids:if mesh_uids.is_empty(){std::ptr::null()}else{mesh_uids.as_ptr()},
                            base_color_textures:compiled_ptr};
                        if let (Some(plan),Some((owners,colors)))=(ordinary_context_free.as_ref().or_else(||session.regional.as_deref()),&regional_rows){
                            let regional=ffi::RegionalV2{base:ffi::RegionalV1{size:if optical_packet.is_some(){64}else{56},abi:if optical_packet.is_some(){0x00080903}else{0x00080902},
                                instance_count:plan.instances().len() as u32,span_count:plan.spans().len() as u32,owner_count:owners.len() as u32,reserved:0,
                                instances:plan.instances().as_ptr().cast(),spans:plan.spans().as_ptr().cast(),owners:owners.as_ptr().cast()},emission_colors:colors.as_ptr().cast()};
                            let v3=optical_packet.as_ref().map(|p|ffi::RegionalV3{v2:regional,optics:p.rows().as_ptr().cast()});
                            let regional_ptr=if let Some(v)=&v3{std::ptr::from_ref(v).cast()}else{std::ptr::from_ref(&regional).cast()};
                            let uv=resources.authored_uv_set();let frames=resources.authored_frame_set();
                            let mut v5=ffi::SceneV5{v4:ffi::SceneV4{v3:ffi::SceneV3{base:packet,authored_uv:uv.as_ref().map_or(std::ptr::null(),|v|std::ptr::from_ref(v).cast())},authored_frames:frames.as_ref().map_or(std::ptr::null(),|v|std::ptr::from_ref(v).cast())},regional:regional_ptr};
                            v5.v4.v3.base.size=std::mem::size_of::<ffi::SceneV5>() as u32;
                            if let Some((bank,pinned))=gas{
                                if optical_packet.is_some()||!std::ptr::eq(plan,pinned){return Err("MG_MANAGED_CONTEXT_PIN_MISMATCH".into());}
                                session.module.scene_gas(session.id,&v5,bank,pinned)?;
                            }else{session.module.scene_v5(session.id,&v5)?;}
                        }else if material_only{session.module.materials(session.id,session.native_scene_revision,&packet,retain_compiled)?;}else if let Some(uv)=resources.authored_uv_set(){
                            let mut extended=ffi::SceneV3{base:packet,authored_uv:std::ptr::from_ref(&uv).cast()};
                            extended.base.size=std::mem::size_of::<ffi::SceneV3>() as u32;
                            if let Some(frames)=resources.authored_frame_set(){
                                extended.base.size=std::mem::size_of::<ffi::SceneV4>() as u32;
                                let v4=ffi::SceneV4{v3:extended,authored_frames:std::ptr::from_ref(&frames).cast()};
                                session.module.scene_v4(session.id,&v4)?;
                            }else{session.module.scene_v3(session.id,&extended)?;}
                        }else{session.module.scene(session.id,&packet)?;}
                        Ok(())};
                        if let Some((context,_))=&contextual{
                            context.with_pinned_candidate_request(|r,gas,plan|submit_scene(std::ptr::from_ref(r).cast(),Some((gas,plan)))).map_err(|e|format!("MAT_GRAPH_CONTEXT_PACKET: {e:?}"))??;
                            next_context_final=mode==11&&input.rt_render_profile=="PROGRESSIVE_RT"&&input.rt_diagnostic_view==107&&input.rt_quality_scale_percent==100&&input.appearance.as_ref().is_some_and(|a|a.lighting.mode=="HDRI");
                        }else if retain_compiled{submit_scene(std::ptr::null(),None)?;}else if let Some(c)=&compiled{c.packet()?.with_host_request(|r|submit_scene(std::ptr::from_ref(r).cast(),None))?;}else{submit_scene(std::ptr::null(),None)?;}
                        // WB44: optical FINAL eligibility is decided by native
                        // immutable regional admission, not inferred from UI values.
                        if let Some((packet,plan))=optical_packet.as_ref().zip(session.regional.as_ref()){
                            next_optical_present=true;
                            next_sss_final=packet.final_optical_candidate(plan.spans().iter().map(|s|s.owner_index as usize));
                            next_context_final=next_sss_final&&mode==11&&input.rt_render_profile=="PROGRESSIVE_RT"&&input.rt_diagnostic_view==107&&input.rt_quality_scale_percent==100&&input.appearance.as_ref().is_some_and(|a|a.lighting.mode=="HDRI");
                        }
                        if app_worker.state::<Mutex<crate::editor_document::DocumentState>>().lock().map_err(|_|"RW_GPU_S3_DOCUMENT_LOCK")?.data.document.revision!=revision{return Err("RW_GPU_S3_STALE_DOCUMENT".into());}
                        session.module.set_rt_profile(session.id,if input.rt_render_profile=="INTERACTIVE_RT"{1}else{0})?;
                        next_native_revision=session.module.scene_revision(session.id)?;
                        if changed_overlay{
                            if material_only{let overlay=session.beauty_overlay.as_ref().ok_or("RW_PERF_OVERLAY_CACHE_MISSING")?.prepare(wire,&input,session.preview_matrices.as_deref())?;session.module.overlay(session.id,&overlay.overlay)?;}
                            else{session.module.overlay(session.id,&resources.overlay)?;}
                        }
                    }else if let Some((uids,matrices))=&transform_rows{
                        next_native_revision=session.module.transforms(session.id,session.native_scene_revision,uids,matrices)?;
                    }
                    if changed_effects{session.module.effects(session.id,&effects_packet(&input,mode)?)?;}
                    if changed_env {
                        let enabled=input.appearance.as_ref().is_some_and(|a|
                            matches!(a.lighting.mode.as_str(),"HDRI"|"STUDIO_HDRI"));
                        let path=if enabled{
                            crate::rw08_hdri_library::resolve_asset(&app_worker,&input.environment_asset_id)?
                        }else{None};
                        session.module.environment(session.id,path.as_deref(),input.environment_rotation_deg)?;
                    }
                    if changed_overlay&&!change_scene{
                        if let Some(cache)=&session.beauty_overlay{
                            let overlay=cache.prepare(wire,&input,transform_rows.as_ref().map(|(_,m)|m.as_slice()).or(session.preview_matrices.as_deref()))?;
                            session.module.overlay(session.id,&overlay.overlay)?;
                        }else{
                            let resources=super::native::scene_to_draw(wire,&input,mode,&mut session.geometry_pod)?;
                            session.module.overlay(session.id,&resources.overlay)?;
                        }
                    }
                    if transform_only&&document.lock().map_err(|_|"RW_GPU_S3_DOCUMENT_LOCK")?.data.document.revision!=revision{return Err("RW_GPU_S3_STALE_DOCUMENT".into());}
                    // Camera after scene, always inside the same atomic batch.
                    if changed_camera{session.module.camera(session.id,&camera_packet(&input)?)?;}
                    Ok(())
                })();
                if let Err(e)=update{session.material_cache.clear();session.final_composition_ready=false;session.module.abort(session.id);session.scene_key.clear();session.transform_base_key.clear();return Err(e);}
                // The final revision witness and native publication must be atomic
                // with respect to authoritative Document edits, including Undo/Redo.
                let committed=(||->Result<(),String>{
                    let doc=document.lock().map_err(|_|"RW_GPU_S3_DOCUMENT_LOCK")?;
                    if doc.data.document.revision!=revision||doc.execution_geometry_revision()!=geometry_revision{return Err("RW_GPU_S3_STALE_DOCUMENT".into());}
                    session.module.commit(session.id)?;
                    drop(doc);Ok(())
                })();
                if let Err(e)=committed{session.material_cache.clear();session.final_composition_ready=false;session.module.abort(session.id);session.scene_key.clear();session.transform_base_key.clear();return Err(e);}
                session.native_scene_revision=next_native_revision;
                if change_scene{session.accepted_compiled=next_compiled;session.final_sss_only=next_sss_final;session.final_optical_present=next_optical_present;session.final_composition_ready=next_context_final||(!regional_required&&(!input.composition_required||input.composition_project.is_some()));}
                if change_scene&&session.scene_canonical{session.transform_base_key=base_key.clone();session.material_base_key=material_base_key.clone();}
                if let Some((_,matrices))=transform_rows.take(){
                    session.scene_canonical=input.preview_transforms.is_empty();
                    session.preview_matrices=Some(matrices);
                    session.revision=revision;
                }
            }else if changed_overlay{
                let wire=session.scene.as_ref().ok_or("RW_GPU_S3_SCENE_CACHE_MISSING")?;
                if let Some(cache)=&session.beauty_overlay{
                    let overlay=cache.prepare(wire,&input,session.preview_matrices.as_deref())?;
                    session.module.overlay(session.id,&overlay.overlay)?;
                }else{
                    let resources=super::native::scene_to_draw(wire,&input,mode,&mut session.geometry_pod)?;
                    session.module.overlay(session.id,&resources.overlay)?;
                }
            }
            if transform_only||change_scene{
                // Bounded sampled CPU submission evidence, not input-to-Present.
                static PERF_UPDATES:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
                let n=PERF_UPDATES.fetch_add(1,Ordering::Relaxed);
                if change_scene||change_label=="TRANSFORM_COMMIT"||n%60==0{crate::startup_log("RW_PERF_SCENE_UPDATE",&format!("kind={} nativeRevision={} owners={} key_ms={:.3} worker_ms={:.3}",change_label,session.native_scene_revision,session.instance_count,key_ms,update_started.elapsed().as_secs_f64()*1000.));}
            }
            session.scene_key=key;session.camera_key=camera_key;
            session.effects_key=effect_key;session.overlay_key=overlay_key;
            session.environment_key=environment_key;
            if !input.material_preview_active{session.material_preview_pending=false;}
            session.left=input.left;session.top=input.top;
            let result=ManagedUpdateReceipt{contract:"rw.gpu.managed-update/1",
                scene_revision:session.revision,mesh_count:session.mesh_count,
                instance_count:session.instance_count,update_kind:change_label,visual_bound:session.bound};
            let needs_bind=!session.bound;
            let id=session.id;
            drop(guard);
            if needs_bind {
                // The provider's first Prepare produces its swapchain. Wait
                // off-STA before scheduling the one-time Wry visual bind.
                let guard=state.native.lock().map_err(|_|"RW_GPU_S3_LOCK_POISONED")?;
                guard.as_ref().ok_or("RW_GPU_S3_SESSION_MISSING")?.module.wait(id)?;
            }
            Ok::<_,String>((result,needs_bind,input.left,input.top))
        }).await.map_err(|e|format!("RW_GPU_S3_UPDATE_JOIN:{e}"))??;
        let (receipt,needs_bind,left,top)=prepared;
        let webview=app.get_webview_window("main").ok_or("RW_GPU_S3_MAIN_WEBVIEW_MISSING")?;
        let (tx,rx)=std::sync::mpsc::channel();let app_sta=app.clone();
        webview.with_webview(move |platform|{
            let outcome=(||->Result<(),String>{
                let ctrl=platform.controller();
                let state=app_sta.state::<RwGpuManagedState>();
                let mut guard=state.native.try_lock().map_err(|_|"RW_GPU_S3_STA_BUSY")?;
                let session=guard.as_mut().ok_or("RW_GPU_S3_STA_SESSION_MISSING")?;
                if needs_bind&&!session.bound {
                    let result=unsafe{wry::rw_with_composition_gpu_visual_slot(&ctrl,0,|v|
                         session.module.bind(session.id,v))};
                    result.ok_or("RW_GPU_S3_WRY_VISUAL_MISSING")??;
                }
                if !wry::rw_layout_composition_gpu_visual_slot(&ctrl,0,left,top,1.,1.){
                    return Err("RW_GPU_S3_WRY_LAYOUT_FAILED".into());
                }
                if !wry::rw_commit_gpu_composition(&ctrl){return Err("RW_GPU_S3_WRY_COMMIT_FAILED".into());}
                if needs_bind&&!session.bound {
                    session.module.confirm(session.id)?;session.bound=true;
                }
                Ok(())
            })();let _=tx.send(outcome);
        }).map_err(|e|format!("RW_GPU_S3_STA_DISPATCH:{e}"))?;
        tauri::async_runtime::spawn_blocking(move||rx.recv_timeout(std::time::Duration::from_secs(15)))
            .await.map_err(|e|format!("RW_GPU_S3_STA_JOIN:{e}"))?
            .map_err(|_|"RW_GPU_S3_STA_TIMEOUT".to_string())??;
        Ok(receipt)
    }
}

#[tauri::command]
pub fn rw_gpu_managed_stats(app:AppHandle)->Result<ManagedStatsReceipt,String>{
    #[cfg(not(all(windows,feature="native-composition-wry")))]{
        let _=app;return Err("RW_GPU_S3_NOT_COMPILED".into());
    }
    #[cfg(all(windows,feature="native-composition-wry"))]{
        let state=app.state::<RwGpuManagedState>();
        let guard=state.native.lock().map_err(|_|"RW_GPU_S3_STATS_LOCK")?;
        let s=guard.as_ref().ok_or("RW_GPU_S3_SESSION_MISSING")?;
        let v=s.module.stats(s.id)?;let b=v.scheduler;
        let (progressive_frame_state,progressive_frame_diagnostic)=s.module.frame_health(s.id);
        let rt6=if progressive_frame_state=="PRESENTED"{s.module.rt6_telemetry(s.id)}else{None};
        let (rt_applied_profile,rt_applied_profile_sequence)=s.module.rt_applied_profile(s.id);
        let rt_progress=s.module.rt_accumulation_progress(s.id).map(|p|{
            let state=match p.state{0=>"UNAVAILABLE",1=>"PENDING",2=>"ACCUMULATING",3=>"COMPLETE",4=>"FAILED",_=>"UNAVAILABLE"};
            ManagedRtProgressReceipt{state,epoch:p.epoch,present_sequence:p.present_sequence,
                presented_spp:p.presented_spp,target_spp:p.target_spp}
        });
        Ok(ManagedStatsReceipt{contract:"rw.gpu.managed-stats/1",
          accepted_frames:b.accepted,overlay_frames:b.overlay,rejected_frames:b.rejected,
          failures:b.failures,benchmark_active:b.bench_active!=0,benchmark_done:b.bench_done!=0,
          benchmark_cancelled:b.bench_cancelled!=0,benchmark_fps:b.bench_fps,
          benchmark_frames:b.bench_frames,last_frame_ms:b.frame_ms,
          average_gpu_ms:(b.gpu_ms.is_finite()&&b.gpu_ms>=0.).then_some(b.gpu_ms),
          average_present_ms:(b.present_ms.is_finite()&&b.present_ms>=0.).then_some(b.present_ms),
          nvidia_dlaa_frames:v.dlaa,nvidia_sr_frames:v.sr,
          last_dlaa:v.last_dlaa!=0,last_sr:v.last_sr!=0,visual_committed:v.visual_committed!=0,
          progressive_frame_state,progressive_frame_diagnostic,
          rt_dispatch_samples:rt6.as_ref().map(|v|v.rt_dispatch_samples),
          rt_nrd_frame_index:rt6.as_ref().map(|v|v.nrd_frame_index),
          rt_nrd_history_reset:rt6.as_ref().map(|v|v.nrd_history_reset!=0),
          rt_present_sequence:rt6.as_ref().map(|v|v.present_sequence),
          rt_applied_profile:rt_applied_profile.map(str::to_owned),rt_applied_profile_sequence,
          rt_progress})
    }
}
/// PFC-2D: capture on the already-open RW08 worker, not the retired rc18 Wry
/// compatibility renderer. File discovery happens after the existing GPU fence.
#[tauri::command]
pub async fn rw_gpu_managed_capture_hdr_roi(app:AppHandle,center_u:f32,center_v:f32,size:u32)
 ->Result<serde_json::Value,String>{
 if !center_u.is_finite()||!center_v.is_finite()||!(0.0..=1.0).contains(&center_u)||
    !(0.0..=1.0).contains(&center_v)||!matches!(size,64|128|256){
     return Err("RW_PFC2D_CAPTURE_INPUT_INVALID".into());
 }
 #[cfg(not(all(windows,feature="native-composition-wry")))]{
     let _=(app,center_u,center_v,size);
     return Err("RW_PFC2D_NATIVE_NOT_COMPILED".into());
 }
 #[cfg(all(windows,feature="native-composition-wry"))]{
     use std::sync::atomic::{AtomicU64,Ordering as AtomicOrdering};
     static NEXT_ID:AtomicU64=AtomicU64::new(1);
     let sequence=NEXT_ID.fetch_add(1,AtomicOrdering::Relaxed);
     let directory=app.path().app_local_data_dir()
         .map_err(|e|format!("RW_PFC2D_APP_DATA:{e}"))?
         .join("diagnostics").join("pfc2d_managed")
         .join(format!("capture_{}_{}",std::process::id(),sequence));
     std::fs::create_dir_all(&directory)
         .map_err(|e|format!("RW_PFC2D_CREATE_DIRECTORY:{e}"))?;
     {
         let state=app.state::<RwGpuManagedState>();
         if state.busy.load(Ordering::Acquire)||state.closing.load(Ordering::Acquire){
             return Err("RW_PFC2D_NATIVE_SCENE_UPDATING".into());
         }
         let guard=state.native.lock().map_err(|_|"RW_PFC2D_NATIVE_LOCK")?;
         let session=guard.as_ref().ok_or("RW_PFC2D_NATIVE_SESSION_MISSING")?;
         if !session.bound{return Err("RW_PFC2D_NATIVE_VISUAL_NOT_READY".into());}
         session.module.capture_hdr_roi(session.id,&directory,center_u,center_v,size)?;
     }
     let read_dir=directory.clone();
     tauri::async_runtime::spawn_blocking(move||{
         // Bounded wait, no JS frame pump, no changes to DocumentState.
         for _ in 0..200{
             if let Ok(items)=std::fs::read_dir(&read_dir){
                 for entry in items.flatten(){
                     if entry.path().extension().is_some_and(|x|x=="json"){
                         if let Ok(text)=std::fs::read_to_string(entry.path()){
                             if let Ok(mut report)=serde_json::from_str::<serde_json::Value>(&text){
                                 if report.get("schema").and_then(|v|v.as_str())!=Some("RW_PFC2B_CAPTURE_0.1")||
                                    report.get("status").and_then(|v|v.as_str())!=Some("FENCED_CAPTURE"){
                                     return Err("RW_PFC2D_INVALID_GPU_REPORT".into());
                                 }
                                 if let Some(obj)=report.as_object_mut(){
                                     obj.insert("source".into(),serde_json::json!("RW08_MANAGED_DXR"));
                                     obj.insert("outputDirectory".into(),serde_json::json!(read_dir.to_string_lossy()));
                                 }
                                 return Ok(report);
                             }
                         }
                     }
                 }
             }
             std::thread::sleep(std::time::Duration::from_millis(150));
         }
         Err("RW_PFC2D_CAPTURE_TIMEOUT_OR_GPU_REPORT_MISSING".into())
     }).await.map_err(|e|format!("RW_PFC2D_CAPTURE_WAIT_JOIN:{e}"))?
 }
}
#[tauri::command]
pub fn rw_gpu_managed_benchmark(app:AppHandle)->Result<(),String>{
    #[cfg(not(all(windows,feature="native-composition-wry")))]{
        let _=app;return Err("RW_GPU_S3_NOT_COMPILED".into());
    }
    #[cfg(all(windows,feature="native-composition-wry"))]{
        let state=app.state::<RwGpuManagedState>();
        let guard=state.native.lock().map_err(|_|"RW_GPU_S3_BENCH_LOCK")?;
        let s=guard.as_ref().ok_or("RW_GPU_S3_SESSION_MISSING")?;
        if !s.bound{return Err("RW_GPU_S3_BENCH_VISUAL_NOT_READY".into());}
        s.module.benchmark(s.id)
    }
}
#[tauri::command]
pub async fn rw_gpu_managed_stop(app:AppHandle)->Result<(),String>{
    #[cfg(not(all(windows,feature="native-composition-wry")))]{
        let _=app;return Err("RW_GPU_S3_NOT_COMPILED".into());
    }
    #[cfg(all(windows,feature="native-composition-wry"))]{
        let state=app.state::<RwGpuManagedState>();
        state.closing.store(true,Ordering::Release);
        for _ in 0..200 {
            if !state.busy.load(Ordering::Acquire){break;}
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if state.busy.load(Ordering::Acquire){return Err("RW_GPU_S3_STOP_BUSY".into());}
        let app_worker=app.clone();
        tauri::async_runtime::spawn_blocking(move||{
            let state=app_worker.state::<RwGpuManagedState>();
            let guard=state.native.lock().map_err(|_|"RW_GPU_S3_STOP_LOCK")?;
            if let Some(s)=guard.as_ref(){s.module.quiesce(s.id)?;}
            Ok::<_,String>(())
        }).await.map_err(|e|format!("RW_GPU_S3_QUIESCE_JOIN:{e}"))??;
        let webview=app.get_webview_window("main").ok_or("RW_GPU_S3_STOP_WEBVIEW_MISSING")?;
        let (tx,rx)=std::sync::mpsc::channel();let app_sta=app.clone();
        webview.with_webview(move|platform|{
            let result=(||->Result<(),String>{
                let state=app_sta.state::<RwGpuManagedState>();
                let mut guard=state.native.try_lock().map_err(|_|"RW_GPU_S3_STOP_STA_LOCK")?;
                if let Some(s)=guard.as_mut(){if s.bound {
                    let controller=platform.controller();
                    let unbound=unsafe{wry::rw_with_composition_gpu_visual_slot(&controller,0,|v|
                        s.module.unbind(s.id,v))};
                    unbound.ok_or("RW_GPU_S3_STOP_VISUAL_MISSING")??;
                    if !wry::rw_commit_gpu_composition(&controller){return Err("RW_GPU_S3_STOP_COMMIT_FAILED".into());}
                    s.bound=false;
                }}
                Ok(())
            })();let _=tx.send(result);
        }).map_err(|e|format!("RW_GPU_S3_STOP_DISPATCH:{e}"))?;
        tauri::async_runtime::spawn_blocking(move||rx.recv_timeout(std::time::Duration::from_secs(15)))
            .await.map_err(|e|format!("RW_GPU_S3_STOP_JOIN:{e}"))?
            .map_err(|_|"RW_GPU_S3_STOP_TIMEOUT".to_string())??;
        let state=app.state::<RwGpuManagedState>();
        let mut guard=state.native.lock().map_err(|_|"RW_GPU_S3_CLOSE_LOCK")?;
        if let Some(s)=guard.take(){s.module.close(s.id)?;}
        Ok(())
    }
}

#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn defer_close(app:&AppHandle)->bool{
    let state=app.state::<RwGpuManagedState>();
    if state.native.lock().map_or(true,|g|g.is_none()){return false;}
    if state.closing.swap(true,Ordering::AcqRel){return true;}
    let app=app.clone();
    tauri::async_runtime::spawn(async move{
        match rw_gpu_managed_stop(app.clone()).await{
            Ok(())=>{eprintln!("[RC82-S3] MANAGED_NATIVE_CLEAN_SHUTDOWN");app.exit(0);},
            Err(e)=>{eprintln!("[RC82-S3][ERROR] MANAGED_NATIVE_SHUTDOWN:{e}");app.exit(38);}
        }
    });
    true
}

// FINAL-1: typed host-neutral job contract; native worker owns the snapshot/dispatch.
#[derive(Clone,Copy,serde::Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct FinalSettings{pub width:u32,pub height:u32,pub spp:u32,pub depth:u32,#[serde(default)]pub adaptive:bool}
impl FinalSettings{pub fn valid(self)->bool{
 (16..=4096).contains(&self.width)&&(16..=4096).contains(&self.height)&&
 u64::from(self.width)*u64::from(self.height)<=8_400_000&&
 (16..=16384).contains(&self.spp)&&self.spp%16==0&&(1..=12).contains(&self.depth)
}}
#[derive(serde::Serialize)]
#[serde(rename_all="camelCase")]
pub(crate) struct FinalStatus{pub job_id:u64,pub state:u32,pub samples:u32,pub target_spp:u32,pub width:u32,pub height:u32,pub depth:u32,pub fence:u64,pub diagnostic:String}
#[cfg(all(windows,feature="native-composition-wry"))]
fn final_start(app:&AppHandle,dir:&std::path::Path,settings:FinalSettings,guides:bool)->Result<u64,String>{
 let state=app.state::<RwGpuManagedState>();
 if state.busy.load(Ordering::Acquire)||state.closing.load(Ordering::Acquire){return Err("FINAL_SCENE_UPDATING_OR_CLOSING".into());}
 let guard=state.native.lock().map_err(|_|"FINAL_SESSION_LOCK")?;
 let session=guard.as_ref().ok_or("FINAL_NO_MANAGED_SESSION")?;
 if !session.bound{return Err("FINAL_VIEWPORT_NOT_READY".into());}
 if !session.final_composition_ready{return Err(if session.final_optical_present{"FINAL_OPTICAL_PROFILE_UNSUPPORTED: use Progressive RT / RAW FP32 / HDRI / 100%; optical FINAL requires admitted uniform profiles and closed volumes"}else{"FINAL_COMPOSITION_BEAUTY_REQUIRED"}.into());}
 if session.final_sss_only&&guides{return Err("FINAL_OPTICAL_REQUIRES_RAW_WITHOUT_GUIDES".into());}
 if session.material_preview_pending{return Err("FINAL_MATERIAL_PREVIEW_ACTIVE_OR_RESTORE_PENDING".into());}
 if session.scene_key.is_empty(){return Err("FINAL_SCENE_RESTORE_PENDING".into());}
 if !session.scene_canonical{return Err("FINAL_TRANSIENT_SCENE_ACTIVE".into());}
 let document=app.state::<Mutex<crate::editor_document::DocumentState>>();
 let doc=document.lock().map_err(|_|"FINAL_DOCUMENT_LOCK")?;
 if doc.data.document.revision!=session.revision{return Err("FINAL_SCENE_RESTORE_PENDING".into());}
 // Hold the authoritative revision through the native immutable Job capture.
 let job=session.module.start_final(session.id,dir,settings,guides);
 drop(doc);job
}
pub(crate) fn final_status(app:&AppHandle)->Result<FinalStatus,String>{
 #[cfg(not(all(windows,feature="native-composition-wry")))]{let _=app;Err("FINAL_NATIVE_GPU_UNAVAILABLE".into())}
 #[cfg(all(windows,feature="native-composition-wry"))]{
  let state=app.state::<RwGpuManagedState>();let guard=state.native.lock().map_err(|_|"FINAL_SESSION_LOCK")?;
  let session=guard.as_ref().ok_or("FINAL_NO_MANAGED_SESSION")?;
  session.module.final_status(session.id)
 }
}
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn material_preview_final_check(app:&AppHandle)->Result<(),String>{
 let state=app.state::<RwGpuManagedState>();
 if state.closing.load(Ordering::Acquire){return Err(crate::material_gpu_admission::DEFERRED.into());}
 let guard=state.native.try_lock().map_err(|e|match e{
  std::sync::TryLockError::WouldBlock=>crate::material_gpu_admission::DEFERRED,
  std::sync::TryLockError::Poisoned(_)=>"RW08_MP_SCHEDULER_LOCK",
 })?;
 if let Some(session)=guard.as_ref(){
  if session.bound&&matches!(session.module.final_status(session.id)?.state,1|2){return Err(crate::material_gpu_admission::DEFERRED.into());}
 }
 Ok(())
}
pub(crate) fn final_cancel(app:&AppHandle,job:u64)->Result<(),String>{
 #[cfg(not(all(windows,feature="native-composition-wry")))]{let _=(app,job);Err("FINAL_NATIVE_GPU_UNAVAILABLE".into())}
 #[cfg(all(windows,feature="native-composition-wry"))]{
  let state=app.state::<RwGpuManagedState>();let guard=state.native.lock().map_err(|_|"FINAL_SESSION_LOCK")?;
  let session=guard.as_ref().ok_or("FINAL_NO_MANAGED_SESSION")?;
  session.module.cancel_final(session.id,job)
 }
}
pub(crate) async fn run_final(app:AppHandle,settings:FinalSettings,guides:bool)->Result<serde_json::Value,String>{
 if !settings.valid(){return Err("FINAL_SETTINGS_OUT_OF_RANGE".into());}
 #[cfg(not(all(windows,feature="native-composition-wry")))]{let _=(app,guides);Err("FINAL_NATIVE_GPU_UNAVAILABLE".into())}
 #[cfg(all(windows,feature="native-composition-wry"))]{
  tauri::async_runtime::spawn_blocking(move||{
   let _material_admission=crate::material_gpu_admission::admission().final_job(std::time::Duration::from_secs(5))?;
   static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
   let dir=app.path().app_local_data_dir().map_err(|e|format!("FINAL_APP_DATA:{e}"))?
    .join("diagnostics").join("hdr_full_managed").join(format!("final_{}_{}_{}",std::process::id(),
      std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_|"FINAL_CLOCK")?.as_millis(),NEXT.fetch_add(1,Ordering::Relaxed)));
   std::fs::create_dir_all(&dir).map_err(|e|format!("FINAL_DIRECTORY:{e}"))?;
   let job=match final_start(&app,&dir,settings,guides){Ok(job)=>job,Err(e)=>{let _=std::fs::remove_dir_all(&dir);return Err(e);}};
   loop{
    let status=final_status(&app)?;
    if status.job_id!=job{return Err("FINAL_JOB_ID_MISMATCH".into());}
    crate::render_viewer::hdr_full::publish_final_live(&dir,&status);
    match status.state{
     1|2=>std::thread::sleep(std::time::Duration::from_millis(150)),
     3=>{
      if status.samples!=settings.spp||status.fence==0||status.width!=settings.width||status.height!=settings.height||status.depth!=settings.depth{
       return Err("FINAL_COMPLETION_RECEIPT_INVALID".into());}
      let path=dir.join(format!("viewer_full_spp{}_qa0.json",settings.spp));
      let mut report:serde_json::Value=serde_json::from_slice(&std::fs::read(path).map_err(|e|format!("FINAL_REPORT:{e}"))?).map_err(|e|format!("FINAL_REPORT_JSON:{e}"))?;
      if report["spp"].as_u64()!=Some(u64::from(settings.spp))||report["sourceWidth"].as_u64()!=Some(u64::from(settings.width))||report["sourceHeight"].as_u64()!=Some(u64::from(settings.height))||report["qa"].as_u64()!=Some(0){return Err("FINAL_REPORT_SETTINGS_MISMATCH".into());}
      if report["adaptive"].as_bool()!=Some(settings.adaptive){return Err("FINAL_SAMPLING_POLICY_MISMATCH".into());}
      let map=report.as_object_mut().ok_or("FINAL_REPORT_OBJECT")?;
      map.insert("outputDirectory".into(),serde_json::json!(dir.to_string_lossy()));
      map.insert("finalJobId".into(),serde_json::json!(job));
      map.insert("finalFence".into(),serde_json::json!(status.fence));
      map.insert("finalDepth".into(),serde_json::json!(settings.depth));
      return Ok(report);
     },
     4|5=>{let _=std::fs::remove_dir_all(&dir);return Err(format!("FINAL_JOB:{}",status.diagnostic));},
     _=>return Err("FINAL_JOB_STATE_INVALID".into()),
    }
   }
  }).await.map_err(|e|format!("FINAL_WORKER_JOIN:{e}"))?
 }
}
// VIEW-0D2: true full-internal-resolution Progressive DXR physical_hdr FP32.
// This operation is explicitly requested by Render Viewer, not by the frame loop.
pub(crate) async fn capture_viewer_hdr_full(app:AppHandle)->Result<serde_json::Value,String>{
    capture_viewer_hdr_kind(app,false).await
}
pub(crate) async fn capture_viewer_hdr_beauty(app:AppHandle)->Result<serde_json::Value,String>{
    capture_viewer_hdr_kind(app,true).await
}
async fn capture_viewer_hdr_kind(app:AppHandle,beauty:bool)->Result<serde_json::Value,String>{
 #[cfg(not(all(windows,feature="native-composition-wry")))]{
     let _=(app,beauty);Err("VIEW0D2_NATIVE_GPU_UNAVAILABLE".into())
 }
 #[cfg(all(windows,feature="native-composition-wry"))]{
     use std::sync::atomic::{AtomicU64,Ordering as AtomicOrdering};
     static NEXT_FULL:AtomicU64=AtomicU64::new(1);
     let dir=app.path().app_local_data_dir().map_err(|e|format!("VIEW0D2_APP_DATA:{e}"))?
         .join("diagnostics").join("hdr_full_managed")
         .join(format!("{}_{}_{}",if beauty{"beauty"}else{"full"},std::process::id(),NEXT_FULL.fetch_add(1,AtomicOrdering::Relaxed)));
     std::fs::create_dir_all(&dir).map_err(|e|format!("VIEW0D2_DIRECTORY:{e}"))?;
     {
         let state=app.state::<RwGpuManagedState>();
         if state.busy.load(Ordering::Acquire)||state.closing.load(Ordering::Acquire){
             return Err("VIEW0D2_SCENE_UPDATING_OR_CLOSING".into());
         }
         let guard=state.native.lock().map_err(|_|"VIEW0D2_SESSION_LOCK")?;
         let session=guard.as_ref().ok_or("VIEW0D2_NO_MANAGED_SESSION")?;
         if !session.bound{return Err("VIEW0D2_VISUAL_NOT_READY".into());}
         if beauty{session.module.capture_hdr_beauty(session.id,&dir)?;}
         else{session.module.capture_hdr_full(session.id,&dir)?;}
     }
     tauri::async_runtime::spawn_blocking(move||{
         for _ in 0..200{
             if let Ok(entries)=std::fs::read_dir(&dir){
                 for entry in entries.flatten(){
                     if entry.path().extension().is_some_and(|x|x=="json"){
                         if let Ok(data)=std::fs::read(entry.path()){
                             if let Ok(mut report)=serde_json::from_slice::<serde_json::Value>(&data){
                                 if report["schema"]=="RW_VIEWER_HDR_FULL_0.1"&&report["status"]=="FENCED_CAPTURE"{
                                     if let Some(map)=report.as_object_mut(){
                                         map.insert("outputDirectory".into(),serde_json::json!(dir.to_string_lossy()));
                                         map.insert("source".into(),serde_json::json!("RW08_MANAGED_DXR_FULL"));
                                     }
                                     return Ok(report);
                                 }
                             }
                         }
                     }
                 }
             }
             std::thread::sleep(std::time::Duration::from_millis(150));
         }
         Err("VIEW0D2_FENCED_CAPTURE_TIMEOUT_OR_REPORT_MISSING".into())
     }).await.map_err(|e|format!("VIEW0D2_JOIN:{e}"))?
 }
}
// VIEW-0B2: narrow read-only bridge for the Render Viewer module.
// Neither Render Viewer nor the GPU scheduler creates a second render session.
pub(crate) async fn capture_viewer_gpu_sdr(app:AppHandle)->Result<(u32,u32,Vec<u8>),String>{
 #[cfg(not(all(windows,feature="native-composition-wry")))]{
    let _=app;Err("VIEW0B2_NATIVE_GPU_NOT_AVAILABLE".into())
 }
 #[cfg(all(windows,feature="native-composition-wry"))]{
    tauri::async_runtime::spawn_blocking(move||{
        let state=app.state::<RwGpuManagedState>();
        if state.busy.load(Ordering::Acquire)||state.closing.load(Ordering::Acquire){
            return Err("VIEW0B2_SCENE_UPDATING_OR_CLOSING".into());
        }
        {
            let guard=state.native.lock().map_err(|_|"VIEW0B2_MANAGED_LOCK")?;
            let session=guard.as_ref().ok_or("VIEW0B2_NO_MANAGED_SESSION")?;
            if !session.bound{return Err("VIEW0B2_VIEWPORT_NOT_READY".into());}
            session.module.arm_viewer_sdr(session.id)?;
        }
        // Poll the existing fenced presenter: no JS frame pump or screen grab.
        for _ in 0..200{
            std::thread::sleep(std::time::Duration::from_millis(25));
            let guard=state.native.lock().map_err(|_|"VIEW0B2_MANAGED_POLL_LOCK")?;
            let session=guard.as_ref().ok_or("VIEW0B2_SESSION_CLOSED")?;
            if let Some(pixels)=session.module.poll_viewer_sdr(session.id)?{
                return Ok(pixels);
            }
        }
        Err("VIEW0B2_GPU_CAPTURE_TIMEOUT".into())
    }).await.map_err(|e|format!("VIEW0B2_CAPTURE_JOIN:{e}"))?
 }
}
