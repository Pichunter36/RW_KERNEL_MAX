//! Project-owned logical library identities and immutable revision heads. Scene
//! receipts remain exact. Explicit followers resolve heads in main authority;
//! changing a head never rewrites a saved document.
use crate::{material_texture_storage::{read_verified,write_verified,record},procedural_texture_production::{hash,hex64},rw_pilot_session::PilotSessionState};
use rw_pilot_client::PilotClient;
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::collections::BTreeMap;
const PATH:&str="textures/library.json";
const LIMIT:usize=4*1024*1024;
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct Folder {pub name:String,pub parent:Option<String>}
#[derive(Clone,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct Entry {
 pub folder:Option<String>,pub library_id:Option<String>,pub published:bool,
 #[serde(default,skip_serializing_if="Option::is_none")] pub revision:Option<u32>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub library_name:Option<String>,
}
impl Entry{fn revision(&self)->u32{self.revision.unwrap_or(1)}}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct Catalog {schema:String,pub folders:BTreeMap<String,Folder>,pub entries:BTreeMap<String,Entry>}
impl Default for Catalog {fn default()->Self{Self{schema:"rw.kernel.textureLibrary/1".into(),folders:BTreeMap::new(),entries:BTreeMap::new()}}}
fn invalid()->String{"RW_TX_LIBRARY_INVALID".into()}
fn name_ok(s:&str)->bool{!s.is_empty()&&s.trim()==s&&s.chars().count()<=96&&!s.chars().any(|c|c.is_control()||c=='/'||c=='\\')}
fn library_name_ok(s:&str)->bool{!s.trim().is_empty()&&s.chars().count()<=160&&!s.chars().any(|c|c.is_control())}
fn id_ok(s:&str,prefix:&str)->bool{s.strip_prefix(prefix).is_some_and(hex64)}
fn make_id(prefix:&str,value:&str)->String{format!("{prefix}{}",&hash(value.as_bytes())[7..])}
impl Catalog{
 fn validate(&self)->Result<(),String>{
  if self.schema!="rw.kernel.textureLibrary/1"||self.folders.len()>2048||self.entries.len()>16384{return Err(invalid());}
  for (id,f) in &self.folders{
   if !id_ok(id,"folder_")||!name_ok(&f.name)||self.folders.iter().any(|(other,g)|other!=id&&g.parent==f.parent&&g.name.eq_ignore_ascii_case(&f.name)){return Err(invalid());}
   let mut parent=f.parent.as_deref();let mut depth=0;while let Some(p)=parent{depth+=1;if p==id||depth>32{return Err(invalid());}parent=self.folders.get(p).ok_or_else(invalid)?.parent.as_deref();}
  }
  let mut heads=std::collections::BTreeSet::new();let mut revisions=std::collections::BTreeSet::new();
  for (key,e) in &self.entries{
   if !hex64(key)||e.folder.as_ref().is_some_and(|p|!self.folders.contains_key(p))||e.library_id.is_none()&&(e.published||e.revision.is_some()||e.library_name.is_some()){return Err(invalid());}
   if let Some(id)=&e.library_id{if !id_ok(id,"library_")||e.revision()==0||!revisions.insert((id,e.revision()))||e.published&&!heads.insert(id)||e.library_name.as_ref().is_some_and(|n|!library_name_ok(n)){return Err(invalid());}}
  }Ok(())
 }
 pub(crate) fn published(&self,key:&str)->bool{self.entries.get(key).is_some_and(|e|e.published)}
 pub(crate) fn owns_revision(&self,id:&str,key:&str)->bool{self.entries.get(key).is_some_and(|e|e.library_id.as_deref()==Some(id))}
 pub(crate) fn protected(&self,key:&str)->bool{self.entries.get(key).is_some_and(|e|e.library_id.is_some())}
 pub(crate) fn active_key(&self,id:&str)->Option<&str>{self.entries.iter().find(|(_,e)|e.published&&e.library_id.as_deref()==Some(id)).map(|(k,_)|k.as_str())}
 pub(crate) fn decorate(&self,key:&str,row:&mut Value){
  let e=self.entries.get(key);let id=e.and_then(|e|e.library_id.as_deref());let active=id.and_then(|id|self.active_key(id));
  row["libraryId"]=json!(id);row["libraryPublished"]=json!(self.published(key));row["folderId"]=json!(e.and_then(|e|e.folder.as_ref()));
  row["libraryRevision"]=json!(e.filter(|e|e.library_id.is_some()).map(Entry::revision));row["libraryActiveKey"]=json!(active);
  if let Some(name)=e.and_then(|e|e.library_name.as_ref()){row["libraryName"]=json!(name);if row.get("name").is_some()&&self.published(key){row["name"]=json!(name);}}
 }
 fn switch_head(&mut self,old:&str,new:&str)->Result<(),String>{
  if old==new{return Err(invalid());}
  let from=self.entries.get(old).filter(|e|e.published).cloned().ok_or_else(invalid)?;
  let to=self.entries.get(new).filter(|e|e.library_id==from.library_id&&!e.published).ok_or_else(invalid)?;
  if to.library_id.is_none(){return Err(invalid());}
  let prev=self.entries.get_mut(old).ok_or_else(invalid)?;prev.published=false;prev.folder=None;
  let next=self.entries.get_mut(new).ok_or_else(invalid)?;next.published=true;next.folder=from.folder;next.library_name=from.library_name;Ok(())
 }
}
pub(crate) fn load(p:&mut PilotClient)->Result<(Catalog,Option<String>),String>{match read_verified(p,PATH,LIMIT)?{None=>Ok((Catalog::default(),None)),Some((h,b))=>{let c:Catalog=serde_json::from_slice(&b).map_err(|_|invalid())?;c.validate()?;Ok((c,Some(h)))}}}
pub(crate) fn protect_delete(p:&mut PilotClient,key:&str)->Result<(),String>{let (c,_)=load(p)?;if c.protected(key){return Err("RW_TX_LIBRARY_SOURCE_PROTECTED: shared revision; archive or remove from library instead".into());}Ok(())}
pub(crate) fn clear_deleted(p:&mut PilotClient,key:&str)->Result<(),String>{let (mut c,h)=load(p)?;if c.entries.remove(key).is_some(){save(p,&c,h.as_deref())?;}Ok(())}
fn save(p:&mut PilotClient,c:&Catalog,expected:Option<&str>)->Result<String,String>{c.validate()?;let b=serde_json::to_vec(c).map_err(|_|invalid())?;if b.len()>LIMIT{return Err(invalid());}write_verified(p,PATH,&b,expected)?;Ok(hash(&b))}
#[derive(Deserialize)]
#[serde(tag="kind",rename_all="camelCase",deny_unknown_fields)]
pub enum Edit{Publish{key:String,folder:Option<String>},Advance{key:String,#[serde(rename="newKey")] new_key:String},Activate{key:String,#[serde(rename="revisionKey")] revision_key:String},RenameLibrary{key:String,name:String},Remove{key:String},Place{key:String,folder:Option<String>},CreateFolder{name:String,parent:Option<String>},RenameFolder{id:String,name:String},MoveFolder{id:String,parent:Option<String>},DeleteFolder{id:String}}
fn apply(c:&mut Catalog,edit:Edit)->Result<(),String>{match edit{
 Edit::Publish{key,folder}=>{
  if !hex64(&key){return Err(invalid());}
  if let Some(id)=c.entries.get(&key).and_then(|e|e.library_id.as_deref()){if c.active_key(id).is_some_and(|k|k!=key.as_str()){return Err("RW_TX_LIBRARY_USE_ACTIVATE_REVISION".into());}}
  let e=c.entries.entry(key.clone()).or_default();if e.library_id.is_none(){e.library_id=Some(make_id("library_",&key));e.revision=Some(1);}e.published=true;if folder.is_some(){e.folder=folder;}
 },
 Edit::Advance{key,new_key}=>{
  if key==new_key||!hex64(&new_key)||c.protected(&new_key){return Err("RW_TX_LIBRARY_REVISION_ALREADY_OWNED".into());}
  let from=c.entries.get(&key).filter(|e|e.published).cloned().ok_or_else(invalid)?;let id=from.library_id.clone().ok_or_else(invalid)?;
  let rev=c.entries.values().filter(|e|e.library_id.as_ref()==Some(&id)).map(Entry::revision).max().ok_or_else(invalid)?.checked_add(1).ok_or_else(invalid)?;
  c.entries.insert(new_key.clone(),Entry{folder:None,library_id:Some(id),published:false,revision:Some(rev),library_name:from.library_name.clone()});c.switch_head(&key,&new_key)?;
 },
 Edit::Activate{key,revision_key}=>c.switch_head(&key,&revision_key)?,
 Edit::RenameLibrary{key,name}=>{if !library_name_ok(&name){return Err(invalid());}let id=c.entries.get(&key).filter(|e|e.published).and_then(|e|e.library_id.clone()).ok_or_else(invalid)?;for e in c.entries.values_mut().filter(|e|e.library_id.as_ref()==Some(&id)){e.library_name=Some(name.clone());}},
 Edit::Remove{key}=>{let e=c.entries.get_mut(&key).filter(|e|e.published).ok_or_else(invalid)?;e.published=false;},
 Edit::Place{key,folder}=>{if !hex64(&key){return Err(invalid());}c.entries.entry(key).or_default().folder=folder;},
 Edit::CreateFolder{name,parent}=>{let seed=serde_json::to_string(&(&name,&parent)).map_err(|_|invalid())?;let mut n=0;let id=loop{let id=make_id("folder_",&format!("{seed}:{n}"));if !c.folders.contains_key(&id){break id;}n+=1;};c.folders.insert(id,Folder{name,parent});},
 Edit::RenameFolder{id,name}=>c.folders.get_mut(&id).ok_or_else(invalid)?.name=name,
 Edit::MoveFolder{id,parent}=>c.folders.get_mut(&id).ok_or_else(invalid)?.parent=parent,
 Edit::DeleteFolder{id}=>{if c.folders.values().any(|f|f.parent.as_deref()==Some(id.as_str()))||c.entries.values().any(|e|e.folder.as_deref()==Some(id.as_str())){return Err("RW_TX_FOLDER_NOT_EMPTY".into());}c.folders.remove(&id).ok_or_else(invalid)?;},
 }c.validate()}
// Strict output interface for a revision family. Pixel dimensions and ownership
// may differ. All used GPU variants are still staged on explicit scene adoption.
fn compatible_revision(old:&Value,new:&Value)->Result<(),String>{
 fn signature(m:&Value)->Result<BTreeMap<String,(String,String)>,String>{let mut out=BTreeMap::new();for o in m["outputs"].as_array().ok_or_else(invalid)?{let get=|k:&str|o[k].as_str().map(str::to_owned).ok_or_else(invalid);if out.insert(get("id")?,(get("semantic")?,get("encoding")?)).is_some(){return Err(invalid());}}if out.is_empty(){return Err(invalid());}Ok(out)}
 if signature(old)?!=signature(new)?{return Err("RW_TX_LIBRARY_REVISION_INTERFACE_MISMATCH".into());}Ok(())
}
#[tauri::command]
pub async fn rw_texture_library_edit(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,edit:Edit,expected_hash:Option<String>)->Result<Value,String>{
 crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;let (mut c,h)=load(p)?;
 if h!=expected_hash{return Err("RW_TX_LIBRARY_CONFLICT: refresh catalog".into());}
 // Validate actual immutable source records, not a client-supplied output list.
 let mut name_for=None;
 match &edit{
  Edit::Publish{key,..}=>{let (m,_)=record(p,key)?;if c.entries.get(key).and_then(|e|e.library_name.as_ref()).is_none(){let mut row=json!({"name":crate::procedural_texture_production::display_name(&m)});crate::procedural_texture_production::apply_catalog_meta(p,key,&mut row)?;name_for=Some((key.clone(),row["name"].as_str().ok_or_else(invalid)?.to_owned()));}},
  Edit::Place{key,..}=>{record(p,key)?;},
  Edit::Advance{key,new_key}=>{let (old,_)=record(p,key)?;let (new,_)=record(p,new_key)?;compatible_revision(&old,&new)?;
   if c.entries.get(key).and_then(|e|e.library_name.as_ref()).is_none(){let mut row=json!({"name":crate::procedural_texture_production::display_name(&old)});crate::procedural_texture_production::apply_catalog_meta(p,key,&mut row)?;let name=row["name"].as_str().ok_or_else(invalid)?.to_owned();if !library_name_ok(&name){return Err(invalid());}c.entries.get_mut(key).ok_or_else(invalid)?.library_name=Some(name);}},
  Edit::Activate{key,revision_key}=>{let (old,_)=record(p,key)?;let (new,_)=record(p,revision_key)?;compatible_revision(&old,&new)?;},_=>{}
 }
 apply(&mut c,edit)?;
 if let Some((key,name))=name_for{if !library_name_ok(&name){return Err(invalid());}c.entries.get_mut(&key).ok_or_else(invalid)?.library_name=Some(name);}let digest=save(p,&c,h.as_deref())?;Ok(json!({"catalog":c,"catalogHash":digest}))
 }).await.map_err(|_|"RW_TX_LIBRARY_WORKER_FAILED")?
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn texture_library_membership_and_folder_invariants(){let key="a".repeat(64);let mut c=Catalog::default();apply(&mut c,Edit::Publish{key:key.clone(),folder:None}).unwrap();let id=c.entries[&key].library_id.clone();apply(&mut c,Edit::Remove{key:key.clone()}).unwrap();assert!(c.protected(&key));assert!(!c.published(&key));apply(&mut c,Edit::Publish{key:key.clone(),folder:None}).unwrap();assert_eq!(c.entries[&key].library_id,id);apply(&mut c,Edit::CreateFolder{name:"Metals".into(),parent:None}).unwrap();let f=c.folders.keys().next().unwrap().clone();apply(&mut c,Edit::Place{key,folder:Some(f.clone())}).unwrap();assert!(apply(&mut c,Edit::DeleteFolder{id:f.clone()}).is_err());assert!(apply(&mut c,Edit::MoveFolder{id:f.clone(),parent:Some(f)}).is_err());}
 #[test]fn library_revision_head_preserves_identity_and_old_sources(){
  let a="a".repeat(64);let b="b".repeat(64);let mut c=Catalog::default();apply(&mut c,Edit::Publish{key:a.clone(),folder:None}).unwrap();let id=c.entries[&a].library_id.clone();
  apply(&mut c,Edit::Advance{key:a.clone(),new_key:b.clone()}).unwrap();assert_eq!(c.entries[&b].library_id,id);assert_eq!(c.entries[&b].revision(),2);assert!(!c.published(&a)&&c.protected(&a)&&c.published(&b));
  apply(&mut c,Edit::Activate{key:b.clone(),revision_key:a.clone()}).unwrap();assert!(c.published(&a)&&!c.published(&b)&&c.protected(&b));assert!(apply(&mut c,Edit::Publish{key:b.clone(),folder:None}).is_err());
 }
}
