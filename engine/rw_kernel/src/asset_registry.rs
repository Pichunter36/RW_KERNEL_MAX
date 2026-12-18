//! S2.1: stable asset identity, content revision and shared-instance reference tracking.
//! Independent of Tauri, viewport and IO. The registry owns metadata, not transforms.
use std::collections::{BTreeMap,BTreeSet};
use std::hash::{Hash,Hasher};

#[derive(Clone,Debug,PartialEq)]
pub struct AssetDescriptor {pub id:String,pub kind:String,pub dimensions:[f64;3]}
impl AssetDescriptor {
 pub fn fingerprint(&self)->u64 {
  let mut h=std::collections::hash_map::DefaultHasher::new();
  self.kind.hash(&mut h); for v in self.dimensions {v.to_bits().hash(&mut h);}h.finish()
 }
 pub fn validate(&self)->Result<(),String>{
  if self.id.is_empty()||self.kind.is_empty()||self.dimensions.iter().any(|v|!v.is_finite()||*v<=0.) {return Err("INVALID_ASSET_DESCRIPTOR".into())}Ok(())
 }
}
#[derive(Clone,Debug)]
pub struct AssetRecord {pub descriptor:AssetDescriptor,pub revision:u64,pub fingerprint:u64,pub instances:BTreeSet<String>}
#[derive(Clone,Debug,PartialEq)]
pub struct AssetChange {pub id:String,pub revision:u64,pub changed:bool,pub affected_instances:Vec<String>}
#[derive(Default)]
pub struct AssetRegistry {assets:BTreeMap<String,AssetRecord>,object_assets:BTreeMap<String,String>}
impl AssetRegistry {
 pub fn new()->Self{Self::default()}
 pub fn upsert(&mut self,desc:AssetDescriptor)->Result<AssetChange,String>{
  desc.validate()?;let fingerprint=desc.fingerprint();let id=desc.id.clone();
  let record=self.assets.entry(id.clone()).or_insert_with(||AssetRecord{descriptor:desc.clone(),revision:0,fingerprint:0,instances:BTreeSet::new()});
  let changed=record.revision==0||record.fingerprint!=fingerprint;
  if changed{record.revision=record.revision.checked_add(1).ok_or("REVISION_OVERFLOW")?;record.fingerprint=fingerprint;record.descriptor=desc;}
  Ok(AssetChange{id,revision:record.revision,changed,affected_instances:if changed{record.instances.iter().cloned().collect()}else{vec![]}})
 }
 pub fn bind(&mut self,object:&str,asset:&str)->Result<(),String>{
  if !self.assets.contains_key(asset){return Err("ASSET_NOT_FOUND".into())}
  if let Some(old)=self.object_assets.insert(object.into(),asset.into()){if let Some(r)=self.assets.get_mut(&old){r.instances.remove(object);}}
  self.assets.get_mut(asset).unwrap().instances.insert(object.into());Ok(())
 }
 pub fn unbind(&mut self,object:&str){if let Some(id)=self.object_assets.remove(object){if let Some(r)=self.assets.get_mut(&id){r.instances.remove(object);}}}
 pub fn bound_objects(&self)->Vec<String>{self.object_assets.keys().cloned().collect()}
 pub fn record(&self,id:&str)->Option<&AssetRecord>{self.assets.get(id)}
 pub fn asset_for(&self,object:&str)->Option<&str>{self.object_assets.get(object).map(String::as_str)}
 pub fn instance_count(&self,id:&str)->usize{self.assets.get(id).map(|r|r.instances.len()).unwrap_or(0)}
 pub fn count(&self)->usize{self.assets.len()}
 pub fn remove_unreferenced(&mut self,id:&str)->Result<(),String>{
  let r=self.assets.get(id).ok_or("ASSET_NOT_FOUND")?;if !r.instances.is_empty(){return Err("ASSET_IN_USE".into())}
  self.assets.remove(id);Ok(())
 }
}
#[cfg(test)]mod tests{
 use super::*;
 fn d(id:&str,width:f64)->AssetDescriptor{AssetDescriptor{id:id.into(),kind:"box".into(),dimensions:[width,10.,10.]}}
 #[test]fn revision_changes_only_on_geometry_edits(){let mut r=AssetRegistry::new();let x=r.upsert(d("a",10.)).unwrap();assert_eq!(x.revision,1);assert!(!r.upsert(d("a",10.)).unwrap().changed);assert_eq!(r.upsert(d("a",20.)).unwrap().revision,2);}
 #[test]fn shared_instances_follow_same_revision(){let mut r=AssetRegistry::new();r.upsert(d("asset",10.)).unwrap();r.bind("one","asset").unwrap();r.bind("two","asset").unwrap();let change=r.upsert(d("asset",11.)).unwrap();assert_eq!(change.affected_instances,vec!["one","two"]);assert_eq!(r.instance_count("asset"),2);}
 #[test]fn rebind_and_guard(){let mut r=AssetRegistry::new();r.upsert(d("a",1.)).unwrap();r.upsert(d("b",2.)).unwrap();r.bind("obj","a").unwrap();r.bind("obj","b").unwrap();assert_eq!(r.instance_count("a"),0);assert!(r.remove_unreferenced("b").is_err());r.unbind("obj");r.remove_unreferenced("b").unwrap();}
}
