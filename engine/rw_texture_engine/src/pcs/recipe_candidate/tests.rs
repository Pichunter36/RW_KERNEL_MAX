use super::*;
const OUTLINE:&str=include_str!("../../../resources/pcs_candidates/CIRCLE_OUTLINE.json");
const RECT:&str=include_str!("../../../resources/pcs_candidates/RECTANGLE_CIRCLE.json");
const STRIPE:&str=include_str!("../../../resources/pcs_candidates/STRIPE_BROADCAST.json");
fn instance()->(Instance,ResourceRef){
    let pin=json!({"scope":"SELF","resourceUid":"pcs_candidate","acceptedRevision":1});
    (crate::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":1,"tileSizeMm":[100,100],"bake":{"width":64,"height":64,"outputs":["result"],"profile":"rw.pt.cpu.preview/1"}}).to_string()).unwrap(),serde_json::from_value(pin).unwrap())
}
fn doc(s:&str)->Value{serde_json::from_str(s).unwrap()}
fn literal(v:Value)->Value{json!({"value":v})}
fn old_outline(radius:f64,border:f64)->Value{
    let mut d=doc(OUTLINE);d["schema"]=json!(authoring::AUTHORING_SCHEMA);d["parameters"]=json!([]);
    d["nodes"]=json!([
        {"id":"inner","op":"shape2.circle@1","inputs":{"centerMm":literal(json!([0,0])),"radiusMm":literal(json!(radius))}},
        {"id":"outer","op":"shape2.circle@1","inputs":{"centerMm":literal(json!([0,0])),"radiusMm":literal(json!(radius+border))}},
        d["nodes"][4].clone()
    ]);d
}
fn equivalent(actual:&crate::Plan,expected:&crate::Plan){
    assert_eq!(actual.selected_output_execution_key("result"),expected.selected_output_execution_key("result"));
    assert_eq!(crate::generate(actual,||false).unwrap().outputs[0].pixels.as_ref(),crate::generate(expected,||false).unwrap().outputs[0].pixels.as_ref());
}
#[test]fn complete_recipe_uniform_controls_reach_real_pixels_and_override(){
    let (mut i,r)=instance();
    for radius in [20.,30.]{
        i.overrides.insert("mainRadius".into(),json!(radius));
        let a=prepare_recipe_candidate(OUTLINE,&i,&r).unwrap();
        let mut plain=i.clone();plain.overrides.clear();
        let b=crate::prepare(&crate::parse_recipe(&old_outline(radius,5.).to_string()).unwrap(),&plain,&r).unwrap();
        equivalent(&a,&b);
    }
    assert!(crate::parse_recipe(OUTLINE).is_err()); // never switch existing reader by accident
}
#[test]fn fallback_is_retained_and_inactive_value_does_not_change_output_key(){
    let (i,r)=instance();let mut d=doc(OUTLINE);
    let a=prepare_recipe_candidate(OUTLINE,&i,&r).unwrap();
    d["nodes"][2]["inputs"]["radiusMm"]["control"]["local"]["value"]=json!(10);
    let b=prepare_recipe_candidate(&d.to_string(),&i,&r).unwrap();equivalent(&a,&b);
    d["nodes"][2]["inputs"]["radiusMm"]["control"].as_object_mut().unwrap().remove("source");
    let c=prepare_recipe_candidate(&d.to_string(),&i,&r).unwrap();
    assert_ne!(a.selected_output_execution_key("result"),c.selected_output_execution_key("result"));
}
#[test]fn rectangle_component_formula_reaches_real_spatial_plan(){
    let (i,r)=instance();let a=prepare_recipe_candidate(RECT,&i,&r).unwrap();
    let mut plain=doc(RECT);plain["schema"]=json!(authoring::AUTHORING_SCHEMA);plain["parameters"]=json!([]);
    plain["nodes"][0]["inputs"]=json!({"centerMm":literal(json!([0,0])),"sizeMm":literal(json!([60,45]))});
    plain["nodes"][1]["inputs"]=json!({"centerMm":literal(json!([0,0])),"radiusMm":literal(json!(17.5))});
    let b=crate::prepare(&crate::parse_recipe(&plain.to_string()).unwrap(),&i,&r).unwrap();equivalent(&a,&b);
}
#[test]fn uniform_broadcast_is_existing_constant_field_lowering(){
    let (i,r)=instance();let a=prepare_recipe_candidate(STRIPE,&i,&r).unwrap();
    let mut plain=doc(STRIPE);plain["schema"]=json!(authoring::AUTHORING_SCHEMA);
    let mut stripe=plain["nodes"][2].clone();stripe["inputs"]=json!({"count":literal(json!(12)),"duty":literal(json!(0.5)),"axis":literal(json!("u"))});
    let mut multiply=plain["nodes"][3].clone();multiply["inputs"]["b"]=literal(json!(0.5));
    plain["nodes"]=json!([stripe,multiply]);let b=crate::prepare(&crate::parse_recipe(&plain.to_string()).unwrap(),&i,&r).unwrap();equivalent(&a,&b);
    let mut d=doc(STRIPE);d["nodes"][3]["inputs"]["b"]["local"]["value"]=json!(0.9);
    equivalent(&a,&prepare_recipe_candidate(&d.to_string(),&i,&r).unwrap());
}
#[test]fn exact_ports_private_override_and_invalid_source_rejected(){
    let (mut i,r)=instance();i.overrides.insert("border".into(),json!(7));
    assert_eq!(prepare_recipe_candidate(OUTLINE,&i,&r).unwrap_err().code,"PCS_OVERRIDE_PRIVATE");i.overrides.clear();
    let mut d=doc(OUTLINE);d["nodes"][3]["inputs"]["radiusMm"]["control"]["source"]=json!({"kind":"input","nodeId":"outerRadius","portId":"pcs.internal.result"});
    assert_eq!(prepare_recipe_candidate(&d.to_string(),&i,&r).unwrap_err().code,"PCS_SOURCE_MISSING");
    d=doc(OUTLINE);d["nodes"][3]["inputs"]["radiusMm"]["control"]["source"]["portId"]=json!("fake");
    assert_eq!(prepare_recipe_candidate(&d.to_string(),&i,&r).unwrap_err().code,"PCS_SOURCE_MISSING");
    d=doc(OUTLINE);d["nodes"][0]["inputs"]["value"]["control"]["source"]=json!({"kind":"edge","nodeId":"outerRadius","portId":"out"});
    assert_eq!(prepare_recipe_candidate(&d.to_string(),&i,&r).unwrap_err().code,"PCS_CYCLE");
}
#[test]fn strict_reader_rejects_legacy_wire_and_invalid_quantities(){
    let (i,r)=instance();let mut d=doc(OUTLINE);
    d["nodes"][2]["inputs"]["radiusMm"]=json!({"value":20});assert!(prepare_recipe_candidate(&d.to_string(),&i,&r).is_err());
    d=doc(OUTLINE);d["parameters"][0]["unit"]=json!("rad");assert_eq!(prepare_recipe_candidate(&d.to_string(),&i,&r).unwrap_err().code,"PCS_QUANTITY_MISMATCH");
    d=doc(STRIPE);d["nodes"][1]["op"]=json!("control.length@1");assert_eq!(prepare_recipe_candidate(&d.to_string(),&i,&r).unwrap_err().code,"PCS_QUANTITY_MISMATCH");
    d=doc(STRIPE);d["nodes"][2]["inputs"]["axis"]["control"]["source"]=json!({"kind":"edge","nodeId":"n","portId":"out"});assert_eq!(prepare_recipe_candidate(&d.to_string(),&i,&r).unwrap_err().code,"PCS_METADATA_PENDING");
    assert!(prepare_recipe_candidate(&OUTLINE.replacen("\"schema\":","\"schema\":\"rw.texture.recipe/0.4\",\"schema\":",1),&i,&r).is_err());
}
#[test]fn control_nodes_and_generated_spatial_nodes_share_budget(){
    let (i,r)=instance();let mut d=doc(STRIPE);
    for n in 0..251{d["nodes"].as_array_mut().unwrap().push(json!({"id":format!("extra{n}"),"op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"default"}}}}}));}
    // 255 authored nodes; generated UV, conversion and constant field make total 258.
    assert_eq!(prepare_recipe_candidate(&d.to_string(),&i,&r).unwrap_err().code,"PCS_BUDGET");
}

#[test]fn perforated_panel_uses_component_pitch_and_real_shape_array(){
    let raw=include_str!("../../../resources/pcs_candidates/PERFORATED_PANEL.json");
    let (i,r)=instance();let actual=prepare_recipe_candidate(raw,&i,&r).unwrap();
    let mut plain=doc(raw);plain["schema"]=json!(authoring::AUTHORING_SCHEMA);plain["parameters"]=json!([]);
    for n in plain["nodes"].as_array_mut().unwrap(){for (_,v) in n["inputs"].as_object_mut().unwrap(){if let Some(c)=v.get("control"){*v=literal(c["local"]["value"].clone());}}}
    plain["nodes"][2]["inputs"]["pitchOrExtentXYMm"]=literal(json!([15,20]));
    let expected=crate::prepare(&crate::parse_recipe(&plain.to_string()).unwrap(),&i,&r).unwrap();equivalent(&actual,&expected);
    let mut changed=i.clone();changed.overrides.insert("width".into(),json!(72));
    let other=prepare_recipe_candidate(raw,&changed,&r).unwrap();assert_ne!(actual.selected_output_execution_key("result"),other.selected_output_execution_key("result"));
}
#[test]fn radial_array_uses_count_length_and_angle_with_real_shape_plan(){
    let raw=include_str!("../../../resources/pcs_candidates/RADIAL_PATTERN.json");let (i,r)=instance();
    let actual=prepare_recipe_candidate(raw,&i,&r).unwrap();let mut plain=doc(raw);plain["schema"]=json!(authoring::AUTHORING_SCHEMA);plain["parameters"]=json!([]);
    plain["nodes"].as_array_mut().unwrap().remove(1);
    for n in plain["nodes"].as_array_mut().unwrap(){for (_,v) in n["inputs"].as_object_mut().unwrap(){if let Some(c)=v.get("control"){*v=literal(c["local"]["value"].clone());}}}
    plain["nodes"][1]["inputs"]["startAngleDeg"]=literal(json!(37.5));
    let expected=crate::prepare(&crate::parse_recipe(&plain.to_string()).unwrap(),&i,&r).unwrap();equivalent(&actual,&expected);
    let mut changed=i.clone();changed.overrides.insert("count".into(),json!(12));
    assert_ne!(actual.selected_output_execution_key("result"),prepare_recipe_candidate(raw,&changed,&r).unwrap().selected_output_execution_key("result"));
}

#[test]fn pcs_identity_separates_authoring_and_active_output_closure(){
    let (mut i,r)=instance();
    let mut d=doc(OUTLINE);
    let a=prepare_recipe_candidate_with_identity(OUTLINE,&i,&r).unwrap();
    d["presentation"]=json!({"name":"Renamed","parameterOrder":["mainRadius","border"],"nodePositions":{"radius":[20,30]},"nodeLabels":{"outerRadius":"Control"}});
    let renamed=prepare_recipe_candidate_with_identity(&d.to_string(),&i,&r).unwrap();
    assert_eq!(a.identity,renamed.identity);
    d["nodes"][2]["inputs"]["radiusMm"]["control"]["local"]["value"]=json!(17);
    d["parameters"].as_array_mut().unwrap().push(json!({"id":"unused","type":"U.float","quantity":"scalar","visibility":"internal","default":2}));
    d["nodes"].as_array_mut().unwrap().push(json!({"id":"unusedCircle","op":"shape2.circle@1","inputs":{"centerMm":{"control":{"local":{"kind":"default"}}},"radiusMm":{"control":{"local":{"kind":"literal","value":9}}}}}));
    let b=prepare_recipe_candidate_with_identity(&d.to_string(),&i,&r).unwrap();
    assert_ne!(a.identity.authoring_sha256,b.identity.authoring_sha256);
    assert_eq!(a.identity.effective_sha256,b.identity.effective_sha256);
    assert_eq!(a.identity.output_sha256,b.identity.output_sha256);
    i.overrides.insert("mainRadius".into(),json!(30));
    let c=prepare_recipe_candidate_with_identity(&d.to_string(),&i,&r).unwrap();
    assert_ne!(b.identity.effective_sha256,c.identity.effective_sha256);
    d["parameters"][0]["default"]=json!(18);
    let masked=prepare_recipe_candidate_with_identity(&d.to_string(),&i,&r).unwrap();
    assert_eq!(c.identity.effective_sha256,masked.identity.effective_sha256);
    i.overrides.insert("mainRadius".into(),json!(20));
    assert_eq!(a.identity.effective_sha256,prepare_recipe_candidate_with_identity(&d.to_string(),&i,&r).unwrap().identity.effective_sha256);
    i.seed+=1;
    assert_ne!(a.identity.effective_sha256,prepare_recipe_candidate_with_identity(&d.to_string(),&i,&r).unwrap().identity.effective_sha256);
    assert_eq!(a.public_parameters.len(),1);
    assert_eq!(a.public_parameters[0]["id"],"mainRadius");
    d["presentation"]["nodeLabels"]["fake"]=json!("Unknown");
    assert!(prepare_recipe_candidate_with_identity(&d.to_string(),&i,&r).is_err());
}
#[test]fn pcs_equivalent_formula_and_binding_have_same_effective_key(){
    let (i,r)=instance();let mut d=doc(OUTLINE);
    let a=prepare_recipe_candidate_with_identity(OUTLINE,&i,&r).unwrap();
    d["nodes"][2]["inputs"]["radiusMm"]["control"]["source"]=json!({"kind":"expr","language":"rw.quantity.ast/1","ast":{"op":"add","args":[{"input":"r"},{"input":"zero"}]},"refs":{"r":{"kind":"param","paramId":"mainRadius"},"zero":{"kind":"param","paramId":"zero"}}});
    d["parameters"].as_array_mut().unwrap().push(json!({"id":"zero","type":"U.float","quantity":"length","unit":"mm","visibility":"internal","default":0}));
    let b=prepare_recipe_candidate_with_identity(&d.to_string(),&i,&r).unwrap();
    assert_ne!(a.identity.authoring_sha256,b.identity.authoring_sha256);assert_eq!(a.identity.effective_sha256,b.identity.effective_sha256);
    d["nodes"][2]["inputs"]["radiusMm"]["control"]["local"]["value"]=json!(-5);
    assert!(prepare_recipe_candidate_with_identity(&d.to_string(),&i,&r).is_err());
}

fn exact(mut recipe:Value,id:char)->ResolvedPcsRecipeRevision{
    recipe["id"]=json!(format!("graph_{}",id.to_string().repeat(32)));
    recipe.as_object_mut().unwrap().remove("presentation");
    let record=json!({"schema":"rw.texture.recipeRevision/1","name":"PCS nested test","recipe":recipe});
    let key=crate::identity::sha256(&serde_json::to_vec(&record).unwrap());
    ResolvedPcsRecipeRevision::from_record(&key,&record.to_string()).unwrap()
}
fn wrapper(child:&ResolvedPcsRecipeRevision)->Value{
    json!({"schema":RECIPE_CANDIDATE_SCHEMA,"domain":"texture2d","id":"wrapper","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},
        "parameters":[{"id":"mainRadius","type":"U.float","quantity":"length","unit":"mm","visibility":"public","default":20,"min":0}],
        "dependencies":{"child":{"kind":"RECIPE","ref":child.local_pin()}},
        "nodes":[{"id":"nested","op":"recipe.call@1","inputs":{"recipe":{"dependency":"child"},"p.mainRadius":{"control":{"local":{"kind":"literal","value":15},"source":{"kind":"param","paramId":"mainRadius"}}}}}],
        "outputs":[{"id":"result","semantic":"mask","encoding":"data16.r","source":{"node":"nested","port":"result"}}]})
}
fn pixels(plan:&crate::Plan)->Vec<[f32;4]>{crate::generate(plan,||false).unwrap().outputs[0].pixels.as_ref().to_vec()}
#[test]fn nested_pcs_public_values_and_inactive_fallback_use_existing_composite_pixels(){
    let leaf=exact(doc(OUTLINE),'a');let middle=exact(wrapper(&leaf),'b');
    let mut root=wrapper(&middle);let closure=[leaf.clone(),middle.clone()];let (mut i,r)=instance();
    i.overrides.insert("mainRadius".into(),json!(30));
    let a=prepare_recipe_candidate_with_revisions(&root.to_string(),&i,&r,&closure).unwrap();
    let b=prepare_recipe_candidate(OUTLINE,&i,&r).unwrap();assert_eq!(pixels(&a.plan),pixels(&b));
    root["nodes"][0]["inputs"]["p.mainRadius"]["control"]["local"]["value"]=json!(11);
    let inactive=prepare_recipe_candidate_with_revisions(&root.to_string(),&i,&r,&closure).unwrap();
    assert_eq!(a.identity.effective_sha256,inactive.identity.effective_sha256);
    assert_ne!(a.identity.authoring_sha256,inactive.identity.authoring_sha256);
    root["nodes"][0]["inputs"]["p.mainRadius"]["control"].as_object_mut().unwrap().remove("source");
    let detached=prepare_recipe_candidate_with_revisions(&root.to_string(),&i,&r,&closure).unwrap();
    i.overrides.insert("mainRadius".into(),json!(11));assert_eq!(pixels(&detached.plan),pixels(&prepare_recipe_candidate(OUTLINE,&i,&r).unwrap()));
    assert_ne!(a.identity.effective_sha256,detached.identity.effective_sha256);
}
#[test]fn composite_repeated_instances_are_independent_and_require_exact_closure(){
    let leaf=exact(doc(OUTLINE),'a');let middle=exact(wrapper(&leaf),'b');let (i,r)=instance();
    let root=wrapper(&middle);
    assert_eq!(prepare_recipe_candidate_with_revisions(&root.to_string(),&i,&r,&[middle.clone()]).unwrap_err().code,"PCS_REVISION");
    assert_eq!(prepare_recipe_candidate_with_revisions(&root.to_string(),&i,&r,&[leaf.clone(),leaf.clone(),middle.clone()]).unwrap_err().code,"PCS_REVISION");
    let mut root=wrapper(&leaf);let mut second=root["nodes"][0].clone();second["id"]=json!("second");second["inputs"]["p.mainRadius"]=json!({"control":{"local":{"kind":"literal","value":35}}});root["nodes"].as_array_mut().unwrap().push(second);
    root["outputs"].as_array_mut().unwrap().push(json!({"id":"other","semantic":"mask","encoding":"data16.r","source":{"node":"second","port":"result"}}));
    let mut i=i;i.bake.outputs.push("other".into());
    let plan=prepare_recipe_candidate_with_revisions(&root.to_string(),&i,&r,&[leaf.clone()]).unwrap();
    let generated=crate::generate(&plan.plan,||false).unwrap();assert_ne!(generated.outputs[0].pixels.as_ref(),generated.outputs[1].pixels.as_ref());
    let mut private=root.clone();private["nodes"][0]["inputs"]["p.border"]=json!({"control":{"local":{"kind":"literal","value":7}}});assert_eq!(prepare_recipe_candidate_with_revisions(&private.to_string(),&i,&r,&[leaf.clone()]).unwrap_err().code,"PCS_OVERRIDE_PRIVATE");
    let mut cycle=root.clone();cycle["nodes"][0]["inputs"]["p.mainRadius"]["control"]["source"]=json!({"kind":"input","nodeId":"nested","portId":"p.mainRadius"});assert_eq!(prepare_recipe_candidate_with_revisions(&cycle.to_string(),&i,&r,&[leaf.clone()]).unwrap_err().code,"PCS_CYCLE");
    let mut bad=root.clone();bad["dependencies"]["child"]["ref"]["acceptedRevision"]=json!(2);assert_eq!(prepare_recipe_candidate_with_revisions(&bad.to_string(),&i,&r,&[leaf.clone()]).unwrap_err().code,"PCS_REVISION");
    let mut bad=root.clone();bad["dependencies"]["child"]["ref"]["scope"]=json!("LIBRARY");bad["dependencies"]["child"]["ref"]["libraryUid"]=json!("other");assert_eq!(prepare_recipe_candidate_with_revisions(&bad.to_string(),&i,&r,&[leaf]).unwrap_err().code,"PCS_REVISION");
}
fn float_scope(nodes:Value,source:Value)->Value{
    json!({"schema":RECIPE_CANDIDATE_SCHEMA,"domain":"texture2d","id":"field_scope","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":nodes,"outputs":[{"id":"result","semantic":"data","encoding":"data16.r","source":source}]})
}
fn constant(id:&str,v:f64)->Value{json!({"id":id,"op":"field.constant.float@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":v}}}}})}
#[test]fn nested_field_exports_and_fallbacks_use_existing_exact_substitution(){
    let mut leaf=float_scope(json!([constant("fallback",0.25),{"id":"abs","op":"math.abs@1","inputs":{"x":{"node":"fallback","port":"out"}}}]),json!({"node":"abs","port":"out"}));
    leaf["compositeInputs"]=json!([{"id":"signal","type":"F.float","target":{"node":"abs","port":"x"}}]);leaf["compositeExports"]=json!([{"id":"raw","type":"F.float","source":{"node":"abs","port":"out"}}]);let leaf=exact(leaf,'a');
    let mut mid=float_scope(json!([constant("fallback",0.5),{"id":"nested","op":"recipe.call@1","inputs":{"recipe":{"dependency":"child"},"f.signal":{"node":"fallback","port":"out"}}}]),json!({"node":"nested","port":"raw"}));mid["dependencies"]["child"]=json!({"kind":"RECIPE","ref":leaf.local_pin()});
    mid["compositeInputs"]=json!([{"id":"signal","type":"F.float","target":{"node":"nested","port":"f.signal"}}]);mid["compositeExports"]=json!([{"id":"raw","type":"F.float","source":{"node":"nested","port":"raw"}}]);let mid=exact(mid,'b');
    let mut root=float_scope(json!([constant("source",0.75),{"id":"outer","op":"recipe.call@1","inputs":{"recipe":{"dependency":"child"},"f.signal":{"node":"source","port":"out"}}}]),json!({"node":"outer","port":"raw"}));root["dependencies"]["child"]=json!({"kind":"RECIPE","ref":mid.local_pin()});let closure=[leaf,mid];let (i,r)=instance();
    assert!(pixels(&prepare_recipe_candidate_with_revisions(&root.to_string(),&i,&r,&closure).unwrap().plan).iter().all(|p|p[0]==0.75));
    root["nodes"][1]["inputs"].as_object_mut().unwrap().remove("f.signal");assert!(pixels(&prepare_recipe_candidate_with_revisions(&root.to_string(),&i,&r,&closure).unwrap().plan).iter().all(|p|p[0]==0.5));
    root["nodes"][1]["inputs"]["f.signal"]=json!({"node":"outer","port":"raw"});assert!(prepare_recipe_candidate_with_revisions(&root.to_string(),&i,&r,&closure).is_err());
}
#[test]fn nested_budgets_do_not_reset_at_call_boundaries(){
    // Use ten distinct valid hex graph IDs, so admission reaches the depth gate.
    let leaf=exact(doc(OUTLINE),'a');let mut closure=vec![leaf];for id in ['b','c','d','e','f','0','1','2','3']{let next=exact(wrapper(closure.last().unwrap()),id);closure.push(next);}
    let root=wrapper(closure.last().unwrap());let (i,r)=instance();assert_eq!(prepare_recipe_candidate_with_revisions(&root.to_string(),&i,&r,&closure).unwrap_err().code,"PCS_BUDGET");
    let leaf=closure[0].clone();let mut root=wrapper(&leaf);let node=root["nodes"][0].clone();for n in 0..48{let mut call=node.clone();call["id"]=json!(format!("call{n}"));root["nodes"].as_array_mut().unwrap().push(call);}
    assert_eq!(prepare_recipe_candidate_with_revisions(&root.to_string(),&i,&r,&[leaf]).unwrap_err().code,"PCS_BUDGET");
}

#[test]fn copy_nested_call_retains_exact_dependency_without_cloning_revision(){
    let leaf=exact(doc(OUTLINE),'a');let root=wrapper(&leaf);let (i,r)=instance();
    let original=root.to_string();let node_id=root["nodes"][0]["id"].as_str().unwrap();
    let request=json!({"expectedDocumentSha256":crate::identity::sha256(original.as_bytes()),"command":{"kind":"copySelection","nodeIds":BTreeMap::from([(node_id,"copyCall")])}});
    let result=prepare_recipe_edit_candidate(&original,&request.to_string(),&i,&r,&[leaf]).unwrap();
    let copied=doc(&result.document_json);
    assert_eq!(copied["dependencies"],root["dependencies"]);
    assert_eq!(copied["nodes"][1]["inputs"],root["nodes"][0]["inputs"]);
    assert_eq!(result.effective_before_sha256,result.effective_after_sha256);
    assert!(result.retained_references.iter().any(|r|r.starts_with("dependency:")));
}

#[test]fn universal_color_projects_one_field_and_retains_native_value(){
    let (i,r)=instance();let raw=include_str!("../../../resources/pcs_candidates/COLOR_SWATCH.json");
    let actual=prepare_recipe_candidate_with_identity(raw,&i,&r).unwrap();
    let mut legacy=doc(raw);legacy["nodes"].as_array_mut().unwrap().push(json!({"id":"swatch","op":"field.constant.color3@1","inputs":{"value":{"control":{"local":{"kind":"default"},"source":{"kind":"edge","nodeId":"color","portId":"out"}}}}}));
    legacy["outputs"][0]["source"]=json!({"node":"swatch","port":"out"});
    let previous=prepare_recipe_candidate(&legacy.to_string(),&i,&r).unwrap();
    assert_eq!(crate::generate(&actual.plan,||false).unwrap().outputs[0].pixels.as_ref(),crate::generate(&previous,||false).unwrap().outputs[0].pixels.as_ref());
    assert_eq!(actual.plan.step_count(),previous.step_count());
    assert_eq!(actual.editor_view["fieldOutputs"],json!([{"nodeId":"color","portId":"field","type":"F.color3"}]));
    assert_eq!(actual.editor_view["outputs"][0]["effective"],json!([0.18,0.4,0.7]));
    let mut direct=doc(raw);direct["outputs"][0]["source"]["port"]=json!("out");
    let uniform=prepare_recipe_candidate_with_identity(&direct.to_string(),&i,&r).unwrap();
    assert_eq!(uniform.plan.constant_output("result"),Some(crate::ConstantOutput::Color3([0.18,0.4,0.7])));
    assert_eq!(uniform.identity.output_sha256,actual.identity.output_sha256);
    assert_ne!(uniform.identity.authoring_sha256,actual.identity.authoring_sha256);
    assert_eq!(uniform.plan.step_count(),1);
    direct["outputs"][0]["semantic"]=json!("roughness");direct["outputs"][0]["encoding"]=json!("data8.r");
    assert_eq!(prepare_recipe_candidate(&direct.to_string(),&i,&r).unwrap_err().code,"PCS_TYPE_MISMATCH");
    // Both declared outputs share a single transient producer.
    let mut mixed=doc(raw);mixed["outputs"].as_array_mut().unwrap().push(json!({"id":"extra","semantic":"baseColor","encoding":"srgb8.rgb","source":{"node":"color","port":"out"}}));
    let mut all=i.clone();all.bake.outputs.push("extra".into());
    let plan=prepare_recipe_candidate(&mixed.to_string(),&all,&r).unwrap();assert_eq!(plan.step_count(),1);
    assert_eq!(plan.constant_output("extra"),plan.constant_output("result"));
    // Color Multiply a/b is an explicitly admitted same-kind Uniform broadcast.
    // Compare both declared outputs with an explicit local linear RGB operand.
    mixed["nodes"].as_array_mut().unwrap().push(json!({"id":"multiply","op":"color.multiply@1","inputs":{"a":{"node":"color","port":"out"},"b":{"node":"color","port":"field"}}}));
    mixed["outputs"][0]["source"]=json!({"node":"multiply","port":"out"});
    let broadcast=prepare_recipe_candidate(&mixed.to_string(),&all,&r).unwrap();
    let mut explicit=mixed.clone();
    explicit["nodes"][1]["inputs"]["a"]=literal(json!([0.18,0.4,0.7]));
    let expected=prepare_recipe_candidate(&explicit.to_string(),&all,&r).unwrap();
    let actual_pixels=crate::generate(&broadcast,||false).unwrap();
    let expected_pixels=crate::generate(&expected,||false).unwrap();
    assert_eq!(actual_pixels.outputs.len(),2);
    assert_eq!(expected_pixels.outputs.len(),2);
    for output in &actual_pixels.outputs {
        let reference=expected_pixels.outputs.iter().find(|v|v.id==output.id).unwrap();
        assert_eq!(output.pixels.as_ref(),reference.pixels.as_ref());
    }
    let result=actual_pixels.outputs.iter().find(|v|v.id=="result").unwrap();
    let extra=actual_pixels.outputs.iter().find(|v|v.id=="extra").unwrap();
    for (p,c) in result.pixels.iter().zip(extra.pixels.iter()) {
        for k in 0..3 {assert!((p[k]-c[k]*c[k]).abs()<1e-6);}
    }
    // The admitted subset must still reject unknown endpoints, cross-kind
    // Uniform conversions and mismatched Uniform types.
    let mut invalid=mixed.clone();
    invalid["nodes"][1]["inputs"]["a"]["port"]=json!("unknown");
    assert_eq!(prepare_recipe_candidate(&invalid.to_string(),&all,&r).unwrap_err().code,"PCS_SOURCE_MISSING");
    invalid=mixed.clone();
    invalid["nodes"][1]["inputs"]["a"]["conversion"]=json!({"policy":"colorValue@1","channel":"y"});
    assert_eq!(prepare_recipe_candidate(&invalid.to_string(),&all,&r).unwrap_err().code,"PCS_BROADCAST_PENDING");
    invalid=mixed.clone();
    invalid["nodes"].as_array_mut().unwrap().push(json!({"id":"number","op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":0.5}}}}}));
    invalid["nodes"][1]["inputs"]["a"]["node"]=json!("number");
    assert_eq!(prepare_recipe_candidate(&invalid.to_string(),&all,&r).unwrap_err().code,"PCS_TYPE_MISMATCH");
}
#[test]fn universal_number_field_is_explicit_and_not_created_for_unused_value(){
    let (mut i,r)=instance();let mut d=doc(include_str!("../../../resources/pcs_candidates/COLOR_SWATCH.json"));
    d["nodes"][0]["op"]=json!("control.number@1");d["nodes"][0]["inputs"]["value"]["control"]["local"]["value"]=json!(0.25);
    d["outputs"][0]["semantic"]=json!("data");d["outputs"][0]["encoding"]=json!("data8.r");
    let a=prepare_recipe_candidate_with_identity(&d.to_string(),&i,&r).unwrap();
    assert_eq!(a.editor_view["fieldOutputs"][0]["type"],"F.float");assert_eq!(a.plan.step_count(),1);
    d["outputs"]=json!([]);i.bake.outputs.clear();
    let draft=prepare_edit_plan(&d.to_string(),&i,&r,&[]).unwrap();assert_eq!(draft.plan.step_count(),0);
    assert_eq!(draft.editor_view["outputs"][0]["effective"],json!(0.25));
}

#[test]fn admitted_constant_field_proof_is_native_and_resolution_independent(){
    let (mut i,r)=instance();
    let raw=include_str!("../../../resources/pcs_candidates/COLOR_SWATCH.json");
    let plan=prepare_recipe_candidate(raw,&i,&r).unwrap();
    assert_eq!(plan.constant_output("result"),Some(crate::ConstantOutput::Color3([0.18,0.4,0.7])));
    assert_eq!(plan.constant_output("missing"),None);
    i.bake.width=512;i.bake.height=512;
    let plan=prepare_recipe_candidate(raw,&i,&r).unwrap();
    assert_eq!(plan.constant_output("result"),Some(crate::ConstantOutput::Color3([0.18,0.4,0.7])));
    assert_eq!(prepare_recipe_candidate(OUTLINE,&i,&r).unwrap().constant_output("result"),None);
}

#[test]fn direct_scalar_math_outputs_reject_dimensioned_values_and_height(){
    let (i,r)=instance();let mut d=doc(include_str!("../../../resources/pcs_candidates/COLOR_SWATCH.json"));
    d["nodes"]=json!([{"id":"scalar","op":"control.mul.scalar@1","inputs":{"a":{"control":{"local":{"kind":"literal","value":0.5}}},"b":{"control":{"local":{"kind":"literal","value":0.6}}}}}]);
    d["outputs"][0]=json!({"id":"result","semantic":"roughness","encoding":"data8.r","source":{"node":"scalar","port":"out"}});
    let a=prepare_recipe_candidate_with_identity(&d.to_string(),&i,&r).unwrap();assert_eq!(a.plan.constant_output("result"),Some(crate::ConstantOutput::Float(0.3)));
    d["outputs"][0]["semantic"]=json!("height");assert!(prepare_recipe_candidate(&d.to_string(),&i,&r).is_err());
    d["outputs"][0]["semantic"]=json!("roughness");d["nodes"][0]["op"]=json!("control.mul.lengthScalar@1");assert!(prepare_recipe_candidate(&d.to_string(),&i,&r).is_err());
}

#[test]fn all_dual_shape_lessons_use_native_defaults_and_public_pcs_controls(){
    let (i,r)=instance();
    let policy=authoring::policy_projection();
    let shapes=policy["dualShapes"].as_array().unwrap();assert_eq!(shapes.len(),11);
    for op in shapes {
        let op=op.as_str().unwrap();let mut lesson=shape_example(op).unwrap_or_else(|e|panic!("{op}: {e}"));
        let sig=registry::signature(op).unwrap();
        assert_eq!(lesson["nodes"].as_array().unwrap().len(),1);
        assert_eq!(lesson["parameters"].as_array().unwrap().len(),sig.inputs.len());
        let a=prepare_recipe_candidate_with_identity(&lesson.to_string(),&i,&r).unwrap_or_else(|e|panic!("{op}: {e}"));
        assert_eq!(a.public_parameters.len(),sig.inputs.len());
        assert!(a.editor_view["spatialOperators"].as_array().unwrap().contains(&json!(op)));
        let p=crate::generate(&a.plan,||false).unwrap();
        let values=p.outputs[0].pixels.as_ref();assert!(values.iter().any(|v|v[0]>0.)&&values.iter().any(|v|v[0]==0.),"{op}");
        let mut legacy=lesson.clone();legacy["schema"]=json!(authoring::AUTHORING_SCHEMA);legacy["parameters"]=json!([]);
        for port in &sig.inputs {legacy["nodes"][0]["inputs"][&port.id]=json!({"value":authoring::parameter_metadata(op,&port.id).unwrap()["default"]});}
        let b=crate::prepare(&crate::parse_recipe(&legacy.to_string()).unwrap(),&i,&r).unwrap();
        assert_eq!(values,crate::generate(&b,||false).unwrap().outputs[0].pixels.as_ref(),"{op}");
        let mut moved=i.clone();moved.overrides.insert("centerMm".into(),json!([12,0]));
        let moved=prepare_recipe_candidate(&lesson.to_string(),&moved,&r).unwrap();
        assert_ne!(values,crate::generate(&moved,||false).unwrap().outputs[0].pixels.as_ref(),"{op}");
        // Outputless authoring of an analytic shape does not emit a hidden mask.
        lesson["outputs"]=json!([]);let mut empty=i.clone();empty.bake.outputs.clear();
        let draft=prepare_edit_plan(&lesson.to_string(),&empty,&r,&[]).unwrap();
        assert!(draft.plan.steps.iter().all(|s|s.op!=Op::AnalyticCoverage),"{op}");
    }
    for op in ["maskShape.circle@1","shape2.coverage@1","shape2.union@1","shape2.circle@2","../../circle"]{assert!(shape_example(op).is_err());}
}

#[test]fn dual_shape_mask_and_explicit_conversion_share_one_native_coverage(){
    let (mut i,r)=instance();let mut lesson=shape_example("shape2.circle@1").unwrap();
    lesson["outputs"].as_array_mut().unwrap().push(json!({"id":"converted","semantic":"mask","encoding":"data8.r","source":{"node":"shape","port":"shape","conversion":{"policy":"shapeMask@1"}}}));
    i.bake.outputs.push("converted".into());
    let a=prepare_recipe_candidate(&lesson.to_string(),&i,&r).unwrap();
    assert_eq!(a.steps.iter().filter(|s|s.op==Op::AnalyticCoverage).count(),1);
    let result=crate::generate(&a,||false).unwrap();assert_eq!(result.outputs[0].pixels,result.outputs[1].pixels);
    // Conversion policy is still mandatory, not a bypass through the alias.
    lesson["outputs"][1]["source"].as_object_mut().unwrap().remove("conversion");
    assert!(prepare_recipe_candidate(&lesson.to_string(),&i,&r).is_err());
}

#[test]fn reverse_insert_catalog_matches_native_control_and_spatial_outputs(){
    let rows=insertion_outputs();
    let get=|op:&str,port:&str|rows.iter().find(|r|r["op"]==op&&r["portId"]==port).unwrap();
    assert_eq!(get("control.length@1","out")["quantity"],"Length");
    assert_eq!(get("control.div.lengthLength@1","out")["quantity"],"Scalar");
    assert_eq!(get("control.mask@1","out")["quantity"],"Coverage");
    assert_eq!(get("control.mask@1","field")["type"],"F.mask");
    assert_eq!(get("shape2.circle@1","mask")["type"],"F.mask");
    assert_eq!(get("shape2.circle@1","shape")["type"],"S.shape2");
    assert!(get("control.length@1","out")["directOutputs"].as_array().unwrap().is_empty());
    assert!(get("control.number@1","out")["directOutputs"].as_array().unwrap().iter().any(|o|o["semantic"]=="roughness"&&o["encoding"]=="data8.r"));
    let mut keys=std::collections::BTreeSet::new();for row in rows{assert!(keys.insert((row["op"].as_str().unwrap(),row["portId"].as_str().unwrap())));}
}

#[test]fn ordinary_pcs_rgba_nodes_insert_and_lower_with_native_defaults(){
    let (i,r)=instance();
    let mut rgba=spatial_default_node("rgba","channel.withAlpha@1","clamp").unwrap();
    rgba["inputs"]["alpha"]=json!({"node":"split","port":"u"});
    let mut sample=spatial_default_node("sample","field.resample.color4@1","clamp").unwrap();
    sample["inputs"]["source"]=json!({"node":"rgba","port":"out"});
    let mut over=spatial_default_node("over","color.over@1","clamp").unwrap();
    over["inputs"]["foreground"]=json!({"node":"sample","port":"out"});
    over["inputs"]["background"]=json!({"node":"rgba","port":"out"});
    let mut split=spatial_default_node("channels","channel.splitRGBA@1","clamp").unwrap();
    split["inputs"]["rgba"]=json!({"node":"over","port":"out"});
    let d=json!({"schema":RECIPE_CANDIDATE_SCHEMA,"domain":"texture2d","id":"rgba_pcs_fixture","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":[{"id":"uv","op":"coord.uv@1","inputs":{}},{"id":"split","op":"coord.split@1","inputs":{"uv":{"node":"uv","port":"out"}}},rgba,sample,over,split],"outputs":[{"id":"result","semantic":"data","encoding":"data8.r","source":{"node":"channels","port":"alpha"}}]});
    let a=prepare_recipe_candidate_with_identity(&d.to_string(),&i,&r).unwrap();
    for op in ["channel.withAlpha@1","channel.splitRGBA@1","field.resample.color4@1","color.over@1"]{assert!(a.editor_view["spatialOperators"].as_array().unwrap().contains(&json!(op)));}
    let result=crate::generate(&a.plan,||false).unwrap();
    for (index,p) in result.outputs[0].pixels.iter().enumerate(){let u=((index%64) as f32+0.5)/64.;assert!((p[0]-(2.*u-u*u)).abs()<1e-6);}
}

// Numerical oracles through the CURRENT editable /0.4 route, not merely the
// historical /0.2 dispatch smoke. Expected values are independent constants.
fn s184_field_math_fixture(op:&str,fields:&[(&str,f64)],uniforms:&[(&str,Value)])->Value{
    let mut target=spatial_default_node("target",op,"clamp").unwrap();let mut nodes=Vec::new();
    for (index,(port,value)) in fields.iter().enumerate(){
        let source=format!("value{index}");nodes.push(json!({"id":source,"op":"control.number@1","inputs":{"value":{"control":{"local":{"kind":"literal","value":value}}}}}));
        target["inputs"][*port]=json!({"node":source,"port":"field"});
    }
    for (port,value) in uniforms{target["inputs"][*port]=json!({"control":{"local":{"kind":"literal","value":value}}});}
    nodes.push(target);
    json!({"schema":RECIPE_CANDIDATE_SCHEMA,"domain":"texture2d","id":"math_fixture","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":nodes,"outputs":[{"id":"result","semantic":"data","encoding":"data8.r","source":{"node":"target","port":"out"}}]})
}
#[test]fn s184_editable_scalar_field_math_has_independent_numeric_oracles(){
    let (mut i,r)=instance();i.bake.width=4;i.bake.height=3;
    let cases:Vec<(&str,Vec<(&str,f64)>,Vec<(&str,Value)>,f32)>=vec![
        ("math.add@1",vec![("a",0.2),("b",0.3)],vec![],0.5),
        ("math.subtract@1",vec![("a",0.2),("b",0.3)],vec![],-0.1),
        ("math.multiply@1",vec![("a",0.4),("b",0.5)],vec![],0.2),
        ("math.divide@1",vec![("a",0.3),("b",0.5)],vec![],0.6),
        ("math.min@1",vec![("a",0.6),("b",0.2)],vec![],0.2),
        ("math.max@1",vec![("a",0.6),("b",0.2)],vec![],0.6),
        ("math.pow@1",vec![("a",0.5),("b",2.0)],vec![],0.25),
        ("math.abs@1",vec![("x",-0.4)],vec![],0.4),
        ("math.negate@1",vec![("x",0.4)],vec![],-0.4),
        ("math.oneMinus@1",vec![("x",0.3)],vec![],0.7),
        ("math.fract@1",vec![("x",-1.25)],vec![],0.75),
        ("math.floor@1",vec![("x",-1.25)],vec![],-2.0),
        ("math.sqrt@1",vec![("x",0.36)],vec![],0.6),
        ("math.scaleBias@1",vec![("x",0.2)],vec![("scale",json!(2.0)),("bias",json!(0.1))],0.5),
        ("math.clamp@1",vec![("x",0.8)],vec![("low",json!(0.1)),("high",json!(0.5))],0.5),
        ("math.mix@1",vec![("a",0.2),("b",0.6),("t",0.25)],vec![],0.3),
        ("math.remap@1",vec![("x",0.25)],vec![("inMin",json!(0.0)),("inMax",json!(0.5)),("outMin",json!(0.2)),("outMax",json!(0.8)),("clamp",json!(true))],0.5),
        ("math.smoothstep@1",vec![("x",0.25)],vec![("low",json!(0.0)),("high",json!(1.0))],0.15625),
        ("math.threshold@1",vec![("x",0.3)],vec![("threshold",json!(0.4))],0.0),
    ];
    for (op,fields,uniforms,expected) in cases{
        let d=s184_field_math_fixture(op,&fields,&uniforms);
        let plan=prepare_recipe_candidate(&d.to_string(),&i,&r).unwrap_or_else(|e|panic!("{op}: {e}"));
        let output=crate::generate(&plan,||false).unwrap_or_else(|e|panic!("{op}: {e}"));
        assert_eq!(output.outputs[0].pixels.len(),12,"{op}");
        for pixel in output.outputs[0].pixels.iter(){assert!((pixel[0]-expected).abs()<2e-5,"{op}: {} != {expected}",pixel[0]);}
    }
}
#[test]fn s184_editable_scalar_field_math_rejects_undefined_real_domains(){
    let (i,r)=instance();
    for (op,fields) in [("math.divide@1",vec![("a",0.5),("b",0.0)]),("math.sqrt@1",vec![("x",-0.5)]),("math.pow@1",vec![("a",-0.5),("b",0.5)])]{
        let d=s184_field_math_fixture(op,&fields,&[]);
        let plan=prepare_recipe_candidate(&d.to_string(),&i,&r).unwrap();
        assert_eq!(crate::generate(&plan,||false).unwrap_err().code,"PT_RANGE","{op}");
    }
}

// Real editable /0.4 recipes, not a second implementation of native kernels.
fn s188_value(id:&str,op:&str,value:Value)->Value{
    json!({"id":id,"op":op,"inputs":{"value":{"control":{"local":{"kind":"literal","value":value}}}}})
}
fn s188_node(id:&str,op:&str,inputs:Value)->Value{json!({"id":id,"op":op,"inputs":inputs})}
fn s188_link(node:&str,port:&str)->Value{json!({"node":node,"port":port})}
fn s188_local(value:Value)->Value{json!({"control":{"local":{"kind":"literal","value":value}}})}
fn s188_recipe(nodes:Vec<Value>,source:Value,semantic:&str,encoding:&str)->Value{
    json!({"schema":RECIPE_CANDIDATE_SCHEMA,"domain":"texture2d","id":"math_fixture","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":nodes,"outputs":[{"id":"result","semantic":semantic,"encoding":encoding,"source":source}]})
}
fn s188_pixels(doc:&Value)->Vec<[f32;4]>{
    let (mut i,r)=instance();i.bake.width=4;i.bake.height=3;
    let plan=prepare_recipe_candidate(&doc.to_string(),&i,&r).unwrap_or_else(|e|panic!("{}: {e}",doc["nodes"]));
    crate::generate(&plan,||false).unwrap().outputs[0].pixels.as_ref().to_vec()
}
fn s188_constant_oracle(nodes:Vec<Value>,source:Value,semantic:&str,encoding:&str,expected:&[f32]){
    let doc=s188_recipe(nodes,source,semantic,encoding);
    let pixels=s188_pixels(&doc);assert_eq!(pixels.len(),12);
    for p in pixels{for (j,v) in expected.iter().enumerate(){assert!((p[j]-v).abs()<2e-5,"{} channel {j}: {} != {v}",doc["nodes"],p[j]);}}
}
#[test]fn s188_value_descriptor_strict_scope_and_invalid_bounds(){
    let (i,r)=instance();let base=s188_recipe(vec![s188_value("v","control.number@1",json!(0.5))],s188_link("v","field"),"data","data8.r");
    let mut valid=base.clone();valid["nodes"][0]["valueDescriptor"]=json!({"default":0.4,"min":0.1,"max":0.7});
    let p=prepare_recipe_candidate_with_identity(&valid.to_string(),&i,&r).unwrap();
    assert_eq!(p.editor_view["controls"][0]["min"],0.1);assert_eq!(p.editor_view["outputs"][0]["max"],0.7);
    assert_eq!(p.editor_view["controls"][0]["default"],0.4);
    for malformed in [json!({"default":0.4,"min":0.8,"max":0.2}),json!({"default":0.8,"min":0.1,"max":0.7}),json!({"min":0.1}),json!({"default":0.4,"quantity":"length"}),json!({"default":0.4,"min":[0,0]}),json!({"default":0.4,"max":0.45})]{
        let mut d=base.clone();d["nodes"][0]["valueDescriptor"]=malformed;
        assert!(prepare_recipe_candidate(&d.to_string(),&i,&r).is_err(),"{}",d["nodes"]);
    }
    let mut spatial=valid.clone();spatial["nodes"][0]["op"]=json!("field.constant.float@1");spatial["outputs"][0]["source"]["port"]=json!("out");
    assert!(prepare_recipe_candidate(&spatial.to_string(),&i,&r).is_err());
    let mut arithmetic=valid.clone();arithmetic["nodes"][0]["op"]=json!("control.add.scalar@1");arithmetic["nodes"][0]["inputs"]=json!({"a":s188_local(json!(0.2)),"b":s188_local(json!(0.3))});arithmetic["outputs"][0]["source"]["port"]=json!("out");
    assert!(prepare_recipe_candidate(&arithmetic.to_string(),&i,&r).is_err());
}
#[test]fn s188_vector_and_channel_field_math_numeric_oracles(){
    let nodes=vec![s188_value("a","control.vector2@1",json!([0.3,0.1])),s188_value("b","control.vector2@1",json!([0.3,0.7])),
        s188_node("sum","vector.add2@1",json!({"a":s188_link("a","field"),"b":s188_link("b","field")})),
        s188_node("scaled","vector.scale2@1",json!({"v":s188_link("sum","out"),"scale":s188_local(json!(0.5))})),
        s188_node("split","coord.split@1",json!({"uv":s188_link("scaled","out")})),
        s188_node("length","vector.length2@1",json!({"v":s188_link("scaled","out")}))];
    for (node,port,expected) in [("split","u",0.3),("split","v",0.4),("length","out",0.5)]{
        s188_constant_oracle(nodes.clone(),s188_link(node,port),"data","data8.r",&[expected]);
    }
    let nodes=vec![s188_value("rgb","control.color@1",json!([0.2,0.4,0.8])),
        s188_node("split","channel.splitRGB@1",json!({"color":s188_link("rgb","field")})),
        s188_node("pack","channel.packData@1",json!({"r":s188_link("split","b"),"g":s188_link("split","r"),"b":s188_link("split","g")})),
        s188_node("unpack","channel.splitData@1",json!({"data":s188_link("pack","out")})),
        s188_node("combine","channel.combineRGB@1",json!({"r":s188_link("unpack","r"),"g":s188_link("unpack","g"),"b":s188_link("unpack","b")}))];
    s188_constant_oracle(nodes,s188_link("combine","out"),"color","srgb8.rgb",&[0.8,0.2,0.4]);
}
#[test]fn s188_color_field_math_numeric_oracles(){
    let base=vec![s188_value("a","control.color@1",json!([0.2,0.4,0.8])),s188_value("b","control.color@1",json!([0.5,0.25,0.5])),s188_value("t","control.number@1",json!(0.25))];
    let cases:Vec<(&str,Value,Vec<f32>)>=vec![
        ("color.mix@1",json!({"a":s188_link("a","field"),"b":s188_link("b","field"),"t":s188_link("t","field")}),vec![0.275,0.3625,0.725]),
        ("color.multiply@1",json!({"a":s188_link("a","field"),"b":s188_link("b","field")}),vec![0.1,0.1,0.4]),
        ("color.scaleBias@1",json!({"color":s188_link("a","field"),"scale":s188_local(json!(0.5)),"bias":s188_local(json!(0.1))}),vec![0.2,0.3,0.5]),
        ("color.luminance@1",json!({"color":s188_link("a","field")}),vec![0.38636]),
        ("color.saturation@1",json!({"color":s188_link("a","field"),"amount":s188_local(json!(0.0))}),vec![0.38636,0.38636,0.38636]),
        ("color.gamma@1",json!({"color":s188_link("a","field"),"gamma":s188_local(json!(0.5))}),vec![0.04,0.16,0.64]),
    ];
    for (op,inputs,expected) in cases{let mut nodes=base.clone();nodes.push(s188_node("target",op,inputs));let (semantic,encoding)=if expected.len()==1{("data","data8.r")}else{("color","srgb8.rgb")};s188_constant_oracle(nodes,s188_link("target","out"),semantic,encoding,&expected);}
    let nodes=vec![s188_value("rgb","control.color@1",json!([0.8,0.4,0.2])),s188_value("alpha","control.number@1",json!(0.5)),
        s188_node("fg","channel.withAlpha@1",json!({"rgb":s188_link("rgb","field"),"alpha":s188_link("alpha","field")})),s188_value("bg","control.color4@1",json!([0.2,0.6,0.8,0.5])),
        s188_node("over","color.over@1",json!({"foreground":s188_link("fg","out"),"background":s188_link("bg","field")})),s188_node("split","channel.splitRGBA@1",json!({"rgba":s188_link("over","out")}))];
    s188_constant_oracle(nodes.clone(),s188_link("over","out"),"colorAlpha","srgb8.rgba",&[0.6,0.46666667,0.4,0.75]);
    s188_constant_oracle(nodes.clone(),s188_link("split","alpha"),"data","data8.r",&[0.75]);
    s188_constant_oracle(nodes,s188_link("split","rgb"),"color","srgb8.rgb",&[0.6,0.46666667,0.4]);
}
#[test]fn s188_mask_field_math_numeric_oracles(){
    let base=vec![s188_value("a","control.mask@1",json!(0.25)),s188_value("b","control.mask@1",json!(0.6))];
    for (op,expected) in [("mask.union@1",0.6),("mask.intersection@1",0.25),("mask.difference@1",0.0),("mask.xor@1",0.35),("mask.multiply@1",0.15),("mask.add@1",0.85),("mask.invert@1",0.75)]{
        let mut nodes=base.clone();let inputs=if op=="mask.invert@1"{json!({"mask":s188_link("a","field")})}else{json!({"a":s188_link("a","field"),"b":s188_link("b","field")})};nodes.push(s188_node("target",op,inputs));
        s188_constant_oracle(nodes,s188_link("target","out"),"mask","data8.r",&[expected]);
    }
}
#[test]fn s188_whole_lattice_normalize_uses_global_extrema_and_constant_zero(){
    let nodes=vec![s188_node("gradient","pattern.gradient@1",json!({"mode":s188_local(json!("linear")),"axis":s188_local(json!("u"))})),
        s188_node("affine","math.scaleBias@1",json!({"x":s188_link("gradient","out"),"scale":s188_local(json!(-2.0)),"bias":s188_local(json!(0.25))})),
        s188_node("normalize","filter.normalize@1",json!({"source":s188_link("affine","out")}))];
    let pixels=s188_pixels(&s188_recipe(nodes,s188_link("normalize","out"),"data","data8.r"));
    for row in pixels.chunks_exact(4){for (p,e) in row.iter().zip([1.0,2.0/3.0,1.0/3.0,0.0]){assert!((p[0]-e).abs()<1e-6);}}
    let nodes=vec![s188_value("a","control.number@1",json!(-2.5)),s188_node("normalize","filter.normalize@1",json!({"source":s188_link("a","field")}))];
    s188_constant_oracle(nodes,s188_link("normalize","out"),"data","data8.r",&[0.0]);
}

// S190: independent analytic expectations through the editable PCS path.
#[test]fn s190_coordinate_transform_wrap_displace_numeric_oracle(){
    let uv=vec![s188_node("uv","coord.uv@1",json!({})),s188_node("split","coord.split@1",json!({"uv":s188_link("uv","out")}))];
    for (port,axis) in [("u",0),("v",1)]{let p=s188_pixels(&s188_recipe(uv.clone(),s188_link("split",port),"data","data8.r"));assert_eq!(p.len(),12);for (i,v) in p.iter().enumerate(){let e=if axis==0{((i%4) as f32+0.5)/4.0}else{((i/4) as f32+0.5)/3.0};assert!((v[0]-e).abs()<2e-5);}}
    let nodes=vec![s188_value("uv","control.vector2@1",json!([0.25,0.5])),s188_value("delta","control.vector2@1",json!([0.1,-0.2])),
        s188_node("transform","coord.transform@1",json!({"uv":s188_link("uv","field"),"scale":s188_local(json!([2,1])),"rotationRad":s188_local(json!(90)),"offset":s188_local(json!([0.125,0.25])),"pivot":s188_local(json!([0,0]))})),
        s188_node("wrap","coord.wrap@1",json!({"uv":s188_link("transform","out")})),
        s188_node("displace","warp.displace@1",json!({"uv":s188_link("wrap","out"),"displacement":s188_link("delta","field"),"strength":s188_local(json!(0.5))})),
        s188_node("split","coord.split@1",json!({"uv":s188_link("displace","out")})),
        s188_node("combine","coord.combine@1",json!({"u":s188_link("split","u"),"v":s188_link("split","v")})),
        s188_node("splitResult","coord.split@1",json!({"uv":s188_link("combine","out")}))];
    for (port,e) in [("u",0.675),("v",0.65)]{s188_constant_oracle(nodes.clone(),s188_link("splitResult",port),"data","data8.r",&[e]);}
}
#[test]fn s190_masked_blend_and_tone_numeric_oracles(){
    let base=vec![s188_value("a","control.number@1",json!(0.2)),s188_value("b","control.number@1",json!(0.8)),s188_value("mask","control.number@1",json!(0.5))];
    for (mode,e) in [("mix",0.35),("multiply",0.19),("screen",0.36),("add",0.4),("subtract",0.0),("min",0.2),("max",0.35)]{
        let mut nodes=base.clone();nodes.push(s188_node("target","math.blend@1",json!({"a":s188_link("a","field"),"b":s188_link("b","field"),"mask":s188_link("mask","field"),"opacity":s188_local(json!(0.5)),"blendMode":s188_local(json!(mode))})));
        s188_constant_oracle(nodes,s188_link("target","out"),"data","data8.r",&[e]);
    }
    let nodes=vec![s188_value("a","control.color@1",json!([0.2,0.4,0.8])),s188_value("b","control.color@1",json!([0.8,0.5,0.2])),s188_value("mask","control.number@1",json!(0.5)),s188_node("target","color.blend@1",json!({"a":s188_link("a","field"),"b":s188_link("b","field"),"mask":s188_link("mask","field"),"opacity":s188_local(json!(0.5)),"blendMode":s188_local(json!("multiply"))}))];
    s188_constant_oracle(nodes,s188_link("target","out"),"color","srgb8.rgb",&[0.19,0.35,0.64]);
    let nodes=vec![s188_value("a","control.number@1",json!(0.5)),s188_node("target","filter.levels@1",json!({"source":s188_link("a","field"),"black":s188_local(json!(0.25)),"white":s188_local(json!(0.75)),"gamma":s188_local(json!(2)),"outLow":s188_local(json!(0.1)),"outHigh":s188_local(json!(0.9))}))];
    s188_constant_oracle(nodes,s188_link("target","out"),"data","data8.r",&[0.1+0.8*0.5f32.sqrt()]);
    for (op,value_op,value,semantic,encoding,expected) in [("filter.curves@1","control.number@1",json!(0.375),"data","data8.r",vec![0.4]),("color.curves@1","control.color@1",json!([0.25,0.375,0.75]),"color","srgb8.rgb",vec![0.1,0.4,0.8])]{
        let nodes=vec![s188_value("a",value_op,value),s188_node("target",op,json!({"source":s188_link("a","field"),"y0":s188_local(json!(0)),"y1":s188_local(json!(0.1)),"y2":s188_local(json!(0.7)),"y3":s188_local(json!(0.8)),"y4":s188_local(json!(1))}))];
        s188_constant_oracle(nodes,s188_link("target","out"),semantic,encoding,&expected);
    }
    let nodes=vec![s188_value("a","control.number@1",json!(0.375)),s188_node("target","color.ramp@1",json!({"x":s188_link("a","field"),"stops":s188_local(json!([{"position":0,"color":[0,0,0]},{"position":0.5,"color":[0.8,0.4,0.2]},{"position":1,"color":[1,1,1]}]))}))];
    s188_constant_oracle(nodes,s188_link("target","out"),"color","srgb8.rgb",&[0.6,0.3,0.15]);
}
fn s190_gradient(axis:&str)->Value{s188_node("gradient","pattern.gradient@1",json!({"mode":s188_local(json!("linear")),"axis":s188_local(json!(axis))}))}
#[test]fn s190_filter_boundary_and_resample_numeric_oracles(){
    for (op,boundary,e) in [("filter.dilate@1","clamp",[0.375,0.625,0.875,0.875]),("filter.erode@1","clamp",[0.125,0.125,0.375,0.625]),("filter.dilate@1","wrap",[0.875,0.625,0.875,0.875]),("filter.erode@1","wrap",[0.125,0.125,0.375,0.125])]{
        let nodes=vec![s190_gradient("u"),s188_node("target",op,json!({"source":s188_link("gradient","out"),"radiusPx":s188_local(json!(1)),"boundary":s188_local(json!(boundary))}))];
        let pixels=s188_pixels(&s188_recipe(nodes,s188_link("target","out"),"data","data8.r"));assert_eq!(pixels.len(),12);for row in pixels.chunks_exact(4){for (p,e) in row.iter().zip(e){assert!((p[0]-e).abs()<2e-5,"{op} {boundary}");}}
    }
    let nodes=vec![s188_value("a","control.number@1",json!(0.375)),s188_node("target","filter.blur@1",json!({"source":s188_link("a","field"),"sigmaPx":s188_local(json!(1)),"boundary":s188_local(json!("wrap"))}))];
    s188_constant_oracle(nodes,s188_link("target","out"),"data","data8.r",&[0.375]);
    for (interpolation,uv,e) in [("nearest",[0.375,0.5],0.375),("bilinear",[0.5,0.5],0.5)]{
        let nodes=vec![s190_gradient("u"),s188_value("uv","control.vector2@1",json!(uv)),s188_node("target","field.resample.float@1",json!({"source":s188_link("gradient","out"),"uv":s188_link("uv","field"),"interpolation":s188_local(json!(interpolation)),"boundary":s188_local(json!("clamp"))}))];
        s188_constant_oracle(nodes,s188_link("target","out"),"data","data8.r",&[e]);
    }
}
#[test]fn s190_metric_height_normal_and_rnm_numeric_oracles(){
    for axis in ["u","v"]{
        let nodes=vec![s190_gradient(axis),s188_node("direct","normal.fromHeight@1",json!({"height":s188_link("gradient","out"),"amplitudeMm":s188_local(json!(100)),"boundary":s188_local(json!("clamp"))})),
            s188_node("height","height.fromScalar@1",json!({"source":s188_link("gradient","out"),"amplitudeMm":s188_local(json!(100)),"baseMm":s188_local(json!(7))})),
            s188_node("metric","height.normal@1",json!({"height":s188_link("height","height")})),s188_node("flat","normal.flat@1",json!({})),
            s188_node("strong","normal.strength@1",json!({"normal":s188_link("metric","out"),"strength":s188_local(json!(2))})),s188_node("flip","normal.flipGreen@1",json!({"normal":s188_link("strong","out")})),
            s188_node("combine","normal.combine@1",json!({"base":s188_link("flat","out"),"detail":s188_link("flip","out")}))];
        for (target,mult,flip) in [("direct",1.0f32,false),("metric",1.0,false),("combine",2.0,true)]{
            let pixels=s188_pixels(&s188_recipe(nodes.clone(),s188_link(target,"out"),"normalTS","normal8.rgb"));assert_eq!(pixels.len(),12);
            for (i,p) in pixels.iter().enumerate(){let at=if axis=="u"{i%4}else{i/4};let last=if axis=="u"{3}else{2};let slope=mult*if at==0||at==last{0.5}else{1.0};let n=(1.0+slope*slope).sqrt();let expected=if axis=="u"{[-slope/n,0.0,1.0/n]}else{[0.0,if flip{slope/n}else{-slope/n},1.0/n]};for j in 0..3{assert!((p[j]-expected[j]).abs()<2e-5,"{axis} {target} {i} {j}");}}
        }
    }
}

#[test]fn s191_all_retired_mask_primitives_match_editable_pcs_at_nondefault_metric_context(){
    let (mut i,r)=instance();i.bake.width=79;i.bake.height=47;i.tile_size_mm=[140.,90.];
    let policy=authoring::policy_projection();
    for op in policy["dualShapes"].as_array().unwrap(){
        let op=op.as_str().unwrap();let mut lesson=shape_example(op).unwrap();lesson["tile"]["defaultSizeMm"]=json!([140,90]);
        let mut strict=lesson.clone();strict["schema"]=json!(crate::contract::RECIPE_SCHEMA);strict["parameters"]=json!([]);strict["nodes"][0]["op"]=json!(op.replace("shape2.","maskShape."));
        let sig=registry::signature(op).unwrap();
        for center in [[-13,7],[9,-11]]{
            i.overrides.insert("centerMm".into(),json!(center));
            for port in &sig.inputs{let value=if port.id=="centerMm"{json!(center)}else{authoring::parameter_metadata(op,&port.id).unwrap()["default"].clone()};strict["nodes"][0]["inputs"][&port.id]=json!({"value":value});}
            let a=prepare_recipe_candidate(&lesson.to_string(),&i,&r).unwrap_or_else(|e|panic!("{op}: {e}"));
            let mut plain=i.clone();plain.overrides.clear();let b=crate::prepare(&crate::parse_recipe(&strict.to_string()).unwrap(),&plain,&r).unwrap();
            let x=pixels(&a);let y=pixels(&b);assert_eq!(x,y,"{op} at {center:?}");assert!(x.iter().any(|p|p[0]>0.)&&x.iter().any(|p|p[0]==0.));
        }
        i.overrides.clear();
    }
}

#[test]fn f1_generator_broadcast_numeric_oracles(){
    let cases=[
        ("math.max@1","a","control.number@1",json!(0.75),json!({"b":{"value":0.25}}),"data","data8.r",vec![0.75]),
        ("math.pow@1","b","control.number@1",json!(2),json!({"a":{"value":0.5}}),"data","data8.r",vec![0.25]),
        ("color.multiply@1","a","control.color@1",json!([0.2,0.4,0.8]),json!({"b":{"value":[0.5,0.25,0.5]}}),"color","srgb8.rgb",vec![0.1,0.1,0.4]),
        ("mask.difference@1","b","control.mask@1",json!(0.25),json!({"a":{"value":0.75}}),"mask","data8.r",vec![0.5]),
        ("channel.combineRGB@1","g","control.number@1",json!(0.6),json!({"r":{"value":0.2},"b":{"value":0.4}}),"color","srgb8.rgb",vec![0.2,0.6,0.4]),
    ];
    for (op,port,control,value,mut inputs,semantic,encoding,expected) in cases{
        inputs[port]=s188_link("driver","out");
        let nodes=vec![s188_value("driver",control,value.clone()),s188_node("target",op,inputs.clone())];
        s188_constant_oracle(nodes.clone(),s188_link("target","out"),semantic,encoding,&expected);
        let direct=s188_recipe(nodes,s188_link("target","out"),semantic,encoding);
        inputs[port]=literal(value);
        let explicit=s188_recipe(vec![s188_node("target",op,inputs)],s188_link("target","out"),semantic,encoding);
        let (i,r)=instance();equivalent(&prepare_recipe_candidate(&direct.to_string(),&i,&r).unwrap(),&prepare_recipe_candidate(&explicit.to_string(),&i,&r).unwrap());
    }
    // A forged edge cannot bypass quantity or physical coverage constraints.
    for (control,value,op,port,semantic,code) in [
        ("control.number@1",json!(0.5),"mask.invert@1","mask","mask","PCS_QUANTITY_MISMATCH"),
        ("control.length@1",json!(5),"math.abs@1","x","data","PCS_QUANTITY_MISMATCH"),
        ("control.mask@1",json!(1.1),"mask.invert@1","mask","mask","PCS_CONSTRAINT")
    ]{
        let mut inputs=json!({});inputs[port]=s188_link("driver","out");
        let raw=s188_recipe(vec![s188_value("driver",control,value),s188_node("target",op,inputs)],s188_link("target","out"),semantic,"data8.r");
        let (i,r)=instance();assert_eq!(prepare_recipe_candidate(&raw.to_string(),&i,&r).unwrap_err().code,code);
    }
}

// Pattern and seeded-noise review through ordinary /0.4 native authoring,
// including nondefault descriptors, actual pixels and independent known values.
#[test]fn f1_generator_pattern_noise_numeric_oracles(){
    let cases=[
        ("pattern.checker@2",json!({"cells":s188_local(json!([2,2]))})),
        ("pattern.stripe@2",json!({"count":s188_local(json!(2)),"duty":s188_local(json!(0.6)),"axis":s188_local(json!("u"))})),
        ("pattern.grid@2",json!({"cells":s188_local(json!([2,2])),"lineFraction":s188_local(json!(0.4))})),
        ("pattern.dot@2",json!({"cells":s188_local(json!([2,2])),"radius":s188_local(json!(0.35))})),
        ("pattern.brick@2",json!({"columns":s188_local(json!(2)),"rows":s188_local(json!(2)),"mortar":s188_local(json!(0.2)),"stagger":s188_local(json!(true))})),
    ];
    for (op,inputs) in cases{
        let d=s188_recipe(vec![s188_node("target",op,inputs)],s188_link("target","mask"),"mask","data8.r");
        let p=s188_pixels(&d);
        for (i,pixel) in p.iter().enumerate(){
            let u=(i%4) as f64/4.+0.125;let v=(i/4) as f64/3.+1./6.;
            let x=u*2.;let y=v*2.;let a=x.fract();let b=y.fract();
            let expected=match op{
                "pattern.checker@2"=>((x.floor() as i32+y.floor() as i32)%2)==1,
                "pattern.stripe@2"=>a<0.6,
                "pattern.grid@2"=>a.min(1.-a).min(b.min(1.-b))<0.2,
                "pattern.dot@2"=>(a-0.5).hypot(b-0.5)<0.35,
                "pattern.brick@2"=>{let col=(x+0.5*(y.floor() as i32%2) as f64).fract();(0.1..0.9).contains(&col)&&(0.1..0.9).contains(&b)},
                _=>unreachable!()
            };
            assert_eq!(pixel[0],if expected{1.}else{0.},"{op} pixel {i}");
        }
    }
    // Lattice-origin SHA-256 golden numbers derived independently from the
    // documented RNG wire: target, seed=1, offset=7, cell=(0,0), lane=0.
    // 3-octave fBm weights 1, 1/2, 1/4; gradient at lattice origin is zero.
    let values=[
        ("noise.value@1",json!({}),"out",[0.,0.],0.945237398147583f32),
        ("noise.fbm@1",json!({"octaves":s188_local(json!(3)),"lacunarity":s188_local(json!(2)),"gain":s188_local(json!(0.5))}),"out",[0.,0.],0.7283004948071071f32),
        ("noise.gradient@1",json!({}),"out",[0.,0.],0.),
        ("noise.worley@1",json!({"jitter":s188_local(json!(0))}),"f1",[0.25,0.25],0.),
        ("noise.worley@1",json!({"jitter":s188_local(json!(0))}),"f2",[0.25,0.25],1.),
        ("noise.worley@1",json!({"jitter":s188_local(json!(0))}),"cellId",[0.25,0.25],0.7614663243293762f32)
    ];
    for (op,mut inputs,port,uv,expected) in values{
        inputs["cells"]=s188_local(json!([2,2]));inputs["seedOffset"]=s188_local(json!(7));inputs["uv"]=s188_link("uv","field");
        let nodes=vec![s188_value("uv","control.vector2@1",json!(uv)),s188_node("target",op,inputs)];
        let mut d=s188_recipe(nodes,s188_link("target",port),"data","data8.r");d["tile"]["boundary"]=json!("wrap");
        let p=s188_pixels(&d);assert!(p.iter().all(|v|(v[0]-expected).abs()<2e-6),"{op}/{port}: {:?}",p[0]);
        d["nodes"][0]["inputs"]["value"]=s188_local(json!([uv[0]+1.,uv[1]-1.]));
        assert_eq!(p,s188_pixels(&d),"{op}/{port} integer-repeat Wrap");
    }
    for (op,inputs) in [("pattern.checker@2",json!({"cells":s188_local(json!([3,2]))})),("pattern.brick@2",json!({"columns":s188_local(json!(2)),"rows":s188_local(json!(3)),"mortar":s188_local(json!(0.2)),"stagger":s188_local(json!(true))}))]{
        let mut d=s188_recipe(vec![s188_node("target",op,inputs)],s188_link("target","mask"),"mask","data8.r");d["tile"]["boundary"]=json!("wrap");
        let (i,r)=instance();assert!(prepare_recipe_candidate(&d.to_string(),&i,&r).is_err(),"{op} incompatible period");
    }
}
