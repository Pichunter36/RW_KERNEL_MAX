//! P6: derived Boolean intersections keyed by two semantic source edges.
//! No tessellation-ordinal references, no nearest-vertex rematching, no authored
//! intersection points. Dormant rules remain serialized and become active again
//! only if their exact source-edge crossing reappears on the output boundary.
use std::collections::{BTreeMap,BTreeSet};
use serde::{Deserialize,Serialize};
use serde_json::Value;
use crate::profile2d::{ResolvedLoop,ResolvedRegion2D,VertexTreatment};
use crate::expression::Quantity;

#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct JunctionEdge{pub loop_uid:String,pub from_point_uid:String,pub to_point_uid:String}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct JunctionRule{
 pub junction_uid:String,pub edge_a:JunctionEdge,pub edge_b:JunctionEdge,pub kind:String,
 #[serde(default,skip_serializing_if="Option::is_none")]pub radius_mm:Option<Value>,
 #[serde(default,skip_serializing_if="Option::is_none")]pub setback_mm:Option<Value>,
}
#[derive(Clone,Debug,PartialEq)]
pub struct JunctionEvent{
 pub key:String,pub edge_a:JunctionEdge,pub edge_b:JunctionEdge,
 pub at:Option<[f64;2]>,pub active:bool,pub rule:Option<JunctionRule>,
}
fn edge_key(e:&JunctionEdge)->String{
 let mut pair=[e.from_point_uid.as_str(),e.to_point_uid.as_str()];pair.sort();
 format!("{}|{}|{}",e.loop_uid,pair[0],pair[1])
}
pub fn junction_key(a:&JunctionEdge,b:&JunctionEdge)->String{
 let mut pair=[edge_key(a),edge_key(b)];pair.sort();format!("{} <> {}",pair[0],pair[1])
}
pub fn validate_rules(rules:&[JunctionRule],uids:&mut BTreeSet<String>)->Result<(),String>{
 if rules.len()>128{return Err("P6_JUNCTION_RULE_LIMIT".into())}
 let mut keys=BTreeSet::new();
 for r in rules{
  if r.junction_uid.trim().is_empty()||!uids.insert(r.junction_uid.clone()){return Err("P6_JUNCTION_UID".into())}
  for e in [&r.edge_a,&r.edge_b]{if e.loop_uid.trim().is_empty()||e.from_point_uid.trim().is_empty()||e.to_point_uid.trim().is_empty()||e.from_point_uid==e.to_point_uid{return Err("P6_JUNCTION_PROVENANCE".into())}}
  let key=junction_key(&r.edge_a,&r.edge_b);
  if edge_key(&r.edge_a)==edge_key(&r.edge_b){return Err("P6_JUNCTION_PROVENANCE".into())}
  if !keys.insert(key){return Err("P6_JUNCTION_DUPLICATE".into())}
  match r.kind.as_str(){
   "fillet" if r.setback_mm.is_none()&&r.radius_mm.as_ref().is_some_and(crate::profile2d::is_valid_treatment_size)=>{},
   "chamfer" if r.radius_mm.is_none()&&r.setback_mm.as_ref().is_some_and(crate::profile2d::is_valid_treatment_size)=>{},
   "fillet"|"chamfer"=>return Err("P6_JUNCTION_SIZE_REQUIRED".into()),
   _=>return Err("P6_JUNCTION_KIND".into()),
  }
 }
 Ok(())
}
#[derive(Clone)]struct Edge{identity:JunctionEdge,a:[f64;2],b:[f64;2]}
fn is_source_edge(a:&str,b:&str,straight_shapes:&BTreeSet<String>)->bool{
 if a.contains("__corner_")||b.contains("__corner_"){return false}
 if !a.contains("_sample_")&&!b.contains("_sample_"){return true}
 straight_shapes.iter().any(|uid|a.starts_with(&format!("{}_sample_",uid))&&b.starts_with(&format!("{}_sample_",uid)))
}
fn edges_from(elements:&[ResolvedLoop],straight_shapes:&BTreeSet<String>)->Vec<Edge>{
 let mut result=Vec::new();
 for lp in elements{let pts=&lp.points;if pts.len()<3{continue}
  for i in 0..pts.len(){let a=&pts[i];let b=&pts[(i+1)%pts.len()];
   if !is_source_edge(&a.point_uid,&b.point_uid,straight_shapes){continue}
   result.push(Edge{identity:JunctionEdge{loop_uid:lp.loop_uid.clone(),from_point_uid:a.point_uid.clone(),to_point_uid:b.point_uid.clone()},a:[a.u,a.v],b:[b.u,b.v]});
  }
 }result
}
fn cross(a:[f64;2],b:[f64;2])->f64{a[0]*b[1]-a[1]*b[0]}
fn diff(a:[f64;2],b:[f64;2])->[f64;2]{[a[0]-b[0],a[1]-b[1]]}
fn norm(a:[f64;2])->f64{a[0].hypot(a[1])}
fn intersection(a:&Edge,b:&Edge)->Option<[f64;2]>{
 let r=diff(a.b,a.a);let s=diff(b.b,b.a);
 let det=cross(r,s);let tol=1e-9*norm(r).max(norm(s)).max(1.);
 if det.abs()<=tol*tol{return None}
 let d=diff(b.a,a.a);let t=cross(d,s)/det;let u=cross(d,r)/det;
 if t<=1e-7||t>=1.-1e-7||u<=1e-7||u>=1.-1e-7{return None}
 Some([a.a[0]+t*r[0],a.a[1]+t*r[1]])
}
fn vertex_on_boundary(regions:&[ResolvedRegion2D],p:[f64;2],tol:f64)->bool{
 regions.iter().any(|r|std::iter::once(&r.outer_loop).chain(r.holes.iter()).any(|lp|
 lp.points.iter().any(|v|norm(diff([v.u,v.v],p))<=tol)))
}
pub fn detect(elements:&[ResolvedLoop],regions:&[ResolvedRegion2D],rules:&[JunctionRule],straight_shapes:&BTreeSet<String>)->Result<Vec<JunctionEvent>,String>{
 let edges=edges_from(elements,straight_shapes);
 let extent=edges.iter().flat_map(|e|e.a.iter().chain(e.b.iter())).map(|x|x.abs()).fold(1.0_f64,f64::max);
 let tol=(extent*1e-8).max(1e-6);
 let mut found:BTreeMap<String,JunctionEvent>=BTreeMap::new();
 for i in 0..edges.len(){for j in i+1..edges.len(){let a=&edges[i];let b=&edges[j];
  if a.identity.loop_uid==b.identity.loop_uid{continue}
  let Some(p)=intersection(a,b)else{continue};let key=junction_key(&a.identity,&b.identity);
  let active=vertex_on_boundary(regions,p,tol);
  if found.insert(key.clone(),JunctionEvent{key,edge_a:a.identity.clone(),edge_b:b.identity.clone(),at:Some(p),active,rule:None}).is_some(){return Err("P6_JUNCTION_AMBIGUOUS".into())}
 }}
 for rule in rules{let key=junction_key(&rule.edge_a,&rule.edge_b);
  if let Some(e)=found.get_mut(&key){e.rule=Some(rule.clone())}
  else{found.insert(key.clone(),JunctionEvent{key,edge_a:rule.edge_a.clone(),edge_b:rule.edge_b.clone(),at:None,active:false,rule:Some(rule.clone())});}
 }
 Ok(found.into_values().collect())
}
pub fn apply(regions:&mut [ResolvedRegion2D],events:&[JunctionEvent],inputs:&BTreeMap<String,Quantity>)->Result<(),String>{
 let active=events.iter().filter(|e|e.active&&e.rule.is_some()).collect::<Vec<_>>();
 if active.is_empty(){return Ok(())}
 let extent=regions.iter().flat_map(|r|std::iter::once(&r.outer_loop).chain(r.holes.iter()))
     .flat_map(|l|l.points.iter()).flat_map(|p|[p.u.abs(),p.v.abs()]).fold(1.0_f64,f64::max);
 let tol=(extent*1e-8).max(1e-6);
 let treat_loop=|lp:&mut ResolvedLoop|->Result<(),String>{
  let mut copied=lp.clone();let mut count=0;
  for p in &mut copied.points{
   let matches=active.iter().filter(|e|e.at.is_some_and(|v|norm(diff([p.u,p.v],v))<=tol)).collect::<Vec<_>>();
   if matches.len()>1{return Err("P6_JUNCTION_AMBIGUOUS".into())}
   if let Some(event)=matches.first(){let rule=event.rule.as_ref().ok_or("P6_JUNCTION_RULE")?;
    p.treatment=VertexTreatment{kind:rule.kind.clone(),radius_mm:rule.radius_mm.clone(),setback_mm:rule.setback_mm.clone(),softness:None};count+=1;
   }
  }
  if count>0{*lp=crate::profile2d_point_behaviors::apply(copied,None,inputs)?;}
  Ok(())
 };
 for r in regions{
  treat_loop(&mut r.outer_loop)?;for h in &mut r.holes{treat_loop(h)?;}
  let outer=r.outer_loop.points.iter().map(|p|[p.u,p.v]).collect::<Vec<_>>();
  crate::profile2d::validate_polygon(&outer)?;
  let holes=r.holes.iter().map(|h|h.points.iter().map(|p|[p.u,p.v]).collect::<Vec<_>>()).collect::<Vec<_>>();
  crate::profile2d::validate_holes(&outer,&holes)?;
 }
 Ok(())
}
#[cfg(test)] mod tests{
 use super::*;
 use crate::profile2d::ResolvedPoint;
 #[test]fn result_junction_is_semantic_and_dormant_survives(){
  fn pts(uid:&str,vertices:&[(&str,f64,f64)])->ResolvedLoop{
   ResolvedLoop{loop_uid:uid.into(),points:vertices.iter().map(|(id,u,v)|ResolvedPoint{point_uid:id.to_string(),u:*u,v:*v,treatment:Default::default()}).collect()}
  }
  let outer=pts("o",&[("a",0.,0.),("b",80.,0.),("c",80.,60.),("d",0.,60.)]);
  let cut=pts("h",&[("e",50.,20.),("f",100.,20.),("g",100.,40.),("h",50.,40.)]);
  let components=vec![crate::region2d::Component{operation:"ADD".into(),points:outer.points.iter().map(|p|[p.u,p.v]).collect()},crate::region2d::Component{operation:"SUBTRACT".into(),points:cut.points.iter().map(|p|[p.u,p.v]).collect()}];
  let r=crate::region2d::clip(&components).unwrap();
  // Derived Boolean vertices need non-empty, unique IDs just like the
  // production Profile2D resolver (region_XXXX_outer_p_XXXX). The former
  // fixture passed an empty UID for every derived vertex and therefore failed
  // Curve2D validation before exercising the P6 treatment under test.
  let build=|(region_index,r):(usize,crate::region2d::Region)|{
   let uid=format!("region_{region_index:04}_outer");
   let outer_loop=ResolvedLoop{
    loop_uid:uid.clone(),
    points:r.outer.into_iter().enumerate().map(|(i,p)|ResolvedPoint{
     point_uid:format!("{uid}_p_{i:04}"),u:p[0],v:p[1],treatment:Default::default()
    }).collect(),
   };
   let holes=r.holes.into_iter().enumerate().map(|(hole_index,h)|{
    let hole_uid=format!("region_{region_index:04}_hole_{hole_index:04}");
    ResolvedLoop{loop_uid:hole_uid.clone(),points:h.into_iter().enumerate().map(|(i,p)|ResolvedPoint{
     point_uid:format!("{hole_uid}_p_{i:04}"),u:p[0],v:p[1],treatment:Default::default()
    }).collect()}
   }).collect();
   ResolvedRegion2D{outer_loop,holes}
  };
  let resolved=r.into_iter().enumerate().map(build).collect::<Vec<_>>();
  // Guard the fixture itself: invalid synthetic UIDs must not mask P6 failures.
  for region in &resolved {for lp in std::iter::once(&region.outer_loop).chain(region.holes.iter()){
   let mut ids=BTreeSet::new();
   assert!(lp.points.iter().all(|p|!p.point_uid.is_empty()&&ids.insert(p.point_uid.as_str())));
  }}
  let events=detect(&[outer.clone(),cut.clone()],&resolved,&[],&BTreeSet::new()).unwrap();
  assert_eq!(events.len(),2);assert!(events.iter().all(|e|e.active));
  let rule=JunctionRule{junction_uid:"j".into(),edge_a:events[0].edge_a.clone(),edge_b:events[0].edge_b.clone(),kind:"fillet".into(),radius_mm:Some(serde_json::json!(3.)),setback_mm:None};
  let mut with_rule=detect(&[outer.clone(),cut.clone()],&resolved,&[rule.clone()],&BTreeSet::new()).unwrap();
  let mut rounded=resolved.clone();apply(&mut rounded,&with_rule,&BTreeMap::new()).unwrap();assert!(rounded[0].outer_loop.points.len()>resolved[0].outer_loop.points.len());
  // Same source edges no longer intersect when cutter is moved outside: rule stays DORMANT.
  let mut moved=cut;for p in &mut moved.points{p.u+=100.}
  with_rule=detect(&[outer,moved],&resolved,&[rule],&BTreeSet::new()).unwrap();
  assert_eq!(with_rule.iter().find(|e|e.rule.is_some()).unwrap().active,false);
 }
}
