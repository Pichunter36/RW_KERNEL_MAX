//! II3-B2B3-B1 — authored operation-origin evidence, not generated CAD face IDs.
//!
//! The topology of an Extrude/Sweep/CSG output is not recoverable by comparing
//! triangulations. This trace records only PROVABLE source operation/node and
//! Profile2D contour identity from the Document construction graph. It never
//! claims generated / split / merged face identity without an operation mapping.
use std::collections::{BTreeMap,BTreeSet};
use serde::Serialize;
use crate::operation_graph::{OperationGraph,PROFILE2D_SOURCE,PARAMETER_NODE,EXTRUDE,SWEEP_2D,REVOLVE,
    PRIMITIVE_BOX,PRIMITIVE_CYLINDER,SOURCE,SCALE,MAKE_BODY,TRANSFORM_BODY,OUTPUT};

pub const ORIGIN_SCHEMA:&str="rw.kernel.operation-origin/1";
const MAX_NODES:usize=128;
const MAX_LINKS:usize=256;
const MAX_PROFILE_REFS:usize=256;

#[derive(Clone,Debug,PartialEq,Serialize)]
#[serde(rename_all="camelCase")]
pub struct OriginNodeEvidence {
    pub node_uid:String,
    pub operation_id:String,
    /// SOURCE / PROFILE_SOURCE / GEOMETRY_MODIFIER / TOPOLOGY_OPERATOR /
    /// BODY_ASSEMBLY / UNKNOWN. Never implies an edge rebind.
    pub effect:&'static str,
    /// Authored incoming node UID only; no inferred mesh feature mapping.
    pub source_node_uids:Vec<String>,
}
/// Literal authored points (not sampled shapes). Published only for one simple
/// additive contour with no mirroring/repeats/treatment/boolean operators.
/// Evaluation MUST match it against resolved geometry before output IDs exist.
#[derive(Clone,Debug,PartialEq,Serialize)]
#[serde(rename_all="camelCase")]
pub struct AuthoredPolygonPoint {pub point_uid:String,pub u_mm:f64,pub v_mm:f64}
#[derive(Clone,Debug,PartialEq,Serialize)]
#[serde(rename_all="camelCase")]
pub struct AuthoredPolygonEvidence {pub loop_uid:String,pub points:Vec<AuthoredPolygonPoint>}

#[derive(Clone,Debug,PartialEq,Serialize)]
#[serde(rename_all="camelCase")]
pub struct AuthoredProfileEvidence {
    pub owner_node_uid:String,
    pub profile_uid:String,
    pub loop_uids:Vec<String>,
    pub point_uids:Vec<String>,
    pub shape_uids:Vec<String>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub authored_polygon:Option<AuthoredPolygonEvidence>,
}
#[derive(Clone,Debug,PartialEq,Serialize)]
#[serde(rename_all="camelCase")]
pub struct OperationOriginTrace {
    pub schema:&'static str,
    /// Origin evidence only. Output CAD feature identity remains unresolved
    /// unless a separately proven analytic topology contract resolves it.
    pub status:&'static str,
    pub object_uid:String,
    pub output_node_uid:String,
    pub nodes:Vec<OriginNodeEvidence>,
    pub profiles:Vec<AuthoredProfileEvidence>,
}
fn valid_uid(s:&str)->bool {
    !s.is_empty()&&s.len()<=256&&!s.chars().any(char::is_control)
}
fn field_uid<'a>(value:&'a serde_json::Value,key:&str)->Result<&'a str,String>{
    let uid=value.get(key).and_then(|v|v.as_str()).ok_or("RW_KERNEL_ORIGIN_PROFILE_UID_MISSING")?;
    if !valid_uid(uid){return Err("RW_KERNEL_ORIGIN_PROFILE_UID_INVALID".into())}
    Ok(uid)
}
/// Extract AUTHORING Profile2D refs, never tessellated sample points or
/// boolean-generated contours. Full node qualification is required by consumers.
fn profile_evidence(node_uid:&str,parameters:&serde_json::Value,
 pinned_inputs:&BTreeMap<String,crate::expression::Quantity>,trusted_inputs:bool)
 ->Result<AuthoredProfileEvidence,String> {
    let profile=parameters.get("profile2d").ok_or("RW_KERNEL_ORIGIN_PROFILE_MISSING")?;
    let profile_uid=field_uid(profile,"profileUid")?.to_owned();
    let elements=profile.get("elements").and_then(|e|e.as_array())
        .ok_or("RW_KERNEL_ORIGIN_PROFILE_ELEMENTS_INVALID")?;
    if elements.len()>MAX_PROFILE_REFS{return Err("RW_KERNEL_ORIGIN_PROFILE_BUDGET".into())}
    let mut loops=BTreeSet::new();let mut points=BTreeSet::new();let mut shapes=BTreeSet::new();
    for element in elements {
        let loop_uid=field_uid(element,"loopUid")?.to_owned();
        if !loops.insert(loop_uid.clone()){return Err("RW_KERNEL_ORIGIN_PROFILE_LOOP_DUPLICATE".into())}
        // ProfileLoop.points is #[serde(default)]; a semantic shape may omit
        // it entirely and is still a valid authored Profile2D.
        let pts=element.get("points").and_then(|p|p.as_array());
        if element.get("points").is_some() && pts.is_none(){
            return Err("RW_KERNEL_ORIGIN_PROFILE_POINTS_INVALID".into())
        }
        if let Some(pts)=pts { for pt in pts {
            let uid=field_uid(pt,"pointUid")?;
            // Point UID is local to its authored contour; independent loops may
            // legitimately reuse a point label.
            if !points.insert(format!("{}:{}:{}:{}",loop_uid.len(),loop_uid,uid.len(),uid)) {
                return Err("RW_KERNEL_ORIGIN_PROFILE_POINT_DUPLICATE".into())
            }
        }}
        if points.len()>MAX_PROFILE_REFS{return Err("RW_KERNEL_ORIGIN_PROFILE_BUDGET".into())}
        if let Some(shape)=element.get("shape").filter(|v|!v.is_null()){
            let uid=field_uid(shape,"shapeUid")?;
            if !shapes.insert(uid.to_owned()) {return Err("RW_KERNEL_ORIGIN_PROFILE_SHAPE_DUPLICATE".into())}
        }
    }
    // CAD-A: values on explicit ParameterNode -> Profile2D wires are derived
    // from the same Document-owned graph interface snapshot as evaluation.
    // Non-parameter/ambiguous links never produce CAD identities.
    fn proven_length_coordinate(value:&serde_json::Value,
      inputs:&BTreeMap<String,crate::expression::Quantity>)->Option<f64>{
        if let Some(n)=value.as_f64(){return (n.is_finite()&&n.abs()<=1e9).then_some(n)}
        crate::expression::validate_ast(value).ok()?;
        let value=crate::expression::evaluate(value,inputs).ok()?;
        (value.dimension==crate::expression::Dimension::Length
            &&value.value.is_finite()&&value.value.abs()<=1e9).then_some(value.value)
    }
    // B2B3-B2A/B1 proof candidate: a single additive, unmodified contour,
    // with literal coordinates or CLOSED length-valued expression ASTs.

    // A shape's generated sample points, disabled elements, booleans, mirrors,
    // repeats and treated corners are intentionally NOT authoring evidence.
    let authored_polygon=if elements.len()==1 {
        let element=&elements[0];
        let eligible=element.get("operation").and_then(|v|v.as_str())==Some("ADD")
            && element.get("enabled").and_then(|v|v.as_bool())!=Some(false)
            && element.get("shape").is_none_or(|v|v.is_null())
            && element.get("mirror").is_none_or(|v|v.is_null())
            && element.get("repeat").is_none_or(|v|v.is_null())
            && element.get("cornerTreatment").is_none_or(|v|v.is_null())
            && element.get("points").and_then(|v|v.as_array()).is_some_and(|p|(3..=32).contains(&p.len()));
        if eligible && trusted_inputs {
            let mut vertices=Vec::new();
            let mut literal=true; // Fail closed on unbound/ill-typed expressions.
            for point in element["points"].as_array().expect("eligible array") {
                let (Some(uid),Some(u),Some(v))=(point.get("pointUid").and_then(|v|v.as_str()),
                    point.get("u").and_then(|v|proven_length_coordinate(v,pinned_inputs)),point.get("v").and_then(|v|proven_length_coordinate(v,pinned_inputs))) else {literal=false;break};
                if !valid_uid(uid)||!u.is_finite()||!v.is_finite()||u.abs()>1e9||v.abs()>1e9 ||
                    point.get("treatment").is_some_and(|t|t.get("kind").and_then(|v|v.as_str())!=Some("corner")){
                    literal=false;break
                }
                vertices.push(AuthoredPolygonPoint{point_uid:uid.into(),u_mm:u,v_mm:v});
            }
            if literal {Some(AuthoredPolygonEvidence{loop_uid:field_uid(element,"loopUid")?.into(),points:vertices})}
            else {None}
        }else{None}
    }else{None};
    Ok(AuthoredProfileEvidence{owner_node_uid:node_uid.into(),profile_uid,
        loop_uids:loops.into_iter().collect(),point_uids:points.into_iter().collect(),
        shape_uids:shapes.into_iter().collect(),authored_polygon})
}
fn effect(id:&str)->&'static str {
    match id {
        PROFILE2D_SOURCE=>"PROFILE_SOURCE",
        PRIMITIVE_BOX|PRIMITIVE_CYLINDER|SOURCE=>"SOURCE",
        SCALE|TRANSFORM_BODY=>"GEOMETRY_MODIFIER",
        EXTRUDE|SWEEP_2D|REVOLVE=>"TOPOLOGY_OPERATOR",
        MAKE_BODY|OUTPUT=>"BODY_ASSEMBLY",
        _=>"UNKNOWN",
    }
}
/// Capture only ancestors of the authored output; disconnected scratch nodes
/// and transient preview/cache IDs must not contaminate the origin contract.
/// Nodes and links are strictly validated before publication. No graph or
/// Document mutation and no generated CAD face/edge UID allocation occurs.
pub fn trace_operation_origin(object_uid:&str,graph:&OperationGraph)
 ->Result<OperationOriginTrace,String>{
    trace_operation_origin_with_values(object_uid,graph,&BTreeMap::new())
}
/// Same authoring environment as the canonical Construction Graph evaluator.
/// Only typed, declared ParameterNode connections can supply pinned coordinates;
/// the document's effective parameter values are read, never guessed from mesh.
/// The supplied values are an immutable snapshot of document instance overrides.
pub fn trace_operation_origin_with_values(
 object_uid:&str,graph:&OperationGraph,values:&BTreeMap<String,serde_json::Value>
)->Result<OperationOriginTrace,String>{
    if !valid_uid(object_uid)||!valid_uid(&graph.output_node){
        return Err("RW_KERNEL_ORIGIN_OWNER_INVALID".into())
    }
    if graph.nodes.len()>MAX_NODES||graph.connections.len()>MAX_LINKS {
        return Err("RW_KERNEL_ORIGIN_GRAPH_BUDGET".into())
    }
    graph.check_cycles()?;
    let mut nodes=BTreeMap::new();
    for node in &graph.nodes {
        if !valid_uid(&node.id)||nodes.insert(node.id.as_str(),node).is_some(){
            return Err("RW_KERNEL_ORIGIN_DUPLICATE_NODE_UID".into())
        }
    }
    if !nodes.contains_key(graph.output_node.as_str()){
        return Err("RW_KERNEL_ORIGIN_OUTPUT_MISSING".into())
    }
    let mut parents:BTreeMap<&str,BTreeSet<&str>>=BTreeMap::new();
    for c in &graph.connections {
        if !nodes.contains_key(c.from_node.as_str())||!nodes.contains_key(c.to_node.as_str()){
            return Err("RW_KERNEL_ORIGIN_CONNECTION_NODE_MISSING".into())
        }
        parents.entry(c.to_node.as_str()).or_default().insert(c.from_node.as_str());
    }
    let mut visiting=vec![graph.output_node.as_str()];
    let mut reachable=BTreeSet::new();
    while let Some(id)=visiting.pop(){
        if !reachable.insert(id){continue}
        if let Some(src)=parents.get(id){visiting.extend(src.iter().copied());}
    }
    // Graph Parameter bindings can rewrite node parameters at evaluation time.
    // The proof must inspect that same resolved graph, not the pre-binding data.
    let resolved=crate::graph_parameters::resolve_graph(graph,values)?;
    let mut evidence=Vec::with_capacity(reachable.len());
    let mut profiles=Vec::new();
    for id in reachable {
        let node=nodes.get(id).ok_or("RW_KERNEL_ORIGIN_NODE_MISSING")?;
        if node.operation_id==PROFILE2D_SOURCE {
            let mut env=BTreeMap::new();
            let mut trusted=true;
            for wire in graph.connections.iter().filter(|c|c.to_node==id) {
                let Some(from)=nodes.get(wire.from_node.as_str()) else {trusted=false;break};
                if from.operation_id!=PARAMETER_NODE || wire.from_port!="value" || env.contains_key(&wire.to_port) ||
                    !graph.dynamic_ports.iter().any(|p|p.node_id==id && p.port_uid==wire.to_port && p.group_key=="values") {
                    trusted=false;break
                }
                let Some(param_uid)=from.parameters.get("parameterUid").and_then(|v|v.as_str()) else {trusted=false;break};
                let Some(param)=graph.interface_parameters.iter().find(|p|p.uid==param_uid) else {trusted=false;break};
                let Ok(value)=crate::graph_parameters::effective_owned_value(graph,values,param) else {trusted=false;break};
                if param.validate(&value).is_err(){trusted=false;break}
                let envelope=serde_json::json!({"value":value,"valueType":param.value_type,"unit":param.unit});
                let Ok(quantity)=crate::expression::Quantity::from_envelope(&envelope) else {trusted=false;break};
                env.insert(wire.to_port.clone(),quantity);
            }
            let actual=resolved.node(id).ok_or("RW_KERNEL_ORIGIN_NODE_MISSING")?;
            profiles.push(profile_evidence(id,&actual.parameters,&env,trusted)?);
        }
        evidence.push(OriginNodeEvidence{node_uid:id.to_owned(),operation_id:node.operation_id.clone(),
            effect:effect(&node.operation_id),
            source_node_uids:parents.get(id).map(|s|s.iter().map(|id|(*id).to_owned()).collect()).unwrap_or_default()});
    }
    Ok(OperationOriginTrace{schema:ORIGIN_SCHEMA,status:"ORIGIN_EVIDENCE_ONLY",
        object_uid:object_uid.to_owned(),output_node_uid:graph.output_node.clone(),nodes:evidence,profiles})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation_graph::{OperationNode,Connection};
    use serde_json::json;
    fn node(id:&str,op:&str,params:serde_json::Value)->OperationNode {
        OperationNode{id:id.into(),operation_id:op.into(),parameters:params,position:[0.;2],extensions:Default::default()}
    }
    fn graph()->OperationGraph {
        let mut graph=OperationGraph::default();
        graph.nodes=vec![
            node("profile",PROFILE2D_SOURCE,json!({"profile2d":{
                "profileUid":"profile_authored","elements":[
                  {"loopUid":"outer","points":[{"pointUid":"a"},{"pointUid":"b"}]},
                  {"loopUid":"hole","shape":{"shapeUid":"circular_hole"},"points":[]}
                ]}})),
            node("extrude",EXTRUDE,json!({"height":20})),
            node("output",OUTPUT,json!({})),
            node("scratch",PRIMITIVE_BOX,json!({})),
        ];
        graph.output_node="output".into();
        graph.connections=vec![
            Connection{from_node:"profile".into(),from_port:"profile2d".into(),to_node:"extrude".into(),to_port:"profile2d".into()},
            Connection{from_node:"extrude".into(),from_port:"geometry".into(),to_node:"output".into(),to_port:"body".into()},
        ];graph
    }
    #[test]fn authored_profile_and_operation_uid_survive_resizing_without_mesh_ids(){
        let mut g=graph();
        let first=trace_operation_origin("object_01",&g).unwrap();
        assert_eq!(first.status,"ORIGIN_EVIDENCE_ONLY");
        assert_eq!(first.nodes.len(),3); // disconnected scratch node ignored
        assert_eq!(first.profiles[0].loop_uids,vec!["hole","outer"]);
        assert_eq!(first.profiles[0].shape_uids,vec!["circular_hole"]);
        assert!(first.nodes.iter().any(|n|n.operation_id==EXTRUDE&&n.effect=="TOPOLOGY_OPERATOR"));
        g.nodes.iter_mut().find(|n|n.id=="extrude").unwrap().parameters=json!({"height":50});
        let resized=trace_operation_origin("object_01",&g).unwrap();
        assert_eq!(first,resized); // no coordinate/mesh hash in authored identities
    }
    #[test]fn copied_object_qualifies_same_profile_uids(){
        let a=trace_operation_origin("object_01",&graph()).unwrap();
        let b=trace_operation_origin("object_02",&graph()).unwrap();
        assert_ne!(a.object_uid,b.object_uid);
        assert_eq!(a.profiles,b.profiles);
    }
    #[test]fn duplicate_profile_loop_uid_is_rejected(){
        let mut g=graph();
        let profile=&mut g.nodes[0].parameters["profile2d"]["elements"][1];
        profile["loopUid"]=json!("outer");
        assert_eq!(trace_operation_origin("obj",&g).unwrap_err(),"RW_KERNEL_ORIGIN_PROFILE_LOOP_DUPLICATE");
    }
    #[test]fn semantic_shape_without_points_is_valid_authored_source(){
        let mut g=graph();
        g.nodes[0].parameters["profile2d"]["elements"][1]
            .as_object_mut().unwrap().remove("points");
        let origin=trace_operation_origin("obj",&g).unwrap();
        assert_eq!(origin.profiles[0].shape_uids,vec!["circular_hole"]);
        assert_eq!(origin.profiles[0].point_uids.len(),2);
    }
    #[test]fn disconnected_invalid_source_is_not_published(){
        let mut g=graph();
        g.nodes.push(node("orphan",PROFILE2D_SOURCE,json!({"profile2d":null})));
        assert_eq!(trace_operation_origin("obj",&g).unwrap().profiles.len(),1);
    }
}
