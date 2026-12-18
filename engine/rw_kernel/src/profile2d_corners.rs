//! P5.1: uniform 2D corner treatment evaluated before Mirror/Repeat/Boolean.
//! Does not mutate source semantic shapes or authored polygon points.
use crate::expression::{self,Dimension,Quantity};
use crate::profile2d::{ResolvedLoop,ResolvedPoint,VertexTreatment,CornerTreatment};
use std::collections::BTreeMap;

fn error(s:&str)->String {format!("PROFILE2D_CORNER_{s}")}
fn finite(x:f64)->bool{x.is_finite()&&x.abs()<=1e9}
fn distance(a:[f64;2],b:[f64;2])->f64{(a[0]-b[0]).hypot(a[1]-b[1])}
fn cross(a:[f64;2],b:[f64;2])->f64{a[0]*b[1]-a[1]*b[0]}
fn location(p:&ResolvedPoint)->[f64;2]{[p.u,p.v]}

pub fn validate(t:&CornerTreatment)->Result<(),String>{
    if !matches!(t.kind.as_str(),"fillet"|"chamfer"){return Err(error("KIND_INVALID"))}
    let v=if t.kind=="fillet" {if t.distance_mm.is_some(){return Err(error("FIELD_INVALID"))}t.radius_mm.as_ref()}
        else {if t.radius_mm.is_some(){return Err(error("FIELD_INVALID"))}t.distance_mm.as_ref()};
    let value=v.ok_or_else(||error("FIELD_INVALID"))?;
    if let Some(n)=value.as_f64(){if !finite(n)||n<=0.0{return Err(error("SIZE_INVALID"))}}
    else if value.is_object(){expression::validate_ast(value)?;}
    else{return Err(error("EXPRESSION_INVALID"))}
    Ok(())
}
pub(crate) fn size(t:&CornerTreatment,inputs:&BTreeMap<String,Quantity>)->Result<f64,String>{
    validate(t)?;
    let raw=(if t.kind=="fillet" {t.radius_mm.as_ref()}else{t.distance_mm.as_ref()})
        .ok_or_else(||error("FIELD_INVALID"))?;
    let q=if let Some(n)=raw.as_f64(){Quantity::length(n)?}else{expression::evaluate(raw,inputs)?};
    if q.dimension!=Dimension::Length||!finite(q.value){return Err(error("DIMENSION"))}
    if q.value<=1e-5{return Err(error("SIZE_INVALID"))}Ok(q.value)
}
struct Corner {
    setback:f64,start:[f64;2],end:[f64;2],collinear:bool,
    center:[f64;2],start_angle:f64,sweep:f64,count:usize,
}
pub fn apply(loop_data:ResolvedLoop,t:&CornerTreatment,inputs:&BTreeMap<String,Quantity>)->Result<ResolvedLoop,String>{
    let value=size(t,inputs)?;
    let points=&loop_data.points;let n=points.len();
    if n<3{return Err(error("SOURCE_INVALID"))}
    if points.iter().any(|p|p.treatment.kind!="corner"){return Err(error("VERTEX_OVERRIDE_CONFLICT"))}
    let mut corners=Vec::with_capacity(n);
    for i in 0..n{
        let p=location(&points[i]);let prev=location(&points[(i+n-1)%n]);let next=location(&points[(i+1)%n]);
        let a=[prev[0]-p[0],prev[1]-p[1]];let b=[next[0]-p[0],next[1]-p[1]];
        let la=a[0].hypot(a[1]);let lb=b[0].hypot(b[1]);
        if la<1e-7||lb<1e-7{return Err(error("DEGENERATE_EDGE"))}
        let v=[a[0]/la,a[1]/la];let w=[b[0]/lb,b[1]/lb];
        let angle=(v[0]*w[0]+v[1]*w[1]).clamp(-1.0,1.0).acos();
        if angle<1e-5{return Err(error("DEGENERATE_TURN"))}
        if std::f64::consts::PI-angle<1e-5{
            corners.push(Corner{setback:0.0,start:p,end:p,collinear:true,center:p,start_angle:0.0,sweep:0.0,count:0});continue;
        }
        let setback=if t.kind=="fillet"{value/(angle/2.0).tan()}else{value};
        if !finite(setback)||setback<=0.0{return Err(error("SIZE_INVALID"))}
        let start=[p[0]+v[0]*setback,p[1]+v[1]*setback];let end=[p[0]+w[0]*setback,p[1]+w[1]*setback];
        let mut c=Corner{setback,start,end,collinear:false,center:p,start_angle:0.0,sweep:0.0,count:0};
        if t.kind=="fillet"{
            let bis=[v[0]+w[0],v[1]+w[1]];let bl=bis[0].hypot(bis[1]);
            if bl<1e-9{return Err(error("DEGENERATE_TURN"))}
            let center_distance=value/(angle/2.0).sin();
            c.center=[p[0]+bis[0]/bl*center_distance,p[1]+bis[1]/bl*center_distance];
            c.start_angle=(start[1]-c.center[1]).atan2(start[0]-c.center[0]);
            c.sweep=(if cross([-v[0],-v[1]],w)>0.0{1.0}else{-1.0})*(std::f64::consts::PI-angle);
            let max_sweep=2.0*(1.0-0.05/value).clamp(-1.0,1.0).acos();
            c.count=((c.sweep.abs()/max_sweep.max(1e-5)).ceil() as usize).clamp(2,64);
        }
        corners.push(c);
    }
    for i in 0..n{
        let edge=distance(location(&points[i]),location(&points[(i+1)%n]));
        if corners[i].setback+corners[(i+1)%n].setback>=edge-1e-6{return Err(error("OVERLAPPING_SETBACKS"))}
    }
    let mut out=Vec::new();
    for i in 0..n{
        let c=&corners[i];let uid=&points[i].point_uid;
        let mut push=|j:usize,p:[f64;2]|->Result<(),String>{
            if !p.iter().all(|x|finite(*x)){return Err(error("COORDINATE_LIMIT"))}
            out.push(ResolvedPoint{point_uid:format!("{}_corner_{}_{}",uid,i,j),u:p[0],v:p[1],treatment:VertexTreatment::default()});
            if out.len()>8192{return Err(error("POINT_LIMIT"))}Ok(())
        };
        push(0,c.start)?;
        if c.collinear{continue;}
        if t.kind=="fillet"{for j in 1..c.count{
            let a=c.start_angle+c.sweep*(j as f64/c.count as f64);
            push(j,[c.center[0]+value*a.cos(),c.center[1]+value*a.sin()])?;
        }}
        push(c.count.max(1),c.end)?;
    }
    Ok(ResolvedLoop{loop_uid:loop_data.loop_uid,points:out})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile2d::{self,Profile2D};
    use serde_json::json;
    fn example()->Profile2D{profile2d::default_panel_literal_profile()}
    #[test]fn rounded_rectangle_and_circular_hole_are_a_valid_resolved_region(){
        let mut p=example();p.elements[0].corner_treatment=Some(CornerTreatment{kind:"fillet".into(),radius_mm:Some(json!(5)),distance_mm:None});
        let r=profile2d::resolve(&p,&BTreeMap::new()).unwrap();
        assert_eq!(r.regions.len(),1);assert_eq!(r.regions[0].holes.len(),1);
        assert!(r.regions[0].outer_loop.points.len()>8);
        assert_eq!(p.elements[0].points.len(),0);assert_eq!(p.elements[0].shape.as_ref().unwrap().kind,"rectangle");
    }
    #[test]fn chamfered_rectangle_has_eight_points_and_roundtrips(){
        let mut p=example();p.elements[0].corner_treatment=Some(CornerTreatment{kind:"chamfer".into(),radius_mm:None,distance_mm:Some(json!(3))});
        let r=profile2d::resolve(&p,&BTreeMap::new()).unwrap();
        assert_eq!(r.regions[0].outer_loop.points.len(),8);
        let serial=serde_json::to_value(&p).unwrap();
        assert_eq!(serde_json::from_value::<Profile2D>(serial).unwrap(),p);
    }
    #[test]fn typed_corner_size_and_collision_diagnostics(){
        let mut p=example();p.elements[0].corner_treatment=Some(CornerTreatment{kind:"fillet".into(),radius_mm:Some(json!({"input":"fillet_port"})),distance_mm:None});
        let mut inputs=BTreeMap::new();inputs.insert("fillet_port".into(),Quantity::length(3.0).unwrap());
        assert!(profile2d::resolve(&p,&inputs).is_ok());
        inputs.insert("fillet_port".into(),Quantity::scalar(3.0).unwrap());
        assert_eq!(profile2d::resolve(&p,&inputs).unwrap_err(),"PROFILE2D_CORNER_DIMENSION");
        p.elements[0].corner_treatment=Some(CornerTreatment{kind:"fillet".into(),radius_mm:Some(json!(100)),distance_mm:None});
        assert_eq!(profile2d::resolve(&p,&BTreeMap::new()).unwrap_err(),"PROFILE2D_CORNER_OVERLAPPING_SETBACKS");
    }
    #[test]fn nonsensical_circle_corner_is_rejected_at_definition_layer(){
        let mut p=example();p.elements[1].corner_treatment=Some(CornerTreatment{kind:"fillet".into(),radius_mm:Some(json!(1)),distance_mm:None});
        assert_eq!(profile2d::validate_definition(&p).unwrap_err(),"PROFILE2D_CORNER_NOT_APPLICABLE");
    }
}
