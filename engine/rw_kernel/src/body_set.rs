//! Typed multi-body result of a Construction DAG. This is semantic geometry, not a Boolean union.
//! Each body retains a stable UID, local placement and independent material bindings.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use crate::provider_registry::GeometrySource;

pub const BODY_SET_DATA:&str="rw.data.geometry.body_set";
pub const BODY_SET_CONTRACT:&str="rw.geometry.body_set/0.1";
fn default_visible()->bool{true}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(rename_all="camelCase")]
pub struct BodyRecord {
 pub body_uid:String,
 pub name:String,
 pub geometry:GeometrySource,
 #[serde(default)] pub position:[f64;3],
 #[serde(default="default_visible")] pub visible:bool,
 #[serde(default)] pub material_bindings:Vec<Value>,
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(rename_all="camelCase")]
pub struct BodySet {
 pub contract:String,
 pub bodies:Vec<BodyRecord>,
}
impl BodySet {
 pub fn new(bodies:Vec<BodyRecord>)->Result<Self,String>{let out=Self{contract:BODY_SET_CONTRACT.into(),bodies};out.validate()?;Ok(out)}
 pub fn validate(&self)->Result<(),String>{
  if self.contract!=BODY_SET_CONTRACT {return Err("BODY_SET_CONTRACT_UNSUPPORTED".into())}
  if self.bodies.is_empty()||self.bodies.len()>64{return Err("BODY_SET_COUNT_INVALID".into())}
  let mut ids=BTreeSet::new();
  for body in &self.bodies {
   if body.body_uid.is_empty()||body.body_uid.len()>128||!ids.insert(body.body_uid.as_str()){return Err("BODY_UID_DUPLICATE_OR_INVALID".into())}
   if body.position.iter().any(|v|!v.is_finite()||v.abs()>1e8){return Err("BODY_TRANSFORM_INVALID".into())}
   if body.geometry.dimensions.iter().any(|v|!v.is_finite()||*v<=0.||*v>1e8){return Err("BODY_GEOMETRY_INVALID".into())}
  }
  Ok(())
 }
 pub fn bounds(&self)->[f64;3]{
  let mut lo=[f64::INFINITY;3];let mut hi=[f64::NEG_INFINITY;3];
  for b in self.bodies.iter().filter(|b|b.visible){for a in 0..3{
   let h=b.geometry.dimensions[a]*0.5;
   lo[a]=lo[a].min(b.position[a]-h);hi[a]=hi[a].max(b.position[a]+h);
  }}
  if lo[0].is_infinite(){[1.,1.,1.]}else{[hi[0]-lo[0],hi[1]-lo[1],hi[2]-lo[2]]}
 }
}
#[cfg(test)]mod tests{
 use super::*;
 fn body(uid:&str)->BodyRecord{BodyRecord{body_uid:uid.into(),name:uid.into(),geometry:GeometrySource{kind:"box".into(),dimensions:[10.,10.,10.],asset_id:None,profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive:None},position:[0.;3],visible:true,material_bindings:vec![]}}
 #[test]fn ids_are_semantic_and_unique(){assert!(BodySet::new(vec![body("x"),body("x")]).is_err());let mut b=body("b");b.position=[20.,0.,0.];let s=BodySet::new(vec![body("a"),b]).unwrap();assert_eq!(s.bounds(),[30.,10.,10.]);assert_eq!(serde_json::from_value::<BodySet>(serde_json::to_value(&s).unwrap()).unwrap(),s);}
}
