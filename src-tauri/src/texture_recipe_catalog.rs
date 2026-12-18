//! T5.C2: immutable recipe revisions and mutable generator catalog visibility/head.
use crate::{procedural_texture_preview::{editor,acquire_job,pack_draft},procedural_texture_production::{hash,hex64},rw_pilot_session::PilotSessionState,texture_graph::{validate_draft_for_project,image_locator,is_graph_id},texture_composite_host::{HostInputs,recipe_locator}};
use rw_pilot_client::PilotClient;
use serde_json::{json,Value};
use std::sync::atomic::Ordering;
use tauri::Manager;
fn invalid()->String{"RW_TG_RECIPE_REVISION_INVALID".into()}
pub(crate) fn record_key(record:&Value)->Result<String,String>{Ok(hash(&serde_json::to_vec(record).map_err(|_|invalid())?)[7..].to_owned())}
pub(crate) fn validate_record(key:&str,r:&Value)->Result<(),String>{
 if !r.as_object().is_some_and(|m|m.len()==3)||!hex64(key)||record_key(r)?!=key||r["schema"]!="rw.texture.recipeRevision/1"||!r["recipe"]["id"].as_str().is_some_and(is_graph_id)||r["recipe"].get("presentation").is_some()||!r["name"].as_str().is_some_and(|s|!s.trim().is_empty()&&s.chars().count()<=160&&!s.chars().any(char::is_control)){return Err(invalid());}
 let raw=&r["recipe"];
 if raw["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA{
  let revision=rw_texture_engine::pcs::ResolvedPcsRecipeRevision::from_record(key,&r.to_string()).map_err(|e|e.to_string())?;
  revision.composite_interface().map_err(|e|e.to_string())?;
  if !raw["dependencies"].as_object().is_some_and(|d|d.len()<=64&&d.values().all(|v|recipe_locator(v).is_some()&&v["ref"]["resourceUid"].as_str().is_some_and(|s|s.starts_with("workspace_recipe_revision_")))){return Err(invalid());}
  if raw["dependencies"].as_object().is_some_and(|d|d.is_empty())&&raw.get("compositeInputs").is_none()&&raw.get("compositeExports").is_none()&&raw.get("compositeUniformExports").is_none(){revision.generator_interface().map_err(|e|e.to_string())?;}
  return Ok(());
 }
 rw_texture_engine::parse_recipe(&raw.to_string()).map_err(|e|e.to_string())?;
 if !raw["dependencies"].as_object().is_some_and(|d|d.values().all(|v|image_locator(v).is_some()||recipe_locator(v).is_some())){return Err(invalid());}Ok(())
}
fn load(p:&mut PilotClient)->Result<(Value,Option<String>),String>{let c=crate::generator_storage::load_recipes(p,crate::generator_storage::ROOT)?;for(k,r)in c["revisions"].as_object().ok_or_else(invalid)?{crate::texture_graph::require_pcs_authoring_recipe(&r["recipe"])?;validate_record(k,r)?;}validate_lifecycle(&c)?;let h=crate::generator_storage::value_hash(&c)?;Ok((c,Some(h)))}
pub(crate) fn catalog_records(p:&mut PilotClient)->Result<serde_json::Map<String,Value>,String>{let(c,_)=load(p)?;c["revisions"].as_object().cloned().ok_or_else(invalid)}
// Optional metadata is outside the hashed revision records. Canonical catalog metadata is validated before use.
fn validate_lifecycle(c:&Value)->Result<(),String>{
 {let g=c["generators"].as_object().ok_or_else(invalid)?;for(id,m)in g{if !is_graph_id(id)||!m.as_object().is_some_and(|x|x.len()==2)||!m["archived"].is_boolean(){return Err(invalid());}let head=m["head"].as_str().ok_or_else(invalid)?;if !hex64(head)||c["revisions"][head]["recipe"]["id"].as_str()!=Some(id.as_str()){return Err(invalid());}}}Ok(())
}
fn generator_state(c:&Value,id:&str)->(Option<String>,bool){let m=&c["generators"][id];(m["head"].as_str().map(str::to_owned),m["archived"].as_bool().unwrap_or(false))}
// A mutable HEAD may change while admission evaluates an immutable recipe.
// A stale publication cannot silently restore an archive or overwrite a newer HEAD.
fn verify_publish_head(current:&Value,id:&str,expected:&(Option<String>,bool))->Result<(),String>{
 let state=generator_state(current,id);
 if &state!=expected{return Err("RW_TG_REVISION_HEAD_CHANGED: Reload before publishing".into());}
 if state.1{return Err("RW_TG_REVISION_SOURCE_ARCHIVED: Restore explicitly before publishing".into());}
 Ok(())
}
fn set_generator(c:&mut Value,id:&str,key:&str,archived:bool)->Result<(),String>{
 if c["revisions"][key]["recipe"]["id"].as_str()!=Some(id){return Err(invalid());}
 c["generators"][id]=json!({"head":key,"archived":archived});validate_lifecycle(c)
}
fn catalog_row(c:&Value,key:&str,r:&Value)->Value{let mut result=row(key,r);let id=r["recipe"]["id"].as_str().unwrap_or_default();let(head,archived)=generator_state(c,id);result["archived"]=json!(archived);result["current"]=json!(head.as_deref()==Some(key));result}
fn commit_catalog(p:&mut PilotClient,c:&Value,h:Option<&str>)->Result<(),String>{validate_lifecycle(c)?;crate::generator_storage::commit_recipe(p,crate::generator_storage::ROOT,c,h)}
// Deleting the editable Generator must not delete any immutable execution record.
// A hidden HEAD suppresses the published-only fallback row after the graph is gone.
pub(crate) fn hide_deleted_generator(p:&mut PilotClient,id:&str)->Result<(),String>{
 let(mut c,h)=load(p)?;let(head,archived)=generator_state(&c,id);
 if archived{return Ok(());}
 if let Some(key)=head{set_generator(&mut c,id,&key,true)?;commit_catalog(p,&c,h.as_deref())?;}Ok(())
}
/// Only local active catalog HEAD is eligible for a live scene update.
pub(crate) fn active_generator_head(p:&mut PilotClient,id:&str)->Result<String,String>{
 if !is_graph_id(id){return Err("USS_DEFINITION_ID_MISMATCH".into());}
 let(c,_)=load(p)?;let(head,archived)=generator_state(&c,id);
 if archived{return Err("USS_DEFINITION_ARCHIVED".into());}
 head.ok_or_else(||"USS_DEFINITION_HEAD_MISSING".into())
}
fn row(key:&str,r:&Value)->Value{let raw=&r["recipe"];let pcs=raw["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA;let parameters=if pcs{json!(raw["parameters"].as_array().expect("validated record").iter().filter(|p|p["visibility"]=="public").collect::<Vec<_>>())}else{raw["parameters"].clone()};let mut row=json!({"id":format!("custom_{key}"),"recipeId":raw["id"],"revisionKey":key,"revision":1,"tile":raw["tile"],"parameters":parameters,"outputs":raw["outputs"],"compositeInputs":raw.get("compositeInputs").cloned().unwrap_or_else(||json!([])),"compositeExports":raw.get("compositeExports").cloned().unwrap_or_else(||json!([])),"presentation":{"name":r["name"],"category":"Project Generators","description":format!("Pinned revision {}",&key[..12])}});if pcs{row["recipeSchema"]=raw["schema"].clone();row["compositeUniformExports"]=raw.get("compositeUniformExports").cloned().unwrap_or_else(||json!([]));}row}
pub(crate) fn valid_instance_id(id:&str)->bool{id.strip_prefix("instance_").is_some_and(|s|s.len()==32&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)))}
fn pin(key:&str)->Value{json!({"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{key}"),"acceptedRevision":1})}
pub(crate) fn make_plan(r:&Value,key:&str,q:&rw_texture_engine::BuiltinPreviewRequest,all:bool,production:bool,inputs:&HostInputs)->Result<rw_texture_engine::Plan,String>{
 let raw=&r["recipe"];
 let outputs=raw["outputs"].as_array().ok_or_else(invalid)?;
 if !outputs.iter().any(|o|o["id"].as_str()==Some(q.output.as_str())){return Err("PT_OUTPUT_MISSING".into());}
 let selected=if all{outputs.iter().map(|o|o["id"].clone()).collect::<Vec<_>>()}else{vec![json!(q.output)]};
 make_plan_outputs(r,key,q,&selected,production,inputs)
}
pub(crate) fn make_plan_outputs(r:&Value,key:&str,q:&rw_texture_engine::BuiltinPreviewRequest,selected:&[Value],production:bool,inputs:&HostInputs)->Result<rw_texture_engine::Plan,String>{
 let raw=&r["recipe"];
 let p=pin(key);let reference=serde_json::from_value(p.clone()).map_err(|_|invalid())?;
 let instance=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":p,"overrides":q.overrides,"seed":q.seed,"tileSizeMm":q.tile_size_mm,"bake":{"width":q.width,"height":q.height,"profile":if production{"rw.pt.cpu.production/1"}else{"rw.pt.cpu.preview/1"},"outputs":selected}}).to_string()).map_err(|e|e.to_string())?;
 if raw["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA{
  if r.get("schema").is_some(){rw_texture_engine::pcs::ResolvedPcsRecipeRevision::from_record(key,&r.to_string()).map_err(|e|e.to_string())?;}
  return inputs.prepare_pcs(&raw.to_string(),&instance,&reference);
 }
 let recipe=rw_texture_engine::parse_recipe(&raw.to_string()).map_err(|e|e.to_string())?;
 inputs.prepare(&recipe,&instance,&reference)
}
fn resolve_record_inputs(r:&Value,client:Option<&std::sync::Arc<std::sync::Mutex<Option<PilotClient>>>>,cancel:impl Fn()->bool+Copy)->Result<HostInputs,String>{
 crate::texture_graph::require_pcs_authoring_recipe(&r["recipe"])?;let deps=deps(r)?;crate::texture_composite_host::resolve_pcs_inputs(&deps,client,cancel)
}
pub(crate) fn deps(r:&Value)->Result<serde_json::Map<String,Value>,String>{r["recipe"]["dependencies"].as_object().cloned().ok_or_else(invalid)}
pub(crate) fn get(p:&mut PilotClient,id:&str)->Result<(String,Value),String>{let key=id.strip_prefix("custom_").filter(|s|hex64(s)).ok_or_else(invalid)?;let record=crate::generator_storage::get_revision(p,crate::generator_storage::ROOT,key)?;crate::texture_graph::require_pcs_authoring_recipe(&record["recipe"])?;Ok((key.to_owned(),record))}
pub(crate) fn protect_source(p:&mut PilotClient,key:&str)->Result<(),String>{let(c,_)=load(p)?;for r in c["revisions"].as_object().ok_or_else(invalid)?.values(){if deps(r)?.values().any(|v|image_locator(v).is_some_and(|(k,_)|k==key)){return Err("RW_TX_DELETE_RECIPE_REFERENCE: published recipe pins this exact image".into());}}Ok(())}
#[tauri::command]
pub async fn rw_generator_recipe_list(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>)->Result<Vec<Value>,String>{
 editor(&window)?;let client=session.production_connection()?;tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;let(c,_)=load(p)?;Ok(c["revisions"].as_object().ok_or_else(invalid)?.iter().filter(|(_,r)|(r["recipe"]["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA)&&c["generators"][r["recipe"]["id"].as_str().unwrap_or_default()].is_object()).map(|(k,r)|catalog_row(&c,k,r)).collect())}).await.map_err(|_|"RW_TG_WORKER_FAILED")?
}
/// Delete in the artist catalog is reversible removal, never physical revision deletion.
#[tauri::command]
pub async fn rw_generator_recipe_visibility(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,id:String,archived:bool)->Result<Value,String>{
 editor(&window)?;let client=session.production_connection()?;tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;let key=id.strip_prefix("custom_").filter(|s|hex64(s)).ok_or_else(invalid)?;let(mut c,h)=load(p)?;let graph=c["revisions"][key]["recipe"]["id"].as_str().ok_or("RW_TG_RECIPE_REVISION_MISSING")?.to_owned();let(head,_)=generator_state(&c,&graph);set_generator(&mut c,&graph,head.as_deref().unwrap_or(key),archived)?;commit_catalog(p,&c,h.as_deref())?;Ok(json!({"recipeId":graph,"archived":archived}))}).await.map_err(|_|"RW_TG_WORKER_FAILED")?
}
// SC-5a3: exact typed declaration, including mixed dependency Recipes.
// Source receipt is not execution admission; Host verifies closure on each execution.
fn source_receipt(key:&str,record:&Value)->Value{
 let mut receipt=json!({"schema":"rw.generator.recipeSourceReceipt/1","revisionKey":key,"record":record});
 if record["recipe"]["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA{if let Ok(revision)=rw_texture_engine::pcs::ResolvedPcsRecipeRevision::from_record(key,&record.to_string()){
  if let Ok(interface)=revision.composite_interface(){receipt["compositeInterface"]=json!(interface);}
  if let Ok(interface)=revision.generator_interface(){receipt["generatorInterface"]=json!(interface);}
 }return receipt;}
 if let Ok(recipe)=rw_texture_engine::parse_recipe(&record["recipe"].to_string()){if let Ok(interface)=rw_texture_engine::inspect_generator_interface(&recipe){receipt["generatorInterface"]=json!(interface);}}
 if let Ok(revision)=rw_texture_engine::ResolvedRecipeRevision::from_record(key,&record.to_string()){
  if let Ok(interface)=revision.interface(){receipt["compositeInterface"]=json!(interface);}
 }
 receipt
}
/// Explicit read-only retrieval of one verified immutable revision for authoring copies.
#[tauri::command]
pub async fn rw_generator_recipe_source(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,id:String)->Result<Value,String>{
 editor(&window)?;if let Some(key)=id.strip_prefix("system_"){let record=rw_texture_engine::system_record(key).map_err(|e|e.to_string())?;crate::texture_graph::require_pcs_authoring_recipe(&record["recipe"])?;return Ok(source_receipt(key,&record));}let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;let(key,record)=get(p,&id)?;let mut receipt=source_receipt(&key,&record);
  if record["recipe"]["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA{
   let inputs=crate::texture_composite_host::resolve_pcs_project_inputs(p,&deps(&record)?,||false)?;
   let revision=rw_texture_engine::pcs::ResolvedPcsRecipeRevision::from_record(&key,&record.to_string()).map_err(|e|e.to_string())?;
   let q=rw_texture_engine::parse_builtin_preview(&json!({"recipeId":id,"overrides":{},"seed":0,"tileSizeMm":record["recipe"]["tile"]["defaultSizeMm"],"width":64,"height":64,"output":record["recipe"]["outputs"][0]["id"]}).to_string()).map_err(|e|e.to_string())?;
   make_plan(&record,&key,&q,true,false,&inputs)?;
   receipt["generatorInterface"]=json!(revision.generator_interface_with_revisions(inputs.pcs_revisions()).map_err(|e|e.to_string())?);
  }Ok(receipt)}).await.map_err(|_|"RW_TG_WORKER_FAILED")?
}
#[tauri::command]
pub async fn rw_generator_recipe_publish(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,draft:Value,job_id:String)->Result<Value,String>{
 editor(&window)?;if serde_json::to_vec(&draft).map_err(|_|invalid())?.len()>1024*1024{return Err(invalid());}crate::texture_graph::require_pcs_authoring_recipe(&draft["recipe"])?;let mut raw=draft["recipe"].clone();let name=raw["presentation"]["name"].as_str().ok_or_else(invalid)?.trim().to_owned();raw.as_object_mut().ok_or_else(invalid)?.remove("presentation");
 let record=json!({"schema":"rw.texture.recipeRevision/1","name":name,"recipe":raw});let key=record_key(&record)?;validate_record(&key,&record)?;
 let request=rw_texture_engine::parse_builtin_preview(&json!({"recipeId":format!("custom_{key}"),"overrides":{},"seed":draft["settings"]["seed"],"tileSizeMm":record["recipe"]["tile"]["defaultSizeMm"],"width":64,"height":64,"output":record["recipe"]["outputs"][0]["id"]}).to_string()).map_err(|e|e.to_string())?;
 let client=session.production_connection()?;let(lease,cancelled)=acquire_job(job_id)?;
 tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let cancel=||cancelled.load(Ordering::Relaxed);
  let (id,head_before)={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
   let id=validate_draft_for_project(p,&draft)?;crate::generator_storage::require_saved_graph(p,crate::generator_storage::ROOT,&id,&draft)?;
   let(c,_)=load(p)?;let head=generator_state(&c,&id);verify_publish_head(&c,&id,&head)?;(id,head)};
  let inputs=resolve_record_inputs(&record,Some(&client),cancel)?;
  make_plan(&record,&key,&request,true,false,&inputs)?;
  let snapshot=inputs.snapshot(json!({"recipeId":id,"recipeSource":record["recipe"].to_string()}));drop(inputs);
  if cancel(){return Err("PT_CANCELLED".into());}
  let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
  // Recheck exact sources under the commit lock; publication is not a bake receipt.
  crate::texture_graph::verify_bundle_dependencies(p,&snapshot)?;
  crate::generator_storage::require_saved_graph(p,crate::generator_storage::ROOT,&id,&draft)?;
  let(mut c,h)=load(p)?;verify_publish_head(&c,&id,&head_before)?;let revisions=c["revisions"].as_object_mut().ok_or_else(invalid)?;
  if let Some(old)=revisions.get(&key){if old!=&record{return Err(invalid());}}else{revisions.insert(key.clone(),record.clone());}
  set_generator(&mut c,&id,&key,false)?;if cancel(){return Err("PT_CANCELLED".into());}
  commit_catalog(p,&c,h.as_deref()).map_err(|e|format!("RW_TG_REVISION_UNCERTAIN: Reload catalog before retry. {e}"))?;
  // The write may already have committed. Verify the actual immutable record and
  // HEAD before returning READY; do not reconstruct success from the proposed catalog.
  let (actual,_)=load(p).map_err(|e|format!("RW_TG_REVISION_UNCERTAIN: Reload catalog before retry. {e}"))?;
  if actual["revisions"].get(key.as_str())!=Some(&record)||generator_state(&actual,&id)!=(Some(key.clone()),false){return Err("RW_TG_REVISION_UNCERTAIN: Readback changed; reload catalog before retry".into());}
  Ok(catalog_row(&actual,&key,&record))
 }).await.map_err(|_|"RW_TG_WORKER_FAILED")?
}
#[tauri::command]
pub async fn rw_generator_recipe_preview(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,job_id:String,request_json:String,all:bool)->Result<tauri::ipc::Response,String>{
 editor(&window)?;if request_json.len()>32768{return Err("PT_BUDGET".into());}let q=rw_texture_engine::parse_builtin_preview(&request_json).map_err(|e|e.to_string())?;let client=session.production_connection()?;let(lease,cancelled)=acquire_job(job_id)?;let cache_dir=crate::preview_disk_cache::root(window.app_handle(),crate::preview_disk_cache::Kind::Map);
 let bytes=tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let cancel=||cancelled.load(Ordering::Relaxed);
  let(key,r,scope)={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;let(k,r)=get(p,&q.recipe_id)?;(k,r,format!("project:{}",p.session().workspace.uid))};
  let inputs=resolve_record_inputs(&r,Some(&client),cancel)?;
  let plan=make_plan(&r,&key,&q,all,false,&inputs)?;if !all{return crate::preview_disk_cache::single_map(cache_dir.as_deref(),&scope,&key,&r["recipe"],&q,&plan,cancel);}
  let encoded=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::Reject,cancel).map_err(|e|e.to_string())?;if cancel(){return Err("PT_CANCELLED".into());}
  pack_draft(&q.recipe_id,encoded)
 }).await.map_err(|_|"RW_TG_WORKER_FAILED")??;Ok(tauri::ipc::Response::new(bytes))
}
#[tauri::command]
pub async fn rw_generator_recipe_bake(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,job_id:String,request_json:String,name:String,gpu_profile:Option<String>,instance_id:String)->Result<Value,String>{
 editor(&window)?;if request_json.len()>32768||!valid_instance_id(&instance_id){return Err("RW_TG_INSTANCE_INVALID".into());}let q=rw_texture_engine::parse_builtin_preview(&request_json).map_err(|e|e.to_string())?;let client=session.production_connection()?;let(lease,cancelled)=acquire_job(job_id.clone())?;
 tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let cancel=||cancelled.load(Ordering::Relaxed);crate::procedural_texture_production::ensure_stage_empty()?;
  let(key,r,profile)={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;let(k,r)=get(p,&q.recipe_id)?;let profile=crate::material_texture_storage::choose_profile(p,gpu_profile.as_deref())?;(k,r,profile)};
  let inputs=resolve_record_inputs(&r,Some(&client),cancel)?;
  let plan=make_plan(&r,&key,&q,true,true,&inputs)?;let encoded=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::Reject,cancel).map_err(|e|e.to_string())?;rw_texture_engine::validate_generated_payload(&plan,&encoded).map_err(|e|e.to_string())?;
  crate::procedural_texture_production::stage_graph(encoded,inputs.snapshot(json!({"recipeId":r["recipe"]["id"],"recipeSource":r["recipe"].to_string(),"recipeRevisionKey":key,"recipeRevisionName":r["name"],"instanceId":instance_id,"overrides":q.overrides,"seed":q.seed,"tileSizeMm":q.tile_size_mm})),job_id,name,crate::material_workspace_compiled::profile_label(profile)?,cancel)
 }).await.map_err(|_|"RW_TG_WORKER_FAILED")?
}

/// Native temporary full-set generation for exact custom Recipe PBR preview.
/// Same limits as the built-in PBR route; only an in-memory bundle is returned.
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn transient_recipe_bundle(client:&std::sync::Arc<std::sync::Mutex<Option<PilotClient>>>,q:&rw_texture_engine::BuiltinPreviewRequest,cache_dir:Option<&std::path::Path>)->Result<Vec<u8>,String>{
 if q.width.max(q.height)>1024{return Err("PT_PREVIEW_BUDGET".into());}
 let(_lease,cancelled)=acquire_job("pbr-project-generator-preview".into()).map_err(|e|if e=="PT_BUSY"{"RW08_MP_SCHEDULER_DEFERRED".into()}else{e})?;
 let cancel=||cancelled.load(Ordering::Relaxed);
 let(key,r,scope)={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;let(k,r)=get(p,&q.recipe_id)?;(k,r,format!("project:{}",p.session().workspace.uid))};
 let inputs=resolve_record_inputs(&r,Some(client),cancel)?;
 // Check preview budget first; production profile here is only the existing exact bundle/encoder wire.
 make_plan(&r,&key,q,true,false,&inputs)?;
 let plan=make_plan(&r,&key,q,true,true,&inputs)?;
 let source=r["recipe"].to_string();
 crate::preview_disk_cache::get_or_build(cache_dir,crate::preview_disk_cache::Kind::Pbr,&scope,&key,&plan,&cancel,|b|crate::preview_disk_cache::valid_bundle(b,q,&plan,&source),||{
 let encoded=rw_texture_engine::evaluate_admitted_source(&plan,&cancel).map_err(|e|e.to_string())?;
 if cancel(){return Err("PT_CANCELLED".into());}
 // The exact record was verified above. No persistent Instance or production receipt is minted.
 crate::procedural_texture_production::pack_transient_graph(encoded,inputs.snapshot(json!({"recipeId":r["recipe"]["id"],"recipeSource":source.clone(),"overrides":q.overrides,"seed":q.seed,"tileSizeMm":q.tile_size_mm})))
 })
}

#[cfg(test)]
mod tests{
 use super::*;
 fn fixture()->Value{json!({"schema":"rw.texture.recipeRevision/1","name":"Constant Generator","recipe":{"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","tile":{"defaultSizeMm":[100,100],"boundary":"wrap"},"parameters":[{"id":"amount","type":"U.float","default":0.25,"min":0,"max":1}],"dependencies":{},"nodes":[{"id":"constant","op":"field.constant.float@1","inputs":{"value":{"param":"amount"}}}],"outputs":[{"id":"rough","semantic":"roughness","encoding":"data8.r","source":{"node":"constant","port":"out"}}]}})}
 #[test]fn pcs_generator_editor_exact_revision_public_interface_and_bundle(){
  let mut recipe:Value=serde_json::from_str(include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/CIRCLE_OUTLINE.json")).unwrap();
  recipe["id"]=json!("graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");recipe.as_object_mut().unwrap().remove("presentation");
  let record=json!({"schema":"rw.texture.recipeRevision/1","name":"Outline","recipe":recipe});let key=record_key(&record).unwrap();validate_record(&key,&record).unwrap();
  let row=row(&key,&record);assert_eq!(row["recipeSchema"],rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA);assert_eq!(row["parameters"].as_array().unwrap().len(),1);assert_eq!(row["parameters"][0]["id"],"mainRadius");
  let receipt=source_receipt(&key,&record);assert_eq!(receipt["record"],record);assert_eq!(receipt["generatorInterface"]["parameters"][0]["unit"],"mm");assert_eq!(receipt["generatorInterface"]["parameters"].as_array().unwrap().len(),1);assert_eq!(receipt["compositeInterface"]["inputs"][1]["id"],"p.mainRadius");assert_eq!(receipt["compositeInterface"]["parameters"].as_array().unwrap().len(),1);
  let mut q=rw_texture_engine::BuiltinPreviewRequest{recipe_id:format!("custom_{key}"),overrides:Default::default(),seed:0,tile_size_mm:[100.,100.],width:64,height:64,output:record["recipe"]["outputs"][0]["id"].as_str().unwrap().into()};
  let inputs=HostInputs::empty();let original=make_plan(&record,&key,&q,true,true,&inputs).unwrap();
  q.overrides.insert("mainRadius".into(),json!(30));let updated=make_plan(&record,&key,&q,true,true,&inputs).unwrap();assert_ne!(original.semantic_identity(),updated.semantic_identity());
  let encoded=rw_texture_engine::generate_encoded(&updated,rw_texture_engine::ClippingPolicy::Reject,||false).unwrap();let bytes=crate::procedural_texture_production::pack_transient_graph(encoded,json!({"recipeId":record["recipe"]["id"],"recipeSource":record["recipe"].to_string(),"recipeRevisionKey":key,"recipeRevisionName":record["name"],"instanceId":"instance_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","overrides":q.overrides,"seed":q.seed,"tileSizeMm":q.tile_size_mm})).unwrap();
  let hash=hash(&bytes);let (manifest,_)=crate::procedural_texture_production::read_bundle(&bytes,&hash[7..]).unwrap();assert_eq!(manifest["recipeRevisionKey"],key);assert_eq!(manifest["overrides"]["mainRadius"],30);
  q.overrides.insert("border".into(),json!(4));assert!(make_plan(&record,&key,&q,true,true,&inputs).is_err());assert!(validate_record(&"f".repeat(64),&record).is_err());
  let mut empty=record.clone();empty["recipe"]["outputs"]=json!([]);assert!(validate_record(&record_key(&empty).unwrap(),&empty).is_err());
 }
 #[test]fn composite_interface_is_available_on_exact_source_receipt_with_dependencies(){let r=fixture();let key=record_key(&r).unwrap();let receipt=source_receipt(&key,&r);assert_eq!(receipt["compositeInterface"]["revisionKey"],key);assert_eq!(receipt["compositeInterface"]["inputs"][1]["id"],"p.amount");assert_eq!(receipt["compositeInterface"]["outputs"][0]["type"],"F.float");assert_eq!(receipt["record"],r);let mut image=r.clone();image["recipe"]["dependencies"]["image"]=json!({"kind":"IMAGE","ref":{"scope":"SELF","resourceUid":format!("workspace_image_{}_data","a".repeat(64)),"acceptedRevision":1}});assert!(source_receipt(&record_key(&image).unwrap(),&image).get("compositeInterface").is_some());}
 #[test]fn revision_is_content_addressed_and_immutable(){let r=fixture();let key=record_key(&r).unwrap();assert!(validate_record(&key,&r).is_ok());let mut newer=r.clone();newer["recipe"]["parameters"][0]["default"]=json!(0.75);let second=record_key(&newer).unwrap();assert_ne!(key,second);assert!(validate_record(&key,&newer).is_err());assert!(validate_record(&second,&newer).is_ok());assert_eq!(row(&key,&r)["id"],format!("custom_{key}"));assert!(valid_instance_id("instance_0123456789abcdef0123456789abcdef"));assert!(!valid_instance_id("instance_bad"));}
 #[test]fn lifecycle_metadata_does_not_mutate_exact_records(){let r=fixture();let key=record_key(&r).unwrap();let id=r["recipe"]["id"].as_str().unwrap();let mut c=json!({"schema":"rw.generator.recipeCatalog/1","revisions":{},"generators":{}});c["revisions"][key.as_str()]=r.clone();assert!(validate_lifecycle(&c).is_ok());assert_eq!(generator_state(&c,id),(None,false));set_generator(&mut c,id,&key,true).unwrap();assert_eq!(catalog_row(&c,&key,&r)["archived"],true);assert_eq!(c["revisions"][key.as_str()],r);assert!(validate_record(&key,&c["revisions"][key.as_str()]).is_ok());set_generator(&mut c,id,&key,false).unwrap();assert_eq!(catalog_row(&c,&key,&r)["archived"],false);assert!(set_generator(&mut c,"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",&key,false).is_err());}
 #[test]fn exact_revision_uses_native_overrides_and_rejects_bad_values(){let r=fixture();let key=record_key(&r).unwrap();let mut q=rw_texture_engine::parse_builtin_preview(&json!({"recipeId":format!("custom_{key}"),"overrides":{},"seed":0,"tileSizeMm":[100,100],"width":16,"height":16,"output":"rough"}).to_string()).unwrap();let inputs=HostInputs::empty();let plan=make_plan(&r,&key,&q,true,false,&inputs).unwrap();let a=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::Reject,||false).unwrap();q.overrides.insert("amount".into(),json!(0.75));let plan=make_plan(&r,&key,&q,true,false,&inputs).unwrap();let b=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::Reject,||false).unwrap();assert_ne!(a.outputs[0].png,b.outputs[0].png);assert_ne!(a.identity.generation_sha256,b.identity.generation_sha256);q.overrides.insert("amount".into(),json!(2));assert!(make_plan(&r,&key,&q,true,false,&inputs).is_err());}
 #[test]fn pcs_generator_editor_s181_publication_head_fence_prevents_stale_or_archived_head(){
  let id="graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";let a="a".repeat(64);let b="b".repeat(64);
  let empty=json!({"generators":{}});let first=json!({"generators":{(id):{"head":a,"archived":false}}});
  let newer=json!({"generators":{(id):{"head":b,"archived":false}}});
  let archived=json!({"generators":{(id):{"head":a,"archived":true}}});
  let start=generator_state(&first,id);
  assert!(verify_publish_head(&first,id,&start).is_ok());
  assert!(verify_publish_head(&empty,id,&generator_state(&empty,id)).is_ok());
  assert!(verify_publish_head(&newer,id,&start).unwrap_err().contains("HEAD_CHANGED"));
  assert!(verify_publish_head(&archived,id,&start).unwrap_err().contains("HEAD_CHANGED"));
  assert!(verify_publish_head(&archived,id,&generator_state(&archived,id)).unwrap_err().contains("SOURCE_ARCHIVED"));
 }

}
