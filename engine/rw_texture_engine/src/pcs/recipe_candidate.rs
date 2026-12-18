//! Internal executable /0.4 candidate reader. The document is immutable; only
//! ephemeral native literals and existing spatial operators reach the planner.
//! No Host, publication, persistence, or runtime version switch here.
use super::*;
use crate::{authoring, contract::{Input, Instance, ResourceRef}, registry::{self, Op}};
use super::generator_adapter::{descriptor, PortDescriptor, spatial_edges};
use serde_json::json;
use super::composite_candidate::Session;
pub(super) mod uniform_boundary;

pub const RECIPE_CANDIDATE_SCHEMA: &str = "rw.texture.recipe/0.4";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CandidateNode { id: String, op: String, inputs: BTreeMap<String, Value>, #[serde(rename="valueDescriptor")] value_descriptor: Option<control_ops::ValueDescriptor>, #[serde(default,rename="fieldFallbacks")] field_fallbacks: BTreeMap<String,Vec<Value>> }

use super::domain_projection::{schema, from_value, parameter};
/// Enum local-only admission. No enum binding across domains until the explicit
/// typed enum policy is ready. Contextual defaults use existing tile policy.
fn local_enum(op: &str, port: &str, control: Control, boundary: &str, path: &str) -> Result<Value> {
    if control.source.is_some() { return Err(error("PCS_METADATA_PENDING",path,"enum source not qualified")); }
    let m=authoring::parameter_metadata(op,port).ok_or_else(||error("PCS_METADATA_PENDING",path,"enum metadata missing"))?;
    if m.get("inputRole").and_then(Value::as_str)!=Some("uniform") || m.get("metadataVersion").and_then(Value::as_u64)!=Some(1) {
        return Err(error("PCS_METADATA_PENDING",path,"enum metadata version mismatch"));
    }
    let value=match control.local {
        Local::Literal{value} => value,
        Local::Default {} if authoring::default_boundary(op,port) => json!(boundary),
        Local::Default {} if m.get("defaultFrom").is_none() => m.get("default").cloned().ok_or_else(||error("PCS_SOURCE_MISSING",path,"enum default missing"))?,
        _ => return Err(error("PCS_METADATA_PENDING",path,"unreviewed contextual default")),
    };
    let choices=m.get("values").and_then(Value::as_array).ok_or_else(||error("PCS_METADATA_PENDING",path,"enum choices missing"))?;
    if !value.is_string()||!choices.contains(&value){return Err(error("PCS_CONSTRAINT",path,"invalid enum choice"));}
    Ok(value)
}
/// Ramp is a structured local value, not a vector or a numeric PCS source.
/// Its strict ordering and representability use the existing native grammar.
fn local_ramp(op:&str,port:&str,control:Control,path:&str)->Result<Value>{
    if (op,port)!=("color.ramp@1","stops")||control.source.is_some(){return Err(error("PCS_METADATA_PENDING",path,"ramp requires a local structured value"));}
    let m=authoring::parameter_metadata(op,port).ok_or_else(||error("PCS_METADATA_PENDING",path,"ramp metadata missing"))?;
    if m.get("inputRole").and_then(Value::as_str)!=Some("uniform")||m.get("metadataVersion").and_then(Value::as_u64)!=Some(1)||m.get("defaultFrom").is_some(){return Err(error("PCS_METADATA_PENDING",path,"ramp metadata policy mismatch"));}
    let value=match control.local{Local::Literal{value}=>value,Local::Default{}=>m.get("default").cloned().ok_or_else(||error("PCS_SOURCE_MISSING",path,"ramp default missing"))?};
    if !crate::contract::uniform("U.ramp",&value){return Err(error("PCS_CONSTRAINT",path,"2–64 strictly increasing finite ramp stops required"));}
    Ok(value)
}
/// Exact ordinary spatial creators with fully qualified Uniform metadata.
/// Required spatial inputs may be absent in an authoring draft only.
pub(super) fn spatial_default_node(node:&str,op:&str,boundary:&str)->Result<Value>{
    let path="/nodes/insert";
    let sig=registry::signature(op).filter(|_|Op::from_id(op).is_some()&&!authoring::retired_authoring_operator(op)).ok_or_else(||error("PCS_OPERATOR_PENDING",path,"unknown or retired operator"))?;
    let mut inputs=serde_json::Map::new();
    for p in &sig.inputs {
        let ty=p.ty.as_str();
        if ty=="U.enum" {
            local_enum(op,&p.id,Control{local:Local::Default {},source:None},boundary,path)?;
        }else if ty=="U.ramp"{
            local_ramp(op,&p.id,Control{local:Local::Default{},source:None},path)?;
        }else if ty.starts_with("U."){
            let d=descriptor(op,&p.id)?;
            if d.canonical.default.is_none(){return Err(error("PCS_METADATA_PENDING",path,"no qualified default"));}
        }else if ty.starts_with("F.")||matches!(ty,"S.shape2"|"S.instances2"){continue;}
        else{return Err(error("PCS_METADATA_PENDING",path,"unsupported input domain"));}
        inputs.insert(p.id.clone(),json!({"control":{"local":{"kind":"default"}}}));
    }
    Ok(json!({"id":node,"op":op,"inputs":inputs}))
}
/// Built-in editable Shape lessons use the SAME defaults, descriptors and
/// analytic authoring node as normal insertion. No duplicate geometry math.
/// Exact allowlist is owned by the shared native Shape/Mask policy.
pub fn shape_example(op:&str)->Result<Value>{
    if !authoring::dual_shape_operator(op){return Err(error("PCS_OPERATOR_PENDING","/examples","unknown dual Shape"));}
    let mut node=spatial_default_node("shape",op,"clamp")?;
    let sig=registry::signature(op).ok_or_else(||error("PCS_OPERATOR_PENDING","/examples","missing Shape signature"))?;
    let mut parameters=Vec::new();
    for port in &sig.inputs {
        let d=descriptor(op,&port.id)?.canonical;
        let default=d.default.clone().ok_or_else(||error("PCS_METADATA_PENDING","/examples","missing Shape default"))?;
        let quantity=format!("{:?}",d.quantity);let quantity=quantity[..1].to_ascii_lowercase()+&quantity[1..];
        let mut p=json!({"id":port.id,"type":generator_adapter::storage_type(d.storage),"quantity":quantity,"visibility":"public","default":default});
        if let Some(unit)=domain_projection::canonical_unit(d.quantity,d.storage){p["unit"]=json!(unit);}
        if let Some(v)=d.min{p["min"]=v;}if let Some(v)=d.max{p["max"]=v;}
        parameter(p.clone(),&BTreeMap::new())?;
        node["inputs"][&port.id]["control"]["source"]=json!({"kind":"param","paramId":port.id});
        parameters.push(p);
    }
    let id=format!("pcs_shape_{}",op.trim_start_matches("shape2.").trim_end_matches("@1"));
    Ok(json!({"schema":RECIPE_CANDIDATE_SCHEMA,"domain":"texture2d","id":id,"tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":parameters,"dependencies":{},"nodes":[node],"outputs":[{"id":"result","semantic":"mask","encoding":"data8.r","source":{"node":"shape","port":"mask"}}]}))
}
fn spatial_insert_catalog()->&'static Vec<String>{
    static IDS:std::sync::OnceLock<Vec<String>>=std::sync::OnceLock::new();
    IDS.get_or_init(||registry::describe_registry().into_iter().filter(|op|spatial_default_node("candidate",&op.id,"clamp").is_ok()).map(|op|op.id).collect())
}
/// Read-only native catalog for atomic wire-origin insertion. Enum/Ramp and
/// resource references are local-only; no fabricated Uniform quantities.
fn insertion_ports()->&'static Vec<Value>{
    static PORTS:std::sync::OnceLock<Vec<Value>>=std::sync::OnceLock::new();
    PORTS.get_or_init(||{
        let mut rows=Vec::new();
        for op in control_ops::CONTROL_OP_IDS {for (port,d) in control_ops::input_descriptors(op){rows.push(json!({"op":op,"portId":port,"type":generator_adapter::storage_type(d.storage),"quantity":format!("{:?}",d.quantity)}));}}
        for op in spatial_insert_catalog(){if matches!(op.as_str(),"field.constant.float@1"|"field.constant.color3@1"){continue;}if let Some(sig)=registry::signature(op){for p in &sig.inputs{
            let ty=p.ty.as_str();
            if ty.starts_with("F.")||matches!(ty,"S.shape2"|"S.instances2"){let mut row=json!({"op":op,"portId":p.id,"type":ty});
                if let Ok(d)=broadcast_descriptor(op,&p.id,ty,"/insertPorts"){row["broadcast"]=json!({"type":generator_adapter::storage_type(d.storage),"quantity":format!("{:?}",d.quantity)});}
                rows.push(row);}
            else if let Ok(d)=descriptor(op,&p.id){rows.push(json!({"op":op,"portId":p.id,"type":ty,"quantity":format!("{:?}",d.canonical.quantity)}));}
        }}}
        rows
    })
}
/// Exact authoring output offers, including synthetic dual-Shape Mask outputs.
/// Uses the same native signatures and Value descriptors as execution.
fn insertion_outputs()->&'static Vec<Value>{
    static PORTS:std::sync::OnceLock<Vec<Value>>=std::sync::OnceLock::new();
    PORTS.get_or_init(||{
        let mut rows=Vec::new();
        for op in control_ops::CONTROL_OP_IDS {
            if let Some(d)=control_ops::output_descriptor(op){
                let direct=control_ops::direct_output_specs(op).into_iter().map(|(semantic,encoding)|json!({"semantic":semantic,"encoding":encoding})).collect::<Vec<_>>();
                rows.push(json!({"op":op,"portId":"out","type":generator_adapter::storage_type(d.storage),"quantity":format!("{:?}",d.quantity),"broadcastSource":true,"directOutputs":direct}));
            }
            if let Some((_,ty))=control_ops::value_field(op){rows.push(json!({"op":op,"portId":"field","type":ty}));}
        }
        for sig in authoring::authoring_registry(){
            if !spatial_insert_catalog().contains(&sig.id)||matches!(sig.id.as_str(),"field.constant.float@1"|"field.constant.color3@1"){continue;}
            for p in &sig.outputs{let ty=p.ty.as_str();if ty.starts_with("F.")||matches!(ty,"S.shape2"|"S.instances2"){rows.push(json!({"op":sig.id,"portId":p.id,"type":ty}));}}
        }
        rows
    })
}
// A same-kind Uniform broadcast is admitted ONLY by the existing per-port
// native local-default table. A field without a local value is not a Uniform
// socket; coverage is a distinct quantity, not arbitrary scalar clamping.
pub(super) fn broadcast_descriptor(op:&str, port:&str, ty:&str, path:&str)->Result<Descriptor>{
    use Storage as S; use QuantityKind as Q;
    let (storage,quantity)=match ty {
        "F.float"=>(S::Float,Q::Scalar),
        "F.color3"=>(S::Color3,Q::LinearColor),
        "F.mask"=>(S::Float,Q::Coverage),
        _=>return Err(error("PCS_BROADCAST_PENDING",path,"target not in same-kind broadcast subset")),
    };
    let default=authoring::local_default(op,port,ty).ok_or_else(||error("PCS_BROADCAST_PENDING",path,"native local field admission required"))?;
    Ok(Descriptor{storage,quantity,default:Some(default),min:None,max:None})
}
/// Explicit internal qualification API for dependency-free complete Recipes.
/// For composite calls use the separate exact closure API. Does not accept /0.3,
/// external resources or unqualified descriptors. Does not authorize a revision or provide a publication digest.
/// Existing /0.3 and /0.2 readers, writer and runtime remain unchanged.
pub fn prepare_recipe_candidate(raw:&str, instance:&Instance, reference:&ResourceRef)->Result<crate::Plan>{
    Ok(prepare_recipe_candidate_with_identity(raw,instance,reference)?.plan)
}

/// Candidate-only result. No active artifact/cache consumer accepts this key.
pub fn prepare_recipe_candidate_with_identity(raw:&str, instance:&Instance, reference:&ResourceRef)->Result<super::effective_identity::CandidatePlan>{
    prepare_recipe_candidate_with_revisions(raw,instance,reference,&[])
}

/// Exact project-only closure supplied by the authorized application caller.
/// Never resolves HEAD, library resources or filesystem paths.
pub fn prepare_recipe_candidate_with_revisions(raw:&str, instance:&Instance, reference:&ResourceRef, revisions:&[ResolvedPcsRecipeRevision])->Result<CandidatePlan>{
    prepare_candidate_impl(raw,instance,reference,revisions,false)
}
/// Authoring-only receipt. Empty outputs and missing spatial inputs are valid for editing, never for execution.
pub(super) fn prepare_edit_plan(raw:&str,instance:&Instance,reference:&ResourceRef,revisions:&[ResolvedPcsRecipeRevision])->Result<CandidatePlan>{
    prepare_candidate_impl(raw,instance,reference,revisions,true)
}
fn prepare_candidate_impl(raw:&str,instance:&Instance,reference:&ResourceRef,revisions:&[ResolvedPcsRecipeRevision],authoring_draft:bool)->Result<CandidatePlan>{
    let mut session=Session::new(revisions)?;
    // Only root authoring drafts may retain incomplete spatial inputs; exact children stay strict.
    let draft=authoring_draft;
    let (dto,lowered,authored,public_parameters,editor_view,_) =project_scope_impl(raw,&instance.overrides,&mut session,0,draft)?;
    let mut native_instance=instance.clone();native_instance.overrides.clear();
    let records=session.into_transient();
    let plan=if draft{
        if records.is_empty()&&lowered.composite_inputs.is_empty()&&lowered.composite_exports.is_empty(){crate::plan::validate_spatial_draft(&lowered,&native_instance,reference)?}
        else{crate::composite::validate_pcs_composite_draft(&lowered,&native_instance,reference,&records)?}
    }else if records.is_empty()&&dto.get("compositeInputs").is_none()&&dto.get("compositeExports").is_none(){
        crate::prepare(&lowered,&native_instance,reference)?
    }else{
        crate::prepare_with_recipes(&lowered,&native_instance,reference,&records)?
    };
    super::effective_identity::candidate_plan(plan,&authored,public_parameters,editor_view)
}

// Authored spatial override stacks are a /0.4-only feature. Active edges
// still use the ordinary input grammar; dormant edges are never runtime inputs.
// Validate the UNION of possible edges (not just one chosen configuration),
// so any sequence of Disconnect operations remains acyclic. Use the existing
// authoring admission on each layer for exact source/target/local/conversion.
fn validate_field_fallbacks(dto:&Value,stacks:&BTreeMap<(String,String),Vec<Value>>,calls:&BTreeMap<String,registry::Operator>,draft:bool)->Result<()> {
    if stacks.is_empty(){return Ok(());}
    let rows=dto["nodes"].as_array().ok_or_else(||schema("/nodes","array required"))?;
    let mut parents=BTreeMap::<String,BTreeSet<String>>::new();
    for n in rows {
        let id=n["id"].as_str().ok_or_else(||schema("/nodes","missing ID"))?.to_owned();
        let entry=parents.entry(id.clone()).or_default();
        for v in n["inputs"].as_object().ok_or_else(||schema("/nodes","missing inputs"))?.values().chain(stacks.iter().filter(|((node,_),_)|node==&id).flat_map(|(_,edges)|edges.iter())) {
            if let Some(source)=v["node"].as_str(){entry.insert(source.to_owned());}
        }
    }
    fn walk(id:&str,parents:&BTreeMap<String,BTreeSet<String>>,marks:&mut BTreeMap<String,u8>)->Result<()> {
        match marks.get(id){Some(1)=>return Err(error("PCS_FIELD_FALLBACK_CYCLE","/nodes/fieldFallbacks","union of live and retained field edges contains a cycle")),Some(2)=>return Ok(()),_=>{}}
        marks.insert(id.to_owned(),1);
        for p in parents.get(id).ok_or_else(||schema("/nodes/fieldFallbacks","unknown retained source"))?{walk(p,parents,marks)?;}
        marks.insert(id.to_owned(),2);Ok(())
    }
    let mut marks=BTreeMap::new();for id in parents.keys(){walk(id,&parents,&mut marks)?;}
    let layers=stacks.values().map(Vec::len).max().unwrap_or(0);
    for layer in 0..layers {
        let mut alternate=dto.clone();
        for n in alternate["nodes"].as_array_mut().expect("validated nodes") {
            let id=n["id"].as_str().expect("validated ID").to_owned();
            for ((_,port),edges) in stacks.iter().filter(|((node,_),_)|node==&id) {
                if let Some(edge)=edges.get(layer){n["inputs"][port]=edge.clone();}
            }
        }
        let recipe=crate::parse_recipe(&alternate.to_string())?;
        if draft{authoring::expand_pcs_composite_draft(&recipe,calls)?;}else{authoring::expand(&recipe,calls)?;}
    }
    Ok(())
}

pub(super) fn project_scope(raw:&str, overrides:&BTreeMap<String,Value>, session:&mut Session<'_>, depth:usize)->Result<(Value,crate::Recipe,Value,Vec<Value>,Value,BTreeMap<String,Value>)>{
    project_scope_impl(raw,overrides,session,depth,false)
}
fn project_scope_impl(raw:&str, overrides:&BTreeMap<String,Value>, session:&mut Session<'_>, depth:usize,spatial_draft:bool)->Result<(Value,crate::Recipe,Value,Vec<Value>,Value,BTreeMap<String,Value>)>{
    let mut dto:Value=parse(raw)?;
    if dto.get("schema").and_then(Value::as_str)!=Some(RECIPE_CANDIDATE_SCHEMA)||dto.get("domain").and_then(Value::as_str)!=Some("texture2d"){
        return Err(schema("/schema","expected PCS /0.4 texture2d candidate"));
    }
    let dependencies:BTreeMap<String,crate::contract::Dependency>=from_value(dto.get("dependencies").cloned().ok_or_else(||schema("/dependencies","dependency map required"))?,"/dependencies")?;
    if dependencies.len()>64||dependencies.iter().any(|(id,d)|!valid_id(id)||d.kind!="RECIPE"||!d.image_operations.is_empty()){
        return Err(error("PCS_ADAPTER_PENDING","/dependencies","only exact project Recipe dependencies admitted"));
    }
    let boundary=dto.get("tile").and_then(|t|t.get("boundary")).and_then(Value::as_str).ok_or_else(||schema("/tile/boundary","boundary required"))?.to_owned();
    let parameters=dto.get("parameters").and_then(Value::as_array).ok_or_else(||schema("/parameters","parameter array required"))?;
    let nodes=dto.get("nodes").and_then(Value::as_array).ok_or_else(||schema("/nodes","node array required"))?;
    if parameters.len()>128||nodes.len()>256{return Err(error("PCS_BUDGET","/","authored node or parameter limit"));}
    session.reserve_scope(nodes.len(),parameters.len())?;
    let mut graph=Graph::default();
    for p in parameters {let (id,p)=parameter(p.clone(),overrides)?; if graph.parameters.insert(id,p).is_some(){return Err(schema("/parameters","duplicate parameter ID"));}}
    let public_parameters:Vec<Value>=parameters.iter().filter(|p|p.get("visibility").and_then(Value::as_str)==Some("public")).cloned().collect();
    let nodes:Vec<CandidateNode>=from_value(Value::Array(nodes.clone()),"/nodes")?;
    let mut ids=BTreeSet::new(); let mut control_ids=BTreeSet::new();
    let mut value_fields=BTreeMap::new();
    let mut control_ops_by_id=BTreeMap::new();
    for n in &nodes {
        if !valid_id(&n.id)||!ids.insert(n.id.clone()){return Err(schema("/nodes","invalid or duplicate node ID"));}
        if n.op.starts_with("control."){control_ids.insert(n.id.clone());control_ops_by_id.insert(n.id.clone(),n.op.clone());}
        if let Some(field)=control_ops::value_field(&n.op){value_fields.insert(n.id.clone(),field);}
    }
    // Presentation belongs to the authoring graph, not the transient graph.
    // Validate against the original IDs before removing Control nodes/parameters.
    if let Some(raw)=dto.get("presentation") {
        let p:crate::contract::Presentation=from_value(raw.clone(),"/presentation")?;
        for text in [&p.name,&p.description,&p.category].into_iter().flatten(){
            if text.len()>65536{return Err(error("PCS_BUDGET","/presentation","metadata too long"));}
        }
        if let Some(order)=p.parameter_order {
            if order.iter().any(|id|!graph.parameters.contains_key(id))||order.iter().collect::<BTreeSet<_>>().len()!=order.len(){return Err(schema("/presentation/parameterOrder","invalid parameter order"));}
        }
        if p.node_positions.is_some_and(|m|m.keys().any(|id|!ids.contains(id)))||p.node_labels.is_some_and(|m|m.keys().any(|id|!ids.contains(id))){return Err(schema("/presentation","unknown authored node"));}
    }
    dto.as_object_mut().expect("validated object").remove("presentation");
    let authored=dto.clone();
    let mut visible=BTreeSet::new(); let mut spatial=Vec::new();
    let mut calls=BTreeMap::new(); let mut used_deps=BTreeSet::new();
    let mut materialize:BTreeMap<Endpoint,PortDescriptor>=BTreeMap::new();
    let mut broadcasts:BTreeSet<Endpoint>=BTreeSet::new();
    let mut enum_controls=Vec::new();
    let mut ramp_controls=Vec::new();
    let mut missing_spatial_inputs=Vec::new();
    let mut field_fallbacks=BTreeMap::<(String,String),Vec<Value>>::new();
    let mut fallback_rows=Vec::new();
    let mut retained_edges=0usize;
    for n in nodes {
        let node_path=format!("/nodes/{}",n.id);
        for (port,stack) in &n.field_fallbacks {
            if control_ids.contains(&n.id)||stack.is_empty()||stack.len()>8||!matches!(n.inputs.get(port).map(|v|from_value::<Input>(v.clone(),&node_path)).transpose()?,Some(Input::Edge{..})){
                return Err(error("PCS_FIELD_FALLBACK",&node_path,"retained field stack requires an active spatial edge and 1–8 retained edges"));
            }
            for v in stack {
                match from_value::<Input>(v.clone(),&node_path)?{
                    Input::Edge{node,port:source_port,local,..} if (!control_ids.contains(&node)||source_port=="field")&&!matches!(&local,Some(authoring::Local::Param{..}))&&!(n.op==crate::COMPOSITE_CALL&&local.is_some())=>{},
                    _=>return Err(error("PCS_FIELD_FALLBACK",&node_path,"retained branch must be an exact spatial edge (no legacy parameter or Uniform broadcast)")),
                }
            }
            retained_edges+=stack.len();
            if retained_edges>128{return Err(error("PCS_BUDGET",&node_path,"retained field edge budget"));}
            fallback_rows.push(json!({"nodeId":n.id,"portId":port,"edges":stack}));
            field_fallbacks.insert((n.id.clone(),port.clone()),stack.clone());
        }
        if control_ids.contains(&n.id){
            let inputs=n.inputs.into_iter().map(|(port,value)|Ok((port,from_value::<ControlRecord>(value,&node_path)?.control))).collect::<Result<BTreeMap<_,_>>>()?;
            visible.extend(control_ops::insert_with_descriptor(&mut graph,&n.id,&n.op,inputs,n.value_descriptor)?);
            continue;
        }
        if n.value_descriptor.is_some(){return Err(schema(&node_path,"valueDescriptor requires an identity Value node"));}
        if n.op==crate::COMPOSITE_CALL {
            let mut inputs=n.inputs;
            let dep_id=match inputs.remove("recipe").map(|v|from_value::<Input>(v,&node_path)).transpose()? {
                Some(Input::Dependency{dependency})=>dependency,_=>return Err(error("PCS_REVISION",&node_path,"call requires exact recipe dependency")),
            };
            let dep=dependencies.get(&dep_id).ok_or_else(||error("PCS_REVISION",&node_path,"unknown call dependency"))?;
            used_deps.insert(dep_id);
            let child=session.resolve(&dep.r#ref,&node_path)?;
            let mut fields=serde_json::Map::new();
            let mut parameters=BTreeSet::new();
            for (port,raw) in inputs {
                if let Some(id)=port.strip_prefix("p.") {
                    let d=child.public_descriptor(id)?;
                    let ep=Endpoint::new(&n.id,&port);
                    visible.insert(ep.clone());
                    graph.slots.insert(ep,Slot{descriptor:d,control:from_value::<ControlRecord>(raw,&node_path)?.control});
                    parameters.insert(id.to_owned());
                }else if port.starts_with("f.") {
                    // Existing exact field/shape interface validates this edge and conversion.
                    if !matches!(from_value::<Input>(raw.clone(),&node_path)?,Input::Edge{local:None,..}){return Err(error("PCS_TYPE_MISMATCH",&node_path,"composite field input requires edge without local override"));}
                    fields.insert(port,raw);
                }else{return Err(schema(&node_path,"unknown call input"));}
            }
            calls.insert(n.id.clone(),(child,parameters));
            spatial.push(json!({"id":n.id,"op":n.op,"inputs":fields}));
            continue;
        }
        let sig=registry::signature(&n.op).filter(|_|Op::from_id(&n.op).is_some()&&!authoring::retired_authoring_operator(&n.op)).ok_or_else(||error("PCS_OPERATOR_PENDING",&node_path,"unknown, retired or unresolved operator"))?;
        let mut inputs=n.inputs;
        let mut lowered=serde_json::Map::new();
        for port in &sig.inputs {
            let path=format!("{node_path}/inputs/{}",port.id);
            let ty=port.ty.as_str();
            let raw=inputs.remove(&port.id);
            if ty.starts_with("U.") {
                let value=raw.ok_or_else(||schema(&path,"explicit Uniform control record required"))?;
                let control=from_value::<ControlRecord>(value,&path)?.control;
                if ty=="U.enum" {
                    let value=local_enum(&n.op,&port.id,control,&boundary,&path)?;
                    if depth==0 {
                        let metadata=authoring::parameter_metadata(&n.op,&port.id).ok_or_else(||schema(&path,"enum metadata missing"))?;
                        enum_controls.push(json!({"nodeId":n.id,"portId":port.id,"effective":value,"choices":metadata["values"],"hasDefault":authoring::default_boundary(&n.op,&port.id)||metadata.get("default").is_some()}));
                    }
                    lowered.insert(port.id.clone(),json!({"value":value}));
                } else if ty=="U.ramp" {
                    let value=local_ramp(&n.op,&port.id,control,&path)?;
                    if depth==0 {ramp_controls.push(json!({"nodeId":n.id,"portId":port.id,"effective":value,"hasDefault":true}));}
                    lowered.insert(port.id.clone(),json!({"value":value}));
                } else {
                    let d=descriptor(&n.op,&port.id)?;
                    let ep=Endpoint::new(&n.id,&port.id);
                    visible.insert(ep.clone());
                    graph.slots.insert(ep.clone(),Slot{descriptor:d.canonical.clone(),control});
                    materialize.insert(ep,d);
                }
            }else if let Some(raw)=raw {
                let input:Input=from_value(raw.clone(),&path)?;
                match input {
                    Input::Param{..}|Input::Dependency{..} => return Err(error("PCS_ADAPTER_PENDING",&path,"legacy Field parameter or dependency not supported in candidate")),
                    Input::Edge{node,port:source_port,local,conversion} if control_ids.contains(&node)&&source_port!="field" => {
                        if conversion.is_some(){return Err(error("PCS_BROADCAST_PENDING",&path,"cross-kind Uniform broadcast not qualified"));}
                        let d=broadcast_descriptor(&n.op,&port.id,ty,&path)?;
                        let local=match local {
                            Some(authoring::Local::Literal{value})=>Local::Literal{value},
                            None=>Local::Default {},
                            _=>return Err(error("PCS_ADAPTER_PENDING",&path,"legacy retained parameter not qualified")),
                        };
                        let ep=Endpoint::new(&n.id,&port.id);
                        graph.slots.insert(ep.clone(),Slot{descriptor:d,control:Control{local,source:Some(Source::Edge{node_id:node,port_id:source_port,component:None})}});
                        broadcasts.insert(ep);
                    },
                    Input::Edge{local:Some(authoring::Local::Param{..}),..} => return Err(error("PCS_ADAPTER_PENDING",&path,"legacy retained parameter not qualified")),
                    _=>{lowered.insert(port.id.clone(),raw);},
                }
            }else if spatial_draft&&(ty.starts_with("F.")||matches!(ty,"S.shape2"|"S.instances2"))&&!authoring::default_uv(&n.op,&port.id)&&authoring::local_default(&n.op,&port.id,ty).is_none(){
                missing_spatial_inputs.push(json!({"nodeId":n.id,"portId":port.id,"type":ty}));
            }
        }
        if !inputs.is_empty(){return Err(schema(&node_path,"unknown input port"));}
        spatial.push(json!({"id":n.id,"op":n.op,"inputs":lowered}));
    }
    // Exact module calls may appear after their receivers in authored order.
    // Identify their declared Uniform endpoints only after all pins resolve.
    // The full scoped graph below validates the actual descriptor and value.
    let mut module_uniforms=BTreeSet::new();
    for (id,(child,_)) in &calls {
        let raw:Value=parse(child.recipe_json())?;
        for export in uniform_boundary::declarations(&raw)? {
            module_uniforms.insert(Endpoint::new(id,&export.id));
        }
    }
    for n in &mut spatial {
        let id=n["id"].as_str().unwrap().to_owned();
        let op=n["op"].as_str().unwrap().to_owned();
        let inputs=n["inputs"].as_object_mut().expect("constructed inputs");
        let mut remove=Vec::new();
        for (port,raw) in inputs.iter() {
            let Input::Edge{node,port:source_port,local,conversion}=from_value::<Input>(raw.clone(),"/nodes/inputs")? else{continue;};
            if !module_uniforms.contains(&Endpoint::new(&node,&source_port)){continue;}
            let path=format!("/nodes/{id}/inputs/{port}");
            if conversion.is_some()||field_fallbacks.contains_key(&(id.clone(),port.clone())){return Err(error("PCS_BROADCAST_PENDING",&path,"conversion or retained Field stack not qualified"));}
            let ty=registry::signature(&op).and_then(|s|s.inputs.iter().find(|p|p.id==*port)).map(|p|p.ty.as_str()).ok_or_else(||schema(&path,"qualified local Field input required"))?;
            let d=broadcast_descriptor(&op,port,ty,&path)?;
            let local=match local {
                Some(authoring::Local::Literal{value})=>Local::Literal{value},
                None=>Local::Default {},
                _=>return Err(error("PCS_ADAPTER_PENDING",&path,"legacy retained parameter not qualified")),
            };
            let ep=Endpoint::new(&id,port);
            graph.slots.insert(ep.clone(),Slot{descriptor:d,control:Control{local,source:Some(Source::Edge{node_id:node,port_id:source_port,component:None})}});
            broadcasts.insert(ep);
            remove.push(port.clone());
        }
        for port in remove{inputs.remove(&port);}
    }
    for stack in field_fallbacks.values(){for raw in stack{
        if let (Some(node),Some(port))=(raw["node"].as_str(),raw["port"].as_str()){
            if module_uniforms.contains(&Endpoint::new(node,port)){return Err(error("PCS_FIELD_FALLBACK","/nodes/fieldFallbacks","retained Uniform broadcast not qualified"));}
        }
    }}
    // Resolve live Uniform boundary exports with the SAME PCS Graph. The
    // extra private slots are namespaced and inaccessible to authored refs.
    let (visible_outputs,uniform_exports)=uniform_boundary::attach_scopes(&authored,&mut graph,&visible,&calls,session,&mut uniform_boundary::Budget::default(),depth)?;
    if used_deps.len()!=dependencies.len(){return Err(error("PCS_REVISION","/dependencies","unused Recipe dependency"));}
    let (effective,control_edges)=graph.resolve_counted(overrides,session.remaining_edges())?;
    let export_values=uniform_exports.iter().map(|(id,ep)|(id.clone(),effective[ep].clone())).collect::<BTreeMap<_,_>>();
    // Project admitted root controls and public Uniform outputs, not synthetic
    // slots or child scope internals. No arithmetic or descriptor copy in UI.
    let editor_view=if depth==0 {
        let row=|ep:&Endpoint,slot:&Slot,value:&Value| json!({
            "nodeId":ep.node_id,"portId":ep.port_id,
            "type":generator_adapter::storage_type(slot.descriptor.storage),
            "quantity":format!("{:?}",slot.descriptor.quantity),
            "unit":domain_projection::canonical_unit(slot.descriptor.quantity,slot.descriptor.storage),
            "default":slot.descriptor.default,"min":slot.descriptor.min,"max":slot.descriptor.max,
            "components":slot.descriptor.components(),"effective":value
        });
        let controls=visible.iter().map(|ep|row(ep,&graph.slots[ep],&effective[ep])).collect::<Vec<_>>();
        let outputs=visible_outputs.iter().map(|ep|{
            let slot=&graph.outputs[ep];let mut r=row(ep,&graph.slots[slot],&effective[slot]);
            if control_ops_by_id.contains_key(&ep.node_id)||module_uniforms.contains(ep)&&matches!((graph.slots[slot].descriptor.storage,graph.slots[slot].descriptor.quantity),(Storage::Float,QuantityKind::Scalar|QuantityKind::Coverage)|(Storage::Color3,QuantityKind::LinearColor)){r["broadcastSource"]=json!(true);}
            r["directOutputs"]=json!((if module_uniforms.contains(ep){control_ops::direct_output_specs_for(graph.slots[slot].descriptor.storage,graph.slots[slot].descriptor.quantity)}else{control_ops_by_id.get(&ep.node_id).map(|op|control_ops::direct_output_specs(op)).unwrap_or_default()}).into_iter().map(|(semantic,encoding)|json!({"semantic":semantic,"encoding":encoding})).collect::<Vec<_>>());r
        }).collect::<Vec<_>>();
        let public_exports=uniform_exports.iter().map(|(id,ep)|json!({"id":id,"descriptor":uniform_boundary::descriptor_record(&graph.slots[ep].descriptor),"effective":effective[ep]})).collect::<Vec<_>>();
        let field_outputs=value_fields.iter().map(|(node,(_,ty))|json!({"nodeId":node,"portId":"field","type":ty})).collect::<Vec<_>>();
        json!({"schema":"rw.pcs.editorView/1","controls":controls,"outputs":outputs,"fieldOutputs":field_outputs,"controlOperators":control_ops::CONTROL_OP_IDS,"insertPorts":insertion_ports(),"insertOutputs":insertion_outputs(),"spatialOperators":spatial_insert_catalog().iter().filter(|id|!matches!(id.as_str(),"field.constant.float@1"|"field.constant.color3@1")).collect::<Vec<_>>(),"enumControls":enum_controls,"rampControls":ramp_controls,"missingSpatialInputs":missing_spatial_inputs,"fieldFallbacks":fallback_rows,"uniformExports":public_exports})
    }else{Value::Null};
    // Charge all control edges before visiting children.
    session.charge(0,control_edges+retained_edges)?;
    let mut transient_deps=serde_json::Map::new();
    let mut call_signatures=BTreeMap::new();
    for n in &mut spatial {
        let id=n["id"].as_str().expect("constructed node ID").to_owned();
        if let Some((child,parameters))=calls.remove(&id){
            let values=parameters.into_iter().map(|p|{
                let ep=Endpoint::new(&id,&format!("p.{p}"));
                effective.get(&ep).cloned().map(|v|(p,v)).ok_or_else(||error("PCS_SOURCE_MISSING","/nodes","missing effective call parameter"))
            }).collect::<Result<BTreeMap<_,_>>>()?;
            let (pin,interface,actual_exports)=session.project_call(&child,&values,depth+1)?;
            for (port,value) in actual_exports {
                let endpoint=Endpoint::new(&id,&port);
                let slot=graph.outputs.get(&endpoint).ok_or_else(||schema("/compositeUniformExports","missing projected export"))?;
                if effective.get(slot)!=Some(&value){return Err(error("PCS_MODULE_INTERFACE","/compositeUniformExports","projected value differs from actual child resolution"));}
            }
            let dependency=format!("d_{}",&crate::identity::sha256(id.as_bytes())[..62]);
            if transient_deps.insert(dependency.clone(),json!({"kind":"RECIPE","ref":pin})).is_some(){return Err(schema("/dependencies","transient dependency ID collision"));}
            n["inputs"]["recipe"]=json!({"dependency":dependency});
            call_signatures.insert(id,registry::Operator{id:crate::COMPOSITE_CALL.into(),stage:"composite".into(),execution_class:"lowered".into(),inputs:interface.inputs,outputs:interface.outputs,semantics:interface.name});
            continue;
        }
        for (ep,value) in effective.iter().filter(|(ep,_)|ep.node_id==id){
            let v=if let Some(d)=materialize.get(ep){d.kernel_value(value,&format!("/nodes/{id}/inputs/{}",ep.port_id))?}
                else if broadcasts.contains(ep){value.clone()}else{continue};
            n["inputs"][&ep.port_id]=json!({"value":v});
        }
    }
    // Direct Uniform declaration at a Recipe Output uses exact semantic/encoding.
    // Qualified local Field broadcasts were resolved above; other spatial inputs
    // and composite Field exports still require an explicit Field port. Reuse the same transient constant
    // producer for Value and Field consumers; it is a plan representation, not
    // a raster allocation. The material IR classifies it before materialization.
    let mut used_fields:BTreeMap<String,&'static str>=BTreeMap::new();
    let mut rewrite_field=|link:&mut Value,declared:Option<(&str,&str)>|->Result<()> {
        let Some(node)=link.get("node").and_then(Value::as_str) else{return Ok(());};
        if !control_ids.contains(node){return Ok(());}
        let op=match link.get("port").and_then(Value::as_str){
            Some("field")=>value_fields.get(node).map(|(op,_)|*op),
            Some("out") if link.as_object().is_some_and(|m|m.len()==2)=>declared.and_then(|(semantic,encoding)|control_ops::direct_output_field(&control_ops_by_id[node],semantic,encoding)),
            _=>None,
        }.ok_or_else(||error("PCS_TYPE_MISMATCH","/links","explicit Value field or qualified direct Output required"))?;
        used_fields.insert(node.to_owned(),op);
        link["port"]=json!("out");Ok(())
    };
    for node in &mut spatial {
        if let Some(inputs)=node["inputs"].as_object_mut(){for input in inputs.values_mut(){rewrite_field(input,None)?;}}
    }
    // A retained stack may only decorate a real active Field/Shape input, not
    // a control slot, broadcast, recipe pin, or omitted spatial socket.
    for ((id,port),stack) in &mut field_fallbacks {
        let n=spatial.iter().find(|n|n["id"]==id.as_str()).ok_or_else(||schema("/nodes/fieldFallbacks","unknown target node"))?;
        let active=n["inputs"].get(port).ok_or_else(||schema("/nodes/fieldFallbacks","missing active edge"))?;
        if active.get("node").is_none(){return Err(schema("/nodes/fieldFallbacks","active Field edge required"));}
        let ty=if n["op"]==crate::COMPOSITE_CALL{call_signatures.get(id).and_then(|s|s.inputs.iter().find(|p|p.id==*port)).map(|p|p.ty.as_str())}else{registry::signature(n["op"].as_str().unwrap_or("")).and_then(|s|s.inputs.iter().find(|p|p.id==*port)).map(|p|p.ty.as_str())};
        if !ty.is_some_and(|t|t.starts_with("F.")||matches!(t,"S.shape2"|"S.instances2")){return Err(schema("/nodes/fieldFallbacks","retained target must be spatial"));}
        for edge in stack {rewrite_field(edge,None)?;}
    }
    if let Some(rows)=dto.get_mut("compositeExports").and_then(Value::as_array_mut){for row in rows {
        if let Some(source)=row.get_mut("source"){rewrite_field(source,None)?;}
    }}
    let mut module_constants=BTreeMap::<Endpoint,(String,&str)>::new();
    if let Some(rows)=dto.get_mut("outputs").and_then(Value::as_array_mut){for row in rows {
        let semantic=row["semantic"].as_str().unwrap_or("").to_owned();
        let encoding=row["encoding"].as_str().unwrap_or("").to_owned();
        if let Some(source)=row.get_mut("source"){
            let ep=Endpoint::new(source["node"].as_str().unwrap_or(""),source["port"].as_str().unwrap_or(""));
            if module_uniforms.contains(&ep){
                let slot=graph.outputs.get(&ep).ok_or_else(||schema("/outputs","missing module Uniform export"))?;
                let d=&graph.slots[slot].descriptor;
                if !source.as_object().is_some_and(|m|m.len()==2)||!control_ops::direct_output_specs_for(d.storage,d.quantity).iter().any(|(s,e)|*s==semantic&&*e==encoding){return Err(error("PCS_TYPE_MISMATCH","/outputs","incompatible module Uniform Output"));}
                let op=match d.storage{Storage::Float=>"field.constant.float@1",Storage::Color3=>"field.constant.color3@1",_=>return Err(schema("/outputs","unsupported Uniform storage"))};
                let (id,_)=module_constants.entry(ep.clone()).or_insert_with(||(format!("u_{}",&crate::identity::sha256(json!(["module-uniform-output",ep.node_id,ep.port_id]).to_string().as_bytes())[..62]),op));
                *source=json!({"node":id,"port":"out"});
            }else{rewrite_field(source,Some((&semantic,&encoding)))?;}
        }
    }}
    session.charge(used_fields.len()+module_constants.len(),0)?;
    for (ep,(id,op)) in module_constants {
        if !ids.insert(id.clone()){return Err(schema("/outputs","Uniform constant identity collision"));}
        spatial.push(json!({"id":id,"op":op,"inputs":{"value":{"value":effective[&graph.outputs[&ep]]}}}));
    }
    for (id,op) in used_fields {
        let slot=graph.outputs.get(&Endpoint::new(&id,"out")).ok_or_else(||error("PCS_SOURCE_MISSING","/outputs","missing native Uniform producer"))?;
        let value=&effective[slot];
        spatial.push(json!({"id":id,"op":op,"inputs":{"value":{"value":value}}}));
    }
    // Remove authoring-only declarations only in the transient lowering. Existing
    // parser validates the entire remaining envelope and native spatial inputs.
    dto["schema"]=json!(authoring::AUTHORING_SCHEMA); dto["parameters"]=json!([]);dto["nodes"]=Value::Array(spatial);dto["dependencies"]=Value::Object(transient_deps);
    dto.as_object_mut().expect("validated object").remove("compositeUniformExports");
    validate_field_fallbacks(&dto,&field_fallbacks,&call_signatures,spatial_draft)?;
    let recipe=crate::parse_recipe(&dto.to_string())?;
    if recipe.outputs.iter().any(|o|ids.contains(&o.id)){return Err(schema("/outputs","node/output ID collision"));}
    let lowered=if spatial_draft{authoring::expand_pcs_composite_draft(&recipe,&call_signatures)?}else{authoring::expand(&recipe,&call_signatures)?};
    // Count generated spatial operations as well as original authored nodes.
    // Control and call nodes were already charged. Never reset limits per child.
    session.charge(lowered.nodes.len().saturating_sub(recipe.nodes.len()),spatial_edges(&lowered))?;
    Ok((dto,lowered,authored,public_parameters,editor_view,export_values))
}

#[cfg(test)]
mod tests;
