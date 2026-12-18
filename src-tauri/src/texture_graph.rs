//! T5.A authoring drafts, bounded native branch evaluation; no material mutation.
use crate::{material_texture_storage::read_verified,procedural_texture_preview::{editor,acquire_job,pack_draft_with_distance_quality},procedural_texture_production::hash,rw_pilot_session::PilotSessionState};
use rw_pilot_client::PilotClient;
use serde_json::{json,Value};
use std::{sync::atomic::Ordering,collections::{BTreeMap,BTreeSet}};
static FIELD_CACHE:std::sync::OnceLock<std::sync::Mutex<rw_texture_engine::FieldCache>>=std::sync::OnceLock::new();
// A SELF immutable workspace bundle/output locator, not a mutable logical Texture ID.
pub(crate) fn image_locator(v:&Value)->Option<(&str,&str)>{let r=&v["ref"];if v["kind"]!="IMAGE"||r["scope"]!="SELF"||r["acceptedRevision"]!=1||r.get("libraryUid").is_some(){return None;}let uid=r["resourceUid"].as_str()?.strip_prefix("workspace_image_")?;let (key,out)=uid.split_once('_')?;if crate::procedural_texture_production::hex64(key)&&local_id(out){Some((key,out))}else{None}}
fn invalid()->String{"RW_TG_DRAFT_INVALID".into()}
pub(crate) fn is_graph_id(s:&str)->bool{s.starts_with("graph_")&&s.len()==38&&s[6..].bytes().all(|x|x.is_ascii_hexdigit())}
fn local_id(s:&str)->bool{let mut b=s.bytes();s.len()<=64&&b.next().is_some_and(|x|x.is_ascii_alphabetic())&&b.all(|x|x.is_ascii_alphanumeric()||b"_.-".contains(&x))}
fn positions(v:&Value,ids:&BTreeSet<&str>)->bool{v.as_object().is_some_and(|m|m.iter().all(|(id,p)|ids.contains(id.as_str())&&p.as_array().is_some_and(|a|a.len()==2&&a.iter().all(|x|x.as_f64().is_some_and(|n|n.is_finite()&&n.abs()<=10_000_000.0)))))}
#[cfg(test)]
fn visit<'a>(id:&'a str,parents:&BTreeMap<&'a str,Vec<&'a str>>,active:&mut BTreeSet<&'a str>,done:&mut BTreeSet<&'a str>)->bool{if done.contains(id){return true;}if !active.insert(id){return false;}if !parents.get(id).is_some_and(|p|p.iter().all(|parent|visit(parent,parents,active,done))){return false;}active.remove(id);done.insert(id);true}
// Authoring may have empty inputs/outputs. Strict planner admission is a separate boundary.
#[cfg(test)]
fn validate_draft(v:&Value)->Result<String,String>{validate_draft_with_records(v,&serde_json::Map::new())}
#[cfg(test)]
fn require_current_recipe(raw:&Value)->Result<(),String>{
 if raw["schema"]!=rw_texture_engine::AUTHORING_SCHEMA{return Err("RW_TG_AUTHORING_SCHEMA_RETIRED: legacy numerical fixture expects Recipe /0.3".into());}Ok(())
}
#[cfg(test)]
fn require_authoring_recipe(v:&Value)->Result<(),String>{require_current_recipe(&v["recipe"])}
pub(crate) fn require_pcs_authoring_recipe(raw:&Value)->Result<(),String>{
 if raw["schema"]!=rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA{return Err("RW_TG_AUTHORING_SCHEMA_RETIRED: create a new Recipe /0.4".into());}Ok(())
}
pub(crate) fn validate_draft_for_project(p:&mut PilotClient,v:&Value)->Result<String,String>{
 if serde_json::to_vec(v).map_err(|_|invalid())?.len()>1024*1024{return Err(invalid());}
 require_pcs_authoring_recipe(&v["recipe"])?;
 let deps=v["recipe"]["dependencies"].as_object().ok_or_else(invalid)?;
 let inputs=crate::texture_composite_host::resolve_pcs_project_inputs(p,deps,||false)?;
 validate_pcs_graph_draft_with_revisions(v,inputs.pcs_revisions())
}
// Presentation is admitted against authored endpoints only, never evaluated.
fn validate_graph_visual_metadata(v:&Value,r:&Value)->Result<(),String>{
 // SC-7 authoring annotations and visual bends are draft-only, never recipe inputs.
 let coord=|x:&Value|x.as_f64().is_some_and(|n|n.is_finite()&&n.abs()<=1_000_000.0);
 if let Some(annotations)=v.get("graphAnnotations"){
  let list=annotations.as_array().filter(|a|a.len()<=64).ok_or_else(invalid)?;let mut ids=BTreeSet::new();
  for a in list {let id=a["id"].as_str().filter(|x|x.strip_prefix("note_").is_some_and(|s|s.len()==32&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')))).ok_or_else(invalid)?;
   if !ids.insert(id)||!a.as_object().is_some_and(|m|m.len()==7)||!matches!(a["kind"].as_str(),Some("frame"|"comment"))||!a["text"].as_str().is_some_and(|s|!s.trim().is_empty()&&s.chars().count()<=240&&!s.chars().any(|c|c as u32<=31||c as u32==127))||!["x","y","w","h"].iter().all(|k|coord(&a[*k]))||!a["w"].as_f64().is_some_and(|n|n>=80.0)||!a["h"].as_f64().is_some_and(|n|n>=32.0){return Err(invalid());}}
 }
 if let Some(routes)=v.get("graphRoutes"){
  let list=routes.as_array().filter(|a|a.len()<=1024).ok_or_else(invalid)?;let mut keys=BTreeSet::new();
  for route in list {let target=route["target"].as_str().filter(|s|local_id(s)).ok_or_else(invalid)?;let port=route["port"].as_str().filter(|s|local_id(s)).ok_or_else(invalid)?;let source=route["source"].as_str().filter(|s|local_id(s)).ok_or_else(invalid)?;let source_port=route["sourcePort"].as_str().filter(|s|local_id(s)).ok_or_else(invalid)?;
   let link=if let Some(n)=r["nodes"].as_array().and_then(|a|a.iter().find(|n|n["id"]==target)){n["inputs"].get(port)}else if port=="source"{r["outputs"].as_array().and_then(|a|a.iter().find(|o|o["id"]==target)).and_then(|o|o.get("source"))}else{None};
   let linked=link.is_some_and(|l|{if let Some(c)=l.get("control"){let src=&c["source"];src["kind"]=="edge"&&src.get("component").is_none()&&src["nodeId"]==source&&src["portId"]==source_port}else{l["node"]==source&&l["port"]==source_port}});
   if !keys.insert((target,port))||!route.as_object().is_some_and(|m|m.len()==6)||!coord(&route["x"])||!coord(&route["y"])||!linked{return Err(invalid());}}
 }
 Ok(())
}
// Draft admission through the existing application-domain graph CAS.
// Executable revision registration separately requires full native Plan admission.
#[cfg(test)]
fn validate_pcs_graph_draft(v:&Value)->Result<String,String>{validate_pcs_graph_draft_with_revisions(v,&[])}
fn validate_pcs_graph_draft_with_revisions(v:&Value,revisions:&[rw_texture_engine::pcs::ResolvedPcsRecipeRevision])->Result<String,String>{
 if !v.as_object().is_some_and(|m|m.keys().all(|k|matches!(k.as_str(),"schema"|"authoring"|"recipe"|"settings"|"outputPositions"|"autoOutputs"|"graphAnnotations"|"graphRoutes")))||v["schema"]!="rw.generator.graphDraft/1"||serde_json::to_vec(v).map_err(|_|invalid())?.len()>1024*1024{return Err(invalid());}
 let a=&v["authoring"];
 if !a.as_object().is_some_and(|m|m.keys().all(|k|matches!(k.as_str(),"role"|"archived"|"folder")))||!matches!(a["role"].as_str(),Some("GENERATOR"|"MODULE"))||!a["archived"].is_boolean()||a.get("folder").is_some_and(|f|!f.as_str().is_some_and(crate::generator_storage::valid_folder)){return Err(invalid());}
 let r=&v["recipe"];let id=r["id"].as_str().filter(|s|is_graph_id(s)).ok_or_else(invalid)?;
 let p=&r["presentation"];p["name"].as_str().filter(|s|!s.trim().is_empty()&&s.chars().count()<=160&&!s.chars().any(char::is_control)).ok_or_else(invalid)?;
 let nodes=r["nodes"].as_array().ok_or_else(invalid)?.iter().map(|n|n["id"].as_str().ok_or_else(invalid)).collect::<Result<BTreeSet<_>,_>>()?;
 let outputs=r["outputs"].as_array().ok_or_else(invalid)?.iter().map(|n|n["id"].as_str().ok_or_else(invalid)).collect::<Result<BTreeSet<_>,_>>()?;
 if !positions(&p["nodePositions"],&nodes)||!positions(&v["outputPositions"],&outputs)||!p["nodeLabels"].as_object().is_some_and(|m|m.iter().all(|(id,x)|nodes.contains(id.as_str())&&x.as_str().is_some_and(|s|s.chars().count()<=160)))||v.get("autoOutputs").is_some_and(|a|!a.as_object().is_some_and(|m|m.is_empty())){return Err(invalid());}
 validate_graph_visual_metadata(v,r)?;
 let s=&v["settings"];
 if !s.as_object().is_some_and(|m|m.len()==3&&m.keys().all(|k|matches!(k.as_str(),"width"|"height"|"seed"))){return Err(invalid());}
 let u32_at=|k:&str|s[k].as_u64().and_then(|x|u32::try_from(x).ok()).ok_or_else(invalid);
 pcs_editor_receipt_with_revisions(&r.to_string(),None,u32_at("width")?,u32_at("height")?,u32_at("seed")?,revisions)?;
 Ok(id.to_owned())
}
#[cfg(test)]
fn validate_draft_with_records(v:&Value,records:&serde_json::Map<String,Value>)->Result<String,String>{
 if !v.as_object().is_some_and(|m|m.keys().all(|k|matches!(k.as_str(),"schema"|"authoring"|"recipe"|"settings"|"outputPositions"|"autoOutputs"|"graphAnnotations"|"graphRoutes")))||v["schema"]!="rw.generator.graphDraft/1"||serde_json::to_vec(v).map_err(|_|invalid())?.len()>1024*1024{return Err(invalid());}
 {let meta=v.get("authoring").ok_or_else(invalid)?;
  let m=meta.as_object().ok_or_else(invalid)?;if m.keys().any(|k|!matches!(k.as_str(),"role"|"archived"|"folder"))||!matches!(meta["role"].as_str(),Some("GENERATOR"|"MODULE"))||!meta["archived"].is_boolean(){return Err(invalid());}
  if let Some(f)=meta.get("folder"){if !f.as_str().is_some_and(crate::generator_storage::valid_folder){return Err(invalid());}}

 }
 let r=&v["recipe"];let id=r["id"].as_str().filter(|s|is_graph_id(s)).ok_or_else(invalid)?;
 let smart=r["schema"]==rw_texture_engine::AUTHORING_SCHEMA;
 if smart&&records.values().any(|record|record["recipe"]["schema"]!=rw_texture_engine::AUTHORING_SCHEMA){return Err("RW_TG_AUTHORING_DEPENDENCY_RETIRED: use a new module".into());}
 if (!smart&&r["schema"]!="rw.texture.recipe/0.2")||r["domain"]!="texture2d"||!r["dependencies"].as_object().is_some_and(|x|x.len()<=64&&x.iter().all(|(k,v)|local_id(k)&&(image_locator(v).is_some()||crate::texture_composite_host::recipe_locator(v).is_some())&&v.get("imageOperations").is_none_or(|ops|ops.as_array().is_some_and(|a|a.len()<=rw_texture_engine::MAX_IMAGE_OPERATIONS))))||!r["nodes"].as_array().is_some_and(|x|x.len()<=256)||!r["parameters"].as_array().is_some_and(|x|x.len()<=128)||!r["outputs"].as_array().is_some_and(|x|x.len()<=16){return Err(invalid());}
 r["presentation"]["name"].as_str().filter(|x|!x.trim().is_empty()&&x.chars().count()<=160&&!x.chars().any(char::is_control)).ok_or_else(invalid)?;
 let registry=if smart{rw_texture_engine::authoring_registry()}else{rw_texture_engine::describe_registry()};let mut nodes=BTreeMap::new();let mut params=BTreeMap::new();let mut parents=BTreeMap::new();
 for p in r["parameters"].as_array().ok_or_else(invalid)?{let id=p["id"].as_str().filter(|x|local_id(x)).ok_or_else(invalid)?;let ty=p["type"].as_str().ok_or_else(invalid)?;if params.insert(id,ty).is_some(){return Err(invalid());}if smart{rw_texture_engine::validate_authoring_parameter(p).map_err(|e|e.to_string())?;}}
 for n in r["nodes"].as_array().ok_or_else(invalid)?{let id=n["id"].as_str().filter(|x|local_id(x)).ok_or_else(invalid)?;let op=if n["op"]==rw_texture_engine::COMPOSITE_CALL{let dep=n["inputs"]["recipe"]["dependency"].as_str().ok_or_else(invalid)?;let key=crate::texture_composite_host::recipe_locator(&r["dependencies"][dep]).ok_or_else(invalid)?;let record=records.get(key).ok_or_else(invalid)?;let revision=rw_texture_engine::ResolvedRecipeRevision::from_record(key,&record.to_string()).map_err(|e|e.to_string())?;let interface=revision.interface().map_err(|e|e.to_string())?;if revision.is_system()!=r["dependencies"][dep]["ref"]["resourceUid"].as_str().is_some_and(|s|s.starts_with("system_recipe_revision_")){return Err(invalid());}if !revision.accepts_context_tile([r["tile"]["defaultSizeMm"][0].as_f64().ok_or_else(invalid)?,r["tile"]["defaultSizeMm"][1].as_f64().ok_or_else(invalid)?],r["tile"]["boundary"].as_str().ok_or_else(invalid)?){return Err("PT_RANGE: composite tile or boundary differs from parent".into());}rw_texture_engine::Operator{id:rw_texture_engine::COMPOSITE_CALL.into(),stage:"composite".into(),execution_class:"lowered".into(),inputs:interface.inputs,outputs:interface.outputs,semantics:interface.name}}else{registry.iter().find(|o|n["op"].as_str()==Some(o.id.as_str())).ok_or_else(invalid)?.clone()};if nodes.insert(id,op).is_some(){return Err(invalid());}parents.insert(id,Vec::new());}
 let field_type=|e:&Value|->Option<&'static str>{let id=e["node"].as_str()?;let port=e["port"].as_str()?;nodes.get(id)?.outputs.iter().find(|p|p.id==port).map(|p|p.ty.as_str())};
 let valid_link=|e:&Value,ty:&str,local:bool|->bool{
  let Some(m)=e.as_object()else{return false;};
  if !m.keys().all(|k|matches!(k.as_str(),"node"|"port")||smart&&(k=="conversion"||local&&k=="local")){return false;}
  let Some(from)=field_type(e)else{return false;};
  let conversion=if let Some(c)=e.get("conversion"){match serde_json::from_value::<rw_texture_engine::Conversion>(c.clone()){Ok(c)=>Some(c),Err(_)=>return false}}else{None};
  rw_texture_engine::connection_valid(from,ty,conversion.as_ref())
 };
 let valid_local=|e:&Value,ty:&str|->bool{
  let Some(m)=e.as_object()else{return false;};if m.len()!=1{return false;}
  let uniform=if smart{rw_texture_engine::local_uniform(ty).unwrap_or(ty)}else{ty};
  if !uniform.starts_with("U.")||matches!(uniform,"U.imageRef"|"U.recipeRef"){return false;}
  if let Some(param)=e["param"].as_str(){return params.get(param).copied()==Some(uniform)&&(!smart||r["parameters"].as_array().is_some_and(|rows|rows.iter().any(|p|p["id"]==param&&rw_texture_engine::local_value_valid(ty,&p["default"]))));}
  e.get("value").is_some_and(|v|!smart||rw_texture_engine::local_value_valid(ty,v))
 };
 let mut edge_count=0usize;
 for n in r["nodes"].as_array().ok_or_else(invalid)?{let id=n["id"].as_str().ok_or_else(invalid)?;let op=&nodes[id];for (p,e) in n["inputs"].as_object().ok_or_else(invalid)?{let port=op.inputs.iter().find(|q|q.id==*p).ok_or_else(invalid)?;let ty=port.ty.as_str();if let Some(source)=e["node"].as_str(){if !valid_link(e,ty,true)||e.get("local").is_some_and(|v|rw_texture_engine::local_default(&op.id,p,ty).is_none()||!valid_local(v,ty)){return Err(format!("RW_TG_DRAFT_INVALID: node {id} input {p} expects {ty}, source {:?}",field_type(e)));}parents.get_mut(id).ok_or_else(invalid)?.push(source);edge_count+=1;}else if let Some(dep)=e["dependency"].as_str(){let value=r["dependencies"].get(dep).ok_or_else(invalid)?;if !e.as_object().is_some_and(|m|m.len()==1)||!((ty=="U.imageRef"&&image_locator(value).is_some())||(ty=="U.recipeRef"&&crate::texture_composite_host::recipe_locator(value).is_some())){return Err(invalid());}}else if !valid_local(e,ty)||smart&&rw_texture_engine::local_uniform(ty).is_some()&&rw_texture_engine::local_default(&op.id,p,ty).is_none(){return Err(invalid());}}}
 if edge_count>1024{return Err(invalid());}let mut active=BTreeSet::new();let mut done=BTreeSet::new();if !parents.keys().all(|id|visit(id,&parents,&mut active,&mut done)){return Err(invalid());}
 let mut output_ids=BTreeSet::new();for o in r["outputs"].as_array().ok_or_else(invalid)?{let id=o["id"].as_str().filter(|x|local_id(x)).ok_or_else(invalid)?;if nodes.contains_key(id){return Err(format!("RW_TG_DRAFT_INVALID: output ID {id} collides with node ID"));}if !output_ids.insert(id){return Err(format!("RW_TG_DRAFT_INVALID: duplicate output ID {id}"));}let ty=rw_texture_engine::output_field_type(o["semantic"].as_str().ok_or_else(invalid)?,o["encoding"].as_str().ok_or_else(invalid)?).ok_or_else(invalid)?;if !o["source"].is_null()&&!valid_link(&o["source"],ty,false){return Err(format!("RW_TG_DRAFT_INVALID: output {id} expects {ty}, source {:?}",field_type(&o["source"])));}}
 if let Some(inputs)=r.get("compositeInputs"){let list=inputs.as_array().filter(|a|a.len()<=16).ok_or_else(invalid)?;let mut ids=BTreeSet::new();let mut targets=BTreeSet::new();for p in list{let id=p["id"].as_str().filter(|s|local_id(s)).ok_or_else(invalid)?;let ty=p["type"].as_str().ok_or_else(invalid)?;let n=p["target"]["node"].as_str().ok_or_else(invalid)?;let port=p["target"]["port"].as_str().ok_or_else(invalid)?;let target=r["nodes"].as_array().and_then(|a|a.iter().find(|v|v["id"]==n)).ok_or_else(invalid)?;if !ids.insert(id)||!targets.insert((n,port))||!(ty.starts_with("F.")||matches!(ty,"S.shape2"|"S.instances2"))||nodes.get(n).and_then(|o|o.inputs.iter().find(|p|p.id==port)).map(|p|p.ty.as_str())!=Some(ty)||!valid_link(&target["inputs"][port],ty,true){return Err(invalid());}}}
 if let Some(exports)=r.get("compositeExports"){let list=exports.as_array().filter(|a|a.len()+output_ids.len()<=16).ok_or_else(invalid)?;let mut ids=output_ids.clone();for p in list{let id=p["id"].as_str().filter(|s|local_id(s)).ok_or_else(invalid)?;let ty=p["type"].as_str().ok_or_else(invalid)?;if !ids.insert(id)||!(ty.starts_with("F.")||matches!(ty,"S.shape2"|"S.instances2"))||!valid_link(&p["source"],ty,false){return Err(invalid());}}}
 validate_graph_visual_metadata(v,r)?;
 // Optional authoring-only Auto flags are valid solely for empty generic scalar placeholders.
 if let Some(flags)=v.get("autoOutputs"){if !flags.as_object().is_some_and(|m|m.iter().all(|(id,flag)|flag==&json!(true)&&r["outputs"].as_array().is_some_and(|a|a.iter().any(|o|o["id"].as_str()==Some(id.as_str())&&o["source"].is_null()&&o["semantic"]=="data"&&o["encoding"]=="data8.r")))){return Err(invalid());}}
 let node_ids=nodes.keys().copied().collect::<BTreeSet<_>>();if !positions(&r["presentation"]["nodePositions"],&node_ids)||!positions(&v["outputPositions"],&output_ids)||!r["presentation"]["nodeLabels"].as_object().is_some_and(|m|m.iter().all(|(k,x)|node_ids.contains(k.as_str())&&x.as_str().is_some_and(|s|s.chars().count()<=160))){return Err(invalid());}
 if !r["tile"]["defaultSizeMm"].as_array().is_some_and(|a|a.len()==2&&a.iter().all(|x|x.as_f64().is_some_and(|n|(0.1..=100000.0).contains(&n))))||!matches!(r["tile"]["boundary"].as_str(),Some("wrap"|"clamp")){return Err(invalid());}
 let mut strict=r.clone();strict["outputs"]=json!(r["outputs"].as_array().ok_or_else(invalid)?.iter().filter(|o|!o["source"].is_null()).cloned().collect::<Vec<_>>());
 rw_texture_engine::parse_recipe(&serde_json::to_string(&strict).map_err(|_|invalid())?).map_err(|e|e.to_string())?;
 let s=&v["settings"];if !s["seed"].as_u64().is_some_and(|n|n<=u32::MAX as u64)||!["width","height"].iter().all(|k|s[*k].as_u64().is_some_and(|n|(1..=4096).contains(&n))){return Err(invalid());}
 Ok(id.to_owned())
}
fn split_catalog(p:&mut PilotClient,root:&str)->Result<(Value,Value),String>{let(g,hashes)=crate::generator_storage::read_map(p,root,"graphs")?;let records=crate::texture_recipe_catalog::catalog_records(p)?;for(id,d)in &g{require_pcs_authoring_recipe(&d["recipe"])?;let deps=d["recipe"]["dependencies"].as_object().ok_or_else(invalid)?;let revisions=crate::texture_composite_host::collect_pcs_revisions(deps,|key|records.get(key).cloned().ok_or_else(invalid),||false)?;if validate_pcs_graph_draft_with_revisions(d,&revisions)?.as_str()!=id.as_str(){return Err(invalid());}}Ok((json!({"schema":"rw.generator.graphCatalog/1","graphs":g}),json!(hashes)))}
fn load(p:&mut PilotClient)->Result<(Value,Option<String>),String>{let(c,_)=split_catalog(p,crate::generator_storage::ROOT)?;let h=crate::generator_storage::value_hash(&c)?;Ok((c,Some(h)))}
fn receipt(p:&mut PilotClient)->Result<Value,String>{let(c,hashes)=split_catalog(p,crate::generator_storage::ROOT)?;let h=crate::generator_storage::value_hash(&c)?;Ok(json!({"catalog":c,"catalogHash":h,"storageMode":"SPLIT","documentHashes":hashes}))}
pub(crate) fn protect_graph_source(p:&mut PilotClient,key:&str)->Result<(),String>{crate::texture_recipe_catalog::protect_source(p,key)?;let (c,_)=load(p)?;if c["graphs"].as_object().is_some_and(|g|g.values().any(|d|d["recipe"]["dependencies"].as_object().is_some_and(|deps|deps.values().any(|v|image_locator(v).is_some_and(|(k,_)|k==key))))){return Err("RW_TX_DELETE_GRAPH_REFERENCE: saved graph uses this exact image".into());}Ok(())}
#[tauri::command]
pub async fn rw_generator_graph_catalog(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>)->Result<Value,String>{editor(&window)?;let client=session.production_connection()?;tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;receipt(p)}).await.map_err(|_|"RW_TG_WORKER_FAILED")?}
#[tauri::command]
pub async fn rw_generator_graph_save(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,draft:Value,expected_document_hash:Option<String>,storage_mode:Option<String>)->Result<Value,String>{editor(&window)?;let client=session.production_connection()?;tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;let id=validate_draft_for_project(p,&draft)?;if storage_mode.as_deref()!=Some("SPLIT"){return Err("RW_GENERATOR_STORAGE_REQUIRED".into());}crate::generator_storage::save_graph(p,crate::generator_storage::ROOT,&id,&draft,expected_document_hash.as_deref())?;receipt(p).map_err(|e|format!("RW_TG_SAVE_UNCERTAIN: Reload before retry. {e}"))}).await.map_err(|_|"RW_TG_WORKER_FAILED")?}
/// Explicit delete of a mutable Generator document. Exact revisions and production bytes are retained.
#[tauri::command]
pub async fn rw_generator_graph_delete_generator(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,id:String,expected_document_hash:Option<String>,storage_mode:Option<String>)->Result<Value,String>{
 editor(&window)?;if !is_graph_id(&id){return Err(invalid());}let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
 if let Some((_,b))=read_verified(p,"document.json",16*1024*1024)?{let v:Value=serde_json::from_slice(&b).map_err(|_|"PILOT_DOCUMENT_INVALID_JSON")?;if v["appearance"]["generatorSources"]["instances"].as_array().is_some_and(|a|a.iter().any(|i|i["definition"]["kind"]=="project"&&i["definition"]["id"]==id)){return Err("USS_DELETE_SAVED_DOCUMENT_REFERENCE: detach and save the scene first".into());}}
 let root=crate::generator_storage::ROOT;let before=receipt(p)?;let d=&before["catalog"]["graphs"][&id];
 if !d.is_object(){return Err("RW_TG_GRAPH_MISSING".into());}if d["authoring"]["role"]=="MODULE"{return Err("RW_GENERATOR_DELETE_GENERATOR_ONLY".into());}
 if storage_mode.as_deref()!=Some("SPLIT")||expected_document_hash.is_none()||before["documentHashes"][&id].as_str()!=expected_document_hash.as_deref(){return Err("RW_TG_CONFLICT: reload this document before deleting".into());}
 // HEAD first; failure must not make an old executable revision visible as a new Generator.
 crate::texture_recipe_catalog::hide_deleted_generator(p,&id)?;
 let remove=crate::generator_storage::delete_graph(p,root,&id,expected_document_hash.as_deref().ok_or_else(invalid)?);remove.map_err(|e|format!("RW_GENERATOR_DELETE_INCOMPLETE: executable HEAD hidden; document removal failed: {e}"))?;
 let after=receipt(p)?;if after["catalog"]["graphs"].get(&id).is_some(){return Err("RW_GENERATOR_DELETE_READBACK_MISMATCH".into());}Ok(json!({"id":id,"deleted":true,"catalog":after}))
 }).await.map_err(|_|"RW_TG_WORKER_FAILED")?
}
#[tauri::command]
pub fn rw_generator_graph_registry(window:tauri::WebviewWindow)->Result<Vec<Value>,String>{
 editor(&window)?;let policy=rw_texture_engine::policy_projection();
 let mut rows=Vec::new();for o in rw_texture_engine::authoring_registry(){let mut v=serde_json::to_value(&o).map_err(|_|invalid())?;if let Some(inputs)=v["inputs"].as_array_mut(){for (p,row) in o.inputs.iter().zip(inputs){let meta=rw_texture_engine::parameter_metadata(&o.id,&p.id).ok_or_else(||format!("RW_ARTIST_METADATA_MISSING: {}:{}",o.id,p.id))?;let meta=meta.as_object().ok_or_else(invalid)?;let row=row.as_object_mut().ok_or_else(invalid)?;row.extend(meta.iter().map(|(k,v)|(k.clone(),v.clone())));}}if let Some(family)=rw_texture_engine::authoring_family(&o.id){v["artistFamily"]=family;}v["artistRetired"]=json!(rw_texture_engine::retired_authoring_operator(&o.id));v["smartInputs"]=json!({"schema":rw_texture_engine::AUTHORING_SCHEMA,"defaults":o.inputs.iter().filter_map(|p|rw_texture_engine::local_default(&o.id,&p.id,p.ty.as_str()).map(|v|(p.id.clone(),v))).collect::<BTreeMap<_,_>>(),"uv":rw_texture_engine::default_uv(&o.id,"uv")});rows.push(v);}
 if let Some(row)=rows.first_mut(){row["semanticPolicy"]=policy;}Ok(rows)
}
#[tauri::command]
pub fn rw_generator_graph_builtin(window:tauri::WebviewWindow,id:String)->Result<Value,String>{editor(&window)?;let raw=rw_texture_engine::authoring_builtin_recipe_source(&id).map_err(|e|e.to_string())?;serde_json::from_str(raw).map_err(|_|invalid())}
// Shared bounded root context for read-only Generator Preview. Exact project
// dependency admission is separately owned by texture_composite_host. Editor
// receipts and persistence retain their dependency-free guard.
fn pcs_preview_context(raw:&str,width:u32,height:u32,seed:u32)->Result<(Value,rw_texture_engine::Instance,rw_texture_engine::ResourceRef),String>{
 if raw.len()>1024*1024||!(1..=1024).contains(&width)||!(1..=1024).contains(&height){return Err("PT_BUDGET".into());}
 let doc=rw_texture_engine::pcs::parse_candidate_json(raw).map_err(|e|e.to_string())?;
 if doc["schema"]!=rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA{return Err("PCS_EDITOR_SCHEMA".into());}
 if !doc["dependencies"].as_object().is_some_and(|d|d.len()<=64){return Err(invalid());}
 let outputs=doc["outputs"].as_array().filter(|a|a.len()<=16).ok_or_else(invalid)?.iter().map(|o|o["id"].clone()).collect::<Vec<_>>();
 let pin=json!({"scope":"SELF","resourceUid":"transient_graph_preview","acceptedRevision":1});
 let reference=serde_json::from_value(pin.clone()).map_err(|_|invalid())?;
 let instance=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":seed,"tileSizeMm":doc["tile"]["defaultSizeMm"],"bake":{"width":width,"height":height,"profile":"rw.pt.cpu.preview/1","outputs":outputs}}).to_string()).map_err(|e|e.to_string())?;
 Ok((doc,instance,reference))
}
fn pcs_editor_context(raw:&str,width:u32,height:u32,seed:u32)->Result<(Value,rw_texture_engine::Instance,rw_texture_engine::ResourceRef),String>{
 let context=pcs_preview_context(raw,width,height,seed)?;
 if context.0.get("compositeInputs").is_some()||context.0.get("compositeExports").is_some()||context.0.get("compositeUniformExports").is_some(){return Err("PCS_EDITOR_COMPOSITE_PENDING".into());}
 if !context.0["dependencies"].as_object().is_some_and(|d|d.is_empty()){return Err("PCS_EDITOR_DEPENDENCY_PENDING".into());}
 Ok(context)
}
pub(crate) fn pcs_editor_plan(raw:&str,width:u32,height:u32,seed:u32)->Result<rw_texture_engine::Plan,String>{
 let (_,instance,reference)=pcs_editor_context(raw,width,height,seed)?;
 rw_texture_engine::pcs::prepare_recipe_candidate(raw,&instance,&reference).map_err(|e|e.to_string())
}
// Exact closure is supplied by the existing authenticated project Host, never by IPC.
fn pcs_preview_plan_with_revisions(raw:&str,instance:&rw_texture_engine::Instance,reference:&rw_texture_engine::ResourceRef,revisions:&[rw_texture_engine::pcs::ResolvedPcsRecipeRevision])->Result<rw_texture_engine::Plan,String>{
 rw_texture_engine::pcs::prepare_recipe_candidate_with_revisions(raw,instance,reference,revisions).map(|p|p.plan).map_err(|e|e.to_string())
}
/// Bounded execution of an admitted dependency-free PCS source. This is not
/// draft admission: every declared output must be executable. Keep the same
/// native planner and semantic identity used by the existing artifact pipeline.
#[cfg(test)]
pub(crate) fn prepare_pcs_execution(raw:&str,instance:&rw_texture_engine::Instance,reference:&rw_texture_engine::ResourceRef)->Result<rw_texture_engine::Plan,String>{
 let doc=rw_texture_engine::pcs::parse_candidate_json(raw).map_err(|e|e.to_string())?;
 if doc["schema"]!=rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA||!doc["id"].as_str().is_some_and(is_graph_id)||doc.get("presentation").is_some(){return Err(invalid());}
 if !doc["dependencies"].as_object().is_some_and(|m|m.is_empty())||doc.get("compositeInputs").is_some()||doc.get("compositeExports").is_some()||doc.get("compositeUniformExports").is_some(){return Err("PCS_EXECUTION_DEPENDENCY_PENDING".into());}
 prepare_pcs_execution_with_revisions(raw,instance,reference,&[])
}
pub(crate) fn prepare_pcs_execution_with_revisions(raw:&str,instance:&rw_texture_engine::Instance,reference:&rw_texture_engine::ResourceRef,revisions:&[rw_texture_engine::pcs::ResolvedPcsRecipeRevision])->Result<rw_texture_engine::Plan,String>{
 if raw.len()>1024*1024||instance.requested_dimensions().iter().any(|n|!(1..=1024).contains(n)){return Err("PCS_EXECUTION_RESOLUTION_PENDING".into());}
 let doc=rw_texture_engine::pcs::parse_candidate_json(raw).map_err(|e|e.to_string())?;
 if doc["schema"]!=rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA||!doc["id"].as_str().is_some_and(is_graph_id)||doc.get("presentation").is_some(){return Err(invalid());}
 let plan=rw_texture_engine::pcs::prepare_recipe_candidate_with_revisions(raw,instance,reference,revisions).map_err(|e|e.to_string())?.plan;
 if plan.dimensions().iter().any(|n|!(1..=1024).contains(n)){return Err("PCS_EXECUTION_RESOLUTION_PENDING".into());}
 Ok(plan)
}
// A receipt is a proposal, not a commit. The existing editor owns history and
// scope/revision fences. No internal revision write or Pilot publication here.
#[cfg(test)]
fn pcs_editor_receipt(raw:&str,request:Option<&str>,width:u32,height:u32,seed:u32)->Result<Value,String>{
 pcs_editor_context(raw,width,height,seed)?;
 pcs_editor_receipt_with_revisions(raw,request,width,height,seed,&[])
}
fn pcs_editor_receipt_with_revisions(raw:&str,request:Option<&str>,width:u32,height:u32,seed:u32,revisions:&[rw_texture_engine::pcs::ResolvedPcsRecipeRevision])->Result<Value,String>{
 let (_,instance,reference)=pcs_preview_context(raw,width,height,seed)?;
 match request {
  Some(request)=>{
   let receipt=rw_texture_engine::pcs::prepare_recipe_edit_candidate(raw,request,&instance,&reference,revisions).map_err(|e|e.to_string())?;
   serde_json::to_value(receipt).map_err(|_|invalid())
  },
  None=>{
   rw_texture_engine::pcs::candidate_editor_snapshot_with_revisions(raw,&instance,&reference,revisions).map_err(|e|e.to_string())
  }
 }
}
// Built-in editable library examples. No user files, revision writes or new Host.
#[tauri::command]
pub fn rw_generator_graph_pcs_example(window:tauri::WebviewWindow,id:String)->Result<Value,String>{
 editor(&window)?;pcs_example_source(&id)
}
pub(crate) fn pcs_example_source(id:&str)->Result<Value,String>{
 if let Some(op)=id.strip_prefix("shape:"){return rw_texture_engine::pcs::shape_example(op).map_err(|e|e.to_string());}
 let raw=match id{
  "circleOutline"=>include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/CIRCLE_OUTLINE.json"),
  "rectangleCircle"=>include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/RECTANGLE_CIRCLE.json"),
  "stripeBroadcast"=>include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/STRIPE_BROADCAST.json"),
  "perforatedPanel"=>include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/PERFORATED_PANEL.json"),
  "radialPattern"=>include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/RADIAL_PATTERN.json"),
  "scalarMath"=>include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/SCALAR_MATH.json"),
  "scaledWasher"=>include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/SCALED_WASHER.json"),
  "anglePhase"=>include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/ANGLE_PHASE.json"),
  "brickStagger"=>include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/BRICK_STAGGER.json"),
  "colorSwatch"=>include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/COLOR_SWATCH.json"),
  _=>return Err("PCS_EDITOR_EXAMPLE_UNKNOWN".into()),
 };
 rw_texture_engine::pcs::parse_candidate_json(raw).map_err(|e|e.to_string())
}
#[cfg(test)]
fn pcs_migration_receipt(raw:&str,width:u32,height:u32,seed:u32)->Result<Value,String>{
 if raw.len()>1024*1024{return Err("PT_BUDGET".into());}
 let mut doc=rw_texture_engine::pcs::parse_candidate_json(raw).map_err(|e|e.to_string())?;
 require_current_recipe(&doc)?;rw_texture_engine::parse_recipe(raw).map_err(|e|e.to_string())?;
 // Construct the same bounded instance context, never use the schema projection
 // as the migrated document. The native migration reads the original exact bytes.
 doc["schema"]=json!(rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA);
 let (_,instance,reference)=pcs_preview_context(&doc.to_string(),width,height,seed)?;
 if !doc["dependencies"].as_object().is_some_and(|d|d.is_empty()){return Err("PCS_MIGRATION_DEPENDENCY_PENDING".into());}
 if ["nodes","parameters","outputs"].iter().all(|k|doc[*k].as_array().is_some_and(|a|a.is_empty())) {
  let receipt=rw_texture_engine::pcs::candidate_editor_snapshot(&doc.to_string(),&instance,&reference).map_err(|e|e.to_string())?;
  return Ok(json!({"recipe":doc,"editorView":receipt["editorView"],"effectiveSha256":receipt["effectiveSha256"]}));
 }
 let migrated=rw_texture_engine::pcs::migrate_recipe_candidate(raw,&instance,&reference).map_err(|e|e.to_string())?;
 Ok(json!({"recipe":migrated.recipe,"editorView":migrated.editor_view,"effectiveSha256":migrated.effective_sha256}))
}
#[tauri::command]
pub async fn rw_generator_graph_pcs_edit(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,job_id:String,recipe_json:String,request_json:Option<String>,width:u32,height:u32,seed:u32)->Result<Value,String>{
 editor(&window)?;
 if recipe_json.len()>1024*1024||request_json.as_ref().is_some_and(|r|r.len()>1024*1024){return Err("PT_BUDGET".into());}
 let (doc,_,_)=pcs_preview_context(&recipe_json,width,height,seed)?;
 let mut deps=doc["dependencies"].as_object().ok_or_else(invalid)?.clone();
 if let Some(request)=&request_json{let r=rw_texture_engine::pcs::parse_candidate_json(request).map_err(|e|e.to_string())?;
  if r["command"]["kind"]=="pasteSelection" {
   let source=&r["command"]["sourceRecipe"];
   if source["schema"]!=rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA{return Err(invalid());}
   for pin in source["dependencies"].as_object().ok_or_else(invalid)?.values(){
    if !deps.values().any(|d|d==pin){let mut k=format!("paste_{}",deps.len());while deps.contains_key(&k){k.push('x');}deps.insert(k,pin.clone());}
   }
  }
  if matches!(r["command"]["kind"].as_str(),Some("insertModule"|"repinModule"))||(r["command"]["kind"]=="extractModule"&&r["command"].get("revisionKey").is_some()){let key=r["command"]["revisionKey"].as_str().filter(|k|crate::procedural_texture_production::hex64(k)).ok_or_else(invalid)?;
   let pin=json!({"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{key}"),"acceptedRevision":1}});
   if !deps.values().any(|d|d==&pin){let mut k="pending_module".to_owned();while deps.contains_key(&k){k.push('x');}deps.insert(k,pin);}
  }
 }
 let client=if deps.is_empty(){None}else{Some(session.production_connection()?)};
 let (lease,cancelled)=acquire_job(job_id)?;
 tauri::async_runtime::spawn_blocking(move||{let _lease=lease;
  let cancel=||cancelled.load(Ordering::Relaxed);
  let revisions=crate::texture_composite_host::resolve_pcs_preview_revisions(&deps,client.as_ref(),cancel)?;
  let receipt=pcs_editor_receipt_with_revisions(&recipe_json,request_json.as_deref(),width,height,seed,&revisions)?;
  if cancelled.load(Ordering::Relaxed){return Err("PT_CANCELLED".into());}Ok(receipt)
 }).await.map_err(|_|"RW_TG_WORKER_FAILED")?
}
#[tauri::command]
pub async fn rw_generator_graph_preview(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,job_id:String,recipe_json:String,width:u32,height:u32,seed:u32)->Result<tauri::ipc::Response,String>{
 editor(&window)?;if recipe_json.len()>1024*1024||!(1..=1024).contains(&width)||!(1..=1024).contains(&height){return Err("PT_BUDGET".into());}
 let raw:Value=serde_json::from_str(&recipe_json).map_err(|_|invalid())?;
 require_pcs_authoring_recipe(&raw)?;
 pcs_preview_context(&recipe_json,width,height,seed)?;
 let id=raw["id"].as_str().ok_or_else(invalid)?.to_owned();let outputs=raw["outputs"].as_array().ok_or_else(invalid)?.iter().map(|o|o["id"].clone()).collect::<Vec<_>>();
 let pin=json!({"scope":"SELF","resourceUid":"transient_graph_preview","acceptedRevision":1});
 let resolved:rw_texture_engine::ResourceRef=serde_json::from_value(pin.clone()).map_err(|_|invalid())?;
 let instance=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":seed,"tileSizeMm":raw["tile"]["defaultSizeMm"],"bake":{"width":width,"height":height,"profile":"rw.pt.cpu.preview/1","outputs":outputs}}).to_string()).map_err(|e|e.to_string())?;
 let deps=raw["dependencies"].as_object().ok_or_else(invalid)?.clone();
 if deps.len()>64{return Err("PT_BUDGET".into());}
 let client=if deps.is_empty(){None}else{Some(session.production_connection()?)};
 let (lease,cancelled)=acquire_job(job_id)?;
 let bytes=tauri::async_runtime::spawn_blocking(move||{let _lease=lease;
  let start=std::time::Instant::now();let cancel=||cancelled.load(Ordering::Relaxed);
  let revisions=crate::texture_composite_host::resolve_pcs_preview_revisions(&deps,client.as_ref(),cancel)?;let source_ms=start.elapsed().as_millis();
  let plan=pcs_preview_plan_with_revisions(&recipe_json,&instance,&resolved,&revisions)?;let plan_ms=start.elapsed().as_millis()-source_ms;
  if cancel(){return Err("PT_CANCELLED".into());}let cache_start=std::time::Instant::now();
  let mut cache=FIELD_CACHE.get_or_init(||std::sync::Mutex::new(rw_texture_engine::FieldCache::new(64*1024*1024))).lock().map_err(|_|"RW_TG_CACHE_LOCK")?;
  let cache_wait_ms=cache_start.elapsed().as_millis();if cancel(){return Err("PT_CANCELLED".into());}
  let (hits,misses)=(cache.hits,cache.misses);let eval_start=std::time::Instant::now();let draft=rw_texture_engine::generate_encoded_cached(&plan,rw_texture_engine::ClippingPolicy::AllowReported,&mut cache,cancel).map_err(|e|e.to_string())?;let eval_encode_ms=eval_start.elapsed().as_millis();let (cache_hits,cache_misses,cache_bytes)=(cache.hits-hits,cache.misses-misses,cache.bytes());drop(cache);if cancel(){return Err("PT_CANCELLED".into());}let pack_start=std::time::Instant::now();let bytes=pack_draft_with_distance_quality(&id,draft,Some(plan.distance_quality()))?;if cancel(){return Err("PT_CANCELLED".into());}eprintln!("RW_TG_PREVIEW {}x{} steps={} source_ms={} plan_ms={} cache_wait_ms={} eval_encode_ms={} pack_ms={} total_worker_ms={} cache_hits={} cache_misses={} cache_bytes={}",width,height,plan.step_count(),source_ms,plan_ms,cache_wait_ms,eval_encode_ms,pack_start.elapsed().as_millis(),start.elapsed().as_millis(),cache_hits,cache_misses,cache_bytes);Ok::<Vec<u8>,String>(bytes)}).await.map_err(|_|"RW_TG_WORKER_FAILED")??;
 Ok(tauri::ipc::Response::new(bytes))
}

/// Shared exact image resolution for Preview and Production. No writes, no DDS fallback.
pub(crate) fn resolve_images(deps:serde_json::Map<String,Value>,mut fetch:impl FnMut(&str)->Result<Vec<u8>,String>,cancel:impl Fn()->bool+Copy)->Result<BTreeMap<String,rw_texture_engine::ResolvedImage>,String>{
 let mut images=BTreeMap::new();let mut retained=0u64;
  for (dep,value) in deps {if cancel(){return Err("PT_CANCELLED".into());}let (key,out)=image_locator(&value).ok_or_else(invalid)?;
   // Only hold Pilot connection while reading and verifying the immutable source.
   let bytes=fetch(key)?;
   let (m,base)=crate::procedural_texture_production::read_bundle(&bytes,key)?;
   let e=m["outputs"].as_array().and_then(|a|a.iter().find(|e|e["id"]==out)).ok_or("PT_OUTPUT_MISSING")?;
   let semantic=match e["semantic"].as_str(){Some("baseColor"|"emissionColor"|"color"|"colorAlpha"|"importColor")=>"COLOR",Some("normalTS")=>"NORMAL",Some("importData") if m["importInput"]=="geometry_normal"=>"NORMAL",_=>"DATA"};
   let off=e["offset"].as_u64().ok_or_else(invalid)? as usize;let len=e["length"].as_u64().ok_or_else(invalid)? as usize;let png=bytes.get(base+off..base+off+len).ok_or_else(invalid)?;
   let estimate=m["width"].as_u64().ok_or_else(invalid)?*m["height"].as_u64().ok_or_else(invalid)?*8;
   if retained+estimate>256*1024*1024{return Err("PT_BUDGET: decoded source budget".into());}
   let pin=serde_json::from_value(value["ref"].clone()).map_err(|_|invalid())?;
   let operations:Vec<rw_texture_engine::ImageOperation>=match value.get("imageOperations"){None=>Vec::new(),Some(v)=>serde_json::from_value(v.clone()).map_err(|_|invalid())?};
   if operations.len()>rw_texture_engine::MAX_IMAGE_OPERATIONS{return Err("PT_BUDGET: source operation count".into());}
   // Reserve for potentially growing preparation; temporary raster buffers are not cached.
   if !operations.is_empty()&&retained+128*1024*1024>256*1024*1024{return Err("PT_BUDGET: source preparation budget".into());}
   let image=rw_texture_engine::ResolvedImage::decode_prepared(pin,png,semantic,&operations,cancel).map_err(|e|e.to_string())?;retained+=image.memory_bytes();if retained>256*1024*1024{return Err("PT_BUDGET: decoded source budget".into());}images.insert(dep,image);
  }
 Ok(images)
}
/// A baked bundle preserves source pins even after its authoring draft is changed/deleted.
fn bundle_dependencies(m:&Value)->Result<Vec<(String,String)>,String>{
 if !m["recipeId"].as_str().is_some_and(is_graph_id){return Ok(Vec::new());}
 let raw:Value=serde_json::from_str(m["recipeSource"].as_str().ok_or_else(invalid)?).map_err(|_|invalid())?;
 if raw["id"]!=m["recipeId"]{return Err(invalid());}
 crate::texture_composite_host::bundle_image_dependencies(m,&raw)
}
pub(crate) fn bundle_uses_source(m:&Value,key:&str)->Result<bool,String>{Ok(bundle_dependencies(m)?.iter().any(|(k,_)|k==key))}
pub(crate) fn verify_bundle_dependencies(p:&mut PilotClient,m:&Value)->Result<(),String>{
 if m["recipeId"].as_str().is_some_and(is_graph_id){let raw:Value=serde_json::from_str(m["recipeSource"].as_str().ok_or_else(invalid)?).map_err(|_|invalid())?;crate::texture_composite_host::verify_composite_snapshot(p,m,&raw)?;}
 for (key,out) in bundle_dependencies(m)?{let bytes=crate::material_texture_storage::fetch(p,&key)?;let (source,_)=crate::procedural_texture_production::read_bundle(&bytes,&key)?;if !source["outputs"].as_array().is_some_and(|a|a.iter().any(|o|o["id"]==out)){return Err("PT_OUTPUT_MISSING".into());}}
 Ok(())
}
/// Full graph admission: unlike branch Preview, every declared node and output
/// is validated. The exact Recipe snapshot is embedded in the immutable set.
#[tauri::command]
pub async fn rw_generator_graph_bake(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,job_id:String,draft:Value,gpu_profile:Option<String>)->Result<Value,String>{
 editor(&window)?;if serde_json::to_vec(&draft).map_err(|_|invalid())?.len()>1024*1024{return Err(invalid());}
 require_pcs_authoring_recipe(&draft["recipe"])?;let mut raw=draft["recipe"].clone();let name=raw["presentation"]["name"].as_str().ok_or_else(invalid)?.trim().to_owned();
 raw.as_object_mut().ok_or_else(invalid)?.remove("presentation");
 let recipe_json=serde_json::to_string(&raw).map_err(|_|invalid())?;
 let outputs=raw["outputs"].as_array().ok_or_else(invalid)?.iter().map(|o|o["id"].clone()).collect::<Vec<_>>();
 // The content-derived pin is local snapshot identity, not a Pilot ResourceUID.
 let digest=hash(recipe_json.as_bytes());let pin=json!({"scope":"SELF","resourceUid":format!("workspace_recipe_{}",&digest[7..]),"acceptedRevision":1});
 let resolved:rw_texture_engine::ResourceRef=serde_json::from_value(pin.clone()).map_err(|_|invalid())?;
 let instance=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":draft["settings"]["seed"],"tileSizeMm":raw["tile"]["defaultSizeMm"],"bake":{"width":draft["settings"]["width"],"height":draft["settings"]["height"],"profile":"rw.pt.cpu.production/1","outputs":outputs}}).to_string()).map_err(|e|e.to_string())?;
 let deps=raw["dependencies"].as_object().ok_or_else(invalid)?.clone();let client=session.production_connection()?;let (lease,cancelled)=acquire_job(job_id.clone())?;
 tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let cancel=||cancelled.load(Ordering::Relaxed);
  crate::procedural_texture_production::ensure_stage_empty()?;
  let (id,profile)={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;(validate_draft_for_project(p,&draft)?,crate::material_texture_storage::choose_profile(p,gpu_profile.as_deref())?)};
  let inputs=crate::texture_composite_host::resolve_pcs_inputs(&deps,Some(&client),cancel)?;
  let plan=inputs.prepare_pcs(&recipe_json,&instance,&resolved)?;
  let encoded=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::Reject,cancel).map_err(|e|e.to_string())?;
  rw_texture_engine::validate_generated_payload(&plan,&encoded).map_err(|e|e.to_string())?;
  crate::procedural_texture_production::stage_graph(encoded,inputs.snapshot(json!({"recipeId":id,"recipeSource":recipe_json,"overrides":{},"seed":draft["settings"]["seed"],"tileSizeMm":raw["tile"]["defaultSizeMm"]})),job_id,name,crate::material_workspace_compiled::profile_label(profile)?,cancel)
 }).await.map_err(|_|"RW_TG_WORKER_FAILED")?
}

/// SAL-C: full unsaved graph PBR preview. No authoring save, publication or staging.
/// Exact dependencies are admitted before disk cache access, as for published recipes.
#[cfg(all(windows,feature="native-composition-wry"))]
/// Transient PBR source only; this is not an internal revision or persisted format.
pub(crate) enum GraphPbrSource {
 Uniform([Option<rw_material_system::material_ir::Constant>;6]),
 Bundle(Vec<u8>),
}
/// Same semantic admission as the existing Texture Set path. Do not infer a
/// material slot from a node name or from a flat sampled image. Mixed PBR
/// outputs deliberately retain the old texture route as a complete set.
#[cfg(any(test,all(windows,feature="native-composition-wry")))]
fn uniform_pbr_outputs(raw:&Value,plan:&rw_texture_engine::Plan)->Result<Option<[Option<rw_material_system::material_ir::Constant>;6]>,String>{
 use rw_material_system::material_ir::generator_material_constant;
 let (slots,_)=crate::material_workspace_texture::set_slots_manifest(&json!({"schema":"rw.pt.productionBundle/0.1","outputs":raw["outputs"]}))?;
 // Keep complete-set preview admission. The shared material classifier is also
 // used by the ordinary Composition compiler, independently of this consumer.
 for row in raw["outputs"].as_array().ok_or("PT_BUNDLE_INVALID")?{
  let id=row["id"].as_str().ok_or("PT_BUNDLE_INVALID")?;
  if generator_material_constant(plan,id).is_none(){return Ok(None);}
 }
 let mut result=[None;6];
 for (id,slot,_) in slots {
  let (index,expected)=match slot.as_str(){"base_color"=>(0,"F.color3"),"base_metalness"=>(1,"F.float"),"specular_roughness"=>(2,"F.float"),"coat_weight"=>(3,"F.float"),"geometry_normal"=>(4,"F.normalTS"),"emission_color"=>(5,"F.color3"),_=>return Ok(None)};
  let (_,_,ty)=plan.selected_output(&id).ok_or("PT_OUTPUT_MISSING")?;
  if ty!=expected{return Err("PT_OUTPUT_TYPE_MISMATCH".into());}
  result[index]=generator_material_constant(plan,&id);
 }
 Ok(Some(result))
}
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn transient_graph_bundle(client:&std::sync::Arc<std::sync::Mutex<Option<PilotClient>>>,source:&str,q:&rw_texture_engine::BuiltinPreviewRequest,cache_dir:Option<&std::path::Path>,allow_uniform:bool)->Result<GraphPbrSource,String>{
 if source.len()>1024*1024||!(1..=1024).contains(&q.width)||!(1..=1024).contains(&q.height)||!q.overrides.is_empty()||!is_graph_id(&q.recipe_id){return Err("PT_PREVIEW_BUDGET".into());}
 let raw:Value=serde_json::from_str(source).map_err(|_|invalid())?;
 require_pcs_authoring_recipe(&raw)?;rw_texture_engine::pcs::parse_candidate_json(source).map_err(|e|e.to_string())?;
 if raw["id"].as_str()!=Some(q.recipe_id.as_str())||raw.get("presentation").is_some()||!raw["tile"]["defaultSizeMm"].as_array().is_some_and(|a|a.len()==2&&a.iter().zip(q.tile_size_mm).all(|(v,n)|v.as_f64()==Some(n))){return Err(invalid());}
 let source=raw.to_string();let digest=hash(source.as_bytes());let key=&digest[7..];
 let (_lease,cancelled)=acquire_job("pbr-authoring-graph-preview".into()).map_err(|e|if e=="PT_BUSY"{"RW08_MP_SCHEDULER_DEFERRED".into()}else{e})?;
 let cancel=||cancelled.load(Ordering::Relaxed);
 let scope={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;format!("project:{}",p.session().workspace.uid)};
 let r=json!({"recipe":raw});let deps=crate::texture_recipe_catalog::deps(&r)?;if deps.len()>64{return Err("PT_BUDGET".into());}
 let inputs=crate::texture_composite_host::resolve_pcs_inputs(&deps,Some(client),cancel)?;
 crate::texture_recipe_catalog::make_plan(&r,key,q,true,false,&inputs)?;
 let plan=crate::texture_recipe_catalog::make_plan(&r,key,q,true,true,&inputs)?;
 if allow_uniform {
  if let Some(values)=uniform_pbr_outputs(&r["recipe"],&plan)?{if cancel(){return Err("PT_CANCELLED".into());}return Ok(GraphPbrSource::Uniform(values));}
 }
 crate::preview_disk_cache::get_or_build(cache_dir,crate::preview_disk_cache::Kind::Pbr,&scope,key,&plan,&cancel,|b|crate::preview_disk_cache::valid_bundle(b,q,&plan,&source),||{
  let encoded=rw_texture_engine::evaluate_admitted_source(&plan,&cancel).map_err(|e|e.to_string())?;
  if cancel(){return Err("PT_CANCELLED".into());}
  crate::procedural_texture_production::pack_transient_graph(encoded,inputs.snapshot(json!({"recipeId":q.recipe_id,"recipeSource":source.clone(),"overrides":q.overrides,"seed":q.seed,"tileSizeMm":q.tile_size_mm})))
 }).map(GraphPbrSource::Bundle)
}

#[cfg(test)]
mod tests{
 use super::*;
 const PCS_OUTLINE:&str=include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/CIRCLE_OUTLINE.json");
 #[test]fn pcs_generator_editor_uniform_pbr_admits_only_proven_complete_sets(){
  use rw_material_system::material_ir::Constant;
  let mut doc:Value=serde_json::from_str(include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/COLOR_SWATCH.json")).unwrap();
  doc["outputs"][0]["semantic"]=json!("baseColor");doc["outputs"][0]["source"]["port"]=json!("out");
  doc["nodes"].as_array_mut().unwrap().push(json!({"id":"rough","op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.35}}}}}));
  doc["outputs"].as_array_mut().unwrap().push(json!({"id":"roughness","semantic":"roughness","encoding":"data8.r","source":{"node":"rough","port":"out"}}));
  for semantic in ["metalness","coat"]{doc["outputs"].as_array_mut().unwrap().push(json!({"id":semantic,"semantic":semantic,"encoding":"data8.r","source":{"node":"rough","port":"out"}}));}
  doc["outputs"].as_array_mut().unwrap().push(json!({"id":"emit","semantic":"emissionColor","encoding":"srgb8.rgb","source":{"node":"color","port":"out"}}));
  let plan=pcs_editor_plan(&doc.to_string(),64,64,0).unwrap();
  let result=uniform_pbr_outputs(&doc,&plan).unwrap().unwrap();
  assert_eq!(result,[Some(Constant::Color([0.18,0.4,0.7])),Some(Constant::Float(0.35)),Some(Constant::Float(0.35)),Some(Constant::Float(0.35)),None,Some(Constant::Color([0.18,0.4,0.7]))]);
  let other=pcs_editor_plan(&doc.to_string(),512,512,0).unwrap();assert_eq!(uniform_pbr_outputs(&doc,&other).unwrap().unwrap(),result);
  let mut ambiguous=doc.clone();ambiguous["outputs"].as_array_mut().unwrap().push(json!({"id":"second","semantic":"baseColor","encoding":"srgb8.rgb","source":{"node":"color","port":"field"}}));
  let plan=pcs_editor_plan(&ambiguous.to_string(),64,64,0).unwrap();assert!(uniform_pbr_outputs(&ambiguous,&plan).is_err());
  let mut mixed:Value=serde_json::from_str(PCS_OUTLINE).unwrap();
  mixed["nodes"].as_array_mut().unwrap().push(doc["nodes"][0].clone());mixed["outputs"].as_array_mut().unwrap().push(json!({"id":"base","semantic":"baseColor","encoding":"srgb8.rgb","source":{"node":"color","port":"field"}}));
  let plan=pcs_editor_plan(&mixed.to_string(),64,64,0).unwrap();assert!(uniform_pbr_outputs(&mixed,&plan).unwrap().is_none());
 }

 #[test]fn pcs_generator_editor_production_bundle_roundtrip_and_exact_plan(){
  for raw in [PCS_OUTLINE,include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/COLOR_SWATCH.json")]{
   let mut recipe:Value=serde_json::from_str(raw).unwrap();let id=format!("graph_{}","b".repeat(32));recipe["id"]=json!(id);recipe.as_object_mut().unwrap().remove("presentation");
   let source=recipe.to_string();let record=json!({"schema":"rw.texture.recipeRevision/1","name":"PCS exact fixture","recipe":recipe});
   let key=crate::texture_recipe_catalog::record_key(&record).unwrap();let q=rw_texture_engine::BuiltinPreviewRequest{recipe_id:format!("custom_{key}"),overrides:Default::default(),seed:0,tile_size_mm:serde_json::from_value(recipe["tile"]["defaultSizeMm"].clone()).unwrap(),width:64,height:64,output:recipe["outputs"][0]["id"].as_str().unwrap().into()};
   let inputs=crate::texture_composite_host::HostInputs::empty();
   let plan=crate::texture_recipe_catalog::make_plan(&record,&key,&q,true,true,&inputs).unwrap();
   assert!(crate::texture_recipe_catalog::make_plan(&record,&"f".repeat(64),&q,true,true,&inputs).is_err());
   let encoded=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::Reject,||false).unwrap();
   rw_texture_engine::validate_generated_payload(&plan,&encoded).unwrap();
   let bytes=crate::procedural_texture_production::pack_transient_graph(encoded,json!({"recipeId":id,"recipeSource":source,"overrides":{},"seed":0,"tileSizeMm":q.tile_size_mm})).unwrap();
   let content=hash(&bytes);let (manifest,base)=crate::procedural_texture_production::read_bundle(&bytes,&content[7..]).unwrap();
   assert_eq!(manifest["recipeSource"],source);assert_eq!(&bytes[base..base+8],&[137,80,78,71,13,10,26,10]);
   let mut bad=manifest.clone();bad["recipeRevisionKey"]=json!(key);let header=serde_json::to_vec(&bad).unwrap();let mut altered=(header.len() as u32).to_le_bytes().to_vec();altered.extend_from_slice(&header);altered.extend_from_slice(&bytes[base..]);let digest=hash(&altered);
   assert!(crate::procedural_texture_production::read_bundle(&altered,&digest[7..]).is_err());
   let mut no_output=record.clone();no_output["recipe"]["outputs"]=json!([]);let new_key=crate::texture_recipe_catalog::record_key(&no_output).unwrap();assert!(crate::texture_recipe_catalog::make_plan(&no_output,&new_key,&q,true,true,&inputs).is_err());
  }
 }
 #[test]fn pcs_generator_editor_draft_save_boundary_and_empty_migration(){
  let id=format!("graph_{}","a".repeat(32));
  let legacy=json!({"schema":rw_texture_engine::AUTHORING_SCHEMA,"domain":"texture2d","id":id,"tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"nodes":[],"outputs":[],"dependencies":{},"presentation":{"name":"New","nodePositions":{},"nodeLabels":{}}});
  let migrated=pcs_migration_receipt(&legacy.to_string(),64,64,0).unwrap();
  let raw=migrated["recipe"].to_string();assert!(pcs_editor_receipt(&raw,None,64,64,0).is_ok());assert!(pcs_editor_plan(&raw,64,64,0).is_err());
  let draft=json!({"schema":"rw.generator.graphDraft/1","authoring":{"role":"GENERATOR","archived":false},"recipe":migrated["recipe"],"settings":{"width":64,"height":64,"seed":0},"outputPositions":{},"autoOutputs":{}});
  assert_eq!(validate_pcs_graph_draft(&draft).unwrap(),id);assert!(require_authoring_recipe(&draft).is_err());
  let reopened:Value=serde_json::from_str(&draft.to_string()).unwrap();assert_eq!(validate_pcs_graph_draft(&reopened).unwrap(),id);
  let mut bad=draft.clone();bad["pcsEditorView"]=migrated["editorView"].clone();assert!(validate_pcs_graph_draft(&bad).is_err());
  let mut bad=draft.clone();bad["outputPositions"]["nonexistent"]=json!([0,0]);assert!(validate_pcs_graph_draft(&bad).is_err());
  let mut module=draft.clone();module["authoring"]["role"]=json!("MODULE");assert_eq!(validate_pcs_graph_draft(&module).unwrap(),id);
 }
 #[test]fn pcs_generator_editor_s190_boundary_draft_roundtrip(){
  let id="graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
  let raw=json!({"schema":"rw.texture.recipe/0.4","domain":"texture2d","id":id,"tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":[
   {"id":"number","op":"control.number@1","valueDescriptor":{"default":0.25,"min":0.1,"max":0.6},"inputs":{"value":{"control":{"local":{"kind":"default"}}}}},
   {"id":"fallback","op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.5}}}}},
   {"id":"absolute","op":"math.abs@1","inputs":{"x":{"node":"number","port":"field"}},"fieldFallbacks":{"x":[{"node":"fallback","port":"field"}]}}],
   "compositeUniformExports":[{"id":"amount","type":"U.float","quantity":"scalar","default":0.25,"min":0.1,"max":0.6,"source":{"kind":"input","nodeId":"number","portId":"value"}}],
   "outputs":[{"id":"result","semantic":"data","encoding":"data8.r","source":{"node":"absolute","port":"out"}}],"presentation":{"name":"Boundary lifecycle","nodePositions":{},"nodeLabels":{}}});
  let before=pcs_editor_receipt_with_revisions(&raw.to_string(),None,64,64,0,&[]).unwrap();
  let draft=json!({"schema":"rw.generator.graphDraft/1","authoring":{"role":"MODULE","archived":false},"recipe":raw,"settings":{"width":64,"height":64,"seed":0},"outputPositions":{},"autoOutputs":{}});
  assert_eq!(validate_pcs_graph_draft(&draft).unwrap(),id);
  let reopened:Value=serde_json::from_slice(&serde_json::to_vec(&draft).unwrap()).unwrap();assert_eq!(reopened,draft);assert_eq!(validate_pcs_graph_draft(&reopened).unwrap(),id);
  let r=reopened["recipe"].to_string();let after=pcs_editor_receipt_with_revisions(&r,None,64,64,0,&[]).unwrap();assert_eq!(before["documentSha256"],after["documentSha256"]);assert_eq!(before["effectiveSha256"],after["effectiveSha256"]);assert_eq!(before["editorView"],after["editorView"]);
  let command=json!({"expectedDocumentSha256":after["documentSha256"],"command":{"kind":"disconnectSpatial","nodeId":"absolute","portId":"x"}}).to_string();
  let changed=pcs_editor_receipt_with_revisions(&r,Some(&command),64,64,0,&[]).unwrap();let next:Value=serde_json::from_str(changed["documentJson"].as_str().unwrap()).unwrap();
  assert_eq!(next["nodes"][2]["inputs"]["x"]["node"],"fallback");assert!(next["nodes"][2].get("fieldFallbacks").is_none());assert_eq!(next["compositeUniformExports"],draft["recipe"]["compositeUniformExports"]);
  assert_ne!(before["effectiveSha256"],changed["effectiveAfterSha256"]);
  let mut bad=draft.clone();bad["recipe"]["compositeUniformExports"][0]["max"]=json!(0.7);assert!(validate_pcs_graph_draft(&bad).is_err());
  let mut bad=draft.clone();bad["recipe"]["nodes"][2]["fieldFallbacks"]["x"][0]["node"]=json!("missing");assert!(validate_pcs_graph_draft(&bad).is_err());
 }
 #[test]fn pcs_generator_editor_annotations_and_typed_routes_roundtrip(){
  let id=format!("graph_{}","e".repeat(32));let mut raw:Value=serde_json::from_str(PCS_OUTLINE).unwrap();raw["id"]=json!(id);raw["presentation"]=json!({"name":"Outline","nodePositions":{},"nodeLabels":{}});
  let before=pcs_editor_receipt(&raw.to_string(),None,64,64,0).unwrap();
  let draft=json!({"schema":"rw.generator.graphDraft/1","authoring":{"role":"GENERATOR","archived":false},"recipe":raw,"settings":{"width":64,"height":64,"seed":0},"outputPositions":{"result":[600,0]},"autoOutputs":{},"graphAnnotations":[{"id":format!("note_{}","a".repeat(32)),"kind":"frame","text":"Surface","x":0,"y":0,"w":300,"h":180}],"graphRoutes":[{"target":"inner","port":"radiusMm","source":"radius","sourcePort":"out","x":100,"y":20},{"target":"ring","port":"a","source":"outer","sourcePort":"shape","x":200,"y":30},{"target":"result","port":"source","source":"ring","sourcePort":"shape","x":400,"y":30}]});
  assert_eq!(validate_pcs_graph_draft(&draft).unwrap(),id);let reopened:Value=serde_json::from_str(&draft.to_string()).unwrap();assert_eq!(reopened,draft);assert_eq!(validate_pcs_graph_draft(&reopened).unwrap(),id);
  let after=pcs_editor_receipt(&reopened["recipe"].to_string(),None,64,64,0).unwrap();assert_eq!(before["documentSha256"],after["documentSha256"]);assert_eq!(before["effectiveSha256"],after["effectiveSha256"]);
  for (key,index,field,value) in [("graphRoutes",0,"source",json!("outerRadius")),("graphRoutes",1,"sourcePort",json!("missing")),("graphRoutes",2,"x",json!(1000001)),("graphAnnotations",0,"w",json!(1))]{let mut bad=draft.clone();bad[key][index][field]=value;assert!(validate_pcs_graph_draft(&bad).is_err());}
  let mut bad=draft.clone();let duplicate=bad["graphRoutes"][0].clone();bad["graphRoutes"].as_array_mut().unwrap().push(duplicate);assert!(validate_pcs_graph_draft(&bad).is_err());
  let mut bad=draft.clone();bad["recipe"]["nodes"][2]["inputs"]["radiusMm"]["control"].as_object_mut().unwrap().remove("source");assert!(validate_pcs_graph_draft(&bad).is_err());
 }
 #[test]fn pcs_generator_editor_ordinary_new_and_context_readmission(){
  let id=format!("graph_{}","e".repeat(32));
  let mut raw=json!({"schema":"rw.texture.recipe/0.4","domain":"texture2d","id":id,"tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":[],"outputs":[],"presentation":{"name":"Untitled Graph","nodePositions":{},"nodeLabels":{}}});
  let before=pcs_editor_receipt(&raw.to_string(),None,512,512,0).unwrap();
  assert_eq!(before["editorView"]["controls"],json!([]));assert_eq!(before["editorView"]["outputs"],json!([]));
  assert!(before["editorView"]["spatialOperators"].as_array().unwrap().contains(&json!("shape2.circle@1")));
  raw["tile"]["defaultSizeMm"]=json!([200,150]);raw["tile"]["boundary"]=json!("wrap");
  let after=pcs_editor_receipt(&raw.to_string(),None,256,128,42).unwrap();
  assert_ne!(before["documentSha256"],after["documentSha256"]);assert_ne!(before["effectiveSha256"],after["effectiveSha256"]);
  let draft=json!({"schema":"rw.generator.graphDraft/1","authoring":{"role":"GENERATOR","archived":false,"folder":"Examples"},"recipe":raw,"settings":{"width":256,"height":128,"seed":42},"outputPositions":{},"autoOutputs":{}});
  assert_eq!(validate_pcs_graph_draft(&draft).unwrap(),id);assert!(pcs_editor_plan(&draft["recipe"].to_string(),256,128,42).is_err());
  assert!(pcs_editor_receipt(&draft["recipe"].to_string(),None,1025,128,42).is_err());
  let mut invalid=draft["recipe"].clone();invalid["tile"]["boundary"]=json!("invalid");assert!(pcs_editor_receipt(&invalid.to_string(),None,256,128,42).is_err());
 }
 #[test]fn pcs_generator_editor_incomplete_spatial_draft_roundtrip(){
  let id=format!("graph_{}","d".repeat(32));
  let raw=json!({"schema":"rw.texture.recipe/0.4","domain":"texture2d","id":id,"tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":[{"id":"cut","op":"shape2.difference@1","inputs":{}}],"outputs":[{"id":"result","semantic":"mask","encoding":"data8.r","source":{"node":"cut","port":"shape","conversion":{"policy":"shapeMask@1"}}}],"presentation":{"name":"Incomplete","nodePositions":{"cut":[0,0]},"nodeLabels":{}}});
  let admitted=pcs_editor_receipt(&raw.to_string(),None,64,64,0).unwrap();
  assert_eq!(admitted["editorView"]["missingSpatialInputs"].as_array().unwrap().len(),2);
  let draft=json!({"schema":"rw.generator.graphDraft/1","authoring":{"role":"GENERATOR","archived":false},"recipe":raw,"settings":{"width":64,"height":64,"seed":0},"outputPositions":{"result":[200,0]},"autoOutputs":{}});
  let reopened:Value=serde_json::from_str(&draft.to_string()).unwrap();assert_eq!(validate_pcs_graph_draft(&reopened).unwrap(),id);
  assert!(pcs_editor_plan(&reopened["recipe"].to_string(),64,64,0).is_err());
  let mut bare=reopened["recipe"].clone();bare.as_object_mut().unwrap().remove("presentation");
  let (_,instance,reference)=pcs_editor_context(&bare.to_string(),64,64,0).unwrap();
  assert!(prepare_pcs_execution(&bare.to_string(),&instance,&reference).is_err());
 }
 #[test]fn pcs_generator_editor_migrates_ordinary_stripe_and_edits_enum(){
  let raw=include_str!("../../engine/rw_texture_engine/resources/artist_examples/E01.json");
  let migrated=pcs_migration_receipt(raw,64,64,0).unwrap();
  let document=migrated["recipe"].to_string();let before=pcs_editor_receipt(&document,None,64,64,0).unwrap();
  assert_eq!(migrated["effectiveSha256"],before["effectiveSha256"]);
  let row=&before["editorView"]["enumControls"][0];assert_eq!(row["portId"],"axis");assert_eq!(row["effective"],"u");
  let request=json!({"expectedDocumentSha256":before["documentSha256"],"command":{"kind":"setLocal","nodeId":"stripe","portId":"axis","local":{"kind":"literal","value":"v"}}}).to_string();
  let receipt=pcs_editor_receipt(&document,Some(&request),64,64,0).unwrap();
  assert_ne!(receipt["effectiveAfterSha256"],before["effectiveSha256"]);
  assert_eq!(receipt["editorView"]["enumControls"][0]["effective"],"v");
 }
 #[test]fn pcs_generator_editor_preview_and_receipt_use_native_plan(){
  let before=pcs_editor_receipt(PCS_OUTLINE,None,64,64,0).unwrap();
  assert_eq!(before["editorView"]["schema"],"rw.pcs.editorView/1");
  let controls=before["editorView"]["controls"].as_array().unwrap();
  let radius=controls.iter().find(|r|r["nodeId"]=="inner"&&r["portId"]=="radiusMm").unwrap();
  assert_eq!(radius["effective"].as_f64(),Some(20.));
  assert_eq!(radius["quantity"],"Length");
  assert!(controls.iter().all(|r|r["portId"]!="pcs.internal.result"));
  let request=json!({"expectedDocumentSha256":before["documentSha256"],"command":{"kind":"setParameterDefault","paramId":"mainRadius","value":30}}).to_string();
  let receipt=pcs_editor_receipt(PCS_OUTLINE,Some(&request),64,64,0).unwrap();
  assert_eq!(receipt["beforeSha256"],before["documentSha256"]);
  assert_ne!(receipt["effectiveAfterSha256"],receipt["effectiveBeforeSha256"]);
  let after=receipt["documentJson"].as_str().unwrap();
  let admitted=pcs_editor_receipt(after,None,64,64,0).unwrap();
  assert_eq!(admitted["documentSha256"],receipt["afterSha256"]);
  assert_eq!(admitted["effectiveSha256"],receipt["effectiveAfterSha256"]);
  assert_eq!(admitted["editorView"],receipt["editorView"]);
  assert_eq!(receipt["editorView"]["controls"].as_array().unwrap().iter().find(|r|r["nodeId"]=="inner"&&r["portId"]=="radiusMm").unwrap()["effective"].as_f64(),Some(30.));
  let render=|raw:&str|{let plan=pcs_editor_plan(raw,64,64,0).unwrap();
   let encoded=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::AllowReported,||false).unwrap();
   pack_draft_with_distance_quality("pcs_outline",encoded,Some(plan.distance_quality())).unwrap()};
  let a=render(PCS_OUTLINE);let b=render(after);
  let png=|bytes:&[u8]|{let header=u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;bytes[4+header..].to_vec()};
  assert_eq!(&png(&a)[..8],&[137,80,78,71,13,10,26,10]);assert_ne!(png(&a),png(&b));
  assert!(pcs_editor_receipt(after,Some(&request),64,64,0).unwrap_err().contains("PCS_EDIT_STALE"));
 }
 #[test]fn pcs_generator_editor_dual_shape_lesson_preview_transport(){
  let policy=rw_texture_engine::policy_projection();
  for op in policy["dualShapes"].as_array().unwrap(){
   let doc=rw_texture_engine::pcs::shape_example(op.as_str().unwrap()).unwrap();
   let raw=doc.to_string();let id=doc["id"].as_str().unwrap();
   let plan=pcs_editor_plan(&raw,512,512,0).unwrap_or_else(|e|panic!("{id}: {e}"));
   let encoded=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::AllowReported,||false).unwrap();
   let bytes=pack_draft_with_distance_quality(id,encoded,Some(plan.distance_quality())).unwrap();
   let n=u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
   let h:Value=serde_json::from_slice(&bytes[4..4+n]).unwrap();
   assert_eq!(h["recipeId"],doc["id"]);assert_eq!(h["outputs"][0]["semantic"],"mask");
   assert_eq!(&bytes[4+n..12+n],&[137,80,78,71,13,10,26,10]);
  }
 }
 #[test]fn pcs_generator_editor_all_examples_512_preview_transport(){
  for raw in [
   include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/CIRCLE_OUTLINE.json"),
   include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/RECTANGLE_CIRCLE.json"),
   include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/STRIPE_BROADCAST.json"),
   include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/PERFORATED_PANEL.json"),
   include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/RADIAL_PATTERN.json"),
   include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/SCALAR_MATH.json"),
   include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/SCALED_WASHER.json"),
   include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/ANGLE_PHASE.json"),
   include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/BRICK_STAGGER.json"),
   include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/COLOR_SWATCH.json"),
  ]{
   let doc:Value=serde_json::from_str(raw).unwrap();let id=doc["id"].as_str().unwrap();
   let plan=pcs_editor_plan(raw,512,512,0).unwrap_or_else(|e|panic!("{id}: {e}"));
   let encoded=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::AllowReported,||false).unwrap();
   let bytes=pack_draft_with_distance_quality(id,encoded,Some(plan.distance_quality())).unwrap();
   let n=u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
   let h:Value=serde_json::from_slice(&bytes[4..4+n]).unwrap();
   assert_eq!(h["recipeId"],doc["id"]);assert_eq!(h["width"],512);assert_eq!(h["height"],512);
   for key in ["id","semantic","encoding"]{assert_eq!(h["outputs"][0][key],doc["outputs"][0][key],"{id}");}
   assert_eq!(h["outputs"][0]["length"].as_u64().unwrap() as usize,bytes.len()-4-n);
   assert_eq!(&bytes[4+n..12+n],&[137,80,78,71,13,10,26,10]);
  }
 }
 #[test]fn pcs_generator_editor_exact_preview_closure(){
  use crate::texture_composite_host::collect_pcs_revisions;
  fn record(mut recipe:Value,id:char)->(String,Value){
   recipe["id"]=json!(format!("graph_{}",id.to_string().repeat(32)));recipe.as_object_mut().unwrap().remove("presentation");
   let record=json!({"schema":"rw.texture.recipeRevision/1","name":"Exact preview fixture","recipe":recipe});
   (crate::texture_recipe_catalog::record_key(&record).unwrap(),record)
  }
  fn wrapper(key:&str)->Value{json!({"schema":"rw.texture.recipe/0.4","domain":"texture2d","id":"wrapper","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},
   "parameters":[{"id":"mainRadius","type":"U.float","quantity":"length","unit":"mm","visibility":"public","default":20,"min":0}],
   "dependencies":{"child":{"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{key}"),"acceptedRevision":1}}},
   "nodes":[{"id":"nested","op":"recipe.call@1","inputs":{"recipe":{"dependency":"child"},"p.mainRadius":{"control":{"local":{"kind":"literal","value":15},"source":{"kind":"param","paramId":"mainRadius"}}}}}],
   "outputs":[{"id":"result","semantic":"mask","encoding":"data16.r","source":{"node":"nested","port":"result"}}]})}
  let (leaf_key,leaf)=record(serde_json::from_str(PCS_OUTLINE).unwrap(),'a');
  let (middle_key,middle)=record(wrapper(&leaf_key),'b');
  let root=wrapper(&middle_key);let raw=root.to_string();let deps=root["dependencies"].as_object().unwrap();
  let records=BTreeMap::from([(leaf_key.clone(),leaf.clone()),(middle_key.clone(),middle.clone())]);
  let mut reads=Vec::new();let revisions=collect_pcs_revisions(deps,|key|{reads.push(key.to_owned());records.get(key).cloned().ok_or("missing".into())},||false).unwrap();
  assert_eq!(reads,vec![middle_key.clone(),leaf_key.clone()]);assert_eq!(revisions.len(),2);
  let (_,instance,reference)=pcs_preview_context(&raw,64,64,0).unwrap();
  let plan=pcs_preview_plan_with_revisions(&raw,&instance,&reference,&revisions).unwrap();
  let plain=pcs_editor_plan(PCS_OUTLINE,64,64,0).unwrap();
  let pixels=|plan:&rw_texture_engine::Plan|rw_texture_engine::generate(plan,||false).unwrap().outputs[0].pixels.as_ref().to_vec();
  assert_eq!(pixels(&plan),pixels(&plain));
  let mut changed=root.clone();changed["parameters"][0]["default"]=json!(30);
  assert_ne!(pixels(&plan),pixels(&pcs_preview_plan_with_revisions(&changed.to_string(),&instance,&reference,&revisions).unwrap()));
  assert!(pcs_preview_plan_with_revisions(&raw,&instance,&reference,&[]).is_err());
  assert!(collect_pcs_revisions(deps,|key|if key==middle_key.as_str(){Ok(middle.clone())}else{Err("missing".into())},||false).is_err());
  assert!(collect_pcs_revisions(deps,|key|{let mut r=records[key].clone();r["name"]=json!("tampered");Ok(r)},||false).is_err());
  let mut bad=deps.clone();bad.get_mut("child").unwrap()["ref"]["acceptedRevision"]=json!(2);
  assert!(collect_pcs_revisions(&bad,|_|panic!("invalid pin must not read"),||false).is_err());
  let mut bad=deps.clone();bad.get_mut("child").unwrap()["ref"]["scope"]=json!("LIBRARY");
  assert!(collect_pcs_revisions(&bad,|_|panic!("external pin must not read"),||false).is_err());
  let mut bad=deps.clone();bad.get_mut("child").unwrap()["kind"]=json!("IMAGE");
  assert!(collect_pcs_revisions(&bad,|_|panic!("image must not read"),||false).is_err());
  assert!(collect_pcs_revisions(deps,|_|panic!("cancelled must not read"),||true).is_err());
  let mut bad=deps.clone();bad.get_mut("child").unwrap()["ref"]["resourceUid"]=json!(format!("system_recipe_revision_{middle_key}"));
  assert!(collect_pcs_revisions(&bad,|_|panic!("SYSTEM must not read"),||false).is_err());
  let mut bad=deps.clone();bad.get_mut("child").unwrap()["ref"]["path"]=json!("../other.json");
  assert!(collect_pcs_revisions(&bad,|_|panic!("unknown ref field must not read"),||false).is_err());
  let mut retired=leaf.clone();retired["recipe"]["schema"]=json!("rw.texture.recipe/0.3");
  let retired_key=crate::texture_recipe_catalog::record_key(&retired).unwrap();let retired_root=wrapper(&retired_key);
  assert!(collect_pcs_revisions(retired_root["dependencies"].as_object().unwrap(),|_|Ok(retired.clone()),||false).is_err());
  let cancelled=std::cell::Cell::new(false);
  assert!(collect_pcs_revisions(deps,|key|{cancelled.set(true);Ok(records[key].clone())},||cancelled.get()).unwrap_err().contains("PT_CANCELLED"));
  let mut deep=records.clone();let mut key=leaf_key.clone();
  for id in ['b','c','d','e','f','a','b','c']{let (next,r)=record(wrapper(&key),id);deep.insert(next.clone(),r);key=next;}
  let deep_root=wrapper(&key);
  assert!(collect_pcs_revisions(deep_root["dependencies"].as_object().unwrap(),|key|Ok(deep[key].clone()),||false).unwrap_err().contains("PT_BUDGET"));
  let mut shared=deps.clone();shared.insert("second".into(),deps["child"].clone());let mut count=0;
  assert_eq!(collect_pcs_revisions(&shared,|key|{count+=1;Ok(records[key].clone())},||false).unwrap().len(),2);assert_eq!(count,2);
  // Shared subtrees must not hide an over-depth path after a cache hit.
  let mut dag=records.clone();let mut key=leaf_key.clone();let mut shared_key=String::new();
  for id in ['c','d','e','f','a','b','c']{let(next,r)=record(wrapper(&key),id);if shared_key.is_empty(){shared_key=next.clone();}dag.insert(next.clone(),r);key=next;}
  let mut boundary=wrapper(&key)["dependencies"].as_object().unwrap().clone();
  boundary.insert("a_short".into(),wrapper(&shared_key)["dependencies"]["child"].clone());
  let mut reads=BTreeMap::<String,usize>::new();
  assert_eq!(collect_pcs_revisions(&boundary,|k|{*reads.entry(k.to_owned()).or_default()+=1;Ok(dag[k].clone())},||false).unwrap().len(),8);
  assert!(reads.values().all(|n|*n==1));
  let(next,r)=record(wrapper(&key),'d');dag.insert(next.clone(),r);
  boundary.insert("child".into(),wrapper(&next)["dependencies"]["child"].clone());
  assert!(collect_pcs_revisions(&boundary,|k|Ok(dag[k].clone()),||false).unwrap_err().contains("PT_BUDGET"));
  let long=boundary.remove("child").unwrap();boundary.insert("0_long".into(),long);
  assert!(collect_pcs_revisions(&boundary,|k|Ok(dag[k].clone()),||false).unwrap_err().contains("PT_BUDGET"));
  // Unresolved dependencies never grant draft admission without an exact closure.
  assert!(pcs_editor_receipt(&raw,None,64,64,0).is_err());
 }
 #[test]fn pcs_generator_editor_execution_resolution_guard(){
  let raw=PCS_OUTLINE;let doc:Value=serde_json::from_str(raw).unwrap();
  let pin=json!({"scope":"SELF","resourceUid":"transient_graph_preview","acceptedRevision":1});
  let reference=serde_json::from_value(pin.clone()).unwrap();
  for (width,height) in [(0,64),(64,0),(1025,64),(64,1025)]{
   let instance=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":0,"tileSizeMm":doc["tile"]["defaultSizeMm"],"bake":{"width":width,"height":height,"profile":"rw.pt.cpu.preview/1","outputs":[]}}).to_string()).unwrap();
   assert_eq!(instance.requested_dimensions(),[width,height]);
   assert_eq!(prepare_pcs_execution_with_revisions(raw,&instance,&reference,&[]).err().as_deref(),Some("PCS_EXECUTION_RESOLUTION_PENDING"));
  }
 }
 #[test]fn pcs_generator_editor_module_authoring_and_bundle(){
  use crate::texture_recipe_catalog::record_key;
  use rw_texture_engine::pcs::ResolvedPcsRecipeRevision;
  let mut child:Value=serde_json::from_str(PCS_OUTLINE).unwrap();child["id"]=json!("graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");child.as_object_mut().unwrap().remove("presentation");
  let output=child["outputs"][0]["id"].as_str().unwrap().to_owned();let spec=child["outputs"][0].clone();
  let record=json!({"schema":"rw.texture.recipeRevision/1","name":"Outline","recipe":child});let key=record_key(&record).unwrap();let revision=ResolvedPcsRecipeRevision::from_record(&key,&record.to_string()).unwrap();let revisions=vec![revision];
  let mut root=json!({"schema":"rw.texture.recipe/0.4","domain":"texture2d","id":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","tile":record["recipe"]["tile"],"parameters":[],"dependencies":{},"nodes":[],"outputs":[],"presentation":{"name":"Module parent","nodePositions":{},"nodeLabels":{}}});
  let apply=|r:&Value,command:Value|{let raw=r.to_string();let before=pcs_editor_receipt_with_revisions(&raw,None,64,64,0,&revisions).unwrap();let request=json!({"expectedDocumentSha256":before["documentSha256"],"command":command}).to_string();let receipt=pcs_editor_receipt_with_revisions(&raw,Some(&request),64,64,0,&revisions).unwrap();assert_eq!(receipt["effectiveBeforeSha256"],before["effectiveSha256"]);serde_json::from_str::<Value>(receipt["documentJson"].as_str().unwrap()).unwrap()};
  root=apply(&root,json!({"kind":"insertModule","nodeId":"one","revisionKey":key,"position":[0,0]}));
  assert!(root["nodes"][0]["inputs"].get("p.border").is_none());assert_eq!(root["nodes"][0]["inputs"]["p.mainRadius"]["control"]["local"]["kind"],"default");
  let mut draft=json!({"schema":"rw.generator.graphDraft/1","authoring":{"role":"MODULE","archived":false},"recipe":root,"settings":{"width":64,"height":64,"seed":0},"outputPositions":{},"autoOutputs":{}});
  assert!(validate_pcs_graph_draft_with_revisions(&draft,&revisions).is_ok());assert!(validate_pcs_graph_draft(&draft).is_err());
  root=apply(&root,json!({"kind":"insertOutput","outputId":"result","semantic":spec["semantic"],"encoding":spec["encoding"],"sourceNodeId":"one","sourcePortId":output}));
  root=apply(&root,json!({"kind":"copySelection","nodeIds":{"one":"two"},"positionOffset":[200,0]}));
  root=apply(&root,json!({"kind":"setLocal","nodeId":"two","portId":"p.mainRadius","local":{"kind":"literal","value":30}}));
  assert_eq!(root["dependencies"].as_object().unwrap().len(),1);assert_eq!(root["nodes"][0]["inputs"]["p.mainRadius"]["control"]["local"]["kind"],"default");
  let empty=json!({"schema":"rw.texture.recipe/0.4","domain":"texture2d","id":"graph_eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee","tile":root["tile"],"parameters":[],"dependencies":{},"nodes":[],"outputs":[],"presentation":{"name":"Paste destination","nodePositions":{},"nodeLabels":{}}});
  let pasted=apply(&empty,json!({"kind":"pasteSelection","sourceRecipe":root,"nodeIds":{"two":"pasted"},"position":[10,20]}));
  assert_eq!(pasted["dependencies"].as_object().unwrap().len(),1);assert_eq!(pasted["nodes"][0]["inputs"]["p.mainRadius"],root["nodes"][1]["inputs"]["p.mainRadius"]);
  let before=pcs_editor_receipt(&empty.to_string(),None,64,64,0).unwrap();let request=json!({"expectedDocumentSha256":before["documentSha256"],"command":{"kind":"pasteSelection","sourceRecipe":root,"nodeIds":{"two":"pasted"},"position":[10,20]}}).to_string();assert!(pcs_editor_receipt(&empty.to_string(),Some(&request),64,64,0).is_err());
  let raw=root.to_string();let (_,instance,reference)=pcs_preview_context(&raw,64,64,0).unwrap();let plan=pcs_preview_plan_with_revisions(&raw,&instance,&reference,&revisions).unwrap();
  let plain=pcs_editor_plan(PCS_OUTLINE,64,64,0).unwrap();let pixels=|plan:&rw_texture_engine::Plan|rw_texture_engine::generate(plan,||false).unwrap().outputs[0].pixels.as_ref().to_vec();assert_eq!(pixels(&plan),pixels(&plain));
  let changed=apply(&root,json!({"kind":"connectSpatial","nodeId":"result","portId":"source","sourceNodeId":"two","sourcePortId":output}));assert_ne!(pixels(&plan),pixels(&pcs_preview_plan_with_revisions(&changed.to_string(),&instance,&reference,&revisions).unwrap()));
  let exposed=apply(&root,json!({"kind":"setInterface","direction":"export","portId":"maskField","declaration":{"id":"maskField","type":rw_texture_engine::output_field_type(spec["semantic"].as_str().unwrap(),spec["encoding"].as_str().unwrap()).unwrap(),"source":{"node":"one","port":output}}}));
  let exposed_raw=exposed.to_string();let exposed_snapshot=pcs_editor_receipt_with_revisions(&exposed_raw,None,64,64,0,&revisions).unwrap();
  let bad_request=json!({"expectedDocumentSha256":exposed_snapshot["documentSha256"],"command":{"kind":"setInterface","direction":"export","portId":"maskField","declaration":null}}).to_string();
  assert!(pcs_editor_receipt_with_revisions(&exposed_raw,Some(&bad_request),64,64,0,&revisions).unwrap_err().contains("PT_SCHEMA"));
  let removed=apply(&exposed,json!({"kind":"setInterface","direction":"export","portId":"maskField"}));assert_eq!(removed,root);
  draft["recipe"]=root.clone();draft["outputPositions"]["result"]=json!([500,0]);assert!(validate_pcs_graph_draft_with_revisions(&draft,&revisions).is_ok());
  root.as_object_mut().unwrap().remove("presentation");let raw=root.to_string();let digest=hash(raw.as_bytes());let pin=json!({"scope":"SELF","resourceUid":format!("workspace_recipe_{}",&digest[7..]),"acceptedRevision":1});let reference=serde_json::from_value(pin.clone()).unwrap();let instance=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":0,"tileSizeMm":[100,100],"bake":{"width":64,"height":64,"profile":"rw.pt.cpu.production/1","outputs":["result"]}}).to_string()).unwrap();let plan=prepare_pcs_execution_with_revisions(&raw,&instance,&reference,&revisions).unwrap();
  let encoded=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::Reject,||false).unwrap();
  let manifest=json!({"recipeId":root["id"],"recipeSource":raw,"overrides":{},"seed":0,"tileSizeMm":[100,100],"compositeRevisions":{(key.clone()):record}});
  let bytes=crate::procedural_texture_production::pack_transient_graph(encoded,manifest).unwrap();let digest=hash(&bytes);assert!(crate::procedural_texture_production::read_bundle(&bytes,&digest[7..]).is_ok());
 }
 #[test]fn pcs_generator_editor_module_field_input_and_fallback(){
  use crate::texture_recipe_catalog::record_key;
  use rw_texture_engine::pcs::ResolvedPcsRecipeRevision;
  let mut raw=json!({"schema":"rw.texture.recipe/0.4","domain":"texture2d","id":"graph_cccccccccccccccccccccccccccccccc","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":[{"id":"fallback","op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.25}}}}},{"id":"abs","op":"math.abs@1","inputs":{"x":{"node":"fallback","port":"field"}}}],"outputs":[{"id":"data","semantic":"data","encoding":"data8.r","source":{"node":"abs","port":"out"}}],"presentation":{"name":"Field module","nodePositions":{},"nodeLabels":{}}});
  let apply=|r:&Value,command:Value,revisions:&[ResolvedPcsRecipeRevision]|->Result<Value,String>{let text=r.to_string();let before=pcs_editor_receipt_with_revisions(&text,None,64,64,0,revisions)?;let req=json!({"expectedDocumentSha256":before["documentSha256"],"command":command}).to_string();let receipt=pcs_editor_receipt_with_revisions(&text,Some(&req),64,64,0,revisions)?;serde_json::from_str(receipt["documentJson"].as_str().ok_or_else(invalid)?).map_err(|_|invalid())};
  raw=apply(&raw,json!({"kind":"setInterface","direction":"input","portId":"signal","declaration":{"id":"signal","type":"F.float","target":{"node":"abs","port":"x"}}}),&[]).unwrap();
  raw=apply(&raw,json!({"kind":"setInterface","direction":"export","portId":"raw","declaration":{"id":"raw","type":"F.float","source":{"node":"abs","port":"out"}}}),&[]).unwrap();
  assert!(apply(&raw,json!({"kind":"setInterface","direction":"input","portId":"bad","declaration":{"id":"bad","type":"F.color3","target":{"node":"abs","port":"x"}}}),&[]).is_err());
  raw.as_object_mut().unwrap().remove("presentation");let record=json!({"schema":"rw.texture.recipeRevision/1","name":"Field module","recipe":raw});let key=record_key(&record).unwrap();let revision=ResolvedPcsRecipeRevision::from_record(&key,&record.to_string()).unwrap();let revisions=vec![revision];
  let mut root=json!({"schema":"rw.texture.recipe/0.4","domain":"texture2d","id":"graph_dddddddddddddddddddddddddddddddd","tile":record["recipe"]["tile"],"parameters":[],"dependencies":{},"nodes":[{"id":"source","op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.75}}}}}],"outputs":[],"presentation":{"name":"Parent","nodePositions":{},"nodeLabels":{}}});
  root=apply(&root,json!({"kind":"insertModule","nodeId":"call","revisionKey":key,"position":[200,0]}),&revisions).unwrap();
  root=apply(&root,json!({"kind":"insertOutput","outputId":"result","semantic":"data","encoding":"data8.r","sourceNodeId":"call","sourcePortId":"raw"}),&revisions).unwrap();
  let pixels=|r:&Value|{let text=r.to_string();let (_,i,p)=pcs_preview_context(&text,64,64,0).unwrap();let pins=if r["dependencies"].as_object().is_some_and(|d|d.is_empty()){&[][..]}else{revisions.as_slice()};let plan=pcs_preview_plan_with_revisions(&text,&i,&p,pins).unwrap();rw_texture_engine::generate(&plan,||false).unwrap().outputs[0].pixels.as_ref().to_vec()};
  assert!(pixels(&root).iter().all(|v|v[0]==0.25));
  let connected=apply(&root,json!({"kind":"connectSpatial","nodeId":"call","portId":"f.signal","sourceNodeId":"source","sourcePortId":"field"}),&revisions).unwrap();assert!(pixels(&connected).iter().all(|v|v[0]==0.75));
  let equal=apply(&connected,json!({"kind":"setLocal","nodeId":"source","portId":"value","local":{"kind":"literal","value":0.25}}),&revisions).unwrap();assert_eq!(pixels(&equal),pixels(&root));
  // Matching pixels are not proof of equivalence: mutate the driver after Expand,
  // then restore the authored branch through the ordinary Host edit receipt.
  let expanded=apply(&equal,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();
  let consumer=expanded["nodes"].as_array().unwrap().iter().find(|n|n["op"]=="math.abs@1").unwrap();
  let consumer_id=consumer["id"].as_str().unwrap().to_owned();
  assert_eq!(consumer["inputs"]["x"]["node"],"source");
  assert_eq!(consumer["fieldFallbacks"]["x"].as_array().unwrap().len(),1);
  let changed=apply(&expanded,json!({"kind":"setLocal","nodeId":"source","portId":"value","local":{"kind":"literal","value":0.875}}),&[]).unwrap();
  assert!(pixels(&changed).iter().all(|v|v[0]==0.875));
  let restored=apply(&changed,json!({"kind":"disconnectSpatial","nodeId":consumer_id,"portId":"x"}),&[]).unwrap();
  assert_eq!(pixels(&restored),pixels(&root));
  let disconnected=apply(&connected,json!({"kind":"disconnectSpatial","nodeId":"call","portId":"f.signal"}),&revisions).unwrap();assert_eq!(disconnected,root);
 }
 #[test]fn pcs_generator_editor_extract_exact_readback_and_expand(){
  use rw_texture_engine::pcs::ResolvedPcsRecipeRevision;
  let root=json!({"schema":"rw.texture.recipe/0.4","domain":"texture2d","id":"graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":[{"id":"number","op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.5}}}}},{"id":"absolute","op":"math.abs@1","inputs":{"x":{"node":"number","port":"field"}}}],"outputs":[{"id":"result","semantic":"data","encoding":"data8.r","source":{"node":"absolute","port":"out"}}],"presentation":{"name":"Root","nodePositions":{},"nodeLabels":{}}});
  let raw=root.to_string();let mut command=json!({"kind":"extractModule","nodeIds":["number","absolute"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Extracted","callId":"call","position":[0,0]});
  let before=pcs_editor_receipt_with_revisions(&raw,None,64,64,0,&[]).unwrap();let req=json!({"expectedDocumentSha256":before["documentSha256"],"command":command}).to_string();let proposed=pcs_editor_receipt_with_revisions(&raw,Some(&req),64,64,0,&[]).unwrap();assert_eq!(proposed["documentJson"],raw);
  let mut recipe=proposed["extractedModule"]["recipe"].clone();recipe.as_object_mut().unwrap().remove("presentation");let record=json!({"schema":"rw.texture.recipeRevision/1","name":"Extracted","recipe":recipe});let key=crate::texture_recipe_catalog::record_key(&record).unwrap();assert_eq!(proposed["extractedModule"]["revisionKey"],key);
  let pin=json!({"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{key}"),"acceptedRevision":1}});let deps=json!({"proposal":pin});let revisions=crate::texture_composite_host::collect_pcs_revisions(deps.as_object().unwrap(),|k|if k==key{Ok(record.clone())}else{Err("missing".into())},||false).unwrap();
  assert_eq!(revisions[0].key(),key);let _: &ResolvedPcsRecipeRevision=&revisions[0];command["revisionKey"]=json!(key);let req=json!({"expectedDocumentSha256":before["documentSha256"],"command":command}).to_string();assert!(pcs_editor_receipt_with_revisions(&raw,Some(&req),64,64,0,&[]).is_err());
  let replaced=pcs_editor_receipt_with_revisions(&raw,Some(&req),64,64,0,&revisions).unwrap();let next=replaced["documentJson"].as_str().unwrap();let req=json!({"expectedDocumentSha256":replaced["afterSha256"],"command":{"kind":"expandModule","nodeId":"call"}}).to_string();let expanded=pcs_editor_receipt_with_revisions(next,Some(&req),64,64,0,&revisions).unwrap();
  let expanded=expanded["documentJson"].as_str().unwrap();let pixels=|raw:&str,revisions:&[ResolvedPcsRecipeRevision]|{let (_,i,p)=pcs_preview_context(raw,64,64,0).unwrap();let plan=pcs_preview_plan_with_revisions(raw,&i,&p,revisions).unwrap();rw_texture_engine::generate(&plan,||false).unwrap().outputs[0].pixels.as_ref().to_vec()};assert_eq!(pixels(&raw,&[]),pixels(next,&revisions));assert_eq!(pixels(&raw,&[]),pixels(expanded,&[]));
 }
 #[test]fn pcs_generator_editor_rejects_unqualified_dependencies_and_strict_wire(){
  let mut doc:Value=serde_json::from_str(PCS_OUTLINE).unwrap();doc["dependencies"]["child"]=json!({"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":"untrusted","acceptedRevision":1}});
  assert_eq!(pcs_editor_plan(&doc.to_string(),64,64,0).unwrap_err(),"PCS_EDITOR_DEPENDENCY_PENDING");
  assert!(pcs_editor_plan(PCS_OUTLINE,1025,64,0).is_err());
  let mut doc:Value=serde_json::from_str(PCS_OUTLINE).unwrap();doc["nodes"][2]["inputs"]["centerMm"]["control"]["local"]["value"]=json!(12);
  assert!(pcs_editor_plan(&doc.to_string(),64,64,0).is_err());
  let doc:Value=serde_json::from_str(PCS_OUTLINE).unwrap();assert!(require_current_recipe(&doc).is_err());
 }

 fn draft()->Value{json!({"schema":"rw.generator.graphDraft/1","authoring":{"role":"GENERATOR","archived":false},"recipe":{"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","tile":{"defaultSizeMm":[100,100],"boundary":"wrap"},"parameters":[],"dependencies":{},"nodes":[{"id":"uv","op":"coord.uv@1","inputs":{}},{"id":"levels","op":"filter.levels@1","inputs":{}}],"outputs":[{"id":"out_normal","semantic":"normalTS","encoding":"normal8.rgb","source":null}],"presentation":{"name":"Draft","nodePositions":{"uv":[0,0],"levels":[200,0]},"nodeLabels":{}}},"settings":{"width":512,"height":512,"seed":0},"outputPositions":{"out_normal":[400,0]}})}
 #[test]fn composite_draft_uses_exact_dynamic_signature(){
  let child=json!({"schema":"rw.texture.recipeRevision/1","name":"Constant","recipe":{"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","tile":{"defaultSizeMm":[100.0,100.0],"boundary":"wrap"},"parameters":[{"id":"amount","type":"U.float","default":0.25,"min":0,"max":1}],"dependencies":{},"nodes":[{"id":"constant","op":"field.constant.float@1","inputs":{"value":{"param":"amount"}}}],"outputs":[{"id":"data","semantic":"data","encoding":"data16.r","source":{"node":"constant","port":"out"}}]}});
  let key=crate::texture_recipe_catalog::record_key(&child).unwrap();let mut d=draft();d["recipe"]["dependencies"]["child"]=json!({"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{key}"),"acceptedRevision":1}});d["recipe"]["nodes"]=json!([{"id":"call","op":"recipe.call@1","inputs":{"recipe":{"dependency":"child"},"p.amount":{"value":0.5}}}]);d["recipe"]["presentation"]["nodePositions"]=json!({"call":[0,0]});d["recipe"]["outputs"]=json!([{"id":"out_normal","semantic":"data","encoding":"data16.r","source":{"node":"call","port":"data"}}]);let records=serde_json::Map::from_iter([(key,child)]);assert!(validate_draft_with_records(&d,&records).is_ok());assert!(validate_draft(&d).is_err());let mut bad=d.clone();bad["recipe"]["outputs"][0]["semantic"]=json!("mask");assert!(validate_draft_with_records(&bad,&records).is_err());let mut bad=d.clone();bad["recipe"]["nodes"][0]["inputs"]["p.missing"]=json!({"value":0.5});assert!(validate_draft_with_records(&bad,&records).is_err());d["recipe"]["nodes"][0]["inputs"].as_object_mut().unwrap().remove("p.amount");assert!(validate_draft_with_records(&d,&records).is_ok());
 }
 #[test]fn sc7_visual_annotations_routes_are_bounded_and_match_edges(){let mut d=draft();d["recipe"]["nodes"][1]["op"]=json!("coord.transform@1");d["recipe"]["nodes"][1]["inputs"]["uv"]=json!({"node":"uv","port":"out"});d["graphAnnotations"]=json!([{"id":format!("note_{}","a".repeat(32)),"kind":"frame","text":"Surface","x":0,"y":0,"w":180,"h":120}]);d["graphRoutes"]=json!([{"target":"levels","port":"uv","source":"uv","sourcePort":"out","x":100,"y":20}]);assert!(validate_draft(&d).is_ok());let mut bad=d.clone();bad["graphAnnotations"][0]["w"]=json!(1);assert!(validate_draft(&bad).is_err());let mut bad=d.clone();bad["graphRoutes"][0]["sourcePort"]=json!("missing");assert!(validate_draft(&bad).is_err());let mut bad=d.clone();bad["graphRoutes"].as_array_mut().unwrap().push(d["graphRoutes"][0].clone());assert!(validate_draft(&bad).is_err());}
 #[test]fn pcs_generator_editor_production_authoring_schema_boundary_keeps_strict_math_fixtures_separate(){
  let mut d=draft();assert!(validate_draft(&d).is_ok());assert!(require_authoring_recipe(&d).is_err());assert!(require_pcs_authoring_recipe(&d["recipe"]).is_err());
  d["recipe"]["schema"]=json!(rw_texture_engine::AUTHORING_SCHEMA);assert!(require_authoring_recipe(&d).is_ok());assert!(require_pcs_authoring_recipe(&d["recipe"]).is_err());
  let records=serde_json::Map::from_iter([("old".into(),json!({"recipe":{"schema":"rw.texture.recipe/0.2"}}))]);
  assert!(validate_draft_with_records(&d,&records).unwrap_err().contains("RW_TG_AUTHORING_DEPENDENCY_RETIRED"));
  let report=rw_texture_engine::builtin_catalog_report();assert_eq!(report["artistExamples"].as_array().unwrap().len(),11,"{}",report["artistExampleRejected"]);
  for row in report["artistExamples"].as_array().unwrap(){let mut draft=draft();let mut recipe=row["recipe"].clone();recipe["id"]=draft["recipe"]["id"].clone();recipe["presentation"]["nodeLabels"]=json!({});
   let positions=recipe["outputs"].as_array().unwrap().iter().enumerate().map(|(i,o)|(o["id"].as_str().unwrap().to_owned(),json!([1000,i*100]))).collect::<serde_json::Map<_,_>>();
   draft["recipe"]=recipe;draft["outputPositions"]=json!(positions);draft["settings"]=json!({"width":64,"height":64,"seed":0});assert!(require_pcs_authoring_recipe(&draft["recipe"]).is_ok());assert!(validate_pcs_graph_draft(&draft).is_ok(),"{}: {:?}",row["id"],validate_pcs_graph_draft(&draft));}
 }
 #[test]fn draft_accepts_missing_input_but_rejects_bad_edges(){let d=draft();assert!(validate_draft(&d).is_ok());let mut bad=d.clone();bad["recipe"]["nodes"][1]["inputs"]["source"]=json!({"node":"uv","port":"out"});assert!(validate_draft(&bad).is_err());let mut bad=d.clone();bad["recipe"]["nodes"][1]["inputs"]["source"]=json!({"node":"levels","port":"out"});assert!(validate_draft(&bad).is_err());let mut bad=d;bad["outputPositions"]["unknown"]=json!([0,0]);assert!(validate_draft(&bad).is_err());}
 #[test]fn auto_output_is_authoring_only_and_must_be_empty(){let mut d=draft();assert!(validate_draft(&d).is_ok());d["autoOutputs"]=json!({"out_normal":true});assert!(validate_draft(&d).is_err());d["recipe"]["outputs"][0]["semantic"]=json!("data");d["recipe"]["outputs"][0]["encoding"]=json!("data8.r");assert!(validate_draft(&d).is_ok());d["autoOutputs"]["unknown"]=json!(true);assert!(validate_draft(&d).is_err());}
 #[test]fn arbitrary_recipe_runs_real_planner_and_encoder(){let r=rw_texture_engine::parse_recipe(r#"{"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"graph_fixture","tile":{"defaultSizeMm":[100,100],"boundary":"wrap"},"parameters":[],"dependencies":{},"nodes":[{"id":"uv","op":"coord.uv@1","inputs":{}},{"id":"noise","op":"noise.fbm@1","inputs":{"uv":{"node":"uv","port":"out"},"cells":{"value":[8,8]},"octaves":{"value":4},"lacunarity":{"value":2},"gain":{"value":0.5},"seedOffset":{"value":0}}},{"id":"levels","op":"filter.levels@1","inputs":{"source":{"node":"noise","port":"out"},"black":{"value":0},"white":{"value":1},"gamma":{"value":1},"outLow":{"value":0},"outHigh":{"value":1}}},{"id":"normal","op":"normal.fromHeight@1","inputs":{"height":{"node":"levels","port":"out"},"amplitudeMm":{"value":0.3},"boundary":{"value":"wrap"}}}],"outputs":[{"id":"preview","semantic":"normalTS","encoding":"normal8.rgb","source":{"node":"normal","port":"out"}}]}"#).unwrap();let pin=json!({"scope":"SELF","resourceUid":"transient_graph_preview","acceptedRevision":1});let reference=serde_json::from_value(pin.clone()).unwrap();let i=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":0,"tileSizeMm":[100,100],"bake":{"width":64,"height":64,"profile":"rw.pt.cpu.preview/1","outputs":["preview"]}}).to_string()).unwrap();let plan=rw_texture_engine::prepare(&r,&i,&reference).unwrap();let result=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::AllowReported,||false).unwrap();assert_eq!(result.outputs[0].encoding,"normal8.rgb");assert_eq!(&result.outputs[0].png[..8],&[137,80,78,71,13,10,26,10]);assert!(pack_draft_with_distance_quality("graph_fixture",result,Some(plan.distance_quality())).is_ok());}
}
