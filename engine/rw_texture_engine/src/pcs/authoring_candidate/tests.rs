use super::*;
const OUTLINE:&str=include_str!("../../../resources/pcs_candidates/CIRCLE_OUTLINE.json");
const RECT:&str=include_str!("../../../resources/pcs_candidates/RECTANGLE_CIRCLE.json");
fn context()->(Instance,ResourceRef){
    let pin=json!({"scope":"SELF","resourceUid":"pcs_candidate","acceptedRevision":1});
    (crate::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":1,"tileSizeMm":[100,100],"bake":{"width":64,"height":64,"outputs":["result"],"profile":"rw.pt.cpu.preview/1"}}).to_string()).unwrap(),serde_json::from_value(pin).unwrap())
}
fn edit(raw:&str,command:Value)->Result<CandidateEditReceipt>{
    let (i,r)=context();prepare_recipe_edit_candidate(raw,&json!({"expectedDocumentSha256":sha256(raw.as_bytes()),"command":command}).to_string(),&i,&r,&[])
}
fn doc(s:&str)->Value{serde_json::from_str(s).unwrap()}
fn node<'a>(d:&'a Value,id:&str)->&'a Value{d["nodes"].as_array().unwrap().iter().find(|n|n["id"].as_str()==Some(id)).unwrap()}
#[test]fn copy_preserves_external_links_fallback_and_original_outputs(){
    let r=edit(OUTLINE,json!({"kind":"copySelection","nodeIds":{"inner":"innerCopy"}})).unwrap();
    let d=doc(&r.document_json);let c=node(&d,"innerCopy");
    assert_eq!(c["inputs"],node(&doc(OUTLINE),"inner")["inputs"]);
    assert_eq!(r.retained_references,vec!["node:radius:out"]);
    assert_eq!(r.effective_before_sha256,r.effective_after_sha256);
    assert_ne!(r.before_sha256,r.after_sha256);
    assert_eq!(d["outputs"],doc(OUTLINE)["outputs"]);
}
#[test]fn independent_copy_remaps_spatial_uniform_and_internal_parameters(){
    let r=edit(OUTLINE,json!({"kind":"copySelection","nodeIds":{"radius":"radiusB","outerRadius":"outerRadiusB","inner":"innerB","outer":"outerB","ring":"ringB"},"internalParameterIds":{"border":"borderB"}})).unwrap();
    let d=doc(&r.document_json);
    assert_eq!(node(&d,"ringB")["inputs"]["a"]["node"],"outerB");
    assert_eq!(node(&d,"outerB")["inputs"]["radiusMm"]["control"]["source"]["nodeId"],"outerRadiusB");
    assert_eq!(node(&d,"outerRadiusB")["inputs"]["b"]["control"]["source"]["paramId"],"borderB");
    assert_eq!(node(&d,"outerRadius")["inputs"]["b"]["control"]["source"]["paramId"],"border");
    assert_eq!(r.retained_references,vec!["parameter:mainRadius"]);
    assert_eq!(d["parameters"][2]["visibility"],"internal");
    // Changing only the copied private declaration must not affect original output.
    let mut changed=d.clone();changed["parameters"][2]["default"]=json!(8);
    let (i,rf)=context();
    let p=prepare_recipe_candidate_with_identity(&changed.to_string(),&i,&rf).unwrap();
    assert_eq!(p.identity.effective_sha256,r.effective_before_sha256);
}
#[test]fn copy_remaps_expression_refs_not_ast_or_component_names(){
    let mut source=doc(RECT);source["presentation"]=json!({"nodePositions":{"rect":[10,20]},"nodeLabels":{"rect":"rect"},"parameterOrder":["size","margin"]});
    let r=edit(&source.to_string(),json!({"kind":"copySelection","nodeIds":{"rect":"rectB","circle":"circleB"},"internalParameterIds":{"margin":"marginB"},"positionOffset":[20,30]})).unwrap();
    let d=doc(&r.document_json);let s=&node(&d,"circleB")["inputs"]["radiusMm"]["control"]["source"];
    assert_eq!(s["ast"],node(&source,"circle")["inputs"]["radiusMm"]["control"]["source"]["ast"]);
    assert_eq!(s["refs"]["h"]["nodeId"],"rectB");assert_eq!(s["refs"]["h"]["component"],"y");assert_eq!(s["refs"]["m"]["paramId"],"marginB");
    assert_eq!(d["presentation"]["nodePositions"]["rectB"],json!([30.0,50.0]));assert_eq!(d["presentation"]["nodeLabels"]["rectB"],"rect");
    assert_eq!(d["presentation"]["parameterOrder"],json!(["size","margin","marginB"]));
}
#[test]fn replace_and_disconnect_keep_local_and_validate_native_result(){
    let r=edit(OUTLINE,json!({"kind":"replaceSource","nodeId":"inner","portId":"radiusMm","source":{"kind":"param","paramId":"mainRadius"}})).unwrap();
    assert_eq!(r.effective_before_sha256,r.effective_after_sha256);
    let detached=edit(&r.document_json,json!({"kind":"disconnect","nodeId":"inner","portId":"radiusMm"})).unwrap();
    let d=doc(&detached.document_json);let c=&node(&d,"inner")["inputs"]["radiusMm"]["control"];
    assert!(c.get("source").is_none());assert_eq!(c["local"]["value"],15);
    assert_ne!(detached.effective_before_sha256,detached.effective_after_sha256);
    let r=edit(RECT,json!({"kind":"disconnect","nodeId":"rect","portId":"sizeMm","component":"x"})).unwrap();
    let d=doc(&r.document_json);let c=&node(&d,"rect")["inputs"]["sizeMm"]["control"];
    assert_eq!(c["local"]["value"],json!([40,30]));assert!(c["source"]["items"].get("x").is_none());assert!(c["source"]["items"].get("y").is_some());
}
#[test]fn rejected_edits_are_atomic_and_exact_before_digest_required(){
    let (i,r)=context();
    assert_eq!(prepare_recipe_edit_candidate(OUTLINE,&json!({"expectedDocumentSha256":"stale","command":{"kind":"disconnect","nodeId":"inner","portId":"radiusMm"}}).to_string(),&i,&r,&[]).unwrap_err().code,"PCS_EDIT_STALE");
    for command in [
        json!({"kind":"copySelection","nodeIds":{"inner":"outer"}}),
        json!({"kind":"copySelection","nodeIds":{"missing":"newNode"}}),
        json!({"kind":"copySelection","nodeIds":{"radius":"newNode"},"internalParameterIds":{"mainRadius":"newParam"}}),
        json!({"kind":"copySelection","nodeIds":{"inner":"newNode"},"internalParameterIds":{"border":"newParam"}}),
        json!({"kind":"replaceSource","nodeId":"inner","portId":"radiusMm","source":{"kind":"input","nodeId":"inner","portId":"radiusMm"}}),
        json!({"kind":"disconnect","nodeId":"inner","portId":"radiusMm","component":"x"}),
        json!({"kind":"disconnect","nodeId":"ring","portId":"a"}),
    ]{assert!(edit(OUTLINE,command).is_err());}
    assert!(prepare_recipe_candidate_with_identity(OUTLINE,&i,&r).is_ok());
}

#[test]fn edit_local_and_parameter_default_preserve_live_control_and_identity(){
    let r=edit(OUTLINE,json!({"kind":"setLocal","nodeId":"inner","portId":"radiusMm","local":{"kind":"literal","value":12}})).unwrap();
    assert_eq!(r.effective_before_sha256,r.effective_after_sha256);
    let detached=edit(&r.document_json,json!({"kind":"disconnect","nodeId":"inner","portId":"radiusMm"})).unwrap();
    assert_eq!(node(&doc(&detached.document_json),"inner")["inputs"]["radiusMm"]["control"]["local"]["value"],12);
    let updated=edit(OUTLINE,json!({"kind":"setParameterDefault","paramId":"mainRadius","value":30})).unwrap();
    assert_ne!(updated.effective_before_sha256,updated.effective_after_sha256);
    assert!(edit(OUTLINE,json!({"kind":"setLocal","nodeId":"inner","portId":"radiusMm","local":{"kind":"literal","value":-1}})).is_err());
    assert!(edit(OUTLINE,json!({"kind":"setParameterDefault","paramId":"mainRadius","value":"bad"})).is_err());
}

#[test]fn insert_all_control_variants_from_native_defaults_and_connect(){
    for &op in control_ops::CONTROL_OP_IDS {
        let receipt=edit(OUTLINE,json!({"kind":"insertControl","nodeId":"fresh","op":op,"position":[10,20]})).unwrap();
        let d=doc(&receipt.document_json);
        assert_eq!(node(&d,"fresh")["op"],op);
        assert_eq!(d["presentation"]["nodePositions"]["fresh"],json!([10.0,20.0]));
        assert_eq!(receipt.effective_before_sha256,receipt.effective_after_sha256);
        assert!(receipt.editor_view["outputs"].as_array().unwrap().iter().any(|p|p["nodeId"]=="fresh"&&p["portId"]=="out"));
        if op=="control.length@1"{
            let linked=edit(&receipt.document_json,json!({"kind":"replaceSource","nodeId":"inner","portId":"radiusMm","source":{"kind":"edge","nodeId":"fresh","portId":"out"}})).unwrap();
            assert_eq!(node(&doc(&linked.document_json),"inner")["inputs"]["radiusMm"]["control"]["source"]["nodeId"],"fresh");
        }
    }
    for (id,op) in [("inner","control.length@1"),("fresh","control.unknown@1"),("result","control.number@1")]{
        assert!(edit(OUTLINE,json!({"kind":"insertControl","nodeId":id,"op":op,"position":[0,0]})).is_err());
    }
}

#[test]fn make_local_current_and_expose_preserve_active_result_then_allow_new_parameter(){
    let local=edit(OUTLINE,json!({"kind":"makeLocalCurrent","nodeId":"inner","portId":"radiusMm"})).unwrap();
    assert_eq!(local.effective_before_sha256,local.effective_after_sha256);
    let source=doc(&local.document_json);
    assert_eq!(node(&source,"inner")["inputs"]["radiusMm"]["control"]["local"]["value"],20.0);
    assert!(node(&source,"inner")["inputs"]["radiusMm"]["control"].get("source").is_none());
    let exposed=edit(&local.document_json,json!({"kind":"exposeParameter","nodeId":"inner","portId":"radiusMm","paramId":"innerRadius","public":true})).unwrap();
    assert_eq!(exposed.effective_before_sha256,exposed.effective_after_sha256);
    let d=doc(&exposed.document_json);let p=d["parameters"].as_array().unwrap().last().unwrap();
    assert_eq!(p["id"],"innerRadius");assert_eq!(p["unit"],"mm");assert_eq!(p["quantity"],"length");assert_eq!(p["visibility"],"public");
    let changed=edit(&exposed.document_json,json!({"kind":"setParameterDefault","paramId":"innerRadius","value":18})).unwrap();
    assert_ne!(changed.effective_before_sha256,changed.effective_after_sha256);
    assert!(edit(OUTLINE,json!({"kind":"exposeParameter","nodeId":"inner","portId":"radiusMm","paramId":"newRadius","public":false})).is_err());
}
#[test]fn insert_ordinary_circle_uses_pcs_default_and_native_spatial_connection(){
    let inserted=edit(OUTLINE,json!({"kind":"insertSpatial","nodeId":"third","op":"shape2.circle@1","position":[20,40]})).unwrap();
    let d=doc(&inserted.document_json);
    assert_eq!(node(&d,"third")["inputs"]["radiusMm"]["control"]["local"]["kind"],"default");
    assert_eq!(inserted.effective_before_sha256,inserted.effective_after_sha256);
    assert!(inserted.editor_view["spatialOperators"].as_array().unwrap().contains(&json!("shape2.circle@1")));
    let linked=edit(&inserted.document_json,json!({"kind":"connectSpatial","nodeId":"result","portId":"source","sourceNodeId":"third","sourcePortId":"shape"})).unwrap();
    let d=doc(&linked.document_json);
    assert_eq!(d["outputs"][0]["source"]["conversion"]["policy"],"shapeMask@1");
    assert_ne!(linked.effective_before_sha256,linked.effective_after_sha256);
    assert!(edit(&linked.document_json,json!({"kind":"connectSpatial","nodeId":"third","portId":"radiusMm","sourceNodeId":"outer","sourcePortId":"shape"})).is_err());
    let draft=edit(OUTLINE,json!({"kind":"insertSpatial","nodeId":"missing","op":"shape2.difference@1","position":[0,0]})).unwrap();
    assert_eq!(draft.editor_view["missingSpatialInputs"].as_array().unwrap().len(),2);
    assert_eq!(draft.effective_before_sha256,draft.effective_after_sha256);
}

#[test]fn outputless_authoring_creates_real_output_and_never_admits_empty_execution(){
    let mut d=doc(OUTLINE);d["parameters"]=json!([]);d["nodes"]=json!([]);d["outputs"]=json!([]);d.as_object_mut().unwrap().remove("presentation");
    let (mut i,r)=context();i.bake.outputs.clear();
    assert!(candidate_editor_snapshot(&d.to_string(),&i,&r).is_ok());
    assert!(prepare_recipe_candidate(&d.to_string(),&i,&r).is_err());
    let inserted=edit(&d.to_string(),json!({"kind":"insertSpatial","nodeId":"circle","op":"shape2.circle@1","position":[0,0]})).unwrap();
    let raw=&inserted.document_json;
    assert!(doc(raw)["outputs"].as_array().unwrap().is_empty());
    assert!(edit(raw,json!({"kind":"insertOutput","outputId":"result","semantic":"normalTS","encoding":"normal8.rgb","sourceNodeId":"circle","sourcePortId":"mask"})).is_err());
    let made=edit(raw,json!({"kind":"insertOutput","outputId":"result","semantic":"mask","encoding":"data8.r","sourceNodeId":"circle","sourcePortId":"mask"})).unwrap();
    i.bake.outputs=vec!["result".into()];
    let plan=prepare_recipe_candidate(&made.document_json,&i,&r).unwrap();
    let pixels=crate::generate(&plan,||false).unwrap();assert_eq!(pixels.outputs[0].pixels.len(),64*64);
    assert!(edit(&made.document_json,json!({"kind":"removeSelection","ids":["circle"]})).is_err());
    let removed=edit(&made.document_json,json!({"kind":"removeSelection","ids":["result"]})).unwrap();
    let empty=edit(&removed.document_json,json!({"kind":"removeSelection","ids":["circle"]})).unwrap();
    assert!(doc(&empty.document_json)["nodes"].as_array().unwrap().is_empty());
}
#[test]fn spatial_disconnect_restores_local_without_rewriting_other_nodes(){
    let raw=include_str!("../../../resources/pcs_candidates/STRIPE_BROADCAST.json");
    let d=doc(raw);let (target,port)=d["nodes"].as_array().unwrap().iter().find_map(|n|{
        n["inputs"].as_object()?.iter().find(|(_,v)|v.get("node").is_some_and(|id|d["nodes"].as_array().unwrap().iter().any(|s|s["id"]==*id&&s["op"].as_str().unwrap_or("").starts_with("control.")))).map(|(p,_)|(n["id"].as_str().unwrap().to_owned(),p.clone()))
    }).unwrap();
    let r=edit(raw,json!({"kind":"disconnectSpatial","nodeId":target,"portId":port})).unwrap();
    assert!(node(&doc(&r.document_json),&target)["inputs"].get(&port).is_none()||node(&doc(&r.document_json),&target)["inputs"][&port].get("value").is_some());
    assert_eq!(doc(&r.document_json)["outputs"],d["outputs"]);
}

#[test]fn universal_color_edit_output_connect_and_local_change(){
    let raw=include_str!("../../../resources/pcs_candidates/COLOR_SWATCH.json");
    let out=edit(raw,json!({"kind":"insertOutput","outputId":"base","semantic":"baseColor","encoding":"srgb8.rgb","sourceNodeId":"color","sourcePortId":"field"})).unwrap();
    let d=doc(&out.document_json);assert_eq!(d["nodes"].as_array().unwrap().len(),1);assert_eq!(d["outputs"][1]["source"]["port"],"field");
    let changed=edit(&out.document_json,json!({"kind":"setLocal","nodeId":"color","portId":"value","local":{"kind":"literal","value":[0.8,0.15,0.05]}})).unwrap();
    assert_ne!(changed.effective_before_sha256,changed.effective_after_sha256);
    assert_eq!(changed.editor_view["outputs"][0]["effective"],json!([0.8,0.15,0.05]));
    let direct=edit(raw,json!({"kind":"insertOutput","outputId":"base","semantic":"baseColor","encoding":"srgb8.rgb","sourceNodeId":"color","sourcePortId":"out"})).unwrap();
    assert_eq!(doc(&direct.document_json)["outputs"][1]["source"]["port"],"out");
    assert!(edit(raw,json!({"kind":"insertOutput","outputId":"wrong","semantic":"roughness","encoding":"data8.r","sourceNodeId":"color","sourcePortId":"out"})).is_err());
}

#[test]fn required_spatial_inputs_admit_draft_but_never_execution(){
    let (i,r)=context();
    let inserted=edit(OUTLINE,json!({"kind":"insertSpatial","nodeId":"pending","op":"shape2.difference@1","position":[0,0]})).unwrap();
    assert_eq!(inserted.editor_view["missingSpatialInputs"],json!([{"nodeId":"pending","portId":"a","type":"S.shape2"},{"nodeId":"pending","portId":"b","type":"S.shape2"}]));
    assert!(prepare_recipe_candidate(&inserted.document_json,&i,&r).is_err());
    let one=edit(&inserted.document_json,json!({"kind":"connectSpatial","nodeId":"pending","portId":"a","sourceNodeId":"outer","sourcePortId":"shape"})).unwrap();
    assert_eq!(one.editor_view["missingSpatialInputs"].as_array().unwrap().len(),1);
    assert!(edit(&one.document_json,json!({"kind":"connectSpatial","nodeId":"pending","portId":"b","sourceNodeId":"outer","sourcePortId":"mask"})).is_err());
    let target=edit(&one.document_json,json!({"kind":"connectSpatial","nodeId":"result","portId":"source","sourceNodeId":"pending","sourcePortId":"shape"})).unwrap();
    assert!(prepare_recipe_candidate(&target.document_json,&i,&r).is_err());
    let back=edit(&target.document_json,json!({"kind":"connectSpatial","nodeId":"ring","portId":"a","sourceNodeId":"pending","sourcePortId":"shape"})).unwrap();
    assert!(edit(&back.document_json,json!({"kind":"connectSpatial","nodeId":"pending","portId":"b","sourceNodeId":"ring","sourcePortId":"shape"})).is_err());
    let ready=edit(&target.document_json,json!({"kind":"connectSpatial","nodeId":"pending","portId":"b","sourceNodeId":"inner","sourcePortId":"shape"})).unwrap();
    assert_eq!(ready.editor_view["missingSpatialInputs"],json!([]));
    let plan=prepare_recipe_candidate(&ready.document_json,&i,&r).unwrap();
    let baseline=prepare_recipe_candidate(OUTLINE,&i,&r).unwrap();
    assert_eq!(crate::generate(&plan,||false).unwrap().outputs[0].pixels,crate::generate(&baseline,||false).unwrap().outputs[0].pixels);
    let detached=edit(&ready.document_json,json!({"kind":"disconnectSpatial","nodeId":"pending","portId":"b"})).unwrap();
    assert_eq!(detached.editor_view["missingSpatialInputs"].as_array().unwrap().len(),1);
    assert!(prepare_recipe_candidate(&detached.document_json,&i,&r).is_err());
    let mut invalid=doc(&detached.document_json);invalid["nodes"][5]["inputs"]["fake"]=json!({"node":"inner","port":"shape"});
    assert!(candidate_editor_snapshot(&invalid.to_string(),&i,&r).is_err());
}

fn transform_edit(raw:&str,command:Value,revisions:&[ResolvedPcsRecipeRevision])->Result<CandidateEditReceipt>{
    let (i,r)=context();prepare_recipe_edit_candidate(raw,&json!({"expectedDocumentSha256":sha256(raw.as_bytes()),"command":command}).to_string(),&i,&r,revisions)
}
fn transform_revision(mut child:Value,name:&str)->ResolvedPcsRecipeRevision{
    child.as_object_mut().unwrap().remove("presentation");let record=json!({"schema":"rw.texture.recipeRevision/1","name":name,"recipe":child});let raw=record.to_string();ResolvedPcsRecipeRevision::from_record(&sha256(raw.as_bytes()),&raw).unwrap()
}
fn transform_fixture()->Value{
    json!({"schema":RECIPE_CANDIDATE_SCHEMA,"domain":"texture2d","id":"graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[{"id":"amount","type":"U.float","quantity":"scalar","visibility":"public","default":0.25,"min":0,"max":1}],"dependencies":{},"nodes":[{"id":"number","op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.125},"source":{"kind":"param","paramId":"amount"}}}}},{"id":"absolute","op":"math.abs@1","inputs":{"x":{"node":"number","port":"field"}}}],"outputs":[{"id":"result","semantic":"data","encoding":"data8.r","source":{"node":"absolute","port":"out"}}],"presentation":{"name":"Root","nodePositions":{},"nodeLabels":{}}})
}
fn transform_pixels(raw:&str,revisions:&[ResolvedPcsRecipeRevision])->Vec<[f32;4]>{
    let (i,r)=context();let p=prepare_recipe_candidate_with_revisions(raw,&i,&r,revisions).unwrap();crate::generate(&p.plan,||false).unwrap().outputs[0].pixels.as_ref().to_vec()
}
#[test]fn extraction_proposes_without_parent_mutation_then_requires_exact_readback(){
    let root=transform_fixture();let raw=root.to_string();let mut command=json!({"kind":"extractModule","nodeIds":["number","absolute"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Extracted","callId":"call","position":[0,0]});
    let proposal=transform_edit(&raw,command.clone(),&[]).unwrap();assert_eq!(proposal.document_json,raw);assert_eq!(proposal.before_sha256,proposal.after_sha256);
    let extracted=proposal.extracted_module.unwrap();let revision=transform_revision(extracted["recipe"].clone(),"Extracted");assert_eq!(extracted["revisionKey"],revision.key());
    command["revisionKey"]=json!(revision.key());assert!(transform_edit(&raw,command.clone(),&[]).is_err());
    let wrong=transform_revision(extracted["recipe"].clone(),"Other name");assert!(transform_edit(&raw,command.clone(),&[wrong]).is_err());
    let revisions=[revision];let replaced=transform_edit(&raw,command,&revisions).unwrap();let next=doc(&replaced.document_json);
    assert_eq!(next["nodes"].as_array().unwrap().len(),1);assert_eq!(next["nodes"][0]["inputs"]["p.amount"]["control"]["source"]["paramId"],"amount");assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&replaced.document_json,&revisions));
    let a=transform_edit(&raw,json!({"kind":"setParameterDefault","paramId":"amount","value":0.75}),&[]).unwrap();let b=transform_edit(&replaced.document_json,json!({"kind":"setParameterDefault","paramId":"amount","value":0.75}),&revisions).unwrap();assert_eq!(transform_pixels(&a.document_json,&[]),transform_pixels(&b.document_json,&revisions));
    // S188: bounded live inputs remain active with their exact descriptor.
    let live=transform_edit(&replaced.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();
    let live_doc=doc(&live.document_json);let alias=live_doc["nodes"].as_array().unwrap().iter().find(|n|n.get("valueDescriptor").is_some()).unwrap();
    assert_eq!(alias["valueDescriptor"],json!({"default":0.25,"min":0,"max":1}));
    assert_eq!(alias["inputs"]["value"]["control"]["source"]["paramId"],"amount");
    assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&live.document_json,&[]));
    let detached=transform_edit(&replaced.document_json,json!({"kind":"disconnect","nodeId":"call","portId":"p.amount"}),&revisions).unwrap();
    let local=transform_edit(&detached.document_json,json!({"kind":"setLocal","nodeId":"call","portId":"p.amount","local":{"kind":"literal","value":0.625}}),&revisions).unwrap();
    let expanded=transform_edit(&local.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();let d=doc(&expanded.document_json);
    assert!(d["dependencies"].as_object().unwrap().is_empty());assert_eq!(d["nodes"].as_array().unwrap().len(),2);assert_eq!(d["parameters"][1]["visibility"],"internal");assert_eq!(d["parameters"][1]["default"],0.625);
    assert_eq!(transform_pixels(&local.document_json,&revisions),transform_pixels(&expanded.document_json,&[]));
}
#[test]fn repin_keeps_instance_controls_and_checks_interface_and_exact_old_key(){
    let root=transform_fixture();let mut child=root.clone();child["id"]=json!("graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");let old=transform_revision(child.clone(),"First");child["parameters"][0]["default"]=json!(0.75);let new=transform_revision(child.clone(),"Second");child["parameters"][0]["max"]=json!(2);let incompatible=transform_revision(child,"Bad bounds");
    let old_key=old.key().to_owned();let new_key=new.key().to_owned();let bad_key=incompatible.key().to_owned();let revisions=[old,new,incompatible];
    let raw=root.to_string();let one=transform_edit(&raw,json!({"kind":"insertModule","nodeId":"one","revisionKey":old_key,"position":[0,0]}),&revisions).unwrap();let two=transform_edit(&one.document_json,json!({"kind":"copySelection","nodeIds":{"one":"two"}}),&revisions).unwrap();let linked=transform_edit(&two.document_json,json!({"kind":"connectSpatial","nodeId":"result","portId":"source","sourceNodeId":"one","sourcePortId":"result"}),&revisions).unwrap();
    let update=json!({"kind":"repinModule","nodeId":"one","expectedRevisionKey":old_key,"revisionKey":new_key});let changed=transform_edit(&linked.document_json,update.clone(),&revisions).unwrap();let d=doc(&changed.document_json);let original=doc(&linked.document_json);
    assert_eq!(node(&d,"one")["inputs"]["p.amount"],node(&original,"one")["inputs"]["p.amount"]);assert_eq!(node(&d,"two"),node(&original,"two"));assert_eq!(d["dependencies"].as_object().unwrap().len(),2);
    assert_ne!(transform_pixels(&linked.document_json,&revisions),transform_pixels(&changed.document_json,&revisions));assert!(transform_edit(&changed.document_json,update,&revisions).is_err());
    assert!(transform_edit(&changed.document_json,json!({"kind":"repinModule","nodeId":"one","expectedRevisionKey":new_key,"revisionKey":bad_key}),&revisions).is_err());
    let literal=transform_edit(&changed.document_json,json!({"kind":"setLocal","nodeId":"one","portId":"p.amount","local":{"kind":"literal","value":0.5}}),&revisions).unwrap();let back=transform_edit(&literal.document_json,json!({"kind":"repinModule","nodeId":"one","expectedRevisionKey":new_key,"revisionKey":old_key}),&revisions).unwrap();assert_eq!(transform_pixels(&literal.document_json,&revisions),transform_pixels(&back.document_json,&revisions));
}
#[test]fn extraction_rejects_unreviewed_scope_without_rewrite(){
    let root=transform_fixture();let raw=root.to_string();
    let seeded=transform_edit(&raw,json!({"kind":"insertSpatial","nodeId":"seeded","op":"noise.value@1","position":[0,0]}),&[]).unwrap();
    let command=json!({"kind":"extractModule","nodeIds":["number","absolute","seeded"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Seeded cut","callId":"call","position":[0,0]});assert!(transform_edit(&seeded.document_json,command,&[]).is_err());
}
#[test]fn s184_extract_spatial_cut_keeps_live_field_and_authored_fallback(){
    let root=transform_fixture();let raw=root.to_string();
    let mut command=json!({"kind":"extractModule","nodeIds":["absolute"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Field cut","callId":"call","position":[0,0]});
    let proposal=transform_edit(&raw,command.clone(),&[]).unwrap();assert_eq!(proposal.document_json,raw);
    let extracted=proposal.extracted_module.unwrap();let child=&extracted["recipe"];
    assert_eq!(child["nodes"],root["nodes"]);assert_eq!(child["parameters"],root["parameters"]);
    let input=&child["compositeInputs"][0];assert_eq!(input["target"],json!({"node":"absolute","port":"x"}));assert_eq!(input["type"],"F.float");
    let field_port=format!("f.{}",input["id"].as_str().unwrap());
    let revision=transform_revision(child.clone(),"Field cut");assert_eq!(extracted["revisionKey"],revision.key());command["revisionKey"]=json!(revision.key());
    let revisions=[revision];let replaced=transform_edit(&raw,command,&revisions).unwrap();let next=doc(&replaced.document_json);
    assert_eq!(node(&next,"number"),node(&root,"number"));assert_eq!(node(&next,"call")["inputs"][field_port.as_str()],json!({"node":"number","port":"field"}));
    let baseline=transform_pixels(&raw,&[]);assert_eq!(baseline,transform_pixels(&replaced.document_json,&revisions));
    let detached=transform_edit(&replaced.document_json,json!({"kind":"makeLocalCurrent","nodeId":"number","portId":"value"}),&revisions).unwrap();
    let changed=transform_edit(&detached.document_json,json!({"kind":"setLocal","nodeId":"number","portId":"value","local":{"kind":"literal","value":0.75}}),&revisions).unwrap();
    assert_ne!(baseline,transform_pixels(&changed.document_json,&revisions));
    let expanded=transform_edit(&changed.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();
    let flat=doc(&expanded.document_json);let target=flat["nodes"].as_array().unwrap().iter().find(|n|n["op"]=="math.abs@1").unwrap();
    assert_eq!(target["inputs"]["x"],json!({"node":"number","port":"field"}));assert_eq!(target["fieldFallbacks"]["x"].as_array().unwrap().len(),1);
    assert_eq!(transform_pixels(&changed.document_json,&revisions),transform_pixels(&expanded.document_json,&[]));
    let restored=transform_edit(&expanded.document_json,json!({"kind":"disconnectSpatial","nodeId":target["id"],"portId":"x"}),&[]).unwrap();
    assert_eq!(baseline,transform_pixels(&restored.document_json,&[]));
    let fallback=transform_edit(&changed.document_json,json!({"kind":"disconnectSpatial","nodeId":"call","portId":field_port}),&revisions).unwrap();
    assert_eq!(baseline,transform_pixels(&fallback.document_json,&revisions));
    // Once the field is disconnected the copied authored fallback remains
    // editable. The copied parameter retains its exact public bounds.
    let independent=transform_edit(&fallback.document_json,json!({"kind":"setParameterDefault","paramId":"amount","value":0.5}),&revisions).unwrap();
    assert_ne!(baseline,transform_pixels(&independent.document_json,&revisions));
}
#[test]fn s184_extract_middle_of_graph_adds_diagnostic_preview_not_parent_output(){
    let root=transform_fixture();let raw=root.to_string();
    let mut command=json!({"kind":"extractModule","nodeIds":["number"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Middle cut","callId":"call","position":[0,0]});
    let proposal=transform_edit(&raw,command.clone(),&[]).unwrap();let extracted=proposal.extracted_module.unwrap();let child=&extracted["recipe"];
    assert_eq!(child["outputs"].as_array().unwrap().len(),1);assert_eq!(child["outputs"][0]["semantic"],"data");assert_eq!(child["outputs"][0]["source"],json!({"node":"number","port":"field"}));
    let export=&child["compositeExports"][0];assert_eq!(export["type"],"F.float");assert_eq!(export["source"],child["outputs"][0]["source"]);
    let revision=transform_revision(child.clone(),"Middle cut");command["revisionKey"]=json!(revision.key());let revisions=[revision];
    let replaced=transform_edit(&raw,command,&revisions).unwrap();let next=doc(&replaced.document_json);
    assert_eq!(next["outputs"],root["outputs"]);assert_eq!(node(&next,"absolute")["inputs"]["x"],json!({"node":"call","port":export["id"]}));
    assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&replaced.document_json,&revisions));
    let changed=transform_edit(&replaced.document_json,json!({"kind":"setParameterDefault","paramId":"amount","value":0.75}),&revisions).unwrap();assert_ne!(transform_pixels(&raw,&[]),transform_pixels(&changed.document_json,&revisions));
}
#[test]fn s184_shared_fallback_branch_is_captured_once_for_two_field_ports(){
    let mut root=transform_fixture();root["nodes"][1]["op"]=json!("math.add@1");root["nodes"][1]["inputs"]=json!({"a":{"node":"number","port":"field"},"b":{"node":"number","port":"field"}});
    let raw=root.to_string();let mut command=json!({"kind":"extractModule","nodeIds":["absolute"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Shared fallback","callId":"call","position":[0,0]});
    let proposal=transform_edit(&raw,command.clone(),&[]).unwrap();let extracted=proposal.extracted_module.unwrap();let child=&extracted["recipe"];
    assert_eq!(child["nodes"].as_array().unwrap().len(),2);let ports=child["compositeInputs"].as_array().unwrap();assert_eq!(ports.len(),2);assert_ne!(ports[0]["id"],ports[1]["id"]);
    let revision=transform_revision(child.clone(),"Shared fallback");command["revisionKey"]=json!(revision.key());let revisions=[revision];
    let replaced=transform_edit(&raw,command,&revisions).unwrap();assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&replaced.document_json,&revisions));
    let d=doc(&replaced.document_json);for p in ports{let key=format!("f.{}",p["id"].as_str().unwrap());assert_eq!(node(&d,"call")["inputs"][key.as_str()],json!({"node":"number","port":"field"}));}
}
#[test]fn s184_seeded_external_fallback_is_not_silently_copied(){
    let raw=transform_fixture().to_string();let inserted=transform_edit(&raw,json!({"kind":"insertSpatial","nodeId":"seeded","op":"noise.value@1","position":[0,0]}),&[]).unwrap();
    let linked=transform_edit(&inserted.document_json,json!({"kind":"connectSpatial","nodeId":"absolute","portId":"x","sourceNodeId":"seeded","sourcePortId":"out"}),&[]).unwrap();
    let command=json!({"kind":"extractModule","nodeIds":["absolute"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Seeded fallback","callId":"call","position":[0,0]});
    let err=transform_edit(&linked.document_json,command,&[]).unwrap_err();assert_eq!(err.code,"PCS_EDIT_INVALID");
}
#[test]fn s184_nonconvex_spatial_cut_fails_without_parent_change(){
    let mut root=transform_fixture();root["nodes"].as_array_mut().unwrap().push(json!({"id":"secondAbs","op":"math.abs@1","inputs":{"x":{"node":"absolute","port":"out"}}}));root["outputs"][0]["source"]=json!({"node":"secondAbs","port":"out"});
    let raw=root.to_string();let command=json!({"kind":"extractModule","nodeIds":["number","secondAbs"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Nonconvex cut","callId":"call","position":[0,0]});
    let err=transform_edit(&raw,command,&[]).unwrap_err();assert_eq!(err.code,"PCS_EDIT_INVALID");assert!(transform_pixels(&raw,&[]).len()>0);
}


#[test]fn visibility_changes_keep_computation_but_change_public_interface(){
    let raw=transform_fixture().to_string();let receipt=transform_edit(&raw,json!({"kind":"setParameterVisibility","paramId":"amount","public":false}),&[]).unwrap();
    assert_eq!(receipt.effective_before_sha256,receipt.effective_after_sha256);let d=doc(&receipt.document_json);assert_eq!(d["parameters"][0]["visibility"],"internal");
    let revision=transform_revision(d,"Internal");assert!(revision.composite_interface().unwrap().parameters.is_empty());
    let public=transform_edit(&receipt.document_json,json!({"kind":"setParameterVisibility","paramId":"amount","public":true}),&[]).unwrap();assert_eq!(public.effective_after_sha256,receipt.effective_before_sha256);
}

#[test]fn atomic_wire_origin_insert_keeps_existing_outputs_and_rejects_mismatch(){
    let command=json!({"kind":"insertControl","nodeId":"fresh","op":"control.length@1","position":[10,20],"connectFrom":{"sourceNodeId":"radius","sourcePortId":"out","targetPortId":"value"}});
    let receipt=edit(OUTLINE,command.clone()).unwrap();let next=doc(&receipt.document_json);
    assert_eq!(node(&next,"fresh")["inputs"]["value"]["control"]["source"]["nodeId"],"radius");
    assert_eq!(receipt.effective_before_sha256,receipt.effective_after_sha256);
    assert_eq!(next["outputs"],doc(OUTLINE)["outputs"]);
    let mut invalid=command;invalid["op"]=json!("control.number@1");assert!(edit(OUTLINE,invalid).is_err());
    let field=edit(OUTLINE,json!({"kind":"insertSpatial","nodeId":"fresh","op":"shape2.coverage@1","position":[10,20],"connectFrom":{"sourceNodeId":"inner","sourcePortId":"shape","targetPortId":"shape"}})).unwrap();
    assert_eq!(node(&doc(&field.document_json),"fresh")["inputs"]["shape"]["node"],"inner");
}

#[test]fn cross_document_paste_clones_controls_and_parameters_without_aliasing(){
    let mut source=doc(RECT);source["presentation"]=json!({"nodePositions":{"rect":[10,20],"circle":[100,40]},"nodeLabels":{"rect":"Rectangle"}});
    let mut target=doc(RECT);target["id"]=json!("other");
    let raw=target.to_string();let receipt=edit(&raw,json!({"kind":"pasteSelection","sourceRecipe":source,"nodeIds":{"rect":"rectB","circle":"circleB"},"position":[500,300]})).unwrap();
    let next=doc(&receipt.document_json);let s=&node(&next,"circleB")["inputs"]["radiusMm"]["control"]["source"];
    assert_eq!(s["ast"],node(&source,"circle")["inputs"]["radiusMm"]["control"]["source"]["ast"]);
    assert_eq!(s["refs"]["h"]["nodeId"],"rectB");let margin=s["refs"]["m"]["paramId"].as_str().unwrap();assert_ne!(margin,"margin");
    assert!(next["parameters"].as_array().unwrap().iter().any(|p|p["id"]==margin&&p["visibility"]=="internal"));
    assert_eq!(next["presentation"]["nodePositions"]["rectB"],json!([500.0,300.0]));assert_eq!(next["presentation"]["nodeLabels"]["rectB"],"Rectangle");
    assert_eq!(target["outputs"],next["outputs"]);assert_eq!(receipt.effective_before_sha256,receipt.effective_after_sha256);
    assert!(receipt.retained_references.is_empty());
    // Same-named nodes in the destination must never satisfy foreign links.
    assert!(edit(&raw,json!({"kind":"pasteSelection","sourceRecipe":source,"nodeIds":{"circle":"fresh"},"position":[0,0]})).is_err());
    assert!(edit(&raw,json!({"kind":"pasteSelection","sourceRecipe":source,"nodeIds":{"rect":"rect"},"position":[0,0]})).is_err());
    let mut wrong=source.clone();wrong["tile"]["boundary"]=json!("wrap");assert!(edit(&raw,json!({"kind":"pasteSelection","sourceRecipe":wrong,"nodeIds":{"rect":"fresh"},"position":[0,0]})).is_err());
}

#[test]fn nested_unseeded_transform_preserves_exact_leaf_pin(){
    let mut child=transform_fixture();child["id"]=json!("graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");let leaf=transform_revision(child,"Leaf");let leaf_key=leaf.key().to_owned();let leaves=[leaf.clone()];
    let raw=transform_fixture().to_string();let inserted=transform_edit(&raw,json!({"kind":"insertModule","nodeId":"one","revisionKey":leaf_key,"position":[0,0]}),&leaves).unwrap();
    let linked=transform_edit(&inserted.document_json,json!({"kind":"connectSpatial","nodeId":"result","portId":"source","sourceNodeId":"one","sourcePortId":"result"}),&leaves).unwrap();
    let mut command=json!({"kind":"extractModule","nodeIds":["one"],"moduleId":"graph_cccccccccccccccccccccccccccccccc","name":"Nested","callId":"wrapper","position":[100,0]});
    let proposal=transform_edit(&linked.document_json,command.clone(),&leaves).unwrap();let extracted=proposal.extracted_module.unwrap();let wrapper=transform_revision(extracted["recipe"].clone(),"Nested");assert_eq!(wrapper.key(),extracted["revisionKey"].as_str().unwrap());assert_eq!(extracted["recipe"]["dependencies"].as_object().unwrap().len(),1);
    command["revisionKey"]=json!(wrapper.key());let revisions=[leaf,wrapper];let replaced=transform_edit(&linked.document_json,command,&revisions).unwrap();
    let expanded=transform_edit(&replaced.document_json,json!({"kind":"expandModule","nodeId":"wrapper"}),&revisions).unwrap();let result=doc(&expanded.document_json);
    assert_eq!(result["dependencies"].as_object().unwrap().len(),1);assert!(result["dependencies"].as_object().unwrap().values().any(|d|d["ref"]==revisions[0].local_pin()));
    assert_eq!(transform_pixels(&linked.document_json,&leaves),transform_pixels(&replaced.document_json,&revisions));assert_eq!(transform_pixels(&linked.document_json,&leaves),transform_pixels(&expanded.document_json,&leaves));
}

#[test]fn reverse_wire_insert_retains_local_and_checks_exact_port(){
    let original=doc(OUTLINE);
    let command=json!({"kind":"insertControl","nodeId":"fresh","op":"control.length@1","position":[-100,20],"connectTo":{"targetNodeId":"inner","targetPortId":"radiusMm","sourcePortId":"out"}});
    let receipt=edit(OUTLINE,command.clone()).unwrap();let next=doc(&receipt.document_json);
    let c=&node(&next,"inner")["inputs"]["radiusMm"]["control"];
    assert_eq!(c["source"]["nodeId"],"fresh");assert_eq!(c["local"],node(&original,"inner")["inputs"]["radiusMm"]["control"]["local"]);
    let mut wrong=command.clone();wrong["op"]=json!("control.number@1");assert!(edit(OUTLINE,wrong).is_err());
    let mut both=command;both["connectFrom"]=json!({"sourceNodeId":"radius","sourcePortId":"out","targetPortId":"value"});assert!(edit(OUTLINE,both).is_err());
    let field=edit(OUTLINE,json!({"kind":"insertSpatial","nodeId":"fresh","op":"shape2.circle@1","position":[-100,20],"connectTo":{"targetNodeId":"result","targetPortId":"source","sourcePortId":"mask"}})).unwrap();
    assert_eq!(doc(&field.document_json)["outputs"][0]["source"]["node"],"fresh");
}

#[test]fn reverse_wire_insert_exact_module_and_direct_uniform_output(){
    let mut child=transform_fixture();child["id"]=json!("graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    let revision=transform_revision(child,"Source");let key=revision.key().to_owned();let raw=transform_fixture().to_string();
    let command=json!({"kind":"insertModule","nodeId":"fresh","revisionKey":key,"position":[-100,20],"connectTo":{"targetNodeId":"absolute","targetPortId":"x","sourcePortId":"result"}});
    assert!(transform_edit(&raw,command.clone(),&[]).is_err());
    let receipt=transform_edit(&raw,command,&[revision]).unwrap();let next=doc(&receipt.document_json);
    assert_eq!(node(&next,"absolute")["inputs"]["x"]["node"],"fresh");
    let direct=edit(&raw,json!({"kind":"insertControl","nodeId":"value2","op":"control.number@1","position":[-100,20],"connectTo":{"targetNodeId":"result","targetPortId":"source","sourcePortId":"out"}})).unwrap();
    assert_eq!(doc(&direct.document_json)["outputs"][0]["source"]["node"],"value2");
}

// PCS05: industrial panel with public dimensions and local mounting-hole control.
// Real immutable revision readback, independently edited calls, lossless local Expand.
#[test]fn composite_industrial_panel_extract_and_independent_instances(){
    let raw=include_str!("../../../resources/pcs_candidates/COMPOSITE_INDUSTRIAL_PANEL.json");
    let root=doc(raw);let ids=root["nodes"].as_array().unwrap().iter().map(|n|n["id"].as_str().unwrap()).collect::<Vec<_>>();
    let mut command=json!({"kind":"extractModule","nodeIds":ids,"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Industrial Panel","callId":"panelCall","position":[0,0]});
    let proposal=transform_edit(raw,command.clone(),&[]).unwrap();assert_eq!(proposal.document_json,raw);
    let proposed=proposal.extracted_module.unwrap();let revision=transform_revision(proposed["recipe"].clone(),"Industrial Panel");assert_eq!(proposed["revisionKey"],revision.key());
    let params=revision.composite_interface().unwrap().parameters;
    assert_eq!(params.len(),2);assert!(params.iter().all(|p|matches!(p["id"].as_str(),Some("width"|"height"))));
    command["revisionKey"]=json!(revision.key());assert!(transform_edit(raw,command.clone(),&[]).is_err());
    let revisions=[revision];let replaced=transform_edit(raw,command,&revisions).unwrap();
    assert_eq!(transform_pixels(raw,&[]),transform_pixels(&replaced.document_json,&revisions));
    let edited=transform_edit(&replaced.document_json,json!({"kind":"setParameterDefault","paramId":"width","value":70}),&revisions).unwrap();
    assert_ne!(transform_pixels(&replaced.document_json,&revisions),transform_pixels(&edited.document_json,&revisions));
    let copied=transform_edit(&replaced.document_json,json!({"kind":"copySelection","nodeIds":{"panelCall":"second"}}),&revisions).unwrap();
    let mut two=doc(&copied.document_json);
    // The second call gets local dimensions; the first retains live scene parameters.
    two["nodes"].as_array_mut().unwrap().iter_mut().find(|n|n["id"]=="second").unwrap()["inputs"]["p.width"]=json!({"control":{"local":{"kind":"literal","value":55}}});
    two["nodes"].as_array_mut().unwrap().iter_mut().find(|n|n["id"]=="second").unwrap()["inputs"]["p.height"]=json!({"control":{"local":{"kind":"literal","value":45}}});
    let mut output=two["outputs"][0].clone();output["id"]=json!("other");output["source"]=json!({"node":"second","port":"result"});two["outputs"].as_array_mut().unwrap().push(output);
    let (mut i,r)=context();i.bake.outputs.push("other".into());
    let evaluate=|raw:&str,closure:&[ResolvedPcsRecipeRevision]|{let plan=prepare_recipe_candidate_with_revisions(raw,&i,&r,closure).unwrap();crate::generate(&plan.plan,||false).unwrap().outputs.into_iter().map(|o|o.pixels.as_ref().to_vec()).collect::<Vec<_>>()};
    let before=evaluate(&two.to_string(),&revisions);assert_ne!(before[0],before[1]);
    let text=two.to_string();let expanded=prepare_recipe_edit_candidate(&text,&json!({"expectedDocumentSha256":sha256(text.as_bytes()),"command":{"kind":"expandModule","nodeId":"second"}}).to_string(),&i,&r,&revisions).unwrap();
    assert_eq!(before,evaluate(&expanded.document_json,&revisions));
    let after=doc(&expanded.document_json);assert_eq!(node(&after,"panelCall"),node(&two,"panelCall"));assert_eq!(after["dependencies"],two["dependencies"]);
}

#[test]fn s181_make_local_current_freezes_all_components_without_changing_shared_source(){
    let frozen=edit(RECT,json!({"kind":"makeLocalCurrent","nodeId":"rect","portId":"sizeMm"})).unwrap();
    assert_eq!(frozen.effective_before_sha256,frozen.effective_after_sha256);
    let d=doc(&frozen.document_json);let c=&node(&d,"rect")["inputs"]["sizeMm"]["control"];
    assert!(c.get("source").is_none());
    let a=c["local"]["value"].as_array().unwrap();assert_eq!(a[0].as_f64(),Some(60.));assert_eq!(a[1].as_f64(),Some(45.));
    assert_eq!(d["parameters"],doc(RECT)["parameters"]);
    assert!(edit(&frozen.document_json,json!({"kind":"makeLocalCurrent","nodeId":"rect","portId":"sizeMm"})).is_err());
    let changed=edit(&frozen.document_json,json!({"kind":"setParameterDefault","paramId":"size","value":80})).unwrap();
    assert_eq!(node(&doc(&changed.document_json),"rect")["inputs"]["sizeMm"]["control"],*c);
}

#[test]fn s182_expand_live_public_binding_and_observed_input_preserve_fallback_and_future_edits(){
    let mut child=transform_fixture();child["id"]=json!("graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    for key in ["min","max"]{child["parameters"][0].as_object_mut().unwrap().remove(key);}
    let revision=transform_revision(child,"Live leaf");let revisions=[revision.clone()];
    let raw=transform_fixture().to_string();
    let a=transform_edit(&raw,json!({"kind":"insertModule","nodeId":"one","revisionKey":revision.key(),"position":[0,0]}),&revisions).unwrap();
    let b=transform_edit(&a.document_json,json!({"kind":"replaceSource","nodeId":"one","portId":"p.amount","source":{"kind":"param","paramId":"amount"}}),&revisions).unwrap();
    let c=transform_edit(&b.document_json,json!({"kind":"connectSpatial","nodeId":"result","portId":"source","sourceNodeId":"one","sourcePortId":"result"}),&revisions).unwrap();
    // Observe the module input from outside its scope, using a distinct typed Input reference.
    let d=transform_edit(&c.document_json,json!({"kind":"replaceSource","nodeId":"number","portId":"value","source":{"kind":"input","nodeId":"one","portId":"p.amount"}}),&revisions).unwrap();
    let expanded=transform_edit(&d.document_json,json!({"kind":"expandModule","nodeId":"one"}),&revisions).unwrap();
    let after=doc(&expanded.document_json);
    let alias=after["nodes"].as_array().unwrap().iter().find(|n|n["id"].as_str().unwrap_or("").starts_with("a_")).unwrap();
    let alias_id=alias["id"].as_str().unwrap();
    assert_eq!(alias["inputs"]["value"]["control"]["source"]["paramId"],"amount");
    // S188 preserves DEFAULT mode as well as the exact fallback value.
    assert_eq!(alias["inputs"]["value"]["control"]["local"],json!({"kind":"default"}));
    assert_eq!(alias["valueDescriptor"],json!({"default":0.25}));
    assert_eq!(node(&after,"number")["inputs"]["value"]["control"]["source"],json!({"kind":"input","nodeId":alias_id,"portId":"value"}));
    assert!(after["dependencies"].as_object().unwrap().is_empty());
    assert_eq!(transform_pixels(&d.document_json,&revisions),transform_pixels(&expanded.document_json,&[]));
    let change=json!({"kind":"setParameterDefault","paramId":"amount","value":0.75});
    let before_change=transform_edit(&d.document_json,change.clone(),&revisions).unwrap();
    let after_change=transform_edit(&expanded.document_json,change,&[]).unwrap();
    assert_eq!(transform_pixels(&before_change.document_json,&revisions),transform_pixels(&after_change.document_json,&[]));
    assert_ne!(transform_pixels(&expanded.document_json,&[]),transform_pixels(&after_change.document_json,&[]));
    let detach=transform_edit(&after_change.document_json,json!({"kind":"disconnect","nodeId":alias_id,"portId":"value"}),&[]).unwrap();
    assert_eq!(transform_pixels(&detach.document_json,&[]),transform_pixels(&expanded.document_json,&[]));
}

#[test]fn s182_expand_live_nested_binding_preserves_exact_leaf_and_future_parent_changes(){
    let mut child=transform_fixture();child["id"]=json!("graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    for key in ["min","max"]{child["parameters"][0].as_object_mut().unwrap().remove(key);}
    let leaf=transform_revision(child,"Leaf");let leaves=[leaf.clone()];
    let mut root=transform_fixture();for key in ["min","max"]{root["parameters"][0].as_object_mut().unwrap().remove(key);}
    let a=transform_edit(&root.to_string(),json!({"kind":"insertModule","nodeId":"one","revisionKey":leaf.key(),"position":[0,0]}),&leaves).unwrap();
    let b=transform_edit(&a.document_json,json!({"kind":"replaceSource","nodeId":"one","portId":"p.amount","source":{"kind":"param","paramId":"amount"}}),&leaves).unwrap();
    let c=transform_edit(&b.document_json,json!({"kind":"connectSpatial","nodeId":"result","portId":"source","sourceNodeId":"one","sourcePortId":"result"}),&leaves).unwrap();
    let mut extract=json!({"kind":"extractModule","nodeIds":["one"],"moduleId":"graph_cccccccccccccccccccccccccccccccc","name":"Outer","callId":"wrapper","position":[0,0]});
    let proposal=transform_edit(&c.document_json,extract.clone(),&leaves).unwrap().extracted_module.unwrap();
    let wrapper=transform_revision(proposal["recipe"].clone(),"Outer");extract["revisionKey"]=json!(wrapper.key());let revisions=[leaf,wrapper];
    let nested=transform_edit(&c.document_json,extract,&revisions).unwrap();
    let exp=transform_edit(&nested.document_json,json!({"kind":"expandModule","nodeId":"wrapper"}),&revisions).unwrap();
    let d=doc(&exp.document_json);assert_eq!(d["dependencies"].as_object().unwrap().len(),1);
    assert!(d["dependencies"].as_object().unwrap().values().any(|v|v["ref"]==revisions[0].local_pin()));
    let nested_id=d["nodes"].as_array().unwrap().iter().find(|n|n["op"]==crate::COMPOSITE_CALL).unwrap()["id"].as_str().unwrap();
    let flat=transform_edit(&exp.document_json,json!({"kind":"expandModule","nodeId":nested_id}),&leaves).unwrap();
    assert!(doc(&flat.document_json)["dependencies"].as_object().unwrap().is_empty());
    let change=json!({"kind":"setParameterDefault","paramId":"amount","value":0.8});
    let nested_change=transform_edit(&nested.document_json,change.clone(),&revisions).unwrap();
    let flat_change=transform_edit(&flat.document_json,change,&[]).unwrap();
    assert_eq!(transform_pixels(&nested.document_json,&revisions),transform_pixels(&flat.document_json,&[]));
    assert_eq!(transform_pixels(&nested_change.document_json,&revisions),transform_pixels(&flat_change.document_json,&[]));
}

#[test]fn s182_expand_live_expression_preserves_ast_and_future_driver_edits(){
    let mut child=transform_fixture();child["id"]=json!("graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    for key in ["min","max"]{child["parameters"][0].as_object_mut().unwrap().remove(key);}
    let revision=transform_revision(child,"Expression leaf");let revisions=[revision.clone()];
    let a=transform_edit(&transform_fixture().to_string(),json!({"kind":"insertModule","nodeId":"one","revisionKey":revision.key(),"position":[0,0]}),&revisions).unwrap();
    let source=json!({"kind":"expr","language":"rw.quantity.ast/1","ast":{"op":"add","args":[{"input":"left"},{"input":"right"}]},"refs":{"left":{"kind":"param","paramId":"amount"},"right":{"kind":"param","paramId":"amount"}}});
    let b=transform_edit(&a.document_json,json!({"kind":"replaceSource","nodeId":"one","portId":"p.amount","source":source}),&revisions).unwrap();
    let c=transform_edit(&b.document_json,json!({"kind":"connectSpatial","nodeId":"result","portId":"source","sourceNodeId":"one","sourcePortId":"result"}),&revisions).unwrap();
    let expanded=transform_edit(&c.document_json,json!({"kind":"expandModule","nodeId":"one"}),&revisions).unwrap();
    let after=doc(&expanded.document_json);
    let alias=after["nodes"].as_array().unwrap().iter().find(|n|n["id"].as_str().unwrap_or("").starts_with("a_")).unwrap();
    assert_eq!(alias["inputs"]["value"]["control"]["source"],source);
    assert_eq!(transform_pixels(&c.document_json,&revisions),transform_pixels(&expanded.document_json,&[]));
    let change=json!({"kind":"setParameterDefault","paramId":"amount","value":0.4});
    let before_change=transform_edit(&c.document_json,change.clone(),&revisions).unwrap();
    let after_change=transform_edit(&expanded.document_json,change,&[]).unwrap();
    assert_eq!(transform_pixels(&before_change.document_json,&revisions),transform_pixels(&after_change.document_json,&[]));
    assert_ne!(transform_pixels(&expanded.document_json,&[]),transform_pixels(&after_change.document_json,&[]));
}

#[test]fn s183_extract_incoming_uniform_edges_and_input_refs_remain_live_after_roundtrip(){
    let mut root=transform_fixture();
    root["nodes"].as_array_mut().unwrap().push(json!({"id":"driver","op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.125},"source":{"kind":"param","paramId":"amount"}}}}}));
    let ast=json!({"op":"add","args":[{"input":"a"},{"input":"b"}]});
    let source=json!({"kind":"expr","language":"rw.quantity.ast/1","ast":ast,"refs":{"a":{"kind":"edge","nodeId":"driver","portId":"out"},"b":{"kind":"input","nodeId":"driver","portId":"value"}}});
    root["nodes"][0]["inputs"]["value"]["control"]["source"]=source.clone();
    let raw=root.to_string();let mut command=json!({"kind":"extractModule","nodeIds":["number","absolute"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Live cut","callId":"call","position":[0,0]});
    let proposal=transform_edit(&raw,command.clone(),&[]).unwrap();assert_eq!(proposal.document_json,raw);
    let extracted=proposal.extracted_module.unwrap();let child=&extracted["recipe"];
    assert_eq!(child["parameters"].as_array().unwrap().len(),2);
    let child_control=&node(child,"number")["inputs"]["value"]["control"];
    assert_eq!(child_control["local"],root["nodes"][0]["inputs"]["value"]["control"]["local"]);
    assert_eq!(child_control["source"]["ast"],ast);
    for r in child_control["source"]["refs"].as_object().unwrap().values(){assert_eq!(r["kind"],"param");}
    let revision=transform_revision(child.clone(),"Live cut");assert_eq!(extracted["revisionKey"],revision.key());command["revisionKey"]=json!(revision.key());let revisions=[revision];
    let stale=transform_edit(&raw,json!({"kind":"setParameterDefault","paramId":"amount","value":0.6}),&[]).unwrap();
    assert!(transform_edit(&stale.document_json,command.clone(),&revisions).is_err());
    let replaced=transform_edit(&raw,command,&revisions).unwrap();let next=doc(&replaced.document_json);
    let sources=node(&next,"call")["inputs"].as_object().unwrap().values().filter_map(|v|v.get("control")?.get("source")).collect::<Vec<_>>();
    assert!(sources.contains(&&source["refs"]["a"]));assert!(sources.contains(&&source["refs"]["b"]));
    let flat=transform_edit(&replaced.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();
    assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&replaced.document_json,&revisions));assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&flat.document_json,&[]));
    let change=json!({"kind":"setParameterDefault","paramId":"amount","value":0.4});
    let a=transform_edit(&raw,change.clone(),&[]).unwrap();let b=transform_edit(&replaced.document_json,change.clone(),&revisions).unwrap();let c=transform_edit(&flat.document_json,change,&[]).unwrap();
    assert_eq!(transform_pixels(&a.document_json,&[]),transform_pixels(&b.document_json,&revisions));assert_eq!(transform_pixels(&a.document_json,&[]),transform_pixels(&c.document_json,&[]));assert_ne!(transform_pixels(&a.document_json,&[]),transform_pixels(&raw,&[]));
}

#[test]fn s183_expand_direct_uniform_arithmetic_output_preserves_field_consumers_and_live_driver(){
    let mut child=transform_fixture();child["id"]=json!("graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    for k in ["min","max"]{child["parameters"][0].as_object_mut().unwrap().remove(k);}
    child["nodes"]=json!([{"id":"sum","op":"control.add.scalar@1","inputs":{"a":{"control":{"local":{"kind":"literal","value":0.125},"source":{"kind":"param","paramId":"amount"}}},"b":{"control":{"local":{"kind":"literal","value":0.125}}}}}]);
    child["outputs"][0]["source"]=json!({"node":"sum","port":"out"});
    let revision=transform_revision(child,"Arithmetic leaf");let revisions=[revision.clone()];let root=transform_fixture();
    let a=transform_edit(&root.to_string(),json!({"kind":"insertModule","nodeId":"one","revisionKey":revision.key(),"position":[0,0]}),&revisions).unwrap();
    let b=transform_edit(&a.document_json,json!({"kind":"replaceSource","nodeId":"one","portId":"p.amount","source":{"kind":"param","paramId":"amount"}}),&revisions).unwrap();
    let c=transform_edit(&b.document_json,json!({"kind":"connectSpatial","nodeId":"absolute","portId":"x","sourceNodeId":"one","sourcePortId":"result"}),&revisions).unwrap();
    let d=transform_edit(&c.document_json,json!({"kind":"insertOutput","outputId":"direct","semantic":"data","encoding":"data8.r","sourceNodeId":"one","sourcePortId":"result"}),&revisions).unwrap();
    let flat=transform_edit(&d.document_json,json!({"kind":"expandModule","nodeId":"one"}),&revisions).unwrap();let after=doc(&flat.document_json);
    let bridges=after["nodes"].as_array().unwrap().iter().filter(|n|n["id"].as_str().unwrap_or("").starts_with("u_")).collect::<Vec<_>>();assert_eq!(bridges.len(),1);
    assert_eq!(bridges[0]["op"],"control.number@1");assert_eq!(bridges[0]["inputs"]["value"]["control"]["source"]["kind"],"edge");
    assert_eq!(node(&after,"absolute")["inputs"]["x"]["node"],bridges[0]["id"]);assert_eq!(after["outputs"][1]["source"]["node"],bridges[0]["id"]);
    let eval=|raw:&str,revisions:&[ResolvedPcsRecipeRevision]|{let (mut i,r)=context();i.bake.outputs=vec!["result".into(),"direct".into()];let p=prepare_recipe_candidate_with_revisions(raw,&i,&r,revisions).unwrap();crate::generate(&p.plan,||false).unwrap().outputs.into_iter().map(|o|o.pixels.as_ref().to_vec()).collect::<Vec<_>>()};
    assert_eq!(eval(&d.document_json,&revisions),eval(&flat.document_json,&[]));
    let change=json!({"kind":"setParameterDefault","paramId":"amount","value":0.5});let orig=transform_edit(&d.document_json,change.clone(),&revisions).unwrap();let exp=transform_edit(&flat.document_json,change,&[]).unwrap();
    assert_eq!(eval(&orig.document_json,&revisions),eval(&exp.document_json,&[]));assert_ne!(eval(&orig.document_json,&revisions),eval(&d.document_json,&revisions));
}

#[test]fn s183_independent_copy_in_same_document_clones_public_parameter_as_private(){
    let root=transform_fixture();let raw=root.to_string();
    let receipt=transform_edit(&raw,json!({"kind":"pasteSelection","sourceRecipe":root,"nodeIds":{"number":"numberCopy","absolute":"absoluteCopy"},"position":[500,200]}),&[]).unwrap();
    let copied=doc(&receipt.document_json);let original=doc(&raw);assert_eq!(copied["outputs"],original["outputs"]);
    let p=&copied["parameters"][1];let pid=p["id"].as_str().unwrap();assert_ne!(pid,"amount");assert_eq!(p["visibility"],"internal");assert_eq!(p["default"],0.25);
    assert_eq!(node(&copied,"numberCopy")["inputs"]["value"]["control"]["source"]["paramId"],pid);
    assert_eq!(node(&copied,"number"),node(&original,"number"));
    let changed=transform_edit(&receipt.document_json,json!({"kind":"setParameterDefault","paramId":pid,"value":0.8}),&[]).unwrap();
    assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&changed.document_json,&[]));
    let rewired=transform_edit(&changed.document_json,json!({"kind":"connectSpatial","nodeId":"result","portId":"source","sourceNodeId":"absoluteCopy","sourcePortId":"out"}),&[]).unwrap();
    assert_ne!(transform_pixels(&raw,&[]),transform_pixels(&rewired.document_json,&[]));assert_eq!(doc(&rewired.document_json)["parameters"][0]["default"],0.25);
}

#[test]fn s185_extract_converted_field_keeps_channel_and_inner_local(){
    let mut root=transform_fixture();root["parameters"]=json!([]);
    root["nodes"]=json!([{"id":"color","op":"control.color@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":[0.2,0.4,0.8]}}}}},{"id":"add","op":"math.add@1","inputs":{"a":{"node":"color","port":"field","conversion":{"policy":"colorValue@1","channel":"g"},"local":{"value":0.125}},"b":{"value":0.1}}}]);
    root["outputs"][0]["source"]=json!({"node":"add","port":"out"});let raw=root.to_string();
    let mut command=json!({"kind":"extractModule","nodeIds":["add"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Converted cut","callId":"call","position":[0,0]});
    let proposal=transform_edit(&raw,command.clone(),&[]).unwrap();let extraction=proposal.extracted_module.unwrap();let child=&extraction["recipe"];
    let input=&child["compositeInputs"][0];assert_eq!(input["type"],"F.float");assert_eq!(node(child,"add")["inputs"]["a"],node(&root,"add")["inputs"]["a"]);
    let port=format!("f.{}",input["id"].as_str().unwrap());let revision=transform_revision(child.clone(),"Converted cut");command["revisionKey"]=json!(revision.key());let revisions=[revision];
    let replaced=transform_edit(&raw,command,&revisions).unwrap();let next=doc(&replaced.document_json);
    assert_eq!(node(&next,"call")["inputs"][port.as_str()],json!({"node":"color","port":"field","conversion":{"policy":"colorValue@1","channel":"g"}}));
    let baseline=transform_pixels(&raw,&[]);assert_eq!(baseline,transform_pixels(&replaced.document_json,&revisions));assert!((baseline[0][0]-0.5).abs()<1e-6);
    let changed=transform_edit(&replaced.document_json,json!({"kind":"setLocal","nodeId":"color","portId":"value","local":{"kind":"literal","value":[0.1,0.7,0.9]}}),&revisions).unwrap();
    assert!((transform_pixels(&changed.document_json,&revisions)[0][0]-0.8).abs()<1e-6);
    let detached=transform_edit(&changed.document_json,json!({"kind":"disconnectSpatial","nodeId":"call","portId":port}),&revisions).unwrap();assert_eq!(baseline,transform_pixels(&detached.document_json,&revisions));
    let expanded=transform_edit(&detached.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();assert_eq!(baseline,transform_pixels(&expanded.document_json,&revisions));
    let flat=doc(&expanded.document_json);let add=flat["nodes"].as_array().unwrap().iter().find(|n|n["op"]=="math.add@1").unwrap();assert_eq!(add["inputs"]["a"]["local"],json!({"value":0.125}));
    let local=transform_edit(&expanded.document_json,json!({"kind":"disconnectSpatial","nodeId":add["id"],"portId":"a"}),&revisions).unwrap();assert!((transform_pixels(&local.document_json,&revisions)[0][0]-0.225).abs()<1e-6);
}
#[test]fn s185_raw_uv_export_has_editable_diagnostic_and_roundtrip(){
    let mut root=transform_fixture();root["parameters"]=json!([]);root["nodes"]=json!([{"id":"uv","op":"coord.uv@1","inputs":{}},{"id":"split","op":"coord.split@1","inputs":{"uv":{"node":"uv","port":"out"}}}]);root["outputs"][0]["source"]=json!({"node":"split","port":"u"});let raw=root.to_string();
    let mut command=json!({"kind":"extractModule","nodeIds":["uv"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"UV cut","callId":"call","position":[0,0]});
    let p=transform_edit(&raw,command.clone(),&[]).unwrap().extracted_module.unwrap();let child=&p["recipe"];
    assert_eq!(child["compositeExports"][0]["type"],"F.vec2");assert_eq!(child["compositeExports"][0]["source"],json!({"node":"uv","port":"out"}));assert_eq!(child["outputs"][0]["semantic"],"packedData");assert_eq!(child["nodes"].as_array().unwrap().len(),4);
    let revision=transform_revision(child.clone(),"UV cut");command["revisionKey"]=json!(revision.key());let revisions=[revision];let replaced=transform_edit(&raw,command,&revisions).unwrap();assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&replaced.document_json,&revisions));
    let expanded=transform_edit(&replaced.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&expanded.document_json,&revisions));assert_eq!(doc(&expanded.document_json)["outputs"].as_array().unwrap().len(),1);
}
#[test]fn s185_raw_shape_and_physical_height_use_typed_preview(){
    let mut shape=transform_fixture();shape["parameters"]=json!([]);shape["nodes"]=json!([{"id":"circle","op":"shape2.circle@1","inputs":{"centerMm":{"control":{"local":{"kind":"default"}}},"radiusMm":{"control":{"local":{"kind":"default"}}}}},{"id":"coverage","op":"shape2.coverage@1","inputs":{"shape":{"node":"circle","port":"shape"}}}]);shape["outputs"][0]=json!({"id":"result","semantic":"mask","encoding":"data8.r","source":{"node":"coverage","port":"mask"}});
    let mut height=transform_fixture();height["nodes"]=json!([height["nodes"][0].clone(),{"id":"physical","op":"height.fromScalar@1","inputs":{"source":{"node":"number","port":"field"},"amplitudeMm":{"control":{"local":{"kind":"default"}}},"baseMm":{"control":{"local":{"kind":"default"}}}}},{"id":"normal","op":"height.normal@1","inputs":{"height":{"node":"physical","port":"height"}}}]);height["outputs"][0]=json!({"id":"result","semantic":"normalTS","encoding":"normal8.rgb","source":{"node":"normal","port":"out"}});
    for (root,selected,ty,semantic) in [(shape,"circle","S.shape2","mask"),(height,"physical","F.height","normalTS")]{
        let raw=root.to_string();let mut command=json!({"kind":"extractModule","nodeIds":[selected],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Typed cut","callId":"call","position":[0,0]});
        let p=transform_edit(&raw,command.clone(),&[]).unwrap().extracted_module.unwrap();let child=&p["recipe"];assert_eq!(child["compositeExports"][0]["type"],ty);assert_eq!(child["outputs"][0]["semantic"],semantic);
        let revision=transform_revision(child.clone(),"Typed cut");command["revisionKey"]=json!(revision.key());let revisions=[revision];let replaced=transform_edit(&raw,command,&revisions).unwrap();assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&replaced.document_json,&revisions));
    }
}
#[test]fn s185_interface_rename_preserves_endpoint_and_old_revision(){
    let mut root=transform_fixture();root["compositeInputs"]=json!([{"id":"inputA","type":"F.float","target":{"node":"absolute","port":"x"}}]);root["compositeExports"]=json!([{"id":"rawA","type":"F.float","source":{"node":"absolute","port":"out"}}]);let raw=root.to_string();
    let old=transform_revision(root.clone(),"Original");let renamed=transform_edit(&raw,json!({"kind":"renameInterface","direction":"input","portId":"inputA","newPortId":"signal"}),&[]).unwrap();let result=transform_edit(&renamed.document_json,json!({"kind":"renameInterface","direction":"export","portId":"rawA","newPortId":"signalOut"}),&[]).unwrap();let next=doc(&result.document_json);
    assert_eq!(next["nodes"],root["nodes"]);assert_eq!(next["compositeInputs"][0]["target"],root["compositeInputs"][0]["target"]);assert_eq!(next["compositeExports"][0]["source"],root["compositeExports"][0]["source"]);assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&result.document_json,&[]));
    let new=transform_revision(next,"Original");assert_ne!(old.key(),new.key());assert!(old.composite_interface().unwrap().inputs.iter().any(|p|p.id=="f.inputA"));assert!(new.composite_interface().unwrap().inputs.iter().any(|p|p.id=="f.signal"));
    assert!(transform_edit(&result.document_json,json!({"kind":"renameInterface","direction":"export","portId":"signalOut","newPortId":"result"}),&[]).is_err());
}

#[test]fn s186_parent_export_survives_nested_extract_expand_and_remains_typed(){
    let mut root=transform_fixture();
    // One source is shared by the graph and an export; the other is raw-only.
    for key in ["min","max"]{root["parameters"][0].as_object_mut().unwrap().remove(key);}
    root["nodes"].as_array_mut().unwrap().push(json!({"id":"hidden","op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.75}}}}}));
    root["compositeExports"]=json!([{"id":"rawSignal","type":"F.float","source":{"node":"number","port":"field"}},{"id":"hiddenSignal","type":"F.float","source":{"node":"hidden","port":"field"}}]);
    root["outputs"][0]["source"]=json!({"node":"absolute","port":"out"});
    let raw=root.to_string();let mut command=json!({"kind":"extractModule","nodeIds":["number","hidden"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Export leaf","callId":"call","position":[0,0]});
    let proposal=transform_edit(&raw,command.clone(),&[]).unwrap().extracted_module.unwrap();
    let revision=transform_revision(proposal["recipe"].clone(),"Export leaf");command["revisionKey"]=json!(revision.key());let revisions=[revision];
    let replaced=transform_edit(&raw,command,&revisions).unwrap();let next=doc(&replaced.document_json);
    assert_eq!(next["compositeExports"][0]["id"],"rawSignal");assert_eq!(next["compositeExports"][0]["type"],"F.float");
    assert_eq!(next["compositeExports"][0]["source"],node(&next,"absolute")["inputs"]["x"]);
    assert_eq!(next["compositeExports"][1]["id"],"hiddenSignal");
    assert_eq!(next["outputs"].as_array().unwrap().len(),1);
    // Unbounded scalar descriptor has an exact live Value alias on Expand.
    let expanded=transform_edit(&replaced.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();let flat=doc(&expanded.document_json);
    assert_eq!(flat["compositeExports"][0]["id"],"rawSignal");assert_eq!(flat["compositeExports"][0]["type"],"F.float");
    assert_eq!(flat["compositeExports"][0]["source"],node(&flat,"absolute")["inputs"]["x"]);
    assert_eq!(flat["compositeExports"][1]["id"],"hiddenSignal");
    assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&expanded.document_json,&[]));
    let change=json!({"kind":"setParameterDefault","paramId":"amount","value":0.6});
    let a=transform_edit(&raw,change.clone(),&[]).unwrap();let b=transform_edit(&expanded.document_json,change,&[]).unwrap();
    assert_eq!(transform_pixels(&a.document_json,&[]),transform_pixels(&b.document_json,&[]));
    assert_ne!(transform_pixels(&raw,&[]),transform_pixels(&b.document_json,&[]));
}
#[test]fn s186_parent_field_input_forwarding_preserves_live_outer_override_and_fallback(){
    let mut parent=transform_fixture();parent["compositeInputs"]=json!([{"id":"signal","type":"F.float","target":{"node":"absolute","port":"x"}}]);
    parent["compositeExports"]=json!([{"id":"rawSignal","type":"F.float","source":{"node":"absolute","port":"out"}}]);let raw=parent.to_string();
    let mut command=json!({"kind":"extractModule","nodeIds":["absolute"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Nested field","callId":"call","position":[0,0]});
    let proposal=transform_edit(&raw,command.clone(),&[]).unwrap().extracted_module.unwrap();let leaf=transform_revision(proposal["recipe"].clone(),"Nested field");
    command["revisionKey"]=json!(leaf.key());let replaced=transform_edit(&raw,command,&[leaf.clone()]).unwrap();let next=doc(&replaced.document_json);
    assert_eq!(next["compositeInputs"][0]["id"],"signal");assert_eq!(next["compositeInputs"][0]["type"],"F.float");assert_eq!(next["compositeInputs"][0]["target"]["node"],"call");
    let port=next["compositeInputs"][0]["target"]["port"].as_str().unwrap();assert_eq!(node(&next,"call")["inputs"][port],json!({"node":"number","port":"field"}));
    assert_eq!(next["compositeExports"][0]["id"],"rawSignal");
    let old=transform_revision(parent,"Parent before");let new=transform_revision(next,"Parent after");
    let eval=|revision:&ResolvedPcsRecipeRevision,revisions:&[ResolvedPcsRecipeRevision],connected:bool,value:f64|{
        let mut outer=transform_fixture();outer["id"]=json!("graph_cccccccccccccccccccccccccccccccc");outer["parameters"][0]["default"]=json!(value);
        outer["dependencies"]=json!({"dep":{"kind":"RECIPE","ref":revision.local_pin()}});
        let mut inputs=json!({"recipe":{"dependency":"dep"},"p.amount":{"control":{"local":{"kind":"default"}}}});
        if connected{inputs["f.signal"]=json!({"node":"number","port":"field"});}
        outer["nodes"].as_array_mut().unwrap().push(json!({"id":"outerCall","op":crate::COMPOSITE_CALL,"inputs":inputs}));
        outer["outputs"][0]["source"]=json!({"node":"outerCall","port":"rawSignal"});
        transform_pixels(&outer.to_string(),revisions)
    };
    for (connected,value,expected) in [(true,0.75,0.75f32),(true,0.5,0.5),(false,0.75,0.25)]{
        let a=eval(&old,&[old.clone()],connected,value);let b=eval(&new,&[new.clone(),leaf.clone()],connected,value);
        assert_eq!(a,b);assert!((a[0][0]-expected).abs()<1e-6);
    }
    let expanded=transform_edit(&replaced.document_json,json!({"kind":"expandModule","nodeId":"call"}),&[leaf]).unwrap();
    let flat=doc(&expanded.document_json);assert_eq!(flat["compositeInputs"][0]["id"],"signal");assert_ne!(flat["compositeInputs"][0]["target"]["node"],"call");
    let expanded_revision=transform_revision(flat,"Parent expanded");
    for (connected,value) in [(true,0.75),(false,0.75)]{assert_eq!(eval(&old,&[old.clone()],connected,value),eval(&expanded_revision,&[expanded_revision.clone()],connected,value));}
}
#[test]fn s186_parent_interface_proof_rejects_changed_unused_export_and_fallback_capture(){
    let mut root=transform_fixture();root["nodes"].as_array_mut().unwrap().push(json!({"id":"hidden","op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.75}}}}}));
    root["compositeExports"]=json!([{"id":"hiddenSignal","type":"F.float","source":{"node":"hidden","port":"field"}}]);
    let raw=root.to_string();let mut changed=root.clone();changed["nodes"][2]["inputs"]["value"]["control"]["local"]["value"]=json!(0.5);
    assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&changed.to_string(),&[]));
    let (i,r)=context();assert!(module_transform::prove_parent_interface(&raw,&changed.to_string(),&i,&r,&[],&[]).is_err());
    root["compositeInputs"]=json!([{"id":"signal","type":"F.float","target":{"node":"absolute","port":"x"}}]);
    root["nodes"].as_array_mut().unwrap().push(json!({"id":"tail","op":"math.abs@1","inputs":{"x":{"node":"absolute","port":"out"}}}));root["outputs"][0]["source"]=json!({"node":"tail","port":"out"});
    let raw=root.to_string();let cut=json!({"kind":"extractModule","nodeIds":["tail"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Bad capture","callId":"call","position":[0,0]});
    assert!(transform_edit(&raw,cut,&[]).is_err());
    let cut=json!({"kind":"extractModule","nodeIds":["number","absolute"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Lost input","callId":"call","position":[0,0]});
    assert!(transform_edit(&raw,cut,&[]).is_err());
}

#[test]fn s187_generator_rename_parameter_preserves_expression_and_live_values(){
    let mut root=transform_fixture();root["presentation"]["parameterOrder"]=json!(["amount"]);
    root["nodes"][0]["inputs"]["value"]["control"]["source"]=json!({"kind":"expr","language":"rw.quantity.ast/1","ast":{"op":"add","args":[{"input":"a"},{"input":"b"}]},"refs":{"a":{"kind":"param","paramId":"amount"},"b":{"kind":"param","paramId":"amount"}}});
    let raw=root.to_string();let renamed=transform_edit(&raw,json!({"kind":"renameParameter","paramId":"amount","newParamId":"size"}),&[]).unwrap();let next=doc(&renamed.document_json);
    assert_eq!(next["parameters"][0]["id"],"size");assert_eq!(next["presentation"]["parameterOrder"],json!(["size"]));
    let src=&next["nodes"][0]["inputs"]["value"]["control"]["source"];assert_eq!(src["refs"]["a"]["paramId"],"size");assert_eq!(src["refs"]["b"]["paramId"],"size");assert_eq!(src["ast"],root["nodes"][0]["inputs"]["value"]["control"]["source"]["ast"]);
    assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&renamed.document_json,&[]));
    let a=transform_edit(&raw,json!({"kind":"setParameterDefault","paramId":"amount","value":0.4}),&[]).unwrap();let b=transform_edit(&renamed.document_json,json!({"kind":"setParameterDefault","paramId":"size","value":0.4}),&[]).unwrap();assert_eq!(transform_pixels(&a.document_json,&[]),transform_pixels(&b.document_json,&[]));
    assert!(transform_edit(&raw,json!({"kind":"renameParameter","paramId":"amount","newParamId":"number"}),&[]).is_err());
    assert!(transform_edit(&renamed.document_json,json!({"kind":"setParameterDefault","paramId":"amount","value":0.4}),&[]).is_err());
}

#[test]fn s188_bounded_expand_expression_default_reset_and_future_rejection(){
    let mut child=transform_fixture();child["id"]=json!("graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    child["parameters"][0]["min"]=json!(0.1);child["parameters"][0]["max"]=json!(0.6);
    let revision=transform_revision(child,"Bounded expression");let revisions=[revision.clone()];
    let a=transform_edit(&transform_fixture().to_string(),json!({"kind":"insertModule","nodeId":"one","revisionKey":revision.key(),"position":[0,0]}),&revisions).unwrap();
    let source=json!({"kind":"expr","language":"rw.quantity.ast/1","ast":{"op":"add","args":[{"input":"a"},{"input":"a"}]},"refs":{"a":{"kind":"param","paramId":"amount"}}});
    let b=transform_edit(&a.document_json,json!({"kind":"replaceSource","nodeId":"one","portId":"p.amount","source":source}),&revisions).unwrap();
    let c=transform_edit(&b.document_json,json!({"kind":"connectSpatial","nodeId":"result","portId":"source","sourceNodeId":"one","sourcePortId":"result"}),&revisions).unwrap();
    let flat=transform_edit(&c.document_json,json!({"kind":"expandModule","nodeId":"one"}),&revisions).unwrap();
    let d=doc(&flat.document_json);let alias=d["nodes"].as_array().unwrap().iter().find(|n|n.get("valueDescriptor").is_some()).unwrap();let aid=id(alias).unwrap();
    assert_eq!(alias["valueDescriptor"],json!({"default":0.25,"min":0.1,"max":0.6}));
    assert_eq!(alias["inputs"]["value"]["control"]["source"],source);
    assert_eq!(transform_pixels(&c.document_json,&revisions),transform_pixels(&flat.document_json,&[]));
    let good=json!({"kind":"setParameterDefault","paramId":"amount","value":0.2});
    let x=transform_edit(&c.document_json,good.clone(),&revisions).unwrap();let y=transform_edit(&flat.document_json,good,&[]).unwrap();
    assert_eq!(transform_pixels(&x.document_json,&revisions),transform_pixels(&y.document_json,&[]));
    let bad=json!({"kind":"setParameterDefault","paramId":"amount","value":0.4});
    assert_eq!(transform_edit(&c.document_json,bad.clone(),&revisions).unwrap_err().code,"PCS_CONSTRAINT");
    assert_eq!(transform_edit(&flat.document_json,bad,&[]).unwrap_err().code,"PCS_CONSTRAINT");
    let local=transform_edit(&flat.document_json,json!({"kind":"setLocal","nodeId":aid,"portId":"value","local":{"kind":"literal","value":0.35}}),&[]).unwrap();
    let detached=transform_edit(&local.document_json,json!({"kind":"disconnect","nodeId":aid,"portId":"value"}),&[]).unwrap();
    assert!((transform_pixels(&detached.document_json,&[])[0][0]-0.35).abs()<1e-6);
    let reset=transform_edit(&detached.document_json,json!({"kind":"setLocal","nodeId":aid,"portId":"value","local":{"kind":"default"}}),&[]).unwrap();
    assert!((transform_pixels(&reset.document_json,&[])[0][0]-0.25).abs()<1e-6);
    let bad_local=json!({"kind":"setLocal","nodeId":aid,"portId":"value","local":{"kind":"literal","value":0.9}});
    assert!(transform_edit(&flat.document_json,bad_local,&[]).is_err());
}

#[test]fn s188_bounded_vector_expand_preserves_component_control_and_copy(){
    let mut child=transform_fixture();child["id"]=json!("graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
    child["parameters"]=json!([{"id":"vector","type":"U.vec2","quantity":"scalar","visibility":"public","default":[0.3,0.4],"min":[0,0.1],"max":[0.6,0.7]}]);
    child["nodes"]=json!([{"id":"vectorValue","op":"control.vector2@1","inputs":{"value":{"control":{"local":{"kind":"default"},"source":{"kind":"param","paramId":"vector"}}}}},{"id":"length","op":"vector.length2@1","inputs":{"v":{"node":"vectorValue","port":"field"}}}]);
    child["outputs"][0]["source"]=json!({"node":"length","port":"out"});
    let revision=transform_revision(child,"Bounded vector");let revisions=[revision.clone()];
    let a=transform_edit(&transform_fixture().to_string(),json!({"kind":"insertModule","nodeId":"one","revisionKey":revision.key(),"position":[0,0]}),&revisions).unwrap();
    let source=json!({"kind":"components","items":{"x":{"kind":"param","paramId":"amount"}}});
    let b=transform_edit(&a.document_json,json!({"kind":"replaceSource","nodeId":"one","portId":"p.vector","source":source}),&revisions).unwrap();
    let c=transform_edit(&b.document_json,json!({"kind":"connectSpatial","nodeId":"result","portId":"source","sourceNodeId":"one","sourcePortId":"result"}),&revisions).unwrap();
    let flat=transform_edit(&c.document_json,json!({"kind":"expandModule","nodeId":"one"}),&revisions).unwrap();
    let d=doc(&flat.document_json);let alias=d["nodes"].as_array().unwrap().iter().find(|n|n.get("valueDescriptor").is_some()).unwrap();let aid=id(alias).unwrap();
    assert_eq!(alias["valueDescriptor"],json!({"default":[0.3,0.4],"min":[0,0.1],"max":[0.6,0.7]}));
    assert_eq!(alias["inputs"]["value"]["control"]["source"],source);
    assert_eq!(transform_pixels(&c.document_json,&revisions),transform_pixels(&flat.document_json,&[]));
    let good=json!({"kind":"setParameterDefault","paramId":"amount","value":0.5});
    let x=transform_edit(&c.document_json,good.clone(),&revisions).unwrap();let y=transform_edit(&flat.document_json,good,&[]).unwrap();
    assert_eq!(transform_pixels(&x.document_json,&revisions),transform_pixels(&y.document_json,&[]));
    let bad=json!({"kind":"setParameterDefault","paramId":"amount","value":0.8});
    assert!(transform_edit(&flat.document_json,bad,&[]).is_err());
    let copy=transform_edit(&flat.document_json,json!({"kind":"pasteSelection","sourceRecipe":d.clone(),"nodeIds":{(aid.clone()):"independentAlias"},"position":[100,100]}),&[]).unwrap();
    let copy_doc=doc(&copy.document_json);let cloned=node(&copy_doc,"independentAlias");
    assert_eq!(cloned["valueDescriptor"],alias["valueDescriptor"]);
    assert_ne!(cloned["inputs"]["value"]["control"]["source"]["items"]["x"]["paramId"],"amount");
    assert_eq!(transform_pixels(&flat.document_json,&[]),transform_pixels(&copy.document_json,&[]));
}

#[test]fn s189_field_stack_order_copy_and_dormant_cycle_rejection(){
    let mut root=transform_fixture();
    for (id,value) in [("fallbackA",0.375),("fallbackB",0.625)]{root["nodes"].as_array_mut().unwrap().push(json!({"id":id,"op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":value}}}}}));}
    root["nodes"][1]["fieldFallbacks"]=json!({"x":[{"node":"fallbackA","port":"field"},{"node":"fallbackB","port":"field"}]});
    let raw=root.to_string();let pixel=transform_pixels(&raw,&[]);assert!((pixel[0][0]-0.25).abs()<1e-6);
    let drop=json!({"kind":"disconnectSpatial","nodeId":"absolute","portId":"x"});
    let a=transform_edit(&raw,drop.clone(),&[]).unwrap();assert!((transform_pixels(&a.document_json,&[])[0][0]-0.375).abs()<1e-6);
    let b=transform_edit(&a.document_json,drop,&[]).unwrap();assert!((transform_pixels(&b.document_json,&[])[0][0]-0.625).abs()<1e-6);assert!(node(&doc(&b.document_json),"absolute").get("fieldFallbacks").is_none());
    let (i,r)=context();let p=prepare_recipe_candidate_with_revisions(&raw,&i,&r,&[]).unwrap();assert_eq!(p.editor_view["fieldFallbacks"][0]["edges"],root["nodes"][1]["fieldFallbacks"]["x"]);
    assert!(transform_edit(&raw,json!({"kind":"removeSelection","ids":["fallbackB"]}),&[]).is_err());
    let copied=transform_edit(&raw,json!({"kind":"copySelection","nodeIds":{"number":"numberCopy","absolute":"absoluteCopy","fallbackA":"fallbackACopy","fallbackB":"fallbackBCopy"}}),&[]).unwrap();
    assert_eq!(node(&doc(&copied.document_json),"absoluteCopy")["fieldFallbacks"]["x"][0]["node"],"fallbackACopy");
    root["nodes"].as_array_mut().unwrap().push(json!({"id":"tail","op":"math.abs@1","inputs":{"x":{"node":"absolute","port":"out"}}}));
    root["nodes"][1]["fieldFallbacks"]["x"][0]=json!({"node":"tail","port":"out"});
    assert!(prepare_recipe_candidate_with_revisions(&root.to_string(),&i,&r,&[]).is_err());
}
#[test]fn s189_outgoing_uniform_extract_expand_preserves_live_driver_and_expression(){
    let mut root=transform_fixture();
    root["nodes"].as_array_mut().unwrap().push(json!({"id":"sum","op":"control.add.scalar@1","inputs":{"a":{"control":{"local":{"kind":"default"},"source":{"kind":"param","paramId":"amount"}}},"b":{"control":{"local":{"kind":"literal","value":0.125}}}}}));
    let ast=json!({"op":"add","args":[{"input":"a"},{"input":"b"}]});
    root["nodes"][0]["inputs"]["value"]["control"]["source"]=json!({"kind":"expr","language":"rw.quantity.ast/1","ast":ast,"refs":{"a":{"kind":"edge","nodeId":"sum","portId":"out"},"b":{"kind":"input","nodeId":"sum","portId":"b"}}});
    let raw=root.to_string();let mut command=json!({"kind":"extractModule","nodeIds":["sum"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Uniform boundary","callId":"call","position":[0,0]});
    let proposal=transform_edit(&raw,command.clone(),&[]).unwrap().extracted_module.unwrap();let child=&proposal["recipe"];
    assert_eq!(child["compositeUniformExports"].as_array().unwrap().len(),2);assert_eq!(child["outputs"].as_array().unwrap().len(),1);
    let revision=transform_revision(child.clone(),"Uniform boundary");assert_eq!(proposal["revisionKey"],revision.key());command["revisionKey"]=json!(revision.key());let revisions=[revision.clone()];
    let placed=transform_edit(&raw,command,&revisions).unwrap();let next=doc(&placed.document_json);
    let source=&node(&next,"number")["inputs"]["value"]["control"]["source"];assert_eq!(source["ast"],ast);assert_eq!(source["refs"]["a"]["nodeId"],"call");assert_eq!(source["refs"]["b"]["nodeId"],"call");
    let expanded=transform_edit(&placed.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();
    for value in [0.25,0.5]{let change=json!({"kind":"setParameterDefault","paramId":"amount","value":value});let a=transform_edit(&raw,change.clone(),&[]).unwrap();let b=transform_edit(&placed.document_json,change.clone(),&revisions).unwrap();let c=transform_edit(&expanded.document_json,change,&[]).unwrap();assert_eq!(transform_pixels(&a.document_json,&[]),transform_pixels(&b.document_json,&revisions));assert_eq!(transform_pixels(&a.document_json,&[]),transform_pixels(&c.document_json,&[]));}
    let port=source["refs"]["a"]["portId"].as_str().unwrap();let cycle=json!({"kind":"replaceSource","nodeId":"call","portId":"p.amount","source":{"kind":"edge","nodeId":"call","portId":port}});
    assert!(transform_edit(&placed.document_json,cycle,&revisions).is_err());
    let mut forged=child.clone();forged["compositeUniformExports"][0]["quantity"]=json!("length");let (i,r)=context();assert!(prepare_recipe_candidate_with_revisions(&forged.to_string(),&i,&r,&[]).is_err());
}

#[test]fn s191_extract_captures_complete_upstream_retained_closure(){
    let mut root=transform_fixture();
    for (id,value) in [("fallbackA",0.375),("fallbackB",0.625)]{root["nodes"].as_array_mut().unwrap().push(json!({"id":id,"op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":value}}}}}));}
    root["nodes"][1]["fieldFallbacks"]=json!({"x":[{"node":"fallbackA","port":"field"},{"node":"fallbackB","port":"field"}]});
    root["nodes"].as_array_mut().unwrap().push(json!({"id":"tail","op":"math.abs@1","inputs":{"x":{"node":"absolute","port":"out"}}}));
    root["outputs"][0]["source"]=json!({"node":"tail","port":"out"});
    let raw=root.to_string();let mut command=json!({"kind":"extractModule","nodeIds":["tail"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Retained upstream","callId":"call","position":[0,0]});
    let proposal=transform_edit(&raw,command.clone(),&[]).unwrap().extracted_module.unwrap();let child=&proposal["recipe"];
    assert_eq!(node(child,"absolute")["fieldFallbacks"],root["nodes"][1]["fieldFallbacks"]);
    assert_eq!(child["nodes"].as_array().unwrap().len(),5);
    let revision=transform_revision(child.clone(),"Retained upstream");assert_eq!(proposal["revisionKey"],revision.key());command["revisionKey"]=json!(revision.key());let revisions=[revision];
    let placed=transform_edit(&raw,command,&revisions).unwrap();assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&placed.document_json,&revisions));
    assert_eq!(node(&doc(&placed.document_json),"absolute")["fieldFallbacks"],root["nodes"][1]["fieldFallbacks"]);
    let parent=transform_edit(&placed.document_json,json!({"kind":"disconnectSpatial","nodeId":"absolute","portId":"x"}),&revisions).unwrap();
    assert!((transform_pixels(&parent.document_json,&revisions)[0][0]-0.375).abs()<1e-6);
    let port=format!("f.{}",child["compositeInputs"][0]["id"].as_str().unwrap());
    let detached=transform_edit(&parent.document_json,json!({"kind":"disconnectSpatial","nodeId":"call","portId":port}),&revisions).unwrap();
    assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&detached.document_json,&revisions));
    let expanded=transform_edit(&detached.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();let flat=doc(&expanded.document_json);
    let captured=flat["nodes"].as_array().unwrap().iter().find(|n|n["id"]!="absolute"&&n["op"]=="math.abs@1"&&n["fieldFallbacks"]["x"].as_array().is_some_and(|s|s.len()==2)).unwrap();
    let disconnect=json!({"kind":"disconnectSpatial","nodeId":captured["id"],"portId":"x"});
    let a=transform_edit(&expanded.document_json,disconnect.clone(),&[]).unwrap();let b=transform_edit(&a.document_json,disconnect,&[]).unwrap();
    assert!((transform_pixels(&a.document_json,&[])[0][0]-0.375).abs()<1e-6);assert!((transform_pixels(&b.document_json,&[])[0][0]-0.625).abs()<1e-6);
    // Even dormant branches may not depend on the selected region.
    let mut bad=root.clone();bad["nodes"][1]["fieldFallbacks"]["x"][0]=json!({"node":"tail","port":"out"});assert!(transform_edit(&bad.to_string(),json!({"kind":"extractModule","nodeIds":["tail"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Bad cut","callId":"call","position":[0,0]}),&[]).is_err());
}

#[test]fn s191_uniform_vector_and_rgba_modules_keep_exact_live_export_and_preview(){
    for (op,ty,quantity,value,next,semantic,encoding) in [
        ("control.vector2@1","U.vec2","scalar",json!([0.25,0.5]),json!([0.625,0.75]),"data","data8.r"),
        ("control.vector3@1","U.vec3","scalar",json!([0.25,0.5,0.75]),json!([0.625,0.375,0.125]),"packedData","data8.rgb"),
        ("control.color4@1","U.color4","linearColor",json!([0.25,0.5,0.75,0.5]),json!([0.625,0.375,0.125,0.75]),"colorAlpha","srgb8.rgba"),
    ]{
        let mut root=transform_fixture();root["parameters"]=json!([{"id":"driver","type":ty,"quantity":quantity,"visibility":"public","default":value}]);
        if ty=="U.color4"{root["parameters"][0]["unit"]=json!("linear RGBA");}
        root["nodes"]=json!([
            {"id":"producer","op":op,"inputs":{"value":{"control":{"local":{"kind":"default"},"source":{"kind":"param","paramId":"driver"}}}}},
            {"id":"consumer","op":op,"inputs":{"value":{"control":{"local":{"kind":"default"},"source":{"kind":"edge","nodeId":"producer","portId":"out"}}}}}
        ]);
        let source=if ty=="U.vec2"{root["nodes"].as_array_mut().unwrap().push(json!({"id":"split","op":"coord.split@1","inputs":{"uv":{"node":"consumer","port":"field"}}}));json!({"node":"split","port":"u"})}else{json!({"node":"consumer","port":"field"})};
        root["outputs"]=json!([{"id":"result","semantic":semantic,"encoding":encoding,"source":source}]);
        let raw=root.to_string();let mut command=json!({"kind":"extractModule","nodeIds":["producer"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Typed Uniform","callId":"call","position":[0,0]});
        let proposal=transform_edit(&raw,command.clone(),&[]).unwrap_or_else(|e|panic!("{op}: {e}")).extracted_module.unwrap();let child=&proposal["recipe"];
        assert_eq!(child["compositeUniformExports"][0]["type"],ty);assert_eq!(child["compositeUniformExports"][0]["quantity"],quantity);
        assert_eq!(child["outputs"][0]["semantic"],if ty=="U.color4"{"colorAlpha"}else{"packedData"});
        let revision=transform_revision(child.clone(),"Typed Uniform");assert_eq!(proposal["revisionKey"],revision.key());command["revisionKey"]=json!(revision.key());let revisions=[revision];
        let placed=transform_edit(&raw,command,&revisions).unwrap();let expanded=transform_edit(&placed.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();
        assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&placed.document_json,&revisions));assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&expanded.document_json,&[]));
        let change=json!({"kind":"setParameterDefault","paramId":"driver","value":next});let a=transform_edit(&raw,change.clone(),&[]).unwrap();let b=transform_edit(&placed.document_json,change.clone(),&revisions).unwrap();let c=transform_edit(&expanded.document_json,change,&[]).unwrap();
        assert_ne!(transform_pixels(&raw,&[]),transform_pixels(&a.document_json,&[]));assert_eq!(transform_pixels(&a.document_json,&[]),transform_pixels(&b.document_json,&revisions));assert_eq!(transform_pixels(&a.document_json,&[]),transform_pixels(&c.document_json,&[]));
    }
}

#[test]fn s191_every_offered_spatial_operator_enters_ordinary_native_draft(){
    let raw=transform_fixture().to_string();let (i,r)=context();let snapshot=candidate_editor_snapshot(&raw,&i,&r).unwrap();
    let offered=snapshot["editorView"]["spatialOperators"].as_array().unwrap().iter().map(|v|v.as_str().unwrap().to_owned()).collect::<BTreeSet<_>>();
    let mut expected=BTreeSet::new();let mut excluded=0;
    for op in crate::registry::describe_registry(){
        if op.id==crate::COMPOSITE_CALL||crate::authoring::retired_authoring_operator(&op.id)||op.inputs.iter().any(|p|p.ty.as_str()=="U.imageRef")||matches!(op.id.as_str(),"field.constant.float@1"|"field.constant.color3@1"){excluded+=1;continue;}
        expected.insert(op.id);
    }
    assert_eq!(excluded,17);assert_eq!(expected.len(),160);assert_eq!(offered,expected);
    for op in &offered{
        let receipt=transform_edit(&raw,json!({"kind":"insertSpatial","nodeId":"fresh","op":op,"position":[0,0]}),&[]).unwrap_or_else(|e|panic!("{op}: {e}"));
        let d=doc(&receipt.document_json);assert_eq!(node(&d,"fresh")["op"],op.as_str());assert_eq!(receipt.effective_before_sha256,receipt.effective_after_sha256,"{op}");
    }
}

// F1: every local-value Field socket enters the same ordinary native
// connection path. The table is the existing authored metadata, not a second
// port allowlist. No source type inference from numbers or port names.
#[test]fn f1_generator_broadcast_catalog_and_normal_edit(){
    let mut root=transform_fixture();
    for (id,op,value) in [("scalar","control.number@1",json!(0.5)),("rgb","control.color@1",json!([0.25,0.5,0.75])),("coverage","control.mask@1",json!(0.25))]{
        root["nodes"].as_array_mut().unwrap().push(json!({"id":id,"op":op,"inputs":{"value":{"control":{"local":{"kind":"literal","value":value}}}}}));
    }
    let raw=root.to_string();let (i,r)=context();
    let snapshot=candidate_editor_snapshot(&raw,&i,&r).unwrap();
    let catalog=snapshot["editorView"]["insertPorts"].as_array().unwrap();
    let mut counts=[0usize;3];
    for op in crate::registry::describe_registry(){for p in &op.inputs{
        let ty=p.ty.as_str();
        let Some(default)=crate::authoring::local_default(&op.id,&p.id,ty)else{continue;};
        let (index,source,storage,quantity)=match ty{"F.float"=>(0,"scalar","U.float","Scalar"),"F.color3"=>(1,"rgb","U.color3","LinearColor"),"F.mask"=>(2,"coverage","U.float","Coverage"),_=>panic!("unreviewed local field {ty}")};
        counts[index]+=1;
        let row=catalog.iter().find(|row|row["op"]==op.id.as_str()&&row["portId"]==p.id.as_str()).unwrap();
        assert_eq!(row["broadcast"],json!({"type":storage,"quantity":quantity}));
        let inserted=edit(&raw,json!({"kind":"insertSpatial","nodeId":"target","op":op.id,"position":[0,0]})).unwrap_or_else(|e|panic!("{}: {e}",op.id));
        let linked=edit(&inserted.document_json,json!({"kind":"connectSpatial","nodeId":"target","portId":p.id,"sourceNodeId":source,"sourcePortId":"out"})).unwrap_or_else(|e|panic!("{} / {}: {e}",op.id,p.id));
        let d=doc(&linked.document_json);assert_eq!(node(&d,"target")["inputs"][&p.id],json!({"node":source,"port":"out"}));
        let detached=edit(&linked.document_json,json!({"kind":"disconnectSpatial","nodeId":"target","portId":p.id})).unwrap();
        let restored=doc(&detached.document_json);assert!(node(&restored,"target")["inputs"].get(&p.id).is_none());
        assert_eq!(crate::authoring::local_default(&op.id,&p.id,ty),Some(default));
        assert_eq!(linked.effective_before_sha256,linked.effective_after_sha256,"unselected {}",op.id);
    }}
    assert_eq!(counts,[50,13,19]);
    assert_eq!(catalog.iter().filter(|row|row.get("broadcast").is_some()).count(),82);
    // Quantity, not mere U.float, governs Mask and Scalar admission.
    for (op,port,source) in [("mask.invert@1","mask","scalar"),("math.abs@1","x","coverage"),("filter.blur@1","source","scalar"),("color.multiply@1","a","scalar")]{
        let inserted=edit(&raw,json!({"kind":"insertSpatial","nodeId":"target","op":op,"position":[0,0]})).unwrap();
        assert!(edit(&inserted.document_json,json!({"kind":"connectSpatial","nodeId":"target","portId":port,"sourceNodeId":source,"sourcePortId":"out"})).is_err());
    }
}

#[test]fn f1_generator_broadcast_live_values_and_retained_local(){
    // Exercise both wire directions using the ordinary edit receipt, not a
    // manually assembled accepted connection. Explicit local survives.
    let mut root=transform_fixture();
    root["nodes"][1]["inputs"]["x"]=json!({"value":-0.8});
    let raw=root.to_string();
    let linked=edit(&raw,json!({"kind":"connectSpatial","nodeId":"absolute","portId":"x","sourceNodeId":"number","sourcePortId":"out"})).unwrap();
    assert_eq!(node(&doc(&linked.document_json),"absolute")["inputs"]["x"],json!({"node":"number","port":"out","local":{"value":-0.8}}));
    assert!(transform_pixels(&linked.document_json,&[]).iter().all(|p|(p[0]-0.25).abs()<1e-6));
    let changed=edit(&linked.document_json,json!({"kind":"setParameterDefault","paramId":"amount","value":0.65})).unwrap();
    assert!(transform_pixels(&changed.document_json,&[]).iter().all(|p|(p[0]-0.65).abs()<1e-6));
    let disconnected=edit(&changed.document_json,json!({"kind":"disconnectSpatial","nodeId":"absolute","portId":"x"})).unwrap();
    assert_eq!(node(&doc(&disconnected.document_json),"absolute")["inputs"]["x"],json!({"value":-0.8}));
    assert!(transform_pixels(&disconnected.document_json,&[]).iter().all(|p|(p[0]-0.8).abs()<1e-6));
    let inserted=edit(&raw,json!({"kind":"insertControl","nodeId":"fresh","op":"control.add.scalar@1","position":[0,0],"connectTo":{"targetNodeId":"absolute","targetPortId":"x","sourcePortId":"out"}})).unwrap();
    assert_eq!(node(&doc(&inserted.document_json),"absolute")["inputs"]["x"]["node"],"fresh");
    let inserted=edit(&raw,json!({"kind":"insertSpatial","nodeId":"fresh","op":"math.max@1","position":[0,0],"connectFrom":{"sourceNodeId":"number","sourcePortId":"out","targetPortId":"a"}})).unwrap();
    assert_eq!(node(&doc(&inserted.document_json),"fresh")["inputs"]["a"]["port"],"out");
    // All directly connected sources can still be copied as one selection.
    // A cross-module Value broadcast is represented by its exact Field socket.
    let copied=edit(&linked.document_json,json!({"kind":"copySelection","nodeIds":{"number":"number2","absolute":"absolute2"}})).unwrap();
    assert_eq!(node(&doc(&copied.document_json),"absolute2")["inputs"]["x"]["node"],"number2");
    let proposal=edit(&linked.document_json,json!({"kind":"extractModule","nodeIds":["number","absolute"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Broadcast","callId":"call","position":[0,0]})).unwrap();
    assert!(proposal.extracted_module.is_some());
    for cut in ["absolute","number"]{
        let mut command=json!({"kind":"extractModule","nodeIds":[cut],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Cut","callId":"call","position":[0,0]});
        let proposal=edit(&linked.document_json,command.clone()).unwrap();
        let revision=transform_revision(proposal.extracted_module.unwrap()["recipe"].clone(),"Cut");
        command["revisionKey"]=json!(revision.key());
        let revisions=[revision];
        let committed=transform_edit(&linked.document_json,command,&revisions).unwrap();
        assert_eq!(transform_pixels(&linked.document_json,&[]),transform_pixels(&committed.document_json,&revisions));
        let changed=transform_edit(&committed.document_json,json!({"kind":"setParameterDefault","paramId":"amount","value":0.65}),&revisions).unwrap();
        assert!(transform_pixels(&changed.document_json,&revisions).iter().all(|p|(p[0]-0.65).abs()<1e-6));
        let expanded=transform_edit(&changed.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();
        assert_eq!(transform_pixels(&changed.document_json,&revisions),transform_pixels(&expanded.document_json,&[]));
    }
    // Arithmetic cut is now covered by the dedicated live roundtrip below.
}

#[test]fn f1_generator_broadcast_arithmetic_module_cuts(){
    let mut root=transform_fixture();
    root["nodes"].as_array_mut().unwrap().push(json!({"id":"sum","op":"control.add.scalar@1","inputs":{
        "a":{"control":{"local":{"kind":"literal","value":0.125},"source":{"kind":"param","paramId":"amount"}}},
        "b":{"control":{"local":{"kind":"literal","value":0.125}}}}}));
    root["nodes"][1]["inputs"]["x"]=json!({"node":"sum","port":"out","local":{"value":-0.8}});
    // Both consumers need the same live result; their local fallbacks differ.
    root["nodes"].as_array_mut().unwrap().extend([
        json!({"id":"other","op":"math.abs@1","inputs":{"x":{"node":"sum","port":"out","local":{"value":-0.4}}}}),
        json!({"id":"total","op":"math.add@1","inputs":{"a":{"node":"absolute","port":"out"},"b":{"node":"other","port":"out"}}})]);
    root["outputs"][0]["source"]=json!({"node":"total","port":"out"});
    let raw=root.to_string();
    assert!(transform_pixels(&raw,&[]).iter().all(|p|(p[0]-0.75).abs()<1e-6));
    for (selection,incoming) in [(json!(["absolute","other"]),true),(json!(["sum"]),false)]{
        let mut command=json!({"kind":"extractModule","nodeIds":selection,"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Arithmetic cut","callId":"call","position":[0,0]});
        let proposal=transform_edit(&raw,command.clone(),&[]).unwrap();
        assert_eq!(proposal.document_json,raw);
        let child=proposal.extracted_module.unwrap()["recipe"].clone();
        let revision=transform_revision(child.clone(),"Arithmetic cut");
        command["revisionKey"]=json!(revision.key());
        assert!(transform_edit(&raw,command.clone(),&[]).is_err());
        let revisions=[revision];
        let committed=transform_edit(&raw,command,&revisions).unwrap();
        let parent=doc(&committed.document_json);
        let consumer=if incoming{&child}else{&parent};
        let bridges=consumer["nodes"].as_array().unwrap().iter().filter(|n|n["op"]=="control.number@1"&&n["id"].as_str().unwrap().starts_with("b_")).collect::<Vec<_>>();
        assert_eq!(bridges.len(),1,"one bridge per source, not per wire");
        for (id,local) in [("absolute",-0.8),("other",-0.4)]{
            assert_eq!(node(consumer,id)["inputs"]["x"],json!({"node":bridges[0]["id"],"port":"field","local":{"value":local}}));
        }
        if incoming{
            assert!(child.get("compositeInputs").is_none());
            assert_eq!(child["parameters"].as_array().unwrap().len(),1);
            let p=child["parameters"][0]["id"].as_str().unwrap();
            assert_eq!(bridges[0]["inputs"]["value"]["control"]["source"],json!({"kind":"param","paramId":p}));
            assert_eq!(node(&parent,"call")["inputs"][format!("p.{p}")]["control"]["source"],json!({"kind":"edge","nodeId":"sum","portId":"out"}));
        }else{
            let exports=child["compositeUniformExports"].as_array().unwrap();assert_eq!(exports.len(),1);
            assert_eq!(bridges[0]["inputs"]["value"]["control"]["source"],json!({"kind":"edge","nodeId":"call","portId":exports[0]["id"]}));
        }
        assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&committed.document_json,&revisions));
        // Future edits traverse the exact Uniform interface in both directions.
        let changed=transform_edit(&committed.document_json,json!({"kind":"setParameterDefault","paramId":"amount","value":0.3125}),&revisions).unwrap();
        assert!(transform_pixels(&changed.document_json,&revisions).iter().all(|p|(p[0]-0.875).abs()<1e-6));
        let expanded=transform_edit(&changed.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();
        assert_eq!(transform_pixels(&changed.document_json,&revisions),transform_pixels(&expanded.document_json,&[]));
        let flat=doc(&expanded.document_json);
        let detached_id=flat["nodes"].as_array().unwrap().iter().find(|n|n["op"]=="math.abs@1"&&n["inputs"]["x"]["local"]["value"]==json!(-0.4)).unwrap()["id"].as_str().unwrap();
        let detached=transform_edit(&expanded.document_json,json!({"kind":"disconnectSpatial","nodeId":detached_id,"portId":"x"}),&[]).unwrap();
        assert_eq!(node(&doc(&detached.document_json),detached_id)["inputs"]["x"],json!({"value":-0.4}));
        assert!(transform_pixels(&detached.document_json,&[]).iter().all(|p|(p[0]-0.8375).abs()<1e-6));
        let edited=transform_edit(&expanded.document_json,json!({"kind":"setParameterDefault","paramId":"amount","value":0.125}),&[]).unwrap();
        assert!(transform_pixels(&edited.document_json,&[]).iter().all(|p|(p[0]-0.5).abs()<1e-6));
        let edited=transform_edit(&changed.document_json,json!({"kind":"setParameterDefault","paramId":"amount","value":0.125}),&revisions).unwrap();
        assert!(transform_pixels(&edited.document_json,&revisions).iter().all(|p|(p[0]-0.5).abs()<1e-6));
    }
}

#[test]fn f1_generator_broadcast_exact_module_export(){
    let mut root=transform_fixture();
    root["nodes"].as_array_mut().unwrap().push(json!({"id":"sum","op":"control.add.scalar@1","inputs":{
        "a":{"control":{"local":{"kind":"default"},"source":{"kind":"param","paramId":"amount"}}},
        "b":{"control":{"local":{"kind":"literal","value":0.125}}}}}));
    root["nodes"][1]["inputs"]["x"]=json!({"node":"sum","port":"out","local":{"value":-0.8}});
    let raw=root.to_string();
    let mut extract=json!({"kind":"extractModule","nodeIds":["sum"],"moduleId":"graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","name":"Live module","callId":"call","position":[0,0]});
    let child=transform_edit(&raw,extract.clone(),&[]).unwrap().extracted_module.unwrap()["recipe"].clone();
    let port=child["compositeUniformExports"][0]["id"].as_str().unwrap();
    let revision=transform_revision(child.clone(),"Live module");
    extract["revisionKey"]=json!(revision.key());let revisions=[revision];
    let placed=transform_edit(&raw,extract,&revisions).unwrap();
    let direct=transform_edit(&placed.document_json,json!({"kind":"connectSpatial","nodeId":"absolute","portId":"x","sourceNodeId":"call","sourcePortId":port}),&revisions).unwrap();
    let direct_doc=doc(&direct.document_json);
    assert_eq!(node(&direct_doc,"absolute")["inputs"]["x"],json!({"node":"call","port":port,"local":{"value":-0.8}}));
    let (i,r)=context();
    let plan=prepare_recipe_candidate_with_revisions(&direct.document_json,&i,&r,&revisions).unwrap();
    assert!(plan.editor_view["outputs"].as_array().unwrap().iter().any(|o|o["nodeId"]=="call"&&o["portId"]==port&&o["broadcastSource"]==true));
    assert_eq!(transform_pixels(&raw,&[]),transform_pixels(&direct.document_json,&revisions));
    let changed=transform_edit(&direct.document_json,json!({"kind":"setParameterDefault","paramId":"amount","value":0.5}),&revisions).unwrap();
    assert!(transform_pixels(&changed.document_json,&revisions).iter().all(|p|(p[0]-0.625).abs()<1e-6));
    let detached=transform_edit(&changed.document_json,json!({"kind":"disconnectSpatial","nodeId":"absolute","portId":"x"}),&revisions).unwrap();
    assert_eq!(node(&doc(&detached.document_json),"absolute")["inputs"]["x"],json!({"value":-0.8}));
    let expanded=transform_edit(&changed.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();
    assert_eq!(transform_pixels(&changed.document_json,&revisions),transform_pixels(&expanded.document_json,&[]));
    let mut cut=json!({"kind":"extractModule","nodeIds":["absolute"],"moduleId":"graph_cccccccccccccccccccccccccccccccc","name":"Consumer","callId":"consumer","position":[200,0]});
    let second=transform_edit(&direct.document_json,cut.clone(),&revisions).unwrap().extracted_module.unwrap()["recipe"].clone();
    let consumer=transform_revision(second,"Consumer");cut["revisionKey"]=json!(consumer.key());
    let both=[revisions[0].clone(),consumer];let nested=transform_edit(&direct.document_json,cut,&both).unwrap();
    assert_eq!(transform_pixels(&direct.document_json,&revisions),transform_pixels(&nested.document_json,&both));
    let edited=transform_edit(&nested.document_json,json!({"kind":"setParameterDefault","paramId":"amount","value":0.5}),&both).unwrap();
    assert_eq!(transform_pixels(&changed.document_json,&revisions),transform_pixels(&edited.document_json,&both));
    // A module Uniform export can also drive a declared data Output directly.
    let output=transform_edit(&direct.document_json,json!({"kind":"connectSpatial","nodeId":"result","portId":"source","sourceNodeId":"call","sourcePortId":port}),&revisions).unwrap();
    let output_plan=prepare_recipe_candidate_with_revisions(&output.document_json,&i,&r,&revisions).unwrap();
    assert!(output_plan.editor_view["outputs"].as_array().unwrap().iter().any(|o|o["nodeId"]=="call"&&o["portId"]==port&&o["directOutputs"].as_array().unwrap().iter().any(|s|s["semantic"]=="data"&&s["encoding"]=="data8.r")));
    let mut invalid_output=doc(&output.document_json);
    invalid_output["outputs"][0]["semantic"]=json!("baseColor");invalid_output["outputs"][0]["encoding"]=json!("srgb8.rgb");
    assert!(prepare_recipe_candidate_with_revisions(&invalid_output.to_string(),&i,&r,&revisions).is_err());
    let output_changed=transform_edit(&output.document_json,json!({"kind":"setParameterDefault","paramId":"amount","value":0.5}),&revisions).unwrap();
    assert!(transform_pixels(&output_changed.document_json,&revisions).iter().all(|p|(p[0]-0.625).abs()<1e-6));
    let output_expanded=transform_edit(&output_changed.document_json,json!({"kind":"expandModule","nodeId":"call"}),&revisions).unwrap();
    assert_eq!(transform_pixels(&output_changed.document_json,&revisions),transform_pixels(&output_expanded.document_json,&[]));
    let mut bad=direct_doc.clone(); // malformed source cannot be admitted
    bad["nodes"].as_array_mut().unwrap().iter_mut().find(|n|n["id"]=="absolute").unwrap()["inputs"]["x"]["port"]=json!("missing");
    assert!(prepare_recipe_candidate_with_revisions(&bad.to_string(),&i,&r,&revisions).is_err());
    let mut bad=direct_doc.clone();
    bad["nodes"].as_array_mut().unwrap().iter_mut().find(|n|n["id"]=="absolute").unwrap()["fieldFallbacks"]=json!({"x":[{"node":"number","port":"field"}]});
    assert!(prepare_recipe_candidate_with_revisions(&bad.to_string(),&i,&r,&revisions).is_err());
}
