//! RC308: derived preview bytes only. Authority remains the admitted native Plan.
//! No project writes, no UI paths, no production stage, no GPU state. Each kind has a separate bound.
use crate::procedural_texture_production::{hash,hex64};
use rw_texture_engine::{BuiltinPreviewRequest,Plan};
use serde_json::{json,Value};
use std::{fs,io::{Read,Write},path::{Path,PathBuf},sync::atomic::{AtomicU64,Ordering},time::SystemTime};
use tauri::Manager;
const MAGIC:&[u8]=b"RW_PREVIEW_CACHE_1\n";
const KEY_END:usize=MAGIC.len()+64;
const HEADER:usize=KEY_END+64;
static TEMP:AtomicU64=AtomicU64::new(0);
#[derive(Clone,Copy)]
pub(crate) enum Kind{Map,Pbr}
impl Kind{
 fn name(self)->&'static str{match self{Self::Map=>"map",Self::Pbr=>"pbr"}}
 fn limits(self)->(u64,usize,u64){match self{Self::Map=>(5*1024*1024,256,256*1024*1024),Self::Pbr=>(80*1024*1024,64,512*1024*1024)}}
}
pub(crate) fn root(app:&tauri::AppHandle,kind:Kind)->Option<PathBuf>{
 static MAP_ROOT:std::sync::OnceLock<()>=std::sync::OnceLock::new();static PBR_ROOT:std::sync::OnceLock<()>=std::sync::OnceLock::new();
 match app.path().app_local_data_dir(){Ok(p)=>{let dir=p.join("rw_generator_preview").join("v1").join(kind.name());let log=match kind{Kind::Map=>&MAP_ROOT,Kind::Pbr=>&PBR_ROOT};log.get_or_init(||{let detail=format!("kind={} dir={dir:?}",kind.name());eprintln!("RW_PT_PREVIEW_CACHE_ROOT {detail}");crate::startup_log("RW_PT_PREVIEW_CACHE_ROOT",&detail);});Some(dir)},Err(e)=>{eprintln!("RW_PT_PREVIEW_CACHE_ROOT_FAILED kind={} error={e}",kind.name());None}}
}
fn key(kind:Kind,scope:&str,source:&str,plan:&Plan)->String{
 let material=json!(["rw.pt.surfacePreviewCache/1",kind.name(),scope,source,plan.semantic_identity().generation_sha256,hash(include_bytes!("../../Cargo.lock"))]);
 hash(material.to_string().as_bytes())[7..].to_owned()
}
fn report(kind:Kind,status:&str,key:&str,bytes:usize,ms:u128){
 static MAP_EVENTS:AtomicU64=AtomicU64::new(0);static PBR_EVENTS:AtomicU64=AtomicU64::new(0);
 let n=(match kind{Kind::Map=>&MAP_EVENTS,Kind::Pbr=>&PBR_EVENTS}).fetch_add(1,Ordering::Relaxed);
 let detail=format!("kind={} status={status} key={key} bytes={bytes} ms={ms}",kind.name());eprintln!("RW_PT_PREVIEW_CACHE {detail}");
 if n<8||n%64==0||status=="not_persisted"{crate::startup_log("RW_PT_PREVIEW_CACHE",&detail);}
}
fn path(dir:&Path,key:&str)->PathBuf{dir.join(format!("{key}.cache"))}
fn read(dir:&Path,key:&str,kind:Kind,valid:&impl Fn(&[u8])->bool)->Option<Vec<u8>>{
 if !hex64(key){return None;}let p=path(dir,key);let(max,_,_)=kind.limits();
 let f=match fs::File::open(&p){Ok(f)=>f,Err(e)=>{if e.kind()!=std::io::ErrorKind::NotFound{eprintln!("RW_PT_PREVIEW_CACHE_READ_FAILED kind={} key={key} error={e}",kind.name());}return None;}};
 let mut b=Vec::new();let ok=f.take(max+HEADER as u64+1).read_to_end(&mut b).is_ok()&&b.len()>HEADER&&b.len() as u64<=max+HEADER as u64&&b.starts_with(MAGIC)&& &b[MAGIC.len()..KEY_END]==key.as_bytes()&&hash(&b[HEADER..]).as_bytes().get(7..)==Some(&b[KEY_END..HEADER])&&valid(&b[HEADER..]);
 if ok{Some(b.split_off(HEADER))}else{eprintln!("RW_PT_PREVIEW_CACHE_INVALID kind={} key={key}",kind.name());None}
}
fn store(dir:&Path,key:&str,kind:Kind,payload:&[u8])->std::io::Result<()> {
 let(max,count_limit,byte_limit)=kind.limits();if !hex64(key)||payload.is_empty()||payload.len() as u64>max{return Err(std::io::Error::other("preview cache payload budget"));}
 fs::create_dir_all(dir)?;let _writer=crate::recipe_thumbnail::writer(dir)?;
 let target=path(dir,key);if read(dir,key,kind,&|b|b==payload).is_some(){return Ok(());}
 let mut rows=Vec::new();for(i,e)in fs::read_dir(dir)?.enumerate(){if i>=4096{return Err(std::io::Error::other("preview cache scan budget"));}let e=e?;if !e.file_type()?.is_file(){continue;}let name=e.file_name();let Some(n)=name.to_str()else{continue};let m=e.metadata()?;
  if n.starts_with(".preview-")&&n.ends_with(".tmp")&&m.modified().ok().and_then(|t|t.elapsed().ok()).is_some_and(|a|a.as_secs()>86400){let _=fs::remove_file(e.path());continue;}
  if !n.strip_suffix(".cache").is_some_and(hex64){continue;}if e.path()==target{continue;}rows.push((e.path(),m.len(),m.modified().unwrap_or(std::time::UNIX_EPOCH)));
 }
 rows.sort_by_key(|r|r.2);let mut count=rows.len();let mut bytes=rows.iter().fold(0u64,|sum,r|sum.saturating_add(r.1));let size=payload.len() as u64+HEADER as u64;
 for(p,n,_)in rows{if count<count_limit&&bytes.saturating_add(size)<=byte_limit{break;}fs::remove_file(p)?;count-=1;bytes=bytes.saturating_sub(n);}
 let tmp=dir.join(format!(".preview-{}-{}-{}.tmp",std::process::id(),SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(),TEMP.fetch_add(1,Ordering::Relaxed)));
 let result=(||{let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&tmp)?;f.write_all(MAGIC)?;f.write_all(key.as_bytes())?;f.write_all(&hash(payload).as_bytes()[7..])?;f.write_all(payload)?;f.sync_all()?;drop(f);if target.exists(){fs::remove_file(&target)?;}fs::rename(&tmp,&target)})();if result.is_err(){let _=fs::remove_file(&tmp);}result
}
/// Caller MUST authorize source and all exact dependencies and prepare the Plan before this call.
/// A local hit is never a substitute for authorization; no filename or cache key comes from JS.
pub(crate) fn get_or_build(dir:Option<&Path>,kind:Kind,scope:&str,source:&str,plan:&Plan,cancel:impl Fn()->bool,valid:impl Fn(&[u8])->bool,build:impl FnOnce()->Result<Vec<u8>,String>)->Result<Vec<u8>,String>{
 if cancel(){return Err("PT_CANCELLED".into());}let k=key(kind,scope,source,plan);let started=std::time::Instant::now();
 if let Some(b)=dir.and_then(|d|read(d,&k,kind,&valid)){if cancel(){return Err("PT_CANCELLED".into());}report(kind,"disk_hit",&k,b.len(),started.elapsed().as_millis());return Ok(b);}
 let b=build()?;if cancel(){return Err("PT_CANCELLED".into());}if !valid(&b){return Err("PT_PREVIEW_CACHE_PAYLOAD_INVALID".into());}
 let stored=dir.is_some_and(|d|match store(d,&k,kind,&b){Ok(())=>true,Err(e)=>{let detail=format!("kind={} key={k} dir={d:?} error={e}",kind.name());eprintln!("RW_PT_PREVIEW_CACHE_WRITE_FAILED {detail}");crate::startup_log("RW_PT_PREVIEW_CACHE_WRITE_FAILED",&detail);false}});
 report(kind,if stored{"generated"}else{"not_persisted"},&k,b.len(),started.elapsed().as_millis());if cancel(){return Err("PT_CANCELLED".into());}Ok(b)
}
pub(crate) fn single_map(dir:Option<&Path>,scope:&str,source:&str,raw:&Value,q:&BuiltinPreviewRequest,plan:&Plan,cancel:impl Fn()->bool)->Result<Vec<u8>,String>{
 let encoding=raw["outputs"].as_array().and_then(|a|a.iter().find(|o|o["id"].as_str()==Some(q.output.as_str()))).and_then(|o|o["encoding"].as_str()).ok_or("PT_OUTPUT_MISSING")?;
 let valid=|b:&[u8]|crate::recipe_thumbnail::valid_png_limit(b,q,encoding,plan,Kind::Map.limits().0);
 get_or_build(dir,Kind::Map,scope,source,plan,&cancel,valid,||{let generated=rw_texture_engine::generate_encoded(plan,rw_texture_engine::ClippingPolicy::Reject,&cancel).map_err(|e|e.to_string())?;rw_texture_engine::validate_generated_payload(plan,&generated).map_err(|e|e.to_string())?;generated.outputs.into_iter().next().map(|o|o.png).ok_or_else(||"PT_ENCODE".to_owned())})
}
pub(crate) fn valid_bundle(b:&[u8],q:&BuiltinPreviewRequest,plan:&Plan,recipe_source:&str)->bool{
 let h=hash(b);crate::procedural_texture_production::read_bundle(b,&h[7..]).is_ok_and(|(m,_)|m["schema"]=="rw.pt.productionBundle/0.1"&&m["identity"]["recipeSha256"].as_str()==Some(plan.semantic_identity().recipe_sha256.as_str())&&m["identity"]["generationSha256"].as_str()==Some(plan.semantic_identity().generation_sha256.as_str())&&m["recipeSource"].as_str()==Some(recipe_source)&&m["width"]==json!(q.width)&&m["height"]==json!(q.height)&&m["seed"]==json!(q.seed)&&m["tileSizeMm"]==json!(q.tile_size_mm)&&m["overrides"]==json!(q.overrides))
}
#[cfg(test)]
mod tests{
 use super::*;
 fn test_dir()->PathBuf{std::env::temp_dir().join(format!("rw-preview-cache-{}-{}",std::process::id(),TEMP.fetch_add(1,Ordering::Relaxed)))}
 #[test]fn restart_read_and_corruption_are_key_local(){let d=test_dir();let a="a".repeat(64);let b="b".repeat(64);store(&d,&a,Kind::Map,b"one").unwrap();store(&d,&b,Kind::Map,b"two").unwrap();assert_eq!(read(&d,&a,Kind::Map,&|_|true),Some(b"one".to_vec()));fs::copy(path(&d,&b),path(&d,&a)).unwrap();assert!(read(&d,&a,Kind::Map,&|_|true).is_none());let age=fs::metadata(path(&d,&b)).unwrap().modified().unwrap();fs::write(path(&d,&a),b"broken").unwrap();assert!(read(&d,&a,Kind::Map,&|_|true).is_none());store(&d,&a,Kind::Map,b"new").unwrap();assert_eq!(read(&d,&a,Kind::Map,&|_|true),Some(b"new".to_vec()));assert_eq!(read(&d,&b,Kind::Map,&|_|true),Some(b"two".to_vec()));assert_eq!(fs::metadata(path(&d,&b)).unwrap().modified().unwrap(),age);fs::remove_dir_all(d).unwrap();}
 #[test]fn unchanged_plan_hits_without_build_and_scope_seed_kind_miss(){let d=test_dir();let raw=rw_texture_engine::builtin_recipe_source("checker").unwrap();let r:Value=serde_json::from_str(raw).unwrap();let mut q=BuiltinPreviewRequest{recipe_id:"checker".into(),overrides:Default::default(),seed:0,tile_size_mm:serde_json::from_value(r["tile"]["defaultSizeMm"].clone()).unwrap(),width:64,height:64,output:r["outputs"][0]["id"].as_str().unwrap().into()};let p=rw_texture_engine::prepare_builtin_preview(&q).unwrap();let v=|b:&[u8]|b==b"test";let bytes=get_or_build(Some(&d),Kind::Map,"builtin","source",&p,||false,v,||Ok(b"test".to_vec())).unwrap();assert_eq!(bytes,b"test".to_vec());assert_eq!(get_or_build(Some(&d),Kind::Map,"builtin","source",&p,||false,v,||panic!("cache hit must not build")).unwrap(),bytes);assert_ne!(key(Kind::Map,"builtin","source",&p),key(Kind::Map,"workspace:x","source",&p));assert_ne!(key(Kind::Map,"builtin","source",&p),key(Kind::Pbr,"builtin","source",&p));q.seed=1;let p2=rw_texture_engine::prepare_builtin_preview(&q).unwrap();assert_ne!(key(Kind::Map,"builtin","source",&p),key(Kind::Map,"builtin","source",&p2));assert!(get_or_build(Some(&d),Kind::Map,"builtin","source",&p,||true,v,||panic!("cancelled")).is_err());fs::remove_dir_all(d).unwrap();}
 #[test]fn real_single_map_roundtrip(){let d=test_dir();let raw=rw_texture_engine::builtin_recipe_source("checker").unwrap();let r:Value=serde_json::from_str(raw).unwrap();let q=BuiltinPreviewRequest{recipe_id:"checker".into(),overrides:Default::default(),seed:0,tile_size_mm:serde_json::from_value(r["tile"]["defaultSizeMm"].clone()).unwrap(),width:64,height:64,output:r["outputs"][0]["id"].as_str().unwrap().into()};let p=rw_texture_engine::prepare_builtin_preview(&q).unwrap();let src=hash(raw.as_bytes());let a=single_map(Some(&d),"builtin",&src,&r,&q,&p,||false).unwrap();let k=key(Kind::Map,"builtin",&src,&p);let m=fs::metadata(path(&d,&k)).unwrap().modified().unwrap();let b=single_map(Some(&d),"builtin",&src,&r,&q,&p,||false).unwrap();assert_eq!(a,b);assert_eq!(fs::metadata(path(&d,&k)).unwrap().modified().unwrap(),m);fs::remove_dir_all(d).unwrap();}
 #[test]fn write_failure_is_nonfatal_and_cancelled_does_not_commit(){let d=test_dir();fs::write(&d,b"not a directory").unwrap();let raw=rw_texture_engine::builtin_recipe_source("checker").unwrap();let r:Value=serde_json::from_str(raw).unwrap();let q=BuiltinPreviewRequest{recipe_id:"checker".into(),overrides:Default::default(),seed:0,tile_size_mm:serde_json::from_value(r["tile"]["defaultSizeMm"].clone()).unwrap(),width:64,height:64,output:r["outputs"][0]["id"].as_str().unwrap().into()};let p=rw_texture_engine::prepare_builtin_preview(&q).unwrap();assert_eq!(get_or_build(Some(&d),Kind::Map,"builtin","source",&p,||false,|b|b==b"ok",||Ok(b"ok".to_vec())).unwrap(),b"ok".to_vec());fs::remove_file(&d).unwrap();let stop=std::cell::Cell::new(false);assert!(get_or_build(Some(&d),Kind::Map,"builtin","source",&p,||stop.get(),|_|true,||{stop.set(true);Ok(b"cancelled".to_vec())}).is_err());assert!(!d.exists());}

}
