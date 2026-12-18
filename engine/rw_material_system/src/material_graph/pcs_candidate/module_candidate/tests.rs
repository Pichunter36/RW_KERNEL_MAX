use super::*;
// Bundle payloads contain plan-local record indices, not semantic values.
// Compare the actual existing IR point evaluation (all channels, including
// bundle roots), and root names. A different traversal order is legitimate.
fn assert_constant_plan_parity(a:&ir::ExecutionPlan,b:&ir::ExecutionPlan){
    assert_eq!(a.roots().keys().collect::<Vec<_>>(),b.roots().keys().collect::<Vec<_>>());
    for root in a.roots().keys(){
        let empty=BTreeMap::new();
        assert_eq!(ir::evaluate_lattice_point(a,root,[0,0],&empty,||false).unwrap(),
                   ir::evaluate_lattice_point(b,root,[0,0],&empty,||false).unwrap(),"{root}");
    }
}

fn payload() -> Json {
    let mut graph:Json=serde_json::from_str(include_str!("../../../../resources/pcs_candidates/SHARED_MATERIAL_BLEND.json")).unwrap();
    graph["edges"].as_array_mut().unwrap().retain(|e|e["to"]["node"]!="material/user:result");
    graph["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|p|p["id"]=="mix").unwrap()["visibility"]=json!("public");
    json!({"schema":MATERIAL_MODULE_CONTRACT,"graph":graph,"inputs":[],"outputs":[{"id":"bundle","endpoint":{"node":"operator/blend","port":"material"}}]})
}
fn record(p:&Json)->(String,Closure,ResolvedMaterialModuleRevision){
    let closure=material_module_closure(&p.to_string()).unwrap();let key=library::digest(&serde_json::to_vec(&closure).unwrap());
    let resolved=ResolvedMaterialModuleRevision::from_closure(&key,&closure).unwrap();(key,closure,resolved)
}
fn entry()->String{format!("le_{}","a".repeat(64))}
fn parent(key:&str)->Json{json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[],"edges":[
    {"from":{"node":"module/first","port":"bundle"},"to":{"node":"material/user:first","port":"bundle"}},
    {"from":{"node":"module/second","port":"bundle"},"to":{"node":"material/user:second","port":"bundle"}}],
    "controls":{"nodes":[],"parameters":[],"slots":[]},"moduleCalls":[
    {"id":"first","name":"First","entryId":entry(),"revision":key,"overrides":{"mix":0.125}},
    {"id":"second","name":"Second","entryId":entry(),"revision":key,"overrides":{"mix":0.75}}]})}
fn prepared(doc:&Json, key:&str, r:&ResolvedMaterialModuleRevision)->Result<UnifiedGraph>{
    prepare_material_candidate_with_modules(&doc.to_string(),&BTreeSet::from(["user:first","user:second"]),&BTreeSet::new(),&BTreeSet::new(),&BTreeMap::from([((entry(),key.into()),r.clone())]))
}
#[test]
fn pcs_material_module_exact_calls_isolate_defaults_and_keep_typed_formula_refs(){
    let (key,_,r)=record(&payload());let doc=parent(&key);let before=doc.clone();
    assert_eq!(r.interface().parameters.len(),1);assert_eq!(r.interface().outputs[0].socket,Socket::Bundle);
    let g=prepared(&doc,&key,&r).unwrap();assert_eq!(doc,before);assert_eq!(g.nodes.len(),6);
    for (call,mask) in [("first",0.125),("second",0.75)]{
        let blend=private_id(call,"node","blend");let top=private_id(call,"node","top");
        assert_eq!(g.nodes.iter().find(|n|n.id==blend).unwrap().local_operator("mask"),Some(Operator::MaskValue{value:mask}));
        assert_eq!(g.nodes.iter().find(|n|n.id==top).unwrap().local_operator("roughness"),Some(Operator::Float{value:0.5}));
        assert!(g.edges.iter().any(|e|e.from.node==format!("operator/{blend}")&&e.to.node==format!("material/user:{call}")));
    }
    assert!(prepare_material_candidate(&doc.to_string(),&BTreeSet::from(["user:first","user:second"]),&BTreeSet::new(),&BTreeSet::new()).is_err());
}
#[test]
fn pcs_material_module_rejects_private_unknown_range_and_pin_bypass(){
    let (key,c,r)=record(&payload());assert!(ResolvedMaterialModuleRevision::from_closure(&"b".repeat(64),&c).is_err());
    for (name,value) in [("rough",json!(0.1)),("unknown",json!(0.1)),("mix",json!(1.5))]{
        let mut d=parent(&key);d["moduleCalls"][0]["overrides"]=json!({});d["moduleCalls"][0]["overrides"][name]=value;assert!(prepared(&d,&key,&r).is_err(),"{name}");
    }
    let mut d=parent(&key);d["moduleCalls"][0]["revision"]=json!("b".repeat(64));assert!(prepared(&d,&key,&r).is_err());
    let mut d=parent(&key);d["edges"][0]["from"]["node"]=json!(format!("operator/{}",private_id("first","node","blend")));d["edges"][0]["from"]["port"]=json!("material");assert!(prepared(&d,&key,&r).is_err());
    let mut d=parent(&key);d["controls"]["slots"]=json!([{"target":{"nodeId":private_id("first","node","blend"),"portId":"mask"},"control":{"local":{"kind":"literal","value":0.5}}}]);assert!(prepared(&d,&key,&r).is_err());
}
#[test]
fn pcs_material_module_required_spatial_ports_and_cross_call_cycles(){
    let mut p=payload();p["graph"]["edges"].as_array_mut().unwrap().retain(|e|e["to"]["port"]!="base");
    assert!(material_module_closure(&p.to_string()).is_err());
    p["inputs"]=json!([{"id":"base","endpoint":{"node":"operator/blend","port":"base"}}]);
    let (key,_,r)=record(&p);assert!(r.interface().inputs[0].required);assert_eq!(r.interface().inputs[0].socket,Socket::Bundle);
    let mut d=parent(&key);assert!(prepared(&d,&key,&r).is_err());
    let edges=d["edges"].as_array_mut().unwrap();for call in ["first","second"]{edges.push(json!({"from":{"node":"material/builtin:steel","port":"bundle"},"to":{"node":format!("module/{call}"),"port":"base"}}));}
    let run=|d:&Json|prepare_material_candidate_with_modules(&d.to_string(),&BTreeSet::from(["user:first","user:second"]),&BTreeSet::from(["builtin:steel"]),&BTreeSet::new(),&BTreeMap::from([((entry(),key.clone()),r.clone())]));
    assert!(run(&d).is_ok());d["edges"][2]["from"]=json!({"node":"module/second","port":"bundle"});d["edges"][3]["from"]=json!({"node":"module/first","port":"bundle"});assert!(run(&d).is_err());
}
#[test]
fn pcs_material_module_project_library_historical_exact_pin(){
    use library::{Repository,Metadata};
    let dir=std::env::temp_dir().join(format!("rw_material_module_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let repo=Repository::for_project(&dir,"module-project").unwrap();let other=Repository::for_project(&dir,"other-project").unwrap();
    let p=payload();let (key,c,_)=record(&p);let metadata=Metadata{name:"Blend Module".into(),folder_id:None,tags:vec![],description:String::new()};
    let initial=repo.list().unwrap();let saved=repo.save(&initial.etag,None,metadata.clone(),&c,&BTreeMap::new()).unwrap();let id=&saved.catalog.entries[0].id;
    assert_eq!(repo.resolve_material_module(id,&key).unwrap().key(),key);assert!(other.resolve_material_module(id,&key).is_err());
    let mut revised=p;revised["graph"]["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|p|p["id"]=="mix").unwrap()["default"]=json!(0.5);
    let (next,c2,_)=record(&revised);let replaced=repo.save(&saved.etag,Some(id),metadata.clone(),&c2,&BTreeMap::new()).unwrap();assert_ne!(key,next);assert_eq!(replaced.catalog.entries[0].revision,next);
    assert!(repo.peek(id,&key).is_err());assert!(repo.resolve_material_module(id,&key).is_ok());assert!(repo.resolve_material_module(id,&next).is_ok());
    let readback=Repository::for_project(&dir,"module-project").unwrap();assert_eq!(readback.list().unwrap().etag,replaced.etag);
    assert!(readback.save(&saved.etag,Some(id),metadata.clone(),&c,&BTreeMap::new()).is_err());
    let restored=readback.save(&replaced.etag,Some(id),metadata.clone(),&c,&BTreeMap::new()).unwrap();
    assert_eq!(restored.catalog.entries[0].revision,key);assert_eq!(restored.catalog.entries[0].previous,vec![next.clone()]);assert_ne!(restored.etag,saved.etag);
    assert_eq!(repo.resolve_material_module(id,&next).unwrap().key(),next);assert_eq!(repo.peek(id,&key).unwrap(),c);
    let mut invalid=c.clone();invalid.payload=json!({});assert!(repo.save(&restored.etag,Some(id),metadata,&invalid,&BTreeMap::new()).is_err());
    assert_eq!(repo.list().unwrap().etag,restored.etag);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn pcs_material_module_lowers_to_existing_ir_with_same_constant_result(){
    let (key,_,r)=record(&payload());let mut d=parent(&key);
    d["moduleCalls"].as_array_mut().unwrap().truncate(1);d["edges"].as_array_mut().unwrap().truncate(1);
    d["edges"][0]["to"]["node"]=json!("material/user:result");
    let g=prepare_material_candidate_with_modules(&d.to_string(),&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new(),&BTreeMap::from([((entry(),key),r)])).unwrap();
    let module=super::super::tests::plan(&g);
    let mut direct:Json=serde_json::from_str(include_str!("../../../../resources/pcs_candidates/SHARED_MATERIAL_BLEND.json")).unwrap();
    direct["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|p|p["id"]=="mix").unwrap()["default"]=json!(0.125);
    let direct=super::super::tests::plan(&prepare_material_candidate(&direct.to_string(),&BTreeSet::from(["user:result"]),&BTreeSet::new(),&BTreeSet::new()).unwrap());
    assert_constant_plan_parity(&module,&direct);
}
#[test]
fn pcs_material_module_scene_snapshot_and_native_edits(){
    let (key,closure,_)=record(&payload());
    let record=SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure};
    let mut doc=parent(&key);doc["moduleRevisions"]=json!([record.clone()]);
    let users=BTreeSet::from(["user:first","user:second"]);let empty=BTreeSet::new();
    let prepare=|d:&Json|prepare_material_candidate(&d.to_string(),&users,&empty,&empty);
    assert!(prepare(&doc).is_ok());
    let mut corrupt=doc.clone();corrupt["moduleRevisions"][0]["closure"]["payload"]["graph"]["nodes"][0]["id"]=json!("changed");assert!(prepare(&corrupt).is_err());
    let mut extra=doc.clone();extra["moduleRevisions"].as_array_mut().unwrap().push(json!(record.clone()));assert!(prepare(&extra).is_err());
    let edit=|d:&Json,c:MaterialModuleEdit|->Json{serde_json::from_str(&edit_material_module_document(&d.to_string(),c,None,&BTreeSet::new()).unwrap()).unwrap()};
    let changed=edit(&doc,MaterialModuleEdit::SetOverride{call_id:"first".into(),parameter_id:"mix".into(),value:json!(0.25)});
    assert!(prepare(&changed).is_ok());assert_eq!(changed["moduleCalls"][1],doc["moduleCalls"][1]);
    let duplicated=edit(&changed,MaterialModuleEdit::Duplicate{call_id:"first".into(),new_id:"third".into()});assert!(prepare(&duplicated).is_ok());assert_eq!(duplicated["moduleRevisions"],doc["moduleRevisions"]);
    let mut current=duplicated;for id in ["first","second","third"]{current=edit(&current,MaterialModuleEdit::Remove{call_id:id.into(),disconnect:true});assert!(prepare(&current).is_ok());}
    assert!(current.get("moduleCalls").is_none()&&current.get("moduleRevisions").is_none());
    let call=MaterialModuleCall{id:"newCall".into(),name:"New".into(),entry_id:entry(),revision:key,overrides:BTreeMap::new()};
    assert!(edit_material_module_document(&current.to_string(),MaterialModuleEdit::Insert{call:call.clone(),edges:vec![]},None,&BTreeSet::new()).is_err());
    let inserted=edit_material_module_document(&current.to_string(),MaterialModuleEdit::Insert{call,edges:vec![]},Some(record),&BTreeSet::new()).unwrap();assert!(prepare(&serde_json::from_str(&inserted).unwrap()).is_ok());
}
#[test]
fn pcs_material_module_selection_saves_closed_controls_and_boundary_ports(){
    let p=payload();let graph=p["graph"].to_string();let selected=vec!["base".into(),"top".into(),"blend".into(),"add".into()];
    // The closed slice must include the live Uniform producer. Missing it is a real open cut.
    assert!(material_module_from_selection(&graph,&selected[..3]).is_err());
    let closure=material_module_from_selection(&graph,&selected).unwrap();let key=library::digest(&serde_json::to_vec(&closure).unwrap());let r=ResolvedMaterialModuleRevision::from_closure(&key,&closure).unwrap();
    assert!(r.interface().inputs.is_empty());assert!(r.interface().outputs.iter().any(|o|o.socket==Socket::Bundle));
    assert_eq!(r.interface().parameters.len(),1);
    let partial=material_module_from_selection(&graph,&["blend".into()]).unwrap();let key=library::digest(&serde_json::to_vec(&partial).unwrap());let r=ResolvedMaterialModuleRevision::from_closure(&key,&partial).unwrap();assert_eq!(r.interface().inputs.iter().filter(|p|p.required).count(),2);
}

#[test]
fn pcs_material_module_expand_selected_preserves_other_calls_and_authored_controls(){
    let (key,closure,_)=record(&payload());let mut doc=parent(&key);
    doc["moduleRevisions"]=json!([{"entryId":entry(),"revision":key,"closure":closure}]);
    let generators=BTreeSet::new();let users=BTreeSet::from(["user:first","user:second"]);
    let run=|d:&Json|prepare_material_candidate(&d.to_string(),&users,&BTreeSet::new(),&generators).unwrap();
    let before=run(&doc);
    let edit=|d:&Json,id:&str|->Json{serde_json::from_str(&edit_material_module_document(&d.to_string(),MaterialModuleEdit::Expand{call_id:id.into()},None,&generators).unwrap()).unwrap()};
    let next=edit(&doc,"second");assert_eq!(next["moduleCalls"],json!([doc["moduleCalls"][0].clone()]));assert_eq!(next["moduleRevisions"],doc["moduleRevisions"]);
    assert_eq!(next["nodes"].as_array().unwrap().len(),3);
    assert_eq!(next["controls"]["parameters"].as_array().unwrap().iter().find(|r|r["id"]==private_id("second","parameter","mix")).unwrap()["default"],json!(0.75));
    let after=run(&next);for a in &before.nodes{let b=after.nodes.iter().find(|b|b.id==a.id).unwrap();assert_eq!(a.operation,b.operation);assert_eq!(a.locals,b.locals);}
    let last=edit(&next,"first");assert!(last.get("moduleCalls").is_none());assert!(last.get("moduleRevisions").is_none());assert_eq!(run(&last).nodes.len(),6);
    assert!(edit_material_module_document(&doc.to_string(),MaterialModuleEdit::Expand{call_id:"missing".into()},None,&generators).is_err());
}
#[test]
fn pcs_material_module_repin_preserves_other_exact_instances_and_rejects_changed_interface(){
    let (key,closure,_)=record(&payload());let mut doc=parent(&key);
    doc["moduleRevisions"]=json!([{"entryId":entry(),"revision":key,"closure":closure}]);
    let mut revised=payload();revised["graph"]["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|p|p["id"]=="rough").unwrap()["default"]=json!(0.4);
    let (next_key,next_closure,_)=record(&revised);let next_record=SceneMaterialModuleRevision{entry_id:entry(),revision:next_key.clone(),closure:next_closure};
    let command=|revision:String|MaterialModuleEdit::Repin{call_id:"first".into(),entry_id:entry(),expected_revision:key.clone(),revision};
    let next:Json=serde_json::from_str(&edit_material_module_document(&doc.to_string(),command(next_key.clone()),Some(next_record),&BTreeSet::new()).unwrap()).unwrap();
    assert_eq!(next["moduleCalls"][0]["revision"],json!(next_key));assert_eq!(next["moduleCalls"][1],doc["moduleCalls"][1]);assert_eq!(next["edges"],doc["edges"]);assert_eq!(next["moduleRevisions"].as_array().unwrap().len(),2);
    assert!(prepare_material_candidate(&next.to_string(),&BTreeSet::from(["user:first","user:second"]),&BTreeSet::new(),&BTreeSet::new()).is_ok());
    let mut incompatible=payload();incompatible["graph"]["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|p|p["id"]=="mix").unwrap()["default"]=json!(0.75);
    let (bad_key,bad_closure,_)=record(&incompatible);let bad_record=SceneMaterialModuleRevision{entry_id:entry(),revision:bad_key.clone(),closure:bad_closure};
    assert!(edit_material_module_document(&doc.to_string(),command(bad_key),Some(bad_record),&BTreeSet::new()).is_err());
    assert!(edit_material_module_document(&doc.to_string(),command(next_key),None,&BTreeSet::new()).is_err());
}

#[test]
fn pcs_material_module_extract_rewires_both_boundaries_and_retains_authored_parity(){
    let raw=include_str!("../../../../resources/pcs_candidates/SHARED_MATERIAL_BLEND.json");
    let doc:Json=serde_json::from_str(raw).unwrap();
    let selection=vec!["blend".into()];let closure=material_module_from_selection(raw,&selection).unwrap();
    let key=library::digest(&serde_json::to_vec(&closure).unwrap());
    let record=SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure};
    let call=MaterialModuleCall{id:"extracted".into(),name:"Blend".into(),entry_id:entry(),revision:key,overrides:BTreeMap::new()};
    let command=MaterialModuleEdit::Extract{call:call.clone(),selection:selection.clone()};
    let empty=BTreeSet::new();let users=BTreeSet::from(["user:result"]);
    let next:Json=serde_json::from_str(&edit_material_module_document(raw,command.clone(),Some(record.clone()),&empty).unwrap()).unwrap();
    assert_eq!(next["nodes"],json!([doc["nodes"][0],doc["nodes"][1]]));
    assert_eq!(next["edges"].as_array().unwrap().iter().filter(|e|e["to"]["node"]=="module/extracted").count(),2);
    assert_eq!(next["edges"].as_array().unwrap().iter().filter(|e|e["from"]["node"]=="module/extracted").count(),1);
    assert_eq!(next["moduleCalls"],json!([call]));assert_eq!(next["moduleRevisions"],json!([record.clone()]));
    let run=|text:&str|super::super::tests::plan(&prepare_material_candidate(text,&users,&empty,&empty).unwrap());
    let before=run(raw);let after=run(&next.to_string());assert_constant_plan_parity(&before,&after);
    let expanded=edit_material_module_document(&next.to_string(),MaterialModuleEdit::Expand{call_id:"extracted".into()},None,&empty).unwrap();
    assert!(prepare_material_candidate(&expanded,&users,&empty,&empty).is_ok());
    let mut stale=doc.clone();stale["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|p|p["id"]=="mix").unwrap()["default"]=json!(0.75);
    assert!(edit_material_module_document(&stale.to_string(),command.clone(),Some(record),&empty).is_err());
    assert!(edit_material_module_document(raw,command,None,&empty).is_err());
}
#[test]
fn pcs_material_module_extract_preserves_shared_parameter_and_rejects_public_scene_declaration(){
    let mut doc:Json=serde_json::from_str(include_str!("../../../../resources/pcs_candidates/SHARED_MATERIAL_BLEND.json")).unwrap();
    let selection=vec!["base".into(),"add".into()];let empty=BTreeSet::new();let users=BTreeSet::from(["user:result"]);
    let save=material_module_from_selection(&doc.to_string(),&selection).unwrap();
    let closure=material_module_from_extract_selection(&doc.to_string(),&selection).unwrap();
    assert_ne!(save.payload,closure.payload);
    assert_eq!(closure.payload["graph"]["controls"]["parameters"][0]["visibility"],json!("public"));
    let key=library::digest(&serde_json::to_vec(&closure).unwrap());
    let record=SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure};
    let call=MaterialModuleCall{id:"cut".into(),name:"Cut".into(),entry_id:entry(),revision:key,overrides:BTreeMap::new()};
    let command=MaterialModuleEdit::Extract{call,selection:selection.clone()};
    let mut next:Json=serde_json::from_str(&edit_material_module_document(&doc.to_string(),command.clone(),Some(record.clone()),&empty).unwrap()).unwrap();
    assert_eq!(next["controls"]["parameters"],doc["controls"]["parameters"]);
    assert!(next["controls"]["slots"].as_array().unwrap().contains(&json!({"target":{"nodeId":"cut","portId":"parameter:rough"},"control":{"local":{"kind":"default"},"source":{"kind":"param","paramId":"rough"}}})));
    let run=|d:&Json|prepare_material_candidate(&d.to_string(),&users,&empty,&empty).unwrap();
    let compare=|a:&Json,b:&Json|{
        let before=run(a);let after=run(b);
        for (old,new) in [("base",private_id("cut","node","base")),("top","top".into()),("blend","blend".into())]{
            let a=before.nodes.iter().find(|n|n.id==old).unwrap();let b=after.nodes.iter().find(|n|n.id==new).unwrap();assert_eq!(a.operation,b.operation);assert_eq!(a.locals,b.locals);
        }
        let before=super::super::tests::plan(&before);let after=super::super::tests::plan(&after);
        assert_constant_plan_parity(&before,&after);
    };
    compare(&doc,&next);
    for d in [&mut doc,&mut next]{d["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|p|p["id"]=="rough").unwrap()["default"]=json!(0.5);}
    compare(&doc,&next);
    let expanded:Json=serde_json::from_str(&edit_material_module_document(&next.to_string(),MaterialModuleEdit::Expand{call_id:"cut".into()},None,&empty).unwrap()).unwrap();
    assert!(expanded.get("moduleCalls").is_none());compare(&doc,&expanded);
    // The exact revision is re-derived before replacement; a different shared
    // declaration is never silently captured from a stale publication.
    assert!(edit_material_module_document(&doc.to_string(),command,Some(record),&empty).is_err());
    doc["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|p|p["id"]=="mix").unwrap()["visibility"]=json!("public");
    assert!(material_module_from_extract_selection(&doc.to_string(),&["blend".into()]).is_err());
}

#[test]
fn pcs_material_module_public_control_resolves_in_same_dag_and_retains_local(){
    let (key,closure,_)=record(&payload());let mut doc=parent(&key);
    doc["moduleRevisions"]=json!([{"entryId":entry(),"revision":key,"closure":closure}]);
    doc["controls"]["parameters"]=json!([{"id":"shared","type":"U.float","quantity":"coverage","visibility":"internal","unit":"ratio","default":0.625}]);
    let users=BTreeSet::from(["user:first","user:second"]);let empty=BTreeSet::new();
    let edit=|d:&Json,command:Json|{
        use sha2::{Sha256,Digest};let raw=d.to_string();let expected=format!("{:x}",Sha256::digest(raw.as_bytes()));
        super::super::prepare_material_edit_candidate(&raw,&json!({"expectedDocumentSha256":expected,"command":command}).to_string(),&users,&empty,&empty,None,&BTreeMap::new(),&[])
    };
    let changed=edit(&doc,json!({"kind":"replaceSource","nodeId":"first","portId":"parameter:mix","source":{"kind":"param","paramId":"shared"}})).unwrap();
    let first=private_id("first","node","blend");let second=private_id("second","node","blend");
    let mask=|p:&MaterialCandidatePlan,id:&str|p.graph.nodes.iter().find(|n|n.id==id).unwrap().local_operator("mask");
    assert_eq!(mask(&changed.after,&first),Some(Operator::MaskValue{value:0.625}));
    assert_eq!(mask(&changed.after,&second),Some(Operator::MaskValue{value:0.75}));
    assert_eq!(changed.after.resolved_values.get(&pcs::Endpoint::new("first","parameter:mix")),Some(&json!(0.625)));
    assert!(changed.after.resolved_values.keys().all(|e|!e.node_id.starts_with("m_")));
    let linked:Json=serde_json::from_str(&changed.document_json).unwrap();assert_eq!(linked["moduleCalls"][0]["overrides"]["mix"],json!(0.125));
    assert!(edit(&linked,json!({"kind":"replaceSource","nodeId":"first","portId":"parameter:rough","source":{"kind":"param","paramId":"shared"}})).is_err());
    assert!(edit(&linked,json!({"kind":"replaceSource","nodeId":"first","portId":"parameter:mix","source":{"kind":"input","nodeId":"first","portId":"parameter:mix"}})).is_err());
    let frozen=edit(&linked,json!({"kind":"makeLocalCurrent","nodeId":"first","portId":"parameter:mix"})).unwrap();
    assert_eq!(mask(&frozen.after,&first),Some(Operator::MaskValue{value:0.625}));
    let frozen_doc:Json=serde_json::from_str(&frozen.document_json).unwrap();
    assert_eq!(frozen_doc["moduleCalls"][0]["overrides"]["mix"].as_f64(),Some(0.625));
    assert_eq!(frozen_doc["moduleCalls"][1],linked["moduleCalls"][1]);
    let moved=edit(&frozen_doc,json!({"kind":"setParameterDefault","paramId":"shared","value":0.875})).unwrap();
    assert_eq!(mask(&moved.after,&first),Some(Operator::MaskValue{value:0.625}));
    assert_eq!(mask(&moved.after,&second),Some(Operator::MaskValue{value:0.75}));
    let local=edit(&linked,json!({"kind":"setLocal","nodeId":"first","portId":"parameter:mix","local":{"kind":"literal","value":0.375}})).unwrap();
    assert_eq!(mask(&local.after,&first),Some(Operator::MaskValue{value:0.625}));
    let local:Json=serde_json::from_str(&local.document_json).unwrap();
    let expanded:Json=serde_json::from_str(&edit_material_module_document(&local.to_string(),MaterialModuleEdit::Expand{call_id:"first".into()},None,&empty).unwrap()).unwrap();
    let proxy=private_id("first","parameter","mix");
    assert!(expanded["controls"]["nodes"].as_array().unwrap().contains(&json!({"id":proxy,"op":MATERIAL_ALIAS_OP,"descriptor":{"type":"U.float","quantity":"coverage","unit":"ratio","default":0.25},"inputs":{"value":{"control":{"local":{"kind":"literal","value":0.375},"source":{"kind":"param","paramId":"shared"}}}}})));
    let changed_expanded=edit(&expanded,json!({"kind":"setParameterDefault","paramId":"shared","value":0.875})).unwrap();
    assert_eq!(mask(&changed_expanded.after,&first),Some(Operator::MaskValue{value:0.875}));
    let changed_expanded:Json=serde_json::from_str(&changed_expanded.document_json).unwrap();
    let disconnected_expanded=edit(&changed_expanded,json!({"kind":"disconnect","nodeId":proxy,"portId":"value"})).unwrap();
    assert_eq!(mask(&disconnected_expanded.after,&first),Some(Operator::MaskValue{value:0.375}));
    let disconnected_doc:Json=serde_json::from_str(&disconnected_expanded.document_json).unwrap();
    let reset=edit(&disconnected_doc,json!({"kind":"setLocal","nodeId":proxy,"portId":"value","local":{"kind":"default"}})).unwrap();
    assert_eq!(mask(&reset.after,&first),Some(Operator::MaskValue{value:0.25}));
    let clone=edit_material_module_document(&local.to_string(),MaterialModuleEdit::Duplicate{call_id:"first".into(),new_id:"third".into()},None,&empty).unwrap();
    let g=prepare_material_candidate(&clone,&users,&empty,&empty).unwrap();assert_eq!(g.nodes.iter().find(|n|n.id==private_id("third","node","blend")).unwrap().local_operator("mask"),Some(Operator::MaskValue{value:0.625}));
    let disconnected=edit(&local,json!({"kind":"disconnect","nodeId":"first","portId":"parameter:mix"})).unwrap();
    assert_eq!(mask(&disconnected.after,&first),Some(Operator::MaskValue{value:0.375}));
    let expanded=edit_material_module_document(&disconnected.document_json,MaterialModuleEdit::Expand{call_id:"first".into()},None,&empty).unwrap();
    assert!(prepare_material_candidate(&expanded,&users,&empty,&empty).is_ok());
}

#[test]
fn pcs_material_module_expand_rewrites_external_input_refs_and_preserves_bounds(){
    for bounded in [false,true]{
        let mut p=payload();if bounded{let row=p["graph"]["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|r|r["id"]=="mix").unwrap();row["min"]=json!(0.1);row["max"]=json!(0.9);}
        let (key,closure,_)=record(&p);let mut doc=parent(&key);
        doc["moduleRevisions"]=json!([{"entryId":entry(),"revision":key,"closure":closure}]);
        doc["controls"]["parameters"]=json!([{"id":"shared","type":"U.float","quantity":"coverage","visibility":"internal","unit":"ratio","default":0.625}]);
        doc["controls"]["slots"]=json!([{"target":{"nodeId":"first","portId":"parameter:mix"},"control":{"local":{"kind":"literal","value":0.125},"source":{"kind":"param","paramId":"shared"}}}]);
        doc["controls"]["nodes"]=json!([{"id":"consumer","op":"control.mask@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.5},"source":{"kind":"input","nodeId":"first","portId":"parameter:mix"}}}}}]);
        let users=BTreeSet::from(["user:first","user:second"]);let empty=BTreeSet::new();
        let before=prepare_candidate(&doc.to_string(),&users,&empty,&empty,None,&BTreeMap::new(),&[]).unwrap();
        let result=edit_material_module_document(&doc.to_string(),MaterialModuleEdit::Expand{call_id:"first".into()},None,&empty);
        let next:Json=serde_json::from_str(&result.unwrap()).unwrap();
        assert_eq!(next["controls"]["nodes"][0]["inputs"]["value"]["control"]["source"],json!({"kind":"edge","nodeId":private_id("first","parameter","mix"),"portId":"out"}));
        let after=prepare_candidate(&next.to_string(),&users,&empty,&empty,None,&BTreeMap::new(),&[]).unwrap();
        let endpoint=pcs::Endpoint::new("consumer","value");assert_eq!(before.resolved_values.get(&endpoint),Some(&json!(0.625)));assert_eq!(before.resolved_values.get(&endpoint),after.resolved_values.get(&endpoint));
        for node in &before.graph.nodes{let next=after.graph.nodes.iter().find(|n|n.id==node.id).unwrap();assert_eq!(node.operation,next.operation);assert_eq!(node.locals,next.locals);}
        if bounded {
            let proxy=next["controls"]["nodes"].as_array().unwrap().iter().find(|r|r["id"]==private_id("first","parameter","mix")).unwrap();
            assert_eq!(proxy["op"],MATERIAL_ALIAS_OP);assert_eq!(proxy["descriptor"]["min"],json!(0.1));assert_eq!(proxy["descriptor"]["max"],json!(0.9));
            let mut changed=next.clone();changed["controls"]["parameters"][0]["default"]=json!(0.95);
            assert!(prepare_candidate(&changed.to_string(),&users,&empty,&empty,None,&BTreeMap::new(),&[]).is_err());
            let mut changed=next.clone();changed["controls"]["parameters"][0]["default"]=json!(0.8);
            let plan=prepare_candidate(&changed.to_string(),&users,&empty,&empty,None,&BTreeMap::new(),&[]).unwrap();assert_eq!(plan.resolved_values.get(&endpoint),Some(&json!(0.8)));
        }
    }
}

#[test]
fn pcs_material_module_nested_exact_forwarding_and_lifecycle(){
    let mut leaf=payload();leaf["graph"]["edges"].as_array_mut().unwrap().retain(|e|e["to"]["port"]!="base");
    leaf["inputs"]=json!([{"id":"base","endpoint":{"node":"operator/blend","port":"base"}}]);
    let (key,closure,_)=record(&leaf);
    let leaf_record=SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure};
    let mut inner=parent(&key);inner["moduleCalls"].as_array_mut().unwrap().truncate(1);inner["moduleCalls"][0]["overrides"]=json!({"mix":0.125});
    inner["moduleRevisions"]=json!([leaf_record.clone()]);inner["edges"]=json!([]);
    let nested=json!({"schema":MATERIAL_MODULE_CONTRACT,"graph":inner,"inputs":[{"id":"base","endpoint":{"node":"module/first","port":"base"}}],"outputs":[{"id":"bundle","endpoint":{"node":"module/first","port":"bundle"}}]});
    let (outer_key,outer_closure,outer)=record(&nested);assert!(outer.interface().inputs[0].required);assert_eq!(outer.interface().outputs[0].socket,Socket::Bundle);
    let mut broken=nested.clone();broken["graph"]["moduleRevisions"][0]["closure"]["payload"]["graph"]["nodes"][0]["id"]=json!("changed");assert!(material_module_closure(&broken.to_string()).is_err());
    let mut broken=nested.clone();broken["outputs"][0]["endpoint"]["node"]=json!(format!("operator/{}",private_id("first","node","blend")));assert!(material_module_closure(&broken.to_string()).is_err());
    let outer_record=SceneMaterialModuleRevision{entry_id:format!("le_{}","b".repeat(64)),revision:outer_key.clone(),closure:outer_closure};
    let mut doc=parent(&outer_key);doc["moduleCalls"].as_array_mut().unwrap().truncate(1);doc["moduleCalls"][0]["entryId"]=json!(outer_record.entry_id);doc["moduleCalls"][0]["overrides"]=json!({});doc["moduleRevisions"]=json!([outer_record]);doc["edges"].as_array_mut().unwrap().truncate(1);
    let users=BTreeSet::from(["user:first"]);let systems=BTreeSet::from(["builtin:steel"]);let gens=BTreeSet::new();
    let run=|d:&Json|prepare_material_candidate(&d.to_string(),&users,&systems,&gens);
    assert!(run(&doc).is_err());doc["edges"].as_array_mut().unwrap().push(json!({"from":{"node":"material/builtin:steel","port":"bundle"},"to":{"node":"module/first","port":"base"}}));
    let g=run(&doc).unwrap();let blend=private_id("first","node",&private_id("first","node","blend"));assert_eq!(g.nodes.iter().find(|n|n.id==blend).unwrap().local_operator("mask"),Some(Operator::MaskValue{value:0.125}));
    let saved=material_module_from_selection(&doc.to_string(),&["first".into()]).unwrap();assert_eq!(saved.payload["graph"]["moduleCalls"],doc["moduleCalls"]);assert_eq!(saved.payload["graph"]["moduleRevisions"],doc["moduleRevisions"]);
    let extracted_closure=material_module_from_extract_selection(&doc.to_string(),&["first".into()]).unwrap();let revision=library::digest(&serde_json::to_vec(&extracted_closure).unwrap());let entry_id=format!("le_{}","c".repeat(64));
    let record=SceneMaterialModuleRevision{entry_id:entry_id.clone(),revision:revision.clone(),closure:extracted_closure};let call=MaterialModuleCall{id:"grouped".into(),name:"Grouped".into(),entry_id,revision,overrides:BTreeMap::new()};
    let extracted:Json=serde_json::from_str(&edit_material_module_document(&doc.to_string(),MaterialModuleEdit::Extract{call,selection:vec!["first".into()]},Some(record),&gens).unwrap()).unwrap();
    assert_eq!(extracted["moduleCalls"].as_array().unwrap().len(),1);assert_eq!(extracted["moduleRevisions"].as_array().unwrap().len(),1);assert!(run(&extracted).is_ok());
    let expanded:Json=serde_json::from_str(&edit_material_module_document(&extracted.to_string(),MaterialModuleEdit::Expand{call_id:"grouped".into()},None,&gens).unwrap()).unwrap();assert!(expanded.get("moduleCalls").is_none());assert!(run(&expanded).is_ok());
}

#[test]
fn pcs_material_module_nested_control_alias_is_live_and_bounded_variant_preserved(){
    let (key,closure,_)=record(&payload());let pin=SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure};
    let mut inner=parent(&key);inner["moduleCalls"].as_array_mut().unwrap().truncate(1);inner["edges"]=json!([]);inner["moduleRevisions"]=json!([pin]);
    inner["controls"]["parameters"]=json!([{"id":"shared","type":"U.float","quantity":"coverage","unit":"ratio","visibility":"public","default":0.6}]);
    inner["controls"]["slots"]=json!([{"target":{"nodeId":"first","portId":"parameter:mix"},"control":{"local":{"kind":"literal","value":0.125},"source":{"kind":"param","paramId":"shared"}}}]);
    let nested=json!({"schema":MATERIAL_MODULE_CONTRACT,"graph":inner,"inputs":[],"outputs":[{"id":"bundle","endpoint":{"node":"module/first","port":"bundle"}}]});
    let (outer_key,_,revision)=record(&nested);let mut doc=parent(&outer_key);doc["moduleCalls"][0]["overrides"]=json!({"shared":0.2});doc["moduleCalls"][1]["overrides"]=json!({"shared":0.8});
    let g=prepared(&doc,&outer_key,&revision).unwrap();for (call,value) in [("first",0.2),("second",0.8)]{let id=private_id(call,"node",&private_id("first","node","blend"));assert_eq!(g.nodes.iter().find(|n|n.id==id).unwrap().local_operator("mask"),Some(Operator::MaskValue{value}));}
    let mut bounded=payload();let param=bounded["graph"]["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|p|p["id"]=="mix").unwrap();param["min"]=json!(0.1);param["max"]=json!(0.9);
    let (key,closure,_)=record(&bounded);let mut bounded_nested=nested.clone();bounded_nested["graph"]["moduleCalls"][0]["revision"]=json!(key);bounded_nested["graph"]["moduleRevisions"]=json!([SceneMaterialModuleRevision{entry_id:entry(),revision:key,closure}]);
    let (outer_key,_,revision)=record(&bounded_nested);let mut doc=parent(&outer_key);doc["moduleCalls"][0]["overrides"]=json!({"shared":0.8});doc["moduleCalls"][1]["overrides"]=json!({"shared":0.2});
    assert!(prepared(&doc,&outer_key,&revision).is_ok());doc["moduleCalls"][0]["overrides"]=json!({"shared":0.95});assert!(prepared(&doc,&outer_key,&revision).is_err());
}

#[test]
fn pcs_material_clipboard_closed_graph_retains_live_relationships_and_originals(){
    let source:Json=serde_json::from_str(include_str!("../../../../resources/pcs_candidates/SHARED_MATERIAL_BLEND.json")).unwrap();
    let target=source.clone();let raw=target.to_string();let empty=BTreeSet::new();let users=BTreeSet::from(["user:result"]);
    let edit=|d:&Json,command:Json|{
        use sha2::{Sha256,Digest};let raw=d.to_string();let expected=format!("{:x}",Sha256::digest(raw.as_bytes()));
        super::super::prepare_material_edit_candidate(&raw,&json!({"expectedDocumentSha256":expected,"command":command}).to_string(),&users,&empty,&empty,None,&BTreeMap::new(),&[])
    };
    let command=json!({"kind":"pasteSelection","sourceDocument":source,"nodeIds":{"base":"baseB","top":"topB","blend":"blendB","add":"addB"},"parameterIds":{"rough":"roughB","mix":"mixB","tint":"tintB"}});
    let result=edit(&target,command.clone()).unwrap();let next:Json=serde_json::from_str(&result.document_json).unwrap();
    assert_eq!(target.to_string(),raw);assert_eq!(next["nodes"].as_array().unwrap().len(),6);assert_eq!(next["edges"].as_array().unwrap().len(),5);
    assert_eq!(next["controls"]["parameters"].as_array().unwrap().len(),6);
    assert_constant_plan_parity(&super::super::tests::plan(&result.before.graph),&super::super::tests::plan(&result.after.graph));
    for (old,new) in [("base","baseB"),("top","topB"),("blend","blendB")]{let a=result.before.graph.nodes.iter().find(|r|r.id==old).unwrap();let b=result.after.graph.nodes.iter().find(|r|r.id==new).unwrap();assert_eq!(a.operation,b.operation);assert_eq!(a.locals,b.locals);}
    let changed=edit(&next,json!({"kind":"setParameterDefault","paramId":"roughB","value":0.5})).unwrap();
    for (id,value) in [("base",0.5),("top",0.5),("baseB",0.75),("topB",0.75)]{assert_eq!(changed.after.graph.nodes.iter().find(|r|r.id==id).unwrap().local_operator("roughness"),Some(Operator::Float{value}));}
    let mut bad=command.clone();bad["nodeIds"].as_object_mut().unwrap().remove("add");assert!(edit(&target,bad).is_err());
    let mut bad=command.clone();bad["nodeIds"].as_object_mut().unwrap().remove("top");assert!(edit(&target,bad).is_err());
    let mut bad=command.clone();bad["parameterIds"]["rough"]=json!("rough");assert!(edit(&target,bad).is_err());
    let mut bad=command;bad["parameterIds"].as_object_mut().unwrap().remove("mix");assert!(edit(&target,bad).is_err());
    assert_eq!(target.to_string(),raw);
}

#[test]
fn pcs_material_clipboard_nested_exact_pin_is_copied_once_and_tamper_rejected(){
    let (key,closure,_)=record(&payload());
    let leaf_record=SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure};
    let mut nested=parent(&key);nested["moduleCalls"].as_array_mut().unwrap().truncate(1);nested["edges"]=json!([]);nested["moduleRevisions"]=json!([leaf_record]);
    let outer=json!({"schema":MATERIAL_MODULE_CONTRACT,"graph":nested,"inputs":[],"outputs":[{"id":"bundle","endpoint":{"node":"module/first","port":"bundle"}}]});
    let (key,closure,_)=record(&outer);let outer_record=SceneMaterialModuleRevision{entry_id:format!("le_{}","b".repeat(64)),revision:key.clone(),closure};
    let mut source=parent(&key);source["moduleCalls"].as_array_mut().unwrap().truncate(1);source["moduleCalls"][0]["entryId"]=json!(outer_record.entry_id);source["moduleCalls"][0]["overrides"]=json!({});source["moduleRevisions"]=json!([outer_record]);source["edges"].as_array_mut().unwrap().truncate(1);
    let mut target=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[],"edges":[],"controls":{"nodes":[],"slots":[],"parameters":[]}});let empty=BTreeSet::new();
    let map=|new:&str|BTreeMap::from([("first".into(),new.into())]);
    paste_selection(&mut target,&source,&map("copyA"),&BTreeMap::new(),&empty).unwrap();
    paste_selection(&mut target,&source,&map("copyB"),&BTreeMap::new(),&empty).unwrap();
    assert_eq!(target["moduleRevisions"],source["moduleRevisions"]);assert_eq!(target["moduleCalls"].as_array().unwrap().len(),2);assert_eq!(target["edges"],json!([]));
    let g=prepare_material_candidate(&target.to_string(),&empty,&empty,&empty).unwrap();
    for call in ["copyA","copyB"]{let id=private_id(call,"node",&private_id("first","node","blend"));assert_eq!(g.nodes.iter().find(|n|n.id==id).unwrap().local_operator("mask"),Some(Operator::MaskValue{value:0.125}));}
    let old=target.clone();let mut bad=source.clone();bad["moduleRevisions"][0]["closure"]["payload"]["graph"]["moduleCalls"][0]["name"]=json!("Changed");
    assert!(paste_selection(&mut target,&bad,&map("copyC"),&BTreeMap::new(),&empty).is_err());assert_eq!(target,old);
}

#[test]
fn pcs_material_module_expand_keeps_observed_local_only_input(){
    let (key,closure,_)=record(&payload());let mut doc=parent(&key);
    doc["moduleRevisions"]=json!([SceneMaterialModuleRevision{entry_id:entry(),revision:key,closure}]);
    doc["controls"]["slots"]=json!([{"target":{"nodeId":"first","portId":"parameter:mix"},"control":{"local":{"kind":"literal","value":0.125}}}]);
    doc["controls"]["nodes"]=json!([{"id":"reader","op":"control.mask@1","inputs":{"value":{"control":{"local":{"kind":"default"},"source":{"kind":"input","nodeId":"first","portId":"parameter:mix"}}}}}]);
    let users=BTreeSet::from(["user:first","user:second"]);let empty=BTreeSet::new();
    let before=prepare_candidate(&doc.to_string(),&users,&empty,&empty,None,&BTreeMap::new(),&[]).unwrap();
    let next=edit_material_module_document(&doc.to_string(),MaterialModuleEdit::Expand{call_id:"first".into()},None,&empty).unwrap();
    let after=prepare_candidate(&next,&users,&empty,&empty,None,&BTreeMap::new(),&[]).unwrap();
    let ep=pcs::Endpoint::new("reader","out");assert_eq!(before.resolved_values.get(&ep),Some(&json!(0.125)));assert_eq!(before.resolved_values.get(&ep),after.resolved_values.get(&ep));
    let next:Json=serde_json::from_str(&next).unwrap();assert_eq!(next["controls"]["nodes"][0]["inputs"]["value"]["control"]["source"],json!({"kind":"edge","nodeId":private_id("first","parameter","mix"),"portId":"out"}));
}

#[test]
fn pcs_material_descriptor_alias_validates_vector_bounds_local_and_cycles(){
    let empty=BTreeSet::new();let mut doc=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[],"edges":[],"controls":{"parameters":[],"slots":[],"nodes":[
        {"id":"alias","op":MATERIAL_ALIAS_OP,"descriptor":{"type":"U.vec2","quantity":"length","unit":"mm","default":[20,30],"min":[10,20],"max":[40,50]},"inputs":{"value":{"control":{"local":{"kind":"default"}}}}}
    ]}});
    let run=|d:&Json|prepare_candidate(&d.to_string(),&empty,&empty,&empty,None,&BTreeMap::new(),&[]);
    let out=pcs::Endpoint::new("alias","out");assert_eq!(run(&doc).unwrap().resolved_values.get(&out),Some(&json!([20.0,30.0])));
    let mut target=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[],"edges":[],"controls":{"parameters":[],"slots":[],"nodes":[]}});
    paste_selection(&mut target,&doc,&BTreeMap::from([("alias".into(),"fresh".into())]),&BTreeMap::new(),&empty).unwrap();
    assert_eq!(target["controls"]["nodes"][0]["descriptor"],doc["controls"]["nodes"][0]["descriptor"]);
    assert_eq!(run(&target).unwrap().resolved_values.get(&pcs::Endpoint::new("fresh","out")),Some(&json!([20.0,30.0])));
    use sha2::{Sha256,Digest};let raw=target.to_string();let expected=format!("{:x}",Sha256::digest(raw.as_bytes()));
    let receipt=super::super::prepare_material_edit_candidate(&raw,&json!({"expectedDocumentSha256":expected,"command":{"kind":"exposeParameter","nodeId":"fresh","portId":"value","paramId":"exposed"}}).to_string(),&empty,&empty,&empty,None,&BTreeMap::new(),&[]).unwrap();
    let exposed:Json=serde_json::from_str(&receipt.document_json).unwrap();assert_eq!(exposed["controls"]["parameters"][0]["min"],json!([10,20]));assert_eq!(exposed["controls"]["parameters"][0]["max"],json!([40,50]));

    doc["controls"]["nodes"][0]["inputs"]["value"]["control"]["local"]=json!({"kind":"literal","value":[20,51]});assert!(run(&doc).is_err());
    doc["controls"]["nodes"][0]["inputs"]["value"]["control"]=json!({"local":{"kind":"default"},"source":{"kind":"edge","nodeId":"alias","portId":"out"}});assert!(run(&doc).is_err());
    doc["controls"]["nodes"][0]["inputs"]["value"]["control"]=json!({"local":{"kind":"default"}});doc["controls"]["nodes"][0]["descriptor"]["extra"]=json!(true);assert!(run(&doc).is_err());
}

#[test]
fn pcs_material_module_extract_incoming_uniform_edges_and_expressions_stay_live(){
    let mut doc:Json=serde_json::from_str(include_str!("../../../../resources/pcs_candidates/SHARED_MATERIAL_BLEND.json")).unwrap();
    let selection=vec!["base".into(),"top".into()];let empty=BTreeSet::new();let users=BTreeSet::from(["user:result"]);
    // Entire expression belongs to the parent: both node and parameter refs.
    let expression=json!({"kind":"expr","language":"rw.quantity.ast/1","ast":{"op":"add","args":[{"input":"x"},{"input":"r"}]},"refs":{"x":{"kind":"edge","nodeId":"add","portId":"out"},"r":{"kind":"param","paramId":"rough"}}});
    doc["controls"]["slots"][2]["control"]["source"]=expression.clone();
    let original=doc.clone();
    assert!(material_module_from_selection(&doc.to_string(),&selection).is_err());
    let closure=material_module_from_extract_selection(&doc.to_string(),&selection).unwrap();
    let child=&closure.payload["graph"];
    let base_id=private_id("uniformCut","input","base\0roughness");let top_id=private_id("uniformCut","input","top\0roughness");
    let declared=|id:&str|child["controls"]["parameters"].as_array().unwrap().iter().find(|r|r["id"]==id).unwrap().clone();
    for id in [&base_id,&top_id]{let d=declared(id);assert_eq!(d["type"],"U.float");assert_eq!(d["quantity"],"scalar");assert_eq!(d["visibility"],"public");assert_eq!(d["default"].as_f64(),Some(0.5));assert_eq!(d["min"].as_f64(),Some(0.0));assert_eq!(d["max"].as_f64(),Some(1.0));}
    assert_eq!(child["controls"]["slots"][0]["control"]["source"],json!({"kind":"param","paramId":base_id}));
    let key=library::digest(&serde_json::to_vec(&closure).unwrap());let record=SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure};
    let command=MaterialModuleEdit::Extract{call:MaterialModuleCall{id:"cut".into(),name:"Incoming".into(),entry_id:entry(),revision:key,overrides:BTreeMap::new()},selection};
    let mut next:Json=serde_json::from_str(&edit_material_module_document(&doc.to_string(),command.clone(),Some(record.clone()),&empty).unwrap()).unwrap();
    assert_eq!(doc,original);assert_eq!(next["controls"]["nodes"],doc["controls"]["nodes"]);
    let slots=next["controls"]["slots"].as_array().unwrap();
    assert!(slots.contains(&json!({"target":{"nodeId":"cut","portId":format!("parameter:{top_id}")},"control":{"local":{"kind":"default"},"source":expression}})));
    let run=|d:&Json|super::super::tests::plan(&prepare_material_candidate(&d.to_string(),&users,&empty,&empty).unwrap());
    assert_constant_plan_parity(&run(&doc),&run(&next));
    // Changes in the unselected producer must affect the extracted material.
    for d in [&mut doc,&mut next]{d["controls"]["parameters"].as_array_mut().unwrap().iter_mut().find(|p|p["id"]=="rough").unwrap()["default"]=json!(0.125);}
    assert_constant_plan_parity(&run(&doc),&run(&next));
    let expanded:Json=serde_json::from_str(&edit_material_module_document(&next.to_string(),MaterialModuleEdit::Expand{call_id:"cut".into()},None,&empty).unwrap()).unwrap();
    assert_constant_plan_parity(&run(&doc),&run(&expanded));
    // Stale selection changes the exact public declaration; no reuse of old pin.
    doc["controls"]["slots"][1]["control"]["local"]["value"]=json!(0.6);
    assert!(edit_material_module_document(&doc.to_string(),command,Some(record),&empty).is_err());
}

#[test]
fn pcs_material_module_extract_outgoing_uniform_cuts_and_nested_roundtrip(){
    let mut doc:Json=serde_json::from_str(include_str!("../../../../resources/pcs_candidates/SHARED_MATERIAL_BLEND.json")).unwrap();
    let empty=BTreeSet::new();let users=BTreeSet::from(["user:result"]);
    doc["controls"]["slots"][2]["control"]["source"]=json!({"kind":"edge","nodeId":"add","portId":"out"});
    let run=|d:&Json|super::super::tests::plan(&prepare_material_candidate(&d.to_string(),&users,&empty,&empty).unwrap());
    let extract=|d:&Json,selection:Vec<String>,id:&str|{
        let closure=material_module_from_extract_selection(&d.to_string(),&selection).unwrap();
        assert_eq!(closure.payload["uniformOutputs"].as_array().unwrap().len(),1);
        let key=library::digest(&serde_json::to_vec(&closure).unwrap());let record=SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure};
        let command=MaterialModuleEdit::Extract{call:MaterialModuleCall{id:id.into(),name:"Outgoing".into(),entry_id:entry(),revision:key,overrides:BTreeMap::new()},selection};
        serde_json::from_str::<Json>(&edit_material_module_document(&d.to_string(),command,Some(record),&empty).unwrap()).unwrap()
    };
    for selection in [vec!["add".into()],vec!["base".into(),"add".into()]]{
        let next=extract(&doc,selection,"cut");
        assert_constant_plan_parity(&run(&doc),&run(&next));
        let nested=extract(&next,vec!["cut".into()],"outer");
        assert_constant_plan_parity(&run(&doc),&run(&nested));
        let expanded:Json=serde_json::from_str(&edit_material_module_document(&nested.to_string(),MaterialModuleEdit::Expand{call_id:"outer".into()},None,&empty).unwrap()).unwrap();
        assert_constant_plan_parity(&run(&doc),&run(&expanded));
        let mut bad=nested.clone();bad["controls"]["slots"].as_array_mut().unwrap().iter_mut().find(|s|s["target"]["nodeId"]=="top"&&s["target"]["portId"]=="roughness").unwrap()["control"]["source"]["portId"]=json!("unknown");
        assert!(prepare_material_candidate(&bad.to_string(),&users,&empty,&empty).is_err());
    }
}

#[test]
fn pcs_material_module_extract_uniform_inputs_and_component_sources(){
    let mut doc:Json=serde_json::from_str(include_str!("../../../../resources/pcs_candidates/SHARED_MATERIAL_BLEND.json")).unwrap();
    let empty=BTreeSet::new();let users=BTreeSet::from(["user:result"]);
    // Cut enters an ordinary Uniform node, not only a Material local socket.
    doc["controls"]["nodes"].as_array_mut().unwrap().extend([
        json!({"id":"driver","op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.4},"source":{"kind":"input","nodeId":"add","portId":"a"}}}}}),
        json!({"id":"rgb","op":"control.color@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":[0.8,0.2,0.3]}}}}})
    ]);
    doc["controls"]["slots"][1]["control"]["source"]=json!({"kind":"edge","nodeId":"driver","portId":"out"});
    doc["controls"]["slots"].as_array_mut().unwrap().push(json!({"target":{"nodeId":"base","portId":"baseColor"},"control":{"local":{"kind":"literal","value":[0,0,1]},"source":{"kind":"components","items":{"r":{"kind":"edge","nodeId":"rgb","portId":"out","component":"r"}}}}}));
    let selection=vec!["base".into(),"driver".into()];let closure=material_module_from_extract_selection(&doc.to_string(),&selection).unwrap();
    let key=library::digest(&serde_json::to_vec(&closure).unwrap());let record=SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure};
    let command=MaterialModuleEdit::Extract{call:MaterialModuleCall{id:"cut".into(),name:"Components".into(),entry_id:entry(),revision:key,overrides:BTreeMap::new()},selection};
    let mut next:Json=serde_json::from_str(&edit_material_module_document(&doc.to_string(),command,Some(record),&empty).unwrap()).unwrap();
    let run=|d:&Json|super::super::tests::plan(&prepare_material_candidate(&d.to_string(),&users,&empty,&empty).unwrap());
    assert_constant_plan_parity(&run(&doc),&run(&next));
    for d in [&mut doc,&mut next]{d["controls"]["nodes"].as_array_mut().unwrap().iter_mut().find(|r|r["id"]=="rgb").unwrap()["inputs"]["value"]["control"]["local"]["value"]=json!([0.3,0.4,0.5]);}
    assert_constant_plan_parity(&run(&doc),&run(&next));
    let expanded:Json=serde_json::from_str(&edit_material_module_document(&next.to_string(),MaterialModuleEdit::Expand{call_id:"cut".into()},None,&empty).unwrap()).unwrap();
    assert_constant_plan_parity(&run(&doc),&run(&expanded));
}

#[test]
fn pcs_material_module_extract_nested_call_with_incoming_uniform_source(){
    let (key,closure,_)=record(&payload());let mut doc=parent(&key);
    doc["moduleRevisions"]=json!([{"entryId":entry(),"revision":key,"closure":closure}]);
    doc["controls"]["nodes"]=json!([{"id":"external","op":"control.mask@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.65}}}}}]);
    doc["controls"]["slots"]=json!([{"target":{"nodeId":"first","portId":"parameter:mix"},"control":{"local":{"kind":"literal","value":0.125},"source":{"kind":"edge","nodeId":"external","portId":"out"}}}]);
    let empty=BTreeSet::new();let users=BTreeSet::from(["user:first","user:second"]);
    let selection=vec!["first".into()];let closure=material_module_from_extract_selection(&doc.to_string(),&selection).unwrap();
    let revision=library::digest(&serde_json::to_vec(&closure).unwrap());let entry_id=format!("le_{}","c".repeat(64));
    let record=SceneMaterialModuleRevision{entry_id:entry_id.clone(),revision:revision.clone(),closure};
    let command=MaterialModuleEdit::Extract{call:MaterialModuleCall{id:"cut".into(),name:"Nested".into(),entry_id,revision,overrides:BTreeMap::new()},selection};
    let next:Json=serde_json::from_str(&edit_material_module_document(&doc.to_string(),command,Some(record),&empty).unwrap()).unwrap();
    assert_eq!(next["moduleCalls"][0],doc["moduleCalls"][1]);
    let before=prepare_material_candidate(&doc.to_string(),&users,&empty,&empty).unwrap();let after=prepare_material_candidate(&next.to_string(),&users,&empty,&empty).unwrap();
    let blend=|g:&UnifiedGraph,id:&str|g.nodes.iter().find(|n|n.id==id).unwrap().local_operator("mask").unwrap();
    let inner=private_id("first","node","blend");let nested=private_id("cut","node",&inner);
    assert_eq!(blend(&before,&inner),blend(&after,&nested));
    let second=private_id("second","node","blend");assert_eq!(blend(&before,&second),blend(&after,&second));
}

fn embedded_system_payload()->Json{
    let mut p=payload();let graph=&mut p["graph"];
    graph["controls"]["slots"].as_array_mut().unwrap().retain(|s|s["target"]["nodeId"]!="blend");
    graph["controls"]["parameters"].as_array_mut().unwrap().retain(|s|s["id"]!="mix");
    let id=format!("gi_{}","a".repeat(32));
    let raw=rw_texture_engine::authoring_builtin_recipe_source("lesson_e01").unwrap();
    graph["generatorSources"]=json!({"schema":"rw.scene.generatorSources/1","instances":[{"id":id,"name":"Stripe","definition":{"kind":"system","id":"lesson_e01","revision":library::digest(raw.as_bytes())},"overrides":{},"seed":0,"tileSizeMm":[100,80],"width":64,"height":48,"mappingAddress":"clamp"}],"connections":[]});
    graph["edges"].as_array_mut().unwrap().push(json!({"from":{"node":format!("generator/{id}"),"port":"raw:F.mask:mask"},"to":{"node":"operator/blend","port":"mask"},"conversion":{"policy":"fieldSample@1"}}));
    p
}
#[test]
fn pcs_material_module_embedded_system_generator_exact_private_projection(){
    let p=embedded_system_payload();let (key,c,_)=record(&p);
    let mut scene=parent(&key);for call in scene["moduleCalls"].as_array_mut().unwrap(){call["overrides"]=json!({});}
    scene["moduleRevisions"]=json!([SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure:c}]);
    let before=scene.clone();let sources=SceneGeneratorSources::default();let users=BTreeSet::from(["user:first","user:second"]);
    let plan=prepare_material_candidate_with_generators(&scene.to_string(),&users,&BTreeSet::new(),&sources,&BTreeMap::new()).unwrap();
    let effective=plan.effective_sources.unwrap();assert_eq!(effective.instances.len(),2);assert_ne!(effective.instances[0].id,effective.instances[1].id);
    for (instance,call) in effective.instances.iter().zip(["first","second"]){let original=p["graph"]["generatorSources"]["instances"][0]["id"].as_str().unwrap();assert_eq!(instance.id,private_generator_id(call,original));assert_eq!(instance.definition.revision,p["graph"]["generatorSources"]["instances"][0]["definition"]["revision"].as_str().unwrap());assert_eq!(instance.tile_size_mm,[100.,80.]);assert!(plan.graph.generator_demand().contains_key(&instance.id));}
    assert_eq!(scene,before);assert!(sources.instances.is_empty());
    assert!(edit_material_module_document(&scene.to_string(),MaterialModuleEdit::Expand{call_id:"first".into()},None,&BTreeSet::new()).is_err());
    let mut forged=scene.clone();forged["edges"].as_array_mut().unwrap().push(json!({"from":{"node":format!("generator/{}",effective.instances[0].id),"port":"raw:F.mask:mask"},"to":{"node":"material/user:first","port":"specular_roughness"},"conversion":{"policy":"fieldSample@1"}}));
    let error=prepare_material_candidate_with_generators(&forged.to_string(),&users,&BTreeSet::new(),&sources,&BTreeMap::new()).err().unwrap();assert!(error.message.contains("private Generator output access"));
}
#[test]
fn pcs_material_module_embedded_system_generator_capture_and_rejection(){
    let p=embedded_system_payload();let mut graph=p["graph"].clone();let raw=graph.as_object_mut().unwrap().remove("generatorSources").unwrap();let sources:SceneGeneratorSources=decode(raw.clone()).unwrap();
    let selection=vec!["base".into(),"top".into(),"blend".into(),"add".into(),sources.instances[0].id.clone()];
    let saved=material_module_from_selection_with_sources(&graph.to_string(),&selection,&sources).unwrap();let captured:SceneGeneratorSources=decode(saved.payload["graph"]["generatorSources"].clone()).unwrap();assert_eq!(captured,sources);assert_eq!(saved.payload["graph"]["generatorSources"],serde_json::to_value(&sources).unwrap());
    assert!(material_module_from_selection(&graph.to_string(),&selection).is_err());
    for (field,v) in [("revision",json!("b".repeat(64))),("id",json!("checker")),("kind",json!("project"))]{let mut bad=p.clone();bad["graph"]["generatorSources"]["instances"][0]["definition"][field]=v;assert!(material_module_closure(&bad.to_string()).is_err(),"{field}");}
    let mut bad=p.clone();bad["graph"]["edges"].as_array_mut().unwrap().last_mut().unwrap()["from"]["port"]=json!("raw:F.mask:missing");assert!(material_module_closure(&bad.to_string()).is_err());
    assert!(prepare_material_candidate(&p["graph"].to_string(),&BTreeSet::new(),&BTreeSet::new(),&BTreeSet::new()).is_err());
}
#[test]
fn pcs_material_module_embedded_system_generator_nested_pin(){
    let (key,c,_)=record(&embedded_system_payload());let child=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[],"edges":[],"controls":{"nodes":[],"slots":[],"parameters":[]},"moduleCalls":[{"id":"inner","name":"Inner","entryId":entry(),"revision":key,"overrides":{}}],"moduleRevisions":[{"entryId":entry(),"revision":key,"closure":c}]});
    let (outer,closure,_)=record(&json!({"schema":MATERIAL_MODULE_CONTRACT,"graph":child,"inputs":[],"outputs":[{"id":"bundle","endpoint":{"node":"module/inner","port":"bundle"}}]}));
    let mut scene=parent(&outer);for call in scene["moduleCalls"].as_array_mut().unwrap(){call["overrides"]=json!({});}scene["moduleRevisions"]=json!([{"entryId":entry(),"revision":outer,"closure":closure}]);
    let plan=prepare_material_candidate_with_generators(&scene.to_string(),&BTreeSet::from(["user:first","user:second"]),&BTreeSet::new(),&SceneGeneratorSources::default(),&BTreeMap::new()).unwrap();
    let effective=plan.effective_sources.unwrap();assert_eq!(effective.instances.len(),2);assert_ne!(effective.instances[0].id,effective.instances[1].id);assert_eq!(plan.graph.generator_demand().len(),2);
    assert!(material_module_from_extract_selection(&scene.to_string(),&["first".into()]).is_err());
}

#[test]
fn pcs_material_module_joint_system_expand_retains_other_calls_and_exact_sources(){
    let leaf=embedded_system_payload();let (leaf_key,leaf_closure,_)=record(&leaf);
    let child=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[],"edges":[],"controls":{"nodes":[],"slots":[],"parameters":[]},"moduleCalls":[{"id":"inner","name":"Inner","entryId":entry(),"revision":leaf_key,"overrides":{}}],"moduleRevisions":[{"entryId":entry(),"revision":leaf_key,"closure":leaf_closure}]});
    let (outer,outer_closure,_)=record(&json!({"schema":MATERIAL_MODULE_CONTRACT,"graph":child,"inputs":[],"outputs":[{"id":"bundle","endpoint":{"node":"module/inner","port":"bundle"}}]}));
    for (key,closure) in [(leaf_key.clone(),leaf_closure.clone()),(outer,outer_closure)]{
        let mut scene=parent(&key);for call in scene["moduleCalls"].as_array_mut().unwrap(){call["overrides"]=json!({});}
        scene["moduleRevisions"]=json!([SceneMaterialModuleRevision{entry_id:entry(),revision:key,closure}]);
        let source=SceneGeneratorSources::default();let users=BTreeSet::from(["user:first","user:second"]);let original=scene.clone();
        let before=prepare_material_candidate_with_generators(&scene.to_string(),&users,&BTreeSet::new(),&source,&BTreeMap::new()).unwrap();
        // Wrapping a selected existing resource-bearing call keeps its inner
        // immutable source closure; it need not transfer scene instances.
        let selection=vec!["first".into()];let grouped=material_module_from_extract_selection_with_sources(&scene.to_string(),&selection,&source).unwrap();
        let revision=library::digest(&serde_json::to_vec(&grouped).unwrap());let call=MaterialModuleCall{id:"grouped".into(),name:"Group".into(),entry_id:entry(),revision:revision.clone(),overrides:BTreeMap::new()};
        let (wrapped,retained)=edit_material_module_document_with_sources(&scene.to_string(),MaterialModuleEdit::Extract{call,selection},Some(SceneMaterialModuleRevision{entry_id:entry(),revision,closure:grouped}),&source).unwrap();
        assert_eq!(retained,source);let wrapped_plan=prepare_material_candidate_with_generators(&wrapped,&users,&BTreeSet::new(),&retained,&BTreeMap::new()).unwrap();assert_eq!(wrapped_plan.graph.generator_demand().len(),2);
        let (after,sources)=edit_material_module_document_with_sources(&scene.to_string(),MaterialModuleEdit::Expand{call_id:"second".into()},None,&source).unwrap();
        let after_doc:Json=serde_json::from_str(&after).unwrap();assert_eq!(after_doc["moduleCalls"],json!([scene["moduleCalls"][0].clone()]));assert_eq!(after_doc["moduleRevisions"],scene["moduleRevisions"]);assert!(after_doc.get("generatorSources").is_none());
        assert_eq!(sources.instances.len(),1);let expected=before.effective_sources.as_ref().unwrap().instances[1].clone();assert_eq!(sources.instances[0],expected);
        let after_plan=prepare_material_candidate_with_generators(&after,&users,&BTreeSet::new(),&sources,&BTreeMap::new()).unwrap();assert_eq!(before.graph.generator_demand(),after_plan.graph.generator_demand());
        let mut a=before.effective_sources.unwrap().instances;let mut b=after_plan.effective_sources.unwrap().instances;a.sort_by(|x,y|x.id.cmp(&y.id));b.sort_by(|x,y|x.id.cmp(&y.id));assert_eq!(a,b);
        assert_eq!(scene,original);assert!(source.instances.is_empty());
        // Cannot materialize a deterministic ID over an existing scene source.
        let collision=SceneGeneratorSources{instances:vec![expected],..SceneGeneratorSources::default()};
        assert!(edit_material_module_document_with_sources(&scene.to_string(),MaterialModuleEdit::Expand{call_id:"second".into()},None,&collision).is_err());
    }
}
#[test]
fn pcs_material_module_joint_system_extract_moves_only_closed_sources_and_roundtrips(){
    let mut scene=embedded_system_payload()["graph"].clone();let resources=scene.as_object_mut().unwrap().remove("generatorSources").unwrap();let mut sources:SceneGeneratorSources=decode(resources).unwrap();let selected=sources.instances[0].clone();
    let mut unrelated=selected.clone();unrelated.id=format!("gi_{}","c".repeat(32));unrelated.name="Unrelated".into();sources.instances.push(unrelated.clone());
    scene["edges"].as_array_mut().unwrap().push(json!({"from":{"node":"operator/blend","port":"material"},"to":{"node":"material/user:first","port":"bundle"}}));
    let selection=vec!["base".into(),"top".into(),"blend".into(),"add".into(),selected.id.clone()];let original=scene.clone();let source_original=sources.clone();
    let closure=material_module_from_extract_selection_with_sources(&scene.to_string(),&selection,&sources).unwrap();let revision=library::digest(&serde_json::to_vec(&closure).unwrap());let call=MaterialModuleCall{id:"grouped".into(),name:"Group".into(),entry_id:entry(),revision:revision.clone(),overrides:BTreeMap::new()};let record=SceneMaterialModuleRevision{entry_id:entry(),revision,closure:closure.clone()};
    let (after,remaining)=edit_material_module_document_with_sources(&scene.to_string(),MaterialModuleEdit::Extract{call,selection:selection.clone()},Some(record),&sources).unwrap();assert_eq!(remaining.instances,vec![unrelated.clone()]);assert_eq!(sources,source_original);assert_eq!(scene,original);
    let users=BTreeSet::from(["user:first"]);let plan=prepare_material_candidate_with_generators(&after,&users,&BTreeSet::new(),&remaining,&BTreeMap::new()).unwrap();assert_eq!(plan.graph.generator_demand().len(),1);assert!(plan.graph.generator_demand().contains_key(&private_generator_id("grouped",&selected.id)));
    let (expanded,recovered)=edit_material_module_document_with_sources(&after,MaterialModuleEdit::Expand{call_id:"grouped".into()},None,&remaining).unwrap();let mut expected=selected.clone();expected.id=private_generator_id("grouped",&selected.id);assert_eq!(recovered.instances,vec![unrelated,expected]);assert!(prepare_material_candidate_with_generators(&expanded,&users,&BTreeSet::new(),&recovered,&BTreeMap::new()).is_ok());
    // Reject a shared resource before creating the immutable revision.
    let mut open=scene.clone();open["edges"].as_array_mut().unwrap().push(json!({"from":{"node":format!("generator/{}",selected.id),"port":"raw:F.mask:mask"},"to":{"node":"material/user:first","port":"specular_roughness"},"conversion":{"policy":"fieldSample@1"}}));
    assert!(material_module_from_extract_selection_with_sources(&open.to_string(),&selection,&sources).is_err());
    let mut linked=sources.clone();linked.connections.push(crate::generator_sources::GeneratorConnection{instance_id:selected.id,output_id:"mask".into(),material_id:"user:first".into(),input:"specular_roughness".into(),channels:"r".into()});assert!(material_module_from_extract_selection_with_sources(&scene.to_string(),&selection,&linked).is_err());
}

#[test]
fn pcs_material_module_project_manifest_and_atomic_lifecycle(){
    let mut payload=embedded_system_payload();let pin="b".repeat(64);
    payload["graph"]["generatorSources"]["instances"][0]["definition"]=json!({"kind":"project","id":format!("graph_{}","a".repeat(32)),"revision":pin});
    let mut draft=material_module_closure(&payload.to_string()).unwrap();
    let hash=|c:&Closure|library::digest(&serde_json::to_vec(c).unwrap());
    assert!(ResolvedMaterialModuleRevision::from_closure(&hash(&draft),&draft).is_err());
    draft.objects.push(library::ObjectRef{kind:library::ObjectKind::RecipeRevision,key:pin.clone(),bytes:123});
    let key=hash(&draft);assert!(ResolvedMaterialModuleRevision::from_closure(&key,&draft).is_ok());
    let (resources,demand)=material_module_resource_context(&draft.payload).unwrap();assert_eq!(resources.instances.len(),1);assert_eq!(demand.len(),1);
    let mut scene=parent(&key);for call in scene["moduleCalls"].as_array_mut().unwrap(){call["overrides"]=json!({});}
    scene["moduleRevisions"]=json!([SceneMaterialModuleRevision{entry_id:entry(),revision:key,closure:draft.clone()}]);
    let sources=SceneGeneratorSources::default();let users=BTreeSet::from(["user:first","user:second"]);
    let before=prepare_material_candidate_with_generators(&scene.to_string(),&users,&BTreeSet::new(),&sources,&BTreeMap::new()).unwrap();
    let (after,materialized)=edit_material_module_document_with_sources(&scene.to_string(),MaterialModuleEdit::Expand{call_id:"first".into()},None,&sources).unwrap();
    assert_eq!(materialized.instances.len(),1);assert_eq!(materialized.instances[0].definition.revision,pin);
    let after=prepare_material_candidate_with_generators(&after,&users,&BTreeSet::new(),&materialized,&BTreeMap::new()).unwrap();assert_eq!(before.graph.generator_demand(),after.graph.generator_demand());
    let mut outer=material_module_from_extract_selection_with_sources(&scene.to_string(),&["first".into()],&sources).unwrap();
    assert!(ResolvedMaterialModuleRevision::from_closure(&hash(&outer),&outer).is_err());outer.objects=draft.objects.clone();
    let rev=hash(&outer);let call=MaterialModuleCall{id:"grouped".into(),name:"Group".into(),entry_id:entry(),revision:rev.clone(),overrides:BTreeMap::new()};
    let (wrapped,retained)=edit_material_module_document_with_sources(&scene.to_string(),MaterialModuleEdit::Extract{call,selection:vec!["first".into()]},Some(SceneMaterialModuleRevision{entry_id:entry(),revision:rev,closure:outer}),&sources).unwrap();
    assert_eq!(retained,sources);assert_eq!(prepare_material_candidate_with_generators(&wrapped,&users,&BTreeSet::new(),&retained,&BTreeMap::new()).unwrap().graph.generator_demand().len(),2);
}

#[test]
fn pcs_material_module_extract_mixed_expression_and_component_refs_preserve_live_ast(){
    let mut doc:Json=serde_json::from_str(include_str!("../../../../resources/pcs_candidates/SHARED_MATERIAL_BLEND.json")).unwrap();
    let empty=BTreeSet::new();let users=BTreeSet::from(["user:result"]);
    doc["controls"]["nodes"].as_array_mut().unwrap().extend([
        json!({"id":"external","op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.1}}}}}),
        json!({"id":"rgbIn","op":"control.color@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":[0.8,0.2,0.3]}}}}}),
        json!({"id":"rgbOut","op":"control.color@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":[0.3,0.4,0.5]}}}}})
    ]);
    let expression=json!({"kind":"expr","language":"rw.quantity.ast/1","ast":{"op":"add","args":[{"input":"a"},{"input":"b"}]},"refs":{"a":{"kind":"edge","nodeId":"add","portId":"out"},"b":{"kind":"edge","nodeId":"external","portId":"out"}}});
    doc["controls"]["slots"][1]["control"]["source"]=expression.clone();
    doc["controls"]["slots"].as_array_mut().unwrap().push(json!({"target":{"nodeId":"base","portId":"baseColor"},"control":{"local":{"kind":"literal","value":[0,0,1]},"source":{"kind":"components","items":{"r":{"kind":"edge","nodeId":"rgbIn","portId":"out","component":"r"},"g":{"kind":"edge","nodeId":"rgbOut","portId":"out","component":"g"}}}}}));
    let selection=vec!["base".into(),"add".into(),"rgbIn".into()];let closure=material_module_from_extract_selection(&doc.to_string(),&selection).unwrap();
    let child=&closure.payload["graph"];let rough_id=private_id("uniformCut","input","base\0roughness\0refs\0b");let green_id=private_id("uniformCut","input","base\0baseColor\0items\0g");
    let slots=child["controls"]["slots"].as_array().unwrap();assert_eq!(slots[0]["control"]["source"]["ast"],expression["ast"]);assert_eq!(slots[0]["control"]["source"]["refs"]["a"],expression["refs"]["a"]);assert_eq!(slots[0]["control"]["source"]["refs"]["b"]["paramId"],rough_id);
    assert_eq!(slots[1]["control"]["source"]["items"]["g"]["paramId"],green_id);
    assert!(child["controls"]["parameters"].as_array().unwrap().iter().any(|p|p["id"]==green_id&&p["quantity"]=="linearColorComponent"));
    let key=library::digest(&serde_json::to_vec(&closure).unwrap());let record=SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure};
    let command=MaterialModuleEdit::Extract{call:MaterialModuleCall{id:"cut".into(),name:"Mixed".into(),entry_id:entry(),revision:key,overrides:BTreeMap::new()},selection};
    let mut next:Json=serde_json::from_str(&edit_material_module_document(&doc.to_string(),command,Some(record),&empty).unwrap()).unwrap();
    let run=|d:&Json|super::super::tests::plan(&prepare_material_candidate(&d.to_string(),&users,&empty,&empty).unwrap());assert_constant_plan_parity(&run(&doc),&run(&next));
    for d in [&mut doc,&mut next]{let rows=d["controls"]["nodes"].as_array_mut().unwrap();rows.iter_mut().find(|r|r["id"]=="external").unwrap()["inputs"]["value"]["control"]["local"]["value"]=json!(0.2);rows.iter_mut().find(|r|r["id"]=="rgbOut").unwrap()["inputs"]["value"]["control"]["local"]["value"]=json!([0.3,0.6,0.5]);}
    assert_constant_plan_parity(&run(&doc),&run(&next));
    let expanded:Json=serde_json::from_str(&edit_material_module_document(&next.to_string(),MaterialModuleEdit::Expand{call_id:"cut".into()},None,&empty).unwrap()).unwrap();assert_constant_plan_parity(&run(&doc),&run(&expanded));
}

#[test]
fn pcs_material_module_direct_nested_input_export_roundtrip(){
    let (key,closure,_)=record(&payload());
    let empty=BTreeSet::new();let users=BTreeSet::from(["user:first","user:second"]);
    let run=|d:&Json|{let graph=prepare_material_candidate(&d.to_string(),&users,&empty,&empty).unwrap();
        ["user:first","user:second"].map(|id|super::super::tests::plan_for_material(&graph,id))};
    let parity=|a:&Json,b:&Json|{for (left,right) in run(a).iter().zip(run(b).iter()){assert_constant_plan_parity(left,right);}};
    let assert_mask=|d:&Json,mask:f32|{for p in run(d){assert_eq!(p.nodes()[p.roots()["base_color"]].value(),&ir::PlanValue::Constant(Constant::Color([mask,0.,1.-mask])));}};
    for active in [false,true]{
        let mut doc=parent(&key);
        doc["moduleRevisions"]=json!([{"entryId":entry(),"revision":key,"closure":closure}]);
        doc["controls"]["slots"]=json!([
            {"target":{"nodeId":"first","portId":"parameter:mix"},"control":{"local":{"kind":"literal","value":0.125}}},
            {"target":{"nodeId":"second","portId":"parameter:mix"},"control":{"local":{"kind":"literal","value":0.75},"source":{"kind":"input","nodeId":"first","portId":"parameter:mix"}}}
        ]);
        if active{
            doc["controls"]["nodes"]=json!([{"id":"driver","op":"control.mask@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.375}}}}}]);
            doc["controls"]["slots"][0]["control"]["source"]=json!({"kind":"edge","nodeId":"driver","portId":"out"});
        }
        let selection=vec!["first".into()];let captured=material_module_from_extract_selection(&doc.to_string(),&selection).unwrap();
        assert_eq!(captured.payload["uniformOutputs"][0]["reference"],json!({"kind":"input","nodeId":"first","portId":"parameter:mix"}));
        let rev=library::digest(&serde_json::to_vec(&captured).unwrap());let entry_id=format!("le_{}","c".repeat(64));
        let saved=SceneMaterialModuleRevision{entry_id:entry_id.clone(),revision:rev.clone(),closure:captured};
        let resolved=saved.resolve().unwrap();assert_eq!(resolved.interface().uniform_outputs[0]["quantity"],"coverage");
        let next:Json=serde_json::from_str(&edit_material_module_document(&doc.to_string(),MaterialModuleEdit::Extract{call:MaterialModuleCall{id:"outer".into(),name:"Nested Input".into(),entry_id,revision:rev,overrides:BTreeMap::new()},selection},Some(saved),&empty).unwrap()).unwrap();
        parity(&doc,&next);assert_mask(&next,if active{0.375}else{0.125});
        let expanded:Json=serde_json::from_str(&edit_material_module_document(&next.to_string(),MaterialModuleEdit::Expand{call_id:"outer".into()},None,&empty).unwrap()).unwrap();
        parity(&doc,&expanded);assert_mask(&expanded,if active{0.375}else{0.125});
        if active{
            let mut changed=next.clone();changed["controls"]["nodes"][0]["inputs"]["value"]["control"]["local"]["value"]=json!(0.875);
            let mut original=doc.clone();original["controls"]["nodes"][0]["inputs"]["value"]["control"]["local"]["value"]=json!(0.875);
            parity(&original,&changed);assert_mask(&changed,0.875);
        }
    }
}

#[test]fn s159_physical_uniform_module_extract_and_expand_preserve_quantity_and_frame(){
 let users=BTreeSet::from(["user:result"]);let empty=BTreeSet::new();
 let raw=json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[
  {"id":"driver","operation":{"operator":"bundle.uniform@1","properties":{"specular_ior":1.7,"thin_film_thickness":0.6,"geometry_normal":{"frame":"explicit-world-direction","value":[0,1,0]}}}},
  {"id":"receiver","operation":{"operator":"bundle.uniform@1","properties":{"coat_ior":1.3,"thin_film_thickness":0.45,"geometry_coat_normal":{"frame":"explicit-world-direction","value":[0,0,1]}}}}
 ],"edges":[{"from":{"node":"operator/receiver","port":"material"},"to":{"node":"material/user:result","port":"bundle"}}],"controls":{"parameters":[],"nodes":[],"slots":[]}}).to_string();
 let complete=complete_material_local_controls(&raw,&users,&empty,&empty).unwrap();let mut doc:Json=serde_json::from_str(&complete).unwrap();
 for (to,from) in [("coat_ior","specular_ior"),("thin_film_thickness","thin_film_thickness"),("geometry_coat_normal","geometry_normal")]{let slot=doc["controls"]["slots"].as_array_mut().unwrap().iter_mut().find(|s|s["target"]["nodeId"]=="receiver"&&s["target"]["portId"]==to).unwrap();slot["control"]["source"]=json!({"kind":"input","nodeId":"driver","portId":from});}
 let selection=vec!["receiver".into()];let closure=material_module_from_extract_selection(&doc.to_string(),&selection).unwrap();
 let params=closure.payload["graph"]["controls"]["parameters"].as_array().unwrap();assert_eq!(params.len(),3);assert!(params.iter().any(|p|p["quantity"]=="filmThickness"&&p["unit"]=="um"));assert!(params.iter().any(|p|p["quantity"]=="ior"));assert!(params.iter().any(|p|p["quantity"]=="worldDirection"&&p["type"]=="U.vec3"));
 let key=library::digest(&serde_json::to_vec(&closure).unwrap());let record=SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure};
 let command=MaterialModuleEdit::Extract{call:MaterialModuleCall{id:"cut".into(),name:"Physical".into(),entry_id:entry(),revision:key,overrides:BTreeMap::new()},selection};
 let mut extracted:Json=serde_json::from_str(&edit_material_module_document(&doc.to_string(),command,Some(record),&empty).unwrap()).unwrap();
 let run=|d:&Json|{let g=prepare_material_candidate(&d.to_string(),&users,&empty,&empty).unwrap();g.nodes.iter().find_map(|n|match &n.operation{Operator::BundleUniform{properties} if properties.contains_key("coat_ior")=>Some(properties.clone()),_=>None}).unwrap()};
 assert_eq!(run(&doc),run(&extracted));assert_eq!(run(&doc)["coat_ior"].as_f64(),Some(1.7));
 for d in [&mut doc,&mut extracted]{d["nodes"].as_array_mut().unwrap().iter_mut().find(|n|n["id"]=="driver").unwrap()["operation"]["properties"]["specular_ior"]=json!(1.9);d["controls"]["slots"].as_array_mut().unwrap().iter_mut().find(|s|s["target"]["nodeId"]=="driver"&&s["target"]["portId"]=="specular_ior").unwrap()["control"]["local"]["value"]=json!(1.9);}
 assert_eq!(run(&doc),run(&extracted));assert_eq!(run(&doc)["coat_ior"].as_f64(),Some(1.9));
 let expanded:Json=serde_json::from_str(&edit_material_module_document(&extracted.to_string(),MaterialModuleEdit::Expand{call_id:"cut".into()},None,&empty).unwrap()).unwrap();assert_eq!(run(&doc),run(&expanded));
}

#[test]
fn s236_gas_module_revision_lifecycle(){
    let payload=|uid:&str|json!({"schema":MATERIAL_MODULE_CONTRACT,"graph":{"schema":MATERIAL_CANDIDATE_SCHEMA,
        "nodes":[{"id":"paint","operation":{"operator":"source.geometryAttribute@1","selector":{"uid":uid,"domain":"Corner","projection":"Red"}}}],
        "edges":[],"controls":{"nodes":[],"parameters":[],"slots":[]}},"inputs":[],"outputs":[{"id":"value","endpoint":{"node":"operator/paint","port":"value"}}]});
    let (key,closure,_)=record(&payload("paint-old"));let (next_key,next_closure,_)=record(&payload("paint-new"));
    let original=SceneMaterialModuleRevision{entry_id:entry(),revision:key.clone(),closure};
    let replacement=SceneMaterialModuleRevision{entry_id:entry(),revision:next_key.clone(),closure:next_closure};
    let mut doc=parent(&key);for call in doc["moduleCalls"].as_array_mut().unwrap(){call["overrides"]=json!({});}
    for edge in doc["edges"].as_array_mut().unwrap(){edge["from"]["port"]=json!("value");edge["to"]["port"]=json!("specular_roughness");}
    doc["moduleRevisions"]=json!([original]);
    let users=BTreeSet::from(["user:first","user:second"]);let empty=BTreeSet::new();
    let selectors=|d:&Json|{let g=prepare_material_candidate(&d.to_string(),&users,&empty,&empty).unwrap();
        ["first","second"].map(|id|{let node=g.nodes.iter().find(|n|n.id==private_id(id,"node","paint")).unwrap();
            match &node.operation{Operator::GeometryAttribute{selector}=>selector.uid.clone(),_=>panic!("missing GAS selector")}})};
    assert_eq!(selectors(&doc),["paint-old","paint-old"]);
    let command=MaterialModuleEdit::Repin{call_id:"first".into(),entry_id:entry(),expected_revision:key.clone(),revision:next_key.clone()};
    let updated:Json=serde_json::from_str(&edit_material_module_document(&doc.to_string(),command.clone(),Some(replacement.clone()),&empty).unwrap()).unwrap();
    assert_eq!(selectors(&updated),["paint-new","paint-old"]);assert_eq!(updated["moduleCalls"][1],doc["moduleCalls"][1]);
    let reopened:Json=serde_json::from_str(&updated.to_string()).unwrap();assert_eq!(selectors(&reopened),selectors(&updated));
    assert!(edit_material_module_document(&updated.to_string(),command,Some(replacement),&empty).is_err());
    let mut corrupt=updated.clone();corrupt["moduleRevisions"][0]["closure"]["payload"]["graph"]["nodes"][0]["operation"]["selector"]["uid"]=json!("tampered");
    assert!(prepare_material_candidate(&corrupt.to_string(),&users,&empty,&empty).is_err());
    let reverse=MaterialModuleEdit::Repin{call_id:"first".into(),entry_id:entry(),expected_revision:next_key.clone(),revision:key.clone()};
    let original_record:SceneMaterialModuleRevision=serde_json::from_value(doc["moduleRevisions"][0].clone()).unwrap();
    let restored:Json=serde_json::from_str(&edit_material_module_document(&updated.to_string(),reverse,Some(original_record),&empty).unwrap()).unwrap();
    assert_eq!(selectors(&restored),["paint-old","paint-old"]);assert_eq!(restored["moduleCalls"][1],doc["moduleCalls"][1]);
    assert_eq!(selectors(&updated),["paint-new","paint-old"]); // previous revision remains pinned
    assert_eq!(selectors(&doc),["paint-old","paint-old"]); // original immutable snapshot
}
