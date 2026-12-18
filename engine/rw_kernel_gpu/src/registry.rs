//! GPU backend registry. The editor never imports DXR/OptiX SDK symbols.
use crate::module_abi::{GpuProbeV1, GPU_ABI_VERSION, GPU_CAP_DEVICE, GPU_CAP_DXR, GPU_CAP_OPTIX, GPU_CAP_BLAS_TLAS, GPU_CAP_RENDER_FRAME};
use rw_render_contracts::legacy_gpu_scene::{NativeRenderScene, NativeRenderAppearance};
use serde::Serialize;
use std::{collections::BTreeSet, path::{Path, PathBuf}};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all="camelCase")]
pub struct GpuBackendInfo {
    pub id: String,
    pub label: String,
    pub module_loaded: bool,
    pub adapter_name: Option<String>,
    pub adapter_luid: Option<String>,
    pub vram_bytes: u64,
    pub dxr_tier: u32,
    pub hardware_rt_supported: bool,
    pub pipeline_ready: bool,
    pub diagnostic: String,
}
impl GpuBackendInfo {
    fn unavailable(id:&str, label:&str, reason:&str)->Self{
        Self{id:id.into(),label:label.into(),module_loaded:false,adapter_name:None,
            adapter_luid:None,vram_bytes:0,dxr_tier:0,hardware_rt_supported:false,
            pipeline_ready:false,diagnostic:reason.into()}
    }
}

#[derive(Debug, Clone)]
pub struct BlasPlan {
    pub geometry_key: u64,
    pub vertex_count: usize,
    pub index_count: usize,
    pub vertex_bytes: usize,
    pub index_bytes: usize,
}
#[derive(Debug, Clone)]
pub struct TlasPlan {
    pub object_id: String,
    pub instance_id: u32,
    pub geometry_key: u64,
    pub instance_transform: [[f32;4];3],
}
#[derive(Debug, Clone)]
pub struct GpuScenePlan {
    pub document_revision: u64,
    pub blas: Vec<BlasPlan>,
    pub tlas: Vec<TlasPlan>,
    pub payload_bytes: usize,
}
/// DXR-only transform conversion lives in this crate, never in RW_KERNEL.
pub fn dxr_instance_transform(world:&[f32;16])->Result<[[f32;4];3],String>{
    if !world.iter().all(|v|v.is_finite())||world[3].abs()>1e-6
       ||world[7].abs()>1e-6||world[11].abs()>1e-6
       ||(world[15]-1.).abs()>1e-6 {return Err("RW_GPU_TRANSFORM_INVALID".into());}
    Ok([[world[0],world[4],world[8],world[12]],
        [world[1],world[5],world[9],world[13]],
        [world[2],world[6],world[10],world[14]]])
}
/// CPU-only hardware upload plan, suitable for BLAS/TLAS allocations. No
/// GPU operation occurs here, and the plan never mutates the Kernel snapshot.
pub fn make_scene_plan(scene:&NativeRenderScene)->Result<GpuScenePlan,String>{
    let mut keys=BTreeSet::new();let mut blas=Vec::new();let mut bytes=0usize;
    for mesh in &scene.meshes {
        if !keys.insert(mesh.geometry_key)||mesh.vertices.is_empty()||mesh.indices.is_empty()
            ||mesh.indices.len()%3!=0||mesh.indices.iter().any(|&i|i as usize>=mesh.vertices.len())
            ||mesh.vertices.iter().flatten().any(|v|!v.is_finite()) {
            return Err("RW_GPU_INVALID_MESH".into());
        }
        let vertex_bytes=mesh.vertices.len().checked_mul(12).ok_or("RW_GPU_MEMORY_OVERFLOW")?;
        let index_bytes=mesh.indices.len().checked_mul(4).ok_or("RW_GPU_MEMORY_OVERFLOW")?;
        bytes=bytes.checked_add(vertex_bytes).and_then(|v|v.checked_add(index_bytes))
            .ok_or("RW_GPU_MEMORY_OVERFLOW")?;
        blas.push(BlasPlan{geometry_key:mesh.geometry_key,vertex_count:mesh.vertices.len(),
            index_count:mesh.indices.len(),vertex_bytes,index_bytes});
    }
    if bytes>rw_render_contracts::legacy_gpu_scene::MAX_SCENE_GEOMETRY_BYTES{return Err("RW_GPU_MEMORY_BUDGET".into());}
    let mut tlas=Vec::new();let mut instance_uids=BTreeSet::new();
    for (i,instance) in scene.instances.iter().enumerate(){
        if !keys.contains(&instance.geometry_key)||!instance_uids.insert(instance.object_id.as_str())
            ||i>=0x00ff_ffff {return Err("RW_GPU_INVALID_INSTANCE".into());}
        tlas.push(TlasPlan{object_id:instance.object_id.clone(),instance_id:i as u32,
            geometry_key:instance.geometry_key,
            instance_transform:dxr_instance_transform(&instance.world_transform)?});
    }
    Ok(GpuScenePlan{document_revision:scene.document_revision,blas,tlas,payload_bytes:bytes})
}

/// Registry holds plugin descriptors, not SDK clients. Probe is lazy and does
/// not crash an editor/game when the module or GPU is unavailable.
pub struct GpuModuleRegistry {
    directory: PathBuf,
    preferred: String,
    plugins: Vec<(String, String, String)>,
}
impl GpuModuleRegistry {
    pub fn new(directory:PathBuf)->Self{
        Self{directory,preferred:"webgl2".into(),plugins:vec![
            ("dxr".into(),"DirectX 12 DXR".into(),"rw_kernel_gpu_dxr.dll".into()),
            ("optix".into(),"NVIDIA OptiX".into(),"rw_kernel_gpu_optix.dll".into()),
        ]}
    }
    /// Reusable by external game/editor hosts: register backend packages
    /// without changes to RW_KERNEL or the consumer's UI.
    pub fn register_plugin(&mut self,id:&str,label:&str,filename:&str)->Result<(),String>{
        if id.is_empty()||!id.bytes().all(|c|c.is_ascii_lowercase()||c==b'-'||c.is_ascii_digit())
            ||label.is_empty()||!filename.starts_with("rw_kernel_gpu_")||filename.contains("..")
            ||!filename.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'||c==b'-'||c==b'.')
            ||!filename.ends_with(".dll")||self.plugins.iter().any(|p|p.0==id){
            return Err("RW_GPU_PLUGIN_DESCRIPTOR_INVALID".into());
        }
        self.plugins.push((id.into(),label.into(),filename.into()));Ok(())
    }
    pub fn from_executable()->Self{
        let dir=std::env::current_exe().ok().and_then(|p|p.parent().map(|p|p.to_path_buf()))
            .unwrap_or_default();
        Self::new(dir)
    }
    pub fn preferred(&self)->&str{&self.preferred}
    // The backend builder lives in a separate, SDK-agnostic module.
    pub(crate) fn plugin_file(&self,id:&str)->Option<&str>{
        self.plugins.iter().find(|item|item.0==id).map(|item|item.2.as_str())
    }
    pub(crate) fn plugin_directory(&self)->&Path{&self.directory}
    pub fn probe_all(&self)->Vec<GpuBackendInfo>{
        self.plugins.iter().map(|(id,label,file)|
            probe_plugin(&self.directory.join(file),id,label)).collect()
    }
    /// A backend can be selected only after it actually provides an image
    /// pipeline; a mere DXR-tier capability probe does NOT enable rendering.
    pub fn select(&mut self,id:&str)->Result<(),String>{
        if id=="webgl2" {self.preferred=id.into();return Ok(());}
        let state=self.probe_all().into_iter().find(|s|s.id==id)
            .ok_or("RW_GPU_BACKEND_UNKNOWN")?;
        if !state.pipeline_ready {return Err(format!("RW_GPU_BACKEND_NOT_READY: {}",state.diagnostic));}
        self.preferred=id.into();Ok(())
    }
    pub fn prepare_scene(&self,scene:&NativeRenderScene,
        appearance:&NativeRenderAppearance)->Result<GpuScenePlan,String>{
        appearance.validate(scene)?;appearance.reject_assigned_optics()?;
        make_scene_plan(scene)
    }
}

#[cfg(not(windows))]
fn probe_plugin(_path:&Path,id:&str,label:&str)->GpuBackendInfo{
    GpuBackendInfo::unavailable(id,label,"RW_GPU_WINDOWS_BACKEND_REQUIRED")
}

#[cfg(windows)]
fn probe_plugin(path:&Path,id:&str,label:&str)->GpuBackendInfo{
    if !path.is_absolute() {
        return GpuBackendInfo::unavailable(id,label,"RW_GPU_PLUGIN_PATH_NOT_ABSOLUTE");
    }
    use std::os::windows::ffi::OsStrExt;
    use std::ffi::c_void;
    #[link(name="kernel32")]
    extern "system" {
        fn LoadLibraryW(filename:*const u16)->*mut c_void;
        fn GetProcAddress(module:*mut c_void,name:*const u8)->*mut c_void;
    }
    if !path.is_file(){
        return GpuBackendInfo::unavailable(id,label,
            &format!("RW_GPU_MODULE_NOT_INSTALLED: {}",path.display()));
    }
    let wide:Vec<u16>=path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let handle=unsafe{LoadLibraryW(wide.as_ptr())};
    if handle.is_null(){
        let code=std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        return GpuBackendInfo::unavailable(id,label,
            &format!("RW_GPU_MODULE_LOAD_FAILED_WIN32_{code}: {}",path.display()));
    }
    struct Library(*mut c_void);
    impl Drop for Library {fn drop(&mut self){
        #[link(name="kernel32")]extern "system" {fn FreeLibrary(module:*mut c_void)->i32;}
        unsafe{FreeLibrary(self.0);}
    }}
    let _library=Library(handle);
    type VersionFn=unsafe extern "C" fn()->u32;
    type ProbeFn=unsafe extern "C" fn(*mut GpuProbeV1)->i32;
    let version_ptr=unsafe{GetProcAddress(handle,b"rw_gpu_backend_abi_version\0".as_ptr())};
    let probe_ptr=unsafe{GetProcAddress(handle,b"rw_gpu_backend_probe_v1\0".as_ptr())};
    if version_ptr.is_null()||probe_ptr.is_null(){
        return GpuBackendInfo::unavailable(id,label,"RW_GPU_ABI_EXPORT_MISSING");
    }
    let version:VersionFn=unsafe{std::mem::transmute(version_ptr)};
    let probe:ProbeFn=unsafe{std::mem::transmute(probe_ptr)};
    if unsafe{version()}!=GPU_ABI_VERSION {
        return GpuBackendInfo::unavailable(id,label,"RW_GPU_ABI_VERSION_MISMATCH");
    }
    let mut result=GpuProbeV1::default();
    let ok=unsafe{probe(&mut result)};
    if ok!=0||result.abi_version!=GPU_ABI_VERSION||result.size!=std::mem::size_of::<GpuProbeV1>() as u32 {
        return GpuBackendInfo::unavailable(id,label,"RW_GPU_PROBE_FAILED");
    }
    let supported=result.capability_flags&GPU_CAP_DEVICE!=0
        &&((result.capability_flags&GPU_CAP_DXR!=0&&result.dxr_tier>=10)
            ||result.capability_flags&GPU_CAP_OPTIX!=0);
    let ready=supported&&(result.capability_flags&(GPU_CAP_BLAS_TLAS|GPU_CAP_RENDER_FRAME))
        ==(GPU_CAP_BLAS_TLAS|GPU_CAP_RENDER_FRAME);
    GpuBackendInfo{id:id.into(),label:label.into(),module_loaded:true,
        adapter_name:if result.adapter_name().is_empty(){None}else{Some(result.adapter_name())},
        adapter_luid:Some(format!("{:08x}:{:08x}",result.adapter_luid_high as u32,result.adapter_luid_low)),
        vram_bytes:result.dedicated_video_memory,dxr_tier:result.dxr_tier,
        hardware_rt_supported:supported,
        // N1 probe does not advertise upload/dispatch. Future plugins must
        // explicitly assert both flags after implementing and validating them.
        pipeline_ready:ready,diagnostic:result.diagnostic()}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn dxr_transform_is_backend_specific(){
        let world=[2.,0.,0.,0.,0.,3.,0.,0.,0.,0.,4.,0.,7.,8.,9.,1.];
        assert_eq!(dxr_instance_transform(&world).unwrap(),
            [[2.,0.,0.,7.],[0.,3.,0.,8.],[0.,0.,4.,9.]]);
    }
    #[test]fn no_unsupported_backend_can_be_selected(){
        let mut registry=GpuModuleRegistry::new(PathBuf::new());
        assert!(registry.select("dxr").is_err());
        assert!(registry.select("optix").is_err());
        assert_eq!(registry.preferred(),"webgl2");
        registry.select("webgl2").unwrap();
    }
    #[test]fn scene_plan_rejects_orphan_instances(){
        let mut scene=NativeRenderScene{document_revision:1,meshes:vec![],instances:vec![],
            issues:vec![],geometry_bytes:0,triangle_count:0};
        scene.instances.push(rw_render_contracts::legacy_gpu_scene::NativeRenderInstance{
            object_id:"one".into(),geometry_key:9,geometry_revision:1,
            world_transform:[1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.],
            display_color:[0.5,0.5,0.5]});
        assert_eq!(make_scene_plan(&scene).unwrap_err(),"RW_GPU_INVALID_INSTANCE");
    }
}
