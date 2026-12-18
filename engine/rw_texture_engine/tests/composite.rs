//! SC-5a1 native proof: no Host, no UI, no intermediate PNG between calls.
use rw_texture_engine::{parse_recipe, parse_instance, prepare, prepare_with_recipes, generate, generate_encoded, validate_generated_payload, png_height_range, ClippingPolicy, ResolvedRecipeRevision, ResourceRef, HeightRange, Plan};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn graph(id: &str, nodes: Vec<Value>, outputs: Vec<Value>) -> Value {
    json!({"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":id,"tile":{"defaultSizeMm":[100,60],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":nodes,"outputs":outputs})
}
fn node(id: &str, op: &str, inputs: Value) -> Value { json!({"id":id,"op":op,"inputs":inputs}) }
fn output(id: &str, semantic: &str, encoding: &str, node: &str, port: &str) -> Value { json!({"id":id,"semantic":semantic,"encoding":encoding,"source":{"node":node,"port":port}}) }
fn record(recipe: Value) -> (String, Value) {
    let r = json!({"schema":"rw.texture.recipeRevision/1","name":"Composite fixture","recipe":recipe});
    let key = format!("{:x}", Sha256::digest(serde_json::to_vec(&r).unwrap()));
    (key, r)
}
fn resolved(recipe: Value) -> ResolvedRecipeRevision {
    let (key, r) = record(recipe); ResolvedRecipeRevision::from_record(&key, &r.to_string()).unwrap()
}
fn dep(revision: &ResolvedRecipeRevision) -> Value {
    json!({"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{}",revision.revision_key()),"acceptedRevision":1}})
}
fn constant() -> Value {
    let mut r = graph("graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", vec![node("constant","field.constant.float@1",json!({"value":{"param":"amount"}}))], vec![output("data","data","data16.r","constant","out")]);
    r["parameters"] = json!([{"id":"amount","type":"U.float","default":0.25,"min":0,"max":1}]); r
}
fn call(id: &str, dependency: &str, value: Value) -> Value { node(id,"recipe.call@1",json!({"recipe":{"dependency":dependency},"p.amount":value})) }
fn parent(revision: &ResolvedRecipeRevision) -> Value {
    let mut r = graph("fixture", vec![call("left","child",json!({"param":"amount"})),call("right","child",json!({"value":0.25})),node("sum","math.add@1",json!({"a":{"node":"left","port":"data"},"b":{"node":"right","port":"data"}}))], vec![output("result","data","data16.r","sum","out")]);
    r["dependencies"]["child"] = dep(revision); r["parameters"] = json!([{"id":"amount","type":"U.float","default":0.25,"min":0,"max":1}]); r
}
fn pin() -> ResourceRef { ResourceRef{scope:"SELF".into(),resource_uid:"transient_graph_preview".into(),accepted_revision:1,library_uid:None} }
fn instance(outputs: Vec<&str>, overrides: Value) -> rw_texture_engine::Instance {
    parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":{"scope":"SELF","resourceUid":"transient_graph_preview","acceptedRevision":1},"overrides":overrides,"seed":42,"tileSizeMm":[100,60],"bake":{"width":32,"height":16,"profile":"rw.pt.cpu.preview/1","outputs":outputs}}).to_string()).unwrap()
}
fn plan(r: &Value, revisions: &[ResolvedRecipeRevision], outputs: Vec<&str>, overrides: Value) -> rw_texture_engine::Result<Plan> {
    prepare_with_recipes(&parse_recipe(&r.to_string())?, &instance(outputs,overrides), &pin(), revisions)
}

#[test]
fn exact_interface_and_record_admission() {
    let (key, mut r) = record(constant()); let revision = ResolvedRecipeRevision::from_record(&key,&r.to_string()).unwrap();
    let i = revision.interface().unwrap(); assert_eq!(i.revision_key,key); assert_eq!(i.inputs[0].id,"recipe"); assert_eq!(i.inputs[1].id,"p.amount"); assert_eq!(i.inputs[1].ty.as_str(),"U.float"); assert_eq!(i.outputs[0].id,"data"); assert_eq!(i.outputs[0].ty.as_str(),"F.float");
    r["recipe"]["parameters"][0]["default"] = json!(0.75); assert!(ResolvedRecipeRevision::from_record(&key,&r.to_string()).is_err());
    assert!(ResolvedRecipeRevision::from_record(&key,&format!("{{\"schema\":\"duplicate\",{}", &r.to_string()[1..])).is_err());
    assert!(!rw_texture_engine::describe_registry().iter().any(|o|o.id=="recipe.call@1"));
}
#[test]
fn repeated_calls_share_planner_and_keep_root_identity() {
    let child = resolved(constant()); let mut r = parent(&child); let a = plan(&r,std::slice::from_ref(&child),vec!["result"],json!({})).unwrap();
    assert_eq!(a.step_count(),3); let da = generate(&a,||false).unwrap(); assert!(da.outputs[0].pixels.iter().all(|p|p[0]==0.5));
    let b = plan(&r,std::slice::from_ref(&child),vec!["result"],json!({"amount":0.5})).unwrap(); let db = generate(&b,||false).unwrap(); assert!(db.outputs[0].pixels.iter().all(|p|p[0]==0.75));
    assert_eq!(a.semantic_identity().recipe_sha256,b.semantic_identity().recipe_sha256); assert_ne!(a.semantic_identity().generation_sha256,b.semantic_identity().generation_sha256);
    r["nodes"].as_array_mut().unwrap().reverse(); let c = plan(&r,&[child],vec!["result"],json!({})).unwrap(); assert_eq!(a.semantic_identity(),c.semantic_identity()); assert_eq!(da.outputs[0].pixels,generate(&c,||false).unwrap().outputs[0].pixels);
    assert!(prepare(&parse_recipe(&r.to_string()).unwrap(),&instance(vec!["result"],json!({})),&pin()).is_err());
}
#[test]
fn nested_exact_calls_and_pin_change() {
    let child=resolved(constant()); let mut middle=parent(&child); middle["id"]=json!("graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"); let nested=resolved(middle.clone());
    let mut root=graph("fixture",vec![call("outer","middle",json!({"value":0.5}))],vec![output("result","data","data16.r","outer","result")]); root["dependencies"]["middle"]=dep(&nested);
    let p=plan(&root,&[nested.clone(),child.clone()],vec!["result"],json!({})).unwrap(); assert_eq!(p.step_count(),3); assert!(generate(&p,||false).unwrap().outputs[0].pixels.iter().all(|x|x[0]==0.75));
    assert!(plan(&root,&[nested.clone()],vec!["result"],json!({})).is_err());
    middle["nodes"][1]["inputs"]["p.amount"]["value"]=json!(0.125); let changed=resolved(middle); root["dependencies"]["middle"]=dep(&changed);
    let q=plan(&root,&[changed,child],vec!["result"],json!({})).unwrap(); assert_ne!(p.semantic_identity().recipe_sha256,q.semantic_identity().recipe_sha256); assert!(generate(&q,||false).unwrap().outputs[0].pixels.iter().all(|x|x[0]==0.625));
}
#[test]
fn reject_wrong_pin_type_bounds_and_output_even_if_unselected() {
    let child=resolved(constant()); let r=parent(&child); let closure=std::slice::from_ref(&child);
    assert_eq!(plan(&r,&[],vec!["result"],json!({})).unwrap_err().code,"PT_DEPENDENCY");
    for (field,v,code) in [("acceptedRevision",json!(2),"PT_DEPENDENCY"),("resourceUid",json!(format!("workspace_recipe_revision_{}","b".repeat(64))),"PT_DEPENDENCY")] {
        let mut bad=r.clone();bad["dependencies"]["child"]["ref"][field]=v;assert_eq!(plan(&bad,closure,vec!["result"],json!({})).unwrap_err().code,code);
    }
    let mut bad=r.clone();bad["nodes"][0]["inputs"]["p.amount"]=json!({"value":2});assert_eq!(plan(&bad,closure,vec!["result"],json!({})).unwrap_err().code,"PT_RANGE");
    let mut bad=r.clone();bad["nodes"][0]["inputs"]["p.amount"]=json!({"node":"sum","port":"out"});assert_eq!(plan(&bad,closure,vec!["result"],json!({})).unwrap_err().code,"PT_TYPE");
    let mut bad=r.clone();bad["nodes"][0]["inputs"].as_object_mut().unwrap().remove("p.amount");assert_eq!(plan(&bad,closure,vec!["result"],json!({})).unwrap_err().code,"PT_SCHEMA");
    let mut bad=r.clone();bad["tile"]["boundary"]=json!("wrap");assert_eq!(plan(&bad,closure,vec!["result"],json!({})).unwrap_err().code,"PT_RANGE");
    let mut bad_child=constant();bad_child["outputs"].as_array_mut().unwrap().push(output("unused","mask","data8.r","constant","out"));let wrong=resolved(bad_child);let bad=parent(&wrong);assert_eq!(plan(&bad,&[wrong],vec!["result"],json!({})).unwrap_err().code,"PT_TYPE");
    let mut bad=r.clone();bad["nodes"].as_array_mut().unwrap().push(node("loop","math.abs@1",json!({"x":{"node":"loop","port":"out"}})));assert_eq!(plan(&bad,closure,vec!["result"],json!({})).unwrap_err().code,"PT_CYCLE");
}
#[test]
fn depth_and_call_budget_are_checked_before_evaluation() {
    let mut closure=vec![resolved(constant())];
    for depth in 1..=9 {
        let mut r=graph(&format!("graph_{depth:032x}"),vec![call("nested","child",json!({"param":"amount"}))],vec![output("data","data","data16.r","nested","data")]);
        r["dependencies"]["child"]=dep(closure.last().unwrap());r["parameters"]=constant()["parameters"].clone();closure.push(resolved(r));
    }
    let r=parent(closure.last().unwrap());assert_eq!(plan(&r,&closure,vec!["result"],json!({})).unwrap_err().code,"PT_BUDGET");
    let child=&closure[0];let nodes=(0..65).map(|i|call(&format!("call{i}"),"child",json!({"value":0.25}))).collect();let mut root=graph("fixture",nodes,vec![output("result","data","data16.r","call0","data")]);root["dependencies"]["child"]=dep(child);assert_eq!(plan(&root,std::slice::from_ref(child),vec!["result"],json!({})).unwrap_err().code,"PT_BUDGET");
}
#[test]
fn namespace_noise_is_independent_and_order_stable() {
    let child=resolved(graph("graph_cccccccccccccccccccccccccccccccc",vec![node("uv","coord.uv@1",json!({})),node("noise","noise.value@1",json!({"uv":{"node":"uv","port":"out"},"cells":{"value":[4,4]},"seedOffset":{"value":0}}))],vec![output("data","data","data16.r","noise","out")]));
    let mut r=graph("fixture",vec![node("left","recipe.call@1",json!({"recipe":{"dependency":"child"}})),node("right","recipe.call@1",json!({"recipe":{"dependency":"child"}}))],vec![output("left","data","data16.r","left","data"),output("right","data","data16.r","right","data")]); r["dependencies"]["child"]=dep(&child);
    let a=generate(&plan(&r,std::slice::from_ref(&child),vec!["left","right"],json!({})).unwrap(),||false).unwrap();assert_ne!(a.outputs[0].pixels,a.outputs[1].pixels);
    r["nodes"].as_array_mut().unwrap().reverse();let b=generate(&plan(&r,&[child],vec!["left","right"],json!({})).unwrap(),||false).unwrap();assert_eq!(a.outputs[0].pixels,b.outputs[0].pixels);assert_eq!(a.outputs[1].pixels,b.outputs[1].pixels);
}
#[test]
fn multi_output_physical_profile_through_call_keeps_height_range() {
    let mut source:Value=serde_json::from_str(include_str!("../resources/recipes/raised_beveled_panel.json")).unwrap();source["id"]=json!("graph_dddddddddddddddddddddddddddddddd");source.as_object_mut().unwrap().remove("presentation");let child=resolved(source.clone());
    let mut r=graph("fixture",vec![node("panel","recipe.call@1",json!({"recipe":{"dependency":"child"},"p.depth":{"value":2},"p.bevel":{"value":3}}))],vec![output("height","height","data16.r","panel","height"),output("normal","normalTS","normal8.rgb","panel","normalTS")]);r["dependencies"]["child"]=dep(&child);
    let p=plan(&r,&[child],vec!["height","normal"],json!({})).unwrap();let baked=generate_encoded(&p,ClippingPolicy::Reject,||false).unwrap();validate_generated_payload(&p,&baked).unwrap();let range=HeightRange{min_mm:0.,max_mm:4.};assert_eq!(baked.outputs[0].height_range,Some(range));assert_eq!(png_height_range(&baked.outputs[0].png).unwrap(),Some(range));assert_eq!(baked.outputs[1].height_range,None);
}
#[test]
fn expanded_native_node_budget_is_not_reset_per_call() {
    let source=graph("graph_eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",(0..65).map(|i|node(&format!("constant{i}"),"field.constant.float@1",json!({"value":{"value":0.25}}))).collect(),vec![output("data","data","data16.r","constant0","out")]);
    let child=resolved(source);let mut r=graph("fixture",(0..4).map(|i|node(&format!("call{i}"),"recipe.call@1",json!({"recipe":{"dependency":"child"}}))).collect(),vec![output("result","data","data16.r","call0","data")]);r["dependencies"]["child"]=dep(&child);assert_eq!(plan(&r,&[child],vec!["result"],json!({})).unwrap_err().code,"PT_BUDGET");
}


#[test]
fn mixed_image_calls_share_prepared_source_and_remap_scopes(){
    use rw_texture_engine::{composite_image_key,prepare_with_recipes_and_images,composite_bundle_metadata,ResolvedImage,ImageOperation,encode_import_samples};
    use std::collections::BTreeMap;
    let source=ResourceRef{scope:"SELF".into(),resource_uid:format!("workspace_image_{}_image","a".repeat(64)),accepted_revision:1,library_uid:None};
    let crop0=ImageOperation::Crop{x:0,y:0,width:1,height:1};let crop1=ImageOperation::Crop{x:1,y:0,width:1,height:1};
    let image_dep=|op:ImageOperation|json!({"kind":"IMAGE","ref":{"scope":"SELF","resourceUid":source.resource_uid,"acceptedRevision":1},"imageOperations":[op]});
    let sampler=||node("sample","image.sampleScalar@1",json!({"image":{"dependency":"source"},"uv":{"node":"uv","port":"out"},"channel":{"value":"r"},"interpolation":{"value":"nearest"},"boundary":{"value":"clamp"}}));
    let mut child=graph("graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",vec![node("uv","coord.uv@1",json!({})),sampler()],vec![output("data","data","data16.r","sample","out")]);
    child["dependencies"]["source"]=image_dep(crop1);let child=resolved(child);
    let mut root=graph("fixture",vec![node("uv","coord.uv@1",json!({})),sampler(),node("left","recipe.call@1",json!({"recipe":{"dependency":"child"}})),node("right","recipe.call@1",json!({"recipe":{"dependency":"child"}}))],vec![output("root","data","data16.r","sample","out"),output("left","data","data16.r","left","data"),output("right","data","data16.r","right","data")]);
    root["dependencies"]["source"]=image_dep(crop0);root["dependencies"]["child"]=dep(&child);
    let key0=composite_image_key(&source,&[crop0]).unwrap();let key1=composite_image_key(&source,&[crop1]).unwrap();assert_ne!(key0,key1);
    let png=encode_import_samples(2,1,1,8,&[64,192]).unwrap();
    let make_images=|png:&[u8]|BTreeMap::from([(key0.clone(),ResolvedImage::decode_prepared(source.clone(),png,"DATA",&[crop0],||false).unwrap()),(key1.clone(),ResolvedImage::decode_prepared(source.clone(),png,"DATA",&[crop1],||false).unwrap())]);
    let images=make_images(&png);let recipe=parse_recipe(&root.to_string()).unwrap();let i=instance(vec!["root","left","right"],json!({}));let closure=std::slice::from_ref(&child);
    let p=prepare_with_recipes_and_images(&recipe,&i,&pin(),closure,&images).unwrap();let d=generate(&p,||false).unwrap();
    assert!(d.outputs[0].pixels.iter().all(|v|(v[0]-64./255.).abs()<1e-6));assert!(d.outputs[1].pixels.iter().all(|v|(v[0]-192./255.).abs()<1e-6));assert_eq!(d.outputs[1].pixels,d.outputs[2].pixels);
    let (identity,ranges)=composite_bundle_metadata(&recipe,&i,closure).unwrap();assert_eq!(identity,p.semantic_identity().recipe_sha256);assert_eq!(ranges.len(),3);assert!(ranges.values().all(Option::is_none));
    let mut missing=images.clone();missing.remove(&key1);assert!(prepare_with_recipes_and_images(&recipe,&i,&pin(),closure,&missing).is_err());
    let mut wrong=images.clone();wrong.insert(key1.clone(),images[&key0].clone());assert!(prepare_with_recipes_and_images(&recipe,&i,&pin(),closure,&wrong).is_err());
    let changed=encode_import_samples(2,1,1,8,&[65,192]).unwrap();let q=prepare_with_recipes_and_images(&recipe,&i,&pin(),closure,&make_images(&changed)).unwrap();assert_eq!(q.semantic_identity().recipe_sha256,p.semantic_identity().recipe_sha256);assert_ne!(q.semantic_identity().generation_sha256,p.semantic_identity().generation_sha256);
}

#[test]
fn extended_field_inputs_default_override_and_nested_aliases(){
    let mut child=graph("graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",vec![node("fallback","field.constant.float@1",json!({"value":{"value":0.25}})),node("abs","math.abs@1",json!({"x":{"node":"fallback","port":"out"}}))],vec![output("data","data","data16.r","abs","out")]);
    child["compositeInputs"]=json!([{"id":"signal","type":"F.float","target":{"node":"abs","port":"x"}}]);
    child["compositeExports"]=json!([{"id":"raw","type":"F.float","source":{"node":"abs","port":"out"}}]);
    let leaf=resolved(child.clone());let standalone=prepare(&parse_recipe(&child.to_string()).unwrap(),&instance(vec!["data"],json!({})),&pin()).unwrap();assert!(generate(&standalone,||false).unwrap().outputs[0].pixels.iter().all(|p|p[0]==0.25));
    let mut mid=graph("graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",vec![node("nested","recipe.call@1",json!({"recipe":{"dependency":"leaf"},"f.signal":{"node":"fallback","port":"out"}})),node("fallback","field.constant.float@1",json!({"value":{"value":0.5}}))],vec![output("data","data","data16.r","nested","raw")]);
    mid["dependencies"]["leaf"]=dep(&leaf);mid["compositeInputs"]=json!([{"id":"signal","type":"F.float","target":{"node":"nested","port":"f.signal"}}]);mid["compositeExports"]=json!([{"id":"raw","type":"F.float","source":{"node":"nested","port":"raw"}}]);let middle=resolved(mid);
    let mut root=graph("fixture",vec![node("outer","recipe.call@1",json!({"recipe":{"dependency":"mid"},"f.signal":{"node":"source","port":"out"}})),node("source","field.constant.float@1",json!({"value":{"value":0.75}}))],vec![output("result","data","data16.r","outer","raw")]);root["dependencies"]["mid"]=dep(&middle);let closure=[leaf,middle];
    let p=plan(&root,&closure,vec!["result"],json!({})).unwrap();assert!(generate(&p,||false).unwrap().outputs[0].pixels.iter().all(|x|x[0]==0.75));assert_eq!(p.step_count(),2);
    root["nodes"][0]["inputs"].as_object_mut().unwrap().remove("f.signal");let p=plan(&root,&closure,vec!["result"],json!({})).unwrap();assert!(generate(&p,||false).unwrap().outputs[0].pixels.iter().all(|x|x[0]==0.5));
    root["nodes"][0]["inputs"]["f.signal"]=json!({"node":"outer","port":"raw"});assert_eq!(plan(&root,&closure,vec!["result"],json!({})).unwrap_err().code,"PT_CYCLE");
    root["nodes"][0]["inputs"]["f.signal"]=json!({"value":0.75});assert_eq!(plan(&root,&closure,vec!["result"],json!({})).unwrap_err().code,"PT_TYPE");
}
#[test]
fn extended_analytic_instance_sdf_height_exports_preserve_physical_contract(){
    let mut child:Value=serde_json::from_str(include_str!("../resources/recipes/raised_beveled_panel.json")).unwrap();child["id"]=json!("graph_dddddddddddddddddddddddddddddddd");child.as_object_mut().unwrap().remove("presentation");
    child["nodes"].as_array_mut().unwrap().push(node("array","array.linear@1",json!({"shape":{"node":"shape","port":"shape"},"arrayCount":{"value":1},"pitchOrExtentMm":{"value":12},"spacingMode":{"value":"pitch"},"alignment":{"value":"center"},"rotationDeg":{"value":0}})));
    child["nodes"][1]["inputs"]["shape"]=json!({"node":"array","port":"shape"});
    child["compositeInputs"]=json!([{"id":"shape","type":"S.shape2","target":{"node":"array","port":"shape"}}]);child["compositeExports"]=json!([{"id":"geometry","type":"S.shape2","source":{"node":"array","port":"shape"}},{"id":"instances","type":"S.instances2","source":{"node":"array","port":"instances"}},{"id":"distance","type":"F.sdf2","source":{"node":"distance","port":"sdf"}},{"id":"physical","type":"F.height","source":{"node":"profile","port":"height"}}]);
    let child=resolved(child);let mut root=graph("fixture",vec![node("call","recipe.call@1",json!({"recipe":{"dependency":"child"},"p.depth":{"value":2},"p.bevel":{"value":3},"f.shape":{"node":"circle","port":"shape"}})),node("circle","shape2.circle@1",json!({"centerMm":{"value":[0,0]},"radiusMm":{"value":10}})),node("instances","instance.toShape@1",json!({"instances":{"node":"call","port":"instances"}})),node("mask","shape2.coverage@1",json!({"shape":{"node":"instances","port":"shape"}})),node("direct","shape2.coverage@1",json!({"shape":{"node":"call","port":"geometry"}})),node("sdf","sdf.mask@1",json!({"sdf":{"node":"call","port":"distance"},"featherMm":{"value":0}})),node("encode","height.encode@1",json!({"height":{"node":"call","port":"physical"},"minHeightMm":{"value":0},"maxHeightMm":{"value":4}}))],vec![output("height","height","data16.r","encode","out"),output("mask","mask","data8.r","mask","mask"),output("direct","mask","data8.r","direct","mask"),output("sdf","mask","data8.r","sdf","mask")]);root["dependencies"]["child"]=dep(&child);let closure=[child];
    let p=plan(&root,&closure,vec!["height","mask","direct","sdf"],json!({})).unwrap();let g=generate(&p,||false).unwrap();assert_eq!(g.outputs[1].pixels,g.outputs[2].pixels);assert!(g.outputs[0].pixels.iter().any(|p|p[0]>0.49));assert!(g.outputs[0].pixels.iter().any(|p|p[0]==0.));assert_eq!(p.output_height_range("height"),Some(HeightRange{min_mm:0.,max_mm:4.}));
    root["nodes"][0]["inputs"]["f.shape"]=json!({"node":"mask","port":"mask"});assert_eq!(plan(&root,&closure,vec!["height"],json!({})).unwrap_err().code,"PT_TYPE");
}
#[test]
fn extended_interface_admission_rejects_bad_declarations_and_commits_identity(){
    let r=constant();let i=instance(vec!["data"],json!({}));let p=prepare(&parse_recipe(&r.to_string()).unwrap(),&i,&pin()).unwrap();let mut extended=r.clone();extended["compositeExports"]=json!([{"id":"raw","type":"F.float","source":{"node":"constant","port":"out"}}]);let q=prepare(&parse_recipe(&extended.to_string()).unwrap(),&i,&pin()).unwrap();assert_ne!(p.semantic_identity().recipe_sha256,q.semantic_identity().recipe_sha256);assert_eq!(generate(&p,||false).unwrap().outputs[0].pixels,generate(&q,||false).unwrap().outputs[0].pixels);
    for (id,ty,node_id) in [("data","F.float","constant"),("raw","F.height","constant"),("raw","F.float","missing")]{let mut bad=extended.clone();bad["compositeExports"]=json!([{"id":id,"type":ty,"source":{"node":node_id,"port":"out"}}]);assert!(prepare(&parse_recipe(&bad.to_string()).unwrap(),&i,&pin()).is_err());}
    extended["compositeInputs"]=json!([{"id":"external","type":"F.float","target":{"node":"constant","port":"value"}}]);assert!(prepare(&parse_recipe(&extended.to_string()).unwrap(),&i,&pin()).is_err());
}

#[test]
fn global_normalize_exact_recipe_module_matches_expanded_lattice(){
 let nodes=vec![node("uv","coord.uv@1",json!({})),node("gradient","pattern.gradient@1",json!({"uv":{"node":"uv","port":"out"},"mode":{"value":"linear"},"axis":{"value":"v"}})),node("normalize","filter.normalize@1",json!({"source":{"node":"gradient","port":"out"}}))];
 let child=resolved(graph("graph_dddddddddddddddddddddddddddddddd",nodes.clone(),vec![output("data","data","data16.r","normalize","out")]));
 let mut root=graph("fixture",vec![node("module","recipe.call@1",json!({"recipe":{"dependency":"child"}}))],vec![output("result","data","data16.r","module","data")]);root["dependencies"]["child"]=dep(&child);
 let p=plan(&root,&[child],vec!["result"],json!({})).unwrap();let a=generate(&p,||false).unwrap();
 let expanded=graph("fixture",nodes,vec![output("result","data","data16.r","normalize","out")]);let b=generate(&plan(&expanded,&[],vec!["result"],json!({})).unwrap(),||false).unwrap();assert_eq!(a.outputs[0].pixels,b.outputs[0].pixels);
 assert_eq!(a.outputs[0].pixels[0][0],0.);assert_eq!(a.outputs[0].pixels[511][0],1.);
}
