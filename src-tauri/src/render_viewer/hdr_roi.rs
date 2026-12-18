//! VIEW-0D1 true Progressive physical HDR ROI -> OpenEXR, in Render Viewer ownership.
//! This consumes the existing PFC2D managed GPU-fenced ROI recorder; it does NOT
//! invent a full-frame HDR readback, alter RELAX, or spawn any new GPU session.
use serde::{Deserialize,Serialize};
use std::path::{Path,PathBuf};
use std::sync::atomic::{AtomicU64,Ordering};
use std::time::{SystemTime,UNIX_EPOCH};
use tauri::{Manager,WebviewWindow};
use super::exr;
static NEXT_ID:AtomicU64=AtomicU64::new(1);
const BINS:usize=64;
#[derive(Serialize,Deserialize,Clone)]
#[serde(rename_all="camelCase")]
pub struct HdrRoiReceipt{
 pub contract:String,pub id:String,pub width:u32,pub height:u32,
 pub source_width:u32,pub source_height:u32,pub roi_x:u32,pub roi_y:u32,
 pub spp:u32,pub qa:u32,pub source_hash:u64,pub created_ms:u64,
 pub finite:u32,pub nonfinite:u32,pub above_one:u32,pub negative:u32,
 pub mean:f64,pub maximum:f64,pub p95:f64,pub p99:f64,
 pub center_rgba:[f32;4],pub histogram:Vec<u32>,
 pub color_space:String,pub scope:String,
}
fn viewer_only(window:&WebviewWindow)->Result<(),String>{
 if window.label()=="render-viewer"{Ok(())}else{Err("VIEW0D_VIEWER_ONLY".into())}
}
fn roi_repo(window:&WebviewWindow)->Result<PathBuf,String>{
 let dir=window.app_handle().path().app_local_data_dir().map_err(|e|format!("VIEW0D_DATA_DIR:{e}"))?
  .join("render_viewer").join("hdr_roi");
 std::fs::create_dir_all(&dir).map_err(|e|format!("VIEW0D_CREATE_DIR:{e}"))?;Ok(dir)
}
fn id_valid(id:&str)->bool{
 let Some(s)=id.strip_prefix("rvh-")else{return false};
 (5..=32).contains(&s.len())&&s.bytes().all(|b|b.is_ascii_digit()||b==b'-')
}
fn read_report(report:&serde_json::Value,dir:&Path)->Result<(Vec<u8>,u32,u32,u32,u32,u32,u32),String>{
 if report["schema"]!="RW_PFC2B_CAPTURE_0.1"||report["status"]!="FENCED_CAPTURE"{
  return Err("VIEW0D_CAPTURE_NOT_FENCED".into());
 }
 let roi=report["roi"].as_array().ok_or("VIEW0D_ROI_MISSING")?;
 if roi.len()!=4{return Err("VIEW0D_ROI_INVALID".into());}
 let numbers=roi.iter().map(|v|v.as_u64().and_then(|n|u32::try_from(n).ok()))
  .collect::<Option<Vec<_>>>().ok_or("VIEW0D_ROI_INVALID")?;
 let (x,y,w,h)=(numbers[0],numbers[1],numbers[2],numbers[3]);
 let sw=report["sourceWidth"].as_u64().and_then(|n|u32::try_from(n).ok()).ok_or("VIEW0D_SOURCE_SIZE_INVALID")?;
 let sh=report["sourceHeight"].as_u64().and_then(|n|u32::try_from(n).ok()).ok_or("VIEW0D_SOURCE_SIZE_INVALID")?;
 if w==0||h==0||w>256||h>256||sw==0||sh==0||x.checked_add(w).is_none_or(|v|v>sw)||
 y.checked_add(h).is_none_or(|v|v>sh){return Err("VIEW0D_BOUNDS_INVALID".into());}
 let channels=report["channels"].as_array().ok_or("VIEW0D_CHANNELS_MISSING")?;
 let channel=channels.iter().find(|c|c["name"]=="physical_hdr").ok_or("VIEW0D_PHYSICAL_HDR_MISSING")?;
 if channel["components"]!=4||channel["layout"]!="float32_le_interleaved"{
  return Err("VIEW0D_HDR_LAYOUT_INVALID".into());
 }
 let file=channel["file"].as_str().ok_or("VIEW0D_HDR_FILENAME_INVALID")?;
 if !file.starts_with("pfc2b_spp")||!file.ends_with("_physical_hdr.f32le")||
  !file.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'_'|b'-')){
  return Err("VIEW0D_HDR_FILENAME_INVALID".into());
 }
 let source=dir.join(file);
 if !source.canonicalize().map_err(|e|format!("VIEW0D_HDR_FILE:{e}"))?.starts_with(
  dir.canonicalize().map_err(|e|format!("VIEW0D_HDR_DIRECTORY:{e}"))?){
   return Err("VIEW0D_HDR_FILE_OUTSIDE_CAPTURE".into());
 }
 let raw=std::fs::read(&source).map_err(|e|format!("VIEW0D_HDR_READ:{e}"))?;
 if raw.len()!=w as usize*h as usize*16{return Err("VIEW0D_HDR_BYTES_INVALID".into());}
 Ok((raw,x,y,w,h,sw,sh))
}
fn make_receipt(raw:&[u8],id:String,x:u32,y:u32,w:u32,h:u32,sw:u32,sh:u32,
 spp:u32,qa:u32,source_hash:u64,created_ms:u64)->HdrRoiReceipt{
 let mut values=Vec::with_capacity(w as usize*h as usize);
 let mut finite=0u32;let mut nonfinite=0u32;let mut above_one=0u32;let mut negative=0u32;
 let mut maximum=f64::NEG_INFINITY;let mut sum=0.0f64;let mut center=[0f32;4];
 for (i,px) in raw.chunks_exact(16).enumerate(){
  let rgba=std::array::from_fn(|c|f32::from_le_bytes(px[c*4..c*4+4].try_into().unwrap()));
  if i==(h as usize/2)*w as usize+w as usize/2{center=rgba.map(|v|if v.is_finite(){v}else{0.0});}
  if !rgba.iter().all(|v|v.is_finite()){nonfinite+=1;continue;}
  let l=0.2126f64*rgba[0] as f64+0.7152*rgba[1] as f64+0.0722*rgba[2] as f64;
  if !l.is_finite(){nonfinite+=1;continue;}
  if l<0.0{negative+=1;}if l>1.0{above_one+=1;}
  finite+=1;sum+=l;maximum=maximum.max(l);values.push(l);
 }
 values.sort_by(|a,b|a.total_cmp(b));
 let percentile=|p:f64|->f64{if values.is_empty(){0.0}else{values[((values.len()-1) as f64*p).round() as usize]}};
 let mut histogram=vec![0u32;BINS];
 // 64 log2 luminance stops, bounded [-12,+12], no negative/invalid counts faked as zero.
 for &l in &values{if l>=0.0{
  let stops=if l==0.0{-12.0}else{l.log2()};
  let bin=((stops+12.0)*BINS as f64/24.0).floor().clamp(0.0,(BINS-1) as f64) as usize;
  histogram[bin]+=1;
 }}
 HdrRoiReceipt{contract:"RW_VIEWER_HDR_ROI_0.1".into(),id,width:w,height:h,source_width:sw,source_height:sh,
  roi_x:x,roi_y:y,spp,qa,source_hash,created_ms,finite,nonfinite,above_one,negative,
  mean:if finite==0{0.0}else{sum/finite as f64},maximum:if finite==0{0.0}else{maximum},p95:percentile(0.95),p99:percentile(0.99),
  center_rgba:center,histogram,color_space:"scene-linear-FP32".into(),scope:"LIVE_PROGRESSIVE_ROI_NOT_FULL_FRAME".into()}
}
#[tauri::command]
pub async fn rw_render_viewer_capture_hdr_roi(caller:WebviewWindow,center_u:f32,center_v:f32,size:u32)
 ->Result<HdrRoiReceipt,String>{
 viewer_only(&caller)?;
 if !center_u.is_finite()||!center_v.is_finite()||!(0.0..=1.0).contains(&center_u)||
  !(0.0..=1.0).contains(&center_v)||!matches!(size,64|128|256){return Err("VIEW0D_CAPTURE_INPUT_INVALID".into());}
 let app=caller.app_handle().clone();
 let report=crate::rw_gpu_editor_adapter::managed::rw_gpu_managed_capture_hdr_roi(app.clone(),center_u,center_v,size).await?;
 let directory=report["outputDirectory"].as_str().ok_or("VIEW0D_CAPTURE_PATH_MISSING")?;
 let root=app.path().app_local_data_dir().map_err(|e|format!("VIEW0D_LOCAL_DIR:{e}"))?
  .join("diagnostics").join("pfc2d_managed");
 let source=PathBuf::from(directory).canonicalize().map_err(|e|format!("VIEW0D_CAPTURE_DIRECTORY:{e}"))?;
 if !source.starts_with(root.canonicalize().map_err(|e|format!("VIEW0D_CAPTURE_ROOT:{e}"))?){
  return Err("VIEW0D_CAPTURE_OUTSIDE_NATIVE_STORE".into());
 }
 let (raw,x,y,w,h,sw,sh)=read_report(&report,&source)?;
 let spp=report["spp"].as_u64().and_then(|n|u32::try_from(n).ok()).ok_or("VIEW0D_SPP_INVALID")?;
 let qa=report["qa"].as_u64().and_then(|n|u32::try_from(n).ok()).ok_or("VIEW0D_QA_INVALID")?;
 let source_hash=report["sourceHash"].as_u64().ok_or("VIEW0D_HASH_INVALID")?;
 let ms=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_|"VIEW0D_CLOCK")?.as_millis() as u64;
 let id=format!("rvh-{}-{}",ms,NEXT_ID.fetch_add(1,Ordering::Relaxed));
 let receipt=make_receipt(&raw,id.clone(),x,y,w,h,sw,sh,spp,qa,source_hash,ms);
 let bytes=exr::encode_rgba32f(w,h,&raw)?;
 let dir=roi_repo(&caller)?;
 let exr_file=dir.join(format!("{id}.exr"));let meta_file=dir.join(format!("{id}.json"));
 use std::io::Write;
 let mut writer=std::fs::OpenOptions::new().write(true).create_new(true).open(&exr_file)
   .map_err(|e|format!("VIEW0D_EXR_CREATE:{e}"))?;
 if let Err(e)=writer.write_all(&bytes).and_then(|_|writer.sync_all()){
  let _=std::fs::remove_file(&exr_file);return Err(format!("VIEW0D_EXR_WRITE:{e}"));
 }
 let json=serde_json::to_vec_pretty(&receipt).map_err(|_|"VIEW0D_META_SERIALIZE")?;
 if let Err(e)=std::fs::write(meta_file,json){let _=std::fs::remove_file(&exr_file);return Err(format!("VIEW0D_META_WRITE:{e}"));}
 Ok(receipt)
}
#[tauri::command]
pub fn rw_render_viewer_list_hdr_rois(caller:WebviewWindow)->Result<Vec<HdrRoiReceipt>,String>{
 viewer_only(&caller)?;
 let dir=roi_repo(&caller)?;let mut reports=Vec::new();
 for entry in std::fs::read_dir(&dir).map_err(|e|format!("VIEW0D_LIST:{e}"))?{
  let entry=entry.map_err(|e|format!("VIEW0D_LIST_ENTRY:{e}"))?;
  if entry.path().extension().is_some_and(|e|e=="json"){
   if let Ok(bytes)=std::fs::read(entry.path()){
    if let Ok(report)=serde_json::from_slice::<HdrRoiReceipt>(&bytes){
     if report.contract=="RW_VIEWER_HDR_ROI_0.1"&&id_valid(&report.id)&&
      entry.path().file_stem().and_then(|s|s.to_str())==Some(report.id.as_str())&&
      dir.join(format!("{}.exr",report.id)).is_file(){reports.push(report);}
    }
   }
  }
 }
 reports.sort_by(|a,b|b.created_ms.cmp(&a.created_ms));reports.truncate(32);Ok(reports)
}
#[tauri::command]
pub fn rw_render_viewer_export_hdr_roi(caller:WebviewWindow,id:String)->Result<String,String>{
 viewer_only(&caller)?;if !id_valid(&id){return Err("VIEW0D_EXR_ID_INVALID".into());}
 let dir=roi_repo(&caller)?;
 let receipt:HdrRoiReceipt=serde_json::from_slice(&std::fs::read(dir.join(format!("{id}.json")))
  .map_err(|e|format!("VIEW0D_META_READ:{e}"))?).map_err(|_|"VIEW0D_META_INVALID")?;
 if receipt.id!=id||receipt.contract!="RW_VIEWER_HDR_ROI_0.1"{return Err("VIEW0D_META_ID_MISMATCH".into());}
 let from=dir.join(format!("{id}.exr"));
 let pictures=caller.app_handle().path().picture_dir().map_err(|e|format!("VIEW0D_PICTURES:{e}"))?;
 let target=pictures.join("RW_KERNEL_MAX");std::fs::create_dir_all(&target).map_err(|e|format!("VIEW0D_EXPORT_DIR:{e}"))?;
 let to=target.join(format!("{id}.exr"));std::fs::copy(from,&to).map_err(|e|format!("VIEW0D_EXPORT_COPY:{e}"))?;
 Ok(to.to_string_lossy().to_string())
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn integrity_guards(){
  assert!(id_valid("rvh-12345-1"));assert!(!id_valid("../etc/passwd"));
  assert!(read_report(&serde_json::json!({}),Path::new(".")).is_err());
  let raw=(0..16).flat_map(|_|1.5f32.to_le_bytes()).collect::<Vec<_>>();
  let r=make_receipt(&raw,"rvh-12345-1".into(),0,0,2,2,64,64,1,158,1,2);
  assert_eq!(r.finite,4);assert_eq!(r.above_one,4);assert_eq!(r.histogram.iter().sum::<u32>(),4);
 }
}
