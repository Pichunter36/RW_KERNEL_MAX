//! Document-owned Graph Interface parameters: identity, validation and typed node bindings.
//! Editor is a projection, not the owner of these declarations or values.
use serde::{Deserialize,Serialize};
use serde_json::Value;
use std::collections::{BTreeMap,BTreeSet};
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase")]
pub struct ParameterBinding {pub node_id:String,pub parameter_id:String}
/// F0.1: an owned parameter is a public view of a local authored node field.
/// Incoming typed links override evaluation only, never its saved literal.
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase")]
pub struct ParameterOwner {pub node_id:String,pub parameter_id:String}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(rename_all="camelCase")]
pub struct GraphParameter {
 pub uid:String,pub label:String,pub value_type:String,pub unit:String,
 pub default_value:Value,pub min:Option<f64>,pub max:Option<f64>,
 #[serde(default="default_animatable")]pub animatable:bool,
 #[serde(default="default_visibility")]pub visibility:String,
 #[serde(default="default_editable")]pub editable:bool,
 #[serde(default,skip_serializing_if="Option::is_none")]pub direct_handle:Option<DirectParameterHandle>,
 #[serde(default)]pub bindings:Vec<ParameterBinding>,
 #[serde(default,skip_serializing_if="Option::is_none")]pub owner:Option<ParameterOwner>,
}
fn default_animatable()->bool{true}
fn default_visibility()->String{"public".into()}
fn default_editable()->bool{true}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(rename_all="camelCase")]
pub struct DirectParameterHandle {
    pub axis:u8,
    pub extent_factor:f64,
    pub sign:f64,
    /// Geometry dimension axes for cheap fallback previews; provider metadata, not a parameter UID heuristic.
    #[serde(default)] pub dimension_axes:Vec<u8>,
}

impl GraphParameter {
 pub fn validate(&self,value:&Value)->Result<(),String>{
  match self.value_type.as_str(){
   "length"|"angle"|"scalar"|"integer"=>{
    let n=value.as_f64().ok_or("GRAPH_PARAMETER_NUMBER_REQUIRED")?;
    if !n.is_finite() || self.min.is_some_and(|min|n<min) || self.max.is_some_and(|max|n>max) {return Err("GRAPH_PARAMETER_OUT_OF_RANGE".into())}
    if self.value_type=="integer" && n.fract()!=0. {return Err("GRAPH_PARAMETER_INTEGER_REQUIRED".into())}
   },
   "boolean"=>{if !value.is_boolean(){return Err("GRAPH_PARAMETER_BOOLEAN_REQUIRED".into())}},
   "vector3"|"color"=>{
    let a=value.as_array().ok_or("GRAPH_PARAMETER_VECTOR_REQUIRED")?;
    if a.len()!=3||a.iter().any(|x|x.as_f64().is_none_or(|v|!v.is_finite())){return Err("GRAPH_PARAMETER_VECTOR_INVALID".into())}
   },
   _=>return Err("GRAPH_PARAMETER_TYPE_UNKNOWN".into()),
  }
  Ok(())
 }
}
/// Register public, stable parameter identities for a primitive without creating
/// external Parameter source nodes or wires. Native node.parameters is the single
/// authored-value authority, including when a typed override is connected.
pub fn register_primitive_owned(graph:&mut crate::operation_graph::OperationGraph,node_id:&str)->Result<(),String>{
 let node=graph.node(node_id).ok_or("GRAPH_NODE_NOT_FOUND")?.clone();
 let Some(definition)=crate::primitive_definition_registry::by_operation(&node.operation_id) else{return Ok(())};
 for spec in &definition.fields{
  let field=spec.id.as_str();
  if graph.interface_parameters.iter().any(|p|p.owner.as_ref().is_some_and(|o|o.node_id==node_id && o.parameter_id==field)){continue;}
  if graph.interface_parameters.len()>=128{return Err("GRAPH_INTERFACE_LIMIT".into())}
  let uid=format!("gp_{node_id}_{field}");
  if graph.interface_parameters.iter().any(|p|p.uid==uid){return Err("GRAPH_PARAMETER_UID_CONFLICT".into())}
  let authored=node.parameters.get(field).cloned().ok_or("GRAPH_PARAMETER_OWNER_MISSING")?;
  let p=GraphParameter{
   uid,label:spec.label.clone(),value_type:spec.value_type.clone(),
   unit:match spec.value_type.as_str(){"integer"=>"","angle"=>"deg",_=>"mm"}.into(),
   default_value:authored.clone(),min:Some(spec.min),max:Some(spec.max),animatable:true,
   visibility:"public".into(),editable:true,
   direct_handle:spec.direct.as_ref().map(|d|DirectParameterHandle{
       axis:d.axis,extent_factor:d.extent_factor,sign:1.,dimension_axes:d.dimension_axes.clone(),
   }),bindings:vec![],owner:Some(ParameterOwner{node_id:node_id.into(),parameter_id:field.into()}),
  };
  p.validate(&authored)?;graph.interface_parameters.push(p);
 }
 Ok(())
}
/// Authored value of a declared parameter. For owned parameters the node field
/// wins; descriptor defaultValue is metadata, never an independent authority.
pub fn authored_value(graph:&crate::operation_graph::OperationGraph,values:&BTreeMap<String,Value>,param:&GraphParameter)->Result<Value,String>{
 if let Some(owner)=&param.owner{
  return graph.node(&owner.node_id).and_then(|n|n.parameters.get(&owner.parameter_id))
   .cloned().ok_or_else(||"GRAPH_PARAMETER_OWNER_MISSING".into());
 }
 Ok(values.get(&param.uid).cloned().unwrap_or_else(||param.default_value.clone()))
}
pub fn effective_owned_value(graph:&crate::operation_graph::OperationGraph,values:&BTreeMap<String,Value>,param:&GraphParameter)->Result<Value,String>{
 fn resolve(graph:&crate::operation_graph::OperationGraph,values:&BTreeMap<String,Value>,param:&GraphParameter,active:&mut BTreeSet<String>)->Result<Value,String>{
  if !active.insert(param.uid.clone()){return Err("GRAPH_PARAMETER_OWNER_CYCLE".into())}
  let result=(||{
   let Some(owner)=&param.owner else{return authored_value(graph,values,param)};
   let Some(wire)=graph.connections.iter().find(|c|c.to_node==owner.node_id && c.to_port==owner.parameter_id) else{return authored_value(graph,values,param)};
   let source=graph.node(&wire.from_node).ok_or("GRAPH_NODE_MISSING")?;
   if source.operation_id!=crate::operation_graph::PARAMETER_NODE {return Err("GRAPH_PARAMETER_NONPARAMETER_OVERRIDE_UNRESOLVED".into())}
   let uid=source.parameters.get("parameterUid").and_then(Value::as_str).ok_or("GRAPH_PARAMETER_REFERENCE_MISSING")?;
   let external=graph.interface_parameters.iter().find(|p|p.uid==uid).ok_or("GRAPH_PARAMETER_REFERENCE_MISSING")?;
   resolve(graph,values,external,active)
  })();
  active.remove(&param.uid);result
 }
 resolve(graph,values,param,&mut BTreeSet::new())
}

fn allocate_parameter_uid(graph:&mut crate::operation_graph::OperationGraph)->Result<String,String>{
 let mut serial=graph.next_parameter_id.max(1);
 loop{
  if serial>1_000_000{return Err("GRAPH_PARAMETER_UID_EXHAUSTED".into())}
  let uid=format!("gp_{serial:04}");
  serial=serial.checked_add(1).ok_or("GRAPH_PARAMETER_UID_EXHAUSTED")?;
  if !graph.interface_parameters.iter().any(|p|p.uid==uid){graph.next_parameter_id=serial;return Ok(uid)}
 }
}

pub fn expose_parameter(graph:&mut crate::operation_graph::OperationGraph,registry:&crate::operation_graph::OperationRegistry,node_id:&str,parameter_id:&str)->Result<String,String>{
 let node=graph.node(node_id).ok_or("GRAPH_NODE_NOT_FOUND")?;
 let descriptor=registry.operation(&node.operation_id)?;
 let field=descriptor.parameters.iter().find(|p|p.id==parameter_id).ok_or("NODE_PARAMETER_NOT_FOUND")?;
 if field.kind!="number"{return Err("ONLY_NUMERIC_EXPOSURE_SUPPORTED".into())}
 if graph.interface_parameters.len()>=128{return Err("GRAPH_INTERFACE_LIMIT".into())}
 if graph.interface_parameters.iter().any(|p|p.bindings.iter().any(|b|b.node_id==node_id&&b.parameter_id==parameter_id)){return Err("NODE_PARAMETER_ALREADY_EXPOSED".into())}
 if graph.connections.iter().any(|c|c.to_node==node_id&&c.to_port==parameter_id){return Err("GRAPH_PARAMETER_INPUT_CONFLICT".into())}
 let current=node.parameters.get(parameter_id).cloned().unwrap_or_else(||field.default_value.clone());
 let label=field.label.clone();
 let value_type=field.value_type.as_deref().ok_or("GRAPH_PARAMETER_DESCRIPTOR_TYPE_MISSING")?;
 let unit=match value_type{"integer"|"scalar"=>"","angle"=>"deg","length"=>"mm",_=>return Err("GRAPH_PARAMETER_DESCRIPTOR_TYPE_INVALID".into())};
 let uid=allocate_parameter_uid(graph)?;
 let entry=GraphParameter{uid:uid.clone(),label,value_type:value_type.into(),unit:unit.into(),default_value:current,min:field.min,max:field.max,animatable:true,visibility:"public".into(),editable:true,direct_handle:None,bindings:vec![ParameterBinding{node_id:node_id.into(),parameter_id:parameter_id.into()}],owner:None};
 entry.validate(&entry.default_value)?;graph.interface_parameters.push(entry);Ok(uid)
}
pub fn define_parameter(graph:&mut crate::operation_graph::OperationGraph,label:&str,value_type:&str)->Result<String,String>{
 if label.trim().is_empty()||label.len()>64{return Err("GRAPH_PARAMETER_LABEL_INVALID".into())}
 if graph.interface_parameters.len()>=128{return Err("GRAPH_INTERFACE_LIMIT".into())}
 let (default_value,unit)=match value_type{
  "scalar"=>(serde_json::json!(0.),""),"length"=>(serde_json::json!(0.),"mm"),
  "angle"=>(serde_json::json!(0.),"deg"),"integer"=>(serde_json::json!(0),""),
  "boolean"=>(serde_json::json!(false),""),"vector3"=>(serde_json::json!([0.,0.,0.]),"mm"),
  "color"=>(serde_json::json!([1.,1.,1.]),""),_=>return Err("GRAPH_PARAMETER_TYPE_UNKNOWN".into())};
 let uid=allocate_parameter_uid(graph)?;
 graph.interface_parameters.push(GraphParameter{uid:uid.clone(),label:label.into(),value_type:value_type.into(),unit:unit.into(),default_value,min:None,max:None,animatable:true,visibility:"public".into(),editable:true,direct_handle:None,bindings:vec![],owner:None});Ok(uid)
}
pub fn bind_parameter(graph:&mut crate::operation_graph::OperationGraph,registry:&crate::operation_graph::OperationRegistry,uid:&str,node_id:&str,field_id:&str,overrides:&BTreeMap<String,Value>)->Result<(),String>{
 let param=graph.interface_parameters.iter().find(|p|p.uid==uid).ok_or("GRAPH_PARAMETER_NOT_FOUND")?;
 let node=graph.node(node_id).ok_or("GRAPH_NODE_NOT_FOUND")?;
 let field=registry.operation(&node.operation_id)?.parameters.iter().find(|f|f.id==field_id).cloned().ok_or("NODE_PARAMETER_NOT_FOUND")?;
 if field.kind!="number"{return Err("GRAPH_PARAMETER_BINDING_TYPE_MISMATCH".into())}
 let expected=field.value_type.as_deref().ok_or("GRAPH_PARAMETER_DESCRIPTOR_TYPE_MISSING")?;
 if param.value_type!=expected{return Err("GRAPH_PARAMETER_BINDING_TYPE_MISMATCH".into())}
 let effective=overrides.get(uid).unwrap_or(&param.default_value);param.validate(effective)?;
 let n=effective.as_f64().ok_or("GRAPH_PARAMETER_NUMBER_REQUIRED")?;
 let out_of_range=field.min.is_some_and(|v|n<v)||field.max.is_some_and(|v|n>v);
 let first_bind=param.bindings.is_empty()&&!overrides.contains_key(uid);
 let target_literal=node.parameters.get(field_id).cloned().unwrap_or(field.default_value.clone());
 let suggested=target_literal.as_f64().unwrap_or(n);
 if out_of_range && !(first_bind && suggested.is_finite() &&
    field.min.is_none_or(|v|suggested>=v) && field.max.is_none_or(|v|suggested<=v) &&
    (param.value_type!="integer"||suggested.fract()==0.)){
    return Err("GRAPH_PARAMETER_TARGET_RANGE".into());
 }
 if graph.interface_parameters.iter().any(|p|p.bindings.iter().any(|b|b.node_id==node_id&&b.parameter_id==field_id)){return Err("NODE_PARAMETER_ALREADY_EXPOSED".into())}
 if graph.connections.iter().any(|c|c.to_node==node_id&&c.to_port==field_id){return Err("GRAPH_PARAMETER_INPUT_CONFLICT".into())}
 let public=graph.interface_parameters.iter_mut().find(|p|p.uid==uid).unwrap();
 if out_of_range && first_bind {public.default_value=target_literal;}
 public.bindings.push(ParameterBinding{node_id:node_id.into(),parameter_id:field_id.into()});Ok(())
}
pub fn resolve_graph(graph:&crate::operation_graph::OperationGraph,values:&BTreeMap<String,Value>)->Result<crate::operation_graph::OperationGraph,String>{
 let mut resolved=graph.clone();let mut targets=BTreeSet::new();
 for param in &graph.interface_parameters {
  if param.owner.is_some() && values.contains_key(&param.uid){return Err("GRAPH_PARAMETER_OWNED_OVERRIDE_FORBIDDEN".into())}
  let effective=authored_value(graph,values,param)?;param.validate(&effective)?;
  let value=&effective;
  for binding in &param.bindings{
   if !targets.insert((&binding.node_id,&binding.parameter_id)){return Err("GRAPH_PARAMETER_BINDING_CONFLICT".into())}
   let node=resolved.nodes.iter_mut().find(|n|n.id==binding.node_id).ok_or("GRAPH_PARAMETER_TARGET_MISSING")?;
   node.parameters.as_object_mut().ok_or("GRAPH_NODE_PARAMETERS_INVALID")?.insert(binding.parameter_id.clone(),value.clone());
  }
 }
 for key in values.keys(){if !graph.interface_parameters.iter().any(|p|&p.uid==key){return Err("GRAPH_PARAMETER_OVERRIDE_ORPHAN".into())}}
 Ok(resolved)
}
pub fn update_instance(graph:&crate::operation_graph::OperationGraph,values:&mut BTreeMap<String,Value>,uid:&str,value:&Value)->Result<(),String>{
 let param=graph.interface_parameters.iter().find(|p|p.uid==uid).ok_or("GRAPH_PARAMETER_NOT_FOUND")?;
 if !param.editable {return Err("PARAMETER_NOT_EDITABLE".into())}param.validate(value)?;
 if param.owner.is_some(){return Err("GRAPH_PARAMETER_OWNED_REQUIRES_NODE_COMMIT".into())}
 // Transaction semantics: caller commits cloned state after this returns successfully.
 values.insert(uid.into(),value.clone());Ok(())
}
#[cfg(test)]mod tests{
 use super::*;use serde_json::json;use crate::operation_graph::{OperationGraph,OperationRegistry,SCALE,OperationNode};
 #[test]fn independent_instances_and_defaults(){
 let mut g=OperationGraph::geometry_default();g.insert(OperationNode{id:"scale".into(),operation_id:SCALE.into(),parameters:json!({"factor":2.}),position:[1.,1.],extensions:Default::default()}).unwrap();
 let uid=expose_parameter(&mut g,&OperationRegistry::with_builtins(),"scale","factor").unwrap();
 let mut a=BTreeMap::new();update_instance(&g,&mut a,&uid,&json!(3.)).unwrap();
 let ra=resolve_graph(&g,&a).unwrap();let rb=resolve_graph(&g,&BTreeMap::new()).unwrap();
 assert_eq!(ra.node("scale").unwrap().parameters["factor"],json!(3.));
 assert_eq!(rb.node("scale").unwrap().parameters["factor"],json!(2.));
 assert_eq!(g.node("scale").unwrap().parameters["factor"],json!(2.));
 assert!(update_instance(&g,&mut a,&uid,&json!(-1.)).is_err());
 assert_eq!(a[&uid],json!(3.));
 }
 #[test]fn primitive_integer_types_are_explicit_and_bindable() {
  let registry=OperationRegistry::with_builtins();
  for (operation_id,field_id) in [
   (crate::operation_graph::PRIMITIVE_PRISM_N,"sides"),
   (crate::operation_graph::PRIMITIVE_FRUSTUM_N,"sides"),
   (crate::operation_graph::PRIMITIVE_ICOSPHERE,"subdivisions")
  ] {
   let desc=registry.operation(operation_id).unwrap();
   assert_eq!(desc.parameters.iter().find(|p|p.id==field_id).unwrap().value_type.as_deref(),Some("integer"));
   let mut graph=OperationGraph::primitive_default(operation_id).unwrap();
   let uid=define_parameter(&mut graph,"External Count","integer").unwrap();
   bind_parameter(&mut graph,&registry,&uid,"primitive",field_id,&BTreeMap::new()).unwrap();
   assert_eq!(graph.interface_parameters.iter().find(|p|p.uid==uid).unwrap().bindings.len(),1);
  }
  let mut graph=OperationGraph::primitive_default(crate::operation_graph::PRIMITIVE_ICOSPHERE).unwrap();
  let uid=define_parameter(&mut graph,"Wrong Scalar","scalar").unwrap();
  assert_eq!(bind_parameter(&mut graph,&registry,&uid,"primitive","subdivisions",&BTreeMap::new()).unwrap_err(),"GRAPH_PARAMETER_BINDING_TYPE_MISMATCH");
 }
 #[test]fn unknown_types_cannot_silently_pass(){let p=GraphParameter{uid:"p".into(),label:"x".into(),value_type:"boolean".into(),unit:"".into(),default_value:json!(true),min:None,max:None,animatable:true,visibility:"public".into(),editable:true,direct_handle:None,bindings:vec![],owner:None};assert!(p.validate(&json!(1)).is_err())}
}

/// One document mutation: create semantic Graph Parameter, a reference-only node,
/// and a typed wire to a declared numeric input. No hidden parallel binding.
pub fn expose_wired(graph:&mut crate::operation_graph::OperationGraph,registry:&crate::operation_graph::OperationRegistry,node_id:&str,field_id:&str)->Result<String,String>{
 use crate::operation_graph::{OperationNode,Connection,PARAMETER_NODE,PARAM_VALUE_TYPE};
 let source=graph.node(node_id).ok_or("GRAPH_NODE_NOT_FOUND")?.clone();
 if let Some(owned)=graph.interface_parameters.iter().find(|p|p.owner.as_ref().is_some_and(|o|o.node_id==node_id&&o.parameter_id==field_id)){
  let uid=owned.uid.clone();
  if let Some(ref_node)=graph.nodes.iter_mut().find(|n|n.operation_id==PARAMETER_NODE&&n.parameters.get("parameterUid").and_then(Value::as_str)==Some(uid.as_str())){
   let hidden=ref_node.extensions.get("hiddenInGraph").and_then(Value::as_bool).unwrap_or(false);
   ref_node.extensions.insert("hiddenInGraph".into(),serde_json::json!(!hidden));
   return Ok(uid);
  }
  let mut serial=1u32;let new_id=loop{let id=format!("parameter_{serial:04}");if graph.node(&id).is_none(){break id;}serial+=1};
  graph.insert(OperationNode{id:new_id,operation_id:PARAMETER_NODE.into(),parameters:serde_json::json!({"parameterUid":uid}),position:[(source.position[0]-235.).max(0.),source.position[1]+25.],extensions:Default::default()})?;
  return Ok(uid);
 }
 let descriptor=registry.operation(&source.operation_id)?;
 if !descriptor.optional_inputs.iter().any(|p|p.id==field_id&&p.type_id==PARAM_VALUE_TYPE){return Err("PARAMETER_INPUT_PORT_NOT_AVAILABLE".into())}
 let uid=expose_parameter(graph,registry,node_id,field_id)?;
 let param=graph.interface_parameters.iter_mut().find(|p|p.uid==uid).ok_or("GRAPH_PARAMETER_NOT_FOUND")?;
 param.bindings.clear();
 let mut serial=1u32;
 let node_uid=loop{let id=format!("parameter_{serial:04}");if graph.node(&id).is_none(){break id;}serial+=1;};
 graph.insert(OperationNode{id:node_uid.clone(),operation_id:PARAMETER_NODE.into(),parameters:serde_json::json!({"parameterUid":uid}),position:[(source.position[0]-235.).max(0.),source.position[1]+32.],extensions:Default::default()})?;
 graph.connect(registry,Connection{from_node:node_uid,from_port:"value".into(),to_node:node_id.into(),to_port:field_id.into()})?;
 Ok(uid)
}
pub fn update_presentation(graph:&mut crate::operation_graph::OperationGraph,uid:&str,visibility:&str,editable:bool)->Result<(),String>{
 if !["public","advanced","internal"].contains(&visibility){return Err("GRAPH_VISIBILITY_INVALID".into())}
 let p=graph.interface_parameters.iter_mut().find(|p|p.uid==uid).ok_or("GRAPH_PARAMETER_NOT_FOUND")?;
 p.visibility=visibility.into();p.editable=editable;Ok(())
}

#[cfg(test)]
mod stage_39b_tests {
    use super::*;
    use crate::operation_graph::{OperationGraph, OperationRegistry, PARAMETER_NODE};
    use serde_json::json;
    #[test]
    fn expose_creates_parameter_and_reference_wire_without_hidden_binding() {
        let mut graph=OperationGraph::pipe_default();
        let providers=OperationRegistry::with_builtins();
        let uid=expose_wired(&mut graph,&providers,"revolve","segments").unwrap();
        let param=graph.interface_parameters.iter().find(|p|p.uid==uid).unwrap();
        assert_eq!(param.value_type,"integer");
        assert!(param.bindings.is_empty());
        let node=graph.nodes.iter().find(|n|n.operation_id==PARAMETER_NODE&&n.parameters.get("parameterUid").and_then(serde_json::Value::as_str)==Some(uid.as_str())).unwrap();
        assert!(graph.connections.iter().any(|c|c.from_node==node.id&&c.from_port=="value"&&c.to_node=="revolve"&&c.to_port=="segments"));
        assert!(expose_wired(&mut graph,&providers,"revolve","segments").is_err());
    }
    #[test]
    fn visibility_is_document_metadata_and_readonly_is_enforced() {
        let mut graph=OperationGraph::pipe_default();
        update_presentation(&mut graph,"gp_outer","internal",false).unwrap();
        let param=graph.interface_parameters.iter().find(|p|p.uid=="gp_outer").unwrap();
        assert_eq!(param.visibility,"internal");
        assert!(!param.editable);
        let mut overrides=BTreeMap::new();
        assert_eq!(update_instance(&graph,&mut overrides,"gp_outer",&json!(32)).unwrap_err(),"PARAMETER_NOT_EDITABLE");
        let encoded=serde_json::to_value(&graph).unwrap();
        let decoded:OperationGraph=serde_json::from_value(encoded).unwrap();
        let handle=decoded.interface_parameters.iter().find(|p|p.uid=="gp_inner").unwrap().direct_handle.as_ref().unwrap();
        assert!(handle.dimension_axes.is_empty());
        assert!(update_presentation(&mut graph,"gp_outer","hidden",true).is_err());
    }
}
