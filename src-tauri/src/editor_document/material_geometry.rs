//! BLOCK II authoring attachment and CPU section/attribute preparation.
//! ObjectRecord is the only geometry-side authority. Object default material
//! remains in the existing appearance assignment table. No GPU ordinal is saved.
use super::DocumentState;
use rw_kernel::{Mesh, evaluation::GeometryEvaluator, material_geometry as core};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};

pub(crate) const KEY:&str="rwMaterialGeometry";
const SCHEMA:&str="rw.scene.materialGeometry/1";
const MAX_OBJECTS:usize=128;
const MAX_OBJECT_BYTES:usize=256*1024;
const MAX_TOTAL_BYTES:usize=1024*1024;
const MAX_TOTAL_JSON_BYTES:usize=4*1024*1024;
const MAX_ROWS:usize=512;
const MAX_ATTRIBUTES:usize=16;
const MAX_CORNERS:usize=2_000_000;

fn uid(s:&str,limit:usize)->bool{!s.is_empty()&&s.len()<=limit&&!s.chars().any(char::is_control)}
fn material_id(s:&str)->bool{uid(s,96)&&(s.strip_prefix("builtin:").or_else(||s.strip_prefix("user:")).is_some_and(|id|!id.is_empty()))}
fn hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}

#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Slot{slot_uid:String,slot_id:u32,material_uid:String}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Assignment{target_uid:String,slot_uid:String}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Override{slot_uid:String,material_uid:String}
#[derive(Clone,Debug,Default,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Regions{slots:Vec<Slot>,body_assignments:Vec<Assignment>,surface_assignments:Vec<Assignment>,instance_overrides:Vec<Override>}
impl Regions{
 fn validate(&self)->Result<(),String>{
  if self.slots.len()>MAX_ROWS||self.body_assignments.len()>MAX_ROWS||self.surface_assignments.len()>MAX_ROWS||self.instance_overrides.len()>MAX_ROWS{return Err("MAS_REGION_BUDGET".into())}
  let mut slots=BTreeSet::new();let mut numbers=BTreeSet::new();
  for s in &self.slots{if !uid(&s.slot_uid,128)||!material_id(&s.material_uid)||!slots.insert(s.slot_uid.as_str())||!numbers.insert(s.slot_id){return Err("MAS_SLOT_DUPLICATE_OR_INVALID".into())}}
  for rows in [&self.body_assignments,&self.surface_assignments]{let mut targets=BTreeSet::new();for a in rows{if !uid(&a.target_uid,1024)||!slots.contains(a.slot_uid.as_str())||!targets.insert(a.target_uid.as_str()){return Err("MAS_ASSIGNMENT_DUPLICATE_OR_INVALID".into())}}}
  let mut targets=BTreeSet::new();for a in &self.instance_overrides{if !slots.contains(a.slot_uid.as_str())||!targets.insert(a.slot_uid.as_str())||!material_id(&a.material_uid){return Err("MAS_OVERRIDE_INVALID".into())}}
  Ok(())
 }
 fn references(&self)->impl Iterator<Item=&str>{self.slots.iter().map(|s|s.material_uid.as_str()).chain(self.instance_overrides.iter().map(|s|s.material_uid.as_str()))}
 fn resolve(&self,snapshot:&core::GeometrySnapshot,default:Option<&str>,known:&BTreeSet<String>)->Result<Vec<core::MaterialSection>,String>{
  let set=core::MaterialSet{object_default:default.map(str::to_owned),slots:self.slots.iter().map(|s|core::MaterialSlot{uid:s.slot_uid.clone(),number:s.slot_id,material_uid:s.material_uid.clone()}).collect(),body_assignments:self.body_assignments.iter().map(|a|(a.target_uid.clone(),a.slot_uid.clone())).collect(),surface_assignments:self.surface_assignments.iter().map(|a|(a.target_uid.clone(),a.slot_uid.clone())).collect()};
  let overrides=self.instance_overrides.iter().map(|a|(a.slot_uid.clone(),a.material_uid.clone())).collect::<Vec<_>>();
  core::resolve_material_sections(snapshot,&set,&overrides,known)
 }
}

#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct AttributeDescriptor{
 attribute_uid:String,name:String,semantic:String,domain:core::AttributeDomain,
 data_type:String,arity:u8,encoding:String,interpolation:String,unit:String,revision:u64,
 geometry_sha256:String,element_count:usize,byte_length:usize,payload_sha256:String,
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Attribute{descriptor:AttributeDescriptor,values:Vec<f32>}
fn receipt_hash(domain:&[u8],value:&Value)->Result<String,String>{
 let mut h=Sha256::new();h.update(domain);h.update(serde_json::to_vec(value).map_err(|_|"MG_RECEIPT_ENCODING")?);Ok(format!("{:x}",h.finalize()))
}
fn payload_hash(values:&[f32])->String{rw_kernel_gpu::regional_material::attribute_payload_hash(values)}

impl Attribute{
 fn typed_values(&self)->Result<core::AttributeValues,String>{
  let d=&self.descriptor;
  match(d.semantic.as_str(),d.arity,d.encoding.as_str()){
   ("color.linear-srgb",4,"LINEAR_SRGB_RGBA") if self.values.len()%4==0=>Ok(core::AttributeValues::LinearRgba(self.values.chunks_exact(4).map(|v|[v[0],v[1],v[2],v[3]]).collect())),
   ("mask.normalized",1,"LINEAR_DATA")=>Ok(core::AttributeValues::Mask(self.values.clone())),
   _=>Err("GAS_DESCRIPTOR_UNSUPPORTED".into())
  }
 }
 fn validate(&self)->Result<usize,String>{
  let d=&self.descriptor;
  if !uid(&d.attribute_uid,128)||!uid(&d.name,128)||d.data_type!="FLOAT32"||d.interpolation!="LINEAR"||d.unit!="1"||d.revision==0||!hash(&d.geometry_sha256)||!hash(&d.payload_sha256)||self.values.len().checked_mul(4).filter(|n|*n<=MAX_OBJECT_BYTES)!=Some(d.byte_length)||d.element_count==0{return Err("GAS_DESCRIPTOR_INVALID".into())}
  let (count,bytes)=self.typed_values()?.validated_size()?;
  if count!=d.element_count||bytes!=d.byte_length||payload_hash(&self.values)!=d.payload_sha256{return Err("GAS_PAYLOAD_MISMATCH".into())}
  Ok(bytes)
 }
 fn bind<'a>(&self,snapshot:&'a core::GeometrySnapshot,geometry_sha:&str)->Result<core::GeometryAttribute<'a>,String>{
  if self.descriptor.geometry_sha256!=geometry_sha{return Err("GAS_REPROJECT_REQUIRED".into())}
  let d=&self.descriptor;
  core::GeometryAttribute::admit(snapshot,d.attribute_uid.clone(),d.revision,d.domain,self.typed_values()?,MAX_OBJECT_BYTES)
 }
}

#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct Attachment{schema:String,regions:Regions,attributes:Vec<Attribute>}
impl Attachment{
 fn empty()->Self{Self{schema:SCHEMA.into(),regions:Regions::default(),attributes:vec![]}}
 fn parse(value:&Value)->Result<Self,String>{
  // Before typed decode, bound the raw payload. The project already has a
  // 16 MiB envelope gate; this tighter budget prevents unbounded per-object data.
  if serde_json::to_vec(value).map_err(|_|"MG_ATTACHMENT_INVALID")?.len()>2*1024*1024{return Err("MG_ATTACHMENT_BUDGET".into())}
  let source:Self=serde_json::from_value(value.clone()).map_err(|_|"MG_ATTACHMENT_INVALID")?;source.validate()?;Ok(source)
 }
 fn validate(&self)->Result<usize,String>{
  if self.schema!=SCHEMA||self.attributes.len()>MAX_ATTRIBUTES||self.regions.slots.is_empty()&&self.attributes.is_empty(){return Err("MG_ATTACHMENT_INVALID".into())}
  self.regions.validate()?;let mut total=0usize;let mut ids=BTreeSet::new();
  for a in &self.attributes{if !ids.insert(a.descriptor.attribute_uid.as_str()){return Err("GAS_ATTRIBUTE_DUPLICATE".into())}total=total.checked_add(a.validate()?).ok_or("GAS_ATTRIBUTE_BUDGET")?;}
  if total>MAX_OBJECT_BYTES{return Err("GAS_ATTRIBUTE_BUDGET".into())}Ok(total)
 }
 fn validate_refs(&self,known:&BTreeSet<String>)->Result<(),String>{
  if self.regions.references().any(|id|!known.contains(id)){return Err("MAS_EXPLICIT_MATERIAL_MISSING".into())}Ok(())
 }
 fn bind<'a>(&self,snapshot:&'a core::GeometrySnapshot,geometry_sha:&str,default:Option<&str>,known:&BTreeSet<String>)->Result<(Vec<core::MaterialSection>,Vec<core::GeometryAttribute<'a>>),String>{
  let sections=self.regions.resolve(snapshot,default,known)?;
  let attributes=self.attributes.iter().map(|a|a.bind(snapshot,geometry_sha)).collect::<Result<Vec<_>,_>>()?;
  Ok((sections,attributes))
 }
}

/// Geometry proof is over exact kernel f64 coordinates in mm and ordered u32
/// triangle indices, not a process-local cache hash or lossy GPU coordinates.
fn geometry_hash(mesh:&Mesh)->Result<String,String>{
 if mesh.vertices.is_empty()||mesh.faces.is_empty()||mesh.vertices.len()>MAX_CORNERS||mesh.faces.len()>MAX_CORNERS/3||mesh.vertices.iter().any(|p|!p.is_finite())||mesh.faces.iter().flatten().any(|&i|i as usize>=mesh.vertices.len()){return Err("GAS_GEOMETRY_BUDGET_OR_INVALID".into())}
 let mut h=Sha256::new();h.update(b"RW_GAS_GEOMETRY_F64_MM_1\0");h.update((mesh.vertices.len() as u64).to_le_bytes());
 for v in &mesh.vertices{for x in [v.x,v.y,v.z]{h.update(x.to_bits().to_le_bytes());}}
 h.update((mesh.faces.len() as u64).to_le_bytes());for face in &mesh.faces{for i in face{h.update(i.to_le_bytes());}}
 Ok(format!("{:x}",h.finalize()))
}

pub(crate) fn collect(objects:&[rw_kernel::universal_object::ObjectRecord])->Result<BTreeMap<String,Attachment>,String>{
 let mut result=BTreeMap::new();let mut total=0usize;let mut json_bytes=0usize;
 for o in objects{if let Some(value)=o.extensions.get(KEY){
  json_bytes=json_bytes.checked_add(serde_json::to_vec(value).map_err(|_|"MG_ATTACHMENT_INVALID")?.len()).ok_or("MG_DOCUMENT_BUDGET")?;
  let source=Attachment::parse(value)?;total=total.checked_add(source.validate()?).ok_or("MG_DOCUMENT_BUDGET")?;
  if total>MAX_TOTAL_BYTES||json_bytes>MAX_TOTAL_JSON_BYTES||result.len()>=MAX_OBJECTS{return Err("MG_DOCUMENT_BUDGET".into())}
  result.insert(o.id.clone(),source);
 }}Ok(result)
}
/// Save/Open uses the already admitted material catalog, never a JS-provided
/// list of names. A stale geometry pin is retained for explicit recovery.
pub(crate) fn validate_document_material_refs(document:&Value,known:&BTreeSet<String>)->Result<(),String>{
 let objects=document["objects"].as_array().ok_or("MG_DOCUMENT_INVALID")?;
 let mut count=0usize;let mut total=0usize;let mut json_bytes=0usize;
 for o in objects{if let Some(raw)=o.get(KEY){let a=Attachment::parse(raw)?;a.validate_refs(known)?;count+=1;total=total.checked_add(a.validate()?).ok_or("MG_DOCUMENT_BUDGET")?;json_bytes=json_bytes.checked_add(serde_json::to_vec(raw).map_err(|_|"MG_ATTACHMENT_INVALID")?.len()).ok_or("MG_DOCUMENT_BUDGET")?;}}
 if count>MAX_OBJECTS||total>MAX_TOTAL_BYTES||json_bytes>MAX_TOTAL_JSON_BYTES{return Err("MG_DOCUMENT_BUDGET".into())}Ok(())
}
fn snapshot(doc:&DocumentState,id:&str)->Result<core::GeometrySnapshot,String>{
 let mut input=doc.geometry_input_for(id)?;
 if input.bodies.as_ref().is_some_and(|set|set.bodies.iter().any(|b|!b.material_bindings.is_empty())){return Err("MAS_LEGACY_BODY_BINDINGS_UNRESOLVED".into())}
 // A hidden object may still be authored. Visibility is not geometry identity.
 input.visible=true;let mut snap=GeometryEvaluator::new().native_geometry(&input)?;qualify_body_surfaces(doc,&input,&mut snap)?;Ok(snap)
}
// Both authoring and managed RegionalScenePlan use the same graph-qualified
// body/surface provenance, on the exact native tessellation snapshot.
fn qualify_body_surfaces(doc:&DocumentState,input:&rw_kernel::evaluation::GeometryInput,snap:&mut core::GeometrySnapshot)->Result<(),String>{
 let object=doc.objects().iter().find(|o|o.id==input.object_id).ok_or("MG_REGIONAL_INSTANCE_IDENTITY")?;
 if let Some(graph)=&object.construction{snap.qualify_body_surfaces(input,graph)?;}Ok(())
}
fn attachment(doc:&DocumentState,id:&str)->Result<Option<Attachment>,String>{
 let object=doc.objects().iter().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
 object.extensions.get(KEY).map(Attachment::parse).transpose()
}
fn geometry_targets(snapshot:&core::GeometrySnapshot)->Value{
 json!({"bodies":snapshot.body_sections().iter().map(|s|json!({"bodyUid":s.body_uid,"visible":s.visible,"firstTriangle":s.first_triangle,"triangleCount":s.triangle_count})).collect::<Vec<_>>(),"surfaces":snapshot.surface_sections().iter().map(|s|json!({"surfaceUid":s.surface_uid,"firstTriangle":s.first_triangle,"triangleCount":s.triangle_count})).collect::<Vec<_>>(),"producerBodyRoles":snapshot.body_role_sections().iter().map(|s|json!({"bodyUid":s.body_uid,"role":s.role,"firstTriangle":s.first_triangle,"triangleCount":s.triangle_count})).collect::<Vec<_>>()})
}
/// Candidate mutation. Validate every current target and exact attribute pin
/// BEFORE changing any extension; existing Document command owns history.
pub(crate) fn candidate(doc:&DocumentState,id:&str,raw:&Value)->Result<Value,String>{
 let source=Attachment::parse(raw)?;let snapshot=snapshot(doc,id)?;let sha=geometry_hash(snapshot.mesh())?;
 // Structural admission uses only declared local references. Authoritative
 // catalog membership is checked at project Save/Open and prepare, not here.
 let declared=source.regions.references().map(str::to_owned).collect();
 source.bind(&snapshot,&sha,None,&declared)?;
 if let Some(old)=attachment(doc,id)?{for a in &source.attributes{if let Some(b)=old.attributes.iter().find(|b|b.descriptor.attribute_uid==a.descriptor.attribute_uid){
  if a.descriptor.revision<b.descriptor.revision||a.descriptor.revision==b.descriptor.revision&&a!=b{return Err("GAS_REVISION_CONFLICT".into())}
 }}}
 serde_json::to_value(source).map_err(|_|"MG_ATTACHMENT_INVALID".into())
}

/// Copy identity comes from the existing semantic topology producers, never
/// from parsing UID strings or matching coordinates. BodySet IDs are local to
/// an object's construction. For scoped primitives map the proven role only.
pub(crate) fn remap_copy(doc:&DocumentState,old_id:&str,new_id:&str)->Result<Option<Value>,String>{
 let Some(mut source)=attachment(doc,old_id)? else{return Ok(None)};
 if !source.regions.body_assignments.is_empty()||!source.regions.surface_assignments.is_empty(){
  let old=snapshot(doc,old_id)?;let new=snapshot(doc,new_id)?;
  let a=doc.geometry_input_for(old_id)?.topology_snapshot()?;let b=doc.geometry_input_for(new_id)?.topology_snapshot()?;
  for assignment in &mut source.regions.body_assignments{
   if old.body_sections().iter().any(|s|s.body_uid==assignment.target_uid)&&new.body_sections().iter().any(|s|s.body_uid==assignment.target_uid){continue}
   if a.status!="RESOLVED"||b.status!="RESOLVED"||a.body_uid.as_deref()!=Some(assignment.target_uid.as_str()){return Err("MAS_COPY_BODY_UNRESOLVED".into())}
   let target=b.body_uid.as_ref().ok_or("MAS_COPY_BODY_UNRESOLVED")?;
   if !new.body_sections().iter().any(|s|&s.body_uid==target){return Err("MAS_COPY_BODY_UNRESOLVED".into())}assignment.target_uid=target.clone();
  }
  for assignment in &mut source.regions.surface_assignments{
   if let Some(target)=old.copied_body_surface(&assignment.target_uid,&new)?{assignment.target_uid=target;continue}
   if a.status!="RESOLVED"||b.status!="RESOLVED"||!old.surface_sections().iter().any(|s|s.surface_uid==assignment.target_uid){return Err("MAS_COPY_SURFACE_UNRESOLVED".into())}
   let feature=a.features.iter().find(|f|f.uid==assignment.target_uid&&f.kind=="face").ok_or("MAS_COPY_SURFACE_UNRESOLVED")?;
   let target=b.features.iter().find(|f|f.kind=="face"&&f.role==feature.role).ok_or("MAS_COPY_SURFACE_UNRESOLVED")?;
   if !new.surface_sections().iter().any(|s|s.surface_uid==target.uid){return Err("MAS_COPY_SURFACE_UNRESOLVED".into())}assignment.target_uid=target.uid.clone();
  }
 }
 // Exact copy has identical attribute geometry hash; no automatic reprojection.
 // Stale pins are preserved for explicit recovery.
 source.validate()?;Ok(Some(serde_json::to_value(source).map_err(|_|"MG_ATTACHMENT_INVALID")?))
}

#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct InspectRequest{expected_revision:u64,known_materials:Vec<String>,object_default:Option<String>,sample:Option<SampleRequest>}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct SampleRequest{triangle:usize,barycentric:[f64;3]}

/// Non-executable preparation receipt for the subsequent coordinated GPU wire.
/// Known material IDs supplied here are a candidate catalog, not authorization.
/// Material owners are transient, deterministic and separate from Slot IDs.
pub(crate) fn inspect(doc:&DocumentState,id:&str,payload:&Value)->Result<Value,String>{
 let request:InspectRequest=serde_json::from_value(payload.clone()).map_err(|_|"MG_INSPECT_INVALID")?;
 if request.expected_revision!=doc.data.document.revision{return Err("MG_STALE_REVISION".into())}
 if request.known_materials.len()>256||request.known_materials.iter().any(|id|!material_id(id)){return Err("MG_INSPECT_CATALOG".into())}
 let known=request.known_materials.iter().cloned().collect::<BTreeSet<_>>();if known.len()!=request.known_materials.len(){return Err("MG_INSPECT_CATALOG".into())}
 let snap=snapshot(doc,id)?;let sha=geometry_hash(snap.mesh())?;
 let a=attachment(doc,id)?.unwrap_or_else(Attachment::empty);
 let (sections,attrs)=a.bind(&snap,&sha,request.object_default.as_deref(),&known)?;
 let plan=core::SectionPlan::from_sections(snap.mesh().faces.len(),sections)?;
 let owners=plan.owners.iter().map(|m|match m{core::ResolvedMaterial::DefaultNeutral=>None,core::ResolvedMaterial::Local(uid)=>Some(uid.as_str())}).collect::<Vec<_>>();
 let rows=plan.bindings.iter().map(|s|json!({"firstTriangle":s.first_triangle,"triangleCount":s.triangle_count,"slotUid":s.slot_uid,"ownerIndex":s.owner_index})).collect::<Vec<_>>();
 // Independent keys for geometry, regional binding and attribute streams.
 // Do not include camera, transform, document revision or unused slot order.
 let binding_sha=receipt_hash(b"RW_MAS_BINDINGS_1\0",&json!({"owners":owners,"sections":rows}))?;
 let mut descriptors=a.attributes.iter().map(|attribute|&attribute.descriptor).collect::<Vec<_>>();descriptors.sort_by(|a,b|a.attribute_uid.cmp(&b.attribute_uid));
 let layout=descriptors.iter().map(|d|json!({"attributeUid":d.attribute_uid,"semantic":d.semantic,"domain":d.domain,"dataType":d.data_type,"arity":d.arity,"encoding":d.encoding,"interpolation":d.interpolation,"unit":d.unit,"elementCount":d.element_count})).collect::<Vec<_>>();
 let pins=descriptors.iter().map(|d|json!({"attributeUid":d.attribute_uid,"revision":d.revision,"geometrySha256":d.geometry_sha256,"payloadSha256":d.payload_sha256})).collect::<Vec<_>>();
 let layout_sha=receipt_hash(b"RW_GAS_LAYOUT_1\0",&json!(layout))?;
 let attribute_sha=receipt_hash(b"RW_GAS_PAYLOAD_SET_1\0",&json!(pins))?;
 let sample=if let Some(s)=request.sample{
  let point=core::SurfacePoint::admit(&snap,s.triangle,s.barycentric)?;
  let values=attrs.iter().map(|attr|{let v=match attr.sample(&point)?{core::AttributeSample::LinearRgba(v)=>json!(v),core::AttributeSample::Mask(v)=>json!(v)};Ok(json!({"attributeUid":attr.uid(),"revision":attr.revision(),"value":v}))}).collect::<Result<Vec<Value>,String>>()?;
  let binding=plan.at(point.triangle())?;
  let frame=sample_frame(doc,id,&snap,&point)?;
  let world=doc.preview_world_matrices(&[],&[id.to_owned()])?;let transform=core::WorldShadingTransform::admit(world[0])?;
  let p=point.position_mm;let n=point.geometric_normal;
  let world_frame=frame.as_ref().map(|f|transform.frame(f.normal,f.tangent,f.handedness)).transpose()?;
  Some(json!({"slotUid":binding.slot_uid,"ownerIndex":binding.owner_index,"triangle":point.triangle(),"barycentric":point.barycentric(),"positionMm":point.position_mm,"geometricNormal":point.geometric_normal,"bodyUid":point.body_uid()?,"surfaceUid":point.surface_uid()?,"producerRole":snap.producer_role_at(point.triangle())?,"attributes":values,"authoredFrame":frame,"worldContext":{"space":"WORLD","positionMm":transform.position([p.x,p.y,p.z])?,"geometricNormal":transform.geometric_normal([n.x,n.y,n.z])?,"authoredFrame":world_frame}}))
 }else{None};
 Ok(json!({"schema":"rw.materialGeometry.cpuPreparation/1","scope":"CANDIDATE_CPU_REFERENCE_NOT_GPU","documentRevision":request.expected_revision,"objectUid":id,"geometrySha256":sha,"bindingSha256":binding_sha,"attributeLayoutSha256":layout_sha,"attributePayloadSha256":attribute_sha,"pointCount":snap.mesh().vertices.len(),"cornerCount":snap.mesh().faces.len()*3,"targets":geometry_targets(&snap),"owners":owners,"sections":rows,"attributes":a.attributes,"sample":sample}))
}

/// Candidate scene capture for the next GPU transport. The actual document
/// and existing geometry evaluator own all positions, indices, world matrices,
/// semantic targets and GAS pins. The supplied catalog is a diagnostic input,
/// not a project authorization or a renderer submission.
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct ScenePrepareRequest{expected_revision:u64,known_materials:Vec<String>,object_defaults:BTreeMap<String,String>}
fn prepare_regional_scene(doc:&DocumentState,request:&ScenePrepareRequest,eval:&mut GeometryEvaluator)->Result<rw_kernel_gpu::regional_material::RegionalScenePlan,String>{
 use rw_kernel_gpu::regional_material as gpu;
 if request.expected_revision!=doc.data.document.revision{return Err("MG_STALE_REVISION".into())}
 if request.known_materials.len()>256||request.known_materials.iter().any(|id|!material_id(id)){return Err("MG_INSPECT_CATALOG".into())}
 let known=request.known_materials.iter().cloned().collect::<BTreeSet<_>>();if known.len()!=request.known_materials.len(){return Err("MG_INSPECT_CATALOG".into())}
 let ids=doc.objects().iter().map(|o|o.id.as_str()).collect::<BTreeSet<_>>();
 if request.object_defaults.len()>ids.len()||request.object_defaults.iter().any(|(id,m)|!ids.contains(id.as_str())||!known.contains(m)){return Err("MAS_EXPLICIT_MATERIAL_MISSING".into())}
 let attachments=collect(doc.objects())?;for a in attachments.values(){a.validate_refs(&known)?;}
 let (revision,inputs,issues)=doc.native_material_geometry_inputs()?;
 let input_by_id=inputs.iter().filter(|i|attachments.contains_key(&i.geometry.object_id)).map(|i|(i.geometry.object_id.clone(),i.geometry.clone())).collect::<BTreeMap<_,_>>();
 // One evaluator instance supplies canonical geometry and semantic ranges.
 let kernel=rw_kernel::render_scene::assemble_render_scene_with(revision,inputs,issues,|i|eval.native_mesh(i))?;
 if !kernel.issues.is_empty(){return Err(format!("MG_REGIONAL_GEOMETRY_ISSUE:{}",kernel.issues[0].object_id))}
 let mut scene=crate::render_scene_adapter::kernel_to_wire_scene(&kernel,"rw.max.regional.candidate")?;
 crate::render_scene_adapter::apply_uv_qa_fixtures(&mut scene,&crate::render_scene_adapter::collect_uv_qa_fixtures(doc.objects())?)?;
 crate::render_scene_adapter::apply_authored_uv_sources(&mut scene,&super::authored_uv::collect(doc.objects())?)?;
 let mesh_by_id=scene.meshes.iter().map(|m|Ok((m.id.as_str(),(m,gpu::wire_geometry_hash(m)?)))).collect::<Result<BTreeMap<_,_>,String>>()?;
 let mut sources=Vec::with_capacity(scene.instances.len());
 for instance in &scene.instances{
  let (mesh,carrier_sha)=mesh_by_id.get(instance.mesh_id.as_str()).ok_or("MG_REGIONAL_MESH_MISSING")?;
  let default=request.object_defaults.get(&instance.id).cloned();
  let mut sections=Vec::new();let mut attributes=Vec::new();
  if let Some(a)=attachments.get(&instance.id){
   let input=input_by_id.get(&instance.id).ok_or("MG_REGIONAL_INSTANCE_IDENTITY")?;
   if input.bodies.as_ref().is_some_and(|s|s.bodies.iter().any(|b|!b.material_bindings.is_empty())){return Err("MAS_LEGACY_BODY_BINDINGS_UNRESOLVED".into())}
   let mut snap=eval.native_geometry(input)?;qualify_body_surfaces(doc,input,&mut snap)?;
   // Exact FP32 carrier correspondence, while GAS still validates its full
   // F64 kernel geometry pin. No primitive reorder, seam expansion or guessing.
   let actual=snap.mesh();
   if actual.vertices.len()*3!=mesh.positions.len()||actual.faces.len()*3!=mesh.indices.len()||!actual.vertices.iter().flat_map(|p|[p.x,p.y,p.z]).map(|v|f64::from(v as f32)).eq(mesh.positions.iter().copied())||!actual.faces.iter().flatten().copied().eq(mesh.indices.iter().copied()){return Err("MG_REGIONAL_MESH_ORDER_MISMATCH".into())}
   let sha=geometry_hash(actual)?;let (rows,_)=a.bind(&snap,&sha,default.as_deref(),&known)?;
   let plan=core::SectionPlan::from_sections(actual.faces.len(),rows)?;
   for s in plan.bindings{let material_uid=match &plan.owners[s.owner_index as usize]{core::ResolvedMaterial::DefaultNeutral=>None,core::ResolvedMaterial::Local(uid)=>Some(uid.clone())};sections.push(gpu::SectionSource{first_triangle:s.first_triangle,triangle_count:s.triangle_count,slot_uid:s.slot_uid,material_uid});}
   for attr in &a.attributes{let d=&attr.descriptor;
    attributes.push(gpu::AttributeSource{uid:d.attribute_uid.clone(),revision:d.revision,domain:match d.domain{core::AttributeDomain::Point=>gpu::Domain::Point,core::AttributeDomain::Corner=>gpu::Domain::Corner},semantic:match d.semantic.as_str(){"color.linear-srgb"=>gpu::Semantic::LinearRgba,"mask.normalized"=>gpu::Semantic::Mask,_=>return Err("GAS_DESCRIPTOR_UNSUPPORTED".into())},payload_sha256:d.payload_sha256.clone(),values:attr.values.clone()});
   }
  }else{sections.push(gpu::SectionSource{first_triangle:0,triangle_count:mesh.indices.len()/3,slot_uid:None,material_uid:default});}
  sources.push(gpu::InstanceSource{object_uid:instance.id.clone(),mesh_uid:instance.mesh_id.clone(),wire_geometry_sha256:carrier_sha.to_owned(),sections,attributes});
 }
 drop(mesh_by_id);
 gpu::RegionalScenePlan::admit(std::sync::Arc::new(scene),sources,&known)
}
/// Managed canonical scene ingress. The appearance is the existing admitted
/// render projection; the document remains the authority for region assignments.
/// Private contextual capture; ordinary renderer admission remains separate.
pub(crate) fn prepare_managed_regional_context(doc:&DocumentState,expected_revision:u64,appearance:&rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance,eval:&mut GeometryEvaluator)->Result<rw_kernel_gpu::regional_material::RegionalScenePlan,String>{
 let ids=doc.objects().iter().map(|o|o.id.as_str()).collect::<BTreeSet<_>>();
 appearance.validate_for_instance_ids(&ids)?;
 let request=ScenePrepareRequest{expected_revision,known_materials:appearance.materials.iter().map(|m|m.id.clone()).collect(),object_defaults:appearance.assignments.clone()};
 prepare_regional_scene(doc,&request,eval)
}
/// Ordinary ingress must not silently discard GAS.
pub(crate) fn prepare_managed_regional_scene(doc:&DocumentState,expected_revision:u64,appearance:&rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance,eval:&mut GeometryEvaluator)->Result<rw_kernel_gpu::regional_material::RegionalScenePlan,String>{
 let plan=prepare_managed_regional_context(doc,expected_revision,appearance,eval)?;
 if !plan.attributes().is_empty(){return Err("MG_MANAGED_GAS_SHADER_UNSUPPORTED".into())}
 Ok(plan)
}
/// Read-only engineering receipt via existing Document dispatch. No geometry
/// arrays or raw GAS payload cross WebView; the packed plan stays native.
pub(crate) fn inspect_scene(doc:&DocumentState,payload:&Value)->Result<Value,String>{
 let request:ScenePrepareRequest=serde_json::from_value(payload.clone()).map_err(|_|"MG_INSPECT_INVALID")?;
 let plan=prepare_regional_scene(doc,&request,&mut GeometryEvaluator::new())?;
 let instance_ids=plan.scene().instances.iter().map(|i|i.id.as_str()).collect::<Vec<_>>();
 let mesh_ids=plan.scene().meshes.iter().map(|m|m.id.as_str()).collect::<Vec<_>>();
 Ok(json!({"schema":"rw.materialGeometry.regionalPreparation/1","scope":"CANDIDATE_NATIVE_STAGING_NOT_GPU","documentRevision":request.expected_revision,"instanceUids":instance_ids,"meshUids":mesh_ids,"wireGeometrySha256":plan.geometry_hashes(),"wireContextSha256":plan.context_hashes(),"materialOwners":plan.owners(),"instances":plan.instances(),"spans":plan.spans(),"slotUids":plan.slots(),"attributes":plan.attributes(),"attributeBytes":plan.values().len()*4}))
}

/// Capture actual document geometry with the existing appearance assignment
/// snapshot. No shader/renderer submission. Project graph authorization is
/// performed by the calling Material host before resolving emitter values.
#[cfg(not(feature="bridge-no-tauri"))]
pub(crate) fn capture_photometric_scene(doc:&DocumentState,expected_revision:u64,project:&Value)->Result<rw_kernel_gpu::regional_material::RegionalScenePlan,String>{
 let mut known=rw_material_system::material_definition::catalog_rows().map_err(|e|format!("{}:{}",e.code,e.message))?.iter().map(|m|m["id"].as_str().ok_or("RW_PHOTO_MATERIAL_ID").map(str::to_owned)).collect::<Result<Vec<_>,_>>()?;
 let users=project["userMaterials"].as_array().ok_or("RW_PHOTO_PROJECT_USERS")?;
 if users.len()>128{return Err("RW_PHOTO_PROJECT_USERS".into());}
 for m in users{let id=m["id"].as_str().ok_or("RW_PHOTO_MATERIAL_ID")?;if !id.starts_with("user:"){return Err("RW_PHOTO_MATERIAL_ID".into());}known.push(id.to_owned());}
 let assignments=project["assignments"].as_array().ok_or("RW_PHOTO_PROJECT_ASSIGNMENTS")?;
 if assignments.len()>2048{return Err("RW_PHOTO_PROJECT_ASSIGNMENTS".into());}
 let mut defaults=BTreeMap::new();for a in assignments{let object=a["objectId"].as_str().ok_or("RW_PHOTO_PROJECT_ASSIGNMENTS")?;let material=a["materialId"].as_str().ok_or("RW_PHOTO_PROJECT_ASSIGNMENTS")?;if defaults.insert(object.to_owned(),material.to_owned()).is_some(){return Err("RW_PHOTO_PROJECT_ASSIGNMENTS".into());}}
 let request=ScenePrepareRequest{expected_revision,known_materials:known,object_defaults:defaults};
 prepare_regional_scene(doc,&request,&mut GeometryEvaluator::new())
}

/// Explicit transient photometric source table on the real MAS capture.
/// Reference inputs are hypothetical uniform EDFs, not project material
/// values or authorization for renderer admission. Unknown owners remain unknown.
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct PhotometricRequest{
 scene:ScenePrepareRequest,
 references:BTreeMap<String,rw_kernel_gpu::photometric_emitters::UniformEmitter>,
 scale:rw_kernel_gpu::photometric_emitters::ReferenceScale,
 sample:Option<rw_kernel_gpu::photometric_emitters::SampleRequest>,
 direct:Option<rw_kernel_gpu::photometric_emitters::DirectRequest>,
}
pub(crate) fn inspect_photometry(doc:&DocumentState,payload:&Value)->Result<Value,String>{
 use rw_kernel_gpu::photometric_emitters::EmitterPlan;
 if payload.to_string().len()>256*1024{return Err("RW_PHOTO_REQUEST_BUDGET".into());}
 let request:PhotometricRequest=serde_json::from_value(payload.clone()).map_err(|_|"RW_PHOTO_REQUEST")?;
 let plan=prepare_regional_scene(doc,&request.scene,&mut GeometryEvaluator::new())?;
 let emitters=EmitterPlan::prepare(&plan,&request.references,request.scale,||false)?;
 let sample=request.sample.map(|r|emitters.sample(r)).transpose()?.flatten();
 let direct=request.direct.map(|r|emitters.estimate_direct(r,||false)).transpose()?;
 Ok(json!({"schema":"rw.photometricEmitterPlan/1","scope":"EXPLICIT_UNIFORM_REFERENCE_NOT_SCENE_LIGHTING","documentRevision":request.scene.expected_revision,"sceneCalibration":"UNDEFINED","targetAdmission":"UNQUALIFIED","sidePolicy":"ONE_SIDED_TRANSFORMED_WINDING","scale":request.scale,"owners":emitters.owners(),"emitterTriangleCount":emitters.emitter_triangle_count(),"totalReferenceFluxLm":emitters.total_reference_flux_lm(),"sample":sample,"direct":direct}))
}

/// SC reference samples the existing exact authored UV/frame attachment.
/// No automatic tangent generation or world-space/mirrored GPU parity claim.
fn sample_frame(doc:&DocumentState,id:&str,snap:&core::GeometrySnapshot,point:&core::SurfacePoint<'_>)->Result<Option<rw_kernel_gpu::regional_material::AuthoredFrameSample>,String>{
 let obj=doc.objects().iter().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
 let Some(raw)=obj.extensions.get(super::authored_uv::KEY) else{return Ok(None)};
 let source=super::authored_uv::Source::parse(raw)?;
 let positions=snap.mesh().vertices.iter().flat_map(|p|[p.x as f32 as f64,p.y as f32 as f64,p.z as f32 as f64]).collect::<Vec<_>>();
 let indices=snap.mesh().faces.iter().flatten().copied().collect::<Vec<_>>();source.validate_geometry(&positions,&indices)?;
 let Some(frame)=source.frames else{return Ok(None)};
 rw_kernel_gpu::regional_material::sample_authored_frame(&source.uv,&frame,indices.len(),point.triangle(),point.barycentric()).map(Some)
}

#[cfg(test)]
mod tests{
 use super::*;
 fn create(doc:&mut DocumentState)->String{doc.dispatch_authoritative(json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}})).unwrap()["selected"].as_str().unwrap().to_owned()}
 fn read(doc:&mut DocumentState,id:&str,with_sample:bool)->Result<Value,String>{
  let sample=if with_sample{json!({"triangle":0,"barycentric":[0.5,0.25,0.25]})}else{Value::Null};
  doc.dispatch_authoritative(json!({"id":"object.material_geometry_inspect","target":id,"payload":{"expectedRevision":doc.data.document.revision,"knownMaterials":["user:steel","user:paint","user:rubber"],"objectDefault":"user:steel","sample":sample}}))
 }
 fn set(doc:&mut DocumentState,id:&str,source:&Value)->Result<Value,String>{let revision=doc.data.document.revision;doc.dispatch_authoritative(json!({"id":"object.material_geometry_set","target":id,"payload":{"expectedRevision":revision,"source":source}}))}
 fn clear(doc:&mut DocumentState,id:&str)->Result<Value,String>{let revision=doc.data.document.revision;doc.dispatch_authoritative(json!({"id":"object.material_geometry_clear","target":id,"payload":{"expectedRevision":revision}}))}
 fn mask(geometry_sha:&str,count:usize)->Attribute{
  let mut values=vec![0.;count];values[1]=1.;values[2]=1.;
  Attribute{descriptor:AttributeDescriptor{attribute_uid:"dirt".into(),name:"Dirt".into(),semantic:"mask.normalized".into(),domain:core::AttributeDomain::Corner,data_type:"FLOAT32".into(),arity:1,encoding:"LINEAR_DATA".into(),interpolation:"LINEAR".into(),unit:"1".into(),revision:1,geometry_sha256:geometry_sha.into(),element_count:count,byte_length:count*4,payload_sha256:payload_hash(&values)},values}
 }
 #[test]
 fn s234_mas_document_multibody_copy_and_managed_owner_mapping(){
  use rw_kernel::operation_graph::{OperationGraph,OperationRegistry,OperationNode,Connection,PRIMITIVE_CYLINDER,MAKE_BODY,TRANSFORM_BODY};
  let mut doc=DocumentState::new();let id=create(&mut doc);let registry=OperationRegistry::with_builtins();
  let mut graph=doc.objects()[0].construction.clone().unwrap();
  let mut cylinder=OperationGraph::primitive_default(PRIMITIVE_CYLINDER).unwrap().nodes.into_iter().find(|n|n.id=="primitive").unwrap();cylinder.id="cap".into();graph.insert(cylinder).unwrap();
  for (node,operation,parameters) in [("body",MAKE_BODY,json!({})),("place",TRANSFORM_BODY,json!({"x":100.,"y":0.,"z":0.}))]{graph.insert(OperationNode{id:node.into(),operation_id:operation.into(),parameters,position:[0.;2],extensions:BTreeMap::new()}).unwrap();}
  for (from,fp,to,tp) in [("cap","geometry","body","geometry"),("body","body","place","body")]{graph.connect(&registry,Connection{from_node:from.into(),from_port:fp.into(),to_node:to.into(),to_port:tp.into()}).unwrap();}
  let port=graph.add_port(&registry,"output","bodies").unwrap();graph.connect(&registry,Connection{from_node:"place".into(),from_port:"body".into(),to_node:"output".into(),to_port:port.clone()}).unwrap();
  doc.data.document.objects[0].construction=Some(graph);
  let base=snapshot(&doc,&id).unwrap();let face=base.surface_sections().iter().find(|s|base.body_at(s.first_triangle).unwrap()==Some(port.as_str())&&base.producer_role_at(s.first_triangle).unwrap()==Some("cap.z+")).unwrap();let tri=face.first_triangle;
  let source=json!({"schema":SCHEMA,"regions":{"slots":[{"slotUid":"cap","slotId":7,"materialUid":"user:paint"}],"bodyAssignments":[],"surfaceAssignments":[{"targetUid":face.surface_uid,"slotUid":"cap"}],"instanceOverrides":[]},"attributes":[]});
  let geometry=geometry_hash(base.mesh()).unwrap();set(&mut doc,&id,&source).unwrap();
  let copy=doc.dispatch_authoritative(json!({"id":"object.duplicate","target":id})).unwrap()["selected"].as_str().unwrap().to_owned();
  let mut copied=serde_json::to_value(attachment(&doc,&copy).unwrap().unwrap()).unwrap();assert_ne!(copied["regions"]["surfaceAssignments"][0]["targetUid"],source["regions"]["surfaceAssignments"][0]["targetUid"]);copied["regions"]["instanceOverrides"]=json!([{"slotUid":"cap","materialUid":"user:rubber"}]);set(&mut doc,&copy,&copied).unwrap();
  assert_eq!(geometry_hash(snapshot(&doc,&copy).unwrap().mesh()).unwrap(),geometry);
  let request=ScenePrepareRequest{expected_revision:doc.data.document.revision,known_materials:["user:steel","user:paint","user:rubber"].into_iter().map(str::to_owned).collect(),object_defaults:BTreeMap::from([(id.clone(),"user:steel".into()),(copy.clone(),"user:steel".into())])};
  let mut eval=GeometryEvaluator::new();let plan=prepare_regional_scene(&doc,&request,&mut eval).unwrap();assert_eq!(plan.scene().meshes.len(),1);assert_eq!(plan.instances().len(),2);
  for (object,expected) in [(&id,"user:paint"),(&copy,"user:rubber")]{let n=plan.scene().instances.iter().position(|v|&v.id==object).unwrap();let row=plan.instances()[n];let (owner,slot)=plan.resolve(n,row.mesh_index,0,row.primitive_count,tri as u32).unwrap();assert_eq!(slot,Some("cap"));assert_eq!(plan.owners()[owner as usize].as_deref(),Some(expected));}
  let mut bad=source.clone();bad["regions"]["surfaceAssignments"][0]["targetUid"]=json!("unproved-face");let before=doc.export_authoritative_document();assert!(set(&mut doc,&id,&bad).is_err());assert_eq!(doc.export_authoritative_document(),before);
 }
 #[test]
 fn pcs_material_geometry_document_regions_and_attributes_roundtrip(){
  let mut doc=DocumentState::new();let id=create(&mut doc);let base=read(&mut doc,&id,false).unwrap();
  // Exercise an actual Construction Graph output, not a fabricated Mesh.
  assert_eq!(base["cornerCount"],36);assert_eq!(base["targets"]["bodies"].as_array().unwrap().len(),1);assert_eq!(base["targets"]["surfaces"].as_array().unwrap().len(),6);
  let body=base["targets"]["bodies"][0]["bodyUid"].as_str().unwrap();let face=base["targets"]["surfaces"][0]["surfaceUid"].as_str().unwrap();
  let a=mask(base["geometrySha256"].as_str().unwrap(),36);
  let mut source=json!({"schema":SCHEMA,"regions":{"slots":[{"slotUid":"base","slotId":7,"materialUid":"user:steel"},{"slotUid":"face","slotId":12,"materialUid":"user:paint"}],"bodyAssignments":[{"targetUid":body,"slotUid":"base"}],"surfaceAssignments":[{"targetUid":face,"slotUid":"face"}],"instanceOverrides":[{"slotUid":"face","materialUid":"user:rubber"}]},"attributes":[a]});
  let before=doc.export_authoritative_document();let revision=doc.data.document.revision;
  assert!(doc.dispatch_authoritative(json!({"id":"object.material_geometry_set","target":id,"payload":{"expectedRevision":revision+1,"source":source}})).is_err());
  let mut bad=source.clone();bad["attributes"][0]["values"][0]=json!(1.);assert_eq!(set(&mut doc,&id,&bad).unwrap_err(),"GAS_PAYLOAD_MISMATCH");
  bad=source.clone();bad["regions"]["surfaceAssignments"][0]["targetUid"]=json!("unknown");assert_eq!(set(&mut doc,&id,&bad).unwrap_err(),"MAS_SURFACE_TARGET_UNRESOLVED");
  assert_eq!(doc.export_authoritative_document(),before);
  set(&mut doc,&id,&source).unwrap();let saved=doc.export_authoritative_document();let r=read(&mut doc,&id,true).unwrap();
  assert_eq!(r["owners"],json!(["user:rubber","user:steel"]));assert_eq!(r["sections"].as_array().unwrap().len(),2);
  assert_eq!(r["sample"]["slotUid"],"face");assert_eq!(r["sample"]["attributes"][0]["value"],0.5);
  assert_eq!(r["geometrySha256"],base["geometrySha256"]);assert_ne!(r["bindingSha256"],base["bindingSha256"]);assert_ne!(r["attributeLayoutSha256"],base["attributeLayoutSha256"]);
  source["regions"]["slots"].as_array_mut().unwrap().reverse();set(&mut doc,&id,&source).unwrap();let reordered=read(&mut doc,&id,true).unwrap();assert_eq!(reordered["bindingSha256"],r["bindingSha256"]);assert_eq!(reordered["attributePayloadSha256"],r["attributePayloadSha256"]);
  assert!(doc.native_beauty_inputs().unwrap_err().starts_with("MG_GPU_TRANSPORT_REQUIRED"));assert_eq!(doc.export_glb(&id).unwrap_err(),"MG_GLB_TRANSPORT_REQUIRED");
  let known=["user:steel","user:paint","user:rubber"].into_iter().map(str::to_owned).collect();assert!(validate_document_material_refs(&saved,&known).is_ok());assert!(validate_document_material_refs(&saved,&BTreeSet::new()).is_err());
  let mut reopened=DocumentState::new();reopened.import_authoritative_document(saved.clone()).unwrap();assert_eq!(read(&mut reopened,&id,true).unwrap()["sample"],r["sample"]);
  let mut bad=saved.clone();bad["objects"][0][KEY]["attributes"][0]["descriptor"]["byteLength"]=json!(12);assert!(reopened.import_authoritative_document(bad).is_err());assert_eq!(read(&mut reopened,&id,true).unwrap()["sample"],r["sample"]);
  // Same UID/revision may not change bytes even when re-hashed.
  let mut changed=mask(base["geometrySha256"].as_str().unwrap(),36);changed.values[0]=1.;changed.descriptor.payload_sha256=payload_hash(&changed.values);source["attributes"][0]=json!(changed);assert_eq!(set(&mut doc,&id,&source).unwrap_err(),"GAS_REVISION_CONFLICT");
  // Copy shares definitions but its scoped semantic surface is newly qualified.
  let copy=doc.dispatch_authoritative(json!({"id":"object.duplicate","target":id})).unwrap()["selected"].as_str().unwrap().to_owned();let c=read(&mut doc,&copy,true).unwrap();
  assert_ne!(c["sample"]["surfaceUid"],r["sample"]["surfaceUid"]);assert_eq!(c["geometrySha256"],r["geometrySha256"]);assert_eq!(c["sample"]["ownerIndex"],r["sample"]["ownerIndex"]);
  clear(&mut doc,&copy).unwrap();assert_eq!(read(&mut doc,&copy,true).unwrap()["owners"],json!(["user:steel"]));assert_eq!(read(&mut doc,&id,true).unwrap()["sample"],r["sample"]);
  doc.dispatch_authoritative(json!({"id":"history.undo"})).unwrap();assert_eq!(read(&mut doc,&copy,true).unwrap()["sample"],c["sample"]);
  doc.dispatch_authoritative(json!({"id":"history.redo"})).unwrap();assert_eq!(read(&mut doc,&copy,true).unwrap()["owners"],json!(["user:steel"]));
 }
 #[test]
 fn s236_gas_managed_document_payload_edit_undo_reopen(){
  use rw_kernel_gpu::{gas_transport::{GasBank,GasSelector},regional_material::{Domain,Semantic,AttributeSample}};
  let mut doc=DocumentState::new();let id=create(&mut doc);let base=read(&mut doc,&id,false).unwrap();
  let mut attribute=mask(base["geometrySha256"].as_str().unwrap(),36);
  let mut alternate=mask(base["geometrySha256"].as_str().unwrap(),36);
  alternate.descriptor.attribute_uid="dirt-alt".into();alternate.descriptor.name="Alternate Dirt".into();alternate.values.fill(0.25);alternate.descriptor.payload_sha256=payload_hash(&alternate.values);
  let mut source=json!({"schema":SCHEMA,"regions":Regions::default(),"attributes":[attribute,alternate]});
  set(&mut doc,&id,&source).unwrap();
  let appearance:rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance=serde_json::from_value(json!({"materials":[{"id":"user:steel","baseColorLinear":[0.5,0.5,0.5],"metallic":0.,"roughness":0.5,"clearcoat":0.}],"assignments":{(id.clone()):"user:steel"},"lighting":{"mode":"STUDIO","exposure":1.,"environment":1.,"key":1.,"fill":1.,"rim":1.,"ambient":0.5}})).unwrap();
  let mut eval=GeometryEvaluator::new();let revision=doc.data.document.revision;
  let plan=prepare_managed_regional_context(&doc,revision,&appearance,&mut eval).unwrap();
  let demands=BTreeMap::from([(0u32,vec![GasSelector{uid:"dirt".into(),domain:Domain::Corner,semantic:Semantic::Mask}])]);
  let original=GasBank::prepare(&plan,&demands).unwrap().unwrap();
  let sample=|p:&rw_kernel_gpu::regional_material::RegionalScenePlan|p.sample_attribute(0,"dirt",0,[0.5,0.25,0.25]).unwrap();
  assert_eq!(sample(&plan),AttributeSample::Mask(0.5));
  attribute.values[0]=1.;attribute.descriptor.payload_sha256=payload_hash(&attribute.values);source["attributes"][0]=json!(attribute);
  let before=doc.export_authoritative_document();assert_eq!(set(&mut doc,&id,&source).unwrap_err(),"GAS_REVISION_CONFLICT");assert_eq!(doc.export_authoritative_document(),before);
  attribute.descriptor.revision=2;source["attributes"][0]=json!(attribute);set(&mut doc,&id,&source).unwrap();
  assert!(prepare_managed_regional_context(&doc,revision,&appearance,&mut eval).is_err());
  let changed=prepare_managed_regional_context(&doc,doc.data.document.revision,&appearance,&mut eval).unwrap();
  let edited=GasBank::prepare(&changed,&demands).unwrap().unwrap();
  assert_ne!(original.identity(),edited.identity());assert_ne!(original.words(),edited.words());assert_eq!(sample(&changed),AttributeSample::Mask(1.));assert_eq!(sample(&plan),AttributeSample::Mask(0.5));
  assert_eq!(plan.spans(),changed.spans());assert_eq!(plan.geometry_hashes(),changed.geometry_hashes());
  let saved=doc.export_authoritative_document();let mut reopened=DocumentState::new();reopened.import_authoritative_document(saved).unwrap();
  let reopened_plan=prepare_managed_regional_context(&reopened,reopened.data.document.revision,&appearance,&mut eval).unwrap();
  assert_eq!(GasBank::prepare(&reopened_plan,&demands).unwrap().unwrap().words(),edited.words());
  doc.dispatch_authoritative(json!({"id":"history.undo"})).unwrap();let undo=prepare_managed_regional_context(&doc,doc.data.document.revision,&appearance,&mut eval).unwrap();
  assert_eq!(GasBank::prepare(&undo,&demands).unwrap().unwrap().words(),original.words());assert_eq!(sample(&undo),AttributeSample::Mask(0.5));
  doc.dispatch_authoritative(json!({"id":"history.redo"})).unwrap();let redo=prepare_managed_regional_context(&doc,doc.data.document.revision,&appearance,&mut eval).unwrap();
  assert_eq!(GasBank::prepare(&redo,&demands).unwrap().unwrap().words(),edited.words());assert_eq!(sample(&redo),AttributeSample::Mask(1.));
  let unchanged=doc.export_authoritative_document();
  assert!(doc.dispatch_authoritative(json!({"id":"object.material_geometry_clear","target":id,"payload":{"expectedRevision":revision}})).is_err());
  assert_eq!(doc.export_authoritative_document(),unchanged);
  let graph=doc.objects()[0].construction.as_ref().unwrap();let width=graph.interface_parameters.iter().find(|p|p.owner.as_ref().is_some_and(|o|o.parameter_id=="width")).unwrap();let uid=width.uid.clone();let value=width.default_value.as_f64().unwrap()*1.5;
  doc.dispatch_authoritative(json!({"id":"graph.set_parameter","target":id,"payload":{"parameterUid":uid,"value":value}})).unwrap();
  assert_eq!(read(&mut doc,&id,true).unwrap_err(),"GAS_REPROJECT_REQUIRED");
  assert!(prepare_managed_regional_context(&doc,doc.data.document.revision,&appearance,&mut eval).is_err());
  doc.dispatch_authoritative(json!({"id":"history.undo"})).unwrap();let restored=prepare_managed_regional_context(&doc,doc.data.document.revision,&appearance,&mut eval).unwrap();
  assert_eq!(GasBank::prepare(&restored,&demands).unwrap().unwrap().words(),edited.words());assert_eq!(sample(&plan),AttributeSample::Mask(0.5));
  clear(&mut doc,&id).unwrap();let absent=prepare_managed_regional_context(&doc,doc.data.document.revision,&appearance,&mut eval).unwrap();
  assert!(GasBank::prepare(&absent,&demands).is_err());assert!(GasBank::prepare(&absent,&BTreeMap::new()).unwrap().is_none());
  crate::material_composition_host::wb28_context_ump_fixture(&plan,&changed,&reopened_plan,&undo,&redo,&restored,&absent);
 }
 #[test]
 fn pcs_material_geometry_exact_payload_rejects_reprojection_and_retains_source(){
  let mut doc=DocumentState::new();let id=create(&mut doc);let base=read(&mut doc,&id,false).unwrap();
  let source=json!({"schema":SCHEMA,"regions":Regions::default(),"attributes":[mask(base["geometrySha256"].as_str().unwrap(),36)]});set(&mut doc,&id,&source).unwrap();
  let graph=doc.objects()[0].construction.as_ref().unwrap();let width=graph.interface_parameters.iter().find(|p|p.owner.as_ref().is_some_and(|o|o.parameter_id=="width")).unwrap();let uid=width.uid.clone();let value=width.default_value.as_f64().unwrap()*1.5;
  doc.dispatch_authoritative(json!({"id":"graph.set_parameter","target":id,"payload":{"parameterUid":uid,"value":value}})).unwrap();
  assert_eq!(read(&mut doc,&id,true).unwrap_err(),"GAS_REPROJECT_REQUIRED");let stale=doc.export_authoritative_document();assert!(stale["objects"][0].get(KEY).is_some());
  let mut reopened=DocumentState::new();reopened.import_authoritative_document(stale).unwrap();assert_eq!(read(&mut reopened,&id,true).unwrap_err(),"GAS_REPROJECT_REQUIRED");
  doc.dispatch_authoritative(json!({"id":"history.undo"})).unwrap();assert_eq!(read(&mut doc,&id,true).unwrap()["geometrySha256"],base["geometrySha256"]);
  doc.dispatch_authoritative(json!({"id":"history.redo"})).unwrap();clear(&mut doc,&id).unwrap();assert!(read(&mut doc,&id,true).is_ok());assert!(doc.native_beauty_inputs().is_ok());
 }
 #[test]
 fn pcs_material_geometry_authored_frame_reference_is_explicit(){
  let mut doc=DocumentState::new();let id=create(&mut doc);let before=read(&mut doc,&id,true).unwrap();assert!(before["sample"]["authoredFrame"].is_null());
  let snap=snapshot(&doc,&id).unwrap();let mut normals=vec![];let mut tangents=vec![];let mut uv=vec![];
  for triangle in 0..snap.mesh().faces.len(){let point=core::SurfacePoint::admit(&snap,triangle,[1.,0.,0.]).unwrap();let n=point.geometric_normal;let t=if n.x.abs()>0.5{[0.,1.,0.]}else{[1.,0.,0.]};for _ in 0..3{normals.extend([n.x,n.y,n.z]);tangents.extend([t[0],t[1],t[2],-1.]);}uv.extend([0.,0.,1.,0.,0.,1.]);}
  let mut source=super::super::authored_uv::template(&doc,&id).unwrap()["source"].clone();source["contract"]=json!(super::super::authored_uv::FRAME_CONTRACT);source["uv"]=json!({"contract":"RW_AUTHORED_UV_0.1","units":"NORMALIZED","referenceMm":200.,"cornerUv":uv});source["frames"]=json!({"contract":"RW_AUTHORED_SHADING_FRAME_0.1","cornerNormals":normals,"cornerTangents":tangents});
  let revision=doc.data.document.revision;doc.dispatch_authoritative(json!({"id":"object.uv_authored_set","target":id,"payload":{"expectedRevision":revision,"source":source}})).unwrap();
  let sample=read(&mut doc,&id,true).unwrap()["sample"]["authoredFrame"].clone();assert_eq!(sample["space"],"OBJECT");assert_eq!(sample["handedness"],-1.);
  let metric=sample["uvMetricMetres"].as_array().unwrap();assert!((metric[0].as_f64().unwrap()-0.05).abs()<1e-7);assert!((metric[1].as_f64().unwrap()-0.05).abs()<1e-7);
  let n: [f64;3]=serde_json::from_value(sample["normal"].clone()).unwrap();let t:[f64;3]=serde_json::from_value(sample["tangent"].clone()).unwrap();let b:[f64;3]=serde_json::from_value(sample["bitangent"].clone()).unwrap();
  let cross=[n[1]*t[2]-n[2]*t[1],n[2]*t[0]-n[0]*t[2],n[0]*t[1]-n[1]*t[0]];assert!((cross.iter().zip(b).map(|(x,y)|x*y).sum::<f64>()+1.).abs()<1e-9);
 }
}

#[cfg(test)]
mod regional_scene_tests{
 use super::*;
 use rw_kernel_gpu::regional_material as gpu;
 #[test]fn s175_photometry_readonly_scene_and_revision(){
  let mut doc=DocumentState::new();let id=doc.dispatch_authoritative(json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}})).unwrap()["selected"].as_str().unwrap().to_owned();
  let revision=doc.data.document.revision;let before=doc.export_authoritative_document();
  let mut payload=json!({"scene":{"expectedRevision":revision,"knownMaterials":["user:emitter"],"objectDefaults":{(id):"user:emitter"}},"references":{"user:emitter":{"luminanceCdM2":1000.0,"color":[1.0,1.0,1.0],"coatWeight":0.0,"coatIor":1.5,"coatColor":[1.0,1.0,1.0]}},"scale":{"whiteCdM2":1000.0},"sample":null});
  let report=doc.dispatch_authoritative(json!({"id":"scene.photometric_reference","payload":payload.clone()})).unwrap();
  assert_eq!(report["documentRevision"],revision);assert_eq!(report["targetAdmission"],"UNQUALIFIED");let area=report["owners"][0]["areaM2"].as_f64().unwrap();assert!(area>0.0);assert!((report["totalReferenceFluxLm"].as_f64().unwrap()-area*1000.0*std::f64::consts::PI).abs()<1e-8);
  assert_eq!(doc.export_authoritative_document(),before);payload["scene"]["expectedRevision"]=json!(revision+1);assert!(inspect_photometry(&doc,&payload).is_err());
 }
 #[test]fn pcs_material_regional_scene_preserves_shared_mesh_independent_owners_and_corner_payload(){
  let mut doc=DocumentState::new();let create=json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}});
  let id=doc.dispatch_authoritative(create).unwrap()["selected"].as_str().unwrap().to_owned();
  let snap=snapshot(&doc,&id).unwrap();let sha=geometry_hash(snap.mesh()).unwrap();let face=snap.surface_sections()[0].surface_uid.clone();let count=snap.mesh().faces.len()*3;
  let mut values=vec![0.;count];values[1]=1.;values[2]=1.;let attr=Attribute{descriptor:AttributeDescriptor{attribute_uid:"dirt".into(),name:"Dirt".into(),semantic:"mask.normalized".into(),domain:core::AttributeDomain::Corner,data_type:"FLOAT32".into(),arity:1,encoding:"LINEAR_DATA".into(),interpolation:"LINEAR".into(),unit:"1".into(),revision:1,geometry_sha256:sha,element_count:count,byte_length:count*4,payload_sha256:payload_hash(&values)},values};
  let source=json!({"schema":SCHEMA,"regions":{"slots":[{"slotUid":"cap","slotId":7,"materialUid":"user:paint"}],"bodyAssignments":[],"surfaceAssignments":[{"targetUid":face,"slotUid":"cap"}],"instanceOverrides":[]},"attributes":[attr]});
  let set=|doc:&mut DocumentState,id:&str,source:&Value|{let revision=doc.data.document.revision;doc.dispatch_authoritative(json!({"id":"object.material_geometry_set","target":id,"payload":{"expectedRevision":revision,"source":source}}))};
  set(&mut doc,&id,&source).unwrap();let copy=doc.dispatch_authoritative(json!({"id":"object.duplicate","target":id})).unwrap()["selected"].as_str().unwrap().to_owned();
  let mut cloned=serde_json::to_value(attachment(&doc,&copy).unwrap().unwrap()).unwrap();cloned["regions"]["instanceOverrides"]=json!([{"slotUid":"cap","materialUid":"user:rubber"}]);set(&mut doc,&copy,&cloned).unwrap();
  let request=ScenePrepareRequest{expected_revision:doc.data.document.revision,known_materials:["user:steel","user:paint","user:rubber"].into_iter().map(str::to_owned).collect(),object_defaults:BTreeMap::from([(id.clone(),"user:steel".into()),(copy.clone(),"user:steel".into())])};
  let mut eval=GeometryEvaluator::new();let before=doc.export_authoritative_document();let plan=prepare_regional_scene(&doc,&request,&mut eval).unwrap();assert_eq!(doc.export_authoritative_document(),before);
  assert_eq!(plan.scene().instances.len(),2);assert_eq!(plan.scene().meshes.len(),1);assert_eq!(plan.scene().instances[0].id,id);assert_eq!(plan.scene().instances[1].id,copy);
  assert_eq!(plan.owners(),&[Some("user:paint".to_owned()),Some("user:steel".to_owned()),Some("user:rubber".to_owned())]);assert_eq!(plan.instances()[0].mesh_index,plan.instances()[1].mesh_index);
  assert_eq!(plan.resolve(0,0,0,2,0).unwrap(),(0,Some("cap")));assert_eq!(plan.resolve(1,0,0,2,1).unwrap(),(2,Some("cap")));assert_eq!(plan.resolve(1,0,2,10,0).unwrap(),(1,None));
  assert!(plan.resolve(0,0,11,2,0).is_err());assert!(plan.resolve(0,1,0,2,0).is_err());
  assert_eq!(plan.sample_attribute(0,"dirt",0,[0.5,0.25,0.25]).unwrap(),gpu::AttributeSample::Mask(0.5));assert_eq!(plan.sample_attribute(1,"dirt",1,[0.5,0.25,0.25]).unwrap(),gpu::AttributeSample::Mask(0.));
  assert_eq!(plan.values().len(),count*2);assert_eq!(plan.attributes()[1].first_value as usize,count);
  let receipt=doc.dispatch_authoritative(json!({"id":"scene.material_geometry_prepare","payload":{"expectedRevision":request.expected_revision,"knownMaterials":request.known_materials.clone(),"objectDefaults":request.object_defaults.clone()}})).unwrap();
  assert_eq!(receipt["materialOwners"],json!(plan.owners()));assert_eq!(receipt["attributeBytes"],json!(count*8));assert!(receipt.get("values").is_none());assert_eq!(doc.export_authoritative_document(),before);
  let mut bad=ScenePrepareRequest{expected_revision:request.expected_revision,known_materials:request.known_materials.clone(),object_defaults:request.object_defaults.clone()};bad.known_materials.retain(|v|v!="user:rubber");assert!(prepare_regional_scene(&doc,&bad,&mut eval).is_err());
  bad.known_materials=request.known_materials.clone();bad.expected_revision+=1;assert!(prepare_regional_scene(&doc,&bad,&mut eval).is_err());
  assert!(doc.native_beauty_inputs().is_err());
  let appearance:rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance=serde_json::from_value(json!({"materials":request.known_materials.iter().map(|id|json!({"id":id,"baseColorLinear":[0.5,0.5,0.5],"metallic":0.,"roughness":0.5,"clearcoat":0.})).collect::<Vec<_>>(),"assignments":request.object_defaults,"lighting":{"mode":"STUDIO","exposure":1.,"environment":1.,"key":1.,"fill":1.,"rim":1.,"ambient":0.5}})).unwrap();
  assert_eq!(prepare_managed_regional_scene(&doc,doc.data.document.revision,&appearance,&mut eval).err().as_deref(),Some("MG_MANAGED_GAS_SHADER_UNSUPPORTED"));
  let context=prepare_managed_regional_context(&doc,doc.data.document.revision,&appearance,&mut eval).unwrap();
  assert_eq!(context.owners(),plan.owners());assert_eq!(context.spans(),plan.spans());assert_eq!(context.context_hashes(),plan.context_hashes());assert_eq!(context.values(),plan.values());
  assert!(prepare_managed_regional_context(&doc,doc.data.document.revision.wrapping_add(1),&appearance,&mut eval).is_err());
  let mut no_gas=source.clone();no_gas["attributes"]=json!([]);cloned["attributes"]=json!([]);
  set(&mut doc,&id,&no_gas).unwrap();set(&mut doc,&copy,&cloned).unwrap();
  let managed=prepare_managed_regional_scene(&doc,doc.data.document.revision,&appearance,&mut eval).unwrap();
  assert_eq!(managed.owners(),plan.owners());assert_eq!(managed.spans(),plan.spans());assert!(managed.attributes().is_empty());
  assert!(std::sync::Arc::ptr_eq(&managed.scene_arc(),&managed.scene_arc()));
 }
}

#[cfg(test)]
mod regional_carrier_tests{
 use super::*;
 use rw_kernel_gpu::regional_material as gpu;
 #[test]fn pcs_material_s198_staged_frame_corner_sign_and_missing(){
  use rw_render_contracts::wire::{WireAuthoredUv,WireAuthoredFrames,AUTHORED_UV_CONTRACT,AUTHORED_FRAME_CONTRACT,AUTHORED_FRAME_SCENE};
  let mut doc=DocumentState::new();let id=doc.dispatch_authoritative(json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}})).unwrap()["selected"].as_str().unwrap().to_owned();
  let (r,inputs,issues)=doc.native_beauty_inputs().unwrap();let kernel=rw_kernel::render_scene::assemble_render_scene(r,inputs,issues).unwrap();let mut wire=crate::render_scene_adapter::kernel_to_wire_scene(&kernel,"test.s198.frame").unwrap();
  let missing=wire.clone();wire.contract=AUTHORED_FRAME_SCENE.into();let mesh=&mut wire.meshes[0];let count=mesh.indices.len();let mut uv=Vec::new();let mut ns=Vec::new();let mut ts=Vec::new();
  for triangle in 0..count/3{uv.extend([0.,0.,1.,0.,0.,1.]);let sign=if triangle%2==0{1.}else{-1.};for _ in 0..3{ns.extend([0.,0.,1.]);ts.extend([1.,0.,0.,sign]);}}
  mesh.authored_uv=Some(WireAuthoredUv{contract:AUTHORED_UV_CONTRACT.into(),units:"NORMALIZED".into(),reference_mm:200.,corner_uv:uv});
  mesh.authored_frames=Some(WireAuthoredFrames{contract:AUTHORED_FRAME_CONTRACT.into(),corner_normals:ns,corner_tangents:ts});
  let source=gpu::InstanceSource{object_uid:id,mesh_uid:mesh.id.clone(),wire_geometry_sha256:gpu::wire_geometry_hash(mesh).unwrap(),sections:vec![gpu::SectionSource{first_triangle:0,triangle_count:count/3,slot_uid:None,material_uid:None}],attributes:vec![]};
  let known=BTreeSet::new();let absent=gpu::RegionalScenePlan::admit(std::sync::Arc::new(missing),vec![source.clone()],&known).unwrap();
  let mut cancelled=wire.clone();cancelled.meshes[0].authored_frames.as_mut().unwrap().corner_tangents[4]=-1.;
  let degenerate=gpu::RegionalScenePlan::admit(std::sync::Arc::new(cancelled),vec![source.clone()],&known).unwrap();
  assert!(degenerate.sample_surface_frame(0,0,0,1,0,[0.5,0.5,0.]).is_err());
  let plan=gpu::RegionalScenePlan::admit(std::sync::Arc::new(wire),vec![source],&known).unwrap();
  let a=plan.sample_surface_frame(0,0,0,2,0,[0.5,0.25,0.25]).unwrap();let b=plan.sample_surface_frame(0,0,0,2,1,[0.5,0.25,0.25]).unwrap();
  assert_eq!(a.normal,[0.,0.,1.]);assert_eq!(a.tangent,[1.,0.,0.]);assert_eq!(a.bitangent,[0.,1.,0.]);assert_eq!(b.bitangent,[0.,-1.,0.]);assert_eq!(a.handedness,1.);assert_eq!(b.handedness,-1.);
  assert!((a.uv_metric_metres[0]-0.05).abs()<1e-7);assert!((a.uv_metric_metres[1]-0.05).abs()<1e-7);
  assert!(absent.sample_surface_frame(0,0,0,1,0,[1.,0.,0.]).is_err());assert!(plan.sample_surface_frame(0,0,0,1,1,[1.,0.,0.]).is_err());assert!(plan.sample_surface_frame(0,0,0,1,0,[1.,1.,0.]).is_err());
 }
 #[test]fn pcs_material_s197_staged_context_exact_demand_and_corner_uv(){
  use rw_render_contracts::wire::{WireAuthoredUv,AUTHORED_UV_CONTRACT,AUTHORED_UV_SCENE};
  let mut doc=DocumentState::new();let id=doc.dispatch_authoritative(json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}})).unwrap()["selected"].as_str().unwrap().to_owned();
  let (r,inputs,issues)=doc.native_beauty_inputs().unwrap();let kernel=rw_kernel::render_scene::assemble_render_scene(r,inputs,issues).unwrap();let mut wire=crate::render_scene_adapter::kernel_to_wire_scene(&kernel,"test.s197.context").unwrap();
  let missing_uv=wire.clone();wire.contract=AUTHORED_UV_SCENE.into();let mesh=&mut wire.meshes[0];
  let mut uv=vec![0.;mesh.indices.len()*2];uv[..12].copy_from_slice(&[-1.,0.,1.,0.,1.,1.,10.,20.,11.,21.,10.,21.]);
  mesh.authored_uv=Some(WireAuthoredUv{contract:AUTHORED_UV_CONTRACT.into(),units:"NORMALIZED".into(),reference_mm:200.,corner_uv:uv});
  let mut values=vec![0.;mesh.indices.len()];values[1]=1.;values[2]=1.;
  let source=gpu::InstanceSource{object_uid:id,mesh_uid:mesh.id.clone(),wire_geometry_sha256:gpu::wire_geometry_hash(mesh).unwrap(),sections:vec![gpu::SectionSource{first_triangle:0,triangle_count:mesh.indices.len()/3,slot_uid:None,material_uid:None}],attributes:vec![gpu::AttributeSource{uid:"mask".into(),revision:3,domain:gpu::Domain::Corner,semantic:gpu::Semantic::Mask,payload_sha256:gpu::attribute_payload_hash(&values),values}]};
  let known=BTreeSet::new();let no_uv=gpu::RegionalScenePlan::admit(std::sync::Arc::new(missing_uv),vec![source.clone()],&known).unwrap();
  let mut other_uv=wire.clone();other_uv.meshes[0].authored_uv.as_mut().unwrap().corner_uv[0]=-2.;
  let changed=gpu::RegionalScenePlan::admit(std::sync::Arc::new(other_uv),vec![source.clone()],&known).unwrap();
  let plan=gpu::RegionalScenePlan::admit(std::sync::Arc::new(wire),vec![source],&known).unwrap();
  assert_eq!(plan.geometry_hashes(),no_uv.geometry_hashes());assert_eq!(plan.geometry_hashes(),changed.geometry_hashes());assert_ne!(plan.context_hashes(),no_uv.context_hashes());assert_ne!(plan.context_hashes(),changed.context_hashes());
  let d=gpu::AttributeDemand{uid:"mask",revision:3,domain:gpu::Domain::Corner,semantic:gpu::Semantic::Mask};let bary=[0.5,0.25,0.25];
  let p=plan.sample_context(0,0,0,2,0,bary,true,&[d.clone()]).unwrap();assert_eq!(p.owner_index,0);assert_eq!(p.triangle,0);assert_eq!(p.slot_uid,None);assert_eq!(p.context_sha256,plan.context_hashes()[0].as_str());assert_eq!(p.uv_metric_mm,Some([0.,50.]));assert_eq!(p.attributes,vec![gpu::AttributeSample::Mask(0.5)]);
  let q=plan.sample_context(0,0,1,1,0,[1.,0.,0.],true,&[d.clone()]).unwrap();assert_eq!(q.uv_metric_mm,Some([2000.,4000.]));assert_eq!(q.attributes,vec![gpu::AttributeSample::Mask(0.)]);
  let mesh=&plan.scene().meshes[0];let v=mesh.indices[3] as usize;assert_eq!(q.position_mm,[mesh.positions[v*3],mesh.positions[v*3+1],mesh.positions[v*3+2]]);
  let empty=plan.sample_context(0,0,0,1,0,bary,false,&[]).unwrap();assert!(empty.attributes.is_empty());assert_eq!(empty.uv_metric_mm,None);
  assert!(no_uv.sample_context(0,0,0,1,0,bary,true,&[]).is_err());assert!(no_uv.sample_context(0,0,0,1,0,bary,false,&[]).is_ok());
  assert!(plan.sample_context(0,1,0,1,0,bary,false,&[]).is_err());assert!(plan.sample_context(0,0,0,1,0,[1.,1.,0.],false,&[]).is_err());
  for bad in [gpu::AttributeDemand{revision:2,..d.clone()},gpu::AttributeDemand{domain:gpu::Domain::Point,..d.clone()},gpu::AttributeDemand{semantic:gpu::Semantic::LinearRgba,..d.clone()},gpu::AttributeDemand{uid:"missing",..d.clone()}]{assert!(plan.sample_context(0,0,0,1,0,bary,false,&[bad]).is_err());}
  assert!(plan.sample_context(0,0,0,1,0,bary,false,&[d.clone(),d]).is_err());
 }
 #[test]fn pcs_material_regional_carrier_rejects_stale_geometry_and_samples_point_values(){
  let mut doc=DocumentState::new();let id=doc.dispatch_authoritative(json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}})).unwrap()["selected"].as_str().unwrap().to_owned();
  let (r,inputs,issues)=doc.native_beauty_inputs().unwrap();let kernel=rw_kernel::render_scene::assemble_render_scene(r,inputs,issues).unwrap();let wire=crate::render_scene_adapter::kernel_to_wire_scene(&kernel,"test.regional").unwrap();
  let mesh=&wire.meshes[0];let mut values=vec![0.;mesh.positions.len()/3];let first=mesh.indices[0] as usize;values[first]=1.;
  let source=gpu::InstanceSource{object_uid:id,mesh_uid:mesh.id.clone(),wire_geometry_sha256:gpu::wire_geometry_hash(mesh).unwrap(),sections:vec![gpu::SectionSource{first_triangle:0,triangle_count:mesh.indices.len()/3,slot_uid:None,material_uid:None}],attributes:vec![gpu::AttributeSource{uid:"point".into(),revision:1,domain:gpu::Domain::Point,semantic:gpu::Semantic::Mask,payload_sha256:gpu::attribute_payload_hash(&values),values}]};
  let known=BTreeSet::new();let plan=gpu::RegionalScenePlan::admit(std::sync::Arc::new(wire.clone()),vec![source.clone()],&known).unwrap();
  assert_eq!(plan.sample_attribute(0,"point",0,[0.25,0.5,0.25]).unwrap(),gpu::AttributeSample::Mask(0.25));assert_eq!(plan.owners(),&[None]);
  let mut changed=wire.clone();changed.meshes[0].positions[0]+=1.;assert!(gpu::RegionalScenePlan::admit(std::sync::Arc::new(changed),vec![source.clone()],&known).is_err());
  let mut tampered=source.clone();tampered.attributes[0].values[first]=0.;assert!(gpu::RegionalScenePlan::admit(std::sync::Arc::new(wire.clone()),vec![tampered],&known).is_err());
  let mut missing=source;missing.sections[0].triangle_count-=1;assert!(gpu::RegionalScenePlan::admit(std::sync::Arc::new(wire),vec![missing],&known).is_err());
 }
}

// D25: bounded, isolated, repeatable engineering model. Uses ordinary document
// commands and the exact MAS/GAS/SC adapters; never installs a test attachment
// in the user's document, never submits a GPU frame or pretends to be a GPU AOV.
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct DiagnosticRequest{variant:String}

pub(crate) fn diagnostic_model(payload:&Value)->Result<Value,String>{
 use rw_kernel_gpu::regional_material as gpu;
 let request:DiagnosticRequest=serde_json::from_value(payload.clone()).map_err(|_|"MG_DIAG_REQUEST")?;
 let variant=request.variant.as_str();
 if !["BASE","NORMAL","TANGENT","HANDEDNESS","UV","ATTRIBUTE","OVERRIDE"].contains(&variant){return Err("MG_DIAG_VARIANT".into())}
 let mut doc=DocumentState::new();
 let create=|doc:&mut DocumentState,kind:&str,name:&str|->Result<String,String>{
  let row=doc.dispatch_authoritative(json!({"id":"object.create","payload":{"typeId":kind,"name":name}}))?;
  row["selected"].as_str().map(str::to_owned).ok_or("MG_DIAG_OBJECT".into())
 };
 let a=create(&mut doc,"rw.geometry.box","Regional A")?;
 let b=doc.dispatch_authoritative(json!({"id":"object.duplicate","target":a}))?["selected"].as_str().ok_or("MG_DIAG_OBJECT")?.to_owned();
 let c=create(&mut doc,"rw.geometry.cylinder","Frame / cap / side")?;
 doc.dispatch_authoritative(json!({"id":"object.set_transform","target":b,"payload":{"position":[200.,0.,0.],"rotation":[0.,0.,35.],"scale":[1.5,0.75,1.]}}))?;
 doc.dispatch_authoritative(json!({"id":"object.set_transform","target":c,"payload":{"position":[400.,0.,0.],"rotation":[15.,25.,0.],"scale":[1.5,1.,0.75]}}))?;
 let known=["user:steel","user:paint","user:rubber"].map(str::to_owned);
 let bary=[0.5,0.25,0.25];
 let mut specimens=Vec::new();
 for (label,id) in [("A",&a),("B",&b),("FRAME",&c)]{
  let snap=snapshot(&doc,id)?;
  let mesh=snap.mesh();let hash=geometry_hash(mesh)?;
  let first=snap.surface_sections().first().ok_or("MG_DIAG_SURFACE")?;
  let alternate=snap.surface_sections().iter().find(|s|s.surface_uid!=first.surface_uid).ok_or("MG_DIAG_SURFACE")?;
  let body=snap.body_sections().first().ok_or("MG_DIAG_BODY")?;
  let selected=first.first_triangle;let other=alternate.first_triangle;
  let mut color=vec![0.0_f32;mesh.vertices.len()*4];for rgba in color.chunks_exact_mut(4){rgba[3]=1.;}
  // RGB at the first triangle's three distinct vertices, independent of vertex numbering.
  for (corner,&index) in mesh.faces[selected].iter().enumerate(){color[index as usize*4+corner]=1.;}
  if variant=="ATTRIBUTE"{for rgba in color.chunks_exact_mut(4){rgba.swap(0,2);}}
  let mut mask=vec![0.0_f32;mesh.faces.len()*3];mask[selected*3+1]=1.;mask[selected*3+2]=1.;
  let attribute=|uid:&str,name:&str,semantic:&str,domain:core::AttributeDomain,arity:u8,encoding:&str,values:Vec<f32>|Attribute{descriptor:AttributeDescriptor{attribute_uid:uid.into(),name:name.into(),semantic:semantic.into(),domain,data_type:"FLOAT32".into(),arity,encoding:encoding.into(),interpolation:"LINEAR".into(),unit:"1".into(),revision:1,geometry_sha256:hash.clone(),element_count:values.len()/arity as usize,byte_length:values.len()*4,payload_sha256:payload_hash(&values)},values};
  let override_material=if variant=="OVERRIDE"{"user:steel"}else{"user:rubber"};
  let overrides=if label=="B"{json!([{"slotUid":"face","materialUid":override_material}])}else{json!([])};
  let source=json!({"schema":SCHEMA,"regions":{"slots":[{"slotUid":"body","slotId":7,"materialUid":"user:steel"},{"slotUid":"face","slotId":12,"materialUid":"user:paint"}],"bodyAssignments":[{"targetUid":body.body_uid,"slotUid":"body"}],"surfaceAssignments":[{"targetUid":first.surface_uid,"slotUid":"face"}],"instanceOverrides":overrides},"attributes":[attribute("vertex-color","Vertex Color","color.linear-srgb",core::AttributeDomain::Point,4,"LINEAR_SRGB_RGBA",color),attribute("corner-mask","Corner Mask","mask.normalized",core::AttributeDomain::Corner,1,"LINEAR_DATA",mask)]});
  let revision=doc.data.document.revision;
  doc.dispatch_authoritative(json!({"id":"object.material_geometry_set","target":id,"payload":{"expectedRevision":revision,"source":source}}))?;
  if label=="FRAME"{
   let mut normals=vec![];let mut tangents=vec![];let mut uv=vec![];
   // Explicit frame on every triangle, with alternating authored chart orientation.
   // The shared box pair remains independent of per-object frame attachments.
   for triangle in 0..mesh.faces.len(){
    let p=core::SurfacePoint::admit(&snap,triangle,[1.,0.,0.])?;let n=p.geometric_normal;
    let n=[n.x,n.y,n.z];
    let axis=if n[0].abs()<0.5{[1.,0.,0.]}else{[0.,1.,0.]};
    let dot=n.iter().zip(axis).map(|(x,y)|x*y).sum::<f64>();
    let t:[f64;3]=std::array::from_fn(|i|axis[i]-n[i]*dot);let len=t[0].hypot(t[1]).hypot(t[2]);let t=t.map(|v|v/len);
    let cross=[n[1]*t[2]-n[2]*t[1],n[2]*t[0]-n[0]*t[2],n[0]*t[1]-n[1]*t[0]];
    let sign=if triangle%2==0{1.}else{-1.};
    let out_n=if variant=="NORMAL"{std::array::from_fn(|i|n[i]*0.8660254037844386+cross[i]*0.5)}else{n};
    let out_t=if variant=="TANGENT"{cross}else{t};
    let out_sign=if variant=="HANDEDNESS"{-sign}else{sign};
    uv.extend([0.,0.,sign,0.,0.,1.]);
    for _ in 0..3{normals.extend(out_n);tangents.extend([out_t[0],out_t[1],out_t[2],out_sign]);}
   }
   let mut frame=super::authored_uv::template(&doc,id)?["source"].clone();
   frame["contract"]=json!(super::authored_uv::FRAME_CONTRACT);
   frame["uv"]=json!({"contract":"RW_AUTHORED_UV_0.1","units":"NORMALIZED","referenceMm":if variant=="UV"{200.}else{100.},"cornerUv":uv});
   frame["frames"]=json!({"contract":"RW_AUTHORED_SHADING_FRAME_0.1","cornerNormals":normals,"cornerTangents":tangents});
   let revision=doc.data.document.revision;
   doc.dispatch_authoritative(json!({"id":"object.uv_authored_set","target":id,"payload":{"expectedRevision":revision,"source":frame}}))?;
  }
  specimens.push((label,id.clone(),selected,other));
 }
 let request=ScenePrepareRequest{expected_revision:doc.data.document.revision,known_materials:known.to_vec(),object_defaults:BTreeMap::new()};
 let before=doc.export_authoritative_document();
 let plan=prepare_regional_scene(&doc,&request,&mut GeometryEvaluator::new())?;
 let index=|id:&str|plan.scene().instances.iter().position(|i|i.id==id).ok_or("MG_DIAG_INSTANCE".to_owned());
 let ai=index(&a)?;let bi=index(&b)?;
 if plan.instances()[ai].mesh_index!=plan.instances()[bi].mesh_index{return Err("MG_DIAG_SHARED_MESH".into())}
 let mut rows=Vec::new();
 for (label,id,first,other) in specimens{
  let i=index(&id)?;let instance=plan.instances()[i];let source_snapshot=snapshot(&doc,&id)?;
  for (region,triangle) in [("FACE",first),("BODY",other)]{
   let read=inspect(&doc,&id,&json!({"expectedRevision":request.expected_revision,"knownMaterials":known,"objectDefault":null,"sample":{"triangle":triangle,"barycentric":bary}}))?;
   let sample=&read["sample"];
   let demand=[gpu::AttributeDemand{uid:"vertex-color",revision:1,domain:gpu::Domain::Point,semantic:gpu::Semantic::LinearRgba},gpu::AttributeDemand{uid:"corner-mask",revision:1,domain:gpu::Domain::Corner,semantic:gpu::Semantic::Mask}];
   // Exact descriptor revision comes from the independently admitted document
   // projection, not an inferred renderer-side attribute name.
   let attrs=sample["attributes"].as_array().ok_or("MG_DIAG_ATTRIBUTE")?;
   let demand=demand.into_iter().map(|mut d|{d.revision=attrs.iter().find(|a|a["attributeUid"]==d.uid).and_then(|a|a["revision"].as_u64()).ok_or("MG_DIAG_ATTRIBUTE")?;Ok(d)}).collect::<Result<Vec<_>,String>>()?;
   let context=plan.prepare_context(i,label=="FRAME",label=="FRAME",&demand)?;
   let staged=context.sample(instance.mesh_index,triangle as u32,1,0,bary)?;
   let (owner,slot)=(staged.owner_index,staged.slot_uid);
   let material=&plan.owners()[owner as usize];
   let local_owner=sample["ownerIndex"].as_u64().ok_or("MG_DIAG_OWNER")? as usize;
   if read["owners"].get(local_owner)!=Some(&json!(material))||sample["slotUid"]!=json!(slot){return Err("MG_DIAG_OWNER_PARITY".into())}
   let mut values=serde_json::Map::new();
   for (d,value) in demand.iter().zip(staged.attributes.iter()){
    let uid=d.uid;
    let v=match *value{gpu::AttributeSample::LinearRgba(v)=>json!(v),gpu::AttributeSample::Mask(v)=>json!(v)};
    if attrs.iter().find(|a|a["attributeUid"]==uid).map(|a|&a["value"])!=Some(&v){return Err("MG_DIAG_ATTRIBUTE_PARITY".into())}values.insert(uid.into(),v);
   }
   let expected_material=if region=="BODY"{"user:steel"}else if label=="B"{if variant=="OVERRIDE"{"user:steel"}else{"user:rubber"}}else{"user:paint"};
   if material.as_deref()!=Some(expected_material)||slot!=Some(if region=="BODY"{"body"}else{"face"}){return Err("MG_DIAG_EXPECTED_ASSIGNMENT".into())}
   let expected_mask=if region=="FACE"{0.5}else{0.};
   if values["corner-mask"]!=json!(expected_mask){return Err("MG_DIAG_EXPECTED_MASK".into())}
   if region=="FACE"&&values["vertex-color"]!=(if variant=="ATTRIBUTE"{json!([0.25,0.25,0.5,1.])}else{json!([0.5,0.25,0.25,1.])}){return Err("MG_DIAG_EXPECTED_COLOR".into())}
   let carrier_frame=staged.authored_frame;
   if label=="FRAME"{
    if json!(carrier_frame)!=sample["authoredFrame"]{return Err("MG_DIAG_FRAME_CARRIER_PARITY".into())}
    if sample["authoredFrame"].is_null(){return Err("MG_DIAG_FRAME_MISSING".into())}
    let reference=if variant=="UV"{200.}else{100.};let sign=if triangle%2==0{1.}else{-1.};
    if staged.uv_metric_mm!=Some([reference*0.25*sign,reference*0.25]){return Err("MG_DIAG_UV_PARITY".into())}
   }
   // Match the exact FP32 carrier from the independent geometry evaluator.
   let face=source_snapshot.mesh().faces[triangle];let points=face.map(|v|source_snapshot.mesh().vertices[v as usize]);
   let coords=points.map(|v|[v.x as f32 as f64,v.y as f32 as f64,v.z as f32 as f64]);
   let expected:[f64;3]=std::array::from_fn(|c|(0..3).map(|k|coords[k][c]*bary[k]).sum());
   if staged.position_mm!=expected{return Err("MG_DIAG_POSITION_PARITY".into())}
   let world=core::WorldShadingTransform::admit(plan.scene().instances[i].transform.map(|v|v as f32))?;
   let staged_world=world.position(staged.position_mm)?;
   let frame_reference=if let Some(f)=carrier_frame{
    let wf=world.frame(f.normal,f.tangent,f.handedness)?;
    if json!(wf)!=sample["worldContext"]["authoredFrame"]{return Err("MG_DIAG_WORLD_FRAME_PARITY".into())}
    let positions=coords.map(|p|world.position(p)).into_iter().collect::<Result<Vec<_>,_>>()?;
    let edges=std::array::from_fn(|j|std::array::from_fn(|c|positions[j+1][c]-positions[0][c]));
    let uv_edges=std::array::from_fn(|j|std::array::from_fn(|c|f.uv_corners_metric_mm[j+1][c]-f.uv_corners_metric_mm[0][c]));
    // Explicit diagnostic inputs, not values sampled from the material graph.
    Some(json!({"scope":"CPU_REFERENCE_EXPLICIT_INPUTS","normalTs":wf.normal_ts([0.6,0.,0.8],1.,0.,[1.,1.])?,"heightGradientMmPerMm":[0.2,0.3],"heightNormal":wf.height_normal_from_chart(edges,uv_edges,[0.2,0.3])?}))
   }else{None};

   let actual_slot=attachment(&doc,&id)?.ok_or("MG_DIAG_SLOT")?.regions.slots.into_iter().find(|s|Some(s.slot_uid.as_str())==slot).ok_or("MG_DIAG_SLOT")?;
   if actual_slot.slot_id!=(if region=="BODY"{7}else{12})||sample["bodyUid"].as_str().is_none()||sample["surfaceUid"].as_str().is_none(){return Err("MG_DIAG_SEMANTIC_IDENTITY".into())}
   rows.push(json!({"specimen":label,"region":region,"objectUid":id,"meshIndex":instance.mesh_index,"primitiveCount":instance.primitive_count,"materialUid":material,"materialSlotNumber":actual_slot.slot_id,"globalOwnerIndex":owner,"sample":sample,"carrierAttributes":values,"carrierPositionMm":staged.position_mm,"carrierWorldPositionMm":staged_world,"carrierUvMetricMm":staged.uv_metric_mm,"carrierFrame":carrier_frame,"frameReference":frame_reference,"wireContextSha256":staged.context_sha256,"selectedContextSha256":context.binding_sha256(),"geometrySha256":read["geometrySha256"],"bindingSha256":read["bindingSha256"],"attributePayloadSha256":read["attributePayloadSha256"]}));
  }
 }
 // Reflection is not a legal ordinary Object transform today. Exercise it as
 // a separately identified CPU transform oracle, not as an authored scene.
 let mirrored=core::WorldShadingTransform::admit([-2.,0.,0.,0.,0.,3.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.])?.frame([0.,0.,1.],[1.,0.,0.],1.)?;
 if mirrored.handedness != -1.||doc.export_authoritative_document()!=before{return Err("MG_DIAG_ISOLATION_OR_MIRROR".into())}
 Ok(json!({"schema":"rw.materialGeometry.diagnostic/1","scope":"CPU_REFERENCE_NOT_GPU","variant":variant,"status":"PASS","fixture":"MG01","instanceCount":plan.instances().len(),"meshCount":plan.scene().meshes.len(),"sharedBoxMesh":true,"ownerCount":plan.owners().len(),"attributeBytes":plan.values().len()*4,"samples":rows,"mirrorOracle":mirrored,"gpuVisualStatus":"NOT_EXECUTED"}))
}

#[cfg(test)]
mod diagnostic_tests{
 use super::*;
 #[test]fn pcs_material_diagnostic_model_variants_and_isolation(){
  let mut doc=DocumentState::new();let before=doc.export_authoritative_document();
  let run=|doc:&mut DocumentState,variant:&str|doc.dispatch_authoritative(json!({"id":"scene.material_geometry_diagnostic","payload":{"variant":variant}})).unwrap();
  let base=run(&mut doc,"BASE");assert_eq!(base["samples"].as_array().unwrap().len(),6);assert_eq!(base["instanceCount"],3);assert_eq!(base["meshCount"],2);assert_eq!(base["scope"],"CPU_REFERENCE_NOT_GPU");assert_eq!(base["samples"][4]["carrierFrame"],base["samples"][4]["sample"]["authoredFrame"]);assert_eq!(base["samples"][4]["frameReference"]["scope"],"CPU_REFERENCE_EXPLICIT_INPUTS");assert!(base["samples"][0]["frameReference"].is_null());
  let frame=|v:&Value|v["samples"][4]["sample"]["authoredFrame"].clone();
  let original=frame(&base);
  for (variant,field) in [("NORMAL","normal"),("TANGENT","tangent"),("HANDEDNESS","handedness"),("UV","uvMetricMetres")]{let v=run(&mut doc,variant);assert_ne!(frame(&v)[field],original[field]);assert_eq!(v["samples"][4]["geometrySha256"],base["samples"][4]["geometrySha256"]);assert_ne!(v["samples"][4]["wireContextSha256"],base["samples"][4]["wireContextSha256"]);}
  let attr=run(&mut doc,"ATTRIBUTE");assert_ne!(attr["samples"][0]["carrierAttributes"],base["samples"][0]["carrierAttributes"]);
  let mat=run(&mut doc,"OVERRIDE");assert_eq!(mat["samples"][2]["materialUid"],"user:steel");assert_eq!(mat["samples"][2]["sample"]["slotUid"],"face");
  assert_eq!(doc.export_authoritative_document(),before);assert!(doc.dispatch_authoritative(json!({"id":"scene.material_geometry_diagnostic","payload":{"variant":"BAD"}})).is_err());
 }
}

#[cfg(test)]
mod optical_diagnostic_tests{
 use super::*;
 #[test]fn pcs_material_optical_diagnostic_isolation_and_reference_receipt(){
  let mut doc=DocumentState::new();let before=doc.export_authoritative_document();
  for variant in ["CLEAR","CUTOUT","COVERAGE","ABSORPTION","TIR","THIN_SHEET","MATCHED_IOR"]{
   let report=doc.dispatch_authoritative(json!({"id":"scene.material_optical_diagnostic","payload":{"variant":variant}})).unwrap();
   assert_eq!(report["fixture"],"MG02");assert_eq!(report["variant"],variant);assert_eq!(report["status"],"PASS");assert_eq!(report["gpuVisualStatus"],"NOT_EXECUTED");assert_eq!(report["propertyCount"],41);assert_eq!(report["propertyTransport"]["rowBytes"],672);assert_eq!(report["pathProof"]["finalDepth"],0);assert_eq!(report["pathProof"]["scope"],"CPU_DELTA_PATH_NOT_SCENE");
  }
  assert!(doc.dispatch_authoritative(json!({"id":"scene.material_optical_diagnostic","payload":{"variant":"BAD"}})).is_err());assert_eq!(doc.export_authoritative_document(),before);
 }
}
