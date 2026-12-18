//! VIEW-0D2: one-shot full internal DXR physical_hdr FP32. No tone mapping,
//! SDR inference or second GPU renderer. EXR history belongs to Render Viewer.
use serde::{Deserialize,Serialize};
use std::io::{BufReader,BufWriter,Read,Write};
use std::path::{Path,PathBuf};
use std::sync::atomic::{AtomicU64,Ordering};
use std::time::{Instant,SystemTime,UNIX_EPOCH};
use tauri::{Emitter,Manager,WebviewWindow};
use super::{exr,hdr_preview,screenshot::encode_base64};
static NEXT:AtomicU64=AtomicU64::new(1);
#[derive(Serialize,Deserialize,Clone)]
#[serde(rename_all="camelCase")]
pub struct FinalSamplingStats{pub adaptive:bool,pub sample_min:u32,pub sample_max:u32,pub sample_total:u64,pub converged_pixels:u32}
impl FinalSamplingStats{
 fn valid(&self,pixels:u64,passes:u32)->bool{
  pixels>0&&passes>0&&self.sample_min>=1&&self.sample_min<=self.sample_max&&self.sample_max<=passes&&
  self.sample_total>=u64::from(self.sample_min)*pixels&&self.sample_total<=u64::from(self.sample_max)*pixels&&u64::from(self.converged_pixels)<=pixels&&
  (self.adaptive||(self.sample_min==passes&&self.sample_max==passes&&self.converged_pixels==0&&self.sample_total==pixels*u64::from(passes)))&&
  (self.converged_pixels==0||self.sample_min>=224)
 }
}
#[derive(Serialize,Deserialize,Clone)]
#[serde(rename_all="camelCase")]
pub struct FinalTiming{pub render_elapsed_ms:u64,pub source_build:String,pub denoise_requested:bool,#[serde(default,skip_serializing_if="Option::is_none")]pub denoise_device:Option<String>}
#[derive(Serialize,Deserialize,Clone)]
#[serde(rename_all="camelCase")]
pub struct FinalDenoise{pub backend:String,pub device:String,pub elapsed_ms:u64,#[serde(default,skip_serializing_if="Option::is_none")]pub raw_id:Option<String>}
#[derive(Serialize,Deserialize,Clone)]
#[serde(rename_all="camelCase")]
pub struct HdrFullReceipt{
 pub contract:String,pub id:String,pub width:u32,pub height:u32,
 pub spp:u32,pub qa:u32,pub source_hash:u64,pub created_ms:u64,
 pub finite:u32,pub nonfinite:u32,pub above_one:u32,pub negative:u32,
 pub mean:f64,pub maximum:f64,pub p95:f64,pub p99:f64,
 pub center_rgba:[f32;4],pub histogram:Vec<u32>,
 pub color_space:String,pub scope:String,
 #[serde(default,skip_serializing_if="Option::is_none")]pub final_job_id:Option<u64>,
 #[serde(default,skip_serializing_if="Option::is_none")]pub final_fence:Option<u64>,
 #[serde(default,skip_serializing_if="Option::is_none")]pub final_depth:Option<u32>,
 #[serde(default,skip_serializing_if="Option::is_none")]pub final_sampling:Option<FinalSamplingStats>,
 #[serde(default,skip_serializing_if="Option::is_none")]pub final_timing:Option<FinalTiming>,
 #[serde(default,skip_serializing_if="Option::is_none")]pub final_denoise:Option<FinalDenoise>,
 #[serde(default,skip_serializing_if="Option::is_none")]pub final_denoise_error:Option<String>,
}
fn viewer_only(caller:&WebviewWindow)->Result<(),String>{
 if caller.label()=="render-viewer"{Ok(())}else{Err("VIEW0D2_VIEWER_WINDOW_REQUIRED".into())}
}
fn repository(caller:&WebviewWindow)->Result<PathBuf,String>{
 let dir=caller.app_handle().path().app_local_data_dir()
   .map_err(|e|format!("VIEW0D2_APP_LOCAL:{e}"))?.join("render_viewer").join("hdr_full");
 std::fs::create_dir_all(&dir).map_err(|e|format!("VIEW0D2_CREATE_STORE:{e}"))?;
 Ok(dir)
}
fn id_valid(id:&str)->bool{
 let Some(s)=id.strip_prefix("rvf-") else{return false};
 (5..=32).contains(&s.len())&&s.bytes().all(|b|b.is_ascii_digit()||b==b'-')
}
fn validated_source(report:&serde_json::Value,root:&Path)->Result<(PathBuf,u32,u32,u32,u32,u64),String>{
 if report["schema"]!="RW_VIEWER_HDR_FULL_0.1"||report["status"]!="FENCED_CAPTURE"||
    report["colorSpace"]!="scene-linear-FP32"{return Err("VIEW0D2_REPORT_SCHEMA_INVALID".into());}
 let width=report["sourceWidth"].as_u64().and_then(|v|u32::try_from(v).ok()).ok_or("VIEW0D2_WIDTH")?;
 let height=report["sourceHeight"].as_u64().and_then(|v|u32::try_from(v).ok()).ok_or("VIEW0D2_HEIGHT")?;
 if !exr::valid_full_extent(width,height){return Err("VIEW0D2_FULL_EXTENT_INVALID".into());}
 let roi=report["roi"].as_array().ok_or("VIEW0D2_ROI_MISSING")?;
 if roi.len()!=4||roi[0].as_u64()!=Some(0)||roi[1].as_u64()!=Some(0)||
    roi[2].as_u64()!=Some(u64::from(width))||roi[3].as_u64()!=Some(u64::from(height)){
     return Err("VIEW0D2_NOT_A_FULL_FRAME".into());
 }
 let channels=report["channels"].as_array().ok_or("VIEW0D2_CHANNELS")?;
 if channels.len()!=1||
    (channels[0]["name"]!="physical_hdr"&&channels[0]["name"]!="beauty_hdr")||
    channels[0]["layout"]!="float32_le_interleaved"||channels[0]["components"]!=4{
     return Err("VIEW0D2_NOT_PHYSICAL_HDR_ONLY".into());
 }
 let name=channels[0]["file"].as_str().ok_or("VIEW0D2_FILE_NAME")?;
 if !name.starts_with("viewer_full_spp")||
    !(name.ends_with("_physical_hdr.f32le")||name.ends_with("_beauty_hdr.f32le"))||
     !name.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'_'|b'.'|b'-')){
     return Err("VIEW0D2_FILENAME_REJECTED".into());
 }
 if (channels[0]["name"]=="beauty_hdr")!=name.ends_with("_beauty_hdr.f32le"){
   return Err("VIEW0D3_HDR_CHANNEL_FILENAME_MISMATCH".into());
 }
 let dir=root.canonicalize().map_err(|e|format!("VIEW0D2_CANONICAL_ROOT:{e}"))?;
 let file=root.join(name).canonicalize().map_err(|e|format!("VIEW0D2_CANONICAL_FILE:{e}"))?;
 if !file.starts_with(dir){return Err("VIEW0D2_OUTSIDE_CAPTURE_DIRECTORY".into());}
 let len=std::fs::metadata(&file).map_err(|e|format!("VIEW0D2_RAW_METADATA:{e}"))?.len();
 if len!=width as u64*height as u64*16{return Err("VIEW0D2_RAW_SIZE_MISMATCH".into());}
 let spp=report["spp"].as_u64().and_then(|v|u32::try_from(v).ok()).ok_or("VIEW0D2_SPP")?;
 let qa=report["qa"].as_u64().and_then(|v|u32::try_from(v).ok()).ok_or("VIEW0D2_QA")?;
 let hash=report["sourceHash"].as_u64().ok_or("VIEW0D2_SOURCE_HASH")?;
 Ok((file,width,height,spp,qa,hash))
}
fn scan_stats(path:&Path,w:u32,h:u32,id:String,spp:u32,qa:u32,hash:u64,ms:u64,scope:&str)
 ->Result<HdrFullReceipt,String>{
 let mut reader=BufReader::new(std::fs::File::open(path).map_err(|e|format!("VIEW0D2_SCAN_OPEN:{e}"))?);
 let mut row=vec![0u8;w as usize*16];
 let mut values=Vec::<f32>::with_capacity(w as usize*h as usize);
 let mut bins=vec![0u32;64];let mut finite=0u32;let mut nonfinite=0u32;
 let mut above_one=0u32;let mut negative=0u32;let mut total=0f64;let mut maximum=f64::NEG_INFINITY;
 let mut center=[0f32;4];
 for y in 0..h{
  reader.read_exact(&mut row).map_err(|e|format!("VIEW0D2_SCAN_ROW:{e}"))?;
  for x in 0..w as usize{
   let px=&row[x*16..x*16+16];
   let rgb: [f32;4]=std::array::from_fn(|c|f32::from_le_bytes(px[c*4..c*4+4].try_into().unwrap()));
   if x==w as usize/2&&y==h/2{center=rgb;}
   if rgb.iter().any(|v|!v.is_finite()){nonfinite+=1;continue;}
   let l=rgb[0] as f64*0.2126+rgb[1] as f64*0.7152+rgb[2] as f64*0.0722;
   if !l.is_finite(){nonfinite+=1;continue;}
   if l<0.0{negative+=1;}if l>1.0{above_one+=1;}
   finite+=1;total+=l;maximum=maximum.max(l);
   values.push(l as f32);
   if l>=0.0{
    let stops=if l==0.0{-12.0}else{l.log2()};
    let bin=((stops+12.0)*64.0/24.0).floor().clamp(0.0,63.0) as usize;
    bins[bin]+=1;
   }
  }
 }
 values.sort_unstable_by(|a,b|a.total_cmp(b));
 let pct=|p:f64|if values.is_empty(){0.0}else{
     f64::from(values[((values.len()-1) as f64*p).round() as usize])};
 Ok(HdrFullReceipt{contract:"RW_VIEWER_HDR_FULL_0.1".into(),id,width:w,height:h,spp,qa,
  source_hash:hash,created_ms:ms,finite,nonfinite,above_one,negative,
  mean:if finite==0{0.0}else{total/f64::from(finite)},
  maximum:if finite==0{0.0}else{maximum},p95:pct(0.95),p99:pct(0.99),
  center_rgba:center,histogram:bins,color_space:"scene-linear-FP32".into(),
  scope:scope.into(),final_job_id:None,final_fence:None,final_depth:None,final_sampling:None,final_timing:None,final_denoise:None,final_denoise_error:None})
}
fn read_receipt(dir:&Path,id:&str)->Result<HdrFullReceipt,String>{
 if !id_valid(id){return Err("VIEW0D2_ID_INVALID".into());}
 let bytes=std::fs::read(dir.join(format!("{id}.json"))).map_err(|e|format!("VIEW0D2_METADATA:{e}"))?;
 let item:HdrFullReceipt=serde_json::from_slice(&bytes).map_err(|_|"VIEW0D2_METADATA_JSON_INVALID")?;
 if item.contract!="RW_VIEWER_HDR_FULL_0.1"||!(item.scope=="FULL_INTERNAL_DXR_PROGRESSIVE_PHYSICAL_HDR"||
      item.scope=="FULL_INTERNAL_DXR_PROGRESSIVE_BEAUTY_HDR"||item.scope=="FULL_DXR_FINAL_RAW_HDR"||item.scope=="FULL_DXR_FINAL_DENOISED_HDR")||
    item.id!=id||!exr::valid_full_extent(item.width,item.height){
     return Err("VIEW0D2_METADATA_CONTRACT_INVALID".into());
 }
 let final_scope=matches!(item.scope.as_str(),"FULL_DXR_FINAL_RAW_HDR"|"FULL_DXR_FINAL_DENOISED_HDR");
 if final_scope&&(item.final_job_id.unwrap_or(0)==0||item.final_fence.unwrap_or(0)==0||!matches!(item.final_depth,Some(1..=12))||item.qa!=0||item.spp<16||item.spp>16384||item.spp%16!=0||item.nonfinite!=0){return Err("FINAL_METADATA_INVALID".into());}
 if let Some(s)=&item.final_sampling{if !final_scope||!s.valid(u64::from(item.width)*u64::from(item.height),item.spp){return Err("FINAL_SAMPLING_METADATA_INVALID".into());}}
 if item.final_denoise.is_some()!=(item.scope=="FULL_DXR_FINAL_DENOISED_HDR")||item.final_timing.is_some()&&!final_scope{return Err("FINAL_RESULT_METADATA_INVALID".into());}
 if let Some(d)=&item.final_denoise{if d.raw_id.as_deref().is_some_and(|id|!id_valid(id)||id==item.id.as_str())||!item.final_timing.as_ref().is_some_and(|t|t.denoise_requested)||(!matches!(d.device.as_str(),"CPU"|"CUDA")||item.final_timing.as_ref().and_then(|t|t.denoise_device.as_deref()).unwrap_or("CPU")!=d.device.as_str())||d.backend.len()>128{return Err("FINAL_DENOISE_METADATA_INVALID".into());}}
 Ok(item)
}
// The JSON attribute is exactly reproducible from our immutable receipt; the
// legacy path is unchanged. Use a string for the u64 hash to avoid JS rounding.
fn embedded_metadata(r:&HdrFullReceipt)->Result<Option<String>,String>{
 if r.final_timing.is_none(){return Ok(None);}
 let value=serde_json::json!({"schema":"RW_FINAL_IMAGE_METADATA_0.1","id":r.id,"width":r.width,"height":r.height,
  "colorSpace":r.color_space,"scope":r.scope,"createdMs":r.created_ms,"sourceHash":r.source_hash.to_string(),"jobId":r.final_job_id,"fence":r.final_fence,
  "maxSpp":r.spp,"depth":r.final_depth,"sampling":r.final_sampling,"timing":r.final_timing,"denoise":r.final_denoise,"denoiseError":r.final_denoise_error});
 serde_json::to_string(&value).map(Some).map_err(|_|"FINAL_EXR_METADATA_SERIALIZE".into())
}
#[tauri::command]
pub async fn rw_render_viewer_capture_hdr_full(caller:WebviewWindow)->Result<HdrFullReceipt,String>{
 capture_hdr_kind(caller,false).await
}
#[tauri::command]
pub async fn rw_render_viewer_capture_hdr_beauty(caller:WebviewWindow)->Result<HdrFullReceipt,String>{
 capture_hdr_kind(caller,true).await
}
async fn capture_hdr_kind(caller:WebviewWindow,beauty:bool)->Result<HdrFullReceipt,String>{
 viewer_only(&caller)?;
 let app=caller.app_handle().clone();
 let report=if beauty{crate::rw_gpu_editor_adapter::managed::capture_viewer_hdr_beauty(app).await?}
 else{crate::rw_gpu_editor_adapter::managed::capture_viewer_hdr_full(app).await?};
 import_fenced_hdr(caller,report,beauty,false).await
}
// FINAL settings remain main-only. Viewer reads transient previews and may cancel the same job.
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
struct FinalLivePreview{samples:u32,width:u32,height:u32,rgba_base64:String,noise_proxy:Option<f32>,mean_spp:Option<f64>,converged_fraction:Option<f64>}
struct FinalLiveState{
 serial:u64,phase:&'static str,job_id:u64,samples:u32,target_spp:u32,width:u32,height:u32,
 preview:Option<FinalLivePreview>,receipt:Option<HdrFullReceipt>,error:String,preview_error:String,
 started:Instant,render_elapsed_ms:Option<u64>,finished_ms:Option<u64>,denoise_requested:bool,denoise_device:rw_kernel_gpu::final_denoise::DenoiseDevice,
}
static FINAL_LIVE_SERIAL:AtomicU64=AtomicU64::new(1);
static FINAL_LIVE:std::sync::Mutex<Option<FinalLiveState>>=std::sync::Mutex::new(None);
fn begin_final_live(settings:crate::rw_gpu_editor_adapter::managed::FinalSettings,denoise_requested:bool,denoise_device:rw_kernel_gpu::final_denoise::DenoiseDevice)->Result<(),String>{
 let mut guard=FINAL_LIVE.lock().map_err(|_|"FINAL_LIVE_LOCK")?;
 *guard=Some(FinalLiveState{serial:FINAL_LIVE_SERIAL.fetch_add(1,Ordering::Relaxed),phase:"queued",job_id:0,samples:0,
 target_spp:settings.spp,width:settings.width,height:settings.height,preview:None,receipt:None,error:String::new(),preview_error:String::new(),started:Instant::now(),render_elapsed_ms:None,finished_ms:None,denoise_requested,denoise_device});Ok(())
}
// RVP1 is a bounded, atomically published little-endian FP32 preview, not an EXR or an image history record.
fn decode_final_live(bytes:&[u8],accepted_samples:u32)->Result<Option<FinalLivePreview>,String>{
 if bytes.len()<20||(&bytes[..4]!=b"RVP1"&& &bytes[..4]!=b"RVP2"){return Err("FINAL_LIVE_HEADER".into());}
 let extended=&bytes[..4]==b"RVP2";let trailer=if extended{28}else{4};
 let u=|offset:usize|u32::from_le_bytes(bytes[offset..offset+4].try_into().unwrap());
 let (w,h,samples)=(u(4),u(8),u(12));
 if w==0||h==0||w>960||h>960||samples==0||bytes.len()!=16+trailer+(w as usize*h as usize*16){return Err("FINAL_LIVE_EXTENT".into());}
 if samples>accepted_samples{return Ok(None);}
 let mut rgba=Vec::with_capacity(w as usize*h as usize*4);
 for pixel in bytes[16..bytes.len()-trailer].chunks_exact(16){
  for offset in [0usize,4,8]{rgba.push(hdr_preview::display_byte(f32::from_le_bytes(pixel[offset..offset+4].try_into().unwrap()),1.0));}
  rgba.push(255);
 }
 let tail=bytes.len()-trailer;
 let noise=f32::from_le_bytes(bytes[tail..tail+4].try_into().unwrap());
 let (mean_spp,converged_fraction)=if extended{
  let pixels=u(tail+16);let total=u64::from_le_bytes(bytes[tail+20..tail+28].try_into().unwrap());
  let stats=FinalSamplingStats{adaptive:true,sample_min:u(tail+4),sample_max:u(tail+8),sample_total:total,converged_pixels:u(tail+12)};
  if pixels>8_400_000||!stats.valid(u64::from(pixels),samples){return Err("FINAL_LIVE_COUNTS".into());}
  (Some(total as f64/f64::from(pixels)),Some(f64::from(stats.converged_pixels)/f64::from(pixels)))
 }else{(None,None)};
 Ok(Some(FinalLivePreview{samples,width:w,height:h,rgba_base64:encode_base64(&rgba),noise_proxy:if noise.is_finite()&&noise>=0.0{Some(noise)}else{None},mean_spp,converged_fraction}))
}
// Invoked by the existing blocking final-job monitor after the native fenced sample receipt.
// Missing/failed preview files are diagnostic only; they cannot turn a valid RAW job into a failure.
pub(crate) fn publish_final_live(dir:&Path,status:&crate::rw_gpu_editor_adapter::managed::FinalStatus){
 let path=dir.join("final_live.rgba32f");
 let mut preview=None;let mut warning=None;
 if matches!(status.state,1|2)&&path.is_file(){
  let decoded=(||->Result<Option<FinalLivePreview>,String>{
   let size=std::fs::metadata(&path).map_err(|e|format!("FINAL_LIVE_METADATA:{e}"))?.len();
   if size>44+960*960*16{return Err("FINAL_LIVE_SIZE".into());}
   let bytes=std::fs::read(&path).map_err(|e|format!("FINAL_LIVE_READ:{e}"))?;
   decode_final_live(&bytes,status.samples)
  })();
  match decoded{Ok(Some(value))=>{preview=Some(value);let _=std::fs::remove_file(&path);},Ok(None)=>{},Err(e)=>{warning=Some(e);let _=std::fs::remove_file(&path);}}
 }
 if let Ok(mut guard)=FINAL_LIVE.lock(){if let Some(live)=guard.as_mut(){
  if live.job_id!=0&&live.job_id!=status.job_id{return;}
  live.job_id=status.job_id;live.samples=status.samples;
  if status.state>=3&&live.render_elapsed_ms.is_none(){live.render_elapsed_ms=Some(live.started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64);}
  live.phase=match status.state{1=>"queued",2=>"rendering",3=>"saving",4=>"cancelling",5=>"failing",_=>"queued"};
  if let Some(value)=preview{if live.preview.as_ref().map_or(true,|p|p.samples<value.samples){live.preview=Some(value);live.preview_error.clear();}}
  if let Some(e)=warning{live.preview_error=e;}
 }}
}
fn finish_final_live(result:&Result<HdrFullReceipt,String>){
 if let Ok(mut guard)=FINAL_LIVE.lock(){if let Some(live)=guard.as_mut(){match result{
  Ok(r)=>{live.phase="complete";live.samples=r.spp;live.receipt=Some(r.clone());},
  Err(e)=>{live.phase=if e.contains("CANCELLED"){"cancelled"}else{"failed"};live.error=e.clone();}
 }live.finished_ms=Some(live.started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64);live.preview=None;}}
}
#[tauri::command]
pub fn rw_render_viewer_final_live(caller:WebviewWindow,serial:u64,after_sample:u32)->Result<serde_json::Value,String>{
 viewer_only(&caller)?;
 let guard=FINAL_LIVE.lock().map_err(|_|"FINAL_LIVE_LOCK")?;
 let Some(live)=guard.as_ref() else{return Ok(serde_json::json!({"serial":0,"phase":"idle"}));};
 let preview=live.preview.as_ref().filter(|p|live.serial!=serial||p.samples>after_sample);
 Ok(serde_json::json!({"serial":live.serial,"phase":live.phase,"jobId":live.job_id,"samples":live.samples,"targetSpp":live.target_spp,
  "width":live.width,"height":live.height,"elapsedMs":live.finished_ms.unwrap_or_else(||live.started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64),"renderElapsedMs":live.render_elapsed_ms,"denoiseDevice":if live.denoise_requested{Some(live.denoise_device.label())}else{None},"preview":preview,"receipt":live.receipt.as_ref(),"error":live.error,"previewError":live.preview_error}))
}
// Only main can CREATE a render job and own its settings.
fn final_settings_only(caller:&WebviewWindow)->Result<(),String>{
 if caller.label()=="main"{Ok(())}else{Err("FINAL_MAIN_SETTINGS_REQUIRED".into())}
}
static FINAL_BUSY:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
struct FinalGuard;
impl Drop for FinalGuard{fn drop(&mut self){FINAL_BUSY.store(false,Ordering::Release);}}
#[tauri::command]
pub async fn rw_render_viewer_final_render(caller:WebviewWindow,settings:crate::rw_gpu_editor_adapter::managed::FinalSettings,denoise:Option<bool>,denoise_device:Option<String>)->Result<HdrFullReceipt,String>{
 final_settings_only(&caller)?;
 let device=rw_kernel_gpu::final_denoise::DenoiseDevice::parse(denoise_device.as_deref().unwrap_or("CPU"))?;
 if FINAL_BUSY.swap(true,Ordering::AcqRel){return Err("FINAL_JOB_ALREADY_ACTIVE".into());}
 let _guard=FinalGuard;
 begin_final_live(settings,denoise.unwrap_or(false),device)?;
 let app=caller.app_handle().clone();
 let result=async {
  let report=crate::rw_gpu_editor_adapter::managed::run_final(app.clone(),settings,denoise.unwrap_or(false)).await?;
  import_fenced_hdr(caller,report,false,true).await
 }.await;
 finish_final_live(&result);
 // A missed UI event does not invalidate an already persisted image; the live poll recovers it.
 if let Ok(receipt)=&result{let _=app.emit_to("render-viewer","rw-final-render-complete",receipt);}
 result
}
#[tauri::command]
pub async fn rw_render_viewer_final_status(caller:WebviewWindow)->Result<crate::rw_gpu_editor_adapter::managed::FinalStatus,String>{
 final_settings_only(&caller)?;let app=caller.app_handle().clone();
 tauri::async_runtime::spawn_blocking(move||crate::rw_gpu_editor_adapter::managed::final_status(&app)).await.map_err(|e|format!("FINAL_STATUS_JOIN:{e}"))?
}
#[tauri::command]
pub async fn rw_render_viewer_final_cancel(caller:WebviewWindow,job_id:u64)->Result<(),String>{
 if caller.label()!="main"{viewer_only(&caller)?;}let app=caller.app_handle().clone();
 tauri::async_runtime::spawn_blocking(move||crate::rw_gpu_editor_adapter::managed::final_cancel(&app,job_id)).await.map_err(|e|format!("FINAL_CANCEL_JOIN:{e}"))?
}
fn validated_guides(report:&serde_json::Value,dir:&Path,w:u32,h:u32,spp:u32)->Result<(PathBuf,PathBuf),String>{
 let guides=&report["finalGuides"];
 if guides["schema"]!="RW_FINAL_PRIMARY_GUIDES_0.1"||guides["layout"]!="float32_le_rgba"{return Err("FINAL_GUIDES_CONTRACT".into());}
 let get=|name:&str|->Result<PathBuf,String>{
  let expected=format!("viewer_full_spp{spp}_qa0_final_{name}.f32le");
  if guides[name].as_str()!=Some(expected.as_str()){return Err("FINAL_GUIDE_FILENAME".into());}
  let path=dir.join(expected).canonicalize().map_err(|e|format!("FINAL_GUIDE_PATH:{e}"))?;
  if !path.starts_with(dir)||std::fs::metadata(&path).map_err(|e|e.to_string())?.len()!=u64::from(w)*u64::from(h)*16{return Err("FINAL_GUIDE_SIZE_OR_PATH".into());}
  Ok(path)
 };
 Ok((get("albedo")?,get("normal")?))
}
fn persist_full(target:&Path,raw:&Path,receipt:&HdrFullReceipt)->Result<(),String>{
 let id=&receipt.id;let (w,h)=(receipt.width,receipt.height);
 let exr_path=target.join(format!("{id}.exr"));
 let metadata=embedded_metadata(receipt)?;
 let mut reader=BufReader::new(std::fs::File::open(raw).map_err(|e|format!("VIEW0D2_SOURCE:{e}"))?);
 let file=std::fs::OpenOptions::new().create_new(true).write(true).open(&exr_path).map_err(|e|format!("VIEW0D2_EXR_OPEN:{e}"))?;
 let result=(||->Result<(),String>{
  let mut output=BufWriter::new(file);
  exr::write_full_rgba32f_metadata(w,h,&mut reader,&mut output,metadata.as_deref())?;
  output.flush().map_err(|e|format!("VIEW0D2_EXR_FLUSH:{e}"))?;
  let f=output.into_inner().map_err(|e|format!("VIEW0D2_EXR_CLOSE:{e}"))?;
  f.sync_all().map_err(|e|format!("VIEW0D2_EXR_SYNC:{e}"))?;
  let meta=serde_json::to_vec_pretty(receipt).map_err(|_|"VIEW0D2_META_SERIALIZE")?;
  let pending=target.join(format!("{id}.json.part"));
  std::fs::write(&pending,meta).map_err(|e|format!("VIEW0D2_META_WRITE:{e}"))?;
  std::fs::rename(&pending,target.join(format!("{id}.json"))).map_err(|e|format!("VIEW0D2_META_PUBLISH:{e}"))?;
  Ok(())
 })();
 if result.is_err(){let _=std::fs::remove_file(&exr_path);let _=std::fs::remove_file(target.join(format!("{id}.json.part")));}
 result
}
async fn import_fenced_hdr(caller:WebviewWindow,report:serde_json::Value,beauty:bool,final_job:bool)->Result<HdrFullReceipt,String>{
 let origin=report["outputDirectory"].as_str().ok_or("VIEW0D2_DIRECTORY_MISSING")?;
 let local=caller.app_handle().path().app_local_data_dir().map_err(|e|format!("VIEW0D2_LOCAL:{e}"))?;
 let allowed=local.join("diagnostics").join("hdr_full_managed").canonicalize()
  .map_err(|e|format!("VIEW0D2_ALLOWED_ROOT:{e}"))?;
 let directory=PathBuf::from(origin).canonicalize().map_err(|e|format!("VIEW0D2_CAPTURE_PATH:{e}"))?;
 if !directory.starts_with(&allowed){return Err("VIEW0D2_CAPTURE_OUTSIDE_ROOT".into());}
 let (raw,w,h,spp,qa,hash)=validated_source(&report,&directory)?;
 let beauty_actual=report["channels"][0]["name"]=="beauty_hdr";
 if beauty_actual!=beauty{return Err("VIEW0D3_CAPTURE_VARIANT_MISMATCH".into());}
 let final_metadata=if final_job{
  let job=report["finalJobId"].as_u64().filter(|v|*v>0).ok_or("FINAL_IMPORT_JOB_ID")?;
  let fence=report["finalFence"].as_u64().filter(|v|*v>0).ok_or("FINAL_IMPORT_FENCE")?;
  let depth=report["finalDepth"].as_u64().filter(|v|(1..=12).contains(v)).ok_or("FINAL_IMPORT_DEPTH")? as u32;
  let sampling:FinalSamplingStats=serde_json::from_value(report.clone()).map_err(|_|"FINAL_IMPORT_SAMPLING")?;
  if !sampling.valid(u64::from(w)*u64::from(h),spp){return Err("FINAL_IMPORT_SAMPLING_INVALID".into());}
  let live=FINAL_LIVE.lock().map_err(|_|"FINAL_LIVE_LOCK")?;
  let live=live.as_ref().filter(|x|x.job_id==job).ok_or("FINAL_TIMING_JOB_MISMATCH")?;
  let timing=FinalTiming{render_elapsed_ms:live.render_elapsed_ms.ok_or("FINAL_TIMING_MISSING")?,source_build:serde_json::from_str::<serde_json::Value>(include_str!("../../../SOURCE_IDENTITY.json")).map_err(|_|"FINAL_BUILD_IDENTITY")?["build"].as_str().ok_or("FINAL_BUILD_ID")?.to_owned(),denoise_requested:live.denoise_requested,denoise_device:if live.denoise_requested{Some(live.denoise_device.label().into())}else{None}};
  Some((job,fence,depth,sampling,timing))
 }else{None};
 let scope=if final_job{"FULL_DXR_FINAL_RAW_HDR"}else if beauty{"FULL_INTERNAL_DXR_PROGRESSIVE_BEAUTY_HDR"}
   else{"FULL_INTERNAL_DXR_PROGRESSIVE_PHYSICAL_HDR"}.to_owned();
 let now=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_|"VIEW0D2_CLOCK")?.as_millis() as u64;
 let id=format!("rvf-{}-{}",now,NEXT.fetch_add(1,Ordering::Relaxed));
 let target=repository(&caller)?;
 // Blocking disk/CPU work never runs on the WebView/Tauri UI executor.
 let result=tauri::async_runtime::spawn_blocking(move||{
  let mut receipt=scan_stats(&raw,w,h,id.clone(),spp,qa,hash,now,&scope)?;
  if let Some((job,fence,depth,sampling,timing))=final_metadata{
   if receipt.nonfinite!=0{return Err("FINAL_HDR_NONFINITE".into());}
   receipt.final_job_id=Some(job);receipt.final_fence=Some(fence);receipt.final_depth=Some(depth);receipt.final_sampling=Some(sampling);receipt.final_timing=Some(timing);
  }
  let requested=receipt.final_timing.as_ref().is_some_and(|t|t.denoise_requested);
  // S130: fenced RAW stays in the private capture directory until the selected
  // result commits. Successful denoising publishes exactly one history item.
  // Any denoiser or denoised-save failure publishes RAW instead.
  let mut denoised=None;
  if requested{
   if let Ok(mut state)=FINAL_LIVE.lock(){if let Some(live)=state.as_mut(){live.phase="denoising";}}
   let started=Instant::now();
   let out=directory.join("final_oidn.rgba32f");
   let result=(||->Result<HdrFullReceipt,String>{
    let (albedo,normal)=validated_guides(&report,&directory,w,h,spp)?;
    let device=rw_kernel_gpu::final_denoise::DenoiseDevice::parse(receipt.final_timing.as_ref().and_then(|t|t.denoise_device.as_deref()).unwrap_or("CPU"))?;
    rw_kernel_gpu::final_denoise::denoise_final(&raw,&albedo,&normal,&out,w,h,device)?;
    let elapsed=started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
    let denoised_ms=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_|"FINAL_DENOISE_CLOCK")?.as_millis() as u64;
    let denoised_id=format!("rvf-{}-{}",denoised_ms,NEXT.fetch_add(1,Ordering::Relaxed));
    let mut d=scan_stats(&out,w,h,denoised_id,spp,qa,hash,denoised_ms,"FULL_DXR_FINAL_DENOISED_HDR")?;
    if d.nonfinite!=0{return Err("FINAL_OIDN_NONFINITE".into());}
    d.final_job_id=receipt.final_job_id;d.final_fence=receipt.final_fence;d.final_depth=receipt.final_depth;
    d.final_sampling=receipt.final_sampling.clone();d.final_timing=receipt.final_timing.clone();
    d.final_denoise=Some(FinalDenoise{backend:format!("OIDN {} HIGH",rw_kernel_gpu::final_denoise::OIDN_VERSION),device:device.label().into(),elapsed_ms:elapsed,raw_id:None});
    Ok(d)
   })();
   match result{Ok(d)=>denoised=Some((d,out)),Err(e)=>receipt.final_denoise_error=Some(e.chars().take(512).collect())}
  }
  if let Ok(mut state)=FINAL_LIVE.lock(){if final_job{if let Some(live)=state.as_mut(){live.phase="saving";}}}
  let result=if let Some((d,path))=denoised{
   match persist_full(&target,&path,&d){Ok(())=>d,Err(e)=>{
     receipt.final_denoise_error=Some(format!("FINAL_DENOISED_SAVE:{e}").chars().take(512).collect());
     persist_full(&target,&raw,&receipt)?;
     receipt
   }}
  }else{persist_full(&target,&raw,&receipt)?;receipt};
  // Keep only immutable EXR+metadata in Viewer history, not duplicate large FP32 files.
  let _=std::fs::remove_dir_all(directory);
  Ok(result)
 }).await.map_err(|e|format!("VIEW0D2_DISK_JOIN:{e}"))?;
 result
}
#[tauri::command]
pub fn rw_render_viewer_list_hdr_full(caller:WebviewWindow)->Result<Vec<HdrFullReceipt>,String>{
 viewer_only(&caller)?;let dir=repository(&caller)?;let mut items=Vec::new();
 for entry in std::fs::read_dir(&dir).map_err(|e|format!("VIEW0D2_LIST:{e}"))?{
  let entry=entry.map_err(|e|format!("VIEW0D2_LIST_ENTRY:{e}"))?;
  if entry.path().extension().is_some_and(|x|x=="json"){
   if let Some(id)=entry.path().file_stem().and_then(|x|x.to_str()){
    if let Ok(meta)=read_receipt(&dir,id){
     if dir.join(format!("{id}.exr")).is_file(){items.push(meta);}
    }
   }
  }
 }
 items.sort_by(|a,b|b.created_ms.cmp(&a.created_ms).then_with(||b.final_denoise.is_some().cmp(&a.final_denoise.is_some())).then_with(||b.id.cmp(&a.id)));items.truncate(32);Ok(items)
}
#[tauri::command]
pub fn rw_render_viewer_export_hdr_full(caller:WebviewWindow,id:String)->Result<String,String>{
 viewer_only(&caller)?;let dir=repository(&caller)?;let _=read_receipt(&dir,&id)?;
 let to_dir=caller.app_handle().path().picture_dir().map_err(|e|format!("VIEW0D2_PICTURES:{e}"))?
  .join("RW_KERNEL_MAX");
 std::fs::create_dir_all(&to_dir).map_err(|e|format!("VIEW0D2_EXPORT_DIR:{e}"))?;
 let target=to_dir.join(format!("{id}.exr"));
 std::fs::copy(dir.join(format!("{id}.exr")),&target).map_err(|e|format!("VIEW0D2_EXPORT_COPY:{e}"))?;
 Ok(target.to_string_lossy().into_owned())
}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct HdrPreviewReceipt{
 pub contract:&'static str,pub id:String,pub width:u32,pub height:u32,
 pub preview_width:u32,pub preview_height:u32,pub exposure:f32,
 pub rgba_base64:String,pub color_space:&'static str,
}
/// Render a bounded SDR *display preview* from stored FP32 EXR. Does not touch GPU/EXR.
#[tauri::command]
pub async fn rw_render_viewer_preview_hdr_full(caller:WebviewWindow,id:String,exposure:f32,thumbnail:Option<bool>)
 ->Result<HdrPreviewReceipt,String>{
 viewer_only(&caller)?;
 if !exposure.is_finite()||!(-8.0..=8.0).contains(&exposure){return Err("VIEW0D2_PREVIEW_EXPOSURE_INVALID".into());}
 let dir=repository(&caller)?;let meta=read_receipt(&dir,&id)?;
 let exr=dir.join(format!("{id}.exr"));
 tauri::async_runtime::spawn_blocking(move||{
  let mut file=std::fs::File::open(&exr).map_err(|e|format!("VIEW0D2_PREVIEW_OPEN:{e}"))?;
  let metadata=embedded_metadata(&meta)?;
  let (pw,ph,rgba)=hdr_preview::render_exr_preview_metadata(&mut file,meta.width,meta.height,exposure,thumbnail.unwrap_or(false),metadata.as_deref())?;
  Ok(HdrPreviewReceipt{contract:"RW_VIEWER_HDR_PREVIEW_0.1",id,
    width:meta.width,height:meta.height,preview_width:pw,preview_height:ph,
    exposure,rgba_base64:encode_base64(&rgba),color_space:"sRGB-ACES-preview-not-linear"})
 }).await.map_err(|e|format!("VIEW0D2_PREVIEW_JOIN:{e}"))?
}
/// Removes only the specific EXR and matching metadata under Viewer-owned storage.
#[tauri::command]
pub fn rw_render_viewer_delete_hdr_full(caller:WebviewWindow,id:String)->Result<(),String>{
 viewer_only(&caller)?;let dir=repository(&caller)?;let _=read_receipt(&dir,&id)?;
 let exr=dir.join(format!("{id}.exr"));
 if !exr.is_file(){return Err("VIEW0D2_DELETE_EXR_MISSING".into());}
 std::fs::remove_file(&exr).map_err(|e|format!("VIEW0D2_DELETE_EXR:{e}"))?;
 std::fs::remove_file(dir.join(format!("{id}.json"))).map_err(|e|format!("VIEW0D2_DELETE_META:{e}"))?;
 Ok(())
}
#[tauri::command]
pub fn rw_render_viewer_inspect_hdr_full(caller:WebviewWindow,id:String,x:u32,y:u32)->Result<[f32;4],String>{
 viewer_only(&caller)?;let dir=repository(&caller)?;let meta=read_receipt(&dir,&id)?;
 let mut file=std::fs::File::open(dir.join(format!("{id}.exr")))
  .map_err(|e|format!("VIEW0D2_INSPECT_EXR:{e}"))?;
 let metadata=embedded_metadata(&meta)?;
 exr::read_full_pixel_metadata(meta.width,meta.height,&mut file,x,y,metadata.as_deref())
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn final_live_decoder_checks_fenced_count_and_extent(){
  let mut bytes=b"RVP1".to_vec();for u in [1u32,1,3]{bytes.extend(u.to_le_bytes());}
  for f in [2.0f32,0.5,0.25,1.0,0.4]{bytes.extend(f.to_le_bytes());}
  assert!(decode_final_live(&bytes,2).unwrap().is_none());let p=decode_final_live(&bytes,3).unwrap().unwrap();
  assert_eq!((p.width,p.height,p.samples),(1,1,3));assert_eq!(p.noise_proxy,Some(0.4));
  assert!(decode_final_live(&bytes[..bytes.len()-1],3).is_err());
 }
 #[test]fn adaptive_live_decoder_checks_actual_counts(){
  let mut bytes=b"RVP2".to_vec();for u in [1u32,1,512]{bytes.extend(u.to_le_bytes());}
  for f in [2.0f32,0.5,0.25,1.0,0.4]{bytes.extend(f.to_le_bytes());}
  for u in [224u32,512,1,2]{bytes.extend(u.to_le_bytes());}bytes.extend(736u64.to_le_bytes());
  assert!(decode_final_live(&bytes,511).unwrap().is_none());let p=decode_final_live(&bytes,512).unwrap().unwrap();
  assert_eq!(p.mean_spp,Some(368.0));assert_eq!(p.converged_fraction,Some(0.5));
  let end=bytes.len();bytes[end-8..end].copy_from_slice(&1u64.to_le_bytes());assert!(decode_final_live(&bytes,512).is_err());
 }
 #[test]fn id_and_metadata_guards(){
  assert!(id_valid("rvf-123456-1"));assert!(!id_valid("../../exploit"));
  assert!(validated_source(&serde_json::json!({}),Path::new(".")).is_err());
  assert!(!exr::valid_full_extent(4096,4096));
 }
}
