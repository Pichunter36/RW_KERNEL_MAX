//! LIB-A2: Native project library adapter for currently admitted Appearance/1.0
//! roots. No Pilot Resource Library calls. The existing managed Scene Store is
//! the only destination of staged exact source records.
use rw_material_system::{project_library::{self as lib,Closure,Kind,ObjectKind,ObjectRef,Metadata,Repository,Snapshot,Edit},project_textures::ProjectTextureDrafts,generator_sources::{SceneGeneratorSources,SourceKind}};
use crate::{rw_pilot_session::PilotSessionState,material_texture_storage::{read_verified,write_verified},procedural_texture_production::{bundle_path,read_bundle},texture_recipe_catalog::validate_record};
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};
use rw_pilot_client::PilotClient;
use tauri::Manager;
const PAYLOAD:&str="rw.kernel.max.appearance/1.0";
fn bad()->String{"RW_PROJECT_LIBRARY_AUTHORING_INVALID".into()}
fn main(window:&tauri::WebviewWindow)->Result<(),String>{if window.label()!="main"{return Err("RW_PROJECT_LIBRARY_MAIN_REQUIRED".into());}Ok(())}
pub(crate) fn repo(window:&tauri::WebviewWindow,session:&PilotSessionState)->Result<Repository,String>{let uid=session.project_library_uid()?;let app=window.app_handle().path().app_local_data_dir().map_err(|e|e.to_string())?;Repository::for_project(&app,&uid)}
fn array<'a>(v:&'a Value,key:&str)->Result<&'a Vec<Value>,String>{v[key].as_array().ok_or_else(bad)}
fn empty_sources()->Value{json!({"schema":"rw.scene.generatorSources/1","instances":[],"connections":[]})}
fn empty_textures()->Value{json!({"assets":[],"bindings":[]})}
/// Capture a closed incoming authoring slice, not unrelated graph/scene state.
/// Only one user material root (or one standalone Generator) is supported here;
/// exact leaf module pins are carried; cross-user-material closures remain excluded.
fn graph_slice(project:&Value,kind:Kind,id:&str,direct_generators:&BTreeSet<String>)->Result<(Option<Value>,BTreeSet<String>),String>{
 let mut generators=direct_generators.clone();
 let Some(doc)=project.get("materialComposition") else{return Ok((None,generators));};
 if doc["schema"]!="rw.scene.materialComposition/4"||doc.to_string().len()>512*1024{return Err(bad());}
 let nodes=array(doc,"nodes")?;let edges=array(doc,"edges")?;let c=&doc["controls"];let controls=array(c,"nodes")?;let slots=array(c,"slots")?;let params=array(c,"parameters")?;
 let mut pending=vec![format!("{}/{}",if matches!(kind,Kind::Material){"material"}else{"generator"},id)];
 pending.extend(direct_generators.iter().map(|g|format!("generator/{g}")));
 let mut visited=BTreeSet::new();let mut parameter_ids=BTreeSet::new();
 let empty=BTreeMap::new();
 // Inspect exactly the existing PCS grammar (including expression refs and
 // component sources), without interpreting formulas or rewriting any values.
 let mut dependencies=|record:&Value,pending:&mut Vec<String>|->Result<(),String>{
  let mut record=record.clone();let (used,refs)=rw_texture_engine::pcs::remap_candidate_control(&mut record,&empty,&empty).map_err(|e|e.to_string())?;
  parameter_ids.extend(used);
  for r in refs{if let Some(rest)=r.strip_prefix("node:"){let (node,_port)=rest.split_once(':').ok_or_else(bad)?;
   if nodes.iter().chain(controls.iter()).any(|n|n["id"].as_str()==Some(node)){pending.push(format!("operator/{node}"));}
   else if project.pointer("/generatorSources/instances").and_then(Value::as_array).is_some_and(|a|a.iter().any(|i|i["id"].as_str()==Some(node))){pending.push(format!("generator/{node}"));}
   else if doc.get("moduleCalls").and_then(Value::as_array).is_some_and(|a|a.iter().any(|c|c["id"].as_str()==Some(node))){pending.push(format!("module/{node}"));}
   else{return Err(bad());}
  }else if !r.starts_with("parameter:"){return Err(bad());}}
  Ok(())
 };
 while let Some(key)=pending.pop(){if !visited.insert(key.clone()){continue;}if visited.len()>1153{return Err(bad());}
  if let Some(mid)=key.strip_prefix("material/"){
   if mid.starts_with("builtin:"){continue;}
   if !matches!(kind,Kind::Material)||mid!=id{return Err("MAT_GRAPH_LIBRARY_EXTERNAL_MATERIAL".into());}
  }else if let Some(g)=key.strip_prefix("generator/"){
   if matches!(kind,Kind::Generator)&&g!=id{return Err("MAT_GRAPH_LIBRARY_EXTERNAL_GENERATOR".into());}
   generators.insert(g.to_owned());
   for slot in slots.iter().filter(|s|s["target"]["nodeId"].as_str()==Some(g)){dependencies(&json!({"control":slot["control"]}),&mut pending)?;}
  }else if let Some(n)=key.strip_prefix("operator/"){
   if let Some(control)=controls.iter().find(|r|r["id"].as_str()==Some(n)){
    for input in control["inputs"].as_object().ok_or_else(bad)?.values(){dependencies(input,&mut pending)?;}
   }else if !nodes.iter().any(|r|r["id"].as_str()==Some(n)){return Err(bad());}
   for slot in slots.iter().filter(|s|s["target"]["nodeId"].as_str()==Some(n)){dependencies(&json!({"control":slot["control"]}),&mut pending)?;}
  }else if let Some(call)=key.strip_prefix("module/"){
   if !matches!(kind,Kind::Material)||!array(doc,"moduleCalls")?.iter().any(|r|r["id"].as_str()==Some(call)){return Err(bad());}
   for slot in slots.iter().filter(|s|s["target"]["nodeId"].as_str()==Some(call)){dependencies(&json!({"control":slot["control"]}),&mut pending)?;}
  }
  else{return Err(bad());}
  for edge in edges.iter().filter(|e|e["to"]["node"].as_str()==Some(key.as_str())){pending.push(edge["from"]["node"].as_str().ok_or_else(bad)?.to_owned());}
 }
 drop(dependencies);
 let selected=|n:&Value|n["id"].as_str().is_some_and(|id|visited.contains(&format!("operator/{id}")));
 let n=nodes.iter().filter(|n|selected(n)).cloned().collect::<Vec<_>>();let cn=controls.iter().filter(|n|selected(n)).cloned().collect::<Vec<_>>();
 let e=edges.iter().filter(|e|e["to"]["node"].as_str().is_some_and(|k|visited.contains(k)&&!k.starts_with("material/builtin:"))).cloned().collect::<Vec<_>>();
 let sl=slots.iter().filter(|s|s["target"]["nodeId"].as_str().is_some_and(|id|visited.contains(&format!("operator/{id}"))||visited.contains(&format!("module/{id}"))||generators.contains(id))).cloned().collect::<Vec<_>>();
 let pa=params.iter().filter(|p|p["id"].as_str().is_some_and(|id|parameter_ids.contains(id))).cloned().collect::<Vec<_>>();
 if pa.len()!=parameter_ids.len(){return Err(bad());}
 let calls=match doc.get("moduleCalls"){Some(_)=>array(doc,"moduleCalls")?.iter().filter(|r|r["id"].as_str().is_some_and(|id|visited.contains(&format!("module/{id}")))).cloned().collect::<Vec<_>>(),None=>vec![]};
 let mut graph=json!({"schema":"rw.scene.materialComposition/4","nodes":n,"edges":e,"controls":{"nodes":cn,"slots":sl,"parameters":pa}});
 if !calls.is_empty(){
  let pins=calls.iter().map(|r|Ok((r["entryId"].as_str().ok_or_else(bad)?,r["revision"].as_str().ok_or_else(bad)?))).collect::<Result<BTreeSet<_>,String>>()?;
  let mut seen=BTreeSet::new();let mut records=vec![];
  for r in array(doc,"moduleRevisions")?{let pin=(r["entryId"].as_str().ok_or_else(bad)?,r["revision"].as_str().ok_or_else(bad)?);if pins.contains(&pin){
   if !seen.insert(pin){return Err(bad());}
   let record:rw_material_system::material_graph::SceneMaterialModuleRevision=serde_json::from_value(r.clone()).map_err(|_|bad())?;
   record.resolve().map_err(|e|format!("{}: {}",e.code,e.message))?;records.push(r.clone());
  }}
  if seen!=pins{return Err(bad());}
  graph["moduleCalls"]=json!(calls);graph["moduleRevisions"]=json!(records);
 }
 let graph=if ["/nodes","/edges","/controls/nodes","/controls/slots","/controls/parameters"].iter().all(|p|graph.pointer(p).and_then(Value::as_array).is_some_and(|v|v.is_empty()))&&graph.get("moduleCalls").is_none(){None}else{Some(graph)};
 Ok((graph,generators))
}
fn extract_slice(project:&Value,kind:Kind,id:&str)->Result<Value,String>{
 let materials=array(project,"userMaterials")?;let empty_s=empty_sources();let empty_t=empty_textures();let source=project.get("generatorSources").unwrap_or(&empty_s);let textures=project.get("textureDrafts").unwrap_or(&empty_t);
 let (users,connections,bindings)=match kind{
  Kind::Material=>{let m=materials.iter().find(|m|m["id"]==id).ok_or_else(bad)?;let c=array(source,"connections")?.iter().filter(|r|r["materialId"]==id).cloned().collect::<Vec<_>>();let b=array(textures,"bindings")?.iter().filter(|r|r["materialId"]==id).cloned().collect::<Vec<_>>();(vec![m.clone()],c,b)},
  Kind::Generator=>{array(source,"instances")?.iter().find(|r|r["id"]==id).ok_or_else(bad)?;(vec![],vec![],vec![])},
  Kind::MaterialModule=>return Err("RW_PROJECT_LIBRARY_MODULE_REQUIRES_TYPED_ADMISSION".into())
 };
 let mut direct=connections.iter().map(|c|c["instanceId"].as_str().map(str::to_owned).ok_or_else(bad)).collect::<Result<BTreeSet<_>,_>>()?;
 if matches!(kind,Kind::Generator){direct.insert(id.to_owned());}
 let (graph,required)=graph_slice(project,kind,id,&direct)?;
 let instances=array(source,"instances")?.iter().filter(|r|r["id"].as_str().is_some_and(|i|required.contains(i))).cloned().collect::<Vec<_>>();if instances.len()!=required.len(){return Err(bad());}
 let assets=array(textures,"assets")?.iter().filter(|r|bindings.iter().any(|b|b["assetId"]==r["id"])).map(|r|{let mut r=r.clone();if let Some(o)=r.as_object_mut(){o.remove("libraryFollow");o.remove("folderId");}r}).collect::<Vec<_>>();
 let mut v=json!({"userMaterials":users,"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":instances,"connections":connections},"textureDrafts":{"assets":assets,"bindings":bindings}});
 if let Some(graph)=graph{v["materialComposition"]=graph;}Ok(v)
}
fn extract(project:&Value,kind:Kind,id:&str)->Result<Value,String>{let v=extract_slice(project,kind,id)?;validate_payload(kind,&v)?;Ok(v)}
/// Native typed remap to the staged import namespace. No string replacement in
/// expressions, labels, output IDs, source revisions, or operation payloads.
fn remap_graph(payload:&Value,namespace:&str,generator_tokens:&BTreeMap<String,String>)->Result<Option<Value>,String>{
 let Some(raw)=payload.get("materialComposition")else{return Ok(None)};
 let mut graph=raw.clone();let mut nodes=BTreeMap::new();let mut parameters=BTreeMap::new();let mut modules=BTreeMap::new();
 let token=|id:&str|lib::digest(format!("{namespace}\0{id}").as_bytes());
 for n in array(raw,"nodes")?.iter().chain(array(&raw["controls"],"nodes")?.iter()) {let id=n["id"].as_str().ok_or_else(bad)?;if nodes.insert(id.to_owned(),format!("n_{}",&token(id)[..62])).is_some(){return Err(bad());}}
 for (id,t) in generator_tokens{if nodes.insert(id.clone(),format!("gi_{}",&t[..32])).is_some(){return Err(bad());}}
 for p in array(&raw["controls"],"parameters")?{let id=p["id"].as_str().ok_or_else(bad)?;if parameters.insert(id.to_owned(),format!("p_{}",&token(id)[..62])).is_some(){return Err(bad());}}
 if let Some(calls)=graph.get_mut("moduleCalls"){
  for call in calls.as_array_mut().ok_or_else(bad)?{let id=call["id"].as_str().ok_or_else(bad)?.to_owned();let fresh=format!("mc_{}",&token(&id)[..61]);if modules.insert(id.clone(),fresh.clone()).is_some()||nodes.insert(id,fresh.clone()).is_some(){return Err(bad());}call["id"]=json!(fresh);}
 }
 let remap=|record:&mut Value|->Result<(),String>{let (_,retained)=rw_texture_engine::pcs::remap_candidate_control(record,&nodes,&parameters).map_err(|e|e.to_string())?;if !retained.is_empty(){return Err("MAT_GRAPH_LIBRARY_OPEN_CONTROL".into());}Ok(())};
 let map_id=|v:&Value,m:&BTreeMap<String,String>|->Result<String,String>{m.get(v.as_str().ok_or_else(bad)?).cloned().ok_or_else(bad)};
 for n in graph["nodes"].as_array_mut().ok_or_else(bad)?{n["id"]=json!(map_id(&n["id"],&nodes)?);}
 for n in graph["controls"]["nodes"].as_array_mut().ok_or_else(bad)?{n["id"]=json!(map_id(&n["id"],&nodes)?);for v in n["inputs"].as_object_mut().ok_or_else(bad)?.values_mut(){remap(v)?;}}
 for p in graph["controls"]["parameters"].as_array_mut().ok_or_else(bad)?{p["id"]=json!(map_id(&p["id"],&parameters)?);}
 for s in graph["controls"]["slots"].as_array_mut().ok_or_else(bad)?{s["target"]["nodeId"]=json!(map_id(&s["target"]["nodeId"],&nodes)?);let mut record=json!({"control":s["control"]});remap(&mut record)?;s["control"]=record["control"].clone();}
 let material=payload.pointer("/userMaterials/0/id").and_then(Value::as_str);
 for e in graph["edges"].as_array_mut().ok_or_else(bad)?{for side in ["from","to"]{let ep=&mut e[side]["node"];let old=ep.as_str().ok_or_else(bad)?;let (role,id)=old.split_once('/').ok_or_else(bad)?;
  let next=match role{"operator"|"generator"=>format!("{role}/{}",nodes.get(id).ok_or_else(bad)?),"module"=>format!("module/{}",modules.get(id).ok_or_else(bad)?),"material" if Some(id)==material=>format!("material/user:lib-{namespace}"),"material" if id.starts_with("builtin:")&&side=="from"=>old.to_owned(),_=>return Err(bad())};*ep=json!(next);
 }}Ok(Some(graph))
}
fn validate_payload(kind:Kind,v:&Value)->Result<(SceneGeneratorSources,ProjectTextureDrafts),String>{
 if v.as_object().map(|m|m.len())!=Some(if v.get("materialComposition").is_some(){4}else{3})||serde_json::to_vec(v).map_err(|_|bad())?.len()>1536*1024{return Err(bad());}
 let materials=array(v,"userMaterials")?;let mut users=BTreeSet::new();
 for row in materials{if row.get("opticalProfile").is_some(){return Err("RW_PBR_OPTICAL_LIBRARY_CONTRACT_PENDING".into());}rw_material_system::material_definition::validate_row(row).map_err(|e|format!("{}:{}",e.code,e.message))?;let mut carrier=row.clone();carrier.as_object_mut().ok_or_else(bad)?.remove("surface");let m:rw_material_system::contracts::LegacyMaterial=serde_json::from_value(carrier).map_err(|_|bad())?;rw_material_system::validate_legacy(&m).map_err(|e|format!("{}:{}",e.code,e.message))?;if !m.id.starts_with("user:")||m.id.len()>96||!users.insert(m.id){return Err(bad());}}
 let s:SceneGeneratorSources=serde_json::from_value(v["generatorSources"].clone()).map_err(|_|bad())?;
 let t:ProjectTextureDrafts=serde_json::from_value(v["textureDrafts"].clone()).map_err(|_|bad())?;
 if !t.scene_sets.is_empty()||t.assets.iter().any(|a|a.workspace_source.is_none()||a.library_follow.is_some()||a.folder_id.is_some()||a.data_base64.is_some()){return Err(bad());}
 if !t.assets.is_empty()||!t.bindings.is_empty(){rw_material_system::project_textures::validate_project_texture_assets(&t,&users,true).map_err(|e|format!("{}:{}",e.code,e.message))?;}
 s.validate(&users.iter().map(String::as_str).collect(),&t.bindings)?;
 let root=match kind{Kind::Material if materials.len()==1=>materials[0]["id"].as_str().ok_or_else(bad)?,Kind::Generator if materials.is_empty()&&s.instances.len()==1&&s.connections.is_empty()&&t.assets.is_empty()&&t.bindings.is_empty()=>s.instances[0].id.as_str(),_=>return Err(bad())};
 // Re-extraction must match the complete captured payload, including every
 // control/parameter and exact Generator source. Reject extraneous closure data.
 if extract_slice(v,kind,root)?!=*v{return Err("MAT_GRAPH_LIBRARY_CLOSURE_MISMATCH".into());}Ok((s,t))
}
fn verify_scene(p:&mut PilotClient,v:&Value)->Result<(),String>{let mut a=json!({"contract":PAYLOAD,"userMaterials":v["userMaterials"],"assignments":[]});if let Some(graph)=v.get("materialComposition"){a["materialComposition"]=graph.clone();}if !array(&v["textureDrafts"],"assets")?.is_empty(){a["textureDrafts"]=v["textureDrafts"].clone();}if !array(&v["generatorSources"],"instances")?.is_empty(){a["generatorSources"]=v["generatorSources"].clone();}crate::material_workspace_persistence::verify_managed(a,p)?;Ok(())}
fn source_path(kind:ObjectKind,key:&str)->Result<String,String>{if !lib::hex64(key){return Err(bad());}match kind{ObjectKind::TextureBundle=>bundle_path(key),ObjectKind::RecipeRevision=>Ok(format!("{}/revisions/{key}.json",crate::generator_storage::ROOT))}}
/// Native bounded transitive closure. The same walk is used before Save and
/// before any import staging; incoming manifests do not choose filesystem paths.
struct Gather<F>{fetch:F,refs:BTreeMap<(ObjectKind,String),u64>,blobs:BTreeMap<String,Vec<u8>>,active:BTreeSet<(ObjectKind,String)>,outputs:BTreeMap<String,BTreeSet<String>>,recipe_ids:BTreeMap<String,String>,heights:BTreeMap<(ObjectKind,String),usize>,total:usize}
impl<F:FnMut(ObjectKind,&str)->Result<Vec<u8>,String>> Gather<F>{
 fn new(fetch:F)->Self{Self{fetch,refs:BTreeMap::new(),blobs:BTreeMap::new(),active:BTreeSet::new(),outputs:BTreeMap::new(),recipe_ids:BTreeMap::new(),heights:BTreeMap::new(),total:0}}
 fn deps(&mut self,raw:&Value,depth:usize)->Result<usize,String>{let deps=raw["dependencies"].as_object().ok_or_else(bad)?;if deps.len()>64{return Err(bad());}let mut height=0usize;for dep in deps.values(){if let Some((key,out))=crate::texture_graph::image_locator(dep){height=height.max(1+self.output(key,out,depth)?);}else if let Some(key)=crate::texture_composite_host::recipe_locator(dep){if dep["ref"]["resourceUid"].as_str().is_some_and(|s|s.starts_with("system_recipe_revision_")){let r=rw_texture_engine::system_record(key).map_err(|e|e.to_string())?;let recipe=rw_texture_engine::parse_recipe(&r["recipe"].to_string()).map_err(|e|e.to_string())?;rw_texture_engine::system_closure(&recipe).map_err(|e|e.to_string())?;}else{height=height.max(1+self.visit(ObjectKind::RecipeRevision,key,depth)?);}}else{return Err(bad());}}Ok(height)}
 fn output(&mut self,key:&str,out:&str,depth:usize)->Result<usize,String>{let height=self.visit(ObjectKind::TextureBundle,key,depth)?;if !self.outputs.get(key).is_some_and(|o|o.contains(out)){return Err("RW_PROJECT_LIBRARY_OUTPUT_MISSING".into());}Ok(height)}
 fn visit(&mut self,kind:ObjectKind,key:&str,depth:usize)->Result<usize,String>{
  let token=(kind,key.to_owned());if depth>16||self.active.contains(&token){return Err("RW_PROJECT_LIBRARY_CYCLE_OR_DEPTH".into());}if let Some(&height)=self.heights.get(&token){if depth+height>16{return Err("RW_PROJECT_LIBRARY_CYCLE_OR_DEPTH".into());}return Ok(height);}if self.refs.len()+self.active.len()>=256||!lib::hex64(key){return Err("RW_PROJECT_LIBRARY_CLOSURE_BUDGET".into());}
  self.active.insert(token.clone());let bytes=(self.fetch)(kind,key)?;if bytes.len()>lib::OBJECT_LIMIT||lib::digest(&bytes)!=key{return Err("RW_PROJECT_LIBRARY_OBJECT_HASH".into());}self.total=self.total.checked_add(bytes.len()).filter(|n|*n<=lib::CLOSURE_LIMIT).ok_or("RW_PROJECT_LIBRARY_CLOSURE_BUDGET")?;
  let mut height=0usize;
  match kind{
   ObjectKind::RecipeRevision=>{let r:Value=serde_json::from_slice(&bytes).map_err(|_|bad())?;crate::texture_graph::require_pcs_authoring_recipe(&r["recipe"])?;validate_record(key,&r)?;height=self.deps(&r["recipe"],depth+1)?;self.recipe_ids.insert(key.into(),r["recipe"]["id"].as_str().ok_or_else(bad)?.into());},
   ObjectKind::TextureBundle=>{let(m,_)=read_bundle(&bytes,key)?;if m.get("externalPath").is_some(){return Err("RW_PROJECT_LIBRARY_EMBED_LINKED_SOURCE_FIRST".into());}
    if let Some(raw)=m["recipeSource"].as_str(){let r:Value=serde_json::from_str(raw).map_err(|_|bad())?;height=height.max(self.deps(&r,depth+1)?);}
    if let Some(e)=m.get("editRecipe"){height=height.max(1+self.output(e["parentKey"].as_str().ok_or_else(bad)?,e["parentOutput"].as_str().ok_or_else(bad)?,depth+1)?);}
    if let Some(d)=m.get("derivedRecipe"){for lane in array(&d["recipe"],"lanes")?{if let Some(k)=lane["key"].as_str(){height=height.max(1+self.output(k,lane["output"].as_str().ok_or_else(bad)?,depth+1)?);}}}
    let outputs=array(&m,"outputs")?.iter().map(|r|r["id"].as_str().map(str::to_owned).ok_or_else(bad)).collect::<Result<BTreeSet<_>,_>>()?;self.outputs.insert(key.into(),outputs);
   }
  }
  self.active.remove(&token);self.heights.insert(token.clone(),height);self.refs.insert(token,bytes.len() as u64);self.blobs.insert(key.into(),bytes);Ok(height)
 }
 fn generators(&mut self,s:&SceneGeneratorSources)->Result<(),String>{
  for i in &s.instances{match i.definition.kind{SourceKind::Project=>{self.visit(ObjectKind::RecipeRevision,&i.definition.revision,0)?;if self.recipe_ids.get(&i.definition.revision)!=Some(&i.definition.id){return Err(bad());}},SourceKind::System=>{let raw=rw_texture_engine::authoring_builtin_recipe_source(&i.definition.id).map_err(|e|e.to_string())?;if lib::digest(raw.as_bytes())!=i.definition.revision{return Err(bad());}rw_texture_engine::authoring_builtin_generator_interface(&i.definition.id).map_err(|e|e.to_string())?;}}}
  Ok(())
 }
 fn finish(self)->(Vec<ObjectRef>,BTreeMap<String,Vec<u8>>){(self.refs.into_iter().map(|((kind,key),bytes)|ObjectRef{kind,key,bytes}).collect(),self.blobs)}
 fn collect_module(mut self,payload:&Value)->Result<(Vec<ObjectRef>,BTreeMap<String,Vec<u8>>),String>{let (mut sources,_)=module_resources(payload)?;sources.instances.retain(|i|i.definition.kind==SourceKind::Project);self.generators(&sources)?;
  // New callable authoring is /0.4 only. Existing ordinary source records
  // keep their separate admission policy until the Generator ingress cutover.
  for ((kind,key),_) in &self.refs{if *kind!=ObjectKind::RecipeRevision{return Err("MAT_MODULE_EXTERNAL_IMAGE_PENDING".into());}let record:Value=serde_json::from_slice(self.blobs.get(key).ok_or_else(bad)?).map_err(|_|bad())?;if record["recipe"]["schema"]!=rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA{return Err("MAT_MODULE_PROJECT_RECIPE_SCHEMA".into());}}
  Ok(self.finish())
 }
 fn collect(mut self,kind:Kind,payload:&Value)->Result<(Vec<ObjectRef>,BTreeMap<String,Vec<u8>>),String>{let(s,t)=validate_payload(kind,payload)?;
  self.generators(&s)?;
  for record in payload.pointer("/materialComposition/moduleRevisions").and_then(Value::as_array).into_iter().flatten(){let (mut embedded,_)=module_resources(&record["closure"]["payload"])?;embedded.instances.retain(|i|i.definition.kind==SourceKind::Project);self.generators(&embedded)?;}
  for a in &t.assets{let source=a.workspace_source.as_ref().ok_or_else(bad)?;self.output(&source.bundle_key,&source.output,0)?;}
  let mut seen=BTreeSet::new();for row in payload.pointer("/materialComposition/moduleRevisions").and_then(Value::as_array).into_iter().flatten(){let record=serde_json::from_value(row.clone()).map_err(|_|bad())?;verify_module_objects(&record,&self.blobs,&mut seen)?;}
  Ok(self.finish())
 }
}
fn fetch(p:&mut PilotClient,kind:ObjectKind,key:&str)->Result<Vec<u8>,String>{match kind{ObjectKind::RecipeRevision=>{let r=crate::generator_storage::get_revision(p,crate::generator_storage::ROOT,key)?;serde_json::to_vec(&r).map_err(|_|bad())},ObjectKind::TextureBundle=>{let (m,b)=crate::material_texture_storage::record(p,key)?;if m.get("externalPath").is_some(){return Err("RW_PROJECT_LIBRARY_EMBED_LINKED_SOURCE_FIRST".into());}Ok(b)}}}
// A module draft is not executable authorization. Resolve actual native source
// demand and immutable dependency bytes in the authenticated Scene Store.
fn module_resources(payload:&Value)->Result<(SceneGeneratorSources,BTreeMap<String,Vec<rw_material_system::material_graph::GeneratorFieldDemand>>),String>{
 rw_material_system::material_graph::material_module_resource_context(payload).map_err(|e|format!("{}: {}",e.code,e.message))
}
type ModuleRecipeRevision=rw_texture_engine::pcs::ResolvedPcsRecipeRevision;
fn contains_generator_controls(payload:&Value)->bool{
 fn scan(payload:&Value,depth:usize)->bool{depth>=8||payload.pointer("/graph/generatorControlDescriptors").is_some()||payload.pointer("/graph/moduleRevisions").and_then(Value::as_array).is_some_and(|a|a.iter().any(|r|scan(&r["closure"]["payload"],depth+1)))}
 scan(payload,0)
}
fn module_recipe_records(blobs:&BTreeMap<String,Vec<u8>>)->Result<Vec<ModuleRecipeRevision>,String>{
 if blobs.len()>96||blobs.values().map(Vec::len).sum::<usize>()>4*1024*1024{return Err("PCS_BUDGET".into());}
 blobs.iter().map(|(key,bytes)|ModuleRecipeRevision::from_record(key,std::str::from_utf8(bytes).map_err(|_|bad())?).map_err(|e|e.to_string())).collect()
}
// All bytes come from the verified exact closure, never from a UI descriptor.
// A structural snapshot alone is not an executable capability.
pub(crate) fn controlled_module_recipe_context(p:&mut PilotClient,record:&rw_material_system::material_graph::SceneMaterialModuleRevision)->Result<Vec<ModuleRecipeRevision>,String>{
 if !contains_generator_controls(&record.closure.payload){return Ok(vec![]);}
 record.resolve().map_err(|e|format!("{}: {}",e.code,e.message))?;
 let (refs,blobs)=Gather::new(|k:ObjectKind,key:&str|fetch(p,k,key)).collect_module(&record.closure.payload)?;
 if refs!=record.closure.objects{return Err("RW_PROJECT_LIBRARY_CLOSURE_MISMATCH".into());}
 verify_nested_module_objects(&record.closure.payload,&blobs,&mut BTreeSet::new())?;
 module_recipe_records(&blobs)
}
fn verify_module_plans(p:&mut PilotClient,payload:&Value,blobs:&BTreeMap<String,Vec<u8>>)->Result<(),String>{
 let (mut sources,demand)=module_resources(payload)?;
 if contains_generator_controls(payload){
  let revisions=module_recipe_records(blobs)?;
  sources=rw_material_system::material_graph::validate_material_module_generator_controls(payload,&BTreeMap::new(),&revisions).map_err(|e|format!("{}: {}",e.code,e.message))?;
 }
 let mut cache=crate::texture_composite_host::PcsReadCache::default();
 for i in &sources.instances{if i.definition.kind==SourceKind::System{continue;}let ports=demand.get(&i.id).ok_or_else(bad)?;crate::live_generator_runtime::composition_plan(p,i,ports,&mut cache,||false)?;}
 Ok(())
}
// Verify nested manifests from the root's already gathered bytes. An extra
// reference in a child cannot be hidden by a sibling using the same object.
fn verify_module_objects(record:&rw_material_system::material_graph::SceneMaterialModuleRevision,blobs:&BTreeMap<String,Vec<u8>>,seen:&mut BTreeSet<String>)->Result<(),String>{
 record.resolve().map_err(|e|format!("{}: {}",e.code,e.message))?;
 if record.closure.objects.is_empty()||!seen.insert(record.revision.clone()){return Ok(());}
 if seen.len()>256{return Err("RW_PROJECT_LIBRARY_CLOSURE_BUDGET".into());}
 let (refs,_)=Gather::new(|_:ObjectKind,key:&str|blobs.get(key).cloned().ok_or_else(bad)).collect_module(&record.closure.payload)?;
 if refs!=record.closure.objects{return Err("RW_PROJECT_LIBRARY_CLOSURE_MISMATCH".into());}
 verify_nested_module_objects(&record.closure.payload,blobs,seen)
}
fn verify_nested_module_objects(payload:&Value,blobs:&BTreeMap<String,Vec<u8>>,seen:&mut BTreeSet<String>)->Result<(),String>{
 for row in payload.pointer("/graph/moduleRevisions").and_then(Value::as_array).into_iter().flatten(){let record=serde_json::from_value(row.clone()).map_err(|_|bad())?;verify_module_objects(&record,blobs,seen)?;}Ok(())
}
fn verify_module_record(p:&mut PilotClient,record:&rw_material_system::material_graph::SceneMaterialModuleRevision,seen:&mut BTreeSet<String>)->Result<(),String>{
 record.resolve().map_err(|e|format!("{}: {}",e.code,e.message))?;
 if record.closure.objects.is_empty()||!seen.insert(record.revision.clone()){return Ok(());}
 if seen.len()>256{return Err("RW_PROJECT_LIBRARY_CLOSURE_BUDGET".into());}
 let (refs,blobs)=Gather::new(|k:ObjectKind,key:&str|fetch(p,k,key)).collect_module(&record.closure.payload)?;
 if refs!=record.closure.objects{return Err("RW_PROJECT_LIBRARY_CLOSURE_MISMATCH".into());}
 verify_nested_module_objects(&record.closure.payload,&blobs,seen)
}
pub(crate) fn verify_module_snapshots(p:&mut PilotClient,doc:&Value)->Result<(),String>{
 let mut seen=BTreeSet::new();for row in doc.get("moduleRevisions").and_then(Value::as_array).into_iter().flatten(){let record=serde_json::from_value(row.clone()).map_err(|_|bad())?;verify_module_record(p,&record,&mut seen)?;}Ok(())
}
fn seal_module(p:&mut PilotClient,mut closure:Closure)->Result<(Closure,BTreeMap<String,Vec<u8>>),String>{
 let (refs,blobs)=Gather::new(|k:ObjectKind,key:&str|fetch(p,k,key)).collect_module(&closure.payload)?;
 verify_nested_module_objects(&closure.payload,&blobs,&mut BTreeSet::new())?;verify_module_plans(p,&closure.payload,&blobs)?;
 closure.objects=refs;let key=lib::digest(&serde_json::to_vec(&closure).map_err(|_|bad())?);
 rw_material_system::material_graph::ResolvedMaterialModuleRevision::from_closure(&key,&closure).map_err(|e|format!("{}: {}",e.code,e.message))?;Ok((closure,blobs))
}
/// Exact historical callable pin. Preflight every immutable object before any
/// writes, then use the ordinary managed Scene Store and native planner.
pub(crate) fn stage_module(p:&mut PilotClient,r:&Repository,entry:&str,revision:&str)->Result<rw_material_system::material_graph::SceneMaterialModuleRevision,String>{
 let (record,mut remaining)=r.load_material_module(entry,revision)?;
 let (refs,blobs)=Gather::new(|_k:ObjectKind,key:&str|remaining.remove(key).ok_or_else(bad)).collect_module(&record.closure.payload)?;
 if refs!=record.closure.objects||!remaining.is_empty(){return Err("RW_PROJECT_LIBRARY_CLOSURE_MISMATCH".into());}
 verify_nested_module_objects(&record.closure.payload,&blobs,&mut BTreeSet::new())?;
 if contains_generator_controls(&record.closure.payload){let revisions=module_recipe_records(&blobs)?;rw_material_system::material_graph::validate_material_module_generator_controls(&record.closure.payload,&BTreeMap::new(),&revisions).map_err(|e|format!("{}: {}",e.code,e.message))?;}
 for o in &refs{let path=source_path(o.kind,&o.key)?;let bytes=blobs.get(&o.key).ok_or_else(bad)?;if let Some((_,old))=read_verified(p,&path,bytes.len())?{if &old!=bytes{return Err("RW_PROJECT_LIBRARY_IMMUTABLE_CONFLICT".into());}}}
 for o in &refs{let path=source_path(o.kind,&o.key)?;let bytes=blobs.get(&o.key).ok_or_else(bad)?;if read_verified(p,&path,bytes.len())?.is_none(){write_verified(p,&path,bytes,None)?;}}
 verify_module_record(p,&record,&mut BTreeSet::new())?;verify_module_plans(p,&record.closure.payload,&blobs)?;Ok(record)
}
#[tauri::command]
pub async fn rw_project_library_list(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>)->Result<Snapshot,String>{crate::procedural_texture_preview::editor(&window)?;let r=repo(&window,&session)?;tauri::async_runtime::spawn_blocking(move||r.list()).await.map_err(|_|bad())?}
/// Read only the accepted root for on-demand preview. Never stage source objects.
#[tauri::command]
pub async fn rw_project_library_peek(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,entry_id:String,revision:String)->Result<Value,String>{
 crate::procedural_texture_preview::editor(&window)?;let r=repo(&window,&session)?;
 tauri::async_runtime::spawn_blocking(move||{let root=r.peek(&entry_id,&revision)?;if root.payload_contract!=PAYLOAD{return Err("RW_PROJECT_LIBRARY_PAYLOAD_UNSUPPORTED".into());}validate_payload(root.kind,&root.payload)?;Ok(json!({"schema":"rw.projectLibrary.preview/1","entryId":entry_id,"revision":revision,"kind":root.kind,"payload":root.payload}))}).await.map_err(|_|bad())?
}
#[tauri::command]
pub async fn rw_project_library_edit(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,expected:String,edit:Edit)->Result<Snapshot,String>{crate::procedural_texture_preview::editor(&window)?;let r=repo(&window,&session)?;tauri::async_runtime::spawn_blocking(move||r.edit(&expected,edit)).await.map_err(|_|bad())?}
#[tauri::command]
pub async fn rw_project_library_save(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,expected:String,replace:Option<String>,metadata:Metadata,kind:Kind,source_id:String,project:Value)->Result<Snapshot,String>{
 main(&window)?;let r=repo(&window,&session)?;let client=session.production_connection()?;if serde_json::to_vec(&project).map_err(|_|bad())?.len()>4*1024*1024{return Err(bad());}let payload=extract(&project,kind,&source_id)?;
 tauri::async_runtime::spawn_blocking(move||{let (refs,blobs)={let mut lock=client.lock().map_err(|_|bad())?;let p=lock.as_mut().ok_or_else(bad)?;let gathered=Gather::new(|k:ObjectKind,key:&str|fetch(p,k,key)).collect(kind,&payload)?;verify_scene(p,&payload)?;gathered};let root=Closure{schema:"rw.projectLibrary.closure/1".into(),kind,payload_contract:PAYLOAD.into(),payload,objects:refs};r.save(&expected,replace.as_deref(),metadata,&root,&blobs)}).await.map_err(|_|bad())?
}
/// Native interface projection for a callable revision. Ordinary material and
/// Generator preview/import remain typed and cannot accidentally stage a call.
fn module_interface(record:&rw_material_system::material_graph::SceneMaterialModuleRevision)->Result<Value,String>{
 use rw_material_system::material_graph::Socket;
 let revision=record.resolve().map_err(|e|format!("{}: {}",e.code,e.message))?;
 let port=|p:&rw_material_system::material_graph::MaterialModuleSocket|{let ty=match p.socket{Socket::Bundle=>"B.material",Socket::Scalar=>"V.scalar",Socket::Color=>"V.color3",Socket::Mask=>"V.mask",Socket::Normal=>"V.normalTS",Socket::FieldScalar=>"F.float",Socket::FieldColor=>"F.color3",Socket::FieldMask=>"F.mask",Socket::FieldNormal=>"F.normalTS",Socket::MetricMapping=>"C.mapping"};json!({"id":p.id,"type":ty,"required":p.required})};
 let interface=revision.interface();
 let mut receipt=json!({"schema":"rw.material.moduleInterface/1","entryId":record.entry_id,"revision":record.revision,"inputs":interface.inputs.iter().map(port).collect::<Vec<_>>(),"outputs":interface.outputs.iter().map(port).collect::<Vec<_>>(),"parameters":interface.parameters});
 if !interface.uniform_outputs.is_empty(){receipt["uniformOutputs"]=json!(interface.uniform_outputs);}
 Ok(receipt)
}
#[tauri::command]
pub async fn rw_project_library_module_interface(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,entry_id:String,revision:String)->Result<Value,String>{
 crate::procedural_texture_preview::editor(&window)?;let r=repo(&window,&session)?;
 tauri::async_runtime::spawn_blocking(move||module_interface(&r.material_module_revision(&entry_id,&revision)?)).await.map_err(|_|bad())?
}
/// Save Revision / Save to Library, not Publish Model. The typed payload
/// and exact resource closure are admitted by the authenticated native Host.
#[tauri::command]
pub async fn rw_project_library_module_save(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,expected:String,replace:Option<String>,metadata:Metadata,payload_json:String)->Result<Snapshot,String>{
 main(&window)?;let r=repo(&window,&session)?;let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{let draft=rw_material_system::material_graph::material_module_closure(&payload_json).map_err(|e|format!("{}: {}",e.code,e.message))?;let mut lock=client.lock().map_err(|_|bad())?;let p=lock.as_mut().ok_or_else(bad)?;let (closure,blobs)=seal_module(p,draft)?;r.save(&expected,replace.as_deref(),metadata,&closure,&blobs)}).await.map_err(|_|bad())?
}
/// Save explicit selection from the exact authored document, not a resolved
/// graph or a scene copy. No scene mutation or history change.
#[tauri::command]
pub async fn rw_project_library_module_save_selection(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,expected:String,replace:Option<String>,metadata:Metadata,document_json:String,document_sha256:String,selection:Vec<String>,extract_call_id:Option<String>,generator_ids:Option<Vec<String>>,generator_sources:Option<SceneGeneratorSources>)->Result<Snapshot,String>{
 main(&window)?;let r=repo(&window,&session)?;let client=session.production_connection()?;
 if document_json.len()>512*1024||lib::digest(document_json.as_bytes())!=document_sha256{return Err("PCS_EDIT_STALE".into());}
 tauri::async_runtime::spawn_blocking(move||{
  use rw_material_system::material_graph::{material_module_from_selection,material_module_from_extract_selection,edit_material_module_document,edit_material_module_document_with_sources,MaterialModuleCall,MaterialModuleEdit,SceneMaterialModuleRevision};
  let mut lock=client.lock().map_err(|_|bad())?;let p=lock.as_mut().ok_or_else(bad)?;
  let closure=(if let Some(sources)=generator_sources.as_ref(){
   let doc=rw_texture_engine::pcs::parse_candidate_json(&document_json).map_err(|e|e.to_string())?;
   let mut revisions=BTreeMap::new();
   let slots=doc.pointer("/controls/slots").and_then(Value::as_array).ok_or_else(bad)?;
   let mut seen=BTreeMap::<String,ModuleRecipeRevision>::new();let mut bytes=0usize;
   for i in sources.instances.iter().filter(|i|selection.contains(&i.id)&&slots.iter().any(|s|s["target"]["nodeId"]==i.id)){
    if i.definition.kind==SourceKind::System{
     let raw=rw_texture_engine::authoring_builtin_recipe_source(&i.definition.id).map_err(|e|e.to_string())?;
     if lib::digest(raw.as_bytes())!=i.definition.revision{return Err("PCS_REVISION".into());}
     continue;
    }
    let revision=if let Some(r)=seen.get(&i.definition.revision){r.clone()}else{
     let (key,record)=crate::texture_recipe_catalog::get(p,&format!("custom_{}",i.definition.revision))?;
     let r=ModuleRecipeRevision::from_record(&key,&record.to_string()).map_err(|e|e.to_string())?;
     bytes=bytes.checked_add(r.byte_len()).ok_or("PCS_BUDGET")?;if bytes>4*1024*1024||seen.len()>=96{return Err("PCS_BUDGET".into());}
     seen.insert(key,r.clone());r
    };revisions.insert(i.id.clone(),revision);
   }
   rw_material_system::material_graph::material_module_from_selection_with_generator_controls(&document_json,&selection,extract_call_id.is_some(),sources,&revisions)
  }else if extract_call_id.is_some(){material_module_from_extract_selection(&document_json,&selection)}else{material_module_from_selection(&document_json,&selection)}).map_err(|e|format!("{}: {}",e.code,e.message))?;
  let (closure,blobs)=seal_module(p,closure)?;
  if let Some(id)=extract_call_id{
   if replace.is_some(){return Err("MAT_MODULE_EXTRACT_NEW_ENTRY_REQUIRED".into());}
   let ids=generator_ids.ok_or("MAT_MODULE_EXTRACT_CONTEXT_REQUIRED")?;if ids.len()>1024{return Err(bad());}
   let generators=ids.iter().map(String::as_str).collect::<BTreeSet<_>>();if generators.len()!=ids.len(){return Err(bad());}
   // Disposable preflight only. The real exact pin is re-read by the ordinary
   // native scene transaction after CAS; the uncommitted record is not stored.
   let revision=lib::digest(&serde_json::to_vec(&closure).map_err(|_|bad())?);
   let entry_id=format!("le_{}",lib::digest(&serde_json::to_vec(&(&expected,&revision,&metadata)).map_err(|_|bad())?));
   let call=MaterialModuleCall{id,name:metadata.name.clone(),entry_id:entry_id.clone(),revision:revision.clone(),overrides:BTreeMap::new()};
   let proposed=SceneMaterialModuleRevision{entry_id,revision,closure:closure.clone()};
   let command=MaterialModuleEdit::Extract{call,selection};
   if let Some(sources)=generator_sources.as_ref(){if sources.instances.iter().map(|i|i.id.as_str()).collect::<BTreeSet<_>>()!=generators{return Err(bad());}edit_material_module_document_with_sources(&document_json,command,Some(proposed),sources).map_err(|e|format!("{}: {}",e.code,e.message))?;}
   else{edit_material_module_document(&document_json,command,Some(proposed),&generators).map_err(|e|format!("{}: {}",e.code,e.message))?;}
  }else if generator_ids.is_some(){return Err(bad());}
  r.save(&expected,replace.as_deref(),metadata,&closure,&blobs)
 }).await.map_err(|_|bad())?
}
#[tauri::command]
pub async fn rw_project_library_stage(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,entry_id:String,revision:String,copy_nonce:Option<String>)->Result<Value,String>{
 main(&window)?;if copy_nonce.as_ref().is_some_and(|n|!lib::hex64(n)){return Err(bad());}let r=repo(&window,&session)?;let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{let (root,mut remaining)=r.load(&entry_id,&revision)?;if root.payload_contract!=PAYLOAD{return Err("RW_PROJECT_LIBRARY_PAYLOAD_UNSUPPORTED".into());}
  let (refs,blobs)=Gather::new(|_k:ObjectKind,key:&str|remaining.remove(key).ok_or_else(bad)).collect(root.kind,&root.payload)?;if refs!=root.objects||!remaining.is_empty(){return Err("RW_PROJECT_LIBRARY_CLOSURE_MISMATCH".into());}
  let mut lock=client.lock().map_err(|_|bad())?;let p=lock.as_mut().ok_or_else(bad)?;
  // Preflight every existing immutable destination before any write. Any
  // staged objects are unreachable until the main document accepts a candidate.
  for o in &root.objects{let path=source_path(o.kind,&o.key)?;let bytes=blobs.get(&o.key).ok_or_else(bad)?;if let Some((_,old))=read_verified(p,&path,bytes.len())?{if old.as_slice()!=bytes.as_slice(){return Err("RW_PROJECT_LIBRARY_IMMUTABLE_CONFLICT".into());}}}
  for o in &root.objects{let path=source_path(o.kind,&o.key)?;let bytes=blobs.get(&o.key).ok_or_else(bad)?;if read_verified(p,&path,bytes.len())?.is_none(){write_verified(p,&path,bytes,None)?;}}
  verify_scene(p,&root.payload)?;
  let namespace=if root.payload.get("materialComposition").is_some(){if let Some(n)=&copy_nonce{lib::digest(format!("rw.projectLibrary.import/1\0{entry_id}\0{revision}\0{n}").as_bytes())}else{lib::digest(format!("rw.projectLibrary.import/1\0{entry_id}\0{revision}").as_bytes())}}else{lib::digest(format!("rw.projectLibrary.import/1\0{entry_id}\0{revision}").as_bytes())};
  // Stable per-entry/revision/authoring-row IDs. Native authority provides the
  // exact candidate payload; the Main Host performs the final scene admission.
  let ids=|rows:&Vec<Value>|->Result<BTreeMap<String,String>,String>{rows.iter().map(|row|{let id=row["id"].as_str().ok_or_else(bad)?;Ok((id.to_owned(),lib::digest(format!("{namespace}\0{id}").as_bytes())))}).collect()};
  let generator_tokens=ids(array(&root.payload["generatorSources"],"instances")?)?;let texture_tokens=ids(array(&root.payload["textureDrafts"],"assets")?)?;
  let graph=remap_graph(&root.payload,&namespace,&generator_tokens)?;
  let mut receipt=json!({"schema":"rw.projectLibrary.stage/1","entryId":entry_id,"revision":revision,"kind":root.kind,"payload":root.payload,"materialToken":namespace,"generatorTokens":generator_tokens,"textureTokens":texture_tokens});
  if let Some(graph)=graph{receipt["remappedComposition"]=graph;if let Some(n)=copy_nonce{receipt["copyNonce"]=json!(n);}}Ok(receipt)
 }).await.map_err(|_|bad())?
}
#[cfg(test)]mod tests{use super::*;#[test]fn capture_does_not_copy_assignments_or_unrelated_sources(){let p=json!({"userMaterials":[{"id":"user:steel","name":"Steel","category":"Scene","color":"#bbbbbb","metallic":1.0,"roughness":0.3,"clearcoat":0.0},{"id":"user:other","name":"Other","category":"Scene","color":"#bbbbbb","metallic":0.0,"roughness":0.5,"clearcoat":0.0}],"assignments":[{"objectId":"o","materialId":"user:steel"}]});let root=extract(&p,Kind::Material,"user:steel").unwrap();assert_eq!(root["userMaterials"].as_array().unwrap().len(),1);assert!(root.get("assignments").is_none());assert!(Gather::new(|_:ObjectKind,_:&str|panic!("no dependencies")).collect(Kind::Material,&root).unwrap().0.is_empty());assert!(extract(&p,Kind::Material,"user:missing").is_err());}}

#[cfg(test)]
mod pcs_library_tests {
 use super::*;
 #[test]
 fn pcs_material_library_project_module_transitive_exact_object_closure(){
  fn record(mut recipe:Value,id:char)->(String,Vec<u8>){recipe["id"]=json!(format!("graph_{}",id.to_string().repeat(32)));recipe.as_object_mut().unwrap().remove("presentation");let r=json!({"schema":"rw.texture.recipeRevision/1","name":"Exact module fixture","recipe":recipe});let bytes=serde_json::to_vec(&r).unwrap();(lib::digest(&bytes),bytes)}
  let (leaf_key,leaf)=record(serde_json::from_str(include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/CIRCLE_OUTLINE.json")).unwrap(),'a');
  let wrapper=json!({"schema":"rw.texture.recipe/0.4","domain":"texture2d","id":"wrapper","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[{"id":"mainRadius","type":"U.float","quantity":"length","unit":"mm","visibility":"public","default":20,"min":0}],"dependencies":{"child":{"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{leaf_key}"),"acceptedRevision":1}}},"nodes":[{"id":"nested","op":"recipe.call@1","inputs":{"recipe":{"dependency":"child"},"p.mainRadius":{"control":{"local":{"kind":"literal","value":15},"source":{"kind":"param","paramId":"mainRadius"}}}}}],"outputs":[{"id":"result","semantic":"mask","encoding":"data16.r","source":{"node":"nested","port":"result"}}]});
  let (root_key,root)=record(wrapper,'b');let id=format!("gi_{}","c".repeat(32));
  let payload=json!({"schema":"rw.material.module/1","graph":{"schema":"rw.scene.materialComposition/4","nodes":[{"id":"invert","operation":{"operator":"mask.invert@1"}}],"edges":[{"from":{"node":format!("generator/{id}"),"port":"raw:F.mask:result"},"to":{"node":"operator/invert","port":"a"},"conversion":{"policy":"fieldSample@1"}}],"controls":{"nodes":[],"parameters":[],"slots":[]},"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":[{"id":id,"name":"Project","definition":{"kind":"project","id":format!("graph_{}","b".repeat(32)),"revision":root_key},"overrides":{},"seed":0,"tileSizeMm":[100,100],"width":64,"height":64}],"connections":[]}},"inputs":[],"outputs":[{"id":"mask","endpoint":{"node":"operator/invert","port":"mask"}}]});
  let records=BTreeMap::from([(root_key.clone(),root.clone()),(leaf_key.clone(),leaf.clone())]);
  let (refs,blobs)=Gather::new(|_:ObjectKind,key:&str|records.get(key).cloned().ok_or_else(bad)).collect_module(&payload).unwrap();assert_eq!(refs.len(),2);assert_eq!(blobs,records);
  // Cached subtree height is checked against every incoming path, including
  // the existing library depth boundary. No second object read is required.
  let mut reads=0;
  {
   let mut gather=Gather::new(|_:ObjectKind,key:&str|{reads+=1;records.get(key).cloned().ok_or_else(bad)});
   assert_eq!(gather.visit(ObjectKind::RecipeRevision,&root_key,0).unwrap(),1);
   assert_eq!(gather.visit(ObjectKind::RecipeRevision,&root_key,15).unwrap(),1);
   assert!(gather.visit(ObjectKind::RecipeRevision,&root_key,16).unwrap_err().contains("CYCLE_OR_DEPTH"));
   assert_eq!(gather.visit(ObjectKind::RecipeRevision,&leaf_key,16).unwrap(),0);
  }
  assert_eq!(reads,2);
  // Exact historical pin is not HEAD. Verify the complete immutable object
  // set through the real repository and the same in-memory admission walk.
  let mut closure=rw_material_system::material_graph::material_module_closure(&payload.to_string()).unwrap();closure.objects=refs.clone();
  let revision=lib::digest(&serde_json::to_vec(&closure).unwrap());
  let dir=std::env::temp_dir().join(format!("rw_project_module_closure_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let repo=Repository::for_project(&dir,"module-fixture").unwrap();let meta=Metadata{name:"Module".into(),folder_id:None,tags:vec![],description:String::new()};
  let initial=repo.list().unwrap();let saved=repo.save(&initial.etag,None,meta.clone(),&closure,&records).unwrap();let entry=&saved.catalog.entries[0];assert_eq!(entry.revision,revision);
  let mut next=closure.clone();next.payload["graph"]["generatorSources"]["instances"][0]["seed"]=json!(7);
  let updated=repo.save(&saved.etag,Some(&entry.id),meta,&next,&records).unwrap();assert_ne!(updated.catalog.entries[0].revision,revision);
  let (historical,bytes)=repo.load_material_module(&entry.id,&revision).unwrap();assert_eq!(historical.closure,closure);assert_eq!(bytes,records);
  verify_module_objects(&historical,&bytes,&mut BTreeSet::new()).unwrap();
  let mut incomplete=bytes.clone();incomplete.remove(&leaf_key);assert!(verify_module_objects(&historical,&incomplete,&mut BTreeSet::new()).is_err());
  let mut bad_record=historical.clone();bad_record.closure.objects.retain(|r|r.key!=leaf_key);bad_record.revision=lib::digest(&serde_json::to_vec(&bad_record.closure).unwrap());assert!(verify_module_objects(&bad_record,&bytes,&mut BTreeSet::new()).is_err());
  std::fs::remove_dir_all(&dir).unwrap();
  assert!(Gather::new(|_:ObjectKind,key:&str|if key==root_key.as_str(){Ok(root.clone())}else{Err(bad())}).collect_module(&payload).is_err());
  assert!(Gather::new(|_:ObjectKind,key:&str|if key==leaf_key.as_str(){Ok(b"tampered".to_vec())}else{Ok(root.clone())}).collect_module(&payload).is_err());
  let mut wrong=payload.clone();wrong["graph"]["generatorSources"]["instances"][0]["definition"]["id"]=json!(format!("graph_{}","d".repeat(32)));assert!(Gather::new(|_:ObjectKind,key:&str|records.get(key).cloned().ok_or_else(bad)).collect_module(&wrong).is_err());
 }
 fn source()->Value{
  let graph:Value=serde_json::from_str(include_str!("../../engine/rw_material_system/resources/pcs_candidates/SHARED_MATERIAL_BLEND.json")).unwrap();
  json!({"userMaterials":[{"id":"user:result","name":"Mixed","category":"Scene","color":"#ffffff","metallic":0.0,"roughness":0.5,"clearcoat":0.0},{"id":"user:other","name":"Other","category":"Scene","color":"#ffffff","metallic":0.0,"roughness":0.5,"clearcoat":0.0}],"assignments":[{"objectId":"o","materialId":"user:other"}],"materialComposition":graph})
 }
 #[test]
 fn pcs_material_library_closed_slice_and_native_remap(){
  let mut p=source();let original=p["materialComposition"].clone();
  p["materialComposition"]["nodes"].as_array_mut().unwrap().push(json!({"id":"unused","operation":{"operator":"value.float@1","value":0.1}}));
  p["materialComposition"]["controls"]["parameters"].as_array_mut().unwrap().push(json!({"id":"unusedParam","type":"U.float","quantity":"scalar","visibility":"internal","default":0.3}));
  let before=p.clone();let root=extract(&p,Kind::Material,"user:result").unwrap();assert_eq!(p,before);
  assert_eq!(root["materialComposition"],original);assert_eq!(root["userMaterials"].as_array().unwrap().len(),1);assert!(root.get("assignments").is_none());
  let ns="a".repeat(64);let new=remap_graph(&root,&ns,&BTreeMap::new()).unwrap().unwrap();
  assert_ne!(new["nodes"][0]["id"],original["nodes"][0]["id"]);
  assert_eq!(new["edges"][2]["to"]["node"],json!(format!("material/user:lib-{ns}")));
  assert_eq!(new["controls"]["slots"][2]["control"]["source"]["ast"],original["controls"]["slots"][2]["control"]["source"]["ast"]);
  assert_eq!(new["controls"]["slots"][2]["control"]["source"]["refs"]["r"]["paramId"],new["controls"]["parameters"][0]["id"]);
  let user=format!("user:lib-{ns}");
  let a=rw_material_system::material_graph::prepare_material_candidate(&original.to_string(),&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();
  let b=rw_material_system::material_graph::prepare_material_candidate(&new.to_string(),&BTreeSet::from([user.as_str()]),&BTreeSet::new(),&BTreeSet::new()).unwrap();
  assert_eq!(a.nodes.len(),b.nodes.len());for (a,b) in a.nodes.iter().zip(&b.nodes){assert_eq!(a.operation,b.operation);assert_eq!(a.locals,b.locals);}
  assert_eq!(Gather::new(|_:ObjectKind,_:&str|panic!("no dependencies")).collect(Kind::Material,&root).unwrap().0.len(),0);
  let mut tampered=root.clone();tampered["materialComposition"]["nodes"].as_array_mut().unwrap().push(json!({"id":"unreachable","operation":{"operator":"value.float@1","value":0.1}}));assert!(validate_payload(Kind::Material,&tampered).is_err());
  p["materialComposition"]["edges"][0]["from"]["node"]=json!("material/user:other");assert_eq!(extract(&p,Kind::Material,"user:result").unwrap_err(),"MAT_GRAPH_LIBRARY_EXTERNAL_MATERIAL");
 }
 #[test]
 fn pcs_material_library_standalone_generator_captures_control_closure(){
  let g=format!("gi_{}","a".repeat(32));let mut p=source();
  p["generatorSources"]=json!({"schema":"rw.scene.generatorSources/1","instances":[{"id":g,"name":"Controlled","definition":{"kind":"project","id":"graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","revision":"a".repeat(64)},"overrides":{"radius":12.0},"seed":0,"tileSizeMm":[100.0,100.0],"width":64,"height":64}],"connections":[]});
  let d=&mut p["materialComposition"];
  d["controls"]["parameters"].as_array_mut().unwrap().push(json!({"id":"radius","type":"U.float","quantity":"length","visibility":"internal","default":25.0,"unit":"mm"}));
  d["controls"]["slots"].as_array_mut().unwrap().push(json!({"target":{"nodeId":g,"portId":"parameter:radius"},"control":{"local":{"kind":"literal","value":12.0},"source":{"kind":"param","paramId":"radius"}}}));
  let root=extract(&p,Kind::Generator,&g).unwrap();assert_eq!(root["materialComposition"]["nodes"],json!([]));assert_eq!(root["materialComposition"]["controls"]["parameters"].as_array().unwrap().len(),1);assert_eq!(root["userMaterials"],json!([]));
  let new=remap_graph(&root,&"b".repeat(64),&BTreeMap::from([(g.clone(),"c".repeat(64))])).unwrap().unwrap();
  assert_eq!(new["controls"]["slots"][0]["target"]["nodeId"],format!("gi_{}","c".repeat(32)));assert_eq!(new["controls"]["slots"][0]["control"]["source"]["paramId"],new["controls"]["parameters"][0]["id"]);assert_eq!(new["controls"]["slots"][0]["control"]["local"],json!({"kind":"literal","value":12.0}));
 }
 #[test]
 fn pcs_material_library_module_closure_remaps_calls_not_exact_pins(){
  use rw_material_system::material_graph::{material_module_closure,prepare_material_candidate};
  let mut p=source();let mut child=p["materialComposition"].clone();child["edges"].as_array_mut().unwrap().retain(|e|e["to"]["node"]!="material/user:result");
  child["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|r|r["id"]=="mix").unwrap()["visibility"]=json!("public");
  let closure=|graph:&Value,inputs:Value|{let payload=json!({"schema":"rw.material.module/1","graph":graph,"inputs":inputs,"outputs":[{"id":"bundle","endpoint":{"node":"operator/blend","port":"material"}}]});let c=material_module_closure(&payload.to_string()).unwrap();let key=lib::digest(&serde_json::to_vec(&c).unwrap());(key,c)};
  let (first_key,first)=closure(&child,json!([]));let mut second_graph=child.clone();second_graph["edges"].as_array_mut().unwrap().retain(|e|e["to"]["port"]!="base");let (second_key,second)=closure(&second_graph,json!([{"id":"base","endpoint":{"node":"operator/blend","port":"base"}}]));
  child["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|r|r["id"]=="mix").unwrap()["default"]=json!(0.7);let (unused_key,unused)=closure(&child,json!([]));
  let entry=format!("le_{}","d".repeat(64));
  p["materialComposition"]=json!({"schema":"rw.scene.materialComposition/4","nodes":[],"controls":{"nodes":[],"slots":[],"parameters":[]},"edges":[{"from":{"node":"module/first","port":"bundle"},"to":{"node":"module/second","port":"base"}},{"from":{"node":"module/second","port":"bundle"},"to":{"node":"material/user:result","port":"bundle"}},{"from":{"node":"module/unused","port":"bundle"},"to":{"node":"material/user:other","port":"bundle"}}],"moduleCalls":[{"id":"first","name":"First","entryId":entry,"revision":first_key,"overrides":{"mix":0.125}},{"id":"second","name":"Second","entryId":entry,"revision":second_key,"overrides":{}},{"id":"unused","name":"Unused","entryId":entry,"revision":unused_key,"overrides":{}}],"moduleRevisions":[{"entryId":entry,"revision":first_key,"closure":first},{"entryId":entry,"revision":second_key,"closure":second},{"entryId":entry,"revision":unused_key,"closure":unused}]});
  p["materialComposition"]["controls"]["parameters"]=json!([{"id":"shared","type":"U.float","quantity":"coverage","visibility":"internal","unit":"ratio","default":0.625}]);
  p["materialComposition"]["controls"]["slots"]=json!([{"target":{"nodeId":"first","portId":"parameter:mix"},"control":{"local":{"kind":"literal","value":0.125},"source":{"kind":"param","paramId":"shared"}}}]);
  let root=extract(&p,Kind::Material,"user:result").unwrap();let graph=&root["materialComposition"];
  assert_eq!(graph["moduleCalls"].as_array().unwrap().len(),2);assert_eq!(graph["moduleRevisions"].as_array().unwrap().len(),2);assert_eq!(graph["moduleCalls"][0]["overrides"],json!({"mix":0.125}));
  let ns="e".repeat(64);let new=remap_graph(&root,&ns,&BTreeMap::new()).unwrap().unwrap();let user=format!("user:lib-{ns}");
  assert_eq!(new["moduleRevisions"],graph["moduleRevisions"]);assert_ne!(new["moduleCalls"][0]["id"],graph["moduleCalls"][0]["id"]);
  assert_eq!(new["controls"]["slots"][0]["target"]["nodeId"],new["moduleCalls"][0]["id"]);
  assert_eq!(new["controls"]["slots"][0]["control"]["source"]["paramId"],new["controls"]["parameters"][0]["id"]);
  assert_eq!(new["edges"][0]["from"]["node"],format!("module/{}",new["moduleCalls"][0]["id"].as_str().unwrap()));
  assert_eq!(new["edges"][0]["to"]["node"],format!("module/{}",new["moduleCalls"][1]["id"].as_str().unwrap()));
  assert!(prepare_material_candidate(&new.to_string(),&BTreeSet::from([user.as_str()]),&BTreeSet::new(),&BTreeSet::new()).is_ok());
  let mut broken=root.clone();broken["materialComposition"]["moduleRevisions"].as_array_mut().unwrap().pop();assert!(validate_payload(Kind::Material,&broken).is_err());
  let mut broken=root.clone();broken["materialComposition"]["moduleRevisions"][0]["closure"]["payload"]["graph"]["controls"]["parameters"][0]["default"]=json!(0.9);assert!(validate_payload(Kind::Material,&broken).is_err());
 }

}
