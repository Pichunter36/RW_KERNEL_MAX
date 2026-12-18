//! Exact Material module calls, including bounded nested revisions and embedded Generators.
//! Private authoring nodes expand only in a disposable native candidate.
//! No renderer, storage or UI evaluator; PROJECT object bytes are authorized by the Host.
use super::*;
use crate::project_library::{self as library, Closure, Kind};

pub const MATERIAL_MODULE_CONTRACT: &str = "rw.material.module/1";
const BYTE_LIMIT: usize = 512 * 1024;
const MAX_CALLS: usize = 32;
const MAX_PORTS: usize = 16;
const MAX_MODULE_DEPTH: usize = 8;
fn invalid(message: &str) -> Diagnostic { err("PCS_MATERIAL_MODULE", "/moduleCalls", message) }
fn rows<'a>(doc: &'a Json, key: &str) -> Result<&'a Vec<Json>> {
    doc.get(key).and_then(Json::as_array).ok_or_else(|| invalid("required array missing"))
}
fn rows_mut<'a>(doc: &'a mut Json, key: &str) -> Result<&'a mut Vec<Json>> {
    doc.get_mut(key).and_then(Json::as_array_mut).ok_or_else(|| invalid("required array missing"))
}
fn id(row: &Json) -> Result<&str> {
    row.get("id").and_then(Json::as_str).filter(|s| node_id(s)).ok_or_else(|| invalid("invalid identity"))
}
fn decode<T: serde::de::DeserializeOwned>(v: Json) -> Result<T> {
    serde_json::from_value(v).map_err(|e| invalid(&e.to_string()))
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialModulePort { pub id: String, pub endpoint: super::super::Endpoint }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialModuleUniformPort { pub id: String, pub reference: Json }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialModulePayload {
    pub schema: String,
    pub graph: Json,
    pub inputs: Vec<MaterialModulePort>,
    pub outputs: Vec<MaterialModulePort>,
    #[serde(default, rename="uniformOutputs", skip_serializing_if="Vec::is_empty")]
    pub uniform_outputs: Vec<MaterialModuleUniformPort>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct MaterialModuleCall {
    pub id: String,
    pub name: String,
    pub entry_id: String,
    pub revision: String,
    pub overrides: BTreeMap<String, Json>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaterialModuleSocket { pub id: String, pub socket: Socket, pub required: bool }
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialModuleInterface {
    pub inputs: Vec<MaterialModuleSocket>,
    pub outputs: Vec<MaterialModuleSocket>,
    pub parameters: Vec<Json>,
    pub uniform_outputs: Vec<Json>,
}
#[derive(Clone, Debug)]
pub struct ResolvedMaterialModuleRevision {
    key: String,
    payload: MaterialModulePayload,
    interface: MaterialModuleInterface,
}
fn module_graph(payload: &MaterialModulePayload, overrides: &BTreeMap<String, Json>) -> Result<Json> {
    let mut doc = payload.graph.clone();
    if doc["schema"] != MATERIAL_CANDIDATE_SCHEMA || doc.get("moduleCalls").is_some() || doc.get("moduleRevisions").is_some() || doc.to_string().len() > BYTE_LIMIT {
        return Err(invalid("expected /4 leaf definition"));
    }
    let mut parameters = Graph::default();
    let mut used = BTreeSet::new();
    for row in rows_mut(&mut doc["controls"], "parameters")? {
        let key = id(row)?.to_owned();
        pcs::insert_candidate_parameter(&mut parameters, row.clone(), false).map_err(pcs_error)?;
        if let Some(value) = overrides.get(&key) {
            if row["visibility"] != "public" { return Err(invalid("internal parameter override")); }
            row["default"] = value.clone();
            used.insert(key);
        }
        // Module parameters become instance-private declarations, not scene public parameters.
        row["visibility"] = json!("internal");
    }
    if used.len() != overrides.len() { return Err(invalid("unknown public parameter override")); }
    Ok(doc)
}
// Embedded Generator instances are authored only within an immutable module payload.
// A scene never accepts this field at its Material Composition root.
fn take_embedded_sources(doc:&mut Json)->Result<SceneGeneratorSources>{
    let Some(raw)=doc.as_object_mut().ok_or_else(||invalid("module graph object required"))?.remove("generatorSources") else{return Ok(SceneGeneratorSources::default());};
    let sources:SceneGeneratorSources=decode(raw)?;
    if sources.instances.is_empty()||!sources.connections.is_empty(){return Err(invalid("embedded Generator instances without direct bindings required"));}
    sources.validate(&BTreeSet::new(),&[]).map_err(|e|invalid(&e))?;
    Ok(sources)
}
fn verify_embedded_sources(sources:&SceneGeneratorSources,graph:&UnifiedGraph)->Result<()> {
    let demand=graph.generator_demand();
    for i in &sources.instances {
        let ports=demand.get(&i.id).ok_or_else(||invalid("unused embedded Generator"))?;
        let first=ports.first().ok_or_else(||invalid("empty embedded Generator demand"))?;
        // PROJECT pins are structurally checked here; the authenticated Host
        // must resolve the exact recipe and every demanded output before save,
        // staging or use. Never substitute a SYSTEM recipe or current HEAD.
        if i.definition.kind==SourceKind::Project{continue;}
        let raw=rw_texture_engine::authoring_builtin_recipe_source(&i.definition.id).map_err(pcs_error)?;
        if library::digest(raw.as_bytes())!=i.definition.revision{return Err(invalid("embedded SYSTEM Generator exact pin mismatch"));}
        let request=rw_texture_engine::BuiltinPreviewRequest{recipe_id:i.definition.id.clone(),overrides:i.overrides.clone(),seed:i.seed,tile_size_mm:i.tile_size_mm,width:i.width,height:i.height,output:first.0.clone()};
        // Reuse ordinary native source admission and exact demand. No sampling or
        // private second evaluator. All authored overrides are checked by planner.
        let plan=rw_texture_engine::prepare_builtin_production(&request).map_err(pcs_error)?;
        for (port,kind,projection) in ports{if !plan.selected_output(port).is_some_and(|(semantic,encoding,ty)|super::super::generator_field_matches(*kind,*projection,semantic,encoding,ty)){return Err(invalid("embedded Generator output mismatch"));}}
    }Ok(())
}
// Immutable declaration snapshots are only structural evidence. Every actual
// candidate and Library seal must compare them against the authorized /0.4 pin.
const GENERATOR_DESCRIPTORS:&str="generatorControlDescriptors";
fn descriptor_row(d:&Descriptor)->Result<Json>{
    pcs::candidate_parameter_declaration("descriptor",d,d.default.clone().ok_or_else(||invalid("Generator descriptor default required"))?).map_err(pcs_error)
}
fn read_generator_descriptors(doc:&Json,sources:&SceneGeneratorSources)->Result<BTreeMap<pcs::Endpoint,Descriptor>>{
    let mut result=BTreeMap::new();
    let list=match doc.get(GENERATOR_DESCRIPTORS){Some(raw)=>raw.as_array().filter(|r|!r.is_empty()&&r.len()<=1024).ok_or_else(||invalid("Generator descriptor rows"))?.as_slice(),None=>&[]};
    for row in list{
        if !row.as_object().is_some_and(|o|o.len()==3){return Err(invalid("Generator descriptor row shape"));}
        let node=row["nodeId"].as_str().ok_or_else(||invalid("Generator descriptor node"))?;
        let port=row["portId"].as_str().filter(|p|p.starts_with("parameter:")).ok_or_else(||invalid("Generator descriptor port"))?;
        if !sources.instances.iter().any(|i|i.id==node)||!rows(&doc["controls"],"slots")?.iter().any(|s|s["target"]["nodeId"]==node&&s["target"]["portId"]==port){return Err(invalid("orphan Generator descriptor"));}
        let mut graph=Graph::default();pcs::insert_candidate_parameter(&mut graph,row["descriptor"].clone(),true).map_err(pcs_error)?;
        let p=graph.parameters.remove("descriptor").ok_or_else(||invalid("Generator descriptor identity"))?;
        let mut d=p.descriptor;d.default=Some(p.value);
        if let Some(i)=sources.instances.iter().find(|i|i.id==node&&i.definition.kind==SourceKind::System){
            let actual=generator_public_descriptor(i,&BTreeMap::new(),&[],port.strip_prefix("parameter:").ok_or_else(||invalid("Generator parameter"))?)?;
            if descriptor_row(&d)?!=descriptor_row(&actual)?{return Err(invalid("SYSTEM Generator descriptor differs from packaged revision"));}
        }
        if descriptor_row(&d)?!=row["descriptor"]||result.insert(pcs::Endpoint::new(node,port),d).is_some(){return Err(invalid("noncanonical or duplicate Generator descriptor"));}
    }
    for slot in rows(&doc["controls"],"slots")?{
        let node=slot["target"]["nodeId"].as_str().ok_or_else(||invalid("control target missing"))?;
        if sources.instances.iter().any(|i|i.id==node){let port=slot["target"]["portId"].as_str().ok_or_else(||invalid("Generator control port"))?;if !result.contains_key(&pcs::Endpoint::new(node,port)){return Err(invalid("embedded Generator descriptor missing"));}}
    }
    Ok(result)
}
fn take_generator_descriptors(doc:&mut Json,sources:&SceneGeneratorSources)->Result<BTreeMap<pcs::Endpoint,Descriptor>>{
    let result=read_generator_descriptors(doc,sources)?;doc.as_object_mut().ok_or_else(||invalid("module graph object required"))?.remove(GENERATOR_DESCRIPTORS);Ok(result)
}
fn structural_module_graph(doc:&mut Json,sources:&SceneGeneratorSources)->Result<UnifiedGraph>{
    let descriptors=take_generator_descriptors(doc,sources)?;
    let ids=sources.instances.iter().map(|i|i.id.as_str()).collect();
    Ok(prepare_candidate_bound_inner(&doc.to_string(),&BTreeSet::new(),&BTreeSet::new(),&ids,Some(sources),&BTreeMap::new(),&[],&BTreeMap::new(),Some(&descriptors))?.graph)
}
fn snapshot_for_sources(doc:&Json,sources:&SceneGeneratorSources,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,selection:&[String])->Result<Vec<Json>>{
    let mut result=Vec::new();
    for slot in rows(&doc["controls"],"slots")?{
        let Some(node)=slot["target"]["nodeId"].as_str() else{return Err(invalid("Generator slot node"));};
        let Some(i)=sources.instances.iter().find(|i|i.id==node&&selection.iter().any(|s|s==node)) else{continue;};
        let port=slot["target"]["portId"].as_str().ok_or_else(||invalid("Generator slot port"))?;
        let param=port.strip_prefix("parameter:").ok_or_else(||invalid("Generator slot parameter"))?;
        let d=generator_public_descriptor(i,revisions,&[],param)?;
        result.push(json!({"nodeId":node,"portId":port,"descriptor":descriptor_row(&d)?}));
    }Ok(result)
}
fn private_generator_id(call:&str,id:&str)->String{let hash=library::digest(format!("rw.material.module/1\0{call}\0generator\0{id}").as_bytes());format!("gi_{}",&hash[..32])}
fn inspect_leaf(payload: &MaterialModulePayload) -> Result<MaterialModuleInterface> {
    if payload.schema != MATERIAL_MODULE_CONTRACT || payload.inputs.len() > MAX_PORTS || payload.outputs.len()+payload.uniform_outputs.len()==0 || payload.outputs.len()+payload.uniform_outputs.len() > MAX_PORTS {
        return Err(invalid("module schema or interface limit"));
    }
    let mut doc = module_graph(payload, &BTreeMap::new())?;
    let embedded=take_embedded_sources(&mut doc)?;
    // Preserve descriptor rows for public Uniform Input metadata; structural
    // admission strips them only from the disposable graph.
    let graph = structural_module_graph(&mut doc.clone(),&embedded)?;
    verify_embedded_sources(&embedded,&graph)?;
    let endpoint = |ep: &super::super::Endpoint, output: bool| -> Result<Socket> {
        let name = ep.node.strip_prefix("operator/").ok_or_else(|| invalid("module port must reference a local operator"))?;
        let node = graph.nodes.iter().find(|n| n.id == name).ok_or_else(|| invalid("module endpoint missing"))?;
        (if output { node.operation.outputs() } else { node.operation.inputs() }).into_iter()
            .find(|(p, _)| *p == ep.port.as_str()).map(|(_, socket)| socket).ok_or_else(|| invalid("module endpoint port missing"))
    };
    let mut input_ids = BTreeSet::new();
    let mut targets = BTreeSet::new();
    let mut inputs = Vec::new();
    for port in &payload.inputs {
        if !node_id(&port.id) || !input_ids.insert(&port.id) || !targets.insert(port.endpoint.clone()) || graph.edges.iter().any(|e| e.to == port.endpoint) {
            return Err(invalid("duplicate or already connected module input"));
        }
        let socket = endpoint(&port.endpoint, false)?;
        let local = graph.nodes.iter().find(|n| format!("operator/{}", n.id) == port.endpoint.node).unwrap();
        if rows(&doc["controls"], "slots")?.iter().any(|s| s["target"]["nodeId"] == local.id && s["target"]["portId"] == port.endpoint.port) {
            return Err(invalid("spatial module input competes with PCS control"));
        }
        inputs.push(MaterialModuleSocket { id: port.id.clone(), socket, required: local.local_operator(&port.endpoint.port).is_none() });
    }
    // Every required spatial input must be wired inside or explicitly exposed.
    for node in &graph.nodes {
        for (port, _) in node.operation.inputs() {
            let ep = super::super::Endpoint::new(&format!("operator/{}", node.id), port);
            if !targets.contains(&ep) && !graph.edges.iter().any(|e| e.to == ep) && node.local_operator(port).is_none() {
                return Err(invalid("unexposed required module input"));
            }
        }
    }
    let mut output_ids = BTreeSet::new();
    let mut outputs = Vec::new();
    for port in &payload.outputs {
        if !node_id(&port.id) || !output_ids.insert(&port.id) { return Err(invalid("duplicate or invalid module output")); }
        outputs.push(MaterialModuleSocket { id: port.id.clone(), socket: endpoint(&port.endpoint, true)?, required: false });
    }
    let parameters = rows(&payload.graph["controls"], "parameters")?.iter().filter(|r| r["visibility"] == "public").cloned().collect();
    let mut uniform_outputs=Vec::new();
    for port in &payload.uniform_outputs {
        if !node_id(&port.id)||!output_ids.insert(&port.id){return Err(invalid("duplicate or invalid Uniform module output"));}
        validate_uniform_reference(&port.reference)?;
        let d=cut_reference_descriptor(&doc,&port.reference)?;
        let value=d.default.clone().ok_or_else(||invalid("Uniform output descriptor default missing"))?;
        uniform_outputs.push(pcs::candidate_parameter_declaration(&port.id,&d,value).map_err(pcs_error)?);
    }
    Ok(MaterialModuleInterface { inputs, outputs, parameters, uniform_outputs })
}
/// Admit exact nested revisions bottom-up. The immutable closure retains the
/// original authored calls; only this native disposable projection is flat.
/// Public interfaces may forward a child's port without exposing private IDs.
fn flatten_payload(mut payload:MaterialModulePayload, depth:usize)->Result<MaterialModulePayload>{
    if depth>=MAX_MODULE_DEPTH || payload.graph.to_string().len()>BYTE_LIMIT{return Err(invalid("nested module depth or byte limit"));}
    if payload.graph.get("moduleCalls").is_none()&&payload.graph.get("moduleRevisions").is_none(){return Ok(payload);}
    if payload.schema!=MATERIAL_MODULE_CONTRACT||payload.inputs.len()>MAX_PORTS||payload.outputs.len()+payload.uniform_outputs.len()==0||payload.outputs.len()+payload.uniform_outputs.len()>MAX_PORTS{return Err(invalid("module schema or interface limit"));}
    let calls:Vec<MaterialModuleCall>=decode(payload.graph.get("moduleCalls").cloned().ok_or_else(||invalid("nested calls required"))?)?;
    if calls.is_empty()||calls.len()>MAX_CALLS{return Err(invalid("nested call count"));}
    let revisions=scene_revisions_at(&payload.graph,depth+1)?;
    module_bindings(&payload.graph,&revisions)?;
    // Preserve active and externally observed local-only slots. Unobserved
    // local overrides already live in the child parameter declaration.
    let mut observed=observed_inputs(&payload.graph)?;
    for port in &payload.uniform_outputs {
        validate_uniform_reference(&port.reference)?;
        if port.reference["kind"]=="input" {
            observed.insert((port.reference["nodeId"].as_str().ok_or_else(||invalid("Uniform output node"))?.into(),port.reference["portId"].as_str().ok_or_else(||invalid("Uniform output port"))?.into()));
        }
    }
    rows_mut(&mut payload.graph["controls"],"slots")?.retain(|s|!calls.iter().any(|c|s["target"]["nodeId"]==c.id)||needs_parameter_alias(s,&observed));
    payload.graph.as_object_mut().ok_or_else(||invalid("module graph object required"))?.remove("moduleRevisions");
    let empty=BTreeSet::new();
    let mut flat=expand_calls_projected(&payload.graph.to_string(),&revisions,&empty,None,&mut payload.inputs,&mut payload.outputs,&mut payload.uniform_outputs)?;
    for call in &calls{
        let revision=revisions.get(&(call.entry_id.clone(),call.revision.clone())).ok_or_else(||invalid("exact nested revision required"))?;
        let mut observed=observed_inputs(&flat)?;
        for port in &payload.uniform_outputs {
            if port.reference["kind"]=="input"&&port.reference["nodeId"]==call.id {
                observed.insert((call.id.clone(),port.reference["portId"].as_str().ok_or_else(||invalid("Uniform output port"))?.into()));
            }
        }
        let aliases=expanded_parameters_observed(&flat,call,revision,&observed)?;
        materialize_parameter_aliases(&mut flat,&call.id,&aliases)?;
        for port in &mut payload.uniform_outputs {
            if port.reference["kind"]=="input"&&port.reference["nodeId"]==call.id {
                let a=aliases.iter().find(|a|port.reference["portId"]==a.port).ok_or_else(||invalid("exported module Input requires exact authored public slot"))?;
                port.reference=json!({"kind":"edge","nodeId":a.private,"portId":"out"});
            }
        }
    }
    payload.graph=flat;
    Ok(payload)
}
/// Structural draft before authorized object gathering by the Host. A PROJECT
/// draft is not a callable revision until its exact object manifest is sealed.
/// The same flattened graph is used for source demand, not a second evaluator.
pub fn material_module_resource_context(payload:&Json)->Result<(SceneGeneratorSources,BTreeMap<String,Vec<super::super::GeneratorFieldDemand>>)> {
    let flat=flatten_payload(decode::<MaterialModulePayload>(payload.clone())?,0)?;
    inspect_leaf(&flat)?;
    let mut doc=module_graph(&flat,&BTreeMap::new())?;
    let sources=take_embedded_sources(&mut doc)?;
    let graph=structural_module_graph(&mut doc,&sources)?;
    Ok((sources,graph.generator_demand()))
}
/// Authoritative descriptor and effective plan admission for a sealed module.
/// Structural descriptors are never sufficient for execution.
pub fn validate_material_module_generator_controls(payload:&Json,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&[ResolvedPcsRecipeRevision])->Result<SceneGeneratorSources>{
    let flat=flatten_payload(decode::<MaterialModulePayload>(payload.clone())?,0)?;
    let mut doc=module_graph(&flat,&BTreeMap::new())?;
    let sources=take_embedded_sources(&mut doc)?;
    let snapshots=take_generator_descriptors(&mut doc,&sources)?;
    for (ep,d) in &snapshots{
        let i=sources.instances.iter().find(|i|i.id==ep.node_id).ok_or_else(||invalid("Generator instance missing"))?;
        let actual=generator_public_descriptor(i,revisions,closure,ep.port_id.strip_prefix("parameter:").ok_or_else(||invalid("Generator parameter"))?)?;
        if descriptor_row(d)?!=descriptor_row(&actual)?{return Err(invalid("embedded Generator descriptor differs from authorized revision"));}
    }
    let ids=sources.instances.iter().map(|i|i.id.as_str()).collect();
    let plan=prepare_candidate_bound(&doc.to_string(),&BTreeSet::new(),&BTreeSet::new(),&ids,Some(&sources),revisions,closure,&BTreeMap::new())?;
    plan.effective_sources.ok_or_else(||invalid("module source context missing"))
}
/// Typed payload draft before publication to the existing Project Library.
pub fn material_module_closure(raw: &str) -> Result<Closure> {
    if raw.len() > BYTE_LIMIT { return Err(invalid("module byte limit")); }
    let payload: MaterialModulePayload = decode(pcs::parse_candidate_json(raw).map_err(pcs_error)?)?;
    inspect_leaf(&flatten_payload(payload.clone(),0)?)?;
    Ok(Closure { schema: "rw.projectLibrary.closure/1".into(), kind: Kind::MaterialModule,
        payload_contract: MATERIAL_MODULE_CONTRACT.into(), payload: serde_json::to_value(payload).map_err(|e| invalid(&e.to_string()))?, objects: vec![] })
}
impl ResolvedMaterialModuleRevision {
    /// A caller must already have obtained this exact authorized Library record.
    pub fn from_closure(key: &str, closure: &Closure) -> Result<Self> { Self::from_closure_at(key,closure,0) }
    fn from_closure_at(key: &str, closure: &Closure, depth:usize) -> Result<Self> {
        closure.validate().map_err(|e| invalid(&e))?;
        if closure.kind != Kind::MaterialModule || closure.payload_contract != MATERIAL_MODULE_CONTRACT 
            || library::digest(&serde_json::to_vec(closure).map_err(|e| invalid(&e.to_string()))?) != key {
            return Err(invalid("exact module revision mismatch"));
        }
        if closure.payload.to_string().len() > BYTE_LIMIT { return Err(invalid("module byte limit")); }
        let authored:MaterialModulePayload = decode(closure.payload.clone())?;
        let payload=flatten_payload(authored,depth)?;
        let interface = inspect_leaf(&payload)?;
        let mut graph=payload.graph.clone();let sources=take_embedded_sources(&mut graph)?;
        let project=sources.instances.iter().filter(|i|i.definition.kind==SourceKind::Project).collect::<Vec<_>>();
        if closure.objects.iter().any(|o|o.kind!=library::ObjectKind::RecipeRevision)||project.is_empty()&&!closure.objects.is_empty()||project.iter().any(|i|!closure.objects.iter().any(|o|o.kind==library::ObjectKind::RecipeRevision&&o.key==i.definition.revision)) {return Err(invalid("exact PROJECT Generator manifest required"));}
        // Every nested manifest must be a subset of the enclosing immutable
        // closure; the Host checks the exact transitive object set against bytes.
        if let Some(records)=closure.payload.pointer("/graph/moduleRevisions").and_then(Json::as_array){for row in records{let nested:SceneMaterialModuleRevision=decode(row.clone())?;if nested.closure.objects.iter().any(|o|!closure.objects.contains(o)){return Err(invalid("nested resource manifest missing"));}}}
        Ok(Self { key: key.into(), payload, interface })
    }
    pub fn key(&self) -> &str { &self.key }
    pub fn interface(&self) -> &MaterialModuleInterface { &self.interface }
    fn has_embedded_sources(&self)->bool{self.payload.graph.get("generatorSources").is_some()}
}
pub(super) type ModuleBindings=BTreeMap<pcs::Endpoint,(String,Descriptor)>;
fn public_descriptor(revision:&ResolvedMaterialModuleRevision,id:&str)->Result<Descriptor>{
    let row=revision.interface.parameters.iter().find(|p|p["id"].as_str()==Some(id)).ok_or_else(||invalid("unknown public module parameter"))?;
    let mut graph=Graph::default();pcs::insert_candidate_parameter(&mut graph,row.clone(),false).map_err(pcs_error)?;
    let p=graph.parameters.remove(id).ok_or_else(||invalid("missing public module parameter"))?;
    let mut descriptor=p.descriptor;descriptor.default=Some(p.value);Ok(descriptor)
}
pub(super) fn call_parameter_descriptor(doc:&Json,call_id:&str,param:&str)->Result<Descriptor>{
    let call:MaterialModuleCall=decode(rows(doc,"moduleCalls")?.iter().find(|c|c["id"].as_str()==Some(call_id)).cloned().ok_or_else(||invalid("unknown module call"))?)?;
    let revisions=scene_revisions(doc)?;
    public_descriptor(revisions.get(&(call.entry_id,call.revision)).ok_or_else(||invalid("missing exact module revision"))?,param)
}
fn module_bindings(doc:&Json,revisions:&BTreeMap<(String,String),ResolvedMaterialModuleRevision>)->Result<ModuleBindings>{
    let mut result=BTreeMap::new();
    let calls:Vec<MaterialModuleCall>=decode(doc.get("moduleCalls").cloned().unwrap_or_else(||json!([])))?;
    for slot in rows(&doc["controls"],"slots")?{
        let Some(call)=calls.iter().find(|c|slot["target"]["nodeId"].as_str()==Some(c.id.as_str())) else{continue};
        let port=slot["target"]["portId"].as_str().ok_or_else(||invalid("module control port required"))?;
        let id=port.strip_prefix("parameter:").ok_or_else(||invalid("only public module controls admitted"))?;
        let revision=revisions.get(&(call.entry_id.clone(),call.revision.clone())).ok_or_else(||invalid("exact module revision required"))?;
        let d=public_descriptor(revision,id)?;
        let control:Control=decode(slot["control"].clone())?;
        let mirror=match &control.local{Local::Literal{value}=>Some(value),Local::Default{}=>None};
        if call.overrides.get(id)!=mirror{return Err(invalid("retained module override mirror differs from PCS local"));}
        if result.insert(pcs::Endpoint::new(&call.id,port),(private_id(&call.id,"parameter",id),d)).is_some(){return Err(invalid("duplicate module control target"));}
    }Ok(result)
}
fn private_id(call: &str, kind: &str, id: &str) -> String {
    let hash = library::digest(format!("rw.material.module/1\0{call}\0{kind}\0{id}").as_bytes());
    format!("m_{}", &hash[..62])
}
fn identity_maps(doc: &Json) -> Result<(BTreeMap<String,String>, BTreeMap<String,String>)> {
    let mut nodes = BTreeMap::new();
    let mut params = BTreeMap::new();
    for row in rows(doc,"nodes")?.iter().chain(rows(&doc["controls"],"nodes")?) {
        let key = id(row)?.to_owned(); if nodes.insert(key.clone(),key).is_some() { return Err(invalid("duplicate node ID")); }
    }
    for row in rows(&doc["controls"],"parameters")? {
        let key = id(row)?.to_owned(); if nodes.contains_key(&key) || params.insert(key.clone(),key).is_some() { return Err(invalid("duplicate parameter ID")); }
    }
    Ok((nodes,params))
}
fn mapped(map: &BTreeMap<String,String>, id: &str) -> Result<String> {
    map.get(id).cloned().ok_or_else(|| invalid("unknown private reference"))
}
fn remap_controls(doc: &mut Json, nodes: &BTreeMap<String,String>, params: &BTreeMap<String,String>) -> Result<()> {
    let remap = |record: &mut Json| -> Result<()> {
        let (_, retained) = pcs::remap_candidate_control(record,nodes,params).map_err(pcs_error)?;
        if !retained.is_empty() { return Err(invalid("module boundary cannot be bypassed by control reference")); }
        Ok(())
    };
    for node in rows_mut(&mut doc["controls"],"nodes")? {
        for input in node["inputs"].as_object_mut().ok_or_else(|| invalid("control inputs missing"))?.values_mut() { remap(input)?; }
    }
    for slot in rows_mut(&mut doc["controls"],"slots")? {
        let mut record = json!({"control":slot["control"]}); remap(&mut record)?; slot["control"] = record["control"].clone();
    }
    Ok(())
}
fn remap_endpoint(ep: &super::super::Endpoint, nodes: &BTreeMap<String,String>) -> Result<super::super::Endpoint> {
    let old = ep.node.strip_prefix("operator/").ok_or_else(|| invalid("external module endpoint"))?;
    Ok(super::super::Endpoint::new(&format!("operator/{}",mapped(nodes,old)?), &ep.port))
}
struct Expansion {
    inputs: BTreeMap<String,(super::super::Endpoint,bool)>,
    outputs: BTreeMap<String,super::super::Endpoint>,
    uniform_outputs: BTreeMap<String,Json>,
}
/// Expand private call scopes into a temporary /4 graph. Caller-supplied
/// revision map is exact and already authorized; no mutable HEAD lookup.
/// The full result is a disposable execution candidate. Explicit authoring
/// Expand below uses the selected-call projection and verifies full parity.
fn expand(raw: &str, revisions: &BTreeMap<(String,String),ResolvedMaterialModuleRevision>, generators: &BTreeSet<&str>) -> Result<Json> {
    expand_calls(raw,revisions,generators,None)
}
// The same namespace and typed rewiring are used for authoring Expand and
// ordinary preparation. Only the selected leaf is materialized in authoring.
fn expand_calls(raw: &str, revisions: &BTreeMap<(String,String),ResolvedMaterialModuleRevision>, generators: &BTreeSet<&str>, selected: Option<&str>) -> Result<Json> {
    expand_calls_projected(raw,revisions,generators,selected,&mut [],&mut [],&mut [])
}
fn expand_calls_projected(raw: &str, revisions: &BTreeMap<(String,String),ResolvedMaterialModuleRevision>, generators: &BTreeSet<&str>, selected: Option<&str>, public_inputs:&mut [MaterialModulePort], public_outputs:&mut [MaterialModulePort], public_uniform_outputs:&mut [MaterialModuleUniformPort]) -> Result<Json> {
    if raw.len() > BYTE_LIMIT { return Err(invalid("parent byte limit")); }
    let mut parent = pcs::parse_candidate_json(raw).map_err(pcs_error)?;
    if parent["schema"] != MATERIAL_CANDIDATE_SCHEMA || parent.get("moduleRevisions").is_some() { return Err(invalid("expected /4 parent")); }
    let calls: Vec<MaterialModuleCall> = match parent.as_object_mut().ok_or_else(|| invalid("parent object required"))?.remove("moduleCalls") { Some(v) => decode(v)?, None => vec![] };
    if calls.len() > MAX_CALLS || revisions.len() > MAX_CALLS { return Err(invalid("module call limit")); }
    let mut embedded=take_embedded_sources(&mut parent)?;
    read_generator_descriptors(&parent,&embedded)?;
    let mut descriptor_rows=parent.as_object_mut().ok_or_else(||invalid("parent object required"))?.remove(GENERATOR_DESCRIPTORS).map(|v|decode::<Vec<Json>>(v)).transpose()?.unwrap_or_default();
    let own_generators=embedded.instances.iter().map(|i|i.id.clone()).collect::<BTreeSet<_>>();
    let (parent_nodes, parent_params) = identity_maps(&parent)?;
    let mut occupied = parent_nodes.keys().chain(parent_params.keys()).cloned().collect::<BTreeSet<_>>();
    let mut parent_controls = parent_nodes.clone();
    for g in generators.iter().copied().chain(own_generators.iter().map(String::as_str)) { if !occupied.insert(g.into()) { return Err(invalid("Generator identity collision")); } parent_controls.insert(g.into(),g.into()); }
    for call in &calls { parent_controls.insert(call.id.clone(),call.id.clone()); }
    for slot in rows(&parent["controls"],"slots")? {
        if !slot["target"]["nodeId"].as_str().is_some_and(|id|parent_controls.contains_key(id)) { return Err(invalid("private control target access")); }
    }
    remap_controls(&mut parent,&parent_controls,&parent_params)?;
    // Freeze original edges before appending private edges; only declared ports
    // can address a call, never a private ID guessed from its namespace.
    let mut parent_edges: Vec<CompositionEdge> = decode(Json::Array(std::mem::take(rows_mut(&mut parent,"edges")?)))?;
    let mut expanded = BTreeMap::new();
    let mut retained = BTreeSet::new();
    let mut used = BTreeSet::new();
    for call in &calls {
        if call.name.trim().is_empty() || call.name.chars().count()>64 || call.name.chars().any(char::is_control) || !node_id(&call.id) || !occupied.insert(call.id.clone()) || !call.entry_id.strip_prefix("le_").is_some_and(library::hex64) || !library::hex64(&call.revision) {
            return Err(invalid("invalid or duplicate module call identity"));
        }
        let pin = (call.entry_id.clone(),call.revision.clone());
        let revision = revisions.get(&pin).filter(|r|r.key()==call.revision).ok_or_else(|| invalid("exact module revision unavailable"))?;
        used.insert(pin);
        if selected.is_some_and(|id|id!=call.id.as_str()){retained.insert(call.id.clone());continue;}
        let mut child = module_graph(&revision.payload,&call.overrides)?;
        let mut child_sources=take_embedded_sources(&mut child)?;
        read_generator_descriptors(&child,&child_sources)?;
        let mut child_descriptors=child.as_object_mut().ok_or_else(||invalid("child object required"))?.remove(GENERATOR_DESCRIPTORS).map(|v|decode::<Vec<Json>>(v)).transpose()?.unwrap_or_default();
        let (nodes,params) = identity_maps(&child)?;
        let mut nodes = nodes.keys().map(|k|(k.clone(),private_id(&call.id,"node",k))).collect::<BTreeMap<_,_>>();
        for i in &mut child_sources.instances{let fresh=private_generator_id(&call.id,&i.id);if nodes.insert(i.id.clone(),fresh.clone()).is_some(){return Err(invalid("embedded Generator identity collision"));}i.id=fresh;}
        for row in &mut child_descriptors{row["nodeId"]=json!(mapped(&nodes,row["nodeId"].as_str().ok_or_else(||invalid("Generator descriptor target"))?)?);}
        descriptor_rows.append(&mut child_descriptors);
        let params = params.keys().map(|k|(k.clone(),private_id(&call.id,"parameter",k))).collect::<BTreeMap<_,_>>();
        for fresh in nodes.values().chain(params.values()) { if !occupied.insert(fresh.clone()) { return Err(invalid("private namespace collision")); } }
        remap_controls(&mut child,&nodes,&params)?;
        for row in rows_mut(&mut child,"nodes")? { row["id"] = json!(mapped(&nodes,id(row)?)?); }
        for row in rows_mut(&mut child["controls"],"nodes")? { row["id"] = json!(mapped(&nodes,id(row)?)?); }
        for row in rows_mut(&mut child["controls"],"parameters")? { row["id"] = json!(mapped(&params,id(row)?)?); }
        for slot in rows_mut(&mut child["controls"],"slots")? {
            let target = slot["target"]["nodeId"].as_str().ok_or_else(|| invalid("control target missing"))?;
            slot["target"]["nodeId"] = json!(mapped(&nodes,target)?);
        }
        let mut edges: Vec<CompositionEdge> = decode(Json::Array(std::mem::take(rows_mut(&mut child,"edges")?)))?;
        for edge in &mut edges {
            edge.from=if let Some(id)=edge.from.node.strip_prefix("generator/"){super::super::Endpoint::new(&format!("generator/{}",mapped(&nodes,id)?),&edge.from.port)}else{remap_endpoint(&edge.from,&nodes)?};
            edge.to=remap_endpoint(&edge.to,&nodes)?;
        }
        embedded.instances.append(&mut child_sources.instances);
        embedded.validate(&BTreeSet::new(),&[]).map_err(|e|invalid(&e))?;
        for edge in edges { rows_mut(&mut parent,"edges")?.push(serde_json::to_value(edge).map_err(|e|invalid(&e.to_string()))?); }
        rows_mut(&mut parent,"nodes")?.append(rows_mut(&mut child,"nodes")?);
        for key in ["nodes","parameters","slots"] { rows_mut(&mut parent["controls"],key)?.append(rows_mut(&mut child["controls"],key)?); }
        let mut inputs = BTreeMap::new(); let mut outputs = BTreeMap::new();
        for (port,info) in revision.payload.inputs.iter().zip(&revision.interface.inputs) { inputs.insert(port.id.clone(),(remap_endpoint(&port.endpoint,&nodes)?,info.required)); }
        for port in &revision.payload.outputs { outputs.insert(port.id.clone(),remap_endpoint(&port.endpoint,&nodes)?); }
        let mut uniform_outputs=BTreeMap::new();
        for port in &revision.payload.uniform_outputs{
            let mut reference=port.reference.clone();
            validate_uniform_reference(&reference)?;
            reference["nodeId"]=json!(mapped(&nodes,reference["nodeId"].as_str().ok_or_else(||invalid("Uniform output node"))?)?);
            uniform_outputs.insert(port.id.clone(),reference);
        }
        expanded.insert(call.id.clone(),Expansion{inputs,outputs,uniform_outputs});
        if parent.to_string().len()>BYTE_LIMIT { return Err(invalid("expanded module byte limit")); }
    }
    if used.len()!=revisions.len() { return Err(invalid("extraneous resolved module revision")); }
    let exports=expanded.iter().flat_map(|(call,e)|e.uniform_outputs.iter().map(move |(port,r)|((call.clone(),port.clone()),r.clone()))).collect::<BTreeMap<_,_>>();
    let expanded_ids=expanded.keys().cloned().collect::<BTreeSet<_>>();
    visit_control_references(&mut parent,&mut |r|rewrite_export_reference(r,&exports,&expanded_ids))?;
    for p in public_uniform_outputs{
        validate_uniform_reference(&p.reference)?;
        if !p.reference["nodeId"].as_str().is_some_and(|id|parent_controls.contains_key(id)){return Err(invalid("private forwarded Uniform output access"));}
        rewrite_export_reference(&mut p.reference,&exports,&expanded_ids)?;
    }
    let mut connected = BTreeSet::new();
    for edge in &mut parent_edges {
        if let Some(call) = edge.from.node.strip_prefix("module/") {
            if !retained.contains(call){edge.from = expanded.get(call).and_then(|e|e.outputs.get(&edge.from.port)).cloned().ok_or_else(||invalid("unknown module output"))?;}
        } else if let Some(id) = edge.from.node.strip_prefix("operator/") { if !parent_nodes.contains_key(id) { return Err(invalid("private output access")); } }
        else if let Some(id)=edge.from.node.strip_prefix("generator/"){if !generators.contains(id)&&!own_generators.contains(id){return Err(invalid("private Generator output access"));}}
        if let Some(call) = edge.to.node.strip_prefix("module/") {
            if !retained.contains(call){
                let ep = expanded.get(call).and_then(|e|e.inputs.get(&edge.to.port)).ok_or_else(||invalid("unknown module input"))?;
                if !connected.insert((call.to_owned(),edge.to.port.clone())) { return Err(invalid("occupied module input")); }
                edge.to = ep.0.clone();
            }
        } else if let Some(id) = edge.to.node.strip_prefix("operator/") { if !parent_nodes.contains_key(id) { return Err(invalid("private input access")); } }
    }
    for port in public_inputs {
        if let Some(call)=port.endpoint.node.strip_prefix("module/"){
            let endpoint=expanded.get(call).and_then(|e|e.inputs.get(&port.endpoint.port)).ok_or_else(||invalid("unknown forwarded module input"))?;
            if !connected.insert((call.to_owned(),port.endpoint.port.clone())){return Err(invalid("occupied forwarded module input"));}
            port.endpoint=endpoint.0.clone();
        }else if !port.endpoint.node.strip_prefix("operator/").is_some_and(|id|parent_nodes.contains_key(id)){return Err(invalid("private forwarded input access"));}
    }
    for port in public_outputs {
        if let Some(call)=port.endpoint.node.strip_prefix("module/"){
            port.endpoint=expanded.get(call).and_then(|e|e.outputs.get(&port.endpoint.port)).cloned().ok_or_else(||invalid("unknown forwarded module output"))?;
        }else if !port.endpoint.node.strip_prefix("operator/").is_some_and(|id|parent_nodes.contains_key(id)){return Err(invalid("private forwarded output access"));}
    }
    for (call,expansion) in &expanded { for (port,(_,required)) in &expansion.inputs {
        if *required && !connected.contains(&(call.clone(),port.clone())) { return Err(invalid("required module input unconnected")); }
    }}
    for edge in parent_edges { rows_mut(&mut parent,"edges")?.push(serde_json::to_value(edge).map_err(|e|invalid(&e.to_string()))?); }
    if !retained.is_empty(){parent["moduleCalls"]=serde_json::to_value(calls.iter().filter(|c|retained.contains(&c.id)).collect::<Vec<_>>()).map_err(|e|invalid(&e.to_string()))?;}
    if !descriptor_rows.is_empty(){parent[GENERATOR_DESCRIPTORS]=json!(descriptor_rows);}
    if !embedded.instances.is_empty(){parent["generatorSources"]=json!(embedded);}
    if parent.to_string().len()>BYTE_LIMIT { return Err(invalid("expanded module byte limit")); }
    Ok(parent)
}
/// Native callable candidate, using the same Material PCS and spatial validation.
/// This does not authorize or save records, or install a second execution path.
pub fn prepare_material_candidate_with_modules(raw: &str, users: &BTreeSet<&str>, systems: &BTreeSet<&str>, generators: &BTreeSet<&str>, revisions: &BTreeMap<(String,String),ResolvedMaterialModuleRevision>) -> Result<UnifiedGraph> {
    let source=pcs::parse_candidate_json(raw).map_err(pcs_error)?;
    if source.get("generatorSources").is_some()||source.get(GENERATOR_DESCRIPTORS).is_some(){return Err(invalid("embedded sources allowed only inside module definitions"));}
    let bindings=module_bindings(&source,revisions)?;
    Ok(prepare_expanded_material(expand(raw,revisions,generators)?,users,systems,generators,None,&BTreeMap::new(),&[],&bindings)?.graph)
}
/// Authorized Generator context uses the very same expansion and existing
/// Material PCS resolver; no alternate source preparation or cache.
pub fn prepare_material_candidate_with_module_and_generator_closure(raw:&str,users:&BTreeSet<&str>,systems:&BTreeSet<&str>,sources:&SceneGeneratorSources,generator_revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,generator_closure:&[ResolvedPcsRecipeRevision],module_revisions:&BTreeMap<(String,String),ResolvedMaterialModuleRevision>)->Result<MaterialCandidatePlan>{
    let generators=sources.instances.iter().map(|i|i.id.as_str()).collect();
    let source=pcs::parse_candidate_json(raw).map_err(pcs_error)?;
    if source.get("generatorSources").is_some()||source.get(GENERATOR_DESCRIPTORS).is_some(){return Err(invalid("embedded sources allowed only inside module definitions"));}
    let bindings=module_bindings(&source,module_revisions)?;
    let expanded=expand(raw,module_revisions,&generators)?;
    sources.validate(users,&[]).map_err(|e|err("PCS_MATERIAL_SOURCE","/generatorSources",&e))?;
    prepare_expanded_material(expanded,users,systems,&generators,Some(sources),generator_revisions,generator_closure,&bindings)
}
/// A scene owns the immutable bytes needed by its calls. The Library is used
/// only to authorize a new pin; it is not a runtime dependency of saved scenes.
/// No new storage: the bounded snapshot lives in the existing /4 document.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
pub struct SceneMaterialModuleRevision {
    pub entry_id: String,
    pub revision: String,
    pub closure: Closure,
}
impl SceneMaterialModuleRevision {
    pub fn resolve(&self) -> Result<ResolvedMaterialModuleRevision> {
        if !self.entry_id.strip_prefix("le_").is_some_and(library::hex64) {return Err(invalid("invalid module entry identity"));}
        ResolvedMaterialModuleRevision::from_closure(&self.revision,&self.closure)
    }
}
/// Exact snapshot admission: duplicate, absent, extraneous and corrupted pins
/// all fail closed. Never recover a missing revision from mutable Library HEAD.
fn scene_revisions(doc:&Json)->Result<BTreeMap<(String,String),ResolvedMaterialModuleRevision>> {scene_revisions_at(doc,0)}
fn scene_revisions_at(doc:&Json,depth:usize)->Result<BTreeMap<(String,String),ResolvedMaterialModuleRevision>> {
    if depth>=MAX_MODULE_DEPTH{return Err(invalid("nested module depth limit"));}
    let records:Vec<SceneMaterialModuleRevision>=decode(doc.get("moduleRevisions").cloned().ok_or_else(||invalid("exact scene module revisions required"))?)?;
    if records.is_empty()||records.len()>MAX_CALLS{return Err(invalid("module revision count"));}
    let mut resolved=BTreeMap::new();
    for r in records {
        if !r.entry_id.strip_prefix("le_").is_some_and(library::hex64){return Err(invalid("invalid module entry identity"));}
        let source=ResolvedMaterialModuleRevision::from_closure_at(&r.revision,&r.closure,depth)?;
        if resolved.insert((r.entry_id,r.revision),source).is_some(){return Err(invalid("duplicate scene module revision"));}
    }
    Ok(resolved)
}
pub(super) fn expand_scene(doc:&Json,generators:&BTreeSet<&str>)->Result<Option<Json>>{
    Ok(expand_scene_bound(doc,generators)?.map(|(doc,_)|doc))
}
// Merge only the disposable projection. Private sources are not scene authoring
// instances, and cannot be addressed from the parent's authored edges or PCS.
pub(super) fn prepare_expanded_material(mut doc:Json,users:&BTreeSet<&str>,systems:&BTreeSet<&str>,generators:&BTreeSet<&str>,sources:Option<&SceneGeneratorSources>,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&[ResolvedPcsRecipeRevision],bindings:&ModuleBindings)->Result<MaterialCandidatePlan>{
    let embedded=take_embedded_sources(&mut doc)?;
    let snapshots=take_generator_descriptors(&mut doc,&embedded)?;
    for (ep,d) in &snapshots{
        let i=embedded.instances.iter().find(|i|i.id==ep.node_id).ok_or_else(||invalid("embedded Generator missing"))?;
        let actual=generator_public_descriptor(i,revisions,closure,ep.port_id.strip_prefix("parameter:").ok_or_else(||invalid("Generator parameter"))?)?;
        if descriptor_row(d)?!=descriptor_row(&actual)?{return Err(invalid("embedded Generator descriptor differs from authorized revision"));}
    }
    if embedded.instances.is_empty(){return prepare_candidate_bound(&doc.to_string(),users,systems,generators,sources,revisions,closure,bindings);}
    let mut merged=sources.cloned().unwrap_or_default();
    let mut ids=generators.iter().copied().collect::<BTreeSet<_>>();
    for i in &embedded.instances{if !ids.insert(i.id.as_str()){return Err(invalid("private Generator namespace collision"));}}
    merged.instances.extend(embedded.instances.iter().cloned());
    merged.validate(users,&[]).map_err(|e|invalid(&e))?;
    prepare_candidate_bound(&doc.to_string(),users,systems,&ids,Some(&merged),revisions,closure,bindings)
}
pub(super) fn expand_scene_bound(doc:&Json,generators:&BTreeSet<&str>)->Result<Option<(Json,ModuleBindings)>>{
    if doc.get("generatorSources").is_some()||doc.get(GENERATOR_DESCRIPTORS).is_some(){return Err(invalid("embedded sources allowed only inside module definitions"));}
    if doc.get("moduleCalls").is_none()&&doc.get("moduleRevisions").is_none(){return Ok(None);}
    if doc.to_string().len()>BYTE_LIMIT{return Err(invalid("scene module byte limit"));}
    let calls:Vec<MaterialModuleCall>=decode(doc.get("moduleCalls").cloned().ok_or_else(||invalid("module calls required"))?)?;
    if calls.is_empty()||calls.len()>MAX_CALLS{return Err(invalid("scene module call count"));}
    let revisions=scene_revisions(doc)?;
    let mut parent=doc.clone();parent.as_object_mut().ok_or_else(||invalid("parent object required"))?.remove("moduleRevisions");
    let bindings=module_bindings(doc,&revisions)?;
    Ok(Some((expand(&parent.to_string(),&revisions,generators)?,bindings)))
}
/// Only native commands may introduce a new exact Library pin. Every other
/// mutation operates on the scene-owned bytes. No change is committed here.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag="kind",rename_all="camelCase",rename_all_fields="camelCase",deny_unknown_fields)]
pub enum MaterialModuleEdit {
    Insert { call:MaterialModuleCall, edges:Vec<CompositionEdge> },
    SetOverride { call_id:String, parameter_id:String, value:Json },
    ResetOverride { call_id:String, parameter_id:String },
    Remove { call_id:String, disconnect:bool },
    Duplicate { call_id:String, new_id:String },
    Repin { call_id:String, entry_id:String, expected_revision:String, revision:String },
    Expand { call_id:String },
    Extract { call:MaterialModuleCall, selection:Vec<String> },
}
impl MaterialModuleEdit {
    pub fn requested_pin(&self)->Option<(&str,&str)>{match self{
        Self::Insert{call,..}|Self::Extract{call,..}=>Some((&call.entry_id,&call.revision)),
        Self::Repin{entry_id,revision,..}=>Some((entry_id,revision)),_=>None
    }}
}
fn snapshot_for_pin(doc:&mut Json,record:SceneMaterialModuleRevision)->Result<()> {
    record.resolve()?;
    if doc.get("moduleRevisions").is_none(){doc["moduleRevisions"]=json!([]);}
    let rows=rows_mut(doc,"moduleRevisions")?;
    let encoded=serde_json::to_value(record).map_err(|e|invalid(&e.to_string()))?;
    if let Some(old)=rows.iter().find(|r|r["entryId"]==encoded["entryId"]&&r["revision"]==encoded["revision"]){
        if old!=&encoded{return Err(invalid("exact module revision collision"));}
    }else{rows.push(encoded);}
    Ok(())
}
// A retained local-only slot can be the source of another control (Input).
// Such a slot must survive materialization even without its own active source.
fn observed_inputs(doc:&Json)->Result<BTreeSet<(String,String)>>{
    fn reference(r:&pcs::Reference,out:&mut BTreeSet<(String,String)>){
        if let pcs::Reference::Input{node_id,port_id,..}=r{out.insert((node_id.clone(),port_id.clone()));}
    }
    fn visit(s:&pcs::Source,out:&mut BTreeSet<(String,String)>){
        match s{
            pcs::Source::Input{node_id,port_id,..}=>{out.insert((node_id.clone(),port_id.clone()));},
            pcs::Source::Expr{refs,..}=>{for r in refs.values(){reference(r,out);}},
            pcs::Source::Components{items}=>{for s in items.values(){visit(s,out);}},
            _=>{},
        }
    }
    let mut out=BTreeSet::new();
    let mut collect=|control:&Json|->Result<()>{let c:Control=decode(control.clone())?;if let Some(source)=&c.source{visit(source,&mut out);}Ok(())};
    for node in rows(&doc["controls"],"nodes")?{for input in node["inputs"].as_object().ok_or_else(||invalid("control inputs missing"))?.values(){collect(&input["control"])?;}}
    for slot in rows(&doc["controls"],"slots")?{collect(&slot["control"])?;}
    Ok(out)
}
fn needs_parameter_alias(slot:&Json,observed:&BTreeSet<(String,String)>)->bool{
    slot["control"].get("source").is_some()||slot["target"]["nodeId"].as_str().zip(slot["target"]["portId"].as_str()).is_some_and(|(node,port)|observed.contains(&(node.to_owned(),port.to_owned())))
}
// JSON number spelling (0 vs 0.0) is not a descriptor distinction. The UI
// projects JSON numbers as f64 and native PCS validates the same quantities.
fn same_descriptor_value(a:&Option<Json>,b:&Option<Json>)->bool{
    fn same(a:&Json,b:&Json)->bool{match (a,b){
        (Json::Number(a),Json::Number(b))=>a.as_f64()==b.as_f64(),
        (Json::Array(a),Json::Array(b))=>a.len()==b.len()&&a.iter().zip(b).all(|(a,b)|same(a,b)),
        _=>a==b,
    }}
    match (a,b){(Some(a),Some(b))=>same(a,b),(None,None)=>true,_=>false}
}
// Only an existing identity Value operator with exactly the same type,
// quantity, default and bounds may replace a scoped parameter alias. Otherwise the
// Material-only descriptor identity retains the exact parameter constraints.
struct ExpandedParameter {
    private: String,
    port: String,
    slot: Json,
    node: Json,
}
fn expanded_parameters(doc:&Json,call:&MaterialModuleCall,revision:&ResolvedMaterialModuleRevision)->Result<Vec<ExpandedParameter>>{
    expanded_parameters_observed(doc,call,revision,&observed_inputs(doc)?)
}
fn expanded_parameters_observed(doc:&Json,call:&MaterialModuleCall,revision:&ResolvedMaterialModuleRevision,observed:&BTreeSet<(String,String)>)->Result<Vec<ExpandedParameter>>{
    let mut result=Vec::new();
    for slot in rows(&doc["controls"],"slots")?.iter().filter(|s|s["target"]["nodeId"]==call.id&&needs_parameter_alias(s,observed)){
        let port=slot["target"]["portId"].as_str().ok_or_else(||invalid("module control port required"))?;
        let param=port.strip_prefix("parameter:").ok_or_else(||invalid("module parameter port required"))?;
        let descriptor=public_descriptor(revision,param)?;
        let op=["control.number@1","control.length@1","control.angle@1","control.integer@1","control.boolean@1","control.vector2@1","control.vector3@1","control.color@1","control.color4@1","control.mask@1"].into_iter().find(|op|{
            pcs::candidate_control_input_descriptor(op,"value").is_ok_and(|d|d.storage==descriptor.storage&&d.quantity==descriptor.quantity&&same_descriptor_value(&d.default,&descriptor.default)&&same_descriptor_value(&d.min,&descriptor.min)&&same_descriptor_value(&d.max,&descriptor.max))
        });
        let control=slot["control"].clone();
        let private=private_id(&call.id,"parameter",param);
        let node=if let Some(op)=op{
            json!({"id":private,"op":op,"inputs":{"value":{"control":control}}})
        }else{
            let mut declaration=pcs::candidate_parameter_declaration(&private,&descriptor,descriptor.default.clone().ok_or_else(||invalid("module parameter default missing"))?).map_err(pcs_error)?;
            let fields=declaration.as_object_mut().ok_or_else(||invalid("alias declaration required"))?;fields.remove("id");fields.remove("visibility");
            json!({"id":private,"op":MATERIAL_ALIAS_OP,"descriptor":declaration,"inputs":{"value":{"control":control}}})
        };
        result.push(ExpandedParameter{private,port:port.into(),slot:slot.clone(),node});
    }
    Ok(result)
}
fn materialize_parameter_aliases(doc:&mut Json,call:&str,aliases:&[ExpandedParameter])->Result<()> {
    if aliases.is_empty(){return Ok(());}
    for alias in aliases{
        let parameters=rows_mut(&mut doc["controls"],"parameters")?;
        if !parameters.iter().any(|r|r["id"]==alias.private){return Err(invalid("expanded private parameter missing"));}
        parameters.retain(|r|r["id"]!=alias.private);
        let slots=rows_mut(&mut doc["controls"],"slots")?;
        if !slots.contains(&alias.slot){return Err(invalid("expanded alias control missing"));}
        slots.retain(|r|r!=&alias.slot);
        rows_mut(&mut doc["controls"],"nodes")?.push(alias.node.clone());
    }
    // Rewrite only typed reference positions, including expression references
    // and component selections. Never rewrite arbitrary JSON strings/ASTs.
    fn reference(r:&mut Json,call:&str,aliases:&[ExpandedParameter])->Result<()> {
        let source:pcs::Reference=decode(r.clone())?;
        let target=match source{
            pcs::Reference::Param{param_id,component}=>aliases.iter().find(|a|a.private==param_id).map(|a|(a,component)),
            pcs::Reference::Input{node_id,port_id,component} if node_id==call=>aliases.iter().find(|a|a.port==port_id).map(|a|(a,component)),
            _=>None,
        };
        if let Some((a,component))=target{*r=json!({"kind":"edge","nodeId":a.private,"portId":"out"});if let Some(c)=component{r["component"]=json!(c);}}
        Ok(())
    }
    fn source(s:&mut Json,call:&str,aliases:&[ExpandedParameter])->Result<()> {
        match decode::<pcs::Source>(s.clone())?{
            pcs::Source::Param{..}|pcs::Source::Input{..}|pcs::Source::Edge{..}=>reference(s,call,aliases),
            pcs::Source::Expr{..}=>{for r in s["refs"].as_object_mut().ok_or_else(||invalid("expression refs required"))?.values_mut(){reference(r,call,aliases)?;}Ok(())},
            pcs::Source::Components{..}=>{for r in s["items"].as_object_mut().ok_or_else(||invalid("component sources required"))?.values_mut(){source(r,call,aliases)?;}Ok(())},
        }
    }
    for node in rows_mut(&mut doc["controls"],"nodes")?{for input in node["inputs"].as_object_mut().ok_or_else(||invalid("control inputs missing"))?.values_mut(){if let Some(s)=input["control"].get_mut("source"){source(s,call,aliases)?;}}}
    for slot in rows_mut(&mut doc["controls"],"slots")?{if let Some(s)=slot["control"].get_mut("source"){source(s,call,aliases)?;}}
    Ok(())
}
/// Pure authored mutation; the caller must pass the complete native before/after
/// candidate through its ordinary preparation and stale-document transaction.
/// `authorized` can only be obtained by the Host from the Project Library.
pub fn edit_material_module_document(raw:&str,command:MaterialModuleEdit,authorized:Option<SceneMaterialModuleRevision>,generators:&BTreeSet<&str>)->Result<String>{
    edit_material_module_document_inner(raw,command,authorized,generators,None)
}
/// Joint authoring candidate. Neither input is mutated; both results must be
/// committed together by the ordinary scene transaction after native admission.
pub fn edit_material_module_document_with_sources(raw:&str,command:MaterialModuleEdit,authorized:Option<SceneMaterialModuleRevision>,sources:&SceneGeneratorSources)->Result<(String,SceneGeneratorSources)>{
    let generators=sources.instances.iter().map(|i|i.id.as_str()).collect();
    let mut next=sources.clone();
    let doc=edit_material_module_document_inner(raw,command,authorized,&generators,Some(&mut next))?;
    Ok((doc,next))
}
fn edit_material_module_document_inner(raw:&str,command:MaterialModuleEdit,authorized:Option<SceneMaterialModuleRevision>,generators:&BTreeSet<&str>,mut sources:Option<&mut SceneGeneratorSources>)->Result<String>{
    if raw.len()>BYTE_LIMIT{return Err(invalid("scene module byte limit"));}
    let mut doc=pcs::parse_candidate_json(raw).map_err(pcs_error)?;
    if doc["schema"]!=MATERIAL_CANDIDATE_SCHEMA||doc.get("generatorSources").is_some()||doc.get(GENERATOR_DESCRIPTORS).is_some(){return Err(invalid("expected /4 parent"));}
    match (command.requested_pin(),authorized.as_ref()){
        (Some((entry,revision)),Some(r)) if r.entry_id==entry&&r.revision==revision=>{},
        (None,None)=>{},_=>return Err(invalid("authorized exact module pin required")),
    }
    let mut calls:Vec<MaterialModuleCall>=match doc.get("moduleCalls"){Some(v)=>decode(v.clone())?,None=>vec![]};
    match command{
        MaterialModuleEdit::Extract{call,selection}=>return extract_selection(&doc,call,&selection,authorized.ok_or_else(||invalid("authorized pin required"))?,generators,sources),
        MaterialModuleEdit::Insert{call,edges}=>{
            if calls.len()>=MAX_CALLS||!node_id(&call.id)||calls.iter().any(|c|c.id==call.id)||edges.len()>MAX_PORTS*2{return Err(invalid("module insertion bounds"));}
            let endpoint=format!("module/{}",call.id);
            let old=rows_mut(&mut doc,"edges")?;
            for edge in edges{
                if edge.from.node!=endpoint&&edge.to.node!=endpoint{return Err(invalid("insert edge must address the new call"));}
                if old.iter().any(|e|e["to"]["node"].as_str()==Some(edge.to.node.as_str())&&e["to"]["port"].as_str()==Some(edge.to.port.as_str())){return Err(invalid("insert target occupied"));}
                old.push(serde_json::to_value(edge).map_err(|e|invalid(&e.to_string()))?);
            }
            calls.push(call);snapshot_for_pin(&mut doc,authorized.ok_or_else(||invalid("authorized pin required"))?)?;
        },
        MaterialModuleEdit::SetOverride{call_id,parameter_id,value}=>{
            let call=calls.iter_mut().find(|c|c.id==call_id).ok_or_else(||invalid("unknown module call"))?;
            if rows(&doc["controls"],"slots")?.iter().any(|s|s["target"]["nodeId"]==call_id&&s["target"]["portId"]==format!("parameter:{parameter_id}")){return Err(invalid("use PCS to edit a controlled module parameter"));}
            call.overrides.insert(parameter_id,value);
        },
        MaterialModuleEdit::ResetOverride{call_id,parameter_id}=>{
            let call=calls.iter_mut().find(|c|c.id==call_id).ok_or_else(||invalid("unknown module call"))?;
            if rows(&doc["controls"],"slots")?.iter().any(|s|s["target"]["nodeId"]==call_id&&s["target"]["portId"]==format!("parameter:{parameter_id}")){return Err(invalid("use PCS to reset a controlled module parameter"));}
            if call.overrides.remove(&parameter_id).is_none(){return Err(invalid("no local override"));}
        },
        MaterialModuleEdit::Remove{call_id,disconnect}=>{
            let index=calls.iter().position(|c|c.id==call_id).ok_or_else(||invalid("unknown module call"))?;
            let endpoint=format!("module/{call_id}");
            let mut consumers=doc.clone();rows_mut(&mut consumers["controls"],"slots")?.retain(|r|r["target"]["nodeId"]!=call_id);
            visit_control_references(&mut consumers,&mut |r|{if r["nodeId"]==call_id{return Err(invalid("disconnect Uniform module consumers before removal"));}Ok(())})?;
            // Explicit removal only after disconnect, never cascade through consumers.
            if rows(&doc,"edges")?.iter().any(|e|e["from"]["node"]==endpoint||e["to"]["node"]==endpoint)&&!disconnect{return Err(invalid("disconnect module before removal"));}
            rows_mut(&mut doc,"edges")?.retain(|e|e["from"]["node"]!=endpoint&&e["to"]["node"]!=endpoint);
            rows_mut(&mut doc["controls"],"slots")?.retain(|s|s["target"]["nodeId"]!=call_id);
            calls.remove(index);
        },
        MaterialModuleEdit::Duplicate{call_id,new_id}=>{
            if calls.len()>=MAX_CALLS||!node_id(&new_id)||calls.iter().any(|c|c.id==new_id){return Err(invalid("duplicate module ID"));}
            let mut call=calls.iter().find(|c|c.id==call_id).cloned().ok_or_else(||invalid("unknown module call"))?;
            let old=format!("module/{call_id}");let new=format!("module/{new_id}");
            let incoming=rows(&doc,"edges")?.iter().filter(|e|e["to"]["node"]==old).map(|e|{let mut e=e.clone();e["to"]["node"]=json!(new);e}).collect::<Vec<_>>();
            rows_mut(&mut doc,"edges")?.extend(incoming);
            let mut slots=rows(&doc["controls"],"slots")?.iter().filter(|s|s["target"]["nodeId"]==call_id).cloned().collect::<Vec<_>>();
            for slot in &mut slots{
                let mut record=json!({"control":slot["control"]});
                pcs::remap_candidate_control(&mut record,&BTreeMap::from([(call_id.clone(),new_id.clone())]),&BTreeMap::new()).map_err(pcs_error)?;
                slot["target"]["nodeId"]=json!(new_id);slot["control"]=record["control"].clone();
            }
            rows_mut(&mut doc["controls"],"slots")?.extend(slots);
            call.id=new_id;call.name=format!("{} copy",call.name.chars().take(59).collect::<String>());calls.push(call);
        },
        MaterialModuleEdit::Expand{call_id}=>{
            let call=calls.iter().find(|c|c.id==call_id).ok_or_else(||invalid("unknown module call"))?;
            let revisions=scene_revisions(&doc)?;
            module_bindings(&doc,&revisions)?; // exact local mirrors before transformation
            let revision=revisions.get(&(call.entry_id.clone(),call.revision.clone())).ok_or_else(||invalid("exact module revision required"))?;
            if revision.has_embedded_sources()&&sources.is_none(){return Err(invalid("embedded Generator Expand requires scene source materialization"));}
            // Only unobserved inactive slots can collapse to the private declaration.
            // Active or observed inputs become exact typed identities.
            let observed=observed_inputs(&doc)?;
            rows_mut(&mut doc["controls"],"slots")?.retain(|s|s["target"]["nodeId"]!=call_id||needs_parameter_alias(s,&observed));
            let mut before=expand_scene(&doc,generators)?.ok_or_else(||invalid("module graph required"))?;
            let before_aliases=expanded_parameters(&before,call,revision)?;
            materialize_parameter_aliases(&mut before,&call_id,&before_aliases)?;
            let records=doc.as_object_mut().ok_or_else(||invalid("parent object required"))?.remove("moduleRevisions").ok_or_else(||invalid("module revisions required"))?;
            let mut next=expand_calls(&doc.to_string(),&revisions,generators,Some(&call_id))?;
            let next_aliases=expanded_parameters(&next,call,revision)?;
            materialize_parameter_aliases(&mut next,&call_id,&next_aliases)?;
            if next.get("moduleCalls").is_some(){
                let used=rows(&next,"moduleCalls")?.iter().map(|r|Ok((r["entryId"].as_str().ok_or_else(||invalid("module pin"))?,r["revision"].as_str().ok_or_else(||invalid("module pin"))?))).collect::<Result<BTreeSet<_>>>()?;
                let kept=records.as_array().ok_or_else(||invalid("module revisions required"))?.iter().filter(|r|r["entryId"].as_str().zip(r["revision"].as_str()).is_some_and(|pin|used.contains(&pin))).cloned().collect::<Vec<_>>();
                next["moduleRevisions"]=json!(kept);
            }
            // Move only the selected call's disposable sources into the authored
            // scene. All other calls retain their exact pins/private resources.
            let moved=take_embedded_sources(&mut next)?;take_generator_descriptors(&mut next,&moved)?;
            let mut next_generators=generators.iter().copied().collect::<BTreeSet<_>>();
            for i in &moved.instances{if !next_generators.insert(i.id.as_str()){return Err(invalid("materialized Generator identity collision"));}}
            let mut after=expand_scene(&next,&next_generators)?.unwrap_or_else(||next.clone());
            let before_embedded=take_embedded_sources(&mut before)?;take_generator_descriptors(&mut before,&before_embedded)?;
            let after_embedded=take_embedded_sources(&mut after)?;take_generator_descriptors(&mut after,&after_embedded)?;
            let mut before_resources=before_embedded.instances;let mut after_resources=after_embedded.instances;
            after_resources.extend(moved.instances.iter().cloned());
            before_resources.sort_by(|a,b|a.id.cmp(&b.id));after_resources.sort_by(|a,b|a.id.cmp(&b.id));
            if before_resources!=after_resources{return Err(invalid("module expansion resource parity mismatch"));}
            if !moved.instances.is_empty(){
                let target=sources.as_deref_mut().ok_or_else(||invalid("joint Generator source context required"))?;
                if target.instances.len().saturating_add(moved.instances.len())>crate::generator_sources::MAX_INSTANCES{return Err(invalid("materialized Generator source budget"));}
                target.instances.extend(moved.instances.iter().cloned());
            }
            fn canonical(mut graph:Json)->Result<Json>{
                for key in ["nodes","edges"]{rows_mut(&mut graph,key)?.sort_by_cached_key(|r|r.to_string());}
                for key in ["nodes","parameters","slots"]{rows_mut(&mut graph["controls"],key)?.sort_by_cached_key(|r|r.to_string());}
                Ok(graph)
            }
            if canonical(before)?!=canonical(after)?{return Err(invalid("module expansion parity mismatch"));}
            let result=next.to_string();if result.len()>BYTE_LIMIT{return Err(invalid("scene module byte limit"));}return Ok(result);
        },
        MaterialModuleEdit::Repin{call_id,entry_id,expected_revision,revision}=>{
            let call=calls.iter_mut().find(|c|c.id==call_id&&c.entry_id==entry_id&&c.revision==expected_revision).ok_or_else(||invalid("stale module pin"))?;
            let old=scene_revisions(&doc)?;let old=old.get(&(entry_id,expected_revision)).ok_or_else(||invalid("missing old revision"))?;
            let record=authorized.ok_or_else(||invalid("authorized pin required"))?;let next=record.resolve()?;
            // Conservative exact public interface match. Changing descriptor
            // ranges/defaults or port contract requires a new call for now.
            if old.interface()!=next.interface(){return Err(invalid("incompatible module interface"));}
            call.revision=revision;snapshot_for_pin(&mut doc,record)?;
        },
    }
    let object=doc.as_object_mut().ok_or_else(||invalid("parent object required"))?;
    if calls.is_empty(){object.remove("moduleCalls");object.remove("moduleRevisions");}
    else{
        let used=calls.iter().map(|c|(c.entry_id.as_str(),c.revision.as_str())).collect::<BTreeSet<_>>();
        object.get_mut("moduleRevisions").and_then(Json::as_array_mut).ok_or_else(||invalid("module revisions required"))?.retain(|r|r["entryId"].as_str().zip(r["revision"].as_str()).is_some_and(|pin|used.contains(&pin)));
        object.insert("moduleCalls".into(),serde_json::to_value(calls).map_err(|e|invalid(&e.to_string()))?);
    }
    let result=doc.to_string();if result.len()>BYTE_LIMIT{return Err(invalid("scene module byte limit"));}Ok(result)
}
// Authoring Extract is the inverse of expansion, with an explicit identity
// proof. A parameter shared across the cut stays a live parent dependency.
fn canonical_graph(mut graph:Json)->Result<Json>{
    for key in ["nodes","edges"]{rows_mut(&mut graph,key)?.sort_by_cached_key(|r|r.to_string());}
    for key in ["nodes","parameters","slots"]{rows_mut(&mut graph["controls"],key)?.sort_by_cached_key(|r|r.to_string());}
    Ok(graph)
}
// Whole incoming Uniform controls keep the R18 boundary. Mixed sources
// keep their AST/components in the child and expose only exact external refs.
// A Uniform export is an exact authored Edge or Input endpoint, not a
// sampled value. Components belong to each consumer, not the public port.
fn validate_uniform_reference(r:&Json)->Result<()> {
    match decode::<pcs::Reference>(r.clone())?{
        pcs::Reference::Edge{component:None,..}|pcs::Reference::Input{component:None,..}=>Ok(()),
        _=>Err(invalid("Uniform export requires a whole authored Edge or Input reference")),
    }
}
fn visit_reference_source(s:&mut Json,f:&mut impl FnMut(&mut Json)->Result<()>)->Result<()> {
    match decode::<pcs::Source>(s.clone())?{
        pcs::Source::Edge{..}|pcs::Source::Input{..}|pcs::Source::Param{..}=>f(s),
        pcs::Source::Expr{..}=>{for r in s["refs"].as_object_mut().ok_or_else(||invalid("Uniform refs"))?.values_mut(){f(r)?;}Ok(())},
        pcs::Source::Components{..}=>{for r in s["items"].as_object_mut().ok_or_else(||invalid("Uniform items"))?.values_mut(){visit_reference_source(r,f)?;}Ok(())},
    }
}
fn visit_control_references(doc:&mut Json,f:&mut impl FnMut(&mut Json)->Result<()>)->Result<()> {
    for node in rows_mut(&mut doc["controls"],"nodes")?{for input in node["inputs"].as_object_mut().ok_or_else(||invalid("control inputs missing"))?.values_mut(){if let Some(source)=input["control"].get_mut("source"){visit_reference_source(source,f)?;}}}
    for slot in rows_mut(&mut doc["controls"],"slots")?{if let Some(source)=slot["control"].get_mut("source"){visit_reference_source(source,f)?;}}
    Ok(())
}
fn rewrite_export_reference(r:&mut Json,exports:&BTreeMap<(String,String),Json>,expanded:&BTreeSet<String>)->Result<()> {
    if r["kind"]!="edge"{return Ok(());}
    let node=r["nodeId"].as_str().ok_or_else(||invalid("Uniform source node"))?;
    if !expanded.contains(node){return Ok(());}
    let port=r["portId"].as_str().ok_or_else(||invalid("Uniform source port"))?;
    let mut reference=exports.get(&(node.to_owned(),port.to_owned())).cloned().ok_or_else(||invalid("unknown public Uniform output"))?;
    if let Some(component)=r.get("component"){reference["component"]=component.clone();}
    *r=reference;Ok(())
}
fn uniform_port_id(r:&Json)->Result<String>{
    let kind=r["kind"].as_str().ok_or_else(||invalid("Uniform export kind"))?;
    let node=r["nodeId"].as_str().ok_or_else(||invalid("Uniform export node"))?;
    let port=r["portId"].as_str().ok_or_else(||invalid("Uniform export port"))?;
    Ok(private_id("uniformCut","output",&format!("{kind}\0{node}\0{port}")))
}
fn outgoing_uniform_ports(source:&Json,selected:&BTreeSet<&str>)->Result<Vec<MaterialModuleUniformPort>>{
    let mut outside=source.clone();
    rows_mut(&mut outside["controls"],"nodes")?.retain(|r|!r["id"].as_str().is_some_and(|id|selected.contains(id)));
    rows_mut(&mut outside["controls"],"slots")?.retain(|r|!r["target"]["nodeId"].as_str().is_some_and(|id|selected.contains(id)));
    let mut ports=BTreeMap::new();
    visit_control_references(&mut outside,&mut |r|{
        if !r["nodeId"].as_str().is_some_and(|id|selected.contains(id)){return Ok(());}
        let mut reference=r.clone();reference.as_object_mut().ok_or_else(||invalid("Uniform reference object"))?.remove("component");
        validate_uniform_reference(&reference)?;
        cut_reference_descriptor(source,&reference)?;
        let id=uniform_port_id(&reference)?;ports.insert(id.clone(),MaterialModuleUniformPort{id,reference});Ok(())
    })?;Ok(ports.into_values().collect())
}
pub(super) fn scene_uniform_exports(doc:&Json)->Result<(BTreeMap<(String,String),Json>,BTreeSet<String>)>{
    let mut exports=BTreeMap::new();let mut expanded=BTreeSet::new();
    if doc.get("moduleCalls").is_none(){return Ok((exports,expanded));}
    let revisions=scene_revisions(doc)?;
    for row in rows(doc,"moduleCalls")?{let call:MaterialModuleCall=decode(row.clone())?;expanded.insert(call.id.clone());
        let rev=revisions.get(&(call.entry_id,call.revision)).ok_or_else(||invalid("exact module revision required"))?;
        for port in &rev.payload.uniform_outputs{let mut reference=port.reference.clone();let node=reference["nodeId"].as_str().ok_or_else(||invalid("Uniform output node"))?;let generator=rev.payload.graph.pointer("/generatorSources/instances").and_then(Json::as_array).is_some_and(|a|a.iter().any(|i|i["id"]==node));reference["nodeId"]=json!(if generator{private_generator_id(&call.id,node)}else{private_id(&call.id,"node",node)});exports.insert((call.id.clone(),port.id.clone()),reference);}
    }Ok((exports,expanded))
}
struct UniformCut { node:String, port:String, path:Vec<String>, id:String, declaration:Json, source:Json, parent_params:BTreeSet<String> }
fn generator_cut_descriptor(source:&Json,node:&str,port:&str)->Result<Option<Descriptor>>{
    let Some(row)=source.get(GENERATOR_DESCRIPTORS).and_then(Json::as_array).and_then(|a|a.iter().find(|r|r["nodeId"]==node&&r["portId"]==port)) else{return Ok(None);};
    let mut g=Graph::default();pcs::insert_candidate_parameter(&mut g,row["descriptor"].clone(),true).map_err(pcs_error)?;
    let p=g.parameters.remove("descriptor").ok_or_else(||invalid("Generator descriptor missing"))?;let mut d=p.descriptor;d.default=Some(p.value);Ok(Some(d))
}
fn cut_reference_descriptor(source:&Json,r:&Json)->Result<Descriptor>{
    let node=r["nodeId"].as_str().ok_or_else(||invalid("Uniform cut node reference"))?;
    let port=r["portId"].as_str().ok_or_else(||invalid("Uniform cut port reference"))?;
    let d=if let Some(row)=rows(&source["controls"],"nodes")?.iter().find(|r|r["id"]==node){
        if r["kind"]=="edge"{
            if port!="out"{return Err(invalid("Uniform cut output port"));}
            if row["op"]==MATERIAL_ALIAS_OP{alias_descriptor(row)?}else{pcs::candidate_control_output_descriptor(row["op"].as_str().ok_or_else(||invalid("Uniform cut control operation"))?).map_err(pcs_error)?}
        }else{material_control_descriptor(row,port)?}
    }else if r["kind"]=="edge"&&source.get("moduleCalls").and_then(Json::as_array).is_some_and(|calls|calls.iter().any(|c|c["id"]==node)){
        let call:MaterialModuleCall=decode(rows(source,"moduleCalls")?.iter().find(|c|c["id"]==node).cloned().ok_or_else(||invalid("module output call"))?)?;
        let revisions=scene_revisions(source)?;
        let row=revisions.get(&(call.entry_id,call.revision)).ok_or_else(||invalid("exact module output revision"))?.interface.uniform_outputs.iter().find(|p|p["id"]==port).ok_or_else(||invalid("unknown public Uniform output"))?;
        let mut graph=Graph::default();pcs::insert_candidate_parameter(&mut graph,row.clone(),false).map_err(pcs_error)?;
        let p=graph.parameters.remove(port).ok_or_else(||invalid("Uniform output descriptor"))?;let mut d=p.descriptor;d.default=Some(p.value);d
    }else if r["kind"]=="input"{
        if !rows(&source["controls"],"slots")?.iter().any(|slot|slot["target"]["nodeId"]==node&&slot["target"]["portId"]==port){return Err(invalid("Uniform cut external Input requires an authored slot"));}
        if let Some(param)=port.strip_prefix("parameter:"){if let Some(d)=generator_cut_descriptor(source,node,port)?{d}else{call_parameter_descriptor(source,node,param)?}}
        else{
            let row=rows(source,"nodes")?.iter().find(|r|r["id"]==node).ok_or_else(||invalid("Uniform cut external input descriptor missing"))?;
            let n:super::super::CompositionNode=decode(row.clone())?;
            if let Some(d)=structured_descriptor(&n.operation,port){d}else{let (d,_)=descriptor(&n.operation,port,"/controls/slots")?;d}
        }
    }else{return Err(invalid("Uniform cut external output descriptor missing"));};
    pcs::candidate_reference_component_descriptor(&d,r["component"].as_str()).map_err(pcs_error)
}
fn uniform_cuts(source:&Json,selected:&BTreeSet<&str>)->Result<Vec<UniformCut>>{
    let (nodes,params)=identity_maps(source)?;
    let mut occupied=nodes.keys().chain(params.keys()).cloned().collect::<BTreeSet<_>>();
    if let Some(calls)=source.get("moduleCalls"){for row in calls.as_array().ok_or_else(||invalid("module calls required"))?{occupied.insert(id(row)?.to_owned());}}
    let mut cuts=Vec::new();
    let mut consider=|node:&str,port:&str,control:&Json,descriptor: &dyn Fn()->Result<Descriptor>|->Result<()>{
        let (parent_params,references)=pcs::remap_candidate_control(&mut json!({"control":control}),&BTreeMap::new(),&params).map_err(pcs_error)?;
        let mut inside=false;let mut outside=false;
        for r in &references{
            // Port IDs may themselves contain ':' (public parameter ports).
            let (n,_)=r.strip_prefix("node:").and_then(|r|r.split_once(':')).ok_or_else(||invalid("unsupported Uniform cut reference"))?;
            if selected.contains(n){inside=true;}else{outside=true;}
        }
        if !outside{return Ok(());}
        if parent_params.iter().any(|p|!params.contains_key(p)){return Err(invalid("Uniform cut parameter missing"));}
        let mut add=|path:Vec<String>,d:Descriptor,value:Json,reference:Json,parent_params:BTreeSet<String>|->Result<()> {
            let suffix=if path.is_empty(){String::new()}else{format!("\0{}",path.join("\0"))};
            let key=private_id("uniformCut","input",&format!("{node}\0{port}{suffix}"));
            if !occupied.insert(key.clone()){return Err(invalid("Uniform cut identity collision"));}
            let mut declaration=pcs::candidate_parameter_declaration(&key,&d,value).map_err(pcs_error)?;declaration["visibility"]=json!("public");
            cuts.push(UniformCut{node:node.into(),port:port.into(),path,id:key,declaration,source:reference,parent_params});Ok(())
        };
        if !inside {
            let d=descriptor()?;let c:Control=decode(control.clone())?;
            let value=match c.local{Local::Literal{value}=>value,Local::Default{}=>d.default.clone().ok_or_else(||invalid("Uniform cut default missing"))?};
            return add(Vec::new(),d,value,control["source"].clone(),parent_params);
        }
        fn leaves(r:&Json,path:&mut Vec<String>,selected:&BTreeSet<&str>,out:&mut Vec<(Vec<String>,Json)>)->Result<()> {
            match r["kind"].as_str(){
                Some("edge"|"input")=>{let node=r["nodeId"].as_str().ok_or_else(||invalid("Uniform cut reference node"))?;if !selected.contains(node){out.push((path.clone(),r.clone()));}},
                Some("param")=>{},
                Some("expr"|"components")=>{let key=if r["kind"]=="expr"{"refs"}else{"items"};path.push(key.into());for (id,child) in r[key].as_object().ok_or_else(||invalid("Uniform cut reference table"))?{path.push(id.clone());leaves(child,path,selected,out)?;path.pop();}path.pop();},
                _=>return Err(invalid("Uniform cut source grammar")),
            }Ok(())
        }
        let mut external=Vec::new();leaves(&control["source"],&mut Vec::new(),selected,&mut external)?;
        for (path,r) in external{let d=cut_reference_descriptor(source,&r)?;let value=d.default.clone().ok_or_else(||invalid("Uniform cut external reference default missing"))?;add(path,d,value,r,BTreeSet::new())?;}
        Ok(())
    };
    for row in rows(&source["controls"],"nodes")?{
        let node=id(row)?;if !selected.contains(node){continue;}
        for (port,input) in row["inputs"].as_object().ok_or_else(||invalid("control inputs missing"))?{
            consider(node,port,&input["control"],&||material_control_descriptor(row,port))?;
        }
    }
    for slot in rows(&source["controls"],"slots")?{
        let node=slot["target"]["nodeId"].as_str().ok_or_else(||invalid("control target missing"))?;if !selected.contains(node){continue;}
        let port=slot["target"]["portId"].as_str().ok_or_else(||invalid("control port missing"))?;
        consider(node,port,&slot["control"],&||{
            if let Some(param)=port.strip_prefix("parameter:"){if let Some(d)=generator_cut_descriptor(source,node,port)?{return Ok(d);}return call_parameter_descriptor(source,node,param);}
            let row=rows(source,"nodes")?.iter().find(|r|r["id"]==node).ok_or_else(||invalid("Uniform cut operator missing"))?;
            let n:super::super::CompositionNode=decode(row.clone())?;
            if let Some(d)=structured_descriptor(&n.operation,port){return Ok(d);}
            let (d,_)=descriptor(&n.operation,port,"/controls/slots")?;Ok(d)
        })?;
    }
    drop(consider);
    cuts.sort_by(|a,b|(&a.node,&a.port,&a.path).cmp(&(&b.node,&b.port,&b.path)));
    Ok(cuts)
}
impl UniformCut {
    fn parameter_id(&self)->&str{&self.id}
    fn child_source(&self)->Json{json!({"kind":"param","paramId":self.parameter_id()})}
    fn parent_slot(&self,call:&str)->Json{json!({"target":{"nodeId":call,"portId":format!("parameter:{}",self.parameter_id())},"control":{"local":{"kind":"default"},"source":self.source}})}
    fn rewrite(&self,uniform:&mut [Json],slots:&mut [Json])->Result<()> {
        let control=if let Some(row)=uniform.iter_mut().find(|r|r["id"]==self.node){&mut row["inputs"][self.port.as_str()]["control"]}
            else{&mut slots.iter_mut().find(|s|s["target"]["nodeId"]==self.node&&s["target"]["portId"]==self.port).ok_or_else(||invalid("Uniform cut target missing"))?["control"]};
        let mut target=control.get_mut("source").ok_or_else(||invalid("Uniform cut source missing"))?;
        for key in &self.path{target=target.get_mut(key.as_str()).ok_or_else(||invalid("Uniform cut reference path"))?;}
        if *target!=self.source{return Err(invalid("Uniform cut source differs"));}
        *target=self.child_source();Ok(())
    }
    // Undo precisely one generated alias at a typed source/reference position
    // in the disposable inverse-ID proof. Never rewrite an AST or compare sampled values.
    fn normalize(&self,after:&mut Json,call:&str,bindings:&ModuleBindings,exports:&BTreeMap<(String,String),Json>,expanded:&BTreeSet<String>)->Result<()> {
        let param=self.parameter_id();let fresh=private_id(call,"parameter",param);
        let ep=pcs::Endpoint::new(call,&format!("parameter:{param}"));
        if !bindings.get(&ep).is_some_and(|(target,_)|target==&fresh){return Err(invalid("Uniform cut binding missing"));}
        let mut expected=self.declaration.clone();expected["id"]=json!(fresh);expected["visibility"]=json!("internal");
        let parameters=rows_mut(&mut after["controls"],"parameters")?;
        if !parameters.contains(&expected){return Err(invalid("Uniform cut descriptor differs"));}parameters.retain(|p|p!=&expected);
        let mut slot=self.parent_slot(call);visit_reference_source(&mut slot["control"]["source"],&mut |r|rewrite_export_reference(r,exports,expanded))?;let slots=rows_mut(&mut after["controls"],"slots")?;
        if !slots.contains(&slot){return Err(invalid("Uniform cut parent source differs"));}slots.retain(|r|r!=&slot);
        let alias=json!({"kind":"param","paramId":fresh});let mut count=0;
        fn restore_source(r:&mut Json,alias:&Json,source:&Json,count:&mut usize){
            if &*r==alias{*r=source.clone();*count+=1;return;}
            let key=match r["kind"].as_str(){Some("expr")=>"refs",Some("components")=>"items",_=>return};
            if let Some(children)=r.get_mut(key).and_then(Json::as_object_mut){for child in children.values_mut(){restore_source(child,alias,source,count);}}
        }
        let mut restore=|control:&mut Json|{if let Some(r)=control.get_mut("source"){restore_source(r,&alias,&slot["control"]["source"],&mut count);}};
        for row in rows_mut(&mut after["controls"],"nodes")?{for input in row["inputs"].as_object_mut().ok_or_else(||invalid("control inputs missing"))?.values_mut(){restore(&mut input["control"]);}}
        for row in rows_mut(&mut after["controls"],"slots")?{restore(&mut row["control"]);}
        if count!=1{return Err(invalid("Uniform cut alias cardinality"));}Ok(())
    }
}
fn extract_selection(source:&Json,call:MaterialModuleCall,selection:&[String],record:SceneMaterialModuleRevision,generators:&BTreeSet<&str>,sources:Option<&mut SceneGeneratorSources>)->Result<String>{
    if !call.overrides.is_empty(){return Err(invalid("extract requires original defaults"));}
    let snapshots=record.closure.payload.pointer("/graph/generatorControlDescriptors").and_then(Json::as_array).cloned().unwrap_or_default();
    let closure=selection_closure_with_descriptors(&source.to_string(),selection,true,sources.as_deref(),&snapshots)?;
    if closure.payload!=record.closure.payload{return Err(invalid("extract revision differs from exact selection"));}
    let revision=record.resolve()?;
    let authored:MaterialModulePayload=decode(record.closure.payload.clone())?;
    let child=&revision.payload.graph;
    let (selected_nodes,selected_params)=identity_maps(child)?;
    let selected=selection.iter().map(String::as_str).collect::<BTreeSet<_>>();
    let direct=match authored.graph.get("generatorSources"){Some(v)=>decode::<SceneGeneratorSources>(v.clone())?.instances,None=>vec![]};
    let direct_ids=direct.iter().map(|i|i.id.as_str()).collect::<BTreeSet<_>>();
    let child_resources=match child.get("generatorSources"){Some(v)=>decode::<SceneGeneratorSources>(v.clone())?.instances,None=>vec![]};
    if !child_resources.is_empty()&&sources.is_none(){return Err(invalid("joint Generator source context required"));}
    let remaining_generators=generators.iter().copied().filter(|id|!direct_ids.contains(id)).collect::<BTreeSet<_>>();
    let mut boundary_source=source.clone();if !snapshots.is_empty(){boundary_source[GENERATOR_DESCRIPTORS]=json!(snapshots);}
    let cuts=uniform_cuts(&boundary_source,&selected)?;
    let cut_ids=cuts.iter().map(UniformCut::parameter_id).collect::<BTreeSet<_>>();
    let selected_parameters=rows(&authored.graph["controls"],"parameters")?.iter().map(|p|Ok(id(p)?.to_owned())).collect::<Result<BTreeSet<_>>>()?;
    // A crossing parameter stays authoritative in the parent. Its exact
    // descriptor is exposed by the child and bound through the existing PCS
    // module parameter slot. No new parameter storage or baked value.
    let shared=rows(&child["controls"],"parameters")?.iter().filter(|r|r["visibility"]=="public"&&!r["id"].as_str().is_some_and(|id|cut_ids.contains(id))).map(|r|Ok(id(r)?.to_owned())).collect::<Result<BTreeSet<_>>>()?;
    let shared_slots=shared.iter().map(|p|json!({"target":{"nodeId":call.id,"portId":format!("parameter:{p}")},"control":{"local":{"kind":"default"},"source":{"kind":"param","paramId":p}}})).collect::<Vec<_>>();
    let mut next=source.clone();
    rows_mut(&mut next,"nodes")?.retain(|r|!r["id"].as_str().is_some_and(|id|selected.contains(id)));
    rows_mut(&mut next["controls"],"nodes")?.retain(|r|!r["id"].as_str().is_some_and(|id|selected.contains(id)));
    rows_mut(&mut next["controls"],"slots")?.retain(|r|!r["target"]["nodeId"].as_str().is_some_and(|id|selected.contains(id)));
    rows_mut(&mut next["controls"],"parameters")?.retain(|r|!r["id"].as_str().is_some_and(|id|selected_parameters.contains(id)&&!shared.contains(id)));
    let outgoing=outgoing_uniform_ports(&boundary_source,&selected)?;
    visit_control_references(&mut next,&mut |r|{
        if !r["nodeId"].as_str().is_some_and(|id|selected.contains(id)){return Ok(());}
        let key=uniform_port_id(r)?;
        if !outgoing.iter().any(|p|p.id==key){return Err(invalid("missing extracted Uniform output"));}
        let component=r.get("component").cloned();*r=json!({"kind":"edge","nodeId":call.id,"portId":key});if let Some(c)=component{r["component"]=c;}Ok(())
    })?;
    rows_mut(&mut next["controls"],"slots")?.extend(shared_slots.clone());
    rows_mut(&mut next["controls"],"slots")?.extend(cuts.iter().map(|c|c.parent_slot(&call.id)));
    let inside=|ep:&super::super::Endpoint|ep.node.strip_prefix("operator/").or_else(||ep.node.strip_prefix("module/")).is_some_and(|id|selected.contains(id))||ep.node.strip_prefix("generator/").is_some_and(|id|direct_ids.contains(id));
    let endpoint=format!("module/{}",call.id);
    let mut edges=Vec::new();
    for row in rows(source,"edges")?{
        let mut edge:CompositionEdge=decode(row.clone())?;
        let from=inside(&edge.from);let to=inside(&edge.to);
        if from&&to{continue;}
        if from{let port=authored.outputs.iter().find(|p|p.endpoint==edge.from).ok_or_else(||invalid("missing extract output"))?;edge.from=super::super::Endpoint::new(&endpoint,&port.id);}
        if to{let port=authored.inputs.iter().find(|p|p.endpoint==edge.to).ok_or_else(||invalid("missing extract input"))?;edge.to=super::super::Endpoint::new(&endpoint,&port.id);}
        edges.push(serde_json::to_value(edge).map_err(|e|invalid(&e.to_string()))?);
    }
    next["edges"]=json!(edges);
    if next.get("moduleCalls").is_none(){next["moduleCalls"]=json!([]);}
    rows_mut(&mut next,"moduleCalls")?.retain(|r|!r["id"].as_str().is_some_and(|id|selected.contains(id)));
    if next.get("moduleRevisions").is_some(){
        let pins=rows(&next,"moduleCalls")?.iter().map(|r|Ok((r["entryId"].as_str().ok_or_else(||invalid("module pin"))?.to_owned(),r["revision"].as_str().ok_or_else(||invalid("module pin"))?.to_owned()))).collect::<Result<BTreeSet<_>>>()?;
        rows_mut(&mut next,"moduleRevisions")?.retain(|r|r["entryId"].as_str().zip(r["revision"].as_str()).is_some_and(|(e,k)|pins.contains(&(e.to_owned(),k.to_owned()))));
    }
    rows_mut(&mut next,"moduleCalls")?.push(serde_json::to_value(&call).map_err(|e|invalid(&e.to_string()))?);
    snapshot_for_pin(&mut next,record)?;
    // Resolve the remaining graph first. Incoming whole-control cuts and
    // explicitly exposed shared parameters retain their exact parent source.
    let mut before_source=source.clone();
    let mut aliases=Vec::new();
    if let Some(calls)=source.get("moduleCalls").and_then(Json::as_array){
        let revisions=scene_revisions(source)?;
        module_bindings(source,&revisions)?;
        for row in calls.iter().filter(|r|r["id"].as_str().is_some_and(|id|selected.contains(id))){
            let inner:MaterialModuleCall=decode(row.clone())?;
            let rev=revisions.get(&(inner.entry_id.clone(),inner.revision.clone())).ok_or_else(||invalid("exact selected module revision required"))?;
            expanded_parameters(source,&inner,rev)?;
            aliases.push((inner,rev.clone()));
        }
        let observed=observed_inputs(&before_source)?;
        rows_mut(&mut before_source["controls"],"slots")?.retain(|s|!aliases.iter().any(|(call,_)|s["target"]["nodeId"]==call.id)||needs_parameter_alias(s,&observed));
    }
    let mut before=expand_scene(&before_source,generators)?.unwrap_or(before_source);
    for (inner,rev) in aliases{let values=expanded_parameters(&before,&inner,&rev)?;materialize_parameter_aliases(&mut before,&inner.id,&values)?;}
    let (mut after,bindings)=expand_scene_bound(&next,&remaining_generators)?.ok_or_else(||invalid("extract call required"))?;
    let (mut nodes,mut params)=identity_maps(&after)?;
    let (exports,expanded)=scene_uniform_exports(source)?;
    for cut in &cuts{cut.normalize(&mut after,&call.id,&bindings,&exports,&expanded)?;}
    // Prove the only extra dependency is an exact parameter alias. The source
    // row and child row must match except visibility; the private alias slot
    // must be the generated default + parent Param reference. All other
    // authored controls are compared after reversing the namespace.
    for p in &shared {
        let parent=rows(&source["controls"],"parameters")?.iter().find(|r|r["id"].as_str()==Some(p.as_str())).ok_or_else(||invalid("shared parent parameter missing"))?;
        let mut expected=parent.clone();expected["visibility"]=json!("public");
        if !rows(&child["controls"],"parameters")?.contains(&expected){return Err(invalid("shared parameter descriptor differs"));}
        let ep=pcs::Endpoint::new(&call.id,&format!("parameter:{p}"));
        let fresh=private_id(&call.id,"parameter",p);
        if !bindings.get(&ep).is_some_and(|(target,_)|target==&fresh){return Err(invalid("shared parameter alias missing"));}
        let mut private=parent.clone();private["visibility"]=json!("internal");private["id"]=json!(fresh);
        let parameters=rows_mut(&mut after["controls"],"parameters")?;
        if !parameters.contains(&private){return Err(invalid("shared private parameter differs"));}
        parameters.retain(|r|r!=&private);
    }
    let slots=rows_mut(&mut after["controls"],"slots")?;
    for slot in &shared_slots {if !slots.contains(slot){return Err(invalid("shared alias control differs"));}}
    slots.retain(|r|!shared_slots.contains(r));
    for (old,_) in &selected_nodes{let fresh=private_id(&call.id,"node",old);if nodes.insert(fresh,old.clone()).is_none(){return Err(invalid("extract node parity"));}}
    for (old,_) in &selected_params{let fresh=private_id(&call.id,"parameter",old);if params.insert(fresh,old.clone()).is_none(){return Err(invalid("extract parameter parity"));}}
    for g in generators{nodes.insert((*g).into(),(*g).into());}
    // Undo only the enclosing call namespace. A nested source retains its
    // original inner private ID; a captured scene source restores its old ID.
    let before_embedded=take_embedded_sources(&mut before)?;take_generator_descriptors(&mut before,&before_embedded)?;
    let after_embedded=take_embedded_sources(&mut after)?;take_generator_descriptors(&mut after,&after_embedded)?;
    let mut before_resources=before_embedded.instances;before_resources.extend(direct.iter().cloned());
    let mut after_resources=after_embedded.instances;
    for r in &after_resources{nodes.insert(r.id.clone(),r.id.clone());}
    for i in &child_resources{let fresh=private_generator_id(&call.id,&i.id);if nodes.insert(fresh,i.id.clone()).is_none(){return Err(invalid("extract Generator parity"));}}
    for r in &mut after_resources{r.id=mapped(&nodes,&r.id)?;}
    before_resources.sort_by(|a,b|a.id.cmp(&b.id));after_resources.sort_by(|a,b|a.id.cmp(&b.id));
    if before_resources!=after_resources{return Err(invalid("extract resource parity mismatch"));}
    if let Some(calls)=source.get("moduleCalls").and_then(Json::as_array){for call in calls{let key=id(call)?;nodes.insert(key.into(),key.into());}}
    remap_controls(&mut after,&nodes,&params)?;
    for row in rows_mut(&mut after,"nodes")?{row["id"]=json!(mapped(&nodes,id(row)?)?);}
    for row in rows_mut(&mut after["controls"],"nodes")?{row["id"]=json!(mapped(&nodes,id(row)?)?);}
    for row in rows_mut(&mut after["controls"],"parameters")?{row["id"]=json!(mapped(&params,id(row)?)?);}
    for slot in rows_mut(&mut after["controls"],"slots")?{let target=slot["target"]["nodeId"].as_str().ok_or_else(||invalid("control target missing"))?;slot["target"]["nodeId"]=json!(mapped(&nodes,target)?);}
    for row in rows_mut(&mut after,"edges")?{let mut edge:CompositionEdge=decode(row.clone())?;if edge.from.node.starts_with("operator/"){edge.from=remap_endpoint(&edge.from,&nodes)?;}else if let Some(id)=edge.from.node.strip_prefix("generator/"){edge.from=super::super::Endpoint::new(&format!("generator/{}",mapped(&nodes,id)?),&edge.from.port);}if edge.to.node.starts_with("operator/"){edge.to=remap_endpoint(&edge.to,&nodes)?;}*row=serde_json::to_value(edge).map_err(|e|invalid(&e.to_string()))?;}
    if canonical_graph(before)?!=canonical_graph(after)?{return Err(invalid("extract authored parity mismatch"));}
    let result=next.to_string();if result.len()>BYTE_LIMIT{return Err(invalid("scene module byte limit"));}
    if !direct.is_empty(){let target=sources.ok_or_else(||invalid("joint Generator source context required"))?;target.instances.retain(|i|!direct_ids.contains(i.id.as_str()));}
    Ok(result)
}
/// Save a selected subgraph as a reusable definition. Only
/// selected operators/controls are captured; referenced parameters are copied
/// independently. Incoming/outgoing spatial boundaries become declared ports.
/// This is Save Selection, not Extract: the original scene is unchanged.
pub fn material_module_from_selection(raw:&str,selection:&[String])->Result<Closure>{
    selection_closure(raw,selection,false,None)
}
/// Extract retains shared scene parameter authority in the parent and exposes
/// exact aliases on the module. Save Selection still makes an independent copy.
pub fn material_module_from_extract_selection(raw:&str,selection:&[String])->Result<Closure>{
    selection_closure(raw,selection,true,None)
}
pub fn material_module_from_extract_selection_with_sources(raw:&str,selection:&[String],sources:&SceneGeneratorSources)->Result<Closure>{
    selection_closure(raw,selection,true,Some(sources))
}
/// Capture selected Generators together with operators. The source
/// context is supplied separately by the authoritative main-scene snapshot.
pub fn material_module_from_selection_with_sources(raw:&str,selection:&[String],sources:&SceneGeneratorSources)->Result<Closure>{
    selection_closure(raw,selection,false,Some(sources))
}
pub fn material_module_from_selection_with_generator_controls(raw:&str,selection:&[String],extract:bool,sources:&SceneGeneratorSources,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>)->Result<Closure>{
    let doc=pcs::parse_candidate_json(raw).map_err(pcs_error)?;
    let snapshots=snapshot_for_sources(&doc,sources,revisions,selection)?;
    selection_closure_with_descriptors(raw,selection,extract,Some(sources),&snapshots)
}
fn selection_closure(raw:&str,selection:&[String],extract:bool,sources:Option<&SceneGeneratorSources>)->Result<Closure>{selection_closure_with_descriptors(raw,selection,extract,sources,&[])}
fn selection_closure_with_descriptors(raw:&str,selection:&[String],extract:bool,sources:Option<&SceneGeneratorSources>,snapshots:&[Json])->Result<Closure>{
    if raw.len()>BYTE_LIMIT||selection.is_empty()||selection.len()>1024{return Err(invalid("module selection bounds"));}
    let mut source=pcs::parse_candidate_json(raw).map_err(pcs_error)?;
    if source["schema"]!=MATERIAL_CANDIDATE_SCHEMA||source.get("generatorSources").is_some()||source.get(GENERATOR_DESCRIPTORS).is_some(){return Err(invalid("expected /4 source"));}
    if !snapshots.is_empty(){source[GENERATOR_DESCRIPTORS]=json!(snapshots);}
    if sources.is_some_and(|s|s.schema!=crate::generator_sources::SCHEMA||s.instances.len()>crate::generator_sources::MAX_INSTANCES||s.connections.len()>crate::generator_sources::MAX_CONNECTIONS){return Err(invalid("Generator source context budget"));}
    let selected=selection.iter().map(String::as_str).collect::<BTreeSet<_>>();
    if selected.len()!=selection.len()||selected.iter().any(|id|!node_id(id)){return Err(invalid("invalid selection identity"));}
    let spatial=rows(&source,"nodes")?.iter().filter(|n|n["id"].as_str().is_some_and(|id|selected.contains(id))).cloned().collect::<Vec<_>>();
    let mut uniform=rows(&source["controls"],"nodes")?.iter().filter(|n|n["id"].as_str().is_some_and(|id|selected.contains(id))).cloned().collect::<Vec<_>>();
    let calls=source.get("moduleCalls").and_then(Json::as_array).into_iter().flatten().filter(|n|n["id"].as_str().is_some_and(|id|selected.contains(id))).cloned().collect::<Vec<_>>();
    let instances=sources.into_iter().flat_map(|s|s.instances.iter()).filter(|i|selected.contains(i.id.as_str())).cloned().collect::<Vec<_>>();
    if spatial.is_empty()&&calls.is_empty()&&uniform.is_empty()||spatial.len()+uniform.len()+calls.len()+instances.len()!=selected.len(){return Err(invalid("select existing spatial operators, module calls, Generators and their PCS nodes only"));}
    let embedded_ids=instances.iter().map(|i|i.id.clone()).collect::<BTreeSet<_>>();
    let mut slots=rows(&source["controls"],"slots")?.iter().filter(|s|s["target"]["nodeId"].as_str().is_some_and(|id|selected.contains(id))).cloned().collect::<Vec<_>>();
    let cuts=if extract{uniform_cuts(&source,&selected)?}else{Vec::new()};
    let mut uniform_outputs=outgoing_uniform_ports(&source,&selected)?;
    for cut in &cuts{cut.rewrite(&mut uniform,&mut slots)?;}
    let ids=selected.iter().map(|id|((*id).into(),(*id).into())).collect::<BTreeMap<String,String>>();
    let mut params=rows(&source["controls"],"parameters")?.iter().map(|p|Ok((id(p)?.to_owned(),id(p)?.to_owned()))).collect::<Result<BTreeMap<_,_>>>()?;
    for cut in &cuts{let id=cut.parameter_id().to_owned();params.insert(id.clone(),id);}
    let mut used=BTreeSet::new();
    let mut references=|v:&Json|->Result<()> {let mut r=v.clone();let (u,retained)=pcs::remap_candidate_control(&mut r,&ids,&params).map_err(pcs_error)?;if !retained.is_empty(){return Err(invalid("selection has external PCS dependency"));}used.extend(u);Ok(())};
    for node in &uniform{for input in node["inputs"].as_object().ok_or_else(||invalid("control inputs missing"))?.values(){references(input)?;}}
    for slot in &slots{references(&json!({"control":slot["control"]}))?;}drop(references);
    let mut parameters=rows(&source["controls"],"parameters")?.iter().filter(|p|p["id"].as_str().is_some_and(|id|used.contains(id))).cloned().collect::<Vec<_>>();
    parameters.extend(cuts.iter().map(|c|c.declaration.clone()));
    if parameters.len()!=used.len(){return Err(invalid("selection parameter missing"));}
    if extract {
        if rows(&source["controls"],"parameters")?.iter().any(|r|r["visibility"]!="internal"){return Err(invalid("scene parameters must remain internal"));}
        let mut outside=cuts.iter().flat_map(|c|c.parent_params.iter().cloned()).collect::<BTreeSet<_>>();
        let mut collect=|record:&Json|->Result<()> {
            let (used,refs)=pcs::remap_candidate_control(&mut record.clone(),&BTreeMap::new(),&params).map_err(pcs_error)?;
            let _=refs; // outgoing references are exported through the exact Uniform interface
            outside.extend(used);Ok(())
        };
        for node in rows(&source["controls"],"nodes")?.iter().filter(|r|!r["id"].as_str().is_some_and(|id|selected.contains(id))){
            for input in node["inputs"].as_object().ok_or_else(||invalid("control inputs missing"))?.values(){collect(input)?;}
        }
        for slot in rows(&source["controls"],"slots")?.iter().filter(|r|!r["target"]["nodeId"].as_str().is_some_and(|id|selected.contains(id))){collect(&json!({"control":slot["control"]}))?;}
        drop(collect);
        for parameter in &mut parameters {
            if outside.contains(id(parameter)?) {parameter["visibility"]=json!("public");}
        }
    }
    let inside=|ep:&Json|ep["node"].as_str().is_some_and(|n|n.strip_prefix("generator/").is_some_and(|id|embedded_ids.contains(id))||n.strip_prefix("operator/").or_else(||n.strip_prefix("module/")).is_some_and(|id|selected.contains(id)));
    let all_edges=rows(&source,"edges")?;
    if extract&&(!embedded_ids.is_empty()){
        if sources.is_some_and(|s|s.connections.iter().any(|c|embedded_ids.contains(&c.instance_id)))||all_edges.iter().any(|e|e["from"]["node"].as_str().and_then(|n|n.strip_prefix("generator/")).is_some_and(|id|embedded_ids.contains(id))&&!inside(&e["to"])){return Err(invalid("selected Generator has consumers outside the module"));}
    }
    if slots.iter().any(|s|s["target"]["nodeId"].as_str().is_some_and(|id|embedded_ids.contains(id))&&!snapshots.iter().any(|r|r["nodeId"]==s["target"]["nodeId"]&&r["portId"]==s["target"]["portId"])){return Err(invalid("exact embedded Generator control descriptor required"));}
    let edges=all_edges.iter().filter(|e|inside(&e["from"])&&inside(&e["to"])).cloned().collect::<Vec<_>>();
    let mut graph=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":spatial,"edges":edges,"controls":{"nodes":uniform,"slots":slots,"parameters":parameters}});
    if !instances.is_empty(){graph["generatorSources"]=json!(SceneGeneratorSources{instances,..SceneGeneratorSources::default()});}
    if !snapshots.is_empty(){graph[GENERATOR_DESCRIPTORS]=json!(snapshots);}
    let mut inputs=Vec::new();let mut outputs=Vec::new();
    // Authoring metadata determines the candidate boundary; the final native
    // admission below checks every actual socket, reference and required input.
    for row in rows(&graph,"nodes")?{
        let node:super::super::CompositionNode=decode(row.clone())?;
        let key=format!("operator/{}",node.id);
        for (port,_) in node.operation.inputs(){
            if rows(&graph,"edges")?.iter().any(|e|e["to"]["node"]==key&&e["to"]["port"]==port){continue;}
            if rows(&graph["controls"],"slots")?.iter().any(|s|s["target"]["nodeId"]==node.id&&s["target"]["portId"]==port){continue;}
            if node.local_operator(port).is_none()||all_edges.iter().any(|e|e["to"]["node"]==key&&e["to"]["port"]==port&&!inside(&e["from"])){
                inputs.push(MaterialModulePort{id:format!("input_{}_{}",inputs.len()+1,port),endpoint:super::super::Endpoint::new(&key,port)});
            }
        }
        for (port,_) in node.operation.outputs(){if !rows(&graph,"edges")?.iter().any(|e|e["from"]["node"]==key&&e["from"]["port"]==port)||all_edges.iter().any(|e|e["from"]["node"]==key&&e["from"]["port"]==port&&!inside(&e["to"])){
            outputs.push(MaterialModulePort{id:format!("output_{}_{}",outputs.len()+1,port),endpoint:super::super::Endpoint::new(&key,port)});
        }}
    }
    if !calls.is_empty(){
        let revisions=scene_revisions(&source)?;
        let mut pins=BTreeSet::new();
        for row in &calls{
            let call:MaterialModuleCall=decode(row.clone())?;
            let pin=(call.entry_id.clone(),call.revision.clone());
            let rev=revisions.get(&pin).ok_or_else(||invalid("exact selected module revision required"))?;
            if extract&&rev.has_embedded_sources()&&sources.is_none(){return Err(invalid("embedded Generator Extract requires scene source materialization"));}
            pins.insert(pin);
            let key=format!("module/{}",call.id);
            for port in &rev.interface.inputs{
                if rows(&graph,"edges")?.iter().any(|e|e["to"]["node"]==key&&e["to"]["port"]==port.id){continue;}
                if port.required||all_edges.iter().any(|e|e["to"]["node"]==key&&e["to"]["port"]==port.id&&!inside(&e["from"])){
                    inputs.push(MaterialModulePort{id:format!("input_{}_{}",inputs.len()+1,port.id.chars().take(50).collect::<String>()),endpoint:super::super::Endpoint::new(&key,&port.id)});
                }
            }
            for port in &rev.interface.outputs{if !rows(&graph,"edges")?.iter().any(|e|e["from"]["node"]==key&&e["from"]["port"]==port.id)||all_edges.iter().any(|e|e["from"]["node"]==key&&e["from"]["port"]==port.id&&!inside(&e["to"])){
                outputs.push(MaterialModulePort{id:format!("output_{}_{}",outputs.len()+1,port.id.chars().take(50).collect::<String>()),endpoint:super::super::Endpoint::new(&key,&port.id)});
            }}
        }
        let records:Vec<SceneMaterialModuleRevision>=decode(source["moduleRevisions"].clone())?;
        graph["moduleCalls"]=json!(calls);
        graph["moduleRevisions"]=json!(records.into_iter().filter(|r|pins.contains(&(r.entry_id.clone(),r.revision.clone()))).collect::<Vec<_>>());
    }
    if outputs.is_empty()&&uniform_outputs.is_empty(){
        // A standalone Uniform-only definition has explicit outputs. No
        // synthetic spatial node and no implicit Uniform-to-Field conversion.
        for row in rows(&graph["controls"],"nodes")?{let reference=json!({"kind":"edge","nodeId":id(row)?,"portId":"out"});let id=uniform_port_id(&reference)?;uniform_outputs.push(MaterialModuleUniformPort{id,reference});}
        if let Some(calls)=graph.get("moduleCalls").and_then(Json::as_array){let revisions=scene_revisions(&graph)?;for row in calls{let call:MaterialModuleCall=decode(row.clone())?;let rev=revisions.get(&(call.entry_id,call.revision)).ok_or_else(||invalid("exact Uniform output revision"))?;for p in &rev.interface.uniform_outputs{let reference=json!({"kind":"edge","nodeId":call.id,"portId":p["id"]});let id=uniform_port_id(&reference)?;uniform_outputs.push(MaterialModuleUniformPort{id,reference});}}}
        uniform_outputs.sort_by(|a,b|a.id.cmp(&b.id));
    }
    let payload=MaterialModulePayload{schema:MATERIAL_MODULE_CONTRACT.into(),graph,inputs,outputs,uniform_outputs};
    material_module_closure(&serde_json::to_string(&payload).map_err(|e|invalid(&e.to_string()))?)
}
/// Cross-document Clipboard for closed authored selections (including exact module snapshots).
/// The snapshot is data, never a Library publication or a renderer input.
/// No external node reference may accidentally bind to a same-named target.
#[cfg(test)]
pub(super) fn paste_selection(doc:&mut Json,source:&Json,node_ids:&BTreeMap<String,String>,parameter_ids:&BTreeMap<String,String>,generators:&BTreeSet<&str>)->Result<()> {
    paste_selection_with_sources(doc,source,node_ids,parameter_ids,generators,None,&BTreeMap::new(),&[]).map(|_|())
}
/// Selected source instances have no direct scene assignments. The Host provides
/// exact authorized PROJECT revisions indexed by the fresh destination IDs.
pub(super) fn paste_selection_with_sources(doc:&mut Json,source:&Json,node_ids:&BTreeMap<String,String>,parameter_ids:&BTreeMap<String,String>,generators:&BTreeSet<&str>,source_sources:Option<&SceneGeneratorSources>,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&[ResolvedPcsRecipeRevision])->Result<Vec<crate::generator_sources::GeneratorInstance>> {
    if source["schema"]!=MATERIAL_CANDIDATE_SCHEMA||source.get("generatorSources").is_some()||source.to_string().len()>BYTE_LIMIT||node_ids.is_empty()||node_ids.len()>256||parameter_ids.len()>128{return Err(invalid("clipboard source or selection bounds"));}
    let (mut source_nodes,source_params)=identity_maps(source)?;
    if let Some(calls)=source.get("moduleCalls"){
        for row in calls.as_array().ok_or_else(||invalid("clipboard calls"))?{let key=id(row)?.to_owned();if source_params.contains_key(&key)||source_nodes.insert(key.clone(),key).is_some(){return Err(invalid("clipboard duplicate source identity"));}}
    }
    let mut copied_sources=SceneGeneratorSources::default();
    let mut original_sources=SceneGeneratorSources::default();
    if let Some(s)=source_sources {
        if s.instances.is_empty()||!s.connections.is_empty(){return Err(invalid("clipboard selected Generator instances only"));}
        s.validate(&BTreeSet::new(),&[]).map_err(|e|invalid(&e))?;
        original_sources=s.clone();
        for i in &s.instances{
            if source_params.contains_key(&i.id)||source_nodes.insert(i.id.clone(),i.id.clone()).is_some(){return Err(invalid("clipboard duplicate Generator identity"));}
            let mut clone=i.clone();clone.id=mapped(node_ids,&i.id)?;
            if !clone.id.strip_prefix("gi_").is_some_and(|id|id.len()==32&&id.bytes().all(|c|c.is_ascii_digit()||(b'a'..=b'f').contains(&c))){return Err(invalid("clipboard fresh Generator identity"));}
            copied_sources.instances.push(clone);
        }
        copied_sources.validate(&BTreeSet::new(),&[]).map_err(|e|invalid(&e))?;
    }
    let (target_nodes,target_params)=identity_maps(doc)?;
    let mut occupied=target_nodes.into_keys().chain(target_params.into_keys()).chain(generators.iter().map(|s|(*s).to_owned())).collect::<BTreeSet<_>>();
    if let Some(calls)=doc.get("moduleCalls"){for row in calls.as_array().ok_or_else(||invalid("clipboard target calls"))?{occupied.insert(id(row)?.to_owned());}}
    for (map,existing) in [(node_ids,&source_nodes),(parameter_ids,&source_params)]{
        for (old,new) in map{if !existing.contains_key(old)||!node_id(new)||source_nodes.contains_key(new)||source_params.contains_key(new)||!occupied.insert(new.clone()){return Err(invalid("clipboard unknown source or non-fresh identity"));}}
    }
    let selected=|row:&Json|row["id"].as_str().is_some_and(|s|node_ids.contains_key(s));
    let target_selected=|row:&Json|row["target"]["nodeId"].as_str().is_some_and(|s|node_ids.contains_key(s));
    let spatial=rows(source,"nodes")?.iter().filter(|r|selected(r)).cloned().collect::<Vec<_>>();
    let uniform=rows(&source["controls"],"nodes")?.iter().filter(|r|selected(r)).cloned().collect::<Vec<_>>();
    let slots=rows(&source["controls"],"slots")?.iter().filter(|r|target_selected(r)).cloned().collect::<Vec<_>>();
    let calls=source.get("moduleCalls").and_then(Json::as_array).into_iter().flatten().filter(|r|selected(r)).cloned().collect::<Vec<_>>();
    if spatial.len()+uniform.len()+calls.len()+original_sources.instances.len()!=node_ids.len(){return Err(invalid("clipboard selection identity"));}
    let mut used=BTreeSet::new();
    let mut collect=|record:&Json|->Result<()> {
        let (u,retained)=pcs::remap_candidate_control(&mut record.clone(),node_ids,parameter_ids).map_err(pcs_error)?;
        if !retained.is_empty(){return Err(invalid("clipboard external PCS reference"));}used.extend(u);Ok(())
    };
    for row in &uniform{for input in row["inputs"].as_object().ok_or_else(||invalid("clipboard control inputs"))?.values(){collect(input)?;}}
    for slot in &slots{collect(&json!({"control":slot["control"]}))?;}drop(collect);
    if used!=parameter_ids.keys().cloned().collect::<BTreeSet<_>>(){return Err(invalid("clipboard exact parameter map required"));}
    let parameters=rows(&source["controls"],"parameters")?.iter().filter(|r|r["id"].as_str().is_some_and(|s|used.contains(s))).cloned().collect::<Vec<_>>();
    if parameters.len()!=used.len()||parameters.iter().any(|r|r["visibility"]!="internal"){return Err(invalid("clipboard internal declarations required"));}
    let inside=|ep:&Json|ep["node"].as_str().and_then(|n|n.strip_prefix("operator/").or_else(||n.strip_prefix("module/")).or_else(||n.strip_prefix("generator/"))).is_some_and(|id|node_ids.contains_key(id));
    let mut edges=Vec::new();
    for edge in rows(source,"edges")?{if inside(&edge["to"]){if !inside(&edge["from"]){return Err(invalid("clipboard external spatial input"));}edges.push(edge.clone());}}
    let mut slice=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":spatial,"edges":edges,"controls":{"nodes":uniform,"slots":slots,"parameters":parameters}});
    let mut pins=Vec::new();
    if !calls.is_empty(){
        let records:Vec<SceneMaterialModuleRevision>=decode(source.get("moduleRevisions").cloned().ok_or_else(||invalid("clipboard exact pins required"))?)?;
        let mut keys=BTreeSet::new();
        for record in records{if calls.iter().any(|c|c["entryId"]==record.entry_id&&c["revision"]==record.revision){
            if !keys.insert((record.entry_id.clone(),record.revision.clone())){return Err(invalid("clipboard duplicate exact pin"));}pins.push(record);
        }}
        slice["moduleCalls"]=json!(calls);slice["moduleRevisions"]=json!(pins);
    }
    let empty=BTreeSet::new();
    let source_revisions=original_sources.instances.iter().filter_map(|i|node_ids.get(&i.id).and_then(|id|revisions.get(id)).map(|r|(i.id.clone(),r.clone()))).collect::<BTreeMap<_,_>>();
    let before=if source_sources.is_some(){prepare_material_candidate_with_generator_closure(&slice.to_string(),&empty,&empty,&original_sources,&source_revisions,closure)?}else{prepare_candidate(&slice.to_string(),&empty,&empty,&empty,None,revisions,closure)?};
    remap_controls(&mut slice,node_ids,parameter_ids)?;
    for row in rows_mut(&mut slice,"nodes")?{row["id"]=json!(mapped(node_ids,id(row)?)?);}
    for row in rows_mut(&mut slice["controls"],"nodes")?{row["id"]=json!(mapped(node_ids,id(row)?)?);}
    for row in rows_mut(&mut slice["controls"],"parameters")?{row["id"]=json!(mapped(parameter_ids,id(row)?)?);}
    for slot in rows_mut(&mut slice["controls"],"slots")?{let target=slot["target"]["nodeId"].as_str().ok_or_else(||invalid("clipboard target"))?;slot["target"]["nodeId"]=json!(mapped(node_ids,target)?);}
    if slice.get("moduleCalls").is_some(){for row in rows_mut(&mut slice,"moduleCalls")?{row["id"]=json!(mapped(node_ids,id(row)?)?);}}
    for edge in rows_mut(&mut slice,"edges")?{
        for side in ["from","to"]{let key=edge[side]["node"].as_str().ok_or_else(||invalid("clipboard endpoint"))?;let (prefix,old)=key.split_once('/').ok_or_else(||invalid("clipboard endpoint"))?;edge[side]["node"]=json!(format!("{prefix}/{}",mapped(node_ids,old)?));}
    }
    let after=if source_sources.is_some(){prepare_material_candidate_with_generator_closure(&slice.to_string(),&empty,&empty,&copied_sources,revisions,closure)?}else{prepare_candidate(&slice.to_string(),&empty,&empty,&empty,None,revisions,closure)?};
    for i in &original_sources.instances{if let Some(plan)=before.generator_plans.get(&i.id){let fresh=mapped(node_ids,&i.id)?;if after.generator_plans.get(&fresh).map(|p|&p.identity.effective_sha256)!=Some(&plan.identity.effective_sha256){return Err(invalid("clipboard Generator plan parity"));}}}
    for (ep,value) in &before.resolved_values{if after.resolved_values.get(&pcs::Endpoint::new(&mapped(node_ids,&ep.node_id)?,&ep.port_id))!=Some(value){return Err(invalid("clipboard resolved value parity"));}}
    let mut next=doc.clone();
    for key in ["nodes","edges"]{rows_mut(&mut next,key)?.extend(rows(&slice,key)?.iter().cloned());}
    for key in ["nodes","parameters","slots"]{rows_mut(&mut next["controls"],key)?.extend(rows(&slice["controls"],key)?.iter().cloned());}
    if slice.get("moduleCalls").is_some(){
        if next.get("moduleCalls").is_none(){next["moduleCalls"]=json!([]);}
        rows_mut(&mut next,"moduleCalls")?.extend(rows(&slice,"moduleCalls")?.iter().cloned());
        for pin in pins{snapshot_for_pin(&mut next,pin)?;}
    }
    if next.to_string().len()>BYTE_LIMIT{return Err(invalid("clipboard target byte limit"));}*doc=next;Ok(copied_sources.instances)
}
#[cfg(test)]
mod tests;
