//! Explicit Windows QA loader. Never part of production discovery or a fallback.
use rw_kernel_gpu::compiled_texture_ffi::ArtifactStageFn;
use std::{ffi::c_void,os::windows::ffi::OsStrExt,path::PathBuf};
#[link(name="kernel32")]
extern "system"{fn LoadLibraryExW(name:*const u16,file:*mut c_void,flags:u32)->*mut c_void;fn GetProcAddress(module:*mut c_void,name:*const u8)->*mut c_void;fn FreeLibrary(module:*mut c_void)->i32;}
struct Module(*mut c_void);
impl Drop for Module{fn drop(&mut self){unsafe{FreeLibrary(self.0);}}}
#[repr(C)]struct Info{size:u32,abi:u32,session:u64,status:i32,capabilities:u32,diagnostic:[u8;128]}
type Open=unsafe extern "C" fn(*const u16,*mut Info)->i32;
type Close=unsafe extern "C" fn(u64)->i32;
type Abi=unsafe extern "C" fn()->u32;
pub struct Session{_module:Module,pub id:u64,pub upload:ArtifactStageFn,close:Close}
impl Drop for Session{fn drop(&mut self){unsafe{(self.close)(self.id);}}}
impl Session {
    pub fn open()->Self {
        let path=PathBuf::from(std::env::var_os("RW_TX5B_RASTER_DLL").expect("explicit RW_TX5B_RASTER_DLL required"));assert!(path.is_absolute());
        let wide:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
        let module=Module(unsafe{LoadLibraryExW(wide.as_ptr(),std::ptr::null_mut(),0x00000100|0x00001000)});assert!(!module.0.is_null(),"DLL load failed: {}",std::io::Error::last_os_error());
        let sym=|n:&[u8]|{let p=unsafe{GetProcAddress(module.0,n.as_ptr())};assert!(!p.is_null(),"missing export {:?}",n);p};
        let abi:Abi=unsafe{std::mem::transmute(sym(b"rw_gpu_raster_abi_version\0"))};assert_eq!(unsafe{abi()},0x00080001);
        let open:Open=unsafe{std::mem::transmute(sym(b"rw_gpu_raster_open_v1\0"))};let close:Close=unsafe{std::mem::transmute(sym(b"rw_gpu_raster_close_v1\0"))};
        let upload:ArtifactStageFn=unsafe{std::mem::transmute(sym(b"rw_gpu_raster_artifact_upload_v1\0"))};
        let shader:Vec<u16>=path.parent().unwrap().as_os_str().encode_wide().chain(Some(0)).collect();
        let mut info=Info{size:std::mem::size_of::<Info>() as u32,abi:0,session:0,status:0,capabilities:0,diagnostic:[0;128]};assert_eq!(info.size,152);
        assert_eq!(unsafe{open(shader.as_ptr(),&mut info)},0,"{}",String::from_utf8_lossy(&info.diagnostic));assert_ne!(info.session,0);
        Self{_module:module,id:info.session,upload,close}
    }
}
