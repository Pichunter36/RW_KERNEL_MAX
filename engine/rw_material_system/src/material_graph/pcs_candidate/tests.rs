use super::*;
const FIXTURE: &str = include_str!("../../../resources/pcs_candidates/SHARED_MATERIAL_BLEND.json");
fn read(d: &Json) -> Result<UnifiedGraph> {
    prepare_material_candidate(&d.to_string(), &BTreeSet::from(["user:result"]), &BTreeSet::new(), &BTreeSet::new())
}
fn fixture() -> Json { serde_json::from_str(FIXTURE).unwrap() }
fn op(g: &UnifiedGraph, id: &str, port: &str) -> Operator {
    g.nodes.iter().find(|n| n.id == id).unwrap().local_operator(port).unwrap()
}
// A narrow test adapter for this uniform fixture only. It is not the Host's
// general scene lowering; it supplies the existing compiler Document and IR.
pub(super) fn plan(g: &UnifiedGraph) -> ir::ExecutionPlan {
    plan_for_material(g, "user:result")
}
// This fixture adapter produces a single IR instance per scene material.
// Other scene material sinks are not edges of this instance.
pub(super) fn plan_for_material(g: &UnifiedGraph, material_id: &str) -> ir::ExecutionPlan {
    let target = format!("material/{material_id}");
    assert_eq!(g.edges.iter().filter(|e| e.to.node == target && e.to.port == "bundle").count(), 1);
    let mut nodes = Vec::new(); let mut edges = Vec::new();
    let mut reserved=g.nodes.iter().map(|n|n.id.clone()).collect::<BTreeSet<_>>();reserved.insert("result".into());
    let mut literal_index=0usize;
    for n in &g.nodes {
        nodes.push(Node { id:n.id.clone(), operation:n.operation.clone() });
        for (port,_) in n.operation.inputs() {
            if g.edges.iter().any(|e| e.to.node == format!("operator/{}",n.id) && e.to.port == port) { continue; }
            // Expanded module IDs already occupy the 64-byte ID budget.
            // Allocate an independent fixture-only literal identity, not a suffix.
            let id=loop{literal_index+=1;let candidate=format!("test_literal_{literal_index}");if reserved.insert(candidate.clone()){break candidate;}};
            nodes.push(Node { id:id.clone(), operation:n.local_operator(port).unwrap() });
            edges.push(Edge { from:Endpoint::new(&id,"value"), to:Endpoint::new(&n.id,port) });
        }
    }
    nodes.push(Node{id:"result".into(),operation:Operator::Output});
    for e in &g.edges {
        if e.to.node.starts_with("material/") && e.to.node != target { continue; }
        let a=e.from.node.strip_prefix("operator/").unwrap();
        let to=e.to.node.strip_prefix("operator/").map(|n| Endpoint::new(n,&e.to.port)).unwrap_or_else(||Endpoint::new("result","material"));
        edges.push(Edge { from:Endpoint::new(a,&e.from.port),to });
    }
    let doc=Document { schema:SCHEMA.into(), definitions:vec![Definition{id:"test".into(),nodes,edges}], instances:vec![Instance{material_id:material_id.into(),definition_id:"test".into(),overrides:vec![]}] };
    doc.plan_instance(material_id,&BTreeMap::new(),||false).unwrap()
}
#[test]
fn exact_local_projection_and_existing_ir_parity() {
    let d=fixture();let g=read(&d).unwrap();
    assert_eq!(g.schema,UNIFIED_SCHEMA);assert_eq!(g.nodes.len(),3);
    assert_eq!(op(&g,"blend","mask"),Operator::MaskValue{value:0.25});
    assert_eq!(op(&g,"base","roughness"),Operator::Float{value:0.5});
    assert_eq!(op(&g,"top","roughness"),Operator::Float{value:0.5});
    assert_eq!(op(&g,"top","baseColor"),Operator::Color{value:[1.,0.,0.]});
    let mut literal=fixture();literal["controls"]=json!({"parameters":[],"nodes":[],"slots":[]});
    literal["nodes"][2]["locals"]["mask"]=json!({"type":"V.mask","value":0.25});
    let a=plan(&g); let b=plan(&read(&literal).unwrap());
    assert_eq!(a.identity(),b.identity());
    assert_eq!(a.nodes()[a.roots()["base_color"]].value(),&ir::PlanValue::Constant(Constant::Color([0.25,0.,0.75])));
    assert_eq!(d["nodes"][2]["locals"]["mask"]["value"],json!(0.5));
}
#[test]
fn shared_update_and_restore_local_without_mutating_authoring() {
    let mut d=fixture(); d["controls"]["parameters"][0]["default"]=json!(0.5);
    let g=read(&d).unwrap();assert_eq!(op(&g,"base","roughness"),Operator::Float{value:0.75});assert_eq!(op(&g,"top","roughness"),Operator::Float{value:0.75});
    d["controls"]["slots"][0]["control"].as_object_mut().unwrap().remove("source");
    assert_eq!(op(&read(&d).unwrap(),"blend","mask"),Operator::MaskValue{value:0.5});
    assert_eq!(d["nodes"][2]["locals"]["mask"]["value"],json!(0.5));
}
#[test]
fn inactive_local_not_part_of_existing_ir_identity() {
    let mut d=fixture();let a=plan(&read(&d).unwrap());
    d["controls"]["slots"][0]["control"]["local"]["value"]=json!(0.75);
    d["nodes"][2]["locals"]["mask"]["value"]=json!(0.75);
    assert_eq!(a.identity(),plan(&read(&d).unwrap()).identity());
    d["controls"]["slots"][0]["control"]["local"]["value"]=json!(1.1);
    d["nodes"][2]["locals"]["mask"]["value"]=json!(1.1);
    assert!(read(&d).is_err());
}
#[test]
fn rejects_conflicting_mirror_duplicate_and_edge() {
    let mut d=fixture();d["nodes"][2]["locals"]["mask"]["value"]=json!(0.75);
    assert!(read(&d).is_err());
    let mut d=fixture();let copy=d["controls"]["slots"][0].clone();d["controls"]["slots"].as_array_mut().unwrap().push(copy);assert!(read(&d).is_err());
    let mut d=fixture();d["nodes"].as_array_mut().unwrap().push(json!({"id":"mask","operation":{"operator":"value.mask@1","value":0.2}}));
    d["edges"].as_array_mut().unwrap().push(json!({"from":{"node":"operator/mask","port":"value"},"to":{"node":"operator/blend","port":"mask"}}));assert!(read(&d).is_err());
}
#[test]
fn rejects_public_hidden_unknown_and_out_of_range() {
    let mut d=fixture();d["controls"]["parameters"][0]["visibility"]=json!("public");assert!(read(&d).is_err());
    let mut d=fixture();d["controls"]["slots"][1]["control"]["source"]=json!({"kind":"input","nodeId":"add","portId":"pcs.internal.result"});assert!(read(&d).is_err());
    let mut d=fixture();d["controls"]["slots"][1]["target"]["portId"]=json!("transmission");assert!(read(&d).is_err());
    let mut d=fixture();d["controls"]["parameters"][0]["default"]=json!(1.);assert!(read(&d).is_err());
    let mut d=fixture();d["controls"]["slots"][0]["control"]["source"]=json!({"kind":"param","paramId":"rough"});assert!(read(&d).is_err());
    let mut d=fixture();d["controls"]["slots"][1]["control"]["source"]=json!({"kind":"input","nodeId":"top","portId":"roughness"});d["controls"]["slots"][2]["control"]["source"]=json!({"kind":"input","nodeId":"base","portId":"roughness"});assert!(read(&d).is_err());
}
#[test]
fn exact_existing_metadata_local_socket_census() {
    let rows=material_authoring_metadata()["operators"].as_object().unwrap();let mut supported=0;let mut pending=0;
    for (id,row) in rows {
        let mut raw=row["defaults"].clone();raw["operator"]=json!(id);
        let op:Operator=serde_json::from_value(raw).unwrap();
        for (port,_) in row["locals"].as_object().unwrap(){
            if port=="normal" { assert!(descriptor(&op,port,port).is_err());pending+=1; }
            else { assert!(descriptor(&op,port,port).is_ok(),"{id}/{port}");supported+=1; }
        }
    }
    assert_eq!((supported,pending),(36,1));
}

fn generator_fixture()->(Json,SceneGeneratorSources,BTreeMap<String,ResolvedPcsRecipeRevision>){
    let raw=include_str!("../../../../rw_texture_engine/resources/pcs_candidates/CIRCLE_OUTLINE.json");
    let mut recipe:Json=serde_json::from_str(raw).unwrap();
    let graph_id=format!("graph_{}","a".repeat(32));recipe["id"]=json!(graph_id);
    let record=json!({"schema":"rw.texture.recipeRevision/1","name":"Outline","recipe":recipe});
    // Compute exactly the same canonical internal record key as the existing catalog.
    use sha2::{Digest,Sha256};
    let key=format!("{:x}",Sha256::digest(serde_json::to_vec(&record).unwrap()));
    let revision=ResolvedPcsRecipeRevision::from_record(&key,&record.to_string()).unwrap();
    let a=format!("gi_{}","1".repeat(32));let b=format!("gi_{}","2".repeat(32));
    let instance=|id:&str|json!({"id":id,"name":"Outline","definition":{"kind":"project","id":graph_id,"revision":key},"overrides":{},"seed":1,"tileSizeMm":[100,100],"width":64,"height":64});
    let sources=serde_json::from_value(json!({"schema":"rw.scene.generatorSources/1","instances":[instance(&a),instance(&b)],"connections":[]})).unwrap();
    let mut d=fixture();
    d["controls"]["parameters"].as_array_mut().unwrap().push(json!({"id":"radius","type":"U.float","quantity":"length","unit":"mm","visibility":"internal","default":25}));
    for id in [&a,&b] {d["controls"]["slots"].as_array_mut().unwrap().push(json!({"target":{"nodeId":id,"portId":"parameter:mainRadius"},"control":{"local":{"kind":"literal","value":15},"source":{"kind":"param","paramId":"radius"}}}));}
    (d,sources,BTreeMap::from([(a,revision.clone()),(b,revision)]))
}
fn prepare_generators(d:&Json,s:&SceneGeneratorSources,r:&BTreeMap<String,ResolvedPcsRecipeRevision>)->Result<MaterialCandidatePlan>{prepare_material_candidate_with_generators(&d.to_string(),&BTreeSet::from(["user:result"]),&BTreeSet::new(),s,r)}
#[test]fn material_pcs_controls_exact_generator_instances_and_restores_local(){
    let (mut d,s,r)=generator_fixture();let first=prepare_generators(&d,&s,&r).unwrap();
    let a=&s.instances[0].id;let b=&s.instances[1].id;
    assert!(s.instances.iter().all(|i|i.overrides.is_empty()));
    let effective=first.effective_sources.as_ref().unwrap();
    assert_eq!(effective.instances[0].overrides["mainRadius"].as_f64(),Some(25.));
    assert_eq!(first.generator_plans[a].identity.effective_sha256,first.generator_plans[b].identity.effective_sha256);
    let slots=d["controls"]["slots"].as_array_mut().unwrap();slots.last_mut().unwrap()["control"].as_object_mut().unwrap().remove("source");
    let second=prepare_generators(&d,&s,&r).unwrap();
    assert_eq!(second.effective_sources.as_ref().unwrap().instances[1].overrides["mainRadius"].as_f64(),Some(15.));
    assert_eq!(first.generator_plans[a].identity.effective_sha256,second.generator_plans[a].identity.effective_sha256);
    assert_ne!(second.generator_plans[a].identity.effective_sha256,second.generator_plans[b].identity.effective_sha256);
    let pixels=|p:&CandidatePlan|rw_texture_engine::generate(&p.plan,||false).unwrap().outputs.remove(0).pixels;
    assert_ne!(pixels(&second.generator_plans[a]).as_ref(),pixels(&second.generator_plans[b]).as_ref());
}
#[test]fn material_pcs_rejects_private_revision_mirror_and_cycle(){
    let (d,s,r)=generator_fixture();let mut changed=d.clone();
    changed["controls"]["slots"].as_array_mut().unwrap().last_mut().unwrap()["target"]["portId"]=json!("parameter:border");
    assert!(prepare_generators(&changed,&s,&r).is_err());
    let mut stale=s.clone();stale.instances[0].definition.revision="b".repeat(64);assert!(prepare_generators(&d,&stale,&r).is_err());
    let mut conflict=s.clone();conflict.instances[0].overrides.insert("mainRadius".into(),json!(14));assert!(prepare_generators(&d,&conflict,&r).is_err());
    let mut cycle=d.clone();let slots=cycle["controls"]["slots"].as_array_mut().unwrap();let n=slots.len();
    slots[n-2]["control"]["source"]=json!({"kind":"input","nodeId":s.instances[1].id,"portId":"parameter:mainRadius"});
    slots[n-1]["control"]["source"]=json!({"kind":"input","nodeId":s.instances[0].id,"portId":"parameter:mainRadius"});
    assert!(prepare_generators(&cycle,&s,&r).is_err());
    let mut fake=d.clone();fake["edges"].as_array_mut().unwrap().push(json!({"from":{"node":format!("generator/{}",s.instances[0].id),"port":"raw:F.mask:missing"},"to":{"node":"operator/blend","port":"mask"},"conversion":{"policy":"fieldSample@1"}}));
    // Remove competing local mask control; the exact source output must fail.
    fake["controls"]["slots"].as_array_mut().unwrap().remove(0);
    assert!(prepare_generators(&fake,&s,&r).is_err());
}

#[test]fn material_pcs_passes_exact_nested_closure_without_rewriting_instances(){
    let (d,mut s,old)=generator_fixture();let leaf=old.values().next().unwrap().clone();
    let root_id=format!("graph_{}","b".repeat(32));
    let recipe=json!({"schema":"rw.texture.recipe/0.4","domain":"texture2d","id":root_id,"tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},
        "parameters":[{"id":"mainRadius","type":"U.float","quantity":"length","unit":"mm","visibility":"public","default":20,"min":0}],
        "dependencies":{"leaf":{"kind":"RECIPE","ref":leaf.local_pin()}},
        "nodes":[{"id":"nested","op":"recipe.call@1","inputs":{"recipe":{"dependency":"leaf"},"p.mainRadius":{"control":{"local":{"kind":"default"},"source":{"kind":"param","paramId":"mainRadius"}}}}}],
        "outputs":[{"id":"result","semantic":"mask","encoding":"data16.r","source":{"node":"nested","port":"result"}}]});
    let record=json!({"schema":"rw.texture.recipeRevision/1","name":"Nested outline","recipe":recipe});
    use sha2::{Digest,Sha256};let key=format!("{:x}",Sha256::digest(serde_json::to_vec(&record).unwrap()));
    let revision=ResolvedPcsRecipeRevision::from_record(&key,&record.to_string()).unwrap();
    for i in &mut s.instances{i.definition.id=root_id.clone();i.definition.revision=key.clone();}
    let roots=s.instances.iter().map(|i|(i.id.clone(),revision.clone())).collect();
    assert!(prepare_generators(&d,&s,&roots).is_err());
    let result=prepare_material_candidate_with_generator_closure(&d.to_string(),&BTreeSet::from(["user:result"]),&BTreeSet::new(),&s,&roots,&[leaf]).unwrap();
    assert!(s.instances.iter().all(|i|i.overrides.is_empty()));
    let effective=result.effective_sources.as_ref().unwrap();assert!(effective.instances.iter().all(|i|i.overrides["mainRadius"].as_f64()==Some(25.)));
    let a=&result.generator_plans[&s.instances[0].id];let b=&result.generator_plans[&s.instances[1].id];
    assert_eq!(a.identity.effective_sha256,b.identity.effective_sha256);
    assert_eq!(rw_texture_engine::generate(&a.plan,||false).unwrap().outputs[0].pixels,rw_texture_engine::generate(&b.plan,||false).unwrap().outputs[0].pixels);
}

fn candidate_edit(raw:&str,command:Json)->Result<MaterialCandidateEdit>{
    use sha2::{Digest,Sha256};
    let request=json!({"expectedDocumentSha256":format!("{:x}",Sha256::digest(raw.as_bytes())),"command":command});
    prepare_material_edit_candidate(raw,&request.to_string(),&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new(),None,&BTreeMap::new(),&[])
}
#[test]fn material_edit_uses_shared_local_mutation_and_restores_mirror(){
    let r=candidate_edit(FIXTURE,json!({"kind":"setLocal","nodeId":"blend","portId":"mask","local":{"kind":"literal","value":0.75}})).unwrap();
    assert_eq!(op(&r.before.graph,"blend","mask"),op(&r.after.graph,"blend","mask"));
    assert_eq!(plan(&r.before.graph).identity(),plan(&r.after.graph).identity());
    let d:Json=serde_json::from_str(&r.document_json).unwrap();assert_eq!(d["nodes"][2]["locals"]["mask"]["value"],json!(0.75));
    let detached=candidate_edit(&r.document_json,json!({"kind":"disconnect","nodeId":"blend","portId":"mask"})).unwrap();
    assert_eq!(op(&detached.after.graph,"blend","mask"),Operator::MaskValue{value:0.75});
    let bound=candidate_edit(&detached.document_json,json!({"kind":"replaceSource","nodeId":"blend","portId":"mask","source":{"kind":"param","paramId":"mix"}})).unwrap();
    assert_eq!(op(&bound.after.graph,"blend","mask"),Operator::MaskValue{value:0.25});
    let changed=candidate_edit(&bound.document_json,json!({"kind":"setParameterDefault","paramId":"mix","value":0.6})).unwrap();
    assert_eq!(op(&changed.after.graph,"blend","mask"),Operator::MaskValue{value:0.6});
}
#[test]fn material_copy_preserves_output_and_remaps_control_and_spatial_references(){
    let r=candidate_edit(FIXTURE,json!({"kind":"copySelection","nodeIds":{"base":"baseB","top":"topB","blend":"blendB","add":"addB"},"internalParameterIds":{"rough":"roughB"}})).unwrap();
    let d:Json=serde_json::from_str(&r.document_json).unwrap();
    let node=d["controls"]["nodes"].as_array().unwrap().iter().find(|n|n["id"]=="addB").unwrap();assert_eq!(node["inputs"]["a"]["control"]["source"]["paramId"],"roughB");
    let slots=d["controls"]["slots"].as_array().unwrap();
    let copied=|n:&str,p:&str|slots.iter().find(|s|s["target"]["nodeId"]==n&&s["target"]["portId"]==p).unwrap();
    assert_eq!(copied("baseB","roughness")["control"]["source"]["nodeId"],"addB");
    assert_eq!(copied("topB","roughness")["control"]["source"]["refs"]["r"]["paramId"],"roughB");
    assert!(r.retained_references.contains(&"parameter:mix".to_owned()));
    assert!(r.retained_references.contains(&"parameter:tint".to_owned()));
    assert_eq!(r.after.graph.edges.iter().filter(|e|e.to.node=="material/user:result").count(),1);
    assert!(r.after.graph.edges.iter().any(|e|e.from.node=="operator/baseB"&&e.to.node=="operator/blendB"));
    assert_eq!(op(&r.before.graph,"blend","mask"),op(&r.after.graph,"blend","mask"));
    assert_eq!(op(&r.before.graph,"top","roughness"),op(&r.after.graph,"top","roughness"));
}
#[test]fn material_edit_rejects_conflicts_without_mutating_original(){
    for command in [
        json!({"kind":"copySelection","nodeIds":{"base":"blend"}}),
        json!({"kind":"copySelection","nodeIds":{"blend":"blendB"},"internalParameterIds":{"rough":"roughB"}}),
        json!({"kind":"replaceSource","nodeId":"blend","portId":"mask","source":{"kind":"input","nodeId":"blend","portId":"mask"}}),
        json!({"kind":"setLocal","nodeId":"blend","portId":"mask","local":{"kind":"literal","value":2}}),
        json!({"kind":"setParameterDefault","paramId":"mix","value":2}),
    ]{assert!(candidate_edit(FIXTURE,command).is_err());}
    assert!(read(&fixture()).is_ok());
    let r=prepare_material_edit_candidate(FIXTURE,r#"{"expectedDocumentSha256":"stale","command":{"kind":"disconnect","nodeId":"blend","portId":"mask"}}"#,&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new(),None,&BTreeMap::new(),&[]).unwrap_err();
    assert_eq!(r.code,"PCS_EDIT_STALE");
}


#[test]
fn pcs_value_parameters_are_native_controls_not_spatial_input_mirrors(){
    let users=BTreeSet::from(["user:result"]);let systems=BTreeSet::new();let generators=BTreeSet::new();
    let raw=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[
        {"id":"number","operation":{"operator":"value.float@1","value":0.125}},
        {"id":"color","operation":{"operator":"value.color@1","value":[0.25,0.5,0.75]}},
        {"id":"mask","operation":{"operator":"value.mask@1","value":0.5}},
        {"id":"normal","operation":{"operator":"value.normal@1","value":[0,0,1]}}
    ],"edges":[],"controls":{"parameters":[],"nodes":[],"slots":[]}}).to_string();
    let complete=complete_material_local_controls(&raw,&users,&systems,&generators).unwrap();
    let doc:Json=serde_json::from_str(&complete).unwrap();assert_eq!(doc["controls"]["slots"].as_array().unwrap().len(),3);
    assert_eq!(complete_material_local_controls(&complete,&users,&systems,&generators).unwrap(),complete);
    let transact=|raw:&str,command:Json|{
        use sha2::{Digest,Sha256};
        prepare_material_edit_candidate(raw,&json!({"expectedDocumentSha256":format!("{:x}",Sha256::digest(raw.as_bytes())),"command":command}).to_string(),&users,&systems,&generators,None,&BTreeMap::new(),&[])
    };
    let bind=transact(&complete,json!({"kind":"exposeParameter","nodeId":"number","portId":"value","paramId":"shared"})).unwrap();
    let changed=transact(&bind.document_json,json!({"kind":"setParameterDefault","paramId":"shared","value":0.75})).unwrap();
    assert_eq!(changed.after.graph.nodes[0].operation,Operator::Float{value:0.75});
    let fallback=transact(&changed.document_json,json!({"kind":"setLocal","nodeId":"number","portId":"value","local":{"kind":"literal","value":0.25}})).unwrap();
    assert_eq!(fallback.after.graph.nodes[0].operation,Operator::Float{value:0.75});
    let unbound=transact(&fallback.document_json,json!({"kind":"disconnect","nodeId":"number","portId":"value"})).unwrap();
    assert_eq!(unbound.after.graph.nodes[0].operation,Operator::Float{value:0.25});assert!(unbound.after.graph.nodes[0].locals.is_empty());
    assert!(transact(&unbound.document_json,json!({"kind":"replaceSource","nodeId":"mask","portId":"value","source":{"kind":"param","paramId":"shared"}})).is_err());
    let rgb=transact(&unbound.document_json,json!({"kind":"setLocal","nodeId":"color","portId":"value","local":{"kind":"literal","value":[0.5,0.25,0.0]}})).unwrap();
    assert_eq!(rgb.after.graph.nodes[1].operation,Operator::Color{value:[0.5,0.25,0.]});
    let mut invalid:Json=serde_json::from_str(&rgb.document_json).unwrap();invalid["nodes"][1]["operation"]["value"]=json!([0,0,0]);assert!(read(&invalid).is_err());
}

#[test]
fn pcs_physical_mapping_controls_preserve_units_math_and_component_fallback(){
    let users=BTreeSet::from(["user:result"]);let systems=BTreeSet::new();let generators=BTreeSet::new();
    let mut d=fixture();d["nodes"].as_array_mut().unwrap().push(json!({"id":"mapping","operation":{"operator":"mapping.metric@1","repeatMm":[100,80],"rotationDeg":0,"offsetU":0,"offsetV":0,"address":"wrap"}}));
    let complete=complete_material_local_controls(&d.to_string(),&users,&systems,&generators).unwrap();d=serde_json::from_str(&complete).unwrap();
    d["controls"]["nodes"].as_array_mut().unwrap().extend([
        json!({"id":"length","op":"control.length@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":25}}}}}),
        json!({"id":"scale","op":"control.mul.lengthScalar@1","inputs":{"a":{"control":{"local":{"kind":"default"},"source":{"kind":"edge","nodeId":"length","portId":"out"}}},"b":{"control":{"local":{"kind":"literal","value":2}}}}})
    ]);
    let index=d["controls"]["slots"].as_array().unwrap().iter().position(|s|s["target"]["nodeId"]=="mapping"&&s["target"]["portId"]=="repeatMm").unwrap();
    d["controls"]["slots"][index]["control"]["source"]=json!({"kind":"components","items":{"x":{"kind":"edge","nodeId":"scale","portId":"out"}}});
    let g=read(&d).unwrap();let mapping=g.nodes.iter().find(|n|n.id=="mapping").unwrap();assert!(matches!(&mapping.operation,Operator::Metric{repeat_mm,..} if *repeat_mm==[50.,80.]));
    assert_eq!(d["nodes"].as_array().unwrap().last().unwrap()["operation"]["repeatMm"],json!([100,80]));
    let exposed=candidate_edit(&d.to_string(),json!({"kind":"exposeParameter","nodeId":"length","portId":"value","paramId":"sharedLength"})).unwrap();
    let changed=candidate_edit(&exposed.document_json,json!({"kind":"setParameterDefault","paramId":"sharedLength","value":30})).unwrap();
    assert!(matches!(&changed.after.graph.nodes.iter().find(|n|n.id=="mapping").unwrap().operation,Operator::Metric{repeat_mm,..} if *repeat_mm==[60.,80.]));
    let disconnected=candidate_edit(&changed.document_json,json!({"kind":"disconnect","nodeId":"mapping","portId":"repeatMm","component":"x"})).unwrap();
    assert!(matches!(&disconnected.after.graph.nodes.iter().find(|n|n.id=="mapping").unwrap().operation,Operator::Metric{repeat_mm,..} if *repeat_mm==[100.,80.]));
    assert!(candidate_edit(&disconnected.document_json,json!({"kind":"replaceSource","nodeId":"mapping","portId":"rotationDeg","source":{"kind":"edge","nodeId":"scale","portId":"out"}})).is_err());
}

#[test]fn material_pcs_generator_lazy_edit_joint_local_fallback(){
    use sha2::{Digest,Sha256};
    let (mut d,mut sources,revisions)=generator_fixture();
    let id=sources.instances[0].id.clone();
    d["controls"]["slots"].as_array_mut().unwrap().retain(|s|s["target"]["nodeId"]!=id.as_str());
    sources.instances[0].overrides.insert("mainRadius".into(),json!(15));
    let users=BTreeSet::from(["user:result"]);let systems=BTreeSet::new();
    let ids=sources.instances.iter().map(|i|i.id.clone()).collect::<Vec<_>>();let generators=ids.iter().map(String::as_str).collect();
    let edit=|raw:&str,s:&SceneGeneratorSources,command:Json|{
        let expected=format!("{:x}",Sha256::digest(raw.as_bytes()));
        prepare_material_edit_candidate(raw,&json!({"expectedDocumentSha256":expected,"command":command}).to_string(),&users,&systems,&generators,Some(s),&revisions,&[])
    };
    let raw=d.to_string();let target=json!({"kind":"replaceSource","nodeId":id,"portId":"parameter:mainRadius","source":{"kind":"param","paramId":"radius"}});
    let linked=edit(&raw,&sources,target).unwrap();
    assert_eq!(linked.after.effective_sources.as_ref().unwrap().instances[0].overrides["mainRadius"].as_f64(),Some(25.));
    assert_eq!(linked.authored_sources.as_ref(),Some(&sources));
    // Freeze the exact active value, including the independent source mirror.
    let frozen=edit(&linked.document_json,&sources,json!({"kind":"makeLocalCurrent","nodeId":id,"portId":"parameter:mainRadius"})).unwrap();
    let authored_frozen=frozen.authored_sources.as_ref().unwrap();
    assert_eq!(authored_frozen.instances[0].overrides["mainRadius"].as_f64(),Some(25.));
    assert_eq!(authored_frozen.instances[1],sources.instances[1]);
    assert_eq!(frozen.before.generator_plans[&id].identity.effective_sha256,frozen.after.generator_plans[&id].identity.effective_sha256);
    let moved=edit(&frozen.document_json,authored_frozen,json!({"kind":"setParameterDefault","paramId":"radius","value":30})).unwrap();
    assert_eq!(moved.after.effective_sources.as_ref().unwrap().instances[0].overrides["mainRadius"].as_f64(),Some(25.));
    assert_eq!(moved.after.effective_sources.as_ref().unwrap().instances[1].overrides["mainRadius"].as_f64(),Some(30.));
    let local=edit(&linked.document_json,&sources,json!({"kind":"setLocal","nodeId":id,"portId":"parameter:mainRadius","local":{"kind":"literal","value":17}})).unwrap();
    let authored=local.authored_sources.as_ref().unwrap();assert_eq!(authored.instances[0].overrides["mainRadius"].as_f64(),Some(17.));
    assert_eq!(local.after.effective_sources.as_ref().unwrap().instances[0].overrides["mainRadius"].as_f64(),Some(25.));
    let disconnected=edit(&local.document_json,authored,json!({"kind":"disconnect","nodeId":id,"portId":"parameter:mainRadius"})).unwrap();
    assert_eq!(disconnected.after.effective_sources.as_ref().unwrap().instances[0].overrides["mainRadius"].as_f64(),Some(17.));
    let reset=edit(&disconnected.document_json,authored,json!({"kind":"setLocal","nodeId":id,"portId":"parameter:mainRadius","local":{"kind":"default"}})).unwrap();
    assert!(!reset.authored_sources.as_ref().unwrap().instances[0].overrides.contains_key("mainRadius"));
    assert!(edit(&raw,&sources,json!({"kind":"setLocal","nodeId":id,"portId":"parameter:border","local":{"kind":"literal","value":2}})).is_err());
    assert_eq!(sources.instances[0].overrides["mainRadius"].as_f64(),Some(15.));
}

#[test]fn material_pcs_copy_controlled_generator_keeps_exact_revision_and_fallback(){
    use sha2::{Digest,Sha256};
    let (d,mut sources,revisions)=generator_fixture();let old=sources.instances[0].id.clone();let new=format!("gi_{}","3".repeat(32));
    let users=BTreeSet::from(["user:result","user:other","user:third"]);let systems=BTreeSet::new();
    sources.instances[0].overrides.insert("mainRadius".into(),json!(15));
    for material in ["user:other","user:third"]{sources.connections.push(crate::generator_sources::GeneratorConnection{instance_id:old.clone(),output_id:"result".into(),material_id:material.into(),input:"specular_roughness".into(),channels:"r".into()});}
    let ids=sources.instances.iter().map(|i|i.id.as_str()).collect();let raw=d.to_string();let digest=format!("{:x}",Sha256::digest(raw.as_bytes()));
    let edit=|command:Json|prepare_material_edit_candidate(&raw,&json!({"expectedDocumentSha256":digest,"command":command}).to_string(),&users,&systems,&ids,Some(&sources),&revisions,&[]);
    let command=json!({"kind":"copySelection","nodeIds":{},"generatorIds":{(old.clone()):new}});
    let copied=edit(command.clone()).unwrap();let authored=copied.authored_sources.as_ref().unwrap();
    assert_eq!(authored.connections,sources.connections);assert_eq!(authored.instances[..2],sources.instances[..]);
    let clone=authored.instances.last().unwrap();assert_eq!(clone.id,new);assert_eq!(clone.definition,sources.instances[0].definition);assert_eq!(clone.overrides,sources.instances[0].overrides);
    let resolved=copied.after.effective_sources.as_ref().unwrap();assert_eq!(resolved.instances.last().unwrap().overrides["mainRadius"].as_f64(),Some(25.));
    assert_eq!(copied.before.generator_plans[&old].identity.effective_sha256,copied.after.generator_plans[&new].identity.effective_sha256);
    let doc:Json=serde_json::from_str(&copied.document_json).unwrap();let slots=doc["controls"]["slots"].as_array().unwrap();let slot=|id:&str|slots.iter().find(|s|s["target"]["nodeId"]==id).unwrap()["control"].clone();assert_eq!(slot(&old),slot(&new));
    let mut unique=command;unique["uniqueMaterialId"]=json!("user:other");let r=edit(unique).unwrap();let a=r.authored_sources.unwrap();assert_eq!(a.connections[0].instance_id,new);assert_eq!(a.connections[1].instance_id,old);
    assert!(edit(json!({"kind":"copySelection","nodeIds":{},"generatorIds":{(old.clone()):old}})).is_err());
}

#[test]
fn pcs_material_extended_math_clamp_mix_and_disconnect(){
    let users=BTreeSet::from(["user:result"]);let systems=BTreeSet::new();let generators=BTreeSet::new();
    let d=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[{"id":"number","operation":{"operator":"value.float@1","value":0.125}}],"edges":[],"controls":{"parameters":[],"nodes":[
        {"id":"mix","op":"control.mix.scalar@1","inputs":{"a":{"control":{"local":{"kind":"literal","value":0.2}}},"b":{"control":{"local":{"kind":"literal","value":0.8}}},"t":{"control":{"local":{"kind":"literal","value":0.5}}}}},
        {"id":"clamp","op":"control.clamp.scalar@1","inputs":{"value":{"control":{"local":{"kind":"default"},"source":{"kind":"edge","nodeId":"mix","portId":"out"}}},"min":{"control":{"local":{"kind":"literal","value":0.1}}},"max":{"control":{"local":{"kind":"literal","value":0.4}}}}}
    ],"slots":[{"target":{"nodeId":"number","portId":"value"},"control":{"local":{"kind":"literal","value":0.125},"source":{"kind":"edge","nodeId":"clamp","portId":"out"}}}]}});
    let raw=d.to_string();let graph=prepare_material_candidate(&raw,&users,&systems,&generators).unwrap();
    assert_eq!(graph.nodes[0].operation,Operator::Float{value:0.4});
    let edit=candidate_edit(&raw,json!({"kind":"disconnect","nodeId":"number","portId":"value"})).unwrap();
    assert_eq!(edit.after.graph.nodes[0].operation,Operator::Float{value:0.125});
    let mut invalid=d.clone();invalid["controls"]["nodes"][1]["inputs"]["min"]["control"]["local"]["value"]=json!(0.9);
    assert!(read(&invalid).is_err());
}

#[test]
fn material_pcs_resource_clipboard_clones_exact_controlled_generator_and_closed_edges(){
    use sha2::{Digest,Sha256};
    let (mut source,mut snapshot,known)=generator_fixture();
    let old=snapshot.instances[0].id.clone();let fresh=format!("gi_{}","3".repeat(32));
    snapshot.instances.truncate(1);
    // A selected Generator and its Uniform source can be copied without any
    // old scene assignments, even to a document with no composition yet.
    let target=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[],"edges":[],"controls":{"nodes":[],"slots":[],"parameters":[]}});
    let raw=target.to_string();let digest=format!("{:x}",Sha256::digest(raw.as_bytes()));
    let users=BTreeSet::new();let systems=BTreeSet::new();let ids=BTreeSet::new();let context=SceneGeneratorSources::default();
    let revisions=BTreeMap::from([(fresh.clone(),known[&old].clone())]);
    let command=json!({"kind":"pasteSelection","sourceDocument":source,"sourceGeneratorSources":snapshot,"nodeIds":{(old.clone()):fresh},"parameterIds":{"radius":"newRadius"}});
    let run=|command:Json,exact:&BTreeMap<String,ResolvedPcsRecipeRevision>|prepare_material_edit_candidate(&raw,&json!({"expectedDocumentSha256":digest,"command":command}).to_string(),&users,&systems,&ids,Some(&context),exact,&[]);
    let result=run(command.clone(),&revisions).unwrap();
    let authored=result.authored_sources.as_ref().unwrap();let mut expected=snapshot.instances[0].clone();expected.id=fresh.clone();assert_eq!(authored.instances,vec![expected]);assert!(authored.connections.is_empty());
    let pasted:Json=serde_json::from_str(&result.document_json).unwrap();assert_eq!(pasted["controls"]["slots"][0]["control"]["source"]["paramId"],"newRadius");
    assert_eq!(result.after.effective_sources.as_ref().unwrap().instances[0].overrides["mainRadius"].as_f64(),Some(25.));
    assert!(run(command.clone(),&BTreeMap::new()).is_err());
    let mut bad=command.clone();bad["sourceGeneratorSources"]["instances"][0]["definition"]["revision"]=json!("b".repeat(64));assert!(run(bad,&revisions).is_err());
    let mut bad=command;bad["parameterIds"]=json!({});assert!(run(bad,&revisions).is_err());
    source["controls"]["slots"].as_array_mut().unwrap().retain(|s|s["target"]["nodeId"]!="blend");
    source["edges"].as_array_mut().unwrap().push(json!({"from":{"node":format!("generator/{old}"),"port":"raw:F.mask:result"},"to":{"node":"operator/blend","port":"mask"},"conversion":{"policy":"fieldSample@1"}}));
    let command=json!({"kind":"pasteSelection","sourceDocument":source,"sourceGeneratorSources":snapshot,"nodeIds":{(old.clone()):fresh,"base":"baseB","top":"topB","blend":"blendB","add":"addB"},"parameterIds":{"radius":"newRadius","rough":"newRough","tint":"newTint"}});
    let result=run(command.clone(),&revisions).unwrap();let pasted:Json=serde_json::from_str(&result.document_json).unwrap();assert!(pasted["edges"].as_array().unwrap().iter().any(|e|e["from"]["node"]==format!("generator/{fresh}")&&e["to"]["node"]=="operator/blendB"));
    let mut bad=command;bad["nodeIds"].as_object_mut().unwrap().remove(&old);assert!(run(bad,&revisions).is_err());
}

#[test]fn embedded_project_generator_live_controls_exact_snapshot_and_expand(){
    embedded_generator_live_controls_exact_snapshot_and_expand(false);
}
#[test]fn embedded_system_generator_live_controls_exact_snapshot_and_expand(){
    embedded_generator_live_controls_exact_snapshot_and_expand(true);
}
fn embedded_generator_live_controls_exact_snapshot_and_expand(system:bool){
    use super::module_candidate::*;
    use crate::project_library::{self as lib,ObjectRef,ObjectKind};
    let (mut d,mut s,mut r)=generator_fixture();
    if system{
        let raw=rw_texture_engine::authoring_builtin_recipe_source("pcs_outline").unwrap();
        for i in &mut s.instances{
            i.definition.kind=SourceKind::System;
            i.definition.id="pcs_outline".into();
            i.definition.revision=lib::digest(raw.as_bytes());
        }
        r.clear();
        let mut stale=s.clone();stale.instances[0].definition.revision="b".repeat(64);
        assert!(prepare_generators(&d,&stale,&r).is_err());
        let mut private=d.clone();private["controls"]["slots"].as_array_mut().unwrap().last_mut().unwrap()["target"]["portId"]=json!("parameter:border");
        assert!(prepare_generators(&private,&s,&r).is_err());
        let mut exposed=d.clone();let node=s.instances[0].id.clone();
        exposed["controls"]["slots"].as_array_mut().unwrap().retain(|slot|slot["target"]["nodeId"]!=node.as_str());
        let raw=exposed.to_string();let request=json!({"expectedDocumentSha256":lib::digest(raw.as_bytes()),"command":{"kind":"exposeParameter","nodeId":node,"portId":"parameter:mainRadius","paramId":"systemRadius"}});
        let generators=s.instances.iter().map(|i|i.id.as_str()).collect();
        let edit=prepare_material_edit_candidate(&raw,&request.to_string(),&BTreeSet::from(["user:result"]),&BTreeSet::new(),&generators,Some(&s),&r,&[]).unwrap();
        assert_eq!(edit.after.effective_sources.as_ref().unwrap().instances[0].overrides["mainRadius"].as_f64(),Some(20.));
    }
    let a=s.instances[0].id.clone();let b=s.instances[1].id.clone();
    // Select the existing blend closure and one Generator, but retain the
    // shared radius parameter and second Generator in the parent scene.
    d["controls"]["slots"].as_array_mut().unwrap().remove(0);
    d["edges"].as_array_mut().unwrap().push(json!({"from":{"node":format!("generator/{a}"),"port":"raw:F.mask:result"},"to":{"node":"operator/blend","port":"mask"},"conversion":{"policy":"fieldSample@1"}}));
    let selection=vec!["base".into(),"top".into(),"blend".into(),"add".into(),a.clone()];
    let before=prepare_generators(&d,&s,&r).unwrap();
    let mut c=material_module_from_selection_with_generator_controls(&d.to_string(),&selection,true,&s,&r).unwrap();
    if !system{let rev=&r[&a];c.objects=vec![ObjectRef{kind:ObjectKind::RecipeRevision,key:rev.key().into(),bytes:rev.byte_len() as u64}];}else{assert!(c.objects.is_empty());}
    let rows=c.payload["graph"]["generatorControlDescriptors"].as_array().unwrap();assert_eq!(rows.len(),1);assert_eq!(rows[0]["descriptor"]["quantity"],"length");
    let verified=validate_material_module_generator_controls(&c.payload,&r,&[]).unwrap();assert_eq!(verified.instances.len(),1);
    assert_eq!(validate_material_module_generator_controls(&c.payload,&BTreeMap::new(),&[]).is_ok(),system);
    let mut forged=c.payload.clone();forged["graph"]["generatorControlDescriptors"][0]["descriptor"]["default"]=json!(21);
    assert!(validate_material_module_generator_controls(&forged,&r,&[]).is_err());
    let mut missing=c.payload.clone();missing["graph"].as_object_mut().unwrap().remove("generatorControlDescriptors");assert!(validate_material_module_generator_controls(&missing,&r,&[]).is_err());
    let key=lib::digest(&serde_json::to_vec(&c).unwrap());let entry_id=format!("le_{}","a".repeat(64));
    let call=MaterialModuleCall{id:"grouped".into(),name:"Group".into(),entry_id:entry_id.clone(),revision:key.clone(),overrides:BTreeMap::new()};
    let (after,sources)=edit_material_module_document_with_sources(&d.to_string(),MaterialModuleEdit::Extract{call,selection},Some(SceneMaterialModuleRevision{entry_id,revision:key,closure:c}),&s).unwrap();
    assert_eq!(sources.instances.len(),1);assert_eq!(sources.instances[0].id,b);
    let after_doc:Json=serde_json::from_str(&after).unwrap();let prepared=prepare_generators(&after_doc,&sources,&r).unwrap();
    let private=prepared.effective_sources.as_ref().unwrap().instances.iter().find(|i|i.id!=b).unwrap();assert_eq!(private.overrides["mainRadius"].as_f64(),Some(25.));
    assert_eq!(before.generator_plans[&a].identity.effective_sha256,prepared.generator_plans[&private.id].identity.effective_sha256);
    let pixels=|p:&CandidatePlan|rw_texture_engine::generate(&p.plan,||false).unwrap().outputs.remove(0).pixels;
    assert_eq!(pixels(&before.generator_plans[&a]),pixels(&prepared.generator_plans[&private.id]));
    let mut changed=after_doc.clone();changed["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|p|p["id"]=="radius").unwrap()["default"]=json!(35);
    let live=prepare_generators(&changed,&sources,&r).unwrap();assert_eq!(live.effective_sources.as_ref().unwrap().instances.iter().find(|i|i.id!=b).unwrap().overrides["mainRadius"].as_f64(),Some(35.));
    assert_ne!(pixels(&prepared.generator_plans[&private.id]),pixels(&live.generator_plans[&private.id]));
    let (expanded,expanded_sources)=edit_material_module_document_with_sources(&after,MaterialModuleEdit::Expand{call_id:"grouped".into()},None,&sources).unwrap();
    let expanded_doc:Json=serde_json::from_str(&expanded).unwrap();assert!(expanded_doc.get("generatorControlDescriptors").is_none());
    let expanded_plan=prepare_generators(&expanded_doc,&expanded_sources,&r).unwrap();assert_eq!(prepared.generator_plans[&private.id].identity.effective_sha256,expanded_plan.generator_plans[&private.id].identity.effective_sha256);
    assert_eq!(pixels(&prepared.generator_plans[&private.id]),pixels(&expanded_plan.generator_plans[&private.id]));
}

#[test]
fn s158_uniform_bundle_pcs_native_mirror_and_quantities(){
 let raw=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[{"id":"physical","operation":{"operator":"bundle.uniform@1","properties":{"base_weight":0,"transmission_depth":300,"transmission_scatter_anisotropy":-0.5,"emission_color":[4,2,1],"geometry_thin_walled":false,"specular_ior":1.5}}}],"edges":[{"from":{"node":"operator/physical","port":"material"},"to":{"node":"material/user:result","port":"bundle"}}],"controls":{"parameters":[],"nodes":[],"slots":[]}}).to_string();
 let users=BTreeSet::from(["user:result"]);let complete=complete_material_local_controls(&raw,&users,&BTreeSet::new(),&BTreeSet::new()).unwrap();let v:Json=serde_json::from_str(&complete).unwrap();assert_eq!(v["controls"]["slots"].as_array().unwrap().len(),6);assert!(read(&v).is_ok());
 let updated=candidate_edit(&complete,json!({"kind":"setLocal","nodeId":"physical","portId":"transmission_depth","local":{"kind":"literal","value":420}})).unwrap();let after:Json=serde_json::from_str(&updated.document_json).unwrap();assert_eq!(after["nodes"][0]["operation"]["properties"]["transmission_depth"].as_f64(),Some(420.));
 assert!(candidate_edit(&complete,json!({"kind":"setLocal","nodeId":"physical","portId":"transmission_depth","local":{"kind":"literal","value":-1}})).is_err());assert!(candidate_edit(&complete,json!({"kind":"setLocal","nodeId":"physical","portId":"specular_ior","local":{"kind":"literal","value":1.8}})).is_ok());
}

#[test]fn s159_all_canonical_uniform_properties_receive_exact_pcs_slots(){
 use crate::surface_profile::{PROPERTIES,Kind};
 let properties=PROPERTIES.iter().map(|d|(d.id.to_owned(),if d.kind==Kind::Direction{json!({"frame":"explicit-world-direction","value":if d.quantity=="tangent"{[1.,0.,0.]}else{[0.,0.,1.]}})}else{crate::smart_bundle::uniform_authoring_default(d.id).unwrap()})).collect::<BTreeMap<_,_>>();
 let raw=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[{"id":"physical","operation":{"operator":"bundle.uniform@1","properties":properties}}],"edges":[{"from":{"node":"operator/physical","port":"material"},"to":{"node":"material/user:result","port":"bundle"}}],"controls":{"parameters":[],"nodes":[],"slots":[]}}).to_string();
 let complete=complete_material_local_controls(&raw,&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();let doc:Json=serde_json::from_str(&complete).unwrap();
 assert_eq!(doc["controls"]["slots"].as_array().unwrap().len(),41);assert_eq!(doc["nodes"],serde_json::from_str::<Json>(&raw).unwrap()["nodes"]);assert!(read(&doc).is_ok());
 let again=complete_material_local_controls(&complete,&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();assert_eq!(again,complete);
}
#[test]fn s159_physical_pcs_edit_expose_bind_disconnect_and_frame(){
 let raw=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[{"id":"physical","operation":{"operator":"bundle.uniform@1","properties":{"specular_ior":1.5,"coat_ior":1.3,"thin_film_thickness":0.45,"emission_luminance":1000,"geometry_normal":{"frame":"explicit-world-direction","value":[0,0,1]},"geometry_coat_normal":{"frame":"explicit-world-direction","value":[1,0,0]}}}}],"edges":[{"from":{"node":"operator/physical","port":"material"},"to":{"node":"material/user:result","port":"bundle"}}],"controls":{"parameters":[],"nodes":[],"slots":[]}}).to_string();
 let mut complete=complete_material_local_controls(&raw,&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();
 for (port,param,quantity,unit) in [("specular_ior","ior","ior",None),("thin_film_thickness","film","filmThickness",Some("um")),("emission_luminance","light","luminance",Some("cd/m2")),("geometry_normal","normal","worldDirection",None)]{
  let r=candidate_edit(&complete,json!({"kind":"exposeParameter","nodeId":"physical","portId":port,"paramId":param})).unwrap();complete=r.document_json;let doc:Json=serde_json::from_str(&complete).unwrap();let p=doc["controls"]["parameters"].as_array().unwrap().iter().find(|p|p["id"]==param).unwrap();assert_eq!(p["quantity"],quantity);assert_eq!(p.get("unit").and_then(Json::as_str),unit);
 }
 let bind=candidate_edit(&complete,json!({"kind":"replaceSource","nodeId":"physical","portId":"coat_ior","source":{"kind":"param","paramId":"ior"}})).unwrap();
 let r=candidate_edit(&bind.document_json,json!({"kind":"setParameterDefault","paramId":"ior","value":1.8})).unwrap();
 let Operator::BundleUniform{properties}=&r.after.graph.nodes[0].operation else{panic!("bundle")};assert_eq!(properties["specular_ior"].as_f64(),Some(1.8));assert_eq!(properties["coat_ior"].as_f64(),Some(1.8));
 let disconnected=candidate_edit(&r.document_json,json!({"kind":"disconnect","nodeId":"physical","portId":"coat_ior"})).unwrap();let Operator::BundleUniform{properties}=&disconnected.after.graph.nodes[0].operation else{panic!("bundle")};assert_eq!(properties["coat_ior"].as_f64(),Some(1.3));
 let rotated=candidate_edit(&complete,json!({"kind":"setParameterDefault","paramId":"normal","value":[0,1,0]})).unwrap();let Operator::BundleUniform{properties}=&rotated.after.graph.nodes[0].operation else{panic!("bundle")};assert_eq!(properties["geometry_normal"]["frame"],"explicit-world-direction");assert_eq!(properties["geometry_normal"]["value"],json!([0.0,1.0,0.0]));
 assert!(candidate_edit(&complete,json!({"kind":"setParameterDefault","paramId":"normal","value":[0,0,0]})).is_err());assert!(candidate_edit(&complete,json!({"kind":"setParameterDefault","paramId":"ior","value":0})).is_err());assert!(candidate_edit(&complete,json!({"kind":"replaceSource","nodeId":"physical","portId":"coat_ior","source":{"kind":"param","paramId":"film"}})).is_err());
}
#[test]fn s169_physical_range_endpoints_use_exact_pcs_quantities(){
 let raw=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[{"id":"number","operation":{"operator":"value.float@1","value":0.25}},{"id":"range","operation":{"operator":"bundle.physicalRange@1","semantic":"coat_ior","start":[1.2,0,0],"end":[2,0,0]}}],"edges":[{"from":{"node":"operator/number","port":"value"},"to":{"node":"operator/range","port":"value"}},{"from":{"node":"operator/range","port":"material"},"to":{"node":"material/user:result","port":"bundle"}}],"controls":{"parameters":[],"nodes":[],"slots":[]}}).to_string();
 let complete=complete_material_local_controls(&raw,&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();let doc:Json=serde_json::from_str(&complete).unwrap();assert_eq!(doc["controls"]["slots"].as_array().unwrap().len(),3);
 let exposed=candidate_edit(&complete,json!({"kind":"exposeParameter","nodeId":"range","portId":"end","paramId":"ior"})).unwrap();let doc:Json=serde_json::from_str(&exposed.document_json).unwrap();assert_eq!(doc["controls"]["parameters"][0]["quantity"],"ior");
 let changed=candidate_edit(&exposed.document_json,json!({"kind":"setParameterDefault","paramId":"ior","value":2.5})).unwrap();let range=changed.after.graph.nodes.iter().find(|n|n.id=="range").unwrap();let Operator::BundlePhysicalRange{end,..}=&range.operation else{panic!("range")};assert_eq!(*end,[2.5,0.,0.]);
 assert!(candidate_edit(&exposed.document_json,json!({"kind":"setParameterDefault","paramId":"ior","value":0})).is_err());
 let disconnected=candidate_edit(&changed.document_json,json!({"kind":"disconnect","nodeId":"range","portId":"end"})).unwrap();let range=disconnected.after.graph.nodes.iter().find(|n|n.id=="range").unwrap();let Operator::BundlePhysicalRange{end,..}=&range.operation else{panic!("range")};assert_eq!(*end,[2.,0.,0.]);
}

#[test]fn s181_material_make_local_current_preserves_active_ir_and_shared_parameter(){
    let r=candidate_edit(FIXTURE,json!({"kind":"makeLocalCurrent","nodeId":"blend","portId":"mask"})).unwrap();
    assert_eq!(op(&r.before.graph,"blend","mask"),op(&r.after.graph,"blend","mask"));
    assert_eq!(plan(&r.before.graph).identity(),plan(&r.after.graph).identity());
    let d:Json=serde_json::from_str(&r.document_json).unwrap();
    let slot=d["controls"]["slots"].as_array().unwrap().iter().find(|s|s["target"]["nodeId"]=="blend"&&s["target"]["portId"]=="mask").unwrap();
    assert!(slot["control"].get("source").is_none());assert_eq!(slot["control"]["local"]["value"].as_f64(),Some(0.25));
    assert_eq!(d["nodes"][2]["locals"]["mask"]["value"].as_f64(),Some(0.25));
    let moved=candidate_edit(&r.document_json,json!({"kind":"setParameterDefault","paramId":"mix","value":0.6})).unwrap();
    assert_eq!(op(&moved.after.graph,"blend","mask"),Operator::MaskValue{value:0.25});
    assert!(candidate_edit(&r.document_json,json!({"kind":"makeLocalCurrent","nodeId":"blend","portId":"mask"})).is_err());
    assert!(candidate_edit(FIXTURE,json!({"kind":"makeLocalCurrent","nodeId":"blend","portId":"mask","value":0.9})).is_err());
}

#[test]fn s187_material_rename_parameter_preserves_ir_and_live_values(){
    let bound=candidate_edit(FIXTURE,json!({"kind":"replaceSource","nodeId":"blend","portId":"mask","source":{"kind":"param","paramId":"mix"}})).unwrap();
    let rename=candidate_edit(&bound.document_json,json!({"kind":"renameParameter","paramId":"mix","newParamId":"blendAmount"})).unwrap();
    assert_eq!(plan(&rename.before.graph).identity(),plan(&rename.after.graph).identity());assert_eq!(rename.before.resolved_values,rename.after.resolved_values);
    let changed=candidate_edit(&rename.document_json,json!({"kind":"setParameterDefault","paramId":"blendAmount","value":0.6})).unwrap();assert_eq!(op(&changed.after.graph,"blend","mask"),Operator::MaskValue{value:0.6});
    assert!(candidate_edit(&bound.document_json,json!({"kind":"renameParameter","paramId":"mix","newParamId":"blend"})).is_err());
    assert!(candidate_edit(&rename.document_json,json!({"kind":"setParameterDefault","paramId":"mix","value":0.6})).is_err());
}
