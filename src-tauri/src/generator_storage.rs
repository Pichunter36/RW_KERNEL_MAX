//! Canonical Generator/Module split storage. No legacy catalog or activation path.
use crate::{material_texture_storage::{read_verified,write_verified},procedural_texture_production::{hash,hex64},texture_graph::is_graph_id};
use rw_pilot_client::PilotClient;
use serde_json::{json,Map,Value};
pub(crate) const ROOT:&str="generators/v1";
const ITEM_LIMIT:usize=1024*1024;
fn invalid()->String{"RW_GENERATOR_STORAGE_INVALID".into()}
fn bytes(v:&Value)->Result<Vec<u8>,String>{serde_json::to_vec(v).map_err(|_|invalid())}
pub(crate) fn value_hash(v:&Value)->Result<String,String>{Ok(hash(&bytes(v)?))}
fn key_ok(kind:&str,key:&str)->bool{match kind{"graphs"|"heads"=>is_graph_id(key),"revisions"=>hex64(key),_=>false}}
fn item_path(root:&str,kind:&str,key:&str)->Result<String,String>{if !key_ok(kind,key){return Err(invalid())}Ok(format!("{root}/{kind}/{key}.json"))}
fn read_item(p:&mut PilotClient,path:&str)->Result<Option<(String,Value)>,String>{read_verified(p,path,ITEM_LIMIT)?.map(|(h,b)|serde_json::from_slice(&b).map(|v|(h,v)).map_err(|_|invalid())).transpose()}
fn immutable(p:&mut PilotClient,path:&str,v:&Value)->Result<(),String>{let b=bytes(v)?;if b.len()>ITEM_LIMIT{return Err(invalid());}if let Some((_,old))=read_verified(p,path,ITEM_LIMIT)?{if old!=b{return Err("RW_GENERATOR_IMMUTABLE_CONFLICT".into());}return Ok(())}write_verified(p,path,&b,None)}
pub(crate) fn valid_folder(s:&str)->bool{s.chars().count()<=160&&!s.contains('\\')&&!s.chars().any(char::is_control)&&(s.is_empty()||s.split('/').count()<=8&&s.split('/').all(|x|!x.is_empty()&&x==x.trim()&&x!="."&&x!=".."))}
pub(crate) fn read_map(p:&mut PilotClient,root:&str,kind:&str)->Result<(Map<String,Value>,Map<String,Value>),String>{
 let prefix=format!("{root}/{kind}");let rows=p.list_files(Some(&prefix)).map_err(|e|e.to_string())?;let mut data=Map::new();let mut hashes=Map::new();let directory=format!("{prefix}/");
 for row in rows.as_array().ok_or_else(invalid)?{let path=row.as_str().ok_or_else(invalid)?;let key=path.strip_prefix(directory.as_str()).and_then(|s|s.strip_suffix(".json")).filter(|k|key_ok(kind,k)).ok_or_else(invalid)?;let(h,v)=read_item(p,path)?.ok_or_else(invalid)?;if data.insert(key.to_owned(),v).is_some(){return Err(invalid());}hashes.insert(key.to_owned(),json!(h));}
 Ok((data,hashes))
}
/// Verify the exact persisted working snapshot, not an arbitrary supplied draft.
/// The caller checks this both before expensive admission and just before HEAD commit.
pub(crate) fn require_saved_graph(p:&mut PilotClient,root:&str,id:&str,draft:&Value)->Result<(),String>{
 let path=item_path(root,"graphs",id)?;
 let (_,saved)=read_item(p,&path)?.ok_or("RW_TG_REVISION_SOURCE_NOT_SAVED")?;
 verify_saved_graph(&saved,id,draft)
}
fn verify_saved_graph(saved:&Value,id:&str,draft:&Value)->Result<(),String>{
 if saved["recipe"]["id"].as_str()!=Some(id)||draft["recipe"]["id"].as_str()!=Some(id)||saved!=draft{return Err("RW_TG_REVISION_SOURCE_CHANGED: Reload saved graph before publishing".into());}
 if saved["authoring"]["archived"]!=false{return Err("RW_TG_REVISION_SOURCE_ARCHIVED".into());}
 Ok(())
}
pub(crate) fn save_graph(p:&mut PilotClient,root:&str,id:&str,draft:&Value,expected:Option<&str>)->Result<(),String>{let path=item_path(root,"graphs",id)?;let prior=read_item(p,&path)?;let current=prior.as_ref().map(|(h,_)|h.clone());if current.as_deref()!=expected{return Err("RW_TG_CONFLICT: reload this document before saving".into());}let b=bytes(draft)?;if b.len()>ITEM_LIMIT{return Err(invalid());}write_verified(p,&path,&b,expected).map_err(|e|format!("RW_TG_SAVE_UNCERTAIN: Reload before retry. {e}"))}
pub(crate) fn delete_graph(p:&mut PilotClient,root:&str,id:&str,expected:&str)->Result<(),String>{
 let path=item_path(root,"graphs",id)?;let (actual,_)=read_item(p,&path)?.ok_or("RW_TG_GRAPH_MISSING")?;
 if actual!=expected{return Err("RW_TG_CONFLICT: reload this document before deleting".into());}
 p.delete_file(&path,expected).map_err(|e|e.to_string())?;
 if read_item(p,&path)?.is_some(){return Err("RW_GENERATOR_DELETE_READBACK_MISMATCH".into());}Ok(())
}
pub(crate) fn load_recipes(p:&mut PilotClient,root:&str)->Result<Value,String>{let(revisions,_)=read_map(p,root,"revisions")?;let(heads,_)=read_map(p,root,"heads")?;Ok(json!({"schema":"rw.generator.recipeCatalog/1","revisions":revisions,"generators":heads}))}
pub(crate) fn get_revision(p:&mut PilotClient,root:&str,key:&str)->Result<Value,String>{let path=item_path(root,"revisions",key)?;let(_,r)=read_item(p,&path)?.ok_or("RW_TG_RECIPE_REVISION_MISSING")?;crate::texture_recipe_catalog::validate_record(key,&r)?;Ok(r)}
// PCS authoring and execution resolve exact immutable records before native full-closure admission.
// This read does not use a mutable HEAD or the dependency-free Generator interface
// validator; the caller must verify the record hash and execute full PCS admission.
// No alternate storage. Draft and revision writers validate the resolved closure before CAS.
pub(crate) fn read_exact_pcs_record(p:&mut PilotClient,key:&str)->Result<Value,String>{
 let path=item_path(ROOT,"revisions",key)?;
 let (_,bytes)=read_verified(p,&path,ITEM_LIMIT)?.ok_or("RW_TG_RECIPE_REVISION_MISSING")?;
 let raw=std::str::from_utf8(&bytes).map_err(|_|invalid())?;
 rw_texture_engine::pcs::parse_candidate_json(raw).map_err(|e|e.to_string())
}
// One immutable revision, then one CAS HEAD. An interrupted write may leave an unheaded record, never a dangling HEAD.
pub(crate) fn commit_recipe(p:&mut PilotClient,root:&str,c:&Value,expected:Option<&str>)->Result<(),String>{
 let old=load_recipes(p,root)?;if Some(value_hash(&old)?.as_str())!=expected{return Err("RW_GENERATOR_RECIPE_CONFLICT: reload before retry".into());}
 let prior=old["revisions"].as_object().ok_or_else(invalid)?;let next=c["revisions"].as_object().ok_or_else(invalid)?;
 if prior.iter().any(|(k,r)|next.get(k)!=Some(r)){return Err(invalid());}let additions=next.iter().filter(|(k,_)|!prior.contains_key(*k)).collect::<Vec<_>>();if additions.len()>1{return Err(invalid());}
 let prior_heads=old["generators"].as_object().ok_or_else(invalid)?;let heads=c["generators"].as_object().ok_or_else(invalid)?;if prior_heads.keys().any(|k|!heads.contains_key(k)){return Err(invalid());}let changes=heads.iter().filter(|(k,v)|prior_heads.get(*k)!=Some(*v)).collect::<Vec<_>>();if changes.len()>1{return Err(invalid());}
 for(k,r)in additions{crate::texture_recipe_catalog::validate_record(k,r)?;immutable(p,&item_path(root,"revisions",k)?,r)?;}
 for(k,v)in changes{let path=item_path(root,"heads",k)?;let expected=prior_heads.get(k).map(value_hash).transpose()?;write_verified(p,&path,&bytes(v)?,expected.as_deref())?;}
 Ok(())
}
#[cfg(test)]
mod tests{
 use super::*;

 #[test]fn item_paths_are_kind_and_identity_bound(){let id=format!("graph_{}","a".repeat(32));let key="b".repeat(64);assert!(item_path("generators/v1","graphs",&id).is_ok());assert!(item_path("generators/v1","revisions",&key).is_ok());assert!(item_path("generators/v1","heads",&id).is_ok());for bad in ["../escape","graph_bad","a/b",".",""]{assert!(item_path("generators/v1","graphs",bad).is_err());}assert!(item_path("generators/v1","revisions",&id).is_err());}

 #[test]fn pcs_generator_editor_s181_publication_source_must_be_exact_saved_active_draft(){
  let id="graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
  let saved=json!({"recipe":{"id":id,"parameters":[]},"authoring":{"role":"GENERATOR","archived":false},"settings":{"seed":1}});
  assert!(verify_saved_graph(&saved,id,&saved).is_ok());
  let mut changed=saved.clone();changed["settings"]["seed"]=json!(2);
  assert!(verify_saved_graph(&saved,id,&changed).unwrap_err().contains("SOURCE_CHANGED"));
  assert!(verify_saved_graph(&saved,"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",&saved).is_err());
  changed=saved.clone();changed["authoring"]["archived"]=json!(true);
  assert!(verify_saved_graph(&changed,id,&changed).unwrap_err().contains("SOURCE_ARCHIVED"));
 }

}
