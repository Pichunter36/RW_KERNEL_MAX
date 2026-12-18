//! D27 native sparse semantic transport. The Bundle owns no defaults; Surface
//! resolution is a separate consumer policy. Spatial sources borrow a sealed IR
//! plan: a digest alone never authorizes a resource or an executable program.
use crate::{contracts::Diagnostic,material_ir::{self,Constant,ExecutionClass,ExecutionPlan,PlanValue,RootRoute},surface_profile::{self,Descriptor,Kind,UniformValue,PROPERTIES}};
use rw_texture_engine::PortType;
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},sync::OnceLock};
type Result<T> = std::result::Result<T,Diagnostic>;
pub const CONTRACT:&str="rw.smartBundle/1";
pub const MAX_ENTRIES:usize=256;
fn err(code:&str,key:&str,msg:&str)->Diagnostic{crate::diagnostic(code,key,msg)}
fn hash(v:&Value)->String{let mut h=Sha256::new();h.update(b"rw.smartBundle/1\0");h.update(v.to_string().as_bytes());format!("{:x}",h.finalize())}
// Auxiliary semantics are independent of OpenPBR and do not enter its closure.
// This small native registry is extendable by registered descriptors, not strings
// inferred from the shape of an incoming value. Custom registration is pending.
const AUX:[Descriptor;6]=[
 Descriptor{id:"rw.generator.mask/1",group:"Auxiliary",kind:Kind::Unit,quantity:"mask",unit:"1",frame:None,rate:"U",reference:false},
 Descriptor{id:"rw.generator.color/1",group:"Auxiliary",kind:Kind::HdrRgb,quantity:"color",unit:"linear-srgb",frame:None,rate:"U",reference:false},
 Descriptor{id:"rw.generator.normalTS/1",group:"Auxiliary",kind:Kind::Direction,quantity:"normal",unit:"1",frame:Some("tangent-space"),rate:"U",reference:false},
 Descriptor{id:"rw.generator.data/1",group:"Auxiliary",kind:Kind::Unit,quantity:"data",unit:"1",frame:None,rate:"U",reference:false},
 Descriptor{id:"rw.generator.ao/1",group:"Auxiliary",kind:Kind::Unit,quantity:"ambientOcclusion",unit:"1",frame:None,rate:"U",reference:false},
 Descriptor{id:"rw.generator.emissionColor/1",group:"Auxiliary",kind:Kind::HdrRgb,quantity:"emissionColor",unit:"linear-srgb",frame:None,rate:"U",reference:false},
];
/// A role-qualified auxiliary keeps multiple outputs of the same kind distinct.
/// The role is an immutable recipe output ID, never its position or label.
pub fn auxiliary_role(key:&str)->Option<(&str,&str)>{let (base,role)=key.split_once(':')?;if !AUX.iter().any(|d|d.id==base)||role.len()>64||!role.as_bytes().first().is_some_and(|c|c.is_ascii_alphabetic())||!role.bytes().all(|c|c.is_ascii_alphanumeric()||b"_.-".contains(&c)){return None;}Some((base,role))}
pub fn descriptor(key:&str)->Option<&'static Descriptor>{let base=auxiliary_role(key).map(|(base,_)|base).unwrap_or(key);surface_profile::descriptor(key).or_else(||AUX.iter().find(|d|d.id==base))}
fn known(key:&str)->Result<&'static Descriptor>{descriptor(key).ok_or_else(||err("SMART_SEMANTIC_UNKNOWN",key,"No registered semantic descriptor"))}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
pub enum Rate{U,F,D}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
pub enum RatePolicy{Surface,Medium,Structural,Direction}
pub fn rate_policy(key:&str)->RatePolicy{let key=auxiliary_role(key).map(|(base,_)|base).unwrap_or(key);match key{
 "geometry_thin_walled"=>RatePolicy::Structural,
 "specular_ior"|"transmission_color"|"transmission_depth"|"transmission_scatter"|"transmission_scatter_anisotropy"|"transmission_dispersion_scale"|"transmission_dispersion_abbe_number"|"subsurface_color"|"subsurface_radius"|"subsurface_radius_scale"|"subsurface_scatter_anisotropy"=>RatePolicy::Medium,
 "geometry_normal"|"geometry_tangent"|"geometry_coat_normal"|"geometry_coat_tangent"|"rw.generator.normalTS/1"=>RatePolicy::Direction,
 _=>RatePolicy::Surface}}
/// Type of the existing normalized graph carrier, distinct from the physical
/// Uniform domain. Specular Weight admits an explicit [0,1] subset; no generic
/// conversion of IOR, lengths, signed quantities or world directions.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SampledKind{Scalar,Color,Mask,NormalTs}
pub fn sampled_kind(key:&str)->Option<SampledKind>{let d=descriptor(key)?;Some(match d.kind{
 Kind::Unit if d.id=="rw.generator.mask/1"=>SampledKind::Mask,
 Kind::Unit=>SampledKind::Scalar,
 Kind::Nonnegative if d.id=="specular_weight"=>SampledKind::Scalar,
 Kind::ReflectanceRgb|Kind::HdrRgb=>SampledKind::Color,
 Kind::Direction if d.id=="rw.generator.normalTS/1"=>SampledKind::NormalTs,
 _=>return None})}
/// Authoring and preparation capability only. Not a target-admission receipt.
pub fn sampled_capability(key:&str)->Value{
 let kind=sampled_kind(key);let policy=rate_policy(key);
 let (port,domain)=match kind{Some(SampledKind::Scalar)=>(Some("V.scalar"),Some("0..1")),Some(SampledKind::Color)=>(Some("V.color3"),Some("linear RGB 0..1")),Some(SampledKind::Mask)=>(Some("V.mask"),Some("0..1")),Some(SampledKind::NormalTs)=>(Some("V.normalTS"),Some("unit tangent-space normal")),None=>(None,None)};
 let (rates,reason)=match (policy,kind){(RatePolicy::Medium,_) => (vec!["U"],Some("HOMOGENEOUS_MEDIUM")),(RatePolicy::Structural,_) => (vec!["U"],Some("STRUCTURAL_UNIFORM")),(RatePolicy::Direction,Some(SampledKind::NormalTs))=>(vec!["U","F"],Some("DIRECT_OR_COMMON_LATTICE_NORMAL")),(RatePolicy::Direction,_)=>(vec!["U"],Some("WORLD_DIRECTION_OR_CONTEXT")),(_,None)=>(vec!["U"],Some("TYPED_SPATIAL_CARRIER_PENDING")),(_,Some(_))=>(vec!["U","F","D"],None)};
 let mut receipt=json!({"sampledSocket":port,"sampledDomain":domain,"preparationRates":rates,"restriction":reason,"targetAdmission":"SEPARATE"});
 // Native CPU preparation candidate only: never change graph socket/rate admission.
 if let Some(field)=rw_material_contracts::physical_field::PhysicalField::from_semantic(key){
  receipt["physicalFixedCandidate"]=json!({"format":if field.is_rgb(){"RGBA32_FLOAT"}else{"R32_FLOAT"},"unit":field.unit(),"scope":"NATIVE_EXPLICIT_RANGE_ONLY","targetAdmission":"UNQUALIFIED"});
 }
 receipt
}
/// Route an existing property without a conversion or a changed execution
/// rate. Require the same physical descriptor and compatible rate policy;
/// properties with no sampled kind on either side are both Uniform-only.
/// the group and semantic ID may differ (e.g. coat/specular roughness).
/// A route is explicit, never inferred from identical storage or port type.
pub fn route_compatible(from:&str,to:&str)->bool{
 let (Some(a),Some(b))=(descriptor(from),descriptor(to)) else{return false;};
 // Auxiliary role aliasing is explicit and preserves the registered base
 // semantic. Identical storage is not permission to change quantity/frame.
 if a.group=="Auxiliary"||b.group=="Auxiliary"{return a.group=="Auxiliary"&&b.group=="Auxiliary"&&a.id==b.id;}
 a.kind==b.kind&&a.quantity==b.quantity&&a.unit==b.unit&&a.frame==b.frame&&sampled_kind(from)==sampled_kind(to)&&(rate_policy(from)==rate_policy(to)||sampled_kind(from).is_none())
}
pub fn validate_routes(routes:&BTreeMap<String,String>)->Result<()>{
 if routes.len()>MAX_ENTRIES{return Err(err("SMART_BUNDLE_BUDGET","route","Route count exceeded"));}
 for (to,from) in routes{if !route_compatible(from,to){return Err(err("SMART_ROUTE_INCOMPATIBLE",to,"Exact registered quantity, domain, frame and rate policy required"));}}Ok(())
}
fn check_rate(key:&str,rate:Rate)->Result<()>{if rate!=Rate::U&&matches!(rate_policy(key),RatePolicy::Medium|RatePolicy::Structural){return Err(err("SMART_RATE_UNSUPPORTED",key,"Structural/homogeneous medium value requires Uniform"))}Ok(())}
// Exact pinned NodeDef defaults, with only declared cm -> mm conversion.
fn defaults()->&'static BTreeMap<String,Value>{static D:OnceLock<BTreeMap<String,Value>>=OnceLock::new();D.get_or_init(||serde_json::from_str(include_str!("../resources/pbr_defaults_1_1_2.json")).expect("pinned defaults"))}
fn raw(d:&Descriptor,v:UniformValue)->Value{match v{UniformValue::Number(n)=>json!(n),UniformValue::Rgb(c)=>json!(c),UniformValue::Bool(b)=>json!(b),UniformValue::WorldDirection(n)=>json!({"frame":d.frame,"value":n})}}
#[derive(Clone,Debug)]
enum Source<'a>{Uniform(UniformValue,Option<String>),Ir{plan:&'a ExecutionPlan,root:String,rate:Rate},PhysicalIr{plan:&'a ExecutionPlan,root:String,rate:Rate,range:crate::contracts::physical_field::PhysicalRange},Context(&'static str)}
#[derive(Clone,Debug)]
pub struct Entry<'a>{key:String,source:Source<'a>}
impl<'a> Entry<'a>{
 pub fn constant(key:&str,value:&Value)->Result<Self>{let d=known(key)?;Ok(Self{key:key.into(),source:Source::Uniform(surface_profile::parse(d,value)?,None)})}
 /// Explicit semantic Map. The existing IR has normalized scalar/color and
 /// tangent-normal types only: no generic float -> physical length or IOR.
 /// This operation is intentionally not an automatic connection conversion.
 pub fn map_ir(key:&str,plan:&'a ExecutionPlan,root:&str)->Result<Self>{
  known(key)?;let kind=sampled_kind(key);let node=plan.roots().get(root).and_then(|i|plan.nodes().get(*i)).ok_or_else(||err("SMART_SOURCE_MISSING",key,"Missing sealed IR root"))?;
  if let PlanValue::Constant(c)=node.value(){let value=match (*c,kind){
   (Constant::Float(n),Some(SampledKind::Scalar))=>json!(n),
   (Constant::Mask(n),Some(SampledKind::Mask))=>json!(n),
   (Constant::Color(c),Some(SampledKind::Color))=>json!(c),
   (Constant::Normal(n),Some(SampledKind::NormalTs))=>json!({"frame":"tangent-space","value":n}),
   _=>return Err(err("SMART_TYPE_MISMATCH",key,"IR constant cannot represent requested quantity/frame"))};let mut entry=Self::constant(key,&value)?;if let Source::Uniform(_,origin)=&mut entry.source{*origin=Some(node.identity().to_owned());}return Ok(entry)
  }
  let PlanValue::Typed(ty)=node.value() else{return Err(err("SMART_TYPE_MISMATCH",key,"Bundle is not a scalar property"))};
  if !matches!((*ty,kind),(PortType::FieldFloat,Some(SampledKind::Scalar))|(PortType::FieldMask,Some(SampledKind::Mask))|(PortType::FieldColor3,Some(SampledKind::Color))|(PortType::FieldNormalTS,Some(SampledKind::NormalTs))){return Err(err("SMART_TYPE_MISMATCH",key,"IR type/quantity/frame mismatch"))}
  let rate=match node.class(){ExecutionClass::Field=>Rate::F,ExecutionClass::Dynamic=>match material_ir::root_route(plan,root)?{RootRoute::DirectNormal|RootRoute::FixedLattice=>Rate::F,RootRoute::Dynamic=>Rate::D,RootRoute::Uniform=>return Err(err("SMART_RATE_UNSUPPORTED",key,"Inconsistent plan class"))},ExecutionClass::Uniform=>return Err(err("SMART_RATE_UNSUPPORTED",key,"Expected sealed value"))};
  check_rate(key,rate)?;Ok(Self{key:key.into(),source:Source::Ir{plan,root:root.into(),rate}})
 }
 /// A constant folded by the ordinary IR can outlive that disposable plan.
 /// Preserve its exact expression identity; never detach a spatial source.
 pub fn folded_uniform(key:&str,plan:&'a ExecutionPlan,root:&str)->Result<Entry<'static>>{
  let e=Self::map_ir(key,plan,root)?;
  match e.source{Source::Uniform(value,origin)=>Ok(Entry{key:e.key,source:Source::Uniform(value,origin)}),_=>Err(err("SMART_RATE_UNSUPPORTED",key,"Target requires a folded Uniform source"))}
 }
 /// Explicit authored range on a proved normalized Uniform IR root. Spatial
 /// sources cannot enter the Uniform profile or normalized indexed packet.
 pub fn folded_physical_range(range:crate::contracts::physical_field::PhysicalRange,plan:&ExecutionPlan,root:&str)->Result<Entry<'static>>{
  let field=range.field();let key=field.semantic();let node=plan.roots().get(root).and_then(|i|plan.nodes().get(*i)).ok_or_else(||err("SMART_SOURCE_MISSING",key,"Missing sealed IR root"))?;
  let t=match node.value(){PlanValue::Constant(Constant::Float(v)) if !field.is_rgb()=>[f64::from(*v),0.,0.],PlanValue::Constant(Constant::Color(v)) if field.is_rgb()=>v.map(f64::from),_=>return Err(err("SMART_PHYSICAL_SPATIAL_TARGET_PENDING",key,"Physical spatial production transport is not admitted"))};
  let (a,b)=range.endpoints();let n=if field.is_rgb(){3}else{1};let mut out=[0.0;3];
  for i in 0..n{if !(0.0..=1.0).contains(&t[i]){return Err(err("SMART_PHYSICAL_RANGE",key,"Expected normalized source"));}out[i]=if t[i]==0.0{a[i]}else if t[i]==1.0{b[i]}else{(1.0-t[i])*a[i]+t[i]*b[i]};if !field.valid_number(out[i]){return Err(err("SMART_PHYSICAL_RANGE",key,"Invalid physical result"));}}
  let mut entry=Entry::constant(key,&if field.is_rgb(){json!(out)}else{json!(out[0])})?;
  if let Source::Uniform(_,origin)=&mut entry.source{*origin=Some(hash(&json!(["rw.physicalRange.uniform/1",key,a,b,node.identity()])));}
  Ok(entry)
 }
 /// Preserve the explicit physical mapping on a sealed sampled root. A direct
 /// Sample(F) is a physical Fixed candidate even when its normalized route is
 /// Dynamic (direct sampled leaf). Post-sample arithmetic remains Dynamic.
 /// This is target-neutral and never reinterprets a normalized indexed map.
 pub fn map_physical_range(range:crate::contracts::physical_field::PhysicalRange,plan:&'a ExecutionPlan,root:&str)->Result<Self>{
  let field=range.field();let key=field.semantic();known(key)?;
  let node=plan.roots().get(root).and_then(|i|plan.nodes().get(*i)).ok_or_else(||err("SMART_SOURCE_MISSING",key,"Missing sealed IR root"))?;
  if material_ir::root_route(plan,root)?==RootRoute::Uniform{return Self::folded_physical_range(range,plan,root);}
  let expected=if field.is_rgb(){PortType::FieldColor3}else{PortType::FieldFloat};
  if !matches!(node.value(),PlanValue::Typed(ty) if *ty==expected){return Err(err("SMART_TYPE_MISMATCH",key,"Physical range requires matching normalized scalar/RGB sample"));}
  let rate=if node.sampling().is_some()&&node.inputs().len()==1{Rate::F}else{Rate::D};
  // Explicit physical Specular IOR is surface-only; optical admission remains Uniform-only.
  if key!="specular_ior"{check_rate(key,rate)?;}
  Ok(Self{key:key.into(),source:Source::PhysicalIr{plan,root:root.into(),rate,range}})
 }
 /// A physical binding is deliberately separate from ir_root(): an ordinary
 /// normalized consumer cannot accidentally strip its dimensional mapping.
 pub fn physical_root(&self)->Option<(&'a ExecutionPlan,&str,crate::contracts::physical_field::PhysicalRange)>{match &self.source{Source::PhysicalIr{plan,root,range,..}=>Some((*plan,root.as_str(),*range)),_=>None}}
 /// Retain the sealed IR root or exact Uniform value. Re-admit the target
 /// descriptor; neither a default nor a new evaluator is introduced.
 pub fn routed(&self,to:&str)->Result<Self>{
  if !route_compatible(self.key(),to){return Err(err("SMART_ROUTE_INCOMPATIBLE",to,"Incompatible semantic route"));}
  if matches!(&self.source,Source::Context(_)){return Err(err("SMART_ROUTE_CONTEXT",to,"Implicit receiver context is not an exported value"));}
  if self.key()==to{return Ok(self.clone());}
  let source=match &self.source{
   Source::Uniform(v,origin)=>Source::Uniform(surface_profile::parse(known(to)?,&raw(known(to)?,*v))?,origin.clone()),
   Source::Ir{plan,root,..}=>return Self::map_ir(to,*plan,root),
   Source::PhysicalIr{plan,root,range,..}=>{
    let target=crate::contracts::physical_field::PhysicalField::from_semantic(to).ok_or_else(||err("SMART_ROUTE_INCOMPATIBLE",to,"No explicit physical spatial carrier"))?;
    let (a,b)=range.endpoints();let r=crate::contracts::physical_field::PhysicalRange::new(target,a,b).ok_or_else(||err("SMART_PHYSICAL_RANGE",to,"Invalid routed range"))?;
    return Self::map_physical_range(r,*plan,root)
   },
   Source::Context(_)=>return Err(err("SMART_ROUTE_CONTEXT",to,"Implicit receiver context is not an exported value")),
  };Ok(Self{key:to.to_owned(),source})
 }
 pub fn key(&self)->&str{&self.key}
 pub fn rate(&self)->Rate{match &self.source{Source::Uniform(..)=>Rate::U,Source::Ir{rate,..}|Source::PhysicalIr{rate,..}=>*rate,Source::Context(_)=>Rate::D}}
 pub fn uniform(&self)->Option<UniformValue>{match &self.source{Source::Uniform(v,_)=>Some(*v),_=>None}}
 pub fn context_query(&self)->Option<&'static str>{match &self.source{Source::Context(query)=>Some(*query),_=>None}}
 pub fn ir_root(&self)->Option<(&'a ExecutionPlan,&str)>{match &self.source{Source::Ir{plan,root,..}=>Some((*plan,root.as_str())),_=>None}}
 pub fn receipt(&self)->Value{let d=descriptor(&self.key).expect("sealed descriptor");let source=match &self.source{Source::Uniform(v,origin)=>json!({"kind":"constant","value":raw(d,*v),"irIdentity":origin}),Source::Ir{plan,root,..}=>json!({"kind":"ir","identity":plan.nodes()[plan.roots()[root]].identity()}),Source::PhysicalIr{plan,root,range,..}=>{let (a,b)=range.endpoints();let input=plan.nodes()[plan.roots()[root]].identity();json!({"kind":"ir","identity":hash(&json!(["rw.physicalRange.spatial/1",self.key,a,b,input])),"normalizedRootIdentity":input,"physicalRange":{"semantic":self.key,"unit":range.field().unit(),"start":a,"end":b},"targetAdmission":"UNQUALIFIED"})},Source::Context(q)=>json!({"kind":"shadingContext","query":q})};json!({"semantic":self.key,"kind":d.kind,"quantity":d.quantity,"unit":d.unit,"frame":d.frame,"rate":self.rate(),"source":source})}
 fn same(&self,other:&Self)->bool{self.receipt()==other.receipt()}
 /// Per-semantic native Uniform kernel shared by full Bundle and selective
 /// Host execution. Retain the original f64 domain and qualified rules.
 pub fn blend_uniform(&self,other:&Self,w:f64)->Result<Self>{
  let key=self.key();if key!=other.key(){return Err(err("SMART_TYPE_MISMATCH",key,"Blend requires identical semantic"));}
  if !w.is_finite()||!(0.0..=1.0).contains(&w){return Err(err("SMART_BLEND_INVALID","mask","Expected unit weight"));}
  // A proved endpoint selects an already admitted semantic, not interpolation.
  if w==0.0{return Ok(self.clone());}if w==1.0{return Ok(other.clone());}
  let a=self;let b=other;
  if a.same(b)||a.uniform().is_some()&&a.uniform()==b.uniform(){return Ok(a.clone());}
   let d=known(key)?;let mix=|a:f64,b:f64|a*(1.0-w)+b*w;let value=match (a.uniform(),b.uniform(),d.kind){
    (Some(UniformValue::Number(a)),Some(UniformValue::Number(b)),Kind::Unit|Kind::Signed)=>json!(mix(a,b)),
    (Some(UniformValue::Number(a)),Some(UniformValue::Number(b)),Kind::Nonnegative) if d.unit=="mm"||d.unit=="um"||d.unit=="cd/m2"||key=="specular_weight"=>json!(mix(a,b)),
    (Some(UniformValue::Rgb(a)),Some(UniformValue::Rgb(b)),Kind::ReflectanceRgb|Kind::HdrRgb|Kind::NonnegativeRgb)=>json!(std::array::from_fn::<_,3,_>(|i|mix(a[i],b[i]))),
    (Some(UniformValue::WorldDirection(a)),Some(UniformValue::WorldDirection(b)),Kind::Direction)=>{let v=std::array::from_fn::<_,3,_>(|i|mix(a[i],b[i]));let norm=v.iter().map(|x|x*x).sum::<f64>().sqrt();if norm<=1e-12||!norm.is_finite(){return Err(err("SMART_BLEND_DEGENERATE",key,"Direction blend has no unit direction"))}json!({"frame":d.frame,"value":v.map(|x|x/norm)})},
    _=>return Err(err("SMART_BLEND_UNQUALIFIED",key,"Explicit qualified operator required"))};Self::constant(key,&value)
 }
 fn default(key:&str)->Result<Self>{let d=known(key)?;let v=defaults().get(key).ok_or_else(||err("SMART_DEFAULT_MISSING",key,"Receiver default missing"))?;if d.kind==Kind::Direction{let query=match v["context"].as_str(){Some("Nworld")=>"Nworld",Some("Tworld")=>"Tworld",_=>return Err(err("SMART_DEFAULT_INVALID",key,"Unknown context query"))};Ok(Self{key:key.into(),source:Source::Context(query)})}else{Self::constant(key,v)}}
}
#[derive(Clone,Debug,Default)]
pub struct Bundle<'a>{entries:BTreeMap<String,Entry<'a>>}
impl<'a> Bundle<'a>{
 pub fn new(entries:impl IntoIterator<Item=Entry<'a>>)->Result<Self>{let mut out=Self::default();for e in entries{if out.entries.len()>=MAX_ENTRIES{return Err(err("SMART_BUNDLE_BUDGET",e.key(),"Entry budget exceeded"))}let key=e.key.clone();if out.entries.insert(key.clone(),e).is_some(){return Err(err("SMART_BUNDLE_CONFLICT",&key,"Duplicate semantic key"))}}Ok(out)}
 pub fn constants(values:&BTreeMap<String,Value>)->Result<Self>{if values.len()>MAX_ENTRIES{return Err(err("SMART_BUNDLE_BUDGET","bundle","Entry budget exceeded"))}Self::new(values.iter().map(|(k,v)|Entry::constant(k,v)).collect::<Result<Vec<_>>>()?)}
 /// Export only actual constants. A spatial or context entry is never silently
 /// coerced to JSON: callers must retain its sealed source instead.
 pub fn uniform_values(&self)->Result<BTreeMap<String,Value>>{
  self.entries.iter().map(|(k,e)|e.uniform().map(|v|(k.clone(),raw(descriptor(k).expect("sealed descriptor"),v))).ok_or_else(||err("SMART_RATE_UNSUPPORTED",k,"Expected Uniform export"))).collect()
 }
 pub fn get(&self,key:&str)->Option<&Entry<'a>>{self.entries.get(key)}
 pub fn keys(&self)->impl Iterator<Item=&str>{self.entries.keys().map(String::as_str)}
 pub fn len(&self)->usize{self.entries.len()}
 pub fn is_empty(&self)->bool{self.entries.is_empty()}
 pub fn identity(&self)->String{hash(&json!([CONTRACT,self.entries.values().map(Entry::receipt).collect::<Vec<_>>()] ))}
 pub fn receipt(&self)->Value{json!({"schema":CONTRACT,"identity":self.identity(),"entries":self.entries.values().map(Entry::receipt).collect::<Vec<_>>()})}
 /// Select/alias canonical entries. An absent source leaves the destination
 /// absent, including explicit-zero vs missing. A source may be reused.
 pub fn route(&self,routes:&BTreeMap<String,String>)->Result<Self>{
  validate_routes(routes)?;let mut selected=Vec::new();for (to,from) in routes{if let Some(e)=self.get(from){selected.push(e.routed(to)?);}}Self::new(selected)
 }
 pub fn combine(&self,other:&Self)->Result<Self>{Self::new(self.entries.values().chain(other.entries.values()).cloned())}
 pub fn override_values(&self,other:&Self)->Result<Self>{let mut out=self.entries.clone();out.extend(other.entries.clone());Self::new(out.into_values())}
 pub fn filter(&self,keys:&BTreeSet<String>,allow:bool)->Result<Self>{if keys.len()>MAX_ENTRIES{return Err(err("SMART_BUNDLE_BUDGET","filter","Selection budget exceeded"));}for k in keys{known(k)?;}Self::new(self.entries.iter().filter(|(k,_)|keys.contains(*k)==allow).map(|(_,v)|v.clone()))}
 /// A selected absent outlet is retained with a stable semantic key; no zero.
 pub fn split(&self,keys:&BTreeSet<String>)->Result<(BTreeMap<String,Option<Entry<'a>>>,Self)>{if keys.len()>MAX_ENTRIES{return Err(err("SMART_BUNDLE_BUDGET","split","Selection budget exceeded"));}let mut selected=BTreeMap::new();for k in keys{known(k)?;selected.insert(k.clone(),self.get(k).cloned());}Ok((selected,self.filter(keys,false)?))}
 /// Partial union Blend. Qualified Uniform arithmetic only; shared spatial
 /// arithmetic must be expressed in the common IR and is not lowered here.
 pub fn blend(&self,other:&Self,w:f64)->Result<(Self,BTreeSet<String>)>{
  if !w.is_finite()||!(0.0..=1.0).contains(&w){return Err(err("SMART_BLEND_INVALID","mask","Expected unit weight"))}
  let keys=self.entries.keys().chain(other.entries.keys()).collect::<BTreeSet<_>>();let mut entries=Vec::new();let mut one_sided=BTreeSet::new();
  for key in keys{let a=self.get(key);let b=other.get(key);let e=match (a,b){(Some(a),Some(b))=>a.blend_uniform(b,w)?,
    (Some(a),None)|(None,Some(a))=>{one_sided.insert((*key).clone());a.clone()},_=>unreachable!()};entries.push(e);}
  Ok((Self::new(entries)?,one_sided))
 }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Deserialize,Serialize)]
#[serde(rename_all="UPPERCASE")]
pub enum Mode{#[default]Auto,On,Off}
const GROUPS:[(&str,&str);6]=[("Transmission","transmission_weight"),("Subsurface","subsurface_weight"),("Coat","coat_weight"),("Fuzz","fuzz_weight"),("Emission","emission_luminance"),("Thin Film","thin_film_weight")];
fn gate(group:&str)->Option<&'static str>{GROUPS.iter().find(|(g,_)|*g==group).map(|(_,k)|*k)}
#[derive(Clone,Debug)]
pub enum Candidate<'a>{Present(Entry<'a>),Absent,Invalid(String)}
impl Candidate<'_>{
 /// A valid absent outlet is a retained connection, not an active authority.
 pub fn is_active(&self)->bool{!matches!(self,Self::Absent)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="SCREAMING_SNAKE_CASE")]
pub enum Provenance{Direct,Override,Bundle,Local,Default,ContextDefault,ForcedOff,Masked}
#[derive(Clone,Debug,Default)]
pub struct SurfaceInputs<'a>{pub bundle:Bundle<'a>,pub local:Bundle<'a>,pub direct:BTreeMap<String,Candidate<'a>>,pub overrides:BTreeSet<String>,pub modes:BTreeMap<String,Mode>}
/// Canonical group policy (coat directions belong to Coat, not Geometry).
pub fn surface_group(d:&Descriptor)->&'static str{if matches!(d.id,"geometry_coat_normal"|"geometry_coat_tangent"){"Coat"}else{d.group}}
/// Per-property activation is an explicit authoring policy in the existing
/// groupModes dictionary (property:<semantic>). Standard compatibility
/// controls remain continuously available; Coat Weight uses its group gate.
pub fn property_activation_supported(key:&str)->bool{surface_profile::descriptor(key).is_some()&&!matches!(key,"base_color"|"base_metalness"|"specular_roughness"|"specular_ior"|"coat_weight")}
pub fn property_mode_key(key:&str)->String{format!("property:{key}")}
impl SurfaceInputs<'_>{
 pub fn property_mode(&self,key:&str)->Option<Mode>{self.modes.get(&property_mode_key(key)).copied()}
 pub fn direct_active(&self,key:&str)->bool{self.direct.get(key).is_some_and(Candidate::is_active)}
 /// Group availability follows selected authored values, not the mere
 /// existence of an absent outlet. Invalid active candidates still count.
 fn group_authored(&self,d:&Descriptor)->bool{
  self.property_mode(d.id)==Some(Mode::On)||self.property_mode(d.id)!=Some(Mode::Off)&&(
   self.overrides.contains(d.id)||self.local.get(d.id).is_some()&&self.property_mode(d.id)!=Some(Mode::Auto)||self.bundle.get(d.id).is_some()||self.direct_active(d.id))
 }

 /// Presence-only selection. The caller must not evaluate a candidate merely
 /// to discover its membership; a selected invalid source is still fatal.
 pub fn selection(&self,d:&Descriptor,bundle_present:bool,direct_present:bool)->Provenance{
  let group=surface_group(d);let k=d.id;
  if self.modes.get(group)==Some(&Mode::Off)||self.property_mode(k)==Some(Mode::Off){if gate(group)==Some(k){Provenance::ForcedOff}else{Provenance::Masked}}
  else if direct_present{Provenance::Direct}
  else if self.overrides.contains(k){Provenance::Override}
  else if bundle_present{Provenance::Bundle}
  else if self.local.get(k).is_some()&&self.property_mode(k)!=Some(Mode::Auto){Provenance::Local}
  else if d.kind==Kind::Direction{Provenance::ContextDefault}else{Provenance::Default}
 }
}
#[derive(Clone,Debug)]
pub struct ResolvedSurface<'a>{effective:Bundle<'a>,properties:Bundle<'a>,provenance:BTreeMap<String,Provenance>,groups:BTreeMap<String,Value>,unused:Vec<String>}
impl<'a> ResolvedSurface<'a>{
 pub fn effective(&self)->&Bundle<'a>{&self.effective}
 pub fn properties(&self)->&Bundle<'a>{&self.properties}
 pub fn provenance(&self,key:&str)->Option<Provenance>{self.provenance.get(key).copied()}
 pub fn receipt(&self)->Value{let rows=self.effective.entries.values().map(|e|{let mut r=e.receipt();r["provenance"]=json!(self.provenance[e.key()]);r}).collect::<Vec<_>>();json!({"schema":"rw.smartSurface.receipt/1","effectiveIdentity":self.effective.identity(),"properties":self.properties.receipt(),"effective":rows,"groups":self.groups,"unused":self.unused})}
 /// Inspector-only projection of independent readback results. A failed
 /// selected source is not an absent source; never expose fallback values or
 /// an effective/export identity for an incomplete receipt. This does not
 /// grant an execution plan for the unresolved properties.
 pub fn partial_receipt(&self,unread:&BTreeMap<String,Provenance>)->Result<Value>{
  if unread.is_empty(){return Ok(self.receipt());}
  for (key,origin) in unread{
   if surface_profile::descriptor(key).is_none()||!matches!(origin,Provenance::Direct|Provenance::Bundle)||matches!(self.provenance(key),Some(Provenance::Masked|Provenance::ForcedOff)){
    return Err(err("SMART_READBACK_CONFLICT",key,"Expected unresolved selected canonical source"));
   }
  }
  let mut receipt=self.receipt();receipt.as_object_mut().expect("sealed receipt").remove("effectiveIdentity");
  let properties=receipt["properties"].as_object_mut().expect("sealed sparse receipt");properties.remove("identity");properties.get_mut("entries").and_then(Value::as_array_mut).expect("sealed entries").retain(|row|!row["semantic"].as_str().is_some_and(|k|unread.contains_key(k)));
  for row in receipt["effective"].as_array_mut().expect("sealed rows"){
   let origin=row["semantic"].as_str().and_then(|k|unread.get(k)).copied();
   if let Some(origin)=origin{row["source"]=json!({"kind":"graphValueUnavailable"});row["provenance"]=json!(origin);row["rate"]=Value::Null;row["executionRoute"]=Value::Null;}
  }
  for (group,row) in receipt["groups"].as_object_mut().expect("sealed groups"){
   if unread.keys().any(|k|surface_profile::descriptor(k).is_some_and(|d|surface_group(d)==group.as_str())){row["available"]=json!(true);}
   if row["gate"].as_str().is_some_and(|k|unread.contains_key(k)){row["featureMayBeActive"]=Value::Null;}
  }
  Ok(receipt)
 }
}
/// Resolve only selected sources. Invalid active input never falls back. Graph
/// structural and cycle checks belong to PCS/IR before this function is called.
pub fn resolve_surface<'a>(input:&SurfaceInputs<'a>)->Result<ResolvedSurface<'a>>{
 for k in input.local.keys().chain(input.direct.keys().map(String::as_str)).chain(input.overrides.iter().map(String::as_str)){if surface_profile::descriptor(k).is_none(){return Err(err("SMART_SURFACE_PROPERTY_UNKNOWN",k,"Not a Surface property"))}}
 for (g,_) in &input.modes{if gate(g).is_none()&&!g.strip_prefix("property:").is_some_and(property_activation_supported){return Err(err("SMART_GROUP_UNKNOWN",g,"Not an advanced Surface group or selectable property"))}}
 for k in &input.overrides{if input.direct_active(k)||input.local.get(k).is_none(){return Err(err("SMART_SOURCE_CONFLICT",k,"Override requires local value and no active direct source"))}}
 for (k,c) in &input.direct{if let Candidate::Present(e)=c{if e.key()!=k{return Err(err("SMART_SOURCE_CONFLICT",k,"Direct semantic identity mismatch"))}}}
 let mut effective=Vec::new();let mut exports=Vec::new();let mut provenance=BTreeMap::new();
 for d in &PROPERTIES{let k=d.id;
 let origin=input.selection(d,input.bundle.get(k).is_some(),input.direct_active(k));
 let value=match origin{
  Provenance::ForcedOff=>Entry::constant(k,&json!(0.0))?,
  Provenance::Masked|Provenance::Default|Provenance::ContextDefault=>Entry::default(k)?,
  Provenance::Direct=>match input.direct.get(k){Some(Candidate::Present(e))=>e.clone(),Some(Candidate::Invalid(message))=>return Err(err("SMART_ACTIVE_SOURCE_INVALID",k,message)),_=>unreachable!("selected direct")},
  Provenance::Override|Provenance::Local=>input.local.get(k).expect("selected local").clone(),
  Provenance::Bundle=>input.bundle.get(k).expect("selected bundle").clone(),
 };
 if !(k=="specular_ior"&&value.physical_root().is_some()){check_rate(k,value.rate())?;}if !matches!(origin,Provenance::Default|Provenance::ContextDefault|Provenance::Masked){exports.push(value.clone());}provenance.insert(k.into(),origin);effective.push(value);
 }
 let effective=Bundle::new(effective)?;let properties=Bundle::new(exports)?;let mut groups=BTreeMap::new();
 for (group,g) in GROUPS{let mode=input.modes.get(group).copied().unwrap_or_default();let authored=PROPERTIES.iter().any(|d|surface_group(d)==group&&input.group_authored(d));let may=effective.get(g).unwrap().uniform()!=Some(UniformValue::Number(0.0));groups.insert(group.into(),json!({"mode":mode,"available":mode!=Mode::Auto||authored,"featureMayBeActive":may,"gate":g}));}
 let unused=input.bundle.keys().filter(|k|surface_profile::descriptor(k).is_none()).map(str::to_owned).collect();Ok(ResolvedSurface{effective,properties,provenance,groups,unused})
}
/// Native registry projection for the existing Graph UI. No duplicate JS
/// default table. Context defaults are explicit queries rather than constants.
pub fn registry_receipt()->Result<Value>{let mut entries=Vec::new();for d in PROPERTIES.iter().chain(AUX.iter()){entries.push(json!({"descriptor":d,"ratePolicy":rate_policy(d.id),"carrier":sampled_capability(d.id),"propertyActivation":property_activation_supported(d.id),"default":if surface_profile::descriptor(d.id).is_some(){Entry::default(d.id)?.receipt()["source"].clone()}else{Value::Null}}));}Ok(json!({"schema":"rw.smartSemanticRegistry/1","entries":entries}))}

/// Exact canonical Uniform authoring ingress for a sparse graph Bundle.
/// No auxiliary role, context placeholder, implicit normalized-to-physical
/// conversion, or receiver default is admitted as an authored constant.
pub fn canonical_uniform_bundle(values:&BTreeMap<String,Value>)->Result<Bundle<'static>>{
 if values.len()>PROPERTIES.len(){return Err(err("SMART_BUNDLE_BUDGET","bundle","Canonical property count exceeded"));}
 for key in values.keys(){if surface_profile::descriptor(key).is_none(){return Err(err("SMART_SURFACE_PROPERTY_UNKNOWN",key,"Canonical property required"));}}
 Bundle::constants(values)
}
/// A context default is not an explicit authored world direction.
pub fn uniform_authoring_default(key:&str)->Result<Value>{
 let d=surface_profile::descriptor(key).ok_or_else(||err("SMART_SURFACE_PROPERTY_UNKNOWN",key,"Canonical property required"))?;
 if d.kind==Kind::Direction{return Err(err("SMART_TYPE_MISMATCH",key,"Explicit direction required"));}
 defaults().get(key).cloned().ok_or_else(||err("SMART_DEFAULT_MISSING",key,"Receiver default missing"))
}

pub const SURFACE_CONTRACT:&str="rw.pbr.surface/2";
/// Temporary host DTO uses the same property field as S121. No conversion of
/// authored old scenes is performed. New documents persist only authored keys.
pub fn authored_inputs(profile:&Value)->Result<SurfaceInputs<'static>>{
 let o=profile.as_object().ok_or_else(||err("SMART_SURFACE_SCHEMA","surface","Expected object"))?;
 if o.len()!=3||o.get("contract").and_then(Value::as_str)!=Some(SURFACE_CONTRACT){return Err(err("SMART_SURFACE_SCHEMA","surface","Expected sparse Surface /2"))}
 let props=o.get("properties").and_then(Value::as_object).ok_or_else(||err("SMART_SURFACE_SCHEMA","properties","Expected sparse properties"))?;
 let modes=o.get("groupModes").and_then(Value::as_object).ok_or_else(||err("SMART_SURFACE_SCHEMA","groupModes","Expected group modes"))?;
 let local=Bundle::constants(&props.iter().map(|(k,v)|(k.clone(),v.clone())).collect())?;
 let modes=serde_json::from_value::<BTreeMap<String,Mode>>(Value::Object(modes.clone())).map_err(|e|err("SMART_SURFACE_SCHEMA","groupModes",&e.to_string()))?;
 Ok(SurfaceInputs{local,modes,..Default::default()})
}
/// A fully resolved authoring object, not yet a GPU-admitted closure.
pub fn resolve_authored(profile:&Value)->Result<ResolvedSurface<'static>>{resolve_surface(&authored_inputs(profile)?)}
/// Current private RegionalV3 writer. Only the exact bounded target is admitted.
/// Unlike the sparse definition, its 18 required lanes are still fixed. Inactive
/// volume fields are omitted semantically (neutral declared defaults in their
/// required private lanes). Active unimplemented properties reject explicitly.
pub fn project_raw107(surface:&ResolvedSurface<'_>)->Result<crate::surface_profile::PropertyBundle>{
 use crate::surface_profile::PropertyBundle;
 let e=surface.effective();let get=|k:&str|->Result<UniformValue>{e.get(k).and_then(Entry::uniform).ok_or_else(||err("SMART_TARGET_UNSUPPORTED",k,"RAW107 requires a Uniform property here"))};
 let n=|k:&str|->Result<f64>{match get(k)?{UniformValue::Number(v)=>Ok(v),_=>Err(err("SMART_TYPE_MISMATCH",k,"Expected scalar"))}};
 // Check all currently unsupported active surface semantics before projection.
 for k in ["fuzz_weight","emission_luminance","specular_roughness_anisotropy"]{if n(k)?!=0.0{return Err(err("SMART_TARGET_UNSUPPORTED",k,"Physical execution pending"))}}
 for k in ["geometry_normal","geometry_tangent"]{if !matches!(surface.provenance(k),Some(Provenance::ContextDefault|Provenance::Masked)){return Err(err("SMART_TARGET_UNSUPPORTED",k,"Direction lowering pending"))}}
 let metal=n("base_metalness")?;let t=n("transmission_weight")?;let s=n("subsurface_weight")?;let coat=n("coat_weight")?;let film=n("thin_film_weight")?;
 if coat>0.0{for k in ["geometry_coat_normal","geometry_coat_tangent"]{if !matches!(surface.provenance(k),Some(Provenance::ContextDefault|Provenance::Masked)){return Err(err("SMART_TARGET_UNSUPPORTED",k,"Coat frame lowering pending"))}}}
 let trans_active=metal<1.0&&t>0.0;let sss_active=metal<1.0&&t<1.0&&s>0.0;
 let mut vals=BTreeMap::new();
 let mandatory=["base_weight","base_color","base_metalness","base_diffuse_roughness","specular_weight","specular_color","specular_roughness","specular_ior","transmission_weight","transmission_color","transmission_depth","subsurface_weight","subsurface_color","subsurface_radius","subsurface_radius_scale","subsurface_scatter_anisotropy","geometry_opacity","geometry_thin_walled"];
 for k in mandatory{let v=if (!trans_active&&matches!(k,"transmission_color"|"transmission_depth"))||(!sss_active&&matches!(k,"subsurface_color"|"subsurface_radius"|"subsurface_radius_scale"|"subsurface_scatter_anisotropy")){Entry::default(k)?.uniform().expect("constant default")}else{get(k)?};vals.insert(k.to_owned(),raw(known(k)?,v));}
 let mut add=|keys:&[&str]|->Result<()>{for &k in keys{vals.insert(k.into(),raw(known(k)?,get(k)?));}Ok(())};
 if trans_active&&n("transmission_depth")?>0.0&&get("transmission_scatter")?!=UniformValue::Rgb([0.;3]){add(&["transmission_scatter","transmission_scatter_anisotropy"])?;}
 if trans_active&&n("transmission_dispersion_scale")?>0.0{add(&["transmission_dispersion_scale","transmission_dispersion_abbe_number"])?;}
 if film>0.0&&n("thin_film_thickness")?>0.0{if metal>0.0{return Err(err("SMART_TARGET_UNSUPPORTED","thin_film_weight","Metal film execution pending"))}add(&["thin_film_weight","thin_film_thickness","thin_film_ior"])?;}
 if coat>0.0{add(&["coat_weight","coat_color","coat_roughness","coat_roughness_anisotropy","coat_ior","coat_darkening"])?;}
 // Do not ignore a sampled gate or unqualified explicit direction. The
 // projected inactive auxiliaries above are not exported or re-authored.
 PropertyBundle::from_constants(&vals)
}

#[cfg(test)]
mod s158_uniform_bundle_tests {
 use super::*;
 #[test]
 fn s158_canonical_uniform_bundle_all_properties_and_sparse_resolution(){
  let all=PROPERTIES.iter().map(|d|{let v=if d.kind==Kind::Direction{json!({"frame":"explicit-world-direction","value":if d.quantity=="tangent"{[1.,0.,0.]}else{[0.,0.,1.]}})}else{uniform_authoring_default(d.id).unwrap()};(d.id.to_owned(),v)}).collect::<BTreeMap<_,_>>();
  let b=canonical_uniform_bundle(&all).unwrap();assert_eq!(b.len(),41);assert_eq!(canonical_uniform_bundle(&b.uniform_values().unwrap()).unwrap().identity(),b.identity());
  let mut values=BTreeMap::from([("base_weight".into(),json!(0)),("transmission_depth".into(),json!(300)),("transmission_scatter_anisotropy".into(),json!(-0.75)),("emission_color".into(),json!([4,2,1])),("geometry_thin_walled".into(),json!(false)),("geometry_normal".into(),json!({"frame":"explicit-world-direction","value":[0,0,1]}))]);
  let b=canonical_uniform_bundle(&values).unwrap();let input=SurfaceInputs{bundle:b.clone(),..Default::default()};let resolved=resolve_surface(&input).unwrap();assert_eq!(resolved.provenance("base_weight"),Some(Provenance::Bundle));assert_eq!(resolved.provenance("base_metalness"),Some(Provenance::Default));assert_eq!(resolved.effective().get("emission_color").unwrap().uniform(),Some(UniformValue::Rgb([4.,2.,1.])));assert_eq!(resolved.effective().get("geometry_thin_walled").unwrap().uniform(),Some(UniformValue::Bool(false)));assert!(b.get("base_metalness").is_none());
  values.insert("rw.generator.mask/1".into(),json!(0));assert!(canonical_uniform_bundle(&values).is_err());values.remove("rw.generator.mask/1");values.insert("geometry_normal".into(),json!({"context":"Nworld"}));assert!(canonical_uniform_bundle(&values).is_err());assert!(uniform_authoring_default("geometry_normal").is_err());
  let input=SurfaceInputs{bundle:b,modes:BTreeMap::from([("Emission".into(),Mode::Off)]),..Default::default()};let off=resolve_surface(&input).unwrap();assert_eq!(off.provenance("emission_color"),Some(Provenance::Masked));
 }
}

#[cfg(test)]
mod s160_carrier_tests{
 use super::*;
 use crate::material_ir::{Definition,Expr};
 #[test]fn s160_sampled_domains_and_medium_rate_policy(){
  let count=PROPERTIES.iter().filter(|d|sampled_capability(d.id)["preparationRates"]==json!(["U","F","D"])).count();assert_eq!(count,21);
  assert_eq!(sampled_capability("specular_weight")["sampledDomain"],"0..1");
  assert_eq!(sampled_capability("emission_color")["sampledDomain"],"linear RGB 0..1");
  for key in ["specular_ior","transmission_color","transmission_depth","transmission_scatter_anisotropy","geometry_thin_walled","geometry_normal","thin_film_thickness","emission_luminance"]{assert_eq!(sampled_capability(key)["preparationRates"],json!(["U"]),"{key}");}
  let mut d=Definition::default();d.nodes.insert("v".into(),Expr::Literal(Constant::Float(0.25)));d.roots.insert("v".into(),"v".into());let p=material_ir::plan(&d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap();
  assert_eq!(Entry::map_ir("specular_weight",&p,"v").unwrap().uniform(),Some(UniformValue::Number(0.25)));
  assert_eq!(Entry::constant("specular_weight",&json!(1.5)).unwrap().uniform(),Some(UniformValue::Number(1.5)));
  for key in ["specular_ior","transmission_depth","emission_luminance","thin_film_thickness","geometry_thin_walled"]{assert!(Entry::map_ir(key,&p,"v").is_err(),"{key}");}
  let root=p.root_readback("v").unwrap();assert_eq!(root["reachableRecords"],1);assert_eq!(root["sources"],json!([]));assert!(p.root_readback("unknown").is_err());
 }
}

#[cfg(test)]
mod s162_route_tests{
 use super::*;
 use crate::material_ir::{Definition,Expr};
 #[test]fn s162_routes_all_canonical_types_sparse_alias_and_exact_identity(){
  let all=PROPERTIES.iter().map(|d|{let v=if d.kind==Kind::Direction{json!({"frame":"explicit-world-direction","value":if d.quantity=="tangent"{[1.,0.,0.]}else{[0.,0.,1.]}})}else{uniform_authoring_default(d.id).unwrap()};(d.id.to_owned(),v)}).collect::<BTreeMap<_,_>>();
  let b=canonical_uniform_bundle(&all).unwrap();let identity=all.keys().map(|k|(k.clone(),k.clone())).collect();assert_eq!(b.route(&identity).unwrap().identity(),b.identity());
  let b=canonical_uniform_bundle(&BTreeMap::from([("specular_ior".into(),json!(1.7)),("specular_roughness".into(),json!(0)),("emission_color".into(),json!([4,2,1])),("geometry_normal".into(),json!({"frame":"explicit-world-direction","value":[0,0,1]}))])).unwrap();
  let routes=BTreeMap::from([("coat_ior".into(),"specular_ior".into()),("thin_film_ior".into(),"specular_ior".into()),("coat_roughness".into(),"specular_roughness".into()),("base_diffuse_roughness".into(),"specular_roughness".into()),("emission_color".into(),"emission_color".into()),("geometry_coat_normal".into(),"geometry_normal".into()),("coat_weight".into(),"base_weight".into())]);
  let r=b.route(&routes).unwrap();assert_eq!(r.len(),6);assert!(r.get("coat_weight").is_none());assert_eq!(r.get("coat_roughness").unwrap().uniform(),Some(UniformValue::Number(0.)));assert_eq!(r.get("coat_ior").unwrap().uniform(),Some(UniformValue::Number(1.7)));assert_eq!(r.get("emission_color").unwrap().uniform(),Some(UniformValue::Rgb([4.,2.,1.])));assert!(r.get("specular_ior").is_none());
  for (from,to) in [("transmission_depth","thin_film_thickness"),("base_weight","specular_roughness"),("geometry_normal","geometry_tangent"),("emission_color","base_color"),("rw.generator.mask/1","base_weight")]{assert!(!route_compatible(from,to));assert!(b.route(&BTreeMap::from([(to.into(),from.into())])).is_err());}
  let mut d=Definition::default();d.nodes.insert("v".into(),Expr::Literal(Constant::Float(0.25)));d.roots.insert("v".into(),"v".into());let p=material_ir::plan(&d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap();let e=Entry::map_ir("specular_roughness",&p,"v").unwrap();let routed=e.routed("coat_roughness").unwrap();assert_eq!(e.receipt()["source"],routed.receipt()["source"]);
  for (base,v) in [("rw.generator.mask/1",json!(0.25)),("rw.generator.data/1",json!(0.5)),("rw.generator.ao/1",json!(0.75)),("rw.generator.color/1",json!([0.1,0.2,0.3])),("rw.generator.emissionColor/1",json!([4,2,1])),("rw.generator.normalTS/1",json!({"frame":"tangent-space","value":[0,0,1]}))]{
   let from=format!("{base}:source");let to=format!("{base}:alias");let missing=format!("{base}:missing");
   let e=Entry::constant(&from,&v).unwrap();let receipt=e.receipt()["source"].clone();let bundle=Bundle::new([e]).unwrap();
   let routed=bundle.route(&BTreeMap::from([(to.clone(),from.clone()),(base.into(),from.clone()),(missing.clone(),missing.clone())])).unwrap();
   assert_eq!(routed.len(),2);assert_eq!(routed.get(&to).unwrap().receipt()["source"],receipt);assert_eq!(routed.get(base).unwrap().receipt()["source"],receipt);assert!(routed.get(&missing).is_none());
   assert!(!route_compatible(&from,&format!("{base}:2invalid")));assert!(!route_compatible(&from,"specular_roughness"));
  }
  assert!(!route_compatible("rw.generator.data/1:a","rw.generator.mask/1:b"));
  let many=(0..MAX_ENTRIES).map(|i|(format!("rw.generator.mask/1:r{i}"),"rw.generator.mask/1:source".into())).collect::<BTreeMap<String,String>>();assert!(validate_routes(&many).is_ok());let mut too_many=many;too_many.insert("rw.generator.mask/1:overflow".into(),"rw.generator.mask/1:source".into());assert!(validate_routes(&too_many).is_err());

 }
}

#[cfg(test)]
mod s164_selection_tests{
 use super::*;
 #[test]fn s164_presence_selector_and_resolver_share_precedence(){
  let mut input=SurfaceInputs{local:Bundle::constants(&BTreeMap::from([("coat_roughness".into(),json!(0.6))])).unwrap(),bundle:Bundle::constants(&BTreeMap::from([("coat_roughness".into(),json!(0.2))])).unwrap(),..Default::default()};
  let d=surface_profile::descriptor("coat_roughness").unwrap();
  assert_eq!(input.selection(d,true,false),Provenance::Bundle);assert_eq!(resolve_surface(&input).unwrap().provenance(d.id),Some(Provenance::Bundle));
  input.overrides.insert(d.id.into());assert_eq!(input.selection(d,true,false),Provenance::Override);assert_eq!(resolve_surface(&input).unwrap().effective().get(d.id).unwrap().uniform(),Some(UniformValue::Number(0.6)));
  input.overrides.clear();input.direct.insert(d.id.into(),Candidate::Invalid("fixture".into()));assert_eq!(input.selection(d,true,true),Provenance::Direct);assert!(resolve_surface(&input).is_err());
  input.modes.insert("Coat".into(),Mode::Off);assert_eq!(input.selection(d,true,true),Provenance::Masked);assert_eq!(resolve_surface(&input).unwrap().provenance(d.id),Some(Provenance::Masked));
  for key in ["geometry_coat_normal","geometry_coat_tangent"]{assert_eq!(input.selection(surface_profile::descriptor(key).unwrap(),true,true),Provenance::Masked);}
  assert_eq!(input.selection(surface_profile::descriptor("coat_weight").unwrap(),true,true),Provenance::ForcedOff);
 }
 #[test]fn s164_physical_lane_blend_matches_bundle_without_reinterpretation(){
  for (key,a,b) in [("transmission_depth",json!(100.0),json!(300.0)),("transmission_scatter_anisotropy",json!(-0.75),json!(0.25)),("emission_color",json!([4,2,1]),json!([8,6,3])),("geometry_normal",json!({"frame":"explicit-world-direction","value":[0,0,1]}),json!({"frame":"explicit-world-direction","value":[1,0,0]}))]{
   let a=Entry::constant(key,&a).unwrap();let b=Entry::constant(key,&b).unwrap();let lane=a.blend_uniform(&b,0.25).unwrap();let (full,_)=Bundle::new([a]).unwrap().blend(&Bundle::new([b]).unwrap(),0.25).unwrap();assert_eq!(lane.receipt(),full.get(key).unwrap().receipt());
  }
  let a=Entry::constant("coat_ior",&json!(1.4)).unwrap();let b=Entry::constant("coat_ior",&json!(1.8)).unwrap();assert!(a.blend_uniform(&b,0.5).is_err());assert!(a.blend_uniform(&a,f64::NAN).is_err());assert!(a.blend_uniform(&Entry::constant("specular_ior",&json!(1.4)).unwrap(),0.5).is_err());
 }
}

#[cfg(test)]
#[test]
fn s165_physical_candidate_matches_canonical_registry_without_opening_rates(){
 use rw_material_contracts::physical_field::PhysicalField as P;
 for field in P::ALL{
  let d=&PROPERTIES[field as usize];assert_eq!(d.id,field.semantic());assert_eq!(d.unit,field.unit());assert_eq!(rate_policy(d.id),if field==P::SpecularIor{RatePolicy::Medium}else{RatePolicy::Surface});
  assert_eq!(field.is_rgb(),d.kind==Kind::HdrRgb);
  let c=sampled_capability(d.id);assert_eq!(c["physicalFixedCandidate"]["scope"],"NATIVE_EXPLICIT_RANGE_ONLY");assert_eq!(c["physicalFixedCandidate"]["targetAdmission"],"UNQUALIFIED");
 }
 assert_eq!(sampled_capability("coat_ior")["preparationRates"],json!(["U"]));assert!(sampled_capability("transmission_depth").get("physicalFixedCandidate").is_none());
}

#[cfg(test)]
#[test]fn s168_property_activation_retains_local_and_masks_selected_sources(){
  let mut p=crate::material_definition::empty_surface();p["properties"]["coat_roughness"]=json!(0.72);let key="coat_roughness";
  let value=|r:&ResolvedSurface<'_>|r.effective().get(key).unwrap().uniform();
  assert_eq!(value(&resolve_authored(&p).unwrap()),Some(UniformValue::Number(0.72)));
  p["groupModes"]["property:coat_roughness"]=json!("AUTO");let mut input=authored_inputs(&p).unwrap();
  assert_eq!(resolve_surface(&input).unwrap().provenance(key),Some(Provenance::Default));
  input.bundle=Bundle::new(vec![Entry::constant(key,&json!(0.4)).unwrap()]).unwrap();
  assert_eq!(value(&resolve_surface(&input).unwrap()),Some(UniformValue::Number(0.4)));
  input.modes.insert(property_mode_key(key),Mode::Off);input.direct.insert(key.into(),Candidate::Invalid("offline".into()));
  let off=resolve_surface(&input).unwrap();assert_eq!(off.provenance(key),Some(Provenance::Masked));assert!(off.properties().get(key).is_none());
  input.direct.clear();input.bundle=Bundle::default();input.modes.insert(property_mode_key(key),Mode::On);
  assert_eq!(value(&resolve_surface(&input).unwrap()),Some(UniformValue::Number(0.72)));
  input.modes.insert("Coat".into(),Mode::Off);assert_eq!(resolve_surface(&input).unwrap().provenance(key),Some(Provenance::Masked));
 }


#[cfg(test)]
#[test]
fn s169_folded_physical_ranges_preserve_units_values_and_identity(){
 use crate::material_ir::{Definition,Expr};
 use crate::contracts::physical_field::{PhysicalField,PhysicalRange};
 for field in PhysicalField::ALL{
  let (a,b,constant,expected)=if field.is_rgb(){([4.,2.,1.],[8.,6.,3.],Constant::Color([0.25,0.5,0.75]),UniformValue::Rgb([5.,4.,2.5]))}else{([2.,0.,0.],[6.,0.,0.],Constant::Float(0.25),UniformValue::Number(3.))};
  let mut d=Definition::default();d.nodes.insert("v".into(),Expr::Literal(constant));d.roots.insert("root".into(),"v".into());
  let plan=material_ir::plan(&d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap();
  let range=PhysicalRange::new(field,a,b).unwrap();let e=Entry::folded_physical_range(range,&plan,"root").unwrap();
  assert_eq!(e.key(),field.semantic());assert_eq!(e.uniform(),Some(expected));assert_eq!(e.receipt()["unit"],field.unit());assert!(e.receipt()["source"]["irIdentity"].as_str().is_some_and(|s|s.len()==64));
  let reversed=Entry::folded_physical_range(PhysicalRange::new(field,b,a).unwrap(),&plan,"root").unwrap();assert_ne!(e.receipt()["source"]["irIdentity"],reversed.receipt()["source"]["irIdentity"]);
 }
}

#[cfg(test)]
mod s192_resolver_tests {
 use super::*;
 fn explicit(d:&Descriptor)->Value {
  if d.kind==Kind::Direction{json!({"frame":d.frame,"value":if d.quantity=="tangent"{[1.,0.,0.]}else{[0.,0.,1.]}})}else{uniform_authoring_default(d.id).unwrap()}
 }
 #[test]
 fn s192_presence_precedence_all_canonical_properties(){
  let empty=resolve_surface(&SurfaceInputs::default()).unwrap();assert_eq!(empty.effective().len(),41);assert!(empty.properties().is_empty());
  let mut optional=0;
  for d in &PROPERTIES{
   let k=d.id;let e=Entry::constant(k,&explicit(d)).unwrap();
   let mut input=SurfaceInputs{local:Bundle::new([e.clone()]).unwrap(),..Default::default()};
   let local=resolve_surface(&input).unwrap();assert_eq!(local.provenance(k),Some(Provenance::Local),"{k}");
   input.direct.insert(k.into(),Candidate::Absent);
   let absent=resolve_surface(&input).unwrap();assert_eq!(absent.provenance(k),Some(Provenance::Local));assert_eq!(absent.effective().identity(),local.effective().identity());
   input.bundle=Bundle::new([e.clone()]).unwrap();assert_eq!(resolve_surface(&input).unwrap().provenance(k),Some(Provenance::Bundle));
   input.overrides.insert(k.into());assert_eq!(resolve_surface(&input).unwrap().provenance(k),Some(Provenance::Override));
   input.direct.insert(k.into(),Candidate::Present(e.clone()));assert!(resolve_surface(&input).is_err());
   input.overrides.clear();assert_eq!(resolve_surface(&input).unwrap().provenance(k),Some(Provenance::Direct));
   input.direct.insert(k.into(),Candidate::Invalid("offline".into()));assert!(resolve_surface(&input).is_err());
   if property_activation_supported(k){
    optional+=1;input.modes.insert(property_mode_key(k),Mode::Off);
    let off=resolve_surface(&input).unwrap();let forced=gate(surface_group(d))==Some(k);
    assert_eq!(off.provenance(k),Some(if forced{Provenance::ForcedOff}else{Provenance::Masked}));assert_eq!(off.properties().get(k).is_some(),forced);
    input.direct.clear();input.bundle=Bundle::default();input.modes.insert(property_mode_key(k),Mode::Auto);
    assert_eq!(resolve_surface(&input).unwrap().provenance(k),empty.provenance(k));
    input.modes.insert(property_mode_key(k),Mode::On);assert_eq!(resolve_surface(&input).unwrap().provenance(k),Some(Provenance::Local));
   }
  }assert_eq!(optional,36);
 }
 #[test]
 fn s192_absence_and_override_group_availability(){
  let k="coat_roughness";let mut input=SurfaceInputs::default();input.direct.insert(k.into(),Candidate::Absent);
  let r=resolve_surface(&input).unwrap();assert_eq!(r.receipt()["groups"]["Coat"]["available"],false);assert!(r.properties().is_empty());
  input.local=Bundle::new([Entry::constant(k,&json!(0.7)).unwrap()]).unwrap();input.modes.insert(property_mode_key(k),Mode::Auto);
  assert_eq!(resolve_surface(&input).unwrap().receipt()["groups"]["Coat"]["available"],false);
  input.overrides.insert(k.into());let r=resolve_surface(&input).unwrap();assert_eq!(r.receipt()["groups"]["Coat"]["available"],true);assert_eq!(r.receipt()["groups"]["Coat"]["featureMayBeActive"],false);assert_eq!(r.provenance(k),Some(Provenance::Override));
  input.modes.insert("Coat".into(),Mode::Off);let r=resolve_surface(&input).unwrap();assert_eq!(r.properties().keys().collect::<Vec<_>>(),vec!["coat_weight"]);assert_eq!(r.effective().get("coat_weight").unwrap().uniform(),Some(UniformValue::Number(0.)));
 }
 #[test]
 fn s192_sparse_bundle_set_operations_and_selection_budget(){
  let a=Bundle::new([Entry::constant("base_weight",&json!(0)).unwrap(),Entry::constant("geometry_thin_walled",&json!(false)).unwrap()]).unwrap();
  let b=Bundle::new([Entry::constant("coat_weight",&json!(0.5)).unwrap()]).unwrap();
  let union=a.combine(&b).unwrap();assert_eq!(union.len(),3);assert!(a.combine(&a).is_err());assert_ne!(a.identity(),Bundle::default().identity());
  let keys=BTreeSet::from(["base_weight".into(),"emission_color".into()]);let (selected,remaining)=union.split(&keys).unwrap();assert!(selected["emission_color"].is_none());assert_eq!(selected["base_weight"].as_ref().unwrap().uniform(),Some(UniformValue::Number(0.)));assert_eq!(remaining.len(),2);
  assert_eq!(union.filter(&keys,false).unwrap().identity(),remaining.identity());
  let (blended,one_sided)=a.blend(&b,0.).unwrap();assert_eq!(blended.identity(),union.identity());assert_eq!(one_sided.len(),3);
  let replacement=Bundle::new([Entry::constant("base_weight",&json!(0.8)).unwrap()]).unwrap();assert_eq!(a.override_values(&replacement).unwrap().get("base_weight").unwrap().uniform(),Some(UniformValue::Number(0.8)));assert_eq!(a.get("base_weight").unwrap().uniform(),Some(UniformValue::Number(0.)));
  let over=(0..=MAX_ENTRIES).map(|i|format!("rw.generator.mask/1:r{i}")).collect::<BTreeSet<_>>();assert!(over.iter().all(|k|descriptor(k).is_some()));assert!(a.split(&over).is_err());assert!(a.filter(&over,true).is_err());
 }
 #[test]
 fn s192_partial_receipt_never_exports_unread_fallback_or_effective_hash(){
  let mut input=SurfaceInputs{local:Bundle::new([Entry::constant("coat_weight",&json!(0.7)).unwrap(),Entry::constant("base_color",&json!([0.2,0.3,0.4])).unwrap()]).unwrap(),..Default::default()};
  let r=resolve_surface(&input).unwrap();let unread=BTreeMap::from([("coat_weight".into(),Provenance::Direct),("geometry_coat_normal".into(),Provenance::Bundle)]);
  let partial=r.partial_receipt(&unread).unwrap();assert!(partial.get("effectiveIdentity").is_none());assert!(partial["properties"].get("identity").is_none());
  assert_eq!(partial["groups"]["Coat"]["available"],true);assert!(partial["groups"]["Coat"]["featureMayBeActive"].is_null());assert_eq!(partial["groups"]["Fuzz"]["available"],false);
  let rows=partial["effective"].as_array().unwrap();let coat=rows.iter().find(|r|r["semantic"]=="coat_weight").unwrap();assert_eq!(coat["source"],json!({"kind":"graphValueUnavailable"}));assert_eq!(coat["provenance"],"DIRECT");assert!(coat["rate"].is_null());
  assert_eq!(partial["properties"]["entries"].as_array().unwrap().len(),1);assert_eq!(partial["properties"]["entries"][0]["semantic"],"base_color");assert_eq!(r.receipt(),r.partial_receipt(&BTreeMap::new()).unwrap());
  input.modes.insert("Coat".into(),Mode::Off);assert!(resolve_surface(&input).unwrap().partial_receipt(&unread).is_err());
  assert!(r.partial_receipt(&BTreeMap::from([("base_weight".into(),Provenance::Local)])).is_err());
 }

}

#[cfg(test)]
#[test]
fn s193_exact_blend_endpoints_keep_selected_semantic_and_sparse_union(){
 for (key,a,b) in [
  ("coat_ior",json!(1.25),json!(1.8)),
  ("geometry_thin_walled",json!(false),json!(true)),
  ("geometry_normal",json!({"frame":"explicit-world-direction","value":[0,0,1]}),json!({"frame":"explicit-world-direction","value":[0,0,-1]})),
  ("emission_color",json!([4,2,1]),json!([8,6,3]))
 ]{
  let a=Entry::constant(key,&a).unwrap();let b=Entry::constant(key,&b).unwrap();
  assert_eq!(a.blend_uniform(&b,0.).unwrap().receipt(),a.receipt());assert_eq!(a.blend_uniform(&b,1.).unwrap().receipt(),b.receipt());
  if key!="emission_color"{assert!(a.blend_uniform(&b,0.5).is_err());}
  assert!(a.blend_uniform(&b,f64::NAN).is_err());
  let left=Bundle::new([a.clone(),Entry::constant("base_weight",&json!(0)).unwrap()]).unwrap();
  let right=Bundle::new([b.clone(),Entry::constant("transmission_depth",&json!(120)).unwrap()]).unwrap();
  for (w,selected) in [(0.,a),(1.,b)]{let (result,one)=left.blend(&right,w).unwrap();assert_eq!(result.get(key).unwrap().receipt(),selected.receipt());assert_eq!(one,BTreeSet::from(["base_weight".into(),"transmission_depth".into()]));assert_eq!(result.len(),3);}
 }
}
