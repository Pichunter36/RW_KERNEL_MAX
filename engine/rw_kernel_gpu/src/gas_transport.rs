//! Private demand-projected GAS bank. No renderer ABI admission is implied.
//! Word offsets, LE uint32/FP32, original mesh triangle order. No texture bake.
use crate::regional_material::{RegionalScenePlan,Domain,Semantic,MAX_ATTRIBUTE_BYTES};
use std::collections::{BTreeMap,BTreeSet};
use sha2::{Digest,Sha256};
pub const ABI:u32=0x47415301;
pub const MAX_BINDINGS:usize=65536;
pub const MAX_INDEX_WORDS:usize=2*1024*1024;
pub const MAX_ROWS:usize=20000;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct GasSelector{pub uid:String,pub domain:Domain,pub semantic:Semantic}
#[derive(Debug)]
pub struct GasBank{words:Vec<u32>,identity:String,identity_bytes:[u8;32]}
impl GasBank{
 pub fn words(&self)->&[u32]{&self.words}
 pub fn identity(&self)->&str{&self.identity}
 pub fn identity_bytes(&self)->[u8;32]{self.identity_bytes}
 pub fn bytes(&self)->Vec<u8>{self.words.iter().flat_map(|w|w.to_le_bytes()).collect()}
 /// Ordinals are the supplied per-owner selector order. One original index
 /// stream per demanded POINT mesh; one value range per selected instance
 /// attribute, shared by every owner demanding it. No unrelated payload.
 pub fn prepare(plan:&RegionalScenePlan,demands:&BTreeMap<u32,Vec<GasSelector>>)->Result<Option<Self>,String>{
  if demands.is_empty(){return Ok(None)}
  if plan.instances().len()>MAX_ROWS||plan.scene().meshes.len()>MAX_ROWS{return Err("GAS_BANK_ROW_BUDGET".into())}
  for (&owner,ds) in demands{if owner as usize>=plan.owners().len()||ds.is_empty()||ds.len()>MAX_BINDINGS{return Err("GAS_BANK_OWNER_DEMAND".into())}let mut seen=BTreeSet::new();for d in ds{if d.uid.is_empty()||d.uid.len()>256||d.uid.chars().any(char::is_control)||!seen.insert(&d.uid){return Err("GAS_BANK_SELECTOR".into())}}}
  let mut instances=Vec::new();let mut bindings=Vec::<[u32;8]>::new();let mut needed=BTreeSet::new();let mut owners_seen=BTreeSet::new();let mut values=Vec::<u32>::new();let mut copied=BTreeMap::<usize,u32>::new();
  let mut h=Sha256::new();h.update(b"RW_GAS_SCENE_DEMAND_BANK_2\0");
  fn text(h:&mut Sha256,s:&str){h.update((s.len() as u64).to_le_bytes());h.update(s.as_bytes());}
  fn optional(h:&mut Sha256,s:Option<&str>){match s{Some(v)=>{h.update([1u8]);text(h,v);},None=>h.update([0u8])}}
  let scene=plan.scene();text(&mut h,&scene.scene_id);h.update(scene.revision.to_le_bytes());
  h.update((plan.owners().len() as u64).to_le_bytes());for owner in plan.owners(){optional(&mut h,owner.as_deref());}
  h.update((scene.meshes.len() as u64).to_le_bytes());for (i,m) in scene.meshes.iter().enumerate(){text(&mut h,&m.id);text(&mut h,&plan.geometry_hashes()[i]);text(&mut h,&plan.context_hashes()[i]);}
  h.update((scene.instances.len() as u64).to_le_bytes());for instance in &scene.instances{text(&mut h,&instance.id);text(&mut h,&instance.mesh_id);optional(&mut h,instance.material_id.as_deref());for v in instance.transform{h.update(v.to_bits().to_le_bytes());}}
  h.update((plan.spans().len() as u64).to_le_bytes());for (span,slot) in plan.spans().iter().zip(plan.slots()){for v in [span.first_triangle,span.triangle_count,span.owner_index]{h.update(v.to_le_bytes());}optional(&mut h,slot.as_deref());}
  for (ii,row) in plan.instances().iter().enumerate(){
   let start=bindings.len();let owners=plan.spans()[row.first_span as usize..(row.first_span+row.span_count) as usize].iter().map(|s|s.owner_index).collect::<BTreeSet<_>>();
   let af=row.first_attribute as usize;let attrs=&plan.attributes()[af..af+row.attribute_count as usize];
   for owner in owners{let Some(ds)=demands.get(&owner)else{continue};owners_seen.insert(owner);
    for (ordinal,d) in ds.iter().enumerate(){
     if bindings.len()>=MAX_BINDINGS{return Err("GAS_BANK_BINDING_BUDGET".into())}
     let local=attrs.binary_search_by(|a|a.uid.as_str().cmp(&d.uid)).map_err(|_|"GAS_BANK_REQUIRED_ATTRIBUTE")?;let a=&attrs[local];
     if a.domain!=d.domain||a.semantic!=d.semantic{return Err("GAS_BANK_ATTRIBUTE_TYPE".into())}
     let domain=match a.domain{Domain::Point=>{needed.insert(row.mesh_index);0},Domain::Corner=>1};let (semantic,arity)=match a.semantic{Semantic::LinearRgba=>(0,4usize),Semantic::Mask=>(1,1)};
     let first=if let Some(&v)=copied.get(&(af+local)){v}else{
      let n=a.element_count as usize*arity;let begin=a.first_value as usize;
      if values.len().checked_add(n).filter(|v|*v<=MAX_ATTRIBUTE_BYTES/4).is_none(){return Err("GAS_BANK_VALUE_BUDGET".into())}
      let first=values.len() as u32;values.extend(plan.values()[begin..begin+n].iter().map(|v|v.to_bits()));copied.insert(af+local,first);first};
     bindings.push([owner,ordinal as u32,domain,semantic,first,a.element_count,0,0]);
     let wire=&plan.scene().instances[ii];h.update((ii as u64).to_le_bytes());h.update((wire.id.len() as u64).to_le_bytes());h.update(wire.id.as_bytes());h.update(plan.geometry_hashes()[row.mesh_index as usize].as_bytes());h.update(owner.to_le_bytes());h.update((ordinal as u64).to_le_bytes());h.update((d.uid.len() as u64).to_le_bytes());h.update(d.uid.as_bytes());h.update(a.revision.to_le_bytes());h.update(a.payload_sha256.as_bytes());
    }
   }
   instances.extend([row.mesh_index,row.primitive_count,start as u32,(bindings.len()-start) as u32]);
  }
  if owners_seen.len()!=demands.len(){return Err("GAS_BANK_UNUSED_OWNER".into())}
  let mut meshes=Vec::new();let mut indices=Vec::new();
  for (i,m) in plan.scene().meshes.iter().enumerate(){let first=indices.len();if needed.contains(&(i as u32)){if first.checked_add(m.indices.len()).filter(|v|*v<=MAX_INDEX_WORDS).is_none(){return Err("GAS_BANK_INDEX_BUDGET".into())}indices.extend_from_slice(&m.indices);}
   meshes.extend([first as u32,(indices.len()-first) as u32,u32::try_from(m.positions.len()/3).map_err(|_|"GAS_BANK_POINT_BUDGET")?,0]);
  }
  let mut words=vec![ABI,plan.instances().len() as u32,plan.scene().meshes.len() as u32,bindings.len() as u32,indices.len() as u32,values.len() as u32,0,0];words.extend(instances);words.extend(meshes);words.extend(bindings.into_iter().flatten());words.extend(indices);words.extend(values);
  for w in &words{h.update(w.to_le_bytes());}let digest=h.finalize();Ok(Some(Self{words,identity:format!("{:x}",digest),identity_bytes:digest.into()}))
 }
}
