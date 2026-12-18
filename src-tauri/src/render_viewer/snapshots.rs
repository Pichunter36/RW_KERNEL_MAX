//! VIEW-0B1 owned snapshot repository: PNG only, app-local, bounded and typed.
//! No arbitrary file paths, no asset server, no document/RT ownership.
use super::screenshot::{encode_base64,decode_base64};
use std::path::{Path,PathBuf};
use std::time::{SystemTime,UNIX_EPOCH};
use std::sync::atomic::{AtomicU64,Ordering};
use tauri::{Manager,WebviewWindow};
use serde::{Deserialize,Serialize};
static NEXT_ID:AtomicU64=AtomicU64::new(1);
const MAX_PNG:usize=12*1024*1024;
#[derive(Clone,Deserialize,Serialize)]
#[serde(rename_all="camelCase")]
pub struct SnapshotMeta{pub id:String,pub width:u32,pub height:u32,
 pub created_ms:u64,pub source:String}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct StoredImage{pub meta:SnapshotMeta,pub png_base64:String}
fn repo(window:&WebviewWindow)->Result<PathBuf,String>{
 let path=window.app_handle().path().app_local_data_dir().map_err(|e|format!("VIEW0B_DATA_DIR:{e}"))?
  .join("render_viewer").join("captures");
 std::fs::create_dir_all(&path).map_err(|e|format!("VIEW0B_CREATE_DIR:{e}"))?;
 Ok(path)
}
fn viewer_only(window:&WebviewWindow)->Result<(),String>{
 if window.label()=="render-viewer"{Ok(())}else{Err("VIEW0B_VIEWER_ONLY".into())}
}
fn id_valid(id:&str)->bool{
 let Some(s)=id.strip_prefix("rv-")else{return false};
 s.len()>=5&&s.len()<=32&&s.bytes().all(|b|b.is_ascii_digit()||b==b'-')
}
fn check_png(bytes:&[u8],width:u32,height:u32)->Result<(),String>{
 if bytes.len()<33||bytes.len()>MAX_PNG||!bytes.starts_with(b"\x89PNG\r\n\x1a\n")||
    &bytes[12..16]!=b"IHDR"||u32::from_be_bytes(bytes[8..12].try_into().unwrap())!=13{
    return Err("VIEW0B_PNG_HEADER_INVALID".into());
 }
 let w=u32::from_be_bytes(bytes[16..20].try_into().unwrap());
 let h=u32::from_be_bytes(bytes[20..24].try_into().unwrap());
 if width==0||height==0||w!=width||h!=height||width>4096||height>4096||
  (width as u64)*(height as u64)>8_400_000||bytes[24]!=8||
  !matches!(bytes[25],2|6){return Err("VIEW0B_PNG_DIMENSIONS_OR_FORMAT_INVALID".into());}
 Ok(())
}
fn read_meta(path:&Path)->Result<SnapshotMeta,String>{
 let bytes=std::fs::read(path).map_err(|e|format!("VIEW0B_READ_META:{e}"))?;
 let meta:SnapshotMeta=serde_json::from_slice(&bytes).map_err(|_|"VIEW0B_META_INVALID")?;
 if !id_valid(&meta.id){return Err("VIEW0B_META_ID_INVALID".into())}Ok(meta)
}
#[tauri::command]
pub fn rw_render_viewer_store_png(caller:WebviewWindow,png_base64:String,width:u32,height:u32,source:String)
 ->Result<SnapshotMeta,String>{
 viewer_only(&caller)?;
 if !matches!(source.as_str(),"VISIBLE_VIEWPORT_SDR_NOT_GPU_HDR"|"GPU_VIEWPORT_SDR"|"IMPORTED_SDR"|"VIEWER_COMPARISON_SDR"){
  return Err("VIEW0B_UNKNOWN_CAPTURE_SOURCE".into());}
 let png=decode_base64(&png_base64,MAX_PNG)?;
 check_png(&png,width,height)?;
 let ms=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_|"VIEW0B_CLOCK")?.as_millis() as u64;
 let id=format!("rv-{}-{}",ms,NEXT_ID.fetch_add(1,Ordering::Relaxed));
 let meta=SnapshotMeta{id:id.clone(),width,height,created_ms:ms,source};
 let dir=repo(&caller)?;
 let png_path=dir.join(format!("{id}.png"));
 let meta_path=dir.join(format!("{id}.json"));
 let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&png_path)
    .map_err(|e|format!("VIEW0B_WRITE_PNG:{e}"))?;
 use std::io::Write;
 if let Err(e)=file.write_all(&png).and_then(|_|file.sync_all()){
  let _=std::fs::remove_file(&png_path);return Err(format!("VIEW0B_WRITE_PNG:{e}"));}
 let json=serde_json::to_vec_pretty(&meta).map_err(|_|"VIEW0B_SERIALIZE_META")?;
 if let Err(e)=std::fs::write(&meta_path,json){
  let _=std::fs::remove_file(&png_path);return Err(format!("VIEW0B_WRITE_META:{e}"));}
 Ok(meta)
}
#[tauri::command]
pub fn rw_render_viewer_list(caller:WebviewWindow)->Result<Vec<SnapshotMeta>,String>{
 viewer_only(&caller)?;
 let dir=repo(&caller)?;let mut frames=Vec::new();
 for entry in std::fs::read_dir(&dir).map_err(|e|format!("VIEW0B_READ_DIR:{e}"))?{
  let entry=entry.map_err(|e|format!("VIEW0B_DIR_ENTRY:{e}"))?;
  if entry.path().extension().is_some_and(|e|e=="json"){
   if let Ok(meta)=read_meta(&entry.path()){
    if entry.path().file_stem().and_then(|s|s.to_str()).is_some_and(|s|s==meta.id) &&
     dir.join(format!("{}.png",meta.id)).is_file(){frames.push(meta);}
   }
  }
 }
 frames.sort_by(|a,b|b.created_ms.cmp(&a.created_ms).then_with(||b.id.cmp(&a.id)));
 frames.truncate(128);Ok(frames)
}
#[tauri::command]
pub fn rw_render_viewer_load_png(caller:WebviewWindow,id:String)->Result<StoredImage,String>{
 viewer_only(&caller)?;
 if !id_valid(&id){return Err("VIEW0B_SNAPSHOT_ID_INVALID".into())}
 let dir=repo(&caller)?;let meta=read_meta(&dir.join(format!("{id}.json")))?;
 if meta.id!=id{return Err("VIEW0B_META_ID_MISMATCH".into())}
 let png=std::fs::read(dir.join(format!("{id}.png")))
   .map_err(|e|format!("VIEW0B_READ_PNG:{e}"))?;
 check_png(&png,meta.width,meta.height)?;
 Ok(StoredImage{meta,png_base64:encode_base64(&png)})
}
/// VIEW-0C: remove only a viewer-owned capture; no arbitrary paths or editor assets.
#[tauri::command]
pub fn rw_render_viewer_delete(caller:WebviewWindow,id:String)->Result<(),String>{
 viewer_only(&caller)?;
 if !id_valid(&id){return Err("VIEW0C_DELETE_ID_INVALID".into());}
 let dir=repo(&caller)?;let meta_path=dir.join(format!("{id}.json"));
 let meta=read_meta(&meta_path)?;
 if meta.id!=id{return Err("VIEW0C_DELETE_META_MISMATCH".into());}
 let image=dir.join(format!("{id}.png"));
 if !image.is_file(){return Err("VIEW0C_DELETE_IMAGE_NOT_FOUND".into());}
 std::fs::remove_file(&image).map_err(|e|format!("VIEW0C_DELETE_PNG:{e}"))?;
 std::fs::remove_file(&meta_path).map_err(|e|format!("VIEW0C_DELETE_META:{e}"))?;
 Ok(())
}
#[tauri::command]
pub fn rw_render_viewer_export_png(caller:WebviewWindow,id:String)->Result<String,String>{
 viewer_only(&caller)?;
 if !id_valid(&id){return Err("VIEW0B_EXPORT_ID_INVALID".into())}
 let dir=repo(&caller)?;let meta=read_meta(&dir.join(format!("{id}.json")))?;
 if meta.id!=id{return Err("VIEW0B_EXPORT_META_MISMATCH".into());}
 let image=dir.join(format!("{id}.png"));
 let bytes=std::fs::read(&image).map_err(|e|format!("VIEW0B_EXPORT_READ:{e}"))?;
 check_png(&bytes,meta.width,meta.height)?;
 let pictures=caller.app_handle().path().picture_dir().map_err(|e|format!("VIEW0B_PICTURES:{e}"))?;
 let folder=pictures.join("RW_KERNEL_MAX");
 std::fs::create_dir_all(&folder).map_err(|e|format!("VIEW0B_EXPORT_DIRECTORY:{e}"))?;
 let destination=folder.join(format!("{id}.png"));
 std::fs::copy(image,&destination).map_err(|e|format!("VIEW0B_EXPORT_COPY:{e}"))?;
 Ok(destination.to_string_lossy().to_string())
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn ids_and_png_headers_fail_closed(){
  assert!(id_valid("rv-12345-1"));
  for s in ["../a","rv-../../hi","rv-a","rv-1.png"]{assert!(!id_valid(s));}
  assert!(check_png(&[0;40],128,128).is_err());
 }
}
