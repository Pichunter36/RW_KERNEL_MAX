//! Source import: detached editor sends an explicit selected file; Host stores
//! verified original bytes. Main still owns every Appearance/History mutation.
use serde::Deserialize;
use serde_json::{json,Value};
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct ImportHeader{ name:String,input:String,channels:String,#[serde(default)] gpu_profile:Option<String> }
#[tauri::command]
pub async fn rw_material_texture_import(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,request:tauri::ipc::Request<'_>)->Result<Value,String>{
    if window.label()!="material-editor"{return Err("MATERIAL_TEXTURE_EDITOR_REQUIRED".into());}
    let tauri::ipc::InvokeBody::Raw(raw)=request.body() else{return Err("RW_TEXTURE_IMPORT_BINARY_REQUIRED".into())};
    if raw.len()<24||raw.len()>80*1024*1024+4096+4{return Err("RW_TEXTURE_IMPORT_BUDGET".into());}
    let n=u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
    if !(2..=4096).contains(&n)||raw.len()<4+n+18{return Err("RW_TEXTURE_IMPORT_HEADER".into());}
    let header:ImportHeader=serde_json::from_slice(&raw[4..4+n]).map_err(|_|"RW_TEXTURE_IMPORT_HEADER")?;
    let client=session.production_connection()?;
    let (lease,_)=crate::procedural_texture_preview::acquire_job("texture-import".into())?;
    let png=raw[4+n..].to_vec();
    tauri::async_runtime::spawn_blocking(move||{
        let _lease=lease;
        let (_,bytes)=crate::procedural_texture_production::pack_imported_image(&png,crate::material_image_decoder::format_for(&header.name)?,&header.name,&header.input,&header.channels)?;
        drop(png);
        let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;
        let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let profile=crate::material_texture_storage::choose_profile(pilot,header.gpu_profile.as_deref())?;
        let (key,bytes)=crate::material_texture_storage::configure_bundle(bytes,profile,None,Some((&header.input,&header.channels)))?;
        let service=crate::material_texture_storage::service(&app)?;
        crate::material_texture_storage::commit_source(pilot,&service,&key,&bytes)?;
        Ok(json!({"bundleKey":key,"output":"image"}))
    }).await.map_err(|_|"MATERIAL_TEXTURE_WORKER_FAILED".to_owned())?
}

/// Native open/save path selection. The picker never reads or writes image bytes.
#[tauri::command]
pub async fn rw_texture_pick_image_path(window:tauri::WebviewWindow,save_as:Option<bool>,format:Option<String>)->Result<Option<String>,String>{
    crate::procedural_texture_preview::editor(&window)?;
    #[cfg(target_os="windows")]
    {
        let native_handle=window.hwnd().map_err(|e|format!("RW_TX_PICK_HWND:{e}"))?;
        let hwnd=native_handle.0 as usize;
        return tauri::async_runtime::spawn_blocking(move||win_file_picker::pick(hwnd,save_as.unwrap_or(false),format.as_deref()))
            .await.map_err(|_|"RW_TX_PICK_WORKER_FAILED".to_owned())?;
    }
    #[cfg(not(target_os="windows"))]
    Err("RW_TX_PICK_WINDOWS_REQUIRED".into())
}
/// Explicit user-selected file, read-only. Same picker/preview for both ownership modes.
/// Empty binary reply means cancel. The path and digest bind the draft to the selected bytes.
#[tauri::command]
pub async fn rw_texture_pick_import_image(window:tauri::WebviewWindow)->Result<tauri::ipc::Response,String>{
    let Some(path)=rw_texture_pick_image_path(window,None,None).await? else{return Ok(tauri::ipc::Response::new(Vec::<u8>::new()));};
    let bytes=tauri::async_runtime::spawn_blocking(move||->Result<Vec<u8>,String>{
        let png=crate::material_texture_storage::read_external(std::path::Path::new(&path))?;
        let format=crate::material_image_decoder::format_for(&path)?;let preview=crate::material_image_decoder::decode(&png,format)?;
        let header=serde_json::to_vec(&json!({"path":path,"sha256":crate::procedural_texture_production::hash(&png),"byteLength":png.len(),"format":format,"previewLength":preview.len()})).map_err(|e|e.to_string())?;
        if header.len()>262144{return Err("RW_TX_PICK_PATH_INVALID".into());}
        let mut frame=Vec::with_capacity(4+header.len()+preview.len());frame.extend_from_slice(&(header.len() as u32).to_le_bytes());frame.extend_from_slice(&header);frame.extend_from_slice(&preview);Ok(frame)
    }).await.map_err(|_|"RW_TX_PICK_WORKER_FAILED".to_owned())??;
    Ok(tauri::ipc::Response::new(bytes))
}
#[cfg(target_os="windows")]
mod win_file_picker{
    use std::{ffi::c_void,mem,ptr};
    // Win32 OPENFILENAMEW, including the version 5 reserved tail. Pointer
    // fields follow native alignment (32/64-bit); all unused pointers are null.
    #[repr(C)]
    struct OpenFileNameW{
        struct_size:u32,owner:*mut c_void,instance:*mut c_void,
        filter:*const u16,custom_filter:*mut u16,max_custom_filter:u32,filter_index:u32,
        file:*mut u16,max_file:u32,file_title:*mut u16,max_file_title:u32,
        initial_dir:*const u16,title:*const u16,flags:u32,file_offset:u16,file_extension:u16,
        default_ext:*const u16,custom_data:isize,hook:*mut c_void,template_name:*const u16,
        reserved:*mut c_void,reserved_word:u32,flags_ex:u32,
    }
    #[link(name="comdlg32")]
    unsafe extern "system"{
        fn GetOpenFileNameW(data:*mut OpenFileNameW)->i32;
        fn GetSaveFileNameW(data:*mut OpenFileNameW)->i32;
        fn CommDlgExtendedError()->u32;
    }
    pub(super) fn pick(hwnd:usize,save_as:bool,format:Option<&str>)->Result<Option<String>,String>{
        let (save_filter,ext)=match format.unwrap_or("PNG"){"PNG"=>("PNG image (*.png)\0*.png\0\0","png\0"),"JPEG"=>("JPEG image (*.jpg;*.jpeg)\0*.jpg;*.jpeg\0\0","jpg\0"),"TGA"=>("TGA image (*.tga)\0*.tga\0\0","tga\0"),"TIFF"=>("TIFF image (*.tif;*.tiff)\0*.tif;*.tiff\0\0","tif\0"),_=>return Err("RW_TX_IMAGE_FORMAT_UNSUPPORTED".into())};
        let filter:Vec<u16>=(if save_as{save_filter}else{"Texture images (*.png;*.jpg;*.jpeg;*.tga;*.tif;*.tiff)\0*.png;*.jpg;*.jpeg;*.tga;*.tif;*.tiff\0\0"}).encode_utf16().collect();
        let title:Vec<u16>=(if save_as{"Save new external texture\0"}else{"Select texture image\0"}).encode_utf16().collect();
        let ext:Vec<u16>=ext.encode_utf16().collect();
        let mut path=vec![0u16;32768];
        let mut data:OpenFileNameW=unsafe{mem::zeroed()};
        data.struct_size=mem::size_of::<OpenFileNameW>() as u32;
        data.owner=hwnd as *mut c_void;
        data.filter=filter.as_ptr();data.filter_index=1;
        data.file=path.as_mut_ptr();data.max_file=path.len() as u32;
        data.title=title.as_ptr();data.default_ext=if save_as{ext.as_ptr()}else{ptr::null()};
        // EXPLORER | FILEMUSTEXIST | PATHMUSTEXIST | NOCHANGEDIR | HIDEREADONLY
        data.flags=0x0008_0000|0x0800|0x0008|0x0004|if save_as{0}else{0x1000};
        if unsafe{if save_as{GetSaveFileNameW(&mut data)}else{GetOpenFileNameW(&mut data)}}==0{
            let code=unsafe{CommDlgExtendedError()};
            return if code==0{Ok(None)}else{Err(format!("RW_TX_PICK_NATIVE_FAILED:{code:#x}"))};
        }
        let end=path.iter().position(|&x|x==0).ok_or("RW_TX_PICK_PATH_INVALID")?;
        let value=String::from_utf16(&path[..end]).map_err(|_|"RW_TX_PICK_PATH_INVALID")?;
        if !std::path::Path::new(&value).is_absolute(){return Err("RW_TX_PICK_PATH_INVALID".into());}
        Ok(Some(value))
    }
}
