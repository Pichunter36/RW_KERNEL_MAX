//! FINAL-only OIDN postprocessing. CPU or CUDA via fenced host staging.
//! No D3D12/CUDA sharing, no SDK in viewport. RAW stays immutable.
use std::{fs::File,io::{BufReader,BufWriter,Read,Write},path::Path};

pub const OIDN_VERSION:&str="2.4.1";
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum DenoiseDevice{Cpu,Cuda}
impl DenoiseDevice{
 pub fn parse(value:&str)->Result<Self,String>{match value{"CPU"=>Ok(Self::Cpu),"CUDA"=>Ok(Self::Cuda),_=>Err("FINAL_DENOISE_DEVICE_INVALID".into())}}
 pub fn label(self)->&'static str{match self{Self::Cpu=>"CPU",Self::Cuda=>"CUDA"}}
 fn oidn_type(self)->i32{match self{Self::Cpu=>1,Self::Cuda=>3}}
}
#[derive(Clone,Copy)]enum Plane{Beauty,Albedo,Normal}
fn read_rgb(path:&Path,w:u32,h:u32,plane:Plane)->Result<Vec<f32>,String>{
 if w==0||h==0||w>4096||h>4096||u64::from(w)*u64::from(h)>8_400_000{return Err("FINAL_DENOISE_EXTENT".into());}
 let mut file=BufReader::new(File::open(path).map_err(|e|format!("FINAL_DENOISE_INPUT:{e}"))?);
 if file.get_ref().metadata().map_err(|e|e.to_string())?.len()!=u64::from(w)*u64::from(h)*16{return Err("FINAL_DENOISE_INPUT_SIZE".into());}
 let mut rgb=Vec::new();rgb.try_reserve_exact(w as usize*h as usize*3).map_err(|_|"FINAL_DENOISE_MEMORY")?;
 let mut row=vec![0;w as usize*16];
 for _ in 0..h{
  file.read_exact(&mut row).map_err(|e|e.to_string())?;
  for pixel in row.chunks_exact(16){
   for c in 0..3{let x=f32::from_le_bytes(pixel[c*4..c*4+4].try_into().unwrap());
    let valid=x.is_finite()&&match plane{Plane::Beauty=>x>=0.0,Plane::Albedo=>(-0.00001..=1.00001).contains(&x),Plane::Normal=>(-1.00001..=1.00001).contains(&x)};
    if !valid{return Err("FINAL_DENOISE_INPUT_RANGE".into());}
    rgb.push(match plane{Plane::Beauty=>x,Plane::Albedo=>x.clamp(0.0,1.0),Plane::Normal=>x.clamp(-1.0,1.0)});
   }
   let a=f32::from_le_bytes(pixel[12..16].try_into().unwrap());
   if !a.is_finite()||!(0.0..=1.00001).contains(&a){return Err("FINAL_DENOISE_INPUT_ALPHA".into());}
  }
 }
 Ok(rgb)
}
fn write_rgba(path:&Path,rgb:&[f32])->Result<(),String>{
 if rgb.len()%3!=0||rgb.iter().any(|x|!x.is_finite()||*x<0.0){return Err("FINAL_DENOISE_OUTPUT_INVALID".into());}
 let mut out=BufWriter::new(std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?);
 for p in rgb.chunks_exact(3){for x in p{out.write_all(&x.to_le_bytes()).map_err(|e|e.to_string())?;}out.write_all(&1f32.to_le_bytes()).map_err(|e|e.to_string())?;}
 out.flush().map_err(|e|e.to_string())?;Ok(())
}
/// Input paths are already validated against the fenced job directory by the host.
/// No silent vendor fallback; callers preserve and expose the original RAW on failure.
pub fn denoise_final(beauty:&Path,albedo:&Path,normal:&Path,output:&Path,w:u32,h:u32,device:DenoiseDevice)->Result<(),String>{
 #[cfg(not(windows))]{let _=(beauty,albedo,normal,output,w,h,device);Err("FINAL_OIDN_WINDOWS_RUNTIME_UNAVAILABLE".into())}
 #[cfg(windows)]{
  let mut color=read_rgb(beauty,w,h,Plane::Beauty)?;
  let mut alb=read_rgb(albedo,w,h,Plane::Albedo)?;
  let mut nrm=read_rgb(normal,w,h,Plane::Normal)?;
  native::filter(&mut color,&mut alb,&mut nrm,w as usize,h as usize,device)?;
  write_rgba(output,&color)
 }
}
#[cfg(windows)]mod native{
 use super::DenoiseDevice;
 use std::{ffi::{c_char,c_void,CStr},os::windows::ffi::OsStrExt,ptr};
 type Handle=*mut c_void;
 type Release=unsafe extern "C" fn(Handle);
 #[link(name="kernel32")]
 extern "system"{fn LoadLibraryExW(name:*const u16,file:Handle,flags:u32)->Handle;fn GetProcAddress(module:Handle,name:*const u8)->Handle;fn FreeLibrary(module:Handle)->i32;}
 struct Library(Handle);impl Drop for Library{fn drop(&mut self){unsafe{FreeLibrary(self.0);}}}
 struct Object(Handle,Release);impl Drop for Object{fn drop(&mut self){unsafe{(self.1)(self.0);}}}
 // OIDN 2.x C API: CPU=1, FLOAT3=3, QUALITY_HIGH=6. Runtime version checked before filtering.
 pub(super) fn filter(color:&mut[f32],albedo:&mut[f32],normal:&mut[f32],w:usize,h:usize,device:DenoiseDevice)->Result<(),String>{
  let exe=std::env::current_exe().map_err(|e|e.to_string())?;
  let path=exe.parent().ok_or("FINAL_OIDN_EXE_PATH")?.join("oidn-2.4.1").join("OpenImageDenoise.dll");
  if !path.is_file()||!path.with_file_name("rw-oidn-stage.json").is_file(){return Err("FINAL_OIDN_RUNTIME_MISSING".into());}
  let path=path.canonicalize().map_err(|e|e.to_string())?;
  let wide:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
  // Dependency search is the verified SDK directory + standard secure system dirs, never CWD.
  let module=unsafe{LoadLibraryExW(wide.as_ptr(),ptr::null_mut(),0x00000100|0x00001000)};
  if module.is_null(){return Err(format!("FINAL_OIDN_LOAD:{}",std::io::Error::last_os_error()));}
  let lib=Library(module);
  macro_rules! sym{($name:ident,$ty:ty)=>{{let p=unsafe{GetProcAddress(lib.0,concat!(stringify!($name),"\0").as_ptr())};if p.is_null(){return Err(concat!("FINAL_OIDN_SYMBOL:",stringify!($name)).into());}unsafe{std::mem::transmute::<Handle,$ty>(p)}}};}
  let new_device=sym!(oidnNewDevice,unsafe extern "C" fn(i32)->Handle);
  let release_device=sym!(oidnReleaseDevice,Release);
  let get_error=sym!(oidnGetDeviceError,unsafe extern "C" fn(Handle,*mut *const c_char)->i32);
  let get_int=sym!(oidnGetDeviceInt,unsafe extern "C" fn(Handle,*const c_char)->i32);
  let set_device_bool=sym!(oidnSetDeviceBool,unsafe extern "C" fn(Handle,*const c_char,bool));
  let commit_device=sym!(oidnCommitDevice,unsafe extern "C" fn(Handle));
  let new_filter=sym!(oidnNewFilter,unsafe extern "C" fn(Handle,*const c_char)->Handle);
  let release_filter=sym!(oidnReleaseFilter,Release);
  let image=sym!(oidnSetSharedFilterImage,unsafe extern "C" fn(Handle,*const c_char,Handle,i32,usize,usize,usize,usize,usize));
  let set_int=sym!(oidnSetFilterInt,unsafe extern "C" fn(Handle,*const c_char,i32));
  let set_bool=sym!(oidnSetFilterBool,unsafe extern "C" fn(Handle,*const c_char,bool));
  let commit=sym!(oidnCommitFilter,unsafe extern "C" fn(Handle));
  let execute=sym!(oidnExecuteFilter,unsafe extern "C" fn(Handle));
  let check=|d:Handle|->Result<(),String>{let mut message: *const c_char=ptr::null();let rc=unsafe{get_error(d,&mut message)};if rc==0{Ok(())}else{let msg=if message.is_null(){String::new()}else{unsafe{CStr::from_ptr(message)}.to_string_lossy().into_owned()};Err(format!("FINAL_OIDN:{rc}:{msg}"))}};
  let d=unsafe{new_device(device.oidn_type())};if d.is_null(){check(d)?;return Err("FINAL_OIDN_DEVICE_NULL".into());}
  let _device=Object(d,release_device);
  check(d)?;
  let version=unsafe{get_int(d,b"version\0".as_ptr().cast())};check(d)?;if version!=20401{return Err(format!("FINAL_OIDN_VERSION:{version}"));}
  unsafe{if device==DenoiseDevice::Cpu{set_device_bool(d,b"setAffinity\0".as_ptr().cast(),false);}commit_device(d);}check(d)?;
  if device==DenoiseDevice::Cuda{
   let actual=unsafe{get_int(d,b"type\0".as_ptr().cast())};check(d)?;
   if actual!=device.oidn_type(){return Err(format!("FINAL_OIDN_DEVICE_MISMATCH:{actual}"));}
   // Explicit CUDA device, never pass Rust host pointers as shared filter images.
   let new_buffer=sym!(oidnNewBuffer,unsafe extern "C" fn(Handle,usize)->Handle);
   let release_buffer=sym!(oidnReleaseBuffer,Release);
   let write_buffer=sym!(oidnWriteBuffer,unsafe extern "C" fn(Handle,usize,usize,*const c_void));
   let read_buffer=sym!(oidnReadBuffer,unsafe extern "C" fn(Handle,usize,usize,*mut c_void));
   let set_image=sym!(oidnSetFilterImage,unsafe extern "C" fn(Handle,*const c_char,Handle,i32,usize,usize,usize,usize,usize));
   let size=color.len().checked_mul(std::mem::size_of::<f32>()).ok_or("FINAL_OIDN_BUFFER_SIZE")?;
   let allocate=|src:&[f32]|->Result<Object,String>{
    let b=unsafe{new_buffer(d,size)};if b.is_null(){check(d)?;return Err("FINAL_OIDN_BUFFER_NULL".into());}
    let obj=Object(b,release_buffer);check(d)?;unsafe{write_buffer(b,0,size,src.as_ptr().cast());}check(d)?;Ok(obj)
   };
   let c=allocate(color)?;let a=allocate(albedo)?;let n=allocate(normal)?;
   let run_buffer=|inputs:&[(&[u8],Handle)],output:Handle,beauty:bool|->Result<(),String>{
    let f=unsafe{new_filter(d,b"RT\0".as_ptr().cast())};if f.is_null(){check(d)?;return Err("FINAL_OIDN_FILTER_NULL".into());}
    let _filter=Object(f,release_filter);check(d)?;
    unsafe{
     for &(name,b) in inputs{set_image(f,name.as_ptr().cast(),b,3,w,h,0,0,0);}
     set_image(f,b"output\0".as_ptr().cast(),output,3,w,h,0,0,0);
     set_int(f,b"quality\0".as_ptr().cast(),6);
     if beauty{set_bool(f,b"hdr\0".as_ptr().cast(),true);set_bool(f,b"cleanAux\0".as_ptr().cast(),true);}
    }
    check(d)?;unsafe{commit(f);}check(d)?;unsafe{execute(f);}check(d)
   };
   run_buffer(&[(b"albedo\0",a.0)],a.0,false)?;
   run_buffer(&[(b"normal\0",n.0)],n.0,false)?;
   // Same finite checks and clamping as the accepted CPU path.
   unsafe{read_buffer(a.0,0,size,albedo.as_mut_ptr().cast());}check(d)?;
   unsafe{read_buffer(n.0,0,size,normal.as_mut_ptr().cast());}check(d)?;
   if albedo.iter().any(|x|!x.is_finite())||normal.iter().any(|x|!x.is_finite()){return Err("FINAL_OIDN_PREFILTER_INVALID".into());}
   for x in albedo.iter_mut(){*x=x.clamp(0.0,1.0);}for x in normal.iter_mut(){*x=x.clamp(-1.0,1.0);}
   unsafe{write_buffer(a.0,0,size,albedo.as_ptr().cast());}check(d)?;
   unsafe{write_buffer(n.0,0,size,normal.as_ptr().cast());}check(d)?;
   run_buffer(&[(b"color\0",c.0),(b"albedo\0",a.0),(b"normal\0",n.0)],c.0,true)?;
   unsafe{read_buffer(c.0,0,size,color.as_mut_ptr().cast());}return check(d);
  }
  let run=|inputs:&[(&[u8],*mut f32)],output:*mut f32,beauty:bool|->Result<(),String>{
   let f=unsafe{new_filter(d,b"RT\0".as_ptr().cast())};if f.is_null(){check(d)?;return Err("FINAL_OIDN_FILTER_NULL".into());}
   let _filter=Object(f,release_filter);check(d)?;
   unsafe{
    for &(name,p) in inputs{image(f,name.as_ptr().cast(),p.cast(),3,w,h,0,0,0);}
    image(f,b"output\0".as_ptr().cast(),output.cast(),3,w,h,0,0,0);
    set_int(f,b"quality\0".as_ptr().cast(),6);
    if beauty{set_bool(f,b"hdr\0".as_ptr().cast(),true);set_bool(f,b"cleanAux\0".as_ptr().cast(),true);}
   }
   check(d)?;unsafe{commit(f);}check(d)?;unsafe{execute(f);}check(d)
  };
  // Prefilter both noisy primary guides in place before enabling cleanAux for beauty.
  let a=albedo.as_mut_ptr();let n=normal.as_mut_ptr();let c=color.as_mut_ptr();
  run(&[(b"albedo\0",a)],a,false)?;
  run(&[(b"normal\0",n)],n,false)?;
  if albedo.iter().any(|x|!x.is_finite())||normal.iter().any(|x|!x.is_finite()){return Err("FINAL_OIDN_PREFILTER_INVALID".into());}
  for x in albedo.iter_mut(){*x=x.clamp(0.0,1.0);}for x in normal.iter_mut(){*x=x.clamp(-1.0,1.0);}
  run(&[(b"color\0",c),(b"albedo\0",albedo.as_mut_ptr()),(b"normal\0",normal.as_mut_ptr())],c,true)
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn explicit_device_contract(){assert_eq!(DenoiseDevice::parse("CPU").unwrap().oidn_type(),1);assert_eq!(DenoiseDevice::parse("CUDA").unwrap().oidn_type(),3);assert!(DenoiseDevice::parse("AUTO").is_err());}
 #[test]fn exact_rgba_to_rgb_and_output_contract(){
  let dir=std::env::temp_dir().join(format!("rw-final-denoise-test-{}",std::process::id()));let _=std::fs::remove_dir_all(&dir);std::fs::create_dir(&dir).unwrap();let input=dir.join("input");let out=dir.join("out");
  let bytes=[0.25f32,0.5,1.,1.,0.,0.,0.,0.].iter().flat_map(|v|v.to_le_bytes()).collect::<Vec<_>>();std::fs::write(&input,&bytes).unwrap();
  let rgb=read_rgb(&input,2,1,Plane::Albedo).unwrap();assert_eq!(rgb,vec![0.25,0.5,1.,0.,0.,0.]);assert!(read_rgb(&input,1,1,Plane::Normal).is_err());
  write_rgba(&out,&rgb).unwrap();assert_eq!(read_rgb(&out,2,1,Plane::Beauty).unwrap(),rgb);assert!(write_rgba(&dir.join("bad"),&[f32::NAN,0.,0.]).is_err());std::fs::remove_dir_all(dir).unwrap();
 }
}
