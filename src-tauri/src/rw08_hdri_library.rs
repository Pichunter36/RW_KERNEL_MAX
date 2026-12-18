//! VS2-L2B2: app-owned, bounded derived HDRI preview library. No Document writes.
//! Input RWIB is prefiltered by WebView Worker; native validates BEFORE persisting.
use serde::{Serialize,Deserialize};
use tauri::{AppHandle,Manager};
use std::{fs,path::PathBuf};

const ASSET_BYTES:usize=353_656;
const MAX_ITEMS:usize=16;
#[derive(Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct HdriItem {pub id:String,pub name:String}
#[derive(Default,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct HdriCatalog {pub items:Vec<HdriItem>,pub active:String}
fn directory(app:&AppHandle)->Result<PathBuf,String>{
 let dir=app.path().app_data_dir().map_err(|e|format!("RW_HDRI_APP_DATA:{e}"))?
   .join("artist_hdri_v1");
 fs::create_dir_all(&dir).map_err(|e|format!("RW_HDRI_DIRECTORY:{e}"))?;
 Ok(dir)
}
fn validate_id(id:&str)->bool{
 id.len()==21&&id.starts_with("rwib_")&&id[5..].bytes().all(|x|x.is_ascii_hexdigit())
}
fn validate_name(name:&str)->Result<String,String>{
 let value=name.trim();
 if value.is_empty()||value.len()>96||value.chars().any(|c|c.is_control()){
  return Err("RW_HDRI_NAME_INVALID".into());
 }
 Ok(value.to_string())
}
fn validate_rwib(data:&[u8])->Result<(),String>{
 if data.len()!=ASSET_BYTES||data.get(..4)!=Some(&b"RWIB"[..]){
  return Err("RW_HDRI_RWIB_SIZE_INVALID".into());
 }
 let word=|at:usize|u32::from_le_bytes(data[at..at+4].try_into().unwrap());
 if word(4)!=1||word(8)!=256||word(12)!=128||word(16)!=9||
    word(20)!=32||word(24)!=16||word(28)!=349_528{
  return Err("RW_HDRI_RWIB_HEADER_INVALID".into());
 }
 for chunk in data[32..].chunks_exact(2){
  let h=u16::from_le_bytes([chunk[0],chunk[1]]);
  if h&0x7c00==0x7c00{return Err("RW_HDRI_RWIB_NONFINITE".into());}
 }
 Ok(())
}
fn decode_base64(value:&str)->Result<Vec<u8>,String>{
 if value.len()>500_000||value.len()%4!=0{return Err("RW_HDRI_BASE64_INVALID".into());}
 let mut out=Vec::with_capacity(value.len()*3/4);
 let decode=|v:u8|->Result<u8,String>{match v{
  b'A'..=b'Z'=>Ok(v-b'A'),b'a'..=b'z'=>Ok(v-b'a'+26),
  b'0'..=b'9'=>Ok(v-b'0'+52),b'+'=>Ok(62),b'/'=>Ok(63),
  _=>Err("RW_HDRI_BASE64_INVALID".into()),
 }};
 for (index,chunk) in value.as_bytes().chunks_exact(4).enumerate(){
  let last=index==value.len()/4-1;
  if !last&&chunk[2..].contains(&b'='){return Err("RW_HDRI_BASE64_INVALID".into());}
  let a=decode(chunk[0])?;
  let b=decode(chunk[1])?;
  let c=if chunk[2]==b'='{0}else{decode(chunk[2])?};
  let d=if chunk[3]==b'='{0}else{decode(chunk[3])?};
  if chunk[2]==b'='&&chunk[3]!=b'='||
     chunk[2]==b'='&&(b&15)!=0||chunk[3]==b'='&&(c&3)!=0{
      return Err("RW_HDRI_BASE64_INVALID".into());
  }
  out.push((a<<2)|(b>>4));
  if chunk[2]!=b'='{out.push((b<<4)|(c>>2));}
  if chunk[3]!=b'='{out.push((c<<6)|d);}
 }
 Ok(out)
}
fn load(dir:&PathBuf)->Result<HdriCatalog,String>{
 let file=dir.join("catalog.json");
 if !file.is_file(){return Ok(HdriCatalog::default());}
 let bytes=fs::read(file).map_err(|e|format!("RW_HDRI_CATALOG_READ:{e}"))?;
 if bytes.len()>16*1024{return Err("RW_HDRI_CATALOG_OVERSIZE".into());}
 let catalog:HdriCatalog=serde_json::from_slice(&bytes).map_err(|_|"RW_HDRI_CATALOG_INVALID")?;
 if catalog.items.len()>MAX_ITEMS||catalog.items.iter().any(|i|!validate_id(&i.id)||validate_name(&i.name).is_err())||
    (!catalog.active.is_empty()&&!catalog.items.iter().any(|i|i.id==catalog.active)){
  return Err("RW_HDRI_CATALOG_INVALID".into());
 }
 Ok(catalog)
}
// Windows replaces the manifest atomically. Readers never observe a gap.
#[cfg(windows)]
fn commit_catalog(temp:&std::path::Path,target:&std::path::Path)->Result<(),String>{
 use std::os::windows::ffi::OsStrExt;
 #[link(name="kernel32")]
 unsafe extern "system"{
  fn MoveFileExW(existing:*const u16,new:*const u16,flags:u32)->i32;
 }
 let from=temp.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
 let to=target.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
 if unsafe{MoveFileExW(from.as_ptr(),to.as_ptr(),0x1|0x8)}==0{
  return Err(format!("RW_HDRI_CATALOG_COMMIT:{}",std::io::Error::last_os_error()));
 }
 Ok(())
}
#[cfg(not(windows))]
fn commit_catalog(temp:&std::path::Path,target:&std::path::Path)->Result<(),String>{
 fs::rename(temp,target).map_err(|e|format!("RW_HDRI_CATALOG_COMMIT:{e}"))
}
fn save(dir:&PathBuf,catalog:&HdriCatalog)->Result<(),String>{
 let body=serde_json::to_vec_pretty(catalog).map_err(|_|"RW_HDRI_CATALOG_SERIALIZE")?;
 let temp=dir.join("catalog.pending");
 fs::write(&temp,body).map_err(|e|format!("RW_HDRI_CATALOG_WRITE:{e}"))?;
 let target=dir.join("catalog.json");
 commit_catalog(&temp,&target)
}
fn asset_name(data:&[u8])->String{
 // Deterministic bounded identity; collision is separately detected by byte comparison.
 let mut value:u64=0xcbf29ce484222325;
 for &b in data {value^=u64::from(b);value=value.wrapping_mul(0x100000001b3);}
 format!("rwib_{value:016x}")
}
pub fn resolve_asset(app:&AppHandle,id:&str)->Result<Option<PathBuf>,String>{
 if id.is_empty(){return Ok(None);}
 if !validate_id(id){return Err("RW_HDRI_ASSET_ID_INVALID".into());}
 let dir=directory(app)?;
 let catalog=load(&dir)?;
 if !catalog.items.iter().any(|i|i.id==id){return Err("RW_HDRI_ASSET_NOT_IN_CATALOG".into());}
 let path=dir.join(format!("{id}.rwib"));
 let info=fs::metadata(&path).map_err(|_|"RW_HDRI_ASSET_MISSING")?;
 if !info.is_file()||info.len()!=ASSET_BYTES as u64{return Err("RW_HDRI_ASSET_SIZE_INVALID".into());}
 Ok(Some(path))
}
#[tauri::command]
pub fn rw08_hdri_library_list(app:AppHandle)->Result<HdriCatalog,String>{
 let dir=directory(&app)?;load(&dir)
}
#[tauri::command]
pub fn rw08_hdri_library_import(app:AppHandle,name:String,rwib_base64:String)->Result<HdriCatalog,String>{
 let name=validate_name(&name)?;
 let data=decode_base64(&rwib_base64)?;validate_rwib(&data)?;
 let dir=directory(&app)?;let mut catalog=load(&dir)?;
 let id=asset_name(&data);
 if catalog.items.len()>=MAX_ITEMS && !catalog.items.iter().any(|item|item.id==id){
  return Err("RW_HDRI_LIBRARY_FULL".into());
 }
 let target=dir.join(format!("{id}.rwib"));
 if target.exists(){
  let existing=fs::read(&target).map_err(|_|"RW_HDRI_ASSET_READ")?;
  if existing!=data{return Err("RW_HDRI_ID_COLLISION".into());}
 }else{
  if catalog.items.len()>=MAX_ITEMS{return Err("RW_HDRI_LIBRARY_FULL".into());}
  fs::write(&target,&data).map_err(|e|format!("RW_HDRI_ASSET_WRITE:{e}"))?;
 }
 if let Some(item)=catalog.items.iter_mut().find(|item|item.id==id){item.name=name;}
 else{catalog.items.push(HdriItem{id:id.clone(),name});}
 catalog.active=id;
 save(&dir,&catalog)?;Ok(catalog)
}
#[tauri::command]
pub fn rw08_hdri_library_activate(app:AppHandle,id:String)->Result<HdriCatalog,String>{
 let dir=directory(&app)?;let mut catalog=load(&dir)?;
 if !id.is_empty(){
  let path=resolve_asset(&app,&id)?.ok_or("RW_HDRI_ASSET_MISSING")?;
  let data=fs::read(path).map_err(|_|"RW_HDRI_ASSET_MISSING")?;
  validate_rwib(&data)?;
 }
 catalog.active=id;save(&dir,&catalog)?;Ok(catalog)
}
#[tauri::command]
pub fn rw08_hdri_library_remove(app:AppHandle,id:String)->Result<HdriCatalog,String>{
 if !validate_id(&id){return Err("RW_HDRI_ASSET_ID_INVALID".into());}
 let dir=directory(&app)?;let mut catalog=load(&dir)?;
 if !catalog.items.iter().any(|item|item.id==id){return Err("RW_HDRI_ASSET_NOT_IN_CATALOG".into());}
 catalog.items.retain(|item|item.id!=id);
 if catalog.active==id{catalog.active.clear();}
 save(&dir,&catalog)?;
 let path=dir.join(format!("{id}.rwib"));
 // Native GPU holds its own upload resource, not the original file handle.
 if let Err(e)=fs::remove_file(path){
  // Catalog is already atomically committed. Do not report failure after
  // the user's visible state changed; leave an orphan for later cleanup.
  eprintln!("[RW_HDRI] deferred orphan cleanup: {e}");
 }
 Ok(catalog)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn rejects_corrupt_rwib(){assert!(validate_rwib(&[0u8;32]).is_err());}
 #[test]fn validates_ids(){assert!(validate_id("rwib_0123456789abcdef"));assert!(!validate_id("../rwib_0123456789abcdef"));}
 #[test]fn b64_roundtrip(){
  for (encoded,decoded) in [("YQ==",&b"a"[..]),("YWI=",&b"ab"[..]),
                            ("YWJj",&b"abc"[..]),("AAECAw==",&b"\0\x01\x02\x03"[..])]{
   assert_eq!(decode_base64(encoded).unwrap(),decoded);
  }
  for bad in ["YWJj!","Y=Jj","YWI!","YW=J","YR==","YWJ=","YWJj===="]{
   assert!(decode_base64(bad).is_err(),"invalid input accepted: {bad}");
  }
 }
}
