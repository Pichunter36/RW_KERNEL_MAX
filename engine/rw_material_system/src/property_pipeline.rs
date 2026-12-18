//! D27 universal property preparation, before target-specific resource binding.
//! No second evaluator: the resolver selects sealed IR roots or typed constants.
//! This layer is independent of the legacy six-slot GPU projection.
use crate::{contracts::Diagnostic,material_ir::{self,ExecutionPlan,RootRoute},smart_bundle::{self,Entry,Candidate,ResolvedSurface,Rate},surface_profile::{Kind,UniformValue,PROPERTIES}};
use std::collections::BTreeMap;
use serde_json::Value;
type Result<T> = std::result::Result<T,Diagnostic>;
fn err(key:&str,msg:&str)->Diagnostic{crate::diagnostic("RW_PROPERTY_PIPELINE",key,msg)}
/// Numeric transport IDs are the pinned OpenPBR 1.1.2 registry ordinal.
/// Never use the order of graph sockets or dictionary keys as an ABI index.
pub const PROPERTY_COUNT:usize=PROPERTIES.len();
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u32)]
pub enum ValueKind{Scalar=1,Rgb=2,Bool=3,Direction=4}
pub fn value_kind(kind:Kind)->ValueKind{match kind{Kind::ReflectanceRgb|Kind::HdrRgb|Kind::NonnegativeRgb=>ValueKind::Rgb,Kind::Boolean=>ValueKind::Bool,Kind::Direction=>ValueKind::Direction,_=>ValueKind::Scalar}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u32)]
pub enum ContextQuery{Normal=0,Tangent=1}
#[derive(Clone,Debug,PartialEq)]
pub enum PreparedSource{
 Uniform([f32;4]),
 Fixed{root:String,identity:String},
 Dynamic{root:String,identity:String},
 PhysicalFixed{root:String,identity:String,range:crate::contracts::physical_field::PhysicalRange},
 PhysicalDynamic{root:String,identity:String,range:crate::contracts::physical_field::PhysicalRange},
 Context(ContextQuery),
}
#[derive(Clone,Debug,PartialEq)]
pub struct PreparedProperty{pub id:u32,pub kind:ValueKind,pub source:PreparedSource}
#[derive(Clone,Debug)]
pub struct PreparedSurface{properties:Vec<PreparedProperty>,identity:String}
impl PreparedSurface{
 pub fn properties(&self)->&[PreparedProperty]{&self.properties}
 pub fn identity(&self)->&str{&self.identity}
 /// Only selected, active canonical property roots demand scene attributes.
 /// This helper is for the single sealed plan supplied by prepare_surface.
 pub fn geometry_demands(&self,plan:&ExecutionPlan)->Result<BTreeMap<u32,Vec<material_ir::GeometrySelector>>>{
  let mut out=BTreeMap::new();
  for p in &self.properties{
   let (root,identity)=match &p.source{PreparedSource::Dynamic{root,identity}|PreparedSource::PhysicalDynamic{root,identity,..}=>(root,identity),_=>continue};
   let node=plan.roots().get(root).and_then(|i|plan.nodes().get(*i)).ok_or_else(||err(root,"Missing geometry demand root"))?;
   if node.identity()!=identity{return Err(err(root,"Geometry demand root identity mismatch"));}
   let demands=plan.geometry_demands(root)?;if !demands.is_empty(){out.insert(p.id,demands);}
  }Ok(out)
 }
 pub fn get(&self,key:&str)->Option<&PreparedProperty>{let i=PROPERTIES.iter().position(|d|d.id==key)?;self.properties.get(i)}
 /// The result is a numeric execution description, NOT a new material DTO.
 /// Spatial roots retain sealed provenance until actual resource binding.
 pub fn from_resolved(surface:&ResolvedSurface<'_>)->Result<Self>{
  let mut properties=Vec::with_capacity(PROPERTY_COUNT);
  for (i,d) in PROPERTIES.iter().enumerate(){
   let e=surface.effective().get(d.id).ok_or_else(||err(d.id,"Missing resolved property"))?;
   let source=if let Some(value)=e.uniform(){PreparedSource::Uniform(pack_uniform(d.id,value)?)}
   else if let Some(q)=e.context_query(){PreparedSource::Context(match q{"Nworld"=>ContextQuery::Normal,"Tworld"=>ContextQuery::Tangent,_=>return Err(err(d.id,"Unknown context query"))})}
   else if let Some((plan,root,range))=e.physical_root(){
    let identity=plan.nodes()[plan.roots()[root]].identity().to_owned();
    match e.rate(){Rate::F=>PreparedSource::PhysicalFixed{root:root.to_owned(),identity,range},Rate::D=>PreparedSource::PhysicalDynamic{root:root.to_owned(),identity,range},_=>return Err(err(d.id,"Invalid physical spatial rate"))}
   }
   else if let Some((plan,root))=e.ir_root(){
    let n=plan.roots().get(root).and_then(|i|plan.nodes().get(*i)).ok_or_else(||err(d.id,"Missing sealed root"))?;
    let identity=n.identity().to_owned();
    match (e.rate(),sealed_route(e,plan,root)?){
     (Rate::F,RootRoute::FixedLattice|RootRoute::DirectNormal)=>PreparedSource::Fixed{root:root.to_owned(),identity},
     (Rate::D,RootRoute::Dynamic)=>PreparedSource::Dynamic{root:root.to_owned(),identity},
     _=>return Err(err(d.id,"Spatial source must be sampled and agree with sealed route")),
    }
   }else{return Err(err(d.id,"Unrepresentable property source"))};
   properties.push(PreparedProperty{id:i as u32,kind:value_kind(d.kind),source});
  }
  Ok(Self{properties,identity:surface.effective().identity()})
 }
}
fn narrow(key:&str,v:f64)->Result<f32>{let x=v as f32;if !x.is_finite()||(v!=0.0&&x==0.0){return Err(err(key,"Value cannot be represented in FP32"))}Ok(if x==0.0{0.0}else{x})}
pub fn pack_uniform(key:&str,value:UniformValue)->Result<[f32;4]>{Ok(match value{
 UniformValue::Number(v)=>[narrow(key,v)?,0.,0.,0.],
 UniformValue::Rgb(v)|UniformValue::WorldDirection(v)=>[narrow(key,v[0])?,narrow(key,v[1])?,narrow(key,v[2])?,0.],
 UniformValue::Bool(v)=>[if v{1.}else{0.},0.,0.,0.],
})}
/// Exact execution route shared by preparation and native readback. A bare
/// field, wrong type, or unsupported normal composition cannot acquire a route.
pub fn sealed_route(entry:&Entry<'_>,plan:&ExecutionPlan,root:&str)->Result<RootRoute>{
 let route=material_ir::root_route(plan,root)?;
 let expected=match route{RootRoute::Uniform=>Rate::U,RootRoute::DirectNormal|RootRoute::FixedLattice=>Rate::F,RootRoute::Dynamic=>Rate::D};
 if entry.rate()!=expected{return Err(err(root,"Resolved rate does not match sealed execution route"));}Ok(route)
}
pub fn route_name(route:RootRoute)->&'static str{match route{RootRoute::Uniform=>"UNIFORM",RootRoute::FixedLattice=>"FIXED_LATTICE",RootRoute::DirectNormal=>"DIRECT_NORMAL",RootRoute::Dynamic=>"DYNAMIC"}}
/// The two consumed auxiliary lanes are not canonical Surface properties.
/// Legacy emission uses the existing normalized color validation, not physical luminance.
pub fn auxiliary_root<'a>(slot:material_ir::Slot,plan:&'a ExecutionPlan,root:&str)->Result<(Entry<'a>,RootRoute)>{
 use material_ir::{Slot,Constant,PlanValue};
 let key=match slot{Slot::Normal=>"rw.generator.normalTS/1",Slot::EmissionColor=>"emission_color",_=>return Err(err(root,"Not a consumed auxiliary lane"))};
 let entry=Entry::map_ir(key,plan,root)?;let route=sealed_route(&entry,plan,root)?;
 if slot==Slot::Normal{
  let node=&plan.nodes()[plan.roots()[root]];
  if !matches!(route,RootRoute::DirectNormal|RootRoute::FixedLattice)&&!(route==RootRoute::Uniform&&matches!(node.value(),PlanValue::Constant(Constant::Normal(v)) if *v==[0.,0.,1.])){return Err(err(root,"Normal requires neutral Uniform, direct tangent-frame sample or explicit common-lattice sample"));}
 }
 Ok((entry,route))
}
/// Resolve any number of explicitly named typed roots on a single sealed DAG.
/// The current compiler calls this with its admitted core roots; future
/// properties do not need a new function or fixed material slot.
pub fn prepare_surface<'a>(profile:&Value,plan:&'a ExecutionPlan,bindings:&BTreeMap<String,String>)->Result<PreparedSurface>{
 prepare_surface_with_physical_ranges(profile,plan,bindings,&BTreeMap::new())
}
/// Native-only exact per-property range sidecar. Every mapping must name an
/// existing binding and match the destination semantic; no authoring DTO.
pub fn prepare_surface_with_physical_ranges<'a>(profile:&Value,plan:&'a ExecutionPlan,bindings:&BTreeMap<String,String>,ranges:&BTreeMap<String,crate::contracts::physical_field::PhysicalRange>)->Result<PreparedSurface>{
 for (key,range) in ranges{if !bindings.contains_key(key)||range.field().semantic()!=key{return Err(err(key,"Physical range/binding semantic mismatch"));}}
 let mut input:smart_bundle::SurfaceInputs<'a>=smart_bundle::authored_inputs(profile)?;
 for (key,root) in bindings{if crate::surface_profile::descriptor(key).is_none(){return Err(err(key,"Expected canonical Surface property"));}input.direct.insert(key.clone(),match if let Some(range)=ranges.get(key){Entry::map_physical_range(*range,plan,root)}else{Entry::map_ir(key,plan,root)}{Ok(e)=>Candidate::Present(e),Err(e)=>Candidate::Invalid(e.message)});}
 PreparedSurface::from_resolved(&smart_bundle::resolve_surface(&input)?)
}
#[cfg(test)]
mod tests{
 use super::*;use crate::{material_definition::empty_surface,material_ir::{Constant,Definition,Expr}};use serde_json::json;
 #[test]fn all_defaults_and_contexts_are_typed(){let r=smart_bundle::resolve_authored(&empty_surface()).unwrap();let p=PreparedSurface::from_resolved(&r).unwrap();assert_eq!(p.properties().len(),41);assert_eq!(p.get("geometry_normal").unwrap().source,PreparedSource::Context(ContextQuery::Normal));assert_eq!(p.get("geometry_tangent").unwrap().source,PreparedSource::Context(ContextQuery::Tangent));assert_eq!(p.get("geometry_opacity").unwrap().source,PreparedSource::Uniform([1.,0.,0.,0.]));}
 #[test]fn generic_roots_override_defaults_and_off_wins(){let mut profile=empty_surface();profile["groupModes"]["Transmission"]=json!("OFF");let mut d=Definition::default();d.nodes.insert("v".into(),Expr::Literal(Constant::Float(0.5)));let mut bindings=BTreeMap::new();for id in ["base_weight","base_metalness","base_diffuse_roughness","specular_roughness","specular_roughness_anisotropy","transmission_weight","subsurface_weight","coat_weight","coat_roughness","coat_roughness_anisotropy","coat_darkening","fuzz_weight","fuzz_roughness","thin_film_weight","geometry_opacity"]{d.roots.insert(id.into(),"v".into());bindings.insert(id.into(),id.into());}for i in 0..20{d.roots.insert(format!("extra_{i}"),"v".into());}let plan=material_ir::plan(&d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap();let p=prepare_surface(&profile,&plan,&bindings).unwrap();assert_eq!(p.get("geometry_opacity").unwrap().source,PreparedSource::Uniform([0.5,0.,0.,0.]));assert_eq!(p.get("transmission_weight").unwrap().source,PreparedSource::Uniform([0.;4]));assert_eq!(p.get("coat_roughness").unwrap().source,PreparedSource::Uniform([0.5,0.,0.,0.]));}
 #[test]fn s236_effective_geometry_demands_ignore_off_and_siblings(){
  use crate::material_ir::{GeometrySelector,GeometryDomain,GeometryProjection};
  let a=GeometrySelector{uid:"rough".into(),domain:GeometryDomain::Corner,projection:GeometryProjection::Red};let b=GeometrySelector{uid:"hidden".into(),domain:GeometryDomain::Point,projection:GeometryProjection::Red};
  let d=Definition{nodes:BTreeMap::from([("a".into(),Expr::GeometryAttribute(a.clone())),("b".into(),Expr::GeometryAttribute(b))]),roots:BTreeMap::from([("rough".into(),"a".into()),("trans".into(),"b".into())]),..Definition::default()};
  let plan=material_ir::plan(&d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap();let mut profile=empty_surface();profile["groupModes"]["Transmission"]=json!("OFF");
  let bindings=BTreeMap::from([("specular_roughness".into(),"rough".into()),("transmission_weight".into(),"trans".into())]);let p=prepare_surface(&profile,&plan,&bindings).unwrap();
  let demand=p.geometry_demands(&plan).unwrap();assert_eq!(demand.len(),1);assert_eq!(demand.values().next().unwrap(),&vec![a]);
 }
 #[test]fn physical_units_and_overflow_not_reinterpreted(){let mut p=empty_surface();p["properties"]["emission_luminance"]=json!(1e100);let r=smart_bundle::resolve_authored(&p).unwrap();assert!(PreparedSurface::from_resolved(&r).is_err());}
}
