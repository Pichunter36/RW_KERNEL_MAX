//! USS: exact Generator Definition -> admitted native fields -> existing compiled
//! scene packet. No transient PNG bundle, Project Texture Asset or Pilot write.
use std::{collections::{BTreeMap,BTreeSet},sync::atomic::Ordering};
use rw_material_system::{generator_sources::{SceneGeneratorSources,GeneratorInstance,GeneratorConnection,SourceKind},project_textures::{ProjectTextureBinding},source_system::supports_material_input_for_field};
use rw_texture_engine::{BuiltinPreviewRequest,Plan,GeneratorInterface};
use rw_pilot_client::PilotClient;
use rw_texture_compiler::{TextureCompilerService,MaterialLane};
use serde_json::{json,Value};
use crate::texture_composite_host::PcsReadCache;
use crate::{material_workspace_compiled::{self,WorkspacePreviewDrafts,CompiledWorkspaceScene,NativeSceneBuilder},procedural_texture_production::hash};

pub(crate) type CompositionSample=(rw_material_system::material_graph::FieldKind,rw_material_system::material_graph::Operator,Option<rw_material_system::material_ir::FieldProjection>);
pub(crate) type CompositionDemand=rw_material_system::material_graph::GeneratorFieldDemand;
struct Resolved {plan:Plan,interface:GeneratorInterface,raw:String,scope:String}
fn resolve_outputs(pilot:&mut PilotClient,i:&GeneratorInstance,demand:Option<&[String]>,cache:&mut PcsReadCache,cancel:impl Fn()->bool+Copy)->Result<Resolved,String>{
 if cancel(){return Err("PT_CANCELLED".into());}
 let (raw,record,scope)=match i.definition.kind{
  SourceKind::System=>{let raw=rw_texture_engine::authoring_builtin_recipe_source(&i.definition.id).map_err(|e|e.to_string())?.to_owned();if hash(raw.as_bytes()).get(7..)!=Some(i.definition.revision.as_str()){return Err("USS_SYSTEM_REVISION_MISMATCH".into());}(raw,None,"builtin".to_owned())},
  SourceKind::Project=>{let key=&i.definition.revision;let r=cache.read(key,|key|crate::generator_storage::read_exact_pcs_record(pilot,key))?;crate::texture_recipe_catalog::validate_record(key,&r)?;if r["recipe"]["id"].as_str()!=Some(i.definition.id.as_str()){return Err("USS_DEFINITION_ID_MISMATCH".into());}(r["recipe"].to_string(),Some(r),format!("project:{}",pilot.session().workspace.uid))}
 };
 let pcs_inputs=if let Some(r)=record.as_ref(){crate::texture_graph::require_pcs_authoring_recipe(&r["recipe"])?;Some(cache.project_inputs(pilot,&crate::texture_recipe_catalog::deps(r)?,cancel)?)}else{None};
 let interface=if let Some(r)=record.as_ref(){
  rw_texture_engine::pcs::ResolvedPcsRecipeRevision::from_record(&i.definition.revision,&r.to_string()).and_then(|r|r.generator_interface_with_revisions(pcs_inputs.as_ref().expect("PCS closure").pcs_revisions())).map_err(|e|e.to_string())?
 }else{rw_texture_engine::authoring_builtin_generator_interface(&i.definition.id).map_err(|e|e.to_string())?};
 let output=interface.outputs.first().ok_or("USS_SOURCE_NO_OUTPUT")?.id.clone();
 // Canonical effective values make default and explicitly equal override share the
 // same evaluation. Unknown overrides are never silently dropped.
 let mut overrides=i.overrides.clone();
 for param in &interface.parameters{overrides.entry(param.id.clone()).or_insert_with(||param.default.clone());}
 let request=BuiltinPreviewRequest{recipe_id:if record.is_some(){format!("custom_{}",i.definition.revision)}else{i.definition.id.clone()},overrides,seed:i.seed,tile_size_mm:i.tile_size_mm,width:i.width,height:i.height,output};
 let plan=if let Some(r)=record{
  let resolved=pcs_inputs.ok_or("USS_PCS_CLOSURE_MISSING")?;
  let plan=if let Some(ids)=demand{let selected=ids.iter().map(|v|json!(v)).collect::<Vec<_>>();crate::texture_recipe_catalog::make_plan_outputs(&r,&i.definition.revision,&request,&selected,true,&resolved)?}else{crate::texture_recipe_catalog::make_plan(&r,&i.definition.revision,&request,true,true,&resolved)?};
  plan
 }else{
  if let Some(ids)=demand{rw_texture_engine::prepare_builtin_material_outputs(&request,ids)}else{rw_texture_engine::prepare_builtin_production(&request)}.map_err(|e|e.to_string())?
 };
 if let Some(ids)=demand{
  let requested=ids.iter().map(String::as_str).collect::<BTreeSet<_>>();
  if requested.is_empty()||requested.len()!=ids.len()||requested!=plan.selected_output_ids().collect::<BTreeSet<_>>(){return Err("MAT_GRAPH_SOURCE_DEMAND".into());}
 }
 Ok(Resolved{plan,interface,raw,scope})
}
/// A native Bundle member is a declared exact source output. Material-role
/// projection is separate from generic typed data; names never infer roles.
fn generator_bundle_member(o:&rw_texture_engine::GeneratorOutput)->Option<(Option<rw_material_system::material_graph::Channel>,String,rw_material_system::material_graph::FieldKind)>{
 use rw_material_system::material_graph::{Channel,FieldKind};
 let kind=FieldKind::from_field_type(rw_texture_engine::output_field_type(&o.semantic,&o.encoding)?)?;
 let (lane,key)=match o.semantic.as_str(){
  "baseColor"=>(Some(Channel::BaseColor),"base_color".to_owned()),"metalness"=>(Some(Channel::Metalness),"base_metalness".to_owned()),
  "roughness"=>(Some(Channel::Roughness),"specular_roughness".to_owned()),"coat"=>(Some(Channel::CoatWeight),"coat_weight".to_owned()),
  "normalTS"=>(Some(Channel::Normal),"rw.generator.normalTS/1".to_owned()),
  "mask"|"color"|"data"|"ao"|"emissionColor"=>(None,format!("rw.generator.{}/1:{}",o.semantic,o.id)),
  _=>return None,
 };Some((lane,key,kind))
}
pub(crate) fn generator_bundle_lanes(pilot:&mut PilotClient,i:&GeneratorInstance,cache:&mut PcsReadCache)->Result<Vec<(Option<rw_material_system::material_graph::Channel>,String,String,rw_material_system::material_graph::FieldKind)>,String>{
 let r=resolve_outputs(pilot,i,None,cache,||false)?;let mut keys=BTreeSet::new();let mut rows=Vec::new();
 for o in &r.interface.outputs{if let Some((lane,key,kind))=generator_bundle_member(o){if !keys.insert(key.clone()){return Err("SMART_GENERATOR_BUNDLE_DUPLICATE_ROLE".into());}rows.push((lane,key,o.id.clone(),kind));}}
 Ok(rows)
}
fn validate_ports(r:&Resolved,connections:impl Iterator<Item=GeneratorConnection>)->Result<(),String>{
 for c in connections{let o=r.interface.outputs.iter().find(|o|o.id==c.output_id).ok_or("USS_OUTPUT_MISSING")?;
  if !supports_material_input_for_field(&o.semantic,&o.encoding,&c.input,&c.channels){return Err("USS_OUTPUT_TYPE_MISMATCH".into());}
 }Ok(())
}
/// Resolve exact authoring ports without evaluating pixels. All demanded source
/// identities are still verified against Pilot or the immutable SYSTEM catalog.
pub(crate) fn composition_plan(pilot:&mut PilotClient,i:&GeneratorInstance,demand:&[CompositionDemand],cache:&mut PcsReadCache,cancel:impl Fn()->bool+Copy)->Result<Plan,String>{
 let ids=demand.iter().map(|(id,_,_)|id.clone()).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>();
 if ids.is_empty(){return Err("MAT_GRAPH_SOURCE_DEMAND".into());}
 let r=resolve_outputs(pilot,i,Some(&ids),cache,cancel)?;
 validate_composition_plan(&r.plan,demand)?;
 for (id,_,_) in demand{let o=r.interface.outputs.iter().find(|o|&o.id==id).ok_or("MAT_GRAPH_SOURCE_OUTPUT")?;if r.plan.selected_output(id)!=Some((o.semantic.as_str(),o.encoding.as_str(),o.field_type.as_str())){return Err("MAT_GRAPH_SOURCE_TYPE".into());}}
 Ok(r.plan)
}
/// Shared image/Generator admission boundary: demand is exact, typed, and
/// cannot be widened by a provider or a stale classification receipt.
pub(crate) fn validate_composition_plan(plan:&Plan,demand:&[CompositionDemand])->Result<(),String>{
 let requested=demand.iter().map(|(id,_,_)|id.as_str()).collect::<BTreeSet<_>>();
 let actual=plan.selected_output_ids().collect::<BTreeSet<_>>();
 if requested.is_empty()||requested!=actual{return Err("MAT_GRAPH_SOURCE_DEMAND".into());}
 for (id,kind,projection) in demand{
  let (semantic,encoding,ty)=plan.selected_output(id).ok_or("MAT_GRAPH_SOURCE_OUTPUT")?;
  if !rw_material_system::material_graph::generator_field_matches(*kind,*projection,semantic,encoding,ty)||plan.selected_output_execution_key(id).is_none(){return Err("MAT_GRAPH_SOURCE_TYPE".into());}
 }
 Ok(())
}
/// Lower a real existing direct Generator binding. No implicit lane extraction,
/// normal approximation, resampling or replacement by the local material value.
pub(crate) fn composition_binding_projection(i:&GeneratorInstance,c:&GeneratorConnection,semantic:&str,encoding:&str,boundary:&str)->Result<CompositionSample,String>{
 use rw_material_system::{material_graph::{FieldKind,Operator},generator_sources::GeneratorAddressMode,project_textures::TextureAddressMode};
 if !supports_material_input_for_field(semantic,encoding,&c.input,&c.channels){return Err("USS_OUTPUT_TYPE_MISMATCH".into());}
 let projection=rw_material_system::material_ir::FieldProjection::from_binding(semantic,encoding,&c.input,&c.channels);
 let kind=match (rw_texture_engine::output_field_type(semantic,encoding),c.channels.as_str()){
  (Some("F.color3"),"rgb")=>FieldKind::Color,(Some("F.float"),"r") if semantic!="height"=>FieldKind::Scalar,
  (Some("F.normalTS"),"rgb")=>FieldKind::Normal,
  _ if projection.is_some()=>if projection.unwrap().result_type()==rw_texture_engine::PortType::FieldColor3{FieldKind::Color}else{FieldKind::Scalar},
  _=>return Err("MAT_GRAPH_SOURCE_PROJECTION_PENDING".into()),
 };
 let uv=i.uv_transform().unwrap_or_default();let address=match i.address_mode(boundary){None=>GeneratorAddressMode::Wrap,Some(TextureAddressMode::Clamp)=>GeneratorAddressMode::Clamp,Some(TextureAddressMode::Mirror)=>GeneratorAddressMode::Mirror};
 Ok((kind,Operator::Metric{repeat_mm:i.tile_size_mm,rotation_deg:uv.rotation_deg,offset_u:uv.offset_u,offset_v:uv.offset_v,address},projection))
}
/// A constant is a normal typed literal in the existing compiler graph.
/// Preserve mapping admission even when it will not be used for sampling.
pub(crate) fn classify_composition_source(plan:&Plan,output:&str,kind:rw_material_system::material_graph::FieldKind,mapping:rw_material_system::material_graph::Operator)->Result<(rw_material_system::material_graph::FieldKind,rw_material_system::material_graph::Operator),String>{
 use rw_material_system::{material_graph::{FieldKind,Operator},material_ir::{Constant,generator_material_constant},project_textures::TextureUvTransform};
 let (_,_,ty)=plan.selected_output(output).ok_or("MAT_GRAPH_SOURCE_OUTPUT")?;
 if ty!=kind.field_type(){return Err("MAT_GRAPH_SOURCE_TYPE".into());}
 let Operator::Metric{repeat_mm,rotation_deg,offset_u,offset_v,..}=&mapping else{return Err("MAT_GRAPH_MAPPING".into());};
 (TextureUvTransform{rotation_deg:*rotation_deg,offset_u:*offset_u,offset_v:*offset_v}).metric_offset_axes(repeat_mm.map(|v|v/1000.0)).map_err(|_|"MAT_GRAPH_MAPPING")?;
 let op=match (kind,generator_material_constant(plan,output)){
  (FieldKind::Scalar,Some(Constant::Float(value)))=>Operator::Float{value},
  (FieldKind::Color,Some(Constant::Color(value)))=>Operator::Color{value},
  (FieldKind::Mask,Some(Constant::Mask(value)))=>Operator::MaskValue{value},
  (FieldKind::Normal,Some(Constant::Normal(value))) if value==[0.,0.,1.]=>Operator::Normal{value},
  _=>mapping,
 };
 Ok((kind,op))
}
/// Direct and composed connections share the exact typed constant classifier.
/// RGBA RGB and explicit packed lanes need no spatial projection when Uniform.
pub(crate) fn classify_composition_binding(plan:&Plan,i:&GeneratorInstance,c:&GeneratorConnection,semantic:&str,encoding:&str,boundary:&str)->Result<CompositionSample,String>{
 use rw_material_system::{material_graph::{FieldKind,Operator},material_ir::Constant};
 let (actual_semantic,actual_encoding,_)=plan.selected_output(&c.output_id).ok_or("USS_OUTPUT_MISSING")?;
 if actual_semantic!=semantic||actual_encoding!=encoding{return Err("USS_OUTPUT_TYPE_MISMATCH".into());}
 match direct_binding_constant(plan,i,c)?{
  Some(Constant::Float(value))=>return Ok((FieldKind::Scalar,Operator::Float{value},None)),
  Some(Constant::Color(value))=>return Ok((FieldKind::Color,Operator::Color{value},None)),
  _=>{}
 }
 let (kind,mapping,projection)=composition_binding_projection(i,c,semantic,encoding,boundary)?;
 if projection.is_some(){return Ok((kind,mapping,projection));}
 classify_composition_source(plan,&c.output_id,kind,mapping).map(|(k,o)|(k,o,None))
}
pub(crate) fn composition_binding(pilot:&mut PilotClient,i:&GeneratorInstance,c:&GeneratorConnection,cache:&mut PcsReadCache,cancel:impl Fn()->bool+Copy)->Result<CompositionSample,String>{
 let r=resolve_outputs(pilot,i,Some(std::slice::from_ref(&c.output_id)),cache,cancel)?;let o=r.interface.outputs.iter().find(|o|o.id==c.output_id).ok_or("USS_OUTPUT_MISSING")?;
 classify_composition_binding(&r.plan,i,c,&o.semantic,&o.encoding,&r.interface.boundary)
}
/// Resolve actual exact Generator output and reuse its actual mapping and boundary.
/// No invented PBR slot, channel extraction, or normal frame fallback.
pub(crate) fn composition_sampling(pilot:&mut PilotClient,i:&GeneratorInstance,output:&str,kind:rw_material_system::material_graph::FieldKind,projection:Option<rw_material_system::material_ir::FieldProjection>,cache:&mut PcsReadCache,cancel:impl Fn()->bool+Copy)->Result<CompositionSample,String>{
 use rw_material_system::{material_graph::{Operator,FieldKind},material_ir::Constant,generator_sources::GeneratorAddressMode,project_textures::{TextureAddressMode,TextureUvTransform}};
 let r=resolve_outputs(pilot,i,Some(&[output.to_owned()]),cache,cancel)?;
 let o=r.interface.outputs.iter().find(|o|o.id==output).ok_or("MAT_GRAPH_SOURCE_OUTPUT")?;
 if !rw_material_system::material_graph::generator_field_matches(kind,projection,&o.semantic,&o.encoding,&o.field_type){return Err("MAT_GRAPH_SOURCE_TYPE".into());}
 let uv=i.uv_transform().unwrap_or_default();let address=match i.address_mode(&r.interface.boundary){None=>GeneratorAddressMode::Wrap,Some(TextureAddressMode::Clamp)=>GeneratorAddressMode::Clamp,Some(TextureAddressMode::Mirror)=>GeneratorAddressMode::Mirror};
 let mapping=Operator::Metric{repeat_mm:i.tile_size_mm,rotation_deg:uv.rotation_deg,offset_u:uv.offset_u,offset_v:uv.offset_v,address};
 if let Some(p)=projection{
  (TextureUvTransform{rotation_deg:uv.rotation_deg,offset_u:uv.offset_u,offset_v:uv.offset_v}).metric_offset_axes(i.tile_size_mm.map(|v|v/1000.)).map_err(|_|"MAT_GRAPH_MAPPING")?;
  match (kind,p.constant(&r.plan,output)){
   (FieldKind::Scalar,Some(Constant::Float(value)))=>return Ok((kind,Operator::Float{value},None)),
   (FieldKind::Color,Some(Constant::Color(value)))=>return Ok((kind,Operator::Color{value},None)),
   _=>{}
  }
  return Ok((kind,mapping,Some(p)));
 }
 classify_composition_source(&r.plan,output,kind,mapping).map(|(k,o)|(k,o,None))
}
/// Save/Open authorization without generation. Checks even unused instances;
/// no cache file can stand in for source/dependency authority.
pub(crate) fn verify_document_cached(pilot:&mut PilotClient,d:&SceneGeneratorSources,cache:&mut PcsReadCache)->Result<(),String>{
 for i in &d.instances{let r=resolve_outputs(pilot,i,None,cache,||false)?;validate_ports(&r,d.connections.iter().filter(|c|c.instance_id==i.id).cloned())?;}
 Ok(())
}
/// Classify a direct binding after exact source, type and mapping admission.
/// The same IR classifier is used by Material Composition. Only the five
/// existing scalar/RGB property slots have an exact native value carrier.
pub(crate) fn direct_binding_constant(plan:&Plan,i:&GeneratorInstance,c:&GeneratorConnection)->Result<Option<rw_material_system::material_ir::Constant>,String>{
 use rw_material_system::material_ir::generator_material_binding_constant;
 let (semantic,encoding,ty)=plan.selected_output(&c.output_id).ok_or("USS_OUTPUT_MISSING")?;
 if !supports_material_input_for_field(semantic,encoding,&c.input,&c.channels)||rw_texture_engine::output_field_type(semantic,encoding)!=Some(ty){return Err("USS_OUTPUT_TYPE_MISMATCH".into());}
 i.uv_transform().unwrap_or_default().metric_offset_axes(i.tile_size_mm.map(|v|v/1000.0)).map_err(|_|"MAT_GRAPH_MAPPING")?;
 Ok(generator_material_binding_constant(plan,&c.output_id,&c.input,&c.channels))
}
/// The active scene uses direct native artifacts. The existing job lease,
/// scene packet cache, authorization and owner ordering remain authoritative.
pub(crate) fn prepare_for_owners(service:&TextureCompilerService,pilot:&mut PilotClient,d:&SceneGeneratorSources,users:&BTreeSet<&str>,owners:&[Option<&str>],static_bindings:&[ProjectTextureBinding],cache:&mut PcsReadCache)->Result<Option<CompiledWorkspaceScene>,String>{
 d.validate(users,static_bindings)?;
 let active=owners.iter().filter_map(|v|*v).collect::<BTreeSet<_>>();
 let connections=d.connections.iter().filter(|c|active.contains(c.material_id.as_str())).collect::<Vec<_>>();
 if connections.is_empty(){return Ok(None);}
 let (_lease,stop)=crate::procedural_texture_preview::acquire_job("scene-generator-runtime".into())?;let cancel=||stop.load(Ordering::Relaxed);
 let started=std::time::Instant::now();let mut resolve_ms=0.;let mut compile_ms=0.;let mut evaluated=0usize;let mut memo_hits=0usize;let mut resident_hits=0usize;let mut field_hits=0u64;let mut field_misses=0u64;let mut eval_ms=0.;let mut artifact_ms=0.;
 let mut builder=NativeSceneBuilder::new(owners)?;
 let mut by_lane:BTreeMap<(String,String,String,String,String),u32>=BTreeMap::new();let mut uniform_bindings=0usize;
 for i in &d.instances{
  let uses=connections.iter().copied().filter(|c|c.instance_id==i.id).collect::<Vec<_>>();if uses.is_empty(){continue;}
  if cancel(){return Err("PT_CANCELLED".into());}
  let demand=uses.iter().map(|c|c.output_id.clone()).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>();
  let t=std::time::Instant::now();let r=resolve_outputs(pilot,i,Some(&demand),cache,cancel)?;validate_ports(&r,uses.iter().map(|c|(**c).clone()))?;resolve_ms+=t.elapsed().as_secs_f64()*1000.;
  let key=|c:&GeneratorConnection|->Result<_,String>{Ok((r.scope.clone(),r.plan.selected_output_execution_key(&c.output_id).ok_or("USS_OUTPUT_MISSING")?.to_owned(),c.output_id.clone(),c.input.clone(),c.channels.clone()))};
  let mut pending=BTreeMap::new();let mut spatial_uses=Vec::new();
  for &c in &uses{
   if let Some(value)=direct_binding_constant(&r.plan,i,c)?{builder.bind_uniform(c,value)?;uniform_bindings+=1;continue;}
   spatial_uses.push(c);let k=key(c)?;if by_lane.contains_key(&k)||pending.contains_key(&k){continue;}
   let slot=rw_kernel_gpu::compiled_material_packet::INPUTS.iter().position(|&v|v==c.input).ok_or("RW_TX_MATERIAL_SLOT")?;
   let settings=material_workspace_compiled::settings_for_profile(slot,&c.channels,material_workspace_compiled::runtime_profile()?)?;
   pending.insert(k,MaterialLane{output:c.output_id.clone(),input:c.input.clone(),channels:c.channels.clone(),settings});
  }
  if !pending.is_empty(){
   if pending.len()>builder.remaining_images(){return Err("RW_TX_SCENE_IMAGE_COUNT".into());}
   let (keys,lanes):(Vec<_>,Vec<_>)=pending.into_iter().unzip();
   let t=std::time::Instant::now();
   // Preserve the existing production planner cap; the compiler separately
   // bounds retained fields + mip preparation and the scene payload.
   let batch=service.compile_material_lanes(&r.plan,&lanes,4u64*1024*1024*1024,builder.remaining(),cancel).map_err(|e|format!("USS_NATIVE_MATERIAL_COMPILE:{e:?}"))?;
   compile_ms+=t.elapsed().as_secs_f64()*1000.;if batch.evaluated{evaluated+=1;}memo_hits+=batch.memo_hits;resident_hits+=batch.resident_hits;field_hits+=batch.field_hits;field_misses+=batch.field_misses;eval_ms+=batch.evaluate_ms;artifact_ms+=batch.artifact_ms;
   crate::startup_log("RW_PERF_MATERIAL_INTERACTIVE",&format!("extent={}x{} demand={} interface_outputs={} lanes={} evaluated={} memo_hits={} resident_hits={} field_hits={} field_misses={} eval_ms={:.3} artifact_ms={:.3}",i.width,i.height,demand.len(),r.interface.outputs.len(),lanes.len(),batch.evaluated,batch.memo_hits,batch.resident_hits,batch.field_hits,batch.field_misses,batch.evaluate_ms,batch.artifact_ms));
   for (key,out) in keys.into_iter().zip(batch.outputs){by_lane.insert(key,builder.insert(out.artifact)?);}
  }
  for c in spatial_uses{let index=*by_lane.get(&key(c)?).ok_or("USS_IMAGE_INDEX")?;builder.bind(i,c,&r.interface.boundary,index)?;}
 }
 if cancel(){return Err("PT_CANCELLED".into());}
 let result=builder.finish()?;
 crate::startup_log("RW_PERF_GENERATOR_NATIVE",&format!("owners={} evaluated={} memo_hits={} lanes={} uniform_bindings={} resolve_ms={:.3} compile_ms={:.3} total_ms={:.3} resident_hits={} field_hits={} field_misses={} eval_ms={:.3} artifact_ms={:.3}",owners.len(),evaluated,memo_hits,by_lane.len(),uniform_bindings,resolve_ms,compile_ms,started.elapsed().as_secs_f64()*1000.,resident_hits,field_hits,field_misses,eval_ms,artifact_ms));
 Ok(result)
}
pub(crate) fn prepare_combined(service:&TextureCompilerService,pilot:&mut PilotClient,d:&SceneGeneratorSources,static_drafts:Option<&WorkspacePreviewDrafts>,users:&BTreeSet<&str>,owners:&[Option<&str>])->Result<Option<CompiledWorkspaceScene>,String>{
 prepare_combined_cached(service,pilot,d,static_drafts,users,owners,&mut PcsReadCache::default())
}
pub(crate) fn prepare_combined_cached(service:&TextureCompilerService,pilot:&mut PilotClient,d:&SceneGeneratorSources,static_drafts:Option<&WorkspacePreviewDrafts>,users:&BTreeSet<&str>,owners:&[Option<&str>],cache:&mut PcsReadCache)->Result<Option<CompiledWorkspaceScene>,String>{
 let live=prepare_for_owners(service,pilot,d,users,owners,static_drafts.map_or(&[][..],|s|s.bindings.as_slice()),cache)?;
 let static_packet=static_drafts.map(|s|crate::material_workspace_compiled::prepare_project_scene_for_owners(service,s,users,owners,pilot)).transpose()?.flatten();
 crate::material_workspace_compiled::merge_scene_packets(static_packet,live)
}

/// The exact source packet is independent of geometry, transform, camera and
/// lighting. The ordered owner rows are essential: each packet record belongs
/// to the corresponding draw instance, even when two rows share a material.
#[derive(Clone,Debug,PartialEq)]
struct SceneMaterialKey {
 session_id:String, workspace_uid:String,
 static_only:bool, live:SceneGeneratorSources, static_drafts:Option<WorkspacePreviewDrafts>,
 users:Vec<String>, owners:Vec<Option<String>>, composition:Option<Value>,
}
struct PreparedEntry<T>{key:SceneMaterialKey,packet:Option<std::sync::Arc<T>>,hits:u64}
/// One bounded entry per managed viewport, never an authoring or disk store.
/// The caller still authorizes the managed session on every use. Only fully
/// admitted immutable packets are retained; errors cannot return an old packet.
pub(crate) struct PreparedSceneCache<T>{entry:Option<PreparedEntry<T>>}
impl<T> Default for PreparedSceneCache<T>{fn default()->Self{Self{entry:None}}}
impl<T> PreparedSceneCache<T>{
 pub(crate) fn clear(&mut self){self.entry=None;}
 fn get_or_prepare(&mut self,key:SceneMaterialKey,prepare:impl FnOnce()->Result<Option<T>,String>)->Result<(Option<std::sync::Arc<T>>,bool,u64),String>{
  if let Some(entry)=self.entry.as_mut().filter(|e|e.key==key){
   entry.hits=entry.hits.saturating_add(1);return Ok((entry.packet.clone(),true,entry.hits));
  }
  // Free the previous packet before acquiring a new one; bound CPU residency.
  self.clear();
  let packet=prepare()?.map(std::sync::Arc::new);
  self.entry=Some(PreparedEntry{key,packet:packet.clone(),hits:0});
  Ok((packet,false,0))
 }
}
/// UMP stage II.1: one admitted source request, one scene preparation cache.
/// The established adapters retain their numerical and resource admission rules.
/// Do not route static maps through the limited composition IR before parity.
#[derive(Clone,Copy)]
pub(crate) enum ScenePreparation<'a>{
 Static(&'a WorkspacePreviewDrafts),
 Live(&'a SceneGeneratorSources,Option<&'a WorkspacePreviewDrafts>),
 Composition(&'a Value),
}
impl<'a> ScenePreparation<'a>{
 pub(crate) fn from_sources(project:Option<&'a Value>,live:Option<&'a SceneGeneratorSources>,drafts:Option<&'a WorkspacePreviewDrafts>)->Result<Option<Self>,String>{
  match (project,live,drafts){
   (Some(p),None,None)=>Ok(Some(Self::Composition(p))),
   (Some(_),_,_)=>Err("MAT_GRAPH_SCENE_TRANSPORT".into()),
   (None,Some(l),d)=>Ok(Some(Self::Live(l,d))),
   (None,None,Some(d))=>Ok(Some(Self::Static(d))),
   (None,None,None)=>Ok(None),
  }
 }
 fn key(self,session_id:String,workspace_uid:String,users:Vec<String>,owners:Vec<Option<String>>)->SceneMaterialKey{
  let (composition,static_only,live,static_drafts)=match self{
   Self::Static(d)=>(None,true,SceneGeneratorSources::default(),Some(d.clone())),
   Self::Live(l,d)=>(None,false,l.clone(),d.cloned()),
   Self::Composition(p)=>(Some(p.clone()),false,SceneGeneratorSources::default(),None),
  };
  SceneMaterialKey{session_id,workspace_uid,static_only,live,static_drafts,users,owners,composition}
 }
}
pub(crate) type MaterialSceneCache=PreparedSceneCache<crate::material_composition_host::PreparedCompositionScene>;
/// Scene-specific binding projection; no geometry/camera/lighting in the source key.
/// Recheck assignment parity on every call, including exact cache hits.
pub(crate) fn validate_scene_assignment_parity(request:&ScenePreparation<'_>,appearance:&rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance,scene:&rw_render_contracts::wire::WireSceneSnapshot)->Result<(),String>{
 if let ScenePreparation::Composition(project)=request{
  for m in &appearance.materials{let authored=project["userMaterials"].as_array().into_iter().flatten().find(|r|r["id"].as_str()==Some(m.id.as_str())).and_then(|r|r.get("opticalProfile"));if authored!=m.optical_profile.as_ref(){return Err("RW_PBR_RENDER_PROFILE_MISMATCH".into());}}
  let assignments=project["assignments"].as_array().ok_or("MAT_GRAPH_ASSIGNMENTS")?;
  for i in &scene.instances{let expected=assignments.iter().find(|a|a["objectId"].as_str()==Some(i.id.as_str())).and_then(|a|a["materialId"].as_str());if expected!=appearance.assignments.get(&i.id).map(String::as_str){return Err("MAT_GRAPH_RENDER_ASSIGNMENT_MISMATCH".into());}}
 }
 Ok(())
}
pub(crate) fn prepare_cached_material_scene(cache:&mut MaterialSceneCache,service:&TextureCompilerService,pilot:&mut PilotClient,request:ScenePreparation<'_>,appearance:&rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance,scene:&rw_render_contracts::wire::WireSceneSnapshot)->Result<std::sync::Arc<crate::material_composition_host::PreparedCompositionScene>,String>{
 if let Err(e)=validate_scene_assignment_parity(&request,appearance,scene){cache.clear();return Err(e);}
 let owners=scene.instances.iter().map(|i|appearance.assignments.get(&i.id).cloned()).collect::<Vec<_>>();
 prepare_ordered_materials(cache,service,pilot,request,appearance,owners)
}
pub(crate) fn prepare_cached_regional_material_scene(cache:&mut MaterialSceneCache,service:&TextureCompilerService,pilot:&mut PilotClient,request:ScenePreparation<'_>,appearance:&rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance,plan:&rw_kernel_gpu::regional_material::RegionalScenePlan)->Result<std::sync::Arc<crate::material_composition_host::PreparedCompositionScene>,String>{
 if let Err(e)=validate_scene_assignment_parity(&request,appearance,plan.scene()){cache.clear();return Err(e);}
 prepare_ordered_materials(cache,service,pilot,request,appearance,plan.owners().to_vec())
}
/// Shared owner-row preparation. Ordinary rendering supplies its one row per
/// instance; the regional candidate supplies a distinct material-owner table
/// through the explicit managed regional carrier. Never submit that table as old instance rows.
fn prepare_ordered_materials(cache:&mut MaterialSceneCache,service:&TextureCompilerService,pilot:&mut PilotClient,request:ScenePreparation<'_>,appearance:&rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance,owners:Vec<Option<String>>)->Result<std::sync::Arc<crate::material_composition_host::PreparedCompositionScene>,String>{
 use crate::material_composition_host::PreparedCompositionScene;
 let known=appearance.materials.iter().map(|m|m.id.as_str()).collect::<BTreeSet<_>>();
 if owners.len()>rw_kernel_gpu::compiled_material_packet::MAX_INSTANCES||owners.iter().flatten().any(|id|!known.contains(id.as_str())){cache.clear();return Err("UMP_MATERIAL_OWNER_INVALID".into())}
 let users=known.into_iter().filter(|id|id.starts_with("user:")).map(str::to_owned).collect::<Vec<_>>();
 let key=request.key(pilot.session().session_id.clone(),pilot.session().workspace.uid.clone(),users.clone(),owners.clone());
 let start=std::time::Instant::now();
 let (prepared,hit,count)=cache.get_or_prepare(key,||{
  let rows=owners.iter().map(|v|v.as_deref()).collect::<Vec<_>>();let users=users.iter().map(String::as_str).collect::<BTreeSet<_>>();
  let result=match request{
   ScenePreparation::Composition(project)=>crate::material_composition_host::prepare_scene(project,&rows,pilot,service)?,
   ScenePreparation::Static(d)=>PreparedCompositionScene{properties:BTreeMap::new(),packet:material_workspace_compiled::prepare_project_scene_for_owners(service,d,&users,&rows,pilot)?.map(std::sync::Arc::new)},
   ScenePreparation::Live(d,drafts)=>PreparedCompositionScene{properties:BTreeMap::new(),packet:prepare_combined(service,pilot,d,drafts,&users,&rows)?.map(std::sync::Arc::new)},
  };Ok(Some(result))
 })?;
 if !hit||count==1||count%60==0{let route=match request{ScenePreparation::Static(_)=>"static",ScenePreparation::Live(_,_)=>"live",ScenePreparation::Composition(_)=>"composition"};crate::startup_log("UMP_SCENE_PREPARED_PACKET",&format!("{} route={} hit_count={} owners={} prepare_ms={:.3}",if hit{"memory_hit"}else{"prepared"},route,count,owners.len(),start.elapsed().as_secs_f64()*1000.));}
 prepared.ok_or("MAT_GRAPH_RENDER_PACKET".into())
}

/// UMP interactive graph preview shares the exact scene key construction,
/// bounded cache policy and immutable packet shape. Standalone texture/bake
/// preview retains its distinct profile and adapter until numerical parity.
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) enum GraphPreviewRequest<'a>{
 Live{sources:&'a SceneGeneratorSources,drafts:Option<&'a WorkspacePreviewDrafts>,users:&'a BTreeSet<&'a str>,owners:&'a [Option<&'a str>]},
 Composition(&'a crate::material_composition_host::Preview),
}
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) struct PreparedGraphPreview{
 pub properties:Option<rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial>,
 pub packet:Option<CompiledWorkspaceScene>,pub token:u64,
}
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) type GraphPreviewCache=PreparedSceneCache<PreparedGraphPreview>;
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn prepare_cached_graph_preview(cache:&mut GraphPreviewCache,pilot:&mut PilotClient,request:GraphPreviewRequest<'_>,root:&std::path::Path,next_token:impl FnOnce()->Result<u64,String>)->Result<(std::sync::Arc<PreparedGraphPreview>,bool),String>{
 let session=pilot.session().session_id.clone();let workspace=pilot.session().workspace.uid.clone();
 let key=match &request{
  GraphPreviewRequest::Live{sources,drafts,users,owners}=>ScenePreparation::Live(sources,*drafts).key(session,workspace,users.iter().map(|id|(*id).to_owned()).collect(),owners.iter().map(|id|id.map(str::to_owned)).collect()),
  GraphPreviewRequest::Composition(preview)=>ScenePreparation::Composition(&preview.project).key(session,workspace,vec![],vec![Some(preview.material_id.clone())]),
 };
 let start=std::time::Instant::now();let (packet,hit,count)=cache.get_or_prepare(key,||{
  let service=crate::material_published_preview::service(root)?;
  let (properties,packet)=match request{
   GraphPreviewRequest::Live{sources,drafts,users,owners}=>{let prepared=prepare_combined(&service,pilot,sources,drafts,users,owners)?.ok_or("USS_PREVIEW_NO_MAPS")?;(None,Some(prepared))},
   GraphPreviewRequest::Composition(preview)=>{let (resolved,scene)=crate::material_composition_host::prepare_preview(preview,pilot,&service).map_err(|e|if e=="PT_BUSY"{crate::material_gpu_admission::DEFERRED.to_owned()}else{e})?;(Some(resolved),scene)},
  };
  Ok(Some(PreparedGraphPreview{properties,packet,token:next_token()?}))
 })?;
 if !hit||count==1||count%60==0{crate::startup_log("UMP_PREVIEW_PREPARED_PACKET",&format!("{} hit_count={} prepare_ms={:.3}",if hit{"memory_hit"}else{"prepared"},count,start.elapsed().as_secs_f64()*1000.0));}
 Ok((packet.ok_or("MAT_GRAPH_PREVIEW_PACKET")?,hit))
}

#[cfg(test)]
mod prepared_scene_cache_tests {
 use super::*;
 fn key()->SceneMaterialKey{SceneMaterialKey{session_id:"session".into(),workspace_uid:"workspace".into(),composition:None,static_only:false,live:SceneGeneratorSources::default(),static_drafts:None,users:vec!["user:a".into(),"user:b".into()],owners:vec![Some("user:a".into()),Some("user:b".into())]}}
 #[test]fn pcs_material_ump_route_identity_and_fail_closed_switch(){
  let live=SceneGeneratorSources::default();let drafts=WorkspacePreviewDrafts{assets:vec![],bindings:vec![]};let project=json!({"assignments":[]});
  assert!(ScenePreparation::from_sources(None,None,None).unwrap().is_none());
  assert!(ScenePreparation::from_sources(Some(&project),Some(&live),None).is_err());
  assert!(ScenePreparation::from_sources(Some(&project),None,Some(&drafts)).is_err());
  let make=|route:ScenePreparation<'_>|route.key("session".into(),"workspace".into(),vec!["user:a".into()],vec![Some("user:a".into())]);
  let static_key=make(ScenePreparation::from_sources(None,None,Some(&drafts)).unwrap().unwrap());
  let live_key=make(ScenePreparation::from_sources(None,Some(&live),Some(&drafts)).unwrap().unwrap());
  let comp_key=make(ScenePreparation::from_sources(Some(&project),None,None).unwrap().unwrap());
  assert_ne!(static_key,live_key);assert_ne!(comp_key,live_key);
  let mut cache=PreparedSceneCache::<u32>::default();
  assert!(!cache.get_or_prepare(static_key.clone(),||Ok(Some(1))).unwrap().1);
  assert!(cache.get_or_prepare(static_key,||panic!("exact hit")).unwrap().1);
  assert!(!cache.get_or_prepare(live_key.clone(),||Ok(Some(2))).unwrap().1);
  assert!(cache.get_or_prepare(comp_key,||Err("reject".into())).is_err());assert!(cache.entry.is_none());
  assert!(!cache.get_or_prepare(live_key,||Ok(Some(3))).unwrap().1);
 }
 #[test]fn reuses_exact_packet_and_invalidates_order_and_authority(){
  let mut cache=PreparedSceneCache::<u32>::default();let k=key();
  let (p,hit,_)=cache.get_or_prepare(k.clone(),||Ok(Some(7))).unwrap();assert!(!hit);
  for n in 1..=300 {let (next,hit,count)=cache.get_or_prepare(k.clone(),||panic!("no preparation on exact hit")).unwrap();assert!(hit);assert_eq!(count,n);assert!(std::sync::Arc::ptr_eq(p.as_ref().unwrap(),next.as_ref().unwrap()));}
  let mut changed=k.clone();changed.owners.swap(0,1);assert!(!cache.get_or_prepare(changed.clone(),||Ok(Some(8))).unwrap().1);
  changed.workspace_uid="other".into();assert!(!cache.get_or_prepare(changed.clone(),||Ok(Some(9))).unwrap().1);
  changed.session_id="new".into();assert!(cache.get_or_prepare(changed.clone(),||Err("reject".into())).is_err());assert!(cache.entry.is_none());
  assert!(!cache.get_or_prepare(k,||Ok(Some(10))).unwrap().1);cache.clear();assert!(cache.entry.is_none());
 }
 #[test]fn preview_token_survives_hits_but_changes_with_origin(){
  let mut cache=PreparedSceneCache::<(u32,u64)>::default();let mut k=key();
  k.live.instances.push(serde_json::from_value(json!({"id":format!("gi_{}","a".repeat(32)),"name":"Panel","definition":{"kind":"system","id":"checker","revision":"a".repeat(64)},"overrides":{},"seed":0,"tileSizeMm":[100,60],"width":100,"height":60})).unwrap());
  let (p,hit,_)=cache.get_or_prepare(k.clone(),||Ok(Some((7,123)))).unwrap();assert!(!hit);
  let (again,hit,_)=cache.get_or_prepare(k.clone(),||panic!("resident hit must not allocate a token")).unwrap();assert!(hit);assert!(std::sync::Arc::ptr_eq(p.as_ref().unwrap(),again.as_ref().unwrap()));
  k.live.instances[0].mapping_origin=rw_material_system::generator_sources::GeneratorMappingOrigin::UvOrigin;
  let (p,hit,_)=cache.get_or_prepare(k,||Ok(Some((7,124)))).unwrap();assert!(!hit);assert_eq!(p.unwrap().1,124);
 }
 #[test]fn composition_preview_reuses_exact_source_and_rejects_changed_or_failed_snapshot(){
  let mut cache=PreparedSceneCache::<(u32,u64)>::default();let mut k=key();k.owners=vec![Some("user:a".into())];k.composition=Some(json!({"generatorSources":{"seed":1},"materialComposition":{"nodes":[]}}));
  let (first,hit,_)=cache.get_or_prepare(k.clone(),||Ok(Some((7,123)))).unwrap();assert!(!hit);
  for _ in 0..30{let (again,hit,_)=cache.get_or_prepare(k.clone(),||panic!("camera-only change must not reprepare")).unwrap();assert!(hit);assert!(std::sync::Arc::ptr_eq(first.as_ref().unwrap(),again.as_ref().unwrap()));}
  k.composition.as_mut().unwrap()["generatorSources"]["seed"]=json!(2);
  assert!(!cache.get_or_prepare(k.clone(),||Ok(Some((8,124)))).unwrap().1);
  k.owners=vec![Some("user:b".into())];assert!(!cache.get_or_prepare(k.clone(),||Ok(Some((9,125)))).unwrap().1);
  k.session_id="next-session".into();assert!(cache.get_or_prepare(k.clone(),||Err("reject".into())).is_err());assert!(cache.entry.is_none());
  assert!(!cache.get_or_prepare(k,||Ok(Some((10,126)))).unwrap().1);
 }
 #[test]fn changed_generator_parameters_and_static_inputs_require_preparation(){
  let mut cache=PreparedSceneCache::<u32>::default();let mut k=key();
  k.live.instances.push(serde_json::from_value(json!({"id":format!("gi_{}","a".repeat(32)),"name":"Panel","definition":{"kind":"system","id":"checker","revision":"a".repeat(64)},"overrides":{},"seed":0,"tileSizeMm":[300,200],"width":300,"height":200})).unwrap());
  assert!(!cache.get_or_prepare(k.clone(),||Ok(Some(1))).unwrap().1);
  k.live.instances[0].seed=1;assert!(!cache.get_or_prepare(k.clone(),||Ok(Some(2))).unwrap().1);
  k.live.instances[0].overrides.insert("size".into(),json!(20));assert!(!cache.get_or_prepare(k.clone(),||Ok(Some(3))).unwrap().1);
  k.static_drafts=Some(WorkspacePreviewDrafts{assets:vec![],bindings:vec![]});assert!(!cache.get_or_prepare(k.clone(),||Ok(None)).unwrap().1);
  assert!(cache.get_or_prepare(k,||panic!("no preparation on exact hit")).unwrap().0.is_none());
 }
}

/// Candidate propagation is an all-or-nothing transformation of the scene DTO.
/// The exact published HEAD is read under the managed session, not supplied by UI.
#[derive(serde::Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct DefinitionUpdate { definition_id:String, expected_revision:Option<String> }
/// Both exact plans have already been admitted in the consumer context.
/// Preserve semantic parameter quantity and execution output interface across PCS revisions.
fn check_runtime_update(old:&Resolved,next:&Resolved,overrides:&BTreeMap<String,Value>,outputs:&[String])->Result<(),String>{
 let a:Value=serde_json::from_str(&old.raw).map_err(|e|e.to_string())?;let b:Value=serde_json::from_str(&next.raw).map_err(|e|e.to_string())?;
 let pcs=a["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA;
 if pcs!=(b["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA){return Err("USS_PROPAGATION_SCHEMA_PENDING".into());}
 if !pcs{let a=rw_texture_engine::parse_recipe(&old.raw).map_err(|e|e.to_string())?;let b=rw_texture_engine::parse_recipe(&next.raw).map_err(|e|e.to_string())?;return rw_texture_engine::check_generator_update(&a,&b,overrides,outputs).map_err(|e|e.to_string());}
 if old.interface.recipe_id!=next.interface.recipe_id||old.interface.boundary!=next.interface.boundary{return Err("USS_PROPAGATION_INTERFACE".into());}
 for p in &old.interface.parameters{
  if let Some(q)=next.interface.parameters.iter().find(|q|q.id==p.id){
   let quantity=|r:&Value|r["parameters"].as_array().and_then(|rows|rows.iter().find(|v|v["id"].as_str()==Some(p.id.as_str()))).map(|v|v["quantity"].clone());
   if p.ty!=q.ty||p.unit!=q.unit||quantity(&a)!=quantity(&b){return Err("USS_PROPAGATION_PARAMETER_TYPE".into());}
  }else if overrides.contains_key(&p.id){return Err("USS_PROPAGATION_PARAMETER_REMOVED".into());}
 }
 for id in outputs{let x=old.interface.outputs.iter().find(|v|&v.id==id).ok_or("USS_OUTPUT_MISSING")?;if next.interface.outputs.iter().find(|v|&v.id==id)!=Some(x){return Err("USS_PROPAGATION_OUTPUT_TYPE".into());}}
 Ok(())
}
fn propagate_candidate(pilot:&mut PilotClient,sources:&mut SceneGeneratorSources,update:&DefinitionUpdate,cache:&mut PcsReadCache)->Result<(String,usize),String>{
 let head=crate::texture_recipe_catalog::active_generator_head(pilot,&update.definition_id)?;
 if update.expected_revision.as_ref().is_some_and(|r|r!=&head){return Err("USS_DEFINITION_HEAD_CHANGED".into());}
 let mut proposed=sources.clone();let mut changed=0usize;
 for i in &mut proposed.instances {
  if i.definition.kind!=SourceKind::Project||i.definition.id!=update.definition_id||i.definition.revision==head{continue;}
  let old=resolve_outputs(pilot,i,None,cache,||false).map_err(|e|format!("USS_PROPAGATION_OLD_SOURCE instance={}: {e}",i.id))?;
  let mut next=i.clone();next.definition.revision=head.clone();
  let candidate=resolve_outputs(pilot,&next,None,cache,||false).map_err(|e|format!("USS_PROPAGATION_CANDIDATE instance={}: {e}",i.id))?;
  let outputs=sources.connections.iter().filter(|c|c.instance_id==i.id).map(|c|c.output_id.clone()).collect::<Vec<_>>();
  check_runtime_update(&old,&candidate,&i.overrides,&outputs).map_err(|e|format!("USS_PROPAGATION_CONFLICT instance={}: {e}",i.id))?;
  validate_ports(&candidate,sources.connections.iter().filter(|c|c.instance_id==i.id).cloned())?;
  *i=next;changed+=1;
 }
 *sources=proposed;Ok((head,changed))
}
/// Exact interface for the selected instance. The UI never obtains a writable
/// recipe or authority to substitute the current HEAD implicitly.
#[tauri::command]
pub async fn rw_uss_instance_interface(window:tauri::WebviewWindow,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,instance:GeneratorInstance,project:Option<Value>)->Result<Value,String>{
 crate::procedural_texture_preview::editor(&window)?;
 let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{
  let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;
  let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
  let d=SceneGeneratorSources{instances:vec![instance.clone()],..Default::default()};
  d.validate(&BTreeSet::new(),&[])?;
  let mut cache=PcsReadCache::default();
  let effective=if let Some(project)=project{
   let authored:SceneGeneratorSources=serde_json::from_value(project["generatorSources"].clone()).map_err(|_|"USS_SOURCE_SCHEMA")?;
   if !authored.instances.iter().any(|i|i==&instance){return Err("PCS_EDIT_STALE".into());}
   let (_,resolved)=crate::material_composition_host::validate_authorized_cached(&project,pilot,&mut cache)?;
   resolved.instances.into_iter().find(|i|i.id==instance.id).ok_or("PCS_SOURCE_MISSING")?
  }else{instance.clone()};
  let r=resolve_outputs(pilot,&effective,None,&mut cache,||false)?;
  let raw:Value=serde_json::from_str(&r.raw).map_err(|_|"USS_SOURCE_SCHEMA")?;
  let pcs_parameters=if raw["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA{raw["parameters"].as_array().ok_or("PCS_SOURCE_SCHEMA")?.iter().filter(|p|p["visibility"]=="public"&&r.interface.parameters.iter().any(|d|p["id"].as_str()==Some(d.id.as_str()))).cloned().collect::<Vec<_>>()}else{vec![]};
  // A missing/archived HEAD does not invalidate an accepted exact source.
  let head=if instance.definition.kind==SourceKind::Project{crate::texture_recipe_catalog::active_generator_head(pilot,&instance.definition.id).ok()}else{None};
  let mut interface=serde_json::to_value(&r.interface).map_err(|_|"USS_SOURCE_SCHEMA")?;
  if let Some(outputs)=interface["outputs"].as_array_mut(){for (row,o) in outputs.iter_mut().zip(&r.interface.outputs){if let Some((_,key,_))=generator_bundle_member(o){row["bundleKey"]=json!(key);}else{row["bundleStatus"]=json!("UNSUPPORTED_FIELD_TRANSPORT");}
   use rw_material_system::material_ir::FieldProjection;
   row["projectionPorts"]=json!(FieldProjection::ALL.iter().copied().filter(|p|p.admits(&o.semantic,&o.encoding,&o.field_type)).map(|p|json!({"id":format!("projected:{}:{}",p.port_name(),o.id),"type":p.result_type().as_str(),"component":p.port_name(),"outputId":o.id})).collect::<Vec<_>>());
  }}
  Ok(json!({"schema":"rw.uss.interface/1","definition":instance.definition,"interface":interface,"headRevision":head,"pcsParameters":pcs_parameters,"effectiveOverrides":effective.overrides}))
 }).await.map_err(|_|"USS_INTERFACE_WORKER_FAILED".to_owned())?
}
/// Main-window candidate admission. No authoring or GPU state is committed here.
#[tauri::command]
pub async fn rw_uss_prepare_candidate(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,mut sources:SceneGeneratorSources,users:Vec<String>,owners:Vec<String>,static_drafts:Option<WorkspacePreviewDrafts>,definition_update:Option<DefinitionUpdate>,project:Option<Value>)->Result<Value,String>{
 use tauri::Manager;
 if window.label()!="main"||users.len()>128||owners.len()>128||users.iter().any(|id|!id.starts_with("user:")||id.len()>96){return Err("USS_CANDIDATE_SCOPE".into());}
 let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{
  let user_set=users.iter().map(String::as_str).collect::<BTreeSet<_>>();
  if user_set.len()!=users.len()||owners.iter().any(|o|!user_set.contains(o.as_str())){return Err("USS_CANDIDATE_SCOPE".into());}
  let owner_rows=owners.iter().map(|o|Some(o.as_str())).collect::<Vec<_>>();
  let root=app.path().app_local_data_dir().map_err(|e|format!("USS_RUNTIME_LOCAL:{e}"))?.join("compiled_texture_cas").join("v1");
  let service=crate::material_published_preview::service(&root)?;
  let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;
  let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
  sources.validate(&user_set,static_drafts.as_ref().map_or(&[][..],|s|s.bindings.as_slice()))?;
  let mut cache=PcsReadCache::default();
  if project.is_some()&&definition_update.is_some(){return Err("PCS_GENERATOR_CONTROL_IN_USE".into());}
  let propagated=definition_update.as_ref().map(|u|propagate_candidate(pilot,&mut sources,u,&mut cache)).transpose().map_err(|e|{crate::startup_log("USS_PROPAGATION_REJECTED",&e);e})?;
  if let Some(project)=project{
   let authored:SceneGeneratorSources=serde_json::from_value(project["generatorSources"].clone()).map_err(|_|"USS_SOURCE_SCHEMA")?;
   if authored!=sources{return Err("PCS_EDIT_STALE".into());}
   let (_,resolved)=crate::material_composition_host::validate_authorized_cached(&project,pilot,&mut cache)?;sources=resolved;
  }
  verify_document_cached(pilot,&sources,&mut cache)?;
  let packet=prepare_combined_cached(&service,pilot,&sources,static_drafts.as_ref(),&user_set,&owner_rows,&mut cache)?;
  let (images,records)=crate::material_workspace_compiled::scene_packet_counts(&packet);
  let mut receipt=json!({"schema":"rw.uss.candidate/1","accepted":true,"images":images,"records":records});
  if let Some((revision,count))=propagated{crate::startup_log("USS_PROPAGATION_PREPARED",&format!("revision={revision} instances={count}"));receipt["propagation"]=json!({"revision":revision,"updatedInstances":count});}
  Ok(receipt)
 }).await.map_err(|_|"USS_CANDIDATE_WORKER_FAILED".to_owned())?
}

#[cfg(test)]
mod composition_binding_tests {
 use super::*;
 use rw_material_system::{material_graph::{FieldKind,Operator},generator_sources::GeneratorAddressMode};
 #[test]
 fn direct_generator_binding_keeps_mapping_and_rejects_unqualified_projection(){
  let mut i:GeneratorInstance=serde_json::from_value(json!({"id":format!("gi_{}","a".repeat(32)),"name":"Source","definition":{"kind":"system","id":"psl_test","revision":"a".repeat(64)},"overrides":{},"seed":0,"tileSizeMm":[200.0,120.0],"width":64,"height":40})).unwrap();
  let mut c=GeneratorConnection{instance_id:i.id.clone(),output_id:"baseColor".into(),material_id:"user:base".into(),input:"base_color".into(),channels:"rgb".into()};
  let (kind,map,projection)=composition_binding_projection(&i,&c,"baseColor","srgb8.rgb","clamp").unwrap();assert_eq!(kind,FieldKind::Color);assert!(projection.is_none());assert_eq!(map,Operator::Metric{repeat_mm:[200.,120.],rotation_deg:0.,offset_u:0.5,offset_v:0.5,address:GeneratorAddressMode::Clamp});
  i.mapping_transform=Some(rw_material_system::project_textures::TextureUvTransform{rotation_deg:90.,offset_u:0.25,offset_v:-0.25});i.mapping_address=Some(GeneratorAddressMode::Mirror);
  c.input="specular_roughness".into();c.channels="r".into();let (kind,map,projection)=composition_binding_projection(&i,&c,"roughness","data8.r","wrap").unwrap();assert_eq!(kind,FieldKind::Scalar);assert!(projection.is_none());assert_eq!(map,Operator::Metric{repeat_mm:[200.,120.],rotation_deg:90.,offset_u:0.25,offset_v:-0.25,address:GeneratorAddressMode::Mirror});
  assert_eq!(composition_binding_projection(&i,&c,"roughness","data16.r","wrap").unwrap(),(kind,map.clone(),None));
  assert!(composition_binding_projection(&i,&c,"height","data16.r","wrap").is_err());
  assert_eq!(composition_binding_projection(&i,&c,"packedData","data8.rgb","wrap").unwrap().2,Some(rw_material_system::material_ir::FieldProjection::Red));assert!(composition_binding_projection(&i,&c,"metalness","data8.r","wrap").is_err());
  c.input="geometry_normal".into();c.channels="rgb".into();assert_eq!(composition_binding_projection(&i,&c,"normalTS","normal8.rgb","wrap").unwrap().0,FieldKind::Normal);
 }
}

#[cfg(test)]
mod generator_bundle_role_tests{
 use super::*;
 use rw_material_system::material_graph::{Channel,FieldKind};
 fn output(id:&str,semantic:&str,encoding:&str,field_type:&str)->rw_texture_engine::GeneratorOutput{rw_texture_engine::GeneratorOutput{id:id.into(),semantic:semantic.into(),encoding:encoding.into(),field_type:field_type.into()}}
 #[test]
 fn declared_roles_are_exact_and_generic_outputs_do_not_guess_material_properties(){
  assert_eq!(generator_bundle_member(&output("base","baseColor","srgb8.rgb","F.color3")),Some((Some(Channel::BaseColor),"base_color".into(),FieldKind::Color)));
  assert_eq!(generator_bundle_member(&output("rough","roughness","data16.r","F.float")),Some((Some(Channel::Roughness),"specular_roughness".into(),FieldKind::Scalar)));
  assert_eq!(generator_bundle_member(&output("roughness","mask","data16.r","F.mask")),Some((None,"rw.generator.mask/1:roughness".into(),FieldKind::Mask)));
  assert_eq!(generator_bundle_member(&output("base","color","srgb8.rgb","F.color3")),Some((None,"rw.generator.color/1:base".into(),FieldKind::Color)));
  assert!(generator_bundle_member(&output("height","height","data16.r","F.float")).is_none());
 }
}
