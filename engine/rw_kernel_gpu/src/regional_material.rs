//! II.2 candidate staging for regional MAS/GAS. No renderer ABI is promoted.
//! Keep one WireInstance and shared mesh; owners are material rows, not objects.
use rw_render_contracts::wire::{WireMesh,WireSceneSnapshot,WireAuthoredUv,WireAuthoredFrames,uv_f32};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},sync::Arc};
use serde::Serialize;

pub const MAX_SPANS:usize=65_536;
pub const MAX_ATTRIBUTES:usize=2048;
pub const MAX_ATTRIBUTE_BYTES:usize=1024*1024;
#[derive(Clone,Debug)]
pub struct SectionSource{pub first_triangle:usize,pub triangle_count:usize,pub slot_uid:Option<String>,pub material_uid:Option<String>}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="SCREAMING_SNAKE_CASE")]
pub enum Domain{Point,Corner}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="SCREAMING_SNAKE_CASE")]
pub enum Semantic{LinearRgba,Mask}
impl Semantic{fn arity(self)->usize{match self{Self::LinearRgba=>4,Self::Mask=>1}}}
#[derive(Clone,Debug)]
pub struct AttributeSource{pub uid:String,pub revision:u64,pub domain:Domain,pub semantic:Semantic,pub payload_sha256:String,pub values:Vec<f32>}
#[derive(Clone,Debug)]
pub struct InstanceSource{pub object_uid:String,pub mesh_uid:String,pub wire_geometry_sha256:String,pub sections:Vec<SectionSource>,pub attributes:Vec<AttributeSource>}

/// Private candidate records, not an accepted exported FFI layout. All offsets
/// are element offsets (not bytes), spans refer to original triangle order.
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="camelCase")]
pub struct InstanceRow{pub mesh_index:u32,pub primitive_count:u32,pub first_span:u32,pub span_count:u32,pub first_attribute:u32,pub attribute_count:u32}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Span{pub first_triangle:u32,pub triangle_count:u32,pub owner_index:u32}
const _:()={assert!(std::mem::size_of::<InstanceRow>()==24);assert!(std::mem::size_of::<Span>()==12);};
#[derive(Clone,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="camelCase")]
pub struct AttributeRow{pub uid:String,pub revision:u64,pub domain:Domain,pub semantic:Semantic,pub first_value:u32,pub element_count:u32,pub payload_sha256:String}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum AttributeSample{LinearRgba([f32;4]),Mask(f32)}
/// Private diagnostic demand, not a new graph node or persisted schema.
#[derive(Clone,Debug)]
pub struct AttributeDemand<'a>{pub uid:&'a str,pub revision:u64,pub domain:Domain,pub semantic:Semantic}
#[derive(Debug)]
pub struct StagedShadingPoint<'a>{pub owner_index:u32,pub slot_uid:Option<&'a str>,pub triangle:u32,pub position_mm:[f64;3],pub uv_metric_mm:Option<[f64;2]>,pub context_sha256:&'a str,pub attributes:Vec<AttributeSample>,pub authored_frame:Option<AuthoredFrameSample>}
fn admitted_barycentric(b:[f64;3])->Result<[f64;3],String>{
 let sum=b.iter().sum::<f64>();
 if b.iter().any(|v|!v.is_finite()||*v<0.||*v>1.)||(sum-1.).abs()>1e-9{return Err("MG_REGIONAL_SAMPLE_INVALID".into())}
 Ok(b.map(|v|v/sum))
}

/// Authored metric coordinates in millimetres, for CPU field evaluation. The
/// GPU-carrier frame sampler separately models FP32 narrowing; do not claim
/// numerical GPU parity from this authored-coordinate reference.
fn authored_metric_point_mm(uv:&WireAuthoredUv,triangle:u32,b:[f64;3])->Result<[f64;2],String>{
 let first=(triangle as usize).checked_mul(6).ok_or("SC_AUTHORED_UV_RANGE")?;
 let end=first.checked_add(6).ok_or("SC_AUTHORED_UV_RANGE")?;
 let corners=uv.corner_uv.get(first..end).ok_or("SC_AUTHORED_UV_RANGE")?;
 let factor=match uv.units.as_str(){"METRIC_METRES"=>1000.,"NORMALIZED"=>uv.reference_mm,_=>return Err("SC_AUTHORED_UV_UNITS".into())};
 let point=std::array::from_fn(|c|(0..3).map(|i|corners[i*2+c]*b[i]).sum::<f64>()*factor);
 if point.iter().any(|v|!v.is_finite()){return Err("SC_AUTHORED_UV_RANGE".into())}Ok(point)
}

/// Object-space CPU reference of the actual narrowed authored frame carrier.
/// No fallback frame is synthesized when a requested attachment is absent.
#[derive(Clone,Copy,Debug,PartialEq,Serialize)]
#[serde(rename_all="camelCase")]
pub struct AuthoredFrameSample{pub space:&'static str,pub normal:[f64;3],pub tangent:[f64;3],pub bitangent:[f64;3],pub handedness:f64,pub uv_metric_metres:[f64;2],#[serde(skip)] pub uv_corners_metric_mm:[[f64;2];3]}
fn frame_unit(v:[f64;3])->Result<[f64;3],String>{let len=v[0].hypot(v[1]).hypot(v[2]);if !len.is_finite()||len<=1e-12{return Err("SC_FRAME_DEGENERATE".into())}Ok(v.map(|x|x/len))}
fn sample_admitted_frame(uv:&WireAuthoredUv,frame:&WireAuthoredFrames,triangle:usize,barycentric:[f64;3])->Result<AuthoredFrameSample,String>{
 let b=admitted_barycentric(barycentric)?;
 let first=triangle.checked_mul(3).ok_or("SC_FRAME_BOUNDS")?;
 if first.checked_add(3).map_or(true,|end|end>uv.corner_uv.len()/2){return Err("SC_FRAME_BOUNDS".into())}
 let mix=|values:&[f64],stride:usize,c:usize|->f64{(0..3).map(|i|f64::from(values[(first+i)*stride+c] as f32)*b[i]).sum()};
 let normal=frame_unit(std::array::from_fn(|c|mix(&frame.corner_normals,3,c)))?;
 let raw:[f64;3]=std::array::from_fn(|c|mix(&frame.corner_tangents,4,c));let d=normal.iter().zip(raw).map(|(a,b)|a*b).sum::<f64>();
 let projected:[f64;3]=std::array::from_fn(|c|raw[c]-normal[c]*d);
 if projected.iter().map(|x|x*x).sum::<f64>()<=1e-12{return Err("SC_FRAME_DEGENERATE".into())}
 let tangent=frame_unit(projected)?;
 let handedness=frame.corner_tangents[first*4+3];
 let [n,t]=[normal,tangent];let bitangent=[(n[1]*t[2]-n[2]*t[1])*handedness,(n[2]*t[0]-n[0]*t[2])*handedness,(n[0]*t[1]-n[1]*t[0])*handedness];
 let factor=if uv.units=="NORMALIZED"{f64::from(uv.reference_mm as f32)*0.001}else{1.};
 let mut corners=[[0.;2];3];for i in 0..3{for c in 0..2{let m=f64::from(uv.corner_uv[(first+i)*2+c] as f32)*factor;if !uv_f32(m){return Err("SC_AUTHORED_UV_RANGE".into())}corners[i][c]=f64::from(m as f32);}}
 let du=[corners[1][0]-corners[0][0],corners[1][1]-corners[0][1]];let dv=[corners[2][0]-corners[0][0],corners[2][1]-corners[0][1]];
 let scale=du[0].hypot(du[1])*dv[0].hypot(dv[1]);if scale<=0.||(du[0]*dv[1]-du[1]*dv[0]).abs()<=1e-8*scale{return Err("SC_AUTHORED_UV_DEGENERATE".into())}
 let uv_metric_metres=std::array::from_fn(|c|(0..3).map(|i|corners[i][c]*b[i]).sum());
 Ok(AuthoredFrameSample{space:"OBJECT",normal,tangent,bitangent,handedness,uv_metric_metres,uv_corners_metric_mm:corners.map(|uv|uv.map(|v|v*1000.))})
}
/// Use the same sampler for an exact document attachment and admitted Wire plan.
pub fn sample_authored_frame(uv:&WireAuthoredUv,frame:&WireAuthoredFrames,count:usize,triangle:usize,barycentric:[f64;3])->Result<AuthoredFrameSample,String>{
 uv.validate(count).map_err(str::to_owned)?;frame.validate(count).map_err(str::to_owned)?;
 sample_admitted_frame(uv,frame,triangle,barycentric)
}

pub fn attribute_payload_hash(values:&[f32])->String{
 let mut h=Sha256::new();h.update(b"RW_GAS_FLOAT32_LE_1\0");h.update((values.len() as u64).to_le_bytes());
 for value in values{h.update(value.to_bits().to_le_bytes());}format!("{:x}",h.finalize())
}
/// Independent exact identity of the narrowed mesh carrier. Not the authored
/// F64 geometry pin (which is checked by the document adapter before narrowing).
pub fn wire_geometry_hash(mesh:&WireMesh)->Result<String,String>{
 if mesh.positions.is_empty()||mesh.positions.len()%3!=0||mesh.indices.is_empty()||mesh.indices.len()%3!=0||mesh.positions.iter().any(|&v|!v.is_finite()||f64::from(v as f32)!=v)||mesh.indices.iter().any(|&i|i as usize>=mesh.positions.len()/3){return Err("MG_REGIONAL_MESH_CARRIER".into())}
 let mut h=Sha256::new();h.update(b"RW_MAS_GPU_MESH_F32_MM_1\0");h.update((mesh.positions.len() as u64).to_le_bytes());
 for &p in &mesh.positions{h.update((p as f32).to_bits().to_le_bytes());}h.update((mesh.indices.len() as u64).to_le_bytes());for &i in &mesh.indices{h.update(i.to_le_bytes());}Ok(format!("{:x}",h.finalize()))
}
/// Identity of the admitted authored context payload, separate from positions
/// and topology. Hash exact Wire values, not an alleged GPU readback. The plan
/// owns this exact snapshot; no caller-supplied digest can reattach a stream.
fn wire_context_hash(mesh:&WireMesh)->String{
 let mut h=Sha256::new();h.update(b"RW_SC_WIRE_CONTEXT_1\0");
 fn string(h:&mut Sha256,s:&str){h.update((s.len() as u64).to_le_bytes());h.update(s.as_bytes());}
 fn stream(h:&mut Sha256,v:&[f64]){h.update((v.len() as u64).to_le_bytes());for x in v{h.update(x.to_bits().to_le_bytes());}}
 if let Some(uv)=&mesh.authored_uv{h.update([1u8]);string(&mut h,&uv.contract);string(&mut h,&uv.units);h.update(uv.reference_mm.to_bits().to_le_bytes());stream(&mut h,&uv.corner_uv);}else{h.update([0u8]);}
 if let Some(f)=&mesh.authored_frames{h.update([1u8]);string(&mut h,&f.contract);stream(&mut h,&f.corner_normals);stream(&mut h,&f.corner_tangents);}else{h.update([0u8]);}
 format!("{:x}",h.finalize())
}
fn u32_of(n:usize)->Result<u32,String>{u32::try_from(n).map_err(|_|"MG_REGIONAL_COUNT_OVERFLOW".into())}
fn uid(s:&str)->bool{!s.is_empty()&&s.len()<=256&&!s.chars().any(char::is_control)}
fn material_id(s:&str)->bool{uid(s)&&s.strip_prefix("builtin:").or_else(||s.strip_prefix("user:")).is_some_and(|id|!id.is_empty())}

/// Immutable, admitted together with the exact Wire snapshot allocation. No
/// later attachment to a different mesh based on a caller's revision/hash.
#[derive(Debug)]
pub struct RegionalScenePlan{
 scene:Arc<WireSceneSnapshot>,geometry_hashes:Vec<String>,context_hashes:Vec<String>,owners:Vec<Option<String>>,instances:Vec<InstanceRow>,spans:Vec<Span>,slots:Vec<Option<String>>,attributes:Vec<AttributeRow>,values:Vec<f32>,
}
impl RegionalScenePlan{
 pub fn admit(scene:Arc<WireSceneSnapshot>,sources:Vec<InstanceSource>,known:&BTreeSet<String>)->Result<Self,String>{
  scene.validate().map_err(str::to_owned)?;
  if sources.len()!=scene.instances.len()||known.len()>256||known.iter().any(|id|!material_id(id)){return Err("MG_REGIONAL_SOURCE_COUNT".into())}
  // Check aggregate allocation bounds before constructing tables.
  let mut spans_count=0usize;let mut attribute_count=0usize;let mut value_count=0usize;
  for s in &sources{
   spans_count=spans_count.checked_add(s.sections.len()).ok_or("MG_REGIONAL_SPAN_BUDGET")?;
   attribute_count=attribute_count.checked_add(s.attributes.len()).ok_or("MG_REGIONAL_ATTRIBUTE_BUDGET")?;
   for a in &s.attributes{value_count=value_count.checked_add(a.values.len()).ok_or("MG_REGIONAL_ATTRIBUTE_BUDGET")?;}
  }
  if spans_count>MAX_SPANS||attribute_count>MAX_ATTRIBUTES||value_count>MAX_ATTRIBUTE_BYTES/4{return Err("MG_REGIONAL_TABLE_BUDGET".into())}
  let geometry_hashes=scene.meshes.iter().map(wire_geometry_hash).collect::<Result<Vec<_>,_>>()?;
  let context_hashes=scene.meshes.iter().map(wire_context_hash).collect();
  let mesh_indices=scene.meshes.iter().enumerate().map(|(i,m)|(m.id.as_str(),i)).collect::<BTreeMap<_,_>>();
  let mut owners=Vec::new();let mut owner_map=BTreeMap::new();let mut instances=Vec::with_capacity(sources.len());
  let mut spans=Vec::with_capacity(spans_count);let mut slots=Vec::with_capacity(spans_count);
  let mut attributes=Vec::with_capacity(attribute_count);let mut values=Vec::with_capacity(value_count);
  for (wire,mut source) in scene.instances.iter().zip(sources){
   if wire.id!=source.object_uid||wire.mesh_id!=source.mesh_uid{return Err("MG_REGIONAL_INSTANCE_IDENTITY".into())}
   let mesh_index=*mesh_indices.get(wire.mesh_id.as_str()).ok_or("MG_REGIONAL_MESH_MISSING")?;
   if source.wire_geometry_sha256!=geometry_hashes[mesh_index]{return Err("MG_REGIONAL_MESH_CARRIER_MISMATCH".into())}
   let mesh=&scene.meshes[mesh_index];let primitive_count=mesh.indices.len()/3;
   if primitive_count==0{return Err("MG_REGIONAL_EMPTY_MESH".into())}
   let first_span=u32_of(spans.len())?;let first_attribute=u32_of(attributes.len())?;
   let mut next=0usize;
   for s in source.sections{
    if s.first_triangle!=next||s.triangle_count==0||s.slot_uid.as_deref().is_some_and(|id|!uid(id))||s.slot_uid.is_some()&&s.material_uid.is_none(){return Err("MG_REGIONAL_SPAN_INVALID".into())}
    next=next.checked_add(s.triangle_count).ok_or("MG_REGIONAL_SPAN_INVALID")?;
    if next>primitive_count{return Err("MG_REGIONAL_SPAN_INVALID".into())}
    if s.material_uid.as_ref().is_some_and(|id|!known.contains(id)){return Err("MAS_EXPLICIT_MATERIAL_MISSING".into())}
    let owner_index=if let Some(index)=owner_map.get(&s.material_uid){*index}else{let index=u32_of(owners.len())?;if owners.len()>=crate::compiled_material_packet::MAX_INSTANCES{return Err("MG_REGIONAL_OWNER_BUDGET".into())}owner_map.insert(s.material_uid.clone(),index);owners.push(s.material_uid);index};
    spans.push(Span{first_triangle:u32_of(s.first_triangle)?,triangle_count:u32_of(s.triangle_count)?,owner_index});slots.push(s.slot_uid);
   }
   if next!=primitive_count{return Err("MG_REGIONAL_SPAN_COVERAGE".into())}
   source.attributes.sort_by(|a,b|a.uid.cmp(&b.uid));let mut previous=None;
   for a in source.attributes{
    if !uid(&a.uid)||a.revision==0||previous.as_ref()==Some(&a.uid){return Err("MG_REGIONAL_ATTRIBUTE_IDENTITY".into())}
    previous=Some(a.uid.clone());
    let count=match a.domain{Domain::Point=>mesh.positions.len()/3,Domain::Corner=>mesh.indices.len()};let arity=a.semantic.arity();
    let out_of_range=match a.semantic{Semantic::Mask=>a.values.iter().any(|v|*v>1.),Semantic::LinearRgba=>a.values.chunks_exact(4).any(|v|v[3]>1.)};
    if count==0||count.checked_mul(arity)!=Some(a.values.len())||a.values.iter().any(|v|!v.is_finite()||*v<0.)||out_of_range||attribute_payload_hash(&a.values)!=a.payload_sha256{return Err("MG_REGIONAL_ATTRIBUTE_PAYLOAD".into())}
    attributes.push(AttributeRow{uid:a.uid,revision:a.revision,domain:a.domain,semantic:a.semantic,first_value:u32_of(values.len())?,element_count:u32_of(count)?,payload_sha256:a.payload_sha256});values.extend(a.values);
   }
   instances.push(InstanceRow{mesh_index:u32_of(mesh_index)?,primitive_count:u32_of(primitive_count)?,first_span,span_count:u32_of(spans.len())?-first_span,first_attribute,attribute_count:u32_of(attributes.len())?-first_attribute});
  }
  drop(mesh_indices);
  Ok(Self{scene,geometry_hashes,context_hashes,owners,instances,spans,slots,attributes,values})
 }
 /// Projection for an ordinary target after the caller has proved that the
 /// effective owner preparation has no GAS demand. The original plan stays pinned.
 pub fn geometry_only_projection(&self)->Self{
  let mut instances=self.instances.clone();for row in &mut instances{row.first_attribute=0;row.attribute_count=0;}
  Self{scene:Arc::clone(&self.scene),geometry_hashes:self.geometry_hashes.clone(),context_hashes:self.context_hashes.clone(),owners:self.owners.clone(),instances,spans:self.spans.clone(),slots:self.slots.clone(),attributes:vec![],values:vec![]}
 }
 pub fn scene(&self)->&WireSceneSnapshot{&self.scene}
 pub fn scene_arc(&self)->Arc<WireSceneSnapshot>{Arc::clone(&self.scene)}
 pub fn geometry_hashes(&self)->&[String]{&self.geometry_hashes}
 pub fn context_hashes(&self)->&[String]{&self.context_hashes}
 pub fn owners(&self)->&[Option<String>]{&self.owners}
 pub fn instances(&self)->&[InstanceRow]{&self.instances}
 pub fn spans(&self)->&[Span]{&self.spans}
 pub fn slots(&self)->&[Option<String>]{&self.slots}
 pub fn attributes(&self)->&[AttributeRow]{&self.attributes}
 pub fn values(&self)->&[f32]{&self.values}
 /// Resolve a descriptor-relative primitive. `geometry_first` is the explicit
 /// offset into the original mesh, not a DXR GeometryIndex or instance ID.
 pub fn resolve(&self,instance:usize,mesh_index:u32,geometry_first:u32,geometry_count:u32,primitive:u32)->Result<(u32,Option<&str>),String>{
  let row=self.instances.get(instance).ok_or("MG_REGIONAL_INSTANCE_BOUNDS")?;
  if mesh_index!=row.mesh_index||primitive>=geometry_count||geometry_first.checked_add(geometry_count).filter(|n|*n<=row.primitive_count).is_none(){return Err("MG_REGIONAL_PRIMITIVE_BOUNDS".into())}
  let triangle=geometry_first+primitive;
  let start=row.first_span as usize;let end=start+row.span_count as usize;let spans=&self.spans[start..end];
  let i=spans.partition_point(|s|s.first_triangle<=triangle).checked_sub(1).ok_or("MG_REGIONAL_SPAN_COVERAGE")?;
  let s=&spans[i];if triangle-s.first_triangle>=s.triangle_count{return Err("MG_REGIONAL_SPAN_COVERAGE".into())}
  Ok((s.owner_index,self.slots[start+i].as_deref()))
 }
 /// Bind exact demanded streams once to this immutable instance. No caller
 /// can reuse the resulting handles with a different plan or instance.
 pub fn prepare_context(&self,instance:usize,require_uv:bool,require_frame:bool,demand:&[AttributeDemand<'_>])->Result<PreparedShadingContext<'_>,String>{
  let row=self.instances.get(instance).ok_or("MG_REGIONAL_INSTANCE_BOUNDS")?;
  let mesh=&self.scene.meshes[row.mesh_index as usize];
  if (require_uv||require_frame)&&mesh.authored_uv.is_none(){return Err("SC_AUTHORED_UV_REQUIRED".into())}
  if require_frame&&mesh.authored_frames.is_none(){return Err("SC_AUTHORED_FRAME_REQUIRED".into())}
  let start=row.first_attribute as usize;let descriptors=&self.attributes[start..start+row.attribute_count as usize];
  if demand.len()>descriptors.len(){return Err("SC_ATTRIBUTE_DEMAND".into())}
  let mut seen=BTreeSet::new();let mut selected=Vec::with_capacity(demand.len());
  for d in demand{
   if !seen.insert(d.uid){return Err("SC_ATTRIBUTE_DEMAND_DUPLICATE".into())}
   let i=descriptors.binary_search_by(|a|a.uid.as_str().cmp(d.uid)).map_err(|_|"MG_REGIONAL_ATTRIBUTE_MISSING")?;
   let a=&descriptors[i];
   if a.revision!=d.revision||a.domain!=d.domain||a.semantic!=d.semantic{return Err("SC_ATTRIBUTE_DEMAND_MISMATCH".into())}
   selected.push(start+i);
  }
  // Distinct instance/context identity even when two instances share a mesh
  // and material. Only selected attribute pins contribute; no raw payload copy.
  let mut h=Sha256::new();h.update(b"RW_SC_PREPARED_CONTEXT_1\0");
  let wire=&self.scene.instances[instance];
  h.update((wire.id.len() as u64).to_le_bytes());h.update(wire.id.as_bytes());
  h.update(self.geometry_hashes[row.mesh_index as usize].as_bytes());
  h.update(self.context_hashes[row.mesh_index as usize].as_bytes());
  for v in wire.transform{h.update(v.to_bits().to_le_bytes());}
  h.update([u8::from(require_uv),u8::from(require_frame)]);h.update((selected.len() as u64).to_le_bytes());
  for &i in &selected{let a=&self.attributes[i];h.update((a.uid.len() as u64).to_le_bytes());h.update(a.uid.as_bytes());h.update(a.revision.to_le_bytes());h.update([match a.domain{Domain::Point=>0u8,Domain::Corner=>1u8},match a.semantic{Semantic::LinearRgba=>0u8,Semantic::Mask=>1u8}]);h.update(a.payload_sha256.as_bytes());}
  Ok(PreparedShadingContext{plan:self,instance,require_uv,require_frame,selected,binding_sha256:format!("{:x}",h.finalize())})
 }
 /// Compatibility one-shot API; repeated consumers use the prepared view.
 pub fn sample_context(&self,instance:usize,mesh_index:u32,geometry_first:u32,geometry_count:u32,primitive:u32,barycentric:[f64;3],require_uv:bool,demand:&[AttributeDemand<'_>])->Result<StagedShadingPoint<'_>,String>{
  self.prepare_context(instance,require_uv,false,demand)?.sample(mesh_index,geometry_first,geometry_count,primitive,barycentric)
 }
 /// Frame demand is explicit and uses the same descriptor-relative hit as MAS.
 pub fn sample_surface_frame(&self,instance:usize,mesh_index:u32,geometry_first:u32,geometry_count:u32,primitive:u32,barycentric:[f64;3])->Result<AuthoredFrameSample,String>{
  self.resolve(instance,mesh_index,geometry_first,geometry_count,primitive)?;
  let mesh=&self.scene.meshes[mesh_index as usize];
  let uv=mesh.authored_uv.as_ref().ok_or("SC_AUTHORED_UV_REQUIRED")?;
  let frame=mesh.authored_frames.as_ref().ok_or("SC_AUTHORED_FRAME_REQUIRED")?;
  sample_admitted_frame(uv,frame,(geometry_first+primitive) as usize,barycentric)
 }
 pub fn sample_attribute(&self,instance:usize,uid:&str,triangle:u32,barycentric:[f64;3])->Result<AttributeSample,String>{
  let r=self.instances.get(instance).ok_or("MG_REGIONAL_INSTANCE_BOUNDS")?;
  if triangle>=r.primitive_count{return Err("MG_REGIONAL_SAMPLE_INVALID".into())}
  let b=admitted_barycentric(barycentric)?;
  let start=r.first_attribute as usize;let a=self.attributes[start..start+r.attribute_count as usize].iter().find(|a|a.uid==uid).ok_or("MG_REGIONAL_ATTRIBUTE_MISSING")?;
  Ok(self.sample_bound_attribute(r,a,triangle,b))
 }
 fn sample_bound_attribute(&self,r:&InstanceRow,a:&AttributeRow,triangle:u32,b:[f64;3])->AttributeSample{
  let mesh=&self.scene.meshes[r.mesh_index as usize];let first=triangle as usize*3;
  let indices=match a.domain{Domain::Point=>[mesh.indices[first] as usize,mesh.indices[first+1] as usize,mesh.indices[first+2] as usize],Domain::Corner=>[first,first+1,first+2]};
  let mix=|channel:usize|->f32{(0..3).map(|i|f64::from(self.values[a.first_value as usize+indices[i]*a.semantic.arity()+channel])*b[i]).sum::<f64>() as f32};
  match a.semantic{Semantic::Mask=>AttributeSample::Mask(mix(0)),Semantic::LinearRgba=>AttributeSample::LinearRgba(std::array::from_fn(mix))}
 }
}

/// Private native execution view. Borrows admitted immutable resources; no
/// texture conversion, no second geometry bank and no public GPU ABI change.
#[derive(Debug)]
pub struct PreparedShadingContext<'a>{plan:&'a RegionalScenePlan,instance:usize,require_uv:bool,require_frame:bool,selected:Vec<usize>,binding_sha256:String}
impl<'a> PreparedShadingContext<'a>{
 pub fn binding_sha256(&self)->&str{&self.binding_sha256}
 pub fn sample(&self,mesh_index:u32,geometry_first:u32,geometry_count:u32,primitive:u32,barycentric:[f64;3])->Result<StagedShadingPoint<'a>,String>{
  let plan=self.plan;
  let (owner_index,slot_uid)=plan.resolve(self.instance,mesh_index,geometry_first,geometry_count,primitive)?;
  let b=admitted_barycentric(barycentric)?;let triangle=geometry_first+primitive;
  let row=&plan.instances[self.instance];let mesh=&plan.scene.meshes[mesh_index as usize];let first=triangle as usize*3;
  let position_mm=std::array::from_fn(|c|(0..3).map(|i|mesh.positions[mesh.indices[first+i] as usize*3+c]*b[i]).sum());
  let uv_metric_mm=if self.require_uv{Some(authored_metric_point_mm(mesh.authored_uv.as_ref().ok_or("SC_AUTHORED_UV_REQUIRED")?,triangle,b)?)}else{None};
  let authored_frame=if self.require_frame{Some(sample_admitted_frame(mesh.authored_uv.as_ref().ok_or("SC_AUTHORED_UV_REQUIRED")?,mesh.authored_frames.as_ref().ok_or("SC_AUTHORED_FRAME_REQUIRED")?,triangle as usize,barycentric)?)}else{None};
  let attributes=self.selected.iter().map(|&i|plan.sample_bound_attribute(row,&plan.attributes[i],triangle,b)).collect();
  Ok(StagedShadingPoint{owner_index,slot_uid,triangle,position_mm,uv_metric_mm,context_sha256:&plan.context_hashes[mesh_index as usize],attributes,authored_frame})
 }
}
