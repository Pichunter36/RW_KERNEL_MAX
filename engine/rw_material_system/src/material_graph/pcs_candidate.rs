//! Material /4 authoring and native projection. Resolves only explicitly admitted existing operator
//! local sockets and exact SYSTEM/PROJECT Generator public parameters; no new source
//! authority, mapping/assignment or GPU semantics.
use super::*;
use rw_texture_engine::pcs::{self, Control, Descriptor, Graph, Local, QuantityKind, Storage};
use serde_json::{Value as Json, json};
use crate::generator_sources::{SceneGeneratorSources,SourceKind};
use pcs::{CandidatePlan,ResolvedPcsRecipeRevision};

pub const MATERIAL_CANDIDATE_SCHEMA: &str = "rw.scene.materialComposition/4";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Controls { parameters: Vec<Json>, nodes: Vec<Json>, slots: Vec<ControlSlot> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Target { node_id: String, port_id: String }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ControlSlot { target: Target, control: Control }

fn pcs_error(e: rw_texture_engine::Diagnostic) -> Diagnostic { err(e.code, &e.path, &e.message) }
fn schema(path: &str, message: &str) -> Diagnostic { err("PCS_MATERIAL_SCHEMA", path, message) }
// The authored value belongs to the same PCS graph as ordinary local inputs.
// This is an operation parameter, not a sampled field or a second evaluator.
fn value_control(op:&Operator,port:&str)->Option<Value>{
    if port!="value" {return None;}
    match op {Operator::Float{value}=>Some(Value::Scalar(*value)),Operator::Color{value}=>Some(Value::Color(*value)),Operator::MaskValue{value}=>Some(Value::Mask(*value)),_=>None}
}
fn set_value_control(op:&mut Operator,value:Value)->Result<()> {
    match (op,value){
        (Operator::Float{value},Value::Scalar(v))=>*value=v,
        (Operator::Color{value},Value::Color(v))=>*value=v,
        (Operator::MaskValue{value},Value::Mask(v))=>*value=v,
        _=>return Err(schema("/controls/value","value operator type mismatch")),
    }Ok(())
}
// Physical mapping controls use the existing native f64 units, never the
// normalized Material Value type. Their operation fields are retained local mirrors.
const MAPPING_PORTS: &[&str] = &["repeatMm","rotationDeg","offsetU","offsetV"];
fn mapping_value(op:&Operator,port:&str)->Option<Json>{
    let Operator::Metric{repeat_mm,rotation_deg,offset_u,offset_v,..}=op else{return None};
    Some(match port{"repeatMm"=>json!(repeat_mm),"rotationDeg"=>json!(rotation_deg),"offsetU"=>json!(offset_u),"offsetV"=>json!(offset_v),_=>return None})
}
fn mapping_descriptor(op:&Operator,port:&str)->Option<Descriptor>{
    mapping_value(op,port)?;
    let (storage,quantity)=match port{"repeatMm"=>(Storage::Vec2,QuantityKind::Length),"rotationDeg"=>(Storage::Float,QuantityKind::Angle),"offsetU"|"offsetV"=>(Storage::Float,QuantityKind::Cycles),_=>return None};
    let meta=&material_authoring_metadata()["operators"][op.id()]["parameters"][port];
    let bound=|k:&str|if storage==Storage::Vec2{json!([meta[k],meta[k]])}else{meta[k].clone()};
    Some(Descriptor{storage,quantity,default:Some(meta["default"].clone()),min:Some(bound("min")),max:Some(bound("max"))})
}
fn set_mapping_value(op:&mut Operator,port:&str,value:&Json)->Result<()> {
    let Operator::Metric{repeat_mm,rotation_deg,offset_u,offset_v,..}=op else{return Err(schema("/controls/mapping","Metric Mapping required"))};
    let number=|v:&Json|v.as_f64().filter(|v|v.is_finite()).ok_or_else(||schema("/controls/mapping","finite number required"));
    match port{
        "repeatMm"=>{let a=value.as_array().filter(|a|a.len()==2).ok_or_else(||schema("/controls/mapping","repeat arity"))?;*repeat_mm=[number(&a[0])?,number(&a[1])?];},
        "rotationDeg"=>*rotation_deg=number(value)?,"offsetU"=>*offset_u=number(value)?,"offsetV"=>*offset_v=number(value)?,
        _=>return Err(schema("/controls/mapping","unknown physical mapping control")),
    }Ok(())
}
/// All explicit Bundle properties use the same PCS resolver. Physical quantities
/// are distinct, not aliases of Scalar or Length; explicit world direction is
/// stored in PCS as an atomic Vec3 and wrapped only at the Surface boundary.
fn bundle_uniform_descriptor(op:&Operator,port:&str)->Option<Descriptor>{
    let Operator::BundleUniform{properties}=op else{return None};
    properties.get(port)?;
    use crate::surface_profile::Kind;
    let d=crate::surface_profile::descriptor(port)?;
    let (storage,quantity,min,max)=match d.kind{
        Kind::Unit=>(Storage::Float,if port=="geometry_opacity"{QuantityKind::Coverage}else{QuantityKind::Scalar},Some(json!(0.0)),Some(json!(1.0))),
        Kind::Signed=>(Storage::Float,QuantityKind::Scalar,Some(json!(-1.0)),Some(json!(1.0))),
        Kind::Nonnegative if d.unit=="mm"=>(Storage::Float,QuantityKind::Length,Some(json!(0.0)),None),
        Kind::Nonnegative if port=="specular_weight"=>(Storage::Float,QuantityKind::Scalar,Some(json!(0.0)),None),
        Kind::ReflectanceRgb=>(Storage::Color3,QuantityKind::LinearColor,Some(json!([0.0,0.0,0.0])),Some(json!([1.0,1.0,1.0]))),
        Kind::HdrRgb=>(Storage::Color3,QuantityKind::LinearColor,Some(json!([0.0,0.0,0.0])),None),
        Kind::Boolean=>(Storage::Boolean,QuantityKind::Boolean,None,None),
        Kind::Positive if d.quantity=="ior"=>(Storage::Float,QuantityKind::Ior,None,None),
        Kind::Positive if d.quantity=="abbe_number"=>(Storage::Float,QuantityKind::AbbeNumber,None,None),
        Kind::Nonnegative if d.unit=="cd/m2"=>(Storage::Float,QuantityKind::Luminance,Some(json!(0.0)),None),
        Kind::Nonnegative if d.unit=="um"=>(Storage::Float,QuantityKind::FilmThickness,Some(json!(0.0)),None),
        Kind::NonnegativeRgb if port=="transmission_scatter"=>(Storage::Vec3,QuantityKind::TransmissionScatter,Some(json!([0.0,0.0,0.0])),Some(json!([1.0,1.0,1.0]))),
        Kind::NonnegativeRgb if port=="subsurface_radius_scale"=>(Storage::Vec3,QuantityKind::RadiusScale,Some(json!([0.0,0.0,0.0])),Some(json!([1.0,1.0,1.0]))),
        Kind::Direction=>(Storage::Vec3,QuantityKind::WorldDirection,None,None),
        _=>return None,
    };
    let default=if d.kind==Kind::Direction{Some(if d.quantity=="tangent"{json!([1.0,0.0,0.0])}else{json!([0.0,0.0,1.0])})}else{crate::smart_bundle::uniform_authoring_default(port).ok()};
    Some(Descriptor{storage,quantity,default,min,max})
}
fn physical_range_descriptor(op:&Operator,port:&str)->Option<Descriptor>{
    use crate::contracts::physical_field::PhysicalField;
    let Operator::BundlePhysicalRange{semantic,..}=op else{return None};
    let field=PhysicalField::from_semantic(semantic)?;
    let (storage,quantity,low,high,min)=match field{
        PhysicalField::SpecularWeight=>(Storage::Float,QuantityKind::Scalar,0.0,2.0,Some(json!(0.0))),
        PhysicalField::SpecularIor|PhysicalField::CoatIor|PhysicalField::ThinFilmIor=>(Storage::Float,QuantityKind::Ior,1.0,2.0,None),
        PhysicalField::EmissionLuminance=>(Storage::Float,QuantityKind::Luminance,0.0,1500.0,Some(json!(0.0))),
        PhysicalField::EmissionColor=>(Storage::Color3,QuantityKind::LinearColor,0.0,8.0,Some(json!([0.0,0.0,0.0]))),
        PhysicalField::ThinFilmThickness=>(Storage::Float,QuantityKind::FilmThickness,0.0,1.0,Some(json!(0.0))),
    };
    let v=match port{"start"=>low,"end"=>high,_=>return None};
    Some(Descriptor{storage,quantity,default:Some(if field.is_rgb(){json!([v,v,v])}else{json!(v)}),min,max:None})
}
fn structured_descriptor(op:&Operator,port:&str)->Option<Descriptor>{mapping_descriptor(op,port).or_else(||bundle_uniform_descriptor(op,port)).or_else(||physical_range_descriptor(op,port))}
fn structured_value(op:&Operator,port:&str)->Option<Json>{
    if let Operator::BundleUniform{properties}=op{let d=bundle_uniform_descriptor(op,port)?;let v=properties.get(port)?;return if d.quantity==QuantityKind::WorldDirection{v.get("value").cloned()}else{Some(v.clone())};}
    if let Operator::BundlePhysicalRange{semantic,start,end}=op{
        let field=crate::contracts::physical_field::PhysicalField::from_semantic(semantic)?;
        let v=match port{"start"=>start,"end"=>end,_=>return None};
        return Some(if field.is_rgb(){json!(v)}else{json!(v[0])});
    }mapping_value(op,port)
}
fn set_structured_value(op:&mut Operator,port:&str,value:&Json)->Result<()>{
    if let Some(d)=bundle_uniform_descriptor(op,port){
        let authored=if d.quantity==QuantityKind::WorldDirection{json!({"frame":"explicit-world-direction","value":value})}else{value.clone()};
        let next=crate::smart_bundle::Entry::constant(port,&authored)?.uniform();
        if let Operator::BundleUniform{properties}=op{let prior=crate::smart_bundle::Entry::constant(port,&properties[port])?.uniform();if prior!=next{properties.insert(port.to_owned(),authored);}return Ok(());}
    }
    if let Operator::BundlePhysicalRange{semantic,start,end}=op{
        use crate::contracts::physical_field::{PhysicalField,PhysicalRange};
        let field=PhysicalField::from_semantic(semantic).ok_or_else(||schema("/controls/physicalRange","unknown physical semantic"))?;
        let v=if field.is_rgb(){serde_json::from_value::<[f64;3]>(value.clone()).map_err(|_|schema("/controls/physicalRange","RGB endpoint required"))?}else{[value.as_f64().ok_or_else(||schema("/controls/physicalRange","scalar endpoint required"))?,0.0,0.0]};
        let (a,b)=match port{"start"=>(v,*end),"end"=>(*start,v),_=>return Err(schema("/controls/physicalRange","unknown endpoint"))};
        PhysicalRange::new(field,a,b).ok_or_else(||schema("/controls/physicalRange","invalid physical endpoint"))?;
        *start=a;*end=b;return Ok(());
    }
    set_mapping_value(op,port,value)
}
fn structured_mirror_matches(op:&Operator,port:&str,local:&Json)->Result<bool>{let mut candidate=op.clone();set_structured_value(&mut candidate,port,local)?;Ok(&candidate==op)}
fn descriptor(op: &Operator, port: &str, path: &str) -> Result<(Descriptor, &'static str)> {
    // Exact existing native operator and socket metadata, not display labels.
    let literal=value_control(op,port);
    let local = literal.or_else(||material_local_default(op, port)).ok_or_else(|| err("PCS_METADATA_PENDING", path, "not a declared local control"))?;
    let meta = &material_authoring_metadata()["operators"][op.id()][if literal.is_some(){"parameters"}else{"locals"}][port];
    let (storage, quantity, ty) = match local {
        Value::Scalar(_) => (Storage::Float, QuantityKind::Scalar, "V.scalar"),
        Value::Mask(_) => (Storage::Float, QuantityKind::Coverage, "V.mask"),
        Value::Color(_) => (Storage::Color3, QuantityKind::LinearColor, "V.color3"),
        Value::Normal(_) => return Err(err("PCS_METADATA_PENDING", path, "normal frame semantics not admitted")),
    };
    let bound = |key: &str| -> Result<Json> {
        let v = meta.get(key).filter(|v| v.as_f64().is_some()).ok_or_else(|| err("PCS_METADATA_PENDING", path, "missing normalized bound"))?;
        Ok(if storage == Storage::Color3 { json!([v,v,v]) } else { v.clone() })
    };
    Ok((Descriptor { storage, quantity, default: meta.get("default").cloned(), min: Some(bound("min")?), max: Some(bound("max")?) }, ty))
}
fn typed_value(ty: &str, value: &Json, path: &str) -> Result<Value> {
    let v: Value = serde_json::from_value(json!({"type":ty,"value":value})).map_err(|_| err("PCS_TYPE_MISMATCH", path, "Material local type"))?;
    if !v.valid() { return Err(err("PCS_CONSTRAINT", path, "Material local range")); }
    Ok(v)
}

/// Material-only exact descriptor identity generated by module expansion.
/// Uses the same parameter declaration validator and PCS Slot/output DAG.
const MATERIAL_ALIAS_OP: &str = "control.alias@1";
fn alias_descriptor(row:&Json)->Result<Descriptor>{
    let id=row["id"].as_str().filter(|s|node_id(s)).ok_or_else(||schema("/controls/nodes","alias ID"))?;
    let mut declaration=row["descriptor"].clone();
    let fields=declaration.as_object_mut().ok_or_else(||schema("/controls/nodes","alias descriptor object required"))?;
    if fields.keys().any(|k|!matches!(k.as_str(),"type"|"quantity"|"default"|"min"|"max"|"unit")){return Err(schema("/controls/nodes","unknown alias descriptor field"));}
    fields.insert("id".into(),json!(id));fields.insert("visibility".into(),json!("internal"));
    let mut validation=Graph::default();pcs::insert_candidate_parameter(&mut validation,declaration,true).map_err(pcs_error)?;
    let p=validation.parameters.remove(id).ok_or_else(||schema("/controls/nodes","alias descriptor missing"))?;
    let mut d=p.descriptor;d.default=Some(p.value);Ok(d)
}
fn material_control_descriptor(row:&Json,port:&str)->Result<Descriptor>{
    if row["op"]==MATERIAL_ALIAS_OP {
        if port!="value"{return Err(schema("/controls/nodes","unknown alias input"));}return alias_descriptor(row);
    }
    pcs::candidate_control_input_descriptor(row["op"].as_str().ok_or_else(||schema("/controls/nodes","missing control op"))?,port).map_err(pcs_error)
}
fn insert_material_control_node(graph:&mut Graph,row:Json,occupied:&mut BTreeSet<String>,visible:&mut BTreeSet<pcs::Endpoint>)->Result<()> {
    if row["op"]!=MATERIAL_ALIAS_OP{return pcs::insert_candidate_control_node(graph,row,occupied,visible).map_err(pcs_error);}
    if !row.as_object().is_some_and(|o|o.len()==4&&["id","op","inputs","descriptor"].iter().all(|k|o.contains_key(*k)))||!row["inputs"].as_object().is_some_and(|o|o.len()==1&&o.contains_key("value")){return Err(schema("/controls/nodes","invalid alias shape"));}
    let d=alias_descriptor(&row)?;
    let id=row["id"].as_str().ok_or_else(||schema("/controls/nodes","alias ID"))?;
    let record:pcs::ControlRecord=serde_json::from_value(row["inputs"]["value"].clone()).map_err(|e|schema("/controls/nodes",&e.to_string()))?;
    if graph.parameters.contains_key(id)||!occupied.insert(id.to_owned()){return Err(schema("/controls/nodes","duplicate alias ID"));}
    let input=pcs::Endpoint::new(id,"value");visible.insert(input.clone());
    graph.slots.insert(input.clone(),pcs::Slot{descriptor:d,control:record.control});
    graph.outputs.insert(pcs::Endpoint::new(id,"out"),input);Ok(())
}

/// A complete authoring composition, lowered to a disposable UnifiedGraph.
/// Existing scene identities come from its trusted caller; this is not an
/// authorization or application admission path. No Generator context in this API.
pub fn prepare_material_candidate(raw: &str, users: &BTreeSet<&str>, systems: &BTreeSet<&str>, generators: &BTreeSet<&str>) -> Result<UnifiedGraph> {
    Ok(prepare_candidate(raw,users,systems,generators,None,&BTreeMap::new(),&[])?.graph)
}

#[derive(Debug)]
pub struct MaterialCandidatePlan {
    pub graph: UnifiedGraph,
    pub effective_sources: Option<SceneGeneratorSources>,
    /// Plans for controlled project Generator instances; no cache install or IO.
    pub generator_plans: BTreeMap<String,CandidatePlan>,
    /// Visible typed PCS endpoints only. Native resolved values, never sampled pixels.
    pub resolved_values: BTreeMap<pcs::Endpoint,Json>,
}

/// Exact records are supplied by the authorized domain caller, indexed by
/// instance ID. Controlled SYSTEM instances use exact packaged pins. Other
/// source admission, static bindings and scene rendering remain Host work.
pub fn prepare_material_candidate_with_generators(raw:&str,users:&BTreeSet<&str>,systems:&BTreeSet<&str>,sources:&SceneGeneratorSources,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>)->Result<MaterialCandidatePlan>{
    prepare_material_candidate_with_generator_closure(raw,users,systems,sources,revisions,&[])
}
/// Caller-authorized exact nested project revisions, separate from per-instance root pins.
pub fn prepare_material_candidate_with_generator_closure(raw:&str,users:&BTreeSet<&str>,systems:&BTreeSet<&str>,sources:&SceneGeneratorSources,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&[ResolvedPcsRecipeRevision])->Result<MaterialCandidatePlan>{
    sources.validate(users,&[]).map_err(|e|err("PCS_MATERIAL_SOURCE","/generatorSources",&e))?;
    let generators=sources.instances.iter().map(|i|i.id.as_str()).collect();
    prepare_candidate(raw,users,systems,&generators,Some(sources),revisions,closure)
}
fn prepare_candidate(raw:&str,users:&BTreeSet<&str>,systems:&BTreeSet<&str>,generators:&BTreeSet<&str>,sources:Option<&SceneGeneratorSources>,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&[ResolvedPcsRecipeRevision])->Result<MaterialCandidatePlan>{
    prepare_candidate_bound(raw,users,systems,generators,sources,revisions,closure,&BTreeMap::new())
}
fn revision_for_instance<'a>(instance:&crate::generator_sources::GeneratorInstance,revisions:&'a BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&'a [ResolvedPcsRecipeRevision])->Result<&'a ResolvedPcsRecipeRevision>{
    let revision=if let Some(r)=revisions.get(&instance.id){r}else{
        revisions.values().chain(closure.iter()).find(|r|instance.definition.id==r.recipe_id()&&instance.definition.revision==r.key()).ok_or_else(||schema("/generatorSources","exact Generator revision required"))?
    };
    if instance.definition.kind!=SourceKind::Project||instance.definition.id!=revision.recipe_id()||instance.definition.revision!=revision.key(){return Err(schema("/generatorSources","exact Generator revision mismatch"));}
    Ok(revision)
}
fn generator_public_descriptor(instance:&crate::generator_sources::GeneratorInstance,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&[ResolvedPcsRecipeRevision],parameter:&str)->Result<Descriptor>{
    match instance.definition.kind{
        SourceKind::System=>rw_texture_engine::builtin_public_descriptor(&instance.definition.id,&instance.definition.revision,parameter).map_err(pcs_error),
        SourceKind::Project=>revision_for_instance(instance,revisions,closure)?.public_descriptor(parameter).map_err(pcs_error),
    }
}
fn prepare_controlled_generator(i:&crate::generator_sources::GeneratorInstance,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&[ResolvedPcsRecipeRevision])->Result<CandidatePlan>{
    match i.definition.kind{
        SourceKind::System=>{
            let interface=rw_texture_engine::authoring_builtin_generator_interface(&i.definition.id).map_err(pcs_error)?;
            let output=interface.outputs.first().ok_or_else(||schema("/generatorSources","SYSTEM output required"))?.id.clone();
            let request=rw_texture_engine::BuiltinPreviewRequest{recipe_id:i.definition.id.clone(),overrides:i.overrides.clone(),seed:i.seed,tile_size_mm:i.tile_size_mm,width:i.width,height:i.height,output};
            rw_texture_engine::prepare_builtin_pcs_candidate(&request,&i.definition.revision).map_err(pcs_error)
        },
        SourceKind::Project=>{
            let revision=revision_for_instance(i,revisions,closure)?;
            let request=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":revision.local_pin(),"overrides":i.overrides,"seed":i.seed,"tileSizeMm":i.tile_size_mm,"bake":{"width":i.width,"height":i.height,"profile":"rw.pt.cpu.preview/1","outputs":revision.output_ids().map_err(pcs_error)?}}).to_string()).map_err(pcs_error)?;
            if closure.is_empty(){revision.prepare(&request)}else{revision.prepare_with_revisions(&request,closure)}.map_err(pcs_error)
        }
    }
}
fn prepare_candidate_bound(raw:&str,users:&BTreeSet<&str>,systems:&BTreeSet<&str>,generators:&BTreeSet<&str>,sources:Option<&SceneGeneratorSources>,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&[ResolvedPcsRecipeRevision],module_bindings:&module_candidate::ModuleBindings)->Result<MaterialCandidatePlan>{
    prepare_candidate_bound_inner(raw,users,systems,generators,sources,revisions,closure,module_bindings,None)
}
fn prepare_candidate_bound_inner(raw:&str,users:&BTreeSet<&str>,systems:&BTreeSet<&str>,generators:&BTreeSet<&str>,sources:Option<&SceneGeneratorSources>,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&[ResolvedPcsRecipeRevision],module_bindings:&module_candidate::ModuleBindings,structural:Option<&BTreeMap<pcs::Endpoint,Descriptor>>)->Result<MaterialCandidatePlan>{
    if raw.len() > 512 * 1024 { return Err(err("PCS_BUDGET", "/", "existing Material composition byte limit")); }
    let mut dto = pcs::parse_candidate_json(raw).map_err(pcs_error)?;
    // A saved call owns its exact immutable closure. The same candidate ingress
    // is used for scene reopen, PCS edit, Preview and Material IR preparation.
    if let Some((expanded,bindings))=module_candidate::expand_scene_bound(&dto,generators)? {
        let visible=dto["nodes"].as_array().into_iter().flatten().chain(dto["controls"]["nodes"].as_array().into_iter().flatten()).filter_map(|n|n["id"].as_str()).chain(generators.iter().copied()).collect::<BTreeSet<_>>();
        let mut plan=module_candidate::prepare_expanded_material(expanded,users,systems,generators,sources,revisions,closure,&bindings)?;
        // Publish only declared Uniform outputs, not the private node namespace.
        let (exports,_)=module_candidate::scene_uniform_exports(&dto)?;
        let mut public_values=BTreeMap::new();
        for ((call,port),reference) in exports{
            let node=reference["nodeId"].as_str().ok_or_else(||schema("/moduleCalls","Uniform output node"))?;
            let source_port=reference["portId"].as_str().ok_or_else(||schema("/moduleCalls","Uniform output port"))?;
            let value=plan.resolved_values.get(&pcs::Endpoint::new(node,source_port)).cloned().ok_or_else(||schema("/moduleCalls","Uniform output missing"))?;
            public_values.insert(pcs::Endpoint::new(&call,&port),value);
        }
        // Never expose generated private instance IDs in public PCS readback.
        plan.resolved_values.retain(|ep,_|visible.contains(ep.node_id.as_str())||bindings.contains_key(ep));
        plan.resolved_values.extend(public_values);
        return Ok(plan);
    }
    let object = dto.as_object_mut().ok_or_else(|| schema("/", "object required"))?;
    if object.get("schema").and_then(Json::as_str) != Some(MATERIAL_CANDIDATE_SCHEMA) {
        return Err(schema("/schema", "expected Material Composition /4"));
    }
    let controls: Controls = match object.remove("controls") {
        Some(v) => serde_json::from_value(v).map_err(|e| schema("/controls", &e.to_string()))?,
        None => return Err(schema("/controls", "required PCS controls object")),
    };
    object.insert("schema".into(), json!(UNIFIED_SCHEMA));
    let mut spatial: UnifiedGraph = serde_json::from_value(dto).map_err(|e| schema("/", &e.to_string()))?;
    spatial.validate(users, systems, generators)?;
    if controls.parameters.len() > 128 || controls.nodes.len() + spatial.nodes.len() > 1024 || controls.slots.len() > 1024 {
        return Err(err("PCS_BUDGET", "/controls", "candidate aggregate limit"));
    }
    let mut graph = Graph::default();
    let mut occupied = spatial.nodes.iter().map(|n| n.id.clone()).collect::<BTreeSet<_>>();
    for id in generators {
        if !occupied.insert((*id).to_owned()){return Err(schema("/controls","operator and Generator ID collision"));}
    }
    let mut effective_sources=sources.cloned();
    let mut generator_targets=BTreeMap::new();
    let mut visible = BTreeSet::new();
    for parameter in controls.parameters { pcs::insert_candidate_parameter(&mut graph, parameter, true).map_err(pcs_error)?; }
    for node in controls.nodes { insert_material_control_node(&mut graph, node, &mut occupied, &mut visible)?; }
    let mut targets = BTreeMap::new();
    let mut mapping_targets = BTreeMap::new();
    for slot in controls.slots {
        let Target { node_id, port_id } = slot.target;
        let path = format!("/nodes/{node_id}/inputs/{port_id}");
        let ep=pcs::Endpoint::new(&node_id,&port_id);
        if let Some((parameter,descriptor))=module_bindings.get(&ep){
            if !visible.insert(ep.clone())||graph.parameter_bindings.insert(parameter.clone(),ep.clone()).is_some(){return Err(err("PCS_COMPONENT_CONFLICT",&path,"duplicate module control target"));}
            graph.slots.insert(ep,pcs::Slot{descriptor:descriptor.clone(),control:slot.control});continue;
        }
        if let Some(parameter_id)=port_id.strip_prefix("parameter:") {
            let instance=sources.and_then(|s|s.instances.iter().find(|i|i.id==node_id)).ok_or_else(||err("PCS_SOURCE_MISSING",&path,"Generator instance not resolved"))?;
            let descriptor=if let Some(snapshot)=structural{snapshot.get(&ep).cloned().ok_or_else(||schema(&path,"missing structural Generator descriptor"))?}else{generator_public_descriptor(instance,revisions,closure,parameter_id)?};
            let local=match &slot.control.local {Local::Literal{value}=>value,Local::Default {}=>descriptor.default.as_ref().ok_or_else(||err("PCS_SOURCE_MISSING",&path,"public default missing"))?};
            if instance.overrides.get(parameter_id).is_some_and(|v|v!=local){return Err(err("PCS_COMPONENT_CONFLICT",&path,"retained Generator override mirror differs from PCS local"));}
            let ep=pcs::Endpoint::new(&node_id,&port_id);
            let use_default=matches!(&slot.control.local,Local::Default {})&&slot.control.source.is_none();
            if !visible.insert(ep.clone())||generator_targets.insert(ep.clone(),(node_id.clone(),parameter_id.to_owned(),use_default)).is_some(){return Err(err("PCS_COMPONENT_CONFLICT",&path,"duplicate Generator control target"));}
            graph.slots.insert(ep,pcs::Slot{descriptor,control:slot.control});
            continue;
        }
        let idx = spatial.nodes.iter().position(|n| n.id == node_id).ok_or_else(|| err("PCS_METADATA_PENDING", &path, "target is not an existing composition operator"))?;
        let node = &spatial.nodes[idx];
        if spatial.edges.iter().any(|e| e.to.node == format!("operator/{node_id}") && e.to.port == port_id) {
            return Err(err("PCS_COMPONENT_CONFLICT", &path, "existing spatial edge competes with control"));
        }
        if let Some(descriptor)=structured_descriptor(&node.operation,&port_id){
            let local=match &slot.control.local{Local::Literal{value}=>value,Local::Default{}=>descriptor.default.as_ref().ok_or_else(||schema(&path,"missing physical default"))?};
            if !structured_mirror_matches(&node.operation,&port_id,local)?{return Err(err("PCS_COMPONENT_CONFLICT",&path,"retained mapping mirror differs from PCS local"));}
            let ep=pcs::Endpoint::new(&node_id,&port_id);
            if !visible.insert(ep.clone())||mapping_targets.insert(ep.clone(),idx).is_some(){return Err(err("PCS_COMPONENT_CONFLICT",&path,"duplicate mapping control target"));}
            graph.slots.insert(ep,pcs::Slot{descriptor,control:slot.control});continue;
        }
        let (descriptor, ty) = descriptor(&node.operation, &port_id, &path)?;
        let local = match &slot.control.local {
            Local::Literal { value } => value,
            Local::Default {} => descriptor.default.as_ref().ok_or_else(|| err("PCS_SOURCE_MISSING", &path, "no declared local default"))?,
        };
        let mirror = typed_value(ty, local, &path)?;
        if value_control(&node.operation,&port_id).or_else(||node.locals.get(&port_id).copied()).is_some_and(|v|v!=mirror) {
            return Err(err("PCS_COMPONENT_CONFLICT", &path, "retained local mirror differs from PCS local"));
        }
        let ep = pcs::Endpoint::new(&node_id, &port_id);
        if !visible.insert(ep.clone()) || targets.insert(ep.clone(), (idx, ty)).is_some() {
            return Err(err("PCS_COMPONENT_CONFLICT", &path, "duplicate control target"));
        }
        graph.slots.insert(ep, pcs::Slot { descriptor, control: slot.control });
    }
    // Control dependency cost is accounted in addition to spatial edges. The
    // shared resolver also enforces its conservative candidate-only cap.
    let remaining = 3072usize.checked_sub(spatial.edges.len()).ok_or_else(|| err("PCS_BUDGET", "/edges", "spatial edge limit"))?.min(1024);
    let (effective, _) = pcs::resolve_candidate_projection(&graph, &visible, remaining).map_err(pcs_error)?;
    for (ep, (idx, ty)) in targets {
        let path = format!("/nodes/{}/inputs/{}", ep.node_id, ep.port_id);
        let value = effective.get(&ep).ok_or_else(|| err("PCS_SOURCE_MISSING", &path, "effective value missing"))?;
        let value=typed_value(ty,value,&path)?;
        let node=&mut spatial.nodes[idx];
        if value_control(&node.operation,&ep.port_id).is_some(){set_value_control(&mut node.operation,value)?;}else{node.locals.insert(ep.port_id,value);}
    }
    for (ep,idx) in mapping_targets{
        let value=effective.get(&ep).ok_or_else(||schema("/controls/mapping","effective value missing"))?;
        set_structured_value(&mut spatial.nodes[idx].operation,&ep.port_id,value)?;
    }
    let mut generator_plans=BTreeMap::new();
    if let Some(sources)=&mut effective_sources {
        let mut controlled=BTreeSet::new();
        for (ep,(instance_id,parameter_id,use_default)) in generator_targets {
            let instance=sources.instances.iter_mut().find(|i|i.id==instance_id).expect("validated instance");
            let value=effective.get(&ep).ok_or_else(||err("PCS_SOURCE_MISSING","/controls","effective Generator override missing"))?;
            if use_default {instance.overrides.remove(&parameter_id);}else{instance.overrides.insert(parameter_id,value.clone());}
            controlled.insert(instance_id);
        }
        sources.validate(users,&[]).map_err(|e|err("PCS_MATERIAL_SOURCE","/generatorSources",&e))?;
        for id in controlled {
            if structural.is_some(){continue;} // draft structure only; not executable admission
            let i=sources.instances.iter().find(|i|i.id==id).expect("validated instance");
            // All declared outputs admitted at actual instance settings.
            let prepared=prepare_controlled_generator(i,revisions,closure)?;
            if let Some(demand)=spatial.generator_demand().get(&id) {
                for (output,kind,projection) in demand {
                    if !prepared.plan.selected_output(output).is_some_and(|(semantic,encoding,ty)|super::generator_field_matches(*kind,*projection,semantic,encoding,ty)){
                        return Err(err("PCS_TYPE_MISMATCH","/generatorSources","controlled Generator output demand does not match exact revision"));
                    }
                }
            }
            for c in sources.connections.iter().filter(|c|c.instance_id==id){
                if prepared.plan.selected_output(&c.output_id).is_none(){return Err(err("PCS_SOURCE_MISSING","/generatorSources","controlled Generator connection output missing"));}
            }
            generator_plans.insert(id,prepared);
        }
    }
    spatial.validate(users, systems, generators)?;
    let mut resolved_values=effective.iter().filter(|(ep,_)|visible.contains(*ep)).map(|(ep,value)|(ep.clone(),value.clone())).collect::<BTreeMap<_,_>>();
    for (out,input) in &graph.outputs{let value=effective.get(input).ok_or_else(||schema("/controls","Uniform output missing"))?;resolved_values.insert(out.clone(),value.clone());}
    Ok(MaterialCandidatePlan{graph:spatial,effective_sources,generator_plans,resolved_values})
}

/// Complete native-owned local control declarations without changing authored
/// operations, edges or effective values. Only /4 may acquire new slots after
/// an ordinary structural edit. An existing PCS source is never discarded.
/// Tangent-space normal composition remains a separate typed execution path;
/// explicit canonical world directions are atomic PCS values.
pub fn complete_material_local_controls(raw:&str,users:&BTreeSet<&str>,systems:&BTreeSet<&str>,generators:&BTreeSet<&str>)->Result<String>{
    complete_material_controls_with_context(raw,users,systems,generators,None,&BTreeMap::new(),&[])
}
pub fn complete_material_controls_with_context(raw:&str,users:&BTreeSet<&str>,systems:&BTreeSet<&str>,generators:&BTreeSet<&str>,sources:Option<&SceneGeneratorSources>,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&[ResolvedPcsRecipeRevision])->Result<String>{
    if raw.len()>512*1024{return Err(err("PCS_BUDGET","/","Material byte limit"));}
    let mut doc=pcs::parse_candidate_json(raw).map_err(pcs_error)?;
    let prepare=|raw:&str|->Result<UnifiedGraph>{Ok(prepare_candidate(raw,users,systems,generators,sources,revisions,closure)?.graph)};
    let before=prepare(raw)?;
    let authored_ids=doc["nodes"].as_array().ok_or_else(||schema("/nodes","array required"))?.iter().filter_map(|n|n["id"].as_str().map(str::to_owned)).collect::<BTreeSet<_>>();
    let slots=doc["controls"]["slots"].as_array_mut().ok_or_else(||schema("/controls/slots","array required"))?;
    let mut seen=slots.iter().map(|s|(s["target"]["nodeId"].as_str().unwrap_or("").to_owned(),s["target"]["portId"].as_str().unwrap_or("").to_owned())).collect::<BTreeSet<_>>();
    for node in &before.nodes {
        if !authored_ids.contains(&node.id){continue;} // never persist expanded private nodes
        let structured_ports=if let Operator::BundleUniform{properties}=&node.operation{properties.keys().map(String::as_str).collect::<Vec<_>>()}else if matches!(&node.operation,Operator::BundlePhysicalRange{..}){vec!["start","end"]}else{MAPPING_PORTS.to_vec()};
        for port in structured_ports{if let Some(value)=structured_value(&node.operation,port){
            if seen.insert((node.id.clone(),port.to_owned())){slots.push(json!({"target":{"nodeId":node.id,"portId":port},"control":{"local":{"kind":"literal","value":value}}}));}
        }}
        if let Some(value)=value_control(&node.operation,"value"){
            if seen.insert((node.id.clone(),"value".to_owned())){
                let encoded=serde_json::to_value(value).map_err(|e|schema("/complete/value",&e.to_string()))?;
                slots.push(json!({"target":{"nodeId":node.id,"portId":"value"},"control":{"local":{"kind":"literal","value":encoded["value"]}}}));
            }
        }
        for (port,_) in node.operation.inputs(){
            let Some(default)=material_local_default(&node.operation,port) else{continue};
            if matches!(default,Value::Normal(_))||before.edges.iter().any(|e|e.to.node==format!("operator/{}",node.id)&&e.to.port==port)||!seen.insert((node.id.clone(),port.to_owned())){continue;}
            // Metadata and the retained local mirror are the authority, never
            // a value inferred from a sampled field.
            let (d,_)=descriptor(&node.operation,port,"/complete/local")?;
            let local=if let Some(v)=node.locals.get(port){let encoded=serde_json::to_value(v).map_err(|e|schema("/complete/local",&e.to_string()))?;json!({"kind":"literal","value":encoded["value"]})}else{if d.default.is_none(){return Err(schema("/complete/local","default missing"));}json!({"kind":"default"})};
            slots.push(json!({"target":{"nodeId":node.id,"portId":port},"control":{"local":local}}));
        }
    }
    let raw=doc.to_string();let after=prepare(&raw)?;
    // Compare the actual operator payload, exact wires and all local operator
    // values, not JSON presence of an implicit default mirror.
    if before.edges!=after.edges||before.nodes.len()!=after.nodes.len()||before.nodes.iter().zip(&after.nodes).any(|(a,b)|a.id!=b.id||a.operation!=b.operation||a.operation.inputs().iter().any(|(p,_)|a.local_operator(p)!=b.local_operator(p))){return Err(schema("/complete","effective local projection changed"));}
    Ok(raw)
}

mod module_candidate;
pub use module_candidate::{material_module_closure, material_module_resource_context, validate_material_module_generator_controls, material_module_from_selection_with_generator_controls, prepare_material_candidate_with_module_and_generator_closure, prepare_material_candidate_with_modules, MaterialModuleCall, MaterialModuleInterface, MaterialModulePayload, MaterialModulePort, MaterialModuleUniformPort, MaterialModuleSocket, ResolvedMaterialModuleRevision, SceneMaterialModuleRevision, MaterialModuleEdit, edit_material_module_document, edit_material_module_document_with_sources, material_module_from_selection, material_module_from_selection_with_sources, material_module_from_extract_selection, material_module_from_extract_selection_with_sources, MATERIAL_MODULE_CONTRACT};

mod edit;
pub use edit::{prepare_material_edit_candidate,MaterialCandidateEdit};

#[cfg(test)]
mod tests;
