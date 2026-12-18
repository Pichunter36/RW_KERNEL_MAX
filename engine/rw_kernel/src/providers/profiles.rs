//! Profile object provider. Owns the canonical payload and its construction starter.
use serde_json::{json, Value};
use crate::profile::{profile_bounds,validate_profile};
use crate::provider_registry::{ObjectProvider,ProviderDescriptor,TypeDescriptor,GeometrySource};
use crate::operation_graph::OperationGraph;
pub const TYPE_ID:&str="rw.geometry.revolved_profile";
pub const PROVIDER_ID:&str="rw.provider.profiles";
pub const PANEL_TYPE_ID:&str="rw.geometry.extruded_panel";
pub const HANDLE_TYPE_ID:&str="rw.geometry.swept_handle";
pub struct ProfileObjectProvider;
fn default_points()->Vec<[f64;2]>{vec![[12.,-30.],[12.,30.],[8.,30.],[8.,-30.]]}
impl ObjectProvider for ProfileObjectProvider {
 fn descriptor(&self)->ProviderDescriptor{ProviderDescriptor{provider_id:PROVIDER_ID.into(),label:"Profiles & Revolve".into(),version:"0.3.4".into(),types:vec![TypeDescriptor{type_id:TYPE_ID.into(),provider_id:PROVIDER_ID.into(),label:"Parametric Pipe".into(),capabilities:vec!["geometry.mesh".into(),"geometry.profile".into()],available:true},TypeDescriptor{type_id:PANEL_TYPE_ID.into(),provider_id:PROVIDER_ID.into(),label:"Panel / Circular Cut".into(),capabilities:vec!["geometry.mesh".into(),"geometry.profile".into()],available:true},TypeDescriptor{type_id:HANDLE_TYPE_ID.into(),provider_id:PROVIDER_ID.into(),label:"Parametric Door Handle".into(),capabilities:vec!["geometry.mesh".into(),"geometry.profile".into()],available:true}]}}
 fn default_payload(&self,type_id:&str)->Result<Value,String>{if type_id==HANDLE_TYPE_ID{return Ok(json!({"shape":"round_sweep"}))}if type_id==PANEL_TYPE_ID{return Ok(json!({"depth":12.0}))}if type_id!=TYPE_ID{return Err("PROVIDER_TYPE_UNSUPPORTED".into())}Ok(json!({"profile":default_points(),"segments":48}))}
 fn default_construction(&self,type_id:&str,_payload:&Value)->Option<OperationGraph>{match type_id {TYPE_ID=>Some(OperationGraph::pipe_default()),PANEL_TYPE_ID=>Some(OperationGraph::panel_default()),HANDLE_TYPE_ID=>Some(OperationGraph::handle_default()),_=>None}}
 fn geometry(&self,type_id:&str,payload:&Value)->Result<Option<GeometrySource>,String>{
  if type_id==HANDLE_TYPE_ID{
   // Fallback geometry for the immutable provider type. Object construction
   // normally evaluates the editable H1 graph with instance parameter values.
   // Never substitute a Box: it would violate the geometry contract if the graph is absent.
   let graph=OperationGraph::handle_default();
   let input=GeometrySource{kind:"box".into(),dimensions:[134.,59.,14.],asset_id:payload.get("assetId").and_then(Value::as_str).map(str::to_string),profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive:None};
   let parameters=graph.interface_parameters.iter().map(|param|{
     (param.uid.clone(),serde_json::json!({"value":param.default_value,"valueType":param.value_type,"unit":param.unit}))
   }).collect::<serde_json::Map<String,serde_json::Value>>();
   let context=serde_json::json!({"geometry":input,"graphParameters":parameters});
   let out=crate::operation_graph::OperationRegistry::with_builtins().evaluate(&graph,&context)?;
   let body_set:crate::body_set::BodySet=serde_json::from_value(out.data).map_err(|_|"HANDLE_DEFAULT_SWEEP_INVALID")?;
   return Ok(Some(GeometrySource{kind:"body_set".into(),dimensions:body_set.bounds(),asset_id:payload.get("assetId").and_then(Value::as_str).map(str::to_string),profile:None,segments:None,regions:None,bodies:Some(body_set),sweep:None,primitive:None}));
  }
  if type_id==PANEL_TYPE_ID{
    let depth=payload.get("depth").and_then(Value::as_f64).unwrap_or(12.0);
    let resolved=crate::profile2d::resolve(&crate::profile2d::default_panel_literal_profile(),&Default::default())?;
    return Ok(Some(GeometrySource{kind:"extrude".into(),dimensions:[120.0,80.0,depth],asset_id:payload.get("assetId").and_then(Value::as_str).map(str::to_string),profile:None,segments:None,regions:Some(resolved.regions),bodies:None,sweep:None,primitive:None}));
  }
  if type_id!=TYPE_ID{return Err("PROVIDER_TYPE_UNSUPPORTED".into())}
  let profile:Vec<[f64;2]>=serde_json::from_value(payload.get("profile").ok_or("PROFILE_MISSING")?.clone()).map_err(|_|"INVALID_PROFILE")?;
  let segments=u32::try_from(payload.get("segments").and_then(Value::as_u64).ok_or("INVALID_SEGMENTS")?).map_err(|_|"INVALID_SEGMENTS")?;
  validate_profile(&profile,segments)?;let dimensions=profile_bounds(&profile)?;
  Ok(Some(GeometrySource{kind:"revolve".into(),dimensions,asset_id:payload.get("assetId").and_then(Value::as_str).map(str::to_string),profile:Some(profile),segments:Some(segments),regions:None,bodies:None,sweep:None,primitive:None}))
 }
}
