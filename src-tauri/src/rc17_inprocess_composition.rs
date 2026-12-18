//! R7-RC17: actual IN-PROCESS native WebView2 + D3D12/DXR composition for the
//! production RW_KERNEL_MAX.exe. The DLL creates a single shared DComp target;
//! Rust is the sole authoring authority. Tauri's windowed WebView is NOT
//! initialized in this mode. Legacy Tauri runs unchanged without this feature.
//!
//! Important distinction: the host DLL is not a second editor process.
//! WebView2 may launch its normal browser subprocesses, but neither a second
//! DocumentState nor a separate Rust sidecar is created.
use crate::rc17_inline_document::{Authority,dispatch_inline};
use std::ffi::{c_char,c_void,OsStr};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path,PathBuf};
use serde::Deserialize;

const ABI:u32=1;
const MAX_REQUEST:u32=4*1024*1024;
const MAX_REPLY:u32=16*1024*1024;

#[repr(C)]
struct Callbacks {
 size:u32,
 abi_version:u32,
 context:*mut c_void,
 dispatch:extern "C" fn(*mut c_void,*const u8,u32,*mut u8,u32,*mut u32)->i32,
}
const _: [();24]=[();std::mem::size_of::<Callbacks>()]; // Windows x64 ABI.

#[link(name="kernel32")]
extern "system" {
 fn LoadLibraryW(filename:*const u16)->*mut c_void;
 fn GetProcAddress(module:*mut c_void,name:*const c_char)->*const c_void;
 fn FreeLibrary(module:*mut c_void)->i32;
 fn GetLastError()->u32;
}

type RunHost=unsafe extern "C" fn(*const Callbacks)->i32;

struct Module(*mut c_void);
impl Drop for Module {fn drop(&mut self){if !self.0.is_null(){unsafe {FreeLibrary(self.0);}}}}

#[derive(Debug)]
struct Paths {root:PathBuf,ui:PathBuf,host:PathBuf,dxr:PathBuf}
fn checked(root:&Path,relative:&str,is_dir:bool)->Result<PathBuf,String>{
 let path=root.join(relative);
 let canonical=path.canonicalize().map_err(|e|format!("RC17_MISSING_RUNTIME_COMPONENT {}: {e}",path.display()))?;
 if !canonical.starts_with(root) {return Err(format!("RC17_RUNTIME_PATH_ESCAPE: {}",canonical.display()));}
 if (is_dir&&!canonical.is_dir())||(!is_dir&&!canonical.is_file()){
  return Err(format!("RC17_RUNTIME_COMPONENT_TYPE: {}",canonical.display()));
 }
 Ok(canonical)
}
impl Paths {
 fn new()->Result<Self,String>{
  // RW_PILOT starts bin/RW_KERNEL_MAX.exe with NO CLI flags or env overrides.
  // Only the explicitly published, source-bound RC17 policy activates this path.
  let root=if let Some(explicit)=std::env::var_os("RW_RC17_RUNTIME_ROOT"){
    PathBuf::from(explicit)
  }else{
    let exe=std::env::current_exe().map_err(|e|format!("RC17_EXE_PATH_FAILED:{e}"))?;
    let bin=exe.parent().ok_or("RC17_EXE_PARENT_MISSING")?;
    if !bin.file_name().is_some_and(|p|p.to_string_lossy().eq_ignore_ascii_case("bin")){
      return Err("RC17_RUNTIME_ROOT_REQUIRED".into());
    }
    bin.parent().ok_or("RC17_PILOT_ROOT_MISSING")?.to_path_buf()
  };
  let root=root.canonicalize().map_err(|e|format!("RC17_INVALID_ROOT:{e}"))?;
  if !root.is_dir(){return Err("RC17_ROOT_NOT_DIRECTORY".into());}
  Ok(Self {ui:checked(&root,"ui",true)?,
    host:checked(&root,"build/rc17-inprocess-host/rw_kernel_composition_host.dll",false)?,
    dxr:checked(&root,"build/rc15-rust-document-dxr-webview2-host/dxr/rw_kernel_gpu_dxr.dll",false)?,
    root})
 }
}

// C++ calls this from one SERIAL command worker and never after run() returns.
// The Box<Authority> remains at a stable address and is not accessed by the
// launching Rust thread until the host has joined that worker. The protocol
// contains JSON document commands/geometry, never frame pixels or COM pointers.
extern "C" fn dispatch_document(context:*mut c_void, request:*const u8,request_len:u32,
  reply:*mut u8,reply_capacity:u32,reply_len:*mut u32)->i32 {
 if context.is_null()||request.is_null()||reply.is_null()||reply_len.is_null()||
   request_len==0||request_len>MAX_REQUEST||reply_capacity==0||reply_capacity>MAX_REPLY{return 1;}
 let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
  let bytes=unsafe{std::slice::from_raw_parts(request,request_len as usize)};
  let owner=unsafe{&mut *(context as *mut Authority)};
  dispatch_inline(owner,bytes)
 }));
 let Ok(bytes)=result else{return 2;};
 if bytes.is_empty()||bytes.len()>reply_capacity as usize{return 3;}
 unsafe{
  std::ptr::copy_nonoverlapping(bytes.as_ptr(),reply,bytes.len());
  *reply_len=bytes.len() as u32;
 }
 0
}

fn wide(string:&OsStr)->Vec<u16>{string.encode_wide().chain(std::iter::once(0)).collect()}
fn launch(paths:&Paths)->i32{
 // Both presentation participants are configured before the first HWND.
 std::env::set_var("RW_RC11_UI_DIR",&paths.ui);
 std::env::set_var("RW_RC12_DXR_DLL",&paths.dxr);
 // Explicitly disallow sidecar fallback even if an old shell set this.
 std::env::remove_var("RW_RC15_DOCUMENT_BRIDGE");
 let dll_path=wide(paths.host.as_os_str());
 let handle=unsafe{LoadLibraryW(dll_path.as_ptr())};
 if handle.is_null(){eprintln!("[RC17][ERROR] INPROCESS_HOST_DLL_LOAD_FAILED win32={}",unsafe{GetLastError()});return 12;}
 let module=Module(handle);
 let proc=unsafe{GetProcAddress(module.0,b"rw_rc17_composition_run\0".as_ptr().cast::<c_char>())};
 if proc.is_null(){eprintln!("[RC17][ERROR] INPROCESS_HOST_EXPORT_MISSING");return 13;}
 let run:RunHost=unsafe{std::mem::transmute(proc)};
 // Do not smuggle a non-Send authoring object into the foreign C++ worker.
 fn require_send<T:Send>(){}
 require_send::<Authority>();
 let mut owner=Box::new(Authority::new());
 let callbacks=Callbacks{size:std::mem::size_of::<Callbacks>() as u32,abi_version:ABI,
  context:(&mut *owner as *mut Authority).cast(),dispatch:dispatch_document};
 eprintln!("[RC17] mode=INPROCESS_COMPOSITION; process=RW_KERNEL_MAX.exe; rustDocument=1; sidecar=0; tauriStarted=0");
 eprintln!("[RC17] WebView2 visual and native GPU visual share one DComp target; host={}",paths.host.display());
 let code=unsafe{run(&callbacks)};
 // C++ must join all document/render workers before returning this call.
 drop(owner);
 drop(module);
 eprintln!("[RC17] in-process Composition Host exited; code={code}; fallback=NOT_AUTOMATIC");
 code
}

#[derive(Deserialize)]
struct PilotPresentationPolicy {contract:String, mode:String, build:String}
/// Only a source-matched policy NEXT TO bin/RW_KERNEL_MAX.exe activates RC17
/// when RW_PILOT performs a no-arguments MANAGED_PROCESS launch.
fn pilot_native_policy()->Result<bool,String>{
 let exe=std::env::current_exe().map_err(|e|format!("RC18_PILOT_EXE_PATH:{e}"))?;
 let Some(bin)=exe.parent() else{return Ok(false)};
 if !bin.file_name().is_some_and(|s|s.to_string_lossy().eq_ignore_ascii_case("bin")) {return Ok(false)}
 let policy_path=bin.join("RW_KERNEL_MAX.presentation.json");
 if !policy_path.exists(){return Ok(false)}
 let raw=std::fs::read_to_string(&policy_path).map_err(|e|format!("RC18_PILOT_POLICY_READ:{e}"))?;
 let p:PilotPresentationPolicy=serde_json::from_str(&raw).map_err(|e|format!("RC18_PILOT_POLICY_JSON:{e}"))?;
 let id:serde_json::Value=serde_json::from_str(include_str!("../../SOURCE_IDENTITY.json"))
   .map_err(|_|"RC18_COMPILED_IDENTITY_INVALID")?;
 let build=id.get("build").and_then(|b|b.as_str()).ok_or("RC18_COMPILED_BUILD_MISSING")?;
 if p.contract!="RW_KERNEL_MAX_PILOT_PRESENTATION_0.1" || p.build!=build {
  return Err("RC18_PILOT_POLICY_SOURCE_MISMATCH".into());
 }
 match p.mode.as_str(){
  "rc17-inprocess"=>Ok(true),
  // New Wry mode must be handled by its own controller integration, not RC17.
  "wry-native"=>Ok(false),
  _=>Err("RC18_PILOT_POLICY_MODE_INVALID".into()),
 }
}

/// Intercept explicit RC17 diagnostics or explicitly opted-in Pilot compatibility.
/// `--legacy-tauri` always falls through to the unmodified Tauri::Builder.
pub fn dispatch()->Option<i32>{
 let pilot_preflight=std::env::args_os().any(|a|a.as_os_str()==OsStr::new("--pilot-presentation-preflight"));
 if pilot_preflight {
  match pilot_native_policy(){
   Ok(true)=>match Paths::new(){
    Ok(_)=>{eprintln!("[PASS] RC18_PILOT_PRESENTATION_PREFLIGHT mode=rc17-inprocess");return Some(0)},
    Err(e)=>{eprintln!("[RC18][ERROR] {e}");return Some(24)},
   },
   Ok(false)=>{eprintln!("[RC18][ERROR] PILOT_NATIVE_POLICY_NOT_ACTIVE");return Some(25)},
   Err(e)=>{eprintln!("[RC18][ERROR] {e}");return Some(26)},
  }
 }
 let requested=std::env::args_os().any(|a|a.as_os_str()==OsStr::new("--native-composition"));
 let no_args=std::env::args_os().skip(1).next().is_none();
 let pilot=if no_args {match pilot_native_policy(){
  Ok(value)=>value, Err(e)=>{eprintln!("[RC18][ERROR] {e}");return Some(23)}
 }} else {false};
 let native=requested||pilot;
 let preflight=std::env::args_os().any(|a|a.as_os_str()==OsStr::new("--native-inprocess-preflight"));
 if !native&&!preflight{return None;}
 if std::env::args_os().any(|a|a.as_os_str()==OsStr::new("--legacy-tauri")){
  eprintln!("[RC17][ERROR] CONFLICTING_PRESENTATION_MODES");return Some(2);
 }
 let paths=match Paths::new(){Ok(p)=>p,Err(e)=>{eprintln!("[RC17][ERROR] {e}");return Some(10)}};
 if preflight {eprintln!("[PASS] RC17_INPROCESS_RUNTIME_PREFLIGHT");return Some(0);}
 if pilot {eprintln!("[RC18] Pilot mode=rc17-inprocess; explicit compatibility; Wry CompositionController NOT yet integrated");}
 Some(launch(&paths))
}
