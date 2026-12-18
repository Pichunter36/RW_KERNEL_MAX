//! Pure Material /4 authoring transaction, using shared PCS mutations/remap.
//! The domain Host must still authorize the exact scene and lower its material
//! roots to IR before committing; no persistence, history or GPU work here.
use super::*;
use sha2::{Digest,Sha256};
use pcs::ControlMutation;

#[derive(Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Request { expected_document_sha256:String, command:Command }
#[derive(Deserialize)]
#[serde(tag="kind",rename_all="camelCase",deny_unknown_fields)]
enum Command {
    ReplaceSource { #[serde(rename="nodeId")] node_id:String, #[serde(rename="portId")] port_id:String, source:Json },
    Disconnect { #[serde(rename="nodeId")] node_id:String, #[serde(rename="portId")] port_id:String, component:Option<String> },
    SetLocal { #[serde(rename="nodeId")] node_id:String, #[serde(rename="portId")] port_id:String, local:Json },
    MakeLocalCurrent { #[serde(rename="nodeId")] node_id:String, #[serde(rename="portId")] port_id:String },
    RenameParameter { #[serde(rename="paramId")] param_id:String, #[serde(rename="newParamId")] new_param_id:String },
    SetParameterDefault { #[serde(rename="paramId")] param_id:String, value:Json },
    ExposeParameter { #[serde(rename="nodeId")] node_id:String, #[serde(rename="portId")] port_id:String, #[serde(rename="paramId")] param_id:String },
    PasteSelection { #[serde(rename="sourceDocument")] source_document:Json, #[serde(default,rename="sourceGeneratorSources")] source_generator_sources:Option<SceneGeneratorSources>, #[serde(rename="nodeIds")] node_ids:BTreeMap<String,String>, #[serde(rename="parameterIds")] parameter_ids:BTreeMap<String,String> },
    CopySelection { #[serde(rename="nodeIds")] node_ids:BTreeMap<String,String>, #[serde(default,rename="internalParameterIds")] internal_parameter_ids:BTreeMap<String,String>, #[serde(default,rename="generatorIds")] generator_ids:BTreeMap<String,String>, #[serde(default,rename="uniqueMaterialId")] unique_material_id:Option<String> },
}
#[derive(Debug)]
pub struct MaterialCandidateEdit {
    pub before_sha256:String,
    pub after_sha256:String,
    pub document_json:String,
    pub before:MaterialCandidatePlan,
    pub after:MaterialCandidatePlan,
    pub retained_references:Vec<String>,
    pub authored_sources:Option<SceneGeneratorSources>,
}
fn sha(s:&str)->String{format!("{:x}",Sha256::digest(s.as_bytes()))}
fn invalid(message:&str)->Diagnostic{err("PCS_EDIT_INVALID","/controls",message)}
fn list<'a>(v:&'a Json,what:&str)->Result<&'a Vec<Json>>{v.as_array().ok_or_else(||invalid(what))}
fn id(v:&Json)->Result<&str>{v["id"].as_str().ok_or_else(||invalid("missing ID"))}
fn push(doc:&mut Json,v:Vec<Json>)->Result<()>{doc.as_array_mut().ok_or_else(||invalid("expected array"))?.extend(v);Ok(())}

/// Copy authoring closure only. Never copy scene material entities or original consumers.
/// Generator identity is cloned by the enclosing authorized source transaction.
fn copy_selection(doc:&mut Json,nodes:&BTreeMap<String,String>,params:&BTreeMap<String,String>,generators:&BTreeSet<&str>,generator_ids:&BTreeMap<String,String>)->Result<Vec<String>>{
    if nodes.is_empty()&&generator_ids.is_empty()||nodes.len()+generator_ids.len()>1024||params.len()>128{return Err(invalid("empty or oversized selection"));}
    if doc.get("controls").is_none(){doc["controls"]=json!({"parameters":[],"nodes":[],"slots":[]});}
    let spatial=list(&doc["nodes"],"nodes")?.clone();
    let control=list(&doc["controls"]["nodes"],"control nodes")?.clone();
    let slots=list(&doc["controls"]["slots"],"slots")?.clone();
    let declarations=list(&doc["controls"]["parameters"],"parameters")?.clone();
    let edges=list(&doc["edges"],"edges")?.clone();
    let node_ids=spatial.iter().chain(control.iter()).map(id).collect::<Result<BTreeSet<_>>>()?;
    let param_ids=declarations.iter().map(id).collect::<Result<BTreeSet<_>>>()?;
    let mut occupied=node_ids.union(&param_ids).map(|s|(*s).to_owned()).collect::<BTreeSet<_>>();
    occupied.extend(generators.iter().map(|s|(*s).to_owned()));
    for (map,existing) in [(nodes,&node_ids),(params,&param_ids),(generator_ids,generators)]{
        for (old,new) in map {
            if !existing.contains(old.as_str())||!node_id(new)||!occupied.insert(new.clone()) {return Err(invalid("unknown source or non-fresh ID"));}
        }
    }
    let mut remapped_nodes=nodes.clone();
    for (old,new) in generator_ids {if remapped_nodes.insert(old.clone(),new.clone()).is_some(){return Err(invalid("ambiguous source identity"));}}
    let mut retained=BTreeSet::new();let mut used=BTreeSet::new();
    let mut remap=|v:&mut Json|->Result<()> {
        let (u,r)=pcs::remap_candidate_control(v,&remapped_nodes,params).map_err(pcs_error)?;
        used.extend(u);retained.extend(r);Ok(())
    };
    let mut copied_spatial=Vec::new();let mut copied_control=Vec::new();let mut copied_slots=Vec::new();let mut copied_edges=Vec::new();
    for n in &spatial {if let Some(new)=nodes.get(id(n)?){let mut n=n.clone();n["id"]=json!(new);copied_spatial.push(n);}}
    for n in &control {if let Some(new)=nodes.get(id(n)?){let mut n=n.clone();n["id"]=json!(new);for v in n["inputs"].as_object_mut().ok_or_else(||invalid("inputs"))?.values_mut(){remap(v)?;}copied_control.push(n);}}
    for s in slots {if let Some(new)=s["target"]["nodeId"].as_str().and_then(|id|remapped_nodes.get(id)){
        let mut record=json!({"control":s["control"]});remap(&mut record)?;
        let mut s=s;s["target"]["nodeId"]=json!(new);s["control"]=record["control"].clone();copied_slots.push(s);
    }}
    // Only incoming edges to copied operator nodes are copied; original consumers
    // and their output bindings are untouched. Conversion/port IDs are preserved.
    drop(remap);
    for mut e in edges {
        let Some(new)=e["to"]["node"].as_str().and_then(|s|s.strip_prefix("operator/")).and_then(|s|nodes.get(s)) else {continue};
        e["to"]["node"]=json!(format!("operator/{new}"));
        let from=e["from"]["node"].as_str().ok_or_else(||invalid("source endpoint"))?;
        if let Some(new)=from.strip_prefix("operator/").and_then(|s|nodes.get(s)){e["from"]["node"]=json!(format!("operator/{new}"));}
        else if let Some(new)=from.strip_prefix("generator/").and_then(|s|generator_ids.get(s)){e["from"]["node"]=json!(format!("generator/{new}"));}
        else {retained.insert(format!("spatial:{from}:{}",e["from"]["port"].as_str().ok_or_else(||invalid("source port"))?));}
        copied_edges.push(e);
    }
    let mut copied_parameters=Vec::new();
    for p in &declarations{let old=id(p)?;if let Some(new)=params.get(old){
        if p["visibility"].as_str()!=Some("internal")||!used.contains(old){return Err(invalid("only referenced internal parameter can be cloned"));}
        let mut p=p.clone();p["id"]=json!(new);copied_parameters.push(p);
    }}
    push(&mut doc["nodes"],copied_spatial)?;push(&mut doc["edges"],copied_edges)?;
    push(&mut doc["controls"]["nodes"],copied_control)?;push(&mut doc["controls"]["slots"],copied_slots)?;push(&mut doc["controls"]["parameters"],copied_parameters)?;
    Ok(retained.into_iter().collect())
}
fn edit_control(doc:&mut Json,node:&str,port:&str,mutation:ControlMutation)->Result<()> {
    let set_local=matches!(&mutation,ControlMutation::SetLocal{..}|ControlMutation::MakeLocalCurrent{..});
    if let Some(n)=doc["controls"]["nodes"].as_array_mut().and_then(|a|a.iter_mut().find(|n|n["id"].as_str()==Some(node))){
        let r=n["inputs"].get_mut(port).ok_or_else(||invalid("unknown control input"))?;
        return pcs::mutate_candidate_control(r,mutation).map_err(pcs_error);
    }
    // Generator local mirrors are edited atomically by the enclosing transaction.
    let slot=doc["controls"]["slots"].as_array_mut().and_then(|a|a.iter_mut().find(|s|s["target"]["nodeId"].as_str()==Some(node)&&s["target"]["portId"].as_str()==Some(port))).ok_or_else(||invalid("unknown control target"))?;
    let mut record=json!({"control":slot["control"]});
    pcs::mutate_candidate_control(&mut record,mutation).map_err(pcs_error)?;
    slot["control"]=record["control"].clone();
    if set_local&&!port.starts_with("parameter:"){
        let local:Local=serde_json::from_value(record["control"]["local"].clone()).map_err(|_|invalid("invalid local"))?;
        let n=doc["nodes"].as_array_mut().and_then(|a|a.iter_mut().find(|n|n["id"].as_str()==Some(node))).ok_or_else(||invalid("unknown operator"))?;
        let op:Operator=serde_json::from_value(n["operation"].clone()).map_err(|_|invalid("invalid operator"))?;
        if let Some(d)=structured_descriptor(&op,port){
            let value=match local{Local::Literal{value}=>value,Local::Default{}=>d.default.ok_or_else(||invalid("missing mapping default"))?};
            let mut op=op;set_structured_value(&mut op,port,&value)?;
            n["operation"]=serde_json::to_value(op).map_err(|_|invalid("mapping operation"))?;
            return Ok(());
        }
        let (d,ty)=descriptor(&op,port,"/edit/local")?;
        let value=match local{Local::Literal{value}=>value,Local::Default {}=>d.default.ok_or_else(||invalid("missing default"))?};
        let typed=typed_value(ty,&value,"/edit/local")?;
        if value_control(&op,port).is_some(){
            let mut op=op;set_value_control(&mut op,typed)?;
            n["operation"]=serde_json::to_value(op).map_err(|_|invalid("value operator"))?;
        }else{
            if n.get("locals").is_none(){n["locals"]=json!({});}
            n["locals"][port]=json!({"type":ty,"value":value});
        }
    }
    Ok(())
}

fn expose_parameter(doc:&mut Json,before:&MaterialCandidatePlan,node:&str,port:&str,param:&str,generators:&BTreeSet<&str>,sources:Option<&SceneGeneratorSources>,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&[ResolvedPcsRecipeRevision])->Result<()> {
    if !node_id(param)||generators.contains(param)||[&doc["nodes"],&doc["controls"]["nodes"],&doc["controls"]["parameters"]].iter().any(|v|v.as_array().is_some_and(|a|a.iter().any(|n|n["id"].as_str()==Some(param)))){return Err(invalid("parameter ID not fresh"));}
    let (d,local)=if let Some(control)=doc["controls"]["nodes"].as_array().and_then(|a|a.iter().find(|n|n["id"].as_str()==Some(node))){
        let d=material_control_descriptor(control,port)?;
        let c=&control["inputs"][port]["control"];
        if c.get("source").is_some(){return Err(invalid("disconnect active source before exposing"));}
        let local:Local=serde_json::from_value(c["local"].clone()).map_err(|_|invalid("missing Uniform local"))?;
        let value=match local{Local::Literal{value}=>value,Local::Default{}=>d.default.clone().ok_or_else(||invalid("missing Uniform default"))?};(d,value)
    }else{
        let target=doc["controls"]["slots"].as_array().and_then(|a|a.iter().find(|s|s["target"]["nodeId"].as_str()==Some(node)&&s["target"]["portId"].as_str()==Some(port))).ok_or_else(||invalid("missing local control"))?;
        if target["control"].get("source").is_some(){return Err(invalid("disconnect active source before exposing"));}
        if let Some(id)=port.strip_prefix("parameter:"){
            let d=if doc["moduleCalls"].as_array().is_some_and(|a|a.iter().any(|c|c["id"].as_str()==Some(node))){module_candidate::call_parameter_descriptor(doc,node,id)?}else{generator_public_descriptor(sources.and_then(|s|s.instances.iter().find(|i|i.id==node)).ok_or_else(||invalid("Generator instance required"))?,revisions,closure,id)?};
            let local:Local=serde_json::from_value(target["control"]["local"].clone()).map_err(|_|invalid("missing Generator local"))?;
            let value=match local{Local::Literal{value}=>value,Local::Default{}=>d.default.clone().ok_or_else(||invalid("missing public default"))?};(d,value)
        }else{
        let n=before.graph.nodes.iter().find(|n|n.id==node).ok_or_else(||invalid("operator required"))?;
        if let Some(d)=structured_descriptor(&n.operation,port){(d,structured_value(&n.operation,port).ok_or_else(||invalid("mapping local missing"))?)}else{
            let (d,_)=descriptor(&n.operation,port,"/edit/expose")?;
            let local=value_control(&n.operation,port).or_else(||n.locals.get(port).copied()).or_else(||material_local_default(&n.operation,port)).ok_or_else(||invalid("effective local missing"))?;
            (d,serde_json::to_value(local).map_err(|_|invalid("local value"))?["value"].clone())
        }}
    };
    let declaration=pcs::candidate_parameter_declaration(param,&d,local).map_err(pcs_error)?;
    push(&mut doc["controls"]["parameters"],vec![declaration])?;
    edit_control(doc,node,port,ControlMutation::ReplaceSource{source:json!({"kind":"param","paramId":param})})
}

/// Caller supplies a frozen authorized source context. Before and after are
/// admitted through existing candidate projection, not claimed to be GPU or
/// final IR identities. Host must validate reachable material roots and fence
/// the scene, context and exact bytes before any synchronous history commit.
pub fn prepare_material_edit_candidate(raw:&str,request_json:&str,users:&BTreeSet<&str>,systems:&BTreeSet<&str>,generators:&BTreeSet<&str>,sources:Option<&SceneGeneratorSources>,revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>,closure:&[ResolvedPcsRecipeRevision])->Result<MaterialCandidateEdit>{
    let request:Request=serde_json::from_value(pcs::parse_candidate_json(request_json).map_err(pcs_error)?).map_err(|_|invalid("invalid request"))?;
    let before_sha256=sha(raw);
    if request.expected_document_sha256!=before_sha256{return Err(err("PCS_EDIT_STALE","/","exact before document digest mismatch"));}
    let prepare=|raw:&str,context:Option<&SceneGeneratorSources>,exact_revisions:&BTreeMap<String,ResolvedPcsRecipeRevision>|->Result<MaterialCandidatePlan>{
        if let Some(s)=context{
            prepare_material_candidate_with_generator_closure(raw,users,systems,s,exact_revisions,closure)
        }else{prepare_candidate(raw,users,systems,generators,None,&BTreeMap::new(),&[])}
    };
    if let Some(s)=sources{if s.instances.iter().map(|i|i.id.as_str()).collect::<BTreeSet<_>>()!=*generators{return Err(invalid("Generator context mismatch"));}}
    let before=prepare(raw,sources,revisions)?;
    let mut after_revisions=revisions.clone();
    let mut doc=pcs::parse_candidate_json(raw).map_err(pcs_error)?;
    let mut authored_sources=sources.cloned();
    // A Make Local request carries no client-supplied value. Resolve the exact
    // before document and use the native value for both the slot and its mirror.
    let frozen_local=match &request.command{
        Command::MakeLocalCurrent{node_id,port_id}=>Some(before.resolved_values.get(&pcs::Endpoint::new(node_id,port_id)).cloned().ok_or_else(||invalid("missing current Uniform value"))?),
        _=>None,
    };
    let mirror_local=match &request.command{
        Command::SetLocal{local,..}=>Some(local.clone()),
        Command::MakeLocalCurrent{..}=>Some(json!({"kind":"literal","value":frozen_local.as_ref().ok_or_else(||invalid("missing current Uniform value"))?})),
        _=>None,
    };
    // First edit promotes an exact public parameter to an ordinary PCS slot.
    // The local is taken from the authored instance, not a supplied descriptor.
    let target=match &request.command{
        Command::ReplaceSource{node_id,port_id,..}|Command::Disconnect{node_id,port_id,..}|Command::SetLocal{node_id,port_id,..}|Command::ExposeParameter{node_id,port_id,..}|Command::MakeLocalCurrent{node_id,port_id}=>Some((node_id.as_str(),port_id.as_str())),_=>None};
    if let Some((node,port))=target{if let Some(id)=port.strip_prefix("parameter:"){
        if doc["moduleCalls"].as_array().is_some_and(|a|a.iter().any(|c|c["id"].as_str()==Some(node))){
            module_candidate::call_parameter_descriptor(&doc,node,id)?;
            let call=doc["moduleCalls"].as_array_mut().and_then(|a|a.iter_mut().find(|c|c["id"].as_str()==Some(node))).ok_or_else(||invalid("module call required"))?;
            let local=call["overrides"].get(id).map(|v|json!({"kind":"literal","value":v})).unwrap_or_else(||json!({"kind":"default"}));
            if let Some(local)=&mirror_local{
                let value:Local=serde_json::from_value(local.clone()).map_err(|_|invalid("invalid module local"))?;
                let overrides=call["overrides"].as_object_mut().ok_or_else(||invalid("module overrides required"))?;
                match value{Local::Literal{value}=>{overrides.insert(id.to_owned(),value);},Local::Default{}=>{overrides.remove(id);}}
            }
            let slots=doc["controls"]["slots"].as_array_mut().ok_or_else(||invalid("slots"))?;
            if !slots.iter().any(|s|s["target"]["nodeId"]==node&&s["target"]["portId"]==port){slots.push(json!({"target":{"nodeId":node,"portId":port},"control":{"local":local}}));}
        }else{
        let instance=authored_sources.as_ref().and_then(|s|s.instances.iter().find(|i|i.id==node)).ok_or_else(||invalid("Generator instance required"))?;
        generator_public_descriptor(instance,revisions,closure,id)?;
        let slots=doc["controls"]["slots"].as_array_mut().ok_or_else(||invalid("slots"))?;
        if !slots.iter().any(|s|s["target"]["nodeId"]==node&&s["target"]["portId"]==port){
            let local=instance.overrides.get(id).map(|v|json!({"kind":"literal","value":v})).unwrap_or_else(||json!({"kind":"default"}));
            slots.push(json!({"target":{"nodeId":node,"portId":port},"control":{"local":local}}));
        }
        if let Some(local)=&mirror_local{
            let value:Local=serde_json::from_value(local.clone()).map_err(|_|invalid("invalid Generator local"))?;
            let i=authored_sources.as_mut().and_then(|s|s.instances.iter_mut().find(|i|i.id==node)).ok_or_else(||invalid("Generator instance required"))?;
            match value{Local::Literal{value}=>{i.overrides.insert(id.to_owned(),value);},Local::Default{}=>{i.overrides.remove(id);}}
        }
    }}}
    let copy_maps=match &request.command{Command::CopySelection{node_ids,generator_ids,..}=>Some((node_ids.clone(),generator_ids.clone())),_=>None};
    let rename=matches!(&request.command,Command::RenameParameter{..});
    let paste=matches!(&request.command,Command::PasteSelection{..});
    let retained_references=match request.command {
        Command::PasteSelection{source_document,source_generator_sources,node_ids,parameter_ids}=>{
            let instances=module_candidate::paste_selection_with_sources(&mut doc,&source_document,&node_ids,&parameter_ids,generators,source_generator_sources.as_ref(),revisions,closure)?;
            if !instances.is_empty(){authored_sources.as_mut().ok_or_else(||invalid("Generator context required"))?.instances.extend(instances);}
            vec![]
        },
        Command::ExposeParameter{node_id,port_id,param_id}=>{expose_parameter(&mut doc,&before,&node_id,&port_id,&param_id,generators,authored_sources.as_ref(),revisions,closure)?;vec![]},
        Command::CopySelection{node_ids,internal_parameter_ids,generator_ids,unique_material_id}=>{
            let retained=copy_selection(&mut doc,&node_ids,&internal_parameter_ids,generators,&generator_ids)?;
            if !generator_ids.is_empty(){
                let context=authored_sources.as_mut().ok_or_else(||invalid("Generator context required"))?;
                for (old,new) in &generator_ids{
                    let mut instance=context.instances.iter().find(|i|i.id==*old).cloned().ok_or_else(||invalid("Generator source missing"))?;
                    instance.id=new.clone();instance.name=format!("{} copy",instance.name.chars().take(155).collect::<String>());
                    context.instances.push(instance);
                    if let Some(revision)=revisions.get(old){after_revisions.insert(new.clone(),revision.clone());}
                }
                if let Some(material)=unique_material_id{
                    if generator_ids.len()!=1||!node_ids.is_empty()||!internal_parameter_ids.is_empty()||!users.contains(material.as_str()){return Err(invalid("Make Unique requires one Generator and one direct material consumer"));}
                    let (old,new)=generator_ids.iter().next().expect("one Generator");
                    if !context.connections.iter().any(|c|c.instance_id==*old&&c.material_id==material)||!context.connections.iter().any(|c|c.instance_id==*old&&c.material_id!=material){return Err(invalid("direct Generator sharing changed"));}
                    for c in &mut context.connections{if c.instance_id==*old&&c.material_id==material{c.instance_id=new.clone();}}
                }
            }else if unique_material_id.is_some(){return Err(invalid("Make Unique requires Generator"));}
            retained
        },
        Command::ReplaceSource{node_id,port_id,source}=>{edit_control(&mut doc,&node_id,&port_id,ControlMutation::ReplaceSource{source})?;vec![]},
        Command::Disconnect{node_id,port_id,component}=>{edit_control(&mut doc,&node_id,&port_id,ControlMutation::Disconnect{component})?;vec![]},
        Command::SetLocal{node_id,port_id,local}=>{edit_control(&mut doc,&node_id,&port_id,ControlMutation::SetLocal{local})?;vec![]},
        Command::MakeLocalCurrent{node_id,port_id}=>{edit_control(&mut doc,&node_id,&port_id,ControlMutation::MakeLocalCurrent{value:frozen_local.ok_or_else(||invalid("missing current Uniform value"))?})?;vec![]},
        Command::RenameParameter{param_id,new_param_id}=>{
            if generators.contains(new_param_id.as_str())||[&doc["nodes"],&doc["controls"]["nodes"],&doc["moduleCalls"]].iter().any(|v|v.as_array().is_some_and(|a|a.iter().any(|p|p["id"].as_str()==Some(new_param_id.as_str())))){return Err(invalid("parameter ID collision"));}
            pcs::rename_candidate_parameter(&mut doc["controls"]["parameters"],&param_id,&new_param_id).map_err(pcs_error)?;
            let params=BTreeMap::from([(param_id,new_param_id)]);let nodes=BTreeMap::new();
            for n in doc["controls"]["nodes"].as_array_mut().ok_or_else(||invalid("control nodes"))? {
                for v in n["inputs"].as_object_mut().ok_or_else(||invalid("control inputs"))?.values_mut(){pcs::remap_candidate_control(v,&nodes,&params).map_err(pcs_error)?;}
            }
            for s in doc["controls"]["slots"].as_array_mut().ok_or_else(||invalid("control slots"))? {
                let mut record=json!({"control":s["control"]});pcs::remap_candidate_control(&mut record,&nodes,&params).map_err(pcs_error)?;s["control"]=record["control"].clone();
            }
            vec![]
        },
        Command::SetParameterDefault{param_id,value}=>{pcs::set_candidate_parameter_default(&mut doc["controls"]["parameters"],&param_id,value).map_err(pcs_error)?;vec![]},
    };
    let document_json=doc.to_string();let after=prepare(&document_json,authored_sources.as_ref(),&after_revisions)?;
    if rename {
        if before.resolved_values!=after.resolved_values{return Err(invalid("rename changed resolved values"));}
        if before.generator_plans.len()!=after.generator_plans.len()||before.generator_plans.iter().any(|(id,p)|after.generator_plans.get(id).map(|p|&p.identity.effective_sha256)!=Some(&p.identity.effective_sha256)){return Err(invalid("rename changed Generator plan"));}
    }
    if paste {
        for (id,plan) in &before.generator_plans{if after.generator_plans.get(id).map(|p|&p.identity.effective_sha256)!=Some(&plan.identity.effective_sha256){return Err(invalid("paste changed original Generator plan"));}}
        for (ep,value) in &before.resolved_values{if after.resolved_values.get(ep)!=Some(value){return Err(invalid("paste changed original resolved value"));}}
    }
    if let Some((nodes,generator_ids))=copy_maps{
        // Current-context parity is additional to exact authored reference remap.
        for (ep,v) in &before.resolved_values{
            if after.resolved_values.get(ep)!=Some(v){return Err(invalid("copy changed original resolved value"));}
            if let Some(new)=nodes.get(&ep.node_id).or_else(||generator_ids.get(&ep.node_id)){
                if after.resolved_values.get(&pcs::Endpoint::new(new,&ep.port_id))!=Some(v){return Err(invalid("copy changed cloned resolved value"));}
            }
        }
        for (id,plan) in &before.generator_plans{
            let key=&plan.identity.effective_sha256;
            if after.generator_plans.get(id).map(|p|&p.identity.effective_sha256)!=Some(key){return Err(invalid("copy changed original Generator plan"));}
            if let Some(new)=generator_ids.get(id){if after.generator_plans.get(new).map(|p|&p.identity.effective_sha256)!=Some(key){return Err(invalid("copy changed cloned Generator plan"));}}
        }
    }
    Ok(MaterialCandidateEdit{before_sha256,after_sha256:sha(&document_json),document_json,before,after,retained_references,authored_sources})
}
