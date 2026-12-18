//! BLOCK I-B internal PCS foundation. Domain adapters supply trusted descriptors and
//! exact endpoint maps. This is not a Recipe parser, persistence store, or runtime
//! admission path; /0.3 remains active until the /0.4 and Material /4 cutover.
use crate::contract::{error, parse, valid_id, Result};
use rw_expression_core::{Dimension, Quantity, evaluate, validate_ast, evaluate_math, validate_math_ast};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlRecord { pub control: Control }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Control { pub local: Local, pub source: Option<Source> }
#[derive(Clone, Debug, Deserialize)]
#[serde(tag="kind", rename_all="camelCase", deny_unknown_fields)]
// An empty struct variant (not a unit variant) makes Serde enforce
// deny_unknown_fields on {"kind":"default"} as well as literal values.
pub enum Local { Literal { value: Value }, Default {} }
#[derive(Clone, Debug, Deserialize)]
#[serde(tag="kind", rename_all="camelCase", deny_unknown_fields)]
pub enum Reference {
    Param { #[serde(rename="paramId")] param_id: String, component: Option<String> },
    Edge { #[serde(rename="nodeId")] node_id: String, #[serde(rename="portId")] port_id: String, component: Option<String> },
    Input { #[serde(rename="nodeId")] node_id: String, #[serde(rename="portId")] port_id: String, component: Option<String> },
}
#[derive(Clone, Debug, Deserialize)]
#[serde(tag="kind", rename_all="camelCase", deny_unknown_fields)]
pub enum Source {
    Param { #[serde(rename="paramId")] param_id: String, component: Option<String> },
    Edge { #[serde(rename="nodeId")] node_id: String, #[serde(rename="portId")] port_id: String, component: Option<String> },
    Input { #[serde(rename="nodeId")] node_id: String, #[serde(rename="portId")] port_id: String, component: Option<String> },
    Expr { language: String, ast: Value, refs: BTreeMap<String, Reference> },
    Components { items: BTreeMap<String, Source> },
}
/// Strict existing JSON reader rejects duplicate keys, null, size/depth overflow.
pub fn parse_control(json: &str) -> Result<ControlRecord> { parse(json) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Storage { Float, Integer, Boolean, Vec2, Vec3, IVec2, Color3, Color4 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantityKind { Scalar, Length, Angle, Count, Seed, Coverage, LinearColor, LinearColorComponent, Pixel, Boolean, Cycles, InstanceId, Ior, AbbeNumber, Luminance, FilmThickness, TransmissionScatter, RadiusScale, WorldDirection }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AtomType { storage: Storage, quantity: QuantityKind }
#[derive(Clone, Debug)]
pub struct Descriptor {
    pub storage: Storage,
    pub quantity: QuantityKind,
    /// Canonical PCS values: mm, deg, ratio, integer, linear RGB. Domain adapters
    /// must convert native radians/other storage units once at their boundary.
    pub default: Option<Value>,
    pub min: Option<Value>,
    pub max: Option<Value>,
}
impl Descriptor {
    fn components(&self) -> &'static [&'static str] { match self.storage {
        Storage::Vec2|Storage::IVec2=> &["x","y"], Storage::Vec3=> &["x","y","z"],
        Storage::Color3=> &["r","g","b"], Storage::Color4=> &["r","g","b","a"], _=> &[""],
    }}
    fn atom_type(&self, i: usize) -> AtomType {
        let storage=match self.storage {Storage::IVec2=>Storage::Integer,Storage::Vec2|Storage::Vec3|Storage::Color3|Storage::Color4=>Storage::Float,s=>s};
        let quantity=match self.storage {Storage::Color4 if i==3=>QuantityKind::Coverage,Storage::Color3|Storage::Color4=>QuantityKind::LinearColorComponent,_=>self.quantity};
        AtomType{storage,quantity}
    }
    fn check(&self, path: &str) -> Result<()> {
        use QuantityKind as Q; use Storage as S;
        let valid=match self.storage {
            S::Boolean=>self.quantity==Q::Boolean,
            S::Color3|S::Color4=>self.quantity==Q::LinearColor,
            S::Integer=>matches!(self.quantity,Q::Scalar|Q::Count|Q::Seed|Q::Pixel|Q::InstanceId),
            S::IVec2=>matches!(self.quantity,Q::Scalar|Q::Count|Q::Seed|Q::Pixel),
            S::Float=>matches!(self.quantity,Q::Scalar|Q::Length|Q::Angle|Q::Coverage|Q::LinearColorComponent|Q::Pixel|Q::Cycles|Q::Ior|Q::AbbeNumber|Q::Luminance|Q::FilmThickness|Q::TransmissionScatter|Q::RadiusScale),
            S::Vec2=>matches!(self.quantity,Q::Scalar|Q::Length|Q::Angle|Q::Coverage|Q::LinearColorComponent|Q::Pixel|Q::Cycles),
            S::Vec3=>matches!(self.quantity,Q::Scalar|Q::Length|Q::Angle|Q::Coverage|Q::LinearColorComponent|Q::Pixel|Q::TransmissionScatter|Q::RadiusScale|Q::WorldDirection),
        };
        if !valid {return Err(error("PCS_QUANTITY_MISMATCH",path,"unsupported descriptor storage/quantity"));}
        for bound in [&self.min,&self.max].into_iter().flatten(){
            let parts=self.parts(bound,path)?;
            for (i,b) in parts.iter().enumerate(){
                if b.is_null() && self.components().len()>1 {continue;}
                let n=b.as_f64().filter(|n|n.is_finite()).ok_or_else(||error("PCS_CONSTRAINT",path,"numeric bound required"))?;
                if self.atom_type(i).storage==S::Integer && n.fract()!=0. {return Err(error("PCS_CONSTRAINT",path,"integer bound required"));}
                if self.atom_type(i).storage==S::Boolean {return Err(error("PCS_CONSTRAINT",path,"boolean bound forbidden"));}
            }
        }
        for i in 0..self.components().len(){if let (Some(a),Some(b))=(self.bound(&self.min,i),self.bound(&self.max,i)){if a>b{return Err(error("PCS_CONSTRAINT",path,"min exceeds max"));}}}
        Ok(())
    }
    fn parts(&self, value:&Value, path:&str)->Result<Vec<Value>> {
        if self.components().len()==1 {return Ok(vec![value.clone()]);}
        value.as_array().filter(|v|v.len()==self.components().len()).cloned().ok_or_else(||error("PCS_TYPE_MISMATCH",path,"vector arity"))
    }
    fn bound(&self,b:&Option<Value>,i:usize)->Option<f64>{let b=b.as_ref()?;if self.components().len()==1{b.as_f64()}else{b.get(i)?.as_f64()}}
    fn check_atom(&self,i:usize,value:&Value,path:&str)->Result<Value>{
        let t=self.atom_type(i);
        if t.storage==Storage::Boolean {return value.as_bool().map(Value::Bool).ok_or_else(||error("PCS_TYPE_MISMATCH",path,"boolean required"));}
        let n=value.as_f64().filter(|v|v.is_finite()).ok_or_else(||error("PCS_TYPE_MISMATCH",path,"finite numeric value required"))?;
        if self.bound(&self.min,i).is_some_and(|b|n<b)||self.bound(&self.max,i).is_some_and(|b|n>b)||(t.quantity==QuantityKind::Coverage && !(0.0..=1.0).contains(&n))||(t.quantity==QuantityKind::InstanceId && !(1.0..=16384.0).contains(&n)) {return Err(error("PCS_CONSTRAINT",path,"value outside descriptor bounds"));}
        if t.storage==Storage::Integer {
            if n.fract()!=0.||n<(i32::MIN as f64)||n>(i32::MAX as f64){return Err(error("PCS_TYPE_MISMATCH",path,"exact i32 required"));}
            return Ok(Value::from(n as i32));
        }
        // Physical quantities have hard domains independent of editable parameter bounds.
        let native=n as f32;
        let hard_valid=match t.quantity{
            QuantityKind::Ior|QuantityKind::AbbeNumber=>n>0.0&&native>0.0,
            QuantityKind::Luminance|QuantityKind::FilmThickness=>n>=0.0&&(n==0.0||native>0.0),
            QuantityKind::TransmissionScatter|QuantityKind::RadiusScale=>(0.0..=1.0).contains(&n),
            _=>true,
        };
        if !hard_valid{return Err(error("PCS_CONSTRAINT",path,"value outside physical quantity domain"));}
        if !native.is_finite(){return Err(error("PCS_CONSTRAINT",path,"not representable as native f32"));}
        Ok(Value::from(if n==0. {0.}else{n}))
    }
    fn check_value(&self,value:&Value,path:&str)->Result<Vec<Value>>{
        let parts=self.parts(value,path)?.iter().enumerate().map(|(i,v)|self.check_atom(i,v,path)).collect::<Result<Vec<_>>>()?;
        if self.quantity==QuantityKind::WorldDirection {
            let norm2=parts.iter().map(|v|v.as_f64().expect("validated direction component").powi(2)).sum::<f64>();
            if (norm2-1.0).abs()>1e-8{return Err(error("PCS_CONSTRAINT",path,"explicit world direction must have unit length"));}
        }
        Ok(parts)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Endpoint {pub node_id:String,pub port_id:String}
// A module port is a namespace plus an independently bounded declaration ID.
// Do not truncate stable IDs or extend the ordinary node/parameter ID budget.
fn valid_port_id(s:&str)->bool{valid_id(s)||["parameter:","p."].iter().any(|prefix|s.strip_prefix(*prefix).is_some_and(valid_id))}
impl Endpoint {pub fn new(node:&str,port:&str)->Self{Self{node_id:node.into(),port_id:port.into()}}}
#[derive(Clone, Debug)]
pub struct Parameter { pub descriptor:Descriptor, pub public:bool, pub value:Value }
#[derive(Clone, Debug)]
pub struct Slot { pub descriptor:Descriptor, pub control:Control }
/// Ephemeral input projection, built from admitted domain data, never persisted.
/// Outputs map exact qualified identity-control outputs to their input endpoints.
/// Arithmetic controls can project their output through a typed expression slot.
#[derive(Default)]
pub struct Graph {
    pub parameters:BTreeMap<String,Parameter>,
    pub slots:BTreeMap<Endpoint,Slot>,
    pub outputs:BTreeMap<Endpoint,Endpoint>,
    /// Ephemeral, domain-authorized parameter bindings for scoped module calls.
    /// Never authored or accepted from a persisted document.
    pub parameter_bindings:BTreeMap<String,Endpoint>,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Owner { Param(String), Input(Endpoint) }
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Atom(Owner,usize);
impl Atom { fn path(&self)->String{match &self.0{Owner::Param(id)=>format!("/parameters/{id}/{}",self.1),Owner::Input(e)=>format!("/nodes/{}/inputs/{}/{}",e.node_id,e.port_id,self.1)}} }
#[derive(Clone)]
enum Task { Literal(Value), Ref {selected:Atom, deps:Vec<Atom>}, Expr {ast:Value, refs:BTreeMap<String,Atom>, math_node:bool} }
impl Task { fn dependencies(&self)->Vec<Atom>{match self{Self::Literal(_)=>vec![],Self::Ref{deps,..}=>deps.clone(),Self::Expr{refs,..}=>refs.values().cloned().collect()}} }
fn dimension(q:QuantityKind)->Option<Dimension>{match q {QuantityKind::Length=>Some(Dimension::Length),QuantityKind::Angle=>Some(Dimension::Angle),QuantityKind::Scalar|QuantityKind::Count|QuantityKind::Seed=>Some(Dimension::Scalar),_=>None}}
fn expression_refs(ast:&Value,path:&str,math_node:bool)->Result<BTreeSet<String>>{
    (if math_node{validate_math_ast(ast)}else{validate_ast(ast)}).map_err(|e|error("PCS_EXPRESSION_INVALID",path,e))?;
    fn visit(ast:&Value,out:&mut BTreeSet<String>)->bool{
        if let Some(t)=ast.get("type"){if !matches!(t.as_str(),Some("scalar"|"length"|"angle")){return false;}}
        if let Some(s)=ast.get("input").and_then(Value::as_str){out.insert(s.to_owned());}
        if let Some(a)=ast.get("args").and_then(Value::as_array){for x in a{if !visit(x,out){return false;}}}true
    }
    let mut out=BTreeSet::new();if !visit(ast,&mut out){return Err(error("PCS_EXPRESSION_INVALID",path,"invalid AST type"));}Ok(out)
}
impl Graph {
    fn descriptor(&self,o:&Owner)->Option<&Descriptor>{match o{Owner::Param(id)=>self.parameters.get(id).map(|p|&p.descriptor),Owner::Input(e)=>self.slots.get(e).map(|s|&s.descriptor)}}
    fn reference(&self,r:&Reference,path:&str)->Result<(Owner,Option<usize>)>{
        let (owner,component)=match r{
            Reference::Param{param_id,component}=>(Owner::Param(param_id.clone()),component),
            Reference::Input{node_id,port_id,component}=>(Owner::Input(Endpoint::new(node_id,port_id)),component),
            Reference::Edge{node_id,port_id,component}=>{
                let input=self.outputs.get(&Endpoint::new(node_id,port_id)).ok_or_else(||error("PCS_SOURCE_MISSING",path,"unknown Uniform output"))?;(Owner::Input(input.clone()),component)
            }
        };
        let d=self.descriptor(&owner).ok_or_else(||error("PCS_SOURCE_MISSING",path,"unknown Uniform endpoint"))?;
        if component.is_some()&&d.quantity==QuantityKind::WorldDirection{return Err(error("PCS_COMPONENT_CONFLICT",path,"world direction is an atomic frame value"));}
        let i=if let Some(c)=component {Some(d.components().iter().position(|x|!x.is_empty()&&*x==c.as_str()).ok_or_else(||error("PCS_COMPONENT_CONFLICT",path,"unknown component"))?)}else{None};
        Ok((owner,i))
    }
    fn task(&self,source:&Source,target:&Atom,whole:bool)->Result<Task>{
        let path=target.path(); let target_desc=self.descriptor(&target.0).expect("known target");let target_type=target_desc.atom_type(target.1);
        let r=match source{
            Source::Param{param_id,component}=>Reference::Param{param_id:param_id.clone(),component:component.clone()},
            Source::Edge{node_id,port_id,component}=>Reference::Edge{node_id:node_id.clone(),port_id:port_id.clone(),component:component.clone()},
            Source::Input{node_id,port_id,component}=>Reference::Input{node_id:node_id.clone(),port_id:port_id.clone(),component:component.clone()},
            Source::Components{..}=>return Err(error("PCS_COMPONENT_CONFLICT",path,"nested component source")),
            Source::Expr{language,ast,refs}=>{
                if language!="rw.quantity.ast/1"||whole&&target_desc.components().len()>1||target_type.storage==Storage::Boolean||dimension(target_type.quantity).is_none(){return Err(error("PCS_EXPRESSION_INVALID",path,"unsupported expression target or language"));}
                // Only ephemeral generated Math result slots may use the extended AST.
                // Authored expressions and Construction keep the original text grammar.
                let math_node=matches!(&target.0,Owner::Input(ep) if ep.port_id==control_ops::RESULT && self.outputs.values().any(|out|out==ep));
                let names=expression_refs(ast,&path,math_node)?;if names.len()!=refs.len()||!names.iter().all(|n|refs.contains_key(n)){return Err(error("PCS_EXPRESSION_INVALID",path,"reference table must match AST"));}
                let mut bindings=BTreeMap::new();
                for (alias,r) in refs {let (owner,component)=self.reference(r,&path)?;let d=self.descriptor(&owner).expect("validated reference");
                    let i=match component{Some(i)=>i,None if d.components().len()==1=>0,_=>return Err(error("PCS_TYPE_MISMATCH",&path,"expression needs scalar reference"))};
                    let t=d.atom_type(i);if dimension(t.quantity).is_none()||t.storage==Storage::Boolean{return Err(error("PCS_QUANTITY_MISMATCH",&path,"unsupported expression quantity"));}
                    bindings.insert(alias.clone(),Atom(owner,i));
                }
                return Ok(Task::Expr{ast:ast.clone(),refs:bindings,math_node});
            }
        };
        let (owner,component)=self.reference(&r,&path)?;let source_desc=self.descriptor(&owner).expect("validated reference");
        let (selected,deps)=if whole&&target_desc.components().len()>1 {
            if component.is_some()||source_desc.storage!=target_desc.storage||source_desc.quantity!=target_desc.quantity{return Err(error("PCS_TYPE_MISMATCH",path,"whole vector binding requires exact descriptor"));}
            (Atom(owner.clone(),target.1),(0..source_desc.components().len()).map(|i|Atom(owner.clone(),i)).collect())
        }else{
            let i=match component{Some(i)=>i,None if source_desc.components().len()==1=>0,_=>return Err(error("PCS_TYPE_MISMATCH",path,"scalar source required"))};
            let atom=Atom(owner,i);(atom.clone(),vec![atom])
        };
        let actual=source_desc.atom_type(selected.1);
        if target_type.storage!=actual.storage{return Err(error("PCS_TYPE_MISMATCH",path,"storage mismatch"));}
        if target_type.quantity!=actual.quantity{return Err(error("PCS_QUANTITY_MISMATCH",path,"quantity mismatch"));}
        Ok(Task::Ref{selected,deps})
    }
    /// Full-graph evaluation for native qualification. No mutation of authoring data.
    /// `remaining_edges` is supplied by the future domain planner from the existing
    /// aggregate graph/composite budget, never a new per-composite allowance.
    pub fn resolve(&self,overrides:&BTreeMap<String,Value>,remaining_edges:usize)->Result<BTreeMap<Endpoint,Value>>{
        self.resolve_counted(overrides,remaining_edges).map(|(values,_)|values)
    }
    pub(super) fn resolve_counted(&self,overrides:&BTreeMap<String,Value>,remaining_edges:usize)->Result<(BTreeMap<Endpoint,Value>,usize)>{
        if self.parameters.len()>128||self.slots.keys().map(|e|&e.node_id).chain(self.outputs.keys().map(|e|&e.node_id)).collect::<BTreeSet<_>>().len()>256||remaining_edges>1024{return Err(error("PCS_BUDGET","/controls","graph limit"));}
        let mut tasks=BTreeMap::new();
        let mut edges=0usize;
        for id in overrides.keys(){if !self.parameters.get(id).is_some_and(|p|p.public){return Err(error("PCS_OVERRIDE_PRIVATE",format!("/parameters/{id}"),"unknown or internal parameter"));}}
        for (id,ep) in &self.parameter_bindings {
            if !self.parameters.get(id).is_some_and(|p|!p.public)||!self.slots.contains_key(ep)||overrides.contains_key(id){return Err(error("PCS_SOURCE_MISSING","/controls","invalid scoped parameter binding"));}
        }
        for (id,p) in &self.parameters{
            let path=format!("/parameters/{id}");if !valid_id(id){return Err(error("PCS_SOURCE_MISSING",&path,"invalid parameter ID"));}
            p.descriptor.check(&path)?;p.descriptor.check_value(&p.value,&path)?;
            let values=p.descriptor.check_value(overrides.get(id).unwrap_or(&p.value),&path)?;
            for (i,v) in values.into_iter().enumerate(){
                let atom=Atom(Owner::Param(id.clone()),i);
                let task=if let Some(ep)=self.parameter_bindings.get(id){
                    let source=Source::Input{node_id:ep.node_id.clone(),port_id:ep.port_id.clone(),component:None};
                    let t=self.task(&source,&atom,true)?;
                    edges=edges.checked_add(t.dependencies().len()).ok_or_else(||error("PCS_BUDGET",&path,"edge overflow"))?;
                    if edges>remaining_edges{return Err(error("PCS_BUDGET",&path,"aggregate edge budget"));}t
                }else{Task::Literal(v)};
                tasks.insert(atom,task);
            }
        }
        for (ep,slot) in &self.slots{
            let path=format!("/nodes/{}/inputs/{}",ep.node_id,ep.port_id);if !valid_id(&ep.node_id)||!valid_port_id(&ep.port_id){return Err(error("PCS_SOURCE_MISSING",&path,"invalid endpoint ID"));}
            let d=&slot.descriptor;d.check(&path)?;
            let local=match &slot.control.local {Local::Literal{value}=>Some(d.check_value(value,&path)?),Local::Default {}=>None};
            let items=match &slot.control.source{Some(Source::Components{items})=>{
                if d.quantity==QuantityKind::WorldDirection||d.components().len()==1||items.is_empty()||items.keys().any(|k|!d.components().contains(&k.as_str())){return Err(error("PCS_COMPONENT_CONFLICT",&path,"invalid component set"));}Some(items)},_=>None};
            for (i,name) in d.components().iter().enumerate(){
                let atom=Atom(Owner::Input(ep.clone()),i);
                let source=if let Some(items)=items{items.get(*name)}else{slot.control.source.as_ref()};
                let task=if let Some(source)=source {self.task(source,&atom,items.is_none())?}else{
                    let value=if let Some(local)=&local{local[i].clone()}else{let default=d.default.as_ref().ok_or_else(||error("PCS_SOURCE_MISSING",atom.path(),"local default missing"))?;let parts=d.parts(default,&path)?;d.check_atom(i,&parts[i],&path)?};Task::Literal(value)
                };
                edges=edges.checked_add(task.dependencies().len()).ok_or_else(||error("PCS_BUDGET",atom.path(),"edge overflow"))?;
                if edges>remaining_edges{return Err(error("PCS_BUDGET",atom.path(),"aggregate edge budget"));}
                tasks.insert(atom,task);
            }
        }
        for (ep,target) in &self.outputs{if !valid_id(&ep.node_id)||!valid_port_id(&ep.port_id)||!self.slots.contains_key(target){return Err(error("PCS_SOURCE_MISSING","/controls/outputs","invalid output projection"));}}
        let mut reverse:BTreeMap<Atom,Vec<Atom>>=BTreeMap::new();let mut counts=BTreeMap::new();let mut ready=BTreeSet::new();
        for (atom,task) in &tasks {let deps=task.dependencies();
            let unique:BTreeSet<_>=deps.into_iter().collect();for dep in &unique{if !tasks.contains_key(dep){return Err(error("PCS_SOURCE_MISSING",atom.path(),"missing dependency"));}reverse.entry(dep.clone()).or_default().push(atom.clone());}
            counts.insert(atom.clone(),unique.len());if unique.is_empty(){ready.insert(atom.clone());}
        }
        let mut values:BTreeMap<Atom,Value>=BTreeMap::new();
        while let Some(atom)=ready.pop_first(){let task=&tasks[&atom];let d=self.descriptor(&atom.0).expect("known endpoint");let path=atom.path();
            let result=match task{Task::Literal(v)=>v.clone(),Task::Ref{selected,..}=>values[selected].clone(),Task::Expr{ast,refs,math_node}=>{
                let mut env=BTreeMap::new();for (alias,dep) in refs{let desc=self.descriptor(&dep.0).expect("known reference");let dim=dimension(desc.atom_type(dep.1).quantity).expect("validated quantity");let n=values[dep].as_f64().ok_or_else(||error("PCS_TYPE_MISMATCH",&path,"numeric expression reference"))?;let q=Quantity::new(n,dim).map_err(|e|error("PCS_EXPRESSION_INVALID",&path,e))?;env.insert(alias.clone(),q);}
                let q=(if *math_node{evaluate_math(ast,&env)}else{evaluate(ast,&env)}).map_err(|e|error("PCS_EXPRESSION_INVALID",&path,e))?;
                if Some(q.dimension)!=dimension(d.atom_type(atom.1).quantity){return Err(error("PCS_QUANTITY_MISMATCH",&path,"expression result dimension"));}Value::from(q.value)
            }};
            values.insert(atom.clone(),d.check_atom(atom.1,&result,&path)?);
            if let Some(children)=reverse.get(&atom){for child in children{let n=counts.get_mut(child).expect("known child");*n-=1;if *n==0{ready.insert(child.clone());}}}
        }
        if values.len()!=tasks.len(){let mut seen=BTreeMap::new();let mut path=Vec::new();let mut at=tasks.keys().find(|a|!values.contains_key(*a)).expect("unresolved atom").clone();loop{if let Some(start)=seen.insert(at.clone(),path.len()){path.push(at.path());return Err(error("PCS_CYCLE",at.path(),path[start..].join(" -> ")));}path.push(at.path());at=tasks[&at].dependencies().into_iter().filter(|x|!values.contains_key(x)).min().expect("unresolved dependency");}}
        // Whole-vector invariant must also hold after resolving a Module alias or
        // default, not only for the authored local and parameter declaration.
        let assemble=|owner:Owner,d:&Descriptor|{
            let mut parts=(0..d.components().len()).map(|i|values[&Atom(owner.clone(),i)].clone()).collect::<Vec<_>>();
            if parts.len()==1{parts.pop().expect("scalar")}else{Value::Array(parts)}
        };
        for (id,p) in &self.parameters{if p.descriptor.quantity==QuantityKind::WorldDirection{p.descriptor.check_value(&assemble(Owner::Param(id.clone()),&p.descriptor),&format!("/parameters/{id}"))?;}}
        let mut out=BTreeMap::new();
        for (ep,slot) in &self.slots{let value=assemble(Owner::Input(ep.clone()),&slot.descriptor);if slot.descriptor.quantity==QuantityKind::WorldDirection{slot.descriptor.check_value(&value,&format!("/nodes/{}/inputs/{}",ep.node_id,ep.port_id))?;}out.insert(ep.clone(),value);}
        Ok((out,edges))
    }
}

mod generator_adapter;
mod control_ops;
mod recipe_candidate;
mod domain_projection;
mod effective_identity;
mod revision_candidate;
mod composite_candidate;
mod authoring_candidate;
mod migration;
pub use migration::{migrate_recipe_candidate,MigratedRecipe};
pub use authoring_candidate::{candidate_editor_snapshot,candidate_editor_snapshot_with_revisions,prepare_recipe_edit_candidate,CandidateEditReceipt,ControlMutation,mutate_candidate_control,remap_candidate_control,set_candidate_parameter_default,rename_candidate_parameter};
pub use domain_projection::{parse_candidate_json, insert_candidate_parameter, insert_candidate_control_node, resolve_candidate_projection,candidate_control_input_descriptor,candidate_control_output_descriptor,candidate_reference_component_descriptor,candidate_parameter_declaration};
pub use recipe_candidate::{prepare_recipe_candidate, prepare_recipe_candidate_with_identity, prepare_recipe_candidate_with_revisions, shape_example, RECIPE_CANDIDATE_SCHEMA};
pub use effective_identity::{CandidatePlan, CandidateIdentity};
pub use revision_candidate::{ResolvedPcsRecipeRevision,standalone_generator_interface};
pub(crate) use revision_candidate::standalone_generator_public_descriptor;

#[cfg(test)]
mod tests;
