//! Shared internal candidate adapter helpers. Material and Generator already
//! share the texture-engine dependency. No new evaluator or persisted graph.
use super::*;
pub(super) fn schema(path: &str, message: &str) -> crate::Diagnostic { error("PCS_RECIPE_SCHEMA", path, message) }
pub(super) fn from_value<T: serde::de::DeserializeOwned>(v: Value, path: &str) -> Result<T> {
    serde_json::from_value(v).map_err(|e| error("PCS_RECIPE_SCHEMA", path, e.to_string()))
}
pub(super) fn canonical_unit(quantity:QuantityKind,storage:Storage)->Option<&'static str>{
    use QuantityKind as Q; use Storage as S;
    match (quantity,storage) {
        (Q::Length,_) => Some("mm"), (Q::Angle,_) => Some("deg"), (Q::Coverage,_) => Some("ratio"),
        (Q::Luminance,_) => Some("cd/m2"), (Q::FilmThickness,_) => Some("um"),
        (Q::Pixel,_) => Some("px"), (Q::Cycles,_) => Some("cycles"), (Q::LinearColor,S::Color3) => Some("linear RGB"),
        (Q::LinearColor,S::Color4) => Some("linear RGBA"), _ => None,
    }
}
pub(super) fn parameter(v: Value, overrides: &BTreeMap<String, Value>) -> Result<(String, Parameter)> {
    use QuantityKind as Q; use Storage as S;
    let mut raw = v;
    let map = raw.as_object_mut().ok_or_else(|| schema("/parameters", "parameter object required"))?;
    let public = match map.remove("visibility").and_then(|v|v.as_str().map(str::to_owned)).as_deref() {
        Some("public") => true, Some("internal") => false,
        _ => return Err(schema("/parameters/visibility", "explicit internal/public visibility required")),
    };
    let quantity = match map.remove("quantity").and_then(|v|v.as_str().map(str::to_owned)).as_deref() {
        Some("scalar") => Q::Scalar, Some("length") => Q::Length, Some("angle") => Q::Angle,
        Some("count") => Q::Count, Some("seed") => Q::Seed, Some("coverage") => Q::Coverage,
        Some("linearColor") => Q::LinearColor, Some("linearColorComponent") => Q::LinearColorComponent,
        Some("pixel") => Q::Pixel, Some("boolean") => Q::Boolean,
        Some("cycles") => Q::Cycles, Some("instanceId") => Q::InstanceId,
        Some("ior")=>Q::Ior, Some("abbeNumber")=>Q::AbbeNumber, Some("luminance")=>Q::Luminance, Some("filmThickness")=>Q::FilmThickness,
        Some("transmissionScatter")=>Q::TransmissionScatter, Some("radiusScale")=>Q::RadiusScale, Some("worldDirection")=>Q::WorldDirection,
        _ => return Err(schema("/parameters/quantity", "unknown or unreviewed quantity")),
    };
    let p: crate::contract::Parameter = from_value(raw, "/parameters")?;
    let path = format!("/parameters/{}",p.id);
    if !valid_id(&p.id) { return Err(schema(&path, "invalid parameter ID")); }
    let storage = match p.ty.as_str() {
        "U.float" => S::Float, "U.int" => S::Integer, "U.bool" => S::Boolean,
        "U.vec2" => S::Vec2, "U.vec3" => S::Vec3, "U.ivec2" => S::IVec2,
        "U.color3" => S::Color3, "U.color4" => S::Color4,
        _ => return Err(error("PCS_METADATA_PENDING", &path, "unsupported parameter storage")),
    };
    let unit = canonical_unit(quantity,storage);
    if p.unit.as_deref()!=unit { return Err(error("PCS_QUANTITY_MISMATCH", &path, "parameter unit must be canonical")); }
    let d=Descriptor{storage,quantity,default:None,min:p.min.clone(),max:p.max.clone()};
    d.check(&path)?; d.check_value(&p.default,&path)?;
    crate::plan::check_parameter(&p,&p.default,&path)?;
    if let Some(v)=overrides.get(&p.id) {
        if !public { return Err(error("PCS_OVERRIDE_PRIVATE",&path,"internal parameter override")); }
        crate::plan::check_parameter(&p,v,&path)?;
    }
    Ok((p.id,Parameter{descriptor:d,public,value:p.default}))
}
fn check_ref(r: &Reference, visible: &BTreeSet<Endpoint>) -> Result<()> {
    if let Reference::Input{node_id,port_id,..}=r {
        if !visible.contains(&Endpoint::new(node_id,port_id)) { return Err(error("PCS_SOURCE_MISSING",format!("/nodes/{node_id}/inputs/{port_id}"),"not a declared Uniform input")); }
    }
    Ok(())
}
pub(super) fn check_source(s: &Source, visible: &BTreeSet<Endpoint>) -> Result<()> {
    match s {
        Source::Input{node_id,port_id,component} => check_ref(&Reference::Input{node_id:node_id.clone(),port_id:port_id.clone(),component:component.clone()},visible),
        Source::Expr{refs,..} => { for r in refs.values(){check_ref(r,visible)?;} Ok(()) },
        Source::Components{items} => { for s in items.values(){check_source(s,visible)?;} Ok(()) },
        _ => Ok(()),
    }
}

pub fn parse_candidate_json(raw: &str) -> Result<Value> { parse(raw) }

pub fn insert_candidate_parameter(graph: &mut Graph, raw: Value, internal_only: bool) -> Result<()> {
    let (id, p) = parameter(raw, &BTreeMap::new())?;
    if internal_only && p.public {
        return Err(error("PCS_OVERRIDE_PRIVATE", "/controls/parameters", "scene control parameters must be internal"));
    }
    if graph.parameters.contains_key(&id) {
        return Err(error("PCS_SOURCE_MISSING", "/controls/parameters", "duplicate parameter ID"));
    }
    graph.parameters.insert(id, p);
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ControlNode { id: String, op: String, inputs: BTreeMap<String, ControlRecord> }

/// Caller provides all occupied domain IDs, and one visibility set for real
/// authored inputs. A failed candidate is discarded by its domain adapter.
pub fn candidate_control_input_descriptor(op:&str,port:&str)->Result<Descriptor>{
    control_ops::input_descriptors(op).into_iter().find(|(p,_)|*p==port).map(|(_,d)|d).ok_or_else(||error("PCS_METADATA_PENDING","/controls/nodes","unknown Uniform input"))
}
/// Exact declared Uniform output (never a spatial field or an internal slot).
pub fn candidate_control_output_descriptor(op:&str)->Result<Descriptor>{
    control_ops::output_descriptor(op).ok_or_else(||error("PCS_METADATA_PENDING","/controls/nodes","unknown Uniform output"))
}
/// A typed reference component uses the same atom kind and bound projection
/// as the resolver; do not infer scalar semantics from a numeric value.
pub fn candidate_reference_component_descriptor(d:&Descriptor,component:Option<&str>)->Result<Descriptor>{
    if let Some(component)=component{
        if d.quantity==QuantityKind::WorldDirection{return Err(error("PCS_COMPONENT_CONFLICT","/controls","world direction is an atomic frame value"));}
        let i=d.components().iter().position(|c|*c==component&&!c.is_empty()).ok_or_else(||error("PCS_TYPE_MISMATCH","/controls","unknown reference component"))?;
        let atom=d.atom_type(i);
        let part=|v:&Option<Value>|v.as_ref().and_then(|v|v.get(i)).filter(|v|!v.is_null()).cloned();
        Ok(Descriptor{storage:atom.storage,quantity:atom.quantity,default:part(&d.default),min:part(&d.min),max:part(&d.max)})
    }else{Ok(d.clone())}
}
/// Exact parameter declaration shared by authoring domains, no UI units or bounds.
pub fn candidate_parameter_declaration(id:&str,d:&Descriptor,value:Value)->Result<Value>{
    use QuantityKind as Q;use Storage as S;
    let ty=match d.storage{S::Float=>"U.float",S::Integer=>"U.int",S::Boolean=>"U.bool",S::Vec2=>"U.vec2",S::Vec3=>"U.vec3",S::IVec2=>"U.ivec2",S::Color3=>"U.color3",S::Color4=>"U.color4"};
    let quantity=match d.quantity{Q::Scalar=>"scalar",Q::Length=>"length",Q::Angle=>"angle",Q::Count=>"count",Q::Seed=>"seed",Q::Coverage=>"coverage",Q::LinearColor=>"linearColor",Q::LinearColorComponent=>"linearColorComponent",Q::Pixel=>"pixel",Q::Boolean=>"boolean",Q::Cycles=>"cycles",Q::InstanceId=>"instanceId",Q::Ior=>"ior",Q::AbbeNumber=>"abbeNumber",Q::Luminance=>"luminance",Q::FilmThickness=>"filmThickness",Q::TransmissionScatter=>"transmissionScatter",Q::RadiusScale=>"radiusScale",Q::WorldDirection=>"worldDirection"};
    let mut result=serde_json::json!({"id":id,"type":ty,"quantity":quantity,"visibility":"internal","default":value});
    if let Some(unit)=canonical_unit(d.quantity,d.storage){result["unit"]=serde_json::json!(unit);}
    if let Some(v)=&d.min{result["min"]=v.clone();}if let Some(v)=&d.max{result["max"]=v.clone();}
    parameter(result.clone(),&BTreeMap::new())?;Ok(result)
}
pub fn insert_candidate_control_node(graph: &mut Graph, raw: Value, occupied: &mut BTreeSet<String>, visible: &mut BTreeSet<Endpoint>) -> Result<()> {
    let n: ControlNode = serde_json::from_value(raw).map_err(|e| error("PCS_CONTROL_SCHEMA", "/controls/nodes", e.to_string()))?;
    if !valid_id(&n.id) || !occupied.insert(n.id.clone()) {
        return Err(error("PCS_CONTROL_SCHEMA", "/controls/nodes", "invalid or duplicate node ID"));
    }
    let inputs = n.inputs.into_iter().map(|(id, record)| (id, record.control)).collect();
    visible.extend(control_ops::insert(graph, &n.id, &n.op, inputs)?);
    Ok(())
}

pub fn resolve_candidate_projection(graph: &Graph, visible: &BTreeSet<Endpoint>, remaining_edges: usize) -> Result<(BTreeMap<Endpoint, Value>, usize)> {
    for slot in graph.slots.values() {
        if let Some(source) = &slot.control.source { check_source(source, visible)?; }
    }
    graph.resolve_counted(&BTreeMap::new(), remaining_edges)
}
