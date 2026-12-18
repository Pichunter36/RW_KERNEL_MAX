//! Exact Uniform module interface. This is a private projection into the
//! existing PCS Graph, never a new evaluator or a persisted namespace. Child
//! spatial preparation still uses its exact instance values; exported values
//! are checked against the actual child resolution before native lowering.
use super::*;

#[derive(Clone)]
pub(in crate::pcs) struct UniformExport { pub id:String, pub source:Reference, pub metadata:Value }

pub(in crate::pcs) fn descriptor_record(d:&Descriptor)->Value {
    let q=format!("{:?}",d.quantity);
    let mut row=json!({"type":generator_adapter::storage_type(d.storage),"quantity":q[..1].to_ascii_lowercase()+&q[1..]});
    if let Some(unit)=domain_projection::canonical_unit(d.quantity,d.storage){row["unit"]=json!(unit);}
    for (key,value) in [("default",&d.default),("min",&d.min),("max",&d.max)]{if let Some(v)=value{row[key]=v.clone();}}
    row
}

/// Static declaration admission; type/quantity/default/bounds are subsequently
/// compared with the native endpoint, not trusted as evaluator descriptors.
pub(in crate::pcs) fn declarations(raw:&Value)->Result<Vec<UniformExport>> {
    let Some(rows)=raw.get("compositeUniformExports") else{return Ok(Vec::new());};
    let rows=rows.as_array().ok_or_else(||schema("/compositeUniformExports","array required"))?;
    let mut occupied=BTreeSet::new();
    for key in ["outputs","compositeExports"]{
        if let Some(items)=raw.get(key){for row in items.as_array().ok_or_else(||schema("/outputs","array required"))?{
            let id=row["id"].as_str().filter(|id|valid_id(id)).ok_or_else(||schema("/outputs","invalid ID"))?;
            if !occupied.insert(id.to_owned()){return Err(schema("/outputs","duplicate output ID"));}
        }}
    }
    if rows.len()>16||occupied.len()+rows.len()>16{return Err(error("PCS_BUDGET","/compositeUniformExports","combined output limit"));}
    let mut result=Vec::new();
    for row in rows {
        let id=row["id"].as_str().filter(|id|valid_id(id)).ok_or_else(||schema("/compositeUniformExports","invalid ID"))?.to_owned();
        if !occupied.insert(id.clone())||!row.as_object().is_some_and(|m|m.keys().all(|k|matches!(k.as_str(),"id"|"source"|"type"|"quantity"|"unit"|"default"|"min"|"max")))||!matches!(row["type"].as_str(),Some("U.float"|"U.int"|"U.bool"|"U.vec2"|"U.vec3"|"U.ivec2"|"U.color3"|"U.color4"))||!row["quantity"].is_string(){return Err(schema("/compositeUniformExports","invalid Uniform declaration"));}
        let source:Reference=from_value(row["source"].clone(),"/compositeUniformExports/source")?;
        if !matches!(&source,Reference::Input{component:None,..}|Reference::Edge{component:None,..}){return Err(schema("/compositeUniformExports/source","export a complete typed input or output endpoint"));}
        let mut metadata=row.clone();let m=metadata.as_object_mut().expect("validated object");m.remove("id");m.remove("source");
        result.push(UniformExport{id,source,metadata});
    }
    Ok(result)
}

fn reference_allowed(r:&Reference,inputs:&BTreeSet<Endpoint>,outputs:&BTreeSet<Endpoint>,params:&BTreeSet<String>)->Result<()> {
    let admitted=match r {
        Reference::Param{param_id,..}=>params.contains(param_id),
        Reference::Input{node_id,port_id,..}=>inputs.contains(&Endpoint::new(node_id,port_id)),
        Reference::Edge{node_id,port_id,..}=>outputs.contains(&Endpoint::new(node_id,port_id)),
    };
    if !admitted{return Err(error("PCS_SOURCE_MISSING","/controls","reference is outside the declared local scope"));}Ok(())
}
fn source_allowed(s:&Source,inputs:&BTreeSet<Endpoint>,outputs:&BTreeSet<Endpoint>,params:&BTreeSet<String>)->Result<()> {
    match s {
        Source::Param{param_id,component}=>reference_allowed(&Reference::Param{param_id:param_id.clone(),component:component.clone()},inputs,outputs,params),
        Source::Input{node_id,port_id,component}=>reference_allowed(&Reference::Input{node_id:node_id.clone(),port_id:port_id.clone(),component:component.clone()},inputs,outputs,params),
        Source::Edge{node_id,port_id,component}=>reference_allowed(&Reference::Edge{node_id:node_id.clone(),port_id:port_id.clone(),component:component.clone()},inputs,outputs,params),
        Source::Expr{refs,..}=>{for r in refs.values(){reference_allowed(r,inputs,outputs,params)?;}Ok(())},
        Source::Components{items}=>{for s in items.values(){source_allowed(s,inputs,outputs,params)?;}Ok(())},
    }
}

fn export_slots(raw:&Value,g:&Graph,inputs:&BTreeSet<Endpoint>,outputs:&BTreeSet<Endpoint>,params:&BTreeSet<String>)->Result<BTreeMap<String,Endpoint>> {
    let mut result=BTreeMap::new();
    for export in declarations(raw)? {
        reference_allowed(&export.source,inputs,outputs,params)?;
        let slot=match &export.source {
            Reference::Input{node_id,port_id,..}=>Endpoint::new(node_id,port_id),
            Reference::Edge{node_id,port_id,..}=>g.outputs.get(&Endpoint::new(node_id,port_id)).cloned().ok_or_else(||schema("/compositeUniformExports","unknown source output"))?,
            _=>return Err(schema("/compositeUniformExports","unsupported reference")),
        };
        let descriptor=&g.slots.get(&slot).ok_or_else(||schema("/compositeUniformExports","unknown source slot"))?.descriptor;
        if descriptor_record(descriptor)!=export.metadata{return Err(error("PCS_MODULE_INTERFACE","/compositeUniformExports","declared descriptor differs from the native endpoint"));}
        result.insert(export.id,slot);
    }
    Ok(result)
}

fn namespaced(scope:&str,kind:&str,id:&str)->String{format!("u_{}",&crate::identity::sha256(json!([scope,kind,id]).to_string().as_bytes())[..62])}
fn scoped_endpoint(scope:&str,ep:&Endpoint)->Endpoint{Endpoint::new(&namespaced(scope,"node",&ep.node_id),&ep.port_id)}
fn remap_reference(scope:&str,r:&mut Reference){match r{
    Reference::Param{param_id,..}=>*param_id=namespaced(scope,"param",param_id),
    Reference::Input{node_id,..}|Reference::Edge{node_id,..}=>*node_id=namespaced(scope,"node",node_id),
}}
fn remap_source(scope:&str,s:&mut Source){match s{
    Source::Param{param_id,..}=>*param_id=namespaced(scope,"param",param_id),
    Source::Input{node_id,..}|Source::Edge{node_id,..}=>*node_id=namespaced(scope,"node",node_id),
    Source::Expr{refs,..}=>{for r in refs.values_mut(){remap_reference(scope,r);}},
    Source::Components{items}=>{for s in items.values_mut(){remap_source(scope,s);}},
}}

/// Build the control-only projection of an exact called scope. Use the same
/// native descriptor and PCS insertion functions as the actual spatial scope.
/// No evaluation occurs here; ordinary child preparation also resolves its
/// own graph, and its values must agree with this projected closure.
fn child_projection(child:&ResolvedPcsRecipeRevision,session:&Session<'_>,budget:&mut Budget,depth:usize)->Result<(Graph,BTreeMap<String,Endpoint>)>{
    budget.calls+=1;budget.bytes+=child.byte_len();
    if depth>8||budget.calls>64||budget.bytes>4*1024*1024||!budget.active.insert(child.key().to_owned()){return Err(error("PCS_BUDGET","/compositeUniformExports","Uniform scope closure limit or recursive pin"));}
    let raw:Value=parse(child.recipe_json())?;
    let nodes:Vec<CandidateNode>=from_value(raw["nodes"].clone(),"/nodes")?;
    budget.nodes+=nodes.len();
    if budget.nodes>256{return Err(error("PCS_BUDGET","/compositeUniformExports","Uniform scope node limit"));}
    let deps:BTreeMap<String,crate::contract::Dependency>=from_value(raw["dependencies"].clone(),"/dependencies")?;
    let mut g=Graph::default();let mut visible=BTreeSet::new();let mut ids=BTreeSet::new();let mut calls=BTreeMap::new();
    for row in raw["parameters"].as_array().ok_or_else(||schema("/parameters","array required"))?{
        let (id,p)=parameter(row.clone(),&BTreeMap::new())?;
        if g.parameters.insert(id,p).is_some(){return Err(schema("/parameters","duplicate parameter"));}
    }
    for n in nodes {
        if !valid_id(&n.id)||!ids.insert(n.id.clone()){return Err(schema("/nodes","invalid or duplicate ID"));}
        if n.op.starts_with("control."){
            let inputs=n.inputs.into_iter().map(|(port,value)|Ok((port,from_value::<ControlRecord>(value,"/controls")?.control))).collect::<Result<BTreeMap<_,_>>>()?;
            visible.extend(control_ops::insert_with_descriptor(&mut g,&n.id,&n.op,inputs,n.value_descriptor)?);
        }else if n.op==crate::COMPOSITE_CALL{
            let dep=match n.inputs.get("recipe").map(|v|from_value::<Input>(v.clone(),"/dependencies")).transpose()?{Some(Input::Dependency{dependency})=>dependency,_=>return Err(schema("/dependencies","exact call pin required"))};
            let record=session.resolve(&deps.get(&dep).ok_or_else(||schema("/dependencies","missing pin"))?.r#ref,"/dependencies")?;
            let mut parameters=BTreeSet::new();
            for (port,raw) in n.inputs{if let Some(id)=port.strip_prefix("p."){
                let descriptor=record.public_descriptor(id)?;
                let ep=Endpoint::new(&n.id,&port);visible.insert(ep.clone());
                g.slots.insert(ep,Slot{descriptor,control:from_value::<ControlRecord>(raw,"/controls")?.control});parameters.insert(id.to_owned());
            }}
            calls.insert(n.id,(record,parameters));
        }else{
            let sig=registry::signature(&n.op).filter(|_|Op::from_id(&n.op).is_some()&&!authoring::retired_authoring_operator(&n.op)).ok_or_else(||schema("/nodes","unknown operator in exact Uniform scope"))?;
            for p in &sig.inputs{let ty=p.ty.as_str();if ty.starts_with("U.")&&!matches!(ty,"U.enum"|"U.ramp"){
                let d=descriptor(&n.op,&p.id)?;let ep=Endpoint::new(&n.id,&p.id);visible.insert(ep.clone());
                let value=n.inputs.get(&p.id).ok_or_else(||schema("/controls","missing authored input"))?;
                g.slots.insert(ep,Slot{descriptor:d.canonical,control:from_value::<ControlRecord>(value.clone(),"/controls")?.control});
            }}
        }
    }
    let (_,exports)=attach_scopes(&raw,&mut g,&visible,&calls,session,budget,depth)?;
    budget.active.remove(child.key());Ok((g,exports))
}

#[derive(Default)]
pub(super) struct Budget{calls:usize,nodes:usize,bytes:usize,active:BTreeSet<String>}

/// Expose only the declared call output aliases. Private namespaced outputs
/// are needed by their own graph, but no persisted root reference may name one.
pub(super) fn attach_scopes(raw:&Value,g:&mut Graph,visible:&BTreeSet<Endpoint>,calls:&BTreeMap<String,(ResolvedPcsRecipeRevision,BTreeSet<String>)>,session:&Session<'_>,budget:&mut Budget,depth:usize)->Result<(BTreeSet<Endpoint>,BTreeMap<String,Endpoint>)>{
    let locals=g.slots.keys().cloned().collect::<Vec<_>>();
    let params=g.parameters.keys().cloned().collect::<BTreeSet<_>>();
    let mut outputs=g.outputs.keys().cloned().collect::<BTreeSet<_>>();
    let mut occupied_nodes=raw["nodes"].as_array().ok_or_else(||schema("/nodes","array required"))?.iter().filter_map(|n|n["id"].as_str().map(str::to_owned)).collect::<BTreeSet<_>>();
    for (call,(child,bound)) in calls {
        let source:Value=parse(child.recipe_json())?;
        if declarations(&source)?.is_empty(){continue;}
        let (projected,exports)=child_projection(child,session,budget,depth+1)?;
        let scope=format!("{call}/{}",child.key());
        let private_nodes=projected.slots.keys().chain(projected.outputs.keys()).map(|ep|ep.node_id.clone()).collect::<BTreeSet<_>>();
        for node in private_nodes{if !occupied_nodes.insert(namespaced(&scope,"node",&node)){return Err(schema("/controls","private scope node collision"));}}
        for (id,mut p) in projected.parameters {
            let new=namespaced(&scope,"param",&id);
            let public=p.public;p.public=false;
            if g.parameters.insert(new.clone(),p).is_some(){return Err(schema("/controls","scoped parameter collision"));}
            if public&&bound.contains(&id){if g.parameter_bindings.insert(new,Endpoint::new(call,&format!("p.{id}"))).is_some(){return Err(schema("/controls","scoped binding collision"));}}
        }
        for (id,ep) in projected.parameter_bindings{if g.parameter_bindings.insert(namespaced(&scope,"param",&id),scoped_endpoint(&scope,&ep)).is_some(){return Err(schema("/controls","nested binding collision"));}}
        for (ep,mut slot) in projected.slots {
            if let Some(source)=&mut slot.control.source{remap_source(&scope,source);}
            if g.slots.insert(scoped_endpoint(&scope,&ep),slot).is_some(){return Err(schema("/controls","scoped slot collision"));}
        }
        for (ep,target) in projected.outputs{if g.outputs.insert(scoped_endpoint(&scope,&ep),scoped_endpoint(&scope,&target)).is_some(){return Err(schema("/controls","scoped output collision"));}}
        for (id,target) in exports {
            let ep=Endpoint::new(call,&id);
            if !outputs.insert(ep.clone())||g.outputs.insert(ep,scoped_endpoint(&scope,&target)).is_some(){return Err(schema("/controls","duplicate call export"));}
        }
    }
    // Validate original sources against local declarations BEFORE considering
    // the private namespace. Also validate generated math slots via their real
    // public input references. The resolver then proves exact cross-scope DAG.
    for ep in locals{if let Some(s)=&g.slots[&ep].control.source{source_allowed(s,visible,&outputs,&params)?;}}
    let exports=export_slots(raw,g,visible,&outputs,&params)?;
    Ok((outputs,exports))
}
