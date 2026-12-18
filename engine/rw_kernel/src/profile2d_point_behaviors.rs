//! P5.2: per-point Sharp / Smooth / Fillet / Chamfer for authored Polygon.
//! Only derived boundary points are created; authored stable point UIDs are untouched.
use crate::curve2d::{self, CurvePoint2D, PointBehavior, SampleOptions};
use crate::expression::Quantity;
use crate::profile2d::{CornerTreatment, ResolvedLoop, ResolvedPoint, VertexTreatment};
use std::collections::BTreeMap;

const E: &str = "PROFILE2D_POINT_";
fn error(reason: &str) -> String {format!("{E}{reason}")}
fn distance(a: &ResolvedPoint, b: &ResolvedPoint) -> f64 {(a.u-b.u).hypot(a.v-b.v)}
fn cross(a: [f64;2], b: [f64;2]) -> f64 {a[0]*b[1]-a[1]*b[0]}
fn dot(a: [f64;2], b: [f64;2]) -> f64 {a[0]*b[0]+a[1]*b[1]}

pub fn derive_curve_points(original: &[ResolvedPoint], closed:bool, uniform: Option<&CornerTreatment>, inputs: &BTreeMap<String,Quantity>) -> Result<Vec<CurvePoint2D>,String> {
    let n=original.len();
    if n<(if closed{3}else{2}){return Err(error("SOURCE_INVALID"))}
    let uniform_size=if let Some(t)=uniform {Some(crate::profile2d_corners::size(t,inputs)?)}else{None};
    let mut setbacks=Vec::with_capacity(n);
    let mut boundaries: Vec<Vec<CurvePoint2D>>=Vec::with_capacity(n);
    for i in 0..n {
        let p=&original[i];let prev=&original[(i+n-1)%n];let next=&original[(i+1)%n];
        let is_inherited=p.treatment.kind=="corner";
        let kind=if is_inherited {uniform.map(|t|t.kind.as_str()).unwrap_or("sharp")} else {p.treatment.kind.as_str()};
        let corner_point=|uid:String,coord:[f64;2],behavior:PointBehavior|CurvePoint2D{point_uid:uid,u:coord[0],v:coord[1],behavior};
        if kind=="sharp"||kind=="smooth" {
            setbacks.push(0.0);
            boundaries.push(vec![corner_point(p.point_uid.clone(),[p.u,p.v],if kind=="smooth"{PointBehavior::Smooth}else{PointBehavior::Sharp})]);
            continue;
        }
        if !matches!(kind,"fillet"|"chamfer"){return Err(error("BEHAVIOR_INVALID"))}
        if !closed && (i==0||i==n-1){return Err(error("ENDPOINT_TREATMENT"))}
        let size=if is_inherited {uniform_size.ok_or_else(||error("SIZE_INVALID"))?}
            else if kind=="fillet" {crate::profile2d::treatment_length(p.treatment.radius_mm.as_ref().ok_or_else(||error("SIZE_INVALID"))?,inputs)?}
            else {crate::profile2d::treatment_length(p.treatment.setback_mm.as_ref().ok_or_else(||error("SIZE_INVALID"))?,inputs)?};
        if !size.is_finite()||size<=0.0||size>1e9{return Err(error("SIZE_INVALID"))}
        let la=distance(prev,p);let lb=distance(next,p);
        if la<1e-7||lb<1e-7{return Err(error("DEGENERATE_EDGE"))}
        let a=[(prev.u-p.u)/la,(prev.v-p.v)/la];let b=[(next.u-p.u)/lb,(next.v-p.v)/lb];
        let angle=dot(a,b).clamp(-1.0,1.0).acos();
        if angle<1e-5{return Err(error("DEGENERATE_TURN"))}
        if std::f64::consts::PI-angle<1e-5{
            setbacks.push(0.0);
            boundaries.push(vec![corner_point(p.point_uid.clone(),[p.u,p.v],PointBehavior::Sharp)]);
            continue;
        }
        let setback=if kind=="fillet"{size/(angle/2.0).tan()}else{size};
        if !setback.is_finite()||setback<=0.0{return Err(error("SIZE_INVALID"))}
        let start=[p.u+a[0]*setback,p.v+a[1]*setback];
        let end=[p.u+b[0]*setback,p.v+b[1]*setback];
        let mut samples=vec![start];
        if kind=="fillet" {
            let bis=[a[0]+b[0],a[1]+b[1]];let bl=bis[0].hypot(bis[1]);
            if bl<1e-9{return Err(error("DEGENERATE_TURN"))}
            let center=[p.u+bis[0]/bl*size/(angle/2.0).sin(),p.v+bis[1]/bl*size/(angle/2.0).sin()];
            let initial=(start[1]-center[1]).atan2(start[0]-center[0]);
            let sweep=(if cross([-a[0],-a[1]],b)>0.0{1.0}else{-1.0})*(std::f64::consts::PI-angle);
            let max_sweep=2.0*(1.0-0.05/size).clamp(-1.0,1.0).acos();
            let count=((sweep.abs()/max_sweep.max(1e-5)).ceil() as usize).clamp(2,64);
            for j in 1..count {
                let theta=initial+sweep*(j as f64/count as f64);
                samples.push([center[0]+size*theta.cos(),center[1]+size*theta.sin()]);
            }
        }
        samples.push(end);
        setbacks.push(setback);
        boundaries.push(samples.into_iter().enumerate().map(|(j,coord)|{
            corner_point(format!("{}__corner_{}",p.point_uid,j),coord,PointBehavior::Sharp)
        }).collect());
    }
    for i in 0..(if closed{n}else{n-1}) {
        if setbacks[i]+setbacks[(i+1)%n]>=distance(&original[i],&original[(i+1)%n])-1e-6{
            return Err(error("OVERLAPPING_SETBACKS"));
        }
    }
    let points=boundaries.into_iter().flatten().collect::<Vec<_>>();
    if points.len()>8192{return Err(error("POINT_LIMIT"))}
    Ok(points)
}

pub fn apply(loop_data: ResolvedLoop, uniform: Option<&CornerTreatment>, inputs: &BTreeMap<String,Quantity>) -> Result<ResolvedLoop,String> {
    let points=derive_curve_points(&loop_data.points,true,uniform,inputs)?;
    let curve=curve2d::build_derived_curve2d(&points,true)?;
    let sampled=curve2d::sample_curve2d(&curve,SampleOptions::default())?;
    Ok(ResolvedLoop{loop_uid:loop_data.loop_uid,points:sampled.into_iter().map(|p|ResolvedPoint{
        point_uid:p.point_uid,u:p.u,v:p.v,treatment:VertexTreatment::default(),
    }).collect()})
}

#[cfg(test)]
mod tests {
 use super::*;
 use crate::profile2d::{self,Profile2D};
 use serde_json::json;
 fn polygon()->Profile2D{
  let mut p=profile2d::default_panel_literal_profile();
  p.elements.truncate(1);p.elements[0].shape=None;
  p.elements[0].points=[[-40.0,-20.0],[40.0,-20.0],[40.0,20.0],[-40.0,20.0]].iter().enumerate().map(|(i,xy)|crate::profile2d::ProfilePoint{
   point_uid:format!("point_{i}"),u:json!(xy[0]),v:json!(xy[1]),treatment:VertexTreatment::default()
  }).collect();p
 }
 #[test] fn smooth_passes_through_author_point(){
  let mut p=polygon();p.elements[0].points[1].treatment.kind="smooth".into();
  let result=profile2d::resolve(&p,&BTreeMap::new()).unwrap();
  let pts=&result.regions[0].outer_loop.points;
  assert!(pts.len()>4);
  assert!(pts.iter().any(|p|p.point_uid=="point_1"&&(p.u-40.0).abs()<1e-9&&(p.v+20.0).abs()<1e-9));
 }
 #[test] fn per_point_typed_radius_and_chamfer_size_evaluate_and_remap(){
  let mut p=polygon();p.elements[0].points[0].treatment.kind="fillet".into();
  p.elements[0].points[0].treatment.radius_mm=Some(json!({"input":"radius_port"}));
  p.elements[0].points[2].treatment.kind="chamfer".into();
  p.elements[0].points[2].treatment.setback_mm=Some(json!({"input":"chamfer_port"}));
  let mut env=BTreeMap::new();
  env.insert("radius_port".into(),Quantity::length(3.0).unwrap());
  env.insert("chamfer_port".into(),Quantity::length(2.0).unwrap());
  let valid=profile2d::resolve(&p,&env).unwrap();assert!(valid.regions[0].outer_loop.points.len()>5);
  let mut mapping=BTreeMap::new();mapping.insert("radius_port".into(),"new_radius".into());mapping.insert("chamfer_port".into(),"new_chamfer".into());
  profile2d::remap_input_ports(&mut p,&mapping).unwrap();
  assert_eq!(p.elements[0].points[0].treatment.radius_mm,json!({"input":"new_radius"}).into());
  assert_eq!(p.elements[0].points[2].treatment.setback_mm,json!({"input":"new_chamfer"}).into());
  env.insert("radius_port".into(),Quantity::scalar(3.0).unwrap());
  let mut unbound=polygon();unbound.elements[0].points[0].treatment.kind="fillet".into();unbound.elements[0].points[0].treatment.radius_mm=Some(json!({"input":"radius_port"}));
  assert_eq!(profile2d::resolve(&unbound,&env).unwrap_err(),"PROFILE2D_POINT_SIZE_DIMENSION");
 }
 #[test] fn per_point_fillet_and_chamfer_keep_authored_vertices(){
  let mut p=polygon();p.elements[0].points[0].treatment.kind="fillet".into();p.elements[0].points[0].treatment.radius_mm=Some(json!(3.0));
  p.elements[0].points[2].treatment.kind="chamfer".into();p.elements[0].points[2].treatment.setback_mm=Some(json!(2.0));
  let result=profile2d::resolve(&p,&BTreeMap::new()).unwrap();
  assert!(result.regions[0].outer_loop.points.len()>5);assert_eq!(p.elements[0].points.len(),4);
 }
}
