//! J1: portable, object-scoped Construction JSON. No Scene/Resource identity.
//! Validation is pure; the editor owns the single atomic Document Command.
use crate::operation_graph::{OperationGraph,OperationRegistry,OUTPUT,PATH2D_SOURCE,PROFILE2D_SOURCE};
use serde::{Serialize,Deserialize};
use serde_json::Value;
use std::collections::{BTreeMap,BTreeSet};

pub const CONTRACT:&str="RW_CONSTRUCTION_JSON_1.0";
const MAX_BYTES:usize=4*1024*1024;
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ConstructionSource {pub object_type_id:String,pub provider_id:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ConstructionInterchange {
 pub contract:String,
 pub source:ConstructionSource,
 pub construction:OperationGraph,
 pub parameter_values:BTreeMap<String,Value>,
}
impl ConstructionInterchange {
 pub fn new(object_type_id:&str,provider_id:&str,construction:&OperationGraph,values:&BTreeMap<String,Value>)->Self{
  Self{contract:CONTRACT.into(),source:ConstructionSource{object_type_id:object_type_id.into(),provider_id:provider_id.into()},construction:construction.clone(),parameter_values:values.clone()}
 }
 pub fn parse(value:Value,registry:&OperationRegistry,object_type_id:&str,provider_id:&str)->Result<Self,String>{
  let bytes=serde_json::to_vec(&value).map_err(|_|"J1_JSON_SERIALIZE")?;
  if bytes.len()>MAX_BYTES{return Err("J1_FILE_TOO_LARGE".into())}
  let packet:Self=serde_json::from_value(value).map_err(|e|format!("J1_SCHEMA_INVALID:{e}"))?;
  if packet.contract!=CONTRACT{return Err("J1_CONTRACT_UNSUPPORTED".into())}
  if packet.source.object_type_id!=object_type_id||packet.source.provider_id!=provider_id{return Err("J1_OBJECT_TYPE_MISMATCH".into())}
  packet.validate(registry)?;Ok(packet)
 }
 pub fn validate(&self,registry:&OperationRegistry)->Result<(),String>{
  let g=&self.construction;
  if g.nodes.is_empty()||g.nodes.len()>512||g.connections.len()>2048||g.dynamic_ports.len()>2048||g.interface_parameters.len()>128{return Err("J1_GRAPH_LIMIT".into())}
  if g.output_node.is_empty(){return Err("J1_OUTPUT_MISSING".into())}
  let out=g.node(&g.output_node).ok_or("J1_OUTPUT_MISSING")?;
  if out.operation_id!=OUTPUT {return Err("J1_OUTPUT_TYPE_INVALID".into())}
  let mut ids=BTreeSet::new();
  for n in &g.nodes {
   if n.id.trim().is_empty()||n.id.len()>128||!ids.insert(&n.id){return Err("J1_NODE_UID_INVALID".into())}
   if n.position.iter().any(|p|!p.is_finite()||p.abs()>100000.){return Err("J1_NODE_POSITION_INVALID".into())}
   if !n.parameters.is_object(){return Err("J1_NODE_PARAMETERS_INVALID".into())}
   let descriptor=registry.operation(&n.operation_id)?;
   for p in n.parameters.as_object().unwrap().keys(){if !descriptor.parameters.iter().any(|field|&field.id==p){return Err("J1_NODE_PARAMETER_UNKNOWN".into())}}
   for p in &descriptor.parameters {
    if let Some(value)=n.parameters.get(&p.id){
     match p.kind.as_str(){
      "number"=>{let v=value.as_f64().ok_or("J1_NODE_NUMBER_INVALID")?;
       if !v.is_finite()||p.min.is_some_and(|min|v<min)||p.max.is_some_and(|max|v>max){return Err("J1_NODE_NUMBER_INVALID".into())}},
      "profile2d"=>{let profile:crate::profile2d::Profile2D=serde_json::from_value(value.clone()).map_err(|_|"J1_PROFILE_INVALID")?;crate::profile2d::validate_definition(&profile)?;},
      "path2d"=>{let path:crate::path2d::Path2D=serde_json::from_value(value.clone()).map_err(|_|"J1_PATH_INVALID")?;crate::path2d::validate_definition(&path)?;},
      "size_mode"=>{let mode=value.as_str().ok_or("J1_POLYGON_SIZE_MODE_INVALID")?;
       crate::primitive_solids::PolygonSizeMode::from_str(mode).map_err(|_|"J1_POLYGON_SIZE_MODE_INVALID")?;},
      "parameter_ref"=>{let uid=value.as_str().ok_or("J1_PARAMETER_REFERENCE_INVALID")?;if !uid.is_empty()&&!g.interface_parameters.iter().any(|gp|gp.uid==uid){return Err("J1_PARAMETER_REFERENCE_INVALID".into())}},
      _=>return Err("J1_PARAMETER_KIND_UNSUPPORTED".into()),
     }
    }
   }
   if n.operation_id==PATH2D_SOURCE && n.parameters.get("path2d").is_none(){return Err("J1_PATH_MISSING".into())}
   if n.operation_id==PROFILE2D_SOURCE && n.parameters.get("profile2d").is_none(){return Err("J1_PROFILE_MISSING".into())}
  }
  let mut port_uids=BTreeSet::new();
  for port in &g.dynamic_ports {
   if !ids.contains(&port.node_id)||port.port_uid.trim().is_empty()||!port_uids.insert((&port.node_id,&port.port_uid)){return Err("J1_DYNAMIC_PORT_INVALID".into())}
   let n=g.node(&port.node_id).unwrap();let desc=registry.operation(&n.operation_id)?;
   if !desc.dynamic_inputs.iter().any(|grp|grp.group_key==port.group_key){return Err("J1_DYNAMIC_GROUP_INVALID".into())}
  }
  let mut param_uids=BTreeSet::new();let mut targets=BTreeSet::new();
  for p in &g.interface_parameters {
   if p.uid.trim().is_empty()||p.label.trim().is_empty()||p.label.len()>64||!param_uids.insert(&p.uid){return Err("J1_PARAMETER_UID_INVALID".into())}
   if !matches!(p.visibility.as_str(),"public"|"advanced"|"internal"){return Err("J1_PARAMETER_VISIBILITY_INVALID".into())}
   if p.min.is_some_and(|v|!v.is_finite())||p.max.is_some_and(|v|!v.is_finite())||p.min.zip(p.max).is_some_and(|(a,b)|a>b){return Err("J1_PARAMETER_RANGE_INVALID".into())}
   p.validate(&p.default_value)?;
   if let Some(handle)=&p.direct_handle {if handle.axis>2||!handle.extent_factor.is_finite()||!handle.sign.is_finite()||handle.dimension_axes.iter().any(|a|*a>2){return Err("J1_DIRECT_HANDLE_INVALID".into())}}
   for binding in &p.bindings {
    let n=g.node(&binding.node_id).ok_or("J1_PARAMETER_TARGET_MISSING")?;
    let descriptor=registry.operation(&n.operation_id)?;
    if !descriptor.parameters.iter().any(|x|x.id==binding.parameter_id&&x.kind=="number"&&x.value_type.as_deref()==Some(p.value_type.as_str()))||!targets.insert((&binding.node_id,&binding.parameter_id)){return Err("J1_PARAMETER_BINDING_INVALID".into())}
   }
  }
  crate::graph_parameters::resolve_graph(g,&self.parameter_values)?;
  // connect() is the authoritative typed port checker. Reconstruct without altering authored data.
  let mut probe=g.clone();probe.connections.clear();let mut connected=BTreeSet::new();
  for c in &g.connections {
   if !connected.insert((&c.to_node,&c.to_port)){return Err("J1_DUPLICATE_INPUT_WIRE".into())}
   probe.connect(registry,c.clone())?;
  }
  probe.check_cycles()?;
  Ok(())
 }
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test]fn all_registered_primitive_object_types_roundtrip_j1() {
  let registry=OperationRegistry::with_builtins();let mut tested=0;
  for definition in crate::primitive_definition_registry::definitions() {
   for object in &definition.object_types {
    let graph=OperationGraph::primitive_default(&definition.operation_id).unwrap();
    let packet=ConstructionInterchange::new(&object.type_id,"rw.provider.primitives",&graph,&BTreeMap::new());
    let exported=serde_json::to_value(&packet).unwrap();
    let parsed=ConstructionInterchange::parse(exported,&registry,&object.type_id,"rw.provider.primitives")
      .unwrap_or_else(|e|panic!("J1 round-trip {}: {}",object.type_id,e));
    assert_eq!(serde_json::to_value(&parsed.construction).unwrap(),serde_json::to_value(&graph).unwrap());
    tested+=1;
   }
  }
  assert_eq!(tested,20);
 }
 #[test]fn imported_stale_parameter_counter_is_collision_and_overflow_safe() {
  let registry=OperationRegistry::with_builtins();let mut graph=OperationGraph::geometry_default();
  let first=crate::graph_parameters::define_parameter(&mut graph,"First","length").unwrap();
  graph.next_parameter_id=1;
  let packet=ConstructionInterchange::new("rw.geometry.box","rw.provider.primitives",&graph,&BTreeMap::new());
  let mut imported=ConstructionInterchange::parse(serde_json::to_value(&packet).unwrap(),&registry,"rw.geometry.box","rw.provider.primitives").unwrap();
  let second=crate::graph_parameters::define_parameter(&mut imported.construction,"Second","integer").unwrap();
  assert_ne!(first,second);
  imported.construction.next_parameter_id=u32::MAX;
  assert_eq!(crate::graph_parameters::define_parameter(&mut imported.construction,"Overflow","integer").unwrap_err(),"GRAPH_PARAMETER_UID_EXHAUSTED");
 }
 #[test]fn imported_stale_dynamic_port_counter_cannot_duplicate_port_identity() {
  let registry=OperationRegistry::with_builtins();let mut graph=OperationGraph::geometry_default();
  graph.add_port(&registry,"output","bodies").unwrap();
  graph.next_dynamic_port_id=2; // externally modified but schema-valid J1
  let packet=ConstructionInterchange::new("rw.geometry.box","rw.provider.primitives",&graph,&BTreeMap::new());
  let serialized=serde_json::to_value(&packet).unwrap();
  let mut parsed=ConstructionInterchange::parse(serialized,&registry,"rw.geometry.box","rw.provider.primitives").unwrap();
  let uid=parsed.construction.add_port(&registry,"output","bodies").unwrap();
  assert_eq!(uid,"port_0003");
  let ids=parsed.construction.dynamic_ports.iter().map(|p|p.port_uid.as_str()).collect::<BTreeSet<_>>();
  assert_eq!(ids.len(),parsed.construction.dynamic_ports.len());
  parsed.construction.next_dynamic_port_id=u32::MAX;
  assert_eq!(parsed.construction.add_port(&registry,"output","bodies").unwrap_err(),"GRAPH_PORT_ID_EXHAUSTED");
 }
 #[test]fn roundtrip_handle_and_reject_errors(){
  let registry=OperationRegistry::with_builtins();let g=OperationGraph::handle_default();let v=BTreeMap::new();
  let packet=ConstructionInterchange::new("rw.geometry.swept_handle","rw.provider.profiles",&g,&v);
  assert!(packet.validate(&registry).is_ok());
  let restored=ConstructionInterchange::parse(serde_json::to_value(&packet).unwrap(),&registry,&packet.source.object_type_id,&packet.source.provider_id).unwrap();
  assert_eq!(restored.construction.nodes.len(),g.nodes.len());
  let mut wrong=serde_json::to_value(&packet).unwrap();wrong["contract"]=serde_json::json!("RW_CONSTRUCTION_JSON_2.0");
  assert!(ConstructionInterchange::parse(wrong,&registry,&packet.source.object_type_id,&packet.source.provider_id).is_err());
  let mut broken=packet.clone();broken.construction.connections[0].from_node="missing".into();
  assert!(broken.validate(&registry).is_err());
  let mut duplicate=packet.clone();let duplicate_uid=duplicate.construction.nodes[0].id.clone();duplicate.construction.nodes[1].id=duplicate_uid;
  assert!(duplicate.validate(&registry).is_err());
  let mut orphan=packet.clone();orphan.parameter_values.insert("gp_orphan".into(),serde_json::json!(5));
  assert!(orphan.validate(&registry).is_err());
  let mut wrong_type=packet.clone();wrong_type.parameter_values.insert("gp_handle_w".into(),serde_json::json!("length"));
  assert!(wrong_type.validate(&registry).is_err());
  let mut wrong_port=packet.clone();wrong_port.construction.connections[0].to_port="port_missing".into();
  assert!(wrong_port.validate(&registry).is_err());
 }
}
