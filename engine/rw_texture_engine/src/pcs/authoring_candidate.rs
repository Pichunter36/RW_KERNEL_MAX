//! Pure, candidate-only authoring transactions for Generator /0.4.
//! The caller owns the document/history and must compare the exact before
//! digest AND its current session/revision before committing a receipt.
//! No writes, IPC, resource registration, or second expression evaluator.
use super::*;
use crate::{contract::{Instance, ResourceRef}, identity::sha256};
use serde_json::json;

#[derive(Deserialize)]
#[serde(rename_all="camelCase", deny_unknown_fields)]
struct EditRequest {
    expected_document_sha256: String,
    command: Command,
}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct InsertConnection {source_node_id:String,source_port_id:String,target_port_id:String}
#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct InsertDestination {target_node_id:String,target_port_id:String,source_port_id:String}
#[derive(Deserialize)]
#[serde(tag="kind", rename_all="camelCase", deny_unknown_fields)]
enum Command {
    CopySelection {
        #[serde(rename="nodeIds")] node_ids: BTreeMap<String,String>,
        #[serde(default,rename="internalParameterIds")] internal_parameter_ids: BTreeMap<String,String>,
        #[serde(default,rename="positionOffset")] position_offset: Option<[f64;2]>,
    },
    PasteSelection {
        #[serde(rename="sourceRecipe")] source_recipe:Value,
        #[serde(rename="nodeIds")] node_ids:BTreeMap<String,String>,
        position:[f64;2],
    },
    InsertControl {
        #[serde(rename="nodeId")] node_id:String,
        op:String,
        position:[f64;2],
        #[serde(default,rename="connectFrom")] connect_from:Option<InsertConnection>,
        #[serde(default,rename="connectTo")] connect_to:Option<InsertDestination>,
    },
    InsertSpatial {
        #[serde(rename="nodeId")] node_id:String,
        op:String,
        position:[f64;2],
        #[serde(default,rename="connectFrom")] connect_from:Option<InsertConnection>,
        #[serde(default,rename="connectTo")] connect_to:Option<InsertDestination>,
    },
    InsertModule {
        #[serde(rename="nodeId")] node_id:String,
        #[serde(rename="revisionKey")] revision_key:String,
        position:[f64;2],
        #[serde(default,rename="connectFrom")] connect_from:Option<InsertConnection>,
        #[serde(default,rename="connectTo")] connect_to:Option<InsertDestination>,
    },
    RepinModule {
        #[serde(rename="nodeId")] node_id:String,
        #[serde(rename="expectedRevisionKey")] expected_revision_key:String,
        #[serde(rename="revisionKey")] revision_key:String,
    },
    ExpandModule { #[serde(rename="nodeId")] node_id:String },
    ExtractModule {
        #[serde(rename="nodeIds")] node_ids:Vec<String>,
        #[serde(rename="moduleId")] module_id:String,
        name:String,
        #[serde(rename="callId")] call_id:String,
        position:[f64;2],
        #[serde(default,rename="revisionKey")] revision_key:Option<String>,
    },
    SetInterface {
        direction:String,
        #[serde(rename="portId")] port_id:String,
        // Omitted declaration removes the port. Explicit JSON null is forbidden by the strict reader.
        #[serde(default)] declaration:Option<Value>,
    },
    RenameInterface {
        direction:String,
        #[serde(rename="portId")] port_id:String,
        #[serde(rename="newPortId")] new_port_id:String,
    },
    InsertOutput {
        #[serde(rename="outputId")] output_id:String,
        semantic:String,
        encoding:String,
        #[serde(rename="sourceNodeId")] source_node_id:String,
        #[serde(rename="sourcePortId")] source_port_id:String,
    },
    RemoveSelection {
        #[serde(rename="ids")] ids:Vec<String>,
    },
    DisconnectSpatial {
        #[serde(rename="nodeId")] node_id:String,
        #[serde(rename="portId")] port_id:String,
    },
    ConnectSpatial {
        #[serde(rename="nodeId")] node_id:String,
        #[serde(rename="portId")] port_id:String,
        #[serde(rename="sourceNodeId")] source_node_id:String,
        #[serde(rename="sourcePortId")] source_port_id:String,
    },
    ReplaceSource {
        #[serde(rename="nodeId")] node_id:String,
        #[serde(rename="portId")] port_id:String,
        source:Value,
    },
    ExposeParameter {
        #[serde(rename="nodeId")] node_id:String,
        #[serde(rename="portId")] port_id:String,
        #[serde(rename="paramId")] param_id:String,
        public:bool,
    },
    MakeLocalCurrent {
        #[serde(rename="nodeId")] node_id:String,
        #[serde(rename="portId")] port_id:String,
    },
    SetLocal {
        #[serde(rename="nodeId")] node_id:String,
        #[serde(rename="portId")] port_id:String,
        local:Value,
    },
    SetParameterVisibility {
        #[serde(rename="paramId")] param_id:String,
        public:bool,
    },
    SetParameterDefault {
        #[serde(rename="paramId")] param_id:String,
        value:Value,
    },
    RenameParameter {
        #[serde(rename="paramId")] param_id:String,
        #[serde(rename="newParamId")] new_param_id:String,
    },
    Disconnect {
        #[serde(rename="nodeId")] node_id:String,
        #[serde(rename="portId")] port_id:String,
        component:Option<String>,
    },
}

#[derive(Debug,serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct CandidateEditReceipt {
    pub before_sha256:String,
    pub after_sha256:String,
    /// Exact bytes for the caller's single history transaction.
    pub document_json:String,
    pub effective_before_sha256:String,
    pub effective_after_sha256:String,
    /// Retained references outside the copied selection, not newly cloned IDs.
    /// The UI must disclose these when offering an Independent Copy.
    pub retained_references:Vec<String>,
    pub editor_view:Value,
    #[serde(skip_serializing_if="Option::is_none")]
    pub extracted_module:Option<Value>,
}
fn invalid(path:&str,msg:impl Into<String>)->crate::Diagnostic {error("PCS_EDIT_INVALID",path,msg)}
fn object<'a>(v:&'a mut Value,path:&str)->Result<&'a mut serde_json::Map<String,Value>>{
    v.as_object_mut().ok_or_else(||invalid(path,"expected object"))
}
fn id(v:&Value)->Result<String>{v.get("id").and_then(Value::as_str).map(str::to_owned).ok_or_else(||invalid("/id","missing ID"))}

struct Remap<'a> {
    nodes:&'a BTreeMap<String,String>,
    params:&'a BTreeMap<String,String>,
    used_params:BTreeSet<String>,
    retained:BTreeSet<String>,
}
impl Remap<'_> {
    fn reference(&mut self,v:&mut Value)->Result<()> {
        // Deserialization enforces the existing exact reference grammar; never
        // recursively replace arbitrary text/AST aliases/labels/port IDs.
        let r:Reference=domain_projection::from_value(v.clone(),"/copy/reference")?;
        match r {
            Reference::Param{param_id,..}=>{
                self.used_params.insert(param_id.clone());
                if let Some(new)=self.params.get(&param_id){v["paramId"]=json!(new);}
                else {self.retained.insert(format!("parameter:{param_id}"));}
            },
            Reference::Edge{node_id,port_id,..}|Reference::Input{node_id,port_id,..}=>{
                if let Some(new)=self.nodes.get(&node_id){v["nodeId"]=json!(new);}
                else {self.retained.insert(format!("node:{node_id}:{port_id}"));}
            },
        }
        Ok(())
    }
    fn source(&mut self,v:&mut Value)->Result<()> {
        let s:Source=domain_projection::from_value(v.clone(),"/copy/source")?;
        match s {
            Source::Param{..}|Source::Edge{..}|Source::Input{..}=>self.reference(v),
            Source::Expr{..}=>{
                for r in object(&mut v["refs"],"/copy/refs")?.values_mut(){self.reference(r)?;} Ok(())
            },
            Source::Components{..}=>{
                for s in object(&mut v["items"],"/copy/components")?.values_mut(){self.source(s)?;} Ok(())
            },
        }
    }
    fn field_fallbacks(&mut self,node:&mut Value)->Result<()> {
        if let Some(stacks)=node.get_mut("fieldFallbacks"){
            for stack in object(stacks,"/fieldFallbacks")?.values_mut(){
                for edge in stack.as_array_mut().ok_or_else(||invalid("/fieldFallbacks","stack required"))?{self.input(edge)?;}
            }
        }Ok(())
    }
    fn input(&mut self,v:&mut Value)->Result<()> {
        if let Some(c)=v.get_mut("control"){
            if let Some(s)=c.get_mut("source"){self.source(s)?;}
        }else if let Some(n)=v.get("node").and_then(Value::as_str).map(str::to_owned){
            let port=v.get("port").and_then(Value::as_str).ok_or_else(||invalid("/copy/input","missing source port"))?;
            if let Some(new)=self.nodes.get(&n){v["node"]=json!(new);}
            else {self.retained.insert(format!("node:{n}:{port}"));}
        }else if let Some(d)=v.get("dependency").and_then(Value::as_str){
            // Same immutable internal revision; do not rewrite or clone the pin.
            self.retained.insert(format!("dependency:{d}"));
        }else if v.get("param").is_some(){return Err(invalid("/copy/input","legacy field parameter unsupported"));}
        Ok(())
    }
}
/// Shared typed remapping for a retained Control record in either domain.
/// The domain caller owns declaration/ID admission and final graph validation.
pub fn remap_candidate_control(record:&mut Value,nodes:&BTreeMap<String,String>,params:&BTreeMap<String,String>)->Result<(BTreeSet<String>,BTreeSet<String>)>{
    let _:ControlRecord=domain_projection::from_value(record.clone(),"/copy/control")?;
    let mut remap=Remap{nodes,params,used_params:BTreeSet::new(),retained:BTreeSet::new()};
    remap.input(record)?;
    Ok((remap.used_params,remap.retained))
}
/// Only edit the control record; actual domain admission remains authoritative.
/// Using one operation grammar prevents Generator and Material from diverging.
#[derive(Clone,Debug,Deserialize)]
#[serde(tag="kind",rename_all="camelCase",deny_unknown_fields)]
pub enum ControlMutation {
    ReplaceSource{source:Value},
    Disconnect{component:Option<String>},
    SetLocal{local:Value},
    MakeLocalCurrent{value:Value},
}
pub fn mutate_candidate_control(record:&mut Value,mutation:ControlMutation)->Result<()> {
    let _:ControlRecord=domain_projection::from_value(record.clone(),"/edit/control")?;
    let c=object(&mut record["control"],"/edit/control")?;
    match mutation{
        ControlMutation::ReplaceSource{source}=>{
            let _:Source=domain_projection::from_value(source.clone(),"/edit/source")?;
            c.insert("source".into(),source);
        },
        ControlMutation::Disconnect{component}=>{
            if let Some(component)=component{
                let s=c.get_mut("source").ok_or_else(||invalid("/edit/source","not connected"))?;
                if s["kind"].as_str()!=Some("components"){return Err(invalid("/edit/source","component disconnect requires component sources"));}
                let items=object(&mut s["items"],"/edit/components")?;
                if items.remove(&component).is_none(){return Err(invalid("/edit/components","component not connected"));}
                if items.is_empty(){c.remove("source");}
            }else if c.remove("source").is_none(){return Err(invalid("/edit/source","not connected"));}
        },
        ControlMutation::MakeLocalCurrent{value}=>{
            if !c.contains_key("source"){return Err(invalid("/edit/source","not connected"));}
            let local=json!({"kind":"literal","value":value});
            let _:Local=domain_projection::from_value(local.clone(),"/edit/local")?;
            c.insert("local".into(),local);c.remove("source");
        },
        ControlMutation::SetLocal{local}=>{
            let _:Local=domain_projection::from_value(local.clone(),"/edit/local")?;
            c.insert("local".into(),local);
        },
    }
    Ok(())
}
pub fn set_candidate_parameter_default(parameters:&mut Value,param_id:&str,value:Value)->Result<()> {
    let p=parameters.as_array_mut().and_then(|a|a.iter_mut().find(|p|p["id"].as_str()==Some(param_id))).ok_or_else(||invalid("/edit/parameters","unknown parameter"))?;
    let mut candidate=p.clone();candidate["default"]=value;
    // Check the declaration even if an instance override shadows this default.
    domain_projection::parameter(candidate.clone(),&BTreeMap::new())?;
    *p=candidate;
    Ok(())
}
/// Rename only a declaration; domain callers remap typed references and validate
/// their complete candidate before returning any authoring receipt.
pub fn rename_candidate_parameter(parameters:&mut Value,old:&str,new:&str)->Result<()> {
    if old==new||!valid_id(new){return Err(invalid("/parameters","fresh valid parameter ID required"));}
    let rows=parameters.as_array_mut().ok_or_else(||invalid("/parameters","array required"))?;
    if rows.iter().any(|p|p["id"].as_str()==Some(new)){return Err(invalid("/parameters","parameter ID collision"));}
    let p=rows.iter_mut().find(|p|p["id"].as_str()==Some(old)).ok_or_else(||invalid("/parameters","unknown parameter"))?;
    let mut renamed=p.clone();renamed["id"]=json!(new);
    domain_projection::parameter(renamed.clone(),&BTreeMap::new())?;*p=renamed;Ok(())
}
fn rename_parameter(doc:&mut Value,old:&str,new:&str)->Result<()> {
    for key in ["nodes","outputs","compositeInputs","compositeExports"] {
        if doc[key].as_array().is_some_and(|a|a.iter().any(|p|p["id"].as_str()==Some(new))){return Err(invalid("/parameters","ID collision"));}
    }
    rename_candidate_parameter(&mut doc["parameters"],old,new)?;
    let params=BTreeMap::from([(old.to_owned(),new.to_owned())]);let nodes=BTreeMap::new();
    let mut remap=Remap{nodes:&nodes,params:&params,used_params:BTreeSet::new(),retained:BTreeSet::new()};
    for n in doc["nodes"].as_array_mut().ok_or_else(||invalid("/nodes","array required"))? {
        for v in object(&mut n["inputs"],"/inputs")?.values_mut(){remap.input(v)?;}
    }
    if let Some(order)=doc.get_mut("presentation").and_then(|p|p.get_mut("parameterOrder")).and_then(Value::as_array_mut){
        for id in order{if id.as_str()==Some(old){*id=json!(new);}}
    }
    Ok(())
}
fn copy_selection(doc:&mut Value,nodes:&BTreeMap<String,String>,params:&BTreeMap<String,String>,offset:Option<[f64;2]>)->Result<Vec<String>>{
    if nodes.is_empty()||nodes.len()>256||params.len()>128{return Err(invalid("/copy","empty or oversized selection"));}
    let originals=doc["nodes"].as_array().ok_or_else(||invalid("/nodes","array required"))?.clone();
    let declarations=doc["parameters"].as_array().ok_or_else(||invalid("/parameters","array required"))?.clone();
    let node_ids=originals.iter().map(id).collect::<Result<BTreeSet<_>>>()?;
    let param_ids=declarations.iter().map(id).collect::<Result<BTreeSet<_>>>()?;
    let output_ids=doc["outputs"].as_array().ok_or_else(||invalid("/outputs","array required"))?.iter().map(id).collect::<Result<BTreeSet<_>>>()?;
    let mut occupied=node_ids.union(&param_ids).cloned().collect::<BTreeSet<_>>();
    occupied.extend(output_ids);
    for (map,existing) in [(nodes,&node_ids),(params,&param_ids)]{
        for (old,new) in map {
            if !existing.contains(old)||!valid_id(new)||!occupied.insert(new.clone()){
                return Err(invalid("/copy","unknown source or non-fresh target ID"));
            }
        }
    }
    // An external composite input supplies the original target, not the copy.
    // Never silently duplicate public interface or substitute an implicit default.
    if doc.get("compositeInputs").and_then(Value::as_array).is_some_and(|a|a.iter().any(|p|p["target"]["node"].as_str().is_some_and(|n|nodes.contains_key(n)))){
        return Err(invalid("/copy","selection contains composite interface target; explicit interface remap required"));
    }
    let mut remap=Remap{nodes,params,used_params:BTreeSet::new(),retained:BTreeSet::new()};
    let mut copies=Vec::new();
    for mut n in originals {
        let old=id(&n)?;
        if let Some(new)=nodes.get(&old){
            for v in object(&mut n["inputs"],"/copy/inputs")?.values_mut(){remap.input(v)?;}
            remap.field_fallbacks(&mut n)?;
            n["id"]=json!(new); copies.push(n);
        }
    }
    let mut new_parameters=Vec::new();
    for mut p in declarations {
        let old=id(&p)?;
        if let Some(new)=params.get(&old){
            if p["visibility"].as_str()!=Some("internal")||!remap.used_params.contains(&old){
                return Err(invalid("/copy/parameters","only referenced internal declarations can be cloned"));
            }
            p["id"]=json!(new);new_parameters.push(p);
        }
    }
    // Presentation is copied without changing identities of original nodes.
    if let Some(p)=doc.get_mut("presentation"){
        if let Some(positions)=p.get_mut("nodePositions"){
            let positions=object(positions,"/presentation/nodePositions")?;
            for (old,new) in nodes {
                if let Some(v)=positions.get(old).cloned(){
                    let xy:[f64;2]=domain_projection::from_value(v,"/presentation/nodePositions")?;
                    let d=offset.unwrap_or([0.,0.]); let pos=[xy[0]+d[0],xy[1]+d[1]];
                    if pos.iter().any(|v|!v.is_finite()||v.abs()>10_000_000.){return Err(invalid("/presentation/nodePositions","invalid copied position"));}
                    positions.insert(new.clone(),json!(pos));
                }
            }
        }
        if let Some(labels)=p.get_mut("nodeLabels"){
            let labels=object(labels,"/presentation/nodeLabels")?;
            for (old,new) in nodes{if let Some(v)=labels.get(old).cloned(){labels.insert(new.clone(),v);}}
        }
        if let Some(order)=p.get_mut("parameterOrder"){
            let order=order.as_array_mut().ok_or_else(||invalid("/presentation/parameterOrder","array required"))?;
            order.extend(new_parameters.iter().map(|p|p["id"].clone()));
        }
    }
    doc["nodes"].as_array_mut().expect("validated array").extend(copies);
    doc["parameters"].as_array_mut().expect("validated array").extend(new_parameters);
    Ok(remap.retained.into_iter().collect())
}
// Cross-document paste is an independent authored copy, not a graph transform.
// Never bind to a same-named foreign node or parameter. Clone used declarations
// as private values; resolve exact pins in the destination project before use.
fn paste_selection(doc:&mut Value,source:&Value,nodes:&BTreeMap<String,String>,position:[f64;2],instance:&Instance,reference:&ResourceRef,revisions:&[ResolvedPcsRecipeRevision])->Result<Vec<String>>{
    if nodes.is_empty()||nodes.len()>256||source["schema"]!=RECIPE_CANDIDATE_SCHEMA||source["tile"]!=doc["tile"]||!instance.overrides.is_empty(){return Err(invalid("/paste","requires a bounded PCS selection and matching Tile/Boundary, without instance overrides"));}
    let mut source_context=instance.clone();
    source_context.bake.outputs=source["outputs"].as_array().ok_or_else(||invalid("/paste/outputs","array required"))?.iter().map(id).collect::<Result<Vec<_>>>()?;
    recipe_candidate::prepare_edit_plan(&source.to_string(),&source_context,reference,revisions)?;
    let originals=source["nodes"].as_array().ok_or_else(||invalid("/paste/nodes","array required"))?;
    if nodes.keys().any(|old|!originals.iter().any(|n|n["id"]==old.as_str())){return Err(invalid("/paste/nodes","unknown source node"));}
    if source.get("compositeInputs").and_then(Value::as_array).is_some_and(|a|a.iter().any(|p|p["target"]["node"].as_str().is_some_and(|n|nodes.contains_key(n)))){return Err(invalid("/paste","selection contains a Module interface target"));}
    let mut occupied=BTreeSet::new();
    for key in ["nodes","parameters","outputs"]{for row in doc[key].as_array().ok_or_else(||invalid("/paste","array required"))?{occupied.insert(id(row)?);}}
    for new in nodes.values(){if !valid_id(new)||!occupied.insert(new.clone()){return Err(invalid("/paste/nodes","non-fresh destination ID"));}}
    let nonce=sha256(json!(nodes).to_string().as_bytes());
    let mut params=BTreeMap::new();
    for p in source["parameters"].as_array().ok_or_else(||invalid("/paste/parameters","array required"))?{
        let old=id(p)?;let new=format!("p_{}",&sha256(format!("{nonce}/{old}").as_bytes())[..62]);
        if !occupied.insert(new.clone()){return Err(invalid("/paste/parameters","parameter ID collision"));}
        params.insert(old,new);
    }
    let selected=originals.iter().filter(|n|n["id"].as_str().is_some_and(|id|nodes.contains_key(id))).collect::<Vec<_>>();
    let source_positions=selected.iter().enumerate().map(|(i,n)|{
        let old=n["id"].as_str().unwrap();
        match source["presentation"]["nodePositions"].get(old){Some(v)=>domain_projection::from_value::<[f64;2]>(v.clone(),"/paste/position"),None=>Ok([i as f64*220.,0.])}
    }).collect::<Result<Vec<_>>>()?;
    let origin=[source_positions.iter().map(|p|p[0]).fold(f64::INFINITY,f64::min),source_positions.iter().map(|p|p[1]).fold(f64::INFINITY,f64::min)];
    let mut remap=Remap{nodes,params:&params,used_params:BTreeSet::new(),retained:BTreeSet::new()};
    for (original,xy) in selected.into_iter().zip(source_positions){
        let old=id(original)?;let new=&nodes[&old];let mut node=original.clone();node["id"]=json!(new);
        for v in object(&mut node["inputs"],"/paste/inputs")?.values_mut(){
            // Direct recipe pins are the only PCS dependencies. Re-key the
            // local alias, never the immutable revision or its record.
            if let Some(dep)=v.get("dependency").and_then(Value::as_str){
                let alias=module_transform::transfer_pin(doc,source,dep,revisions)?;*v=json!({"dependency":alias});
            }else{remap.input(v)?;}
        }
        remap.field_fallbacks(&mut node)?;
        if !remap.retained.is_empty(){return Err(invalid("/paste","selection has external node references; include upstream nodes"));}
        insert_node(doc,new,node,[position[0]+xy[0]-origin[0],position[1]+xy[1]-origin[1]])?;
        if let Some(label)=source["presentation"]["nodeLabels"].get(&old){if doc["presentation"].get("nodeLabels").is_none(){doc["presentation"]["nodeLabels"]=json!({});}object(&mut doc["presentation"]["nodeLabels"],"/paste/labels")?.insert(new.clone(),label.clone());}
    }
    let mut added=Vec::new();
    for p in source["parameters"].as_array().unwrap(){let old=id(p)?;if remap.used_params.contains(&old){let mut decl=p.clone();decl["id"]=json!(params[&old]);decl["visibility"]=json!("internal");added.push(decl);}}
    if let Some(order)=doc.get_mut("presentation").and_then(|p|p.get_mut("parameterOrder")).and_then(Value::as_array_mut){order.extend(added.iter().map(|p|p["id"].clone()));}
    doc["parameters"].as_array_mut().unwrap().extend(added);
    Ok(Vec::new())
}
fn insert_node(doc:&mut Value,node:&str,new:Value,position:[f64;2])->Result<()> {
    if !valid_id(node)||!position.iter().all(|v|v.is_finite()&&v.abs()<=10_000_000.)||["nodes","parameters","outputs"].iter().any(|key|doc[*key].as_array().is_some_and(|a|a.iter().any(|n|n["id"].as_str()==Some(node)))) {
        return Err(invalid("/nodes","invalid or occupied node ID/position"));
    }
    doc["nodes"].as_array_mut().ok_or_else(||invalid("/nodes","array required"))?.push(new);
    if doc.get("presentation").is_none(){doc["presentation"]=json!({});}
    if doc["presentation"].get("nodePositions").is_none(){doc["presentation"]["nodePositions"]=json!({});}
    object(&mut doc["presentation"]["nodePositions"],"/presentation/nodePositions")?.insert(node.into(),json!(position));
    Ok(())
}
/// Only qualified spatial edges in this authoring slice. Existing native
/// planning validates topology and cycles, including the retained local value.
fn call_interface(doc:&Value,n:&Value,revisions:&[ResolvedPcsRecipeRevision])->Result<crate::composite::CompositeInterface>{
    let key=n["inputs"]["recipe"]["dependency"].as_str().and_then(|d|doc["dependencies"][d]["ref"]["resourceUid"].as_str()).and_then(|s|s.strip_prefix("workspace_recipe_revision_")).ok_or_else(||invalid("/dependencies","exact call pin required"))?;
    revisions.iter().find(|r|r.key()==key).ok_or_else(||invalid("/dependencies","unresolved exact call"))?.composite_interface()
}
fn connect_spatial(doc:&mut Value,node:&str,port:&str,from:&str,from_port:&str,revisions:&[ResolvedPcsRecipeRevision])->Result<()> {
    use crate::{registry,contract::Input};
    let path="/edit/spatial";
    if node==from{return Err(invalid(path,"self connection"));}
    let nodes=doc["nodes"].as_array().ok_or_else(||invalid(path,"node array required"))?;
    let source=nodes.iter().find(|n|n["id"].as_str()==Some(from)).ok_or_else(||invalid(path,"unknown source"))?;
    let source_op=source["op"].as_str().unwrap_or("");
    // A native control output may feed an exact qualified local Field
    // socket. Preserve the existing edge grammar and retained literal;
    // the same PCS graph validates quantity, active source and cycles.
    let module_uniform=if source_op==crate::COMPOSITE_CALL {
        module_transform::call_uniform_export(doc,from,from_port,revisions)?
    }else{None};
    if from_port=="out"&&source_op.starts_with("control.")||module_uniform.is_some() {
        let source_op=source_op.to_owned();
        if let Some(index)=nodes.iter().position(|n|n["id"].as_str()==Some(node)){
            let target=&nodes[index];
            let op=target["op"].as_str().unwrap_or("");
            let ty=registry::signature(op).and_then(|s|s.inputs.iter().find(|p|p.id==port)).ok_or_else(||invalid(path,"unknown broadcast target port"))?.ty.as_str();
            let d=recipe_candidate::broadcast_descriptor(op,port,ty,path)?;
            let compatible=if let Some(export)=&module_uniform{
                export["type"].as_str()==Some(generator_adapter::storage_type(d.storage))&&export["quantity"].as_str().is_some_and(|q|q.eq_ignore_ascii_case(&format!("{:?}",d.quantity)))
            }else{
                let src=control_ops::output_descriptor(&source_op).ok_or_else(||invalid(path,"unknown Uniform output"))?;
                src.storage==d.storage&&src.quantity==d.quantity
            };
            if !compatible{return Err(invalid(path,"incompatible Uniform broadcast quantity"));}
            if target["fieldFallbacks"].get(port).is_some(){return Err(invalid(path,"restore retained Field stack before connecting a Uniform broadcast"));}
            let mut next=json!({"node":from,"port":from_port});
            let inputs=object(&mut doc["nodes"][index]["inputs"],path)?;
            if let Some(old)=inputs.get(port){
                match domain_projection::from_value::<Input>(old.clone(),path)? {
                    Input::Literal{value}=>next["local"]=json!({"value":value}),
                    Input::Edge{..}=>{if let Some(local)=old.get("local"){next["local"]=local.clone();}},
                    _=>return Err(invalid(path,"unsupported retained broadcast input")),
                }
            }
            inputs.insert(port.into(),next);return Ok(());
        }
        // Declared Output is a different explicitly typed consumer.
        if port!="source"{return Err(invalid(path,"Uniform requires a qualified local Field input or admitted direct control Output"));}
        let out=doc["outputs"].as_array_mut().and_then(|a|a.iter_mut().find(|o|o["id"].as_str()==Some(node))).ok_or_else(||invalid(path,"unknown output"))?;
        let specs=if let Some(export)=module_uniform {
            match (export["type"].as_str(),export["quantity"].as_str()){
                (Some("U.float"),Some("scalar"))=>control_ops::direct_output_specs_for(Storage::Float,QuantityKind::Scalar),
                (Some("U.color3"),Some("linearColor"))=>control_ops::direct_output_specs_for(Storage::Color3,QuantityKind::LinearColor),
                _=>vec![],
            }
        }else{control_ops::direct_output_specs(&source_op)};
        if !specs.iter().any(|(s,e)|out["semantic"]==*s&&out["encoding"]==*e){return Err(invalid(path,"incompatible Uniform Output"));}
        out["source"]=json!({"node":from,"port":from_port});return Ok(());
    }
    let signatures=crate::authoring::authoring_registry();
    let src=if source_op==crate::COMPOSITE_CALL{call_interface(doc,source,revisions)?.outputs.iter().find(|p|p.id==from_port).ok_or_else(||invalid(path,"unknown module output"))?.ty.as_str()}
    else if from_port=="field" {
        control_ops::value_field(source_op).map(|(_,ty)|ty).ok_or_else(||invalid(path,"unknown Value field output"))?
    }else{
        signatures.iter().find(|s|s.id==source_op).and_then(|s|s.outputs.iter().find(|p|p.id==from_port)).ok_or_else(||invalid(path,"unknown spatial output"))?.ty.as_str()
    };
    if !(src.starts_with("F.")||matches!(src,"S.shape2"|"S.instances2")){return Err(invalid(path,"spatial source required"));}
    let edge=|to:&str|->Result<Value>{
        let conversion=crate::authoring::conversion_policy(src,to);
        if !crate::authoring::connection_valid(src,to,conversion.as_ref()){return Err(invalid(path,"incompatible spatial connection"));}
        let mut v=json!({"node":from,"port":from_port});
        if let Some(c)=conversion{v["conversion"]=json!(c);}
        Ok(v)
    };
    if let Some(index)=nodes.iter().position(|n|n["id"].as_str()==Some(node)){
        let ty=if nodes[index]["op"]==crate::COMPOSITE_CALL{call_interface(doc,&nodes[index],revisions)?.inputs.iter().find(|p|p.id==port).ok_or_else(||invalid(path,"unknown module input"))?.ty.as_str()}else{registry::signature(nodes[index]["op"].as_str().unwrap_or("")).and_then(|s|s.inputs.iter().find(|p|p.id==port)).ok_or_else(||invalid(path,"unknown target port"))?.ty.as_str()};
        let mut next=edge(ty)?;
        let inputs=object(&mut doc["nodes"][index]["inputs"],path)?;
        if let Some(old)=inputs.get(port){
            match domain_projection::from_value::<Input>(old.clone(),path)? {
                Input::Literal{value}=>next["local"]=json!({"value":value}),
                Input::Edge{..}=>{if let Some(local)=old.get("local"){next["local"]=local.clone();}},
                _=>return Err(invalid(path,"unsupported retained spatial input")),
            }
        }
        inputs.insert(port.into(),next);
    }else{
        let out=doc["outputs"].as_array_mut().and_then(|a|a.iter_mut().find(|o|o["id"].as_str()==Some(node))).ok_or_else(||invalid(path,"unknown output"))?;
        if port!="source"{return Err(invalid(path,"unknown output port"));}
        let ty=crate::plan::output_field_type(out["semantic"].as_str().unwrap_or(""),out["encoding"].as_str().unwrap_or("")).ok_or_else(||invalid(path,"output type mismatch"))?;
        out["source"]=edge(ty)?;
    }
    Ok(())
}
fn connect_inserted(doc:&mut Value,node:&str,from:Option<InsertConnection>,to:Option<InsertDestination>,revisions:&[ResolvedPcsRecipeRevision])->Result<()> {
    let (source,source_port,target,target_port)=match (from,to){
        (None,None)=>return Ok(()),
        (Some(c),None)=>(c.source_node_id,c.source_port_id,node.to_owned(),c.target_port_id),
        (None,Some(c))=>(node.to_owned(),c.source_port_id,c.target_node_id,c.target_port_id),
        (Some(_),Some(_))=>return Err(invalid("/insert","choose one wire direction")),
    };
    if source==target{return Err(invalid("/insert","self connection"));}
    let uniform=doc["nodes"].as_array().and_then(|a|a.iter().find(|n|n["id"].as_str()==Some(target.as_str()))).and_then(|n|n["inputs"].get(&target_port)).is_some_and(|v|v.get("control").is_some());
    if uniform{
        let edge=json!({"kind":"edge","nodeId":source,"portId":source_port});
        mutate_candidate_control(control_at(doc,&target,&target_port)?,ControlMutation::ReplaceSource{source:edge})
    }else{connect_spatial(doc,&target,&target_port,&source,&source_port,revisions)}
}
fn control_at<'a>(doc:&'a mut Value,node:&str,port:&str)->Result<&'a mut Value>{
    let path=format!("/nodes/{node}/inputs/{port}");
    let n=doc["nodes"].as_array_mut().and_then(|a|a.iter_mut().find(|n|n["id"].as_str()==Some(node))).ok_or_else(||invalid(&path,"unknown node"))?;
    let record=n.get_mut("inputs").and_then(|m|m.get_mut(port)).ok_or_else(||invalid(&path,"unknown input"))?;
    let _:ControlRecord=domain_projection::from_value(record.clone(),&path)?;
    Ok(record)
}

fn admitted_control<'a>(before:&'a CandidatePlan,node:&str,port:&str)->Result<&'a Value>{
    before.editor_view["controls"].as_array().and_then(|rows|rows.iter().find(|p|p["nodeId"].as_str()==Some(node)&&p["portId"].as_str()==Some(port))).ok_or_else(||invalid("/edit/control","not a native-admitted control"))
}
fn expose_parameter(doc:&mut Value,before:&CandidatePlan,node:&str,port:&str,param:&str,public:bool)->Result<()> {
    if !valid_id(param)||["nodes","parameters","outputs"].iter().any(|key|doc[*key].as_array().is_some_and(|a|a.iter().any(|n|n["id"].as_str()==Some(param)))){return Err(invalid("/parameters","invalid or occupied parameter ID"));}
    let row=admitted_control(before,node,port)?;
    let quantity=row["quantity"].as_str().ok_or_else(||invalid("/parameters","missing native quantity"))?;
    // Debug quantity spelling in the native projection has one leading ASCII capital.
    let quantity=quantity[..1].to_ascii_lowercase()+&quantity[1..];
    let mut declaration=json!({"id":param,"type":row["type"],"quantity":quantity,"visibility":if public{"public"}else{"internal"},"default":row["effective"]});
    for key in ["min","max","unit"]{if !row[key].is_null(){declaration[key]=row[key].clone();}}
    domain_projection::parameter(declaration.clone(),&BTreeMap::new())?;
    let control=control_at(doc,node,port)?;
    if control["control"].get("source").is_some(){return Err(invalid("/edit/source","disconnect or make local before exposing"));}
    mutate_candidate_control(control,ControlMutation::ReplaceSource{source:json!({"kind":"param","paramId":param})})?;
    doc["parameters"].as_array_mut().ok_or_else(||invalid("/parameters","array required"))?.push(declaration);
    if let Some(order)=doc.get_mut("presentation").and_then(|v|v.get_mut("parameterOrder")).and_then(Value::as_array_mut){order.push(json!(param));}
    Ok(())
}
/// Candidate admission is pure. Validate both snapshots using the real native
/// planner and complete output closures at the supplied instance context.
/// Missing required spatial inputs are draft-only; invalid links are not repaired.
/// Snapshot for the existing editor. Returns data only, not an executable Plan.
pub fn candidate_editor_snapshot(raw:&str,instance:&Instance,reference:&ResourceRef)->Result<Value>{
    candidate_editor_snapshot_with_revisions(raw,instance,reference,&[])
}
pub fn candidate_editor_snapshot_with_revisions(raw:&str,instance:&Instance,reference:&ResourceRef,revisions:&[ResolvedPcsRecipeRevision])->Result<Value>{
    let admitted=recipe_candidate::prepare_edit_plan(raw,instance,reference,revisions)?;
    Ok(json!({"documentSha256":sha256(raw.as_bytes()),"effectiveSha256":admitted.identity.effective_sha256,"publicParameters":admitted.public_parameters,"editorView":admitted.editor_view}))
}

pub fn prepare_recipe_edit_candidate(raw:&str,request_json:&str,instance:&Instance,reference:&ResourceRef,revisions:&[ResolvedPcsRecipeRevision])->Result<CandidateEditReceipt>{
    let request:EditRequest=parse(request_json)?;
    let before_sha256=sha256(raw.as_bytes());
    if request.expected_document_sha256!=before_sha256{return Err(error("PCS_EDIT_STALE","/","exact before document digest mismatch"));}
    let mut doc:Value=parse(raw)?;
    let mut context=instance.clone();
    context.bake.outputs=doc.get("outputs").and_then(Value::as_array).ok_or_else(||invalid("/outputs","array required"))?.iter().map(id).collect::<Result<Vec<_>>>()?;
    let before=recipe_candidate::prepare_edit_plan(raw,&context,reference,revisions)?;
    let copy=matches!(&request.command,Command::CopySelection{..}|Command::PasteSelection{..});
    let rename=matches!(&request.command,Command::RenameParameter{..});
    let transform=matches!(&request.command,Command::ExpandModule{..}|Command::ExtractModule{..});
    let mut extracted_module=None;
    let mut proposed_revision=None;
    let mut proposal_only=false;
    let retained_references=match request.command{
        Command::CopySelection{node_ids,internal_parameter_ids,position_offset}=>copy_selection(&mut doc,&node_ids,&internal_parameter_ids,position_offset)?,
        Command::PasteSelection{source_recipe,node_ids,position}=>paste_selection(&mut doc,&source_recipe,&node_ids,position,&context,reference,revisions)?,
        Command::InsertControl{node_id,op,position,connect_from,connect_to}=>{
            let new=control_ops::default_node(&node_id,&op)?;insert_node(&mut doc,&node_id,new,position)?;connect_inserted(&mut doc,&node_id,connect_from,connect_to,revisions)?;Vec::new()
        },
        Command::InsertSpatial{node_id,op,position,connect_from,connect_to}=>{
            let boundary=doc["tile"]["boundary"].as_str().ok_or_else(||invalid("/tile","missing boundary"))?;
            let new=recipe_candidate::spatial_default_node(&node_id,&op,boundary)?;insert_node(&mut doc,&node_id,new,position)?;connect_inserted(&mut doc,&node_id,connect_from,connect_to,revisions)?;Vec::new()
        },
        Command::InsertModule{node_id,revision_key,position,connect_from,connect_to}=>{
            let revision=revisions.iter().find(|r|r.key()==revision_key).ok_or_else(||invalid("/dependencies","unresolved module revision"))?;
            let interface=revision.composite_interface()?;
            let pin=json!({"kind":"RECIPE","ref":revision.local_pin()});
            let deps=object(&mut doc["dependencies"],"/dependencies")?;
            let dep=deps.iter().find(|(_,p)|*p==&pin).map(|(k,_)|k.clone()).unwrap_or_else(||format!("d_{}",&sha256(revision_key.as_bytes())[..62]));
            if deps.get(&dep).is_some_and(|p|p!=&pin){return Err(invalid("/dependencies","dependency ID collision"));}deps.insert(dep.clone(),pin);
            let mut inputs=json!({"recipe":{"dependency":dep}});
            for p in interface.parameters{let id=p["id"].as_str().ok_or_else(||invalid("/parameters","missing public ID"))?;inputs[format!("p.{id}")]=json!({"control":{"local":{"kind":"default"}}});}
            insert_node(&mut doc,&node_id,json!({"id":node_id,"op":crate::COMPOSITE_CALL,"inputs":inputs}),position)?;connect_inserted(&mut doc,&node_id,connect_from,connect_to,revisions)?;Vec::new()
        },
        Command::RepinModule{node_id,expected_revision_key,revision_key}=>{
            module_transform::repin(&mut doc,&node_id,&expected_revision_key,&revision_key,revisions)?;Vec::new()
        },
        Command::ExpandModule{node_id}=>{
            module_transform::expand(&mut doc,&node_id,revisions,&before)?;Vec::new()
        },
        Command::ExtractModule{node_ids,module_id,name,call_id,position,revision_key}=>{
            let (module,revision)=module_transform::extract(&mut doc,&node_ids,&module_id,&name,&call_id,position,revisions,&before)?;
            // The new revision must also be a valid independent Generator at
            // its own defaults, not merely while its parent overrides fields.
            // Validate before proposing a persisted revision or changing parent.
            let mut standalone=context.clone();standalone.overrides.clear();
            standalone.bake.outputs=module["outputs"].as_array().ok_or_else(||invalid("/extract","module outputs required"))?.iter().map(id).collect::<Result<Vec<_>>>()?;
            prepare_recipe_candidate_with_revisions(&module.to_string(),&standalone,reference,revisions)?;
            if let Some(key)=revision_key {
                if revision.key()!=key||!revisions.iter().any(|r|r.key()==key){return Err(invalid("/extract","published revision differs from native extraction"));}
            }else{
                proposal_only=true;
                extracted_module=Some(json!({"recipe":module,"revisionKey":revision.key()}));
                proposed_revision=Some(revision);
            }
            Vec::new()
        },
        Command::SetInterface{direction,port_id,declaration}=>{
            let key=match direction.as_str(){"input"=>"compositeInputs","export"=>"compositeExports","uniform"=>"compositeUniformExports",_=>return Err(invalid("/interface","unknown direction"))};
            if !valid_id(&port_id){return Err(invalid("/interface","invalid ID"));}
            if doc.get(key).is_none(){doc[key]=json!([]);}
            let rows=doc[key].as_array_mut().ok_or_else(||invalid("/interface","array required"))?;
            if let Some(value)=declaration{if value["id"]!=port_id||rows.iter().any(|p|p["id"]==port_id){return Err(invalid("/interface","duplicate or mismatched ID"));}rows.push(value);}
            else{let old=rows.len();rows.retain(|p|p["id"]!=port_id);if old==rows.len(){return Err(invalid("/interface","missing ID"));}}
            if rows.is_empty(){doc.as_object_mut().unwrap().remove(key);}Vec::new()
        },
        Command::RenameInterface{direction,port_id,new_port_id}=>{
            let key=match direction.as_str(){"input"=>"compositeInputs","export"=>"compositeExports","uniform"=>"compositeUniformExports",_=>return Err(invalid("/interface","unknown direction"))};
            if !valid_id(&new_port_id){return Err(invalid("/interface","invalid new ID"));}
            if direction=="export"&&doc["outputs"].as_array().is_some_and(|a|a.iter().any(|o|o["id"]==new_port_id)){return Err(invalid("/interface","ordinary output ID collision"));}
            let rows=doc[key].as_array_mut().ok_or_else(||invalid("/interface","missing declarations"))?;
            if port_id!=new_port_id&&rows.iter().any(|p|p["id"]==new_port_id){return Err(invalid("/interface","duplicate new ID"));}
            let row=rows.iter_mut().find(|p|p["id"]==port_id).ok_or_else(||invalid("/interface","missing ID"))?;
            row["id"]=json!(new_port_id);Vec::new()
        },
        Command::InsertOutput{output_id,semantic,encoding,source_node_id,source_port_id}=>{
            if !valid_id(&output_id)||["nodes","parameters","outputs"].iter().any(|k|doc[*k].as_array().is_some_and(|a|a.iter().any(|n|n["id"].as_str()==Some(output_id.as_str())))){return Err(invalid("/outputs","invalid or occupied output ID"));}
            let outputs=doc["outputs"].as_array_mut().ok_or_else(||invalid("/outputs","array required"))?;
            if outputs.len()>=16{return Err(invalid("/outputs","output limit"));}
            outputs.push(json!({"id":output_id,"semantic":semantic,"encoding":encoding,"source":null}));
            connect_spatial(&mut doc,&output_id,"source",&source_node_id,&source_port_id,revisions)?;Vec::new()
        },
        Command::RemoveSelection{ids}=>{
            let selected:BTreeSet<_>=ids.iter().cloned().collect();
            let mut known=BTreeSet::new();for k in ["nodes","outputs"]{for n in doc[k].as_array().ok_or_else(||invalid("/","array required"))?{known.insert(id(n)?);}}
            if selected.is_empty()||selected.len()!=ids.len()||!selected.is_subset(&known){return Err(invalid("/nodes","invalid selection"));}
            for k in ["nodes","outputs"]{doc[k].as_array_mut().ok_or_else(||invalid("/","array required"))?.retain(|n|!n["id"].as_str().is_some_and(|id|selected.contains(id)));}
            for k in ["nodePositions","nodeLabels"]{if let Some(m)=doc.get_mut("presentation").and_then(|p|p.get_mut(k)).and_then(Value::as_object_mut){m.retain(|id,_|!selected.contains(id));}}
            let used=doc["nodes"].as_array().unwrap().iter().filter_map(|n|n["inputs"]["recipe"]["dependency"].as_str().map(str::to_owned)).collect::<BTreeSet<_>>();
            object(&mut doc["dependencies"],"/dependencies")?.retain(|k,_|used.contains(k));
            // Remaining references must still resolve; no implicit fallback or destructive rewrite.
            Vec::new()
        },
        Command::DisconnectSpatial{node_id,port_id}=>{
            let n=doc["nodes"].as_array_mut().and_then(|a|a.iter_mut().find(|n|n["id"].as_str()==Some(node_id.as_str()))).ok_or_else(||invalid("/nodes","unknown spatial node"))?;
            let restored=if let Some(stacks)=n.get_mut("fieldFallbacks") {
                let m=object(stacks,"/fieldFallbacks")?;
                if let Some(stack)=m.get_mut(&port_id){
                    let stack=stack.as_array_mut().ok_or_else(||invalid("/fieldFallbacks","stack required"))?;
                    if stack.is_empty(){return Err(invalid("/fieldFallbacks","empty stack"));}
                    let edge=stack.remove(0);if stack.is_empty(){m.remove(&port_id);}Some(edge)
                }else{None}
            }else{None};
            if n.get("fieldFallbacks").and_then(Value::as_object).is_some_and(|m|m.is_empty()){object(n,"/nodes")?.remove("fieldFallbacks");}
            let inputs=object(&mut n["inputs"],"/inputs")?;
            let prior=inputs.get(&port_id).cloned().ok_or_else(||invalid("/inputs","missing spatial edge"))?;
            match domain_projection::from_value::<crate::contract::Input>(prior.clone(),"/inputs")?{
                crate::contract::Input::Edge{..}=>{if let Some(edge)=restored{inputs.insert(port_id,edge);}else if let Some(local)=prior.get("local"){inputs.insert(port_id,local.clone());}else{inputs.remove(&port_id);}},
                _=>return Err(invalid("/inputs","expected spatial edge")),
            }
            Vec::new()
        },
        Command::ConnectSpatial{node_id,port_id,source_node_id,source_port_id}=>{
            connect_spatial(&mut doc,&node_id,&port_id,&source_node_id,&source_port_id,revisions)?;Vec::new()
        },
        Command::ReplaceSource{node_id,port_id,source}=>{
            mutate_candidate_control(control_at(&mut doc,&node_id,&port_id)?,ControlMutation::ReplaceSource{source})?;Vec::new()
        },
        Command::Disconnect{node_id,port_id,component}=>{
            mutate_candidate_control(control_at(&mut doc,&node_id,&port_id)?,ControlMutation::Disconnect{component})?;Vec::new()
        },
        Command::ExposeParameter{node_id,port_id,param_id,public}=>{
            expose_parameter(&mut doc,&before,&node_id,&port_id,&param_id,public)?;Vec::new()
        },
        Command::MakeLocalCurrent{node_id,port_id}=>{
            let row=admitted_control(&before,&node_id,&port_id)?;
            let record=control_at(&mut doc,&node_id,&port_id)?;
            mutate_candidate_control(record,ControlMutation::MakeLocalCurrent{value:row["effective"].clone()})?;Vec::new()
        },
        Command::SetLocal{node_id,port_id,local}=>{
            mutate_candidate_control(control_at(&mut doc,&node_id,&port_id)?,ControlMutation::SetLocal{local})?;Vec::new()
        },
        Command::SetParameterVisibility{param_id,public}=>{
            let p=doc["parameters"].as_array_mut().and_then(|a|a.iter_mut().find(|p|p["id"]==param_id)).ok_or_else(||invalid("/parameters","unknown parameter"))?;
            p["visibility"]=json!(if public{"public"}else{"internal"});Vec::new()
        },
        Command::RenameParameter{param_id,new_param_id}=>{
            if context.overrides.contains_key(&param_id){return Err(invalid("/parameters","rename requires working document context without old instance override"));}
            rename_parameter(&mut doc,&param_id,&new_param_id)?;Vec::new()
        },
        Command::SetParameterDefault{param_id,value}=>{
            set_candidate_parameter_default(&mut doc["parameters"],&param_id,value)?;Vec::new()
        },
    };
    let document_json=doc.to_string();
    if document_json.len()>1024*1024{return Err(invalid("/","authoring Recipe exceeds 1 MiB"));}
    context.bake.outputs=doc["outputs"].as_array().ok_or_else(||invalid("/outputs","array required"))?.iter().map(id).collect::<Result<Vec<_>>>()?;
    let mut proof_revisions=revisions.to_vec();
    if let Some(revision)=proposed_revision{if !proof_revisions.iter().any(|r|r.key()==revision.key()){proof_revisions.push(revision);}}
    let after=recipe_candidate::prepare_edit_plan(&document_json,&context,reference,&proof_revisions)?;
    if transform {
        // An authoring draft can omit outputs/blocked steps; that is never proof.
        let strict_before=prepare_recipe_candidate_with_revisions(raw,&context,reference,revisions)?;
        let strict_after=prepare_recipe_candidate_with_revisions(&document_json,&context,reference,&proof_revisions)?;
        module_transform::prove_outputs(&strict_before.plan,&strict_after.plan)?;
        if strict_before.editor_view["uniformExports"]!=strict_after.editor_view["uniformExports"]{return Err(error("PCS_TRANSFORM_IDENTITY","/transform/interface","parent Uniform interface or effective value changed"));}
        module_transform::prove_parent_interface(raw,&document_json,&context,reference,revisions,&proof_revisions)?;
    }
    if proposal_only {
        return Ok(CandidateEditReceipt{before_sha256:before_sha256.clone(),after_sha256:before_sha256,document_json:raw.to_owned(),
            effective_before_sha256:before.identity.effective_sha256.clone(),effective_after_sha256:before.identity.effective_sha256,
            retained_references,editor_view:before.editor_view,extracted_module});
    }
    if rename && before.identity.output_sha256!=after.identity.output_sha256{return Err(error("PCS_EDIT_IDENTITY","/parameters","rename changed output computation"));}
    if copy && before.identity.output_sha256!=after.identity.output_sha256{
        return Err(error("PCS_EDIT_IDENTITY","/copy","copy changed existing output computation"));
    }
    Ok(CandidateEditReceipt{before_sha256,after_sha256:sha256(document_json.as_bytes()),document_json,
        effective_before_sha256:before.identity.effective_sha256,effective_after_sha256:after.identity.effective_sha256,retained_references,editor_view:after.editor_view,extracted_module})
}

mod module_transform;

#[cfg(test)]
mod tests;
