//! II3-B2B3-B2A: operation-specific CAD identities for a *proven* literal
//! single-loop Extrude. No mesh-index/shape-sample/Boolean proximity guesses.
//! Anything not proved by both source graph and evaluated region stays unresolved.
use std::collections::BTreeSet;
use crate::evaluation::GeometryInput;
use crate::operation_graph::{PROFILE2D_SOURCE,PARAMETER_NODE,EXTRUDE,OUTPUT};
use crate::semantic_topology::{AnalyticFeatureGeometry,EvaluatedFeature,EvaluatedTopology,TOPOLOGY_SCHEMA};
use crate::profile2d::{ResolvedRegion2D,ResolvedLoop};

fn eq(a:f64,b:f64)->bool {(a-b).abs()<=1e-8}
fn orient(a:[f64;2],b:[f64;2],c:[f64;2])->f64 {
 (b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0])
}
fn valid_ring(ring:&[[f64;2]])->bool {
 if ring.len()<3||ring.len()>32||ring.iter().flatten().any(|v|!v.is_finite()||v.abs()>1e9){return false}
 let n=ring.len();
 let mut signed=0.0;
 for i in 0..n {
  let a=ring[i];let b=ring[(i+1)%n];signed+=a[0]*b[1]-b[0]*a[1];
  if (a[0]-b[0]).hypot(a[1]-b[1])<1e-6{return false}
  let c=ring[(i+2)%n];if orient(a,b,c).abs()<1e-9{return false}
 }
 if signed.abs()<1e-8{return false}
 // Strictly reject self intersections and touching non-neighbour segments.
 for i in 0..n {let a=ring[i];let b=ring[(i+1)%n];
  for j in i+1..n {
   if j==i+1||(i==0&&j==n-1){continue}
   let c=ring[j];let d=ring[(j+1)%n];
   let cross=|p:[f64;2],q:[f64;2],v:[f64;2]|orient(p,q,v);
   let on=|p:[f64;2],q:[f64;2],v:[f64;2]|cross(p,q,v).abs()<1e-9&&
      v[0]>=p[0].min(q[0])-1e-9&&v[0]<=p[0].max(q[0])+1e-9&&
      v[1]>=p[1].min(q[1])-1e-9&&v[1]<=p[1].max(q[1])+1e-9;
   if on(a,b,c)||on(a,b,d)||on(c,d,a)||on(c,d,b) {return false}
   if (cross(a,b,c)>0.)!=(cross(a,b,d)>0.)&& (cross(c,d,a)>0.)!=(cross(c,d,b)>0.) {return false}
  }
 }
 true
}
fn aligns(source:&[crate::operation_origin::AuthoredPolygonPoint],resolved:&ResolvedLoop)->bool {
 let n=source.len();if n!=resolved.points.len(){return false}
 // Orientation is a triangulation decision; cyclic and reversed order retain authored identity.
 (0..n).any(|base|(0..2).any(|reverse|(0..n).all(|i|{
  let j=if reverse==0{(base+i)%n}else{(base+n-i)%n};
  source[i].point_uid==resolved.points[j].point_uid &&
  eq(source[i].u_mm,resolved.points[j].u)&&eq(source[i].v_mm,resolved.points[j].v)&&
  resolved.points[j].treatment.kind=="corner"
 })))
}
fn resolved_regions(input:&GeometryInput)->Option<(&[ResolvedRegion2D],f64)> {
 if input.kind=="extrude"{return Some((input.regions.as_deref()?,input.dimensions[2]));}
 if input.kind!="body_set"{return None}
 let set=input.bodies.as_ref()?;
 if set.bodies.len()!=1{return None}
 let body=&set.bodies[0];
 if !body.visible||body.position!=[0.;3]||body.geometry.kind!="extrude"{return None}
 Some((body.geometry.regions.as_deref()?,body.geometry.dimensions[2]))
}
fn uid(parts:&[&str])->String{
 let mut s=String::from("rw.kernel.extrude-feature/1");
 for p in parts{s.push('/');s.push_str(&p.len().to_string());s.push(':');s.push_str(p)}s
}
fn add(features:&mut Vec<EvaluatedFeature>,object:&str,operator:&str,profile:&str,loop_uid:&str,
 role:&'static str,key:&str,kind:&'static str,geometry:AnalyticFeatureGeometry){
 let id=uid(&[object,operator,profile,loop_uid,kind,role,key]);
 let instance=uid(&["instance",object,&id]);
 features.push(EvaluatedFeature{uid:id,instance_uid:Some(instance),kind,role,geometry});
}
/// Only the documented one-source -> Extrude -> Output graph and one literal,
/// identical resolved contour may supply generated feature IDs. None means
/// *no proof*, not an error or a licence to infer from the mesh.
pub fn proven_extrude_topology(input:&GeometryInput)->Option<EvaluatedTopology>{
 let (regions,depth)=resolved_regions(input)?;
 if !depth.is_finite()||!(0.001..=1e8).contains(&depth)||regions.len()!=1||!regions[0].holes.is_empty(){return None}
 let origin=input.operation_origin.as_ref()?;
 if origin.object_uid!=input.object_id||origin.nodes.len()<3||origin.profiles.len()!=1{return None}
 let profile=&origin.profiles[0];let polygon=profile.authored_polygon.as_ref()?;
 if profile.loop_uids!=vec![polygon.loop_uid.clone()]||!profile.shape_uids.is_empty() {return None}
 let source=origin.nodes.iter().find(|n|n.node_uid==profile.owner_node_uid&&n.operation_id==PROFILE2D_SOURCE)?;
 // The only additional ancestors of Profile2D may be explicit typed Parameter
 // source nodes, with no intermediate geometry operations or unproved origins.
 if source.source_node_uids.len()!=origin.nodes.len()-3{return None}
 let mut parameters=BTreeSet::new();
 for id in &source.source_node_uids {
  if !parameters.insert(id){return None}
  let node=origin.nodes.iter().find(|n|&n.node_uid==id)?;
  if node.operation_id!=PARAMETER_NODE||!node.source_node_uids.is_empty(){return None}
 }
 let operation=origin.nodes.iter().find(|n|n.operation_id==EXTRUDE&&n.source_node_uids==vec![source.node_uid.clone()])?;
 let output=origin.nodes.iter().find(|n|n.node_uid==origin.output_node_uid&&n.operation_id==OUTPUT&&n.source_node_uids==vec![operation.node_uid.clone()])?;
 if output.node_uid==operation.node_uid||operation.node_uid==source.node_uid{return None}
 let resolved=&regions[0].outer_loop;
 if resolved.loop_uid!=polygon.loop_uid||!aligns(&polygon.points,resolved){return None}
 let n=polygon.points.len();let coordinates:Vec<[f64;2]>=polygon.points.iter().map(|p|[p.u_mm,p.v_mm]).collect();
 if !valid_ring(&coordinates){return None}
 let mut seen=BTreeSet::new();
 if polygon.points.iter().any(|p|!seen.insert(p.point_uid.as_str())){return None}
 let lo=-depth/2.;let hi=depth/2.;let mut features=Vec::with_capacity(4*n+2);
 for (role,z) in [("cap.z-",lo),("cap.z+",hi)] {
  add(&mut features,&input.object_id,&operation.node_uid,&profile.profile_uid,&polygon.loop_uid,
   role,"cap","face",AnalyticFeatureGeometry::Polygon{vertices_mm:coordinates.iter().map(|p|[p[0],p[1],z]).collect()});
 }
 for i in 0..n {
  let a=&polygon.points[i];let b=&polygon.points[(i+1)%n];
  let p=[a.u_mm,a.v_mm];let q=[b.u_mm,b.v_mm];
  // Each side face is sourced from an UNORDERED pair of authored endpoint UIDs.
  // Never use one constant key for every side (RC25 duplicate Face UID bug).
  // Canonical ordering survives reversed/cyclic authored contour traversal.
  let edge_key=if a.point_uid<=b.point_uid {
   uid(&[&a.point_uid,&b.point_uid])
  }else{uid(&[&b.point_uid,&a.point_uid])};
  add(&mut features,&input.object_id,&operation.node_uid,&profile.profile_uid,&polygon.loop_uid,
   "side",&edge_key,"face",AnalyticFeatureGeometry::Polygon{vertices_mm:vec![[p[0],p[1],lo],[q[0],q[1],lo],[q[0],q[1],hi],[p[0],p[1],hi]]});
  for (role,z) in [("rim.z-",lo),("rim.z+",hi)] {
   add(&mut features,&input.object_id,&operation.node_uid,&profile.profile_uid,&polygon.loop_uid,
    role,&edge_key,"edge",AnalyticFeatureGeometry::Segment{start_mm:[p[0],p[1],z],end_mm:[q[0],q[1],z]});
  }
  add(&mut features,&input.object_id,&operation.node_uid,&profile.profile_uid,&polygon.loop_uid,
   "vertical",&a.point_uid,"edge",AnalyticFeatureGeometry::Segment{
    start_mm:[p[0],p[1],lo],end_mm:[p[0],p[1],hi]});
 }
 // Fail closed on any feature collision (includes future role/key regressions).
 let mut unique=BTreeSet::new();
 if features.iter().any(|f|!unique.insert(&f.uid)){return None}
 // Max 130 authored faces/edges at 32 points; no renderer or D3D12 topology IDs.
 Some(EvaluatedTopology{schema:TOPOLOGY_SCHEMA,status:"RESOLVED",reason:None,
  body_uid:Some(input.object_id.clone()),construction_uid:Some(operation.node_uid.clone()),
  instance_uid:Some(input.object_id.clone()),features,provenance:None,operation_origin:Some(origin.clone())})
}

#[cfg(test)] mod tests {
 use super::*;
 use crate::operation_origin::{OperationOriginTrace,OriginNodeEvidence,AuthoredProfileEvidence,AuthoredPolygonEvidence,AuthoredPolygonPoint,ORIGIN_SCHEMA};
 use crate::profile2d::{ResolvedPoint,ResolvedLoop,ResolvedRegion2D,VertexTreatment};
 fn input()->GeometryInput{
  let pts=vec![("a",-10.,-8.),("b",10.,-8.),("c",10.,8.),("d",-10.,8.)];
  let polygon=AuthoredPolygonEvidence{loop_uid:"outline".into(),points:pts.iter().map(|(id,u,v)|AuthoredPolygonPoint{point_uid:(*id).into(),u_mm:*u,v_mm:*v}).collect()};
  let nodes=vec![OriginNodeEvidence{node_uid:"profile".into(),operation_id:PROFILE2D_SOURCE.into(),effect:"PROFILE_SOURCE",source_node_uids:vec![]},
   OriginNodeEvidence{node_uid:"extrude".into(),operation_id:EXTRUDE.into(),effect:"TOPOLOGY_OPERATOR",source_node_uids:vec!["profile".into()]},
   OriginNodeEvidence{node_uid:"output".into(),operation_id:OUTPUT.into(),effect:"BODY_ASSEMBLY",source_node_uids:vec!["extrude".into()]}];
  let origin=OperationOriginTrace{schema:ORIGIN_SCHEMA,status:"ORIGIN_EVIDENCE_ONLY",object_uid:"obj".into(),output_node_uid:"output".into(),nodes,
   profiles:vec![AuthoredProfileEvidence{owner_node_uid:"profile".into(),profile_uid:"profile-01".into(),loop_uids:vec!["outline".into()],point_uids:pts.iter().map(|(id,_,_)|format!("7:outline:1:{id}")).collect(),shape_uids:vec![],authored_polygon:Some(polygon)}]};
  let resolved=ResolvedRegion2D{outer_loop:ResolvedLoop{loop_uid:"outline".into(),points:pts.iter().map(|(id,u,v)|ResolvedPoint{point_uid:(*id).into(),u:*u,v:*v,treatment:VertexTreatment::default()}).collect()},holes:vec![]};
  GeometryInput{object_id:"obj".into(),asset_id:"asset".into(),kind:"extrude".into(),dimensions:[20.,16.,12.],visible:true,
   profile:None,segments:None,regions:Some(vec![resolved]),bodies:None,sweep:None,primitive:None,topology_scope:None,operation_origin:Some(origin)}
 }
 #[test]fn literal_extrude_has_proven_caps_sides_and_edges(){
  let a=proven_extrude_topology(&input()).unwrap();assert_eq!(a.features.len(),18);
  assert_eq!(a.features.iter().filter(|f|f.kind=="face").count(),6);
  assert_eq!(a.features.iter().filter(|f|f.kind=="edge").count(),12);
  let mut resized=input();resized.dimensions[2]=36.;
  let b=proven_extrude_topology(&resized).unwrap();
  assert_eq!(a.features.iter().map(|f|&f.uid).collect::<Vec<_>>(),b.features.iter().map(|f|&f.uid).collect::<Vec<_>>());
  assert_ne!(a.features[0].geometry,b.features[0].geometry);
 }
 #[test]fn no_false_ids_on_changed_resolved_shape_or_holes(){
  let mut modified=input();modified.regions.as_mut().unwrap()[0].outer_loop.points[0].u+=0.01;
  assert!(proven_extrude_topology(&modified).is_none());
  let mut hole=input();let ring=hole.regions.as_ref().unwrap()[0].outer_loop.clone();
  hole.regions.as_mut().unwrap()[0].holes.push(ring);
  assert!(proven_extrude_topology(&hole).is_none());
 }
 #[test]fn no_false_ids_for_unknown_operator_or_shape_sample(){
  let mut a=input();a.operation_origin.as_mut().unwrap().nodes[1].operation_id="rw.operation.geometry.sweep".into();
  assert!(proven_extrude_topology(&a).is_none());
  let mut b=input();b.operation_origin.as_mut().unwrap().profiles[0].authored_polygon=None;
  assert!(proven_extrude_topology(&b).is_none());
 }
 #[test]fn real_authoring_graph_trace_proves_output_without_mesh_indices(){
  use crate::operation_graph::{OperationGraph,OperationNode,Connection};
  use serde_json::json;
  let node=|id:&str,op:&str,p|OperationNode{id:id.into(),operation_id:op.into(),parameters:p,
       position:[0.,0.],extensions:Default::default()};
  let graph=OperationGraph{nodes:vec![
   node("profile",PROFILE2D_SOURCE,json!({"profile2d":{"contract":"RW_KERNEL_PROFILE2D_2.0","profileUid":"profile-01","units":"mm","coordinateFrame":"LOCAL_UV","elements":[
      {"elementUid":"add-01","loopUid":"outline","operation":"ADD","points":[
       {"pointUid":"a","u":-10,"v":-8}, {"pointUid":"b","u":10,"v":-8},
       {"pointUid":"c","u":10,"v":8}, {"pointUid":"d","u":-10,"v":8}]}]}})),
   node("extrude",EXTRUDE,json!({"depth":12})),
   node("output",OUTPUT,json!({}))],
   connections:vec![Connection{from_node:"profile".into(),from_port:"profile2d".into(),to_node:"extrude".into(),to_port:"profile2d".into()},
     Connection{from_node:"extrude".into(),from_port:"geometry".into(),to_node:"output".into(),to_port:"port_0001".into()}],
   output_node:"output".into(),..Default::default()};
  // Resolve the actual typed RW_KERNEL Profile2D from this graph rather than
  // fabricating a mesh-index or a second contour evaluator for the test.
  let typed:crate::profile2d::Profile2D=serde_json::from_value(graph.nodes[0].parameters["profile2d"].clone()).unwrap();
  let resolved=crate::profile2d::resolve(&typed,&Default::default()).unwrap();
  let mut value=input();value.regions=Some(resolved.regions);
  value.operation_origin=Some(crate::operation_origin::trace_operation_origin("obj",&graph).unwrap());
  let proof=proven_extrude_topology(&value).unwrap();
  assert_eq!(proof.status,"RESOLVED");assert_eq!(proof.features.len(),18);
  // No fake rebind when a real modifier enters the chain.
  let mut modified=graph;
  modified.nodes.push(node("scale",crate::operation_graph::SCALE,json!({"scale":2})));
  modified.connections[1].from_node="scale".into();
  modified.connections.push(Connection{from_node:"extrude".into(),from_port:"geometry".into(),to_node:"scale".into(),to_port:"geometry".into()});
  value.operation_origin=Some(crate::operation_origin::trace_operation_origin("obj",&modified).unwrap());
  assert!(proven_extrude_topology(&value).is_none());
 }
 #[test]fn every_feature_uid_is_unique_and_side_uid_survives_contour_reversal(){
  let original=input();
  let features=proven_extrude_topology(&original).unwrap().features;
  let ids: BTreeSet<_>=features.iter().map(|f|f.uid.as_str()).collect();
  assert_eq!(ids.len(),features.len(),"CAD Face/Edge IDs must be injective");
  let sides: BTreeSet<_>=features.iter().filter(|f|f.kind=="face"&&f.role=="side").map(|f|f.uid.as_str()).collect();
  assert_eq!(sides.len(),4,"four authored sides need four different stable UIDs");
  let mut reversed=original.clone();
  reversed.operation_origin.as_mut().unwrap().profiles[0].authored_polygon.as_mut().unwrap().points.reverse();
  reversed.regions.as_mut().unwrap()[0].outer_loop.points.reverse();
  let reversed_ids: BTreeSet<_>=proven_extrude_topology(&reversed).unwrap().features.into_iter().map(|f|f.uid).collect();
  assert_eq!(ids.into_iter().map(str::to_owned).collect::<BTreeSet<_>>(),reversed_ids);
 }
 #[test]fn closed_length_expressions_prove_same_authored_features_but_dynamic_inputs_do_not(){
  use crate::operation_graph::{OperationGraph,OperationNode,Connection};
  use crate::expression::Quantity;
  use serde_json::json;
  let make_graph=|profile:crate::profile2d::Profile2D|{
   let node=|id:&str,op:&str,params|OperationNode{id:id.into(),operation_id:op.into(),parameters:params,position:[0.;2],extensions:Default::default()};
   OperationGraph{nodes:vec![
    node("profile",PROFILE2D_SOURCE,json!({"profile2d":profile})),
    node("extrude",EXTRUDE,json!({"depth":12})),
    node("output",OUTPUT,json!({}))],
    connections:vec![Connection{from_node:"profile".into(),from_port:"profile2d".into(),to_node:"extrude".into(),to_port:"profile2d".into()},
    Connection{from_node:"extrude".into(),from_port:"geometry".into(),to_node:"output".into(),to_port:"port_0001".into()}],
    output_node:"output".into(),..Default::default()}
  };
  let build=|graph:&OperationGraph,inputs:&std::collections::BTreeMap<String,Quantity>|{
   let typed:crate::profile2d::Profile2D=serde_json::from_value(graph.nodes[0].parameters["profile2d"].clone()).unwrap();
   let resolved=crate::profile2d::resolve(&typed,inputs).unwrap();
   let mut inp=input();inp.regions=Some(resolved.regions);
   inp.operation_origin=Some(crate::operation_origin::trace_operation_origin("obj",graph).unwrap());
   inp
  };
  let baseline=make_graph(crate::profile2d::default_literal_profile());
  let baseline_ids:BTreeSet<_>=proven_extrude_topology(&build(&baseline,&Default::default())).unwrap().features.into_iter().map(|f|f.uid).collect();
  let mut expr_profile=crate::profile2d::default_literal_profile();
  expr_profile.elements[0].points[0].u=json!({"op":"add","args":[{"const":8,"type":"length"},{"const":4,"type":"length"}]});
  let graph=make_graph(expr_profile.clone());
  let resolved=build(&graph,&Default::default());
  let proof=proven_extrude_topology(&resolved).unwrap();
  let proof_ids:BTreeSet<_>=proof.features.iter().map(|f|f.uid.clone()).collect();
  assert_eq!(baseline_ids,proof_ids);
  assert_eq!(proof_ids.len(),18);
  // Changing the expression without changing the resolved point must not rename a CAD feature.
  expr_profile.elements[0].points[0].u=json!({"op":"sub","args":[{"const":15,"type":"length"},{"const":3,"type":"length"}]});
  let second=proven_extrude_topology(&build(&make_graph(expr_profile.clone()),&Default::default())).unwrap();
  assert_eq!(proof_ids,second.features.iter().map(|f|f.uid.clone()).collect());
  // Dimension mismatch: a scalar expression is not a valid length coordinate.
  expr_profile.elements[0].points[0].u=json!({"const":12});
  let invalid_graph=make_graph(expr_profile.clone());
  let mut invalid=input();invalid.operation_origin=Some(crate::operation_origin::trace_operation_origin("obj",&invalid_graph).unwrap());
  assert!(proven_extrude_topology(&invalid).is_none());
  // An external input can resolve in Profile2D, but the origin trace has no pinned
  // environment. It must never manufacture stable CAD IDs from that value.
  expr_profile.elements[0].points[0].u=json!({"input":"Width"});
  let mut env=std::collections::BTreeMap::new();env.insert("Width".into(),Quantity::length(12.).unwrap());
  let dynamic=build(&make_graph(expr_profile),&env);
  assert!(proven_extrude_topology(&dynamic).is_none());
 }
 #[test]fn second_copy_cannot_alias_authored_output(){
  let mut copied=input();copied.object_id="obj-copy".into();copied.operation_origin.as_mut().unwrap().object_uid="obj-copy".into();
  let a=proven_extrude_topology(&input()).unwrap();let b=proven_extrude_topology(&copied).unwrap();
  assert_ne!(a.features[0].uid,b.features[0].uid);
 }

 #[test]fn cad_a_pinned_length_inputs_resolve_stable_extrude_ids_and_save_open(){
  use crate::operation_graph::{OperationGraph,OperationNode,Connection,OperationRegistry,PARAMETER_NODE};
  use crate::graph_parameters::define_parameter;
  use crate::expression::Quantity;
  use serde_json::json;
  let mut profile=crate::profile2d::default_literal_profile();
  let mut graph=OperationGraph::default();
  graph.nodes=vec![
   OperationNode{id:"profile".into(),operation_id:PROFILE2D_SOURCE.into(),parameters:json!({"profile2d":profile}),position:[0.;2],extensions:Default::default()},
   OperationNode{id:"extrude".into(),operation_id:EXTRUDE.into(),parameters:json!({"depth":12.}),position:[0.;2],extensions:Default::default()},
   OperationNode{id:"output".into(),operation_id:OUTPUT.into(),parameters:json!({}),position:[0.;2],extensions:Default::default()},
  ];
  graph.output_node="output".into();
  graph.connections=vec![
   Connection{from_node:"profile".into(),from_port:"profile2d".into(),to_node:"extrude".into(),to_port:"profile2d".into()},
   Connection{from_node:"extrude".into(),from_port:"geometry".into(),to_node:"output".into(),to_port:"port_0001".into()},
  ];
  let registry=OperationRegistry::with_builtins();
  let param=define_parameter(&mut graph,"Width","length").unwrap();
  let port=graph.add_port(&registry,"profile","values").unwrap();
  let original=graph.node("profile").unwrap().parameters["profile2d"]["elements"][0]["points"][0]["u"].as_f64().unwrap();
  graph.nodes.iter_mut().find(|n|n.id=="profile").unwrap().parameters["profile2d"]["elements"][0]["points"][0]["u"]=json!({"input":port});
  graph.insert(OperationNode{id:"width".into(),operation_id:PARAMETER_NODE.into(),parameters:json!({"parameterUid":param}),position:[0.;2],extensions:Default::default()}).unwrap();
  graph.connect(&registry,Connection{from_node:"width".into(),from_port:"value".into(),to_node:"profile".into(),to_port:port.clone()}).unwrap();
  let make=|g:&OperationGraph,value:f64|->GeometryInput{
   let overrides=std::collections::BTreeMap::from([(param.clone(),json!(value))]);
   let authored:crate::profile2d::Profile2D=serde_json::from_value(g.node("profile").unwrap().parameters["profile2d"].clone()).unwrap();
   let env=std::collections::BTreeMap::from([(port.clone(),Quantity::length(value).unwrap())]);
   let regions=crate::profile2d::resolve(&authored,&env).unwrap().regions;
   let mut result=input();result.regions=Some(regions);
   result.operation_origin=Some(crate::operation_origin::trace_operation_origin_with_values("obj",g,&overrides).unwrap());
   result
  };
  let before=make(&graph,original);let a=proven_extrude_topology(&before).unwrap();
  assert_eq!(a.features.len(),18);
  let distinct:BTreeSet<_>=a.features.iter().map(|f|&f.uid).collect();assert_eq!(distinct.len(),18);
  let after=make(&graph,original+2.);let b=proven_extrude_topology(&after).unwrap();
  assert_eq!(a.features.iter().map(|f|&f.uid).collect::<Vec<_>>(),b.features.iter().map(|f|&f.uid).collect::<Vec<_>>());
  assert_ne!(a.features[0].geometry,b.features[0].geometry);
  let saved=serde_json::to_vec(&graph).unwrap();
  let opened:OperationGraph=serde_json::from_slice(&saved).unwrap();
  let reopened=proven_extrude_topology(&make(&opened,original+2.)).unwrap();
  assert_eq!(b.features.iter().map(|f|&f.uid).collect::<Vec<_>>(),reopened.features.iter().map(|f|&f.uid).collect::<Vec<_>>());
  // Disconnecting the authoring source never promotes a coincident shape into a CAD proof.
  let mut unbound=opened.clone();unbound.connections.retain(|c|c.to_node!="profile"||c.to_port!=port);
  let mut not_proven=before.clone();
  not_proven.operation_origin=Some(crate::operation_origin::trace_operation_origin_with_values(
    "obj",&unbound,&std::collections::BTreeMap::from([(param,json!(original))])).unwrap());
  assert!(proven_extrude_topology(&not_proven).is_none());
 }
 #[test]fn cad_a_origin_rejects_invalid_type_and_untrusted_input_wires(){
  use crate::operation_graph::{OperationGraph,OperationNode,Connection,PARAMETER_NODE};
  use crate::graph_parameters::define_parameter;
  use serde_json::json;
  let mut graph=OperationGraph::default();
  graph.output_node="output".into();
  let mut profile=crate::profile2d::default_literal_profile();
  profile.elements[0].points[0].u=json!({"input":"port_0002"});
  for (id,op,params) in [
   ("profile",PROFILE2D_SOURCE,json!({"profile2d":profile})),
   ("extrude",EXTRUDE,json!({"depth":12})),
   ("output",OUTPUT,json!({})),
   ("p",PARAMETER_NODE,json!({"parameterUid":"gp_0001"}))
  ] {graph.nodes.push(OperationNode{id:id.into(),operation_id:op.into(),parameters:params,position:[0.;2],extensions:Default::default()});}
  let uid=define_parameter(&mut graph,"Width","scalar").unwrap();assert_eq!(uid,"gp_0001");
  graph.connections=vec![
   Connection{from_node:"p".into(),from_port:"value".into(),to_node:"profile".into(),to_port:"port_0002".into()},
   Connection{from_node:"profile".into(),from_port:"profile2d".into(),to_node:"extrude".into(),to_port:"profile2d".into()},
   Connection{from_node:"extrude".into(),from_port:"geometry".into(),to_node:"output".into(),to_port:"port_0001".into()},
  ];
  let origin=crate::operation_origin::trace_operation_origin_with_values("obj",&graph,&Default::default()).unwrap();
  assert!(origin.profiles[0].authored_polygon.is_none(),"scalar must never pass as a Length");
  graph.nodes.iter_mut().find(|n|n.id=="p").unwrap().operation_id="rw.operation.geometry.scale".into();
  let untrusted=crate::operation_origin::trace_operation_origin_with_values("obj",&graph,&Default::default()).unwrap();
  assert!(untrusted.profiles[0].authored_polygon.is_none());
 }
}
