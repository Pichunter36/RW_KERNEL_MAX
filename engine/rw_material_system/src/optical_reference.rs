//! Explicit smooth dielectric CPU reference. Power fractions, NOT a path-tracer
//! radiance estimator/PDF. No rough BTDF, nested media, scattering or GPU admission.
use crate::contracts::{Diagnostic,Material};
use crate::surface_profile::{PropertyBundle,UniformValue,PROPERTIES};
use serde::Serialize;
use serde_json::{json,Value};
use std::collections::BTreeMap;
const REQUIRED:[&str;11]=["base_weight","base_metalness","specular_weight","specular_color","specular_roughness","specular_ior","transmission_weight","transmission_color","transmission_depth","geometry_opacity","geometry_thin_walled"];
fn fail(path:&str,msg:&str)->Diagnostic{crate::diagnostic("RW_PBR_OPTICAL_REFERENCE",path,msg)}
fn number(b:&PropertyBundle,id:&str)->Result<f64,Diagnostic>{match b.get(id){Some(UniformValue::Number(n))=>Ok(n),_=>Err(fail(id,"Explicit number required"))}}
fn rgb(b:&PropertyBundle,id:&str)->Result<[f64;3],Diagnostic>{match b.get(id){Some(UniformValue::Rgb(n))=>Ok(n),_=>Err(fail(id,"Explicit RGB required"))}}
fn bool_value(b:&PropertyBundle,id:&str)->Result<bool,Diagnostic>{match b.get(id){Some(UniformValue::Bool(n))=>Ok(n),_=>Err(fail(id,"Explicit Bool required"))}}
#[derive(Clone,Debug)]
pub struct PreparedDielectric{bundle:PropertyBundle,ior:f64,opacity:f64,color:[f64;3],depth_mm:f64,thin:bool}
#[derive(Clone,Copy,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Interface{pub eta_incident:f64,pub eta_transmitted:f64,pub cosine_incident:f64,pub cosine_transmitted:Option<f64>,pub fresnel:f64,pub total_internal_reflection:bool}
fn eta(n:f64)->bool{n.is_finite()&&(1e-4..=1e4).contains(&n)}
/// Exact unpolarized dielectric Fresnel power and Snell law. Interface normal
/// faces the incident medium. Equal IOR includes grazing without 0/0.
pub fn dielectric_interface(cosine:f64,eta_i:f64,eta_t:f64)->Result<Interface,Diagnostic>{
 if !cosine.is_finite()||!(0.0..=1.0).contains(&cosine)||!eta(eta_i)||!eta(eta_t){return Err(fail("interface","Invalid cosine or numerical reference IOR range"))}
 let (f,ct,tir)=if eta_i==eta_t{(0.0,Some(cosine),false)}else{
  let sin2=(eta_i/eta_t).powi(2)*(1.0-cosine*cosine).max(0.0);
  if sin2>=1.0{(1.0,None,true)}else{let ct=(1.0-sin2).sqrt();let rs=(eta_i*cosine-eta_t*ct)/(eta_i*cosine+eta_t*ct);let rp=(eta_t*cosine-eta_i*ct)/(eta_t*cosine+eta_i*ct);((0.5*(rs*rs+rp*rp)).clamp(0.0,1.0),Some(ct),false)}
 };Ok(Interface{eta_incident:eta_i,eta_transmitted:eta_t,cosine_incident:cosine,cosine_transmitted:ct,fresnel:f,total_internal_reflection:tir})
}
/// Pure homogeneous absorption at actual path length, NOT geometry thickness.
/// Zero reference depth or zero reference color is intentionally outside this
/// candidate until the pinned upstream boundary policy is qualified.
pub fn beer_lambert(color:[f64;3],depth_mm:f64,path_mm:f64)->Result<[f64;3],Diagnostic>{
 if !depth_mm.is_finite()||depth_mm<=0.0||!path_mm.is_finite()||path_mm<0.0||color.iter().any(|c|!c.is_finite()||*c<=0.0||*c>1.0){return Err(fail("transmission_depth","Positive attenuation reference distance and color; nonnegative actual path required"))}
 if path_mm==0.0{return Ok([1.0;3])}
 let ratio=path_mm/depth_mm;if !ratio.is_finite(){return Err(fail("transmission_depth","Reference path ratio overflow"))}Ok(color.map(|c|if c==1.0{1.0}else{(c.ln()*ratio).exp()}))
}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct OpticalSample{
 pub interface:Interface,pub thin_walled:bool,pub coverage:f64,pub hole_power:f64,pub reflected_power:f64,pub transmitted_power:f64,pub medium_attenuation:[f64;3],pub transmitted_after_path:[f64;3],pub absorbed_after_path:[f64;3],pub reflected_direction:[f64;3],pub transmitted_direction:Option<[f64;3]>,pub hole_direction:[f64;3],pub actual_path_mm:f64,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="SCREAMING_SNAKE_CASE")]
pub enum EventKind{Hole,Reflect,Transmit}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct OpticalEvent{pub kind:EventKind,pub event_probability:f64,pub direction:[f64;3],pub conditional_power:[f64;3]}
impl OpticalSample{
 /// Sample physical power branches. Variates are independent and half-open.
 /// This is not a radiance transport estimator: the eta Jacobian, path PDFs,
 /// ray offsets and medium stack belong to the eventual integrator.
 pub fn sample_event(&self,coverage_u:f64,interface_u:f64)->Result<OpticalEvent,Diagnostic>{
  if !coverage_u.is_finite()||!(0.0..1.0).contains(&coverage_u)||!interface_u.is_finite()||!(0.0..1.0).contains(&interface_u){return Err(fail("sample","Expected independent half-open unit variates"))}
  if coverage_u>=self.coverage{return Ok(OpticalEvent{kind:EventKind::Hole,event_probability:self.hole_power,direction:self.hole_direction,conditional_power:[1.0;3]})}
  if interface_u<self.reflected_power/self.coverage||self.transmitted_power==0.0{return Ok(OpticalEvent{kind:EventKind::Reflect,event_probability:self.reflected_power,direction:self.reflected_direction,conditional_power:[1.0;3]})}
  Ok(OpticalEvent{kind:EventKind::Transmit,event_probability:self.transmitted_power,direction:self.transmitted_direction.ok_or_else(||fail("sample","Missing refraction direction"))?,conditional_power:self.medium_attenuation})
 }
}
impl PreparedDielectric{
 pub fn admit(bundle:PropertyBundle)->Result<Self,Diagnostic>{bundle.require_exact(&REQUIRED)?;
  // Selected reference family only: one ideal neutral dielectric, no other
  // closure/lobe implied by missing properties. Not a complete OpenPBR material.
  if number(&bundle,"base_weight")?!=1.0||number(&bundle,"base_metalness")?!=0.0||number(&bundle,"specular_weight")?!=1.0||rgb(&bundle,"specular_color")?!=[1.0;3]||number(&bundle,"specular_roughness")?!=0.0||number(&bundle,"transmission_weight")?!=1.0{return Err(fail("inputs","Only neutral smooth full-transmission dielectric reference is executable"))}
  let ior=number(&bundle,"specular_ior")?;let opacity=number(&bundle,"geometry_opacity")?;let color=rgb(&bundle,"transmission_color")?;let depth_mm=number(&bundle,"transmission_depth")?;let thin=bool_value(&bundle,"geometry_thin_walled")?;
  if !eta(ior){return Err(fail("specular_ior","Numerical reference IOR range exceeded"))}beer_lambert(color,depth_mm,0.0)?;
  if thin&&color!=[1.0;3]{return Err(fail("transmission_color","Absorbing thin sheet needs a separate qualified thickness policy"))}Ok(Self{bundle,ior,opacity,color,depth_mm,thin})
 }
 pub fn bundle(&self)->&PropertyBundle{&self.bundle}
 pub(crate) fn transport_parameters(&self)->(f64,f64,[f64;3],f64,bool){(self.ior,self.opacity,self.color,self.depth_mm,self.thin)}
 /// `external_ior` is the medium outside the object, not an assumed global air.
 /// Local incident vector is (sin(theta),0,-cos(theta)); N faces incidence.
 pub fn evaluate(&self,external_ior:f64,entering:bool,cosine:f64,path_mm:f64)->Result<OpticalSample,Diagnostic>{
  if self.thin&&(!entering||path_mm!=0.0){return Err(fail("thin_walled","Lossless symmetric sheet is a single event with zero bulk path"))}
  let (eta_i,eta_t)=if entering{(external_ior,self.ior)}else{(self.ior,external_ior)};
  let interface=dielectric_interface(cosine,eta_i,eta_t)?;
  let attenuation=beer_lambert(self.color,self.depth_mm,path_mm)?;
  // Incoherent lossless parallel sheet in the same exterior medium on both
  // sides: sum internal reflections analytically. No phase/film interference.
  let f=interface.fresnel;let reflected=if self.thin{2.0*f/(1.0+f)}else{f};
  let transmitted_power=self.opacity*(1.0-reflected);let reflected_power=self.opacity*reflected;
  let sin=(1.0-cosine*cosine).max(0.0).sqrt();let incident=[sin,0.0,-cosine];
  let transmitted_direction=if transmitted_power==0.0{None}else if self.thin{Some(incident)}else{interface.cosine_transmitted.map(|ct|[(eta_i/eta_t)*sin,0.0,-ct])};
  let transmitted_after_path=attenuation.map(|a|transmitted_power*a);let absorbed_after_path=attenuation.map(|a|transmitted_power*(1.0-a));
  Ok(OpticalSample{interface,thin_walled:self.thin,coverage:self.opacity,hole_power:1.0-self.opacity,reflected_power,transmitted_power,medium_attenuation:attenuation,transmitted_after_path,absorbed_after_path,reflected_direction:[sin,0.0,cosine],transmitted_direction,hole_direction:incident,actual_path_mm:path_mm})
 }
 /// Optical response mixture for matching interface and medium. This is not
 /// a Property Blend; no average IOR or fabricated mixed-medium transition.
 pub fn mix(&self,other:&Self,weight:f64,external_ior:f64,entering:bool,cosine:f64,path_mm:f64)->Result<OpticalSample,Diagnostic>{
  if !weight.is_finite()||!(0.0..=1.0).contains(&weight){return Err(fail("mix","Expected unit mixture weight"))}
  if weight==0.0{return self.evaluate(external_ior,entering,cosine,path_mm)}if weight==1.0{return other.evaluate(external_ior,entering,cosine,path_mm)}
  if self.ior!=other.ior||self.thin!=other.thin||self.depth_mm!=other.depth_mm||self.color!=other.color{return Err(fail("mix","Different optical media require a qualified interface mixture"))}
  // These closure responses have identical conditional directions/attenuation.
  // Only coverage probabilities differ, so this exact mixture is closed.
  let mut mixed=self.clone();mixed.opacity=self.opacity*(1.0-weight)+other.opacity*weight;mixed.evaluate(external_ior,entering,cosine,path_mm)
 }
}
/// A mixture of lossless symmetric thin sheets in the SAME local incidence
/// frame. A selected branch retains its exact interface and identity. No bulk
/// boundary, interpolated IOR, continuous PDF, or GPU admission is implied.
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
struct SheetBranch{identity:String,weight:f64,sample:OpticalSample}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct ThinSheetMix{branches:[Option<SheetBranch>;2],event_masses:[f64;3],forward:[f64;3],reflected:[f64;3]}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct ThinSheetMixEvent{pub branch_index:usize,pub branch_identity:String,pub kind:EventKind,pub direction:[f64;3],pub conditional_event_mass:f64,pub joint_event_mass:f64,pub marginal_event_mass:f64,pub direction_mass:f64}
impl ThinSheetMix{
 /// Weight is the physical fraction of B. Exact endpoints require only the
 /// active sheet. Inactive solid branches are not evaluated. All active
 /// branches use one common exterior and one incidence normal by construction.
 pub fn evaluate(a:&PreparedDielectric,b:&PreparedDielectric,weight:f64,external_ior:f64,cosine:f64)->Result<Self,Diagnostic>{
  if !weight.is_finite()||!(0.0..=1.0).contains(&weight){return Err(fail("mix","Expected unit mixture weight"))}
  if weight>0.0&&weight<1.0&&1.0-weight==1.0{return Err(fail("mix","Mixture branch interval is not representable"))}
  let mut branches:[Option<SheetBranch>;2]=[None,None];let mut event_masses=[0.0;3];
  let mut forward=[0.0;3];let mut reflected=[0.0;3];
  for (i,(model,w)) in [(a,1.0-weight),(b,weight)].into_iter().enumerate(){
   if w==0.0{continue}
   if !model.thin{return Err(fail("mix","Active solid medium requires an independent boundary and medium-stack policy"))}
   let sample=model.evaluate(external_ior,true,cosine,0.0)?;
   forward=sample.hole_direction;reflected=sample.reflected_direction;
   for (k,mass) in [sample.hole_power,sample.reflected_power,sample.transmitted_power].into_iter().enumerate(){
    let joint=w*mass;if mass>0.0&&joint==0.0{return Err(fail("mix","Mixture mass underflow"))}event_masses[k]+=joint;
   }
   branches[i]=Some(SheetBranch{identity:model.bundle().identity()?,weight:w,sample});
  }
  if !near(event_masses.iter().sum::<f64>(),1.0){return Err(fail("mix","Mixture does not conserve power"))}
  Ok(Self{branches,event_masses,forward,reflected})
 }
 /// Order is hole, reflection, transmission (semantic delta events). Hole and
 /// thin transmission share the forward direction, but not event identity.
 pub fn event_masses(&self)->[f64;3]{self.event_masses}
 pub fn sample_event(&self,mix_u:f64,coverage_u:f64,interface_u:f64)->Result<ThinSheetMixEvent,Diagnostic>{
  if !mix_u.is_finite()||!(0.0..1.0).contains(&mix_u){return Err(fail("mix","Expected independent half-open mixture variate"))}
  let i=if mix_u<self.branches[0].as_ref().map_or(0.0,|x|x.weight){0}else{1};
  let branch=self.branches[i].as_ref().ok_or_else(||fail("mix","Selected absent branch"))?;
  let event=branch.sample.sample_event(coverage_u,interface_u)?;
  let k=match event.kind{EventKind::Hole=>0,EventKind::Reflect=>1,EventKind::Transmit=>2};
  let joint=branch.weight*event.event_probability;
  if joint<=0.0||!joint.is_finite(){return Err(fail("mix","Invalid selected delta mass"))}
  let direction_mass=if self.forward==self.reflected{1.0}else if k==1{self.event_masses[1]}else{self.event_masses[0]+self.event_masses[2]};
  Ok(ThinSheetMixEvent{branch_index:i,branch_identity:branch.identity.clone(),kind:event.kind,direction:event.direction,conditional_event_mass:event.event_probability,joint_event_mass:joint,marginal_event_mass:self.event_masses[k],direction_mass})
 }
}
fn sheet_mix_proof()->Result<Value,Diagnostic>{
 let a=fixture(1.0,1.5,true,[1.0;3],10.0)?;let b=fixture(0.25,2.0,true,[1.0;3],10.0)?;
 let mixture=ThinSheetMix::evaluate(&a,&b,0.4,1.0,1.0)?;
 let expected=[0.3,0.6*(2.0/26.0)+0.4*0.25*0.2,0.6*(24.0/26.0)+0.4*0.25*0.8];
 if !mixture.event_masses().into_iter().zip(expected).all(|(x,y)|near(x,y)){return Err(fail("mix","Independent sheet mixture oracle mismatch"))}
 let events=[mixture.sample_event(0.1,0.1,0.01)?,mixture.sample_event(0.9,0.9,0.5)?,mixture.sample_event(0.9,0.1,0.5)?];
 Ok(json!({"scope":"CPU_DELTA_MIX_NOT_SCENE","mixture":mixture,"expectedMasses":expected,"events":events}))
}
/// Native reference preparation on the existing Material DTO, not ordinary
/// prepare_inputs/render admission. Never calls or changes legacy rendering.
pub fn prepare_reference(m:&Material)->Result<PreparedDielectric,Diagnostic>{PreparedDielectric::admit(PropertyBundle::from_material(m)?)}
pub(crate) fn fixture(opacity:f64,ior:f64,thin:bool,color:[f64;3],depth:f64)->Result<PreparedDielectric,Diagnostic>{
 let values=BTreeMap::from([
  ("base_weight".into(),json!(1.0)),("base_metalness".into(),json!(0.0)),("specular_weight".into(),json!(1.0)),("specular_color".into(),json!([1.0,1.0,1.0])),("specular_roughness".into(),json!(0.0)),("specular_ior".into(),json!(ior)),("transmission_weight".into(),json!(1.0)),("transmission_color".into(),json!(color)),("transmission_depth".into(),json!(depth)),("geometry_opacity".into(),json!(opacity)),("geometry_thin_walled".into(),json!(thin)),
 ]);let m=Material{contract:"rw.material/1.0".into(),material_id:"user:optical-reference".into(),name:"MG02".into(),model:"openpbr_surface".into(),model_version:"1.1.2".into(),profile:"rw.openpbr.surface/1".into(),working_color_space:"linear-srgb".into(),inputs:values.into_iter().map(|(id,value):(String,Value)|(id,json!({"kind":"constant","value":value}))).collect(),textures:BTreeMap::new(),mappings:BTreeMap::new(),extensions:BTreeMap::new()};prepare_reference(&m)
}
fn near(a:f64,b:f64)->bool{(a-b).abs()<=1e-10}
fn conserved(s:&OpticalSample)->bool{(0..3).all(|i|near(s.hole_power+s.reflected_power+s.transmitted_after_path[i]+s.absorbed_after_path[i],1.0))}
/// MG02 uses the same native preparation and execution, no scene mutation.
/// Report includes exact actual values and independent analytic expectations.
pub fn diagnostic_report(request:&Value)->Result<Value,Diagnostic>{
 let obj=request.as_object().filter(|o|o.len()==1).ok_or_else(||fail("request","Expected one variant"))?;let variant=obj.get("variant").and_then(Value::as_str).ok_or_else(||fail("request","Missing variant"))?;
 let (model,cosine,entering,path,expected_r,expected_h,expected_a)=match variant{
  "CLEAR"=>(fixture(1.0,1.5,false,[1.0;3],10.0)?,1.0,true,0.0,0.04,0.0,[1.0;3]),
  "CUTOUT"=>(fixture(0.0,1.5,false,[1.0;3],10.0)?,0.8,true,0.0,0.0,1.0,[1.0;3]),
  "COVERAGE"=>(fixture(0.25,1.5,false,[1.0;3],10.0)?,1.0,true,0.0,0.01,0.75,[1.0;3]),
  "ABSORPTION"=>(fixture(1.0,1.5,false,[0.5,0.8,1.0],10.0)?,1.0,true,20.0,0.04,0.0,[0.25,0.64,1.0]),
  "TIR"=>(fixture(1.0,1.5,false,[1.0;3],10.0)?,0.5,false,0.0,1.0,0.0,[1.0;3]),
  "THIN_SHEET"=>(fixture(1.0,1.5,true,[1.0;3],10.0)?,1.0,true,0.0,2.0/26.0,0.0,[1.0;3]),
  "MATCHED_IOR"=>(fixture(1.0,1.0,false,[1.0;3],10.0)?,0.0,true,0.0,0.0,0.0,[1.0;3]),
  _=>return Err(fail("variant","Unknown MG02 variant")),
 };
 let sample=model.evaluate(1.0,entering,cosine,path)?;if !conserved(&sample)||!near(sample.reflected_power,expected_r)||!near(sample.hole_power,expected_h)||!(0..3).all(|i|near(sample.medium_attenuation[i],expected_a[i])){return Err(fail("oracle","Optical analytic reference mismatch"))}
 let mut rows=Vec::new();for d in PROPERTIES{rows.push(json!({"descriptor":d,"existingSixSlot":crate::surface_profile::existing_input_semantic(d.id).is_some()}));}
 let events=[sample.sample_event(0.125,0.01)?,sample.sample_event(0.125,0.5)?,sample.sample_event(0.875,0.5)?];
 let packet=crate::property_transport::PropertyPacket::from_bundles(&[model.bundle().clone()],crate::property_transport::Target::SmoothOpticalDiagnostic,crate::property_transport::ROW_BYTES)?;
 let path_proof=path_diagnostic()?;
 let mut report=json!({"propertyTransport":packet.receipt(),"pathProof":path_proof,"schema":"rw.material.opticalDiagnostic/1","fixture":"MG02","scope":"CPU_REFERENCE_NOT_GPU","gpuVisualStatus":"NOT_EXECUTED","status":"PASS","variant":variant,"propertyCount":PROPERTIES.len(),"descriptors":rows,"bundle":model.bundle(),"bundleIdentity":model.bundle().identity()?,"sample":sample,"expected":{"reflectedPower":expected_r,"holePower":expected_h,"mediumAttenuation":expected_a},"energyConserved":true,"events":events});
 if variant=="THIN_SHEET"{report["closureMixProof"]=sheet_mix_proof()?;}
 Ok(report)
}
/// Independent deterministic two-shell sequence. No scene intersection claim.
fn path_diagnostic()->Result<Value,Diagnostic>{
 let outer=fixture(1.,1.5,false,[0.5,0.8,1.],10.)?;let inner=fixture(1.,1.33,false,[1.;3],10.)?;
 let mut path=crate::optical_path::PathState::new([0.,0.,-1.],1.)?;let en=[0.,0.,1.];let ex=[0.,0.,-1.];
 let steps=[path.step(&outer,"outer",en,0.,0.1,0.9)?,path.step(&inner,"inner",en,10.,0.1,0.9)?,path.step(&inner,"inner",ex,100.,0.1,0.9)?,path.step(&outer,"outer",ex,10.,0.1,0.9)?];
 path.require_exterior()?;let actual=path.weight();let expected=[0.25,0.64,1.];if !(0..3).all(|i|near(actual[i],expected[i])){return Err(fail("path","Nested medium oracle mismatch"))}
 Ok(json!({"scope":"CPU_DELTA_PATH_NOT_SCENE","fixture":"NESTED_MEDIA","steps":steps,"finalDepth":path.depth(),"radianceWeight":actual,"expectedRadianceWeight":expected}))
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn registry_presence_domains_and_no_implicit_defaults(){
  let ids=PROPERTIES.iter().map(|d|d.id).collect::<std::collections::BTreeSet<_>>();assert_eq!(ids.len(),41);assert_eq!(PROPERTIES.iter().filter(|d|crate::surface_profile::existing_input_semantic(d.id).is_some()).count(),6);for slot in crate::material_ir::Slot::ALL{assert!(crate::surface_profile::existing_input_semantic(slot.id()).is_some());}
  let a=PropertyBundle::from_constants(&BTreeMap::from([("geometry_opacity".into(),json!(0.0))])).unwrap();let b=PropertyBundle::default();assert_ne!(a.identity().unwrap(),b.identity().unwrap());assert_eq!(a.get("geometry_opacity"),Some(UniformValue::Number(0.0)));assert!(b.get("geometry_opacity").is_none());
  let v=|id:&str,value:Value|PropertyBundle::from_constants(&BTreeMap::from([(id.into(),value)]));assert!(v("geometry_thin_walled",json!(1)).is_err());assert!(v("geometry_normal",json!([0,0,1])).is_err());assert!(v("geometry_normal",json!({"frame":"explicit-world-direction","value":[0,0,1]})).is_ok());assert!(v("emission_color",json!([100,2,0])).is_ok());assert!(v("specular_ior",json!(1.5)).is_ok());assert!(v("transmission_depth",json!(200)).is_ok());assert!(v("geometry_opacity",json!(1.1)).is_err());assert!(v("bogus",json!(0)).is_err());
  let c=v("geometry_opacity",json!(1.0)).unwrap();assert!(a.combine(&c).is_err());assert_eq!(a.blend(&c,0.25).unwrap().get("geometry_opacity"),Some(UniformValue::Number(0.25)));let d=v("specular_ior",json!(1.5)).unwrap();let merged=a.combine(&d).unwrap();assert_eq!(merged.select(&["geometry_opacity"]).unwrap(),a);assert!(merged.select(&["geometry_opacity","geometry_opacity"]).is_err());assert_eq!(merged.override_values(&c).unwrap().get("geometry_opacity"),Some(UniformValue::Number(1.0)));assert!(a.override_values(&d).is_err());assert!(d.blend(&v("specular_ior",json!(1.6)).unwrap(),0.5).is_err());
 }
 #[test]fn exact_fresnel_snell_and_tir(){let i=dielectric_interface(1.0,1.0,1.5).unwrap();assert!(near(i.fresnel,0.04));let i=dielectric_interface(0.5,1.0,1.5).unwrap();let ct=i.cosine_transmitted.unwrap();assert!(near(1.5*(1.0-ct*ct).sqrt(),0.75f64.sqrt()));assert!(dielectric_interface(0.5,1.5,1.0).unwrap().total_internal_reflection);assert_eq!(dielectric_interface(0.0,1.0,1.0).unwrap().fresnel,0.0);assert!(dielectric_interface(1.1,1.0,1.5).is_err());assert!(dielectric_interface(1.0,0.0,1.5).is_err());}
 #[test]fn coverage_is_not_transmission_and_absorption_uses_real_path(){let a=fixture(0.0,1.5,false,[0.5,0.8,1.0],10.0).unwrap();let s=a.evaluate(1.0,true,0.8,20.0).unwrap();assert_eq!(s.hole_power,1.0);assert_eq!(s.transmitted_power,0.0);assert!(s.transmitted_direction.is_none());assert!(conserved(&s));let a=fixture(1.0,1.5,false,[0.5,0.8,1.0],10.0).unwrap();let s=a.evaluate(1.0,true,1.0,20.0).unwrap();assert_eq!(s.hole_power,0.0);assert!(near(s.transmitted_after_path[0],0.24));assert!(near(s.medium_attenuation[1],0.64));assert!(conserved(&s));assert!(beer_lambert([0.0,1.0,1.0],10.0,0.0).is_err());assert!(beer_lambert([1.0;3],0.0,1.0).is_err());}
 #[test]fn thin_plate_and_mix_endpoints(){let a=fixture(1.0,1.5,true,[1.0;3],10.0).unwrap();let s=a.evaluate(1.0,true,1.0,0.0).unwrap();assert!(near(s.reflected_power,2.0/26.0));assert!(conserved(&s));assert_eq!(s.transmitted_direction,Some([0.0,0.0,-1.0]));assert!(a.evaluate(1.0,true,1.0,1.0).is_err());assert!(fixture(1.0,1.5,true,[0.5,1.0,1.0],10.0).is_err());let b=fixture(0.0,1.5,true,[1.0;3],10.0).unwrap();let m=a.mix(&b,0.25,1.0,true,1.0,0.0).unwrap();assert!(near(m.hole_power,0.25));assert!(near(m.reflected_power,s.reflected_power*0.75));assert!(conserved(&m));let c=fixture(1.0,1.4,true,[1.0;3],10.0).unwrap();assert!(a.mix(&c,0.5,1.0,true,1.0,0.0).is_err());assert!(a.mix(&c,0.0,1.0,true,1.0,0.0).is_ok());}
 #[test]fn stratified_event_power_matches_analytic_fractions(){let s=fixture(0.25,1.5,false,[0.5,0.8,1.0],10.0).unwrap().evaluate(1.0,true,1.0,20.0).unwrap();let mut counts=[0usize;3];let mut transmitted=[0.0;3];for c in 0..100{for i in 0..100{let e=s.sample_event((c as f64+0.5)/100.0,(i as f64+0.5)/100.0).unwrap();match e.kind{EventKind::Hole=>counts[0]+=1,EventKind::Reflect=>counts[1]+=1,EventKind::Transmit=>{counts[2]+=1;for k in 0..3{transmitted[k]+=e.conditional_power[k]/10000.0;}}}}}assert_eq!(counts,[7500,100,2400]);for k in 0..3{assert!(near(transmitted[k],s.transmitted_after_path[k]));}assert!(s.sample_event(1.0,0.0).is_err());assert!(s.sample_event(0.0,f64::NAN).is_err());}
 #[test]fn s203_thin_sheet_closure_mixture_keeps_measures_and_identities(){
  let a=fixture(1.0,1.5,true,[1.0;3],10.0).unwrap();let b=fixture(0.25,2.0,true,[1.0;3],10.0).unwrap();
  let proof=sheet_mix_proof().unwrap();assert_eq!(proof["scope"],"CPU_DELTA_MIX_NOT_SCENE");
  let m=ThinSheetMix::evaluate(&a,&b,0.4,1.0,1.0).unwrap();let p=m.event_masses();assert!(near(p[0],0.3));assert!(near(p[1],0.6*2.0/26.0+0.02));assert!(near(p.iter().sum(),1.0));
  let r=m.sample_event(0.1,0.1,0.01).unwrap();assert_eq!(r.kind,EventKind::Reflect);assert_eq!(r.branch_identity,a.bundle().identity().unwrap());assert!(near(r.joint_event_mass,0.6*2.0/26.0));assert!(near(r.direction_mass,p[1]));
  let h=m.sample_event(0.9,0.9,0.5).unwrap();let t=m.sample_event(0.9,0.1,0.5).unwrap();assert_eq!(h.kind,EventKind::Hole);assert_eq!(t.kind,EventKind::Transmit);assert_eq!(t.branch_identity,b.bundle().identity().unwrap());assert_eq!(h.direction,t.direction);assert!(near(h.direction_mass,p[0]+p[2]));assert!(near(t.direction_mass,h.direction_mass));assert!(near(t.marginal_event_mass,p[2]));
  let solid=fixture(1.0,1.5,false,[1.0;3],10.0).unwrap();assert!(ThinSheetMix::evaluate(&a,&solid,0.5,1.0,1.0).is_err());assert!(ThinSheetMix::evaluate(&a,&solid,1.0,1.0,1.0).is_err());
  let endpoint=ThinSheetMix::evaluate(&a,&solid,0.0,1.0,1.0).unwrap();assert!(endpoint.branches[1].is_none());assert_eq!(endpoint.event_masses(),[0.0,a.evaluate(1.0,true,1.0,0.0).unwrap().reflected_power,a.evaluate(1.0,true,1.0,0.0).unwrap().transmitted_power]);
  let reverse=ThinSheetMix::evaluate(&solid,&b,1.0,1.0,1.0).unwrap();assert_eq!(reverse.sample_event(0.0,0.9,0.5).unwrap().branch_index,1);
  let grazing=ThinSheetMix::evaluate(&a,&b,0.4,1.0,0.0).unwrap();assert_eq!(grazing.sample_event(0.1,0.1,0.5).unwrap().direction_mass,1.0);
  assert!(m.sample_event(1.0,0.0,0.0).is_err());assert!(m.sample_event(0.0,f64::NAN,0.0).is_err());assert!(ThinSheetMix::evaluate(&a,&b,f64::NAN,1.0,1.0).is_err());assert!(ThinSheetMix::evaluate(&a,&b,1e-20,1.0,1.0).is_err());assert!(ThinSheetMix::evaluate(&a,&b,0.5,1.0,1.1).is_err());
  let mut counts=[0usize;3];for i in 0..10{for j in 0..20{for k in 0..260{let e=m.sample_event((i as f64+0.5)/10.0,(j as f64+0.5)/20.0,(k as f64+0.5)/260.0).unwrap();counts[match e.kind{EventKind::Hole=>0,EventKind::Reflect=>1,EventKind::Transmit=>2}]+=1;}}}
  for k in 0..3{assert!((counts[k] as f64/52000.0-p[k]).abs()<1e-10);}
  assert_eq!(diagnostic_report(&json!({"variant":"THIN_SHEET"})).unwrap()["closureMixProof"]["scope"],"CPU_DELTA_MIX_NOT_SCENE");
 }
 #[test]fn diagnostic_variants_and_strict_admission(){for v in ["CLEAR","CUTOUT","COVERAGE","ABSORPTION","TIR","THIN_SHEET","MATCHED_IOR"]{let r=diagnostic_report(&json!({"variant":v})).unwrap();assert_eq!(r["status"],"PASS");assert_eq!(r["gpuVisualStatus"],"NOT_EXECUTED");}assert!(diagnostic_report(&json!({"variant":"BAD"})).is_err());assert!(diagnostic_report(&json!({"variant":"CLEAR","extra":0})).is_err());let a=fixture(1.0,1.5,false,[1.0;3],10.0).unwrap();assert!(PreparedDielectric::admit(a.bundle().select(&["specular_ior"]).unwrap()).is_err());}
}
