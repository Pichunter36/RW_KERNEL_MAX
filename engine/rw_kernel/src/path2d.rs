//! C2: canonical Path2D source. No second Curve2D evaluator, Boolean or Mesh builder.
//! Open trajectories are Curve2D output, explicitly not a Region2D.
use std::collections::{BTreeMap,BTreeSet};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use crate::expression::{Quantity,Dimension};
use crate::curve2d::{CurvePoint2D,PointBehavior,Curve2D,CurveSample2D,SampleOptions};

pub const CONTRACT:&str="RW_KERNEL_PATH2D_1.0";
pub const SEMANTIC_CONTRACT:&str="RW_KERNEL_PATH2D_1.1";
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct PathPointTreatment{
 pub kind:String,
 #[serde(default,skip_serializing_if="Option::is_none")] pub radius_mm:Option<Value>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub setback_mm:Option<Value>,
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct PathPoint2D{
 pub point_uid:String,pub u:Value,pub v:Value,
 pub treatment:PathPointTreatment,
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Path2D{
 pub contract:String,pub path_uid:String,pub units:String,pub coordinate_frame:String,
 pub closed:bool,pub points:Vec<PathPoint2D>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub shape:Option<crate::profile2d::SemanticShape2D>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub mirror:Option<crate::profile2d::MirrorRule>,
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ResolvedPath2D{
 pub path_uid:String,pub closed:bool,pub curve:Curve2D,pub points:Vec<CurveSample2D>,
}
pub fn default_path2d()->Path2D{
 let points=[(-40.,-20.,"sharp"),(-5.,15.,"smooth"),(30.,20.,"smooth"),(60.,-15.,"sharp")].iter().enumerate().map(|(i,(u,v,k))|PathPoint2D{
  point_uid:format!("path_point_{:04}",i+1),u:json!(u),v:json!(v),treatment:PathPointTreatment{kind:(*k).into(),radius_mm:None,setback_mm:None}
 }).collect();
 Path2D{contract:CONTRACT.into(),path_uid:"path_0001".into(),units:"mm".into(),coordinate_frame:"LOCAL_UV".into(),closed:false,points,shape:None,mirror:None}
}
pub fn validate_definition(p:&Path2D)->Result<(),String>{
 if !matches!(p.contract.as_str(),CONTRACT|SEMANTIC_CONTRACT)||p.shape.is_some()&&p.contract!=SEMANTIC_CONTRACT||p.units!="mm"||p.coordinate_frame!="LOCAL_UV"||p.path_uid.trim().is_empty(){return Err("PATH2D_CONTRACT_INVALID".into())}
 if p.shape.is_none()&&(p.points.len()<(if p.closed{3}else{2})||p.points.len()>256){return Err("PATH2D_POINT_COUNT".into())}
 if let Some(shape)=&p.shape{
  if !p.closed||!p.points.is_empty()||!matches!(shape.kind.as_str(),"circle"|"ellipse")||p.mirror.as_ref().is_some_and(|m|m.enabled){return Err("PATH2D_SEMANTIC_SHAPE_CONFLICT".into())}
  if shape.shape_uid.trim().is_empty()||shape.shape_uid==p.path_uid{return Err("PATH2D_SHAPE_UID".into())}
  for (_,v) in crate::profile2d::shape_fields(shape)?{if let Some(x)=v.as_f64(){if !x.is_finite(){return Err("PATH2D_SHAPE_NONFINITE".into())}}else{crate::expression::validate_ast(v)?;}}
 }
 let mut ids=BTreeSet::new();ids.insert(p.path_uid.as_str());
 if let Some(rule)=&p.mirror {
  if rule.rule_uid.trim().is_empty()||!matches!(rule.axis.as_str(),"U"|"V")||!ids.insert(rule.rule_uid.as_str()){return Err("PATH2D_MIRROR_RULE_INVALID".into())}
  if let Some(x)=rule.coordinate.as_f64(){if !x.is_finite(){return Err("PATH2D_MIRROR_COORDINATE_INVALID".into())}}
  else{crate::expression::validate_ast(&rule.coordinate)?;}
  if rule.enabled&&(p.closed||p.points.len()>128){return Err("PATH2D_MIRROR_OPEN_PATH_REQUIRED".into())}
 }
 for (i,point) in p.points.iter().enumerate() {
  if point.point_uid.is_empty()||!ids.insert(point.point_uid.as_str()){return Err("PATH2D_POINT_UID".into())}
  match point.treatment.kind.as_str(){
   "sharp"|"smooth"=>if point.treatment.radius_mm.is_some()||point.treatment.setback_mm.is_some(){return Err("PATH2D_POINT_FIELDS".into())},
   "fillet"=>if point.treatment.setback_mm.is_some()||!point.treatment.radius_mm.as_ref().is_some_and(crate::profile2d::is_valid_treatment_size){return Err("PATH2D_POINT_SIZE_INVALID".into())},
   "chamfer"=>if point.treatment.radius_mm.is_some()||!point.treatment.setback_mm.as_ref().is_some_and(crate::profile2d::is_valid_treatment_size){return Err("PATH2D_POINT_SIZE_INVALID".into())},
   _=>return Err("PATH2D_POINT_BEHAVIOR".into()),
  };
  if !p.closed&&(i==0||i==p.points.len()-1)&&matches!(point.treatment.kind.as_str(),"fillet"|"chamfer"){return Err("PATH2D_ENDPOINT_TREATMENT".into())}
  for value in [&point.u,&point.v]{
   if let Some(x)=value.as_f64(){if !x.is_finite()||x.abs()>1e9{return Err("PATH2D_NONFINITE".into())}}
   else{crate::expression::validate_ast(value)?;}
  }
 }
 Ok(())
}
fn coord(value:&Value,inputs:&BTreeMap<String,Quantity>)->Result<f64,String>{
 let evaluated=if let Some(n)=value.as_f64(){Quantity::length(n)?}else{crate::expression::evaluate(value,inputs)?};
 if evaluated.dimension!=Dimension::Length||!evaluated.value.is_finite()||evaluated.value.abs()>1e9{return Err("PATH2D_COORDINATE_DIMENSION".into())}Ok(evaluated.value)
}
pub fn resolve(path:&Path2D,inputs:&BTreeMap<String,Quantity>)->Result<ResolvedPath2D,String>{
 validate_definition(path)?;
 let mut authored=path.points.iter().map(|p|Ok(CurvePoint2D{
  point_uid:p.point_uid.clone(),u:coord(&p.u,inputs)?,v:coord(&p.v,inputs)?,
  behavior:if p.treatment.kind=="smooth"{PointBehavior::Smooth}else{PointBehavior::Sharp}
 })).collect::<Result<Vec<_>,String>>()?;
 if let Some(shape)=&path.shape{
  authored=crate::profile2d::resolve_shape(shape,inputs)?.into_iter().map(|p|CurvePoint2D{point_uid:p.point_uid,u:p.u,v:p.v,behavior:PointBehavior::Sharp}).collect();
 }
 let mut treatments=path.points.iter().map(|p|p.treatment.clone()).collect::<Vec<_>>();
 if path.shape.is_some(){treatments=authored.iter().map(|_|PathPointTreatment{kind:"sharp".into(),radius_mm:None,setback_mm:None}).collect();}
 if let Some(rule)=path.mirror.as_ref().filter(|r|r.enabled){
  let axis=coord(&rule.coordinate,inputs)?;
  let last=authored.last().ok_or("PATH2D_POINT_COUNT")?;
  let position=if rule.axis=="U"{last.u}else{last.v};
  if (axis-position).abs()>1e-6{return Err("PATH2D_MIRROR_SEAM_OFF_AXIS".into())}
  let original_count=authored.len();
  for index in (0..original_count-1).rev(){
   let mut point=authored[index].clone();point.point_uid.push_str(&format!("__mirror__{}",rule.rule_uid));
   if rule.axis=="U"{point.u=2.0*axis-point.u;}else{point.v=2.0*axis-point.v;}
   authored.push(point);treatments.push(treatments[index].clone());
  }
 }
 let with_treatments=treatments.iter().any(|p|matches!(p.kind.as_str(),"fillet"|"chamfer"));
 let curve=if with_treatments{
  let base=authored.iter().zip(&treatments).map(|(p,source)|crate::profile2d::ResolvedPoint{
   point_uid:p.point_uid.clone(),u:p.u,v:p.v,
   treatment:crate::profile2d::VertexTreatment{kind:source.kind.clone(),radius_mm:source.radius_mm.clone(),setback_mm:source.setback_mm.clone(),softness:None},
  }).collect::<Vec<_>>();
  let derived=crate::profile2d_point_behaviors::derive_curve_points(&base,path.closed,None,inputs)?;
  crate::curve2d::build_derived_curve2d(&derived,path.closed)?
 }else{crate::curve2d::build_curve2d(&authored,path.closed)?};
 let points=crate::curve2d::sample_curve2d(&curve,SampleOptions::default())?;
 Ok(ResolvedPath2D{path_uid:path.path_uid.clone(),closed:path.closed,curve,points})
}
pub fn remap_input_ports(path:&mut Path2D,ports:&BTreeMap<String,String>)->Result<(),String>{
 fn visit(v:&mut Value,ports:&BTreeMap<String,String>)->Result<(),String>{
  if let Some(m)=v.as_object_mut(){if let Some(Value::String(s))=m.get_mut("input"){
   *s=ports.get(s).ok_or("PATH2D_CLIPBOARD_INPUT_MISSING")?.clone();
  }if let Some(Value::Array(args))=m.get_mut("args"){for a in args{visit(a,ports)?}}}Ok(())
 }
 for point in &mut path.points{visit(&mut point.u,ports)?;visit(&mut point.v,ports)?;if let Some(v)=point.treatment.radius_mm.as_mut(){visit(v,ports)?;}if let Some(v)=point.treatment.setback_mm.as_mut(){visit(v,ports)?;}}if let Some(rule)=path.mirror.as_mut(){visit(&mut rule.coordinate,ports)?;}
 if let Some(shape)=path.shape.as_mut(){for field in [&mut shape.center_u,&mut shape.center_v,&mut shape.radius,&mut shape.radius_u,&mut shape.radius_v].into_iter().flatten(){visit(field,ports)?;}}
 validate_definition(path)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn semantic_circle_has_one_authored_center_and_radius_and_bound_port_remap(){
  let mut p=default_path2d();p.contract=SEMANTIC_CONTRACT.into();p.closed=true;p.points.clear();
  p.shape=Some(crate::profile2d::SemanticShape2D{shape_uid:"path_circle_1".into(),kind:"circle".into(),center_u:Some(json!(5.)),center_v:Some(json!(10.)),radius:Some(json!({"input":"port_r"})),radius_u:None,radius_v:None,width:None,height:None,sides:None,size:None,rotation:None,size_mode:None});
  let env=BTreeMap::from([("port_r".into(),Quantity::length(20.).unwrap())]);
  let out=resolve(&p,&env).unwrap();assert!(out.closed);assert!(out.points.len()>=16);assert!(p.points.is_empty());
  assert!((out.points[0].u-25.).abs()<1e-6);
  let mut paste=p.clone();remap_input_ports(&mut paste,&BTreeMap::from([("port_r".into(),"port_r2".into())])).unwrap();
  assert_eq!(paste.shape.unwrap().radius.unwrap(),json!({"input":"port_r2"}));
  let mut broken=p.clone();broken.contract=CONTRACT.into();assert_eq!(validate_definition(&broken).unwrap_err(),"PATH2D_CONTRACT_INVALID");
 }
 #[test]fn open_path_is_not_closed_region(){
  let authored=default_path2d();let result=resolve(&authored,&BTreeMap::new()).unwrap();
  assert!(!result.closed);assert_eq!(result.curve.segments.len(),3);
  assert_eq!(result.points.first().unwrap().point_uid,"path_point_0001");
  assert_eq!(result.points.last().unwrap().point_uid,"path_point_0004");
  assert!(result.points.iter().any(|p|p.point_uid=="path_point_0002"));
 }
 #[test]fn closed_path_is_still_a_path(){let mut p=default_path2d();p.closed=true;
  let r=resolve(&p,&BTreeMap::new()).unwrap();assert!(r.closed);assert_eq!(r.curve.segments.len(),4);
 }
 #[test]fn expression_and_dimension_validation(){let mut p=default_path2d();p.points[0].u=json!({"input":"port_0002"});
  let mut env=BTreeMap::new();env.insert("port_0002".into(),Quantity::length(14.).unwrap());
  assert_eq!(resolve(&p,&env).unwrap().points[0].u,14.);
  env.insert("port_0002".into(),Quantity::scalar(14.).unwrap());
  assert_eq!(resolve(&p,&env).unwrap_err(),"PATH2D_COORDINATE_DIMENSION");
 }
 #[test]fn h1_open_fillets_resolve_to_correct_tangencies(){
  let raw=include_str!("../../../doc/EXAMPLES/RW_HANDLE_H1_PATH_CIRCLE_PRE_SWEEP_0_1.json");
  let fixture:serde_json::Value=serde_json::from_str(raw).unwrap();
  let source:Path2D=serde_json::from_value(fixture["path2d"].clone()).unwrap();
  let mut env=BTreeMap::new();
  for (uid,value) in [("port_w",120.0),("port_h",45.0),("port_r",12.0)]{env.insert(uid.into(),Quantity::length(value).unwrap());}
  let result=resolve(&source,&env).unwrap();
  assert!(!result.closed);assert_eq!(source.points.len(),4);
  for (u,v) in [(-60.0,33.0),(-48.0,45.0),(48.0,45.0),(60.0,33.0)]{
    assert!(result.points.iter().any(|p|(p.u-u).abs()<1e-6&&(p.v-v).abs()<1e-6),"missing fillet tangent {u},{v}");
  }
  assert_eq!(result.points.first().unwrap().point_uid,"p1");assert_eq!(result.points.last().unwrap().point_uid,"p4");
  let mut copied=source.clone();let mut mapping=BTreeMap::new();
  for (from,to) in [("port_w","port_w2"),("port_h","port_h2"),("port_r","port_r2")]{mapping.insert(from.into(),to.into());}
  remap_input_ports(&mut copied,&mapping).unwrap();
  assert_eq!(copied.points[1].treatment.radius_mm.as_ref().unwrap(),&json!({"input":"port_r2"}));
  let mut invalid=source.clone();invalid.points[0].treatment=PathPointTreatment{kind:"fillet".into(),radius_mm:Some(json!(2)),setback_mm:None};
  assert_eq!(validate_definition(&invalid).unwrap_err(),"PATH2D_ENDPOINT_TREATMENT");
 }
 #[test]fn h1_mirror_preserves_three_authored_points_and_creates_joined_fillets(){
  let graph=crate::operation_graph::OperationGraph::handle_default();
  let node=graph.node("handle_path").unwrap();
  let authored:Path2D=serde_json::from_value(node.parameters["path2d"].clone()).unwrap();
  let mut env=BTreeMap::new();
  for (port,v) in [("port_0002",120.),("port_0003",45.),("port_0004",12.)] {env.insert(port.into(),Quantity::length(v).unwrap());}
  let derived=resolve(&authored,&env).unwrap();
  assert_eq!(authored.points.len(),3);assert!(!derived.closed);
  assert_eq!(derived.points.first().unwrap().u,-60.);assert_eq!(derived.points.last().unwrap().u,60.);
  for (u,v) in [(-60.,33.),(60.,33.)] {assert!(derived.points.iter().any(|p|(p.u-u).abs()<1e-6&&(p.v-v).abs()<1e-6));}
  assert!(derived.points.iter().any(|p|p.point_uid.contains("__mirror__")));
  let mut invalid=authored.clone();invalid.mirror.as_mut().unwrap().coordinate=json!(10);
  assert_eq!(resolve(&invalid,&env).unwrap_err(),"PATH2D_MIRROR_SEAM_OFF_AXIS");
 }
 #[test]fn reject_tension_and_duplicate_uids(){let mut v=serde_json::to_value(default_path2d()).unwrap();
  v["tension"]=json!(0.5);assert!(serde_json::from_value::<Path2D>(v).is_err());
  let mut p=default_path2d();p.points[1].point_uid=p.points[0].point_uid.clone();assert!(validate_definition(&p).is_err());
 }
}
