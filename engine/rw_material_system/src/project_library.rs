//! One independent local catalog per authenticated project. No Pilot or renderer dependency.
//! Immutable content-addressed objects; the catalog is the only mutable commit point.
use serde::{Deserialize,Serialize};
use serde_json::Value;
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},fs::{self,File,OpenOptions},io::{Read,Write},path::{Path,PathBuf}};
const INDEX_LIMIT:usize=4*1024*1024;
pub const OBJECT_LIMIT:usize=240*1024*1024;
pub const CLOSURE_LIMIT:usize=512*1024*1024;
const MAX_ENTRIES:usize=2000;
const MAX_FOLDERS:usize=512;
const MAX_OBJECTS:usize=256;
const MAX_REVISIONS:usize=64;
pub fn digest(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
pub fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'a'..=b'f'))}
fn identity(s:&str,prefix:&str)->bool{s.strip_prefix(prefix).is_some_and(hex64)}
fn text(s:&str,n:usize,empty:bool)->bool{s==s.trim()&&(empty||!s.is_empty())&&s.chars().count()<=n&&!s.chars().any(char::is_control)}
fn err(s:&str)->String{format!("RW_PROJECT_LIBRARY_{s}")}
fn io(e:std::io::Error)->String{format!("RW_PROJECT_LIBRARY_IO: {e}")}
fn json<T:Serialize>(v:&T)->Result<Vec<u8>,String>{serde_json::to_vec(v).map_err(|_|err("JSON"))}
fn decode<T:serde::de::DeserializeOwned>(v:&[u8])->Result<T,String>{serde_json::from_slice(v).map_err(|_|err("SCHEMA"))}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum Kind{Material,Generator,#[serde(rename="materialModule")] MaterialModule}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub enum ObjectKind{RecipeRevision,TextureBundle}
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ObjectRef{pub kind:ObjectKind,pub key:String,pub bytes:u64}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Closure{pub schema:String,pub kind:Kind,pub payload_contract:String,pub payload:Value,pub objects:Vec<ObjectRef>}
impl Closure{
 pub fn validate(&self)->Result<(),String>{
  if self.schema!="rw.projectLibrary.closure/1"||!text(&self.payload_contract,128,false)||!self.payload.is_object()||self.objects.len()>MAX_OBJECTS||json(self)?.len()>INDEX_LIMIT{return Err(err("CLOSURE"));}
  let mut seen=BTreeSet::new();let mut total=0u64;
  for o in &self.objects{if !hex64(&o.key)||o.bytes==0||o.bytes>OBJECT_LIMIT as u64||!seen.insert((&o.kind,&o.key)){return Err(err("OBJECT_REF"));}total=total.checked_add(o.bytes).ok_or_else(||err("BUDGET"))?;}
  if total>CLOSURE_LIMIT as u64{return Err(err("BUDGET"));}Ok(())
 }
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Folder{pub id:String,pub parent_id:Option<String>,pub name:String}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Metadata{pub name:String,pub folder_id:Option<String>,pub tags:Vec<String>,pub description:String}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Entry{pub id:String,pub kind:Kind,pub metadata:Metadata,pub revision:String,pub previous:Vec<String>}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Catalog{pub schema:String,pub project_key:String,pub generation:u64,pub folders:Vec<Folder>,pub entries:Vec<Entry>}
impl Catalog{
 fn empty(project_key:&str)->Self{Self{schema:"rw.projectLibrary.catalog/1".into(),project_key:project_key.into(),generation:0,folders:vec![],entries:vec![]}}
 fn validate(&self,project_key:&str)->Result<(),String>{
  if self.schema!="rw.projectLibrary.catalog/1"||self.project_key!=project_key||self.folders.len()>MAX_FOLDERS||self.entries.len()>MAX_ENTRIES||json(self)?.len()>INDEX_LIMIT{return Err(err("CATALOG"));}
  let mut folders=BTreeMap::new();let mut siblings=BTreeSet::new();
  for f in &self.folders{if !identity(&f.id,"lf_")||!text(&f.name,64,false)||f.name.contains('/')||f.name.contains('\\')||f.name=="."||f.name==".."||folders.insert(f.id.as_str(),f.parent_id.as_deref()).is_some()||!siblings.insert((f.parent_id.as_deref(),f.name.to_lowercase())){return Err(err("FOLDER"));}}
  for &id in folders.keys(){let mut next=Some(id);let mut visited=BTreeSet::new();while let Some(k)=next{if visited.len()>=8||!visited.insert(k){return Err(err("FOLDER_CYCLE_OR_DEPTH"));}next=*folders.get(k).ok_or_else(||err("FOLDER_MISSING"))?;}}
  let mut entries=BTreeSet::new();for e in &self.entries{let m=&e.metadata;
   if !identity(&e.id,"le_")||!entries.insert(&e.id)||!hex64(&e.revision)||e.previous.len()>MAX_REVISIONS||e.previous.iter().any(|r|!hex64(r))||e.previous.iter().collect::<BTreeSet<_>>().len()!=e.previous.len()||e.previous.contains(&e.revision)||!text(&m.name,64,false)||m.folder_id.as_deref().is_some_and(|id|!folders.contains_key(id))||!text(&m.description,256,true)||m.tags.len()>12||m.tags.iter().any(|t|!text(t,32,false))||m.tags.iter().collect::<BTreeSet<_>>().len()!=m.tags.len(){return Err(err("ENTRY"));}
  }Ok(())
 }
}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Snapshot{pub etag:String,pub catalog:Catalog}
#[derive(Debug,Deserialize)]
#[serde(tag="kind",rename_all="camelCase",rename_all_fields="camelCase",deny_unknown_fields)]
pub enum Edit{CreateFolder{parent_id:Option<String>,name:String},RenameFolder{id:String,name:String},MoveFolder{id:String,parent_id:Option<String>},DeleteFolder{id:String},OrganizeEntry{id:String,metadata:Metadata},DeleteEntry{id:String}}
// Trusted app-data parent. All user-derived components are digests/validated IDs.
// Reject symlinks and Windows reparse points in the repository's own namespace.
fn is_link(meta:&fs::Metadata)->bool{
 if meta.file_type().is_symlink(){return true;}
 #[cfg(windows)]{use std::os::windows::fs::MetadataExt;return meta.file_attributes()&0x400!=0;}
 #[cfg(not(windows))]{false}
}
fn check(path:&Path,dir:bool)->Result<bool,String>{match fs::symlink_metadata(path){Ok(m)=>{if is_link(&m)||(if dir{!m.is_dir()}else{!m.is_file()}){return Err(err("UNSAFE_PATH"));}Ok(true)},Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(false),Err(e)=>Err(io(e))}}
fn ensure_dir(path:&Path)->Result<(),String>{if !check(path,true)?{match fs::create_dir(path){Ok(())=>{},Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(io(e))};if !check(path,true)?{return Err(err("DIRECTORY"));}}Ok(())}
fn read(path:&Path,limit:usize)->Result<Option<Vec<u8>>,String>{if !check(path,false)?{return Ok(None);}let file=File::open(path).map_err(io)?;let len=file.metadata().map_err(io)?.len();if len>limit as u64{return Err(err("BUDGET"));}let mut bytes=Vec::new();file.take(limit as u64+1).read_to_end(&mut bytes).map_err(io)?;if bytes.len() as u64!=len{return Err(err("READ_CHANGED"));}Ok(Some(bytes))}
// Windows uses an OS-owned mutex: crash/abandonment releases it. The catalog
// is committed only by rename of a synced temp file; no separate mutable HEAD.
#[cfg(windows)]
mod lock{
 use super::*;use std::ffi::c_void;
 #[link(name="kernel32")]
 extern "system"{fn CreateMutexW(attributes:*mut c_void,initial_owner:i32,name:*const u16)->*mut c_void;fn WaitForSingleObject(handle:*mut c_void,millis:u32)->u32;fn ReleaseMutex(handle:*mut c_void)->i32;fn CloseHandle(handle:*mut c_void)->i32;}
 pub struct Guard(*mut c_void);
 impl Guard{pub fn acquire(root:&Path)->Result<Self,String>{let canonical=fs::canonicalize(root).map_err(io)?;let name=format!("Local\\RW_KERNEL_MAX_PROJECT_LIBRARY_{}",digest(canonical.to_string_lossy().to_lowercase().as_bytes()));let wide=name.encode_utf16().chain(Some(0)).collect::<Vec<_>>();unsafe{let h=CreateMutexW(std::ptr::null_mut(),0,wide.as_ptr());if h.is_null(){return Err(err("LOCK"));}match WaitForSingleObject(h,5000){0|0x80=>Ok(Self(h)),_=>{CloseHandle(h);Err(err("BUSY"))}}}}}
 impl Drop for Guard{fn drop(&mut self){unsafe{ReleaseMutex(self.0);CloseHandle(self.0);}}}
}
#[cfg(not(windows))]
mod lock{
 use super::*;
 // Portable oracle only; production desktop is Windows. A crashed portable
 // writer leaves a fail-closed lock, not a silently stolen transaction.
 pub struct Guard(PathBuf);impl Guard{pub fn acquire(root:&Path)->Result<Self,String>{let path=root.join("writer.lock");OpenOptions::new().write(true).create_new(true).open(&path).map_err(|_|err("BUSY"))?;Ok(Self(path))}}
 impl Drop for Guard{fn drop(&mut self){let _=fs::remove_file(&self.0);}}
}
fn write_atomic(path:&Path,bytes:&[u8])->Result<(),String>{
 let tmp=path.with_extension("pending");if check(&tmp,false)?{fs::remove_file(&tmp).map_err(io)?;}let mut f=OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(io)?;
 let result:Result<(),String>=(||{f.write_all(bytes).map_err(io)?;f.sync_all().map_err(io)?;drop(f);check(path,false)?;fs::rename(&tmp,path).map_err(io)})();if result.is_err(){let _=fs::remove_file(&tmp);}result
}
pub struct Repository{root:PathBuf,key:String}
impl Repository{
 /// No caller chooses a library ID. The authorized project identity selects
 /// exactly one catalog under the private application data directory.
 pub fn for_project(app_data:&Path,project_uid:&str)->Result<Self,String>{if !text(project_uid,256,false){return Err(err("PROJECT_ID"));}let key=digest(format!("rw.projectLibrary/1\0{project_uid}").as_bytes());let base=app_data.join("project_library");let version=base.join("v1");let root=version.join(&key);fs::create_dir_all(app_data).map_err(io)?;for p in [&base,&version,&root,&root.join("objects")]{ensure_dir(p)?;}Ok(Self{root,key})}
 fn read_index(&self)->Result<Snapshot,String>{let catalog=match read(&self.root.join("library.json"),INDEX_LIMIT)?{Some(b)=>decode(&b)?,None=>Catalog::empty(&self.key)};catalog.validate(&self.key)?;Ok(Snapshot{etag:digest(&json(&catalog)?),catalog})}
 pub fn list(&self)->Result<Snapshot,String>{self.read_index()}
 fn checked_index(&self,expected:&str)->Result<Snapshot,String>{let s=self.read_index()?;if s.etag!=expected{return Err(err("STALE_CATALOG"));}Ok(s)}
 fn commit(&self,mut c:Catalog)->Result<Snapshot,String>{c.generation=c.generation.checked_add(1).ok_or_else(||err("GENERATION"))?;c.validate(&self.key)?;let bytes=json(&c)?;write_atomic(&self.root.join("library.json"),&bytes)?;
  // The writer guard remains held in edit/save. Do not return an imagined
  // snapshot if the replacement was written but its readback cannot be proven.
  let actual_bytes=read(&self.root.join("library.json"),INDEX_LIMIT).map_err(|e|format!("{}: reload catalog before retry: {e}",err("COMMIT_UNCERTAIN")))?.ok_or_else(||err("COMMIT_UNCERTAIN"))?;
  if actual_bytes!=bytes{return Err(err("COMMIT_UNCERTAIN"));}
  let actual=self.read_index().map_err(|e|format!("{}: reload catalog before retry: {e}",err("COMMIT_UNCERTAIN")))?;
  if actual.catalog!=c||actual.etag!=digest(&bytes){return Err(err("COMMIT_UNCERTAIN"));}Ok(actual)}
 fn object_path(&self,key:&str)->Result<PathBuf,String>{if !hex64(key){return Err(err("OBJECT_KEY"));}let dir=self.root.join("objects");if !check(&dir,true)?{return Err(err("OBJECT_STORE"));}Ok(dir.join(key))}
 fn read_object(&self,key:&str,limit:usize)->Result<Vec<u8>,String>{let b=read(&self.object_path(key)?,limit)?.ok_or_else(||err("OBJECT_MISSING"))?;if digest(&b)!=key{return Err(err("OBJECT_HASH"));}Ok(b)}
 fn put_object(&self,key:&str,bytes:&[u8])->Result<(),String>{if bytes.len()>OBJECT_LIMIT||digest(bytes)!=key{return Err(err("OBJECT_HASH"));}let path=self.object_path(key)?;if let Some(old)=read(&path,bytes.len())?{if old!=bytes{return Err(err("OBJECT_CONFLICT"));}return Ok(());}write_atomic(&path,bytes)?;
  if self.read_object(key,bytes.len())?!=bytes{return Err(err("OBJECT_READBACK"));}Ok(())}
 pub fn edit(&self,expected:&str,edit:Edit)->Result<Snapshot,String>{let _guard=lock::Guard::acquire(&self.root)?;let s=self.checked_index(expected)?;let mut c=s.catalog;
  match edit{
   Edit::CreateFolder{parent_id,name}=>{let id=format!("lf_{}",digest(&json(&(expected,&parent_id,&name))?));c.folders.push(Folder{id,parent_id,name});},
   Edit::RenameFolder{id,name}=>c.folders.iter_mut().find(|f|f.id==id).ok_or_else(||err("FOLDER_MISSING"))?.name=name,
   Edit::MoveFolder{id,parent_id}=>c.folders.iter_mut().find(|f|f.id==id).ok_or_else(||err("FOLDER_MISSING"))?.parent_id=parent_id,
   Edit::DeleteFolder{id}=>{if !c.folders.iter().any(|f|f.id==id)||c.folders.iter().any(|f|f.parent_id.as_deref()==Some(id.as_str()))||c.entries.iter().any(|e|e.metadata.folder_id.as_deref()==Some(id.as_str())){return Err(err("FOLDER_NOT_EMPTY_OR_MISSING"));}c.folders.retain(|f|f.id!=id);},
   Edit::OrganizeEntry{id,metadata}=>c.entries.iter_mut().find(|e|e.id==id).ok_or_else(||err("ENTRY_MISSING"))?.metadata=metadata,
   Edit::DeleteEntry{id}=>{if !c.entries.iter().any(|e|e.id==id){return Err(err("ENTRY_MISSING"));}c.entries.retain(|e|e.id!=id);}
  }self.commit(c)
 }
 /// The adapter owns typed source validation. The repository checks the exact
 /// immutable object set, byte lengths and content identity, before index commit.
 pub fn save(&self,expected:&str,replace:Option<&str>,metadata:Metadata,closure:&Closure,objects:&BTreeMap<String,Vec<u8>>)->Result<Snapshot,String>{
  closure.validate()?;if objects.len()!=closure.objects.iter().map(|o|&o.key).collect::<BTreeSet<_>>().len(){return Err(err("CLOSURE_OBJECT_SET"));}
  for o in &closure.objects{let b=objects.get(&o.key).ok_or_else(||err("OBJECT_MISSING"))?;if b.len() as u64!=o.bytes||digest(b)!=o.key{return Err(err("OBJECT_HASH"));}}
  let root=json(closure)?;let revision=digest(&root);
  if closure.kind==Kind::MaterialModule{crate::material_graph::ResolvedMaterialModuleRevision::from_closure(&revision,closure).map_err(|e|format!("{}: {}",e.code,e.message))?;}
  let _guard=lock::Guard::acquire(&self.root)?;let mut c=self.checked_index(expected)?.catalog;
  if let Some(id)=replace{let e=c.entries.iter_mut().find(|e|e.id==id&&e.kind==closure.kind).ok_or_else(||err("ENTRY_MISSING"))?;if e.revision!=revision{e.previous.retain(|r|r!=&revision);e.previous.push(e.revision.clone());e.revision=revision.clone();}e.metadata=metadata;}
  else{let id=format!("le_{}",digest(&json(&(expected,&revision,&metadata))?));c.entries.push(Entry{id,kind:closure.kind,metadata,revision:revision.clone(),previous:vec![]});}
  c.validate(&self.key)?;for (key,bytes) in objects{self.put_object(key,bytes)?;}self.put_object(&revision,&root)?;self.commit(c)
 }
 pub fn peek(&self,id:&str,revision:&str)->Result<Closure,String>{let s=self.read_index()?;let entry=s.catalog.entries.iter().find(|e|e.id==id&&e.revision==revision).ok_or_else(||err("ENTRY_CHANGED"))?;let root=self.read_object(revision,INDEX_LIMIT)?;let closure:Closure=decode(&root)?;closure.validate()?;if closure.kind!=entry.kind{return Err(err("ENTRY_KIND"));}Ok(closure)}
 /// Call pins may address an accepted historical revision of the same entry.
 /// Ordinary library preview/import continues to use HEAD-only peek/load.
 pub fn resolve_material_module(&self,id:&str,revision:&str)->Result<crate::material_graph::ResolvedMaterialModuleRevision,String>{
  self.material_module_revision(id,revision)?.resolve().map_err(|e|format!("{}: {}",e.code,e.message))
 }
 /// Stage exact immutable bytes for a scene-owned callable snapshot. No HEAD
 /// substitution, caller-provided path, or ordinary independent-copy import.
 pub fn material_module_revision(&self,id:&str,revision:&str)->Result<crate::material_graph::SceneMaterialModuleRevision,String>{
  let snapshot=self.read_index()?;
  let entry=snapshot.catalog.entries.iter().find(|e|e.id==id&&e.kind==Kind::MaterialModule&&(e.revision==revision||e.previous.iter().any(|r|r==revision))).ok_or_else(||err("MODULE_PIN_MISSING"))?;
  let closure:Closure=decode(&self.read_object(revision,INDEX_LIMIT)?)?;
  if closure.kind!=entry.kind{return Err(err("ENTRY_KIND"));}
  let record=crate::material_graph::SceneMaterialModuleRevision{entry_id:id.into(),revision:revision.into(),closure};
  record.resolve().map_err(|e|format!("{}: {}",e.code,e.message))?;Ok(record)
 }
 /// Exact historical callable record plus immutable object bytes, not HEAD.
 pub fn load_material_module(&self,id:&str,revision:&str)->Result<(crate::material_graph::SceneMaterialModuleRevision,BTreeMap<String,Vec<u8>>),String>{
  let record=self.material_module_revision(id,revision)?;let mut out=BTreeMap::new();for o in &record.closure.objects{let b=self.read_object(&o.key,o.bytes as usize)?;if b.len() as u64!=o.bytes{return Err(err("OBJECT_LENGTH"));}out.insert(o.key.clone(),b);}Ok((record,out))
 }
 pub fn load(&self,id:&str,revision:&str)->Result<(Closure,BTreeMap<String,Vec<u8>>),String>{let closure=self.peek(id,revision)?;let mut out=BTreeMap::new();for o in &closure.objects{let b=self.read_object(&o.key,o.bytes as usize)?;if b.len() as u64!=o.bytes{return Err(err("OBJECT_LENGTH"));}out.insert(o.key.clone(),b);}Ok((closure,out))}
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn one_project_catalog_cas_and_immutable_closure(){let dir=std::env::temp_dir().join(format!("rw_project_library_test_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));let a=Repository::for_project(&dir,"project-a").unwrap();let b=Repository::for_project(&dir,"project-a").unwrap();let other=Repository::for_project(&dir,"project-b").unwrap();let start=a.list().unwrap();let folder=a.edit(&start.etag,Edit::CreateFolder{parent_id:None,name:"Metals".into()}).unwrap();assert_eq!(b.list().unwrap().etag,folder.etag);assert!(b.edit(&start.etag,Edit::CreateFolder{parent_id:None,name:"Stale".into()}).is_err());assert!(other.list().unwrap().catalog.folders.is_empty());let payload=b"fixture".to_vec();let key=digest(&payload);let objects=BTreeMap::from([(key.clone(),payload)]);let root=Closure{schema:"rw.projectLibrary.closure/1".into(),kind:Kind::Material,payload_contract:"test/1".into(),payload:serde_json::json!({"fixture":1}),objects:vec![ObjectRef{kind:ObjectKind::TextureBundle,key:key.clone(),bytes:7}]};let metadata=Metadata{name:"Steel".into(),folder_id:Some(folder.catalog.folders[0].id.clone()),tags:vec![],description:String::new()};let saved=a.save(&folder.etag,None,metadata,&root,&objects).unwrap();let e=&saved.catalog.entries[0];assert_eq!(b.peek(&e.id,&e.revision).unwrap(),root);assert!(b.peek(&e.id,&digest(b"wrong revision")).is_err());assert_eq!(b.load(&e.id,&e.revision).unwrap(),(root,objects));assert!(a.edit(&saved.etag,Edit::DeleteFolder{id:folder.catalog.folders[0].id.clone()}).is_err());fs::write(a.object_path(&key).unwrap(),b"corrupt").unwrap();assert!(b.peek(&e.id,&e.revision).is_ok());assert!(b.load(&e.id,&e.revision).is_err());assert!(other.load(&e.id,&e.revision).is_err());fs::remove_dir_all(dir).unwrap();}
}
