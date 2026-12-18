//! SC-5b: derived, bounded local PNG cache. No project writes or arbitrary paths.
//! Exact source authorization and planning precede every disk hit. A hit never evaluates fields.
//! RC304: persistent app-local data v2 storage, lazy read-through of legacy OS cache, exact v1 key retained.
use crate::{procedural_texture_preview::{editor,acquire_thumbnail},procedural_texture_production::{hash,hex64},rw_pilot_session::PilotSessionState,texture_recipe_catalog as catalog,texture_composite_host::resolve_pcs_inputs};
use rw_texture_engine::{BuiltinPreviewRequest,Plan};
use serde_json::{json,Value};
use std::{fs,io::{Read,Write},path::{Path,PathBuf},sync::atomic::{AtomicU64,Ordering},time::SystemTime};
use tauri::Manager;
const SIDE:u32=128;
const MAX_PNG:u64=128*1024;
const MAX_BYTES:u64=128*1024*1024;
const MAX_ENTRIES:usize=1024;
const POLICY:&str="rw.pt.recipeThumbnail/1";
static TEMP:AtomicU64=AtomicU64::new(0);
fn invalid()->String{"PT_THUMBNAIL_INVALID".into()}
fn canonical_request(id:&str,raw:&Value)->Result<(BuiltinPreviewRequest,String),String>{
 let outputs=raw["outputs"].as_array().ok_or_else(invalid)?;
 // Formed sheet color is intentionally unlit; prefer real normal-map structure.
 let priority=if matches!(raw["presentation"]["category"].as_str(),Some("Formed & Embossed Sheets"|"Fasteners"|"Joints, Seams & Seals"|"Industrial Panels"|"Ventilation & Cooling"|"Aviation Surfaces")){["normalTS","height","baseColor","color","colorAlpha","mask"]}else{["baseColor","color","colorAlpha","mask","normalTS","height"]};
 let o=priority.iter().find_map(|s|outputs.iter().find(|o|o["semantic"].as_str()==Some(*s))).or_else(||outputs.first()).ok_or_else(invalid)?;
 let tile:[f64;2]=serde_json::from_value(raw["tile"]["defaultSizeMm"].clone()).map_err(|_|invalid())?;
 if !tile.iter().all(|v|v.is_finite()&&(0.1..=100000.).contains(v)){return Err(invalid());}
 let [x,y]=tile;let (width,height)=if x>=y{(SIDE,((SIDE as f64*y/x).round() as u32).max(1))}else{(((SIDE as f64*x/y).round() as u32).max(1),SIDE)};
 Ok((BuiltinPreviewRequest{recipe_id:id.to_owned(),overrides:Default::default(),seed:0,tile_size_mm:tile,width,height,output:o["id"].as_str().ok_or_else(invalid)?.to_owned()},o["encoding"].as_str().ok_or_else(invalid)?.to_owned()))
}
// Native-owned bundled PCS example, not a catalog revision or an IPC recipe payload.
fn pcs_example_thumbnail_plan(id:&str,example:&str,seed:u32)->Result<(BuiltinPreviewRequest,String,Plan,String),String>{
 let v=crate::texture_graph::pcs_example_source(example)?;
 if v["outputs"].as_array().map(Vec::len)!=Some(1){return Err(invalid());}
 let raw=v.to_string();let(mut q,encoding)=canonical_request(id,&v)?;q.seed=seed;
 let plan=crate::texture_graph::pcs_editor_plan(&raw,q.width,q.height,q.seed)?;
 Ok((q,encoding,plan,hash(raw.as_bytes())))
}
fn cache_key(scope:&str,source:&str,plan:&Plan)->String{
 let material=json!([POLICY,scope,source,plan.semantic_identity().generation_sha256,hash(include_bytes!("../../Cargo.lock"))]);
 hash(material.to_string().as_bytes())[7..].to_owned()
}
fn valid_png(png:&[u8],q:&BuiltinPreviewRequest,encoding:&str,plan:&Plan)->bool{valid_png_limit(png,q,encoding,plan,MAX_PNG)}
pub(crate) fn valid_png_limit(png:&[u8],q:&BuiltinPreviewRequest,encoding:&str,plan:&Plan,max_png:u64)->bool{
 let format=match encoding{"srgb8.rgb"|"data8.rgb"|"normal8.rgb"=>[8,2],"srgb8.rgba"=>[8,6],"data8.r"=>[8,0],"data16.r"=>[16,0],_=>return false};
 png.len()>=33&&(png.len() as u64)<=max_png&&png[..8]==[137,80,78,71,13,10,26,10]&&png[8..16]==[0,0,0,13,73,72,68,82]&&png[16..20]==q.width.to_be_bytes()&&png[20..24]==q.height.to_be_bytes()&&png[24..26]==format&&rw_texture_engine::png_height_range(png).is_ok_and(|r|r==plan.output_height_range(&q.output))
}
struct Entry{path:PathBuf,key:String,bytes:u64,age:SystemTime}
fn entries(dir:&Path)->std::io::Result<Vec<Entry>>{
 let mut result=Vec::new();
 for (i,e) in fs::read_dir(dir)?.enumerate(){if i>=4096{return Err(std::io::Error::other("thumbnail directory scan budget"));}let e=e?;if !e.file_type()?.is_file(){continue;}let name=e.file_name();let Some(name)=name.to_str() else{continue};let Some(stem)=name.strip_suffix(".png") else{continue};let Some((key,digest))=stem.split_once('.') else{continue};if !hex64(key)||!hex64(digest){continue;}let m=e.metadata()?;result.push(Entry{path:e.path(),key:key.into(),bytes:m.len(),age:m.modified().unwrap_or(std::time::UNIX_EPOCH)});}
 Ok(result)
}
fn read_hit(dir:&Path,key:&str,valid:impl Fn(&[u8])->bool)->Option<Vec<u8>>{
 if !hex64(key){return None;}let rows=match fs::read_dir(dir){Ok(rows)=>rows,Err(e)=>{if e.kind()!=std::io::ErrorKind::NotFound{let detail=format!("key={key} dir={dir:?} error={e}");eprintln!("RW_PT_THUMBNAIL_CACHE_READ_FAILED {detail}");crate::startup_log("RW_PT_THUMBNAIL_CACHE_READ_FAILED",&detail);}return None;}};
 // A cache hit needs only the matching immutable PNG, not metadata for every other recipe.
 for (i,row) in rows.enumerate(){if i>=4096{break;}let Ok(e)=row else{continue};let name=e.file_name();let Some(name)=name.to_str()else{continue};let Some(stem)=name.strip_suffix(".png")else{continue};let Some((k,digest))=stem.split_once('.')else{continue};if k!=key||!hex64(digest)||!e.file_type().is_ok_and(|t|t.is_file()){continue;}
  let path=e.path();let mut png=Vec::new();match fs::File::open(&path).and_then(|f|f.take(MAX_PNG+1).read_to_end(&mut png)){Ok(_)=>{},Err(e)=>{let detail=format!("key={key} path={path:?} error={e}");eprintln!("RW_PT_THUMBNAIL_CACHE_READ_FAILED {detail}");crate::startup_log("RW_PT_THUMBNAIL_CACHE_READ_FAILED",&detail);continue;}}
  if png.len() as u64<=MAX_PNG&&valid(&png)&&&hash(&png)[7..]==digest{return Some(png);}let detail=format!("key={key} path={path:?}");eprintln!("RW_PT_THUMBNAIL_CACHE_INVALID {detail}");crate::startup_log("RW_PT_THUMBNAIL_CACHE_INVALID",&detail);
 }None
}
// Cross-process non-waiting writer lease protects the budget and eviction.
// A crashed writer leaves a recoverable lock; no foreground work waits for it.
#[cfg(windows)]
pub(crate) struct CacheWriter{_file:fs::File}
#[cfg(windows)]
pub(crate) fn writer(dir:&Path)->std::io::Result<CacheWriter>{
 // Kernel-owned exclusive handle, released even after a crash. Lock filename
 // is intentionally permanent and ignored by the PNG scanner. v2 directory
 // isolates it from legacy create_new lock protocol.
 use std::os::windows::fs::OpenOptionsExt;
 let f=fs::OpenOptions::new().read(true).write(true).create(true).share_mode(0).open(dir.join(".writer.lock"))?;Ok(CacheWriter{_file:f})
}
#[cfg(not(windows))]
pub(crate) struct CacheWriter{path:PathBuf}
#[cfg(not(windows))]
impl Drop for CacheWriter{fn drop(&mut self){let _=fs::remove_file(&self.path);}}
#[cfg(not(windows))]
pub(crate) fn writer(dir:&Path)->std::io::Result<CacheWriter>{
 let path=dir.join(".writer.lock");
 if fs::metadata(&path).ok().and_then(|m|m.modified().ok()).and_then(|m|m.elapsed().ok()).is_some_and(|age|age.as_secs()>86400){let _=fs::remove_file(&path);}
 let f=fs::OpenOptions::new().create_new(true).write(true).open(&path)?;drop(f);Ok(CacheWriter{path})
}
fn write_cache(dir:&Path,key:&str,png:&[u8])->std::io::Result<()> {
 fs::create_dir_all(dir)?;let _writer=writer(dir)?;
 // A process killed during a write may leave an unpublished temporary file.
 // Only our own old temporary filenames are eligible for removal.
 for e in fs::read_dir(dir)?.take(4096).flatten(){if e.file_type().is_ok_and(|t|t.is_file())&&e.file_name().to_str().is_some_and(|s|s.starts_with(".thumb-")&&s.ends_with(".tmp"))&&e.metadata().ok().and_then(|m|m.modified().ok()).and_then(|m|m.elapsed().ok()).is_some_and(|age|age.as_secs()>86400){let _=fs::remove_file(e.path());}}
 let digest=hash(png);let target=dir.join(format!("{key}.{}.png",&digest[7..]));
 // Single PNG commit; hash in filename, no sidecar consistency window. Force
 // regeneration of identical content need not replace a valid existing file.
 if fs::File::open(&target).and_then(|f|{let mut b=Vec::new();f.take(MAX_PNG+1).read_to_end(&mut b)?;Ok(b==png)}).unwrap_or(false){return Ok(());}
 if target.exists(){fs::remove_file(&target)?;}
 let mut rows=entries(dir)?;rows.sort_by_key(|e|e.age);
 let mut bytes=rows.iter().fold(0u64,|sum,e|sum.saturating_add(e.bytes));let mut count=rows.len();
 for e in rows{if count<MAX_ENTRIES&&bytes.saturating_add(png.len() as u64)<=MAX_BYTES{break;}fs::remove_file(e.path)?;count-=1;bytes=bytes.saturating_sub(e.bytes);}
 let tmp=dir.join(format!(".thumb-{}-{}-{}.tmp",std::process::id(),SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(),TEMP.fetch_add(1,Ordering::Relaxed)));
 let result=(||{let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&tmp)?;f.write_all(png)?;f.sync_all()?;drop(f);fs::rename(&tmp,&target)})();
 if result.is_err(){let _=fs::remove_file(&tmp);return result;}
 // Only same-key superseded content is removed; other entries survive refresh.
 if let Ok(rows)=entries(dir){for e in rows{if e.key==key&&e.path!=target{let _=fs::remove_file(e.path);}}}Ok(())
}
// Read-through promotion never regenerates an otherwise valid legacy PNG. Both
// directories use identical v1 keys, content hashes and validation policy.
fn persistent_hit(primary:Option<&Path>,legacy:Option<&Path>,key:&str,valid:impl Fn(&[u8])->bool)->Option<(Vec<u8>,bool)> {
 if let Some(png)=primary.and_then(|d|read_hit(d,key,&valid)){return Some((png,false));}
 if let Some(png)=legacy.filter(|d|Some(*d)!=primary).and_then(|d|read_hit(d,key,&valid)){
  if let Some(d)=primary{if let Err(e)=write_cache(d,key,&png){let detail=format!("phase=promotion key={key} dir={d:?} error={e}");eprintln!("RW_PT_THUMBNAIL_CACHE_WRITE_FAILED {detail}");crate::startup_log("RW_PT_THUMBNAIL_CACHE_WRITE_FAILED",&detail);}}
  return Some((png,true));
 }
 None
}
#[tauri::command]
pub async fn rw_pt_recipe_thumbnail(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,job_id:String,id:String,force:bool,seed:Option<u32>,cache_only:Option<bool>,draft_hash:Option<String>)->Result<tauri::ipc::Response,String>{
 editor(&window)?;if id.len()>128||cache_only==Some(true)&&force{return Err(invalid());}
 let client=if id.starts_with("custom_")||draft_hash.is_some(){Some(session.production_connection()?)}else{None};
 let legacy=window.app_handle().path().app_cache_dir().ok().map(|p|p.join("rw_recipe_thumbnails").join("v1"));
 let dir=match window.app_handle().path().app_local_data_dir(){Ok(p)=>Some(p.join("rw_recipe_thumbnails").join("v2")),Err(e)=>{eprintln!("RW_PT_THUMBNAIL_LOCAL_DATA_UNAVAILABLE error={e}");window.app_handle().path().app_cache_dir().ok().map(|p|p.join("rw_recipe_thumbnails").join("v2"))}};
 static ROOT_LOG:std::sync::OnceLock<()>=std::sync::OnceLock::new();ROOT_LOG.get_or_init(||{let detail=format!("primary={dir:?} legacy={legacy:?}");eprintln!("RW_PT_THUMBNAIL_CACHE_ROOT {detail}");crate::startup_log("RW_PT_THUMBNAIL_CACHE_ROOT",&detail);});
 let(lease,cancelled)=acquire_thumbnail(job_id)?;
 let bytes=tauri::async_runtime::spawn_blocking(move||{
  let _lease=lease;let started=std::time::Instant::now();let cancel=||cancelled.load(Ordering::Relaxed);
  let (q,encoding,plan,scope,source)=if let Some(client)=client{
   let(key,record,scope,saved)= {let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
    if let Some(expected)=draft_hash.as_deref(){
     if !crate::texture_graph::is_graph_id(&id)||!expected.strip_prefix("sha256:").is_some_and(hex64){return Err(invalid());}
     let path=format!("{}/graphs/{id}.json",crate::generator_storage::ROOT);
     let(actual,bytes)=crate::material_texture_storage::read_verified(p,&path,1024*1024)?.ok_or("PT_THUMBNAIL_DRAFT_MISSING")?;
     if actual!=expected{return Err("PT_THUMBNAIL_DRAFT_CHANGED".into());}
     let draft:Value=serde_json::from_slice(&bytes).map_err(|_|invalid())?;
     if draft["authoring"]["archived"]==true||draft["authoring"]["role"]!="GENERATOR"||crate::texture_graph::validate_draft_for_project(p,&draft)?!=id{return Err(invalid());}
     let saved_seed=draft["settings"]["seed"].as_u64().filter(|v|*v<=u32::MAX as u64).ok_or_else(invalid)? as u32;
     if seed.unwrap_or(0)!=saved_seed{return Err("PT_THUMBNAIL_DRAFT_CHANGED".into());}
     // Authoring snapshot is never registered or published. Use the existing planner and local cache.
     let recipe=draft["recipe"].clone();let outputs=recipe["outputs"].as_array().ok_or_else(invalid)?;
     if outputs.is_empty()||outputs.iter().any(|o|o["source"].is_null()){return Err("PT_THUMBNAIL_DRAFT_INCOMPLETE".into());}
     // Existing make_plan uses a scoped exact pin for its transient instance. No registry write.
     (actual[7..].to_owned(),json!({"recipe":recipe}),p.session().workspace.uid.clone(),true)
    }else{let(k,r)=catalog::get(p,&id)?;(k,r,p.session().workspace.uid.clone(),false)}
   };
   let(mut q,encoding)=canonical_request(&id,&record["recipe"])?;q.seed=seed.unwrap_or(0);
   crate::texture_graph::require_pcs_authoring_recipe(&record["recipe"])?;let inputs=resolve_pcs_inputs(&catalog::deps(&record)?,Some(&client),cancel)?;let plan=catalog::make_plan(&record,&key,&q,false,false,&inputs)?;(q,encoding,plan,format!("{}:{scope}",if saved{"draft"}else{"project"}),key)
  }else if let Some(example)=id.strip_prefix("example:pcs:"){
   let(q,encoding,plan,source)=pcs_example_thumbnail_plan(&id,example,seed.unwrap_or(0))?;
   (q,encoding,plan,"pcs-example".into(),source)
  }else{
   let raw=rw_texture_engine::authoring_builtin_recipe_source(&id).map_err(|e|e.to_string())?;let v:Value=serde_json::from_str(raw).map_err(|_|invalid())?;
   let(mut q,encoding)=canonical_request(&id,&v)?;q.seed=seed.unwrap_or(0);let plan=rw_texture_engine::prepare_builtin_preview(&q).map_err(|e|e.to_string())?;(q,encoding,plan,"builtin".into(),hash(raw.as_bytes()))
  };
  if cancel(){return Err("PT_CANCELLED".into());}let key=cache_key(&scope,&source,&plan);let valid=|b:&[u8]|valid_png(b,&q,&encoding,&plan);let plan_ms=started.elapsed().as_millis();
  let (status,png)=if let Some((hit,promoted))=(!force).then(||persistent_hit(dir.as_deref(),legacy.as_deref(),&key,&valid)).flatten(){eprintln!("RW_PT_THUMBNAIL id={id} key={key} status=disk_hit legacy={promoted} plan_ms={plan_ms} total_ms={}",started.elapsed().as_millis());(0,hit)}else{
   if cache_only.unwrap_or(false)&&!force{if cancel(){return Err("PT_CANCELLED".into());}let detail=format!("id={id} key={key} status=missing cache_only=true plan_ms={plan_ms} primary={dir:?}");eprintln!("RW_PT_THUMBNAIL {detail}");crate::startup_log("RW_PT_THUMBNAIL",&detail);return Ok(vec![3]);}
   let draft=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::Reject,cancel).map_err(|e|e.to_string())?;
   rw_texture_engine::validate_generated_payload(&plan,&draft).map_err(|e|e.to_string())?;
   let png=draft.outputs.into_iter().next().ok_or_else(invalid)?.png;if !valid(&png){return Err(invalid());}if cancel(){return Err("PT_CANCELLED".into());}
   let stored=match dir.as_ref(){Some(d)=>match write_cache(d,&key,&png){Ok(())=>true,Err(e)=>{let detail=format!("key={key} dir={d:?} error={e}");eprintln!("RW_PT_THUMBNAIL_CACHE_WRITE_FAILED {detail}");crate::startup_log("RW_PT_THUMBNAIL_CACHE_WRITE_FAILED",&detail);false}},None=>{let detail=format!("key={key} error=no_local_directory");eprintln!("RW_PT_THUMBNAIL_CACHE_WRITE_FAILED {detail}");crate::startup_log("RW_PT_THUMBNAIL_CACHE_WRITE_FAILED",&detail);false}};eprintln!("RW_PT_THUMBNAIL id={id} key={key} status={} force={force} plan_ms={plan_ms} total_ms={}",if stored{"generated"}else{"not_persisted"},started.elapsed().as_millis());(if stored{1}else{2},png)
  };
  if cancel(){return Err("PT_CANCELLED".into());}{crate::startup_log("RW_PT_THUMBNAIL",&format!("id={id} status={} key={key} bytes={} ms={} cache_only={} force={force}",match status{0=>"disk_hit",1=>"generated",_=>"not_persisted"},png.len(),started.elapsed().as_millis(),cache_only.unwrap_or(false)));}let mut out=Vec::with_capacity(png.len()+1);out.push(status);out.extend(png);Ok::<Vec<u8>,String>(out)
 }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())??;
 Ok(tauri::ipc::Response::new(bytes))
}
#[cfg(test)]
#[test]
fn disk_roundtrip_corruption_and_exact_identity(){
 let raw=rw_texture_engine::builtin_recipe_source("checker").unwrap();let v=serde_json::from_str(raw).unwrap();let(q,encoding)=canonical_request("checker",&v).unwrap();let plan=rw_texture_engine::prepare_builtin_preview(&q).unwrap();let key=cache_key("builtin",&hash(raw.as_bytes()),&plan);assert_ne!(key,cache_key("other",&hash(raw.as_bytes()),&plan));
 let d=std::env::temp_dir().join(format!("rw-thumb-test-{}-{}",std::process::id(),TEMP.fetch_add(1,Ordering::Relaxed)));let png=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::Reject,||false).unwrap().outputs.remove(0).png;let valid=|b:&[u8]|valid_png(b,&q,&encoding,&plan);
 assert!(read_hit(&d,&key,valid).is_none());write_cache(&d,&key,&png).unwrap();assert_eq!(read_hit(&d,&key,valid),Some(png.clone()));let path=entries(&d).unwrap().remove(0).path;fs::write(path,b"corrupt").unwrap();assert!(read_hit(&d,&key,valid).is_none());write_cache(&d,&key,&png).unwrap();assert_eq!(read_hit(&d,&key,valid),Some(png));fs::remove_dir_all(d).unwrap();
}
#[cfg(test)]
#[test]
fn new_key_does_not_replace_other_cached_files(){
 let d=std::env::temp_dir().join(format!("rw-thumb-test-{}-{}",std::process::id(),TEMP.fetch_add(1,Ordering::Relaxed)));
 let a="a".repeat(64);let b="b".repeat(64);let c="c".repeat(64);
 // Isolate disk mechanics from generated PNG validation (covered by roundtrip test).
 write_cache(&d,&a,b"first").unwrap();write_cache(&d,&b,b"second").unwrap();let before=entries(&d).unwrap().into_iter().find(|e|e.key==a).unwrap();
 write_cache(&d,&c,b"new revision").unwrap();let after=entries(&d).unwrap().into_iter().find(|e|e.key==a).unwrap();assert_eq!(before.path,after.path);assert_eq!(before.age,after.age);assert_eq!(read_hit(&d,&a,|_|true),Some(b"first".to_vec()));assert_eq!(read_hit(&d,&b,|_|true),Some(b"second".to_vec()));
 write_cache(&d,&a,b"forced new bytes").unwrap();assert_eq!(read_hit(&d,&a,|_|true),Some(b"forced new bytes".to_vec()));assert_eq!(entries(&d).unwrap().len(),3);fs::remove_dir_all(d).unwrap();
}
#[cfg(test)]
#[test]
fn disk_entry_limit_is_enforced_before_commit(){
 let d=std::env::temp_dir().join(format!("rw-thumb-test-{}-{}",std::process::id(),TEMP.fetch_add(1,Ordering::Relaxed)));fs::create_dir_all(&d).unwrap();
 let digest=hash(b"x");for i in 0..MAX_ENTRIES{fs::write(d.join(format!("{i:064x}.{}.png",&digest[7..])),b"x").unwrap();}
 let key="f".repeat(64);write_cache(&d,&key,b"new").unwrap();assert_eq!(entries(&d).unwrap().len(),MAX_ENTRIES);assert_eq!(read_hit(&d,&key,|_|true),Some(b"new".to_vec()));fs::remove_dir_all(d).unwrap();
}
#[cfg(test)]
#[test]
fn cache_writer_never_waits_for_another_writer(){
 let d=std::env::temp_dir().join(format!("rw-thumb-test-{}-{}",std::process::id(),TEMP.fetch_add(1,Ordering::Relaxed)));fs::create_dir_all(&d).unwrap();let lease=writer(&d).unwrap();assert!(writer(&d).is_err());drop(lease);drop(writer(&d).unwrap());fs::remove_dir_all(d).unwrap();
}

#[cfg(test)]
#[test]
fn legacy_cache_promotes_without_generation_and_survives_reopen(){
 let d=std::env::temp_dir().join(format!("rw-thumb-test-{}-{}",std::process::id(),TEMP.fetch_add(1,Ordering::Relaxed)));let old=d.join("cache");let new=d.join("local-data");let a="a".repeat(64);let b="b".repeat(64);
 write_cache(&old,&a,b"first").unwrap();write_cache(&old,&b,b"second").unwrap();
 assert_eq!(persistent_hit(Some(&new),Some(&old),&a,|_|true),Some((b"first".to_vec(),true)));
 assert_eq!(entries(&new).unwrap().len(),1);assert_eq!(persistent_hit(Some(&new),None,&a,|_|true),Some((b"first".to_vec(),false)));
 assert!(persistent_hit(Some(&new),None,&b,|_|true).is_none());assert_eq!(persistent_hit(Some(&new),Some(&old),&b,|_|true),Some((b"second".to_vec(),true)));
 let before=entries(&new).unwrap().into_iter().find(|e|e.key==a).unwrap();assert_eq!(persistent_hit(Some(&new),Some(&old),&a,|_|true),Some((b"first".to_vec(),false)));let after=entries(&new).unwrap().into_iter().find(|e|e.key==a).unwrap();assert_eq!(before.age,after.age);
 fs::remove_dir_all(d).unwrap();
}

#[cfg(all(test,windows))]
#[test]
fn abandoned_lock_filename_does_not_block_windows_cache(){
 let d=std::env::temp_dir().join(format!("rw-thumb-test-{}-{}",std::process::id(),TEMP.fetch_add(1,Ordering::Relaxed)));fs::create_dir_all(&d).unwrap();fs::write(d.join(".writer.lock"),b"abandoned").unwrap();let lease=writer(&d).unwrap();assert!(writer(&d).is_err());drop(lease);drop(writer(&d).unwrap());fs::remove_dir_all(d).unwrap();
}

#[cfg(test)]
#[test]
fn pcs_generator_editor_example_thumbnail_native_cache_admission(){
 let ids=["circleOutline","rectangleCircle","stripeBroadcast","perforatedPanel","radialPattern","scalarMath","scaledWasher","anglePhase","brickStagger","colorSwatch","shape:shape2.circle@1","shape:shape2.rectangle@1","shape:shape2.roundedRect@1","shape:shape2.chamferedRect@1","shape:shape2.polygon@1","shape:shape2.slot@1","shape:shape2.ring@1","shape:shape2.ellipse@1","shape:shape2.line@1","shape:shape2.arc@1","shape:shape2.sector@1"];
 let mut keys=std::collections::BTreeSet::new();
 for example in ids{
  let id=format!("example:pcs:{example}");let(q,encoding,plan,source)=pcs_example_thumbnail_plan(&id,example,0).unwrap_or_else(|e|panic!("{id}: {e}"));
  let key=cache_key("pcs-example",&source,&plan);assert!(keys.insert(key.clone()));assert_ne!(key,cache_key("builtin",&source,&plan));
  let draft=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::Reject,||false).unwrap_or_else(|e|panic!("{id}: {e}"));
  rw_texture_engine::validate_generated_payload(&plan,&draft).unwrap();assert_eq!(draft.outputs.len(),1);assert!(valid_png(&draft.outputs[0].png,&q,&encoding,&plan),"{id}");
 }
 assert!(pcs_example_thumbnail_plan("example:pcs:unknown","unknown",0).is_err());
}
