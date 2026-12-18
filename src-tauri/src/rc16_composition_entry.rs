//! R7-RC16 opt-in production ENTRYPOINT for Windows native composition.
//!
//! This is a process-based adapter: the existing WebView2 CompositionController
//! and DXR renderer remain in their validated native host EXE. It does NOT
//! replace the Wry controller inside the Tauri process. Legacy entrypoint stays
//! available and has no additional runtime dependencies.
use std::path::{Path,PathBuf};
use std::process::Command;

#[derive(Debug)]
struct RuntimePaths {
    root:PathBuf,
    ui:PathBuf,
    document_bridge:PathBuf,
    dxr_dll:PathBuf,
    native_host:PathBuf,
}

fn in_root(root:&Path,relative:&str,dir:bool)->Result<PathBuf,String>{
    let path=root.join(relative);
    let full=path.canonicalize().map_err(|e|format!("RC16_RUNTIME_COMPONENT_MISSING: {}: {e}",path.display()))?;
    if !full.starts_with(root){return Err(format!("RC16_RUNTIME_ESCAPE: {}",path.display()));}
    if (dir&&!full.is_dir())||(!dir&&!full.is_file()){
        return Err(format!("RC16_RUNTIME_COMPONENT_TYPE: {}",path.display()));
    }
    Ok(full)
}

impl RuntimePaths {
    fn from_environment()->Result<Self,String>{
        // Requiring an explicit runtime root prevents accidental use of an
        // unrelated DLL or sidecar from the user's CWD / old build tree.
        let raw=std::env::var_os("RW_RC16_RUNTIME_ROOT")
          .ok_or("RC16_RUNTIME_ROOT_REQUIRED (set RW_RC16_RUNTIME_ROOT)")?;
        let root=PathBuf::from(raw).canonicalize()
          .map_err(|e|format!("RC16_RUNTIME_ROOT_INVALID: {e}"))?;
        if !root.is_dir(){return Err("RC16_RUNTIME_ROOT_NOT_DIRECTORY".into());}
        Ok(Self {
            ui:in_root(&root,"ui",true)?,
            document_bridge:in_root(&root,"target/dev-fast/RW_KERNEL_DOCUMENT_BRIDGE.exe",false)?,
            dxr_dll:in_root(&root,"build/rc15-rust-document-dxr-webview2-host/dxr/rw_kernel_gpu_dxr.dll",false)?,
            native_host:in_root(&root,"build/rc15-rust-document-dxr-webview2-host/rw_gpu_webview2_editor_host_rust.exe",false)?,
            root,
        })
    }
}

fn launch(paths:&RuntimePaths)->i32 {
    eprintln!("[RC16] mode=NATIVE_COMPOSITION; authoritativeRustDocument=1; legacyTauriStarted=0");
    eprintln!("[RC16] host={} native DLL={} root={}",paths.native_host.display(),paths.dxr_dll.display(),paths.root.display());
    // The host owns/terminates its sidecar; the Rust Document is never
    // duplicated inside a second running Tauri DocumentState.
    let status=Command::new(&paths.native_host)
        .current_dir(&paths.root)
        .env("RW_RC11_UI_DIR",&paths.ui)
        .env("RW_RC12_DXR_DLL",&paths.dxr_dll)
        .env("RW_RC15_DOCUMENT_BRIDGE",&paths.document_bridge)
        .status();
    match status {
        Ok(code)=>{
            let result=code.code().unwrap_or(13);
            eprintln!("[RC16] native host exited; code={result}; fallback=NOT_AUTOMATIC");
            result
        },
        Err(e)=>{eprintln!("[RC16][ERROR] COMPOSITION_HOST_START_FAILED: {e}");12}
    }
}

/// None means the original Tauri runtime should run; Some always terminates
/// before the legacy DocumentState / windowed WebView2 can be constructed.
pub fn dispatch()->Option<i32>{
    let native=std::env::args_os().any(|a|a.as_os_str()==std::ffi::OsStr::new("--native-composition"));
    let preflight=std::env::args_os().any(|a|a.as_os_str()==std::ffi::OsStr::new("--native-preflight"));
    let legacy=std::env::args_os().any(|a|a.as_os_str()==std::ffi::OsStr::new("--legacy-tauri"));
    if !(native||preflight){return None;}
    if legacy && (native||preflight){
        eprintln!("[RC16][ERROR] CONFLICTING_PRESENTATION_MODES");return Some(2);
    }
    let paths=match RuntimePaths::from_environment(){
        Ok(p)=>p,
        Err(e)=>{eprintln!("[RC16][ERROR] {e}");return Some(10);}
    };
    if preflight {
        eprintln!("[PASS] RC16_NATIVE_COMPOSITION_RUNTIME_PREFLIGHT");
        return Some(0);
    }
    Some(launch(&paths))
}
