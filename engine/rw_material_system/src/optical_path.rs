//! Smooth delta path transport candidate. The renderer must supply the actual
//! segment length and outward geometric boundary normal and a stable closed
//! shell instance identity. No mesh intersection, scene visibility, shadow,
//! rough BSDF, overlapping volumes or reconstructed guide claim.
use crate::{contracts::Diagnostic,optical_reference::{beer_lambert,PreparedDielectric,EventKind}};
use serde::Serialize;
const MAX_MEDIA:usize=8;
fn fail(path:&str,msg:&str)->Diagnostic{crate::diagnostic("RW_PBR_OPTICAL_PATH",path,msg)}
fn dot(a:[f64;3],b:[f64;3])->f64{(0..3).map(|i|a[i]*b[i]).sum()}
fn unit(v:[f64;3])->bool{v.iter().all(|n|n.is_finite())&&(dot(v,v)-1.).abs()<=1e-8}
#[derive(Clone,Debug)]
struct Medium{boundary:String,identity:String,ior:f64,color:[f64;3],depth_mm:f64}
#[derive(Clone,Debug)]
pub struct PathState{direction:[f64;3],ambient_ior:f64,media:Vec<Medium>,radiance_weight:[f64;3]}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Step{pub kind:EventKind,pub event_probability:f64,pub delta:bool,pub eta_incident:f64,pub eta_transmitted:f64,pub radiance_eta_factor:f64,pub segment_attenuation:[f64;3],pub direction:[f64;3],pub radiance_weight:[f64;3],pub depth_before:usize,pub depth_after:usize}
impl PathState{
 pub fn new(direction:[f64;3],ambient_ior:f64)->Result<Self,Diagnostic>{if !unit(direction)||!ambient_ior.is_finite()||!(1e-4..=1e4).contains(&ambient_ior){return Err(fail("path","Expected unit direction and valid ambient IOR"))}Ok(Self{direction,ambient_ior,media:Vec::new(),radiance_weight:[1.;3]})}
 pub fn direction(&self)->[f64;3]{self.direction}
 pub fn depth(&self)->usize{self.media.len()}
 pub fn weight(&self)->[f64;3]{self.radiance_weight}
 pub fn current_ior(&self)->f64{self.media.last().map_or(self.ambient_ior,|m|m.ior)}
 pub fn segment_attenuation(&self,length_mm:f64)->Result<[f64;3],Diagnostic>{if !length_mm.is_finite()||length_mm<0.{return Err(fail("segment","Actual nonnegative length in mm required"))}match self.media.last(){Some(m)=>beer_lambert(m.color,m.depth_mm,length_mm),None=>Ok([1.;3])}}
 /// Path sampling is in radiance convention, with discrete delta-event mass
 /// (not a solid-angle PDF). Fresnel/coverage factors cancel their own sampling
 /// probabilities. Transmission across a solid interface retains (eta_i/eta_t)^2.
 /// Absorption is applied to the segment in the *incident* medium, not to the
 /// material at the hit. Reflection, holes and thin sheets do not push/pop.
 pub fn step(&mut self,model:&PreparedDielectric,boundary:&str,outward_normal:[f64;3],segment_mm:f64,coverage_u:f64,interface_u:f64)->Result<Step,Diagnostic>{
  if boundary.is_empty()||boundary.len()>256||boundary.chars().any(char::is_control)||!unit(outward_normal){return Err(fail("boundary","Stable shell instance identity and unit geometric normal required"))}
  let (ior,opacity,color,depth_mm,thin)=model.transport_parameters();
  let signed=dot(self.direction,outward_normal);if !thin&&signed.abs()<1e-10{return Err(fail("boundary","Ambiguous grazing solid boundary"))}
  // Partial coverage on a solid shell can leave inconsistent topology. Until
  // the scene contract proves matching entry/exit coverage, reject it.
  if !thin&&opacity!=1.0{return Err(fail("coverage","Solid medium requires full coverage; use lossless thin sheet for independent holes"))}
  let entering=signed<=0.;let identity=model.bundle().identity()?;let depth_before=self.media.len();
  let external=if thin{self.current_ior()}else if entering{
   if self.media.iter().any(|m|m.boundary==boundary){return Err(fail("boundary","Duplicate solid entry"))}self.current_ior()
  }else{
   let top=self.media.last().ok_or_else(||fail("boundary","Exit without matching medium"))?;
   if top.boundary!=boundary||top.identity!=identity{return Err(fail("boundary","Non-LIFO exit or changed material"))}
   if depth_before>1{self.media[depth_before-2].ior}else{self.ambient_ior}
  };
  let sample=model.evaluate(external,if thin{true}else{entering},signed.abs().min(1.),0.)?;
  let event=sample.sample_event(coverage_u,interface_u)?;
  let segment_attenuation=self.segment_attenuation(segment_mm)?;
  let n=outward_normal.map(|x|if entering{x}else{-x});let c=-dot(self.direction,n);
  let ei=sample.interface.eta_incident;let et=sample.interface.eta_transmitted;
  let direction=match event.kind{
   EventKind::Hole=>self.direction,
   EventKind::Reflect=>std::array::from_fn(|i|self.direction[i]+2.*c*n[i]),
   EventKind::Transmit if thin=>self.direction,
   EventKind::Transmit=>{let ct=sample.interface.cosine_transmitted.ok_or_else(||fail("direction","Missing refraction direction"))?;std::array::from_fn(|i|(ei/et)*(self.direction[i]+c*n[i])-ct*n[i])},
  };
  if !unit(direction)||event.event_probability<=0.||!event.event_probability.is_finite(){return Err(fail("event","Degenerate delta event"))}
  let transition=event.kind==EventKind::Transmit&&!thin;
  if transition&&entering&&depth_before>=MAX_MEDIA{return Err(fail("stack","Medium depth exceeded"))}
  let factor=if transition{(ei/et).powi(2)}else{1.};
  let weight=std::array::from_fn(|i|self.radiance_weight[i]*segment_attenuation[i]*factor);
  if weight.iter().any(|v|!v.is_finite()||*v<0.){return Err(fail("weight","Nonfinite radiance path weight"))}
  // Commit only after every validation, including segment and direction.
  if transition{if entering{self.media.push(Medium{boundary:boundary.into(),identity,ior,color,depth_mm});}else{self.media.pop();}}
  self.direction=direction;self.radiance_weight=weight;
  Ok(Step{kind:event.kind,event_probability:event.event_probability,delta:true,eta_incident:ei,eta_transmitted:et,radiance_eta_factor:factor,segment_attenuation,direction,radiance_weight:weight,depth_before,depth_after:self.media.len()})
 }
 /// A closed-shell diagnostic cannot claim a valid escape in a remaining medium.
 pub fn require_exterior(&self)->Result<(),Diagnostic>{if self.media.is_empty(){Ok(())}else{Err(fail("path","Unclosed medium stack"))}}
}
#[cfg(test)]mod tests{
 use super::*;use crate::optical_reference::fixture;
 fn glass(ior:f64)->PreparedDielectric{fixture(1.,ior,false,[0.5,0.8,1.],10.).unwrap()}
 #[test]fn nested_media_and_segment_absorption(){let a=glass(1.5);let b=fixture(1.,1.33,false,[1.;3],10.).unwrap();let mut p=PathState::new([0.,0.,-1.],1.).unwrap();let enter=[0.,0.,1.];let exit=[0.,0.,-1.];
 let x=p.step(&a,"outer",enter,5.,0.2,0.9).unwrap();assert_eq!(x.depth_after,1);assert!((x.radiance_eta_factor-1./2.25).abs()<1e-12);
 p.step(&b,"inner",enter,10.,0.2,0.9).unwrap();assert_eq!(p.depth(),2);assert_eq!(p.current_ior(),1.33);
 let x=p.step(&b,"inner",exit,100.,0.2,0.9).unwrap();assert_eq!(x.segment_attenuation,[1.;3]);assert_eq!(p.current_ior(),1.5);
 p.step(&a,"outer",exit,10.,0.2,0.9).unwrap();p.require_exterior().unwrap();for (actual,want) in p.weight().into_iter().zip([0.25,0.64,1.]){assert!((actual-want).abs()<1e-12);}}
 #[test]fn reflection_and_failed_exit_are_atomic(){let a=glass(1.5);let mut p=PathState::new([0.,0.,-1.],1.).unwrap();let s=p.step(&a,"a",[0.,0.,1.],0.,0.1,0.).unwrap();assert_eq!(s.kind,EventKind::Reflect);assert_eq!(p.depth(),0);assert_eq!(p.direction(),[0.,0.,1.]);let mut p=PathState::new([0.,0.,-1.],1.).unwrap();p.step(&a,"a",[0.,0.,1.],0.,0.1,0.9).unwrap();let w=p.weight();assert!(p.step(&a,"b",[0.,0.,-1.],10.,0.1,0.9).is_err());assert_eq!(p.weight(),w);assert_eq!(p.depth(),1);assert!(p.require_exterior().is_err());}
 #[test]fn thin_coverage_and_no_stack(){let a=fixture(0.25,1.5,true,[1.;3],10.).unwrap();let mut p=PathState::new([0.,0.,-1.],1.).unwrap();let s=p.step(&a,"sheet",[0.,0.,1.],0.,0.5,0.9).unwrap();assert_eq!(s.kind,EventKind::Hole);assert_eq!(s.event_probability,0.75);let s=p.step(&a,"sheet",[0.,0.,1.],0.,0.1,0.9).unwrap();assert_eq!(s.kind,EventKind::Transmit);assert_eq!(s.radiance_eta_factor,1.);assert_eq!(p.weight(),[1.;3]);p.require_exterior().unwrap();let a=fixture(0.25,1.5,false,[1.;3],10.).unwrap();assert!(p.step(&a,"solid",[0.,0.,1.],0.,0.1,0.9).is_err());}
 #[test]fn oblique_snell_and_tir_inside(){let a=glass(1.5);let mut p=PathState::new([0.75f64.sqrt(),0.,-0.5],1.).unwrap();p.step(&a,"a",[0.,0.,1.],0.,0.1,0.9).unwrap();assert!((p.direction()[0]-0.75f64.sqrt()/1.5).abs()<1e-12);let d=p.direction();let normal=[d[2],0.,-d[0]]; // exactly tangent is deliberately rejected
 assert!(p.step(&a,"a",normal,0.,0.1,0.9).is_err());let n=std::array::from_fn(|i|0.5*d[i]+0.75f64.sqrt()*normal[i]);let s=p.step(&a,"a",n,0.,0.1,0.99).unwrap();assert_eq!(s.kind,EventKind::Reflect);assert_eq!(p.depth(),1);}
}
