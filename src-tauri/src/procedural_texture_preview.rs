//! CPU-only draft transport. No project mutation, paths, registry, or renderer access.
use std::sync::{Arc,Mutex,OnceLock,atomic::{AtomicBool,Ordering}};
use rw_texture_engine::{parse_builtin_preview,builtin_catalog_report,bake_builtin_draft,EncodedDraft};
use serde_json::json;
use tauri::Manager;
type Active = (String,Arc<AtomicBool>);
static ACTIVE:Mutex<Option<Active>>=Mutex::new(None);
// One opportunistic thumbnail, independent of the foreground lease. Foreground
// admission never waits for a thumbnail; cancellation is cooperative.
static THUMB:Mutex<Option<Active>>=Mutex::new(None);
pub(crate) struct ThumbnailLease;
impl Drop for ThumbnailLease{fn drop(&mut self){if let Ok(mut active)=THUMB.lock(){*active=None;}}}
pub(crate) fn acquire_thumbnail(job_id:String)->Result<(ThumbnailLease,Arc<AtomicBool>),String>{
 if job_id.is_empty()||job_id.len()>96{return Err("PT_BUDGET".into());}
 let active=ACTIVE.lock().map_err(|_|"PT_WORKER_FAILED".to_owned())?;
 let mut thumb=THUMB.lock().map_err(|_|"PT_WORKER_FAILED".to_owned())?;
 if active.is_some()||thumb.is_some(){return Err("PT_BUSY".into());}
 let cancelled=Arc::new(AtomicBool::new(false));*thumb=Some((job_id,cancelled.clone()));Ok((ThumbnailLease,cancelled))
}
pub(crate) struct Lease;
impl Drop for Lease{fn drop(&mut self){if let Ok(mut active)=ACTIVE.lock(){*active=None;}}}
pub(crate) fn editor(window:&tauri::WebviewWindow)->Result<(),String>{if window.label()!="material-editor"{return Err("PT_EDITOR_REQUIRED".into());}Ok(())}
pub(crate) fn acquire_job(job_id:String)->Result<(Lease,Arc<AtomicBool>),String>{
    if job_id.is_empty()||job_id.len()>96{return Err("PT_BUDGET".into());}
    let cancelled=Arc::new(AtomicBool::new(false));
    let mut active=ACTIVE.lock().map_err(|_|"PT_WORKER_FAILED".to_owned())?;
    if active.is_some(){return Err("PT_BUSY".into());}
    if let Ok(thumb)=THUMB.lock(){if let Some((_,flag))=thumb.as_ref(){flag.store(true,Ordering::Relaxed);}}
    *active=Some((job_id,cancelled.clone()));Ok((Lease,cancelled))
}
#[tauri::command]
pub async fn rw_pt_builtin_catalog(window:tauri::WebviewWindow)->Result<serde_json::Value,String>{editor(&window)?;tauri::async_runtime::spawn_blocking(||{static REPORT:OnceLock<serde_json::Value>=OnceLock::new();REPORT.get_or_init(builtin_catalog_report).clone()}).await.map_err(|_|"RW_TG_WORKER_FAILED".into())}
// Local transient wire: u32 LE JSON byte length, UTF-8 receipt, contiguous PNGs.
// Offsets are relative to the start of the PNG payload. Not a Resource package.
pub(crate) fn pack_draft(recipe_id:&str,draft:EncodedDraft)->Result<Vec<u8>,String>{
    pack_draft_with_distance_quality(recipe_id,draft,None)
}
pub(crate) fn pack_draft_with_distance_quality(recipe_id:&str,draft:EncodedDraft,quality:Option<&std::collections::BTreeMap<String,rw_texture_engine::DistanceQuality>>)->Result<Vec<u8>,String>{
    let mut offset=0usize;
    let mut entries=Vec::new();
    for o in &draft.outputs{
        let len=o.png.len();
        if len>5*1024*1024||len<33{return Err("PT_BUDGET".into());}
        entries.push(json!({"id":o.id,"semantic":o.semantic,"encoding":o.encoding,"sha256":o.sha256,"offset":offset,"length":len,"channels":o.channels.iter().map(|r|json!({"min":r.min,"max":r.max,"clipped":r.clipped})).collect::<Vec<_>>()}));
        if let Some(range)=o.height_range{entries.last_mut().expect("entry")["heightRange"]=json!(range);}
        offset=offset.checked_add(len).ok_or_else(||"PT_BUDGET".to_owned())?;
    }
    let mut header=json!({"schema":"rw.pt.draftTransport/1","recipeId":recipe_id,"width":draft.width,"height":draft.height,"profile":draft.profile,"identity":{"scheme":draft.identity.scheme,"recipeSha256":draft.identity.recipe_sha256,"generationSha256":draft.identity.generation_sha256},"outputs":entries});
    if let Some(quality)=quality{header["distanceQuality"]=json!(quality);}
    let receipt=serde_json::to_vec(&header).map_err(|_|"PT_ENCODE".to_owned())?;
    if receipt.len()>32768||offset+receipt.len()+4>32*1024*1024{return Err("PT_BUDGET".into());}
    let mut result=Vec::new();result.try_reserve_exact(4+receipt.len()+offset).map_err(|_|"PT_BUDGET".to_owned())?;
    result.extend_from_slice(&(receipt.len() as u32).to_le_bytes());result.extend_from_slice(&receipt);
    for o in draft.outputs{result.extend_from_slice(&o.png);}
    Ok(result)
}
async fn run_draft(window:tauri::WebviewWindow,job_id:String,request_json:String,all_outputs:bool)->Result<tauri::ipc::Response,String>{
    editor(&window)?;
    if job_id.is_empty()||job_id.len()>96||request_json.len()>32768{return Err("PT_BUDGET".into());}
    let request=parse_builtin_preview(&request_json).map_err(|e|e.to_string())?;
    rw_texture_engine::authoring_builtin_recipe_source(&request.recipe_id).map_err(|e|e.to_string())?;
    let (lease,cancelled)=acquire_job(job_id)?;
    let cache_dir=crate::preview_disk_cache::root(window.app_handle(),crate::preview_disk_cache::Kind::Map);
    let bytes=tauri::async_runtime::spawn_blocking(move||{
        let _lease=lease;
        let result=if all_outputs{
            let draft=bake_builtin_draft(&request,||cancelled.load(Ordering::Relaxed)).map_err(|e|e.to_string())?;
            pack_draft(&request.recipe_id,draft)?
        }else{
            let source=rw_texture_engine::authoring_builtin_recipe_source(&request.recipe_id).map_err(|e|e.to_string())?;
            let raw=serde_json::from_str(source).map_err(|_|"PT_SCHEMA".to_owned())?;
            let plan=rw_texture_engine::prepare_builtin_preview(&request).map_err(|e|e.to_string())?;
            crate::preview_disk_cache::single_map(cache_dir.as_deref(),"builtin",&crate::procedural_texture_production::hash(source.as_bytes()),&raw,&request,&plan,||cancelled.load(Ordering::Relaxed))?
        };
        if cancelled.load(Ordering::Relaxed){return Err("PT_CANCELLED".into());}
        Ok::<Vec<u8>,String>(result)
    }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())??;
    Ok(tauri::ipc::Response::new(bytes))
}
#[tauri::command]
pub async fn rw_pt_preview(window:tauri::WebviewWindow,job_id:String,request_json:String)->Result<tauri::ipc::Response,String>{run_draft(window,job_id,request_json,false).await}
#[tauri::command]
pub async fn rw_pt_bake_draft(window:tauri::WebviewWindow,job_id:String,request_json:String)->Result<tauri::ipc::Response,String>{run_draft(window,job_id,request_json,true).await}
#[tauri::command]
pub fn rw_pt_cancel(window:tauri::WebviewWindow,job_id:String)->Result<(),String>{editor(&window)?;let active=ACTIVE.lock().map_err(|_|"PT_WORKER_FAILED".to_owned())?;if let Some((id,flag))=active.as_ref(){if id==&job_id{flag.store(true,Ordering::Relaxed);}}drop(active);let thumb=THUMB.lock().map_err(|_|"PT_WORKER_FAILED".to_owned())?;if let Some((id,flag))=thumb.as_ref(){if id==&job_id{flag.store(true,Ordering::Relaxed);}}Ok(())}
