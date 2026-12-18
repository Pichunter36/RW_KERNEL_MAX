//! SC-5a2b: bounded, pure lowering of exact project Recipe revisions.
//! No catalog IO, implicit revision lookup, evaluator, image bake or runtime UI capability.
use crate::{contract::*, plan::{self, Plan}, registry::{self, Port, PortType}};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const COMPOSITE_CALL: &str = "recipe.call@1";
const MAX_CALLS: usize = 64;
const MAX_DEPTH: usize = 8;
const MAX_NODES: usize = 256;
const MAX_RECORDS: usize = 96;
const MAX_RECORD_BYTES: usize = 4 * 1024 * 1024;
const REVISION_PREFIX: &str = "workspace_recipe_revision_";

fn reject(code: &'static str, path: &str, message: &str) -> Diagnostic { error(code, path, message) }
fn require(ok: bool, code: &'static str, path: &str, message: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(reject(code, path, message)) }
}
fn hex_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn port_type(ty: &str) -> Result<PortType> {
    serde_json::from_value(Value::String(ty.to_owned())).map_err(|_| reject("PT_TYPE", "/composite/interface", "unsupported port type"))
}

/// The exact canonical record accepted by the host catalog. Content addressing is not
/// proof of project ownership: the caller must resolve it through the authorized host.
#[derive(Debug, Clone)]
pub struct ResolvedRecipeRevision {
    key: String,
    name: String,
    recipe: Recipe,
    record_bytes: usize,
    parameters: Vec<Value>,
    system: bool,
    context_policy: Option<String>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all="camelCase")]
pub struct CompositeInterface {
    pub revision_key: String,
    pub name: String,
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    /// Original uniform declarations including authoring defaults and bounds.
    pub parameters: Vec<Value>,
}
impl ResolvedRecipeRevision {
    pub fn from_record(key: &str, record_json: &str) -> Result<Self> {
        let record: Value = parse(record_json)?;
        let path = "/composite/revision";
        let system=record["schema"]=="rw.texture.systemModule/1";
        require(hex_key(key) && if system {record.as_object().is_some_and(|m|m.len()==6)&&record["contextPolicy"].as_str().is_some_and(system_policy)&&record["moduleId"].as_str().is_some_and(valid_id)&&record["version"].as_str().is_some_and(|s|!s.is_empty()&&s.len()<=32)} else {record.as_object().is_some_and(|m|m.len()==3)&&record["schema"]=="rw.texture.recipeRevision/1"}, "PT_DEPENDENCY", path, "invalid revision envelope")?;
        let bytes = serde_json::to_vec(&record).map_err(|_| reject("PT_SCHEMA", path, "invalid revision JSON"))?;
        require(crate::identity::sha256(&bytes) == key, "PT_DEPENDENCY", path, "revision content hash mismatch")?;
        let name = record["name"].as_str().filter(|s| !s.trim().is_empty() && s.chars().count() <= 160 && !s.chars().any(char::is_control)).ok_or_else(|| reject("PT_SCHEMA", path, "invalid revision name"))?;
        let raw = &record["recipe"];
        let recipe = parse_recipe(&raw.to_string())?;
        require(raw.get("presentation").is_none() && if system {recipe.id==format!("sys_{}",record["moduleId"].as_str().unwrap_or_default())&&system_fixture(record["contextPolicy"].as_str().unwrap_or_default(),&recipe)&&recipe.outputs.is_empty()&&!recipe.composite_exports.is_empty()&&recipe.dependencies.values().all(|d|d.kind=="RECIPE"&&d.r#ref.resource_uid.starts_with("system_recipe_revision_"))&&recipe.nodes.iter().all(|n|system_operator(record["contextPolicy"].as_str().unwrap_or_default(),&n.op))} else {recipe.id.strip_prefix("graph_").is_some_and(|s|s.len()==32&&s.bytes().all(|b|b.is_ascii_hexdigit()))}, "PT_DEPENDENCY", path, "unsupported system module capability or project recipe identity")?;
        let parameters = raw["parameters"].as_array().ok_or_else(|| reject("PT_SCHEMA", path, "parameters required"))?.clone();
        let resolved = Self { key: key.to_owned(), name: name.to_owned(), recipe, record_bytes: bytes.len(), parameters, system, context_policy: record["contextPolicy"].as_str().map(str::to_owned) };
        resolved.interface()?;
        Ok(resolved)
    }
    pub fn revision_key(&self) -> &str { &self.key }
    pub fn is_system(&self)->bool {self.system}
    /// Draft admission uses the declared tile; lowering rechecks the effective root instance.
    pub fn accepts_context_tile(&self,size:[f64;2],boundary:&str)->bool {
        if !tile_ok(size)||!matches!(boundary,"clamp"|"wrap"){return false;}
        match self.context_policy.as_deref() {
            Some("metricAbsoluteClamp")=>boundary=="clamp",
            Some("metricPeriodic")=>true, // exact lattice admission is per effective operator in Planner
            Some("domainRelative")=>boundary==self.recipe.tile.boundary,
            Some("fixedDomain")|None=>size==self.recipe.tile.default_size_mm&&boundary==self.recipe.tile.boundary,
            _=>false,
        }
    }
    pub fn accepts_context(&self,parent:&Recipe)->bool {self.accepts_context_tile(parent.tile.default_size_mm,&parent.tile.boundary)}
    /// Port declaration only; full executable admission occurs during prepare_with_recipes.
    pub fn interface(&self) -> Result<CompositeInterface> {
        validate_counts(&self.recipe,self.system,false)?;
        effective(&self.recipe, &BTreeMap::new())?;
        let mut inputs = vec![Port { id: "recipe".into(), ty: PortType::RecipeRef }];
        for p in &self.recipe.parameters { inputs.push(Port { id: format!("p.{}", p.id), ty: port_type(&p.ty)? }); }
        validate_interface_declarations(&self.recipe)?;
        for p in &self.recipe.composite_inputs {inputs.push(Port{id:format!("f.{}",p.id),ty:port_type(&p.ty)?});}
        let mut outputs = self.recipe.outputs.iter().map(|o| {
            let ty = plan::output_field_type(&o.semantic, &o.encoding).ok_or_else(|| reject("PT_TYPE", "/composite/interface", "invalid output semantic or encoding"))?;
            Ok(Port { id: o.id.clone(), ty: port_type(ty)? })
        }).collect::<Result<Vec<_>>>()?;
        for p in &self.recipe.composite_exports {outputs.push(Port{id:p.id.clone(),ty:port_type(&p.ty)?});}
        Ok(CompositeInterface { revision_key: self.key.clone(), name: self.name.clone(), inputs, outputs, parameters: self.parameters.clone() })
    }
}

// Deliberately bounded capability allowlists, not arbitrary graph annotations.
fn system_policy(s:&str)->bool{matches!(s,"metricAbsoluteClamp"|"metricPeriodic"|"domainRelative"|"fixedDomain")}
fn system_fixture(policy:&str,r:&Recipe)->bool{tile_ok(r.tile.default_size_mm)&&matches!(r.tile.boundary.as_str(),"clamp"|"wrap")&&(policy!="metricAbsoluteClamp"||r.tile.boundary=="clamp")}
fn system_operator(policy:&str,op:&str)->bool{
    if op==COMPOSITE_CALL{return true;}
    // PSL-3: explicit metric-safe analytic construction, finite placement, masks and profiles.
    let absolute=matches!(op,"shape2.circle@1"|"shape2.roundedRect@1"|"shape2.polygon@1"|"shape2.rectangle@1"|"shape2.slot@1"|"shape2.ring@1"|"shape2.ellipse@1"|"shape2.translate@1"|"shape2.rotate@1"|"shape2.scale@1"|"shape2.union@1"|"shape2.difference@1"|"shape2.intersection@1"|"array.linear@1"|"array.corner@1"|"array.border@1"|"array.radial@1"|"shape2.distance@1"|"sdf.mask@1"|"mask.union@1"|"profile.raised@1"|"profile.recess@1"|"profile.uGroove@1"|"height.add@1"|"height.max@1"|"height.min@1");
    let scalar=matches!(op,"field.constant.float@1"|"field.constant.color3@1"|"height.fromScalar@1"|"height.normal@1"|"math.mix@1"|"color.mix@1"|"math.clamp@1");
    match policy {
        "metricAbsoluteClamp"=>absolute,
        "metricPeriodic"=>scalar||matches!(op,"surface.microstructure@1"|"surface.periodicDistance@1"|"surface.periodicRelief@1"),
        "domainRelative"=>scalar||(registry::Op::from_id(op).is_some()&&(op.starts_with("coord.")||op.starts_with("pattern.")||op.starts_with("noise."))),
        // Fixed domains keep their exact evaluation tile: all executable operators still pass Planner admission.
        "fixedDomain"=>registry::Op::from_id(op).is_some(),
        _=>false,
    }
}
fn field_type(ty:&str)->bool{(ty.starts_with("F.")||matches!(ty,"S.shape2"|"S.instances2"))&&port_type(ty).is_ok()}
fn validate_interface_declarations(r:&Recipe)->Result<()> {
    let path="/composite/interface";
    require(r.composite_inputs.len()<=16&&r.outputs.len()+r.composite_exports.len()<=16,"PT_BUDGET",path,"interface port limit")?;
    let mut ids=BTreeSet::new();let mut targets=BTreeSet::new();
    for p in &r.composite_inputs {require(valid_id(&p.id)&&ids.insert(p.id.as_str())&&targets.insert((&p.target.node,&p.target.port))&&field_type(&p.ty),"PT_TYPE",path,"invalid or duplicate field input")?;}
    let mut ids=r.outputs.iter().map(|p|p.id.as_str()).collect::<BTreeSet<_>>();
    for p in &r.composite_exports {require(valid_id(&p.id)&&ids.insert(p.id.as_str())&&field_type(&p.ty),"PT_TYPE",path,"invalid or duplicate field export")?;}
    Ok(())
}
/// A standalone Recipe uses the internal edge as its fallback. A call may substitute it.
pub(crate) fn check_interface(r:&Recipe,input:impl Fn(&str,&str)->Option<&'static str>,output:impl Fn(&str,&str)->Option<&'static str>)->Result<()> {
    validate_interface_declarations(r)?;let path="/composite/interface";
    for p in &r.composite_inputs {
        require(input(&p.target.node,&p.target.port)==Some(p.ty.as_str()),"PT_TYPE",path,"field input target type mismatch")?;
        let fallback=r.nodes.iter().find(|n|n.id==p.target.node).and_then(|n|n.inputs.get(&p.target.port));
        require(matches!(fallback,Some(Input::Edge{node,port,..}) if output(node,port)==Some(p.ty.as_str())),"PT_TYPE",path,"field input requires a compatible connected fallback")?;
    }
    for p in &r.composite_exports {require(output(&p.source.node,&p.source.port)==Some(p.ty.as_str()),"PT_TYPE",path,"field export source type mismatch")?;}
    Ok(())
}
// Authoring order is irrelevant; reject cycles even when an overridden fallback would be unused.
fn ordered_nodes(r:&Recipe)->Result<Vec<&Node>>{
    fn walk<'a>(n:&'a Node,by:&BTreeMap<&str,&'a Node>,marks:&mut BTreeMap<String,u8>,out:&mut Vec<&'a Node>)->Result<()> {
        match marks.get(&n.id){Some(1)=>return Err(reject("PT_CYCLE","/composite/nodes","authoring cycle")),Some(2)=>return Ok(()),_=>{}}
        marks.insert(n.id.clone(),1);
        for x in n.inputs.values(){if let Input::Edge{node,..}=x{walk(*by.get(node.as_str()).ok_or_else(||reject("PT_SCHEMA","/composite/nodes","missing source node"))?,by,marks,out)?;}}
        marks.insert(n.id.clone(),2);out.push(n);Ok(())
    }
    let by=r.nodes.iter().map(|n|(n.id.as_str(),n)).collect();let mut marks=BTreeMap::new();let mut out=Vec::new();for n in &r.nodes{walk(n,&by,&mut marks,&mut out)?;}Ok(out)
}
fn validate_counts(r: &Recipe, system:bool, root_draft:bool) -> Result<()> {
    require(valid_id(&r.id) && tile_ok(r.tile.default_size_mm) && matches!(r.tile.boundary.as_str(), "clamp" | "wrap"), "PT_RANGE", "/composite/tile", "invalid recipe tile or ID")?;
    require(r.nodes.len() <= MAX_NODES && r.parameters.len() <= 128 && (if system {r.outputs.is_empty()&&!r.composite_exports.is_empty()} else {r.outputs.len()<=16&&(root_draft||!r.outputs.is_empty())}) && r.dependencies.len() <= 64, "PT_BUDGET", "/composite", "recipe count limit")?;
    let mut ids = BTreeSet::new();
    require(r.nodes.iter().all(|n| valid_id(&n.id) && ids.insert(n.id.as_str())), "PT_SCHEMA", "/composite/nodes", "duplicate or invalid node ID")?;
    ids.clear();
    require(r.outputs.iter().all(|o| valid_id(&o.id) && ids.insert(o.id.as_str())), "PT_SCHEMA", "/composite/outputs", "duplicate or invalid output ID")?;
    Ok(())
}
fn effective<'a>(r: &'a Recipe, overrides: &BTreeMap<String, Value>) -> Result<BTreeMap<String, (&'a str, Value)>> {
    let mut result = BTreeMap::new();
    for p in &r.parameters {
        let path = format!("/composite/parameters/{}", p.id);
        require(valid_id(&p.id) && !result.contains_key(&p.id), "PT_SCHEMA", &path, "duplicate or invalid parameter ID")?;
        plan::check_parameter(p, &p.default, &path)?;
        let value = overrides.get(&p.id).unwrap_or(&p.default);
        plan::check_parameter(p, value, &path)?;
        result.insert(p.id.clone(), (p.ty.as_str(), value.clone()));
    }
    require(overrides.keys().all(|k| result.contains_key(k)), "PT_SCHEMA", "/composite/overrides", "unknown parameter")?;
    Ok(result)
}
fn revision_dependency(dep: &Dependency) -> Result<&str> {
    let path = "/composite/dependencies";
    dep.r#ref.validate(path)?;
    require(dep.kind == "RECIPE" && dep.image_operations.is_empty() && dep.r#ref.scope == "SELF" && dep.r#ref.accepted_revision == 1, "PT_DEPENDENCY", path, "only exact SELF Recipe revisions supported in composite foundation")?;
    dep.r#ref.resource_uid.strip_prefix(REVISION_PREFIX).or_else(||dep.r#ref.resource_uid.strip_prefix("system_recipe_revision_")).filter(|k| hex_key(k)).ok_or_else(|| reject("PT_DEPENDENCY", path, "invalid exact recipe revision pin"))
}
fn uniform_value(input: &Input, ty: &str, params: &BTreeMap<String, (&str, Value)>, path: &str) -> Result<Value> {
    let value = match input {
        Input::Literal { value } => value,
        Input::Param { param } => {
            let (declared, value) = params.get(param).ok_or_else(|| reject("PT_SCHEMA", path, "missing parameter"))?;
            require(*declared == ty, "PT_TYPE", path, "parameter type mismatch")?;
            value
        },
        _ => return Err(reject("PT_TYPE", path, "composite inputs require uniform literal or parent parameter")),
    };
    require(uniform(ty, value), "PT_TYPE", path, "uniform type mismatch")?;
    Ok(value.clone())
}
type Ports = BTreeMap<(String, String), (Link, &'static str)>;
struct Lower<'a> {
    records: BTreeMap<&'a str, &'a ResolvedRecipeRevision>,
    active: BTreeSet<String>,
    nodes: Vec<Node>,
    calls: usize,
    authored_nodes: usize,
    image_deps: BTreeMap<String, Dependency>,
    root_default_tile: [f64;2],
    root_instance_tile: [f64;2],
    root_boundary: String,
    root_draft: bool,
}
impl<'a> Lower<'a> {
    fn scope(&mut self, r: &Recipe, overrides: &BTreeMap<String, Value>, bindings:&BTreeMap<String,(Link,&'static str)>, namespace: &str, depth: usize, system:bool, scope_policy:Option<&str>) -> Result<(Vec<OutputSpec>,Vec<(String,Link,&'static str)>)> {
        let draft=self.root_draft&&depth==0;
        validate_counts(r,system,draft)?;
        let expanded;
        let r=if r.schema==crate::AUTHORING_SCHEMA {
            let mut calls=BTreeMap::new();
            for n in &r.nodes {if n.op==COMPOSITE_CALL {
                let dep=match n.inputs.get("recipe"){Some(Input::Dependency{dependency})=>r.dependencies.get(dependency),_=>None}.ok_or_else(||reject("PT_DEPENDENCY","/composite","missing exact call dependency"))?;
                let key=revision_dependency(dep)?;let i=self.records.get(key).ok_or_else(||reject("PT_DEPENDENCY","/composite","unresolved exact revision"))?.interface()?;
                calls.insert(n.id.clone(),registry::Operator{id:COMPOSITE_CALL.into(),stage:"composite".into(),execution_class:"lowered".into(),inputs:i.inputs,outputs:i.outputs,semantics:i.name});
            }}
            expanded=crate::authoring::expand(r,&calls)?;&expanded
        }else{r};
        self.authored_nodes += r.nodes.len();
        require(self.authored_nodes <= MAX_NODES + MAX_CALLS && depth <= MAX_DEPTH, "PT_BUDGET", "/composite", "expanded graph or nesting limit")?;
        let params = effective(r, overrides)?;
        // Presentation is removed after validating references in the original authoring scope.
        if let Some(p) = &r.presentation {
            for s in [&p.name, &p.description, &p.category].into_iter().flatten() { require(s.len() <= 65536, "PT_BUDGET", "/presentation", "metadata too long")?; }
            if let Some(order) = &p.parameter_order { require(order.iter().all(|k| params.contains_key(k)) && order.iter().collect::<BTreeSet<_>>().len() == order.len(), "PT_SCHEMA", "/presentation", "invalid parameter order")?; }
            for valid in [p.node_positions.as_ref().map(|m| m.keys().all(|k| r.nodes.iter().any(|n| n.id == *k))), p.node_labels.as_ref().map(|m| m.keys().all(|k| r.nodes.iter().any(|n| n.id == *k)))].into_iter().flatten() { require(valid, "PT_SCHEMA", "/presentation", "unknown node")?; }
        }
        for (k, dep) in &r.dependencies {
            require(valid_id(k), "PT_DEPENDENCY", "/composite/dependencies", "invalid dependency ID")?;
            if dep.kind=="IMAGE" {
                let key=composite_image_key(&dep.r#ref,&dep.image_operations)?;
                self.image_deps.entry(key).or_insert_with(||dep.clone());
                require(self.image_deps.len()<=64,"PT_BUDGET","/composite/dependencies","unique prepared image dependency limit")?;
            } else {
                let key = revision_dependency(dep)?;
                require(self.records.contains_key(key), "PT_DEPENDENCY", "/composite/dependencies", "unresolved exact recipe revision")?;
            }
        }
        // Resolve declarations before substitution. No implicit cast or untyped placeholder.
        let mut input_types=BTreeMap::new();let mut output_types=BTreeMap::new();
        for n in &r.nodes {
            let (ins,outs)=if n.op==COMPOSITE_CALL {
                let dep=match n.inputs.get("recipe"){Some(Input::Dependency{dependency})=>r.dependencies.get(dependency),_=>None}.ok_or_else(||reject("PT_DEPENDENCY","/composite","missing call dependency"))?;
                let key=revision_dependency(dep)?;let i=self.records.get(key).ok_or_else(||reject("PT_DEPENDENCY","/composite","unresolved revision"))?.interface()?;(i.inputs,i.outputs)
            }else{let sig=registry::signature(&n.op).ok_or_else(||reject("PT_UNSUPPORTED","/composite","unknown operator"))?;(sig.inputs.clone(),sig.outputs.clone())};
            for p in ins{input_types.insert((n.id.clone(),p.id),p.ty.as_str());}for p in outs{output_types.insert((n.id.clone(),p.id),p.ty.as_str());}
        }
        for n in &r.nodes{for (p,x) in &n.inputs{if let Input::Edge{node,port,..}=x{
            let ty=input_types.get(&(n.id.clone(),p.clone())).copied().ok_or_else(||reject("PT_SCHEMA","/composite/nodes","unknown input port"))?;
            require(field_type(ty),"PT_TYPE","/composite/nodes","edge requires field or analytic port")?;
            require(output_types.get(&(node.clone(),port.clone())).copied()==Some(ty),"PT_TYPE","/composite/nodes","edge type mismatch")?;
        }}}
        check_interface(r,|n,p|input_types.get(&(n.to_owned(),p.to_owned())).copied(),|n,p|output_types.get(&(n.to_owned(),p.to_owned())).copied())?;
        let mut substitutions=Ports::new();
        for (id,(link,ty)) in bindings{let p=r.composite_inputs.iter().find(|p|p.id==*id).ok_or_else(||reject("PT_SCHEMA","/composite","unknown field binding"))?;require(p.ty.as_str()==*ty,"PT_TYPE","/composite","field binding mismatch")?;substitutions.insert((p.target.node.clone(),p.target.port.clone()),(link.clone(),*ty));}
        let mut ports = Ports::new();
        let mut names = BTreeMap::new();
        let mut used_deps = BTreeSet::new();
        for n in ordered_nodes(r)? {
            let path = format!("/composite{namespace}/{}", n.id);
            if n.op == COMPOSITE_CALL {
                self.calls += 1;
                require(self.calls <= MAX_CALLS && depth < MAX_DEPTH, "PT_BUDGET", &path, "composite call or nesting limit")?;
                let dep_id = match n.inputs.get("recipe") { Some(Input::Dependency { dependency }) => dependency, _ => return Err(reject("PT_DEPENDENCY", &path, "call requires exact recipe dependency")) };
                let dep = r.dependencies.get(dep_id).ok_or_else(|| reject("PT_DEPENDENCY", &path, "missing recipe dependency"))?;
                used_deps.insert(dep_id.as_str());
                let key = revision_dependency(dep)?;
                let child = *self.records.get(key).ok_or_else(|| reject("PT_DEPENDENCY", &path, "unresolved exact recipe revision"))?;
                require(child.system==dep.r#ref.resource_uid.starts_with("system_recipe_revision_"),"PT_DEPENDENCY",&path,"revision provider mismatch")?;
                if let Some(policy)=scope_policy {require(child.system&&(policy=="fixedDomain"||child.context_policy.as_deref()==Some(policy)),"PT_DEPENDENCY",&path,"nested system context policy mismatch")?;}
                require(if child.system {
                    child.accepts_context_tile(self.root_default_tile,&self.root_boundary)&&child.accepts_context_tile(self.root_instance_tile,&self.root_boundary)
                }else{child.accepts_context(r)}, "PT_RANGE", &path, "composite context policy rejects root tile or boundary")?;
                let interface=child.interface()?;
                require(n.inputs.keys().all(|k|interface.inputs.iter().any(|p|p.id==*k)),"PT_SCHEMA",&path,"unknown call input")?;
                let mut field_bindings=BTreeMap::new();
                for p in &child.recipe.composite_inputs {
                    let port=format!("f.{}",p.id);
                    let binding=if let Some(b)=substitutions.get(&(n.id.clone(),port.clone())){Some(b.clone())}else{match n.inputs.get(&port){None=>None,Some(Input::Edge{node,port,..})=>Some(ports.get(&(node.clone(),port.clone())).ok_or_else(||reject("PT_SCHEMA",&path,"missing field source"))?.clone()),_=>return Err(reject("PT_TYPE",&path,"field input requires edge"))}};
                    if let Some(b)=binding{require(b.1==p.ty,"PT_TYPE",&path,"call field type mismatch")?;field_bindings.insert(p.id.clone(),b);}
                }
                let mut values = BTreeMap::new();
                for p in &child.recipe.parameters {
                    let input = n.inputs.get(&format!("p.{}", p.id)).ok_or_else(|| reject("PT_SCHEMA", &path, "missing call parameter"))?;
                    let v = uniform_value(input, &p.ty, &params, &path)?;
                    plan::check_parameter(p, &v, &path)?;
                    values.insert(p.id.clone(), v);
                }
                require(self.active.insert(key.to_owned()), "PT_CYCLE", &path, "recursive recipe revision")?;
                let child_namespace = format!("{namespace}/{}", n.id);
                let (outs, exports) = self.scope(&child.recipe, &values, &field_bindings, &child_namespace, depth + 1, child.system,child.context_policy.as_deref())?;
                self.active.remove(key);
                for o in outs {
                    let ty = plan::output_field_type(&o.semantic, &o.encoding).ok_or_else(|| reject("PT_TYPE", &path, "invalid call output"))?;
                    ports.insert((n.id.clone(), o.id), (o.source, ty));
                }
                for (id,link,ty) in exports{ports.insert((n.id.clone(),id),(link,ty));}
            } else {
                let sig = registry::signature(&n.op).filter(|_| registry::Op::from_id(&n.op).is_some()).ok_or_else(|| reject("PT_UNSUPPORTED", &path, "unknown or non-executable operator"))?;
                // Stable seed namespace: logical call path and source node, not traversal order or override values.
                let id = if namespace.is_empty() { n.id.clone() } else { format!("c_{}", &crate::identity::sha256(format!("{namespace}/{}", n.id).as_bytes())[..62]) };
                for p in &sig.outputs { ports.insert((n.id.clone(), p.id.clone()), (Link { node: id.clone(), port: p.id.clone(),conversion:None }, p.ty.as_str())); }
                names.insert(n.id.clone(), id);
            }
        }
        require(r.dependencies.iter().all(|(id,d)|d.kind=="IMAGE"||used_deps.contains(id.as_str())), "PT_DEPENDENCY", "/composite/dependencies", "unused recipe dependency")?;
        // All edges resolve after ports are known, including forward references.
        for n in &r.nodes {
            if n.op == COMPOSITE_CALL { continue; }
            let path = format!("/composite{namespace}/{}", n.id);
            let sig = registry::signature(&n.op).expect("admitted signature");
            require(if draft {n.inputs.keys().all(|k|sig.inputs.iter().any(|p|p.id==*k))}else{n.inputs.len()==sig.inputs.len()}, "PT_SCHEMA", &path, "input count mismatch")?;
            let mut inputs = BTreeMap::new();
            for p in &sig.inputs {
                let x = match n.inputs.get(&p.id){Some(x)=>x,None if draft&&field_type(p.ty.as_str())=>continue,None=>return Err(reject("PT_SCHEMA",&path,"missing required input"))};
                let input = if let Some((link,ty))=substitutions.get(&(n.id.clone(),p.id.clone())){require(*ty==p.ty.as_str(),"PT_TYPE",&path,"substitution type mismatch")?;Input::Edge{node:link.node.clone(),port:link.port.clone(),local:None,conversion:None}}else{match x {
                    Input::Edge { node, port,.. } => {
                        let (link, ty) = ports.get(&(node.clone(), port.clone())).ok_or_else(|| reject("PT_SCHEMA", &path, "missing source port"))?;
                        require(*ty == p.ty.as_str(), "PT_TYPE", &path, "edge type mismatch")?;
                        Input::Edge { node: link.node.clone(), port: link.port.clone(),local:None,conversion:None }
                    },
                    Input::Dependency { dependency } => {
                        require(p.ty.as_str()=="U.imageRef","PT_TYPE",&path,"image dependency requires image port")?;
                        let dep=r.dependencies.get(dependency).filter(|d|d.kind=="IMAGE").ok_or_else(||reject("PT_DEPENDENCY",&path,"missing exact image dependency"))?;
                        Input::Dependency { dependency:composite_image_key(&dep.r#ref,&dep.image_operations)? }
                    },
                    _ => Input::Literal { value: uniform_value(x, p.ty.as_str(), &params, &path)? },
                }};
                inputs.insert(p.id.clone(), input);
            }
            require(self.nodes.len() < MAX_NODES, "PT_BUDGET", &path, "expanded native node limit")?;
            self.nodes.push(Node { id: names[&n.id].clone(), op: n.op.clone(), inputs });
        }
        let outputs=r.outputs.iter().map(|o| {
            let (link, ty) = ports.get(&(o.source.node.clone(), o.source.port.clone())).ok_or_else(|| reject("PT_SCHEMA", "/composite/outputs", "missing output source"))?;
            require(plan::output_field_type(&o.semantic, &o.encoding) == Some(*ty), "PT_TYPE", "/composite/outputs", "output semantic/encoding/type mismatch")?;
            let mut output = o.clone(); output.source = link.clone(); Ok(output)
        }).collect::<Result<Vec<_>>>()?;
        let exports=r.composite_exports.iter().map(|o|{let (link,ty)=ports.get(&(o.source.node.clone(),o.source.port.clone())).ok_or_else(||reject("PT_SCHEMA","/composite/exports","missing export source"))?;require(*ty==o.ty.as_str(),"PT_TYPE","/composite/exports","export type mismatch")?;Ok((o.id.clone(),link.clone(),*ty))}).collect::<Result<Vec<_>>>()?;
        Ok((outputs,exports))
    }
}

/// Stable prepared-image key shared by Host and lowering. A different preparation gets a different key.
/// The project Host separately validates and authorizes workspace_image bundle locators.
pub fn composite_image_key(reference:&ResourceRef,operations:&[crate::ImageOperation])->Result<String>{
    let path="/composite/dependencies";
    reference.validate(path)?;
    require(reference.scope=="SELF"&&reference.accepted_revision==1&&reference.resource_uid.strip_prefix("workspace_image_").and_then(|s|s.split_once('_')).is_some_and(|(key,out)|hex_key(key)&&valid_id(out))&&operations.len()<=crate::MAX_IMAGE_OPERATIONS,"PT_DEPENDENCY",path,"exact SELF image pin and bounded preparation required")?;
    let bytes=serde_json::to_vec(&serde_json::json!([reference.resource_uid,reference.accepted_revision,operations])).map_err(|_|reject("PT_SCHEMA",path,"invalid image preparation"))?;
    Ok(format!("i_{}",&crate::identity::sha256(&bytes)[..62]))
}
fn lower_composite(recipe:&Recipe,instance:&Instance,revisions:&[ResolvedRecipeRevision])->Result<Recipe>{
    lower_composite_mode(recipe,instance,revisions,false)
}
fn lower_composite_mode(recipe:&Recipe,instance:&Instance,revisions:&[ResolvedRecipeRevision],root_draft:bool)->Result<Recipe>{
    require(revisions.len() <= MAX_RECORDS && revisions.iter().map(|r| r.record_bytes).sum::<usize>() <= MAX_RECORD_BYTES, "PT_BUDGET", "/composite/revisions", "resolved revision catalog budget")?;
    let mut records = BTreeMap::new();
    for revision in revisions { require(records.insert(revision.key.as_str(), revision).is_none(), "PT_DEPENDENCY", "/composite/revisions", "duplicate resolved revision")?; }
    let mut lower = Lower { records, active: BTreeSet::new(), nodes: Vec::new(), calls: 0, authored_nodes: 0, image_deps:BTreeMap::new(),root_default_tile:recipe.tile.default_size_mm,root_instance_tile:instance.tile_size_mm,root_boundary:recipe.tile.boundary.clone(),root_draft };
    let (outputs, _) = lower.scope(recipe, &instance.overrides, &BTreeMap::new(), "", 0,false,None)?;
    let mut expanded = recipe.clone();
    expanded.schema=RECIPE_SCHEMA.into();
    expanded.nodes = lower.nodes;
    expanded.outputs = outputs;
    expanded.dependencies=lower.image_deps;
    expanded.presentation = None;
    expanded.composite_inputs.clear();expanded.composite_exports.clear();
    Ok(expanded)
}
/// PCS-only root draft. Exact children remain strictly admitted. Missing root
/// spatial inputs stay missing after namespace substitution; never executable.
pub(crate) fn validate_pcs_composite_draft(recipe:&Recipe,instance:&Instance,reference:&ResourceRef,revisions:&[ResolvedRecipeRevision])->Result<Plan>{
    let expanded=lower_composite_mode(recipe,instance,revisions,true)?;
    plan::validate_spatial_draft(&expanded,instance,reference)
}
/// Native exact revision closure with no images (existing API).
pub fn prepare_with_recipes(recipe: &Recipe, instance: &Instance, resolved_recipe_ref: &ResourceRef, revisions: &[ResolvedRecipeRevision]) -> Result<Plan> {
    prepare_with_recipes_and_images(recipe,instance,resolved_recipe_ref,revisions,&BTreeMap::new())
}
/// All resolved images keyed by composite_image_key; same native planner and image budgets.
pub fn prepare_with_recipes_and_images(recipe:&Recipe,instance:&Instance,resolved_recipe_ref:&ResourceRef,revisions:&[ResolvedRecipeRevision],images:&BTreeMap<String,crate::ResolvedImage>)->Result<Plan>{
    let expanded=lower_composite(recipe,instance,revisions)?;
    let mut plan = plan::prepare_with_images(&expanded,instance,resolved_recipe_ref,images)?;
    // Composite identity commits exact content-addressed workspace image pins and child record hashes.
    // No resolution-dependent data in recipe identity; source preparation is included in each pin scope.
    let expanded_generation=plan.identity.generation_sha256.clone();
    plan.identity = crate::identity::identify(recipe, instance, &BTreeMap::new());
    if !images.is_empty(){plan.identity.generation_sha256=crate::identity::sha256(format!("rw.pt.composite.images/1:{}:{}",plan.identity.generation_sha256,expanded_generation).as_bytes());}
    Ok(plan)
}
/// Offline metadata verification only: reconstruct range from the lowered direct encoder.
/// Does not decode images or certify a valid execution plan. Host rechecks exact sources on Save.
pub fn composite_bundle_metadata(recipe:&Recipe,instance:&Instance,revisions:&[ResolvedRecipeRevision])->Result<(String,BTreeMap<String,Option<crate::HeightRange>>)> {
    let expanded=lower_composite(recipe,instance,revisions)?;
    let ranges=expanded.outputs.iter().map(|o|Ok((o.id.clone(),crate::recipe_height_range(&expanded,&instance.overrides,&o.id)?))).collect::<Result<BTreeMap<_,_>>>()?;
    Ok((crate::identity::identify(recipe,instance,&BTreeMap::new()).recipe_sha256,ranges))
}
