//! Canonical draft admission, reachable multi-owner compilation and shared preview/scene ingress.
//! No effect-specific material, authoring mutation or separate renderer.
use rw_material_system::{material_graph::{Document,Definition,Instance,Node,Edge,Endpoint,Operator,Channel,FieldKind,UnifiedGraph,MATERIAL_PORTS,generator_field_port},material_ir::{Constant,Source},generator_sources::{SceneGeneratorSources,GeneratorConnection,GeneratorInstance},project_textures::ProjectTextureBinding};
use rw_pilot_client::PilotClient;
use crate::live_generator_runtime::{CompositionSample,CompositionDemand};
use crate::material_workspace_compiled::ordinary_lane_off;
use serde::Deserialize;
use serde_json::{Value,json};
use std::collections::{BTreeSet,BTreeMap};
use rw_texture_compiler::{TextureCompilerService,AuthoredMaterialBatch};
use rw_material_system::smart_bundle::{self,Bundle};

#[derive(Clone,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct Preview {pub material_id:String,pub project:Value}
fn diag(e:rw_material_system::contracts::Diagnostic)->String{format!("{}: {}: {}",e.code,e.path,e.message)}
fn sources(p:&Value)->Result<SceneGeneratorSources,String>{
 let d=if let Some(v)=p.get("generatorSources"){serde_json::from_value(v.clone()).map_err(|_|"USS_SOURCE_SCHEMA")?}else{SceneGeneratorSources::default()};
 let users=p["userMaterials"].as_array().ok_or("MAT_GRAPH_USERS")?.iter().filter_map(|m|m["id"].as_str()).collect();
 let bindings:Vec<ProjectTextureBinding>=if let Some(v)=p.pointer("/textureDrafts/bindings"){serde_json::from_value(v.clone()).map_err(|_|"MAT_GRAPH_BINDINGS")?}else{vec![]};
 d.validate(&users,&bindings)?;Ok(d)
}
fn demand(doc:&Document)->BTreeMap<String,Vec<CompositionDemand>>{
 let mut result:BTreeMap<String,Vec<CompositionDemand>>=BTreeMap::new();
 for d in &doc.definitions{for n in &d.nodes{match &n.operation{Operator::Generator{instance_id:Some(i),output_id:Some(o),field_type}=>result.entry(i.clone()).or_default().push((o.clone(),*field_type,None)),Operator::StaticImage{source_id,field_type}=>result.entry(source_id.clone()).or_default().push(("image".into(),*field_type,None)),Operator::ProjectedGenerator{instance_id:i,output_id:o,projection}=>result.entry(i.clone()).or_default().push((o.clone(),if *projection==rw_material_system::material_ir::FieldProjection::Rgb{FieldKind::Color}else{FieldKind::Scalar},Some(*projection))),_=>{}}}}
 // Keep distinct output/kind/projection requests; identical requests across
 // owners or aliases must not multiply source admission work.
 for ports in result.values_mut(){let mut seen=Vec::new();ports.retain(|p|{if seen.contains(p){false}else{seen.push(p.clone());true}});}
 result
}
/// Finish a private projection, never an authoring document. Keep exactly
/// the node closure of the material output plus any named roots (or the
/// selected Inspector/Uniform proof root). Shape may have built disposable
/// helper expressions; they must not inflate admitted source demand.
fn projected_document<'a>(material:&str,definition:&str,nodes:Vec<Node>,edges:Vec<Edge>,roots:impl IntoIterator<Item=&'a str>)->Result<Document,String>{
 let mut doc=Document{schema:rw_material_system::material_graph::SCHEMA.into(),definitions:vec![Definition{id:definition.into(),nodes,edges}],instances:vec![Instance{material_id:material.into(),definition_id:definition.into(),overrides:vec![]}]};
 // Do not conceal malformed generated structure by dropping it first.
 doc.validate().map_err(diag)?;
 let d=&mut doc.definitions[0];let ids=d.nodes.iter().map(|n|n.id.as_str()).collect::<BTreeSet<_>>();
 let mut parents=BTreeMap::<&str,Vec<&str>>::new();for e in &d.edges{parents.entry(e.to.node.as_str()).or_default().push(e.from.node.as_str());}
 let mut pending=roots.into_iter().map(str::to_owned).collect::<Vec<_>>();let mut keep=BTreeSet::<String>::new();
 if pending.is_empty(){return Err("MAT_GRAPH_PROJECTION_ROOT".into());}
 while let Some(node)=pending.pop(){if !ids.contains(node.as_str()){return Err("MAT_GRAPH_PROJECTION_ROOT".into());}if !keep.insert(node.clone()){continue;}if let Some(p)=parents.get(node.as_str()){pending.extend(p.iter().map(|s|(*s).to_owned()));}}
 drop(parents);drop(ids);
 d.nodes.retain(|n|keep.contains(&n.id));d.edges.retain(|e|keep.contains(&e.to.node)&&keep.contains(&e.from.node));
 doc.validate().map_err(diag)?;Ok(doc)
}
/// A disposable, typed image lease descriptor. Logical shelf identity, file path,
/// and binding-local mapping are not source identity. No synthetic persisted
/// Generator, publication, or implicit replacement of the original PNG.
#[derive(Clone,Debug)]
struct StaticGraphImage {
 asset:rw_material_system::project_textures::ProjectTextureAsset,
 binding:ProjectTextureBinding,
 kind:FieldKind,
 key:String,
}
impl StaticGraphImage {
 fn new(project:&Value,row:&Value)->Result<Self,String>{
  use rw_material_system::project_textures::{ProjectTextureAsset,ProjectTextureDrafts,validate_project_texture_assets};
  let binding:ProjectTextureBinding=serde_json::from_value(row.clone()).map_err(|_|"MAT_GRAPH_IMAGE_BINDING")?;
  let mut assets=project.pointer("/textureDrafts/assets").and_then(Value::as_array).ok_or("MAT_GRAPH_IMAGE_ASSET")?.iter().filter(|a|a["id"].as_str()==Some(binding.asset_id.as_str()));
  let asset:ProjectTextureAsset=serde_json::from_value(assets.next().ok_or("MAT_GRAPH_IMAGE_ASSET")?.clone()).map_err(|_|"MAT_GRAPH_IMAGE_ASSET")?;
  if assets.next().is_some(){return Err("MAT_GRAPH_IMAGE_ASSET_DUPLICATE".into());}
  validate_project_texture_assets(&ProjectTextureDrafts{assets:vec![asset.clone()],bindings:vec![binding.clone()],scene_sets:vec![]},&BTreeSet::from([binding.material_id.clone()]),false).map_err(diag)?;
  let allowed=if let Some(source)=&asset.workspace_source{source.allows(&binding.input,&binding.channels)}else{
   let semantic=match asset.descriptor.color_encoding.as_str(){"srgb"=>"importColor","data"=>"importData",_=>return Err("MAT_GRAPH_IMAGE_ROLE".into())};
   let encoding=format!("png{}.c{}",asset.descriptor.bit_depth,asset.descriptor.channels);
   rw_material_system::project_textures::imported_png_allows(semantic,&encoding,&binding.input,&binding.channels)
  };
  if !allowed{return Err("MAT_GRAPH_IMAGE_ROLE".into());}
  let kind=match binding.input.as_str(){"base_color"|"emission_color"=>FieldKind::Color,"base_metalness"|"specular_roughness"|"coat_weight"=>FieldKind::Scalar,"geometry_normal"=>FieldKind::Normal,_=>return Err("MAT_GRAPH_IMAGE_ROLE".into())};
  let identity=json!(["rw.material.staticImageLease/1",&asset.workspace_source,&asset.image_sha256,&asset.descriptor,kind.field_type(),&binding.channels]);
  let digest=crate::procedural_texture_production::hash(identity.to_string().as_bytes());
  Ok(Self{asset,binding,kind,key:format!("si_{}",&digest[7..])})
 }
 fn mapping(&self)->Operator{
  use rw_material_system::{generator_sources::GeneratorAddressMode,project_textures::TextureAddressMode};
  let b=&self.binding;let uv=b.uv_transform.unwrap_or_default();
  let address=match b.address_mode{None=>GeneratorAddressMode::Wrap,Some(TextureAddressMode::Clamp)=>GeneratorAddressMode::Clamp,Some(TextureAddressMode::Mirror)=>GeneratorAddressMode::Mirror};
  Operator::Metric{repeat_mm:[b.repeat_mm,b.repeat_v()],rotation_deg:uv.rotation_deg,offset_u:uv.offset_u,offset_v:uv.offset_v,address}
 }
 fn sample_operation(&self)->Result<Operator,String>{
  let b=&self.binding;
  if let Some(t)=b.value_transform{let (factor,bias)=t.coefficients(&b.input).map_err(diag)?;return Ok(Operator::BindingSample{field_type:self.kind,factor,bias});}
  if let Some(s)=b.normal_strength{return Ok(Operator::BindingSample{field_type:self.kind,factor:s as f32,bias:0.});}
  Ok(Operator::Sample{field_type:self.kind})
 }
 fn identity(&self)->Value{json!([self.asset.workspace_source,self.asset.image_sha256,self.asset.descriptor,self.kind.field_type(),self.binding.channels])}
 fn check_demand(&self,ports:&[CompositionDemand])->Result<(),String>{
  if ports.is_empty()||ports.iter().any(|(id,kind,projection)|id!="image"||*kind!=self.kind||projection.is_some()){return Err("MAT_GRAPH_IMAGE_DEMAND".into());}Ok(())
 }
 fn plan(&self,png:&[u8],cancel:impl Fn()->bool+Copy)->Result<rw_texture_engine::Plan,String>{
  use rw_texture_engine::{ResourceRef,ResolvedImage};
  if cancel(){return Err("PT_CANCELLED".into());}
  if crate::procedural_texture_production::hash(png).get(7..)!=Some(self.asset.image_sha256.as_str()){return Err("MAT_GRAPH_IMAGE_HASH_MISMATCH".into());}
  let (operation,interpretation,semantic,encoding)=match self.kind{
   FieldKind::Color=>("image.sampleColor@1","COLOR","color","srgb8.rgb"),
   FieldKind::Scalar=>("image.sampleScalar@1","DATA","data","data16.r"),
   FieldKind::Normal=>("image.sampleNormal@1","NORMAL","normalTS","normal8.rgb"),
   FieldKind::Mask=>return Err("MAT_GRAPH_IMAGE_ROLE".into()),
  };
  let uid=format!("rw_static_image_{}",&self.key[3..]);
  let pin=ResourceRef{scope:"SELF".into(),resource_uid:uid.clone(),accepted_revision:1,library_uid:None};
  let image_uid=format!("{uid}_png");
  let image_pin=ResourceRef{resource_uid:image_uid.clone(),..pin.clone()};
  let image=ResolvedImage::decode(image_pin,png,interpretation,cancel).map_err(|e|e.to_string())?;
  // Nearest at the exact original texel centers; no resize, no authoring UV
  // transform here. Material IR applies the binding's metric mapping later.
  let mut inputs=json!({"image":{"dependency":"source"},"uv":{"node":"uv","port":"out"},"interpolation":{"value":"nearest"},"boundary":{"value":"wrap"}});
  if self.kind==FieldKind::Scalar{inputs["channel"]=json!({"value":self.binding.channels});}
  let recipe=json!({"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"staticImage","tile":{"defaultSizeMm":[1000,1000],"boundary":"wrap"},"parameters":[],"dependencies":{"source":{"kind":"IMAGE","ref":{"scope":"SELF","resourceUid":image_uid,"acceptedRevision":1}}},"nodes":[{"id":"uv","op":"coord.uv@1","inputs":{}},{"id":"sample","op":operation,"inputs":inputs}],"outputs":[{"id":"image","semantic":semantic,"encoding":encoding,"source":{"node":"sample","port":"out"}}]});
  let instance=json!({"schema":"rw.texture.instance/0.1","recipeRef":{"scope":"SELF","resourceUid":uid,"acceptedRevision":1},"overrides":{},"seed":0,"tileSizeMm":[1000,1000],"bake":{"width":self.asset.descriptor.width,"height":self.asset.descriptor.height,"profile":"rw.pt.cpu.production/1","outputs":["image"]}});
  let recipe=rw_texture_engine::parse_recipe(&recipe.to_string()).map_err(|e|e.to_string())?;
  let instance=rw_texture_engine::parse_instance(&instance.to_string()).map_err(|e|e.to_string())?;
  let plan=rw_texture_engine::prepare_with_images(&recipe,&instance,&pin,&BTreeMap::from([("source".into(),image)])).map_err(|e|e.to_string())?;
  if plan.selected_output("image")!=Some((semantic,encoding,self.kind.field_type())){return Err("MAT_GRAPH_IMAGE_TYPE".into());}Ok(plan)
 }
 fn local_plan(&self,cancel:impl Fn()->bool+Copy)->Result<rw_texture_engine::Plan,String>{
  use rw_material_system::{resources::TextureResourceProvider,contracts::{PinnedTextureRef,ResourceScope},project_textures::{imported_source_provider,MAX_ENCODED_BYTES}};
  if cancel(){return Err("PT_CANCELLED".into());}
  let provider=imported_source_provider(&self.asset).map_err(diag)?;
  let reference=PinnedTextureRef{scope:ResourceScope::Self_,library_uid:None,resource_uid:self.asset.id.clone(),accepted_revision:1};
  let payload=provider.resolve_texture(&reference,MAX_ENCODED_BYTES).map_err(diag)?;
  if payload.reference!=reference||payload.image_sha256!=self.asset.image_sha256||payload.metadata!=self.asset.descriptor{return Err("MAT_GRAPH_IMAGE_RECEIPT_MISMATCH".into());}
  self.plan(payload.bytes.as_ref(),cancel)
 }
 fn load(&self,pilot:&mut PilotClient,cancel:impl Fn()->bool+Copy)->Result<rw_texture_engine::Plan,String>{
  use rw_material_system::resources::TextureResourceProvider;
  use crate::material_workspace_texture::{VerifiedWorkspaceBundle,WorkspaceTextureRef};
  if cancel(){return Err("PT_CANCELLED".into());}
  let Some(source)=self.asset.workspace_source.as_ref() else{return self.local_plan(cancel);};
  let bytes=crate::material_texture_storage::fetch(pilot,&source.bundle_key)?;
  let bundle=VerifiedWorkspaceBundle::new(bytes,&source.bundle_key)?;
  let reference=WorkspaceTextureRef{bundle_key:source.bundle_key.clone(),output:source.output.clone()};
  let actual=bundle.scene_receipt(&reference,&self.binding.input,&self.binding.channels)?;
  if actual.workspace_source!=self.asset.workspace_source||actual.image_sha256!=self.asset.image_sha256||actual.descriptor!=self.asset.descriptor{return Err("MAT_GRAPH_IMAGE_RECEIPT_MISMATCH".into());}
  let (binding,provider)=bundle.resolve(&reference,&self.binding.input,&self.binding.channels,80*1024*1024)?;
  let payload=provider.resolve_texture(&binding.reference,80*1024*1024).map_err(diag)?;
  if payload.reference!=binding.reference||payload.descriptor_content_hash!=binding.content_hash||payload.image_sha256!=self.asset.image_sha256||payload.metadata!=binding.descriptor().map_err(diag)?{return Err("MAT_GRAPH_IMAGE_RECEIPT_MISMATCH".into());}
  drop(bundle);
  self.plan(payload.bytes.as_ref(),cancel)
 }
}
/// Only demanded, supported descriptors enter admission. Invalid unused
/// sources do not poison independent Inspector rows. Source keys are full
/// hashes; equality is checked on a duplicate, not presumed from the hash.
fn static_graph_images(project:&Value,demanded:&BTreeMap<String,Vec<CompositionDemand>>)->Result<BTreeMap<String,StaticGraphImage>,String>{
 let mut images=BTreeMap::<String,StaticGraphImage>::new();
 if !demanded.keys().any(|id|id.starts_with("si_")){return Ok(images);}
 if let Some(rows)=project.pointer("/textureDrafts/bindings").and_then(Value::as_array){for row in rows{
  let Ok(image)=StaticGraphImage::new(project,row) else{continue;};
  if !demanded.contains_key(&image.key){continue;}
  if let Some(prior)=images.get(&image.key){if prior.identity()!=image.identity(){return Err("MAT_GRAPH_IMAGE_IDENTITY_COLLISION".into());}}else{images.insert(image.key.clone(),image);}
 }}Ok(images)
}
type PcsRevision=rw_texture_engine::pcs::ResolvedPcsRecipeRevision;
use crate::texture_composite_host::PcsReadCache;
// Exact records only, under the existing authenticated Pilot connection.
fn generator_context_cached(p:&Value,pilot:&mut PilotClient,extra:Option<&str>,cache:&mut PcsReadCache)->Result<(BTreeMap<String,PcsRevision>,Vec<PcsRevision>),String>{
 let s=sources(p)?;let mut targets=BTreeSet::new();
 if let Some(slots)=p.pointer("/materialComposition/controls/slots").and_then(Value::as_array){for slot in slots{if slot["target"]["portId"].as_str().is_some_and(|p|p.starts_with("parameter:")){targets.insert(slot["target"]["nodeId"].as_str().ok_or("PCS_MATERIAL_SLOT")?.to_owned());}}}
 if let Some(id)=extra{targets.insert(id.to_owned());}
 // Module public controls use the same qualified port convention, but their
 // exact revision is scene-owned and must never be looked up as a Generator.
 if let Some(calls)=p.pointer("/materialComposition/moduleCalls").and_then(Value::as_array){for call in calls{if let Some(id)=call["id"].as_str(){targets.remove(id);}}}
 if targets.len()>128{return Err("PCS_BUDGET".into());}
 let mut roots=BTreeMap::new();let mut closure=BTreeMap::new();// Scoped to this authenticated operation; no cross-session cache.
 let mut fetch=|key:&str|cache.read(key,|key|crate::generator_storage::read_exact_pcs_record(pilot,key));
 for id in targets{
  let i=s.instances.iter().find(|i|i.id==id).ok_or("PCS_SOURCE_MISSING")?;
  if i.definition.kind==rw_material_system::generator_sources::SourceKind::System{
   let raw=rw_texture_engine::authoring_builtin_recipe_source(&i.definition.id).map_err(|e|e.to_string())?;
   if pcs_sha(raw)!=i.definition.revision{return Err("PCS_REVISION".into());}
   continue;
  }
  let key=i.definition.revision.clone();let record=fetch(&key)?;
  crate::texture_recipe_catalog::validate_record(&key,&record)?;
  let revision=PcsRevision::from_record(&key,&record.to_string()).map_err(|e|e.to_string())?;
  if revision.recipe_id()!=i.definition.id{return Err("PCS_REVISION".into());}
  let inputs=crate::texture_composite_host::collect_pcs_revisions(&crate::texture_recipe_catalog::deps(&record)?,&mut fetch,||false)?;
  for child in inputs{closure.entry(child.key().to_owned()).or_insert(child);}
  roots.insert(id,revision);
 }
 drop(fetch);
 let mut all=closure.into_values().collect::<Vec<_>>();
 extend_module_context(pilot,p.get("materialComposition"),&roots,&mut all)?;
 Ok((roots,all))
}
// Exact module recipe records share the existing PCS catalog budget. Root pins
// remain scene instance keyed; private/moved instances resolve by exact pin.
fn merge_module_context(roots:&BTreeMap<String,PcsRevision>,all:&mut Vec<PcsRevision>,records:Vec<PcsRevision>)->Result<(),String>{
 let mut unique=roots.values().chain(all.iter()).map(|r|(r.key().to_owned(),r.byte_len())).collect::<BTreeMap<_,_>>();
 for r in &records{unique.entry(r.key().to_owned()).or_insert(r.byte_len());}
 if unique.len()>96||unique.values().sum::<usize>()>4*1024*1024{return Err("PCS_BUDGET".into());}
 for r in records{if !all.iter().any(|p|p.key()==r.key()){all.push(r);}}Ok(())
}
fn extend_module_context(pilot:&mut PilotClient,doc:Option<&Value>,roots:&BTreeMap<String,PcsRevision>,all:&mut Vec<PcsRevision>)->Result<(),String>{
 let Some(doc)=doc else{return Ok(());};
 let Some(records)=doc.get("moduleRevisions") else{return Ok(());};
 let rows=records.as_array().filter(|a|a.len()<=32).ok_or("PCS_BUDGET")?;
 for row in rows{let record:rw_material_system::material_graph::SceneMaterialModuleRevision=serde_json::from_value(row.clone()).map_err(|_|"PCS_MODULE_PIN_REQUIRED")?;
  let revisions=crate::project_library::controlled_module_recipe_context(pilot,&record)?;merge_module_context(roots,all,revisions)?;}
 Ok(())
}
// A Clipboard snapshot is untrusted authoring data, not a resource capability.
// Derive fresh source IDs and exact controlled revision demand only. The same
// authenticated Scene Store resolver and aggregate context limits apply.
fn clipboard_context_project(project:&Value,command:&Value)->Result<Value,String>{
 let Some(raw)=command.get("sourceGeneratorSources") else{return Ok(project.clone());};
 let source:SceneGeneratorSources=serde_json::from_value(raw.clone()).map_err(|_|"PCS_PASTE_SOURCE")?;
 source.validate(&BTreeSet::new(),&[])?;
 if source.instances.is_empty()||!source.connections.is_empty(){return Err("PCS_PASTE_SOURCE".into());}
 let mut context=project.clone();let mut target=sources(project)?;let ids=command["nodeIds"].as_object().ok_or("PCS_PASTE_SOURCE")?;
 let slots=command.pointer("/sourceDocument/controls/slots").and_then(Value::as_array).ok_or("PCS_PASTE_SOURCE")?;
 let mut targets=Vec::new();
 for mut i in source.instances{
  let old=i.id.clone();let fresh=ids.get(&old).and_then(Value::as_str).ok_or("PCS_PASTE_SOURCE")?;
  if target.instances.iter().any(|g|g.id==fresh){return Err("PCS_PASTE_SOURCE".into());}
  for slot in slots.iter().filter(|s|s["target"]["nodeId"]==old){let mut slot=slot.clone();slot["target"]["nodeId"]=json!(fresh);targets.push(slot);}
  i.id=fresh.to_owned();target.instances.push(i);
 }
 context["generatorSources"]=json!(target);sources(&context)?;
 context.pointer_mut("/materialComposition/controls/slots").and_then(Value::as_array_mut).ok_or("PCS_PASTE_SOURCE")?.extend(targets);
 Ok(context)
}
fn optical_graph_port(port:&str)->bool{matches!(port,"base_color"|"base_metalness"|"specular_roughness")}
fn optical_edge_allowed(profile:&Value,port:&str,output:bool)->bool{if profile["contract"].as_str()==Some(smart_bundle::SURFACE_CONTRACT){port=="bundle"||!output&&(optical_graph_port(port)||rw_material_system::material_graph::surface_property_input(port).is_some())}else{!output&&optical_graph_port(port)}}
/// All authored profile edits use the same native admission, including unassigned materials.
pub(crate) fn validate_optical_project(p:&Value)->Result<(),String>{
 for m in p["userMaterials"].as_array().into_iter().flatten(){rw_material_system::material_definition::validate_row(m).map_err(diag)?;if let Some(profile)=m.get("opticalProfile"){
  let id=m["id"].as_str().ok_or("RW_PBR_MATERIAL_ID")?;
  if !id.starts_with("user:"){return Err("RW_PBR_USER_ONLY".into());}
  let scalar=|k:&str|m[k].as_f64().map(|x|x as f32).ok_or("RW_PBR_LEGACY_CARRIER");
  rw_material_system::property_transport::validate_authored_carrier(profile,scalar("metallic")?,scalar("clearcoat")?,m.get("emissionStrength").map(|v|v.as_f64().ok_or("RW_PBR_LEGACY_CARRIER")).transpose()?.unwrap_or(0.) as f32,m.get("emissionColor").is_some()).map_err(diag)?;
  for path in ["/textureDrafts/bindings","/generatorSources/connections"]{if p.pointer(path).and_then(Value::as_array).is_some_and(|a|a.iter().any(|r|r["materialId"].as_str()==Some(id))){return Err("RW_PBR_OPTICAL_DIRECT_BINDING_UNSUPPORTED".into());}}
  let key=format!("material/{id}");if p.pointer("/materialComposition/edges").and_then(Value::as_array).is_some_and(|a|a.iter().any(|e|(e["from"]["node"].as_str()==Some(key.as_str())&&!e["from"]["port"].as_str().is_some_and(|port|optical_edge_allowed(profile,port,true)))||(e["to"]["node"].as_str()==Some(key.as_str())&&!e["to"]["port"].as_str().is_some_and(|port|optical_edge_allowed(profile,port,false))))){return Err("RW_PBR_OPTICAL_GRAPH_PORT_UNSUPPORTED".into());}
 }}Ok(())
}
fn resolved_optical_profile(project:&Value,graph:&UnifiedGraph,id:&str,values:&[Option<Constant>;6],bound:[bool;6],row:&mut rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial,semantic_profile:Option<&Value>)->Result<(),String>{
 if let Some(p)=semantic_profile{
  let mut profile=p.clone();
  for (i,key) in MATERIAL_PORTS[..4].iter().enumerate(){if let Some(v)=values[i]{profile["properties"][*key]=match v{Constant::Color(c)=>json!(c),Constant::Float(n)=>json!(n),_=>return Err("SMART_GRAPH_LOCAL_TYPE".into())};}}
  let surface=smart_bundle::resolve_authored(&profile).map_err(diag)?;
  if rw_material_system::material_definition::project_simple(&surface).map_err(diag)?.is_some(){return Ok(())}
  if bound.iter().any(|v|*v)||values[5]!=Some(Constant::Color([0.;3])){return Err("RW_PBR_OPTICAL_GRAPH_REQUIRES_UNIFORM".into())}
  rw_material_system::property_transport::authored_bundle(&profile).map_err(diag)?;
  row.metallic=0.;row.clearcoat=0.;row.emission_strength=0.;row.emission_color_linear=None;row.optical_profile=Some(profile);return Ok(())
 }
 let Some(m)=project["userMaterials"].as_array().into_iter().flatten().find(|m|m["id"].as_str()==Some(id)) else{return Ok(())};
 let Some(mut profile)=m.get("opticalProfile").cloned() else{return Ok(())};
 if bound.iter().any(|&v|v){return Err("RW_PBR_OPTICAL_GRAPH_REQUIRES_UNIFORM".into());}
 if profile["contract"].as_str()==Some(rw_material_system::smart_bundle::SURFACE_CONTRACT){
  use rw_material_system::smart_bundle::{self,Entry,Candidate};
  let mut input=smart_bundle::authored_inputs(&profile).map_err(diag)?;
  let node=format!("material/{id}");
  for (i,key) in ["base_color","base_metalness","specular_roughness"].iter().enumerate(){if graph.edges.iter().any(|e|e.to.node==node&&e.to.port==*key){
   let v=match values[i]{Some(Constant::Color(v))=>json!(v),Some(Constant::Float(v))=>json!(v),_=>return Err("RW_PBR_OPTICAL_GRAPH_REQUIRES_UNIFORM".into())};
   input.direct.insert((*key).into(),Candidate::Present(Entry::constant(key,&v).map_err(diag)?));
   profile["properties"][*key]=v;
  }}
  let resolved=smart_bundle::resolve_surface(&input).map_err(diag)?;
  smart_bundle::project_raw107(&resolved).map_err(diag)?;
 }else{
  let Some(Constant::Float(roughness))=values[2] else{return Err("RW_PBR_OPTICAL_GRAPH_REQUIRES_UNIFORM".into());};
  profile["properties"]["specular_roughness"]=json!(roughness);
   let Some(Constant::Color(color))=values[0] else{return Err("RW_PBR_OPTICAL_GRAPH_REQUIRES_UNIFORM".into());};
   profile["properties"]["base_color"]=json!(color);
   let Some(Constant::Float(metalness))=values[1] else{return Err("RW_PBR_OPTICAL_GRAPH_REQUIRES_UNIFORM".into());};
   profile["properties"]["base_metalness"]=json!(metalness);
 }
   // The legacy row is not a second metallic lobe. Only the typed profile owns it.
   row.metallic=0.;
  if row.emission_strength==0.&&row.emission_color_linear==Some([0.;3]){row.emission_color_linear=None;}
 rw_material_system::property_transport::validate_authored_carrier(&profile,row.metallic,row.clearcoat,row.emission_strength,row.emission_color_linear.is_some()).map_err(diag)?;
 row.optical_profile=Some(profile);Ok(())
}
fn validate_context(p:&Value,revisions:&BTreeMap<String,PcsRevision>,closure:&[PcsRevision])->Result<(Option<UnifiedGraph>,SceneGeneratorSources),String>{
 validate_optical_project(p)?;let s=sources(p)?;let Some(v)=p.get("materialComposition") else{return Ok((None,s));};
 if v.to_string().len()>512*1024{return Err("MAT_GRAPH_BUDGET".into());}

 let rows=p["userMaterials"].as_array().ok_or("MAT_GRAPH_USERS")?;
 let users:BTreeSet<&str>=rows.iter().filter_map(|m|m["id"].as_str()).collect();
 if rows.len()>128||users.len()!=rows.len(){return Err("MAT_GRAPH_USERS".into());}
 let builtin=rw_material_system::catalog().map_err(diag)?;let systems=builtin.iter().map(|m|m.id.as_str()).collect();
 // One /4 scene reader; resolved graph is a transient native IR projection.
 let prepared=rw_material_system::material_graph::prepare_material_candidate_with_generator_closure(&v.to_string(),&users,&systems,&s,revisions,closure).map_err(diag)?;let doc=prepared.graph;for m in rows{if let Some(profile)=m.get("opticalProfile"){let key=format!("material/{}",m["id"].as_str().ok_or("RW_PBR_MATERIAL_ID")?);if doc.edges.iter().any(|e|(e.from.node==key&&!optical_edge_allowed(profile,&e.from.port,true))||(e.to.node==key&&!optical_edge_allowed(profile,&e.to.port,false))){return Err("RW_PBR_OPTICAL_GRAPH_PORT_UNSUPPORTED".into());}}}let effective=prepared.effective_sources.ok_or("PCS_SOURCE_MISSING")?;
 let has_controls=v.get("moduleCalls").and_then(Value::as_array).is_some_and(|a|!a.is_empty())||v.pointer("/controls/parameters").and_then(Value::as_array).is_some_and(|a|!a.is_empty())||v.pointer("/controls/nodes").and_then(Value::as_array).is_some_and(|a|!a.is_empty())||v.pointer("/controls/slots").and_then(Value::as_array).is_some_and(|a|!a.is_empty());
 if doc.nodes.is_empty()&&doc.edges.is_empty()&&!has_controls{return Err("MAT_GRAPH_USERS".into());}
 let generators=effective.instances.iter().map(|i|i.id.as_str()).collect();
 doc.validate(&users,&systems,&generators).map_err(diag)?;
 let assignments=p["assignments"].as_array().ok_or("MAT_GRAPH_ASSIGNMENTS")?;let mut objects=BTreeSet::new();
 if assignments.len()>2048{return Err("MAT_GRAPH_ASSIGNMENTS".into());}
 for a in assignments{let id=a["materialId"].as_str().ok_or("MAT_GRAPH_ASSIGNMENTS")?;let object=a["objectId"].as_str().ok_or("MAT_GRAPH_ASSIGNMENTS")?;if object.is_empty()||object.len()>256||!objects.insert(object)||!users.contains(id)&&!builtin.iter().any(|m|m.id==id){return Err("MAT_GRAPH_ASSIGNMENTS".into());}}
 for path in ["/textureDrafts/bindings","/generatorSources/connections"]{if let Some(v)=p.pointer(path){for row in v.as_array().ok_or("MAT_GRAPH_SCHEMA")?{let key=format!("material/{}",row["materialId"].as_str().ok_or("MAT_GRAPH_BINDINGS")?);let port=row["input"].as_str().ok_or("MAT_GRAPH_BINDINGS")?;if doc.edges.iter().any(|e|e.to.node==key&&e.to.port==port){return Err("MAT_GRAPH_DIRECT_BINDING_CONFLICT".into());}}}}
 Ok((Some(doc),effective))
}
pub(crate) fn validate(p:&Value)->Result<Option<UnifiedGraph>,String>{validate_optical_project(p)?;if p.get("materialComposition").is_none(){return Ok(None);}let (graph,_)=validate_context(p,&BTreeMap::new(),&[])?;Ok(graph)}
/// Lower the authored generator Bundle edge once, using the exact effective recipe.
/// These private Combine nodes never enter the saved graph or authoring UI.
fn lower_generator_bundles(doc:&mut UnifiedGraph,live:&SceneGeneratorSources,pilot:&mut PilotClient,cache:&mut PcsReadCache)->Result<(),String>{
 use rw_material_system::material_graph::{CompositionNode,CompositionEdge,CompositionConversion};
 fn node(doc:&mut UnifiedGraph,operation:Operator)->Result<String,String>{
  let mut id=format!("gb_{}",doc.nodes.len());while doc.nodes.iter().any(|n|n.id==id){id.push('_');if id.len()>64{return Err("SMART_GENERATOR_BUNDLE_BUDGET".into());}}
  let key=format!("operator/{id}");doc.nodes.push(CompositionNode{id,operation,locals:BTreeMap::new()});Ok(key)
 }
 fn edge(doc:&mut UnifiedGraph,from:Endpoint,to:Endpoint,sample:bool){doc.edges.push(CompositionEdge{from,to,conversion:sample.then(||CompositionConversion{policy:"fieldSample@1".into(),channel:None})});}
 let ids=doc.edges.iter().filter(|e|e.from.port=="bundle").filter_map(|e|e.from.node.strip_prefix("generator/").map(str::to_owned)).collect::<BTreeSet<_>>();
 for id in ids{
  let instance=live.instances.iter().find(|i|i.id==id).ok_or("SMART_GENERATOR_BUNDLE_SOURCE")?;
  let lanes=crate::live_generator_runtime::generator_bundle_lanes(pilot,instance,cache)?;
  let generator=format!("generator/{id}");let core=node(doc,Operator::Combine{channels:lanes.iter().filter_map(|(c,_,_,_)|*c).collect()})?;
  let mut root=Endpoint::new(&core,"material");
  for (channel,semantic,output,kind) in lanes{
   let raw=Endpoint::new(&generator,&format!("raw:{}:{output}",kind.field_type()));
   if let Some(channel)=channel{edge(doc,raw,Endpoint::new(&core,channel.port()),true);}else{
    let map=node(doc,Operator::BundleMap{semantic})?;edge(doc,raw,Endpoint::new(&map,"value"),true);
    let combine=node(doc,Operator::BundleCombine)?;edge(doc,root,Endpoint::new(&combine,"a"),false);edge(doc,Endpoint::new(&map,"material"),Endpoint::new(&combine,"b"),false);root=Endpoint::new(&combine,"material");
   }
  }
  for e in &mut doc.edges{if e.from.node==generator&&e.from.port=="bundle"{e.from=root.clone();}}
  if doc.nodes.len()>1024||doc.edges.len()>3072{return Err("SMART_GENERATOR_BUNDLE_BUDGET".into());}
 }
 Ok(())
}
pub(crate) fn validate_authorized(p:&Value,pilot:&mut PilotClient)->Result<(Option<UnifiedGraph>,SceneGeneratorSources),String>{
 validate_authorized_cached(p,pilot,&mut PcsReadCache::default())
}
pub(crate) fn validate_authorized_cached(p:&Value,pilot:&mut PilotClient,cache:&mut PcsReadCache)->Result<(Option<UnifiedGraph>,SceneGeneratorSources),String>{
 // Exact immutable Module dependencies are verified before expanding the graph.
 // The same authority is used by scene, authoring and assigned Preview.
 if let Some(doc)=p.get("materialComposition"){crate::project_library::verify_module_snapshots(pilot,doc)?;}
 let (revisions,closure)=generator_context_cached(p,pilot,None,cache)?;let (mut graph,live)=validate_context(p,&revisions,&closure)?;
 if let Some(doc)=graph.as_mut(){lower_generator_bundles(doc,&live,pilot,cache)?;}Ok((graph,live))
}
pub(crate) fn verify(p:&Value,pilot:&mut PilotClient)->Result<(),String>{
 verify_cached(p,pilot,&mut PcsReadCache::default()).map(|_|())
}
fn verify_cached(p:&Value,pilot:&mut PilotClient,cache:&mut PcsReadCache)->Result<(Option<UnifiedGraph>,SceneGeneratorSources),String>{
 let (graph,s)=validate_authorized_cached(p,pilot,cache)?;
 crate::live_generator_runtime::verify_document_cached(pilot,&s,cache)?;
 if let Some(doc)=graph.as_ref(){for (id,ports) in doc.generator_demand(){let i=s.instances.iter().find(|i|i.id==id).ok_or("MAT_GRAPH_SOURCE")?;crate::live_generator_runtime::composition_plan(pilot,i,&ports,cache,||false)?;}}Ok((graph,s))
}
fn verify_candidate(project:&Value,pilot:&mut PilotClient,app:&tauri::AppHandle,cache:&mut PcsReadCache)->Result<(),String>{
 use tauri::Manager;
 let (graph,live)=verify_cached(project,pilot,cache)?;
 if let Some(graph)=graph{let mut owners=project["assignments"].as_array().ok_or("MAT_GRAPH_ASSIGNMENTS")?.iter().map(|a|a["materialId"].as_str()).collect::<Vec<_>>();
  for m in project["userMaterials"].as_array().into_iter().flatten(){let id=m["id"].as_str();let direct_bundle=id.is_some_and(|id|project.pointer("/materialComposition/edges").and_then(Value::as_array).is_some_and(|edges|edges.iter().any(|e|e["from"]["port"]=="bundle"&&e["from"]["node"].as_str().is_some_and(|n|n.starts_with("generator/"))&&e["to"]["node"].as_str()==Some(format!("material/{id}").as_str()))));if (m.get("opticalProfile").is_some()||direct_bundle)&&id.is_some_and(|id|graph.connected_material(id))&&!owners.contains(&id){owners.push(id);}}
  if graph.nodes.iter().any(|n|matches!(&n.operation,Operator::GeometryAttribute{..}))&&!owners.is_empty(){
   // Verify the exact lowered graph and source leases. Only the contextual
   // owner defers target admission to an actual assigned scene.
   let root=app.path().app_local_data_dir().map_err(|e|e.to_string())?.join("compiled_texture_cas").join("v1");let service=crate::material_published_preview::service(&root)?;
   let (doc,_,named,_)=lower_batch_semantic(&graph,project,&owners,&live,&mut |i,c|match c{SampleRequest::Binding(c)=>crate::live_generator_runtime::composition_binding(pilot,i,c,cache,||false),SampleRequest::Raw{output,kind,projection}=>crate::live_generator_runtime::composition_sampling(pilot,i,output,kind,projection,cache,||false)})?;
   let (leases,_)=admit_composition_fields(demand(&doc),&live,project,pilot,&service,cache,||false)?;
   let admitted=leases.iter().map(|(id,f)|(id.clone(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:f.as_ref()})).collect();
   let mut deferred=BTreeSet::new();let empty=BTreeMap::new();
   for instance in &doc.instances{let plan=doc.plan_instance_with_roots(&instance.material_id,named.get(&instance.material_id).unwrap_or(&empty),&admitted,||false).map_err(diag)?;
    for root in plan.roots().keys(){if !plan.geometry_demands(root).map_err(diag)?.is_empty(){deferred.insert(instance.material_id.clone());break;}}
   }
   owners.retain(|id|!id.is_some_and(|id|deferred.contains(id)));
  }
  if owners.iter().flatten().any(|id|graph.connected_material(id)||live.connections.iter().any(|c|c.material_id==*id)){let root=app.path().app_local_data_dir().map_err(|e|e.to_string())?.join("compiled_texture_cas").join("v1");let service=crate::material_published_preview::service(&root)?;prepare_owner_batch(project,&owners,&graph,&live,pilot,&service,cache)?;}
 }Ok(())
}
/// Local authoring inspection only; no scene, graph, resource or GPU admission receipt.
#[tauri::command]
pub fn rw_smart_surface_inspect(window:tauri::WebviewWindow,profile:Value,emission_layer:Option<rw_texture_compiler::EmissionLayerOptions>)->Result<Value,String>{
 crate::procedural_texture_preview::editor(&window)?;
 if profile.to_string().len()>32768{return Err("SMART_SURFACE_BUDGET".into())}
 let mut result=local_surface_inspection(&profile)?;
 if let Some(opts)=emission_layer{let surface=smart_bundle::resolve_authored(&profile).map_err(diag)?;result["layeredEmission"]=match rw_texture_compiler::uniform_layered_emission(&surface,opts){Ok(Some(v))=>v,Ok(None)=>json!({"diagnostic":"RW_TX_EMISSION_LAYER_SOURCE"}),Err(e)=>json!({"diagnostic":format!("{e:?}")})};}
 Ok(result)
}
fn local_surface_inspection(profile:&Value)->Result<Value,String>{
 let surface=smart_bundle::resolve_authored(profile).map_err(diag)?;
 let simple=rw_material_system::material_definition::project_simple(&surface).map_err(diag)?.is_some();
 let admission=if simple{Ok(())}else{rw_material_system::property_transport::authored_bundle(profile).map(|_|())};
 let emission=match rw_texture_compiler::uniform_physical_emission(&surface){Ok(Some(v))=>v,Ok(None)=>Value::Null,Err(e)=>json!({"diagnostic":format!("{e:?}")})};
 Ok(json!({"schema":"rw.smartSurface.inspect/1","registry":smart_bundle::registry_receipt().map_err(diag)?,"surface":surface.receipt(),"physicalEmission":emission,"admission":{"scope":"LOCAL_PROFILE_ONLY","target":if simple{"BASE_CARRIER"}else{"RAW107"},"admitted":admission.is_ok(),"diagnostic":admission.err().map(diag)}}))
}
/// Read-only graph source receipt. Uses the same sparse lowering as rendering;
/// no GPU compilation, mutation, second authoring model or guessed field value.
#[tauri::command]
pub async fn rw_smart_surface_graph_inspect(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,project:Value,material_id:String,emission_reference:Option<bool>,emission_layer:Option<rw_texture_compiler::EmissionLayerOptions>)->Result<Value,String>{
 crate::procedural_texture_preview::editor(&window)?;
 if !material_id.starts_with("user:")||material_id.len()>128||project.to_string().len()>8*1024*1024{return Err("SMART_GRAPH_INSPECT_BUDGET".into());}
 use tauri::Manager;
 let client=session.production_connection()?;
 let root=app.path().app_local_data_dir().map_err(|e|e.to_string())?.join("compiled_texture_cas").join("v1");
 tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
  let mut cache=PcsReadCache::default();
  let (graph,live)=validate_authorized_cached(&project,pilot,&mut cache)?;
  // Direct-only owners have no persisted graph. Use an empty disposable view,
  // not a synthetic authored material or an alternate source resolver.
  let graph=graph.unwrap_or_else(||UnifiedGraph{schema:rw_material_system::material_graph::UNIFIED_SCHEMA.into(),nodes:vec![],edges:vec![]});
  if !graph.connected_material(&material_id)&&!live.connections.iter().any(|c|c.material_id==material_id&&MATERIAL_PORTS.contains(&c.input.as_str()))&&!project.pointer("/textureDrafts/bindings").and_then(Value::as_array).is_some_and(|rows|rows.iter().any(|r|r["materialId"].as_str()==Some(material_id.as_str())&&r["input"].as_str().is_some_and(|s|MATERIAL_PORTS.contains(&s)))){return Err("SMART_GRAPH_INSPECT_NOT_CONNECTED".into());}
  let readback=graph_surface_readback(&graph,&project,&material_id,&live,&mut |i,c|match c{SampleRequest::Binding(c)=>crate::live_generator_runtime::composition_binding(pilot,i,c,&mut cache,||false),SampleRequest::Raw{output,kind,projection}=>crate::live_generator_runtime::composition_sampling(pilot,i,output,kind,projection,&mut cache,||false)})?;
  let demanded=readback.demand();
  // Reuse the same bounded native field cache as rendering. Inspection is
  // opportunistic: a busy or unavailable spatial source never blocks an
  // independent Uniform readout or substitutes a local value for that source.
  let requested=emission_reference.unwrap_or(false)||emission_layer.is_some();
  let (leases,_lease,source_diagnostic,source_failures,reference)=if demanded.is_empty()&&!requested{(BTreeMap::new(),None,None,BTreeMap::new(),None)}else{
   let loaded=(||{let (lease,stop)=crate::procedural_texture_preview::acquire_job("surface-inspector".into())?;let cancel=||stop.load(std::sync::atomic::Ordering::Relaxed);
    let service=crate::material_published_preview::service(&root)?;
    let (leases,remaining,failures)=admit_composition_fields_mode(demanded,&live,&project,pilot,&service,&mut cache,cancel,true)?;
    Ok::<_,String>((leases,lease,failures,service,remaining,stop))
   })();match loaded{Ok((leases,lease,failures,service,remaining,stop))=>(leases,Some(lease),None,failures,requested.then_some((service,remaining,stop))),Err(e)=>(BTreeMap::new(),None,Some(e),BTreeMap::new(),None)}
  };
  let admitted=leases.iter().map(|(id,f)|(id.clone(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:f.as_ref()})).collect();
  let mut receipt=graph_surface_inspection_with_failures(readback,&admitted,source_diagnostic,&source_failures,reference.as_ref().map(|(service,remaining,stop)|(service.as_ref(),*remaining,stop.as_ref())),emission_layer)?;
  if !graph.connected_material(&material_id)&&project.pointer("/textureDrafts/bindings").and_then(Value::as_array).is_some_and(|rows|rows.iter().any(|r|r["materialId"].as_str()==Some(material_id.as_str()))){receipt["graphReadbackPath"]=json!("DIRECT_IMAGE_SOURCE_GRAPH");}
  Ok(receipt)
 }).await.map_err(|_|"MAT_GRAPH_WORKER")?
}
/// Selected owner physical source proof on an already authorized authoring
/// snapshot. No field loads: any required spatial source stays unqualified.
/// Independent U lanes may still be resolved when unrelated fields are absent.
fn uniform_scene_emitter(graph:&UnifiedGraph,project:&Value,id:&str,live:&SceneGeneratorSources,binding:&mut dyn FnMut(&GeneratorInstance,SampleRequest<'_>)->Result<CompositionSample,String>)->Result<rw_kernel_gpu::photometric_emitters::UniformEmitter,String>{
 let readback=graph_surface_readback(graph,project,id,live,binding)?;
 let result=graph_surface_inspection_with_failures(readback,&BTreeMap::new(),Some("RW_PHOTO_SPATIAL_SOURCE_UNQUALIFIED".into()),&BTreeMap::new(),None,Some(rw_texture_compiler::EmissionLayerOptions{view_cosine:1.0,reference_white_cd_m2:1.0}))?;
 let reference=result.pointer("/layeredEmission/uniformEmitterReference").filter(|v|v["scope"]=="UNIFORM_CANDIDATE_NOT_GPU").ok_or("RW_PHOTO_UNIFORM_EMITTER_UNQUALIFIED")?;
 serde_json::from_value(reference["input"].clone()).map_err(|_|"RW_PHOTO_UNIFORM_EMITTER_UNQUALIFIED".into())
}
/// Real MAS capture + native material graph/PCS resolution. Reference totals
/// cover only proven uniform physical owners. No production packet, light
/// buffer, visibility query, exposure or legacy light change is performed.
#[tauri::command]
pub async fn rw_scene_photometric_stage(window:tauri::WebviewWindow,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,document:tauri::State<'_,std::sync::Mutex<crate::editor_document::DocumentState>>,project:Value,expected_revision:u64,scale:rw_kernel_gpu::photometric_emitters::ReferenceScale,sample:Option<rw_kernel_gpu::photometric_emitters::SampleRequest>,direct:Option<rw_kernel_gpu::photometric_emitters::DirectRequest>)->Result<Value,String>{
 use rw_kernel_gpu::photometric_emitters::EmitterPlan;
 if window.label()!="main"||project.to_string().len()>8*1024*1024{return Err("RW_PHOTO_PROJECT_BUDGET".into());}
 let project=rw_material_system::material_definition::hydrate_appearance(&project).map_err(diag)?;
 let scene={let doc=document.lock().map_err(|_|"RW_PHOTO_DOCUMENT_LOCK")?;crate::editor_document::material_geometry::capture_photometric_scene(&doc,expected_revision,&project)?};
 let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{
  let (_lease,stop)=crate::procedural_texture_preview::acquire_job("scene-photometry".into())?;let cancel=||stop.load(std::sync::atomic::Ordering::Relaxed);
  let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
  let mut cache=PcsReadCache::default();
  let (graph,live)=validate_authorized_cached(&project,pilot,&mut cache)?;
  let graph=graph.unwrap_or_else(||UnifiedGraph{schema:rw_material_system::material_graph::UNIFIED_SCHEMA.into(),nodes:vec![],edges:vec![]});
  let mut references=BTreeMap::new();let mut unavailable=BTreeMap::new();
  for id in scene.owners().iter().flatten(){if cancel(){return Err("RW_PHOTO_CANCELLED".into());}
   let r=uniform_scene_emitter(&graph,&project,id,&live,&mut |i,c|match c{SampleRequest::Binding(c)=>crate::live_generator_runtime::composition_binding(pilot,i,c,&mut cache,cancel),SampleRequest::Raw{output,kind,projection}=>crate::live_generator_runtime::composition_sampling(pilot,i,output,kind,projection,&mut cache,cancel)});
   match r{Ok(e)=>{references.insert(id.clone(),e);},Err(e)=>{unavailable.insert(id.clone(),e);}}
  }
  drop(lock);
  let emitters=EmitterPlan::prepare(&scene,&references,scale,cancel)?;let sample=sample.map(|r|emitters.sample(r)).transpose()?.flatten();
  let direct=direct.map(|r|emitters.estimate_direct(r,cancel)).transpose()?;
  if cancel(){return Err("RW_PHOTO_CANCELLED".into());}
  let project_identity=pcs_sha(&project.to_string());
  Ok(json!({"schema":"rw.photometricEmitterPlan/1","scope":"RESOLVED_UNIFORM_PHYSICAL_REFERENCE_NOT_SCENE_LIGHTING","documentRevision":expected_revision,"projectSha256":project_identity,"sceneCalibration":"UNDEFINED","targetAdmission":"UNQUALIFIED","sidePolicy":"ONE_SIDED_TRANSFORMED_WINDING","scale":scale,"owners":emitters.owners(),"resolvedReferences":references,"unqualifiedOwners":unavailable,"emitterTriangleCount":emitters.emitter_triangle_count(),"totalReferenceFluxLm":emitters.total_reference_flux_lm(),"sample":sample,"direct":direct}))
 }).await.map_err(|_|"RW_PHOTO_WORKER")?
}
/// Explicit selected-owner spatial reference. No mutation, production packet,
/// synthetic UV, partial material source substitution or GPU light admission.
#[tauri::command]
pub async fn rw_scene_photometric_surface(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,document:tauri::State<'_,std::sync::Mutex<crate::editor_document::DocumentState>>,project:Value,expected_revision:u64,material_uid:String,direct:rw_kernel_gpu::photometric_emitters::DirectRequest)->Result<Value,String>{
 use tauri::Manager;
 if window.label()!="main"||project.to_string().len()>8*1024*1024||material_uid.len()>128{return Err("RW_PHOTO_PROJECT_BUDGET".into());}
 let project=rw_material_system::material_definition::hydrate_appearance(&project).map_err(diag)?;
 let scene={let doc=document.lock().map_err(|_|"RW_PHOTO_DOCUMENT_LOCK")?;crate::editor_document::material_geometry::capture_photometric_scene(&doc,expected_revision,&project)?};
 let root=app.path().app_local_data_dir().map_err(|e|e.to_string())?.join("compiled_texture_cas").join("v1");
 let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{
  let (_lease,stop)=crate::procedural_texture_preview::acquire_job("scene-photometry-surface".into())?;let cancel=||stop.load(std::sync::atomic::Ordering::Relaxed);
  let batch=rw_kernel_gpu::photometric_emitters::SurfaceSampleBatch::prepare(&scene,&material_uid,direct,cancel)?;
  let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
  let mut cache=PcsReadCache::default();
  let (graph,live)=validate_authorized_cached(&project,pilot,&mut cache)?;
  let graph=graph.unwrap_or_else(||UnifiedGraph{schema:rw_material_system::material_graph::UNIFIED_SCHEMA.into(),nodes:vec![],edges:vec![]});
  let mut readback=graph_surface_readback(&graph,&project,&material_uid,&live,&mut |i,c|match c{SampleRequest::Binding(c)=>crate::live_generator_runtime::composition_binding(pilot,i,c,&mut cache,cancel),SampleRequest::Raw{output,kind,projection}=>crate::live_generator_runtime::composition_sampling(pilot,i,output,kind,projection,&mut cache,cancel)})?;
  // Selected emitter closure only: independent non-emissive fields need not
  // load or participate in this diagnostic. Required keys are checked again
  // after resolving; failed required links are never read from local fallback.
  let selected=|k:&str|matches!(k,"emission_luminance"|"emission_color"|"coat_weight"|"coat_color"|"coat_ior"|"geometry_opacity"|"fuzz_weight"|"thin_film_weight");
  readback.roots.retain(|k,_|selected(k));readback.uniforms.retain(|k,_|selected(k));
  let service=crate::material_published_preview::service(&root)?;
  let (leases,remaining,failures)=admit_composition_fields_mode(readback.demand(),&live,&project,pilot,&service,&mut cache,cancel,true)?;
  drop(lock);
  let admitted=leases.iter().map(|(id,f)|(id.clone(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:f.as_ref()})).collect();
  let mut result=graph_surface_inspection_impl(readback,&admitted,None,&failures,None,None,Some((service.as_ref(),remaining,stop.as_ref(),&batch)))?;
  if cancel(){return Err("RW_PHOTO_CANCELLED".into());}
  result["schema"]=json!("rw.photometricSurfaceReference/1");result["scope"]=json!("SELECTED_OWNER_AUTHORED_UV_CPU_REFERENCE");result["proposal"]=json!("WORLD_AREA_ONLY");result["visibilityPolicy"]=json!("ALL_TRIANGLES_TWO_SIDED_OPAQUE_GEOMETRY_ONLY");result["documentRevision"]=json!(expected_revision);result["projectSha256"]=json!(pcs_sha(&project.to_string()));result["targetAdmission"]=json!("UNQUALIFIED");result["sceneCalibration"]=json!("UNDEFINED");Ok(result)
 }).await.map_err(|_|"RW_PHOTO_WORKER")?
}
#[tauri::command]
pub async fn rw_material_composition_validate(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,project:Value)->Result<Value,String>{
 if window.label()!="main"{return Err("MAT_GRAPH_MAIN_REQUIRED".into());}
 let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;verify_candidate(&project,pilot,&app,&mut PcsReadCache::default())?;Ok(json!({"schema":"rw.materialComposition.candidate/2","accepted":true}))}).await.map_err(|_|"MAT_GRAPH_WORKER")?
}
#[derive(Deserialize)]
#[serde(tag="kind",rename_all="camelCase",deny_unknown_fields)]
enum PcsTransaction {Complete,Edit{command:Value},ModuleEdit{command:rw_material_system::material_graph::MaterialModuleEdit},Inspect{#[serde(rename="nodeId")] node_id:String}}
fn pcs_sha(raw:&str)->String{use sha2::{Digest,Sha256};format!("{:x}",Sha256::digest(raw.as_bytes()))}
/// Exact project receipt; no scene write, independent store or JS evaluator.
#[cfg(test)]
fn pcs_transaction(project:&Value,raw:&str,expected:&str,action:PcsTransaction)->Result<Value,String>{pcs_transaction_context(project,raw,expected,action,&BTreeMap::new(),&[])}
fn pcs_transaction_context(project:&Value,raw:&str,expected:&str,action:PcsTransaction,revisions:&BTreeMap<String,PcsRevision>,closure:&[PcsRevision])->Result<Value,String>{
 use rw_material_system::material_graph::{complete_material_controls_with_context,prepare_material_edit_candidate};
 if raw.len()>512*1024||pcs_sha(raw)!=expected{return Err("PCS_EDIT_STALE".into());}
 let doc=rw_texture_engine::pcs::parse_candidate_json(raw).map_err(|e|format!("{}: {}",e.code,e.message))?;
 if project.get("materialComposition")!=Some(&doc){return Err("PCS_EDIT_STALE".into());}
 let users=project["userMaterials"].as_array().ok_or("MAT_GRAPH_USERS")?.iter().filter_map(|m|m["id"].as_str()).collect();
 let builtin=rw_material_system::catalog().map_err(diag)?;let systems=builtin.iter().map(|m|m.id.as_str()).collect();
 let s=sources(project)?;let generators=s.instances.iter().map(|i|i.id.as_str()).collect();
 if let PcsTransaction::Inspect{node_id}=&action{
  let plan=rw_material_system::material_graph::prepare_material_candidate_with_generator_closure(raw,&users,&systems,&s,revisions,closure).map_err(diag)?;
  let values=plan.resolved_values.iter().filter(|(ep,_)|ep.node_id==*node_id).map(|(ep,v)|(ep.port_id.clone(),v.clone())).collect::<BTreeMap<_,_>>();
  if values.is_empty()||values.len()>128{return Err("PCS_READOUT_UNAVAILABLE".into());}
  return Ok(json!({"schema":"rw.materialComposition.pcsReadout/1","documentSha256":expected,"nodeId":node_id,"values":values}));
 }
 let (document_json,retained,authored)=match action{
  PcsTransaction::Complete=>(complete_material_controls_with_context(raw,&users,&systems,&generators,Some(&s),revisions,closure).map_err(diag)?,Vec::new(),None),
  PcsTransaction::Edit{command}=>{let request=json!({"expectedDocumentSha256":expected,"command":command}).to_string();let receipt=prepare_material_edit_candidate(raw,&request,&users,&systems,&generators,Some(&s),revisions,closure).map_err(diag)?;(receipt.document_json,receipt.retained_references,receipt.authored_sources)},
  PcsTransaction::Inspect{..}=>unreachable!("read-only branch above"),
  PcsTransaction::ModuleEdit{..}=>return Err("PCS_MODULE_REQUIRES_AUTHORIZED_TRANSACTION".into()),
 };
 let mut result=json!({"schema":"rw.materialComposition.pcsReceipt/1","beforeSha256":expected,"afterSha256":pcs_sha(&document_json),"documentJson":document_json,"retainedReferences":retained});
 if let Some(authored)=authored{if authored!=s{let text=serde_json::to_string(&authored).map_err(|_|"PCS_EDIT_RECEIPT")?;result["generatorSourcesJson"]=json!(text);result["generatorSourcesSha256"]=json!(pcs_sha(&text));}}
 Ok(result)
}
fn module_transaction(project:&Value,raw:&str,expected:&str,command:rw_material_system::material_graph::MaterialModuleEdit,authorized:Option<rw_material_system::material_graph::SceneMaterialModuleRevision>,revisions:&BTreeMap<String,PcsRevision>,closure:&[PcsRevision])->Result<Value,String>{
 use rw_material_system::material_graph::{edit_material_module_document_with_sources,prepare_material_candidate_with_generator_closure};
 if raw.len()>512*1024||pcs_sha(raw)!=expected{return Err("PCS_EDIT_STALE".into());}
 let doc=rw_texture_engine::pcs::parse_candidate_json(raw).map_err(|e|format!("{}: {}",e.code,e.message))?;
 if project.get("materialComposition")!=Some(&doc){return Err("PCS_EDIT_STALE".into());}
 let users=project["userMaterials"].as_array().ok_or("MAT_GRAPH_USERS")?.iter().filter_map(|m|m["id"].as_str()).collect();
 let builtin=rw_material_system::catalog().map_err(diag)?;let systems=builtin.iter().map(|m|m.id.as_str()).collect();let sources=sources(project)?;
 prepare_material_candidate_with_generator_closure(raw,&users,&systems,&sources,revisions,closure).map_err(diag)?;
 let (document_json,authored)=edit_material_module_document_with_sources(raw,command,authorized,&sources).map_err(diag)?;
 prepare_material_candidate_with_generator_closure(&document_json,&users,&systems,&authored,revisions,closure).map_err(diag)?;
 let mut receipt=json!({"schema":"rw.materialComposition.pcsReceipt/1","beforeSha256":expected,"afterSha256":pcs_sha(&document_json),"documentJson":document_json,"retainedReferences":[]});
 if authored!=sources{let text=serde_json::to_string(&authored).map_err(|_|"PCS_EDIT_RECEIPT")?;receipt["generatorSourcesJson"]=json!(text);receipt["generatorSourcesSha256"]=json!(pcs_sha(&text));}
 Ok(receipt)
}
#[tauri::command]
pub async fn rw_material_composition_pcs_transaction(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,project:Value,document_json:String,expected_sha256:String,action:Value)->Result<Value,String>{
 if window.label()!="main"{return Err("MAT_GRAPH_MAIN_REQUIRED".into());}
 let client=session.production_connection()?;
 let action:PcsTransaction=serde_json::from_value(action).map_err(|_|"PCS_EDIT_INVALID")?;
 // Derive the repository only from the authenticated native session; no
 // caller-provided closure, project path or mutable HEAD is admitted.
 let module_repo=match &action{PcsTransaction::ModuleEdit{command} if command.requested_pin().is_some()=>Some(crate::project_library::repo(&window,&session)?),_=>None};
 tauri::async_runtime::spawn_blocking(move||{
  let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
  // Verify exact existing module snapshots before inspecting or expanding any graph.
  if let Some(doc)=project.get("materialComposition"){crate::project_library::verify_module_snapshots(pilot,doc)?;}
  if let PcsTransaction::Edit{command}=&action{if command["kind"]=="pasteSelection"{if let Some(doc)=command.get("sourceDocument"){crate::project_library::verify_module_snapshots(pilot,doc)?;}}}
  let extra=match &action{PcsTransaction::Edit{command} if command["portId"].as_str().is_some_and(|p|p.starts_with("parameter:"))=>command["nodeId"].as_str(),_=>None};
  let context=match &action{PcsTransaction::Edit{command} if command["kind"]=="pasteSelection"&&command.get("sourceGeneratorSources").is_some()=>Some(clipboard_context_project(&project,command)?),_=>None};
  let mut cache=PcsReadCache::default();
  let (revisions,mut closure)=generator_context_cached(context.as_ref().unwrap_or(&project),pilot,extra,&mut cache)?;
  if let PcsTransaction::Edit{command}=&action{if command["kind"]=="pasteSelection"{extend_module_context(pilot,command.get("sourceDocument"),&revisions,&mut closure)?;}}
  let inspect=matches!(&action,PcsTransaction::Inspect{..});
  let copy=matches!(&action,PcsTransaction::Edit{command} if matches!(command["kind"].as_str(),Some("copySelection"|"pasteSelection")));
  let module_edit=matches!(&action,PcsTransaction::ModuleEdit{..});
  let receipt=match action{
   PcsTransaction::ModuleEdit{command}=>{let authorized=command.requested_pin().map(|(entry,revision)|crate::project_library::stage_module(pilot,module_repo.as_ref().ok_or("PCS_MODULE_PIN_REQUIRED")?,entry,revision)).transpose()?;
    if let Some(record)=authorized.as_ref(){let records=crate::project_library::controlled_module_recipe_context(pilot,record)?;merge_module_context(&revisions,&mut closure,records)?;}module_transaction(&project,&document_json,&expected_sha256,command,authorized,&revisions,&closure)?},
   other=>pcs_transaction_context(&project,&document_json,&expected_sha256,other,&revisions,&closure)?,
  };
  if inspect{return Ok(receipt);}
  let mut candidate=project;candidate["materialComposition"]=serde_json::from_str(receipt["documentJson"].as_str().ok_or("PCS_EDIT_RECEIPT")?).map_err(|_|"PCS_EDIT_RECEIPT")?;
  if let Some(raw)=receipt["generatorSourcesJson"].as_str(){candidate["generatorSources"]=serde_json::from_str(raw).map_err(|_|"PCS_EDIT_RECEIPT")?;}
  if (copy||module_edit)&&candidate.pointer("/materialComposition/moduleCalls").is_none()&&["/materialComposition/nodes","/materialComposition/edges","/materialComposition/controls/nodes","/materialComposition/controls/slots","/materialComposition/controls/parameters"].iter().all(|p|candidate.pointer(p).and_then(Value::as_array).is_some_and(|a|a.is_empty())){candidate.as_object_mut().ok_or("PCS_EDIT_RECEIPT")?.remove("materialComposition");}
  verify_candidate(&candidate,pilot,&app,&mut cache)?;Ok(receipt)
 }).await.map_err(|_|"MAT_GRAPH_WORKER")?
}
fn hex(v:&Value)->Result<[f32;3],String>{let s=v.as_str().ok_or("MAT_GRAPH_COLOR")?;if s.len()!=7||!s.starts_with('#')||!s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit){return Err("MAT_GRAPH_COLOR".into());}let mut out=[0.;3];for (i,x) in out.iter_mut().enumerate(){let a=u8::from_str_radix(&s[1+i*2..3+i*2],16).map_err(|_|"MAT_GRAPH_COLOR")? as f32/255.;*x=if a<=0.04045{a/12.92}else{((a+0.055)/1.055).powf(2.4)};}Ok(out)}
fn scalar(m:&Value,k:&str)->Result<f32,String>{let v=m[k].as_f64().ok_or("MAT_GRAPH_SCALAR")?;if !(0.0..=1.0).contains(&v){return Err("MAT_GRAPH_SCALAR".into());}Ok(v as f32)}
// A disposable compiler graph, not an authoring document. Material nodes are
// resolved directly from exact scene/catalog identity; the graph is sliced at
// the selected result, with no source-reference objects or per-material scopes.
enum SampleRequest<'a>{Binding(&'a GeneratorConnection),Raw{output:&'a str,kind:FieldKind,projection:Option<rw_material_system::material_ir::FieldProjection>}}
// One immutable scene snapshot per lowering transaction. This memo is for
// successful source classification only, not a retained lease or a revision
// authority. Exact output admission still occurs when demand is collected.
#[derive(PartialEq,Eq,PartialOrd,Ord)]
enum SampleKey{
 Binding{instance:String,material:String,input:String,output:String,channels:String},
 Raw{instance:String,output:String,kind:&'static str,projection:Option<rw_material_system::material_ir::FieldProjection>},
}
#[derive(Default)]
struct SampleMemo(BTreeMap<SampleKey,CompositionSample>);
impl SampleMemo{
 fn classify(&mut self,binding:&mut dyn FnMut(&GeneratorInstance,SampleRequest<'_>)->Result<CompositionSample,String>,i:&GeneratorInstance,request:SampleRequest<'_>)->Result<CompositionSample,String>{
  let key=match &request{
   SampleRequest::Binding(c)=>SampleKey::Binding{instance:i.id.clone(),material:c.material_id.clone(),input:c.input.clone(),output:c.output_id.clone(),channels:c.channels.clone()},
   SampleRequest::Raw{output,kind,projection}=>SampleKey::Raw{instance:i.id.clone(),output:(*output).into(),kind:kind.field_type(),projection:*projection},
  };
  if let Some(result)=self.0.get(&key){return Ok(result.clone());}
  let result=binding(i,request)?;self.0.insert(key,result.clone());Ok(result)
 }
}
// A resolved constant enters the existing IR as a typed literal. Do not add
// a dead Generator/Map/Sample chain: demand() would otherwise rasterize it.
fn constant_sample(kind:FieldKind,op:&Operator)->Option<Operator>{
 match (kind,op){
  (FieldKind::Scalar,Operator::Float{..})|(FieldKind::Color,Operator::Color{..})|(FieldKind::Mask,Operator::MaskValue{..})|(FieldKind::Normal,Operator::Normal{..})=>Some(op.clone()),
  _=>None,
 }
}
// A transient graph projection, not a second material definition. The existing
// six compatibility lanes and selected canonical named expressions travel
// through the same Bundle edges. Other constants keep their exact values.
#[derive(Clone,Default)]
struct SparseShape{slots:BTreeSet<Channel>,extra:UniformShape,aux:BTreeMap<String,Endpoint>,named:BTreeMap<String,Endpoint>}
// Sparse membership is not execution. Keep physical Uniform expressions as a
// shared DAG until a receiving semantic actually selects them. In particular,
// an unselected IOR blend, incompatible direction blend or missing mask lease
// must not prevent a disjoint property from reaching the same Surface.
type UniformExprRef=std::sync::Arc<UniformExpr>;
#[derive(Clone,Debug)]
enum UniformExpr{
 Value(smart_bundle::Entry<'static>),
 Fold{semantic:String,node:String},
 PhysicalRange{range:rw_texture_compiler::PhysicalRange,node:String},
 // A normalized named source retained only when mixed with a physical carrier.
 NormalizedSource{semantic:String,endpoint:Endpoint},
 Blend{node:String,a:UniformExprRef,b:UniformExprRef},
 Route{to:String,source:UniformExprRef},
}
#[derive(Clone,Debug,Default)]
struct UniformShape(BTreeMap<String,UniformExprRef>);
impl UniformShape{
 fn from_bundle(b:&Bundle<'static>)->Self{Self(b.keys().map(|k|(k.to_owned(),std::sync::Arc::new(UniformExpr::Value(b.get(k).expect("present key").clone())))).collect())}
 fn get(&self,key:&str)->Option<&UniformExprRef>{self.0.get(key)}
 fn keys(&self)->impl Iterator<Item=&str>{self.0.keys().map(String::as_str)}
 fn len(&self)->usize{self.0.len()}
 fn is_empty(&self)->bool{self.0.is_empty()}
 fn filter(&self,keys:&BTreeSet<String>,allow:bool)->Self{Self(self.0.iter().filter(|(k,_)|keys.contains(*k)==allow).map(|(k,v)|(k.clone(),v.clone())).collect())}
 fn combine(&self,other:&Self)->Result<Self,String>{let mut out=self.clone();for (k,v) in &other.0{if out.0.insert(k.clone(),v.clone()).is_some(){return Err("SMART_BUNDLE_CONFLICT".into());}}Ok(out)}
 fn override_values(&self,other:&Self)->Self{let mut out=self.clone();out.0.extend(other.0.clone());out}
 fn same(a:&UniformExprRef,b:&UniformExprRef)->bool{std::sync::Arc::ptr_eq(a,b)||matches!((a.as_ref(),b.as_ref()),(UniformExpr::Value(a),UniformExpr::Value(b)) if a.uniform().is_some()&&a.uniform()==b.uniform())}
 fn contains_physical_range(expr:&UniformExprRef)->bool{
  let mut seen=BTreeSet::new();let mut pending=vec![expr];
  while let Some(expr)=pending.pop(){if !seen.insert(std::sync::Arc::as_ptr(expr) as usize){continue;}
   match expr.as_ref(){UniformExpr::PhysicalRange{..}|UniformExpr::NormalizedSource{..}=>return true,UniformExpr::Blend{a,b,..}=>{pending.push(a);pending.push(b);},UniformExpr::Route{source,..}=>pending.push(source),_=>{}}
  }false
 }
 fn requires_physical_carrier(expr:&UniformExprRef)->bool{
  let mut seen=BTreeSet::new();let mut pending=vec![expr];
  while let Some(expr)=pending.pop(){if !seen.insert(std::sync::Arc::as_ptr(expr) as usize){continue;}
   match expr.as_ref(){UniformExpr::PhysicalRange{..}|UniformExpr::NormalizedSource{..}=>return true,UniformExpr::Value(v) if named_literal(v).is_err()=>return true,UniformExpr::Blend{a,b,..}=>pending.extend([a,b]),UniformExpr::Route{source,..}=>pending.push(source),_=>{}}
  }false
 }
 fn route(&self,routes:&BTreeMap<String,String>)->Self{Self(routes.iter().filter_map(|(to,from)|self.get(from).map(|source|(to.clone(),if to==from{source.clone()}else{std::sync::Arc::new(UniformExpr::Route{to:to.clone(),source:source.clone()})}))).collect())}
 fn blend(&self,other:&Self,node:&str)->Self{let mut out=self.clone();for (key,b) in &other.0{let next=match self.get(key){Some(a) if Self::same(a,b)=>a.clone(),Some(a)=>std::sync::Arc::new(UniformExpr::Blend{node:node.into(),a:a.clone(),b:b.clone()}),None=>b.clone()};out.0.insert(key.clone(),next);}out}
}
// Named endpoints are disposable references into the authorized graph, never
// persisted values. They are resolved only when the receiving property is used.
fn property_off(profile:&Value,key:&str)->bool{
 smart_bundle::descriptor(key).is_some_and(|d|profile["groupModes"][smart_bundle::surface_group(d)]=="OFF"||profile["groupModes"][smart_bundle::property_mode_key(key).as_str()]=="OFF")
}
fn named_semantic(key:&str)->bool{
 rw_material_system::material_graph::named_surface_socket(key).is_some()
}
// Only the already approved F1 composition fields. IOR and structural
// decisions keep their previous restrictions.
fn blend_physical_field(key:&str)->Option<rw_texture_compiler::PhysicalField>{
 match key{"specular_weight"|"emission_luminance"|"emission_color"|"thin_film_thickness"=>rw_texture_compiler::PhysicalField::from_semantic(key),_=>None}
}
fn named_literal(entry:&smart_bundle::Entry<'_>)->Result<Operator,String>{
 use rw_material_system::surface_profile::UniformValue;
 match entry.uniform(){Some(UniformValue::Number(v)) if (0.0..=1.0).contains(&v)=>Ok(Operator::Float{value:v as f32}),Some(UniformValue::Rgb(v)) if v.iter().all(|v|(0.0..=1.0).contains(v))=>Ok(Operator::Color{value:v.map(|x|x as f32)}),_=>Err("SMART_GRAPH_SPLIT_VALUE_UNSUPPORTED".into())}
}
fn surface_lane(key:&str)->Option<Channel>{MATERIAL_PORTS[..4].iter().position(|k|*k==key).map(|i|Channel::ALL[i])}
/// Derived, never persisted. Preserve the existing shared affine route when
/// possible; independent RGB endpoints are a CPU-only sealed IR operation.
#[derive(Clone,Copy,Debug,PartialEq)]
enum PhysicalRebase{Common(f32,f32),Rgb{start:[f32;3],end:[f32;3]}}
fn physical_blend_envelope(a:rw_texture_compiler::PhysicalRange,b:rw_texture_compiler::PhysicalRange)->Result<(rw_texture_compiler::PhysicalRange,[PhysicalRebase;2]),String>{
 use rw_texture_compiler::PhysicalRange;
 if a.field()!=b.field(){return Err("SMART_PHYSICAL_BLEND_RANGE_MISMATCH".into());}
 if a==b{return Ok((a,[PhysicalRebase::Common(1.,0.);2]));}
 let (a0,a1)=a.endpoints();let (b0,b1)=b.endpoints();
 let n=if a.field().is_rgb(){3}else{1};let mut lo=[0.;3];let mut hi=[0.;3];
 for i in 0..n{lo[i]=a0[i].min(a1[i]).min(b0[i]).min(b1[i]);hi[i]=a0[i].max(a1[i]).max(b0[i]).max(b1[i]);}
 let range=PhysicalRange::new(a.field(),lo,hi).ok_or("SMART_PHYSICAL_RANGE")?;
 let coefficients=|start:[f64;3],end:[f64;3]|->Result<PhysicalRebase,String>{
  let mut common=None;let mut independent=false;let mut starts=[0.;3];let mut ends=[1.;3];
  for i in 0..n{let width=hi[i]-lo[i];if width==0.0{continue;}
   let bias=((start[i]-lo[i])/width) as f32;let end_t=((end[i]-lo[i])/width) as f32;let factor=end_t-bias;
   let accurate=|t:f32,expected:f64|{let actual=lo[i]+width*f64::from(t);(0.0..=1.0).contains(&t)&&(actual-expected).abs()<=expected.abs()*2e-6};
   // Preserve the existing precision bound and reject collapsed direct
   // endpoints. A subtract/add affine can lose a small reversed HDR endpoint
   // even when both normalized endpoints themselves are representable.
   if !accurate(bias,start[i])||!accurate(end_t,end[i])||start[i]!=end[i]&&bias==end_t{return Err("SMART_PHYSICAL_BLEND_PRECISION".into());}
   let affine_ok=rw_material_system::material_ir::valid_binding_affine(factor,bias)&&(start[i]==end[i]||factor!=0.0)&&accurate((bias+factor).clamp(0.,1.),end[i]);
   if !affine_ok{if !a.field().is_rgb(){return Err("SMART_PHYSICAL_BLEND_PRECISION".into());}independent=true;}
   if common.is_some_and(|p|p!=(factor,bias)){independent=true;}else if common.is_none(){common=Some((factor,bias));}
   starts[i]=bias;ends[i]=end_t;
  }
  if independent{Ok(PhysicalRebase::Rgb{start:starts,end:ends})}else{let (f,b)=common.unwrap_or((1.,0.));Ok(PhysicalRebase::Common(f,b))}
 };
 Ok((range,[coefficients(a0,a1)?,coefficients(b0,b1)?]))
}
// A normalized outlet represents the actual value, not the normalized
// coefficient of a dimensional mapping. Only existing normalized sockets
// with a proved complete unit-domain range can expose this value.
fn physical_unit_rebase(range:rw_texture_compiler::PhysicalRange,key:&str)->Result<(Channel,PhysicalRebase),String>{
 use rw_texture_compiler::{PhysicalField,PhysicalRange};
 let field=range.field();if field.semantic()!=key{return Err("SMART_PHYSICAL_BLEND_RANGE_MISMATCH".into());}
 let (channel,end)=match field{
  PhysicalField::SpecularWeight=>(Channel::Roughness,[1.,0.,0.]),
  PhysicalField::EmissionColor=>(Channel::BaseColor,[1.;3]),
  _=>return Err("SMART_GRAPH_SPLIT_VALUE_UNSUPPORTED".into()),
 };
 let (a,b)=range.endpoints();if a.into_iter().chain(b).any(|v|!(0.0..=1.0).contains(&v)){return Err("SMART_GRAPH_SPLIT_PHYSICAL_DOMAIN".into());}
 let unit=PhysicalRange::new(field,[0.;3],end).ok_or("SMART_PHYSICAL_RANGE")?;
 let (envelope,[rebase,_])=physical_blend_envelope(range,unit)?;
 if envelope!=unit{return Err("SMART_GRAPH_SPLIT_PHYSICAL_DOMAIN".into());}
 Ok((channel,rebase))
}
fn bundle_lane(key:&str)->Option<Channel>{if key=="rw.generator.normalTS/1"{Some(Channel::Normal)}else{surface_lane(key)}}
fn auxiliary_lane(key:&str)->Option<Channel>{match key{"rw.generator.normalTS/1"=>Some(Channel::Normal),"rw.internal.legacyEmissionRadiance/1"=>Some(Channel::Emission),_=>None}}
fn channel_port(c:Channel)->&'static str{MATERIAL_PORTS[Channel::ALL.iter().position(|x|*x==c).expect("known channel")]}
fn channel_semantic(c:Channel)->&'static str{match c{Channel::Normal=>"rw.generator.normalTS/1",Channel::Emission=>"rw.internal.legacyEmissionRadiance/1",_=>channel_port(c)}}
struct Lower<'a>{graph:&'a UnifiedGraph,project:&'a Value,live:&'a SceneGeneratorSources,binding:&'a mut dyn FnMut(&GeneratorInstance,SampleRequest<'_>)->Result<CompositionSample,String>,builtins:BTreeMap<String,Value>,nodes:Vec<Node>,edges:Vec<Edge>,cache:BTreeMap<Endpoint,Endpoint>,op_ids:BTreeMap<String,String>,shapes:BTreeMap<Endpoint,SparseShape>,lane_cache:BTreeMap<(Endpoint,Channel),Endpoint>,uniform_cache:BTreeMap<usize,(UniformExprRef,smart_bundle::Entry<'static>)>,mask_cache:BTreeMap<String,f64>}
impl Lower<'_>{
 fn add(&mut self,operation:Operator)->Result<String,String>{if self.nodes.len()>=rw_material_system::material_ir::MAX_NODES{return Err("MAT_GRAPH_REACHABLE_BUDGET".into());}let id=format!("n{}",self.nodes.len());self.nodes.push(Node{id:id.clone(),operation});Ok(id)}
 fn link(&mut self,from:Endpoint,node:&str,port:&str){self.edges.push(Edge{from,to:Endpoint::new(node,port)});}
 fn parent(&self,key:&str,port:&str)->Option<Endpoint>{self.graph.edges.iter().find(|e|e.to.node==key&&e.to.port==port).map(|e|e.from.clone())}
 fn material_row(&self,id:&str)->Result<&Value,String>{self.builtins.get(id).or_else(||self.project["userMaterials"].as_array()?.iter().find(|m|m["id"].as_str()==Some(id))).ok_or_else(||"MAT_GRAPH_SOURCE".into())}
 fn authored_surface(&self,id:&str)->Result<Option<Value>,String>{let m=self.material_row(id)?;Ok(m.get("surface").or_else(||m.get("opticalProfile")).filter(|p|p["contract"].as_str()==Some(smart_bundle::SURFACE_CONTRACT)).cloned())}
 fn absent_split(&mut self,ep:&Endpoint,depth:usize)->Result<bool,String>{
  if depth>64{return Err("MAT_GRAPH_EXPANSION_DEPTH".into())}
  if let Some(id)=ep.node.strip_prefix("operator/"){let op=self.graph.nodes.iter().find(|n|n.id==id).map(|n|n.operation.clone());
   let selected=match &op{Some(Operator::Split)=>Some(Channel::ALL.into_iter().find(|c|c.port()==ep.port).ok_or("MAT_GRAPH_SLOT")?),_=>None};
   if let Some(c)=selected{let parent=self.parent(&ep.node,"material").ok_or("MAT_GRAPH_INCOMPLETE")?;return Ok(!self.shape(&parent,depth+1)?.slots.contains(&c));}
   if matches!(op,Some(Operator::BundleSplit{..}))&&ep.port!="remaining"{let parent=self.parent(&ep.node,"material").ok_or("MAT_GRAPH_INCOMPLETE")?;let shape=self.shape(&parent,depth+1)?;return Ok(match bundle_lane(&ep.port){Some(c)=>!shape.slots.contains(&c),None=>shape.extra.get(&ep.port).is_none()&&!shape.aux.contains_key(&ep.port)&&!shape.named.contains_key(&ep.port)});}
  }Ok(false)
 }
 fn named_direct(&mut self,node:&str,key:&str,depth:usize)->Result<bool,String>{
  let port=format!("property:{key}");
  if let Some(parent)=self.parent(node,&port){Ok(!self.absent_split(&parent,depth+1)?)}else{Ok(false)}
 }
 fn shape(&mut self,ep:&Endpoint,depth:usize)->Result<SparseShape,String>{
  if depth>64{return Err("MAT_GRAPH_EXPANSION_DEPTH".into())}if let Some(v)=self.shapes.get(ep){return Ok(v.clone())}
  let result=if let Some(id)=ep.node.strip_prefix("material/"){
   if ep.port!="bundle"{return Err("SMART_GRAPH_BUNDLE_ENDPOINT".into())}
   let base=if let Some(parent)=self.parent(&ep.node,"bundle"){self.shape(&parent,depth+1)?}else{SparseShape::default()};
   let mut slots=base.slots;let mut extra=base.extra;let mut aux=base.aux;let mut named=base.named;
   if let Some(p)=self.authored_surface(id)?{
    let input=smart_bundle::authored_inputs(&p).map_err(diag)?;
    named.retain(|key,_|!property_off(&p,key));
    // DIRECT outranks Bundle and retained local, but OFF does not demand it.
    for d in &rw_material_system::surface_profile::PROPERTIES{
     if named_semantic(d.id)&&!property_off(&p,d.id)&&self.named_direct(&ep.node,d.id,depth+1)?{
      named.insert(d.id.into(),Endpoint::new(&ep.node,&format!("property:{}",d.id)));
     }
    }
    let resolved=smart_bundle::resolve_surface(&input).map_err(diag)?;
    // Sparse output: defaults are not exported. The old tangent-normal and
    // radiance lanes are not the physical direction/emission-color semantics.
    for key in resolved.properties().keys(){if let Some(c)=surface_lane(key){slots.insert(c);}}
    // Reuse the native presence-only selector for deferred physical exports.
    // A named IR expression has already been selected above and is carried
    // separately; do not lower or substitute it just to discover membership.
    let local=UniformShape::from_bundle(resolved.properties());
    let mut selected=UniformShape::default();
    for d in &rw_material_system::surface_profile::PROPERTIES{
     if surface_lane(d.id).is_some(){continue;}
     let expression=match input.selection(d,extra.get(d.id).is_some(),named.contains_key(d.id)){
      smart_bundle::Provenance::Bundle=>extra.get(d.id),
      smart_bundle::Provenance::Local|smart_bundle::Provenance::Override|smart_bundle::Provenance::ForcedOff=>local.get(d.id),
      _=>None,
     };
     if let Some(expression)=expression{selected.0.insert(d.id.into(),expression.clone());}
    }
    extra=selected;
    // D27: Surface exports consumed properties only. Use explicit Combine or
    // Filter if auxiliary generator data should be passed through downstream.
    aux.clear();
   }else{if !named.is_empty()||self.graph.edges.iter().any(|e|e.to.node==ep.node&&rw_material_system::material_graph::surface_property_input(&e.to.port).is_some()){return Err("SMART_GRAPH_SURFACE_REQUIRED".into());}slots.extend(Channel::ALL);}
   for c in Channel::ALL{let port=channel_port(c);if let Some(parent)=self.parent(&ep.node,port){if !self.absent_split(&parent,depth+1)?||self.direct_binding(id,port){slots.insert(c);}}else if self.direct_binding(id,port){slots.insert(c);}}
   SparseShape{slots,extra,aux,named}
  }else if let Some(id)=ep.node.strip_prefix("operator/"){
   let n=self.graph.nodes.iter().find(|n|n.id==id).ok_or("MAT_GRAPH_NODE")?.clone();
   match n.operation.clone(){
    Operator::BundlePhysicalRange{semantic,start,end}=>{
     let field=rw_texture_compiler::PhysicalField::from_semantic(&semantic).ok_or("SMART_PHYSICAL_RANGE")?;
     let range=rw_texture_compiler::PhysicalRange::new(field,start,end).ok_or("SMART_PHYSICAL_RANGE")?;
     let p=self.parent(&ep.node,"value").ok_or("MAT_GRAPH_INCOMPLETE")?;
     if self.absent_split(&p,depth+1)?{SparseShape::default()}else{SparseShape{extra:UniformShape(BTreeMap::from([(semantic,std::sync::Arc::new(UniformExpr::PhysicalRange{range,node:ep.node.clone()}))])),..Default::default()}}
    },
    Operator::BundleUniform{properties}=>{
     let bundle=smart_bundle::canonical_uniform_bundle(&properties).map_err(diag)?;
     let slots=bundle.keys().filter_map(surface_lane).collect();
     let core=bundle.keys().filter(|k|surface_lane(k).is_some()).map(str::to_owned).collect();
     let extra=UniformShape::from_bundle(&bundle.filter(&core,false).map_err(diag)?);
     SparseShape{slots,extra,..Default::default()}
    },
    Operator::Combine{channels}=>{let mut slots=BTreeSet::new();for c in channels{if let Some(parent)=self.parent(&ep.node,c.port()){if !self.absent_split(&parent,depth+1)?{slots.insert(c);}}else if n.local_operator(c.port()).is_some(){slots.insert(c);}else{return Err(format!("MAT_GRAPH_INCOMPLETE: combine / {}",c.port()))}}SparseShape{slots,..Default::default()}},
    Operator::Blend=>{let a=self.parent(&ep.node,"base").ok_or("MAT_GRAPH_INCOMPLETE")?;let b=self.parent(&ep.node,"top").ok_or("MAT_GRAPH_INCOMPLETE")?;let mut a=self.shape(&a,depth+1)?;let mut b=self.shape(&b,depth+1)?;
     if let Some(top)=self.literal_blend_side(&ep.node){
      // Sparse union: the chosen side wins only where both sides are present.
      // Do not touch the discarded source, even to determine its execution rate.
      let (mut chosen,other)=if top{(b,a)}else{(a,b)};
      chosen.slots.extend(other.slots);
      for (key,value) in other.named{if chosen.extra.get(&key).is_none(){chosen.named.entry(key).or_insert(value);}}
      for (key,value) in other.extra.0{if !chosen.named.contains_key(&key){chosen.extra.0.entry(key).or_insert(value);}}
      for (key,value) in other.aux{chosen.aux.entry(key).or_insert(value);}
      if chosen.slots.len()+chosen.extra.len()+chosen.aux.len()+chosen.named.len()>smart_bundle::MAX_ENTRIES{return Err("SMART_BUNDLE_BUDGET".into());}
      self.shapes.insert(ep.clone(),chosen.clone());return Ok(chosen);
     }
     // Do not discard dimensional metadata when a normalized named value is
     // blended with an explicit range or a proved wide physical expression.
     // Preserve the established normalized route in every other case.
     for field in ["specular_weight","emission_luminance","emission_color","thin_film_thickness"]{
      if a.extra.get(field).is_some_and(UniformShape::requires_physical_carrier){
       if let Some(endpoint)=b.named.remove(field){b.extra.0.insert(field.into(),std::sync::Arc::new(UniformExpr::NormalizedSource{semantic:field.into(),endpoint}));}
      }
      if b.extra.get(field).is_some_and(UniformShape::requires_physical_carrier){
       if let Some(endpoint)=a.named.remove(field){a.extra.0.insert(field.into(),std::sync::Arc::new(UniformExpr::NormalizedSource{semantic:field.into(),endpoint}));}
      }
     }
     // A one-sided semantic keeps its exact source. A two-sided named
     // property uses the ordinary scalar/color Mix with the actual mask.
     let mut named=a.named.clone();named.extend(b.named.clone());
     if self.parent(&ep.node,"mask").is_some_and(|m|self.has_field_ancestor(&m)){
      for key in a.extra.keys().filter(|k|named_semantic(k)&&b.extra.get(k).is_some()){
       let left=a.extra.get(key).expect("present key");let right=b.extra.get(key).expect("present key");
       if UniformShape::same(left,right)||UniformShape::contains_physical_range(left)||UniformShape::contains_physical_range(right){continue;}
       // Never evaluate a Uniform expression while discovering membership.
       // Wide physical values stay deferred unless both operands are already
       // proved normalized constants. A later Filter/OFF can discard them.
       if smart_bundle::descriptor(key).is_some_and(|d|matches!(d.kind,rw_material_system::surface_profile::Kind::HdrRgb|rw_material_system::surface_profile::Kind::Nonnegative)){
        if !matches!((left.as_ref(),right.as_ref()),(UniformExpr::Value(x),UniformExpr::Value(y)) if named_literal(x).is_ok()&&named_literal(y).is_ok()){continue;}
       }
       named.insert(key.to_owned(),Endpoint::new(&ep.node,key));
      }
     }
     for (key,source) in &mut named{let ap=a.named.get(key);let bp=b.named.get(key);let both=(ap.is_some()||a.extra.get(key).is_some())&&(bp.is_some()||b.extra.get(key).is_some());if both&&!(ap.is_some()&&ap==bp){*source=Endpoint::new(&ep.node,key);}}
     let keys=named.keys().cloned().collect::<BTreeSet<_>>();let ae=a.extra.filter(&keys,false);let be=b.extra.filter(&keys,false);
     // Keep the exact native Uniform interpolation rule, but execute only the
     // selected semantic. A field-dependent mask for a physical U-only value
     // is still rejected if that value reaches the receiver.
     let extra=ae.blend(&be,&ep.node);let mut aux=a.aux;
     // Sparse membership only. A shared auxiliary semantic is lowered with
     // the existing typed Mix kernel iff a Split consumer actually selects it.
     // This includes role-qualified Mask/Data/Color/Normal, without making
     // unconsumed auxiliary inputs a dependency of a Surface.
     for (key,value) in b.aux{let source=if aux.get(&key).is_some_and(|a|a!=&value){Endpoint::new(&ep.node,&key)}else{value};aux.insert(key,source);}SparseShape{slots:a.slots.union(&b.slots).copied().collect(),extra,aux,named}},
    Operator::Overlay{slot_modes}=>{let a=self.parent(&ep.node,"base").ok_or("MAT_GRAPH_INCOMPLETE")?;let b=self.parent(&ep.node,"detail").ok_or("MAT_GRAPH_INCOMPLETE")?;let mut a=self.shape(&a,depth+1)?;let b=self.shape(&b,depth+1)?;
     if !b.extra.is_empty()||!b.aux.is_empty()||!b.named.is_empty(){return Err("SMART_GRAPH_OVERLAY_UNSELECTED_SEMANTIC".into())}
     if b.slots.len()!=slot_modes.len(){return Err("MAT_GRAPH_INCOMPLETE: overlay detail must contain exactly the selected lanes".into());}
     for m in slot_modes{if !b.slots.contains(&m.channel)||matches!(m.mode,rw_material_system::material_graph::OverlayMode::Multiply)&&!a.slots.contains(&m.channel){return Err("MAT_GRAPH_INCOMPLETE: overlay".into())}a.slots.insert(m.channel);}a},
    Operator::BundleCombine|Operator::BundleOverride=>{let combine=matches!(&n.operation,Operator::BundleCombine);let a=self.parent(&ep.node,if combine{"a"}else{"base"}).ok_or("MAT_GRAPH_INCOMPLETE")?;let b=self.parent(&ep.node,if combine{"b"}else{"detail"}).ok_or("MAT_GRAPH_INCOMPLETE")?;let a=self.shape(&a,depth+1)?;let b=self.shape(&b,depth+1)?;
     if combine&&a.slots.intersection(&b.slots).next().is_some(){return Err("SMART_BUNDLE_CONFLICT".into())}
     if combine&&(a.named.keys().any(|k|b.named.contains_key(k)||b.extra.get(k).is_some())||b.named.keys().any(|k|a.extra.get(k).is_some())){return Err("SMART_BUNDLE_CONFLICT".into());}
     let mut named=a.named;named.retain(|k,_|b.extra.get(k).is_none());named.extend(b.named);
     let keys=named.keys().cloned().collect::<BTreeSet<_>>();let extra=if combine{a.extra.combine(&b.extra)?}else{a.extra.override_values(&b.extra)}.filter(&keys,false);let mut aux=a.aux;for (key,value) in b.aux{if combine&&aux.contains_key(&key){return Err("SMART_BUNDLE_CONFLICT".into());}aux.insert(key,value);}if aux.len()+extra.len()+named.len()+a.slots.union(&b.slots).count()>smart_bundle::MAX_ENTRIES{return Err("SMART_BUNDLE_BUDGET".into());}SparseShape{slots:a.slots.union(&b.slots).copied().collect(),extra,aux,named}},
    Operator::BundleRoute{routes}=>{
     smart_bundle::validate_routes(&routes).map_err(diag)?;
     let parent=self.parent(&ep.node,"material").ok_or("MAT_GRAPH_INCOMPLETE")?;let a=self.shape(&parent,depth+1)?;
     let mut out=SparseShape::default();
     for (to,from) in &routes{
      let from_lane=bundle_lane(from);let to_lane=bundle_lane(to);
      let exists=from_lane.is_some_and(|c|a.slots.contains(&c))||a.named.contains_key(from)||a.extra.get(from).is_some()||a.aux.contains_key(from);
      if !exists{continue;}
      if let Some(c)=to_lane{out.slots.insert(c);}
      else if smart_bundle::descriptor(to).is_some_and(|d|d.group=="Auxiliary"){out.aux.insert(to.clone(),Endpoint::new(&ep.node,to));}
      else if a.extra.get(from).is_some(){/* deferred alias, admitted by the native Entry when selected */}
      else if named_semantic(to){out.named.insert(to.clone(),Endpoint::new(&ep.node,to));}
      else{return Err("SMART_ROUTE_INCOMPATIBLE".into());}
     }
     let core=routes.keys().filter(|k|bundle_lane(k).is_some()).cloned().collect::<BTreeSet<_>>();
     out.extra=a.extra.route(&routes).filter(&core,false);out
    },
    Operator::BundleFilter{keys,..}|Operator::BundleSplit{keys}=>{let allow=matches!(&n.operation,Operator::BundleFilter{allow:true,..});let keys=keys.into_iter().collect::<BTreeSet<_>>();if keys.iter().any(|k|smart_bundle::descriptor(k).is_none()){return Err("SMART_SEMANTIC_UNKNOWN".into());}let p=self.parent(&ep.node,"material").ok_or("MAT_GRAPH_INCOMPLETE")?;let a=self.shape(&p,depth+1)?;
     SparseShape{slots:a.slots.into_iter().filter(|c|keys.contains(channel_semantic(*c))==allow).collect(),extra:a.extra.filter(&keys,allow),aux:a.aux.into_iter().filter(|(k,_)|keys.contains(k)==allow).collect(),named:a.named.into_iter().filter(|(k,_)|keys.contains(k)==allow).collect()}},
    Operator::BundleMap{semantic}=>{let p=self.parent(&ep.node,"value").ok_or("MAT_GRAPH_INCOMPLETE")?;if self.absent_split(&p,depth+1)?{SparseShape::default()}else if let Some(c)=bundle_lane(&semantic){SparseShape{slots:[c].into_iter().collect(),..Default::default()}}else if smart_bundle::descriptor(&semantic).is_some_and(|d|d.group=="Auxiliary"){SparseShape{aux:BTreeMap::from([(semantic,Endpoint::new(&ep.node,"value"))]),..Default::default()}}else if named_semantic(&semantic)&&self.has_field_ancestor(&p){
     SparseShape{named:BTreeMap::from([(semantic,Endpoint::new(&ep.node,"value"))]),..Default::default()}
    }else{
     let expression=std::sync::Arc::new(UniformExpr::Fold{semantic:semantic.clone(),node:ep.node.clone()});
     SparseShape{extra:UniformShape(BTreeMap::from([(semantic,expression)])),..Default::default()}}},
    _=>return Err("SMART_GRAPH_BUNDLE_ENDPOINT".into())
   }
  }else{return Err("SMART_GRAPH_BUNDLE_ENDPOINT".into())};
  if result.slots.len()+result.extra.len()+result.aux.len()+result.named.len()>smart_bundle::MAX_ENTRIES{return Err("SMART_BUNDLE_BUDGET".into());}
  self.shapes.insert(ep.clone(),result.clone());Ok(result)
 }
 // Structural reachability only: do not load a source while resolving sparse
 // membership (an OFF/filter/override may discard the entire branch).
 fn has_field_ancestor(&self,ep:&Endpoint)->bool{
  let mut seen=BTreeSet::new();let mut pending=vec![ep.node.clone()];
  while let Some(node)=pending.pop(){if !seen.insert(node.clone()){continue;}
   if node.starts_with("generator/")||node.strip_prefix("operator/").is_some_and(|id|self.graph.nodes.iter().any(|n|n.id==id&&matches!(&n.operation,Operator::GeometryAttribute{..})))||node.strip_prefix("material/").is_some_and(|id|self.live.connections.iter().any(|c|c.material_id==id)||self.project.pointer("/textureDrafts/bindings").and_then(Value::as_array).is_some_and(|rows|rows.iter().any(|r|r["materialId"].as_str()==Some(id)))){return true;}
   pending.extend(self.graph.edges.iter().filter(|e|e.to.node==node).map(|e|e.from.node.clone()));
  }false
 }
 /// Select only a proved authored endpoint, never a speculative computed mask.
 fn literal_blend_side(&self,node:&str)->Option<bool>{
  let blend=self.graph.nodes.iter().find(|n|node.strip_prefix("operator/")==Some(n.id.as_str()))?;
  if !matches!(&blend.operation,Operator::Blend){return None;}
  let mask=if let Some(edge)=self.graph.edges.iter().find(|e|e.to.node==node&&e.to.port=="mask"){
   if edge.conversion.is_some()||edge.from.port!="value"{return None;}
   self.graph.nodes.iter().find(|n|edge.from.node.strip_prefix("operator/")==Some(n.id.as_str()))?.operation.clone()
  }else{blend.local_operator("mask")?};
  match mask{Operator::MaskValue{value} if value==0.0=>Some(false),Operator::MaskValue{value} if value==1.0=>Some(true),_=>None}
 }
 // Demand-only proof for local native mask math. Do not visit any field source
 // just to discover sparse membership. Failed speculative uniform proof keeps
 // the ordinary strict evaluation path (including equal-value folding).
 fn computed_blend_side(&mut self,node:&str,depth:usize)->Option<bool>{
  if let Some(side)=self.literal_blend_side(node){return Some(side);}
  if self.parent(node,"mask").is_some_and(|p|self.has_field_ancestor(&p)){return None;}
  match self.uniform_mask(node,depth).ok()?{0.0=>Some(false),1.0=>Some(true),_=>None}
 }
 fn rebase_physical(&mut self,source:Endpoint,channel:Channel,rebase:PhysicalRebase)->Result<Endpoint,String>{
  let op=match rebase{
   PhysicalRebase::Common(factor,bias)=>{if factor==1.0&&bias==0.0{return Ok(source);}Operator::LaneAffine{channel,factor,bias}},
   PhysicalRebase::Rgb{start,end}=>{if channel!=Channel::BaseColor{return Err("SMART_PHYSICAL_BLEND_RANGE_MISMATCH".into());}Operator::RgbRebase{start,end}},
  };
  let node=self.add(op)?;self.link(source,&node,"source");Ok(Endpoint::new(&node,"value"))
 }
 fn physical_uniform_branch(&mut self,expr:&UniformExprRef,field:rw_texture_compiler::PhysicalField,depth:usize)->Result<(rw_texture_compiler::PhysicalRange,Endpoint),String>{
  use rw_material_system::surface_profile::UniformValue;
  let value=self.eval_uniform(expr,depth+1)?;
  if value.key()!=field.semantic(){return Err("SMART_PHYSICAL_BLEND_RANGE_MISMATCH".into());}
  let (v,op)=match value.uniform(){
   Some(UniformValue::Number(v)) if !field.is_rgb()=>([v,0.,0.],Operator::Float{value:0.}),
   Some(UniformValue::Rgb(v)) if field.is_rgb()=>(v,Operator::Color{value:[0.;3]}),
   _=>return Err("SMART_PHYSICAL_BLEND_UNQUALIFIED".into())};
  let range=rw_texture_compiler::PhysicalRange::new(field,v,v).ok_or("SMART_PHYSICAL_RANGE")?;
  Ok((range,Endpoint::new(&self.add(op)?,"value")))
 }
 // Two actual physical Uniform entries and a spatial mask define an exact
 // typed range. No arbitrary IOR/structural interpolation is introduced.
 fn physical_uniform_pair(&mut self,node:&str,a:&UniformExprRef,b:&UniformExprRef,depth:usize)->Result<Option<(rw_texture_compiler::PhysicalRange,Endpoint)>,String>{
  use rw_material_system::surface_profile::UniformValue;
  if !self.parent(node,"mask").is_some_and(|m|self.has_field_ancestor(&m)){return Ok(None);}
  let a=self.eval_uniform(a,depth+1)?;let b=self.eval_uniform(b,depth+1)?;
  if a.key()!=b.key(){return Err("SMART_PHYSICAL_BLEND_RANGE_MISMATCH".into());}
  if a.uniform().is_some()&&a.uniform()==b.uniform(){return Ok(None);}
  let Some(field)=blend_physical_field(a.key()) else{return Ok(None)};
  let channel=if field.is_rgb(){Channel::BaseColor}else{Channel::Roughness};
  let (start,end,lo,hi)=match (a.uniform(),b.uniform()){
   (Some(UniformValue::Number(x)),Some(UniformValue::Number(y))) if !field.is_rgb()=>([x,0.,0.],[y,0.,0.],Operator::Float{value:0.},Operator::Float{value:1.}),
   (Some(UniformValue::Rgb(x)),Some(UniformValue::Rgb(y))) if field.is_rgb()=>(x,y,Operator::Color{value:[0.;3]},Operator::Color{value:[1.;3]}),
   _=>return Err("SMART_PHYSICAL_BLEND_UNQUALIFIED".into()),
  };
  let range=rw_texture_compiler::PhysicalRange::new(field,start,end).ok_or("SMART_PHYSICAL_RANGE")?;
  let mask=self.input_source(node,"mask",depth+1)?.ok_or("MAT_GRAPH_INCOMPLETE")?;
  let x=Endpoint::new(&self.add(lo)?,"value");let y=Endpoint::new(&self.add(hi)?,"value");let blend=self.add(Operator::LaneBlend{channel})?;
  self.link(x,&blend,"base");self.link(y,&blend,"top");self.link(mask,&blend,"mask");Ok(Some((range,Endpoint::new(&blend,"value"))))
 }
 // The selected expression is a shared DAG. Memoize within this lowering
 // request so repeated nested Blends cannot expand exponentially.
 fn physical_range_root(&mut self,expr:&UniformExprRef,depth:usize)->Result<Option<(rw_texture_compiler::PhysicalRange,Endpoint)>,String>{
  self.physical_range_root_cached(expr,depth,&mut BTreeMap::new())
 }
 fn physical_range_root_cached(&mut self,expr:&UniformExprRef,depth:usize,memo:&mut BTreeMap<usize,Option<(rw_texture_compiler::PhysicalRange,Endpoint)>>)->Result<Option<(rw_texture_compiler::PhysicalRange,Endpoint)>,String>{
  if depth>64{return Err("MAT_GRAPH_EXPANSION_DEPTH".into());}
  let id=std::sync::Arc::as_ptr(expr) as usize;
  if let Some(value)=memo.get(&id){return Ok(value.clone());}
  let result=self.physical_range_root_inner(expr,depth,memo)?;
  memo.insert(id,result.clone());Ok(result)
 }
 fn physical_range_root_inner(&mut self,expr:&UniformExprRef,depth:usize,memo:&mut BTreeMap<usize,Option<(rw_texture_compiler::PhysicalRange,Endpoint)>>)->Result<Option<(rw_texture_compiler::PhysicalRange,Endpoint)>,String>{
  match expr.as_ref(){
   UniformExpr::NormalizedSource{semantic,endpoint}=>{
    let field=blend_physical_field(semantic).ok_or("SMART_PHYSICAL_BLEND_UNQUALIFIED")?;
    let end=if field.is_rgb(){[1.;3]}else{[1.,0.,0.]};
    let range=rw_texture_compiler::PhysicalRange::new(field,[0.;3],end).ok_or("SMART_PHYSICAL_RANGE")?;
    Ok(Some((range,self.resolve_named(endpoint,semantic,depth+1)?)))
   },
   UniformExpr::PhysicalRange{range,node}=>{
    let Some(parent)=self.graph.edges.iter().find(|e|e.to.node==*node&&e.to.port=="value").map(|e|e.from.clone()) else{return Ok(None)};
    if !self.has_field_ancestor(&parent){return Ok(None);}
    Ok(Some((*range,self.input_source(node,"value",depth+1)?.ok_or("MAT_GRAPH_INCOMPLETE")?)))
   },
   UniformExpr::Route{to,source}=>{
    let Some((range,endpoint))=self.physical_range_root_cached(source,depth+1,memo)? else{return Ok(None)};
    if !smart_bundle::route_compatible(range.field().semantic(),to){return Err("SMART_ROUTE_INCOMPATIBLE".into());}
    let Some(target)=rw_texture_compiler::PhysicalField::from_semantic(to) else{return Ok(None)};
    let (a,b)=range.endpoints();let range=rw_texture_compiler::PhysicalRange::new(target,a,b).ok_or("SMART_PHYSICAL_RANGE")?;
    Ok(Some((range,endpoint)))
   },
   UniformExpr::Blend{node,a,b}=>{
    if UniformShape::same(a,b){return self.physical_range_root_cached(a,depth+1,memo);}
    if let Some(top)=self.computed_blend_side(node,depth+1){return self.physical_range_root_cached(if top{b}else{a},depth+1,memo);}
    let left=self.physical_range_root_cached(a,depth+1,memo)?;let right=self.physical_range_root_cached(b,depth+1,memo)?;
    let ((ra,x),(rb,y))=match (left,right){
     (None,None)=>return self.physical_uniform_pair(node,a,b,depth+1),
     (Some(left),None)=>{let right=self.physical_uniform_branch(b,left.0.field(),depth+1)?;(left,right)},
     (None,Some(right))=>{let left=self.physical_uniform_branch(a,right.0.field(),depth+1)?;(left,right)},
     (Some(left),Some(right))=>(left,right)};
    if ra==rb&&x==y{return Ok(Some((ra,x)));}
    // An authored spatial PhysicalRange explicitly chooses numeric IOR
    // parameter interpolation, not a mixture of optical closures. Keep the
    // ordinary surface IOR domain; Thin Film IOR is target-neutral reference
    // only. Implicit Uniform-pair spatial IOR is still fenced.
    let channel=match ra.field().semantic(){
     "specular_weight"|"emission_luminance"|"thin_film_thickness"=>Channel::Roughness,
     "emission_color"=>Channel::BaseColor,
     "thin_film_ior"=>Channel::Roughness,
     "specular_ior"|"coat_ior" if ra.field()==rb.field()&&ra.ordinary_specular()&&rb.ordinary_specular()=>Channel::Roughness,
     _=>return Err("SMART_PHYSICAL_BLEND_UNQUALIFIED".into())};
    let (range,[fa,fb])=physical_blend_envelope(ra,rb)?;
    let x=self.rebase_physical(x,channel,fa)?;let y=self.rebase_physical(y,channel,fb)?;
    let n=self.graph.nodes.iter().find(|n|node.strip_prefix("operator/")==Some(n.id.as_str())).ok_or("MAT_GRAPH_NODE")?.clone();
    let mask=if let Some(v)=self.input_source(node,"mask",depth+1)?{v}else{Endpoint::new(&self.add(n.local_operator("mask").ok_or("MAT_GRAPH_INCOMPLETE")?)?,"value")};
    let blend=self.add(Operator::LaneBlend{channel})?;
    self.link(x,&blend,"base");self.link(y,&blend,"top");self.link(mask,&blend,"mask");
    Ok(Some((range,Endpoint::new(&blend,"value"))))
   },
   _=>Ok(None),
  }
 }
 fn eval_uniform(&mut self,expr:&UniformExprRef,depth:usize)->Result<smart_bundle::Entry<'static>,String>{
  if depth>64{return Err("MAT_GRAPH_EXPANSION_DEPTH".into());}
  // Scoped memo only: keep the Arc alive for the lifetime of the pointer key.
  // No value/proof is reusable across an authoring snapshot or job.
  let id=std::sync::Arc::as_ptr(expr) as usize;
  if let Some((_,entry))=self.uniform_cache.get(&id){return Ok(entry.clone());}
  let entry=self.eval_uniform_inner(expr,depth)?;
  self.uniform_cache.insert(id,(expr.clone(),entry.clone()));Ok(entry)
 }
 fn uniform_mask(&mut self,node:&str,depth:usize)->Result<f64,String>{
  if let Some(weight)=self.mask_cache.get(node){return Ok(*weight);}
  let n=self.graph.nodes.iter().find(|n|node.strip_prefix("operator/")==Some(n.id.as_str())).ok_or("MAT_GRAPH_NODE")?.clone();
  let source=if let Some(source)=self.input_source(node,"mask",depth+1)?{source}else{Endpoint::new(&self.add(n.local_operator("mask").ok_or("MAT_GRAPH_INCOMPLETE")?)?,"value")};
  let weight=match self.folded_property("rw.generator.mask/1",&source).map_err(|e|format!("SMART_GRAPH_ADVANCED_BLEND_REQUIRES_UNIFORM_MASK: {e}"))?.uniform(){Some(rw_material_system::surface_profile::UniformValue::Number(v))=>v,_=>return Err("SMART_GRAPH_ADVANCED_BLEND_REQUIRES_UNIFORM_MASK".into())};
  self.mask_cache.insert(node.to_owned(),weight);Ok(weight)
 }
 fn eval_uniform_inner(&mut self,expr:&UniformExprRef,depth:usize)->Result<smart_bundle::Entry<'static>,String>{
  match expr.as_ref(){
   UniformExpr::Value(entry)=>Ok(entry.clone()),
   UniformExpr::NormalizedSource{semantic,endpoint}=>{let source=self.resolve_named(endpoint,semantic,depth+1)?;self.folded_property(semantic,&source)},
   UniformExpr::Fold{semantic,node}=>{let source=self.input_source(node,"value",depth+1)?.ok_or("MAT_GRAPH_INCOMPLETE")?;self.folded_property(semantic,&source)},
   UniformExpr::PhysicalRange{range,node}=>{
    let source=self.input_source(node,"value",depth+1)?.ok_or("MAT_GRAPH_INCOMPLETE")?;
    let doc=projected_document("user:property-root","physical_range",self.nodes.clone(),self.edges.clone(),[source.node.as_str()])?;
    let roots=BTreeMap::from([("property_value".to_owned(),source)]);
    // No admitted fields here: this production path accepts only proved U.
    if !demand(&doc).is_empty(){return Err("SMART_PHYSICAL_SPATIAL_TARGET_PENDING".into());}
    let plan=doc.plan_roots("user:property-root",&roots,&BTreeMap::new(),||false).map_err(diag)?;
    smart_bundle::Entry::folded_physical_range(*range,&plan,"property_value").map_err(diag)
   },
   UniformExpr::Route{to,source}=>self.eval_uniform(source,depth+1)?.routed(to).map_err(diag),
   UniformExpr::Blend{node,a,b}=>{
    if UniformShape::same(a,b){return self.eval_uniform(a,depth+1);}
    if let Some(top)=self.computed_blend_side(node,depth+1){return self.eval_uniform(if top{b}else{a},depth+1);}
    let a=self.eval_uniform(a,depth+1)?;let b=self.eval_uniform(b,depth+1)?;
    if a.key()!=b.key(){return Err("SMART_GRAPH_PROPERTY_ENDPOINT".into());}
    if a.uniform().is_some()&&a.uniform()==b.uniform(){return Ok(a);}
    let weight=self.uniform_mask(node,depth)?;
    a.blend_uniform(&b,weight).map_err(diag)
   }
  }
 }
 fn deferred_has_spatial_mask(&self,expr:&UniformExprRef)->bool{
  let mut seen=BTreeSet::new();let mut pending=vec![expr];
  while let Some(expr)=pending.pop(){if !seen.insert(std::sync::Arc::as_ptr(expr) as usize){continue;}
   match expr.as_ref(){UniformExpr::Blend{node,a,b}=>{if self.parent(node,"mask").is_some_and(|m|self.has_field_ancestor(&m)){return true;}pending.extend([a,b]);},UniformExpr::Route{source,..}=>pending.push(source),_=>{}}
  }false
 }
 // Classify only a demanded deferred semantic. Preserve the previous
 // normalized path for nested blends whose selected leaves really fit it.
 fn deferred_normalized_candidate(&mut self,expr:&UniformExprRef,key:&str,depth:usize)->Result<bool,String>{
  if !named_semantic(key)||UniformShape::contains_physical_range(expr)||!self.deferred_has_spatial_mask(expr){return Ok(false);}
  self.normalized_domain(expr,depth,&mut BTreeMap::new())
 }
 fn normalized_domain(&mut self,expr:&UniformExprRef,depth:usize,memo:&mut BTreeMap<usize,bool>)->Result<bool,String>{
  if depth>64{return Err("MAT_GRAPH_EXPANSION_DEPTH".into());}
  let id=std::sync::Arc::as_ptr(expr) as usize;if let Some(v)=memo.get(&id){return Ok(*v);}
  let result=if self.deferred_has_spatial_mask(expr){match expr.as_ref(){
   UniformExpr::Route{source,..}=>self.normalized_domain(source,depth+1,memo)?,
   UniformExpr::Blend{node,a,b}=>if UniformShape::same(a,b){self.normalized_domain(a,depth+1,memo)?}else if let Some(top)=self.computed_blend_side(node,depth+1){self.normalized_domain(if top{b}else{a},depth+1,memo)?}else{self.normalized_domain(a,depth+1,memo)?&&self.normalized_domain(b,depth+1,memo)?},
   _=>named_literal(&self.eval_uniform(expr,depth+1)?).is_ok(),
  }}else{named_literal(&self.eval_uniform(expr,depth+1)?).is_ok()};memo.insert(id,result);Ok(result)
 }
 fn deferred_normalized(&mut self,expr:&UniformExprRef,key:&str,depth:usize)->Result<Endpoint,String>{
  self.deferred_normalized_cached(expr,key,depth,&mut BTreeMap::new())
 }
 fn deferred_normalized_cached(&mut self,expr:&UniformExprRef,key:&str,depth:usize,memo:&mut BTreeMap<usize,Endpoint>)->Result<Endpoint,String>{
  if depth>64{return Err("MAT_GRAPH_EXPANSION_DEPTH".into());}
  let id=std::sync::Arc::as_ptr(expr) as usize;
  if let Some(value)=memo.get(&id){return Ok(value.clone());}
  let result=self.deferred_normalized_inner(expr,key,depth,memo)?;memo.insert(id,result.clone());Ok(result)
 }
 fn deferred_normalized_inner(&mut self,expr:&UniformExprRef,key:&str,depth:usize,memo:&mut BTreeMap<usize,Endpoint>)->Result<Endpoint,String>{
  if !UniformShape::contains_physical_range(expr)&&self.deferred_has_spatial_mask(expr){
   match expr.as_ref(){
    UniformExpr::Route{source,..}=>return self.deferred_normalized_cached(source,key,depth+1,memo),
    UniformExpr::Blend{node,a,b}=>{
     if UniformShape::same(a,b){return self.deferred_normalized_cached(a,key,depth+1,memo);}
     if let Some(top)=self.computed_blend_side(node,depth+1){return self.deferred_normalized_cached(if top{b}else{a},key,depth+1,memo);}
     if !self.deferred_has_spatial_mask(a)&&!self.deferred_has_spatial_mask(b){let x=self.eval_uniform(a,depth+1)?;let y=self.eval_uniform(b,depth+1)?;if x.uniform().is_some()&&x.uniform()==y.uniform(){return Ok(Endpoint::new(&self.add(named_literal(&x)?)?,"value"));}}
     let x=self.deferred_normalized_cached(a,key,depth+1,memo)?;let y=self.deferred_normalized_cached(b,key,depth+1,memo)?;if x==y{return Ok(x);}
     let channel=match rw_material_system::material_graph::semantic_value_socket(key){Some((_,rw_material_system::material_graph::Socket::Scalar))=>Channel::Roughness,Some((_,rw_material_system::material_graph::Socket::Color))=>Channel::BaseColor,_=>return Err("SMART_GRAPH_SPLIT_VALUE_UNSUPPORTED".into())};
     let n=self.graph.nodes.iter().find(|n|node.strip_prefix("operator/")==Some(n.id.as_str())).ok_or("MAT_GRAPH_NODE")?.clone();
     let m=if let Some(source)=self.input_source(node,"mask",depth+1)?{source}else{Endpoint::new(&self.add(n.local_operator("mask").ok_or("MAT_GRAPH_INCOMPLETE")?)?,"value")};
     let blend=self.add(Operator::LaneBlend{channel})?;self.link(x,&blend,"base");self.link(y,&blend,"top");self.link(m,&blend,"mask");return Ok(Endpoint::new(&blend,"value"));
    },_=>{}
   }
  }
  let entry=self.eval_uniform(expr,depth+1)?;let op=named_literal(&entry)?;Ok(Endpoint::new(&self.add(op)?,"value"))
 }
 // Shared outlet lowering for Split and a deferred named Blend operand.
 // The physical envelope is retained until this actual normalized consumer
 // requests it; only a proven unit-domain value may discard that sidecar.
 fn deferred_value(&mut self,expr:&UniformExprRef,key:&str,depth:usize)->Result<Endpoint,String>{
  if matches!(key,"specular_weight"|"emission_color")&&(UniformShape::contains_physical_range(expr)||self.deferred_has_spatial_mask(expr)&&UniformShape::requires_physical_carrier(expr)){
   if let Some((range,endpoint))=self.physical_range_root(expr,depth+1)?{
    let (channel,rebase)=physical_unit_rebase(range,key)?;
    return self.rebase_physical(endpoint,channel,rebase);
   }
  }
  self.deferred_normalized(expr,key,depth+1)
 }
 fn named_source(&mut self,shape:&SparseShape,key:&str,depth:usize)->Result<Endpoint,String>{
  if let Some(ep)=shape.named.get(key){self.resolve_named(ep,key,depth+1)}else{self.deferred_value(shape.extra.get(key).ok_or("SMART_GRAPH_PROPERTY_ABSENT")?,key,depth+1)}
 }
 /// Obtain exactly one canonical value. Core compatibility lanes are only
 /// addressing adapters, not a reason to expand their siblings.
 fn route_source(&mut self,parent:&Endpoint,from:&str,depth:usize)->Result<Endpoint,String>{
  let shape=self.shape(parent,depth+1)?;
  if let Some(c)=bundle_lane(from){if !shape.slots.contains(&c){return Err("SMART_GRAPH_PROPERTY_ABSENT".into());}return self.inspect_lane(parent,c,depth+1);}
  if let Some(source)=shape.aux.get(from){return self.resolve_aux(source,from,depth+1);}
  self.named_source(&shape,from,depth+1)
 }
 fn resolve_named(&mut self,ep:&Endpoint,key:&str,depth:usize)->Result<Endpoint,String>{
  if depth>64{return Err("MAT_GRAPH_EXPANSION_DEPTH".into());}
  if let Some(v)=self.cache.get(ep){return Ok(v.clone());}
  let result=if ep.node.starts_with("material/")&&rw_material_system::material_graph::surface_property_input(&ep.port)==Some(key){
   self.input_source(&ep.node,&ep.port,depth+1)?.ok_or("SMART_GRAPH_PROPERTY_ABSENT")?
  }else if ep.port=="value"{self.input_source(&ep.node,"value",depth+1)?.ok_or("MAT_GRAPH_INCOMPLETE")?}else{
   if ep.port!=key||!named_semantic(key){return Err("SMART_GRAPH_PROPERTY_ENDPOINT".into());}
   let id=ep.node.strip_prefix("operator/").ok_or("MAT_GRAPH_NODE")?;let n=self.graph.nodes.iter().find(|n|n.id==id).ok_or("MAT_GRAPH_NODE")?.clone();
   if let Operator::BundleRoute{routes}=&n.operation{
    let from=routes.get(key).ok_or("SMART_GRAPH_PROPERTY_ABSENT")?;let parent=self.parent(&ep.node,"material").ok_or("MAT_GRAPH_INCOMPLETE")?;
    let result=self.route_source(&parent,from,depth+1)?;self.cache.insert(ep.clone(),result.clone());return Ok(result);
   }
   if !matches!(&n.operation,Operator::Blend){return Err("SMART_GRAPH_PROPERTY_ENDPOINT".into());}
   let a=self.parent(&ep.node,"base").ok_or("MAT_GRAPH_INCOMPLETE")?;let b=self.parent(&ep.node,"top").ok_or("MAT_GRAPH_INCOMPLETE")?;
   let a=self.shape(&a,depth+1)?;let b=self.shape(&b,depth+1)?;
   if let Some(top)=self.computed_blend_side(&ep.node,depth+1){let result=self.named_source(if top{&b}else{&a},key,depth+1)?;self.cache.insert(ep.clone(),result.clone());return Ok(result);}
   let x=self.named_source(&a,key,depth+1)?;let y=self.named_source(&b,key,depth+1)?;
   // Two deferred normalized Uniform expressions may fold to the same value.
   // Preserve the old equality shortcut without classifying the unused mask.
   let equal_uniform=if a.named.get(key).is_none()&&b.named.get(key).is_none()&&a.extra.get(key).is_some_and(|e|!self.deferred_has_spatial_mask(e))&&b.extra.get(key).is_some_and(|e|!self.deferred_has_spatial_mask(e)){
    let left=self.eval_uniform(a.extra.get(key).ok_or("SMART_GRAPH_PROPERTY_ABSENT")?,depth+1)?;
    let right=self.eval_uniform(b.extra.get(key).ok_or("SMART_GRAPH_PROPERTY_ABSENT")?,depth+1)?;
    left.uniform().is_some()&&left.uniform()==right.uniform()
   }else{false};
   if x==y||equal_uniform{self.cache.insert(ep.clone(),x.clone());return Ok(x);}
   let m=if let Some(source)=self.input_source(&ep.node,"mask",depth+1)?{source}else{Endpoint::new(&self.add(n.local_operator("mask").ok_or("MAT_GRAPH_INCOMPLETE")?)?,"value")};
   // The generic normalized scalar/RGB kernels use these same slot IDs.
   // Preserve the established point identity, but use the shared lane
   // endpoint and endpoint/identity folding. ColorMix's authored output is
   // "color", not "value"; the private lane always exposes "value".
   let channel=match rw_material_system::material_graph::semantic_value_socket(key){Some((_,rw_material_system::material_graph::Socket::Scalar))=>Channel::Roughness,Some((_,rw_material_system::material_graph::Socket::Color))=>Channel::BaseColor,_=>return Err("SMART_GRAPH_PROPERTY_ENDPOINT".into())};
   let node=self.add(Operator::LaneBlend{channel})?;self.link(x,&node,"base");self.link(y,&node,"top");self.link(m,&node,"mask");Endpoint::new(&node,"value")
  };self.cache.insert(ep.clone(),result.clone());Ok(result)
 }
 fn folded_property(&self,semantic:&str,source:&Endpoint)->Result<smart_bundle::Entry<'static>,String>{
  let doc=projected_document("user:property-root","property_root",self.nodes.clone(),self.edges.clone(),[source.node.as_str()])?;
  let root="property_value"; // IR identifiers do not admit semantic URI slashes.
  let roots=BTreeMap::from([(root.to_owned(),source.clone())]);
  let plan=doc.plan_roots("user:property-root",&roots,&BTreeMap::new(),||false).map_err(diag)?;
  smart_bundle::Entry::folded_uniform(semantic,&plan,root).map_err(diag)
 }
 fn forced_off(&self,id:&str,index:usize)->Result<bool,String>{let profile=self.authored_surface(id)?;Ok(ordinary_lane_off(profile.as_ref(),MATERIAL_PORTS.get(index).copied().ok_or("MAT_GRAPH_SLOT")?))}
 fn input_source(&mut self,key:&str,port:&str,depth:usize)->Result<Option<Endpoint>,String>{
  let Some(edge)=self.graph.edges.iter().find(|e|e.to.node==key&&e.to.port==port).cloned()else{return Ok(None);};
  if !edge.implicit_sample(){
   if self.absent_split(&edge.from,depth+1)?{return Ok(None)}
   let source=self.resolve(&edge.from,depth+1)?;
   if let Some(conversion)=edge.conversion{let node=self.add(Operator::ConvertUniform{conversion})?;self.link(source,&node,"source");return Ok(Some(Endpoint::new(&node,"value")));}
   return Ok(Some(source));
  }
  let id=edge.from.node.strip_prefix("generator/").ok_or("MAT_GRAPH_SOURCE")?;
  let (output,kind,requested)=generator_field_port(&edge.from.port).ok_or("MAT_GRAPH_SOURCE_TYPE")?;
  let i=self.live.instances.iter().find(|i|i.id==id).ok_or("MAT_GRAPH_SOURCE")?;
  let (actual,mapping,projection)=(self.binding)(i,SampleRequest::Raw{output,kind,projection:requested})?;
  if actual!=kind{return Err("MAT_GRAPH_SOURCE_TYPE".into());}
  if let Some(value)=constant_sample(kind,&mapping){if projection.is_some(){return Err("MAT_GRAPH_SOURCE_TYPE".into());}return Ok(Some(Endpoint::new(&self.add(value)?,"value")));}
  if projection!=requested{return Err("MAT_GRAPH_SOURCE_TYPE".into());}
  let source=self.resolve(&edge.from,depth+1)?;
  let map=self.add(mapping)?;let sample=self.add(Operator::Sample{field_type:kind})?;
  self.link(source,&sample,"field");self.link(Endpoint::new(&map,"mapping"),&sample,"mapping");Ok(Some(Endpoint::new(&sample,"value")))
 }
 fn local(&mut self,id:&str,index:usize)->Result<Endpoint,String>{
  if index==5&&self.forced_off(id,index)?{return Ok(Endpoint::new(&self.add(Operator::Color{value:[0.;3]})?,"value"));}
  let m=self.builtins.get(id).or_else(||self.project["userMaterials"].as_array()?.iter().find(|m|m["id"].as_str()==Some(id))).ok_or("MAT_GRAPH_SOURCE")?;
  if let Some(p)=m.get("surface").or_else(||m.get("opticalProfile")).filter(|p|p["contract"].as_str()==Some(rw_material_system::smart_bundle::SURFACE_CONTRACT)){
   if let Some(key)=["base_color","base_metalness","specular_roughness","coat_weight"].get(index){
    use rw_material_system::surface_profile::UniformValue;
    let r=rw_material_system::smart_bundle::resolve_authored(p).map_err(diag)?;
    let op=match r.effective().get(key).and_then(|e|e.uniform()){Some(UniformValue::Rgb(v))=>Operator::Color{value:v.map(|x|x as f32)},Some(UniformValue::Number(v))=>Operator::Float{value:v as f32},_=>return Err("SMART_GRAPH_LOCAL_TYPE".into())};
    return Ok(Endpoint::new(&self.add(op)?,"value"));
   }
  }
  let op=match index{0=>Operator::Color{value:if let Some(v)=m.pointer("/opticalProfile/properties/base_color"){serde_json::from_value::<[f32;3]>(v.clone()).map_err(|_|"RW_PBR_GRAPH_BASE_COLOR")?}else{hex(&m["color"])?}},1=>Operator::Float{value:if let Some(v)=m.pointer("/opticalProfile/properties/base_metalness"){v.as_f64().ok_or("RW_PBR_GRAPH_METALNESS")? as f32}else{scalar(m,"metallic")?}},2=>Operator::Float{value:if let Some(v)=m.pointer("/opticalProfile/properties/specular_roughness"){v.as_f64().ok_or("RW_PBR_GRAPH_ROUGHNESS")? as f32}else{scalar(m,"roughness")?}},3=>Operator::Float{value:scalar(m,"clearcoat")?},4=>Operator::Normal{value:[0.,0.,1.]},5=>{let strength=m.get("emissionStrength").map(|v|v.as_f64().ok_or("MAT_GRAPH_EMISSION")).transpose()?.unwrap_or(0.);if !(0.0..=16.0).contains(&strength){return Err("MAT_GRAPH_EMISSION".into());}let mut color=hex(m.get("emissionColor").unwrap_or(&m["color"]))?;for x in &mut color{*x*=strength as f32;if *x>1.{return Err("MAT_GRAPH_EMISSION_RANGE".into());}}Operator::Color{value:color}},_=>return Err("MAT_GRAPH_SLOT".into())};
  Ok(Endpoint::new(&self.add(op)?,"value"))
 }
 fn direct_binding(&self,id:&str,slot:&str)->bool{["/textureDrafts/bindings","/generatorSources/connections"].iter().any(|path|self.project.pointer(path).and_then(Value::as_array).is_some_and(|a|a.iter().any(|v|v["materialId"].as_str()==Some(id)&&v["input"].as_str()==Some(slot))))}
 /// Existing direct bindings are explicit per-channel overrides of Bundle.
 fn sampled_binding(&mut self,id:&str,index:usize)->Result<Endpoint,String>{
  let slot=MATERIAL_PORTS[index];
  if let Some(rows)=self.project.pointer("/textureDrafts/bindings").and_then(Value::as_array){
   let mut matches=rows.iter().filter(|v|v["materialId"].as_str()==Some(id)&&v["input"].as_str()==Some(slot));
   if let Some(row)=matches.next(){
    if matches.next().is_some(){return Err("MAT_GRAPH_IMAGE_BINDING_DUPLICATE".into());}
    let image=StaticGraphImage::new(self.project,row)?;
    let map=self.add(image.mapping())?;let sample=self.add(image.sample_operation()?)?;
    let source=self.add(Operator::StaticImage{source_id:image.key,field_type:image.kind})?;
    self.link(Endpoint::new(&source,"output"),&sample,"field");self.link(Endpoint::new(&map,"mapping"),&sample,"mapping");return Ok(Endpoint::new(&sample,"value"));
   }
  }
  let c=self.live.connections.iter().find(|c|c.material_id==id&&c.input==slot).cloned().ok_or("MAT_GRAPH_BINDINGS")?;
  let i=self.live.instances.iter().find(|i|i.id==c.instance_id).ok_or("MAT_GRAPH_SOURCE")?;
  let (kind,mapping,projection)=(self.binding)(i,SampleRequest::Binding(&c))?;
  if let Some(value)=constant_sample(kind,&mapping){return Ok(Endpoint::new(&self.add(value)?,"value"));}
  let source=self.add(if let Some(projection)=projection{Operator::ProjectedGenerator{instance_id:c.instance_id,output_id:c.output_id,projection}}else{Operator::Generator{instance_id:Some(c.instance_id),output_id:Some(c.output_id),field_type:kind}})?;
  let map=self.add(mapping)?;let sample=self.add(Operator::Sample{field_type:kind})?;
  self.link(Endpoint::new(&source,"output"),&sample,"field");self.link(Endpoint::new(&map,"mapping"),&sample,"mapping");Ok(Endpoint::new(&sample,"value"))
 }
 // One selected lane path for rendering, property proofs and Inspector.
 // A material's bundle and direct endpoint share the same per-lane cache.
 fn inspect_lane(&mut self,ep:&Endpoint,c:Channel,depth:usize)->Result<Endpoint,String>{
  let key=(if ep.node.starts_with("material/"){Endpoint::new(&ep.node,"bundle")}else{ep.clone()},c);if let Some(v)=self.lane_cache.get(&key){return Ok(v.clone());}
  let v=self.inspect_lane_inner(ep,c,depth)?;self.lane_cache.insert(key,v.clone());Ok(v)
 }
 fn inspect_lane_inner(&mut self,ep:&Endpoint,c:Channel,depth:usize)->Result<Endpoint,String>{
  if depth>64{return Err("MAT_GRAPH_EXPANSION_DEPTH".into())}
  if let Some(id)=ep.node.strip_prefix("material/"){
   let index=Channel::ALL.iter().position(|v|*v==c).ok_or("MAT_GRAPH_SLOT")?;let port=channel_port(c);
   if self.forced_off(id,index)?{return self.local(id,index)}
   if let Some(source)=self.input_source(&ep.node,port,depth+1)?{return Ok(source)}
   if self.direct_binding(id,port){return self.sampled_binding(id,index)}
   if let Some(parent)=self.parent(&ep.node,"bundle"){if self.shape(&parent,depth+1)?.slots.contains(&c){return self.inspect_lane(&parent,c,depth+1)}}
   return self.local(id,index)
  }
  if let Some(id)=ep.node.strip_prefix("operator/"){
   let n=self.graph.nodes.iter().find(|n|n.id==id).ok_or("MAT_GRAPH_NODE")?.clone();
   match &n.operation{
    Operator::Combine{..}=>{if let Some(source)=self.input_source(&ep.node,c.port(),depth+1)?{return Ok(source)}if let Some(local)=n.local_operator(c.port()){return Ok(Endpoint::new(&self.add(local)?,"value"))}return Err("MAT_GRAPH_INCOMPLETE".into())},
    Operator::BundleUniform{properties}=>return self.uniform_bundle_lane(properties,c),
    Operator::BundleRoute{routes}=>{let parent=self.parent(&ep.node,"material").ok_or("MAT_GRAPH_INCOMPLETE")?;let from=routes.get(channel_semantic(c)).ok_or("SMART_GRAPH_PROPERTY_ABSENT")?;return self.route_source(&parent,from,depth+1);},
    Operator::Blend=>{
     let a=self.parent(&ep.node,"base").ok_or("MAT_GRAPH_INCOMPLETE")?;let b=self.parent(&ep.node,"top").ok_or("MAT_GRAPH_INCOMPLETE")?;
     let (ap,bp)=(self.shape(&a,depth+1)?.slots.contains(&c),self.shape(&b,depth+1)?.slots.contains(&c));
     match (ap,bp){(true,false)=>return self.inspect_lane(&a,c,depth+1),(false,true)=>return self.inspect_lane(&b,c,depth+1),(false,false)=>return Err("SMART_GRAPH_PROPERTY_ABSENT".into()),_=>{}}
     if let Some(top)=self.computed_blend_side(&ep.node,depth+1){return self.inspect_lane(if top{&b}else{&a},c,depth+1);}
     // Exact same slot kernel as sparse Blend, without three adapter nodes.
     let x=self.inspect_lane(&a,c,depth+1)?;let y=self.inspect_lane(&b,c,depth+1)?;
     if x==y{return Ok(x);}
     let mask=if let Some(v)=self.input_source(&ep.node,"mask",depth+1)?{v}else{Endpoint::new(&self.add(n.local_operator("mask").ok_or("MAT_GRAPH_INCOMPLETE")?)?,"value")};
     let node=self.add(Operator::LaneBlend{channel:c})?;
     self.link(x,&node,"base");self.link(y,&node,"top");self.link(mask,&node,"mask");return Ok(Endpoint::new(&node,"value"));
    },
    Operator::Overlay{slot_modes}=>{
     let a=self.parent(&ep.node,"base").ok_or("MAT_GRAPH_INCOMPLETE")?;let b=self.parent(&ep.node,"detail").ok_or("MAT_GRAPH_INCOMPLETE")?;
     // Validate the entire declared overlay membership before projecting.
     self.shape(ep,depth+1)?;
     let Some(mode)=slot_modes.iter().find(|m|m.channel==c) else{return self.inspect_lane(&a,c,depth+1);};
     let y=self.inspect_lane(&b,c,depth+1)?;if mode.mode==rw_material_system::material_graph::OverlayMode::Replace{return Ok(y);}
     let x=self.inspect_lane(&a,c,depth+1)?;
     let node=self.add(Operator::LaneMultiply{channel:c})?;self.link(x,&node,"base");self.link(y,&node,"detail");return Ok(Endpoint::new(&node,"value"));
    },
    Operator::BundleMap{..}=>return self.input_source(&ep.node,"value",depth+1)?.ok_or_else(||"MAT_GRAPH_INCOMPLETE".into()),
    Operator::BundleCombine|Operator::BundleOverride=>{let combine=matches!(&n.operation,Operator::BundleCombine);let a=self.parent(&ep.node,if combine{"a"}else{"base"}).ok_or("MAT_GRAPH_INCOMPLETE")?;let b=self.parent(&ep.node,if combine{"b"}else{"detail"}).ok_or("MAT_GRAPH_INCOMPLETE")?;let parent=if self.shape(&b,depth+1)?.slots.contains(&c){b}else{a};return self.inspect_lane(&parent,c,depth+1)},
    Operator::BundleFilter{..}|Operator::BundleSplit{..}=>{let parent=self.parent(&ep.node,"material").ok_or("MAT_GRAPH_INCOMPLETE")?;return self.inspect_lane(&parent,c,depth+1)},
    _=>{}
   }
  }
  // All admitted bundle operators are handled above. Do not silently expand
  // siblings through a compatibility Split when a new kind is unimplemented.
  Err("SMART_GRAPH_BUNDLE_ENDPOINT".into())
 }
 fn uniform_bundle_lane(&mut self,properties:&BTreeMap<String,Value>,c:Channel)->Result<Endpoint,String>{
  let key=channel_port(c);let value=properties.get(key).ok_or("SMART_GRAPH_PROPERTY_ABSENT")?;
  let entry=smart_bundle::Entry::constant(key,value).map_err(diag)?;
  Ok(Endpoint::new(&self.add(named_literal(&entry)?)?,"value"))
 }
 // Only an actual auxiliary outlet demand may evaluate its sources/mask.
 // The placeholder carries the stable semantic key, not a new persisted node.
 fn resolve_aux(&mut self,ep:&Endpoint,key:&str,depth:usize)->Result<Endpoint,String>{
  if depth>64{return Err("MAT_GRAPH_EXPANSION_DEPTH".into());}
  if let Some(v)=self.cache.get(ep){return Ok(v.clone());}
  let id=ep.node.strip_prefix("operator/").ok_or("MAT_GRAPH_NODE")?;
  let n=self.graph.nodes.iter().find(|n|n.id==id).ok_or("MAT_GRAPH_NODE")?.clone();
  let result=match &n.operation{
   Operator::BundleMap{semantic} if semantic==key&&ep.port=="value"=>self.input_source(&ep.node,"value",depth+1)?.ok_or("SMART_GRAPH_AUX_ABSENT")?,
   Operator::BundleRoute{routes} if ep.port==key=>{
    let from=routes.get(key).ok_or("SMART_GRAPH_AUX_ABSENT")?;let parent=self.parent(&ep.node,"material").ok_or("MAT_GRAPH_INCOMPLETE")?;
    self.route_source(&parent,from,depth+1)?
   },
   Operator::Blend if ep.port==key=>{
    let a=self.parent(&ep.node,"base").ok_or("MAT_GRAPH_INCOMPLETE")?;let b=self.parent(&ep.node,"top").ok_or("MAT_GRAPH_INCOMPLETE")?;
    let left=self.shape(&a,depth+1)?.aux.get(key).cloned().ok_or("SMART_GRAPH_AUX_ABSENT")?;
    let right=self.shape(&b,depth+1)?.aux.get(key).cloned().ok_or("SMART_GRAPH_AUX_ABSENT")?;
    if left==right{self.resolve_aux(&left,key,depth+1)?}
    else if let Some(top)=self.computed_blend_side(&ep.node,depth+1){self.resolve_aux(if top{&right}else{&left},key,depth+1)?}
    else{
     let x=self.resolve_aux(&left,key,depth+1)?;let y=self.resolve_aux(&right,key,depth+1)?;
     if x==y{x}else{
      use rw_material_system::material_graph::Socket;
      let (_,socket)=rw_material_system::material_graph::semantic_value_socket(key).ok_or("SMART_GRAPH_AUX_TYPE")?;
      let (operation,ap,bp,out)=match socket{
       Socket::Mask=>(Operator::MaskMix,"a","b","mask"),
       Socket::Scalar=>(Operator::LaneBlend{channel:Channel::Roughness},"base","top","value"),
       Socket::Color=>(Operator::LaneBlend{channel:Channel::BaseColor},"base","top","value"),
       Socket::Normal=>(Operator::LaneBlend{channel:Channel::Normal},"base","top","value"),
       _=>return Err("SMART_GRAPH_AUX_TYPE".into()),
      };
      let mask=if let Some(source)=self.input_source(&ep.node,"mask",depth+1)?{source}else{Endpoint::new(&self.add(n.local_operator("mask").ok_or("MAT_GRAPH_INCOMPLETE")?)?,"value")};
      let node=self.add(operation)?;self.link(x,&node,ap);self.link(y,&node,bp);self.link(mask,&node,"mask");Endpoint::new(&node,out)
     }
    }
   },
   _=>return Err("SMART_GRAPH_AUX_ENDPOINT".into()),
  };self.cache.insert(ep.clone(),result.clone());Ok(result)
 }
 fn resolve_smart(&mut self,ep:&Endpoint,op:&Operator,depth:usize)->Result<Endpoint,String>{
  if matches!(op,Operator::BundleSplit{..})&&ep.port!="remaining"{let parent=self.parent(&ep.node,"material").ok_or("MAT_GRAPH_INCOMPLETE")?;let shape=self.shape(&parent,depth+1)?;
   if let Some(c)=bundle_lane(&ep.port){if !shape.slots.contains(&c){return Err("SMART_GRAPH_PROPERTY_ABSENT".into());}return self.inspect_lane(&parent,c,depth+1)}
   if let Some(source)=shape.named.get(&ep.port){return self.resolve_named(source,&ep.port,depth+1);}
   if let Some(source)=shape.aux.get(&ep.port){return self.resolve_aux(source,&ep.port,depth+1);}
   return self.deferred_value(shape.extra.get(&ep.port).ok_or("SMART_GRAPH_PROPERTY_ABSENT")?,&ep.port,depth+1)
  }
  let shape=self.shape(ep,depth+1)?;let mut fields=Vec::new();for c in shape.slots{fields.push((c,self.inspect_lane(ep,c,depth+1)?));}
  let n=self.add(Operator::Combine{channels:fields.iter().map(|(c,_)|*c).collect()})?;for (c,source) in fields{self.link(source,&n,c.port());}Ok(Endpoint::new(&n,"material"))
 }
 fn resolve(&mut self,ep:&Endpoint,depth:usize)->Result<Endpoint,String>{
  if depth>64{return Err("MAT_GRAPH_EXPANSION_DEPTH".into());}if let Some(v)=self.cache.get(ep){return Ok(v.clone());}
  let result=if ep.node.starts_with("material/"){
   if ep.port=="bundle"{
    let shape=self.shape(ep,depth+1)?;let mut fields=Vec::new();for c in &shape.slots{fields.push((*c,self.resolve(&Endpoint::new(&ep.node,channel_port(*c)),depth+1)?));}
    let n=self.add(Operator::Combine{channels:fields.iter().map(|(c,_)|*c).collect()})?;for (c,source) in fields{self.link(source,&n,c.port());}Endpoint::new(&n,"material")
   }else{
    let index=MATERIAL_PORTS.iter().position(|p|*p==ep.port.as_str()).ok_or("MAT_GRAPH_SLOT")?;
    self.inspect_lane(ep,Channel::ALL[index],depth)?
   }
  }else if let Some(id)=ep.node.strip_prefix("generator/"){let (port,kind,projection)=generator_field_port(&ep.port).ok_or("MAT_GRAPH_SOURCE_TYPE")?;let op=if let Some(projection)=projection{Operator::ProjectedGenerator{instance_id:id.into(),output_id:port.into(),projection}}else{Operator::Generator{instance_id:Some(id.into()),output_id:Some(port.into()),field_type:kind}};Endpoint::new(&self.add(op)?,"output")
  }else if let Some(id)=ep.node.strip_prefix("operator/"){
   let op=self.graph.nodes.iter().find(|n|n.id==id).ok_or("MAT_GRAPH_NODE")?.operation.clone();
   if matches!(&op,Operator::Split){let c=Channel::ALL.into_iter().find(|c|c.port()==ep.port).ok_or("MAT_GRAPH_SLOT")?;let parent=self.parent(&ep.node,"material").ok_or("MAT_GRAPH_INCOMPLETE")?;if !self.shape(&parent,depth+1)?.slots.contains(&c){return Err("SMART_GRAPH_PROPERTY_ABSENT".into());}let result=self.inspect_lane(&parent,c,depth+1)?;self.cache.insert(ep.clone(),result.clone());return Ok(result);}
   if matches!(&op,Operator::Combine{..}|Operator::Blend|Operator::Overlay{..}|Operator::BundleUniform{..}|Operator::BundlePhysicalRange{..}|Operator::BundleCombine|Operator::BundleOverride|Operator::BundleMap{..}|Operator::BundleFilter{..}|Operator::BundleRoute{..}|Operator::BundleSplit{..}){let result=self.resolve_smart(ep,&op,depth)?;self.cache.insert(ep.clone(),result.clone());return Ok(result)}
   let node_id=if let Some(n)=self.op_ids.get(&ep.node){n.clone()}else{let authored=self.graph.nodes.iter().find(|n|n.id==id).ok_or("MAT_GRAPH_NODE")?.clone();let op=authored.operation.clone();let mut inputs=Vec::new();for (port,_) in op.inputs(){let source=if let Some(parent)=self.input_source(&ep.node,port,depth)?{parent}else if let Some(local)=authored.local_operator(port){Endpoint::new(&self.add(local)?,"value")}else{return Err(format!("MAT_GRAPH_INCOMPLETE: {} / {port}",op.id()));};inputs.push((port,source));}let n=self.add(op)?;for (port,source) in inputs{self.link(source,&n,port);}self.op_ids.insert(ep.node.clone(),n.clone());n};Endpoint::new(&node_id,&ep.port)
  }else{return Err("MAT_GRAPH_ENDPOINT".into());};self.cache.insert(ep.clone(),result.clone());Ok(result)
 }
}
/// Readback is an independent query of the existing authoring graph, not
/// a new execution authority. Lower each active linked semantic separately:
/// an unavailable Generator or imported texture cannot erase independent U.
struct SurfaceReadRoot{doc:Document,endpoint:Endpoint,physical_range:Option<rw_texture_compiler::PhysicalRange>}
struct GraphSurfaceReadback{material:String,profile:Value,incoming:SparseShape,links:BTreeMap<String,&'static str>,absent_direct:BTreeSet<String>,aux_links:BTreeMap<String,&'static str>,roots:BTreeMap<String,Result<SurfaceReadRoot,String>>,uniforms:BTreeMap<String,Result<smart_bundle::Entry<'static>,String>>}
impl GraphSurfaceReadback{
 fn demand(&self)->BTreeMap<String,Vec<CompositionDemand>>{
  let mut out:BTreeMap<String,Vec<CompositionDemand>>=BTreeMap::new();
  for root in self.roots.values().filter_map(|r|r.as_ref().ok()){for (id,ports) in demand(&root.doc){let target=out.entry(id).or_default();for p in ports{if !target.contains(&p){target.push(p);}}}}
  out
 }
}
fn graph_surface_readback(graph:&UnifiedGraph,p:&Value,material:&str,live:&SceneGeneratorSources,binding:&mut dyn FnMut(&GeneratorInstance,SampleRequest<'_>)->Result<CompositionSample,String>)->Result<GraphSurfaceReadback,String>{
 let mut memo=SampleMemo::default();let mut classify=|i:&GeneratorInstance,c:SampleRequest<'_>|memo.classify(binding,i,c);
 let binding=&mut classify;
 let builtins=rw_material_system::material_definition::catalog_rows().map_err(diag)?.into_iter().map(|m|{let id=m["id"].as_str().ok_or("MAT_GRAPH_SOURCE")?.to_owned();Ok((id,m))}).collect::<Result<BTreeMap<_,_>,String>>()?;
 let key=format!("material/{material}");
 let (profile,incoming,links,absent_direct,aux_links)= {
  let mut l=Lower{graph,project:p,live,binding:&mut *binding,builtins:builtins.clone(),nodes:vec![],edges:vec![],cache:BTreeMap::new(),op_ids:BTreeMap::new(),shapes:BTreeMap::new(),lane_cache:BTreeMap::new(),uniform_cache:BTreeMap::new(),mask_cache:BTreeMap::new()};
  let profile=l.authored_surface(material)?.ok_or("SMART_GRAPH_SURFACE_REQUIRED")?;
  let incoming=if let Some(parent)=l.parent(&key,"bundle"){l.shape(&parent,0)?}else{SparseShape::default()};
  let mut links=BTreeMap::<String,&'static str>::new();let mut absent_direct=BTreeSet::new();
  for k in incoming.extra.keys().chain(incoming.named.keys().map(String::as_str)){if rw_material_system::surface_profile::descriptor(k).is_some(){links.insert(k.into(),"BUNDLE");}}
  for &c in &Channel::ALL[..4]{let port=channel_port(c);let bound=l.direct_binding(material,port);
   let direct=if let Some(parent)=l.parent(&key,port){
    if property_off(&profile,port){true}else if l.absent_split(&parent,0)?{if !bound{absent_direct.insert(port.to_owned());}bound}else{true}
   }else{bound};
   if direct{links.insert(port.into(),"DIRECT");}else if incoming.slots.contains(&c){links.insert(port.into(),"BUNDLE");}
  }
  for d in &rw_material_system::surface_profile::PROPERTIES{if named_semantic(d.id){
   let port=format!("property:{}",d.id);
   if let Some(parent)=l.parent(&key,&port){
    if property_off(&profile,d.id)||!l.absent_split(&parent,0)?{links.insert(d.id.into(),"DIRECT");}
    else{absent_direct.insert(d.id.to_owned());}
   }
  }}
  let mut aux_links=BTreeMap::new();
  for &c in &Channel::ALL[4..]{let port=channel_port(c);let index=Channel::ALL.iter().position(|v|*v==c).expect("known lane");
   let off=l.forced_off(material,index)?;
   let direct=if off{false}else if let Some(parent)=l.parent(&key,port){!l.absent_split(&parent,0)?||l.direct_binding(material,port)}else{l.direct_binding(material,port)};
   let origin=if off{"FORCED_OFF"}else if direct{"DIRECT"}else if incoming.slots.contains(&c){"BUNDLE"}else{"LOCAL"};
   aux_links.insert(channel_semantic(c).to_owned(),origin);
  }
  (profile,incoming,links,absent_direct,aux_links)
 };
 let mut roots=BTreeMap::new();
 for k in links.keys().filter(|k|surface_lane(k).is_some()||incoming.named.contains_key(*k)||named_semantic(k)&&links.get(*k)==Some(&"DIRECT")).chain(aux_links.keys()){
  // Explicit OFF is resolved before any field demand; retain the authored link.
  if property_off(&profile,k){continue;}
  let mut l=Lower{graph,project:p,live,binding:&mut *binding,builtins:builtins.clone(),nodes:vec![],edges:vec![],cache:BTreeMap::new(),op_ids:BTreeMap::new(),shapes:BTreeMap::new(),lane_cache:BTreeMap::new(),uniform_cache:BTreeMap::new(),mask_cache:BTreeMap::new()};
  let root:Result<SurfaceReadRoot,String>=(||{let endpoint=if let Some(c)=surface_lane(k).or_else(||auxiliary_lane(k)){l.inspect_lane(&Endpoint::new(&key,k),c,0)?}else if links[k]=="DIRECT"{l.resolve_named(&Endpoint::new(&key,&format!("property:{k}")),k,0)?}else{l.resolve_named(incoming.named.get(k).ok_or("SMART_GRAPH_PROPERTY_ABSENT")?,k,0)?};
   let doc=projected_document(material,"surface_readback",l.nodes,l.edges,[endpoint.node.as_str()])?;Ok(SurfaceReadRoot{doc,endpoint,physical_range:None})
  })();roots.insert(k.clone(),root);
 }
 let mut uniforms=BTreeMap::new();
 for (key,expression) in &incoming.extra.0{
  if property_off(&profile,key)||links.get(key)==Some(&"DIRECT"){continue;}
  let mut l=Lower{graph,project:p,live,binding:&mut *binding,builtins:builtins.clone(),nodes:vec![],edges:vec![],cache:BTreeMap::new(),op_ids:BTreeMap::new(),shapes:BTreeMap::new(),lane_cache:BTreeMap::new(),uniform_cache:BTreeMap::new(),mask_cache:BTreeMap::new()};
  // Only a selected expression enters this closure. Literal-only ranges
  // keep their exact previous Uniform route, sampled ranges get a sealed plan.
  let selected=(||->Result<Option<SurfaceReadRoot>,String>{
   let (physical_range,endpoint)=if l.deferred_normalized_candidate(expression,key,0)?{(None,l.deferred_normalized(expression,key,0)?)}else if let Some((range,endpoint))=l.physical_range_root(expression,0)?{(Some(range),endpoint)}else{return Ok(None)};
   let doc=projected_document(material,"physical_surface_readback",l.nodes.clone(),l.edges.clone(),[endpoint.node.as_str()])?;
   Ok(Some(SurfaceReadRoot{doc,endpoint,physical_range}))
  })();
  match selected{Ok(Some(root))=>{roots.insert(key.clone(),Ok(root));},Ok(None)=>{uniforms.insert(key.clone(),l.eval_uniform(expression,0));},Err(e)=>{uniforms.insert(key.clone(),Err(e));}}
 }
 Ok(GraphSurfaceReadback{material:material.into(),profile,incoming,links,absent_direct,aux_links,roots,uniforms})
}
#[cfg(test)]
fn graph_surface_inspection(readback:GraphSurfaceReadback,admitted:&BTreeMap<String,Source<'_>>,source_diagnostic:Option<String>)->Result<Value,String>{
 graph_surface_inspection_with_failures(readback,admitted,source_diagnostic,&BTreeMap::new(),None,None)
}
fn graph_surface_inspection_with_failures(readback:GraphSurfaceReadback,admitted:&BTreeMap<String,Source<'_>>,source_diagnostic:Option<String>,source_failures:&BTreeMap<String,String>,emission_reference:Option<(&TextureCompilerService,u64,&std::sync::atomic::AtomicBool)>,emission_layer:Option<rw_texture_compiler::EmissionLayerOptions>)->Result<Value,String>{
 graph_surface_inspection_impl(readback,admitted,source_diagnostic,source_failures,emission_reference,emission_layer,None)
}
type SceneSurfaceQuery<'a>=(&'a TextureCompilerService,u64,&'a std::sync::atomic::AtomicBool,&'a rw_kernel_gpu::photometric_emitters::SurfaceSampleBatch);
fn graph_surface_inspection_impl(readback:GraphSurfaceReadback,admitted:&BTreeMap<String,Source<'_>>,source_diagnostic:Option<String>,source_failures:&BTreeMap<String,String>,emission_reference:Option<(&TextureCompilerService,u64,&std::sync::atomic::AtomicBool)>,emission_layer:Option<rw_texture_compiler::EmissionLayerOptions>,scene_query:Option<SceneSurfaceQuery<'_>>)->Result<Value,String>{
 use rw_material_system::material_ir::{self,ExecutionPlan};
 let GraphSurfaceReadback{material,profile,incoming,links,absent_direct,aux_links,roots,uniforms}=readback;
 let mut plans=BTreeMap::<String,ExecutionPlan>::new();let mut diagnostics=BTreeMap::<String,String>::new();
 for (key,root) in &roots{
  let plan=match root{Ok(root)=>{
   let demanded=demand(&root.doc);
   let failed=demanded.keys().filter_map(|id|source_failures.get(id).map(|e|format!("{id}: {e}"))).collect::<Vec<_>>();
   if !failed.is_empty(){Err(failed.join("; "))}else if !demanded.is_empty()&&source_diagnostic.is_some(){Err(source_diagnostic.as_ref().unwrap().clone())}else{root.doc.plan_roots(&material,&BTreeMap::from([(auxiliary_lane(key).map(channel_port).unwrap_or(key.as_str()).to_owned(),root.endpoint.clone())]),admitted,||false).map_err(diag)}
  },Err(e)=>Err(e.clone())};
  match plan{Ok(plan)=>{plans.insert(key.clone(),plan);},Err(e)=>{diagnostics.insert(key.clone(),e);}}
 }
 let mut result=local_surface_inspection(&profile)?;
 // Entries borrow the same sealed IR plan used by the compiler's semantic
 // mapping. No guessed F/D classification and no fabricated pixel value.
 let mut input:smart_bundle::SurfaceInputs<'_>=smart_bundle::authored_inputs(&profile).map_err(diag)?;let auxiliary=incoming.aux.keys().cloned().collect::<Vec<_>>();
 for key in &absent_direct{input.direct.insert(key.clone(),smart_bundle::Candidate::Absent);}
 let mut known_bundle=Vec::new();
 for (key,result) in uniforms{match result{Ok(entry)=>known_bundle.push(entry),Err(e)=>{diagnostics.insert(key,e);}}}let mut routes=BTreeMap::new();let mut root_receipts=BTreeMap::new();let mut aux_rows=Vec::new();
 for (key,plan) in &plans{
  if let Some(c)=auxiliary_lane(key){
   let slot=if c==Channel::Normal{material_ir::Slot::Normal}else{material_ir::Slot::EmissionColor};
   match rw_material_system::property_pipeline::auxiliary_root(slot,plan,slot.id()){Ok((entry,route))=>{let mut row=entry.receipt();row["semantic"]=json!(key);if c==Channel::Emission{row["quantity"]=json!("legacyEmissionRadiance");}row["provenance"]=json!(aux_links[key]);row["executionRoute"]=json!(rw_material_system::property_pipeline::route_name(route));row["executionClosure"]=plan.root_readback(slot.id()).map_err(diag)?;aux_rows.push(row);},Err(e)=>{diagnostics.insert(key.clone(),diag(e));}}continue;
  }
  let range=roots.get(key).and_then(|r|r.as_ref().ok()).and_then(|r|r.physical_range);
  let entry=if let Some(range)=range{smart_bundle::Entry::map_physical_range(range,plan,key)}else{smart_bundle::Entry::map_ir(key,plan,key)}.and_then(|entry|{
   let route=if entry.physical_root().is_some(){match entry.rate(){smart_bundle::Rate::F=>"PHYSICAL_FIXED",smart_bundle::Rate::D=>"PHYSICAL_POST_SAMPLE",_=>return Err(rw_material_system::contracts::Diagnostic{code:"RW_PROPERTY_PIPELINE".into(),path:key.to_owned(),message:"Invalid physical rate".into()})}}else{rw_material_system::property_pipeline::route_name(rw_material_system::property_pipeline::sealed_route(&entry,plan,key)?)};
   routes.insert(key.clone(),route);root_receipts.insert(key.clone(),plan.root_readback(key)?);Ok(entry)
  });
  match entry{Ok(e)=>{if links[key]=="DIRECT"{input.direct.insert(key.clone(),smart_bundle::Candidate::Present(e));}else{known_bundle.push(e);}},Err(e)=>{diagnostics.insert(key.clone(),diag(e));}}
 }
 input.bundle=input.bundle.override_values(&Bundle::new(known_bundle).map_err(diag)?).map_err(diag)?;
 let resolved=smart_bundle::resolve_surface(&input).map_err(diag)?;
 let unknown=diagnostics.keys().filter(|k|auxiliary_lane(k).is_none()).cloned().collect::<BTreeSet<_>>();
 let unread=unknown.iter().map(|k|match links.get(k).copied(){Some("DIRECT")=>Ok((k.clone(),smart_bundle::Provenance::Direct)),Some("BUNDLE")=>Ok((k.clone(),smart_bundle::Provenance::Bundle)),_=>Err(format!("SMART_READBACK_CONFLICT: {k}"))}).collect::<Result<BTreeMap<_,_>,String>>()?;
 let mut receipt=resolved.partial_receipt(&unread).map_err(diag)?;
 if let Some((service,remaining,stop,batch))=scene_query{
  if ["emission_luminance","emission_color","coat_weight","coat_color","coat_ior","geometry_opacity","fuzz_weight","thin_film_weight"].iter().any(|k|unknown.contains(*k)){return Err("RW_PHOTO_SURFACE_SOURCE_UNAVAILABLE".into());}
  let cancel=||stop.load(std::sync::atomic::Ordering::Relaxed);
  let (values,sources)=service.scene_emission_samples(&resolved,&batch.metric_points(),admitted,remaining,300*1024*1024,cancel).map_err(|e|format!("RW_PHOTO_SURFACE_MATERIAL: {e:?}"))?;
  let estimate=batch.evaluate(&values,cancel)?;
  return Ok(json!({"estimate":estimate,"sources":sources}));
 }
 // Never compute from the resolver's temporary local fallback for an unresolved selected lane.
 result["physicalEmission"]=if ["emission_luminance","emission_color"].iter().any(|k|unknown.contains(*k)){
  json!({"diagnostic":"RW_TX_EMISSION_SOURCE_UNAVAILABLE"})
 }else{
  let value=if let Some((service,remaining,stop))=emission_reference.filter(|_|emission_layer.is_none()){
   service.physical_emission_reference(&resolved,admitted,remaining,300*1024*1024,||stop.load(std::sync::atomic::Ordering::Relaxed)).map(Some)
  }else{rw_texture_compiler::uniform_physical_emission(&resolved)};
  match value{Ok(Some(v))=>v,Ok(None)=>json!({"scope":"UNLAYERED_CPU_EDF","targetAdmission":"UNQUALIFIED","requiresReference":true}),Err(e)=>json!({"diagnostic":format!("{e:?}")})}
 };
 if let Some(opts)=emission_layer{
  result["layeredEmission"]=if ["emission_luminance","emission_color","coat_weight","coat_color","coat_ior","fuzz_weight","thin_film_weight"].iter().any(|k|unknown.contains(*k)){
   json!({"diagnostic":"RW_TX_EMISSION_LAYER_SOURCE_UNAVAILABLE"})
  }else{let v=if let Some((service,remaining,stop))=emission_reference{service.layered_emission_reference(&resolved,opts,admitted,remaining,300*1024*1024,||stop.load(std::sync::atomic::Ordering::Relaxed)).map(Some)}else{rw_texture_compiler::uniform_layered_emission(&resolved,opts)};
   match v{Ok(Some(v))=>v,Ok(None)=>json!({"diagnostic":"RW_TX_EMISSION_LAYER_SOURCE_UNAVAILABLE"}),Err(e)=>json!({"diagnostic":format!("{e:?}")})}};
 }
 // The EDF diagnostic can ignore coverage, but a mesh-emitter proof cannot.
 // Do not export the resolver's temporary local opacity for an unknown link.
 if unknown.contains("geometry_opacity"){if let Some(row)=result.get_mut("layeredEmission").and_then(Value::as_object_mut){row.insert("uniformEmitterReference".into(),Value::Null);}}
 if let Some(rows)=receipt["effective"].as_array_mut(){for row in rows{let route=row["semantic"].as_str().and_then(|k|routes.get(k).copied()).or_else(||match row["source"]["kind"].as_str(){Some("constant")=>Some("UNIFORM"),Some("shadingContext")=>Some("CONTEXT"),_=>None});if let Some(route)=route{row["executionRoute"]=json!(route);}}}
 // Inspection is not a GPU packet or target qualification. Report only the
 // transport eligibility of each successfully sealed root, not scene admission.
 if let Some(rows)=receipt["effective"].as_array_mut(){for row in rows{
  let Some(key)=row["semantic"].as_str().map(str::to_owned) else{continue};
  if unknown.contains(&key){row["transportScope"]=json!("UNAVAILABLE");continue;}
  if let Some(closure)=root_receipts.get(&key){row["executionClosure"]=closure.clone();}
  let scope=match row["executionRoute"].as_str(){
   Some("FIXED_LATTICE"|"DYNAMIC")=>{let id=rw_material_system::surface_profile::PROPERTIES.iter().position(|d|d.id==key).expect("canonical semantic");if rw_kernel_gpu::property_index_table::target_spatial(id){"ORDINARY_SPATIAL_ROUTE"}else{"TARGET_NEUTRAL_ONLY"}},
   Some("PHYSICAL_FIXED"|"PHYSICAL_POST_SAMPLE")=>{
    let range=roots.get(&key).and_then(|r|r.as_ref().ok()).and_then(|r|r.physical_range);
    let ordinary=range.is_some_and(|r|r.ordinary_specular());
    match (row["executionRoute"].as_str(),ordinary){(Some("PHYSICAL_FIXED"),true)=>"PHYSICAL_FIXED_ORDINARY_CANDIDATE",(Some("PHYSICAL_POST_SAMPLE"),true)=>"PHYSICAL_DYNAMIC_ORDINARY_CANDIDATE",(Some("PHYSICAL_FIXED"),false)=>"PHYSICAL_FIXED_REFERENCE",_=>"PHYSICAL_POST_SAMPLE_REFERENCE"}},Some("CONTEXT")=>"SHADING_CONTEXT_REQUIRED",Some("UNIFORM")=>"UNIFORM_PROFILE_REQUIRED",_=>"UNAVAILABLE"};
  row["transportScope"]=json!(scope);
 }}
 for (key,origin) in &aux_links{if let Some(e)=diagnostics.get(key){aux_rows.push(json!({"semantic":key,"provenance":origin,"rate":null,"source":{"kind":"graphValueUnavailable"},"diagnostic":e}));}}
 aux_rows.sort_by(|a,b|a["semantic"].as_str().cmp(&b["semantic"].as_str()));
 let aux_unknown=aux_rows.iter().filter(|r|r["source"]["kind"]=="graphValueUnavailable").filter_map(|r|r["semantic"].as_str()).collect::<Vec<_>>();
 result["unresolvedAuxiliaryProperties"]=json!(aux_unknown);result["auxiliaryExecution"]=json!(aux_rows);
 let spatial=receipt["effective"].as_array().is_some_and(|rows|rows.iter().any(|r|r["source"]["kind"]=="ir"))||aux_rows.iter().any(|r|r["source"]["kind"]=="ir");
 let value_diagnostic=if diagnostics.is_empty(){None}else{Some(source_diagnostic.unwrap_or_else(||diagnostics.values().next().expect("nonempty diagnostics").clone()))};
 result["unusedBundleEntries"]=json!(auxiliary);result["surface"]=receipt;result["graphSources"]=json!(links);result["absentDirectProperties"]=json!(absent_direct);result["graphAdmission"]=json!({"scope":"READBACK_ONLY","targetQualified":false});result["graphScope"]=json!(if !diagnostics.is_empty(){"PARTIAL_READOUT"}else if spatial{"TYPED_READOUT"}else{"UNIFORM_READOUT"});result["unresolvedGraphProperties"]=json!(unknown);result["graphValueDiagnostic"]=json!(value_diagnostic);result["graphPropertyDiagnostics"]=json!(diagnostics);Ok(result)
}
type NamedRoots=BTreeMap<String,Endpoint>;
type PhysicalRanges=BTreeMap<String,rw_texture_compiler::PhysicalRange>;
fn lower_reachable_named(graph:&UnifiedGraph,p:&Value,material:&str,live:&SceneGeneratorSources,binding:&mut dyn FnMut(&GeneratorInstance,SampleRequest<'_>)->Result<CompositionSample,String>)->Result<(Document,Option<Value>,NamedRoots),String>{
 let (doc,profile,named,ranges)=lower_reachable_with_physical(graph,p,material,live,binding,false)?;
 debug_assert!(ranges.is_empty());Ok((doc,profile,named))
}
fn lower_reachable_with_physical(graph:&UnifiedGraph,p:&Value,material:&str,live:&SceneGeneratorSources,binding:&mut dyn FnMut(&GeneratorInstance,SampleRequest<'_>)->Result<CompositionSample,String>,allow_physical:bool)->Result<(Document,Option<Value>,NamedRoots,PhysicalRanges),String>{
 let builtins=rw_material_system::material_definition::catalog_rows().map_err(diag)?.into_iter().map(|m|{let id=m["id"].as_str().ok_or("MAT_GRAPH_SOURCE")?.to_owned();Ok((id,m))}).collect::<Result<BTreeMap<_,_>,String>>()?;
 let mut l=Lower{graph,project:p,live,binding,builtins,nodes:vec![],edges:vec![],cache:BTreeMap::new(),op_ids:BTreeMap::new(),shapes:BTreeMap::new(),lane_cache:BTreeMap::new(),uniform_cache:BTreeMap::new(),mask_cache:BTreeMap::new()};
 let key=format!("material/{material}");let shape=l.shape(&Endpoint::new(&key,"bundle"),0)?;
 let mut named=NamedRoots::new();let mut ranges=PhysicalRanges::new();
 let semantic_profile=if l.authored_surface(material)?.is_some(){
  let mut entries=Vec::new();for (semantic,expr) in &shape.extra.0{
   if l.deferred_normalized_candidate(expr,semantic,0)?{named.insert(semantic.clone(),l.deferred_normalized(expr,semantic,0)?);continue;}
   if allow_physical{if let Some((range,endpoint))=l.physical_range_root(expr,0)?{if range.field().semantic()!=semantic.as_str(){return Err("SMART_PHYSICAL_RANGE".into());}named.insert(semantic.clone(),endpoint);ranges.insert(semantic.clone(),range);continue;}}
   entries.push(l.eval_uniform(expr,0)?);
  }
  Some(json!({"contract":smart_bundle::SURFACE_CONTRACT,"properties":Bundle::new(entries).map_err(diag)?.uniform_values().map_err(diag)?,"groupModes":{}}))
 }else{if !shape.extra.is_empty(){return Err("SMART_GRAPH_SURFACE_REQUIRED".into())}None};
 for (semantic,ep) in &shape.named{if named.insert(semantic.clone(),l.resolve_named(ep,semantic,0)?).is_some(){return Err("SMART_GRAPH_PROPERTY_ENDPOINT".into());}}
 let mut fields=Vec::new();for c in Channel::ALL{fields.push((c,l.resolve(&Endpoint::new(&key,channel_port(c)),0)?));}
 let root=l.add(Operator::Combine{channels:Channel::ALL.to_vec()})?;for (c,source) in fields{l.link(source,&root,c.port());}let out=l.add(Operator::Output)?;l.link(Endpoint::new(&root,"material"),&out,"material");
 let doc=projected_document(material,"reachable",l.nodes,l.edges,std::iter::once(out.as_str()).chain(named.values().map(|ep|ep.node.as_str())))?;Ok((doc,semantic_profile,named,ranges))
}
#[cfg(test)]
fn lower_reachable_semantic(graph:&UnifiedGraph,p:&Value,material:&str,live:&SceneGeneratorSources,binding:&mut dyn FnMut(&GeneratorInstance,SampleRequest<'_>)->Result<CompositionSample,String>)->Result<(Document,Option<Value>),String>{let (doc,profile,named)=lower_reachable_named(graph,p,material,live,binding)?;if !named.is_empty(){return Err("SMART_GRAPH_NAMED_ROOTS_REQUIRED".into());}Ok((doc,profile))}
#[cfg(test)]
fn lower_reachable(graph:&UnifiedGraph,p:&Value,material:&str,live:&SceneGeneratorSources,binding:&mut dyn FnMut(&GeneratorInstance,SampleRequest<'_>)->Result<CompositionSample,String>)->Result<Document,String>{let (doc,_,named)=lower_reachable_named(graph,p,material,live,binding)?;if !named.is_empty(){return Err("SMART_GRAPH_NAMED_ROOTS_REQUIRED".into());}Ok(doc)}
/// Collect each distinct result closure once into a disposable compiler document.
/// The common compiler sees actual draw owner order and one source-demand union.
fn lower_batch_semantic(graph:&UnifiedGraph,p:&Value,owners:&[Option<&str>],live:&SceneGeneratorSources,binding:&mut dyn FnMut(&GeneratorInstance,SampleRequest<'_>)->Result<CompositionSample,String>)->Result<(Document,BTreeMap<String,Value>,BTreeMap<String,NamedRoots>,BTreeMap<String,PhysicalRanges>),String>{
 let mut memo=SampleMemo::default();let mut classify=|i:&GeneratorInstance,c:SampleRequest<'_>|memo.classify(binding,i,c);
 let mut named=BTreeMap::new();let mut profiles=BTreeMap::new();let mut ranges=BTreeMap::new();let mut batch=Document{schema:rw_material_system::material_graph::SCHEMA.into(),definitions:vec![],instances:vec![]};
 let unique=owners.iter().flatten().copied().collect::<BTreeSet<_>>();
 for (index,id) in unique.into_iter().enumerate(){let (mut doc,profile,roots,physical)=lower_reachable_with_physical(graph,p,id,live,&mut classify,true)?;if !physical.is_empty(){ranges.insert(id.to_owned(),physical);}if !roots.is_empty(){named.insert(id.to_owned(),roots);}if let Some(profile)=profile{profiles.insert(id.to_owned(),profile);}let key=format!("root_{index}");doc.definitions[0].id=key.clone();doc.instances[0].definition_id=key;batch.definitions.append(&mut doc.definitions);batch.instances.append(&mut doc.instances);}
 batch.validate().map_err(diag)?;Ok((batch,profiles,named,ranges))
}
#[cfg(test)]
fn lower_batch(graph:&UnifiedGraph,p:&Value,owners:&[Option<&str>],live:&SceneGeneratorSources,binding:&mut dyn FnMut(&GeneratorInstance,SampleRequest<'_>)->Result<CompositionSample,String>)->Result<Document,String>{let (doc,_,named,_)=lower_batch_semantic(graph,p,owners,live,binding)?;if !named.is_empty(){return Err("SMART_GRAPH_NAMED_ROOTS_REQUIRED".into());}Ok(doc)}
type CompositionLeases=BTreeMap<String,std::sync::Arc<rw_texture_engine::AdmittedFields>>;
fn admit_composition_fields(demanded:BTreeMap<String,Vec<CompositionDemand>>,sources:&SceneGeneratorSources,project:&Value,pilot:&mut PilotClient,service:&TextureCompilerService,cache:&mut PcsReadCache,cancel:impl Fn()->bool+Copy)->Result<(CompositionLeases,u64),String>{
 let (leases,remaining,_)=admit_composition_fields_mode(demanded,sources,project,pilot,service,cache,cancel,false)?;Ok((leases,remaining))
}
// Rendering stays all-or-nothing. Read-only inspection may retain successful
// independent source leases, with the same aggregate budget and exact pins.
fn admit_composition_fields_mode(demanded:BTreeMap<String,Vec<CompositionDemand>>,sources:&SceneGeneratorSources,project:&Value,pilot:&mut PilotClient,service:&TextureCompilerService,cache:&mut PcsReadCache,cancel:impl Fn()->bool+Copy,partial:bool)->Result<(CompositionLeases,u64,BTreeMap<String,String>),String>{
 let mut leases:CompositionLeases=BTreeMap::new();let mut failures=BTreeMap::new();let reserve=service.composition_cache_reserve().map_err(|e|format!("MAT_GRAPH_FIELD: {e:?}"))?;let mut remaining=(512*1024*1024u64).checked_sub(reserve).ok_or("MAT_GRAPH_BUDGET")?;
 if demanded.len()>rw_material_system::material_ir::MAX_SOURCES{return Err("MAT_GRAPH_SOURCE_LIMIT".into());}
 let images=static_graph_images(project,&demanded)?;
 for (id,ports) in demanded{
  // Cancellation is transaction-wide; never present a cancelled read as current.
  if cancel(){return Err("MAT_GRAPH_FIELD_CANCELLED".into());}
  let loaded=(||->Result<std::sync::Arc<rw_texture_engine::AdmittedFields>,String>{
   let plan=if id.starts_with("si_"){let image=images.get(&id).ok_or("MAT_GRAPH_IMAGE_SOURCE_MISSING")?;image.check_demand(&ports)?;image.load(pilot,cancel)?}else{
    let i=sources.instances.iter().find(|i|i.id==id).ok_or("MAT_GRAPH_SOURCE")?;crate::live_generator_runtime::composition_plan(pilot,i,&ports,cache,cancel)?
   };
   crate::live_generator_runtime::validate_composition_plan(&plan,&ports)?;
   let shared=leases.values().find(|f|f.resolved_recipe_ref()==plan.resolved_recipe_ref()&&f.identity()==plan.semantic_identity()&&ports.iter().all(|(id,_,_)|f.fields().iter().any(|v|v.id()==id.as_str()&&Some(v.execution_key())==plan.selected_output_execution_key(id.as_str())))).cloned();
   if let Some(f)=shared{return Ok(f);}
   let f=service.admit_composition_plan(&plan,remaining.checked_add(reserve).ok_or("MAT_GRAPH_BUDGET")?,cancel).map_err(|e|format!("MAT_GRAPH_FIELD: {e:?}"))?;
   remaining=remaining.checked_sub(f.retained_bytes()).ok_or("MAT_GRAPH_BUDGET")?;Ok(std::sync::Arc::new(f))
  })();
  if cancel(){return Err("MAT_GRAPH_FIELD_CANCELLED".into());}
  match loaded{Ok(f)=>{leases.insert(id,f);},Err(e) if partial=>{failures.insert(id,e);},Err(e)=>return Err(e)}
 }
 Ok((leases,remaining,failures))
}
// A routing hint only. Actual source authority is the expanded authorized graph
// and the effective roots selected by UMP. Module snapshots live inside /4.
pub(crate) fn may_use_geometry_context(project:&Value)->bool{
 fn contains(v:&Value)->bool{match v{Value::Object(o)=>o.get("operator").and_then(Value::as_str)==Some("source.geometryAttribute@1")||o.values().any(contains),Value::Array(a)=>a.iter().any(contains),_=>false}}
 project.get("materialComposition").is_some_and(contains)
}
/// Exact authorized scene preparation. No ordinary cache key, texture bake,
/// caller GAS bank, or context-free packet. An unused/OFF selector is not a demand.
pub(crate) fn prepare_context_scene<'a>(project:&Value,scene:&'a rw_kernel_gpu::regional_material::RegionalScenePlan,pilot:&mut PilotClient,service:&TextureCompilerService)->Result<Option<(rw_texture_compiler::PreparedRegionalResources<'a>,PreparedCompositionScene)>,String>{
 let mut cache=PcsReadCache::default();
 let (graph,sources)=validate_authorized_cached(project,pilot,&mut cache)?;let graph=graph.unwrap_or_else(empty_execution_graph);
 if !graph.nodes.iter().any(|n|matches!(&n.operation,Operator::GeometryAttribute{..})){return Ok(None);}
 let owners=scene.owners().iter().map(|id|id.as_deref()).collect::<Vec<_>>();
 let (_lease,stop)=crate::procedural_texture_preview::acquire_job("material-composition-context".into())?;let cancel=||stop.load(std::sync::atomic::Ordering::Relaxed);
 let (doc,profiles,named,ranges)=lower_batch_semantic(&graph,project,&owners,&sources,&mut |i,c|match c{SampleRequest::Binding(c)=>crate::live_generator_runtime::composition_binding(pilot,i,c,&mut cache,cancel),SampleRequest::Raw{output,kind,projection}=>crate::live_generator_runtime::composition_sampling(pilot,i,output,kind,projection,&mut cache,cancel)})?;
 if !doc.definitions.iter().flat_map(|d|&d.nodes).any(|n|matches!(&n.operation,Operator::GeometryAttribute{..})){return Ok(None);}
 let (leases,remaining)=admit_composition_fields(demand(&doc),&sources,project,pilot,service,&mut cache,cancel)?;
 let admitted=leases.iter().map(|(id,f)|(id.clone(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:f.as_ref()})).collect();
 seal_context_scene(&doc,scene,&admitted,&profiles,&named,&ranges,service,remaining,cancel)
}
/// Shared final Managed context admission after exact source authorization.
/// The result owns all prepared carriers, borrows the exact geometry plan,
/// and is not published if any owner or the final cancellation check fails.
fn seal_context_scene<'a>(doc:&Document,scene:&'a rw_kernel_gpu::regional_material::RegionalScenePlan,admitted:&BTreeMap<String,Source<'_>>,profiles:&BTreeMap<String,Value>,named:&BTreeMap<String,NamedRoots>,ranges:&BTreeMap<String,PhysicalRanges>,service:&TextureCompilerService,remaining:u64,cancel:impl Fn()->bool+Copy)->Result<Option<(rw_texture_compiler::PreparedRegionalResources<'a>,PreparedCompositionScene)>,String>{
 let bank=match service.prepare_regional_authored_surfaces(doc,scene,admitted,profiles,named,ranges,crate::material_workspace_compiled::runtime_profile()?,remaining,crate::material_workspace_compiled::BUDGET,cancel){
  Ok(bank)=>bank,Err(rw_texture_compiler::CompilerError::Invalid("MAT_GAS_DEMAND_MISSING"))=>return Ok(None),Err(e)=>return Err(format!("MAT_GRAPH_CONTEXT_COMPILE: {e:?}"))};
 let mut properties=BTreeMap::new();
 for (i,id) in scene.owners().iter().enumerate(){if let Some(id)=id.as_deref(){
  let (values,bound)=bank.owner_appearance(i).map_err(|e|format!("MAT_GRAPH_OWNER_APPEARANCE: {e:?}"))?;
  if values[5]!=Some(Constant::Color([0.;3]))||bound[5]{return Err("RW_GAS_EMISSION_SCOPE".into());}
  let mut row=resolved_properties(id,values,bound)?;row.emission_color_linear=None;properties.insert(id.to_owned(),row);
 }}
 if cancel(){return Err("PT_CANCELLED".into());}
 Ok(Some((bank,PreparedCompositionScene{properties,packet:None})))
}
// WB28: exact Document MAS/attribute plan -> module expansion + admitted
// Generator field -> ordinary UMP -> contextual packet. No Pilot auth mock.
// Executed inside the existing CURRENT_GAS_MANAGED_DOCUMENT native gate.
#[cfg(test)]
pub(crate) fn wb28_context_ump_fixture(original:&rw_kernel_gpu::regional_material::RegionalScenePlan,edited:&rw_kernel_gpu::regional_material::RegionalScenePlan,reopened:&rw_kernel_gpu::regional_material::RegionalScenePlan,undo:&rw_kernel_gpu::regional_material::RegionalScenePlan,redo:&rw_kernel_gpu::regional_material::RegionalScenePlan,restored:&rw_kernel_gpu::regional_material::RegionalScenePlan,absent:&rw_kernel_gpu::regional_material::RegionalScenePlan){
 use rw_material_system::{generator_sources::GeneratorAddressMode,material_graph::{material_module_closure,MATERIAL_MODULE_CONTRACT,MATERIAL_CANDIDATE_SCHEMA}};
 use rw_kernel_gpu::property_index_table::Source as BindingSource;
 let id=format!("gi_{}","a".repeat(32));let recipe_id="psl_3ujqt7wos4wxsriyjehipjuzb7ybw5yd3k7rpp7d34uibh6ytm6a";
 let raw=rw_texture_engine::builtin_recipe_source(recipe_id).unwrap();let revision=crate::procedural_texture_production::hash(raw.as_bytes())[7..].to_owned();
 let payload=json!({"schema":MATERIAL_MODULE_CONTRACT,"graph":{"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[{"id":"attr","operation":{"operator":"source.geometryAttribute@1","selector":{"uid":"dirt","domain":"Corner","projection":"Mask"}}}],"edges":[],"controls":{"nodes":[],"parameters":[],"slots":[]}},"inputs":[],"outputs":[{"id":"value","endpoint":{"node":"operator/attr","port":"value"}}]});
 let closure=material_module_closure(&payload.to_string()).unwrap();let key=rw_material_system::project_library::digest(&serde_json::to_vec(&closure).unwrap());let entry=format!("le_{}","a".repeat(64));
 let row=rw_material_system::material_definition::hydrate_row(&json!({"id":"user:steel","name":"WB28 fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}})).unwrap();
 let project=json!({"userMaterials":[row],"assignments":[{"objectId":original.scene().instances[0].id,"materialId":"user:steel"}],"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":[{"id":id,"name":"Hazard","definition":{"kind":"system","id":recipe_id,"revision":revision},"overrides":{},"seed":0,"tileSizeMm":[200,120],"width":64,"height":40}],"connections":[]},"materialComposition":{"schema":MATERIAL_CANDIDATE_SCHEMA,"controls":{"nodes":[],"parameters":[],"slots":[]},"nodes":[{"id":"mix","operation":{"operator":"color.mix@1"},"locals":{"a":{"type":"V.color3","value":[0.2,0.1,0.3]},"b":{"type":"V.color3","value":[0.8,0.7,0.5]}}}],"edges":[{"from":{"node":"module/first","port":"value"},"to":{"node":"operator/mix","port":"mask"}},{"from":{"node":"operator/mix","port":"color"},"to":{"node":"material/user:steel","port":"base_color"}},{"from":{"node":format!("generator/{id}"),"port":"raw:F.float:roughness"},"to":{"node":"material/user:steel","port":"specular_roughness"},"conversion":{"policy":"fieldSample@1"}}],"moduleCalls":[{"id":"first","name":"First","entryId":entry,"revision":key,"overrides":{}}],"moduleRevisions":[{"entryId":entry,"revision":key,"closure":closure}]}});
 let (graph,live)=validate_context(&project,&BTreeMap::new(),&[]).unwrap();let graph=graph.unwrap();
 let owners=original.owners().iter().map(|o|o.as_deref()).collect::<Vec<_>>();let owner=owners.iter().position(|o|*o==Some("user:steel")).unwrap();
 let (doc,profiles,named,ranges)=lower_batch_semantic(&graph,&project,&owners,&live,&mut |i,c|{let SampleRequest::Raw{output,kind,..}=c else{return Err("unexpected binding".into());};assert_eq!(output,"roughness");Ok((kind,Operator::Metric{repeat_mm:i.tile_size_mm,rotation_deg:0.,offset_u:0.,offset_v:0.,address:GeneratorAddressMode::Clamp},None))}).unwrap();
 assert_eq!(demand(&doc)[&id],vec![("roughness".into(),FieldKind::Scalar,None)]);
 let q=rw_texture_engine::BuiltinPreviewRequest{recipe_id:recipe_id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[200.,120.],width:64,height:40,output:"roughness".into()};let plan=rw_texture_engine::prepare_builtin_material_outputs(&q,&["roughness".into()]).unwrap();let fields=rw_texture_engine::evaluate_admitted_fields(&plan,128*1024*1024,||false).unwrap();
 let admitted=BTreeMap::from([(id,Source{requested:fields.resolved_recipe_ref().clone(),expected_generation:fields.identity().generation_sha256.clone(),fields:&fields})]);
 let root=std::env::temp_dir().join(format!("rw-wb28-context-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 let compiler=crate::material_published_preview::open(&root).unwrap();
 // Named function-like macro avoids tying the borrowed regional resources to
 // the lifetime of an inferred closure argument.
 macro_rules! prepare {($scene:expr,$cancel:expr)=>{compiler.prepare_regional_authored_surfaces(&doc,$scene,&admitted,&profiles,&named,&ranges,crate::material_workspace_compiled::runtime_profile().unwrap(),128*1024*1024,crate::material_workspace_compiled::BUDGET,$cancel)};}
 let (old,appearance)=seal_context_scene(&doc,original,&admitted,&profiles,&named,&ranges,&compiler,128*1024*1024,||false).unwrap().unwrap();
 assert!(appearance.packet.is_none()&&appearance.properties.contains_key("user:steel"));
 let next=prepare!(edited,||false).unwrap();let again=prepare!(restored,||false).unwrap();
 assert_ne!(old.gas().identity(),next.gas().identity());assert_ne!(old.gas().words(),next.gas().words());assert_eq!(next.gas().words(),again.gas().words());
 // WB33: use the same production UMP seal for each real document history/reopen plan.
 for (scene,expected) in [(reopened,next.gas().words()),(undo,old.gas().words()),(redo,next.gas().words()),(restored,next.gas().words())]{
  let (prepared,appearance)=seal_context_scene(&doc,scene,&admitted,&profiles,&named,&ranges,&compiler,128*1024*1024,||false).unwrap().unwrap();
  assert_eq!(prepared.gas().words(),expected);assert!(appearance.packet.is_none()&&appearance.properties.contains_key("user:steel"));
  assert!(matches!(prepared.table().binding(owner,1).unwrap().source,BindingSource::Dynamic(_)));
  assert!(matches!(prepared.table().binding(owner,6).unwrap().source,BindingSource::Fixed(_)|BindingSource::Dynamic(_)));
  assert!(!prepared.images().is_empty());
  prepared.with_pinned_candidate_request(|request,gas,source|{assert!(std::ptr::eq(source,scene)&&std::ptr::eq(gas,prepared.gas()));assert!(request.maps.is_null()&&!request.execution.is_null()&&!request.indexed.is_null()&&request.image_count>0);}).unwrap();
 }
 // Real native repin transaction with exact immutable closure; independent
 // source selector changes while Generator pin/mapping stays identical.
 use rw_material_system::material_graph::{edit_material_module_document_with_sources,MaterialModuleEdit,SceneMaterialModuleRevision};
 let mut alternate_payload=payload.clone();alternate_payload["graph"]["nodes"][0]["operation"]["selector"]["uid"]=json!("dirt-alt");
 let alternate_closure=material_module_closure(&alternate_payload.to_string()).unwrap();let alternate_key=rw_material_system::project_library::digest(&serde_json::to_vec(&alternate_closure).unwrap());
 let replacement=SceneMaterialModuleRevision{entry_id:entry.clone(),revision:alternate_key.clone(),closure:alternate_closure};
 let command=MaterialModuleEdit::Repin{call_id:"first".into(),entry_id:entry.clone(),expected_revision:key.clone(),revision:alternate_key.clone()};
 assert!(edit_material_module_document_with_sources(&project["materialComposition"].to_string(),command.clone(),None,&live).is_err());
 let (repinned_graph,repinned_sources)=edit_material_module_document_with_sources(&project["materialComposition"].to_string(),command.clone(),Some(replacement.clone()),&live).unwrap();
 assert!(edit_material_module_document_with_sources(&repinned_graph,command,Some(replacement),&repinned_sources).is_err());
 let mut repinned=project.clone();repinned["materialComposition"]=serde_json::from_str(&repinned_graph).unwrap();repinned["generatorSources"]=serde_json::to_value(&repinned_sources).unwrap();
 let (graph,live2)=validate_context(&repinned,&BTreeMap::new(),&[]).unwrap();
 let (doc2,profiles2,named2,ranges2)=lower_batch_semantic(&graph.unwrap(),&repinned,&owners,&live2,&mut |i,c|{let SampleRequest::Raw{output,kind,..}=c else{return Err("unexpected binding".into());};assert_eq!(output,"roughness");Ok((kind,Operator::Metric{repeat_mm:i.tile_size_mm,rotation_deg:0.,offset_u:0.,offset_v:0.,address:GeneratorAddressMode::Clamp},None))}).unwrap();
 assert_eq!(demand(&doc),demand(&doc2));
 let (repinned_capture,appearance2)=seal_context_scene(&doc2,edited,&admitted,&profiles2,&named2,&ranges2,&compiler,128*1024*1024,||false).unwrap().unwrap();
 assert!(appearance2.packet.is_none()&&appearance2.properties.contains_key("user:steel"));assert_ne!(repinned_capture.gas().words(),next.gas().words());
 assert_ne!(repinned_capture.gas().identity(),next.gas().identity());assert!(!repinned_capture.images().is_empty());
 let reverse=MaterialModuleEdit::Repin{call_id:"first".into(),entry_id:entry.clone(),expected_revision:alternate_key,revision:key.clone()};
 let original_record:SceneMaterialModuleRevision=serde_json::from_value(project["materialComposition"]["moduleRevisions"][0].clone()).unwrap();
 let (reversed,reversed_sources)=edit_material_module_document_with_sources(&repinned_graph,reverse,Some(original_record),&repinned_sources).unwrap();
 let mut reversed_project=project.clone();reversed_project["materialComposition"]=serde_json::from_str(&reversed).unwrap();reversed_project["generatorSources"]=serde_json::to_value(&reversed_sources).unwrap();
 let (graph,live3)=validate_context(&reversed_project,&BTreeMap::new(),&[]).unwrap();
 let (doc3,profiles3,named3,ranges3)=lower_batch_semantic(&graph.unwrap(),&reversed_project,&owners,&live3,&mut |i,c|{let SampleRequest::Raw{output,kind,..}=c else{return Err("unexpected binding".into());};assert_eq!(output,"roughness");Ok((kind,Operator::Metric{repeat_mm:i.tile_size_mm,rotation_deg:0.,offset_u:0.,offset_v:0.,address:GeneratorAddressMode::Clamp},None))}).unwrap();
 let (reversed_capture,_)=seal_context_scene(&doc3,edited,&admitted,&profiles3,&named3,&ranges3,&compiler,128*1024*1024,||false).unwrap().unwrap();
 assert_eq!(reversed_capture.gas().words(),next.gas().words());assert_eq!(repinned_capture.gas().words(),rw_kernel_gpu::gas_transport::GasBank::prepare(edited,&BTreeMap::from([(owner as u32,vec![rw_kernel_gpu::gas_transport::GasSelector{uid:"dirt-alt".into(),domain:rw_kernel_gpu::regional_material::Domain::Corner,semantic:rw_kernel_gpu::regional_material::Semantic::Mask}])])).unwrap().unwrap().words());
 drop(reversed_capture);drop(repinned_capture);
 let old_words=old.gas().words().to_vec();
 assert!(matches!(old.table().binding(owner,1).unwrap().source,BindingSource::Dynamic(_)));
 assert!(matches!(old.table().binding(owner,6).unwrap().source,BindingSource::Fixed(_)|BindingSource::Dynamic(_)));
 assert!(old.programs().unwrap().instructions().iter().any(|r|r.meta()[0]==13));assert!(!old.images().is_empty());
 old.with_pinned_candidate_request(|request,gas,scene|{assert!(std::ptr::eq(scene,original)&&std::ptr::eq(gas,old.gas()));assert!(request.maps.is_null()&&!request.execution.is_null()&&!request.indexed.is_null()&&request.image_count>0);}).unwrap();
 assert!(matches!(prepare!(absent,||false),Err(rw_texture_compiler::CompilerError::Invalid("MAT_GAS_REQUIRED_ATTRIBUTE"))));assert!(seal_context_scene(&doc,original,&admitted,&profiles,&named,&ranges,&compiler,128*1024*1024,||true).is_err());
 drop(again);drop(next);assert_eq!(old.gas().words(),old_words.as_slice());drop(old);drop(compiler);let _=std::fs::remove_dir_all(root);
}
fn compile_rows(project:&Value,graph:&UnifiedGraph,owners:&[Option<&str>],sources:&SceneGeneratorSources,pilot:&mut PilotClient,service:&TextureCompilerService,cache:&mut PcsReadCache)->Result<(AuthoredMaterialBatch,BTreeMap<String,Value>),String>{
 let (_lease,stop)=crate::procedural_texture_preview::acquire_job("material-composition-runtime".into())?;let cancel=||stop.load(std::sync::atomic::Ordering::Relaxed);
 let (doc,mut profiles,named,ranges)=lower_batch_semantic(graph,project,owners,sources,&mut |i,c|match c{SampleRequest::Binding(c)=>crate::live_generator_runtime::composition_binding(pilot,i,c,cache,cancel),SampleRequest::Raw{output,kind,projection}=>crate::live_generator_runtime::composition_sampling(pilot,i,output,kind,projection,cache,cancel)})?;
 let (leases,remaining)=admit_composition_fields(demand(&doc),sources,project,pilot,service,cache,cancel)?;
 let admitted=leases.iter().map(|(id,f)|(id.clone(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:f.as_ref()})).collect();
 let batch=service.compile_authored_surfaces_with_physical_roots(&doc,owners,&admitted,&profiles,&named,&ranges,crate::material_workspace_compiled::runtime_profile()?,remaining,crate::material_workspace_compiled::BUDGET,cancel).map_err(|e|format!("MAT_GRAPH_COMPILE: {e:?}"))?;
 // Every canonical owner in the ordinary graph uses the indexed table; the
 // bounded renderer adapter below receives only its checked projection.
 let properties=batch.property_table();
 if properties.owner_count()!=owners.len()||owners.iter().enumerate().any(|(i,id)|id.is_some_and(|id|profiles.contains_key(id))!=properties.binding(i,0).is_some()){return Err("RW_TX_PROPERTY_OWNER_PARITY".into());}
 // Uniform named properties enter the effective profile. Executable Base Weight
 // and Coat Roughness F/D use only their exact indexed descriptor.
 // Other F/D properties are still rejected by target admission.
 for (i,id) in owners.iter().enumerate(){if let Some(id)=id{if let Some(roots)=named.get(*id){let profile=profiles.get_mut(*id).ok_or("SMART_GRAPH_SURFACE_REQUIRED")?;for key in roots.keys(){
  let ordinal=rw_material_system::surface_profile::PROPERTIES.iter().position(|d|d.id==key).ok_or("SMART_GRAPH_PROPERTY_ABSENT")?;
  let b=properties.binding(i,ordinal).ok_or("RW_TX_PROPERTY_BINDING_MISSING")?;
  let rw_kernel_gpu::property_index_table::Source::Uniform(v)=b.source else{
   if rw_kernel_gpu::property_index_table::target_spatial(ordinal)&&matches!(b.source,rw_kernel_gpu::property_index_table::Source::Fixed(_)|rw_kernel_gpu::property_index_table::Source::Dynamic(_)){continue;}
   return Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED".into());
  };
  let value=if let Some(range)=ranges.get(*id).and_then(|r|r.get(key)){if range.field().is_rgb(){json!([v[0],v[1],v[2]])}else{json!(v[0])}}else{match rw_material_system::material_graph::semantic_value_socket(key){Some((_,rw_material_system::material_graph::Socket::Scalar))=>json!(v[0]),Some((_,rw_material_system::material_graph::Socket::Color))=>json!([v[0],v[1],v[2]]),_=>return Err("SMART_GRAPH_PROPERTY_ENDPOINT".into())}};profile["properties"][key]=value;
 }}}}
 Ok((batch,profiles))
}
// Disposable CPU reference preview uses the same authorized graph lowering and
// field admission as material execution. It does not publish an artifact.
fn metric_preview_png(plan:&rw_material_system::material_ir::ExecutionPlan,kind:&str,extent:u32,plane_mm:[f64;2],sources:&BTreeMap<String,Source<'_>>,mut cancel:impl FnMut()->bool)->Result<Vec<u8>,String>{
 use rw_material_system::material_ir::{Slot,evaluate_metric_preview};
 let (slot,channels)=match kind{"V.scalar"=>(Slot::Roughness,1),"V.mask"=>(Slot::BaseColor,1),"V.color3"=>(Slot::BaseColor,3),"V.normalTS"=>(Slot::Normal,3),_=>return Err("MAT_FIELD_PREVIEW_TYPE".into())};
 if ![64,128,256,512].contains(&extent){return Err("MAT_FIELD_PREVIEW_EXTENT".into());}
 let points=evaluate_metric_preview(plan,slot.id(),[extent as usize;2],plane_mm,sources,&mut cancel).map_err(diag)?;
 let mut bytes=Vec::new();bytes.try_reserve_exact(points.len()*channels as usize).map_err(|_|"MAT_FIELD_PREVIEW_BUDGET")?;
 let quantize=|v:f32|(v*255.0+0.5).floor() as u8;
 let srgb=|v:f32|if v<=0.0031308{12.92*v}else{1.055*v.powf(1.0/2.4)-0.055};
 for (i,c) in points.into_iter().enumerate(){if i%1024==0&&cancel(){return Err("PT_CANCELLED".into());}match (kind,c){
  ("V.scalar",Constant::Float(v))=>bytes.push(quantize(v)),
  ("V.mask",Constant::Color(v)) if v[0]==v[1]&&v[1]==v[2]=>bytes.push(quantize(v[0])),
  ("V.color3",Constant::Color(v))=>bytes.extend(v.map(|x|quantize(srgb(x)))),
  ("V.normalTS",Constant::Normal(v))=>bytes.extend(v.map(|x|quantize(x*0.5+0.5))),
  _=>return Err("MAT_FIELD_PREVIEW_TYPE".into()),
 }}
 let png=rw_texture_engine::encode_import_samples(extent,extent,channels,8,&bytes)?;
 if cancel(){return Err("PT_CANCELLED".into());}Ok(png)
}
// The authored preview must use exactly the saved range and the same incoming
// endpoint/conversion as the disposable normalized preview carrier. Never
// accept a caller-supplied physical interpretation of a different graph edge.
fn verify_authored_range_preview(graph:&UnifiedGraph,node_id:&str,request:&rw_texture_compiler::PhysicalReferenceRequest,kind:&str)->Result<(),String>{
 let node=graph.nodes.iter().find(|n|n.id==node_id).ok_or("MAT_PHYSICAL_AUTHORED_NODE")?;
 let Operator::BundlePhysicalRange{semantic,start,end}=&node.operation else{return Err("MAT_PHYSICAL_AUTHORED_NODE".into());};
 if semantic!=&request.semantic||start!=&request.start||end!=&request.end{return Err("MAT_PHYSICAL_AUTHORED_RANGE".into());}
 request.validate_kind(kind).map_err(|e|format!("MAT_PHYSICAL_PREVIEW: {e:?}"))?;
 let key=format!("operator/{node_id}");let slot=if kind=="V.color3"{"base_color"}else{"specular_roughness"};
 let source=graph.edges.iter().find(|e|e.to.node==key&&e.to.port=="value").ok_or("MAT_PHYSICAL_AUTHORED_SOURCE")?;
 let projected=graph.edges.iter().find(|e|e.to.node=="material/user:mg-value-preview"&&e.to.port==slot).ok_or("MAT_PHYSICAL_AUTHORED_SOURCE")?;
 if source.from!=projected.from||source.conversion!=projected.conversion{return Err("MAT_PHYSICAL_AUTHORED_SOURCE".into());}
 Ok(())
}
#[tauri::command]
pub async fn rw_material_field_preview(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,job_id:String,project:Value,kind:String,extent:u32,plane_mm:[f64;2],physical_range:Option<rw_texture_compiler::PhysicalReferenceRequest>,authored_range_node:Option<String>)->Result<tauri::ipc::Response,String>{
 use tauri::Manager;
 crate::procedural_texture_preview::editor(&window)?;
 if ![64,128,256,512].contains(&extent)||!matches!(kind.as_str(),"V.scalar"|"V.mask"|"V.color3"|"V.normalTS")||plane_mm.iter().any(|v|!v.is_finite()||!(1.0..=10000.0).contains(v)){return Err("MAT_FIELD_PREVIEW_ENVELOPE".into());}
 if !project["assignments"].as_array().is_some_and(|a|a.is_empty()){return Err("MAT_FIELD_PREVIEW_ROOT".into());}
 if let Some(request)=&physical_range{request.validate_kind(&kind).map_err(|e|format!("MAT_PHYSICAL_PREVIEW: {e:?}"))?;}
 let client=session.production_connection()?;
 let (lease,stop)=crate::procedural_texture_preview::acquire_job(job_id)?;
 let root=app.path().app_local_data_dir().map_err(|e|e.to_string())?.join("compiled_texture_cas").join("v1");
 let bytes=tauri::async_runtime::spawn_blocking(move||{
  let _lease=lease;let cancel=||stop.load(std::sync::atomic::Ordering::Relaxed);
  let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
  if cancel(){return Err("PT_CANCELLED".into());}
  let mut cache=PcsReadCache::default();
  let (graph,sources)=validate_authorized_cached(&project,pilot,&mut cache)?;let graph=graph.ok_or("MAT_GRAPH_SCHEMA")?;
  if let Some(node)=authored_range_node.as_deref(){verify_authored_range_preview(&graph,node,physical_range.as_ref().ok_or("MAT_PHYSICAL_AUTHORED_RANGE")?,&kind)?;}
  let id="user:mg-value-preview";
  if !graph.connected_material(id){return Err("MAT_FIELD_PREVIEW_ROOT".into());}
  let (doc,_,named)=lower_reachable_named(&graph,&project,id,&sources,&mut |i,c|match c{SampleRequest::Binding(c)=>crate::live_generator_runtime::composition_binding(pilot,i,c,&mut cache,cancel),SampleRequest::Raw{output,kind,projection}=>crate::live_generator_runtime::composition_sampling(pilot,i,output,kind,projection,&mut cache,cancel)})?;
  let service=crate::material_published_preview::service(&root)?;
  let (leases,remaining)=admit_composition_fields(demand(&doc),&sources,&project,pilot,&service,&mut cache,cancel)?;
  if remaining<32*1024*1024{return Err("MAT_FIELD_PREVIEW_BUDGET".into());}
  let admitted=leases.iter().map(|(id,f)|(id.clone(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:f.as_ref()})).collect();
  let plan=doc.plan_instance_with_roots(id,&named,&admitted,cancel).map_err(diag)?;
  if let Some(request)=physical_range.as_ref(){
   let slot=if kind=="V.color3"{rw_material_system::material_ir::Slot::BaseColor}else{rw_material_system::material_ir::Slot::Roughness};
   if request.mode==rw_texture_compiler::PhysicalReferenceMode::Compare{
    return service.physical_reference_compare_wire(&plan,slot.id(),request,[extent as usize;2],plane_mm,&admitted,remaining,300*1024*1024,cancel).map_err(|e|format!("MAT_PHYSICAL_PREVIEW: {e:?}"));
   }
   let frame=service.physical_reference(&plan,slot.id(),request,[extent as usize;2],plane_mm,&admitted,remaining,300*1024*1024,cancel).map_err(|e|format!("MAT_PHYSICAL_PREVIEW: {e:?}"))?;
   return frame.into_wire(cancel).map_err(|e|format!("MAT_PHYSICAL_PREVIEW: {e:?}"));
  }
  metric_preview_png(&plan,&kind,extent,plane_mm,&admitted,cancel)
 }).await.map_err(|_|"MAT_GRAPH_WORKER")??;
 Ok(tauri::ipc::Response::new(bytes))
}
/// One exact conversion of admitted IR constants for both viewport and Preview.
/// None is legal only for an exact fixed or dynamic binding for this owner.
pub(crate) fn resolved_properties(id:&str,mut values:[Option<Constant>;6],bound:[bool;6])->Result<rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial,String>{
 for i in 0..6{if values[i].is_some()==bound[i]{return Err("MAT_GRAPH_OWNER_SLOT_COVERAGE".into());}}
 if !bound[4]&&values[4]!=Some(Constant::Normal([0.,0.,1.])){return Err("MAT_GRAPH_NORMAL_FRAME_PENDING".into());}
 for slot in [0,5]{if !bound[slot]&&!matches!(values[slot],Some(Constant::Color(_))){return Err("MAT_GRAPH_COLOR".into());}}
 for slot in [1,2,3]{if !bound[slot]&&!matches!(values[slot],Some(Constant::Float(_))){return Err("MAT_GRAPH_SCALAR".into());}}
 let mut material=rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial{id:id.into(),base_color_linear:[1.;3],metallic:0.,roughness:0.5,clearcoat:0.,emission_color_linear:Some([1.;3]),optical_profile:None,emission_strength:if values[5]==Some(Constant::Color([0.;3])){0.}else{1.}};
 // A neutral uniform or sealed fixed tangent normal is the admission contract.
 // All five other slots share the ordinary native optical row projection.
 values[4]=None;crate::material_workspace_compiled::apply_uniform_row(&values,&mut material)?;Ok(material)
}
// A single owner-batch route serves both the material preview and managed scene.
// Compatibility records remain a checked projection; authored data is untouched.
fn ordinary_preview_row(id:&str,m:&Value)->Result<rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial,String>{
 let strength=m.get("emissionStrength").map(|v|v.as_f64().ok_or("MAT_GRAPH_EMISSION")).transpose()?.unwrap_or(0.);if !(0.0..=16.0).contains(&strength){return Err("MAT_GRAPH_EMISSION".into());}
 Ok(rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial{id:id.into(),base_color_linear:match rw_material_system::material_definition::base_color(m).map_err(diag)?{Some(c)=>c,None=>hex(&m["color"])?},metallic:scalar(m,"metallic")?,roughness:scalar(m,"roughness")?.max(0.04),clearcoat:scalar(m,"clearcoat")?,emission_strength:strength as f32,emission_color_linear:m.get("emissionColor").map(hex).transpose()?,optical_profile:m.get("opticalProfile").cloned()})
}
fn owner_material_rows<'a>(users:&'a [Value],systems:&'a [Value])->Result<BTreeMap<&'a str,&'a Value>,String>{
 let mut rows=BTreeMap::new();for row in users.iter().chain(systems){let id=row["id"].as_str().ok_or("MAT_GRAPH_USERS")?;if rows.insert(id,row).is_some(){return Err("MAT_GRAPH_OWNER_DUPLICATE".into());}}Ok(rows)
}
fn selected_owner_rows<'a>(owners:&[Option<&str>],rows:&BTreeMap<&str,&'a Value>)->Result<Vec<&'a Value>,String>{
 if owners.len()>rw_kernel_gpu::compiled_material_packet::MAX_INSTANCES{return Err("MAT_GRAPH_OWNER_LIMIT".into());}
 owners.iter().map(|id|rows.get(id.unwrap_or("builtin:default-neutral")).copied().ok_or_else(||"MAT_GRAPH_INSTANCE".into())).collect()
}
fn ordinary_generator_projection(live:&SceneGeneratorSources,owners:&[Option<&str>],rows:&BTreeMap<&str,&Value>)->SceneGeneratorSources{
 let active=owners.iter().flatten().copied().collect::<BTreeSet<_>>();let mut result=live.clone();
 result.connections.retain(|c|active.contains(c.material_id.as_str())&&!ordinary_lane_off(rows.get(c.material_id.as_str()).and_then(|r|r.get("surface")),&c.input));
 result
}
fn ordinary_drafts(project:&Value,owners:&[Option<&str>],rows:&BTreeMap<&str,&Value>)->Result<Option<crate::material_workspace_compiled::WorkspacePreviewDrafts>,String>{
 let Some(d)=project.get("textureDrafts") else{return Ok(None);};
 let active=owners.iter().flatten().copied().collect::<BTreeSet<_>>();
 let mut bindings=d["bindings"].as_array().ok_or("MAT_GRAPH_BINDINGS")?.iter().filter(|b|b["materialId"].as_str().is_some_and(|id|active.contains(id))).cloned().collect::<Vec<_>>();if bindings.is_empty(){return Ok(None);}
 let ids=bindings.iter().filter_map(|b|b["assetId"].as_str()).collect::<BTreeSet<_>>();
 let mut assets=d["assets"].as_array().ok_or("MAT_GRAPH_BINDINGS")?.iter().filter(|a|a["id"].as_str().is_some_and(|id|ids.contains(id))).cloned().collect::<Vec<_>>();drop(ids);
 // Validate authored binding structure BEFORE masking, including duplicate
 // slots, shared mappings, missing asset references and exact descriptors.
 // Source-only metadata admission does not read the Pilot image payload.
 let authored:rw_material_system::project_textures::ProjectTextureDrafts=serde_json::from_value(json!({"assets":assets,"bindings":bindings})).map_err(|_|"MAT_GRAPH_BINDINGS")?;
 if authored.assets.iter().any(|a|a.workspace_source.is_none()){return Err("RW_TEXTURE_SOURCE_ONLY_REQUIRED".into());}
 rw_material_system::project_textures::validate_project_texture_assets(&authored,&active.iter().map(|id|(*id).to_owned()).collect(),true).map_err(diag)?;
 bindings.retain(|b|!ordinary_lane_off(b["materialId"].as_str().and_then(|id|rows.get(id)).and_then(|r|r.get("surface")),b["input"].as_str().unwrap_or("")));
 if bindings.is_empty(){return Ok(None);}
 let ids=bindings.iter().filter_map(|b|b["assetId"].as_str()).collect::<BTreeSet<_>>();
 assets.retain(|a|a["id"].as_str().is_some_and(|id|ids.contains(id)));
 for a in &mut assets{if let Some(o)=a.as_object_mut(){for k in ["libraryFollow","displayName","folderId"]{o.remove(k);}}}
 serde_json::from_value(json!({"assets":assets,"bindings":bindings})).map(Some).map_err(|_|"MAT_GRAPH_BINDINGS".into())
}
fn empty_execution_graph()->UnifiedGraph{UnifiedGraph{schema:rw_material_system::material_graph::UNIFIED_SCHEMA.into(),nodes:vec![],edges:vec![]}}
struct PreparedOwnerBatch{properties:BTreeMap<String,rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial>,packet:Option<crate::material_workspace_compiled::CompiledWorkspaceScene>}
fn prepare_owner_batch(project:&Value,owners:&[Option<&str>],graph:&UnifiedGraph,live:&SceneGeneratorSources,pilot:&mut PilotClient,service:&TextureCompilerService,cache:&mut PcsReadCache)->Result<PreparedOwnerBatch,String>{
 let systems=rw_material_system::material_definition::catalog_rows().map_err(diag)?;
 let users=project["userMaterials"].as_array().ok_or("MAT_GRAPH_USERS")?;
 let materials=owner_material_rows(users,&systems)?;let selected=selected_owner_rows(owners,&materials)?;
 if owners.is_empty(){return Ok(PreparedOwnerBatch{properties:BTreeMap::new(),packet:None});}
 let composed=owners.iter().map(|o|(*o).filter(|id|graph.connected_material(id))).collect::<Vec<_>>();
 let ordinary=owners.iter().zip(&composed).map(|(o,c)|if c.is_some(){None}else{*o}).collect::<Vec<_>>();
 let drafts=ordinary_drafts(project,&ordinary,&materials)?;let ordinary_live=ordinary_generator_projection(live,&ordinary,&materials);
 // Both Preview and scene receive exactly the same authored carrier rows.
 // Preflight distinct ordinary owners before compiling any graph resource.
 let mut properties=BTreeMap::new();for (owner,m) in ordinary.iter().zip(&selected){if let Some(id)=owner{if !properties.contains_key(*id){properties.insert((*id).to_owned(),ordinary_preview_row(id,m)?);}}}
 let users=users.iter().filter_map(|m|m["id"].as_str()).collect();
 let bound=if composed.iter().any(Option::is_some){
  let (batch,profiles)=compile_rows(project,graph,&composed,live,pilot,service,cache)?;
  for (i,owner) in composed.into_iter().enumerate(){if let Some(id)=owner{
   let (values,spatial)=batch.owner_appearance(i).map_err(|e|format!("MAT_GRAPH_OWNER_APPEARANCE: {e:?}"))?;
   let mut row=resolved_properties(id,values,spatial)?;resolved_optical_profile(project,graph,id,&values,spatial,&mut row,profiles.get(id))?;properties.insert(id.to_owned(),row);
  }}
  batch.into_packet()
 }else{None};
 let dynamic=bound.map(crate::material_workspace_compiled::CompiledWorkspaceScene::from_bound_execution).transpose()?;
 let fixed=crate::live_generator_runtime::prepare_combined_cached(service,pilot,&ordinary_live,drafts.as_ref(),&users,&ordinary,cache)?;
 let packet=crate::material_workspace_compiled::merge_scene_packets(fixed,dynamic)?;
 let profiles=selected.iter().map(|r|r.get("surface")).collect::<Vec<_>>();
 let packet=crate::material_workspace_compiled::complete_indexed_owners(packet,&profiles)?;
 Ok(PreparedOwnerBatch{properties,packet})
}
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn assigned_preview_appearance(project:&Value,scene:&rw_kernel_gpu::regional_material::RegionalScenePlan,lighting:rw_render_contracts::legacy_gpu_scene::NativePreviewLighting)->Result<rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance,String>{
 let catalog=rw_material_system::material_definition::catalog_rows().map_err(diag)?;
 let users=project["userMaterials"].as_array().ok_or("MAT_GRAPH_USERS")?;
 let rows=owner_material_rows(users,&catalog)?;
 let mut assignments=BTreeMap::new();let mut selected=BTreeSet::from(["builtin:default-neutral"]);
 for id in scene.owners().iter().flatten(){selected.insert(id.as_str());}
 for i in &scene.scene().instances{if let Some(a)=project["assignments"].as_array().ok_or("MAT_GRAPH_ASSIGNMENTS")?.iter().find(|a|a["objectId"].as_str()==Some(i.id.as_str())){
  let id=a["materialId"].as_str().ok_or("MAT_GRAPH_ASSIGNMENTS")?;selected.insert(id);assignments.insert(i.id.clone(),id.to_owned());
 }}
 let materials=selected.into_iter().map(|id|ordinary_preview_row(id,rows.get(id).copied().ok_or("MAT_GRAPH_INSTANCE")?)).collect::<Result<Vec<_>,String>>()?;
 let appearance=rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance{materials,assignments,lighting};
 appearance.validate_for_instance_ids(&scene.scene().instances.iter().map(|i|i.id.as_str()).collect())?;
 crate::live_generator_runtime::validate_scene_assignment_parity(&crate::live_generator_runtime::ScenePreparation::Composition(project),&appearance,scene.scene())?;
 Ok(appearance)
}
pub(crate) fn prepare_preview(preview:&Preview,pilot:&mut PilotClient,service:&TextureCompilerService)->Result<(rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial,Option<crate::material_workspace_compiled::CompiledWorkspaceScene>),String>{
 let mut cache=PcsReadCache::default();
 let (graph,live)=validate_authorized_cached(&preview.project,pilot,&mut cache)?;let graph=graph.unwrap_or_else(empty_execution_graph);
 let id=preview.material_id.as_str();let mut batch=prepare_owner_batch(&preview.project,&[Some(id)],&graph,&live,pilot,service,&mut cache)
  .map_err(|e|if e.contains("MAT_GPU_CONTEXT_TRANSPORT_PENDING"){"MAT_PREVIEW_REQUIRES_ASSIGNED_SCENE_GEOMETRY".to_owned()}else{e})?;
 let mut row=batch.properties.remove(id).ok_or("MAT_GRAPH_INSTANCE")?;
 if let Some(packet)=&batch.packet{packet.apply_preview_uniforms(&mut row)?;}
 if let Some(optical)=&row.optical_profile{if let Some(s)=&batch.packet{s.verify_optical_owner(0,optical)?;}else if optical["contract"].as_str()==Some(smart_bundle::SURFACE_CONTRACT){return Err("RW_TX_PROPERTY_BINDING_MISSING".into());}}
 Ok((row,batch.packet.filter(|packet|packet.has_gpu_packet())))
}
/// Full scene result: native optical rows and one immutable image/execution packet.
pub(crate) struct PreparedCompositionScene{pub properties:BTreeMap<String,rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial>,pub packet:Option<std::sync::Arc<crate::material_workspace_compiled::CompiledWorkspaceScene>>}
impl PreparedCompositionScene{
 pub(crate) fn apply(&self,appearance:&mut rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance)->Result<(),String>{
  // Validate all row identities before writing the first compatibility row.
  let mut positions=Vec::with_capacity(self.properties.len());for (id,resolved) in &self.properties{let mut matches=appearance.materials.iter().enumerate().filter(|(_,m)|m.id==*id);let (i,_)=matches.next().ok_or("MAT_GRAPH_RENDER_MATERIAL_MISSING")?;if matches.next().is_some()||resolved.id!=*id{return Err("MAT_GRAPH_RENDER_MATERIAL_IDENTITY".into());}positions.push((i,resolved));}
  for (i,resolved) in positions{appearance.materials[i]=resolved.clone();}Ok(())
 }
}
pub(crate) fn prepare_scene(project:&Value,owners:&[Option<&str>],pilot:&mut PilotClient,service:&TextureCompilerService)->Result<PreparedCompositionScene,String>{
 let mut cache=PcsReadCache::default();
 let (graph,live)=validate_authorized_cached(project,pilot,&mut cache)?;let graph=graph.unwrap_or_else(empty_execution_graph);
 let batch=prepare_owner_batch(project,owners,&graph,&live,pilot,service,&mut cache)?;
 Ok(PreparedCompositionScene{properties:batch.properties,packet:batch.packet.map(std::sync::Arc::new)})
}

#[cfg(test)]
mod unified_lower_tests {
 use super::*;
 #[test]
 fn pcs_material_s196_ordinary_off_projection_preserves_authored_sources(){
  use rw_material_system::project_textures::{WorkspaceTextureSource,workspace_asset_from_png};
  let png=rw_texture_engine::encode_import_samples(2,1,1,8,&[64,192]).unwrap();
  let asset=workspace_asset_from_png(&png,&WorkspaceTextureSource{bundle_key:"a".repeat(64),output:"image".into(),semantic:"importData".into(),encoding:"png8.c1".into()}).unwrap();
  let row=|id:&str,off:bool|rw_material_system::material_definition::hydrate_row(&json!({"id":id,"name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{"coat_weight":0.6},"groupModes":if off{json!({"Coat":"OFF"})}else{json!({})}}})).unwrap();
  let gi=format!("gi_{}","b".repeat(32));
  let mut project=json!({"userMaterials":[row("user:maskedImage",true),row("user:maskedGenerator",true),row("user:active",false)],"assignments":[],"textureDrafts":{"assets":[asset],"bindings":[{"materialId":"user:maskedImage","assetId":asset.id,"input":"coat_weight","channels":"r","repeatMm":100.0},{"materialId":"user:active","assetId":asset.id,"input":"coat_weight","channels":"r","repeatMm":200.0}]},"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":[{"id":gi,"name":"fixture","definition":{"kind":"system","id":"checker","revision":"a".repeat(64)},"overrides":{},"seed":0,"tileSizeMm":[100,100],"width":64,"height":64}],"connections":[{"instanceId":gi,"outputId":"coat","materialId":"user:maskedGenerator","input":"coat_weight","channels":"r"},{"instanceId":gi,"outputId":"roughness","materialId":"user:active","input":"specular_roughness","channels":"r"}]}});
  let original=project.clone();let live=sources(&project).unwrap();let systems=rw_material_system::material_definition::catalog_rows().unwrap();
  {
   let rows=owner_material_rows(project["userMaterials"].as_array().unwrap(),&systems).unwrap();let owners=[Some("user:maskedImage"),Some("user:maskedGenerator"),Some("user:active"),None,Some("user:active")];
   assert_eq!(selected_owner_rows(&owners,&rows).unwrap()[3]["id"],"builtin:default-neutral");assert!(selected_owner_rows(&[Some("user:missing")],&rows).is_err());
   let drafts=ordinary_drafts(&project,&owners,&rows).unwrap().unwrap();assert_eq!(drafts.bindings.len(),1);assert_eq!(drafts.bindings[0].material_id,"user:active");assert_eq!(drafts.bindings[0].repeat_mm,200.);assert_eq!(drafts.assets.len(),1);
   let projected=ordinary_generator_projection(&live,&owners,&rows);assert_eq!(projected.connections.len(),1);assert_eq!(projected.connections[0].material_id,"user:active");
   let masked=[Some("user:maskedImage"),Some("user:maskedGenerator")];assert!(ordinary_drafts(&project,&masked,&rows).unwrap().is_none());assert!(ordinary_generator_projection(&live,&masked,&rows).connections.is_empty());
   let graph=empty_execution_graph();let (doc,_,named)=lower_reachable_named(&graph,&project,"user:maskedGenerator",&live,&mut |_,_|Err("OFF source must never be classified".into())).unwrap();assert!(demand(&doc).is_empty());let plan=doc.plan_instance_with_roots("user:maskedGenerator",&named,&BTreeMap::new(),||false).unwrap();assert!(matches!(plan.nodes()[plan.roots()["coat_weight"]].value(),rw_material_system::material_ir::PlanValue::Constant(Constant::Float(v)) if *v==0.));
  }
  assert_eq!(project,original);assert_eq!(live.connections.len(),2);
  project["textureDrafts"]["bindings"][0]["repeatMm"]=json!(0.0);let rows=owner_material_rows(project["userMaterials"].as_array().unwrap(),&systems).unwrap();assert!(ordinary_drafts(&project,&[Some("user:maskedImage")],&rows).is_err());
 }

 #[test]fn s175_scene_emitter_uses_bundle_and_rejects_nonuniform_coverage(){
  use rw_material_system::material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA};
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let bundle=|coverage:f64|Operator::BundleUniform{properties:BTreeMap::from([("emission_luminance".into(),json!(1000.0)),("emission_color".into(),json!([2.0,1.0,0.0])),("geometry_opacity".into(),json!(coverage))])};
  let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![CompositionNode{id:"source".into(),operation:bundle(1.0),locals:BTreeMap::new()}],edges:vec![CompositionEdge{from:Endpoint::new("operator/source","material"),to:Endpoint::new("material/user:result","bundle"),conversion:None}]};
  let read=|g:&UnifiedGraph,p:&Value|uniform_scene_emitter(g,p,"user:result",&SceneGeneratorSources::default(),&mut |_,_|Err("unexpected binding".into()));
  let e=read(&graph,&p).unwrap();assert_eq!(e.luminance_cd_m2,1000.0);assert_eq!(e.color,[2.0,1.0,0.0]);
  graph.nodes[0].operation=bundle(0.5);assert!(read(&graph,&p).is_err());
  graph.nodes[0].operation=bundle(1.0);let mut off=p;off["userMaterials"][0]["surface"]["groupModes"]["Emission"]=json!("OFF");assert_eq!(read(&graph,&off).unwrap().luminance_cd_m2,0.0);
 }
 #[test]
 fn s154_auxiliary_execution_readback_and_off(){
  use rw_material_system::{material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA},material_ir::{Slot,PlanValue}};
  let mut p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{"emission_color":[0.25,0.5,0.75]},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("normal",Operator::Normal{value:[0.,0.,1.]}),node("radiance",Operator::Color{value:[0.5,0.25,0.125]})],edges:vec![edge("operator/normal","value","material/user:result","geometry_normal"),edge("operator/radiance","value","material/user:result","emission_color")]};
  let read=|graph:&UnifiedGraph,p:&Value|graph_surface_inspection(graph_surface_readback(graph,p,"user:result",&SceneGeneratorSources::default(),&mut |_,_|Err("unexpected binding".into())).unwrap(),&BTreeMap::new(),None).unwrap();
  let r=read(&graph,&p);let rows=r["auxiliaryExecution"].as_array().unwrap();let emission=rows.iter().find(|r|r["semantic"]=="rw.internal.legacyEmissionRadiance/1").unwrap();assert_eq!(emission["source"]["value"],json!([0.5,0.25,0.125]));assert_eq!(emission["executionRoute"],"UNIFORM");assert_eq!(emission["provenance"],"DIRECT");assert_eq!(r["graphScope"],"UNIFORM_READOUT");
  let (doc,_,named)=lower_reachable_named(&graph,&p,"user:result",&SceneGeneratorSources::default(),&mut |_,_|Err("unexpected binding".into())).unwrap();let plan=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();assert_eq!(emission["source"]["irIdentity"],json!(plan.nodes()[plan.roots()[Slot::EmissionColor.id()]].identity()));
  p["userMaterials"][0]["surface"]["groupModes"]["Emission"]=json!("OFF");let r=read(&graph,&p);let emission=r["auxiliaryExecution"].as_array().unwrap().iter().find(|r|r["semantic"]=="rw.internal.legacyEmissionRadiance/1").unwrap();assert_eq!(emission["source"]["value"],json!([0.,0.,0.]));assert_eq!(emission["provenance"],"FORCED_OFF");
  let (doc,_,named)=lower_reachable_named(&graph,&p,"user:result",&SceneGeneratorSources::default(),&mut |_,_|Err("unexpected binding".into())).unwrap();let plan=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();assert_eq!(plan.nodes()[plan.roots()[Slot::EmissionColor.id()]].value(),&PlanValue::Constant(Constant::Color([0.;3])));
  graph.nodes[0].operation=Operator::Normal{value:[1.,0.,0.]};let partial=read(&graph,&p);assert_eq!(partial["graphScope"],"PARTIAL_READOUT");assert_eq!(partial["unresolvedAuxiliaryProperties"],json!(["rw.generator.normalTS/1"]));assert_eq!(partial["unresolvedGraphProperties"],json!([]));assert_eq!(partial["surface"]["effectiveIdentity"],r["surface"]["effectiveIdentity"]);assert!(partial["surface"].get("effectiveIdentity").is_some());
 }
 #[test]
 fn d27_sparse_bundle_graph_defaults_override_and_absent_split(){
  use rw_material_system::material_ir::PlanValue;
  use rw_material_system::material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA};
  let row=|id:&str,properties:Value,modes:Value|rw_material_system::material_definition::hydrate_row(&json!({"id":id,"name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":properties,"groupModes":modes}})).unwrap();
  let p=json!({"userMaterials":[row("user:source",json!({"base_color":[0.25,0.5,0.75]}),json!({})),row("user:result",json!({"specular_roughness":0.7}),json!({}))],"assignments":[]});
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};
  let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("split",Operator::BundleSplit{keys:vec!["specular_roughness".into()]})],edges:vec![edge("material/user:source","bundle","operator/split","material"),edge("operator/split","remaining","material/user:result","bundle"),edge("operator/split","specular_roughness","material/user:result","specular_roughness")]};
  let lower=|graph:&UnifiedGraph,p:&Value|lower_reachable_semantic(graph,p,"user:result",&SceneGeneratorSources::default(),&mut |_,_|Err("unexpected binding".into()));
  let (doc,_)=lower(&graph,&p).unwrap();let ir=doc.plan_instance("user:result",&BTreeMap::new(),||false).unwrap();assert_eq!(ir.nodes()[ir.roots()["base_color"]].value(),&PlanValue::Constant(Constant::Color([0.25,0.5,0.75])));assert_eq!(ir.nodes()[ir.roots()["specular_roughness"]].value(),&PlanValue::Constant(Constant::Float(0.7)));
  graph.nodes.extend([node("literal",Operator::Float{value:0.0}),node("map",Operator::BundleMap{semantic:"specular_roughness".into()}),node("merge",Operator::BundleCombine)]);
  graph.edges=vec![edge("operator/literal","value","operator/map","value"),edge("material/user:source","bundle","operator/merge","a"),edge("operator/map","material","operator/merge","b"),edge("operator/merge","material","material/user:result","bundle")];
  let (doc,_)=lower(&graph,&p).unwrap();let ir=doc.plan_instance("user:result",&BTreeMap::new(),||false).unwrap();assert_eq!(ir.nodes()[ir.roots()["specular_roughness"]].value(),&PlanValue::Constant(Constant::Float(0.0)));
  graph.nodes.iter_mut().find(|n|n.id=="map").unwrap().operation=Operator::BundleMap{semantic:"base_metalness".into()};
  let (doc,_)=lower(&graph,&p).unwrap();let ir=doc.plan_instance("user:result",&BTreeMap::new(),||false).unwrap();assert_eq!(ir.nodes()[ir.roots()["specular_roughness"]].value(),&PlanValue::Constant(Constant::Float(0.7)));
 }
 #[test]
 fn pcs_material_s192_split_absence_retains_connection_and_restores_authority(){
  use rw_material_system::material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA};
  let row=|id:&str,properties:Value|rw_material_system::material_definition::hydrate_row(&json!({"id":id,"name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":properties,"groupModes":{}}})).unwrap();
  let mut p=json!({"userMaterials":[row("user:source",json!({})),row("user:result",json!({"specular_roughness":0.7}))],"assignments":[]});
  let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![CompositionNode{id:"split".into(),operation:Operator::BundleSplit{keys:vec!["specular_roughness".into()]},locals:BTreeMap::new()}],edges:vec![edge("material/user:source","bundle","operator/split","material"),edge("operator/split","specular_roughness","material/user:result","specular_roughness")]};
  let read=|p:&Value|graph_surface_inspection(graph_surface_readback(&graph,p,"user:result",&SceneGeneratorSources::default(),&mut |_,_|Err("unexpected binding".into())).unwrap(),&BTreeMap::new(),None).unwrap();
  let effective=|r:&Value|r["surface"]["effective"].as_array().unwrap().iter().find(|r|r["semantic"]=="specular_roughness").unwrap().clone();
  let absent=read(&p);assert_eq!(absent["absentDirectProperties"],json!(["specular_roughness"]));assert!(absent["graphSources"].get("specular_roughness").is_none());assert_eq!(effective(&absent)["provenance"],"LOCAL");assert_eq!(effective(&absent)["source"]["value"],json!(0.7));
  p["userMaterials"][0]=row("user:source",json!({"specular_roughness":0.0}));
  let present=read(&p);assert_eq!(present["absentDirectProperties"],json!([]));assert_eq!(present["graphSources"]["specular_roughness"],"DIRECT");assert_eq!(effective(&present)["source"]["value"],json!(0.0));
  p["userMaterials"][0]=row("user:source",json!({}));assert_eq!(read(&p)["surface"]["effectiveIdentity"],absent["surface"]["effectiveIdentity"]);assert_eq!(graph.edges.len(),2);
 }
 #[test]
 fn d27_graph_surface_readout_sparse_provenance_and_activation(){
  use rw_material_system::material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA};
  let row=|id:&str,properties:Value,modes:Value|rw_material_system::material_definition::hydrate_row(&json!({"id":id,"name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":properties,"groupModes":modes}})).unwrap();
  let mut p=json!({"userMaterials":[row("user:source",json!({"base_color":[0.25,0.5,0.75]}),json!({})),row("user:result",json!({"specular_roughness":0.7}),json!({}))],"assignments":[]});
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("literal",Operator::Float{value:1.0}),node("map",Operator::BundleMap{semantic:"transmission_weight".into()}),node("merge",Operator::BundleCombine)],edges:vec![edge("operator/literal","value","operator/map","value"),edge("material/user:source","bundle","operator/merge","a"),edge("operator/map","material","operator/merge","b"),edge("operator/merge","material","material/user:result","bundle")]};
  let read=|p:&Value|graph_surface_inspection(graph_surface_readback(&graph,p,"user:result",&SceneGeneratorSources::default(),&mut |_,_|Err("unexpected binding".into())).unwrap(),&BTreeMap::new(),None).unwrap();
  let r=read(&p);assert_eq!(r["graphScope"],"UNIFORM_READOUT");assert_eq!(r["graphSources"]["base_color"],"BUNDLE");assert!(r["graphSources"].get("specular_roughness").is_none());assert_eq!(r["surface"]["groups"]["Transmission"]["available"],true);assert_eq!(r["surface"]["groups"]["Transmission"]["featureMayBeActive"],true);
  let rows=r["surface"]["effective"].as_array().unwrap();let color=rows.iter().find(|r|r["semantic"]=="base_color").unwrap();assert_eq!(color["source"]["value"],json!([0.25,0.5,0.75]));assert_eq!(color["provenance"],"BUNDLE");let rough=rows.iter().find(|r|r["semantic"]=="specular_roughness").unwrap();assert_eq!(rough["provenance"],"LOCAL");
  p["userMaterials"][1]["surface"]["groupModes"]["Transmission"]=json!("OFF");let r=read(&p);assert_eq!(r["surface"]["groups"]["Transmission"]["featureMayBeActive"],false);let rows=r["surface"]["effective"].as_array().unwrap();let weight=rows.iter().find(|r|r["semantic"]=="transmission_weight").unwrap();assert_eq!(weight["provenance"],"FORCED_OFF");assert_eq!(weight["source"]["value"],json!(0.0));
 }
 #[test]
 fn s162_selective_bundle_route_does_not_demand_sibling_generator(){
  use rw_material_system::{material_graph::{CompositionNode,CompositionEdge,CompositionConversion,UNIFIED_SCHEMA,named_property_root},material_ir::{self,RootRoute}};
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let id=format!("gi_{}","a".repeat(32));let generator=format!("generator/{id}");
  let graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("low",Operator::Float{value:0.25}),node("a",Operator::Combine{channels:vec![Channel::BaseColor,Channel::Roughness]}),node("b",Operator::BundleUniform{properties:BTreeMap::from([("specular_roughness".into(),json!(0.75))])}),node("mask",Operator::MaskValue{value:0.25}),node("blend",Operator::Blend),node("route",Operator::BundleRoute{routes:BTreeMap::from([("specular_roughness".into(),"specular_roughness".into()),("coat_roughness".into(),"specular_roughness".into())])})],edges:vec![edge("operator/low","value","operator/a","roughness"),CompositionEdge{from:Endpoint::new(&generator,"raw:F.color3:baseColor"),to:Endpoint::new("operator/a","baseColor"),conversion:Some(CompositionConversion{policy:"fieldSample@1".into(),channel:None})},edge("operator/a","material","operator/blend","base"),edge("operator/b","material","operator/blend","top"),edge("operator/mask","value","operator/blend","mask"),edge("operator/blend","material","operator/route","material"),edge("operator/route","material","material/user:result","bundle")]};
  let mut graph=graph;
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).unwrap();
  let live=SceneGeneratorSources::default();let read=graph_surface_readback(&graph,&p,"user:result",&live,&mut |_,_|Err("discarded Generator".into())).unwrap();assert!(read.demand().is_empty());assert!(!read.links.contains_key("base_color"));assert_eq!(read.links["coat_roughness"],"BUNDLE");
  let receipt=graph_surface_inspection(read,&BTreeMap::new(),None).unwrap();let rows=receipt["surface"]["effective"].as_array().unwrap();for key in ["specular_roughness","coat_roughness"]{let r=rows.iter().find(|r|r["semantic"]==key).unwrap();assert_eq!(r["source"]["value"].as_f64(),Some(0.375));}
  let (doc,_,named)=lower_reachable_named(&graph,&p,"user:result",&live,&mut |_,_|Err("discarded Generator".into())).unwrap();assert!(demand(&doc).is_empty());assert_eq!(doc.definitions[0].nodes.iter().filter(|n|matches!(&n.operation,Operator::LaneBlend{channel:Channel::Roughness})).count(),1);assert!(!doc.definitions[0].nodes.iter().any(|n|matches!(&n.operation,Operator::Split|Operator::Blend)));let ir=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();assert_eq!(material_ir::root_route(&ir,&named_property_root("coat_roughness")).unwrap(),RootRoute::Uniform);
  let route=graph.nodes.iter_mut().find(|n|n.id=="route").unwrap();route.operation=Operator::BundleRoute{routes:BTreeMap::from([("base_color".into(),"base_color".into())])};assert!(lower_reachable_named(&graph,&p,"user:result",&live,&mut |_,_|Err("selected Generator".into())).is_err());
 }
 #[test]
 fn s163_projected_demand_preserves_named_roots_and_exact_projections(){
  use rw_material_system::material_ir::FieldProjection;
  use rw_material_system::material_graph::{CompositionNode,UNIFIED_SCHEMA};
  let id=format!("gi_{}","a".repeat(32));
  let unused=format!("gi_{}","b".repeat(32));
  let generator=|node:&str,instance:&str,projection|Node{id:node.into(),operation:Operator::ProjectedGenerator{instance_id:instance.into(),output_id:"packed".into(),projection}};
  let nodes=vec![generator("red",&id,FieldProjection::Red),generator("same",&id,FieldProjection::Red),generator("green",&id,FieldProjection::Green),generator("unused",&unused,FieldProjection::Blue)];
  let doc=projected_document("user:fixture","fixture",nodes.clone(),vec![],["red","same","green"]).unwrap();
  assert_eq!(doc.definitions[0].nodes.len(),3);assert_eq!(demand(&doc).len(),1);assert_eq!(demand(&doc)[&id],vec![("packed".into(),FieldKind::Scalar,Some(FieldProjection::Red)),("packed".into(),FieldKind::Scalar,Some(FieldProjection::Green))]);
  assert!(projected_document("user:fixture","fixture",nodes.clone(),vec![],["missing"]).is_err());
  let mut invalid=nodes;invalid.push(Node{id:"unused".into(),operation:Operator::Float{value:0.}});
  assert!(projected_document("user:fixture","fixture",invalid,vec![],["red"]).is_err());
  for operation in [Operator::LaneBlend{channel:Channel::BaseColor},Operator::LaneMultiply{channel:Channel::Roughness}]{
   let graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![CompositionNode{id:"private".into(),operation,locals:BTreeMap::new()}],edges:vec![]};
   assert!(graph.validate(&BTreeSet::new(),&BTreeSet::new(),&BTreeSet::new()).is_err());
  }
 }
 #[test]
 fn s163_named_rgb_blend_uses_the_same_valid_lane_in_inspector_and_owner_plan(){
  use rw_material_system::{material_graph::{CompositionNode,CompositionEdge,CompositionConversion,UNIFIED_SCHEMA,named_property_root},material_ir::{self,RootRoute,PlanValue}};
  let id=format!("gi_{}","a".repeat(32));let recipe_id="psl_3ujqt7wos4wxsriyjehipjuzb7ybw5yd3k7rpp7d34uibh6ytm6a";
  let raw=rw_texture_engine::builtin_recipe_source(recipe_id).unwrap();let revision=crate::procedural_texture_production::hash(raw.as_bytes())[7..].to_owned();
  let row=rw_material_system::material_definition::hydrate_row(&json!({"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}})).unwrap();
  let p=json!({"userMaterials":[row],"assignments":[],"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":[{"id":id,"name":"Hazard","definition":{"kind":"system","id":recipe_id,"revision":revision},"overrides":{},"seed":0,"tileSizeMm":[200,120],"width":64,"height":40}],"connections":[]}});
  let live=sources(&p).unwrap();let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("a",Operator::BundleMap{semantic:"coat_color".into()}),node("literal",Operator::Color{value:[0.8,0.6,0.4]}),node("b",Operator::BundleMap{semantic:"coat_color".into()}),node("mask",Operator::MaskValue{value:0.25}),node("blend",Operator::Blend)],edges:vec![CompositionEdge{from:Endpoint::new(&format!("generator/{id}"),"raw:F.color3:baseColor"),to:Endpoint::new("operator/a","value"),conversion:Some(CompositionConversion{policy:"fieldSample@1".into(),channel:None})},edge("operator/literal","value","operator/b","value"),edge("operator/a","material","operator/blend","base"),edge("operator/b","material","operator/blend","top"),edge("operator/mask","value","operator/blend","mask"),edge("operator/blend","material","material/user:result","bundle")]};
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).unwrap();
  let sample=|_:&GeneratorInstance,c:SampleRequest<'_>|->Result<CompositionSample,String>{let SampleRequest::Raw{output,kind,..}=c else{return Err("unexpected binding".into())};assert_eq!(output,"baseColor");assert_eq!(kind,FieldKind::Color);Ok((kind,Operator::Color{value:[0.2,0.4,0.6]},None))};
  let read=graph_surface_readback(&graph,&p,"user:result",&live,&mut |i,c|sample(i,c)).unwrap();assert!(read.demand().is_empty());
  let receipt=graph_surface_inspection(read,&BTreeMap::new(),None).unwrap();let row=receipt["surface"]["effective"].as_array().unwrap().iter().find(|r|r["semantic"]=="coat_color").unwrap();assert_eq!(row["rate"],"U");assert_eq!(row["provenance"],"BUNDLE");
  let (doc,_,named)=lower_reachable_named(&graph,&p,"user:result",&live,&mut |i,c|sample(i,c)).unwrap();assert!(demand(&doc).is_empty());assert!(doc.definitions[0].nodes.iter().any(|n|matches!(&n.operation,Operator::LaneBlend{channel:Channel::BaseColor})));
  let plan=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();let root=named_property_root("coat_color");assert_eq!(material_ir::root_route(&plan,&root).unwrap(),RootRoute::Uniform);let result=&plan.nodes()[plan.roots()[&root]];let PlanValue::Constant(Constant::Color(rgb))=result.value() else{panic!("expected RGB")};for (a,b) in rgb.iter().zip([0.35,0.45,0.55]){assert!((*a-b).abs()<1e-6);}
  assert_eq!(row["source"]["irIdentity"],json!(result.identity()));
 }
 #[test]
 fn s164_deferred_physical_blend_selection_and_partial_readback(){
  use rw_material_system::material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA};
  let mut p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{"coat_ior":1.33},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let uniform=|ior:f64,depth:f64,color:[f64;3],direction:[f64;3]|Operator::BundleUniform{properties:BTreeMap::from([("coat_ior".into(),json!(ior)),("transmission_depth".into(),json!(depth)),("emission_color".into(),json!(color)),("geometry_coat_normal".into(),json!({"frame":"explicit-world-direction","value":direction}))])};
  let a=uniform(1.4,100.,[4.,2.,1.],[0.,0.,1.]);let b=uniform(1.8,300.,[8.,6.,3.],[0.,0.,-1.]);
  let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("a",a),node("b",b),node("mask",Operator::MaskValue{value:0.5}),node("blend",Operator::Blend)],edges:vec![edge("operator/a","material","operator/blend","base"),edge("operator/b","material","operator/blend","top"),edge("operator/mask","value","operator/blend","mask"),edge("operator/blend","material","material/user:result","bundle")]};
  let live=SceneGeneratorSources::default();
  let lower=|g:&UnifiedGraph,p:&Value|lower_reachable_semantic(g,p,"user:result",&live,&mut |_,_|Err("unexpected binding".into()));
  let read=|g:&UnifiedGraph,p:&Value|graph_surface_inspection(graph_surface_readback(g,p,"user:result",&live,&mut |_,_|Err("unexpected binding".into())).unwrap(),&BTreeMap::new(),None).unwrap();
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();
  assert!(lower(&graph,&p).is_err());
  let r=read(&graph,&p);assert_eq!(r["graphScope"],"PARTIAL_READOUT");assert_eq!(r["unresolvedGraphProperties"],json!(["coat_ior","geometry_coat_normal"]));assert!(r["surface"].get("effectiveIdentity").is_none());
  let rows=r["surface"]["effective"].as_array().unwrap();let value=|key:&str|rows.iter().find(|row|row["semantic"]==key).unwrap()["source"].clone();
  assert_eq!(value("coat_ior")["kind"],"graphValueUnavailable");assert_eq!(value("transmission_depth")["value"],json!(200.));assert_eq!(value("emission_color")["value"],json!([6.,4.,2.]));
  // Per-property OFF must select before evaluating the failed physical expressions.
  p["userMaterials"][0]["surface"]["groupModes"]=json!({"property:coat_ior":"OFF","property:geometry_coat_normal":"OFF"});
  let (_,profile)=lower(&graph,&p).unwrap();assert_eq!(profile.unwrap()["properties"]["transmission_depth"],json!(200.));assert_eq!(read(&graph,&p)["graphScope"],"UNIFORM_READOUT");
  p["userMaterials"][0]["surface"]["groupModes"]=json!({});
  // OFF masks both the unqualified IOR blend and the degenerate coat frame.
  p["userMaterials"][0]["surface"]["groupModes"]["Coat"]=json!("OFF");let (_,profile)=lower(&graph,&p).unwrap();assert_eq!(profile.unwrap()["properties"]["transmission_depth"],json!(200.));assert_eq!(read(&graph,&p)["graphScope"],"UNIFORM_READOUT");
  p["userMaterials"][0]["surface"]["groupModes"]=json!({});
  // A Route retains only the selected typed expressions; IOR does not leak.
  graph.nodes.push(node("route",Operator::BundleRoute{routes:BTreeMap::from([("transmission_depth".into(),"transmission_depth".into()),("emission_color".into(),"emission_color".into())])}));
  graph.edges.pop();graph.edges.extend([edge("operator/blend","material","operator/route","material"),edge("operator/route","material","material/user:result","bundle")]);
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();let (_,profile)=lower(&graph,&p).unwrap();let profile=profile.unwrap();assert_eq!(profile["properties"]["coat_ior"],json!(1.33));assert_eq!(profile["properties"]["emission_color"],json!([6.,4.,2.]));assert_eq!(read(&graph,&p)["graphScope"],"UNIFORM_READOUT");
  // Override an invalid expression before execution, keeping the other values.
  graph.nodes.extend([node("replacement",Operator::BundleUniform{properties:BTreeMap::from([("coat_ior".into(),json!(1.6)),("geometry_coat_normal".into(),json!({"frame":"explicit-world-direction","value":[0,1,0]}))])}),node("override",Operator::BundleOverride)]);
  graph.edges.truncate(3);graph.edges.extend([edge("operator/blend","material","operator/override","base"),edge("operator/replacement","material","operator/override","detail"),edge("operator/override","material","material/user:result","bundle")]);
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();let (_,profile)=lower(&graph,&p).unwrap();assert_eq!(profile.unwrap()["properties"]["coat_ior"],json!(1.6));assert_eq!(read(&graph,&p)["graphScope"],"UNIFORM_READOUT");
 }
 #[test]
 fn s164_filtered_uniform_map_never_demands_unselected_field(){
  use rw_material_system::material_graph::{CompositionNode,CompositionEdge,CompositionConversion,UNIFIED_SCHEMA};
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let id=format!("gi_{}","a".repeat(32));let generator=format!("generator/{id}");
  let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("map",Operator::BundleMap{semantic:"transmission_color".into()}),node("constant",Operator::BundleUniform{properties:BTreeMap::from([("transmission_depth".into(),json!(125.))])}),node("merge",Operator::BundleCombine),node("filter",Operator::BundleFilter{keys:vec!["transmission_depth".into()],allow:true})],edges:vec![CompositionEdge{from:Endpoint::new(&generator,"raw:F.color3:baseColor"),to:Endpoint::new("operator/map","value"),conversion:Some(CompositionConversion{policy:"fieldSample@1".into(),channel:None})},edge("operator/map","material","operator/merge","a"),edge("operator/constant","material","operator/merge","b"),edge("operator/merge","material","operator/filter","material"),edge("operator/filter","material","material/user:result","bundle")]};
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).unwrap();
  let live=SceneGeneratorSources::default();let lower=|g:&UnifiedGraph|lower_reachable_semantic(g,&p,"user:result",&live,&mut |_,_|Err("unexpected binding".into()));
  let (doc,profile)=lower(&graph).unwrap();assert!(demand(&doc).is_empty());assert_eq!(profile.unwrap()["properties"]["transmission_depth"],json!(125.));
  let r=graph_surface_readback(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected binding".into())).unwrap();assert!(r.demand().is_empty());assert!(!r.links.contains_key("transmission_color"));
  graph.edges.pop();graph.edges.push(edge("operator/merge","material","material/user:result","bundle"));assert!(lower(&graph).is_err());
  let r=graph_surface_inspection(graph_surface_readback(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected binding".into())).unwrap(),&BTreeMap::new(),None).unwrap();assert_eq!(r["unresolvedGraphProperties"],json!(["transmission_color"]));assert_eq!(r["graphScope"],"PARTIAL_READOUT");
 }
 #[test]
 fn s164_equal_wide_uniform_survives_spatial_mask_without_narrowing(){
  use rw_material_system::material_graph::{CompositionNode,CompositionEdge,CompositionConversion,UNIFIED_SCHEMA};
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let uniform=|color:[f64;3],weight:f64|Operator::BundleUniform{properties:BTreeMap::from([("emission_color".into(),json!(color)),("specular_weight".into(),json!(weight))])};
  let id=format!("gi_{}","a".repeat(32));let generator=format!("generator/{id}");
  let graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("low",uniform([4.,2.,1.],1.5)),node("high",uniform([8.,6.,3.],2.5)),node("equal",uniform([6.,4.,2.],2.)),node("inner",Operator::Blend),node("outer",Operator::Blend)],edges:vec![edge("operator/low","material","operator/inner","base"),edge("operator/high","material","operator/inner","top"),edge("operator/inner","material","operator/outer","base"),edge("operator/equal","material","operator/outer","top"),CompositionEdge{from:Endpoint::new(&generator,"raw:F.mask:mask"),to:Endpoint::new("operator/outer","mask"),conversion:Some(CompositionConversion{policy:"fieldSample@1".into(),channel:None})},edge("operator/outer","material","material/user:result","bundle")]};
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).unwrap();let live=SceneGeneratorSources::default();
  let (doc,profile)=lower_reachable_semantic(&graph,&p,"user:result",&live,&mut |_,_|Err("unused mask".into())).unwrap();assert!(demand(&doc).is_empty());let profile=profile.unwrap();assert_eq!(profile["properties"]["emission_color"],json!([6.,4.,2.]));assert_eq!(profile["properties"]["specular_weight"],json!(2.));
  let r=graph_surface_readback(&graph,&p,"user:result",&live,&mut |_,_|Err("unused mask".into())).unwrap();assert!(r.demand().is_empty());let r=graph_surface_inspection(r,&BTreeMap::new(),None).unwrap();assert_eq!(r["graphScope"],"UNIFORM_READOUT");
 }
 #[test]
 fn s164_source_classification_memo_is_exact_and_transaction_local(){
  use rw_material_system::material_ir::FieldProjection;
  let id=format!("gi_{}","a".repeat(32));let recipe_id="psl_3ujqt7wos4wxsriyjehipjuzb7ybw5yd3k7rpp7d34uibh6ytm6a";
  let raw=rw_texture_engine::builtin_recipe_source(recipe_id).unwrap();let revision=crate::procedural_texture_production::hash(raw.as_bytes())[7..].to_owned();
  let i:GeneratorInstance=serde_json::from_value(json!({"id":id,"name":"fixture","definition":{"kind":"system","id":recipe_id,"revision":revision},"overrides":{},"seed":0,"tileSizeMm":[200,120],"width":64,"height":40})).unwrap();
  let count=std::cell::Cell::new(0);let mut classify=|_:&GeneratorInstance,request:SampleRequest<'_>|{count.set(count.get()+1);match request{SampleRequest::Raw{output:"fail",..}=>Err("unavailable".into()),SampleRequest::Raw{kind,..}=>Ok((kind,Operator::Float{value:0.25},None)),_=>Err("unexpected binding".into())}};
  let mut memo=SampleMemo::default();for projection in [FieldProjection::Red,FieldProjection::Red,FieldProjection::Green]{memo.classify(&mut classify,&i,SampleRequest::Raw{output:"packed",kind:FieldKind::Scalar,projection:Some(projection)}).unwrap();}assert_eq!(count.get(),2);
  for _ in 0..2{assert!(memo.classify(&mut classify,&i,SampleRequest::Raw{output:"fail",kind:FieldKind::Scalar,projection:None}).is_err());}assert_eq!(count.get(),4);
  SampleMemo::default().classify(&mut classify,&i,SampleRequest::Raw{output:"packed",kind:FieldKind::Scalar,projection:Some(FieldProjection::Red)}).unwrap();assert_eq!(count.get(),5);
 }
 #[test]
 fn s158_uniform_bundle_host_blend_and_native_readback(){
  use rw_material_system::material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA};
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let a=Operator::BundleUniform{properties:BTreeMap::from([("transmission_depth".into(),json!(100)),("base_metalness".into(),json!(0.0)),("emission_color".into(),json!([4,2,1]))])};
  let b=Operator::BundleUniform{properties:BTreeMap::from([("transmission_depth".into(),json!(300)),("base_metalness".into(),json!(1.0))])};
  let graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("a",a),node("b",b),node("mask",Operator::MaskValue{value:0.25}),node("invert",Operator::Invert),node("blend",Operator::Blend)],edges:vec![edge("operator/a","material","operator/blend","base"),edge("operator/b","material","operator/blend","top"),edge("operator/mask","value","operator/invert","a"),edge("operator/invert","mask","operator/blend","mask"),edge("operator/blend","material","material/user:result","bundle")]};
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();
  let live=SceneGeneratorSources::default();let (_,profile)=lower_reachable_semantic(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected binding".into())).unwrap();let profile=profile.unwrap();assert_eq!(profile["properties"]["transmission_depth"].as_f64(),Some(250.));assert_eq!(profile["properties"]["emission_color"],json!([4.0,2.0,1.0]));
  let r=graph_surface_readback(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected binding".into())).unwrap();let result=graph_surface_inspection(r,&BTreeMap::new(),None).unwrap();let rows=result["surface"]["effective"].as_array().unwrap();let value=|key:&str|rows.iter().find(|r|r["semantic"]==key).unwrap()["source"]["value"].clone();assert_eq!(value("base_metalness").as_f64(),Some(0.75));assert_eq!(value("transmission_depth").as_f64(),Some(250.));
 }
 #[test]
 fn d27_computed_uniform_property_uses_generic_root(){
  use rw_material_system::material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA};
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("a",Operator::Float{value:0.5}),node("b",Operator::Float{value:0.5}),node("multiply",Operator::ScalarMultiply),node("map",Operator::BundleMap{semantic:"geometry_opacity".into()})],edges:vec![edge("operator/a","value","operator/multiply","a"),edge("operator/b","value","operator/multiply","b"),edge("operator/multiply","value","operator/map","value"),edge("operator/map","material","material/user:result","bundle")]};
  let (_,profile)=lower_reachable_semantic(&graph,&p,"user:result",&SceneGeneratorSources::default(),&mut |_,_|Err("unexpected binding".into())).unwrap();assert_eq!(profile.unwrap()["properties"]["geometry_opacity"],json!(0.25));
 }
 #[test]
 fn d27_uniform_advanced_property_transport_and_off(){
  use rw_material_system::material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA};
  let mut p=json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]});
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("v",Operator::Float{value:1.0}),node("map",Operator::BundleMap{semantic:"transmission_weight".into()})],edges:vec![edge("operator/v","value","operator/map","value"),edge("operator/map","material","material/user:result","bundle")]};
  let lower=|p:&Value|lower_reachable_semantic(&graph,p,"user:result",&SceneGeneratorSources::default(),&mut |_,_|Err("unexpected binding".into()));
  let (_,profile)=lower(&rw_material_system::material_definition::hydrate_appearance(&p).unwrap()).unwrap();assert_eq!(profile.unwrap()["properties"]["transmission_weight"],json!(1.0));
  p["userMaterials"][0]["surface"]["groupModes"]["Transmission"]=json!("OFF");let (_,profile)=lower(&rw_material_system::material_definition::hydrate_appearance(&p).unwrap()).unwrap();assert_eq!(profile.unwrap()["properties"]["transmission_weight"],json!(0.0));
 }
 #[test]
 fn d27_named_spatial_bundle_roots_readback_selection_and_owner_plan(){
  use rw_material_system::{generator_sources::GeneratorAddressMode,material_graph::{CompositionNode,CompositionEdge,CompositionConversion,UNIFIED_SCHEMA,named_property_root},material_ir::{self,RootRoute},property_pipeline::{self,PreparedSource}};
  let id=format!("gi_{}","a".repeat(32));let recipe_id="psl_3ujqt7wos4wxsriyjehipjuzb7ybw5yd3k7rpp7d34uibh6ytm6a";
  let raw=rw_texture_engine::builtin_recipe_source(recipe_id).unwrap();let revision=crate::procedural_texture_production::hash(raw.as_bytes())[7..].to_owned();
  let row=rw_material_system::material_definition::hydrate_row(&json!({"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{"specular_roughness":0.7},"groupModes":{"Fuzz":"OFF"}}})).unwrap();
  let p=json!({"userMaterials":[row],"assignments":[],"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":[{"id":id,"name":"Hazard","definition":{"kind":"system","id":recipe_id,"revision":revision},"overrides":{},"seed":0,"tileSizeMm":[200,120],"width":64,"height":40}],"connections":[]}});
  let live=sources(&p).unwrap();let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let generator=format!("generator/{id}");let sampled=|output:&str,to:&str|CompositionEdge{from:Endpoint::new(&generator,output),to:Endpoint::new(to,"value"),conversion:Some(CompositionConversion{policy:"fieldSample@1".into(),channel:None})};
  let graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("weight",Operator::BundleMap{semantic:"base_weight".into()}),node("split",Operator::BundleSplit{keys:vec!["base_weight".into()]}),node("opacity",Operator::BundleMap{semantic:"geometry_opacity".into()}),node("literal",Operator::Float{value:0.25}),node("top",Operator::BundleMap{semantic:"geometry_opacity".into()}),node("mask",Operator::MaskValue{value:0.5}),node("blend",Operator::Blend),node("fuzz",Operator::BundleMap{semantic:"fuzz_color".into()}),node("combine",Operator::BundleCombine),node("filter",Operator::BundleFilter{keys:vec!["geometry_opacity".into(),"fuzz_color".into()],allow:true})],edges:vec![sampled("raw:F.float:roughness","operator/weight"),edge("operator/weight","material","operator/split","material"),edge("operator/split","base_weight","operator/opacity","value"),edge("operator/literal","value","operator/top","value"),edge("operator/opacity","material","operator/blend","base"),edge("operator/top","material","operator/blend","top"),edge("operator/mask","value","operator/blend","mask"),sampled("raw:F.color3:baseColor","operator/fuzz"),edge("operator/blend","material","operator/combine","a"),edge("operator/fuzz","material","operator/combine","b"),edge("operator/combine","material","operator/filter","material"),edge("operator/filter","material","material/user:result","bundle")]};
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).unwrap();
  let sample=|i:&GeneratorInstance,c:SampleRequest<'_>|->Result<CompositionSample,String>{let SampleRequest::Raw{output,kind,..}=c else{return Err("unexpected direct binding".into())};assert_eq!(output,"roughness","OFF must not demand the fuzz source");Ok((kind,Operator::Metric{repeat_mm:i.tile_size_mm,rotation_deg:0.,offset_u:0.,offset_v:0.,address:GeneratorAddressMode::Clamp},None))};
  let read=||graph_surface_readback(&graph,&p,"user:result",&live,&mut |i,c|sample(i,c)).unwrap();
  let r=read();assert_eq!(r.links["geometry_opacity"],"BUNDLE");assert_eq!(r.links["fuzz_color"],"BUNDLE");assert!(!r.roots.contains_key("fuzz_color"));assert_eq!(r.demand()[&id],vec![("roughness".into(),FieldKind::Scalar,None)]);
  let partial=graph_surface_inspection(r,&BTreeMap::new(),Some("FIXTURE_OFFLINE".into())).unwrap();assert_eq!(partial["unresolvedGraphProperties"],json!(["geometry_opacity"]));assert!(partial["surface"].get("effectiveIdentity").is_none());
  let q=rw_texture_engine::BuiltinPreviewRequest{recipe_id:recipe_id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[200.,120.],width:64,height:40,output:"roughness".into()};let plan=rw_texture_engine::prepare_builtin_material_outputs(&q,&["roughness".into()]).unwrap();let fields=rw_texture_engine::evaluate_admitted_fields(&plan,128*1024*1024,||false).unwrap();
  let admitted=BTreeMap::from([(id.clone(),Source{requested:fields.resolved_recipe_ref().clone(),expected_generation:fields.identity().generation_sha256.clone(),fields:&fields})]);
  let receipt=graph_surface_inspection(read(),&admitted,None).unwrap();assert_eq!(receipt["graphScope"],"TYPED_READOUT");
  let rows=receipt["surface"]["effective"].as_array().unwrap();let opacity=rows.iter().find(|r|r["semantic"]=="geometry_opacity").unwrap();assert_eq!(opacity["rate"],"D");assert_eq!(opacity["provenance"],"BUNDLE");assert_eq!(rows.iter().find(|r|r["semantic"]=="fuzz_color").unwrap()["provenance"],"MASKED");
  let (doc,profile,named)=lower_reachable_named(&graph,&p,"user:result",&live,&mut |i,c|sample(i,c)).unwrap();assert_eq!(named.keys().map(String::as_str).collect::<Vec<_>>(),vec!["geometry_opacity"]);
  let ir=doc.plan_instance_with_roots("user:result",&named,&admitted,||false).unwrap();let root=named_property_root("geometry_opacity");assert_eq!(material_ir::root_route(&ir,&root).unwrap(),RootRoute::Dynamic);assert_eq!(opacity["source"]["identity"],json!(ir.nodes()[ir.roots()[&root]].identity()));
  let prepared=property_pipeline::prepare_surface(&profile.unwrap(),&ir,&BTreeMap::from([("geometry_opacity".into(),root)])).unwrap();assert!(matches!(&prepared.get("geometry_opacity").unwrap().source,PreparedSource::Dynamic{..}));
  // Direct input wins over a spatial Bundle; OFF keeps its authored link but
  // never requests the masked Generator. Both readback and production use it.
  let mut direct=graph.clone();direct.edges.push(edge("operator/literal","value","material/user:result","property:geometry_opacity"));
  direct.edges.push(CompositionEdge{from:Endpoint::new(&generator,"raw:F.color3:baseColor"),to:Endpoint::new("material/user:result","property:fuzz_color"),conversion:Some(CompositionConversion{policy:"fieldSample@1".into(),channel:None})});
  direct.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).unwrap();
  let r=graph_surface_readback(&direct,&p,"user:result",&live,&mut |_,_|Err("discarded Generator".into())).unwrap();assert_eq!(r.links["geometry_opacity"],"DIRECT");assert_eq!(r.links["fuzz_color"],"DIRECT");assert!(!r.roots.contains_key("fuzz_color"));assert!(r.demand().is_empty());
  let receipt=graph_surface_inspection(r,&BTreeMap::new(),None).unwrap();let rows=receipt["surface"]["effective"].as_array().unwrap();let opacity=rows.iter().find(|r|r["semantic"]=="geometry_opacity").unwrap();assert_eq!(opacity["rate"],"U");assert_eq!(opacity["provenance"],"DIRECT");assert_eq!(rows.iter().find(|r|r["semantic"]=="fuzz_color").unwrap()["provenance"],"MASKED");
  let (doc,profile,named)=lower_reachable_named(&direct,&p,"user:result",&live,&mut |_,_|Err("discarded Generator".into())).unwrap();assert_eq!(named.keys().map(String::as_str).collect::<Vec<_>>(),vec!["geometry_opacity"]);let ir=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();let prepared=property_pipeline::prepare_surface(&profile.unwrap(),&ir,&BTreeMap::from([("geometry_opacity".into(),named_property_root("geometry_opacity"))])).unwrap();assert_eq!(prepared.get("geometry_opacity").unwrap().source,PreparedSource::Uniform([0.25,0.,0.,0.]));
  let mut dynamic=direct.clone();let e=dynamic.edges.iter_mut().find(|e|e.to.port=="property:geometry_opacity").unwrap();e.from=Endpoint::new(&generator,"raw:F.float:roughness");e.conversion=Some(CompositionConversion{policy:"fieldSample@1".into(),channel:None});
  dynamic.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).unwrap();let r=graph_surface_readback(&dynamic,&p,"user:result",&live,&mut |i,c|sample(i,c)).unwrap();let receipt=graph_surface_inspection(r,&admitted,None).unwrap();let rows=receipt["surface"]["effective"].as_array().unwrap();let opacity=rows.iter().find(|r|r["semantic"]=="geometry_opacity").unwrap();assert_eq!(opacity["rate"],"D");assert_eq!(opacity["provenance"],"DIRECT");
  let (doc,_,named)=lower_reachable_named(&dynamic,&p,"user:result",&live,&mut |i,c|sample(i,c)).unwrap();let ir=doc.plan_instance_with_roots("user:result",&named,&admitted,||false).unwrap();let root=named_property_root("geometry_opacity");assert_eq!(material_ir::root_route(&ir,&root).unwrap(),RootRoute::Dynamic);assert_eq!(opacity["source"]["identity"],json!(ir.nodes()[ir.roots()[&root]].identity()));
  // Route the exact same spatial source into a core compatibility lane and a
  // named canonical root. No extra Generator output is demanded.
  let routed=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("weight",Operator::BundleMap{semantic:"base_weight".into()}),node("route",Operator::BundleRoute{routes:BTreeMap::from([("coat_weight".into(),"base_weight".into()),("subsurface_weight".into(),"base_weight".into())])})],edges:vec![sampled("raw:F.float:roughness","operator/weight"),edge("operator/weight","material","operator/route","material"),edge("operator/route","material","material/user:result","bundle")]};
  routed.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).unwrap();
  let r=graph_surface_readback(&routed,&p,"user:result",&live,&mut |i,c|sample(i,c)).unwrap();assert_eq!(r.demand()[&id],vec![("roughness".into(),FieldKind::Scalar,None)]);let receipt=graph_surface_inspection(r,&admitted,None).unwrap();let rows=receipt["surface"]["effective"].as_array().unwrap();let coat=rows.iter().find(|r|r["semantic"]=="coat_weight").unwrap();let sss=rows.iter().find(|r|r["semantic"]=="subsurface_weight").unwrap();assert_eq!(coat["source"]["identity"],sss["source"]["identity"]);assert_eq!(coat["rate"],sss["rate"]);assert_ne!(coat["rate"],"U");
  let (doc,_,named)=lower_reachable_named(&routed,&p,"user:result",&live,&mut |i,c|sample(i,c)).unwrap();assert_eq!(demand(&doc)[&id],vec![("roughness".into(),FieldKind::Scalar,None)]);let ir=doc.plan_instance_with_roots("user:result",&named,&admitted,||false).unwrap();let root=named_property_root("subsurface_weight");assert_eq!(sss["source"]["identity"],json!(ir.nodes()[ir.roots()[&root]].identity()));
  // An override wins without even resolving the replaced Generator.
  let mut over=graph.clone();over.nodes.iter_mut().find(|n|n.id=="blend").unwrap().operation=Operator::BundleOverride;over.edges.retain(|e|!(e.to.node=="operator/blend"&&e.to.port=="mask"));over.edges.iter_mut().find(|e|e.to.node=="operator/blend"&&e.to.port=="top").unwrap().to.port="detail".into();
  let (_,profile,named)=lower_reachable_named(&over,&p,"user:result",&live,&mut |_,_|Err("discarded source".into())).unwrap();assert!(named.is_empty());assert_eq!(profile.unwrap()["properties"]["geometry_opacity"],json!(0.25));
  over.nodes.iter_mut().find(|n|n.id=="blend").unwrap().operation=Operator::BundleCombine;for e in &mut over.edges{if e.to.node=="operator/blend"{e.to.port=if e.to.port=="base"{"a"}else{"b"}.into();}}
  assert!(lower_reachable_named(&over,&p,"user:result",&live,&mut |_,_|Err("discarded source".into())).err().unwrap().contains("SMART_BUNDLE_CONFLICT"));
 }
 #[test]
 fn pcs_material_constant_source_admission_and_shared_lowering(){
  use rw_material_system::{generator_sources::GeneratorAddressMode,material_ir::{generator_material_constant,ExecutionClass,PlanValue}};
  use rw_texture_engine::{parse_recipe,parse_instance,prepare};
  let graph_id=format!("graph_{}","a".repeat(32));let id=format!("gi_{}","b".repeat(32));
  let mut nodes=vec![json!({"id":"color","op":"field.constant.color3@1","inputs":{"value":{"value":[0.18,0.4,0.7]}}}),json!({"id":"scalar","op":"field.constant.float@1","inputs":{"value":{"value":0.35}}}),json!({"id":"normal","op":"normal.flat@1","inputs":{}}),json!({"id":"mask","op":"mask.constant@1","inputs":{"value":{"value":0.5}}})];
  nodes.push(json!({"id":"rgba","op":"field.constant.color4@1","inputs":{"value":{"value":[0.2,0.4,0.6,0.5]}}}));
  nodes.push(json!({"id":"packed","op":"field.constant.vec3@1","inputs":{"value":{"value":[0.2,0.4,0.6]}}}));
  nodes.push(json!({"id":"uv","op":"coord.uv@1","inputs":{}}));nodes.push(json!({"id":"gradient","op":"pattern.gradient@1","inputs":{"uv":{"node":"uv","port":"out"},"mode":{"value":"linear"},"axis":{"value":"u"}}}));
  nodes.push(json!({"id":"packedSpatial","op":"channel.packData@1","inputs":{"r":{"node":"gradient","port":"out"},"g":{"node":"scalar","port":"out"},"b":{"node":"scalar","port":"out"}}}));
  nodes.push(json!({"id":"rgbaSpatial","op":"channel.withAlpha@1","inputs":{"rgb":{"node":"color","port":"out"},"alpha":{"node":"gradient","port":"out"}}}));
  nodes.push(json!({"id":"normalized","op":"filter.normalize@1","inputs":{"source":{"node":"gradient","port":"out"}}}));
  let specs=[("base","baseColor","srgb8.rgb","color"),("rough","roughness","data8.r","scalar"),("metal","metalness","data8.r","scalar"),("coat","coat","data8.r","scalar"),("emit","emissionColor","srgb8.rgb","color"),("normal","normalTS","normal8.rgb","normal"),("mask","mask","data8.r","mask"),("vary","data","data16.r","normalized"),("rgba","colorAlpha","srgb8.rgba","rgba"),("packed","packedData","data8.rgb","packed"),("packedSpatial","packedData","data8.rgb","packedSpatial"),("rgbaSpatial","colorAlpha","srgb8.rgba","rgbaSpatial")];
  let outputs=specs.iter().map(|(id,semantic,encoding,node)|json!({"id":id,"semantic":semantic,"encoding":encoding,"source":{"node":node,"port":"out"}})).collect::<Vec<_>>();
  let raw=json!({"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":graph_id,"tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":nodes,"outputs":outputs}).to_string();
  let pin=json!({"scope":"SELF","resourceUid":"ump_constant_fixture","acceptedRevision":1});
  let instance=parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":0,"tileSizeMm":[100,100],"bake":{"width":64,"height":64,"outputs":specs.iter().map(|s|s.0).collect::<Vec<_>>(),"profile":"rw.pt.cpu.preview/1"}}).to_string()).unwrap();
  let plan=prepare(&parse_recipe(&raw).unwrap(),&instance,&serde_json::from_value(pin).unwrap()).unwrap();
  for output in ["base","emit"]{assert_eq!(generator_material_constant(&plan,output),Some(Constant::Color([0.18,0.4,0.7])));}
  for output in ["rough","metal","coat"]{assert_eq!(generator_material_constant(&plan,output),Some(Constant::Float(0.35)));}
  assert_eq!(generator_material_constant(&plan,"normal"),Some(Constant::Normal([0.,0.,1.])));assert_eq!(generator_material_constant(&plan,"mask"),Some(Constant::Mask(0.5)));assert_eq!(generator_material_constant(&plan,"vary"),None);
  let mapping=Operator::Metric{repeat_mm:[100.,100.],rotation_deg:0.,offset_u:0.,offset_v:0.,address:GeneratorAddressMode::Clamp};
  let classify=|output:&str,kind|crate::live_generator_runtime::classify_composition_source(&plan,output,kind,mapping.clone()).map(|(k,o)|(k,o,None));
  assert_eq!(classify("vary",FieldKind::Scalar).unwrap().1,mapping);
  let bad=Operator::Metric{repeat_mm:[0.,100.],rotation_deg:0.,offset_u:0.,offset_v:0.,address:GeneratorAddressMode::Clamp};
  assert!(crate::live_generator_runtime::classify_composition_source(&plan,"rough",FieldKind::Scalar,bad).is_err());
  let revision=crate::procedural_texture_production::hash(raw.as_bytes())[7..].to_owned();
  let project=json!({"userMaterials":[{"id":"user:result","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}],"assignments":[],"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":[{"id":id,"name":"Uniform fixture","definition":{"kind":"project","id":graph_id,"revision":revision},"overrides":{},"seed":0,"tileSizeMm":[100,100],"width":64,"height":64}],"connections":[{"instanceId":id,"outputId":"rough","materialId":"user:result","input":"specular_roughness","channels":"r"}]},"materialComposition":{"schema":"rw.scene.materialComposition/4","controls":{"parameters":[],"nodes":[],"slots":[]},"nodes":[],"edges":[{"from":{"node":format!("generator/{id}"),"port":"raw:F.color3:base"},"to":{"node":"material/user:result","port":"base_color"},"conversion":{"policy":"fieldSample@1"}}]}});
  let graph=validate(&project).unwrap().unwrap();let live=sources(&project).unwrap();
  // Test adapter uses exact admitted fixture Plan; no live Pilot calls or GPU.
  let doc=lower_reachable(&graph,&project,"user:result",&live,&mut |_,request|match request{SampleRequest::Raw{output,kind,..}=>classify(output,kind),SampleRequest::Binding(c)=>classify(&c.output_id,FieldKind::Scalar)}).unwrap();
  assert!(demand(&doc).is_empty());
  let ir=doc.plan_instance("user:result",&BTreeMap::new(),||false).unwrap();
  for (slot,expected) in [("base_color",Constant::Color([0.18,0.4,0.7])),("specular_roughness",Constant::Float(0.35))]{let n=&ir.nodes()[ir.roots()[slot]];assert_eq!(n.class(),ExecutionClass::Uniform);assert!(matches!(n.value(),PlanValue::Constant(c) if *c==expected));}
  let root=std::env::temp_dir().join(format!("rw-ump-constant-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let compiler=crate::material_published_preview::open(&root).unwrap();
  let batch=compiler.compile_authored_materials(&doc,&[Some("user:result")],&BTreeMap::new(),crate::material_workspace_compiled::runtime_profile().unwrap(),128*1024*1024,crate::material_workspace_compiled::BUDGET,||false).unwrap();
  assert!(batch.packet().is_none());assert_eq!(batch.uniforms()[0][0],Some(Constant::Color([0.18,0.4,0.7])));assert_eq!(batch.uniforms()[0][2],Some(Constant::Float(0.35)));
  // Same Plan -> ordinary direct bindings, not a Preview-only optimization.
  use crate::material_workspace_compiled::{NativeSceneBuilder,merge_scene_packets,scene_packet_counts,settings_for_profile,runtime_profile};
  use rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial;
  use rw_texture_compiler::MaterialLane;
  let gi=&live.instances[0];
  let binding=|output:&str,input:&str,channels:&str|GeneratorConnection{instance_id:gi.id.clone(),output_id:output.into(),material_id:"user:result".into(),input:input.into(),channels:channels.into()};
  let properties=[("base","base_color","rgb",Constant::Color([0.18,0.4,0.7])),("metal","base_metalness","r",Constant::Float(0.35)),("rough","specular_roughness","r",Constant::Float(0.35)),("coat","coat_weight","r",Constant::Float(0.35)),("emit","emission_color","rgb",Constant::Color([0.18,0.4,0.7]))];
  let classify_direct=|c:&GeneratorConnection|crate::live_generator_runtime::direct_binding_constant(&plan,gi,c);
  let owners=[Some("user:result")];
  let mut uniform=NativeSceneBuilder::new(&owners).unwrap();
  for (output,input,channels,expected) in properties{let c=binding(output,input,channels);let value=classify_direct(&c).unwrap().unwrap();assert_eq!(value,expected);uniform.bind_uniform(&c,value).unwrap();assert!(uniform.bind_uniform(&c,value).is_err());}
  assert_eq!(classify_direct(&binding("rgba","base_color","rgb")).unwrap(),Some(Constant::Color([0.2,0.4,0.6])));
  for (channel,value) in [("r",0.2),("g",0.4),("b",0.6)]{assert_eq!(classify_direct(&binding("packed","base_metalness",channel)).unwrap(),Some(Constant::Float(value)));}
  let composed=|c:&GeneratorConnection|{let (semantic,encoding,_)=plan.selected_output(&c.output_id).unwrap();crate::live_generator_runtime::classify_composition_binding(&plan,gi,c,semantic,encoding,"clamp")};
  assert_eq!(composed(&binding("rgba","base_color","rgb")).unwrap(),(FieldKind::Color,Operator::Color{value:[0.2,0.4,0.6]},None));
  for (channel,value) in [("r",0.2),("g",0.4),("b",0.6)]{assert_eq!(composed(&binding("packed","base_metalness",channel)).unwrap(),(FieldKind::Scalar,Operator::Float{value},None));}
  use rw_material_system::material_ir::FieldProjection;
  assert!(composed(&binding("rgba","base_metalness","r")).is_err());
  // Raw caller supplies explicit UV-origin mapping; direct Generator instance
  // defaults to Centered. Verify both rather than changing the mapping policy.
  let centered=Operator::Metric{repeat_mm:[100.,100.],rotation_deg:0.,offset_u:0.5,offset_v:0.5,address:GeneratorAddressMode::Clamp};
  assert_eq!(composed(&binding("rgbaSpatial","base_color","rgb")).unwrap(),(FieldKind::Color,centered.clone(),Some(FieldProjection::Rgb)));
  let mut corner=gi.clone();corner.mapping_origin=rw_material_system::generator_sources::GeneratorMappingOrigin::UvOrigin;
  let edge=binding("rgbaSpatial","base_color","rgb");let (semantic,encoding,_)=plan.selected_output(&edge.output_id).unwrap();
  assert_eq!(crate::live_generator_runtime::classify_composition_binding(&plan,&corner,&edge,semantic,encoding,"clamp").unwrap(),(FieldKind::Color,mapping.clone(),Some(FieldProjection::Rgb)));
  assert_eq!(classify_direct(&binding("rgbaSpatial","base_color","rgb")).unwrap(),None);
  for (channel,projection) in [("r",FieldProjection::Red),("g",FieldProjection::Green),("b",FieldProjection::Blue)]{assert_eq!(composed(&binding("packedSpatial","base_metalness",channel)).unwrap(),(FieldKind::Scalar,centered.clone(),Some(projection)));}
  assert_eq!(composed(&binding("vary","base_metalness","r")).unwrap().1,centered);
  assert_eq!(classify_direct(&binding("normal","geometry_normal","rgb")).unwrap(),None);
  assert_eq!(classify_direct(&binding("vary","base_metalness","r")).unwrap(),None);
  assert!(classify_direct(&binding("base","base_metalness","r")).is_err());
  let mut invalid=gi.clone();invalid.tile_size_mm=[0.,100.];assert!(crate::live_generator_runtime::direct_binding_constant(&plan,&invalid,&binding("rough","specular_roughness","r")).is_err());
  let uniform=uniform.finish().unwrap();assert_eq!(scene_packet_counts(&uniform),(0,1));let uniform=uniform.unwrap();assert!(!uniform.has_gpu_packet());assert!(uniform.packet().is_err());
  let mut row=NativePreviewMaterial{id:"user:result".into(),base_color_linear:[1.;3],metallic:0.,roughness:0.8,clearcoat:0.,emission_strength:2.5,emission_color_linear:None,optical_profile:None};
  uniform.apply_preview_uniforms(&mut row).unwrap();assert_eq!(row.base_color_linear,[0.18,0.4,0.7]);assert_eq!([row.metallic,row.roughness,row.clearcoat],[0.35;3]);assert_eq!(row.emission_color_linear,Some([0.18,0.4,0.7]));assert_eq!(row.emission_strength,2.5);
  // One varying lane must not force a constant color into the raster demand.
  let c=binding("vary","base_metalness","r");let lane=MaterialLane{output:c.output_id.clone(),input:c.input.clone(),channels:c.channels.clone(),settings:settings_for_profile(1,"r",runtime_profile().unwrap()).unwrap()};
  let fields=rw_texture_engine::evaluate_admitted_fields_for_outputs(&plan,&["vary".into()],128*1024*1024,||false).unwrap();assert_eq!(fields.fields().len(),1);assert_eq!(fields.fields()[0].id(),"vary");assert_eq!(fields.fields()[0].channel_ranges()[0].min,0.);assert_eq!(fields.fields()[0].channel_ranges()[0].max,1.);
  let mut spatial=NativeSceneBuilder::new(&owners).unwrap();let batch=compiler.compile_material_lanes(&plan,&[lane],128*1024*1024,spatial.remaining(),||false).unwrap();assert_eq!(batch.outputs.len(),1);
  let index=spatial.insert(batch.outputs.into_iter().next().unwrap().artifact).unwrap();spatial.bind(gi,&c,"clamp",index).unwrap();let spatial=spatial.finish().unwrap();
  let mut only_color=NativeSceneBuilder::new(&owners).unwrap();only_color.bind_uniform(&binding("base","base_color","rgb"),Constant::Color([0.18,0.4,0.7])).unwrap();
  let merged=merge_scene_packets(spatial,only_color.finish().unwrap()).unwrap();assert_eq!(scene_packet_counts(&merged),(1,1));let merged=merged.unwrap();assert!(merged.has_gpu_packet());merged.packet().unwrap().with_request(|r|assert_eq!((r.image_count,r.instance_count),(1,1)));
  row.metallic=0.1;merged.apply_preview_uniforms(&mut row).unwrap();assert_eq!(row.metallic,0.1);assert_eq!(row.base_color_linear,[0.18,0.4,0.7]);
  // An owner/slot cannot simultaneously hold a texture and native value.
  assert!(merge_scene_packets(Some(uniform),Some(merged)).is_err());
  drop(compiler);let _=std::fs::remove_dir_all(root);
  let mut mixed=project.clone();mixed["generatorSources"]["connections"][0]["outputId"]=json!("vary");
  let graph=validate(&mixed).unwrap().unwrap();let live=sources(&mixed).unwrap();
  let doc=lower_reachable(&graph,&mixed,"user:result",&live,&mut |_,request|match request{SampleRequest::Raw{output,kind,..}=>classify(output,kind),SampleRequest::Binding(c)=>classify(&c.output_id,FieldKind::Scalar)}).unwrap();
  assert_eq!(demand(&doc)[&id],vec![("vary".to_owned(),FieldKind::Scalar,None)]);
  mixed["generatorSources"]["connections"][0]["outputId"]=json!("packedSpatial");
  mixed["generatorSources"]["connections"][0]["channels"]=json!("g");
  let graph=validate(&mixed).unwrap().unwrap();let live=sources(&mixed).unwrap();
  let doc=lower_reachable(&graph,&mixed,"user:result",&live,&mut |_,request|match request{SampleRequest::Raw{output,kind,..}=>classify(output,kind),SampleRequest::Binding(c)=>composed(c)}).unwrap();
  assert_eq!(demand(&doc)[&id],vec![("packedSpatial".to_owned(),FieldKind::Scalar,Some(FieldProjection::Green))]);
 }
 #[test]
 fn pcs_material_candidate_uses_existing_host_lowering_and_ir() {
  use rw_material_system::{material_graph::prepare_material_candidate,material_ir::PlanValue};
  let raw=include_str!("../../engine/rw_material_system/resources/pcs_candidates/SHARED_MATERIAL_BLEND.json");
  let mut p=json!({"userMaterials":[{"id":"user:result","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}],"assignments":[],"materialComposition":serde_json::from_str::<Value>(raw).unwrap()});
  // Ordinary Host ingress resolves the same authoring graph directly.
  let original=p.clone();
  let admitted=validate(&p).unwrap().unwrap();
  assert_eq!(p,original);
  let candidate=prepare_material_candidate(raw,&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();
  assert_eq!(admitted,candidate);
  let doc=lower_batch(&admitted,&p,&[Some("user:result")],&sources(&p).unwrap(),&mut |_,_|Err("unexpected resource binding".into())).unwrap();
  let plan=doc.plan_instance("user:result",&BTreeMap::new(),||false).unwrap();
  assert_eq!(plan.nodes()[plan.roots()["base_color"]].value(),&PlanValue::Constant(Constant::Color([0.25,0.,0.75])));
  assert_eq!(plan.nodes()[plan.roots()["specular_roughness"]].value(),&PlanValue::Constant(Constant::Float(0.5)));
  // Compare with the very same active host path and literal values.
  let mut plain:Value=serde_json::from_str(raw).unwrap();
  plain["controls"]=json!({"parameters":[],"nodes":[],"slots":[]});
  plain["nodes"][2]["locals"]["mask"]=json!({"type":"V.mask","value":0.25});
  p["materialComposition"]=plain;
  let g=validate(&p).unwrap().unwrap();let reference=lower_batch(&g,&p,&[Some("user:result")],&sources(&p).unwrap(),&mut |_,_|Err("unexpected resource binding".into())).unwrap().plan_instance("user:result",&BTreeMap::new(),||false).unwrap();
  assert_eq!(plan.identity(),reference.identity());
 }

 #[test]
 fn pcs_material_selected_bundle_preview_uses_same_ir_without_scene_mutation(){
  use rw_material_system::material_ir::PlanValue;
  let original=json!({"userMaterials":[{"id":"user:result","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}],"assignments":[],"materialComposition":serde_json::from_str::<Value>(include_str!("../../engine/rw_material_system/resources/pcs_candidates/SHARED_MATERIAL_BLEND.json")).unwrap()});
  let before=original.clone();let mut preview=original.clone();
  preview["userMaterials"].as_array_mut().unwrap().push(json!({"id":"user:mg-bundle-preview","color":"#ffffff","metallic":0.0,"roughness":0.5,"clearcoat":0.0,"emissionStrength":0.0}));
  preview["materialComposition"]["edges"].as_array_mut().unwrap().push(json!({"from":{"node":"operator/blend","port":"material"},"to":{"node":"material/user:mg-bundle-preview","port":"bundle"}}));
  let evaluate=|project:&Value,owner:&str|{let graph=validate(project).unwrap().unwrap();let live=sources(project).unwrap();lower_reachable(&graph,project,owner,&live,&mut |_,_|Err("unexpected source".into())).unwrap().plan_instance(owner,&BTreeMap::new(),||false).unwrap()};
  let a=evaluate(&original,"user:result");let b=evaluate(&preview,"user:mg-bundle-preview");
  for slot in MATERIAL_PORTS{assert_eq!(a.nodes()[a.roots()[slot]].value(),b.nodes()[b.roots()[slot]].value());}
  assert_eq!(b.nodes()[b.roots()["base_color"]].value(),&PlanValue::Constant(Constant::Color([0.25,0.,0.75])));
  assert_eq!(original,before);
 }

 #[test]
 fn pcs_material_ordinary_transaction_complete_edit_and_verify(){
  use rw_material_system::material_ir::PlanValue;
  let mut plain:Value=serde_json::from_str(include_str!("../../engine/rw_material_system/resources/pcs_candidates/SHARED_MATERIAL_BLEND.json")).unwrap();
  plain["controls"]=json!({"parameters":[],"nodes":[],"slots":[]});
  let mut p=json!({"userMaterials":[{"id":"user:result","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}],"assignments":[],"materialComposition":plain});
  let evaluate=|p:&Value|{let graph=validate(p).unwrap().unwrap();lower_batch(&graph,p,&[Some("user:result")],&sources(p).unwrap(),&mut |_,_|Err("unexpected binding".into())).unwrap().plan_instance("user:result",&BTreeMap::new(),||false).unwrap()};
  let initial=evaluate(&p);let original=p.clone();
  let mut old=p.clone();old["materialComposition"]["schema"]=json!("rw.scene.materialComposition/3");old["materialComposition"].as_object_mut().unwrap().remove("controls");
  let old_raw=old["materialComposition"].to_string();assert!(validate(&old).is_err());assert!(pcs_transaction(&old,&old_raw,&pcs_sha(&old_raw),PcsTransaction::Complete).is_err());
  let mut missing=p.clone();missing["materialComposition"].as_object_mut().unwrap().remove("controls");assert!(validate(&missing).is_err());
  let mut internal=p.clone();internal["materialComposition"]["schema"]=json!(rw_material_system::material_graph::UNIFIED_SCHEMA);assert!(validate(&internal).is_err());
  let transact=|p:&mut Value,action:PcsTransaction|{let raw=p["materialComposition"].to_string();let receipt=pcs_transaction(p,&raw,&pcs_sha(&raw),action).unwrap();let next=receipt["documentJson"].as_str().unwrap();assert_eq!(receipt["afterSha256"],json!(pcs_sha(next)));p["materialComposition"]=serde_json::from_str(next).unwrap();};
  transact(&mut p,PcsTransaction::Complete);assert_eq!(initial.identity(),evaluate(&p).identity());assert_eq!(p["materialComposition"]["nodes"],original["materialComposition"]["nodes"]);
  let completed=p.clone();transact(&mut p,PcsTransaction::Complete);assert_eq!(p,completed);
  let raw=p["materialComposition"].to_string();assert!(pcs_transaction(&p,&raw,"stale",PcsTransaction::Complete).is_err());assert!(pcs_transaction(&p,&original["materialComposition"].to_string(),&pcs_sha(&original["materialComposition"].to_string()),PcsTransaction::Complete).is_err());
  transact(&mut p,PcsTransaction::Edit{command:json!({"kind":"exposeParameter","nodeId":"blend","portId":"mask","paramId":"sharedMask"})});assert_eq!(initial.identity(),evaluate(&p).identity());
  transact(&mut p,PcsTransaction::Edit{command:json!({"kind":"setParameterDefault","paramId":"sharedMask","value":0.25})});
  let changed=evaluate(&p);assert_eq!(changed.nodes()[changed.roots()["base_color"]].value(),&PlanValue::Constant(Constant::Color([0.25,0.,0.75])));
  transact(&mut p,PcsTransaction::Edit{command:json!({"kind":"setLocal","nodeId":"blend","portId":"mask","local":{"kind":"literal","value":0.75}})});assert_eq!(changed.identity(),evaluate(&p).identity());
  transact(&mut p,PcsTransaction::Edit{command:json!({"kind":"disconnect","nodeId":"blend","portId":"mask"})});let disconnected=evaluate(&p);assert_eq!(disconnected.nodes()[disconnected.roots()["base_color"]].value(),&PlanValue::Constant(Constant::Color([0.75,0.,0.25])));
 }

 #[test]
 fn pcs_material_value_control_reaches_ordinary_ir(){
  use rw_material_system::material_ir::PlanValue;
  let mut p=json!({"userMaterials":[{"id":"user:result","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}],"assignments":[],"materialComposition":{"schema":"rw.scene.materialComposition/4","nodes":[{"id":"number","operation":{"operator":"value.float@1","value":0.125}}],"edges":[{"from":{"node":"operator/number","port":"value"},"to":{"node":"material/user:result","port":"specular_roughness"}}],"controls":{"parameters":[],"nodes":[],"slots":[]}}});
  let transact=|p:&mut Value,action:PcsTransaction|{let raw=p["materialComposition"].to_string();let receipt=pcs_transaction(p,&raw,&pcs_sha(&raw),action).unwrap();p["materialComposition"]=serde_json::from_str(receipt["documentJson"].as_str().unwrap()).unwrap();};
  let roughness=|p:&Value|{let g=validate(p).unwrap().unwrap();let plan=lower_batch(&g,p,&[Some("user:result")],&sources(p).unwrap(),&mut |_,_|Err("unexpected binding".into())).unwrap().plan_instance("user:result",&BTreeMap::new(),||false).unwrap();assert_eq!(plan.nodes()[plan.roots()["specular_roughness"]].value(),&PlanValue::Constant(Constant::Float(g.nodes.iter().find_map(|n|if let Operator::Float{value}=&n.operation{Some(*value)}else{None}).unwrap())));plan};
  transact(&mut p,PcsTransaction::Complete);let original=roughness(&p);
  transact(&mut p,PcsTransaction::Edit{command:json!({"kind":"exposeParameter","nodeId":"number","portId":"value","paramId":"sharedRough"})});assert_eq!(original.identity(),roughness(&p).identity());
  transact(&mut p,PcsTransaction::Edit{command:json!({"kind":"setParameterDefault","paramId":"sharedRough","value":0.75})});let changed=roughness(&p);assert_eq!(changed.nodes()[changed.roots()["specular_roughness"]].value(),&PlanValue::Constant(Constant::Float(0.75)));
  assert_eq!(p["materialComposition"]["nodes"][0]["operation"]["value"],json!(0.125));
  transact(&mut p,PcsTransaction::Edit{command:json!({"kind":"disconnect","nodeId":"number","portId":"value"})});assert_eq!(original.identity(),roughness(&p).identity());
 }

 #[test]
 fn pcs_material_uniform_math_reaches_existing_host_ir(){
  use rw_material_system::material_ir::PlanValue;
  let mut p=json!({"userMaterials":[{"id":"user:result","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}],"assignments":[],"materialComposition":{"schema":"rw.scene.materialComposition/4","nodes":[{"id":"number","operation":{"operator":"value.float@1","value":0.125}}],"edges":[{"from":{"node":"operator/number","port":"value"},"to":{"node":"material/user:result","port":"specular_roughness"}}],"controls":{"parameters":[],"nodes":[{"id":"math","op":"control.add.scalar@1","inputs":{"a":{"control":{"local":{"kind":"literal","value":0.25}}},"b":{"control":{"local":{"kind":"literal","value":0.25}}}}}],"slots":[{"target":{"nodeId":"number","portId":"value"},"control":{"local":{"kind":"literal","value":0.125},"source":{"kind":"edge","nodeId":"math","portId":"out"}}}]}}});
  let transact=|p:&mut Value,action:PcsTransaction|{let raw=p["materialComposition"].to_string();let receipt=pcs_transaction(p,&raw,&pcs_sha(&raw),action).unwrap();p["materialComposition"]=serde_json::from_str(receipt["documentJson"].as_str().unwrap()).unwrap();};
  let roughness=|p:&Value,v:f32|{let g=validate(p).unwrap().unwrap();let plan=lower_batch(&g,p,&[Some("user:result")],&sources(p).unwrap(),&mut |_,_|Err("unexpected binding".into())).unwrap().plan_instance("user:result",&BTreeMap::new(),||false).unwrap();assert_eq!(plan.nodes()[plan.roots()["specular_roughness"]].value(),&PlanValue::Constant(Constant::Float(v)));};
  transact(&mut p,PcsTransaction::Complete);roughness(&p,0.5);
  let original=p.clone();let raw=p["materialComposition"].to_string();let receipt=pcs_transaction(&p,&raw,&pcs_sha(&raw),PcsTransaction::Inspect{node_id:"math".into()}).unwrap();
  assert_eq!(receipt["schema"],"rw.materialComposition.pcsReadout/1");assert_eq!(receipt["values"],json!({"a":0.25,"b":0.25,"out":0.5}));assert_eq!(p,original);
  assert!(pcs_transaction(&p,&raw,"stale",PcsTransaction::Inspect{node_id:"math".into()}).is_err());
  transact(&mut p,PcsTransaction::Edit{command:json!({"kind":"setLocal","nodeId":"math","portId":"b","local":{"kind":"literal","value":0.5}})});roughness(&p,0.75);
  assert_eq!(p["materialComposition"]["nodes"][0]["operation"]["value"],json!(0.125));
  let raw=p["materialComposition"].to_string();assert!(pcs_transaction(&p,&raw,&pcs_sha(&raw),PcsTransaction::Edit{command:json!({"kind":"setLocal","nodeId":"math","portId":"b","local":{"kind":"literal","value":1.0}})}).is_err());
  transact(&mut p,PcsTransaction::Edit{command:json!({"kind":"disconnect","nodeId":"number","portId":"value"})});roughness(&p,0.125);
 }

 #[test]
 fn pcs_material_copy_and_disconnect_preserve_existing_host_ir_contract(){
  use rw_material_system::material_graph::prepare_material_edit_candidate;
  use sha2::{Digest,Sha256};
  let raw=include_str!("../../engine/rw_material_system/resources/pcs_candidates/SHARED_MATERIAL_BLEND.json");
  let edit=|raw:&str,command:Value|prepare_material_edit_candidate(raw,&json!({"expectedDocumentSha256":format!("{:x}",Sha256::digest(raw.as_bytes())),"command":command}).to_string(),&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new(),None,&BTreeMap::new(),&[]).unwrap();
  let copied=edit(raw,json!({"kind":"copySelection","nodeIds":{"base":"baseB","top":"topB","blend":"blendB","add":"addB"},"internalParameterIds":{"rough":"roughB"}}));
  let evaluate=|raw:&str|{
   let p=json!({"userMaterials":[{"id":"user:result","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}],"assignments":[],"materialComposition":serde_json::from_str::<Value>(raw).unwrap()});
   let admitted=validate(&p).unwrap().unwrap();
   lower_batch(&admitted,&p,&[Some("user:result")],&sources(&p).unwrap(),&mut |_,_|Err("unexpected binding".into())).unwrap().plan_instance("user:result",&BTreeMap::new(),||false).unwrap()
  };
  assert_eq!(evaluate(raw).identity(),evaluate(&copied.document_json).identity());
  let detached=edit(&copied.document_json,json!({"kind":"disconnect","nodeId":"blend","portId":"mask"}));
  assert_ne!(evaluate(&copied.document_json).identity(),evaluate(&detached.document_json).identity());
 }

 #[test]
 fn exact_system_sources_nested_blend_and_override() {
  let p=json!({"userMaterials":[{"id":"user:result","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}],"assignments":[],"materialComposition":{"schema":"rw.scene.materialComposition/4","controls":{"parameters":[],"nodes":[],"slots":[]},"nodes":[{"id":"b1","operation":{"operator":"material.blend@1"}},{"id":"b2","operation":{"operator":"material.blend@1"}},{"id":"mask","operation":{"operator":"value.mask@1","value":0.5}},{"id":"rough","operation":{"operator":"value.float@1","value":0.25}},{"id":"unused","operation":{"operator":"material.blend@1"}}],"edges":[
   {"from":{"node":"material/builtin:steel-satin","port":"bundle"},"to":{"node":"operator/b1","port":"base"}},
   {"from":{"node":"material/builtin:default-neutral","port":"bundle"},"to":{"node":"operator/b1","port":"top"}},
   {"from":{"node":"operator/mask","port":"value"},"to":{"node":"operator/b1","port":"mask"}},
   {"from":{"node":"operator/b1","port":"material"},"to":{"node":"operator/b2","port":"base"}},
   {"from":{"node":"material/builtin:steel-satin","port":"bundle"},"to":{"node":"operator/b2","port":"top"}},
   {"from":{"node":"operator/mask","port":"value"},"to":{"node":"operator/b2","port":"mask"}},
   {"from":{"node":"operator/b2","port":"material"},"to":{"node":"material/user:result","port":"bundle"}},
   {"from":{"node":"operator/rough","port":"value"},"to":{"node":"material/user:result","port":"specular_roughness"}}
  ]}});
  let graph=validate(&p).unwrap().unwrap();let doc=lower_reachable(&graph,&p,"user:result",&sources(&p).unwrap(),&mut |_,_|Err("unexpected binding".into())).unwrap();
  assert_eq!(doc.definitions[0].nodes.iter().filter(|n|matches!(&n.operation,Operator::Blend)).count(),2);
  let plan=doc.plan_instance("user:result",&BTreeMap::new(),||false).unwrap();
  use rw_material_system::material_ir::PlanValue;
  assert!(matches!(plan.nodes()[plan.roots()["specular_roughness"]].value(),PlanValue::Constant(Constant::Float(v)) if *v==0.25));
  assert!(matches!(plan.nodes()[plan.roots()["base_metalness"]].value(),PlanValue::Constant(Constant::Float(v)) if *v==1.0));
 }
 #[test]
 fn pcs_material_typed_inspector_independent_sparse_roots(){
  use rw_material_system::{generator_sources::GeneratorAddressMode,material_graph::{CompositionNode,CompositionEdge,CompositionConversion,UNIFIED_SCHEMA}};
  let raw=rw_texture_engine::authoring_builtin_recipe_source("lesson_e01").unwrap();
  let id=format!("gi_{}","a".repeat(32));let revision=crate::procedural_texture_production::hash(raw.as_bytes())[7..].to_owned();
  let row=rw_material_system::material_definition::hydrate_row(&json!({"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{"specular_roughness":0.7,"coat_weight":0.25},"groupModes":{"Coat":"OFF"}}})).unwrap();
  let p=json!({"userMaterials":[row],"assignments":[],"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":[{"id":id,"name":"Stripe","definition":{"kind":"system","id":"lesson_e01","revision":revision},"overrides":{},"seed":0,"tileSizeMm":[100,100],"width":64,"height":64}],"connections":[]}});
  let live=sources(&p).unwrap();let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("color",Operator::MaskColorize),node("rough",Operator::Float{value:0.25}),node("color-map",Operator::BundleMap{semantic:"base_color".into()}),node("rough-map",Operator::BundleMap{semantic:"specular_roughness".into()}),node("combine",Operator::BundleCombine)],edges:vec![CompositionEdge{from:Endpoint::new(&format!("generator/{id}"),"raw:F.mask:mask"),to:Endpoint::new("operator/color","mask"),conversion:Some(CompositionConversion{policy:"fieldSample@1".into(),channel:None})},edge("operator/color","color","operator/color-map","value"),edge("operator/rough","value","operator/rough-map","value"),edge("operator/color-map","material","operator/combine","a"),edge("operator/rough-map","material","operator/combine","b"),edge("operator/combine","material","material/user:result","bundle"),edge("operator/rough","value","material/user:result","coat_weight")]};
  let read=||graph_surface_readback(&graph,&p,"user:result",&live,&mut |i,c|{let SampleRequest::Raw{output,kind,..}=c else{return Err("unexpected binding".into())};assert_eq!(output,"mask");assert_eq!(kind,FieldKind::Mask);Ok((kind,Operator::Metric{repeat_mm:i.tile_size_mm,rotation_deg:0.,offset_u:0.,offset_v:0.,address:GeneratorAddressMode::Clamp},None))}).unwrap();
  let readback=read();assert_eq!(readback.demand()[&id],vec![("mask".into(),FieldKind::Mask,None)]);assert!(!readback.roots.contains_key("coat_weight"));
  fn effective<'a>(r:&'a Value,k:&str)->&'a Value{r["surface"]["effective"].as_array().unwrap().iter().find(|r|r["semantic"]==k).unwrap()}
  let partial=graph_surface_inspection(readback,&BTreeMap::new(),Some("PT_BUSY".into())).unwrap();assert_eq!(partial["graphScope"],"PARTIAL_READOUT");assert_eq!(partial["unresolvedGraphProperties"],json!(["base_color"]));assert_eq!(effective(&partial,"specular_roughness")["source"]["value"],json!(0.25));assert_eq!(effective(&partial,"specular_roughness")["provenance"],"BUNDLE");assert_eq!(effective(&partial,"coat_weight")["provenance"],"FORCED_OFF");assert!(partial["surface"].get("effectiveIdentity").is_none());assert!(partial["surface"]["properties"].get("identity").is_none());
  let q=rw_texture_engine::BuiltinPreviewRequest{recipe_id:"lesson_e01".into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[100.,100.],width:64,height:64,output:"mask".into()};
  let plan=rw_texture_engine::prepare_builtin_material_outputs(&q,&["mask".into()]).unwrap();let fields=rw_texture_engine::evaluate_admitted_fields(&plan,128*1024*1024,||false).unwrap();
  let admitted=BTreeMap::from([(id.clone(),Source{requested:fields.resolved_recipe_ref().clone(),expected_generation:fields.identity().generation_sha256.clone(),fields:&fields})]);
  let typed=graph_surface_inspection(read(),&admitted,None).unwrap();assert_eq!(typed["graphScope"],"TYPED_READOUT");assert_eq!(effective(&typed,"base_color")["source"]["kind"],"ir");assert!(matches!(effective(&typed,"base_color")["rate"].as_str(),Some("F"|"D")));assert!(effective(&typed,"base_color")["source"].get("value").is_none());assert_eq!(effective(&typed,"specular_roughness")["source"]["value"],json!(0.25));assert!(typed["graphPropertyDiagnostics"].as_object().unwrap().is_empty());
  let color=effective(&typed,"base_color");assert_eq!(color["transportScope"],"ORDINARY_SPATIAL_ROUTE");assert_eq!(color["executionClosure"]["sources"].as_array().unwrap().len(),1);assert_eq!(color["executionClosure"]["sources"][0]["output"],"mask");assert!(effective(&typed,"coat_weight").get("executionClosure").is_none());assert_eq!(typed["graphAdmission"]["targetQualified"],false);assert_eq!(effective(&partial,"base_color")["transportScope"],"UNAVAILABLE");
  assert_eq!(p["userMaterials"][0]["surface"]["properties"]["specular_roughness"],json!(0.7));assert_eq!(p["userMaterials"][0]["surface"]["properties"]["coat_weight"],json!(0.25));
 }
 #[test]
 fn pcs_material_direct_only_inspector_isolates_source_failures(){
  let first=format!("gi_{}","a".repeat(32));let second=format!("gi_{}","b".repeat(32));let recipe_id="psl_3ujqt7wos4wxsriyjehipjuzb7ybw5yd3k7rpp7d34uibh6ytm6a";
  let raw=rw_texture_engine::builtin_recipe_source(recipe_id).unwrap();let revision=crate::procedural_texture_production::hash(raw.as_bytes())[7..].to_owned();
  let row=rw_material_system::material_definition::hydrate_row(&json!({"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{"specular_roughness":0.7,"coat_weight":0.25},"groupModes":{"Coat":"OFF"}}})).unwrap();
  let instance=|id:&str|json!({"id":id,"name":"Hazard","definition":{"kind":"system","id":recipe_id,"revision":revision},"overrides":{},"seed":0,"tileSizeMm":[200,120],"width":64,"height":40,"mappingTransform":{"rotationDeg":90,"offsetU":0.25,"offsetV":-0.25},"mappingAddress":"mirror"});
  let connection=|id:&str,output:&str,input:&str,channels:&str|json!({"instanceId":id,"outputId":output,"materialId":"user:result","input":input,"channels":channels});
  let p=json!({"userMaterials":[row],"assignments":[],"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":[instance(&first),instance(&second)],"connections":[connection(&first,"baseColor","base_color","rgb"),connection(&second,"roughness","specular_roughness","r"),connection(&second,"roughness","coat_weight","r")]}});
  let live=sources(&p).unwrap();let graph=UnifiedGraph{schema:rw_material_system::material_graph::UNIFIED_SCHEMA.into(),nodes:vec![],edges:vec![]};let interface=rw_texture_engine::inspect_generator_interface(&rw_texture_engine::parse_recipe(raw).unwrap()).unwrap();
  let read=||graph_surface_readback(&graph,&p,"user:result",&live,&mut |i,c|{let SampleRequest::Binding(c)=c else{return Err("unexpected raw sample".into());};assert_ne!(c.input,"coat_weight");let o=interface.outputs.iter().find(|o|o.id==c.output_id).unwrap();crate::live_generator_runtime::composition_binding_projection(i,c,&o.semantic,&o.encoding,&interface.boundary)}).unwrap();
  let r=read();assert_eq!(r.demand().len(),2);assert!(!r.roots.contains_key("coat_weight"));assert_eq!(r.links["coat_weight"],"DIRECT");
  let q=rw_texture_engine::BuiltinPreviewRequest{recipe_id:recipe_id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[200.,120.],width:64,height:40,output:"baseColor".into()};let plan=rw_texture_engine::prepare_builtin_material_outputs(&q,&["baseColor".into(),"roughness".into()]).unwrap();
  let fields=rw_texture_engine::evaluate_admitted_fields(&plan,128*1024*1024,||false).unwrap();let source=||Source{requested:fields.resolved_recipe_ref().clone(),expected_generation:fields.identity().generation_sha256.clone(),fields:&fields};
  let admitted=BTreeMap::from([(first.clone(),source())]);let failures=BTreeMap::from([(second.clone(),"FIXTURE_SOURCE_OFFLINE".into())]);
  let partial=graph_surface_inspection_with_failures(r,&admitted,None,&failures,None,None).unwrap();
  fn effective<'a>(r:&'a Value,k:&str)->&'a Value{r["surface"]["effective"].as_array().unwrap().iter().find(|r|r["semantic"]==k).unwrap()}
  assert_eq!(partial["graphScope"],"PARTIAL_READOUT");assert_eq!(partial["unresolvedGraphProperties"],json!(["specular_roughness"]));assert_eq!(effective(&partial,"base_color")["source"]["kind"],"ir");assert_eq!(effective(&partial,"base_color")["provenance"],"DIRECT");assert_eq!(effective(&partial,"specular_roughness")["source"]["kind"],"graphValueUnavailable");assert!(partial["graphPropertyDiagnostics"]["specular_roughness"].as_str().unwrap().contains("FIXTURE_SOURCE_OFFLINE"));assert_eq!(effective(&partial,"coat_weight")["provenance"],"FORCED_OFF");assert!(partial["surface"].get("effectiveIdentity").is_none());
  let admitted=BTreeMap::from([(first,source()),(second,source())]);let complete=graph_surface_inspection(read(),&admitted,None).unwrap();assert_eq!(complete["graphScope"],"TYPED_READOUT");assert_eq!(effective(&complete,"specular_roughness")["source"]["kind"],"ir");assert!(complete["graphPropertyDiagnostics"].as_object().unwrap().is_empty());assert!(p.get("materialComposition").is_none());assert_eq!(p["userMaterials"][0]["surface"]["properties"]["specular_roughness"],json!(0.7));
 }
 #[test]
 fn pcs_material_new_stripe_lesson_sample_reaches_existing_material_ir(){
  use rw_material_system::{generator_sources::GeneratorAddressMode,material_ir::{ExecutionClass,renderer_poc}};
  let raw=rw_texture_engine::authoring_builtin_recipe_source("lesson_e01").unwrap();
  let interface=rw_texture_engine::authoring_builtin_generator_interface("lesson_e01").unwrap();
  let id=format!("gi_{}","a".repeat(32));let revision=crate::procedural_texture_production::hash(raw.as_bytes())[7..].to_owned();
  let p=json!({"userMaterials":[{"id":"user:base","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0},{"id":"user:result","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}],"assignments":[{"objectId":"box","materialId":"user:result"}],"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":[{"id":id,"name":"Stripe","definition":{"kind":"system","id":"lesson_e01","revision":revision},"overrides":{},"seed":0,"tileSizeMm":[100,100],"width":64,"height":64}],"connections":[]},"materialComposition":{"schema":"rw.scene.materialComposition/4","controls":{"parameters":[],"nodes":[],"slots":[]},"nodes":[{"id":"blend","operation":{"operator":"material.blend@1"}}],"edges":[
   {"from":{"node":"material/user:base","port":"bundle"},"to":{"node":"operator/blend","port":"base"}},
   {"from":{"node":"material/builtin:steel-satin","port":"bundle"},"to":{"node":"operator/blend","port":"top"}},
   {"from":{"node":format!("generator/{id}"),"port":"raw:F.mask:mask"},"to":{"node":"operator/blend","port":"mask"},"conversion":{"policy":"fieldSample@1"}},
   {"from":{"node":"operator/blend","port":"material"},"to":{"node":"material/user:result","port":"bundle"}}]}});
  let graph=validate(&p).unwrap().unwrap();let live=sources(&p).unwrap();
  // No Pilot or GPU in this test: exact recipe/field and existing native IR,
  // with the default Clamp mapping of this fixture supplied at the host seam.
  let doc=lower_reachable(&graph,&p,"user:result",&live,&mut |i,c|{
   let SampleRequest::Raw{output,kind,..}=c else{return Err("expected raw lesson output".into());};
   assert_eq!(output,"mask");assert_eq!(kind,FieldKind::Mask);assert_eq!(interface.outputs[0].field_type,kind.field_type());assert_eq!(interface.boundary,"clamp");
   Ok((kind,Operator::Metric{repeat_mm:i.tile_size_mm,rotation_deg:0.,offset_u:0.,offset_v:0.,address:GeneratorAddressMode::Clamp},None))
  }).unwrap();assert_eq!(demand(&doc)[&id],vec![("mask".to_owned(),FieldKind::Mask,None)]);
  let q=rw_texture_engine::BuiltinPreviewRequest{recipe_id:"lesson_e01".into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[100.,100.],width:64,height:64,output:"mask".into()};
  let plan=rw_texture_engine::prepare_builtin_material_outputs(&q,&["mask".into()]).unwrap();let fields=rw_texture_engine::evaluate_admitted_fields(&plan,128*1024*1024,||false).unwrap();
  let pixels=fields.fields()[0].pixels();assert!(pixels.iter().any(|p|p[0]<0.1)&&pixels.iter().any(|p|p[0]>0.9));
  let admitted=BTreeMap::from([(id,Source{requested:fields.resolved_recipe_ref().clone(),expected_generation:fields.identity().generation_sha256.clone(),fields:&fields})]);
  let ir=doc.plan_instance("user:result",&admitted,||false).unwrap();let slot="base_metalness";assert_eq!(ir.nodes()[ir.roots()[slot]].class(),ExecutionClass::Dynamic);assert_eq!(renderer_poc::lower_root(&ir,slot,||false).unwrap().sources().len(),1);
 }
 #[test]
 fn material_bundle_uses_live_direct_generator_fields_and_exact_mapping(){
  let id=format!("gi_{}","a".repeat(32));let recipe_id="psl_3ujqt7wos4wxsriyjehipjuzb7ybw5yd3k7rpp7d34uibh6ytm6a";
  let raw=rw_texture_engine::builtin_recipe_source(recipe_id).unwrap();let revision=crate::procedural_texture_production::hash(raw.as_bytes())[7..].to_owned();
  let mut p=json!({"userMaterials":[{"id":"user:base","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0},{"id":"user:result","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}],"assignments":[],"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":[{"id":id,"name":"Hazard","definition":{"kind":"system","id":recipe_id,"revision":revision},"overrides":{},"seed":0,"tileSizeMm":[200.0,120.0],"width":64,"height":40,"mappingTransform":{"rotationDeg":90.0,"offsetU":0.25,"offsetV":-0.25},"mappingAddress":"mirror"}],"connections":[{"instanceId":id,"outputId":"baseColor","materialId":"user:base","input":"base_color","channels":"rgb"},{"instanceId":id,"outputId":"roughness","materialId":"user:base","input":"specular_roughness","channels":"r"}]},"materialComposition":{"schema":"rw.scene.materialComposition/4","controls":{"parameters":[],"nodes":[],"slots":[]},"nodes":[{"id":"blend","operation":{"operator":"material.blend@1"}},{"id":"mask","operation":{"operator":"value.mask@1","value":0.5}}],"edges":[{"from":{"node":"material/user:base","port":"bundle"},"to":{"node":"operator/blend","port":"base"}},{"from":{"node":"material/builtin:default-neutral","port":"bundle"},"to":{"node":"operator/blend","port":"top"}},{"from":{"node":"operator/mask","port":"value"},"to":{"node":"operator/blend","port":"mask"}},{"from":{"node":"operator/blend","port":"material"},"to":{"node":"material/user:result","port":"bundle"}}]}});
  p["userMaterials"].as_array_mut().unwrap().push(json!({"id":"user:uniform","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}));
  let graph=validate(&p).unwrap().unwrap();let live=sources(&p).unwrap();let interface=rw_texture_engine::inspect_generator_interface(&rw_texture_engine::parse_recipe(raw).unwrap()).unwrap();
  let doc=lower_reachable(&graph,&p,"user:result",&live,&mut |i,c|{let SampleRequest::Binding(c)=c else{return Err("unexpected raw sample".into());};let o=interface.outputs.iter().find(|o|o.id==c.output_id).unwrap();crate::live_generator_runtime::composition_binding_projection(i,c,&o.semantic,&o.encoding,&interface.boundary)}).unwrap();
  assert_eq!(demand(&doc)[&id].len(),2);assert_eq!(doc.definitions[0].nodes.iter().filter(|n|matches!(&n.operation,Operator::Sample{..})).count(),2);
  let q=rw_texture_engine::BuiltinPreviewRequest{recipe_id:recipe_id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[200.,120.],width:64,height:40,output:"baseColor".into()};let plan=rw_texture_engine::prepare_builtin_material_outputs(&q,&["baseColor".into(),"roughness".into()]).unwrap();
  let fields=rw_texture_engine::evaluate_admitted_fields(&plan,128*1024*1024,||false).unwrap();let admitted=BTreeMap::from([(id,Source{requested:fields.resolved_recipe_ref().clone(),expected_generation:fields.identity().generation_sha256.clone(),fields:&fields})]);
  let ir=doc.plan_instance("user:result",&admitted,||false).unwrap();use rw_material_system::material_ir::{ExecutionClass,renderer_poc};
  for slot in ["base_color","specular_roughness"]{assert_eq!(ir.nodes()[ir.roots()[slot]].class(),ExecutionClass::Dynamic);let program=renderer_poc::lower_root(&ir,slot,||false).unwrap();assert_eq!(program.sources().len(),1);}
  // Multi-owner exact row order: repeated composed result, ordinary owner
  // placeholder, independently resolved uniform result. The same admitted
  // fields and compiler/CAS are used by the single-result and scene routes.
  let owners=[Some("user:result"),None,Some("user:result"),Some("user:uniform")];
  let batch=lower_batch(&graph,&p,&owners,&live,&mut |i,c|{let SampleRequest::Binding(c)=c else{return Err("unexpected raw sample".into());};let o=interface.outputs.iter().find(|o|o.id==c.output_id).unwrap();crate::live_generator_runtime::composition_binding_projection(i,c,&o.semantic,&o.encoding,&interface.boundary)}).unwrap();
  let root=std::env::temp_dir().join(format!("rw-rc355-compose-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let compiler=crate::material_published_preview::open(&root).unwrap();
  let compiled=compiler.compile_authored_materials(&batch,&owners,&admitted,crate::material_workspace_compiled::runtime_profile().unwrap(),128*1024*1024,crate::material_workspace_compiled::BUDGET,||false).unwrap();
  let (uniforms,packet)=compiled.into_parts();assert_eq!(uniforms.len(),4);assert_eq!(uniforms[0],uniforms[2]);assert_eq!(uniforms[1],[None;6]);assert_eq!(uniforms[3][4],Some(Constant::Normal([0.,0.,1.])));
  assert!(resolved_properties("user:result",uniforms[0],packet.as_ref().unwrap().bound_slots(0).unwrap()).is_ok());assert!(resolved_properties("user:uniform",uniforms[3],[false;6]).is_ok());assert!(resolved_properties("invalid",uniforms[1],[false;6]).is_err());
  let (images,maps,execution)=packet.expect("dynamic scene packet").into_parts();let execution=execution.unwrap();assert_eq!(maps.len(),4);assert_eq!(images.len(),2);assert_eq!(execution.slots().len(),4);assert_eq!(execution.slots()[0],execution.slots()[2]);assert!(execution.slots()[1].programs.iter().all(|&v|v==u32::MAX));assert!(execution.slots()[3].programs.iter().all(|&v|v==u32::MAX));
  drop(compiler);let _=std::fs::remove_dir_all(root);
 }

 #[test]
 fn pcs_material_spatial_operator_authoring_and_selected_context_preview(){
  use rw_material_system::material_ir::PlanValue;
  let original=json!({"userMaterials":[{"id":"user:result","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}],"assignments":[],"materialComposition":{"schema":"rw.scene.materialComposition/4","nodes":[
   {"id":"multiply","operation":{"operator":"scalar.multiply@1"},"locals":{"a":{"type":"V.scalar","value":0.25},"b":{"type":"V.scalar","value":0.5}}},
   {"id":"mix","operation":{"operator":"scalar.mix@1"}},
   {"id":"rgb","operation":{"operator":"color.mix@1"},"locals":{"a":{"type":"V.color3","value":[0.0,0.0,0.0]},"b":{"type":"V.color3","value":[1.0,0.5,0.0]},"mask":{"type":"V.mask","value":0.25}}},
   {"id":"tint","operation":{"operator":"color.tint@1"},"locals":{"tint":{"type":"V.color3","value":[0.5,1.0,1.0]}}}],"edges":[
   {"from":{"node":"operator/multiply","port":"value"},"to":{"node":"operator/mix","port":"a"}},
   {"from":{"node":"operator/mix","port":"value"},"to":{"node":"material/user:result","port":"specular_roughness"}},
   {"from":{"node":"operator/rgb","port":"color"},"to":{"node":"operator/tint","port":"color"}},
   {"from":{"node":"operator/tint","port":"color"},"to":{"node":"material/user:result","port":"base_color"}}],"controls":{"parameters":[],"nodes":[],"slots":[]}}});
  let mut p=original.clone();
  let evaluate=|project:&Value,owner:&str|{let graph=validate(project).unwrap().unwrap();let live=sources(project).unwrap();lower_reachable(&graph,project,owner,&live,&mut |_,_|Err("unexpected source".into())).unwrap().plan_instance(owner,&BTreeMap::new(),||false).unwrap()};
  let transact=|project:&mut Value,action:PcsTransaction|{let raw=project["materialComposition"].to_string();let receipt=pcs_transaction(project,&raw,&pcs_sha(&raw),action).unwrap();project["materialComposition"]=serde_json::from_str(receipt["documentJson"].as_str().unwrap()).unwrap();};
  let first=evaluate(&p,"user:result");assert_eq!(first.nodes()[first.roots()["specular_roughness"]].value(),&PlanValue::Constant(Constant::Float(0.5625)));assert_eq!(first.nodes()[first.roots()["base_color"]].value(),&PlanValue::Constant(Constant::Color([0.125,0.125,0.0])));
  transact(&mut p,PcsTransaction::Complete);assert_eq!(evaluate(&p,"user:result").identity(),first.identity());
  transact(&mut p,PcsTransaction::Edit{command:json!({"kind":"exposeParameter","nodeId":"multiply","portId":"a","paramId":"sharedFactor"})});
  transact(&mut p,PcsTransaction::Edit{command:json!({"kind":"setParameterDefault","paramId":"sharedFactor","value":0.5})});
  let current=evaluate(&p,"user:result");assert_eq!(current.nodes()[current.roots()["specular_roughness"]].value(),&PlanValue::Constant(Constant::Float(0.625)));
  let before=p.clone();let mut preview=p.clone();preview["userMaterials"].as_array_mut().unwrap().push(json!({"id":"user:mg-value-preview","color":"#ffffff","metallic":0.0,"roughness":0.5,"clearcoat":0.0}));preview["materialComposition"]["edges"].as_array_mut().unwrap().push(json!({"from":{"node":"operator/tint","port":"color"},"to":{"node":"material/user:mg-value-preview","port":"base_color"}}));
  let selected=evaluate(&preview,"user:mg-value-preview");assert_eq!(selected.nodes()[selected.roots()["base_color"]].value(),current.nodes()[current.roots()["base_color"]].value());assert_eq!(p,before);
  let rgb=metric_preview_png(&selected,"V.color3",64,[100.0;2],&BTreeMap::new(),||false).unwrap();assert_eq!(&rgb[..8],b"\x89PNG\r\n\x1a\n");assert_eq!(rgb[25],2);assert_eq!(&rgb[16..24],&[0,0,0,64,0,0,0,64]);
  let gray=metric_preview_png(&current,"V.scalar",64,[100.0;2],&BTreeMap::new(),||false).unwrap();assert_eq!(gray[25],0);
  assert!(metric_preview_png(&selected,"V.mask",64,[100.0;2],&BTreeMap::new(),||false).is_err());assert!(metric_preview_png(&selected,"V.color3",64,[100.0;2],&BTreeMap::new(),||true).is_err());
  transact(&mut p,PcsTransaction::Edit{command:json!({"kind":"disconnect","nodeId":"multiply","portId":"a"})});assert_eq!(evaluate(&p,"user:result").identity(),first.identity());
 }

 #[test]
 fn pcs_material_mask_mix_colorize_use_existing_point_kernels(){
  use rw_material_system::material_ir::PlanValue;
  let p=json!({"userMaterials":[{"id":"user:result","color":"#ffffff","metallic":0.0,"roughness":0.7,"clearcoat":0.0}],"assignments":[],"materialComposition":{"schema":"rw.scene.materialComposition/4","nodes":[
   {"id":"mix","operation":{"operator":"mask.mix@1"},"locals":{"a":{"type":"V.mask","value":0.25},"b":{"type":"V.mask","value":0.75},"mask":{"type":"V.mask","value":0.25}}},
   {"id":"colorize","operation":{"operator":"mask.colorize@1"},"locals":{"foreground":{"type":"V.color3","value":[1.0,0.5,0.0]}}}],"edges":[
   {"from":{"node":"operator/mix","port":"mask"},"to":{"node":"operator/colorize","port":"mask"}},
   {"from":{"node":"operator/colorize","port":"color"},"to":{"node":"material/user:result","port":"base_color"}}],"controls":{"parameters":[],"nodes":[],"slots":[]}}});
  let graph=validate(&p).unwrap().unwrap();let live=sources(&p).unwrap();
  let plan=lower_reachable(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected source".into())).unwrap().plan_instance("user:result",&BTreeMap::new(),||false).unwrap();
  assert_eq!(plan.nodes()[plan.roots()["base_color"]].value(),&PlanValue::Constant(Constant::Color([0.375,0.1875,0.0])));
 }

 #[test]
 fn s156_static_image_graph_ingress(){
  use rw_material_system::project_textures::{WorkspaceTextureSource,workspace_asset_from_png};
  let png=rw_texture_engine::encode_import_samples(2,2,4,8,&[255,0,0,64,0,255,0,192,0,0,255,32,255,255,255,128]).unwrap();
  let asset=workspace_asset_from_png(&png,&WorkspaceTextureSource{bundle_key:"a".repeat(64),output:"image".into(),semantic:"importData".into(),encoding:"png8.c4".into()}).unwrap();
  let row=|id:&str|rw_material_system::material_definition::hydrate_row(&json!({"id":id,"name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}})).unwrap();
  let binding=json!({"materialId":"user:source","input":"specular_roughness","assetId":asset.id,"channels":"a","repeatMm":200.0});
  let mut p=json!({"userMaterials":[row("user:source"),row("user:result")],"assignments":[],"textureDrafts":{"assets":[asset],"bindings":[binding]},"materialComposition":{"schema":"rw.scene.materialComposition/4","nodes":[{"id":"multiply","operation":{"operator":"scalar.multiply@1"},"locals":{"b":{"type":"V.scalar","value":0.5}}}],"edges":[{"from":{"node":"material/user:source","port":"specular_roughness"},"to":{"node":"operator/multiply","port":"a"}},{"from":{"node":"operator/multiply","port":"value"},"to":{"node":"material/user:result","port":"specular_roughness"}}],"controls":{"parameters":[],"nodes":[],"slots":[]}}});
  let image=StaticGraphImage::new(&p,&p["textureDrafts"]["bindings"][0]).unwrap();
  let plan=image.plan(&png,||false).unwrap();assert_eq!(plan.dimensions(),[2,2]);assert_eq!(plan.selected_output("image"),Some(("data","data16.r","F.float")));
  assert!(image.plan(&[0;32],||false).is_err());assert!(image.plan(&png,||true).is_err());
  let fields=rw_texture_engine::evaluate_admitted_fields(&plan,128*1024*1024,||false).unwrap();
  for (actual,expected) in fields.fields()[0].pixels().iter().zip([64.,192.,32.,128.]){assert!((actual[0]-expected/255.).abs()<1e-6);}
  let graph=validate(&p).unwrap().unwrap();let live=sources(&p).unwrap();
  let (doc,_,named)=lower_reachable_named(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into())).unwrap();
  let demanded=demand(&doc);assert_eq!(demanded.len(),1);image.check_demand(&demanded[&image.key]).unwrap();assert!(image.check_demand(&[("image".into(),FieldKind::Color,None)]).is_err());
  let images=static_graph_images(&p,&demanded).unwrap();assert_eq!(images.len(),1);
  let admitted=BTreeMap::from([(image.key.clone(),Source{requested:fields.resolved_recipe_ref().clone(),expected_generation:fields.identity().generation_sha256.clone(),fields:&fields})]);
  let ir=doc.plan_instance_with_roots("user:result",&named,&admitted,||false).unwrap();
  assert_eq!(ir.nodes()[ir.roots()["specular_roughness"]].class(),rw_material_system::material_ir::ExecutionClass::Dynamic);
  assert!(doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).is_err());
  let read=||graph_surface_readback(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into())).unwrap();
  let receipt=graph_surface_inspection(read(),&admitted,None).unwrap();assert_eq!(receipt["graphScope"],"TYPED_READOUT");
  let partial=graph_surface_inspection(read(),&BTreeMap::new(),Some("FIXTURE_SOURCE_OFFLINE".into())).unwrap();assert_eq!(partial["graphScope"],"PARTIAL_READOUT");assert!(partial["surface"].get("effectiveIdentity").is_none());
  p["textureDrafts"]["bindings"][0]["valueTransform"]=json!({"factor":0.6,"bias":0.2,"invert":true});
  let modified=StaticGraphImage::new(&p,&p["textureDrafts"]["bindings"][0]).unwrap();assert_eq!(modified.key,image.key);
  let (doc2,_,named2)=lower_reachable_named(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into())).unwrap();
  let ir2=doc2.plan_instance_with_roots("user:result",&named2,&admitted,||false).unwrap();
  assert_eq!(ir.dependencies(),ir2.dependencies());assert_ne!(ir.identity(),ir2.identity());
  let program=rw_material_system::material_ir::renderer_poc::lower_root(&ir2,"specular_roughness",||false).unwrap();
  let op=program.instructions().iter().find(|r|r.meta()[0]==11).unwrap();assert_eq!(f32::from_bits(op.bits()[0]),-0.6);assert_eq!(f32::from_bits(op.bits()[1]),0.8);
  let before=rw_material_system::material_ir::evaluate_metric_preview(&ir,"specular_roughness",[2,2],[200.,200.],&admitted,||false).unwrap();
  let after=rw_material_system::material_ir::evaluate_metric_preview(&ir2,"specular_roughness",[2,2],[200.,200.],&admitted,||false).unwrap();
  for (a,b) in before.into_iter().zip(after){let (Constant::Float(a),Constant::Float(b))=(a,b)else{panic!("scalar")};assert!((b-(0.4-0.6*a)).abs()<1e-6);}
  p["textureDrafts"]["bindings"][0]["repeatMm"]=json!(300.0);
  let mapped=StaticGraphImage::new(&p,&p["textureDrafts"]["bindings"][0]).unwrap();assert_eq!(mapped.key,image.key);
  p["textureDrafts"]["bindings"][0]["channels"]=json!("r");assert_ne!(StaticGraphImage::new(&p,&p["textureDrafts"]["bindings"][0]).unwrap().key,image.key);
  let mut private=graph;private.nodes[0].operation=Operator::StaticImage{source_id:image.key,field_type:FieldKind::Scalar};assert!(private.validate(&BTreeSet::from(["user:source","user:result"]),&BTreeSet::new(),&BTreeSet::new()).is_err());
  private.nodes[0].operation=Operator::BindingSample{field_type:FieldKind::Scalar,factor:0.5,bias:0.};assert!(private.validate(&BTreeSet::from(["user:source","user:result"]),&BTreeSet::new(),&BTreeSet::new()).is_err());
 }

 #[test]
 fn s156_static_image_domains_preserve_exact_channels(){
  use rw_material_system::project_textures::{WorkspaceTextureSource,workspace_asset_from_png};
  let fixture=|channels:u32,depth:u32,raw:&[u8],semantic:&str,input:&str,lane:&str|{
   let png=rw_texture_engine::encode_import_samples(2,1,channels,depth,raw).unwrap();
   let asset=workspace_asset_from_png(&png,&WorkspaceTextureSource{bundle_key:"a".repeat(64),output:"image".into(),semantic:semantic.into(),encoding:format!("png{depth}.c{channels}")}).unwrap();
   let p=json!({"textureDrafts":{"assets":[asset],"bindings":[{"materialId":"user:fixture","input":input,"assetId":asset.id,"channels":lane,"repeatMm":100.0}]}});
   let image=StaticGraphImage::new(&p,&p["textureDrafts"]["bindings"][0]).unwrap();let plan=image.plan(&png,||false).unwrap();let f=rw_texture_engine::evaluate_admitted_fields(&plan,32*1024*1024,||false).unwrap();f.fields()[0].pixels().to_vec()
  };
  let r=fixture(1,16,&[0x12,0x34,0xab,0xcd],"importData","specular_roughness","r");assert!((r[0][0]-4660./65535.).abs()<1e-6);assert!((r[1][0]-43981./65535.).abs()<1e-6);
  let c=fixture(4,8,&[128,0,255,0,128,0,255,255],"importColor","base_color","rgb");assert_eq!(c[0],c[1]);assert!((c[0][0]-0.2158605).abs()<1e-6);assert_eq!(c[0][2],1.);
  let n=fixture(3,8,&[128,128,255,128,128,255],"importData","geometry_normal","rgb");assert!(n.iter().all(|v|v[2]>0.999&&((v[0]*v[0]+v[1]*v[1]+v[2]*v[2])-1.).abs()<1e-5));
 }

 #[test]
 fn s157_local_image_lease_and_binding_modifiers(){
  use rw_material_system::project_textures::import_png_bytes_with_axes;
  let png=rw_texture_engine::encode_import_samples(2,1,1,8,&[32,224]).unwrap();
  let (asset,_)=import_png_bytes_with_axes(&png,"specular_roughness","r",100.,None,None,None,None).unwrap();
  let mut p=json!({"textureDrafts":{"assets":[asset],"bindings":[{"materialId":"user:fixture","input":"specular_roughness","assetId":asset.id,"channels":"r","repeatMm":100.,"valueTransform":{"factor":0.7,"bias":0.1,"invert":false}}]}});
  let image=StaticGraphImage::new(&p,&p["textureDrafts"]["bindings"][0]).unwrap();
  let plan=image.local_plan(||false).unwrap();assert_eq!(plan.selected_output("image"),Some(("data","data16.r","F.float")));
  assert!(image.local_plan(||true).is_err());
  let fields=rw_texture_engine::evaluate_admitted_fields(&plan,32*1024*1024,||false).unwrap();
  assert!((fields.fields()[0].pixels()[0][0]-32./255.).abs()<1e-6); // source pixels unchanged
  assert!(matches!(image.sample_operation().unwrap(),Operator::BindingSample{field_type:FieldKind::Scalar,..}));
  p["textureDrafts"]["bindings"][0]["valueTransform"]["factor"]=json!(0.3);
  assert_eq!(image.key,StaticGraphImage::new(&p,&p["textureDrafts"]["bindings"][0]).unwrap().key);
  p["textureDrafts"]["assets"][0]["imageSha256"]=json!("0".repeat(64));
  assert!(StaticGraphImage::new(&p,&p["textureDrafts"]["bindings"][0]).is_err());
 }


 #[test]
 fn s169_authored_physical_range_selected_uniform_and_preview_fence(){
  use rw_material_system::material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA};
  let mut p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{"coat_ior":1.2},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("number",Operator::Float{value:0.25}),node("range",Operator::BundlePhysicalRange{semantic:"coat_ior".into(),start:[1.0,0.,0.],end:[2.0,0.,0.]})],edges:vec![edge("operator/number","value","operator/range","value"),edge("operator/range","material","material/user:result","bundle")]};
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();let live=SceneGeneratorSources::default();
  let (_,profile)=lower_reachable_semantic(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into())).unwrap();assert_eq!(profile.unwrap()["properties"]["coat_ior"],json!(1.25));
  let read=graph_surface_readback(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into())).unwrap();let receipt=graph_surface_inspection(read,&BTreeMap::new(),None).unwrap();let row=receipt["surface"]["effective"].as_array().unwrap().iter().find(|r|r["semantic"]=="coat_ior").unwrap();assert_eq!(row["source"]["value"],json!(1.25));assert_eq!(row["provenance"],"BUNDLE");
  p["userMaterials"][0]["surface"]["groupModes"]["property:coat_ior"]=json!("OFF");
  let (_,profile)=lower_reachable_semantic(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into())).unwrap();assert_ne!(profile.unwrap()["properties"]["coat_ior"],json!(1.25));
  graph.edges.push(edge("operator/number","value","material/user:mg-value-preview","specular_roughness"));
  let mut request=rw_texture_compiler::PhysicalReferenceRequest{semantic:"coat_ior".into(),start:[1.,0.,0.],end:[2.,0.,0.],mode:rw_texture_compiler::PhysicalReferenceMode::PostSample,mip:0};
  assert!(verify_authored_range_preview(&graph,"range",&request,"V.scalar").is_ok());request.end[0]=3.;assert!(verify_authored_range_preview(&graph,"range",&request,"V.scalar").is_err());request.end[0]=2.;graph.edges.last_mut().unwrap().from.node="operator/other".into();assert!(verify_authored_range_preview(&graph,"range",&request,"V.scalar").is_err());
 }

 #[test]
 fn pcs_material_f1_auxiliary_blend_selective_typed_roots(){
  use rw_material_system::{material_graph::{CompositionNode,CompositionEdge,CompositionConversion,UNIFIED_SCHEMA},material_ir::PlanValue};
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let live=SceneGeneratorSources::default();
  let make=|semantic:&str,a:Operator,b:Operator|UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("a",a),node("b",b),node("ma",Operator::BundleMap{semantic:semantic.into()}),node("mb",Operator::BundleMap{semantic:semantic.into()}),node("mask",Operator::MaskValue{value:0.25}),node("blend",Operator::Blend),node("split",Operator::BundleSplit{keys:vec![semantic.into()]})],edges:vec![edge("operator/a","value","operator/ma","value"),edge("operator/b","value","operator/mb","value"),edge("operator/ma","material","operator/blend","base"),edge("operator/mb","material","operator/blend","top"),edge("operator/mask","value","operator/blend","mask"),edge("operator/blend","material","operator/split","material")]};
  let lower=|graph:&UnifiedGraph,key:&str|->Result<(Constant,String),String>{
   let mut no_binding=|_:&GeneratorInstance,_:SampleRequest<'_>|Err("discarded Generator".into());
   let mut l=Lower{graph,project:&p,live:&live,binding:&mut no_binding,builtins:BTreeMap::new(),nodes:vec![],edges:vec![],cache:BTreeMap::new(),op_ids:BTreeMap::new(),shapes:BTreeMap::new(),lane_cache:BTreeMap::new(),uniform_cache:BTreeMap::new(),mask_cache:BTreeMap::new()};
   let endpoint=l.resolve(&Endpoint::new("operator/split",key),0)?;
   let doc=projected_document("user:result","aux_blend",l.nodes,l.edges,[endpoint.node.as_str()])?;
   if !demand(&doc).is_empty(){return Err("unexpected Generator demand".into());}
   let plan=doc.plan_roots("user:result",&BTreeMap::from([("aux".into(),endpoint)]),&BTreeMap::new(),||false).map_err(diag)?;
   let result=&plan.nodes()[plan.roots()["aux"]];
   match result.value(){PlanValue::Constant(v)=>Ok((*v,result.identity().to_owned())),_=>Err("expected Uniform".into())}
  };
  for key in ["rw.generator.mask/1","rw.generator.mask/1:paint"]{
   let g=make(key,Operator::MaskValue{value:0.25},Operator::MaskValue{value:0.75});g.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();assert_eq!(lower(&g,key).unwrap().0,Constant::Mask(0.375));
  }
  for key in ["rw.generator.data/1","rw.generator.ao/1:seam"]{
   let g=make(key,Operator::Float{value:0.25},Operator::Float{value:0.75});g.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();assert_eq!(lower(&g,key).unwrap().0,Constant::Float(0.375));
  }
  for key in ["rw.generator.color/1","rw.generator.emissionColor/1:label"]{
   let g=make(key,Operator::Color{value:[0.,0.5,1.]},Operator::Color{value:[1.,0.5,0.]});g.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();assert_eq!(lower(&g,key).unwrap().0,Constant::Color([0.25,0.5,0.75]));
  }
  let key="rw.generator.normalTS/1:panel";let g=make(key,Operator::Normal{value:[0.,0.,1.]},Operator::Normal{value:[1.,0.,0.]});g.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();let Constant::Normal(v)=lower(&g,key).unwrap().0 else{panic!("expected normal")};assert!((v[0]-0.31622777).abs()<1e-6&&(v[2]-0.9486833).abs()<1e-6);
  // Every auxiliary carrier survives explicit role -> base -> role routing.
  for (key,a,b) in [
   ("rw.generator.mask/1:paint",Operator::MaskValue{value:0.25},Operator::MaskValue{value:0.75}),
   ("rw.generator.data/1:dirt",Operator::Float{value:0.25},Operator::Float{value:0.75}),
   ("rw.generator.ao/1:seam",Operator::Float{value:0.25},Operator::Float{value:0.75}),
   ("rw.generator.color/1:panel",Operator::Color{value:[0.,0.5,1.]},Operator::Color{value:[1.,0.5,0.]}),
   ("rw.generator.emissionColor/1:label",Operator::Color{value:[0.,0.5,1.]},Operator::Color{value:[1.,0.5,0.]}),
   ("rw.generator.normalTS/1:panel",Operator::Normal{value:[0.,0.,1.]},Operator::Normal{value:[1.,0.,0.]})]{
   let mut g=make(key,a,b);let expected=lower(&g,key).unwrap();let base=key.split_once(':').unwrap().0;let alias=format!("{base}:alias");
   g.nodes.push(node("unrole",Operator::BundleRoute{routes:BTreeMap::from([(base.into(),key.into())])}));
   g.nodes.push(node("rerole",Operator::BundleRoute{routes:BTreeMap::from([(alias.clone(),base.into())])}));
   g.nodes.iter_mut().find(|n|n.id=="split").unwrap().operation=Operator::BundleSplit{keys:vec![alias.clone()]};
   g.edges.retain(|e|e.to.node!="operator/split");g.edges.extend([edge("operator/blend","material","operator/unrole","material"),edge("operator/unrole","material","operator/rerole","material"),edge("operator/rerole","material","operator/split","material")]);
   g.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();assert_eq!(lower(&g,&alias).unwrap(),expected);
   g.nodes.iter_mut().find(|n|n.id=="unrole").unwrap().operation=Operator::BundleRoute{routes:BTreeMap::from([(base.into(),format!("{base}:missing"))])};assert!(lower(&g,&alias).is_err());
  }
  // Selected auxiliary can drive an actual Surface through an ordinary Split.
  // A missing unselected auxiliary source must not poison unrelated roughness.
  let key="rw.generator.data/1:mask";let mut g=make(key,Operator::Float{value:0.25},Operator::Float{value:0.75});
  g.edges.push(edge("operator/split",key,"material/user:result","specular_roughness"));
  let (doc,_,named)=lower_reachable_named(&g,&p,"user:result",&live,&mut |_,_|Err("discarded Generator".into())).unwrap();assert!(named.is_empty());let ir=doc.plan_instance("user:result",&BTreeMap::new(),||false).unwrap();assert_eq!(ir.nodes()[ir.roots()["specular_roughness"]].value(),&PlanValue::Constant(Constant::Float(0.375)));
  let id=format!("gi_{}","a".repeat(32));let generator=format!("generator/{id}");g.edges.retain(|e|e.to.node!="operator/mb");g.nodes.retain(|n|n.id!="b");g.edges.push(CompositionEdge{from:Endpoint::new(&generator,"raw:F.float:roughness"),to:Endpoint::new("operator/mb","value"),conversion:Some(CompositionConversion{policy:"fieldSample@1".into(),channel:None})});
  g.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).unwrap();assert!(lower(&g,key).is_err());
  // A proved computed zero selects the valid source without a lease.
  g.nodes.iter_mut().find(|n|n.id=="mask").unwrap().operation=Operator::MaskValue{value:1.};g.nodes.push(node("invert",Operator::Invert));g.edges.iter_mut().find(|e|e.to.node=="operator/blend"&&e.to.port=="mask").unwrap().from=Endpoint::new("operator/invert","mask");g.edges.push(edge("operator/mask","value","operator/invert","a"));assert_eq!(lower(&g,key).unwrap().0,Constant::Float(0.25));
  g.nodes.iter_mut().find(|n|n.id=="mask").unwrap().operation=Operator::MaskValue{value:0.};assert!(lower(&g,key).is_err());
  // Consuming only the canonical Bundle lane never evaluates that invalid aux.
  g.edges.retain(|e|e.to.node!="material/user:result");g.nodes.push(node("surface",Operator::BundleUniform{properties:BTreeMap::from([("specular_roughness".into(),json!(0.625))])}));g.nodes.push(node("join",Operator::BundleCombine));g.edges.extend([edge("operator/blend","material","operator/join","a"),edge("operator/surface","material","operator/join","b"),edge("operator/join","material","material/user:result","bundle")]);
  let read=graph_surface_readback(&g,&p,"user:result",&live,&mut |_,_|Err("unused Generator".into())).unwrap();assert!(read.demand().is_empty());let (doc,_,named)=lower_reachable_named(&g,&p,"user:result",&live,&mut |_,_|Err("unused Generator".into())).unwrap();assert!(named.is_empty()&&demand(&doc).is_empty());let plan=doc.plan_instance("user:result",&BTreeMap::new(),||false).unwrap();assert_eq!(plan.nodes()[plan.roots()["specular_roughness"]].value(),&PlanValue::Constant(Constant::Float(0.625)));
 }
 #[test]
 fn pcs_material_f1_physical_uniform_spatial_blends(){
  use rw_material_system::{material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA,named_property_root},material_ir::{self,GeometrySelector,GeometryDomain,GeometryProjection}};
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let pairs=[("specular_weight",[1.25,0.,0.],[0.5,0.,0.]),("emission_luminance",[180.,0.,0.],[1200.,0.,0.]),("emission_color",[4.,2.,1.],[0.5,5.,1.]),("thin_film_thickness",[0.6,0.,0.],[0.12,0.,0.])];
  let uniform=|top:bool|Operator::BundleUniform{properties:pairs.iter().map(|(key,a,b)|{let v=if top{b}else{a};((*key).into(),if *key=="emission_color"{json!(v)}else{json!(v[0])})}).collect()};
  let selector=GeometrySelector{uid:"paint".into(),domain:GeometryDomain::Corner,projection:GeometryProjection::Mask};
  let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("a",uniform(false)),node("b",uniform(true)),node("mask",Operator::GeometryAttribute{selector:selector.clone()}),node("blend",Operator::Blend)],edges:vec![edge("operator/a","material","operator/blend","base"),edge("operator/b","material","operator/blend","top"),edge("operator/mask","value","operator/blend","mask"),edge("operator/blend","material","material/user:result","bundle")]};
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();let live=SceneGeneratorSources::default();
  let lower=|g:&UnifiedGraph|lower_reachable_with_physical(g,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into()),true);
  let (doc,_,named,ranges)=lower(&graph).unwrap();assert_eq!(ranges.len(),4);assert!(demand(&doc).is_empty());
  let plan=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();let weights=[0.,0.25,0.5,0.75,1.];let points=[[0.,0.];5];
  let read=graph_surface_readback(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into())).unwrap();
  for (key,a,b) in pairs{let root=named_property_root(key);let range=ranges[key];assert_eq!(range.endpoints(),(a,b));assert_eq!(read.roots[key].as_ref().unwrap().physical_range,Some(range));
   let entry=smart_bundle::Entry::map_physical_range(range,&plan,&root).unwrap();assert_eq!(entry.physical_root().unwrap().2,range);assert!(entry.ir_root().is_none());
   let values=material_ir::evaluate_context_points(&plan,&root,&points,&BTreeMap::new(),|i,q|{assert_eq!(q,&selector);Ok([weights[i],0.,0.,1.])},||false).unwrap();
   for (v,t) in values.into_iter().zip(weights){let normalized=match v{Constant::Float(x)=>[x,0.,0.,1.],Constant::Color(x)=>[x[0],x[1],x[2],1.],_=>panic!("physical scalar/RGB")};let actual=range.map_pixel(normalized).unwrap();for i in 0..if range.field().is_rgb(){3}else{1}{let expected=(1.-f64::from(t))*a[i]+f64::from(t)*b[i];assert!((f64::from(actual[i])-expected).abs()<=expected.abs().max(1.)*1e-6);}}
  }
  // A nested, actually normalized Uniform blend retains the old normalized
  // carrier when the outer mask is spatial; no dimensional reinterpretation.
  let mut narrow=graph.clone();for n in &mut narrow.nodes{if let Operator::BundleUniform{properties}=&mut n.operation{properties.clear();properties.insert("specular_weight".into(),json!(if n.id=="a"{0.25}else{0.75}));}}
  narrow.nodes.push(node("low",Operator::BundleUniform{properties:BTreeMap::from([("specular_weight".into(),json!(0.5))])}));narrow.nodes.push(node("inner",Operator::Blend));
  narrow.edges.iter_mut().find(|e|e.to.node=="operator/blend"&&e.to.port=="base").unwrap().from=Endpoint::new("operator/inner","material");narrow.edges.extend([edge("operator/a","material","operator/inner","base"),edge("operator/low","material","operator/inner","top")]);
  narrow.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();let (doc,_,named,ranges)=lower(&narrow).unwrap();assert!(ranges.is_empty());let root=named_property_root("specular_weight");let plan=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();let vals=material_ir::evaluate_context_points(&plan,&root,&points,&BTreeMap::new(),|i,_|Ok([weights[i],0.,0.,1.]),||false).unwrap();for (v,t) in vals.into_iter().zip(weights){let Constant::Float(v)=v else{panic!("normalized scalar")};assert!((v-((1.-t)*0.375+t*0.75)).abs()<1e-6);}
  let read=graph_surface_readback(&narrow,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into())).unwrap();assert_eq!(read.roots["specular_weight"].as_ref().unwrap().physical_range,None);
  // One unsupported structural/medium interpolation must still reject when selected.
  for (id,v) in [("a",1.4),("b",1.8)]{let n=graph.nodes.iter_mut().find(|n|n.id==id).unwrap();let Operator::BundleUniform{properties}=&mut n.operation else{panic!("uniform")};properties.insert("coat_ior".into(),json!(v));}
  assert!(lower(&graph).is_err());
  // Excluding that property avoids its evaluation and retains the four ranges.
  graph.nodes.push(node("filter",Operator::BundleFilter{keys:vec!["coat_ior".into()],allow:false}));graph.edges.pop();graph.edges.extend([edge("operator/blend","material","operator/filter","material"),edge("operator/filter","material","material/user:result","bundle")]);assert_eq!(lower(&graph).unwrap().3.len(),4);
 }
 #[test]
 fn pcs_material_f1_physical_rgb_independent_ranges(){
  use rw_material_system::{material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA,named_property_root},material_ir::{self,GeometrySelector,GeometryDomain,GeometryProjection},property_pipeline::{self,PreparedSource}};
  use rw_texture_compiler::{PhysicalField,PhysicalRange};
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let selector=|uid:&str,projection|GeometrySelector{uid:uid.into(),domain:GeometryDomain::Corner,projection};
  let a0=[1.,9.,2.];let a1=[5.,3.,2.];let b0=[4.,0.5,2.];let b1=[8.,8.,2.];
  let a=PhysicalRange::new(PhysicalField::EmissionColor,a0,a1).unwrap();let b=PhysicalRange::new(PhysicalField::EmissionColor,b0,b1).unwrap();
  let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("left",Operator::GeometryAttribute{selector:selector("left",GeometryProjection::Rgb)}),node("right",Operator::GeometryAttribute{selector:selector("right",GeometryProjection::Rgb)}),node("mask",Operator::GeometryAttribute{selector:selector("mask",GeometryProjection::Mask)}),node("a",Operator::BundlePhysicalRange{semantic:"emission_color".into(),start:a0,end:a1}),node("b",Operator::BundlePhysicalRange{semantic:"emission_color".into(),start:b0,end:b1}),node("blend",Operator::Blend)],edges:vec![edge("operator/left","value","operator/a","value"),edge("operator/right","value","operator/b","value"),edge("operator/a","material","operator/blend","base"),edge("operator/b","material","operator/blend","top"),edge("operator/mask","value","operator/blend","mask"),edge("operator/blend","material","material/user:result","bundle")]};
  let live=SceneGeneratorSources::default();let users=BTreeSet::from(["user:result"]);let empty=BTreeSet::new();let root=named_property_root("emission_color");
  let inputs=[[0.,0.,0.],[1.,1.,1.],[0.2,0.7,0.1],[0.85,0.15,0.6]];let masks=[0.,0.25,0.6,1.];
  let mut points=Vec::new();for _ in &inputs{for _ in &inputs{for _ in &masks{points.push([0.,0.]);}}}
  let values=|g:&UnifiedGraph,left:PhysicalRange,right:PhysicalRange|{
   g.validate(&users,&empty,&empty).unwrap();
   let (doc,profile,named,ranges)=lower_reachable_with_physical(g,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into()),true).unwrap();
   let range=ranges["emission_color"];assert_eq!(ranges.len(),1);assert!(demand(&doc).is_empty());
   let plan=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();
   assert_eq!(material_ir::root_route(&plan,&root).unwrap(),material_ir::RootRoute::Dynamic);
   let binding=BTreeMap::from([("emission_color".into(),root.clone())]);let prepared=property_pipeline::prepare_surface_with_physical_ranges(&profile.unwrap(),&plan,&binding,&ranges).unwrap();
   assert!(matches!(&prepared.get("emission_color").unwrap().source,PreparedSource::PhysicalDynamic{range:r,..} if *r==range));
   let read=graph_surface_readback(g,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into())).unwrap();assert_eq!(read.roots["emission_color"].as_ref().unwrap().physical_range,Some(range));
   let rgb=|v:[f32;3]|[v[0],v[1],v[2],1.];
   let output=material_ir::evaluate_context_points(&plan,&root,&points,&BTreeMap::new(),|i,q|Ok(match q.uid.as_str(){"left"=>rgb(inputs[i/16]),"right"=>rgb(inputs[(i/4)%4]),"mask"=>[masks[i%4],0.,0.,1.],_=>panic!("unexpected demand")}),||false).unwrap();
   for (i,v) in output.into_iter().enumerate(){let Constant::Color(v)=v else{panic!("RGB root")};let actual=range.map_pixel(rgb(v)).unwrap();let a=left.map_pixel(rgb(inputs[i/16])).unwrap();let b=right.map_pixel(rgb(inputs[(i/4)%4])).unwrap();let w=f64::from(masks[i%4]);for j in 0..3{let expected=(1.-w)*f64::from(a[j])+w*f64::from(b[j]);assert!((f64::from(actual[j])-expected).abs()<=expected.abs().max(1.)*2e-6,"channel {j}: {:?} expected {expected}",actual);}}
   // CPU rebase is deliberately not a new VM opcode or a target admission.
   let demands=plan.geometry_demands(&root).unwrap();assert_eq!(material_ir::renderer_poc::lower_geometry_root(&plan,&root,&demands,||false).err().unwrap().code,"MAT_GPU_ROUTE");
   range
  };
  assert_eq!(values(&graph,a,b).endpoints(),([1.,0.5,2.],[8.,9.,2.]));
  // Common affine subtraction loses the reversed low endpoint (1e-8
  // normalized); the existing endpoint IR preserves it without a new opcode.
  let hdr_a=PhysicalRange::new(PhysicalField::EmissionColor,[1e8;3],[1.;3]).unwrap();let hdr_b=PhysicalRange::new(PhysicalField::EmissionColor,[0.;3],[1e8;3]).unwrap();
  let mut hdr_graph=graph.clone();
  for (id,r) in [("a",hdr_a),("b",hdr_b)]{let (start,end)=r.endpoints();hdr_graph.nodes.iter_mut().find(|n|n.id==id).unwrap().operation=Operator::BundlePhysicalRange{semantic:"emission_color".into(),start,end};}
  assert_eq!(values(&hdr_graph,hdr_a,hdr_b).endpoints(),([0.;3],[1e8;3]));
  // Ordinary normalized sampled RGB has exact 0..1 physical magnitude, not
  // the other branch's HDR range. Keep it with explicit dimensional metadata.
  graph.nodes.iter_mut().find(|n|n.id=="b").unwrap().operation=Operator::BundleMap{semantic:"emission_color".into()};
  let normalized=PhysicalRange::new(PhysicalField::EmissionColor,[0.;3],[1.;3]).unwrap();
  assert_eq!(values(&graph,a,normalized).endpoints(),([0.;3],[5.,9.,2.]));
  // Conversely, a wide constant mixed with a normalized source is physical,
  // including when the mask is spatial. No source reinterpretation.
  graph.nodes.iter_mut().find(|n|n.id=="a").unwrap().operation=Operator::BundleUniform{properties:BTreeMap::from([("emission_color".into(),json!([4.,0.5,2.]))])};graph.edges.retain(|e|e.to.node!="operator/a");
  let constant=PhysicalRange::new(PhysicalField::EmissionColor,[4.,0.5,2.],[4.,0.5,2.]).unwrap();
  assert_eq!(values(&graph,constant,normalized).endpoints(),([0.;3],[4.,1.,2.]));
  // Literal endpoint selection retains the exact original carrier; no
  // synthetic physical range, source evaluation or range widening.
  graph.nodes.iter_mut().find(|n|n.id=="mask").unwrap().operation=Operator::MaskValue{value:0.};
  let (_,profile,named,ranges)=lower_reachable_with_physical(&graph,&p,"user:result",&live,&mut |_,_|Err("discarded source".into()),true).unwrap();assert!(ranges.is_empty()&&named.is_empty());assert_eq!(profile.unwrap()["properties"]["emission_color"],json!([4.,0.5,2.]));
  graph.nodes.iter_mut().find(|n|n.id=="mask").unwrap().operation=Operator::MaskValue{value:1.};
  let (_,_,named,ranges)=lower_reachable_with_physical(&graph,&p,"user:result",&live,&mut |_,_|Err("discarded source".into()),true).unwrap();assert!(ranges.is_empty()&&named.contains_key("emission_color"));
  // Independent transforms are not admitted by the authored graph validator.
  graph.nodes.iter_mut().find(|n|n.id=="right").unwrap().operation=Operator::RgbRebase{start:[0.;3],end:[1.,0.5,0.25]};assert!(graph.validate(&users,&empty,&empty).is_err());
 }
 #[test]
 fn pcs_material_f1_physical_split_normalized_consumers(){
  use rw_material_system::{material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA,named_property_root},material_ir::{self,GeometrySelector,GeometryDomain,GeometryProjection},property_pipeline::{self,PreparedSource}};
  use rw_texture_compiler::{PhysicalField,PhysicalRange};
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let live=SceneGeneratorSources::default();let users=BTreeSet::from(["user:result"]);let empty=BTreeSet::new();
  let points=[[0.,0.];5];let t=[0.,0.125,0.5,0.875,1.];
  for (field,projection,a,b) in [(PhysicalField::SpecularWeight,GeometryProjection::Red,[0.8,0.,0.],[0.2,0.,0.]),(PhysicalField::EmissionColor,GeometryProjection::Rgb,[0.2,0.9,0.5],[0.8,0.1,0.5])]{
   let key=field.semantic();let port=format!("property:{key}");let root=named_property_root(key);let range=PhysicalRange::new(field,a,b).unwrap();
   let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("source",Operator::GeometryAttribute{selector:GeometrySelector{uid:"paint".into(),domain:GeometryDomain::Corner,projection}}),node("range",Operator::BundlePhysicalRange{semantic:key.into(),start:a,end:b}),node("split",Operator::BundleSplit{keys:vec![key.into()]})],edges:vec![edge("operator/source","value","operator/range","value"),edge("operator/range","material","operator/split","material"),edge("operator/split",key,"material/user:result",port.as_str())]};
   for remap in [false,true]{
    if remap{graph.edges.pop();graph.nodes.push(node("map",Operator::BundleMap{semantic:key.into()}));graph.edges.extend([edge("operator/split",key,"operator/map","value"),edge("operator/map","material","material/user:result","bundle")]);}
    graph.validate(&users,&empty,&empty).unwrap();
    let (doc,profile,named,ranges)=lower_reachable_with_physical(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into()),true).unwrap();assert!(ranges.is_empty());
    let plan=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();
    let bindings=BTreeMap::from([(key.to_owned(),root.clone())]);let prepared=property_pipeline::prepare_surface_with_physical_ranges(&profile.unwrap(),&plan,&bindings,&ranges).unwrap();assert!(matches!(&prepared.get(key).unwrap().source,PreparedSource::Dynamic{..}));
    let read=graph_surface_readback(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into())).unwrap();assert_eq!(read.roots[key].as_ref().unwrap().physical_range,None);
    let bindings=[GeometrySelector{uid:"paint".into(),domain:GeometryDomain::Corner,projection:GeometryProjection::Rgb}];
    let program=material_ir::renderer_poc::lower_geometry_root(&plan,&root,&bindings,||false);
    // The existing scalar affine VM is reusable; independent RGB rebases
    // must not silently become a GPU program before that opcode is qualified.
    if field.is_rgb(){assert!(program.is_err());}else{let program=program.unwrap();assert_eq!(program.instructions().last().unwrap().meta()[0],11);}
    let values=material_ir::evaluate_context_points(&plan,&root,&points,&BTreeMap::new(),|i,q|{assert_eq!(q.uid,"paint");Ok(if field.is_rgb(){[t[i],1.-t[i],t[i],1.]}else{[t[i],0.,0.,1.]})},||false).unwrap();
    for (i,v) in values.into_iter().enumerate(){let expected=range.map_pixel(if field.is_rgb(){[t[i],1.-t[i],t[i],1.]}else{[t[i],0.,0.,1.]}).unwrap();match v{Constant::Float(x) if !field.is_rgb()=>assert!((x-expected[0]).abs()<1e-6),Constant::Color(x) if field.is_rgb()=>for j in 0..3{assert!((x[j]-expected[j]).abs()<1e-6)},_=>panic!("normalized outlet type")}}
   }
   // Wide physical values remain valid as dimensional Bundles, but the
   // normalized socket must never return the coefficient or clip the value.
   graph.nodes.iter_mut().find(|n|n.id=="range").unwrap().operation=Operator::BundlePhysicalRange{semantic:key.into(),start:a,end:if field.is_rgb(){[2.,0.1,0.5]}else{[1.2,0.,0.]}};
   let error=lower_reachable_with_physical(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into()),true).err().unwrap();assert_eq!(error,"SMART_GRAPH_SPLIT_PHYSICAL_DOMAIN");
   graph.edges.retain(|e|e.to.node!="material/user:result");graph.edges.push(edge("operator/range","material","material/user:result","bundle"));
   let (_,_,_,ranges)=lower_reachable_with_physical(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into()),true).unwrap();assert_eq!(ranges[key].field(),field);
  }
  assert!(physical_unit_rebase(PhysicalRange::new(PhysicalField::EmissionLuminance,[0.,0.,0.],[1.,0.,0.]).unwrap(),"emission_luminance").is_err());
  assert!(physical_unit_rebase(PhysicalRange::new(PhysicalField::SpecularWeight,[0.,0.,0.],[1.,0.,0.]).unwrap(),"emission_color").is_err());
 }
 #[test]
 fn pcs_material_f1_explicit_ior_parameter_blend(){
  use rw_material_system::{material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA,named_property_root},material_ir::{self,GeometrySelector,GeometryDomain,GeometryProjection},property_pipeline::{self,PreparedSource}};
  use rw_texture_compiler::{PhysicalField,PhysicalRange};
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let live=SceneGeneratorSources::default();let users=BTreeSet::from(["user:result"]);let empty=BTreeSet::new();let points=[[0.,0.];5];let t=[0.,0.25,0.5,0.75,1.];
  for field in [PhysicalField::SpecularIor,PhysicalField::CoatIor]{
   let key=field.semantic();let root=named_property_root(key);
   let selector=|uid:&str,projection|GeometrySelector{uid:uid.into(),domain:GeometryDomain::Corner,projection};
   let range=|start:f64,end:f64|Operator::BundlePhysicalRange{semantic:key.into(),start:[start,0.,0.],end:[end,0.,0.]};
   let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("left",Operator::GeometryAttribute{selector:selector("left",GeometryProjection::Red)}),node("right",Operator::GeometryAttribute{selector:selector("right",GeometryProjection::Red)}),node("mask",Operator::GeometryAttribute{selector:selector("mask",GeometryProjection::Mask)}),node("a",range(1.2,2.1)),node("b",range(2.8,1.4)),node("blend",Operator::Blend)],edges:vec![edge("operator/left","value","operator/a","value"),edge("operator/right","value","operator/b","value"),edge("operator/a","material","operator/blend","base"),edge("operator/b","material","operator/blend","top"),edge("operator/mask","value","operator/blend","mask"),edge("operator/blend","material","material/user:result","bundle")]};
   // Explicit range + explicit range and explicit range + Uniform parameter.
   for constant in [false,true]{
    if constant{graph.nodes.iter_mut().find(|n|n.id=="b").unwrap().operation=Operator::BundleUniform{properties:BTreeMap::from([(key.into(),json!(1.6))])};graph.edges.retain(|e|e.to.node!="operator/b");}
    graph.validate(&users,&empty,&empty).unwrap();
    let (doc,profile,named,ranges)=lower_reachable_with_physical(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into()),true).unwrap();let mapped=ranges[key];assert!(mapped.ordinary_specular());
    let plan=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();let bindings=BTreeMap::from([(key.to_owned(),root.clone())]);let prepared=property_pipeline::prepare_surface_with_physical_ranges(&profile.unwrap(),&plan,&bindings,&ranges).unwrap();assert!(matches!(&prepared.get(key).unwrap().source,PreparedSource::PhysicalDynamic{range:r,..} if *r==mapped));
    let read=graph_surface_readback(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into())).unwrap();assert_eq!(read.roots[key].as_ref().unwrap().physical_range,Some(mapped));
    let mut selectors=vec![selector("left",GeometryProjection::Rgb),selector("mask",GeometryProjection::Mask)];if !constant{selectors.push(selector("right",GeometryProjection::Rgb));}
    let vm=material_ir::renderer_poc::lower_geometry_physical(&plan,&root,mapped,&selectors,||false).unwrap();let terminal=vm.instructions().last().unwrap();
    let (lo,hi)=mapped.endpoints();assert_eq!(terminal.meta()[0],12);assert_eq!(terminal.meta()[1],if field==PhysicalField::CoatIor{4}else{5});assert_eq!(&terminal.bits()[..2],&[(lo[0] as f32).to_bits(),(hi[0] as f32).to_bits()]);
    let bank=material_ir::renderer_poc::pack_geometry_programs(&BTreeMap::from([((0,field as u32),vm)])).unwrap().unwrap();assert!(bank.sources().is_empty());assert_eq!(bank.properties().len(),1);assert_eq!(bank.properties()[&(0,field as u32)],0);
    let values=material_ir::evaluate_context_points(&plan,&root,&points,&BTreeMap::new(),|i,q|Ok([match q.uid.as_str(){"left"=>t[i],"right"=>1.-t[i],"mask"=>t[i],_=>panic!("unexpected demand")},0.,0.,1.]),||false).unwrap();
    for (i,value) in values.into_iter().enumerate(){let Constant::Float(v)=value else{panic!("IOR coefficient")};let w=f64::from(t[i]);let expected=(1.-w)*(1.2+0.9*w)+w*if constant{1.6}else{2.8-1.4*(1.-w)};let actual=mapped.map_pixel([v,0.,0.,1.]).unwrap()[0];assert!((f64::from(actual)-expected).abs()<2e-6);}
   }
   // No implicit medium/structural parameter interpolation: the explicit
   // bounded ordinary range is mandatory, and an out-of-domain pair rejects.
   graph.nodes.iter_mut().find(|n|n.id=="a").unwrap().operation=range(0.9,2.1);assert!(lower_reachable_with_physical(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into()),true).is_err());
   graph.nodes.iter_mut().find(|n|n.id=="a").unwrap().operation=Operator::BundleUniform{properties:BTreeMap::from([(key.into(),json!(2.1))])};graph.edges.retain(|e|e.to.node!="operator/a");assert!(lower_reachable_with_physical(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into()),true).is_err());
   assert!(PhysicalRange::new(field,[0.9,0.,0.],[2.1,0.,0.]).is_some());
  }
 }
 #[test]
 fn pcs_material_f1_thin_film_ior_reference_blend(){
  use rw_material_system::{material_graph::{CompositionNode,CompositionEdge,UNIFIED_SCHEMA,named_property_root},material_ir::{self,GeometrySelector,GeometryDomain,GeometryProjection},property_pipeline::{self,PreparedSource}};
  use rw_texture_compiler::{PhysicalField,PhysicalRange};
  let key="thin_film_ior";let field=PhysicalField::ThinFilmIor;let root=named_property_root(key);
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let selector=|uid:&str,projection|GeometrySelector{uid:uid.into(),domain:GeometryDomain::Corner,projection};
  let range=|start:f64,end:f64|Operator::BundlePhysicalRange{semantic:key.into(),start:[start,0.,0.],end:[end,0.,0.]};
  let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("left",Operator::GeometryAttribute{selector:selector("left",GeometryProjection::Red)}),node("right",Operator::GeometryAttribute{selector:selector("right",GeometryProjection::Red)}),node("mask",Operator::GeometryAttribute{selector:selector("mask",GeometryProjection::Mask)}),node("a",range(1.2,2.1)),node("b",range(3.2,1.4)),node("blend",Operator::Blend)],edges:vec![edge("operator/left","value","operator/a","value"),edge("operator/right","value","operator/b","value"),edge("operator/a","material","operator/blend","base"),edge("operator/b","material","operator/blend","top"),edge("operator/mask","value","operator/blend","mask"),edge("operator/blend","material","material/user:result","bundle")]};
  let live=SceneGeneratorSources::default();let users=BTreeSet::from(["user:result"]);let empty=BTreeSet::new();let points=[[0.,0.];5];let t=[0.,0.25,0.5,0.75,1.];
  for constant in [false,true]{
   if constant{graph.nodes.iter_mut().find(|n|n.id=="b").unwrap().operation=Operator::BundleUniform{properties:BTreeMap::from([(key.into(),json!(1.6))])};graph.edges.retain(|e|e.to.node!="operator/b");}
   graph.validate(&users,&empty,&empty).unwrap();
   let (doc,profile,named,ranges)=lower_reachable_with_physical(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into()),true).unwrap();let mapped=ranges[key];assert_eq!(mapped.field(),field);assert!(!mapped.ordinary_specular());
   let plan=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();let bindings=BTreeMap::from([(key.to_owned(),root.clone())]);let prepared=property_pipeline::prepare_surface_with_physical_ranges(&profile.unwrap(),&plan,&bindings,&ranges).unwrap();assert!(matches!(&prepared.get(key).unwrap().source,PreparedSource::PhysicalDynamic{range:r,..} if *r==mapped));
   let read=graph_surface_readback(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into())).unwrap();assert_eq!(read.roots[key].as_ref().unwrap().physical_range,Some(mapped));
   let inspector=graph_surface_inspection(read,&BTreeMap::new(),None).unwrap();let row=inspector["surface"]["effective"].as_array().unwrap().iter().find(|v|v["semantic"]==key).unwrap();assert_eq!(row["transportScope"],"PHYSICAL_POST_SAMPLE_REFERENCE");assert_eq!(inspector["graphAdmission"]["targetQualified"],false);
   let mut selectors=vec![selector("left",GeometryProjection::Rgb),selector("mask",GeometryProjection::Mask)];if !constant{selectors.push(selector("right",GeometryProjection::Rgb));}
   assert!(material_ir::renderer_poc::lower_geometry_root(&plan,&root,&selectors,||false).is_ok());assert_eq!(material_ir::renderer_poc::lower_geometry_physical(&plan,&root,mapped,&selectors,||false).err().unwrap().code,"MAT_GPU_PHYSICAL_RANGE");
   let values=material_ir::evaluate_context_points(&plan,&root,&points,&BTreeMap::new(),|i,q|Ok([match q.uid.as_str(){"left"=>t[i],"right"=>1.-t[i],"mask"=>t[i],_=>panic!("unexpected demand")},0.,0.,1.]),||false).unwrap();
   for (i,value) in values.into_iter().enumerate(){let Constant::Float(v)=value else{panic!("IOR coefficient")};let w=f64::from(t[i]);let expected=(1.-w)*(1.2+0.9*w)+w*if constant{1.6}else{3.2-1.8*(1.-w)};let actual=mapped.map_pixel([v,0.,0.,1.]).unwrap()[0];assert!((f64::from(actual)-expected).abs()<2e-6);}
  }
  graph.nodes.iter_mut().find(|n|n.id=="mask").unwrap().operation=Operator::MaskValue{value:0.};
  let (_,_,_,ranges)=lower_reachable_with_physical(&graph,&p,"user:result",&live,&mut |_,_|Err("discarded source".into()),true).unwrap();assert_eq!(ranges[key],PhysicalRange::new(field,[1.2,0.,0.],[2.1,0.,0.]).unwrap());
  graph.nodes.iter_mut().find(|n|n.id=="mask").unwrap().operation=Operator::GeometryAttribute{selector:selector("mask",GeometryProjection::Mask)};
  graph.nodes.iter_mut().find(|n|n.id=="a").unwrap().operation=Operator::BundleUniform{properties:BTreeMap::from([(key.into(),json!(2.1))])};graph.edges.retain(|e|e.to.node!="operator/a");assert!(lower_reachable_with_physical(&graph,&p,"user:result",&live,&mut |_,_|Err("unexpected Generator".into()),true).is_err());
 }
 #[test]
 fn pcs_material_s193_literal_blend_endpoints_skip_discarded_generator(){
  use rw_material_system::{material_graph::{CompositionNode,CompositionEdge,CompositionConversion,UNIFIED_SCHEMA},material_ir::PlanValue};
  let p=rw_material_system::material_definition::hydrate_appearance(&json!({"userMaterials":[{"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}}],"assignments":[]})).unwrap();
  let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
  let id=format!("gi_{}","a".repeat(32));let generator=format!("generator/{id}");
  let a=Operator::BundleUniform{properties:BTreeMap::from([("specular_roughness".into(),json!(0.25)),("geometry_opacity".into(),json!(0.5)),("coat_ior".into(),json!(1.4)),("base_weight".into(),json!(0.8))])};
  let b=Operator::BundleUniform{properties:BTreeMap::from([("coat_ior".into(),json!(1.8)),("transmission_depth".into(),json!(125.))])};
  let sampled=|to:&str|CompositionEdge{from:Endpoint::new(&generator,"raw:F.float:roughness"),to:Endpoint::new(to,"value"),conversion:Some(CompositionConversion{policy:"fieldSample@1".into(),channel:None})};
  let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("a",a),node("b",b),node("rough",Operator::BundleMap{semantic:"specular_roughness".into()}),node("opacity",Operator::BundleMap{semantic:"geometry_opacity".into()}),node("join",Operator::BundleCombine),node("top",Operator::BundleCombine),node("mask",Operator::MaskValue{value:0.}),node("blend",Operator::Blend)],edges:vec![sampled("operator/rough"),sampled("operator/opacity"),edge("operator/rough","material","operator/join","a"),edge("operator/opacity","material","operator/join","b"),edge("operator/b","material","operator/top","a"),edge("operator/join","material","operator/top","b"),edge("operator/a","material","operator/blend","base"),edge("operator/top","material","operator/blend","top"),edge("operator/mask","value","operator/blend","mask"),edge("operator/blend","material","material/user:result","bundle")]};
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).unwrap();
  let live=SceneGeneratorSources::default();
  let lower=|g:&UnifiedGraph|lower_reachable_named(g,&p,"user:result",&live,&mut |_,_|Err("discarded Generator".into()));
  let (doc,profile,named)=lower(&graph).unwrap();assert!(demand(&doc).is_empty());assert!(named.is_empty());let profile=profile.unwrap();assert_eq!(profile["properties"]["coat_ior"],json!(1.4));assert_eq!(profile["properties"]["transmission_depth"],json!(125.));assert_eq!(profile["properties"]["geometry_opacity"],json!(0.5));
  let ir=doc.plan_instance("user:result",&BTreeMap::new(),||false).unwrap();assert_eq!(ir.nodes()[ir.roots()["specular_roughness"]].value(),&PlanValue::Constant(Constant::Float(0.25)));
  let read=graph_surface_readback(&graph,&p,"user:result",&live,&mut |_,_|Err("discarded Generator".into())).unwrap();assert!(read.demand().is_empty());let receipt=graph_surface_inspection(read,&BTreeMap::new(),None).unwrap();assert_eq!(receipt["graphScope"],"UNIFORM_READOUT");
  // A nonliteral uniform mask is evaluated by the same native IR before
  // selected values. Invert(1) retains the one-sided depth and avoids both
  // discarded Generator demands, including the named opacity.
  let mut computed=graph.clone();computed.nodes.iter_mut().find(|n|n.id=="mask").unwrap().operation=Operator::MaskValue{value:1.};
  computed.nodes.push(node("invert",Operator::Invert));computed.edges.iter_mut().find(|e|e.to.node=="operator/blend"&&e.to.port=="mask").unwrap().from=Endpoint::new("operator/invert","mask");
  computed.edges.push(edge("operator/mask","value","operator/invert","a"));
  computed.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).unwrap();
  let (doc,profile,named)=lower(&computed).unwrap();assert!(demand(&doc).is_empty());let profile=profile.unwrap();assert_eq!(profile["properties"]["coat_ior"],json!(1.4));assert_eq!(profile["properties"]["transmission_depth"],json!(125.));
  // Opacity may be represented as a named normalized root in the computed
  // mask path; verify its actual value, not one particular projection form.
  if let Some(_)=named.get("geometry_opacity") {let ir=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();assert_eq!(ir.nodes()[ir.roots()[&rw_material_system::material_graph::named_property_root("geometry_opacity")]].value(),&PlanValue::Constant(Constant::Float(0.5)));}else{assert_eq!(profile["properties"]["geometry_opacity"],json!(0.5));}
  computed.nodes.iter_mut().find(|n|n.id=="mask").unwrap().operation=Operator::MaskValue{value:0.};assert!(lower(&computed).is_err());
  // Mask 1 selects the missing Generator: no fallback to the valid base.
  graph.nodes.iter_mut().find(|n|n.id=="mask").unwrap().operation=Operator::MaskValue{value:1.};assert!(lower(&graph).is_err());
  // A local endpoint has the same semantics, without a new mask node.
  graph.edges.retain(|e|!(e.to.node=="operator/blend"&&e.to.port=="mask"));graph.nodes.retain(|n|n.id!="mask");
  graph.nodes.iter_mut().find(|n|n.id=="blend").unwrap().locals.insert("mask".into(),rw_material_system::material_graph::Value::Mask(0.));
  assert!(lower(&graph).is_ok());
 }
 #[test]
 fn pcs_material_s193_shared_physical_range_blend_preserves_typed_root(){
  use rw_material_system::{generator_sources::GeneratorAddressMode,material_graph::{CompositionNode,CompositionEdge,CompositionConversion,UNIFIED_SCHEMA,named_property_root},material_ir::{self,RootRoute}};
  let id=format!("gi_{}","a".repeat(32));let recipe_id="psl_3ujqt7wos4wxsriyjehipjuzb7ybw5yd3k7rpp7d34uibh6ytm6a";
  let raw=rw_texture_engine::builtin_recipe_source(recipe_id).unwrap();let revision=crate::procedural_texture_production::hash(raw.as_bytes())[7..].to_owned();
  let row=rw_material_system::material_definition::hydrate_row(&json!({"id":"user:result","name":"fixture","category":"Test","surface":{"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}}})).unwrap();
  let p=json!({"userMaterials":[row],"assignments":[],"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":[{"id":id,"name":"Hazard","definition":{"kind":"system","id":recipe_id,"revision":revision},"overrides":{},"seed":0,"tileSizeMm":[200,120],"width":64,"height":40}],"connections":[]}});
  let live=sources(&p).unwrap();let node=|id:&str,operation|CompositionNode{id:id.into(),operation,locals:BTreeMap::new()};let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};let generator=format!("generator/{id}");
  let sampled=|to:&str,port:&str|CompositionEdge{from:Endpoint::new(&generator,"raw:F.float:roughness"),to:Endpoint::new(to,port),conversion:Some(CompositionConversion{policy:"fieldSample@1".into(),channel:None})};
  let range=|end:f64|Operator::BundlePhysicalRange{semantic:"specular_weight".into(),start:[0.2,0.,0.],end:[end,0.,0.]};
  let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![node("a",range(0.8)),node("b",range(0.8)),node("half",Operator::Float{value:0.5}),node("scaled",Operator::ScalarMultiply),node("mask",Operator::MaskValue{value:0.25}),node("blend",Operator::Blend)],edges:vec![sampled("operator/a","value"),sampled("operator/scaled","a"),edge("operator/half","value","operator/scaled","b"),edge("operator/scaled","value","operator/b","value"),edge("operator/a","material","operator/blend","base"),edge("operator/b","material","operator/blend","top"),edge("operator/mask","value","operator/blend","mask"),edge("operator/blend","material","material/user:result","bundle")]};
  graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).unwrap();
  let sample=|i:&GeneratorInstance,c:SampleRequest<'_>|->Result<CompositionSample,String>{let SampleRequest::Raw{output,kind,..}=c else{return Err("unexpected direct binding".into())};assert_eq!(output,"roughness");Ok((kind,Operator::Metric{repeat_mm:i.tile_size_mm,rotation_deg:0.,offset_u:0.,offset_v:0.,address:GeneratorAddressMode::Clamp},None))};
  let lower=|g:&UnifiedGraph|lower_reachable_with_physical(g,&p,"user:result",&live,&mut |i,c|sample(i,c),true);
  let (doc,_,named,ranges)=lower(&graph).unwrap();let range=ranges["specular_weight"];assert_eq!(range.endpoints(),([0.2,0.,0.],[0.8,0.,0.]));assert_eq!(demand(&doc)[&id],vec![("roughness".into(),FieldKind::Scalar,None)]);
  let q=rw_texture_engine::BuiltinPreviewRequest{recipe_id:recipe_id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[200.,120.],width:64,height:40,output:"roughness".into()};let plan=rw_texture_engine::prepare_builtin_material_outputs(&q,&["roughness".into()]).unwrap();let fields=rw_texture_engine::evaluate_admitted_fields(&plan,128*1024*1024,||false).unwrap();
  let admitted=BTreeMap::from([(id.clone(),Source{requested:fields.resolved_recipe_ref().clone(),expected_generation:fields.identity().generation_sha256.clone(),fields:&fields})]);
  let ir=doc.plan_instance_with_roots("user:result",&named,&admitted,||false).unwrap();let root=named_property_root("specular_weight");assert_eq!(material_ir::root_route(&ir,&root).unwrap(),RootRoute::Dynamic);
  let entry=smart_bundle::Entry::map_physical_range(range,&ir,&root).unwrap();assert_eq!(entry.physical_root().unwrap().2,range);assert!(entry.ir_root().is_none());
  let points=[[12.,17.],[55.,82.]];let values=material_ir::evaluate_metric_points(&ir,&root,&points,&admitted,||false).unwrap();
  // Independent base root, with the same exact admitted field, is the oracle input.
  let mut base=graph.clone();base.nodes.iter_mut().find(|n|n.id=="mask").unwrap().operation=Operator::MaskValue{value:0.};let (d,_,n,_)=lower(&base).unwrap();let baseline=d.plan_instance_with_roots("user:result",&n,&admitted,||false).unwrap();let input=material_ir::evaluate_metric_points(&baseline,&root,&points,&admitted,||false).unwrap();
  for (a,b) in values.iter().zip(input){let (Constant::Float(actual),Constant::Float(x))=(*a,b) else{panic!("scalar")};let physical=range.map_pixel([actual,0.,0.,1.]).unwrap()[0];assert!((f64::from(physical)-(0.2+0.6*0.875*f64::from(x))).abs()<1e-6);}
  let read=graph_surface_readback(&graph,&p,"user:result",&live,&mut |i,c|sample(i,c)).unwrap();assert_eq!(read.roots["specular_weight"].as_ref().unwrap().physical_range,Some(range));
  graph.nodes.iter_mut().find(|n|n.id=="b").unwrap().operation=Operator::BundlePhysicalRange{semantic:"specular_weight".into(),start:[0.9,0.,0.],end:[0.1,0.,0.]};
  let (d,_,n,ranges)=lower(&graph).unwrap();let range=ranges["specular_weight"];assert_eq!(range.endpoints(),([0.1,0.,0.],[0.9,0.,0.]));
  let plan=d.plan_instance_with_roots("user:result",&n,&admitted,||false).unwrap();
  let values=material_ir::evaluate_metric_points(&plan,&root,&points,&admitted,||false).unwrap();
  let input=material_ir::evaluate_metric_points(&baseline,&root,&points,&admitted,||false).unwrap();
  for (a,b) in values.iter().zip(input){let (Constant::Float(actual),Constant::Float(x))=(*a,b) else{panic!("scalar")};let physical=range.map_pixel([actual,0.,0.,1.]).unwrap()[0];let expected=0.75*(0.2+0.6*f64::from(x))+0.25*(0.9-0.8*0.5*f64::from(x));assert!((f64::from(physical)-expected).abs()<2e-6);}
  let program=material_ir::renderer_poc::lower_root(&plan,&root,||false).unwrap();assert!(program.instructions().iter().any(|r|r.meta()[0]==11));
  // The actual Inspector and production root retain the same derived range.
  let read=graph_surface_readback(&graph,&p,"user:result",&live,&mut |i,c|sample(i,c)).unwrap();assert_eq!(read.roots["specular_weight"].as_ref().unwrap().physical_range,Some(range));
  let mut mixed=graph.clone();mixed.nodes.iter_mut().find(|n|n.id=="b").unwrap().operation=Operator::BundleUniform{properties:BTreeMap::from([("specular_weight".into(),json!(0.95))])};mixed.edges.retain(|e|!(e.to.node=="operator/b"&&e.to.port=="value"));
  let (d,_,n,ranges)=lower(&mixed).unwrap();let range=ranges["specular_weight"];assert_eq!(range.endpoints(),([0.2,0.,0.],[0.95,0.,0.]));let plan=d.plan_instance_with_roots("user:result",&n,&admitted,||false).unwrap();
  let values=material_ir::evaluate_metric_points(&plan,&root,&points,&admitted,||false).unwrap();let input=material_ir::evaluate_metric_points(&baseline,&root,&points,&admitted,||false).unwrap();
  for (a,b) in values.iter().zip(input){let (Constant::Float(actual),Constant::Float(x))=(*a,b) else{panic!("scalar")};let physical=range.map_pixel([actual,0.,0.,1.]).unwrap()[0];assert!((f64::from(physical)-(0.75*(0.2+0.6*f64::from(x))+0.25*0.95)).abs()<2e-6);}
  graph.nodes.iter_mut().find(|n|n.id=="mask").unwrap().operation=Operator::MaskValue{value:1.};let (_,_,_,selected)=lower(&graph).unwrap();assert_eq!(selected["specular_weight"].endpoints(),([0.9,0.,0.],[0.1,0.,0.]));
  // Private generated affine cannot be injected into persisted authoring.
  graph.nodes.iter_mut().find(|n|n.id=="scaled").unwrap().operation=Operator::LaneAffine{channel:Channel::Roughness,factor:0.5,bias:0.1};assert!(graph.validate(&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::from([id.as_str()])).is_err());
 }

 #[test]
 fn pcs_material_s194_physical_envelope_preserves_range_and_rejects_loss(){
  use rw_texture_compiler::{PhysicalField,PhysicalRange};
  let range=|a,b|PhysicalRange::new(PhysicalField::EmissionLuminance,[a,0.,0.],[b,0.,0.]).unwrap();
  for (a,b) in [(range(300.,1100.),range(2000.,500.)),(range(200.,200.),range(100.,300.)),(range(0.,8.),range(8.,0.))]{
   let (envelope,[PhysicalRebase::Common(fa,ba),PhysicalRebase::Common(fb,bb)])=physical_blend_envelope(a,b).unwrap() else{panic!("scalar route")};
   for u in [0.,0.125,0.5,1.]{for v in [0.,0.3,1.]{for w in [0.,0.25,0.5,1.]{
    let (u,v,w):(f32,f32,f32)=(u,v,w);let norm=(1.-w)*(fa*u+ba).clamp(0.,1.)+w*(fb*v+bb).clamp(0.,1.);
    let actual=envelope.map_pixel([norm,0.,0.,1.]).unwrap()[0];let expected=(1.-w)*a.map_pixel([u,0.,0.,1.]).unwrap()[0]+w*b.map_pixel([v,0.,0.,1.]).unwrap()[0];assert!((actual-expected).abs()<0.001);
   }}}
  }
  assert!(physical_blend_envelope(range(1e-30,2e-30),range(1e30,2e30)).is_err()); // tiny branch must not collapse
  let rgb=|a,b|PhysicalRange::new(PhysicalField::EmissionColor,a,b).unwrap();
  assert!(physical_blend_envelope(rgb([1.,2.,3.],[2.,4.,6.]),rgb([2.,4.,6.],[3.,6.,9.])).is_ok());
  assert!(matches!(physical_blend_envelope(rgb([1.,2.,3.],[2.,4.,6.]),rgb([2.,4.,6.],[3.,8.,9.])).unwrap().1,[PhysicalRebase::Rgb{..},PhysicalRebase::Rgb{..}]));
  let (envelope,rebase)=physical_blend_envelope(rgb([1e8;3],[1.;3]),rgb([0.;3],[1e8;3])).unwrap();
  assert_eq!(envelope.endpoints(),([0.;3],[1e8;3]));assert!(matches!(rebase,[PhysicalRebase::Rgb{start,end},PhysicalRebase::Common(f,b)] if start==[1.;3]&&end==[1e-8_f32;3]&&f==1.0&&b==0.0));
  assert!(physical_blend_envelope(rgb([1e-30;3],[2e-30;3]),rgb([1e30;3],[2e30;3])).is_err());
  assert!(physical_blend_envelope(range(1.,2.),PhysicalRange::new(PhysicalField::SpecularWeight,[0.,0.,0.],[1.,0.,0.]).unwrap()).is_err());
 }
 #[test]
 fn pcs_material_s194_exact_source_plan_demand_for_images_and_generators(){
  use crate::live_generator_runtime::validate_composition_plan;
  use rw_material_system::project_textures::{import_png_bytes_with_axes};
  let png=rw_texture_engine::encode_import_samples(2,1,1,16,&[0x12,0x34,0xab,0xcd]).unwrap();
  let (asset,_)=import_png_bytes_with_axes(&png,"specular_roughness","r",100.,None,None,None,None).unwrap();
  let p=json!({"textureDrafts":{"assets":[asset],"bindings":[{"materialId":"user:fixture","input":"specular_roughness","assetId":asset.id,"channels":"r","repeatMm":100.}]}});
  let image=StaticGraphImage::new(&p,&p["textureDrafts"]["bindings"][0]).unwrap();let plan=image.local_plan(||false).unwrap();
  let demand=vec![("image".into(),FieldKind::Scalar,None)];validate_composition_plan(&plan,&demand).unwrap();assert!(validate_composition_plan(&plan,&[]).is_err());assert!(validate_composition_plan(&plan,&[("image".into(),FieldKind::Color,None)]).is_err());
  let recipe_id="psl_3ujqt7wos4wxsriyjehipjuzb7ybw5yd3k7rpp7d34uibh6ytm6a";
  let q=rw_texture_engine::BuiltinPreviewRequest{recipe_id:recipe_id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[200.,120.],width:64,height:40,output:"roughness".into()};
  let p=rw_texture_engine::prepare_builtin_material_outputs(&q,&["roughness".into()]).unwrap();
  validate_composition_plan(&p,&[("roughness".into(),FieldKind::Scalar,None)]).unwrap();
  assert!(validate_composition_plan(&p,&[("roughness".into(),FieldKind::Scalar,None),("missing".into(),FieldKind::Color,None)]).is_err());
  assert!(validate_composition_plan(&p,&[("roughness".into(),FieldKind::Normal,None)]).is_err());
  let all=rw_texture_engine::prepare_builtin_production(&q).unwrap();assert!(validate_composition_plan(&all,&[("roughness".into(),FieldKind::Scalar,None)]).is_err());
 }

}

#[cfg(test)]
#[test]
fn pcs_material_f1_exact_revision_transaction_cache(){
 use crate::texture_composite_host::cached_pcs_record;
 let make=|i:usize|{
  let record=json!({"schema":"rw.texture.recipeRevision/1","name":format!("Exact {i}"),"recipe":{"schema":"rw.texture.recipe/0.4","id":format!("graph_{i:032x}"),"dependencies":{}}});
  let key=pcs_sha(&record.to_string());(key,record)
 };
 let (key,record)=make(0);let mut cache=BTreeMap::new();let mut bytes=0usize;let mut reads=0;
 for _ in 0..100{assert_eq!(cached_pcs_record(&mut cache,&mut bytes,&key,|_|{reads+=1;Ok(record.clone())}).unwrap(),record);}
 assert_eq!(reads,1);assert_eq!(bytes,record.to_string().len());
 let (other,other_record)=make(1);let before=cache.clone();let prior=bytes;
 assert!(cached_pcs_record(&mut cache,&mut bytes,&other,|_|Ok(record.clone())).is_err());
 assert_eq!(cache,before);assert_eq!(bytes,prior);
 let mut budget=4*1024*1024;assert!(cached_pcs_record(&mut cache,&mut budget,&other,|_|Ok(other_record.clone())).is_err());assert_eq!(cache,before);assert_eq!(budget,4*1024*1024);
 // The aggregate limit is enforced before reading the next distinct key.
 for i in 1..96{let(k,r)=make(i);cached_pcs_record(&mut cache,&mut bytes,&k,|_|Ok(r)).unwrap();}
 let (extra,extra_record)=make(96);assert!(cached_pcs_record(&mut cache,&mut bytes,&extra,|_|panic!("over budget must not read")).is_err());
 // The actual live preparation cache admits each reachable closure separately,
 // while repeated roots and shared descendants read the immutable record once.
 let pin=|key:&str|json!({"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{key}"),"acceptedRevision":1}});
 let (child_key,child)=make(101);
 let root=|i:usize|{
  let (_,mut record)=make(i);record["recipe"]["dependencies"]=json!({"shared":pin(&child_key)});
  (pcs_sha(&record.to_string()),record)
 };
 let (a_key,a)=root(102);let (b_key,b)=root(103);
 let store=BTreeMap::from([(child_key.clone(),child),(a_key.clone(),a),(b_key.clone(),b)]);
 let mut reads=BTreeMap::<String,usize>::new();
 let mut fetch=|k:&str|{*reads.entry(k.to_owned()).or_default()+=1;store.get(k).cloned().ok_or_else(||"missing".to_owned())};
 let mut scope=PcsReadCache::default();
 for k in [&a_key,&b_key,&a_key]{
  let r=scope.read(k,|key|fetch(key)).unwrap();
  let closure=scope.inputs_from(r["recipe"]["dependencies"].as_object().unwrap(),|key|fetch(key),||false).unwrap();
  assert_eq!(closure.pcs_revisions().len(),1);assert_eq!(closure.pcs_revisions()[0].key(),child_key.as_str());
 }
 let deps=store[&a_key]["recipe"]["dependencies"].as_object().unwrap();
 assert!(scope.inputs_from(deps,|_|panic!("cancelled closure must not read"),||true).is_err());
 let mut invalid_deps=deps.clone();invalid_deps.get_mut("shared").unwrap()["ref"]["scope"]=json!("LIBRARY");
 assert!(scope.inputs_from(&invalid_deps,|_|panic!("invalid pin must not read"),||false).is_err());
 assert_eq!(reads.len(),3);assert!(reads.values().all(|n|*n==1));
 let mut fresh=PcsReadCache::default();
 fresh.inputs_from(deps,|key|{*reads.get_mut(key).unwrap()+=1;Ok(store[key].clone())},||false).unwrap();
 assert_eq!(reads[&child_key],2);
 // Authorization and multiple owner phases share records, never evaluated values.
 let mut recipe:Value=serde_json::from_str(include_str!("../../engine/rw_texture_engine/resources/pcs_candidates/CIRCLE_OUTLINE.json")).unwrap();
 recipe["id"]=json!("graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");recipe.as_object_mut().unwrap().remove("presentation");
 let executable=json!({"schema":"rw.texture.recipeRevision/1","name":"Independent live instances","recipe":recipe});
 let executable_key=crate::texture_recipe_catalog::record_key(&executable).unwrap();
 let mut operation=PcsReadCache::default();let mut count=0;
 let mut acquire=|_:&str|{count+=1;Ok(executable.clone())};
 let authorized=operation.read(&executable_key,&mut acquire).unwrap();
 crate::texture_recipe_catalog::validate_record(&executable_key,&authorized).unwrap();
 let revision=PcsRevision::from_record(&executable_key,&authorized.to_string()).unwrap();
 let interface=revision.generator_interface_with_revisions(&[]).unwrap();
 assert!(interface.parameters.iter().any(|p|p.id=="mainRadius"));
 let mut identities=Vec::new();
 for radius in [20.,30.,20.]{
  let record=operation.read(&executable_key,&mut acquire).unwrap();
  let inputs=operation.inputs_from(record["recipe"]["dependencies"].as_object().unwrap(),|_|panic!("no dependency read"),||false).unwrap();
  let q=rw_texture_engine::BuiltinPreviewRequest{recipe_id:format!("custom_{executable_key}"),overrides:BTreeMap::from([("mainRadius".into(),json!(radius))]),seed:0,tile_size_mm:[100.,100.],width:64,height:64,output:record["recipe"]["outputs"][0]["id"].as_str().unwrap().into()};
  let plan=crate::texture_recipe_catalog::make_plan(&record,&executable_key,&q,true,true,&inputs).unwrap();
  identities.push(plan.semantic_identity().to_owned());
  let mut invalid=q.clone();invalid.overrides.insert("border".into(),json!(4));
  assert!(crate::texture_recipe_catalog::make_plan(&record,&executable_key,&invalid,true,true,&inputs).is_err());
 }
 assert_eq!(count,1);assert_ne!(identities[0],identities[1]);assert_eq!(identities[0],identities[2]);
 // Repinning changes the exact record; the old revision remains independently
 // available for compatibility proof and undo, without substituting HEAD.
 let mut newer=executable.clone();newer["recipe"]["parameters"][0]["default"]=json!(30);
 let newer_key=crate::texture_recipe_catalog::record_key(&newer).unwrap();assert_ne!(newer_key,executable_key);
 assert_eq!(operation.read(&newer_key,|_|Ok(newer.clone())).unwrap(),newer);
 assert_eq!(operation.read(&executable_key,|_|panic!("old exact revision already authorized")).unwrap(),executable);
 assert_eq!(operation.read(&newer_key,|_|panic!("candidate exact revision already authorized")).unwrap(),newer);
 let mut next_operation=PcsReadCache::default();
 assert!(next_operation.read(&newer_key,|_|Ok(executable.clone())).is_err());
 // The operation-wide unique-record limit survives a change of consumer phase.
 let mut aggregate=PcsReadCache::default();
 for stage in 0..2{for i in 0..48{let(k,r)=make(200+stage*48+i);aggregate.read(&k,|_|Ok(r)).unwrap();}}
 let(k,_)=make(296);assert!(aggregate.read(&k,|_|panic!("aggregate budget must reject before IO")).is_err());
 // The module merge must be atomic, including when a root is shared.
 let mut all=vec![PcsRevision::from_record(&key,&record.to_string()).unwrap()];
 let roots=BTreeMap::new();let mut additions=cache.iter().map(|(k,r)|PcsRevision::from_record(k,&r.to_string()).unwrap()).collect::<Vec<_>>();
 additions.push(PcsRevision::from_record(&extra,&extra_record.to_string()).unwrap());
 assert!(merge_module_context(&roots,&mut all,additions).is_err());assert_eq!(all.len(),1);
 merge_module_context(&roots,&mut all,vec![PcsRevision::from_record(&key,&record.to_string()).unwrap(),PcsRevision::from_record(&other,&other_record.to_string()).unwrap()]).unwrap();assert_eq!(all.len(),2);
}
