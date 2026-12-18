//! SC-5a2b: exact project closure resolution and shared Host preparation.
//! No renderer, graph evaluator, filesystem fallback or UI-supplied revision records.
use rw_pilot_client::PilotClient;
use rw_texture_engine::{Recipe,Instance,ResourceRef,Plan,ResolvedRecipeRevision,ResolvedImage};
use serde_json::{json,Map,Value};
use std::{collections::{BTreeMap,BTreeSet},sync::{Arc,Mutex}};

type Connection=Arc<Mutex<Option<PilotClient>>>;
const MAX_RECORDS:usize=96;
const MAX_BYTES:usize=4*1024*1024;
fn invalid()->String{"RW_TG_COMPOSITE_CLOSURE_INVALID".into()}
pub(crate) fn recipe_locator(v:&Value)->Option<&str>{
 let r=&v["ref"];
 if v["kind"]!="RECIPE"||r["scope"]!="SELF"||r["acceptedRevision"]!=1||r.get("libraryUid").is_some()||v.get("imageOperations").is_some_and(|x|!x.as_array().is_some_and(|a|a.is_empty())){return None;}
 r["resourceUid"].as_str()?.strip_prefix("workspace_recipe_revision_").or_else(||r["resourceUid"].as_str()?.strip_prefix("system_recipe_revision_")).filter(|k|crate::procedural_texture_production::hex64(k))
}
fn system_pin(dep:&Value)->bool{dep["ref"]["resourceUid"].as_str().is_some_and(|s|s.starts_with("system_recipe_revision_"))}
pub(crate) fn same_tile(a:&Value,b:&Value)->bool{
 a["boundary"]==b["boundary"]&&a["defaultSizeMm"].as_array().zip(b["defaultSizeMm"].as_array()).is_some_and(|(x,y)|x.len()==2&&y.len()==2&&x.iter().zip(y).all(|(a,b)|a.as_f64().zip(b.as_f64()).is_some_and(|(a,b)|a==b)))
}
pub(crate) fn has_recipe_deps(deps:&Map<String,Value>)->bool{deps.values().any(|d|d["kind"]=="RECIPE")}

/// Snapshot contains exactly the reachable records (including archived revisions).
/// Resolve only from an already authorized, verified project catalog. Never head/latest.
pub(crate) fn closure_from_records(deps:&Map<String,Value>,records:&Map<String,Value>)->Result<Map<String,Value>,String>{
 fn visit(deps:&Map<String,Value>,records:&Map<String,Value>,out:&mut Map<String,Value>,active:&mut BTreeSet<String>,depth:usize,bytes:&mut usize)->Result<(),String>{
  if depth>8||deps.len()>64{return Err("PT_BUDGET: composite dependency depth/count".into());}
  for dep in deps.values(){
   if dep["kind"]=="IMAGE"{prepared_image_key(dep)?;continue;}
   let key=recipe_locator(dep).ok_or("PT_DEPENDENCY: invalid exact Recipe pin")?;
   if active.contains(key){return Err("PT_CYCLE: composite revision closure".into());}
   if let Some(prior)=out.get(key){if (prior["schema"]=="rw.texture.systemModule/1")!=system_pin(dep){return Err(invalid());}continue;}
   if out.len()>=MAX_RECORDS{return Err("PT_BUDGET: composite records".into());}
   let installed;
   let record=if system_pin(dep){installed=rw_texture_engine::system_record(key).map_err(|e|e.to_string())?;if records.get(key).is_some_and(|r|r!=&installed){return Err(invalid());}&installed}else{let record=records.get(key).ok_or("RW_TG_RECIPE_REVISION_MISSING")?;crate::texture_recipe_catalog::validate_record(key,record)?;record};
   let raw=serde_json::to_string(record).map_err(|_|invalid())?;
   *bytes=bytes.checked_add(raw.len()).ok_or_else(invalid)?;
   if *bytes>MAX_BYTES{return Err("PT_BUDGET: composite record bytes".into());}
   ResolvedRecipeRevision::from_record(key,&raw).map_err(|e|e.to_string())?;
   active.insert(key.to_owned());out.insert(key.to_owned(),record.clone());
   visit(record["recipe"]["dependencies"].as_object().ok_or_else(invalid)?,records,out,active,depth+1,bytes)?;
   active.remove(key);
  }
  Ok(())
 }
 if !has_recipe_deps(deps){return Ok(Map::new());}
 let mut out=Map::new();let mut bytes=0usize;visit(deps,records,&mut out,&mut BTreeSet::new(),0,&mut bytes)?;closure_images(deps,&out)?;Ok(out)
}
pub(crate) fn project_closure(p:&mut PilotClient,deps:&Map<String,Value>)->Result<Map<String,Value>,String>{
 if !has_recipe_deps(deps){return Ok(Map::new());}
 let records=if deps.values().all(|d|d["kind"]=="IMAGE"||system_pin(d)){Map::new()}else{
  // Fetch only reachable exact project revisions; preserve the existing per-execution budgets.
  fn gather(p:&mut PilotClient,root:&str,deps:&Map<String,Value>,records:&mut Map<String,Value>,active:&mut BTreeSet<String>,depth:usize,bytes:&mut usize)->Result<(),String>{
   if depth>8||deps.len()>64{return Err("PT_BUDGET: composite dependency depth/count".into());}
   for dep in deps.values(){if dep["kind"]=="IMAGE"||system_pin(dep){continue;}let key=recipe_locator(dep).ok_or_else(invalid)?;if active.contains(key){return Err("PT_CYCLE: composite revision closure".into());}if records.contains_key(key){continue;}if records.len()>=MAX_RECORDS{return Err("PT_BUDGET: composite records".into());}
    let r=crate::generator_storage::get_revision(p,root,key)?;*bytes=bytes.checked_add(r.to_string().len()).ok_or_else(invalid)?;if *bytes>MAX_BYTES{return Err("PT_BUDGET: composite record bytes".into());}active.insert(key.to_owned());gather(p,root,r["recipe"]["dependencies"].as_object().ok_or_else(invalid)?,records,active,depth+1,bytes)?;active.remove(key);records.insert(key.to_owned(),r);
   }Ok(())
  }
  let mut records=Map::new();let mut bytes=0;gather(p,crate::generator_storage::ROOT,deps,&mut records,&mut BTreeSet::new(),0,&mut bytes)?;records
 };
 closure_from_records(deps,&records)
}
// Cache only verified immutable records, within a single authorized operation.
// A cache hit does not confer authorization outside that operation.
pub(crate) fn cached_pcs_record(records:&mut BTreeMap<String,Value>,bytes:&mut usize,key:&str,fetch:impl FnOnce(&str)->Result<Value,String>)->Result<Value,String>{
 if let Some(record)=records.get(key){return Ok(record.clone());}
 if records.len()>=MAX_RECORDS{return Err("PCS_BUDGET".into());}
 let record=fetch(key)?;
 let revision=rw_texture_engine::pcs::ResolvedPcsRecipeRevision::from_record(key,&record.to_string()).map_err(|e|e.to_string())?;
 let next=bytes.checked_add(revision.byte_len()).filter(|n|*n<=MAX_BYTES).ok_or("PCS_BUDGET")?;
 records.insert(key.to_owned(),record.clone());*bytes=next;Ok(record)
}
/// Operation-local exact record cache. Never persisted, shared across sessions,
/// or used to resolve HEAD. Each consumer still admits its own graph and demand.
#[derive(Default)]
pub(crate) struct PcsReadCache { records:BTreeMap<String,Value>, bytes:usize }
impl PcsReadCache {
 pub(crate) fn read(&mut self,key:&str,fetch:impl FnOnce(&str)->Result<Value,String>)->Result<Value,String>{
  cached_pcs_record(&mut self.records,&mut self.bytes,key,fetch)
 }
 pub(crate) fn project_inputs(&mut self,p:&mut PilotClient,deps:&Map<String,Value>,cancel:impl Fn()->bool+Copy)->Result<HostInputs,String>{
  self.inputs_from(deps,|key|crate::generator_storage::read_exact_pcs_record(p,key),cancel)
 }
 pub(crate) fn inputs_from(&mut self,deps:&Map<String,Value>,mut fetch:impl FnMut(&str)->Result<Value,String>,cancel:impl Fn()->bool+Copy)->Result<HostInputs,String>{
  pcs_inputs_from(deps,|key|self.read(key,|key|fetch(key)),cancel)
 }
}
/// PCS /0.4 read-only closure: same application-owned immutable revision store,
/// but the strict PCS record reader replaces the /0.3 mathematical reader.
/// No SYSTEM, IMAGE, Library, HEAD, caller-provided records or cross-format fallback.
/// The callback is private to the Host; tests inject records without a Pilot session.
pub(crate) fn collect_pcs_revisions(deps:&Map<String,Value>,mut fetch:impl FnMut(&str)->Result<Value,String>,cancel:impl Fn()->bool+Copy)->Result<Vec<rw_texture_engine::pcs::ResolvedPcsRecipeRevision>,String>{
 use rw_texture_engine::pcs::ResolvedPcsRecipeRevision;
 fn visit(deps:&Map<String,Value>,fetch:&mut impl FnMut(&str)->Result<Value,String>,cancel:impl Fn()->bool+Copy,active:&mut BTreeSet<String>,out:&mut BTreeMap<String,ResolvedPcsRecipeRevision>,bytes:&mut usize,heights:&mut BTreeMap<String,usize>,depth:usize)->Result<usize,String>{
  if cancel(){return Err("PT_CANCELLED".into());}
  if deps.len()>64||(!deps.is_empty()&&depth>=8){return Err("PT_BUDGET: PCS exact dependency depth/count".into());}
  let mut height=0usize;
  for dep in deps.values(){
   if cancel(){return Err("PT_CANCELLED".into());}
   let key=recipe_locator(dep).filter(|_|!system_pin(dep)).ok_or("PCS_REVISION: only exact project Recipe pins admitted")?;
   if !dep.as_object().is_some_and(|m|m.keys().all(|k|matches!(k.as_str(),"kind"|"ref"|"imageOperations")))||!dep["ref"].as_object().is_some_and(|m|m.len()==3){return Err("PCS_REVISION: invalid dependency envelope".into());}
   if active.contains(key){return Err("PCS_CYCLE: exact dependency closure".into());}
   if let Some(&cached)=heights.get(key){
    if depth+cached>8{return Err("PT_BUDGET: PCS exact dependency depth/count".into());}
    height=height.max(cached);continue;
   }
   if out.len()+active.len()>=MAX_RECORDS{return Err("PT_BUDGET: PCS exact records".into());}
   let record=fetch(key)?;
   if cancel(){return Err("PT_CANCELLED".into());}
   let raw=record.to_string();
   *bytes=bytes.checked_add(raw.len()).ok_or_else(invalid)?;
   if *bytes>MAX_BYTES{return Err("PT_BUDGET: PCS exact record bytes".into());}
   let revision=ResolvedPcsRecipeRevision::from_record(key,&raw).map_err(|e|e.to_string())?;
   active.insert(key.to_owned());
   let child_height=1+visit(record["recipe"]["dependencies"].as_object().ok_or_else(invalid)?,fetch,cancel,active,out,bytes,heights,depth+1)?;
   height=height.max(child_height);heights.insert(key.to_owned(),child_height);
   active.remove(key);out.insert(key.to_owned(),revision);
  }
  Ok(height)
 }
 let mut out=BTreeMap::new();let mut bytes=0;
 visit(deps,&mut fetch,cancel,&mut BTreeSet::new(),&mut out,&mut bytes,&mut BTreeMap::new(),0)?;
 if cancel(){return Err("PT_CANCELLED".into());}
 Ok(out.into_values().collect())
}
pub(crate) fn resolve_pcs_preview_revisions(deps:&Map<String,Value>,client:Option<&Connection>,cancel:impl Fn()->bool+Copy)->Result<Vec<rw_texture_engine::pcs::ResolvedPcsRecipeRevision>,String>{
 if deps.is_empty(){return collect_pcs_revisions(deps,|_|Err(invalid()),cancel);}
 let mut lock=client.ok_or_else(invalid)?.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;
 let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
 collect_pcs_revisions(deps,|key|crate::generator_storage::read_exact_pcs_record(p,key),cancel)
}
/// Collect authorized PCS records and their exact native revisions in one pass.
fn pcs_inputs_from(deps:&Map<String,Value>,mut fetch:impl FnMut(&str)->Result<Value,String>,cancel:impl Fn()->bool+Copy)->Result<HostInputs,String>{
 let mut records=Map::new();
 let pcs_revisions=collect_pcs_revisions(deps,|key|{let r=fetch(key)?;records.insert(key.to_owned(),r.clone());Ok(r)},cancel)?;
 Ok(HostInputs{records,revisions:Vec::new(),images:BTreeMap::new(),pcs_revisions})
}
pub(crate) fn resolve_pcs_project_inputs(p:&mut PilotClient,deps:&Map<String,Value>,cancel:impl Fn()->bool+Copy)->Result<HostInputs,String>{
 pcs_inputs_from(deps,|key|crate::generator_storage::read_exact_pcs_record(p,key),cancel)
}
pub(crate) fn resolve_pcs_inputs(deps:&Map<String,Value>,client:Option<&Connection>,cancel:impl Fn()->bool+Copy)->Result<HostInputs,String>{
 if deps.is_empty(){return pcs_inputs_from(deps,|_|Err(invalid()),cancel);}
 let mut lock=client.ok_or_else(invalid)?.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;
 resolve_pcs_project_inputs(lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?,deps,cancel)
}
/// Exact embedded PCS closure: verify every record and reject extras. This
/// is offline identity admission only; commit rechecks against project IO.
pub(crate) fn pcs_bundle_revisions(m:&Value,raw:&Value)->Result<Vec<rw_texture_engine::pcs::ResolvedPcsRecipeRevision>,String>{
 let deps=raw["dependencies"].as_object().ok_or_else(invalid)?;
 if deps.is_empty(){if m.get("compositeRevisions").is_some(){return Err(invalid());}return Ok(Vec::new());}
 let supplied=m["compositeRevisions"].as_object().ok_or_else(invalid)?;
 let inputs=pcs_inputs_from(deps,|key|supplied.get(key).cloned().ok_or_else(invalid),||false)?;
 if &inputs.records!=supplied{return Err(invalid());}Ok(inputs.pcs_revisions)
}
/// Same canonical preparation key as native lowering. No per-call image copies.
fn prepared_image_key(dep:&Value)->Result<String,String>{
 crate::texture_graph::image_locator(dep).ok_or_else(invalid)?;
 let reference:ResourceRef=serde_json::from_value(dep["ref"].clone()).map_err(|_|invalid())?;
 let operations:Vec<rw_texture_engine::ImageOperation>=match dep.get("imageOperations"){None=>Vec::new(),Some(v)=>serde_json::from_value(v.clone()).map_err(|_|invalid())?};
 rw_texture_engine::composite_image_key(&reference,&operations).map_err(|e|e.to_string())
}
/// Exact root + reachable child images, deduplicated by resource pin AND preparation stack.
pub(crate) fn closure_images(deps:&Map<String,Value>,records:&Map<String,Value>)->Result<Map<String,Value>,String>{
 let mut images=Map::new();
 let mut add=|deps:&Map<String,Value>|->Result<(),String>{
  for dep in deps.values(){if dep["kind"]=="IMAGE"{let key=prepared_image_key(dep)?;images.entry(key).or_insert_with(||dep.clone());if images.len()>64{return Err("PT_BUDGET: composite unique prepared images".into());}}else if recipe_locator(dep).is_none(){return Err(invalid());}}
  Ok(())
 };
 add(deps)?;
 for r in records.values(){add(r["recipe"]["dependencies"].as_object().ok_or_else(invalid)?)?;}
 Ok(images)
}
fn resolved(records:&Map<String,Value>)->Result<Vec<ResolvedRecipeRevision>,String>{
 records.iter().map(|(key,r)|ResolvedRecipeRevision::from_record(key,&r.to_string()).map_err(|e|e.to_string())).collect()
}
pub(crate) struct HostInputs{records:Map<String,Value>,revisions:Vec<ResolvedRecipeRevision>,images:BTreeMap<String,ResolvedImage>,pcs_revisions:Vec<rw_texture_engine::pcs::ResolvedPcsRecipeRevision>}
impl HostInputs{
 pub(crate) fn pcs_revisions(&self)->&[rw_texture_engine::pcs::ResolvedPcsRecipeRevision]{&self.pcs_revisions}
 pub(crate) fn prepare_pcs(&self,raw:&str,instance:&Instance,reference:&ResourceRef)->Result<Plan,String>{
  if !self.revisions.is_empty()||!self.images.is_empty(){return Err(invalid());}
  crate::texture_graph::prepare_pcs_execution_with_revisions(raw,instance,reference,&self.pcs_revisions)
 }
 pub(crate) fn prepare(&self,recipe:&Recipe,instance:&Instance,reference:&ResourceRef)->Result<Plan,String>{
  if !self.pcs_revisions.is_empty(){return Err(invalid());}
  if self.revisions.is_empty(){rw_texture_engine::prepare_with_images(recipe,instance,reference,&self.images)}else{rw_texture_engine::prepare_with_recipes_and_images(recipe,instance,reference,&self.revisions,&self.images)}.map_err(|e|e.to_string())
 }
 pub(crate) fn snapshot(&self,mut manifest:Value)->Value{
  if !self.records.is_empty(){manifest["compositeRevisions"]=json!(self.records);}manifest
 }
 #[cfg(test)] pub(crate) fn empty()->Self{Self{records:Map::new(),revisions:Vec::new(),images:BTreeMap::new(),pcs_revisions:Vec::new()}}
}
// Execution/authoring only. Immutable embedded bundle verification still uses the
// strict mathematical closure reader, not an entry point to new authoring.
fn require_authoring_closure(records:&Map<String,Value>)->Result<(),String>{
 for record in records.values(){crate::texture_graph::require_pcs_authoring_recipe(&record["recipe"]).map_err(|_|"RW_TG_AUTHORING_DEPENDENCY_RETIRED: use a new module".to_owned())?;}Ok(())
}
pub(crate) fn resolve_inputs(deps:Map<String,Value>,client:Option<&Connection>,cancel:impl Fn()->bool+Copy)->Result<HostInputs,String>{
 if cancel(){return Err("PT_CANCELLED".into());}
 if has_recipe_deps(&deps){
  let records=if deps.values().all(|d|d["kind"]=="IMAGE"||system_pin(d)){closure_from_records(&deps,&Map::new())?}else{let mut lock=client.ok_or_else(invalid)?.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;project_closure(lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?,&deps)?};
  if cancel(){return Err("PT_CANCELLED".into());}
  require_authoring_closure(&records)?;let revisions=resolved(&records)?;
  let image_deps=closure_images(&deps,&records)?;
  let images=crate::texture_graph::resolve_images(image_deps,|key|{let mut lock=client.ok_or_else(invalid)?.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;crate::material_texture_storage::fetch(lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?,key)},cancel)?;
  Ok(HostInputs{records,revisions,images,pcs_revisions:Vec::new()})
 }else{
  let images=crate::texture_graph::resolve_images(deps,|key|{let mut lock=client.ok_or_else(invalid)?.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;crate::material_texture_storage::fetch(lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?,key)},cancel)?;
  Ok(HostInputs{records:Map::new(),revisions:Vec::new(),images,pcs_revisions:Vec::new()})
 }
}
/// Runtime caller already owns the authenticated Pilot connection. Do not lock it twice.
pub(crate) fn resolve_project_inputs(p:&mut PilotClient,deps:Map<String,Value>,cancel:impl Fn()->bool+Copy)->Result<HostInputs,String>{
 if cancel(){return Err("PT_CANCELLED".into());}
 let records=project_closure(p,&deps)?;require_authoring_closure(&records)?;let revisions=resolved(&records)?;
 let image_deps=if has_recipe_deps(&deps){closure_images(&deps,&records)?}else{deps};
 let images=crate::texture_graph::resolve_images(image_deps,|key|crate::material_texture_storage::fetch(p,key),cancel)?;
 Ok(HostInputs{records,revisions,images,pcs_revisions:Vec::new()})
}
/// Exact embedded closure is for self-contained bundle verification, not authorization.
fn bundle_snapshot(m:&Value,raw:&Value)->Result<Option<Map<String,Value>>,String>{
 let deps=raw["dependencies"].as_object().ok_or_else(invalid)?;
 if !has_recipe_deps(deps){if m.get("compositeRevisions").is_some(){return Err(invalid());}return Ok(None);}
 let supplied=m["compositeRevisions"].as_object().ok_or_else(invalid)?;
 let reachable=closure_from_records(deps,supplied)?;
 if &reachable!=supplied{return Err(invalid());}closure_images(deps,&reachable)?;Ok(Some(reachable))
}
/// Exact image sources to verify at commit and protect from deletion. Does not read images.
pub(crate) fn bundle_image_dependencies(m:&Value,raw:&Value)->Result<Vec<(String,String)>,String>{
 if raw["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA{pcs_bundle_revisions(m,raw)?;return Ok(Vec::new());}
 let deps=raw["dependencies"].as_object().ok_or_else(invalid)?;
 let Some(records)=bundle_snapshot(m,raw)? else{return deps.values().map(|d|crate::texture_graph::image_locator(d).map(|(k,o)|(k.to_owned(),o.to_owned())).ok_or_else(invalid)).collect();};
 let images=closure_images(deps,&records)?;
 let mut pins=BTreeSet::new();
 for value in images.values(){let (key,out)=crate::texture_graph::image_locator(value).ok_or_else(invalid)?;pins.insert((key.to_owned(),out.to_owned()));}
 Ok(pins.into_iter().collect())
}
/// Recheck against the *current project* at Save and managed record reopen. Hash alone is not authority.
pub(crate) fn verify_composite_snapshot(p:&mut PilotClient,m:&Value,raw:&Value)->Result<(),String>{
 if raw["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA{
  pcs_bundle_revisions(m,raw)?;
  let deps=raw["dependencies"].as_object().ok_or_else(invalid)?;
  let current=resolve_pcs_project_inputs(p,deps,||false)?;
  if !deps.is_empty()&&m["compositeRevisions"]!=json!(current.records){return Err(invalid());}return Ok(());
 }
 if let Some(snapshot)=bundle_snapshot(m,raw)?{
  let deps=raw["dependencies"].as_object().ok_or_else(invalid)?;
  if project_closure(p,deps)?!=snapshot{return Err(invalid());}
 }
 Ok(())
}
pub(crate) fn verify_managed_snapshot(p:&mut PilotClient,m:&Value)->Result<(),String>{
 if m.get("compositeRevisions").is_none(){return Ok(());}
 let raw:Value=serde_json::from_str(m["recipeSource"].as_str().ok_or_else(invalid)?).map_err(|_|invalid())?;
 verify_composite_snapshot(p,m,&raw)
}
/// Reconstruct physical ranges from the actual lowered graph at the recorded instance.
/// No generation or intermediate images. Ordinary bundles retain the original cheap path.
pub(crate) fn bundle_ranges(m:&Value,raw:&Value,recipe:&Recipe)->Result<Option<BTreeMap<String,Option<rw_texture_engine::HeightRange>>>,String>{
 let Some(records)=bundle_snapshot(m,raw)? else{return Ok(None);};
 let revisions=resolved(&records)?;
 let pin=json!({"scope":"SELF","resourceUid":"transient_composite_bundle_verification","acceptedRevision":1});
 let reference:ResourceRef=serde_json::from_value(pin.clone()).map_err(|_|invalid())?;
 let outputs=raw["outputs"].as_array().ok_or_else(invalid)?.iter().map(|o|o["id"].clone()).collect::<Vec<_>>();
 let instance=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":m["overrides"],"seed":m["seed"],"tileSizeMm":m["tileSizeMm"],"bake":{"width":m["width"],"height":m["height"],"profile":m["profile"],"outputs":outputs}}).to_string()).map_err(|e|e.to_string())?;
 let deps=raw["dependencies"].as_object().ok_or_else(invalid)?;
 // A mixed bundle is readable offline without loading/decoding its input images. Reconstruct
 // exact lowered metadata only; execution admission remains in HostInputs.prepare before Bake.
 let (identity,ranges)=if closure_images(deps,&records)?.is_empty(){
  let plan=rw_texture_engine::prepare_with_recipes(recipe,&instance,&reference,&revisions).map_err(|e|e.to_string())?;
  let ranges=raw["outputs"].as_array().ok_or_else(invalid)?.iter().map(|o|{let id=o["id"].as_str().ok_or_else(invalid)?;Ok((id.to_owned(),plan.output_height_range(id)))}).collect::<Result<BTreeMap<_,_>,String>>()?;
  (plan.semantic_identity().recipe_sha256.clone(),ranges)
 }else{rw_texture_engine::composite_bundle_metadata(recipe,&instance,&revisions).map_err(|e|e.to_string())?};
 if m["identity"]["recipeSha256"].as_str()!=Some(identity.as_str()){return Err(invalid());}
 Ok(Some(ranges))
}

#[cfg(test)]
mod tests{
 use super::*;
 fn fixture()->Value{json!({"schema":"rw.texture.recipeRevision/1","name":"Constant","recipe":{"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","tile":{"defaultSizeMm":[100,60],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":[{"id":"constant","op":"field.constant.float@1","inputs":{"value":{"value":0.25}}}],"outputs":[{"id":"data","semantic":"data","encoding":"data16.r","source":{"node":"constant","port":"out"}}]}})}
 fn dep(key:&str)->Value{json!({"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{key}"),"acceptedRevision":1}})}
 #[test]fn closure_uses_only_exact_reachable_records(){let child=fixture();let key=crate::texture_recipe_catalog::record_key(&child).unwrap();let mut parent=fixture();parent["name"]=json!("Parent");parent["recipe"]["dependencies"]["child"]=dep(&key);parent["recipe"]["nodes"]=json!([{"id":"call","op":"recipe.call@1","inputs":{"recipe":{"dependency":"child"}}}]);parent["recipe"]["outputs"][0]["source"]=json!({"node":"call","port":"data"});let pkey=crate::texture_recipe_catalog::record_key(&parent).unwrap();let records=Map::from_iter([(key.clone(),child),(pkey.clone(),parent.clone())]);let deps=Map::from_iter([("root".into(),dep(&pkey))]);assert_eq!(closure_from_records(&deps,&records).unwrap(),records);assert!(closure_from_records(&deps,&Map::new()).is_err());let mut tampered=records.clone();tampered.get_mut(&key).unwrap()["name"]=json!("Wrong");assert!(closure_from_records(&deps,&tampered).is_err());let mut mixed=deps.clone();mixed.insert("image".into(),json!({"kind":"IMAGE"}));assert!(closure_from_records(&mixed,&records).is_err());let mut missing=records.clone();missing.remove(&key);assert!(closure_from_records(&deps,&missing).is_err());}
 #[test]fn closure_rejects_unreachable_snapshot_and_follow(){let r=fixture();let key=crate::texture_recipe_catalog::record_key(&r).unwrap();let records=Map::from_iter([(key.clone(),r.clone())]);let mut raw=r["recipe"].clone();raw["dependencies"]["child"]=dep(&key);let m=json!({"compositeRevisions":records});assert!(bundle_snapshot(&m,&raw).unwrap().is_some());assert!(bundle_snapshot(&m,&r["recipe"]).is_err());assert!(bundle_snapshot(&json!({}),&raw).is_err());raw["dependencies"]["child"]["ref"]["acceptedRevision"]=json!(2);assert!(bundle_snapshot(&m,&raw).is_err());}
 #[test]fn mixed_closure_images_deduplicate_preparation(){
  let image=json!({"kind":"IMAGE","ref":{"scope":"SELF","resourceUid":format!("workspace_image_{}_image","a".repeat(64)),"acceptedRevision":1}});
  let mut child=fixture();child["recipe"]["dependencies"]["same"]=image.clone();
  let key=crate::texture_recipe_catalog::record_key(&child).unwrap();let records=Map::from_iter([(key.clone(),child)]);
  let mut deps=Map::from_iter([("child".into(),dep(&key)),("same".into(),image.clone())]);
  let closure=closure_from_records(&deps,&records).unwrap();assert_eq!(closure_images(&deps,&closure).unwrap().len(),1);
  let mut crop=image.clone();crop["imageOperations"]=json!([{"kind":"crop","x":0,"y":0,"width":1,"height":1}]);deps.insert("crop".into(),crop);assert_eq!(closure_images(&deps,&closure).unwrap().len(),2);
  let mut raw=fixture()["recipe"].clone();raw["dependencies"]=json!(deps);let m=json!({"compositeRevisions":closure});assert_eq!(bundle_image_dependencies(&m,&raw).unwrap().len(),1);
  deps.get_mut("same").unwrap()["ref"]["acceptedRevision"]=json!(2);assert!(closure_from_records(&deps,&records).is_err());
 }

}

#[cfg(test)]
#[test]
fn current_authoring_closure_rejects_retired_dependencies_without_mutating_records(){
 let mut records=Map::new();records.insert("old".into(),json!({"recipe":{"schema":"rw.texture.recipe/0.2"}}));let before=records.clone();
 assert!(require_authoring_closure(&records).unwrap_err().contains("DEPENDENCY_RETIRED"));assert_eq!(records,before);
 records.get_mut("old").unwrap()["recipe"]["schema"]=json!(rw_texture_engine::AUTHORING_SCHEMA);assert!(require_authoring_closure(&records).is_err());
 records.get_mut("old").unwrap()["recipe"]["schema"]=json!(rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA);assert!(require_authoring_closure(&records).is_ok());assert!(require_authoring_closure(&Map::new()).is_ok());
}
