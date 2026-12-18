//! PSL-0 read-only bundled system provider. No Pilot IO, path lookup or evaluator.
use crate::{contract::{parse,error,Result,Recipe},ResolvedRecipeRevision};
use serde_json::{json,Map,Value};
use std::collections::BTreeSet;
use crate::system_library_index::{SYSTEM_RECORDS,SYSTEM_PRESETS};
pub fn system_recipe_source(id:&str)->Option<&'static str>{SYSTEM_PRESETS.iter().find(|(k,_,_,_)|*k==id).map(|(_,r,_,_)|*r)}
pub fn system_preset_meta(id:&str)->Option<Value>{SYSTEM_PRESETS.iter().find(|(k,_,_,_)|*k==id).and_then(|(_,_,m,_)|serde_json::from_str(m).ok())}
pub fn system_record(key:&str)->Result<Value>{let raw=SYSTEM_RECORDS.iter().find(|(k,_,_)|*k==key).map(|(_,r,_)|*r).ok_or_else(||error("PT_DEPENDENCY","/systemLibrary","exact system revision unavailable"))?;let revision=ResolvedRecipeRevision::from_record(key,raw)?;if !revision.is_system(){return Err(error("PT_DEPENDENCY","/systemLibrary","invalid system record"));}parse(raw)}
pub fn system_module_rows()->Result<Vec<Value>>{SYSTEM_RECORDS.iter().filter(|(_,_,current)|*current).map(|(key,_,_)|{let record=system_record(key)?;let r=&record["recipe"];Ok(json!({"id":format!("system_{key}"),"revisionKey":key,"recipeId":r["id"],"tile":r["tile"],"parameters":r["parameters"],"outputs":r["outputs"],"compositeExports":r["compositeExports"],"compositeInputs":r.get("compositeInputs").cloned().unwrap_or_else(||json!([])),"presentation":{"name":record["name"],"category":"System Modules"},"contextPolicy":record["contextPolicy"]}))}).collect()}
pub fn system_closure(recipe:&Recipe)->Result<Map<String,Value>>{
 fn visit(r:&Recipe,depth:usize,active:&mut BTreeSet<String>,out:&mut Map<String,Value>)->Result<()>{
  if depth>8||r.dependencies.len()>64{return Err(error("PT_BUDGET","/systemLibrary","dependency limit"));}
  for dep in r.dependencies.values(){let reference=&dep.r#ref;reference.validate("/systemLibrary")?;let key=reference.resource_uid.strip_prefix("system_recipe_revision_").filter(|_|dep.kind=="RECIPE"&&reference.scope=="SELF"&&reference.accepted_revision==1&&dep.image_operations.is_empty()).ok_or_else(||error("PT_DEPENDENCY","/systemLibrary","expected exact system pin"))?;
   if active.contains(key){return Err(error("PT_CYCLE","/systemLibrary","recursive module"));}if out.contains_key(key){continue;}if out.len()>=96{return Err(error("PT_BUDGET","/systemLibrary","record limit"));}let record=system_record(key)?;let child=crate::parse_recipe(&record["recipe"].to_string())?;active.insert(key.to_owned());visit(&child,depth+1,active,out)?;active.remove(key);out.insert(key.to_owned(),record);
  }Ok(())
 }let mut out=Map::new();visit(recipe,0,&mut BTreeSet::new(),&mut out)?;if serde_json::to_vec(&out).map_err(|_|error("PT_SCHEMA","/systemLibrary","invalid closure"))?.len()>4*1024*1024{return Err(error("PT_BUDGET","/systemLibrary","closure bytes"));}Ok(out)
}
pub(crate) fn prepare_system_recipe(recipe:&Recipe,instance:&crate::Instance,reference:&crate::ResourceRef)->Result<crate::Plan>{let records=system_closure(recipe)?;let revisions=records.iter().map(|(k,r)|ResolvedRecipeRevision::from_record(k,&r.to_string())).collect::<Result<Vec<_>>>()?;crate::prepare_with_recipes(recipe,instance,reference,&revisions)}
pub(crate) fn preset_entries()->Vec<(&'static str,&'static str)>{SYSTEM_PRESETS.iter().filter(|(_,_,_,current)|*current).map(|(k,r,_,_)|(*k,*r)).collect()}
