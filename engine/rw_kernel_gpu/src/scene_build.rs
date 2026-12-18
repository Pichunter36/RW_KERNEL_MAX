//! N1.1 hardware scene-build API. Does not depend on a GUI, Tauri, or DXR SDK.
//! The standalone DXR plugin borrows validated RW mesh arrays synchronously,
//! uploads them to GPU-local buffers and returns only after its fence completes.
//! Rendering capability is deliberately NOT enabled by an acceleration build.
use crate::{GpuModuleRegistry,make_scene_plan};
use rw_render_contracts::legacy_gpu_scene::NativeRenderScene;
use serde::Serialize;

#[repr(C)]
#[derive(Clone,Copy)]
struct RawMeshV1 {
    geometry_key:u64,
    positions_xyz:*const f32,
    vertex_count:u32,
    indices:*const u32,
    index_count:u32,
}
#[repr(C)]
#[derive(Clone,Copy)]
pub(crate) struct RawInstanceV1 {
    pub(crate) geometry_key:u64,
    pub(crate) transform_3x4:[f32;12],
    pub(crate) instance_id:u32,
    pub(crate) flags:u32,
}
#[repr(C)]
pub(crate) struct RawBuildRequestV1 {
    size:u32,
    abi_version:u32,
    pub(crate) scene_revision:u64,
    mesh_count:u32,
    instance_count:u32,
    meshes:*const RawMeshV1,
    instances:*const RawInstanceV1,
    max_gpu_bytes:u64,
}
#[repr(C)]
struct RawBuildResultV1 {
    size:u32,
    abi_version:u32,
    status:i32,
    blas_built:u32,
    tlas_instances:u32,
    reserved:u32,
    allocated_gpu_bytes:u64,
    uploaded_geometry_bytes:u64,
    fence_completed_value:u64,
    diagnostic_ascii:[u8;256],
}
impl Default for RawBuildResultV1 {
    fn default()->Self{Self{size:std::mem::size_of::<Self>() as u32,abi_version:1,
        status:-1,blas_built:0,tlas_instances:0,reserved:0,allocated_gpu_bytes:0,
        uploaded_geometry_bytes:0,fence_completed_value:0,diagnostic_ascii:[0;256]}}
}
fn diagnostic(bytes:&[u8;256])->String{
    let count=bytes.iter().position(|&b|b==0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..count]).into_owned()
}

/// A completed GPU build, not a ray-traced frame. Native resources are released
/// after the diagnostic fence; N1.2 introduces a persistent render session.
#[derive(Debug,Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub struct GpuBuildReport {
    pub contract:&'static str,
    pub backend_id:String,
    pub document_revision:u64,
    pub unique_blas:u32,
    pub tlas_instances:u32,
    pub allocated_gpu_bytes:u64,
    pub uploaded_geometry_bytes:u64,
    pub fence_completed_value:u64,
    pub hardware_upload_complete:bool,
    pub pipeline_ready:bool,
    pub diagnostic:String,
}

pub fn checked_scene_abi(scene:&NativeRenderScene)->Result<GpuSceneBuffers<'_>,String>{
    let plan=make_scene_plan(scene)?;
    if plan.blas.is_empty()||plan.tlas.is_empty() {return Err("RW_GPU_SCENE_EMPTY".into());}
    if plan.blas.len()>1024||plan.tlas.len()>8192 {
        return Err("RW_GPU_N1_SCENE_BUDGET".into());
    }
    let mut meshes=Vec::with_capacity(scene.meshes.len());
    for mesh in &scene.meshes {
        let vertex_count=u32::try_from(mesh.vertices.len()).map_err(|_|"RW_GPU_VERTEX_COUNT_OVERFLOW")?;
        let index_count=u32::try_from(mesh.indices.len()).map_err(|_|"RW_GPU_INDEX_COUNT_OVERFLOW")?;
        // Rust [f32;3] is a densely laid-out fixed-size array, ABI-compatible
        // with float xyz[3] for the duration of this borrowed synchronous call.
        meshes.push(RawMeshV1{geometry_key:mesh.geometry_key,
            positions_xyz:mesh.vertices.as_ptr().cast::<f32>(),vertex_count,
            indices:mesh.indices.as_ptr(),index_count});
    }
    let instances=plan.tlas.iter().map(|instance|{
        let m=&instance.instance_transform;
        RawInstanceV1{geometry_key:instance.geometry_key,
            transform_3x4:[m[0][0],m[0][1],m[0][2],m[0][3],
                m[1][0],m[1][1],m[1][2],m[1][3],
                m[2][0],m[2][1],m[2][2],m[2][3]],
            instance_id:instance.instance_id,flags:0}
    }).collect();
    Ok(GpuSceneBuffers{meshes,instances,document_revision:scene.document_revision,
        _scene:scene})
}

pub struct GpuSceneBuffers<'a>{
    meshes:Vec<RawMeshV1>,
    instances:Vec<RawInstanceV1>,
    document_revision:u64,
    // Borrow ensures no input geometry can be freed while the plugin reads it.
    _scene:&'a NativeRenderScene,
}
impl GpuSceneBuffers<'_>{
    // Copy the stable native InstanceID -> GeometryKey topology at Open. GPU
    // update operations borrow only transforms; original Mesh data never recur.
    pub(crate) fn instance_topology(&self)->Vec<(u32,u64,[f32;12])>{
        self.instances.iter().map(|instance|
            (instance.instance_id,instance.geometry_key,instance.transform_3x4)).collect()
    }
    pub(crate) fn request(&self)->RawBuildRequestV1{
        RawBuildRequestV1{size:std::mem::size_of::<RawBuildRequestV1>() as u32,
            abi_version:crate::GPU_ABI_VERSION,scene_revision:self.document_revision,
            mesh_count:self.meshes.len() as u32,instance_count:self.instances.len() as u32,
            meshes:self.meshes.as_ptr(),instances:self.instances.as_ptr(),
            max_gpu_bytes:1024*1024*1024}
    }
}

impl GpuModuleRegistry {
    /// Explicit diagnostic operation; does not alter backend selection.
    /// Reusable by any game/tool host. No geometry traverses WebView2.
    pub fn build_hardware_scene(&self,backend_id:&str,scene:&NativeRenderScene)
        ->Result<GpuBuildReport,String>{
        // Only plugins known to the registry are callable. Never load user
        // supplied paths or a DLL under the current working directory.
        let filename=self.plugin_file(backend_id)
            .ok_or("RW_GPU_BACKEND_UNKNOWN")?;
        let source=checked_scene_abi(scene)?;
        build_plugin_scene(&self.plugin_directory().join(filename),backend_id,&source)
    }
}

#[cfg(not(windows))]
fn build_plugin_scene(_path:&std::path::Path,_id:&str,_scene:&GpuSceneBuffers<'_>)
    ->Result<GpuBuildReport,String>{Err("RW_GPU_WINDOWS_BACKEND_REQUIRED".into())}

#[cfg(windows)]
fn build_plugin_scene(path:&std::path::Path,id:&str,scene:&GpuSceneBuffers<'_>)
    ->Result<GpuBuildReport,String>{
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    if !path.is_absolute(){return Err("RW_GPU_PLUGIN_PATH_NOT_ABSOLUTE".into());}
    #[link(name="kernel32")]
    extern "system"{
        fn LoadLibraryW(filename:*const u16)->*mut c_void;
        fn GetProcAddress(module:*mut c_void,name:*const u8)->*mut c_void;
    }
    struct Library(*mut c_void);
    impl Drop for Library{fn drop(&mut self){
        #[link(name="kernel32")]
        extern "system"{fn FreeLibrary(module:*mut c_void)->i32;}
        unsafe{FreeLibrary(self.0);}
    }}
    if !path.is_file(){return Err(format!("RW_GPU_DXR_MODULE_NOT_INSTALLED: {}",path.display()));}
    let wide:Vec<u16>=path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let handle=unsafe{LoadLibraryW(wide.as_ptr())};
    if handle.is_null(){
        let code=std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        return Err(format!("RW_GPU_DXR_MODULE_LOAD_FAILED_WIN32_{code}: {}",path.display()));
    }
    let _library=Library(handle);
    type VersionFn=unsafe extern "C" fn()->u32;
    type BuildFn=unsafe extern "C" fn(*const RawBuildRequestV1,*mut RawBuildResultV1)->i32;
    let version_ptr=unsafe{GetProcAddress(handle,b"rw_gpu_backend_abi_version\0".as_ptr())};
    let build_ptr=unsafe{GetProcAddress(handle,b"rw_gpu_backend_build_scene_v1\0".as_ptr())};
    if version_ptr.is_null()||build_ptr.is_null(){return Err("RW_GPU_N1_BUILD_EXPORT_MISSING".into());}
    let version:VersionFn=unsafe{std::mem::transmute(version_ptr)};
    if unsafe{version()}!=crate::GPU_ABI_VERSION{return Err("RW_GPU_ABI_VERSION_MISMATCH".into());}
    let build:BuildFn=unsafe{std::mem::transmute(build_ptr)};
    let request=scene.request();
    let mut result=RawBuildResultV1::default();
    let code=unsafe{build(&request,&mut result)};
    if result.size!=std::mem::size_of::<RawBuildResultV1>() as u32||
        result.abi_version!=crate::GPU_ABI_VERSION{return Err("RW_GPU_BUILD_ABI_MISMATCH".into());}
    let diagnostic=diagnostic(&result.diagnostic_ascii);
    if code!=0||result.status!=0||result.fence_completed_value<1{
        return Err(format!("RW_GPU_BUILD_FAILED[{code}]: {diagnostic}"));
    }
    if result.blas_built!=request.mesh_count||result.tlas_instances!=request.instance_count{
        return Err("RW_GPU_BUILD_COUNT_MISMATCH".into());
    }
    Ok(GpuBuildReport{contract:"rw.kernel.gpu.build/1",backend_id:id.into(),
        document_revision:scene.document_revision,unique_blas:result.blas_built,
        tlas_instances:result.tlas_instances,allocated_gpu_bytes:result.allocated_gpu_bytes,
        uploaded_geometry_bytes:result.uploaded_geometry_bytes,
        fence_completed_value:result.fence_completed_value,
        hardware_upload_complete:true,pipeline_ready:false,diagnostic})
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn abi_size_matches_native_header(){
        assert_eq!(std::mem::size_of::<RawMeshV1>(),40);
        assert_eq!(std::mem::size_of::<RawInstanceV1>(),64);
        assert_eq!(std::mem::size_of::<RawBuildRequestV1>(),48);
        assert_eq!(std::mem::size_of::<RawBuildResultV1>(),304);
    }
    #[test]fn empty_scene_cannot_reach_hardware(){
        let scene=NativeRenderScene{document_revision:1,meshes:vec![],instances:vec![],
            issues:vec![],geometry_bytes:0,triangle_count:0};
        assert!(checked_scene_abi(&scene).is_err());
    }
    #[test]fn shared_mesh_and_world_transform_stay_separate(){
        use rw_render_contracts::legacy_gpu_scene::{NativeRenderMesh,NativeRenderInstance};
        let triangle=NativeRenderMesh{geometry_key:42,
            vertices:vec![[0.0,0.0,0.0],[1.0,0.0,0.0],[0.0,1.0,0.0]],
            indices:vec![0,1,2]};
        let make_instance=|id:&str,x:f32|NativeRenderInstance{
            object_id:id.into(),geometry_key:42,geometry_revision:7,
            world_transform:[1.0,0.0,0.0,0.0,0.0,1.0,0.0,0.0,0.0,0.0,1.0,0.0,x,0.0,0.0,1.0],
            display_color:[0.5,0.5,0.5]};
        let scene=NativeRenderScene{document_revision:11,meshes:vec![triangle],
            instances:vec![make_instance("a",0.0),make_instance("b",10.0)],
            issues:vec![],geometry_bytes:48,triangle_count:1};
        let buffers=checked_scene_abi(&scene).expect("valid shared-mesh instance scene");
        assert_eq!(buffers.meshes.len(),1);
        assert_eq!(buffers.instances.len(),2);
        assert_eq!(buffers.instances[0].transform_3x4[3],0.0);
        assert_eq!(buffers.instances[1].transform_3x4[3],10.0);
        assert_eq!(buffers.request().mesh_count,1);
        assert_eq!(buffers.request().instance_count,2);
    }
}
