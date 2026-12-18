//! N1.2a: independent RW_KERNEL_GPU debug ray-traced frame. No editor symbols,
//! no SDK imports, no GPU knowledge in RW_KERNEL. Hardware execution remains
//! in an optional dynamic backend with a fixed-width C ABI.
use std::collections::BTreeMap;
use std::path::Path;
use rw_render_contracts::legacy_gpu_scene::NativeRenderScene;
use serde::Serialize;
use crate::{GpuModuleRegistry,GPU_ABI_VERSION};
use crate::scene_build::{checked_scene_abi,RawBuildRequestV1,RawInstanceV1,GpuSceneBuffers};

pub const MAX_DEBUG_FRAME_SIZE:u32=1024;
#[repr(C)]
struct RawFrameRequestV1 {
    size:u32,
    abi_version:u32,
    scene:*const RawBuildRequestV1,
    width:u32,
    height:u32,
    camera_origin:[f32;3],
    camera_target:[f32;3],
    camera_up:[f32;3],
    reserved:u32,
}
#[repr(C)]
struct RawSampleRequestV1 {
    frame:RawFrameRequestV1,
    sample_index:u32,
    reserved:u32,
}
#[repr(C)]
struct RawFrameResultV1 {
    size:u32,
    abi_version:u32,
    status:i32,
    width:u32,
    height:u32,
    bytes_written:u32,
    fence_completed_value:u64,
    diagnostic_ascii:[u8;256],
}
impl Default for RawFrameResultV1 {
    fn default()->Self {
        Self{size:std::mem::size_of::<Self>() as u32,abi_version:GPU_ABI_VERSION,
            status:-1,width:0,height:0,bytes_written:0,fence_completed_value:0,
            diagnostic_ascii:[0;256]}
    }
}
#[derive(Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct GpuDebugFrame {
    pub contract:&'static str,
    pub backend_id:String,
    pub document_revision:u64,
    pub width:u32,
    pub height:u32,
    pub samples:u32,
    pub fence_completed_value:u64,
    pub diagnostic:String,
    pub rgba8:Vec<u8>,
}

/// First-frame auto camera is a deterministic presentation helper independent
/// of the GUI camera. World coordinates are RW +Z-up and units are unchanged.
pub(crate) fn fit_debug_camera(scene:&NativeRenderScene)->Result<([f32;3],[f32;3]),String>{
    let meshes:BTreeMap<_,_>=scene.meshes.iter().map(|m|(m.geometry_key,m)).collect();
    let mut lo=[f32::INFINITY;3];let mut hi=[f32::NEG_INFINITY;3];
    let mut count=0usize;
    for instance in &scene.instances {
        let mesh=meshes.get(&instance.geometry_key).ok_or("RW_GPU_FRAME_MESH_MISSING")?;
        let m=&instance.world_transform;
        for v in &mesh.vertices {
            let p=[m[0]*v[0]+m[4]*v[1]+m[8]*v[2]+m[12],
                m[1]*v[0]+m[5]*v[1]+m[9]*v[2]+m[13],
                m[2]*v[0]+m[6]*v[1]+m[10]*v[2]+m[14]];
            for k in 0..3 {lo[k]=lo[k].min(p[k]);hi[k]=hi[k].max(p[k]);}
            count+=1;
        }
    }
    if count==0 || !lo.iter().chain(hi.iter()).all(|v|v.is_finite()) {
        return Err("RW_GPU_FRAME_SCENE_BOUNDS_INVALID".into());
    }
    let target:[f32;3]=std::array::from_fn(|i|(lo[i]+hi[i])*0.5);
    let ext=[hi[0]-lo[0],hi[1]-lo[1],hi[2]-lo[2]];
    let radius=ext.iter().copied().fold(0.0f32,f32::max).max(1.0);
    let origin=[target[0]+radius*1.55,target[1]-radius*2.20,target[2]+radius*1.25];
    if !origin.iter().all(|v|v.is_finite()) {return Err("RW_GPU_FRAME_CAMERA_INVALID".into());}
    Ok((origin,target))
}
fn diagnostic(bytes:&[u8;256])->String {
    let n=bytes.iter().position(|&b|b==0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..n]).into_owned()
}

impl GpuModuleRegistry {
    /// An explicit debug first-frame operation. It does NOT select/promote the
    /// backend and cannot replace the stable viewport/Beauty renderer.
    pub fn render_debug_frame(&self,id:&str,scene:&NativeRenderScene,width:u32,height:u32)
        ->Result<GpuDebugFrame,String> {
        if width==0||height==0||width>MAX_DEBUG_FRAME_SIZE||height>MAX_DEBUG_FRAME_SIZE {
            return Err("RW_GPU_FRAME_DIMENSIONS_INVALID".into());
        }
        let filename=self.plugin_file(id).ok_or("RW_GPU_BACKEND_UNKNOWN")?;
        let buffers=checked_scene_abi(scene)?;
        let (origin,target)=fit_debug_camera(scene)?;
        render_plugin_frame(&self.plugin_directory().join(filename),id,&buffers,
            width,height,origin,target,0)
    }
}
impl GpuModuleRegistry {
    /// N1.2b: one hardware sample for a managed session, not a second renderer.
    /// Instance/BVH persistence belongs to N1.2c; each sample currently builds AS.
    pub fn render_sample_frame(&self,id:&str,scene:&NativeRenderScene,
        width:u32,height:u32,sample_index:u32)->Result<GpuDebugFrame,String> {
        if width==0||height==0||width>MAX_DEBUG_FRAME_SIZE||height>MAX_DEBUG_FRAME_SIZE ||
            sample_index>=256 {return Err("RW_GPU_SAMPLE_BUDGET_INVALID".into());}
        let filename=self.plugin_file(id).ok_or("RW_GPU_BACKEND_UNKNOWN")?;
        let buffers=checked_scene_abi(scene)?;
        let (origin,target)=fit_debug_camera(scene)?;
        render_plugin_frame(&self.plugin_directory().join(filename),id,&buffers,
            width,height,origin,target,sample_index)
    }
}
#[cfg(not(windows))]
fn render_plugin_frame(_path:&Path,_id:&str,_scene:&GpuSceneBuffers<'_>,
    _width:u32,_height:u32,_origin:[f32;3],_target:[f32;3],_sample_index:u32)->Result<GpuDebugFrame,String>{
    Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())
}
#[cfg(windows)]
fn render_plugin_frame(path:&Path,id:&str,scene:&GpuSceneBuffers<'_>,
    width:u32,height:u32,origin:[f32;3],target:[f32;3],sample_index:u32)->Result<GpuDebugFrame,String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    if !path.is_absolute(){return Err("RW_GPU_PLUGIN_PATH_NOT_ABSOLUTE".into());}
    if !path.is_file(){return Err(format!("RW_GPU_DXR_MODULE_NOT_INSTALLED: {}",path.display()));}
    #[link(name="kernel32")]
    extern "system" {
        fn LoadLibraryW(name:*const u16)->*mut c_void;
        fn GetProcAddress(module:*mut c_void,name:*const u8)->*mut c_void;
        fn FreeLibrary(module:*mut c_void)->i32;
    }
    struct Library(*mut c_void);
    impl Drop for Library{fn drop(&mut self){unsafe{FreeLibrary(self.0);}}}
    let wide:Vec<u16>=path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let handle=unsafe{LoadLibraryW(wide.as_ptr())};
    if handle.is_null(){let code=std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        return Err(format!("RW_GPU_MODULE_LOAD_FAILED_WIN32_{code}: {}",path.display()));}
    let _library=Library(handle);
    type VersionFn=unsafe extern "C" fn()->u32;
    type FrameFn=unsafe extern "C" fn(*const RawFrameRequestV1,
        *mut RawFrameResultV1,*mut u8,u64)->i32;
    type SampleFn=unsafe extern "C" fn(*const RawSampleRequestV1,
        *mut RawFrameResultV1,*mut u8,u64)->i32;
    let version_ptr=unsafe{GetProcAddress(handle,b"rw_gpu_backend_abi_version\0".as_ptr())};
    let frame_ptr=unsafe{GetProcAddress(handle,b"rw_gpu_backend_render_frame_v1\0".as_ptr())};
    let sample_ptr=if sample_index==0 {std::ptr::null_mut()} else {
        unsafe{GetProcAddress(handle,b"rw_gpu_backend_render_sample_v1\0".as_ptr())}
    };
    if version_ptr.is_null()||frame_ptr.is_null() {
        return Err("RW_GPU_N1_2_FRAME_EXPORT_MISSING".into());
    }
    let version:VersionFn=unsafe{std::mem::transmute(version_ptr)};
    if unsafe{version()}!=GPU_ABI_VERSION{return Err("RW_GPU_ABI_VERSION_MISMATCH".into());}
    let call:FrameFn=unsafe{std::mem::transmute(frame_ptr)};
    let scene_request=scene.request();
    let request=RawFrameRequestV1{size:std::mem::size_of::<RawFrameRequestV1>() as u32,
        abi_version:GPU_ABI_VERSION,scene:&scene_request,width,height,
        camera_origin:origin,camera_target:target,camera_up:[0.0,0.0,1.0],reserved:0};
    let length=usize::try_from(u64::from(width)*u64::from(height)*4)
        .map_err(|_|"RW_GPU_FRAME_SIZE_OVERFLOW")?;
    let mut pixels=vec![0u8;length];
    let mut output=RawFrameResultV1::default();
    let code=if sample_index==0 {
        unsafe{call(&request,&mut output,pixels.as_mut_ptr(),pixels.len() as u64)}
    } else {
        if sample_ptr.is_null(){return Err("RW_GPU_N1_2B_SAMPLE_EXPORT_MISSING".into());}
        let sample:SampleFn=unsafe{std::mem::transmute(sample_ptr)};
        let sampled=RawSampleRequestV1{frame:request,sample_index,reserved:0};
        unsafe{sample(&sampled,&mut output,pixels.as_mut_ptr(),pixels.len() as u64)}
    };
    if output.size!=std::mem::size_of::<RawFrameResultV1>() as u32||
        output.abi_version!=GPU_ABI_VERSION {
        return Err("RW_GPU_N1_2_FRAME_ABI_MISMATCH".into());
    }
    let detail=diagnostic(&output.diagnostic_ascii);
    if code!=0||output.status!=0 {return Err(format!("RW_GPU_DXR_FRAME_FAILED[{code}]: {detail}"));}
    if output.width!=width||output.height!=height||
        usize::try_from(output.bytes_written).ok()!=Some(length)||output.fence_completed_value<1 {
        return Err("RW_GPU_N1_2_FRAME_RESULT_INCOMPLETE".into());
    }
    Ok(GpuDebugFrame{contract:"rw.kernel.gpu.debug-frame/1",backend_id:id.into(),
        document_revision:scene_request.scene_revision,width,height,samples:1,
        fence_completed_value:output.fence_completed_value,diagnostic:detail,rgba8:pixels})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn render_abi_layout_matches_cpp() {
        assert_eq!(std::mem::size_of::<RawFrameRequestV1>(),64);
        assert_eq!(std::mem::size_of::<RawSampleRequestV1>(),72);
        assert_eq!(std::mem::size_of::<RawFrameResultV1>(),288);
        assert_eq!(std::mem::size_of::<RawSurfaceV1>(),32);
        assert_eq!(std::mem::size_of::<RawAppearanceRequestV1>(),64);
        assert_eq!(std::mem::size_of::<RawAppearanceResultV1>(),280);
        assert_eq!(std::mem::size_of::<RawPersistentBatchRequestV2>(),72);
        assert_eq!(std::mem::size_of::<RawPersistentOutputResizeV2>(),24);
        assert_eq!(std::mem::size_of::<RawCompositionAttachV3>(),40);
    }
    #[test]fn empty_bounds_fail_closed(){
        let scene=NativeRenderScene{document_revision:1,meshes:vec![],instances:vec![],
            issues:vec![],geometry_bytes:0,triangle_count:0};
        assert!(fit_debug_camera(&scene).is_err());
    }
}


// N1.2c — persistent DXR GPU scene. The DLL remains loaded while its opaque
// session token exists. Geometry is copied into BLAS/TLAS only at Open.
// No COM pointers, Tauri types, editor state or GPU arrays cross this API.
#[repr(C)]
struct RawPersistentSceneResultV1 {
    size:u32,abi_version:u32,status:i32,blas_built:u32,tlas_instances:u32,scene_builds:u32,
    session_id:u64,scene_revision:u64,allocated_gpu_bytes:u64,
    uploaded_geometry_bytes:u64,fence_completed_value:u64,diagnostic_ascii:[u8;256],
}
impl Default for RawPersistentSceneResultV1 {
    fn default()->Self {Self{size:std::mem::size_of::<Self>() as u32,
        abi_version:GPU_ABI_VERSION,status:-1,blas_built:0,tlas_instances:0,
        scene_builds:0,session_id:0,scene_revision:0,allocated_gpu_bytes:0,
        uploaded_geometry_bytes:0,fence_completed_value:0,diagnostic_ascii:[0;256]}}
}
#[repr(C)]
struct RawPersistentSampleRequestV1 {
    size:u32,abi_version:u32,session_id:u64,sample_index:u32,reserved:u32,
    camera_origin:[f32;3],camera_target:[f32;3],camera_up:[f32;3],reserved2:u32,
}
/// Additive DXR ABI: packet of resident HDR samples, ONE completed image.
#[repr(C)]
struct RawPersistentBatchRequestV2 {
    size:u32,abi_version:u32,session_id:u64,
    first_sample_index:u32,sample_count:u32,
    camera_origin:[f32;3],camera_target:[f32;3],camera_up:[f32;3],
    projection:u32,flags:u32,
}
// RC10: process-local C ABI for a dedicated HWND composition target.
#[repr(C)]
struct RawCompositionAttachV3 {
    size:u32,abi_version:u32,session_id:u64,hwnd_value:u64,
    width:u32,height:u32,flags:u32,reserved:u32,
}
// RC18 P4: process-local visual borrowed from the Wry-owned DirectComposition
// tree. The caller must supply a live IDCompositionVisual on the creator STA;
// this route MUST NOT create a second HWND, DComp device or target.
#[repr(C)]
struct RawCompositionVisualAttachV4 {
    size:u32,abi_version:u32,session_id:u64,visual_value:u64,
    width:u32,height:u32,flags:u32,reserved:u32,
}
// Native DXR composition batch writes the measured dispatch duration in its
// diagnostic packet after fence completion. This is read from a 16-byte
// timestamp-query buffer, never a framebuffer/pixel readback.
fn hardware_dispatch_ms(diagnostic:&str)->Option<f64>{
    diagnostic.split(';').find_map(|item|item.strip_prefix("gpuDispatchMs="))
        .and_then(|raw|raw.parse::<f64>().ok())
        .filter(|ms|ms.is_finite()&&*ms>=0.0&&*ms<10000.0)
}
#[derive(Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct GpuCompositionPresentReport {
    pub contract:&'static str,
    pub width:u32,pub height:u32,
    pub samples:u32,pub fence_completed_value:u64,
    pub diagnostic:String,
    // DXR-native D3D12 timestamp query, not wall-clock latency. None when
    // the driver cannot provide the query or the native result is invalid.
    pub gpu_dispatch_ms:Option<f64>,
    pub transferred_pixel_bytes:u32,
}
#[repr(C)]
struct RawPersistentOutputResizeV2 {
    size:u32,abi_version:u32,session_id:u64,width:u32,height:u32,
}

// N1.3a: fully backend-neutral camera and instance transform updates.
// Neither representation contains a DXR SDK type or editor-specific object.
#[derive(Debug,Clone,Serialize,serde::Deserialize)]
#[serde(rename_all="camelCase")]
pub struct GpuCamera {
    pub origin:[f32;3], pub target:[f32;3], pub up:[f32;3], pub projection:u32,
}
impl GpuCamera {
    pub fn valid_for_native_presentation(&self)->bool {self.valid()}
    pub(crate) fn valid(&self)->bool {
        self.origin.iter().chain(self.target.iter()).chain(self.up.iter())
            .all(|v|v.is_finite()) &&
        self.origin.iter().zip(self.target.iter())
            .map(|(a,b)|(*a-*b)*(*a-*b)).sum::<f32>()>0.000001 &&
        self.up.iter().map(|v|v*v).sum::<f32>()>0.000001 && self.projection<=1
    }
}
#[derive(Debug,Clone)]
pub struct GpuInstanceTransform {
    pub instance_id:u32,
    // Column-major RW world transform, separate from shared Mesh geometry.
    pub world_transform:[f32;16],
}
#[repr(C)]
struct RawUpdateInstancesRequestV1 {
    size:u32,abi_version:u32,session_id:u64,transform_revision:u64,
    instance_count:u32,reserved:u32,instances:*const RawInstanceV1,
}
#[repr(C)]
struct RawUpdateInstancesResultV1 {
    size:u32,abi_version:u32,status:i32,blas_rebuilt:u32,tlas_builds:u32,
    tlas_instances:u32,transform_revision:u64,fence_completed_value:u64,
    diagnostic_ascii:[u8;256],
}
impl Default for RawUpdateInstancesResultV1 {
    fn default()->Self{Self{size:std::mem::size_of::<Self>() as u32,
        abi_version:GPU_ABI_VERSION,status:-1,blas_rebuilt:0,tlas_builds:0,
        tlas_instances:0,transform_revision:0,fence_completed_value:0,
        diagnostic_ascii:[0;256]}}
}
#[derive(Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct GpuIncrementalUpdateReport {
    pub contract:&'static str,
    pub transform_revision:u64,
    pub blas_rebuilt:u32,
    pub tlas_builds:u32,
    pub tlas_instances:u32,
    pub fence_completed_value:u64,
    pub diagnostic:String,
}
#[derive(Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct GpuIncrementalDiagnostic {
    pub contract:&'static str,
    pub backend_id:String,
    pub document_revision:u64,
    pub scene_builds:u32,
    pub blas_built:u32,
    pub update:GpuIncrementalUpdateReport,
    pub camera_only_tlas_builds:u32,
    pub transform_changed_pixels:u32,
    pub camera_changed_pixels:u32,
    pub before:GpuDebugFrame,
    pub after_transform:GpuDebugFrame,
    pub after_camera:GpuDebugFrame,
}
// R6-RC19: backend-neutral preview surface transported through an additive
// C ABI. Positions/indices remain entirely on the Rust/DXR boundary.
#[repr(C)]
struct RawSurfaceV1 {
    base_color_linear:[f32;3],metallic:f32,roughness:f32,clearcoat:f32,
    instance_id:u32,reserved:u32,
}
#[repr(C)]
struct RawAppearanceRequestV1 {
    size:u32,abi_version:u32,session_id:u64,appearance_revision:u64,
    instance_count:u32,lighting_mode:u32,
    exposure:f32,environment:f32,key:f32,fill:f32,rim:f32,ambient:f32,
    surfaces:*const RawSurfaceV1,
}
#[repr(C)]
struct RawAppearanceResultV1 {
    size:u32,abi_version:u32,status:i32,applied_instances:u32,
    appearance_revision:u64,diagnostic_ascii:[u8;256],
}
impl Default for RawAppearanceResultV1 {
    fn default()->Self {Self{size:std::mem::size_of::<Self>() as u32,
        abi_version:GPU_ABI_VERSION,status:-1,applied_instances:0,
        appearance_revision:0,diagnostic_ascii:[0;256]}}
}
#[cfg(windows)]
mod persistent_windows {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    type OpenFn=unsafe extern "C" fn(*const RawFrameRequestV1,
        *mut RawPersistentSceneResultV1)->i32;
    type SampleFn=unsafe extern "C" fn(*const RawPersistentSampleRequestV1,
        *mut RawFrameResultV1,*mut u8,u64)->i32;
    type BatchFn=unsafe extern "C" fn(*const RawPersistentBatchRequestV2,
        *mut RawFrameResultV1,*mut u8,u64)->i32;
    type ResizeFn=unsafe extern "C" fn(*const RawPersistentOutputResizeV2,
        *mut RawFrameResultV1)->i32;
    type CompositionAttachFn=unsafe extern "C" fn(*const RawCompositionAttachV3,
        *mut RawFrameResultV1)->i32;
    type CompositionVisualAttachFn=unsafe extern "C" fn(*const RawCompositionVisualAttachV4,
        *mut RawFrameResultV1)->i32;
    type CompositionBatchFn=unsafe extern "C" fn(*const RawPersistentBatchRequestV2,
        *mut RawFrameResultV1)->i32;
    type CompositionDetachFn=unsafe extern "C" fn(u64)->i32;
    type CloseFn=unsafe extern "C" fn(u64)->i32;
    type UpdateFn=unsafe extern "C" fn(*const RawUpdateInstancesRequestV1,
        *mut RawUpdateInstancesResultV1)->i32;
    type AppearanceFn=unsafe extern "C" fn(*const RawAppearanceRequestV1,
        *mut RawAppearanceResultV1)->i32;
    #[link(name="kernel32")]
    extern "system" {
        fn LoadLibraryW(name:*const u16)->*mut c_void;
        fn GetProcAddress(module:*mut c_void,name:*const u8)->*mut c_void;
        fn FreeLibrary(module:*mut c_void)->i32;
    }
    struct Module(usize);
    impl Drop for Module {fn drop(&mut self){unsafe{FreeLibrary(self.0 as *mut c_void);}}}
    // Access to the DLL is serialized by the native plugin's mutex; each GPU
    // dispatch is synchronous, fence-completed, and safe to move across Tauri
    // worker threads between completed calls.
    pub struct PersistentGpuScene {
        _module:Module,
        token:u64,
        width:u32,height:u32,
        scene_revision:u64,
        backend_id:String,
        blas_built:u32,
        scene_builds:u32,
        origin:[f32;3],target:[f32;3],up:[f32;3],
        sample:SampleFn,batch:Option<BatchFn>,resize:Option<ResizeFn>,
        composition_attach:Option<CompositionAttachFn>,
        composition_visual_attach:Option<CompositionVisualAttachFn>,
        composition_batch:Option<CompositionBatchFn>,
        composition_detach:Option<CompositionDetachFn>,
        composition_active:bool,
        close:CloseFn,update:UpdateFn,appearance:AppearanceFn,
        appearance_revision:u64,
        topology:std::collections::BTreeMap<u32,(u64,[f32;12])>,
        tlas_builds:u32,transform_revision:u64,
    }
    impl PersistentGpuScene {
        pub fn open(path:&Path,id:&str,scene:&NativeRenderScene,width:u32,height:u32)->Result<Self,String>{
            if !path.is_absolute(){return Err("RW_GPU_PLUGIN_PATH_NOT_ABSOLUTE".into());}
            if !path.is_file(){return Err(format!("RW_GPU_DXR_MODULE_NOT_INSTALLED: {}",path.display()));}
            let wide:Vec<u16>=path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
            let handle=unsafe{LoadLibraryW(wide.as_ptr())};
            if handle.is_null() {
                let code=std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                return Err(format!("RW_GPU_MODULE_LOAD_FAILED_WIN32_{code}: {}",path.display()));
            }
            let module=Module(handle as usize);
            let proc=|name:&[u8]|unsafe{GetProcAddress(handle,name.as_ptr())};
            let version_ptr=proc(b"rw_gpu_backend_abi_version\0");
            let open_ptr=proc(b"rw_gpu_backend_open_persistent_scene_v1\0");
            let sample_ptr=proc(b"rw_gpu_backend_render_persistent_sample_v1\0");
            let batch_ptr=proc(b"rw_gpu_backend_render_persistent_batch_v2\0");
            let resize_ptr=proc(b"rw_gpu_backend_resize_persistent_output_v2\0");
            let attach_ptr=proc(b"rw_gpu_backend_attach_composition_v3\0");
            let visual_attach_ptr=proc(b"rw_gpu_backend_attach_composition_visual_v4\0");
            let present_ptr=proc(b"rw_gpu_backend_render_persistent_composition_v3\0");
            let detach_ptr=proc(b"rw_gpu_backend_detach_composition_v3\0");
            let close_ptr=proc(b"rw_gpu_backend_close_persistent_scene_v1\0");
            let update_ptr=proc(b"rw_gpu_backend_update_persistent_instances_v1\0");
            let appearance_ptr=proc(b"rw_gpu_backend_set_persistent_appearance_v1\0");
            if version_ptr.is_null()||open_ptr.is_null()||sample_ptr.is_null()||
                close_ptr.is_null()||update_ptr.is_null(){
                return Err("RW_GPU_N1_3A_INCREMENTAL_EXPORT_MISSING_REBUILD_DXR_DLL".into());
            }
            if appearance_ptr.is_null(){
                return Err("RW_GPU_DEV19_PBR_EXPORT_MISSING_REBUILD_DXR_DLL".into());
            }
            let version:unsafe extern "C" fn()->u32=unsafe{std::mem::transmute(version_ptr)};
            if unsafe{version()}!=GPU_ABI_VERSION {return Err("RW_GPU_ABI_VERSION_MISMATCH".into());}
            let open:OpenFn=unsafe{std::mem::transmute(open_ptr)};
            let sample:SampleFn=unsafe{std::mem::transmute(sample_ptr)};
            let batch=if batch_ptr.is_null(){None}else{
                Some(unsafe{std::mem::transmute::<*mut c_void,BatchFn>(batch_ptr)})
            };
            let resize=if resize_ptr.is_null(){None}else{
                Some(unsafe{std::mem::transmute::<*mut c_void,ResizeFn>(resize_ptr)})
            };
            // Treat incomplete v3 export groups as unavailable, never an active path.
            let composition_v3=!attach_ptr.is_null() && !present_ptr.is_null() && !detach_ptr.is_null();
            let composition_attach=if composition_v3{Some(unsafe{
                std::mem::transmute::<*mut c_void,CompositionAttachFn>(attach_ptr)
            })}else{None};
            let composition_visual_attach=if !visual_attach_ptr.is_null() &&
                !present_ptr.is_null() && !detach_ptr.is_null(){Some(unsafe{
                std::mem::transmute::<*mut c_void,CompositionVisualAttachFn>(visual_attach_ptr)
            })}else{None};
            let composition_batch=if composition_v3{Some(unsafe{
                std::mem::transmute::<*mut c_void,CompositionBatchFn>(present_ptr)
            })}else{None};
            let composition_detach=if composition_v3{Some(unsafe{
                std::mem::transmute::<*mut c_void,CompositionDetachFn>(detach_ptr)
            })}else{None};
            let close:CloseFn=unsafe{std::mem::transmute(close_ptr)};
            let update:UpdateFn=unsafe{std::mem::transmute(update_ptr)};
            let appearance:AppearanceFn=unsafe{std::mem::transmute(appearance_ptr)};
            let buffers=checked_scene_abi(scene)?;
            let topology=buffers.instance_topology().into_iter()
                .map(|(id,key,transform)|(id,(key,transform))).collect();
            let scene_request=buffers.request();
            let (origin,target)=fit_debug_camera(scene)?;
            let up=[0.0,0.0,1.0];
            let request=RawFrameRequestV1{size:std::mem::size_of::<RawFrameRequestV1>() as u32,
                abi_version:GPU_ABI_VERSION,scene:&scene_request,width,height,
                camera_origin:origin,camera_target:target,camera_up:up,reserved:0};
            let mut result=RawPersistentSceneResultV1::default();
            let code=unsafe{open(&request,&mut result)};
            if result.size!=std::mem::size_of::<RawPersistentSceneResultV1>() as u32||
                result.abi_version!=GPU_ABI_VERSION {
                return Err("RW_GPU_N1_2C_OPEN_ABI_MISMATCH".into());
            }
            if code!=0||result.status!=0 {
                return Err(format!("RW_GPU_PERSISTENT_OPEN_FAILED[{code}]: {}",diagnostic(&result.diagnostic_ascii)));
            }
            // Defensive: do not leak an opaque DLL session on malformed success.
            if result.session_id==0||result.scene_revision!=scene.document_revision||
                result.fence_completed_value<1||result.blas_built==0||result.tlas_instances==0||
                result.scene_builds!=1 {
                if result.session_id!=0 {unsafe{close(result.session_id)};}
                return Err("RW_GPU_N1_2C_OPEN_RESULT_INVALID".into());
            }
            Ok(Self{_module:module,token:result.session_id,width,height,
                scene_revision:result.scene_revision,backend_id:id.into(),blas_built:result.blas_built,
                scene_builds:result.scene_builds,origin,target,up,sample,batch,resize,close,update,
                composition_attach,composition_visual_attach,
                composition_batch,composition_detach,composition_active:false,
                appearance,appearance_revision:0,
                topology,tlas_builds:1,transform_revision:0})
        }
        /// Sends only instance appearance. The DXR backend keeps the same
        /// persistent BLAS/TLAS and uploads a bounded material table.
        pub fn set_appearance(&mut self,scene:&NativeRenderScene,
            appearance:&rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance)->Result<(),String>{
            appearance.validate(scene)?;appearance.reject_assigned_optics()?;
            if scene.instances.len()!=self.topology.len(){
                return Err("RW_GPU_PBR_INSTANCE_TOPOLOGY_MISMATCH".into());
            }
            let materials=appearance.materials.iter().map(|m|(m.id.as_str(),m))
                .collect::<std::collections::BTreeMap<_,_>>();
            let default=materials.get("builtin:default-neutral").copied();
            let mut entries=Vec::with_capacity(scene.instances.len());
            for (index,item) in scene.instances.iter().enumerate(){
                let assigned=appearance.assignments.get(item.object_id.as_str())
                    .and_then(|id|materials.get(id.as_str()).copied()).or(default);
                let (base,metallic,roughness,coat)=if let Some(m)=assigned {
                    (m.base_color_linear,m.metallic,m.roughness,m.clearcoat)
                }else{(item.display_color,0.0,0.55,0.0)};
                if !base.iter().all(|v|v.is_finite()&&*v>=0.0&&*v<=1.0){
                    return Err("RW_GPU_PBR_FALLBACK_COLOR_INVALID".into());
                }
                entries.push(RawSurfaceV1{base_color_linear:base,metallic,
                    roughness,clearcoat:coat,instance_id:index as u32,reserved:0});
            }
            let next=self.appearance_revision.checked_add(1)
                .ok_or("RW_GPU_PBR_APPEARANCE_REVISION_EXHAUSTED")?;
            let light=&appearance.lighting;
            let mode=match light.mode.as_str(){"HDRI"|"STUDIO_HDRI"=>0,"STUDIO"|"LIGHTS"=>1,
                _=>return Err("RW_GPU_PBR_LIGHTING_MODE_UNSUPPORTED".into())};
            let raw=RawAppearanceRequestV1{
                size:std::mem::size_of::<RawAppearanceRequestV1>() as u32,
                abi_version:GPU_ABI_VERSION,session_id:self.token,
                appearance_revision:next,instance_count:entries.len() as u32,
                lighting_mode:mode,exposure:light.exposure,
                environment:light.environment,key:light.key,fill:light.fill,
                rim:light.rim,ambient:light.ambient,surfaces:entries.as_ptr(),
            };
            let mut out=RawAppearanceResultV1::default();
            let code=unsafe{(self.appearance)(&raw,&mut out)};
            if out.size!=std::mem::size_of::<RawAppearanceResultV1>() as u32||
                out.abi_version!=GPU_ABI_VERSION{
                return Err("RW_GPU_PBR_APPEARANCE_ABI_MISMATCH".into());
            }
            let detail=diagnostic(&out.diagnostic_ascii);
            if code!=0||out.status!=0 {
                return Err(format!("RW_GPU_PBR_APPEARANCE_FAILED[{code}]: {detail}"));
            }
            if out.applied_instances!=entries.len() as u32||
                out.appearance_revision!=next{
                return Err("RW_GPU_PBR_APPEARANCE_RESULT_INVALID".into());
            }
            self.appearance_revision=next;
            Ok(())
        }
        pub fn camera(&self)->GpuCamera {
            GpuCamera{origin:self.origin,target:self.target,up:self.up,projection:0}
        }
        pub fn instance_transforms(&self)->Vec<GpuInstanceTransform>{
            self.topology.iter().map(|(&id,(_,m))|GpuInstanceTransform{
                instance_id:id,
                world_transform:[m[0],m[4],m[8],0.0,
                    m[1],m[5],m[9],0.0,m[2],m[6],m[10],0.0,
                    m[3],m[7],m[11],1.0],
            }).collect()
        }
        /// Updates ONLY TLAS. Rejects geometry/instance topology changes and
        /// non-affine/non-finite transforms before entering the native module.
        pub fn update_instances(&mut self,updates:&[GpuInstanceTransform],
            revision:u64)->Result<GpuIncrementalUpdateReport,String>{
            if revision<=self.transform_revision||revision==0 {
                return Err("RW_GPU_TRANSFORM_REVISION_NOT_MONOTONIC".into());
            }
            if updates.len()!=self.topology.len() {return Err("RW_GPU_INCREMENTAL_TOPOLOGY_CHANGED".into());}
            let mut source=std::collections::BTreeMap::new();
            for item in updates {
                let m=&item.world_transform;
                if !m.iter().all(|v|v.is_finite()) || m[3]!=0.0 ||m[7]!=0.0||
                    m[11]!=0.0||m[15]!=1.0 {
                    return Err("RW_GPU_INCREMENTAL_AFFINE_TRANSFORM_INVALID".into());
                }
                if source.insert(item.instance_id,m).is_some(){
                    return Err("RW_GPU_INCREMENTAL_INSTANCE_DUPLICATE".into());
                }
            }
            let mut items=Vec::with_capacity(updates.len());
            for (&id,&(key,_)) in &self.topology {
                let m=source.get(&id).ok_or("RW_GPU_INCREMENTAL_TOPOLOGY_CHANGED")?;
                items.push(RawInstanceV1{geometry_key:key,instance_id:id,flags:0,
                    transform_3x4:[m[0],m[4],m[8],m[12],
                        m[1],m[5],m[9],m[13],m[2],m[6],m[10],m[14]]});
            }
            let request=RawUpdateInstancesRequestV1{
                size:std::mem::size_of::<RawUpdateInstancesRequestV1>() as u32,
                abi_version:GPU_ABI_VERSION,session_id:self.token,
                transform_revision:revision,instance_count:items.len() as u32,
                reserved:0,instances:items.as_ptr(),
            };
            let mut result=RawUpdateInstancesResultV1::default();
            let code=unsafe{(self.update)(&request,&mut result)};
            if result.size!=std::mem::size_of::<RawUpdateInstancesResultV1>() as u32||
                result.abi_version!=GPU_ABI_VERSION {
                return Err("RW_GPU_INCREMENTAL_UPDATE_ABI_MISMATCH".into());
            }
            let diagnostic=diagnostic(&result.diagnostic_ascii);
            if code!=0||result.status!=0 {
                return Err(format!("RW_GPU_INCREMENTAL_UPDATE_FAILED[{code}]: {diagnostic}"));
            }
            if result.blas_rebuilt!=0||result.tlas_builds!=self.tlas_builds+1||
                result.tlas_instances!=items.len() as u32||
                result.transform_revision!=revision||result.fence_completed_value<1 {
                return Err("RW_GPU_INCREMENTAL_UPDATE_RESULT_INVALID".into());
            }
            self.tlas_builds=result.tlas_builds;
            self.transform_revision=revision;
            // Keep the host-owned snapshot current for subsequent incremental
            // updates; geometry keys and InstanceIDs remain unchanged.
            for item in &items {
                if let Some((_,matrix))=self.topology.get_mut(&item.instance_id) {
                    *matrix=item.transform_3x4;
                }
            }
            Ok(GpuIncrementalUpdateReport{contract:"rw.kernel.gpu.incremental-update/1",
                transform_revision:revision,blas_rebuilt:result.blas_rebuilt,
                tlas_builds:result.tlas_builds,tlas_instances:result.tlas_instances,
                fence_completed_value:result.fence_completed_value,diagnostic})
        }
        /// True only for an additive v2 GPU path with resident PBR resources.
        /// v1 and diagnostic sessions retain CPU display accumulation.
        /// This capability does NOT imply the consumer uses visual hosting.
        /// The consumer must provide a native HWND.
        pub fn composition_supported(&self)->bool {
            self.composition_attach.is_some() && self.composition_batch.is_some()
                && self.composition_detach.is_some()
        }
        /// Wry/Tauri production path: only a borrowed, process-local DComp visual.
        /// The session must have been opened on the same authoritative Document
        /// revision and must outlive this borrowed visual lease. Caller commits
        /// using Wry's owner after this call returns; the DXR plugin owns the
        /// swapchain content, never the UI target or a second WebView.
        pub fn composition_visual_supported(&self)->bool {
            self.composition_visual_attach.is_some() &&
                self.composition_batch.is_some() && self.composition_detach.is_some()
        }
        pub unsafe fn attach_composition_visual(&mut self,visual:*mut c_void)
            ->Result<(),String>{
            if visual.is_null(){return Err("RW_GPU_COMPOSITION_VISUAL_NULL".into());}
            if !self.composition_visual_supported(){
                return Err("RW_GPU_COMPOSITION_VISUAL_V4_UNAVAILABLE".into());
            }
            if self.composition_active {return Err("RW_GPU_COMPOSITION_ALREADY_ATTACHED".into());}
            let request=RawCompositionVisualAttachV4{
                size:std::mem::size_of::<RawCompositionVisualAttachV4>() as u32,
                abi_version:GPU_ABI_VERSION,session_id:self.token,
                visual_value:u64::try_from(visual as usize)
                    .map_err(|_|"RW_GPU_COMPOSITION_VISUAL_POINTER_OVERFLOW")?,
                width:self.width,height:self.height,flags:0,reserved:0,
            };
            let mut out=RawFrameResultV1::default();
            let call=self.composition_visual_attach
                .ok_or("RW_GPU_COMPOSITION_VISUAL_V4_UNAVAILABLE")?;
            let code=call(&request,&mut out);
            if code!=0||out.status!=0||
                out.size!=std::mem::size_of::<RawFrameResultV1>() as u32 ||
                out.abi_version!=GPU_ABI_VERSION ||
                out.width!=self.width || out.height!=self.height {
                return Err(format!("RW_GPU_COMPOSITION_VISUAL_ATTACH_FAILED[{code}]: {}",
                    diagnostic(&out.diagnostic_ascii)));
            }
            self.composition_active=true;
            Ok(())
        }
        /// HWND must be created and owned by this process; NEVER accept an
        /// arbitrary browser-provided numeric window handles as user input.
        pub fn attach_composition_window(&mut self,hwnd:usize)->Result<(),String>{
            if !self.composition_supported(){return Err("RW_GPU_COMPOSITION_V3_UNAVAILABLE".into());}
            if self.composition_active{return Err("RW_GPU_COMPOSITION_ALREADY_ATTACHED".into());}
            if hwnd==0{return Err("RW_GPU_COMPOSITION_HWND_INVALID".into());}
            let request=RawCompositionAttachV3{
                size:std::mem::size_of::<RawCompositionAttachV3>() as u32,
                abi_version:GPU_ABI_VERSION,session_id:self.token,
                hwnd_value:u64::try_from(hwnd).map_err(|_|"RW_GPU_COMPOSITION_HWND_OVERFLOW")?,
                width:self.width,height:self.height,flags:0,reserved:0,
            };
            let mut out=RawFrameResultV1::default();
            let call=self.composition_attach.ok_or("RW_GPU_COMPOSITION_V3_UNAVAILABLE")?;
            let code=unsafe{call(&request,&mut out)};
            if code!=0||out.status!=0||out.size!=std::mem::size_of::<RawFrameResultV1>() as u32||
                out.abi_version!=GPU_ABI_VERSION||out.width!=self.width||out.height!=self.height {
                return Err(format!("RW_GPU_COMPOSITION_ATTACH_FAILED[{code}]: {}",
                    diagnostic(&out.diagnostic_ascii)));
            }
            self.composition_active=true;
            Ok(())
        }
        pub fn render_composition_with_camera(&mut self,first:u32,count:u32,
            camera:&GpuCamera)->Result<GpuCompositionPresentReport,String>{
            if !self.composition_active{return Err("RW_GPU_COMPOSITION_TARGET_NOT_ATTACHED".into());}
            if !camera.valid()||count==0||count>4||first>=256||count>256-first {
                return Err("RW_GPU_COMPOSITION_REQUEST_INVALID".into());
            }
            let request=RawPersistentBatchRequestV2{
                size:std::mem::size_of::<RawPersistentBatchRequestV2>() as u32,
                abi_version:GPU_ABI_VERSION,session_id:self.token,
                first_sample_index:first,sample_count:count,
                camera_origin:camera.origin,camera_target:camera.target,
                camera_up:camera.up,projection:camera.projection,flags:0,
            };
            let mut out=RawFrameResultV1::default();
            let call=self.composition_batch.ok_or("RW_GPU_COMPOSITION_V3_UNAVAILABLE")?;
            let code=unsafe{call(&request,&mut out)};
            if code!=0||out.status!=0||out.size!=std::mem::size_of::<RawFrameResultV1>() as u32||
                out.abi_version!=GPU_ABI_VERSION || out.width!=self.width ||
                out.height!=self.height || out.bytes_written!=0 || out.fence_completed_value<1 {
                return Err(format!("RW_GPU_COMPOSITION_PRESENT_FAILED[{code}]: {}",
                    diagnostic(&out.diagnostic_ascii)));
            }
            Ok(GpuCompositionPresentReport{
                contract:"rw.kernel.gpu.d3d12-composition-present/0.1",
                width:self.width,height:self.height,samples:count,
                fence_completed_value:out.fence_completed_value,
                diagnostic:diagnostic(&out.diagnostic_ascii),
                gpu_dispatch_ms:hardware_dispatch_ms(&diagnostic(&out.diagnostic_ascii)),
                transferred_pixel_bytes:0,
            })
        }
        pub fn detach_composition(&mut self)->Result<(),String>{
            if !self.composition_active{return Ok(());}
            let call=self.composition_detach.ok_or("RW_GPU_COMPOSITION_V3_UNAVAILABLE")?;
            let code=unsafe{call(self.token)};
            if code!=0{return Err(format!("RW_GPU_COMPOSITION_DETACH_FAILED[{code}]"));}
            self.composition_active=false;
            Ok(())
        }
        pub fn gpu_hdr_enabled(&self)->bool {
            self.batch.is_some() && self.appearance_revision>0
        }
        /// Incremented only after the native DXR appearance ABI accepts a
        /// full PBR material/lighting update. Zero always means debug mode.
        pub fn appearance_revision(&self)->u64 {self.appearance_revision}
        /// Changes output resources only: the same resident BLAS/TLAS and
        /// material buffers remain valid. HDR history restarts at sample 0.
        pub fn resize_output(&mut self,width:u32,height:u32)->Result<(),String>{
            if width==self.width && height==self.height{return Ok(());}
            if width==0||height==0||width>2048||height>2048||
                u64::from(width)*u64::from(height)>2_073_600 {
                return Err("RW_GPU_OUTPUT_RESOLUTION_LIMIT".into());
            }
            let resize=self.resize.ok_or("RW_GPU_OUTPUT_RESIZE_V2_UNAVAILABLE")?;
            let req=RawPersistentOutputResizeV2{
                size:std::mem::size_of::<RawPersistentOutputResizeV2>() as u32,
                abi_version:GPU_ABI_VERSION,session_id:self.token,width,height,
            };
            let mut out=RawFrameResultV1::default();
            let code=unsafe{resize(&req,&mut out)};
            if code!=0||out.status!=0||out.width!=width||out.height!=height||
                out.abi_version!=GPU_ABI_VERSION||
                out.size!=std::mem::size_of::<RawFrameResultV1>() as u32 {
                return Err(format!("RW_GPU_OUTPUT_RESIZE_FAILED[{code}]: {}",
                    diagnostic(&out.diagnostic_ascii)));
            }
            self.width=width;self.height=height;
            Ok(())
        }
        pub fn render_batch_with_camera(&mut self,first:u32,count:u32,
            camera:&GpuCamera)->Result<GpuDebugFrame,String>{
            if !self.gpu_hdr_enabled(){return Err("RW_GPU_HDR_BATCH_UNSUPPORTED".into());}
            if !camera.valid()||count==0||count>4||first>=256||count>256-first {
                return Err("RW_GPU_HDR_BATCH_REQUEST_INVALID".into());
            }
            let request=RawPersistentBatchRequestV2{
                size:std::mem::size_of::<RawPersistentBatchRequestV2>() as u32,
                abi_version:GPU_ABI_VERSION,session_id:self.token,
                first_sample_index:first,sample_count:count,
                camera_origin:camera.origin,camera_target:camera.target,
                camera_up:camera.up,projection:camera.projection,flags:0,
            };
            let length=usize::try_from(u64::from(self.width)*u64::from(self.height)*4)
                .map_err(|_|"RW_GPU_FRAME_SIZE_OVERFLOW")?;
            let mut pixels=vec![0u8;length];
            let mut result=RawFrameResultV1::default();
            let call=self.batch.ok_or("RW_GPU_HDR_BATCH_UNSUPPORTED")?;
            let code=unsafe{call(&request,&mut result,pixels.as_mut_ptr(),pixels.len() as u64)};
            if result.size!=std::mem::size_of::<RawFrameResultV1>() as u32||
                result.abi_version!=GPU_ABI_VERSION {
                return Err("RW_GPU_HDR_BATCH_ABI_MISMATCH".into());
            }
            let detail=diagnostic(&result.diagnostic_ascii);
            if code!=0||result.status!=0 {
                return Err(format!("RW_GPU_HDR_BATCH_FAILED[{code}]: {detail}"));
            }
            if result.width!=self.width||result.height!=self.height||
                usize::try_from(result.bytes_written).ok()!=Some(length)||result.fence_completed_value<1 {
                return Err("RW_GPU_HDR_BATCH_RESULT_INVALID".into());
            }
            Ok(GpuDebugFrame{contract:"rw.kernel.gpu.debug-frame/1",
                backend_id:self.backend_id.clone(),document_revision:self.scene_revision,
                width:self.width,height:self.height,samples:count,
                fence_completed_value:result.fence_completed_value,
                diagnostic:detail,rgba8:pixels})
        }
        pub fn render_sample(&mut self,index:u32)->Result<GpuDebugFrame,String>{
            let camera=self.camera();
            self.render_sample_with_camera(index,&camera)
        }
        /// A camera change is frame-only: no BLAS or TLAS work is performed.
        pub fn render_sample_with_camera(&mut self,index:u32,
            camera:&GpuCamera)->Result<GpuDebugFrame,String>{
            if !camera.valid(){return Err("RW_GPU_CAMERA_INVALID".into());}
            if index>=256 {return Err("RW_GPU_SAMPLE_BUDGET_INVALID".into());}
            let request=RawPersistentSampleRequestV1{
                size:std::mem::size_of::<RawPersistentSampleRequestV1>() as u32,
                abi_version:GPU_ABI_VERSION,session_id:self.token,
                sample_index:index,reserved:0,camera_origin:camera.origin,
                camera_target:camera.target,camera_up:camera.up,reserved2:camera.projection,
            };
            let length=usize::try_from(u64::from(self.width)*u64::from(self.height)*4)
                .map_err(|_|"RW_GPU_FRAME_SIZE_OVERFLOW")?;
            let mut pixels=vec![0u8;length];
            let mut result=RawFrameResultV1::default();
            let code=unsafe{(self.sample)(&request,&mut result,pixels.as_mut_ptr(),pixels.len() as u64)};
            if result.size!=std::mem::size_of::<RawFrameResultV1>() as u32||
                result.abi_version!=GPU_ABI_VERSION {
                return Err("RW_GPU_N1_2C_SAMPLE_ABI_MISMATCH".into());
            }
            let detail=diagnostic(&result.diagnostic_ascii);
            if code!=0||result.status!=0 {
                return Err(format!("RW_GPU_PERSISTENT_SAMPLE_FAILED[{code}]: {detail}"));
            }
            if result.width!=self.width||result.height!=self.height||
                usize::try_from(result.bytes_written).ok()!=Some(length)||result.fence_completed_value<1 {
                return Err("RW_GPU_N1_2C_SAMPLE_RESULT_INCOMPLETE".into());
            }
            Ok(GpuDebugFrame{contract:"rw.kernel.gpu.debug-frame/1",backend_id:self.backend_id.clone(),
                document_revision:self.scene_revision,width:self.width,height:self.height,
                samples:1,fence_completed_value:result.fence_completed_value,
                diagnostic:detail,rgba8:pixels})
        }
        pub fn blas_built(&self)->u32{self.blas_built}
        pub fn scene_builds(&self)->u32{self.scene_builds}
        pub fn tlas_builds(&self)->u32{self.tlas_builds}
    }
    impl Drop for PersistentGpuScene {
        fn drop(&mut self){
            if self.composition_active {
                if let Some(detach)=self.composition_detach {unsafe{detach(self.token);}}
            }
            unsafe{(self.close)(self.token);}
        }
    }
}
#[cfg(windows)]
pub use persistent_windows::PersistentGpuScene;
#[cfg(not(windows))]
pub struct PersistentGpuScene;
#[cfg(not(windows))]
impl PersistentGpuScene {
    pub fn composition_supported(&self)->bool{false}
    pub fn composition_visual_supported(&self)->bool{false}
    pub unsafe fn attach_composition_visual(&mut self,_visual:*mut std::ffi::c_void)
        ->Result<(),String>{Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())}
    pub fn attach_composition_window(&mut self,_hwnd:usize)->Result<(),String>{
        Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())
    }
    pub fn render_composition_with_camera(&mut self,_first:u32,_count:u32,
        _camera:&GpuCamera)->Result<GpuCompositionPresentReport,String>{
        Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())
    }
    pub fn detach_composition(&mut self)->Result<(),String>{
        Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())
    }
    pub fn gpu_hdr_enabled(&self)->bool{false}
    pub fn appearance_revision(&self)->u64{0}
    pub fn resize_output(&mut self,_width:u32,_height:u32)->Result<(),String>{
        Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())
    }
    pub fn render_batch_with_camera(&mut self,_first:u32,_count:u32,
        _camera:&GpuCamera)->Result<GpuDebugFrame,String>{
        Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())
    }
    pub fn set_appearance(&mut self,_scene:&NativeRenderScene,
        _appearance:&rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance)->Result<(),String>{
        Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())
    }
    pub fn render_sample(&mut self,_index:u32)->Result<GpuDebugFrame,String>{
        Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())
    }
    pub fn render_sample_with_camera(&mut self,_index:u32,_camera:&GpuCamera)
        ->Result<GpuDebugFrame,String>{Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())}
    pub fn update_instances(&mut self,_updates:&[GpuInstanceTransform],_revision:u64)
        ->Result<GpuIncrementalUpdateReport,String>{Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())}
    pub fn blas_built(&self)->u32{0}
    pub fn scene_builds(&self)->u32{0}
    pub fn tlas_builds(&self)->u32{0}
}
impl GpuModuleRegistry {
    pub fn open_persistent_scene(&self,id:&str,scene:&NativeRenderScene,
        width:u32,height:u32)->Result<PersistentGpuScene,String>{
        if width==0||height==0||width>2048||height>2048 ||
            u64::from(width)*u64::from(height)>2_073_600 {
            return Err("RW_GPU_PERSISTENT_DIMENSIONS_INVALID".into());
        }
        let filename=self.plugin_file(id).ok_or("RW_GPU_BACKEND_UNKNOWN")?;
        // N1.2c currently implemented by DXR, future OptiX may implement
        // exactly the same exports without changing the kernel or host.
        #[cfg(windows)]
        {PersistentGpuScene::open(&self.plugin_directory().join(filename),id,scene,width,height)}
        #[cfg(not(windows))]
        {let _=(filename,scene);Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())}
    }
}
#[cfg(test)]
mod persistent_contract_tests {
    use super::*;
    #[test]fn persistent_fixed_width_abi_matches_cpp() {
        assert_eq!(std::mem::size_of::<RawPersistentSceneResultV1>(),320);
        assert_eq!(std::mem::size_of::<RawPersistentSampleRequestV1>(),64);
        assert_eq!(std::mem::size_of::<RawCompositionVisualAttachV4>(),40);
    }
}

// N1.3a hardware diagnostic - no mutation of the editor document. The caller
// can visually compare fixed camera -> moved instance -> camera-only move.
// A production host can use the same open/update/render/close GPU API directly.
#[cfg(windows)]
impl GpuModuleRegistry {
    pub fn test_incremental_scene(&self,id:&str,scene:&NativeRenderScene,
        width:u32,height:u32)->Result<GpuIncrementalDiagnostic,String>{
        let mut gpu=self.open_persistent_scene(id,scene,width,height)?;
        let camera=gpu.camera();
        let before=gpu.render_sample(0)?;
        let mut instances=gpu.instance_transforms();
        if instances.is_empty(){return Err("RW_GPU_INCREMENTAL_SCENE_EMPTY".into());}
        let span=(camera.origin[1]-camera.target[1]).abs().max(1.0);
        // Move one instance sideways by a visible scene-relative displacement;
        // this is a GPU diagnostic, NOT an authored document transform.
        instances[0].world_transform[12]+=span*0.32;
        let update=gpu.update_instances(&instances,1)?;
        let after_transform=gpu.render_sample(0)?;
        let mut next_camera=camera;
        next_camera.origin[0]+=span*0.18;
        let after_camera=gpu.render_sample_with_camera(0,&next_camera)?;
        let camera_only_tlas_builds=gpu.tlas_builds();
        if camera_only_tlas_builds!=update.tlas_builds {
            return Err("RW_GPU_CAMERA_CHANGE_REBUILT_TLAS".into());
        }
        let pixel_delta=|a:&GpuDebugFrame,b:&GpuDebugFrame|->u32{
            a.rgba8.chunks_exact(4).zip(b.rgba8.chunks_exact(4))
                .filter(|(p,q)|p[..3]!=q[..3]).count() as u32
        };
        let transform_changed_pixels=pixel_delta(&before,&after_transform);
        let camera_changed_pixels=pixel_delta(&after_transform,&after_camera);
        if transform_changed_pixels==0||camera_changed_pixels==0 {
            return Err("RW_GPU_INCREMENTAL_VISUAL_CHANGE_NOT_OBSERVED".into());
        }
        Ok(GpuIncrementalDiagnostic{contract:"rw.kernel.gpu.incremental/1",
            backend_id:id.into(),document_revision:scene.document_revision,
            scene_builds:gpu.scene_builds(),blas_built:gpu.blas_built(),
            update,camera_only_tlas_builds,transform_changed_pixels,
            camera_changed_pixels,before,after_transform,after_camera})
    }
}
#[cfg(not(windows))]
impl GpuModuleRegistry {
    pub fn test_incremental_scene(&self,_id:&str,_scene:&NativeRenderScene,
        _width:u32,_height:u32)->Result<GpuIncrementalDiagnostic,String>{
        Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())
    }
}
#[cfg(test)]
mod incremental_abi_tests {
    use super::*;
    #[test] fn incremental_abi_sizes_match_cpp(){
        assert_eq!(std::mem::size_of::<RawUpdateInstancesRequestV1>(),40);
        assert_eq!(std::mem::size_of::<RawUpdateInstancesResultV1>(),296);
    }
    #[test] fn camera_must_be_finite_and_non_degenerate(){
        let good=GpuCamera{origin:[3.0,1.0,2.0],target:[0.0;3],up:[0.0,0.0,1.0],projection:0};
        assert!(good.valid());
        let bad=GpuCamera{origin:[0.0;3],target:[0.0;3],up:[0.0,0.0,1.0],projection:0};
        assert!(!bad.valid());
    }
}
