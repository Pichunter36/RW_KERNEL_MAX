//! D27 private indexed property transport candidate. The existing GPU packet
//! still owns actual images/programs; this table addresses those exact resources.
//! No JSON, pointers, semantic strings or shader-side default resolution.
//! Full compiled graph packets carry this table into admitted DXR shaders.
use crate::compiled_material_packet::{MaterialMap,MAX_INSTANCES,MAX_IMAGES};
use std::collections::BTreeMap;
pub const ABI:u32=0x0002_0002;
pub const SURFACE_COUNT:usize=41;
pub const NORMAL_TS:usize=41;
pub const LEGACY_EMISSION_COLOR:usize=42;
pub const PROPERTY_COUNT:usize=43;
/// Transitional target adapter only; not the canonical property order.
pub const LEGACY_LANES:[usize;6]=[1,2,6,21,NORMAL_TS,LEGACY_EMISSION_COLOR];
/// Independently sampled by all ordinary indexed shading routes.
pub const BASE_WEIGHT:usize=0;
pub const COAT_ROUGHNESS:usize=23;
pub const COAT_IOR:usize=25;
pub fn target_spatial(id:usize)->bool{ matches!(id,BASE_WEIGHT|1|2|3|4|5|6|7|8|21|22|COAT_ROUGHNESS|24|COAT_IOR|26|27|28|29|NORMAL_TS|LEGACY_EMISSION_COLOR) }
pub const NONE:u32=u32::MAX;
pub const MAX_TABLE_BYTES:usize=32*1024*1024;
// Projection of the pinned canonical registry; source QA checks all 41 IDs.
pub const KINDS:[u32;PROPERTY_COUNT]=[1,2,1,1,1,2,1,1,1,1,2,1,2,1,1,1,1,2,1,2,1,1,2,1,1,1,1,1,2,1,1,2,1,1,1,1,3,4,4,4,4,5,6];
// 1 Uniform, 2 Fixed, 3 Dynamic, 4 Context. Context is not a GPU program.
pub const UNIFORM:u32=1;pub const FIXED:u32=2;pub const DYNAMIC:u32=3;pub const CONTEXT:u32=4;
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Source{Uniform([f32;4]),Fixed(MaterialMap),Dynamic(u32),Context(u32)}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Binding{pub kind:u32,pub source:Source}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct Record{pub semantic:u32,pub kind:u32,pub tag:u32,pub index:u32}
const _:()=assert!(std::mem::size_of::<Record>()==16);
type Result<T>=std::result::Result<T,&'static str>;
fn fail()->&'static str{"RW_GPU_PROPERTY_INDEX_INVALID"}
/// Exact normalized carrier role for a currently representable spatial property.
/// Physical quantities, medium and structural fields have no F/D carrier yet.
pub fn fixed_artifact_semantic(id:usize)->Option<crate::compiled_texture::Semantic>{
 use crate::compiled_texture::Semantic as S;
 Some(match id{1=>S::BaseColor,2=>S::Metalness,6=>S::Roughness,7|24=>S::AnisotropyStrength,9=>S::TransmissionWeight,
 21=>S::CoatWeight,23=>S::CoatRoughness,35=>S::Opacity,5|22|28|31=>S::Color,0|3|4|8|16|25|26|27|29|32=>S::ScalarData,
 NORMAL_TS=>S::NormalTs,LEGACY_EMISSION_COLOR=>S::EmissionColor,_=>return None})
}
fn spatial(id:usize)->bool{fixed_artifact_semantic(id).is_some()}
/// VM result kinds are independent of texture semantic roles.
pub fn program_kind(id:usize)->Option<u32>{if id==COAT_IOR{return Some(4);}if id==8{return Some(5);}if !spatial(id)||id==NORMAL_TS{return None;}Some(if matches!(KINDS[id],2|6){3}else{1})}
fn fixed_artifact_compatible(id:usize,m:&MaterialMap,a:&crate::compiled_texture::CompiledTextureArtifact)->bool{
 use crate::typed_texture::{SampleEncoding as E,TextureFormat as F};
 let r=a.request();if fixed_artifact_semantic(id)!=Some(r.semantic){return false;}
 if matches!(id,8|COAT_IOR)||matches!(r.mip,crate::compiled_texture::MipRecipe::Physical(_)){
  use rw_material_contracts::physical_field::PhysicalField as P;
  let field=match id{4=>P::SpecularWeight,8=>P::SpecularIor,COAT_IOR=>P::CoatIor,_=>return false};
  let bounds=if id==4{0.0..=1.0}else{1.0..=3.0};
  return r.mip==crate::compiled_texture::MipRecipe::Physical(field)&&r.encoding==E::ScalarData&&r.format==F::R32Float&&m.channel==0&&m.factor==1.0&&m.bias==0.0&&a.payload().chunks_exact(4).all(|b|bounds.contains(&f32::from_le_bytes(b.try_into().unwrap())));
 }
 if id==NORMAL_TS{return matches!((r.encoding,r.format,m.channel),(E::NormalXyzUnorm,F::Rgba8Unorm,0)|(E::NormalXyUnorm,F::Bc5Unorm,1));}
 if matches!(KINDS[id],2|6){r.encoding==E::SrgbColor&&matches!(r.format,F::Rgba8Srgb|F::Bc7Srgb)}
 else{r.encoding==E::ScalarData&&matches!(r.format,F::R8Unorm|F::Bc4Unorm)}
}
fn context(id:usize)->Option<u32>{match id{37|39=>Some(0),38|40=>Some(1),_=>None}}
fn valid_fixed(id:usize,m:&MaterialMap,image_count:u32)->bool{
 m.image_index<image_count&&(!matches!(id,8|COAT_IOR)||(m.factor==1.0&&m.bias==0.0))&&(m.channel==0||(id==NORMAL_TS&&m.channel==1))&&(id!=NORMAL_TS||((0.0..=1.0).contains(&m.factor)&&m.bias==0.0))&&(1.0..=10000.0).contains(&m.repeat_mm)&&(1.0..=10000.0).contains(&m.repeat_v_mm)&&(0.0..=1.0).contains(&m.bias)&&(-1e-7..=1.0000001).contains(&(m.factor+m.bias))&&m.cos_rotation.is_finite()&&m.sin_rotation.is_finite()&&(m.cos_rotation*m.cos_rotation+m.sin_rotation*m.sin_rotation-1.0).abs()<=1e-5&&(-1.0..=1.0).contains(&m.offset_u)&&(-1.0..=1.0).contains(&m.offset_v)&&m.address_mode<=2
}
fn valid_uniform(id:usize,kind:u32,v:[f32;4])->bool{
 if v.iter().any(|x|!x.is_finite()||x.to_bits()==0x80000000)||v[3]!=0.{return false;}
 match kind{
 1=>v[1]==0.&&v[2]==0.&&match id{8|15|25|34=>v[0]>0.,4|11|18|30|33=>v[0]>=0.,13|20=>(-1. ..=1.).contains(&v[0]),_=>(0. ..=1.).contains(&v[0])},
 2=>v[..3].iter().all(|n|*n>=0.&&(id==31||*n<=1.)),
 3=>v[1]==0.&&v[2]==0.&&(v[0]==0.||v[0]==1.),
 4=>(v[..3].iter().map(|n|f64::from(*n)*f64::from(*n)).sum::<f64>()-1.).abs()<=4e-7,
 5=>id==NORMAL_TS&&v==[0.,0.,1.,0.],
 6=>id==LEGACY_EMISSION_COLOR&&v[..3].iter().all(|n|(0. ..=1.).contains(n)),
 _=>false,
 }
}
/// Numeric owners point at unique, complete ordered Surface rows. Constants
/// and exact fixed mappings are deduplicated; dynamic references are existing
/// program indices. NONE is an unbound owner, never a default material.
#[derive(Clone,Debug)]
pub struct IndexedPropertyTable{owners:Vec<u32>,records:Vec<Record>,uniforms:Vec<[f32;4]>,fixed:Vec<MaterialMap>,program_count:u32,image_count:u32}
impl IndexedPropertyTable{
 pub fn new<T:AsRef<[Binding]>>(rows:&[Option<T>],image_count:usize,program_count:usize)->Result<Self>{
  if rows.is_empty()||rows.len()>MAX_INSTANCES||image_count>MAX_IMAGES||program_count>crate::material_execution::MAX_PROGRAMS{return Err(fail());}
  let mut out=Self{owners:Vec::with_capacity(rows.len()),records:vec![],uniforms:vec![],fixed:vec![],program_count:program_count as u32,image_count:image_count as u32};
  let mut uniform_indices=BTreeMap::<[u32;4],u32>::new();let mut unique=BTreeMap::<Vec<Record>,u32>::new();
  for row in rows{
   let Some(row)=row else{out.owners.push(NONE);continue;};let row=row.as_ref();if row.len()!=PROPERTY_COUNT{return Err(fail());}
   let mut records=Vec::with_capacity(PROPERTY_COUNT);
   for (id,b) in row.iter().enumerate(){if b.kind!=KINDS[id]{return Err(fail());}
    let (tag,index)=match b.source{
     Source::Uniform(v)=>{if !valid_uniform(id,b.kind,v){return Err(fail());}let bits=v.map(f32::to_bits);let index=if let Some(&j)=uniform_indices.get(&bits){j}else{let j=out.uniforms.len() as u32;out.uniforms.push(v);uniform_indices.insert(bits,j);j};(UNIFORM,index)},
     Source::Fixed(m)=>{if !spatial(id)||!valid_fixed(id,&m,out.image_count){return Err(fail());}let index=if let Some(j)=out.fixed.iter().position(|v|*v==m){j}else{if out.fixed.len()>=crate::compiled_material_packet::MAX_BINDINGS{return Err("RW_GPU_PROPERTY_INDEX_BUDGET");}out.fixed.push(m);out.fixed.len()-1};(FIXED,index as u32)},
     Source::Dynamic(j)=>{if program_kind(id).is_none()||j>=out.program_count{return Err(fail());}(DYNAMIC,j)},
     Source::Context(q)=>{if context(id)!=Some(q){return Err(fail());}(CONTEXT,q)},
    };records.push(Record{semantic:id as u32,kind:b.kind,tag,index});
   }
   let index=if let Some(&j)=unique.get(&records){j}else{let j=(out.records.len()/PROPERTY_COUNT) as u32;out.records.extend_from_slice(&records);unique.insert(records,j);j};out.owners.push(index);
   if out.byte_count()>MAX_TABLE_BYTES{return Err("RW_GPU_PROPERTY_INDEX_BUDGET");}
  }
  Ok(out)
 }
 pub fn owner_count(&self)->usize{self.owners.len()}
 /// Only a complete canonical owner set may omit the compatibility carrier.
 pub fn all_owners_bound(&self)->bool{!self.owners.is_empty()&&self.owners.iter().all(|&row|row!=NONE)}
 pub fn unique_count(&self)->usize{self.records.len()/PROPERTY_COUNT}
 pub fn records(&self)->&[Record]{&self.records}
 pub fn uniform_values(&self)->&[[f32;4]]{&self.uniforms}
 pub fn fixed_maps(&self)->&[MaterialMap]{&self.fixed}
 pub fn binding(&self,owner:usize,id:usize)->Option<Binding>{let row=*self.owners.get(owner)?;if row==NONE||id>=PROPERTY_COUNT{return None;}let r=self.records.get(row as usize*PROPERTY_COUNT+id)?;let source=match r.tag{UNIFORM=>Source::Uniform(*self.uniforms.get(r.index as usize)?),FIXED=>Source::Fixed(*self.fixed.get(r.index as usize)?),DYNAMIC=>Source::Dynamic(r.index),CONTEXT=>Source::Context(r.index),_=>return None};Some(Binding{kind:r.kind,source})}
 /// Rebase exact image indices when independent owner packets are merged.
 pub fn remap_images(&self,indices:&[u32],image_count:usize,program_count:usize)->Result<Self>{
  if indices.len()!=self.image_count as usize||image_count>MAX_IMAGES||program_count>crate::material_execution::MAX_PROGRAMS||(self.program_count!=0&&self.program_count as usize!=program_count)||indices.iter().any(|&i|i as usize>=image_count){return Err(fail());}
  let mut out=self.clone();for m in &mut out.fixed{m.image_index=indices[m.image_index as usize];}out.image_count=image_count as u32;out.program_count=program_count as u32;Ok(out)
 }
 /// Validate the complete prepared resource bank before any target projection.
 /// Every Fixed role and Dynamic result type is checked against actual sealed
 /// artifacts/program spans, not just against a numeric index or V8 slot.
 /// This full-bank variant is used before merging any unbound legacy resources.
 pub fn validate_resource_bank(&self,images:&[crate::compiled_texture::CompiledTextureArtifact],records:&[crate::material_execution::Instruction],spans:&[crate::material_execution::Span],source_images:&[u32])->Result<()>{
  self.validate_resource_bank_impl(images,records,spans,source_images,false)
 }
 /// Private contextual staging only. Ordinary Execution and packet admission
 /// still reject OP13; the native scene must prove exact GAS/MAS correspondence.
 pub fn validate_context_resource_bank(&self,images:&[crate::compiled_texture::CompiledTextureArtifact],records:&[crate::material_execution::Instruction],spans:&[crate::material_execution::Span],source_images:&[u32])->Result<()>{
  if !self.all_owners_bound()||!records.iter().any(|r|r.meta[0]==13){return Err(fail());}
  for owner in 0..self.owner_count(){if !matches!(self.binding(owner,27).map(|b|b.source),Some(Source::Uniform(v)) if v==[0.;4])||[28,29].into_iter().any(|id|!matches!(self.binding(owner,id).map(|b|b.source),Some(Source::Uniform(_)))){return Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED");}}
  self.validate_resource_bank_impl(images,records,spans,source_images,true)
 }
 fn validate_resource_bank_impl(&self,images:&[crate::compiled_texture::CompiledTextureArtifact],records:&[crate::material_execution::Instruction],spans:&[crate::material_execution::Span],source_images:&[u32],context:bool)->Result<()>{
  if images.len()!=self.image_count as usize||spans.len()!=self.program_count as usize{return Err(fail());}
  let mut used_images=vec![false;images.len()];self.mark_fixed_images(images,&mut used_images)?;
  let refs=self.program_references(None)?;
  if spans.is_empty(){if !records.is_empty()||!source_images.is_empty()||!refs.is_empty(){return Err(fail());}}
  else{if context{crate::material_execution::validate_context_bank_structure(records,spans,source_images,&refs)?;}else{crate::material_execution::validate_bank_structure(records,spans,source_images,&refs)?;}
       crate::material_execution::validate_bank_sources(records,source_images,images,&mut used_images)?;}
  if used_images.iter().any(|v|!*v){return Err("RW_TX_PROPERTY_RESOURCE_UNUSED");}Ok(())
 }
 /// Collect canonical Fixed liveness independently of compatibility maps.
 pub(crate) fn mark_fixed_images(&self,images:&[crate::compiled_texture::CompiledTextureArtifact],used:&mut [bool])->Result<()>{
  if images.len()!=self.image_count as usize||used.len()!=images.len(){return Err(fail());}
  let mut verified_physical=BTreeMap::new();
  for r in &self.records{if r.tag==FIXED{let m=self.fixed.get(r.index as usize).ok_or_else(fail)?;let i=m.image_index as usize;
   let artifact=images.get(i).ok_or_else(fail)?;
   let physical=matches!(artifact.request().mip,crate::compiled_texture::MipRecipe::Physical(_));
   // Cache only immutable payload validation; recheck every physical map's exact mapping.
   if physical&&(m.channel!=0||m.factor!=1.0||m.bias!=0.0){return Err("RW_TX_PROPERTY_ARTIFACT_ROLE");}
   if !physical||!verified_physical.contains_key(&(r.semantic,i)){if !fixed_artifact_compatible(r.semantic as usize,m,artifact){return Err("RW_TX_PROPERTY_ARTIFACT_ROLE");}if physical{verified_physical.insert((r.semantic,i),());}}used[i]=true;}}
  Ok(())
 }
 /// Count every canonical owner reference, using compatibility slots ONLY
 /// for unbound owners. No double-counting of derived rows.
 pub(crate) fn program_references(&self,slots:Option<&[crate::material_execution::Slots]>)->Result<Vec<(u32,u32)>>{
  if slots.is_some_and(|s|s.len()!=self.owner_count()){return Err(fail());}
  let mut refs=Vec::new();
  for (owner,&row) in self.owners.iter().enumerate(){if row==NONE{
   if let Some(s)=slots{for (slot,&p) in s[owner].programs.iter().enumerate(){if p==NONE{continue;}if slot==4||refs.len()==crate::material_execution::MAX_BINDINGS{return Err("RW_TX_PROPERTY_BINDING_BUDGET");}refs.push((p,if slot==0||slot==5{3}else{1}));}}
  }else{for r in &self.records[row as usize*PROPERTY_COUNT..(row as usize+1)*PROPERTY_COUNT]{if r.tag==DYNAMIC{if refs.len()==crate::material_execution::MAX_BINDINGS{return Err("RW_TX_PROPERTY_BINDING_BUDGET");}refs.push((r.index,program_kind(r.semantic as usize).ok_or("RW_TX_PROPERTY_PROGRAM_TYPE")?));}}}}
  Ok(refs)
 }
 /// Ordinary target admission uses only the canonical row, never the
 /// presence of a compatibility slot. False means an unbound owner.
 /// Invalid and unsupported inputs remain distinct from absence.
 pub fn admit_ordinary_owner(&self,owner:usize)->Result<bool>{
  let row=*self.owners.get(owner).ok_or_else(fail)?;if row==NONE{return Ok(false);}
  // Staging permits explicit world directions; the current target does not.
  // Spatial coat is conservatively considered potentially active.
  let is_context=|id|self.binding(owner,id).is_some_and(|b|matches!(b.source,Source::Context(q) if context(id)==Some(q)));
  let coat_active=match self.binding(owner,21).ok_or_else(fail)?.source{Source::Uniform(v)=>v[0]>0.,Source::Fixed(_)|Source::Dynamic(_)=>true,Source::Context(_)=>return Err(fail())};
  let tangent_admitted=|id|is_context(id)||matches!(self.binding(owner,id).map(|b|b.source),Some(Source::Uniform(_)));
  if !is_context(37)||!tangent_admitted(38)||(coat_active&&(!is_context(39)||!tangent_admitted(40))){return Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED");}
  if coat_active&&!(matches!(self.binding(owner,COAT_IOR).map(|b|b.source),Some(Source::Uniform(v)) if (1.0..=3.0).contains(&v[0]))||matches!(self.binding(owner,COAT_IOR).map(|b|b.source),Some(Source::Fixed(_)|Source::Dynamic(_)))){return Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED");}
  if !(matches!(self.binding(owner,4).map(|b|b.source),Some(Source::Uniform(v)) if (0.0..=1.0).contains(&v[0]))||matches!(self.binding(owner,4).map(|b|b.source),Some(Source::Fixed(_)|Source::Dynamic(_))))||!(matches!(self.binding(owner,8).map(|b|b.source),Some(Source::Uniform(v)) if (1.0..=3.0).contains(&v[0]))||matches!(self.binding(owner,8).map(|b|b.source),Some(Source::Fixed(_)|Source::Dynamic(_)))){return Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED");}
  let inactive_fuzz=matches!(self.binding(owner,27).map(|b|b.source),Some(Source::Uniform(v)) if v==[0.;4]);
  if !inactive_fuzz{for (id,value) in [(9,0.),(16,0.),(32,0.),(35,1.),(36,0.)]{if !matches!(self.binding(owner,id).map(|b|b.source),Some(Source::Uniform(v)) if v[0]==value){return Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED");}}}
  // Physical EDF requires scene calibration and layer execution; legacy emission is independent.
  if !matches!(self.binding(owner,30).map(|b|b.source),Some(Source::Uniform(v)) if v[0]==0.0){return Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED");}
  for id in 0..PROPERTY_COUNT{let b=self.binding(owner,id).ok_or_else(fail)?;
   if !target_spatial(id)&&matches!(b.source,Source::Fixed(_)|Source::Dynamic(_)){return Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED");}
  }Ok(true)
 }
 /// Compatibility projection only after canonical target admission.
 pub fn legacy_sources(&self,owner:usize)->Result<Option<[Source;6]>>{
  if !self.admit_ordinary_owner(owner)?{return Ok(None);}
  let mut lanes=[Source::Uniform([0.;4]);6];
  for (slot,id) in LEGACY_LANES.into_iter().enumerate(){let b=self.binding(owner,id).ok_or_else(fail)?;
   if matches!(b.source,Source::Context(_)){return Err(fail());}lanes[slot]=b.source;
  }Ok(Some(lanes))
 }
 /// Bounded production admission. Compare the exact packet-local map or
 /// program, not its authoring identity. Other roots cannot claim F/D.
 pub fn validate_projection(&self,maps:&[crate::compiled_material_packet::MaterialInstance],image_count:usize,execution:Option<&crate::material_execution::Execution>)->Result<()>{
  if self.owner_count()!=maps.len()||execution.is_some_and(|e|e.slots().len()!=maps.len())||self.image_count as usize!=image_count||self.program_count as usize!=execution.map_or(0,|e|e.spans().len()){return Err(fail());}
  for (owner,m) in maps.iter().enumerate(){let Some(lanes)=self.legacy_sources(owner)? else{continue;};
   for (slot,source) in lanes.into_iter().enumerate(){let map=m.slots[slot];let program=execution.map_or(NONE,|e|e.slots()[owner].programs[slot]);let ok=match source{Source::Uniform(_)=>map==MaterialMap::NONE&&program==NONE,Source::Fixed(v)=>v==map&&program==NONE,Source::Dynamic(v)=>v==program&&map==MaterialMap::NONE,Source::Context(_)=>false};if !ok{return Err(fail());}}
  }Ok(())
 }
 pub fn byte_count(&self)->usize{32+self.owners.len()*4+self.records.len()*16+self.uniforms.len()*16+self.fixed.len()*44}
 /// Little-endian, pointer-free staging ABI; resource payloads remain in the
 /// existing immutable packet; the full RAW107 target consumes these bytes.
 pub fn bytes(&self)->Vec<u8>{let mut out=Vec::with_capacity(self.byte_count());let mut put=|v:u32|out.extend(v.to_le_bytes());for v in [ABI,PROPERTY_COUNT as u32,self.owners.len() as u32,self.unique_count() as u32,self.uniforms.len() as u32,self.fixed.len() as u32,self.program_count,self.image_count]{put(v);}for &v in &self.owners{put(v);}for r in &self.records{for v in [r.semantic,r.kind,r.tag,r.index]{put(v);}}for v in &self.uniforms{for x in v{put(x.to_bits());}}for m in &self.fixed{for v in [m.image_index,m.repeat_mm.to_bits(),m.channel,m.factor.to_bits(),m.bias.to_bits(),m.cos_rotation.to_bits(),m.sin_rotation.to_bits(),m.offset_u.to_bits(),m.offset_v.to_bits(),m.address_mode,m.repeat_v_mm.to_bits()]{put(v);}}out}
}
#[cfg(test)]mod tests{use super::*;
 fn defaults()->Vec<Binding>{KINDS.iter().enumerate().map(|(i,&kind)|Binding{kind,source:if let Some(q)=context(i){Source::Context(q)}else{Source::Uniform(if i==NORMAL_TS{[0.,0.,1.,0.]}else if matches!(i,8|15|25|34){[1.,0.,0.,0.]}else{[0.;4]})}}).collect()}
 #[test] fn s236_context_resource_bank_zero_texture_and_ordinary_fence(){
  use crate::material_execution::{Instruction,Span,NONE};
  let mut row=defaults();row[1].source=Source::Dynamic(0);
  let table=IndexedPropertyTable::new(&[Some(row)],0,1).unwrap();
  let mut records=[Instruction{meta:[13,3,NONE,NONE,NONE,0,0,0],bits:[0;8]}];let spans=[Span{first:0,count:1}];
  assert!(table.validate_context_resource_bank(&[],&records,&spans,&[]).is_ok());
  assert!(table.validate_resource_bank(&[],&records,&spans,&[]).is_err());
  records[0].meta[6]=11;assert!(table.validate_context_resource_bank(&[],&records,&spans,&[]).is_err());
 }

 #[test]fn s173_physical_emission_cannot_fall_into_legacy_projection(){
  let a=defaults();let mut b=a.clone();b[30].source=Source::Uniform([1000.0,0.0,0.0,0.0]);let mut c=a.clone();c[LEGACY_EMISSION_COLOR].source=Source::Uniform([0.5,0.2,0.1,0.0]);
  let t=IndexedPropertyTable::new(&[Some(a),Some(b),Some(c)],0,0).unwrap();assert!(t.legacy_sources(0).is_ok());assert!(t.legacy_sources(1).is_err());assert!(t.legacy_sources(2).is_ok());
 }
 #[test]fn indexed_owners_dedup_and_absent(){let a=defaults();let mut b=a.clone();b[6].source=Source::Dynamic(0);let t=IndexedPropertyTable::new(&[Some(a.clone()),None,Some(a),Some(b)],0,1).unwrap();assert_eq!(t.unique_count(),2);assert_eq!(t.owner_count(),4);assert_eq!(t.binding(1,6),None);assert_eq!(t.binding(3,6).unwrap().source,Source::Dynamic(0));assert_eq!(t.bytes().len(),t.byte_count());}
 #[test]fn exact_projection_and_image_rebase(){
  use crate::compiled_material_packet::MaterialInstance;
  let mut row=defaults();let mut map=MaterialMap::NONE;map.image_index=0;map.repeat_mm=100.;map.repeat_v_mm=50.;row[1].source=Source::Fixed(map);
  let t=IndexedPropertyTable::new(&[Some(row),None],1,0).unwrap();let mut maps=[MaterialInstance{slots:[MaterialMap::NONE;6]};2];maps[0].slots[0]=map;
  assert!(t.validate_projection(&maps,1,None).is_ok());maps[0].slots[0].repeat_v_mm=60.;assert!(t.validate_projection(&maps,1,None).is_err());
  maps[0].slots[0]=map;maps[0].slots[0].image_index=1;
  let rebased=t.remap_images(&[1],2,0).unwrap();assert!(rebased.validate_projection(&maps,2,None).is_ok());assert!(t.validate_projection(&maps,2,None).is_err());assert!(t.remap_images(&[2],2,0).is_err());
 }
 #[test]fn legacy_projection_distinguishes_unbound_and_unsupported(){
  let mut row=defaults();row[6].source=Source::Dynamic(0);
  let mut extra=row.clone();extra[35].source=Source::Dynamic(0);
  let t=IndexedPropertyTable::new(&[Some(row),None,Some(extra)],0,1).unwrap();
  assert_eq!(t.legacy_sources(0).unwrap().unwrap()[2],Source::Dynamic(0));assert_eq!(t.legacy_sources(1).unwrap(),None);assert_eq!(t.admit_ordinary_owner(0),Ok(true));assert_eq!(t.admit_ordinary_owner(1),Ok(false));assert_eq!(t.admit_ordinary_owner(t.owner_count()),Err(fail()));
  assert_eq!(t.legacy_sources(2),Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED"));assert_eq!(t.admit_ordinary_owner(2),Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED"));assert!(t.legacy_sources(3).is_err());
 }
 #[test]fn context_target_admission_is_not_staging_admission(){
  let a=defaults();let mut b=a.clone();b[37].source=Source::Uniform([0.,0.,1.,0.]);
  let mut c=a.clone();c[39].source=Source::Uniform([1.,0.,0.,0.]);
  let mut d=c.clone();d[21].source=Source::Uniform([0.25,0.,0.,0.]);
  let mut e=c.clone();e[21].source=Source::Dynamic(0);
  let mut f=c.clone();let mut map=MaterialMap::NONE;map.image_index=0;map.repeat_mm=100.;map.repeat_v_mm=100.;f[21].source=Source::Fixed(map);
  let t=IndexedPropertyTable::new(&[Some(a),Some(b),Some(c),Some(d),Some(e),Some(f)],1,1).unwrap();
  assert!(t.legacy_sources(0).is_ok());assert!(t.legacy_sources(2).is_ok());
  for owner in [1,3,4,5]{assert_eq!(t.legacy_sources(owner),Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED"));}
 }
 #[test]fn opaque_world_tangents_are_independent_but_normals_remain_context(){
  let mut a=defaults();a[21].source=Source::Uniform([0.5,0.,0.,0.]);a[38].source=Source::Uniform([1.,0.,0.,0.]);a[40].source=Source::Uniform([0.,1.,0.,0.]);
  let mut b=a.clone();b[39].source=Source::Uniform([0.,0.,1.,0.]);
  let t=IndexedPropertyTable::new(&[Some(a),Some(b)],0,0).unwrap();
  assert!(t.legacy_sources(0).is_ok());assert_eq!(t.legacy_sources(1),Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED"));
 }
 #[test]fn coat_ior_target_bounds_and_spatial_roughness(){
  let mut a=defaults();a[COAT_ROUGHNESS].source=Source::Dynamic(0);a[COAT_IOR].source=Source::Uniform([0.5,0.,0.,0.]);
  let mut b=a.clone();b[21].source=Source::Uniform([0.5,0.,0.,0.]);
  let mut c=b.clone();c[COAT_IOR].source=Source::Uniform([1.6,0.,0.,0.]);
  let mut d=b.clone();d[21].source=Source::Dynamic(0);
  let t=IndexedPropertyTable::new(&[Some(a),Some(b),Some(c),Some(d)],0,1).unwrap();
  assert!(t.legacy_sources(0).is_ok());assert!(t.legacy_sources(2).is_ok());
  for owner in [1,3]{assert_eq!(t.legacy_sources(owner),Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED"));}
 }
 #[test]fn s160_specular_weight_spatial_and_uniform_domain(){
  let a=defaults();let mut b=a.clone();b[4].source=Source::Dynamic(0);
  let mut c=a.clone();let mut map=MaterialMap::NONE;map.image_index=0;map.repeat_mm=100.;map.repeat_v_mm=50.;c[4].source=Source::Fixed(map);
  let mut d=a.clone();d[4].source=Source::Uniform([1.5,0.,0.,0.]);
  let t=IndexedPropertyTable::new(&[Some(a),Some(b),Some(c),Some(d)],1,1).unwrap();
  for owner in 0..3{assert!(t.legacy_sources(owner).is_ok());}assert_eq!(t.legacy_sources(3),Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED"));assert_eq!(fixed_artifact_semantic(4),Some(crate::compiled_texture::Semantic::ScalarData));assert_eq!(program_kind(4),Some(1));
 }
 #[test]fn bad_type_rate_reference_rejected(){
  let a=defaults();
  // NormalTS permits Uniform neutral or Fixed, never Dynamic.
  let mut b=a.clone();b[NORMAL_TS].source=Source::Dynamic(0);assert!(IndexedPropertyTable::new(&[Some(b)],0,1).is_err());
  let mut b=a.clone();b[8].kind=2;assert!(IndexedPropertyTable::new(&[Some(b)],0,1).is_err());
  let mut b=a.clone();b[6].source=Source::Dynamic(1);assert!(IndexedPropertyTable::new(&[Some(b)],0,1).is_err());
  let mut b=a;b[37].source=Source::Context(1);assert!(IndexedPropertyTable::new(&[Some(b)],0,1).is_err());
 }
 #[test]fn specular_ior_dynamic_requires_exact_physical_terminal(){
  use crate::material_execution::{Execution,Instruction,Span,Slots};
  let mut row=defaults();row[8].source=Source::Dynamic(0);
  let table=IndexedPropertyTable::new(&[Some(row)],1,1).unwrap();
  assert_eq!(table.admit_ordinary_owner(0),Ok(true));
  assert_eq!(table.program_references(None).unwrap(),vec![(0,5)]);
  assert_eq!(table.binding(0,8).unwrap().source,Source::Dynamic(0));
  let sample=Instruction{meta:[1,1,NONE,NONE,NONE,0,0,0],bits:[100.0f32,100.0,1.0,0.0,0.0,0.0,0.0,0.0].map(f32::to_bits)};
  let mut terminal=Instruction{meta:[12,5,0,NONE,NONE,NONE,0,0],bits:[0;8]};
  terminal.bits[0]=1.25f32.to_bits();terminal.bits[1]=2.75f32.to_bits();
  let admit=|records:Vec<Instruction>|{let count=records.len() as u32;Execution::new_indexed(records,vec![Span{first:0,count}],vec![Slots::NONE],vec![0],&table)};
  assert!(admit(vec![sample,terminal]).is_ok());
  assert!(admit(vec![sample]).is_err()); // normalized scalar is not physical IOR
  let mut wrong=terminal;wrong.meta[1]=4;assert!(admit(vec![sample,wrong]).is_err()); // coat IOR is not specular IOR
  let mut wrong=terminal;wrong.bits[0]=0.99f32.to_bits();assert!(admit(vec![sample,wrong]).is_err());
  let mut wrong=terminal;wrong.bits[1]=3.01f32.to_bits();assert!(admit(vec![sample,wrong]).is_err());
 }
}
