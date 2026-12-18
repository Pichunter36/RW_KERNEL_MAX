//! III-A1.3: executable native POC fixtures, no fabricated field leases.
use rw_material_system::{material_ir::*,generator_sources::GeneratorAddressMode,project_textures::TextureUvTransform};
use rw_texture_engine::{AdmittedFields,ResourceRef,PortType};
use std::collections::BTreeMap;
use serde_json::json;
fn id(v:&str)->String{v.into()}
fn literal(v:f32)->Expr{Expr::Literal(Constant::Mask(v))}
fn mask(op:&str,inputs:&[&str])->Expr{Expr::Mask{operator:op.into(),inputs:inputs.iter().map(|s|id(s)).collect()}}
fn graph(nodes:&[(&str,Expr)],roots:&[(&str,&str)])->Definition{Definition{nodes:nodes.iter().map(|(k,v)|(id(k),v.clone())).collect(),parameters:BTreeMap::new(),roots:roots.iter().map(|(k,v)|(id(k),id(v))).collect()}}
fn run(d:&Definition)->ExecutionPlan{plan(d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap()}
fn root<'a>(p:&'a ExecutionPlan,name:&str)->&'a PlannedNode{&p.nodes()[p.roots()[name]]}
fn fields(extent:u32,revision:u64)->AdmittedFields{
    let r=rw_texture_engine::parse_recipe(include_str!("../../rw_texture_engine/tests/brick_recipe.json")).unwrap();
    let i=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":{"scope":"SELF","resourceUid":"res_brick_recipe_example","acceptedRevision":revision},"overrides":{},"seed":42,"tileSizeMm":[600,300],"bake":{"width":extent,"height":extent,"profile":"rw.pt.cpu.ref/1","outputs":["baseColor","mask","roughness","normal","height"]}}).to_string()).unwrap();
    let reference=ResourceRef{scope:"SELF".into(),resource_uid:"res_brick_recipe_example".into(),accepted_revision:revision,library_uid:None};
    let p=rw_texture_engine::prepare(&r,&i,&reference).unwrap();
    rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap()
}
fn source(f:&AdmittedFields)->Source<'_>{Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:f}}
fn field(s:&str,o:&str)->Expr{Expr::Field{source:id(s),output:id(o)}}
fn sample(f:&str,mm:f64)->Expr{Expr::Sample{field:id(f),mapping:MetricSampling{repeat_mm:[mm,mm],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap}}}
#[test]
fn exact_registry_semantics_and_constant_folding(){
    let d=graph(&[("a",literal(0.5)),("b",literal(0.25)),("min",mask("mask.intersection@1",&["a","b"])),("product",mask("mask.multiply@1",&["a","b"])),("inv",mask("mask.invert@1",&["product"]))],&[("min","min"),("product","product"),("inv","inv")]);
    let p=run(&d);assert_eq!(p.nodes().len(),3);assert_eq!(root(&p,"min").value(),&PlanValue::Constant(Constant::Mask(0.25)));assert_eq!(root(&p,"product").value(),&PlanValue::Constant(Constant::Mask(0.125)));assert_eq!(root(&p,"inv").value(),&PlanValue::Constant(Constant::Mask(0.875)));assert!(p.nodes().iter().all(|n|n.class()==ExecutionClass::Uniform&&n.inputs().is_empty()));
}
#[test]
fn rejects_cycles_disconnected_edges_bad_types_overrides_and_cancel(){
    let mut d=graph(&[("a",literal(0.5)),("x",mask("mask.invert@1",&["x"]))],&[("r","a")]);
    let fail=|d:&Definition|plan(d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap_err().code;
    assert_eq!(fail(&d),"MAT_IR_CYCLE");d.nodes.insert(id("x"),mask("mask.invert@1",&["missing"]));assert_eq!(fail(&d),"MAT_IR_EDGE");d.nodes.insert(id("x"),Expr::Literal(Constant::Float(0.5)));d.nodes.insert(id("m"),mask("mask.invert@1",&["x"]));assert_eq!(fail(&d),"MAT_IR_TYPE");d.nodes.remove("m");d.nodes.insert(id("x"),literal(f32::NAN));assert_eq!(fail(&d),"MAT_IR_RANGE");d.nodes.remove("x");assert_eq!(plan(&d,&BTreeMap::from([(id("unknown"),Constant::Mask(0.1))]),&BTreeMap::new(),||false).unwrap_err().code,"MAT_IR_PARAMETER");assert_eq!(plan(&d,&BTreeMap::new(),&BTreeMap::new(),||true).unwrap_err().code,"MAT_IR_CANCELLED");
}
#[test]
fn cse_bundle_projection_and_selective_invalidation(){
    let mut d=graph(&[("p",Expr::Parameter(id("rough"))),("same",Expr::Literal(Constant::Float(0.5))),("color",Expr::Literal(Constant::Color([0.1,0.2,0.3]))),("bundle",Expr::Bundle(BTreeMap::from([(Slot::BaseColor,id("color")),(Slot::Roughness,id("p"))]))),("split",Expr::Slot{bundle:id("bundle"),slot:Slot::Roughness})],&[("value","split"),("same","same"),("color","color")]);d.parameters.insert(id("rough"),Constant::Float(0.5));
    let a=run(&d);assert_eq!(a.nodes().len(),2);assert_eq!(a.roots()["value"],a.roots()["same"]);assert_eq!(root(&a,"value").uses(),2);assert_eq!(root(&a,"value").last_use(),a.nodes().len());
    let b=plan(&d,&BTreeMap::from([(id("rough"),Constant::Float(0.6))]),&BTreeMap::new(),||false).unwrap();assert_ne!(a.identity(),b.identity());assert_eq!(changed_nodes(&a,&b),[id("p"),id("bundle"),id("split")].into_iter().collect::<std::collections::BTreeSet<_>>());
    d.nodes.insert(id("unconnected"),literal(0.2));assert_eq!(a.identity(),run(&d).identity());assert_eq!(a.peak_live_records(),2);
    d.nodes.insert(id("split"),Expr::Slot{bundle:id("bundle"),slot:Slot::Metalness});assert_eq!(plan(&d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap_err().code,"MAT_IR_TYPE");
}
#[test]
fn sealed_source_cse_and_independent_sampling(){
    let f=fields(32,1);let sources=BTreeMap::from([(id("s"),source(&f))]);
    let d=graph(&[("f",field("s","mask")),("alias",field("s","mask")),("small",sample("f",2.0)),("large",sample("alias",350.0)),("result",mask("mask.multiply@1",&["small","large"]))],&[("r","result")]);
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();assert_eq!(p.nodes().len(),4);assert_eq!(p.dependencies().len(),1);assert_eq!(root(&p,"r").class(),ExecutionClass::Dynamic);assert_eq!(root(&p,"r").value(),&PlanValue::Typed(PortType::FieldMask));assert_ne!(p.nodes()[1].identity(),p.nodes()[2].identity());assert_eq!(p.nodes()[0].uses(),2);assert_eq!(p.nodes()[0].last_use(),2);
    let mut edited=d.clone();edited.nodes.insert(id("small"),sample("f",3.0));let b=plan(&edited,&BTreeMap::new(),&sources,||false).unwrap();assert_eq!(p.dependencies(),b.dependencies());assert_eq!(changed_nodes(&p,&b),[id("small"),id("result")].into_iter().collect::<std::collections::BTreeSet<_>>());
    let mut invalid=d.clone();invalid.nodes.insert(id("small"),sample("f",0.0));assert_eq!(plan(&invalid,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");
    invalid=d.clone();invalid.nodes.insert(id("result"),mask("mask.multiply@1",&["small","f"]));assert_eq!(plan(&invalid,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");
}
#[test]
fn lattice_math_is_not_sample_math_and_mismatched_lattices_fail(){
    let a=fields(32,1);let b=fields(64,2);let sources=BTreeMap::from([(id("a"),source(&a)),(id("b"),source(&b))]);
    let mut d=graph(&[("a",field("a","mask")),("b",field("b","mask")),("out",mask("mask.multiply@1",&["a","b"]))],&[("r","out")]);assert_eq!(plan(&d,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");d.nodes.insert(id("b"),field("a","mask"));let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();assert_eq!(root(&p,"r").class(),ExecutionClass::Field);assert_eq!(p.nodes().len(),2);assert_eq!(p.nodes()[0].uses(),2);
    d.nodes.insert(id("sample"),sample("out",100.0));d.roots.insert(id("r"),id("sample"));let before=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();d.nodes.insert(id("sa"),sample("a",100.0));d.nodes.insert(id("sb"),sample("b",100.0));d.nodes.insert(id("after"),mask("mask.multiply@1",&["sa","sb"]));d.roots.insert(id("r"),id("after"));let after=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();assert_ne!(before.identity(),after.identity());
}
#[test]
fn stale_source_and_semantic_mismatch_fail_closed(){
    let f=fields(32,1);let mut s=source(&f);s.requested.accepted_revision+=1;let mut sources=BTreeMap::from([(id("s"),s)]);let mut d=graph(&[("f",field("s","mask"))],&[("r","f")]);assert_eq!(plan(&d,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DEPENDENCY");sources.insert(id("s"),source(&f));sources.get_mut("s").unwrap().expected_generation="0".repeat(64);assert_eq!(plan(&d,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DEPENDENCY");sources.insert(id("s"),source(&f));d.nodes.insert(id("f"),field("s","height"));assert_eq!(plan(&d,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_TYPE");d.nodes.insert(id("f"),field("s","normal"));d.nodes.insert(id("n"),sample("f",100.0));d.roots.insert(id("n"),id("n"));let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();assert!(root_route(&p,"r").is_err());assert_eq!(root_route(&p,"n").unwrap(),RootRoute::DirectNormal);assert!(renderer_poc::lower_root(&p,"n",||false).is_err());
}

#[test]
fn expression_identity_independent_of_authored_ids_and_unused_nodes(){
    let a=graph(&[("a",literal(0.5)),("b",literal(0.25)),("m",mask("mask.multiply@1",&["a","b"]))],&[("coverage","m")]);
    let b=graph(&[("z",literal(0.5)),("y",literal(0.25)),("p",mask("mask.multiply@1",&["z","y"])),("earlier",literal(0.99))],&[("coverage","p")]);
    let a=run(&a);let b=run(&b);assert_eq!(a.identity(),b.identity());assert_eq!(a.nodes().len(),1);assert_eq!(b.nodes().len(),1);
}

// A1.4 semantic proof: no renderer profile defaults, fake FieldLease, or wire.
fn float(v:f32)->Expr {Expr::Literal(Constant::Float(v))}
fn color(v:[f32;3])->Expr {Expr::Literal(Constant::Color(v))}
fn normal(v:[f32;3])->Expr {Expr::Literal(Constant::Normal(v))}
fn slot_map(p:&str)->BTreeMap<Slot,String> {Slot::ALL.into_iter().map(|s|(s,format!("{p}.{}",s.id()))).collect()}
fn add_bundle(d:&mut Definition,p:&str,c:[f32;3],r:f32,m:f32,n:[f32;3]) {
    for (s,e) in [(Slot::BaseColor,color(c)),(Slot::Metalness,float(m)),(Slot::Roughness,float(r)),(Slot::CoatWeight,float(0.0)),(Slot::Normal,normal(n)),(Slot::EmissionColor,color([0.0;3]))] {
        d.nodes.insert(format!("{p}.{}",s.id()),e);
    }
    d.nodes.insert(id(p),Expr::Bundle(slot_map(p)));
}
fn blend_graph(m:Expr)->Definition {
    let mut d=Definition::default();
    add_bundle(&mut d,"a",[0.0,0.2,1.0],0.2,1.0,[0.0,0.0,1.0]);
    add_bundle(&mut d,"b",[1.0,0.6,0.0],0.8,0.0,[0.0,0.0,1.0]);
    d.nodes.insert(id("mask"),m);
    d.nodes.insert(id("blend"),Expr::Blend{base:id("a"),top:id("b"),mask:id("mask")});
    d.roots=BTreeMap::from([(id("a"),id("a")),(id("b"),id("b")),(id("out"),id("blend"))]);d
}
fn point(p:&ExecutionPlan,root:&str)->PointValue {
    evaluate_lattice_point(p,root,[0,0],&BTreeMap::new(),||false).unwrap()
}
fn bundle_point(p:&ExecutionPlan,root:&str)->BTreeMap<Slot,Constant> {
    match point(p,root) {PointValue::Bundle(b)=>b,_=>panic!("expected bundle")}
}
fn scalar(c:Constant)->f32 {match c {Constant::Float(v)|Constant::Mask(v)=>v,_=>panic!("expected scalar")}}
fn near(a:f32,b:f64) {assert!((f64::from(a)-b).abs()<=1e-6,"{a} != {b}");}
fn ir_error(d:&Definition)->String {plan(d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap_err().code}

#[test]
fn a14_blend_full_profile_endpoints_linear_rgb_and_authored_roughness() {
    for (m,name) in [(0.0,"a"),(1.0,"b")] {
        let p=run(&blend_graph(literal(m)));
        assert_eq!(p.roots()["out"],p.roots()[name]);assert_eq!(point(&p,"out"),point(&p,name));
    }
    let p=run(&blend_graph(literal(0.25)));let b=bundle_point(&p,"out");
    match b[&Slot::BaseColor] {Constant::Color(c)=>{near(c[0],0.25);near(c[1],0.3);near(c[2],0.75);},_=>panic!()}
    near(scalar(b[&Slot::Roughness]),0.35);near(scalar(b[&Slot::Metalness]),0.75);
    // Distinct alternative, alpha-space interpolation: not the selected policy.
    let alpha_ref=(0.75f64*0.2f64.powi(2)+0.25*0.8f64.powi(2)).sqrt();
    assert!((f64::from(scalar(b[&Slot::Roughness]))-alpha_ref).abs()>0.05);
    assert_eq!(b[&Slot::Normal],Constant::Normal([0.0,0.0,1.0]));
    assert_eq!(b[&Slot::EmissionColor],Constant::Color([0.0;3]));
}
#[test]
fn a14_sparse_blend_and_reject_wrong_mask_and_bad_disconnected_branch() {
    let mut d=blend_graph(literal(0.0));let mut partial=slot_map("b");partial.remove(&Slot::CoatWeight);
    d.nodes.insert(id("b"),Expr::Bundle(partial));d.nodes.insert(id("mask"),literal(1.0));let p=run(&d);assert_eq!(bundle_point(&p,"out")[&Slot::CoatWeight],bundle_point(&p,"a")[&Slot::CoatWeight]);
    let mut d=blend_graph(float(0.2));assert_eq!(ir_error(&d),"MAT_IR_TYPE");
    d.nodes.insert(id("mask"),literal(1.1));assert_eq!(ir_error(&d),"MAT_IR_RANGE");
    d.nodes.insert(id("mask"),literal(0.0));d.nodes.insert(id("unused"),normal([0.0;3]));assert_eq!(ir_error(&d),"MAT_IR_RANGE");
}
#[test]
fn a14_overlay_selected_slots_identity_and_explicit_modes() {
    let mut d=blend_graph(literal(0.5));
    d.nodes.insert(id("detail_rough"),float(0.5));
    d.nodes.insert(id("detail_emission"),color([0.2,0.4,0.8]));
    d.nodes.insert(id("detail"),Expr::Bundle(BTreeMap::from([(Slot::Roughness,id("detail_rough")),(Slot::EmissionColor,id("detail_emission"))])));
    let modes=BTreeMap::from([(Slot::Roughness,OverlayMode::Multiply),(Slot::EmissionColor,OverlayMode::Replace)]);
    d.nodes.insert(id("over"),Expr::Overlay{base:id("a"),detail:id("detail"),modes:modes.clone()});
    d.roots.insert(id("over"),id("over"));let p=run(&d);let base=bundle_point(&p,"a");let out=bundle_point(&p,"over");
    near(scalar(out[&Slot::Roughness]),0.1);assert_eq!(out[&Slot::EmissionColor],Constant::Color([0.2,0.4,0.8]));
    let PlanValue::Bundle(a)=root(&p,"a").value() else {panic!()};let PlanValue::Bundle(b)=root(&p,"over").value() else {panic!()};
    for slot in Slot::ALL {if !modes.contains_key(&slot) {assert_eq!(a[&slot],b[&slot]);assert_eq!(base[&slot],out[&slot]);}}
    d.nodes.insert(id("detail_rough"),float(1.0));d.nodes.insert(id("detail_emission"),color([0.0;3]));let p=run(&d);assert_eq!(p.roots()["a"],p.roots()["over"]);
    d.nodes.insert(id("over"),Expr::Overlay{base:id("a"),detail:id("detail"),modes:BTreeMap::from([(Slot::Roughness,OverlayMode::Replace)])});assert_eq!(ir_error(&d),"MAT_IR_TYPE");
    d.nodes.insert(id("detail"),Expr::Bundle(BTreeMap::from([(Slot::Normal,id("a.geometry_normal"))])));
    d.nodes.insert(id("over"),Expr::Overlay{base:id("a"),detail:id("detail"),modes:BTreeMap::from([(Slot::Normal,OverlayMode::Multiply)])});assert_eq!(ir_error(&d),"MAT_IR_TYPE");
}
#[test]
fn a14_normal_blend_and_rnm_distinct_neutral_singular_and_reference() {
    let mut d=graph(&[("a",normal([0.6,0.0,0.8])),("b",normal([0.0,0.6,0.8])),("m",literal(0.5)),("blend",Expr::NormalBlend{base:id("a"),top:id("b"),mask:id("m")}), ("combine",Expr::NormalCombine{base:id("a"),detail:id("b")})],&[("blend","blend"),("combine","combine")]);
    let p=run(&d);let PointValue::Value(Constant::Normal(bl))=point(&p,"blend") else {panic!()};let PointValue::Value(Constant::Normal(co))=point(&p,"combine") else {panic!()};
    let len=(0.3f64.powi(2)*2.0+0.8f64.powi(2)).sqrt();near(bl[0],0.3/len);near(bl[1],0.3/len);near(bl[2],0.8/len);
    // RNM reference: rotate detail by the base rotation about Y. Independent of shared kernel formula.
    near(co[0],0.48);near(co[1],0.6);near(co[2],0.64);assert_ne!(bl,co);
    for v in [bl,co] {assert!((v[0].hypot(v[1]).hypot(v[2])-1.0).abs()<=1e-5);}
    d.nodes.insert(id("b"),normal([0.0,0.0,1.0]));let p=run(&d);assert_eq!(point(&p,"combine"),PointValue::Value(Constant::Normal([0.6,0.0,0.8])));
    d.nodes.insert(id("m"),literal(1.0));assert_eq!(point(&run(&d),"blend"),PointValue::Value(Constant::Normal([0.0,0.0,1.0])));
    d.nodes.insert(id("a"),normal([0.0,0.0,1.0]));d.nodes.insert(id("b"),normal([0.6,0.0,0.8]));assert_eq!(point(&run(&d),"combine"),PointValue::Value(Constant::Normal([0.6,0.0,0.8])));
    d.nodes.insert(id("b"),normal([0.0,0.0,-1.0]));d.nodes.insert(id("m"),literal(0.5));assert_eq!(ir_error(&d),"MAT_IR_COMPOSITION");
    d.nodes.insert(id("a"),normal([0.0,0.0,-1.0]));d.nodes.insert(id("m"),literal(1.0));assert_eq!(ir_error(&d),"MAT_IR_COMPOSITION");
}
#[test]
fn a14_sealed_field_blend_point_and_projection_dependencies() {
    let f=fields(32,1);let sources=BTreeMap::from([(id("s"),source(&f))]);let mut d=blend_graph(field("s","mask"));
    d.nodes.insert(id("b.specular_roughness"),field("s","roughness"));
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();assert_eq!(root(&p,"out").class(),ExecutionClass::Field);
    let mask=f.fields().iter().find(|v|v.id()=="mask").unwrap();let rough=f.fields().iter().find(|v|v.id()=="roughness").unwrap();
    for xy in [[0,0],[5,11],[31,31]] {
        let i=xy[1]*32+xy[0];let m=f64::from(mask.pixels()[i][0]);let r=f64::from(rough.pixels()[i][0]);
        let PointValue::Bundle(b)=evaluate_lattice_point(&p,"out",xy,&sources,||false).unwrap() else {panic!()};
        near(scalar(b[&Slot::Roughness]),(1.0-m)*f64::from(0.2f32)+m*r);
        near(scalar(b[&Slot::Metalness]),1.0-m);
    }
    assert_eq!(evaluate_lattice_point(&p,"out",[32,0],&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");
    assert_eq!(evaluate_lattice_point(&p,"out",[0,0],&BTreeMap::new(),||false).unwrap_err().code,"MAT_IR_DEPENDENCY");
    let stale=fields(32,2);let wrong=BTreeMap::from([(id("s"),source(&stale))]);assert_eq!(evaluate_lattice_point(&p,"out",[0,0],&wrong,||false).unwrap_err().code,"MAT_IR_DEPENDENCY");
    assert_eq!(evaluate_lattice_point(&p,"out",[0,0],&sources,||true).unwrap_err().code,"MAT_IR_CANCELLED");
    d.nodes.insert(id("projection"),Expr::Slot{bundle:id("blend"),slot:Slot::CoatWeight});d.roots=BTreeMap::from([(id("r"),id("projection"))]);
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();assert!(p.dependencies().is_empty());assert_eq!(p.nodes().len(),1);assert_eq!(point(&p,"r"),PointValue::Value(Constant::Float(0.0)));
}
#[test]
fn a14_composition_domains_and_frame_proof_are_fail_closed() {
    let f=fields(32,1);let g=fields(64,2);let sources=BTreeMap::from([(id("s"),source(&f)),(id("t"),source(&g))]);
    let mut d=blend_graph(field("s","mask"));d.nodes.insert(id("b.specular_roughness"),field("t","roughness"));
    assert_eq!(plan(&d,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");
    d.nodes.insert(id("raw_mask"),field("s","mask"));d.nodes.insert(id("raw_rough"),field("t","roughness"));
    d.nodes.insert(id("mask"),sample("raw_mask",100.0));
    assert_eq!(plan(&d,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");
    d.nodes.insert(id("b.specular_roughness"),sample("raw_rough",350.0));let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    assert_eq!(root(&p,"out").class(),ExecutionClass::Dynamic);assert_eq!(evaluate_lattice_point(&p,"out",[0,0],&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");
    d.nodes.insert(id("b.geometry_normal"),normal([0.6,0.0,0.8]));assert_eq!(plan(&d,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");
    d.nodes.insert(id("mask"),literal(0.5));d.nodes.insert(id("b.geometry_normal"),field("s","normal"));assert_eq!(plan(&d,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");
}
#[test]
fn a14_filter_order_counterexample_uses_real_mask_kernel() {
    // Two-tap normalized filter on two known coverages. Not a GPU LOD fixture.
    let mul=|x:f32,y:f32| {let p=run(&graph(&[("x",literal(x)),("y",literal(y)),("z",mask("mask.multiply@1",&["x","y"]))],&[("r","z")]));match point(&p,"r") {PointValue::Value(Constant::Mask(v))=>v,_=>panic!()}};
    let before=(mul(0.0,0.0)+mul(1.0,1.0))*0.5;
    let after=mul(0.5,0.5);assert_eq!(before,0.5);assert_eq!(after,0.25);assert_ne!(before,after);
}

// A1.5a: lowering from the sealed IR, not an authoring or external wire reader.
#[test]
fn a15_exact_sources_independent_mappings_and_shared_owners() {
    use renderer_poc::{lower_root,pack_owners,MAX_OWNERS};
    let f=fields(32,1);let sources=BTreeMap::from([(id("s"),source(&f))]);
    let mapping=MetricSampling{repeat_mm:[500.0,1000.0],transform:TextureUvTransform{rotation_deg:90.0,offset_u:0.25,offset_v:-0.25},address:GeneratorAddressMode::Mirror};
    let mut d=graph(&[("f",field("s","mask")),("a",sample("f",1000.0)),("b",Expr::Sample{field:id("f"),mapping}),("result",mask("mask.multiply@1",&["a","b"]))],&[("r","result")]);
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();let a=lower_root(&p,"r",||false).unwrap();
    assert_eq!(a.sources().len(),1);assert_eq!(a.instructions().len(),3);
    assert_eq!(a.instructions()[0].meta(),&[1,2,u32::MAX,u32::MAX,u32::MAX,0,0,0]);
    assert_eq!(a.instructions()[1].meta(),&[1,2,u32::MAX,u32::MAX,u32::MAX,0,2,0]);
    let data=a.instructions()[1].bits().map(f32::from_bits);assert_eq!([data[0],data[1],data[3],data[4],data[5]],[500.0,1000.0,1.0,0.25,-0.25]);assert!(data[2].abs()<1e-6);
    assert_eq!(a.instructions()[2].meta(),&[3,2,0,1,u32::MAX,u32::MAX,0,0]);
    let owners:Vec<usize>=(0..MAX_OWNERS).map(|i|i%2).collect();let copy=a.clone();let packed=pack_owners(&[&a,&copy],&owners).unwrap();
    assert_eq!(packed.spans().len(),1);assert_eq!(packed.sources().len(),1);assert_eq!(packed.instructions(),a.instructions());assert!(packed.owners().iter().all(|i|*i==0));assert_eq!(packed.table_bytes(),192+8+4*MAX_OWNERS);
    d.nodes.insert(id("b"),sample("f",350.0));let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();let b=lower_root(&p,"r",||false).unwrap();
    let packed=pack_owners(&[&a,&b],&[0,1,0]).unwrap();assert_eq!(packed.spans().len(),2);assert_eq!(packed.sources().len(),1);assert_eq!(packed.owners(),&[0,1,0]);assert_ne!(a.identity(),b.identity());
}
#[test]
fn a15_lowering_rejects_raw_fields_prefilter_composition_bundle_and_normal() {
    use renderer_poc::lower_root;
    let f=fields(32,1);let sources=BTreeMap::from([(id("s"),source(&f))]);
    let d=graph(&[("f",field("s","mask")),("m",mask("mask.multiply@1",&["f","f"])),("s",sample("m",100.0)),("n",normal([0.0,0.0,1.0]))],&[("raw","f"),("pre","s"),("n","n")]);
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    assert_eq!(lower_root(&p,"raw",||false).unwrap_err().code,"MAT_GPU_ROUTE");assert_eq!(lower_root(&p,"pre",||false).unwrap_err().code,"MAT_GPU_ROUTE");assert_eq!(lower_root(&p,"n",||false).unwrap_err().code,"MAT_GPU_TYPE");
    let p=run(&blend_graph(literal(0.5)));assert_eq!(lower_root(&p,"out",||false).unwrap_err().code,"MAT_GPU_TYPE");
    assert_eq!(lower_root(&p,"out",||true).unwrap_err().code,"MAT_GPU_CANCELLED");
}
#[test]
fn a15_bounded_program_and_owner_envelopes() {
    use renderer_poc::{lower_root,pack_owners,MAX_RECORDS,MAX_OWNERS};
    let f=fields(32,1);let sources=BTreeMap::from([(id("s"),source(&f))]);
    let mut d=graph(&[("f",field("s","mask")),("a",sample("f",1000.0))],&[("r","a")]);let mut prior=id("a");
    for i in 0..MAX_RECORDS {let next=format!("i{i:02}");d.nodes.insert(next.clone(),mask("mask.invert@1",&[&prior]));prior=next;}
    d.roots.insert(id("r"),prior);let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();assert_eq!(lower_root(&p,"r",||false).unwrap_err().code,"MAT_GPU_BUDGET");
    let p=run(&graph(&[("v",float(0.375))],&[("r","v")]));let a=lower_root(&p,"r",||false).unwrap();assert_eq!(a.instructions()[0].bits()[0],0.375f32.to_bits());
    assert!(pack_owners(&[&a],&[]).is_err());assert!(pack_owners(&[&a],&[1]).is_err());assert!(pack_owners(&[&a],&vec![0;MAX_OWNERS+1]).is_err());
}
#[test]
fn a15_scalar_and_color_sample_composition_lowering() {
    use renderer_poc::lower_root;
    let f=fields(32,1);let sources=BTreeMap::from([(id("s"),source(&f))]);
    let mut d=blend_graph(Expr::Sample{field:id("f"),mapping:MetricSampling{repeat_mm:[100.0,200.0],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Clamp}});
    d.nodes.insert(id("f"),field("s","mask"));
    d.nodes.insert(id("r"),Expr::Slot{bundle:id("blend"),slot:Slot::Roughness});d.nodes.insert(id("c"),Expr::Slot{bundle:id("blend"),slot:Slot::BaseColor});d.roots=BTreeMap::from([(id("r"),id("r")),(id("c"),id("c"))]);
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    let a=lower_root(&p,"r",||false).unwrap();let b=lower_root(&p,"c",||false).unwrap();
    for (r,kind) in [(a,1),(b,3)] {let last=r.instructions().last().unwrap();assert_eq!(last.meta()[0],9);assert_eq!(last.meta()[1],kind);assert_eq!(r.sources().len(),1);assert_eq!(r.instructions().len(),4);}
}
#[test]
fn a15_table_local_sources_preserve_exact_revision_and_remap() {
    use renderer_poc::{lower_root,pack_owners};
    let a=fields(32,1);let b=fields(32,2);let sources=BTreeMap::from([(id("a"),source(&a)),(id("b"),source(&b))]);
    let d=graph(&[("fa",field("a","mask")),("fb",field("b","mask")),("sa",sample("fa",100.0)),("sb",sample("fb",100.0))],&[("a","sa"),("b","sb")]);
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();let a=lower_root(&p,"a",||false).unwrap();let b=lower_root(&p,"b",||false).unwrap();
    let packed=pack_owners(&[&a,&b],&[1,0,1]).unwrap();assert_eq!(packed.sources().len(),2);assert_eq!(packed.sources()[0].revision,2);assert_eq!(packed.sources()[1].revision,1);
    assert_eq!(packed.instructions()[0].meta()[5],0);assert_eq!(packed.instructions()[1].meta()[5],1);assert_eq!(packed.owners(),&[0,1,0]);
}

// Canonical authoring graph: operators do not allocate scene materials.
#[test]
fn authored_graph_nested_blend_overlay_and_live_instances(){
    use rw_material_system::material_graph::{Document,Edit,Node,Operator,Override,Value,Endpoint,Edge};
    let doc=Document::parse(include_str!("support/material_graph_uniform.json")).unwrap();
    let plan=doc.plan_instance("user:result",&BTreeMap::new(),||false).unwrap();
    assert_eq!(root(&plan,Slot::BaseColor.id()).value(),&PlanValue::Constant(Constant::Color([0.375,0.1875,0.0])));
    let rough=|p:&ExecutionPlan|match root(p,Slot::Roughness.id()).value(){PlanValue::Constant(Constant::Float(v))=>*v,_=>panic!("roughness")};
    assert!((rough(&plan)-0.2125).abs()<1e-6);
    let mut edited=doc.clone();edited.instances[1].overrides.push(Override{parameter:"rough".into(),value:Value::Scalar(0.6)});
    let p=edited.plan_instance("user:result",&BTreeMap::new(),||false).unwrap();assert!((rough(&p)-0.175).abs()<1e-6);
    let draft=doc.edited_definition("result",Edit::Insert{node:Node{id:"draft".into(),operation:Operator::Blend}}).unwrap();
    assert_eq!(draft.instances,doc.instances);assert_eq!(draft.plan_instance("user:result",&BTreeMap::new(),||false).unwrap().identity(),plan.identity());
    let invalid=Edit::Connect{edge:Edge{from:Endpoint::new("mix","value"),to:Endpoint::new("draft","base")},replace:false};assert!(draft.edited_definition("result",invalid).is_err());
    let cycle=Edit::Connect{edge:Edge{from:Endpoint::new("draft","material"),to:Endpoint::new("draft","base")},replace:false};assert!(draft.edited_definition("result",cycle).is_err());
    let incomplete=draft.edited_definition("result",Edit::Connect{edge:Edge{from:Endpoint::new("draft","material"),to:Endpoint::new("out","material")},replace:true}).unwrap();assert!(incomplete.plan_instance("user:result",&BTreeMap::new(),||false).is_err());
    assert!(doc.edited_definition("steel",Edit::Insert{node:Node{id:"cycle".into(),operation:Operator::Material{material_id:Some("user:result".into())}}}).is_err());
    assert!(doc.plan_instance("user:result",&BTreeMap::new(),||true).is_err());
    let json=serde_json::to_string(&doc).unwrap();assert_eq!(Document::parse(&json).unwrap(),doc);
}
#[test]
fn authored_graph_exact_sampled_dependencies(){
    use rw_material_system::material_graph::Document;
    let doc=Document::parse(include_str!("support/material_graph_sampled.json")).unwrap();
    let (a,b,c)=(fields(32,1),fields(32,2),fields(32,3));
    let sources=BTreeMap::from([(format!("gi_{}","a".repeat(32)),source(&a)),(format!("gi_{}","b".repeat(32)),source(&b)),(format!("gi_{}","c".repeat(32)),source(&c))]);
    let p=doc.plan_instance("user:result",&sources,||false).unwrap();assert_eq!(p.dependencies().len(),3);
    for slot in [Slot::BaseColor,Slot::Roughness]{assert_eq!(root(&p,slot.id()).class(),ExecutionClass::Dynamic);assert!(renderer_poc::lower_root(&p,slot.id(),||false).is_ok());}
    assert!(doc.plan_instance("user:result",&BTreeMap::new(),||false).is_err());
    let mut wrong=serde_json::to_value(&doc).unwrap();wrong["definitions"][0]["nodes"][0]["operation"]["fieldType"]=json!("F.mask");assert!(Document::parse(&wrong.to_string()).is_err());
}

#[test]
fn shared_uniform_conversion_uses_exact_native_channel_and_rejects_sampled_operand(){
 let cv=|policy:&str,channel:Option<&str>|rw_texture_engine::Conversion{policy:policy.into(),channel:channel.map(str::to_owned)};
 let d=graph(&[("c",Expr::Literal(Constant::Color([0.2,0.4,0.8]))),("y",Expr::ConvertUniform{source:id("c"),conversion:cv("colorValue@1",Some("y"))}),("g",Expr::ConvertUniform{source:id("c"),conversion:cv("colorMask@1",Some("g"))}),("rgb",Expr::ConvertUniform{source:id("g"),conversion:cv("maskColor@1",None)})],&[("y","y"),("g","g"),("rgb","rgb")]);
 let p=run(&d);let PlanValue::Constant(Constant::Float(y))=root(&p,"y").value() else{panic!("not uniform")};assert!((*y-(0.2*0.2126+0.4*0.7152+0.8*0.0722)).abs()<1e-6);assert_eq!(root(&p,"g").value(),&PlanValue::Constant(Constant::Mask(0.4)));assert_eq!(root(&p,"rgb").value(),&PlanValue::Constant(Constant::Color([0.4;3])));
 let f=fields(32,1);let sources=BTreeMap::from([(id("s"),source(&f))]);let dynamic=graph(&[("field",field("s","mask")),("sample",sample("field",100.0)),("convert",Expr::ConvertUniform{source:id("sample"),conversion:cv("maskValue@1",None)})],&[("r","convert")]);assert_eq!(plan(&dynamic,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_CONVERSION_DYNAMIC_PENDING");
}

#[test]
fn standalone_value_math_reuses_uniform_field_and_dynamic_point_kernels(){
    let mul=|color,a:&str,b:&str|Expr::ValueMultiply{color,a:id(a),b:id(b)};
    let mix=|color,a:&str,b:&str,m:&str|Expr::ValueMix{color,a:id(a),b:id(b),mask:id(m)};
    let mut d=graph(&[("a",float(0.25)),("b",float(0.5)),("m",literal(0.25)),("ca",color([0.25,0.5,1.0])),("cb",color([0.5,1.0,0.25])),("scalar_mul",mul(false,"a","b")),("scalar_mix",mix(false,"a","b","m")),("color_mul",mul(true,"ca","cb")),("color_mix",mix(true,"ca","cb","m"))],&[("sm","scalar_mul"),("sx","scalar_mix"),("cm","color_mul"),("cx","color_mix")]);
    let p=run(&d);assert_eq!(root(&p,"sm").value(),&PlanValue::Constant(Constant::Float(0.125)));assert_eq!(root(&p,"sx").value(),&PlanValue::Constant(Constant::Float(0.3125)));assert_eq!(root(&p,"cm").value(),&PlanValue::Constant(Constant::Color([0.125,0.5,0.25])));assert_eq!(root(&p,"cx").value(),&PlanValue::Constant(Constant::Color([0.3125,0.625,0.8125])));
    // Reject even unreachable invalid operands; no mask/number or RGB/number cast.
    for wrong in [mul(false,"a","m"),mix(true,"ca","b","m"),mix(false,"a","b","a")]{let mut bad=d.clone();bad.nodes.insert(id("bad"),wrong);assert_eq!(ir_error(&bad),"MAT_IR_TYPE");}
    let f=fields(32,1);let sources=BTreeMap::from([(id("s"),source(&f))]);
    d.nodes.insert(id("a"),field("s","roughness"));d.nodes.insert(id("ca"),field("s","baseColor"));d.nodes.insert(id("m"),field("s","mask"));
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    for k in ["sm","sx","cm","cx"]{assert_eq!(root(&p,k).class(),ExecutionClass::Field);assert!(renderer_poc::lower_root(&p,k,||false).is_err());}
    let xy=[3,5];let scalar_source=f.fields().iter().find(|f|f.id()=="roughness").unwrap().pixels()[xy[1]*32+xy[0]][0];
    assert_eq!(evaluate_lattice_point(&p,"sm",xy,&sources,||false).unwrap(),PointValue::Value(Constant::Float(scalar_source*0.5)));
    for (name,output) in [("a","roughness"),("ca","baseColor"),("m","mask")]{let field_id=format!("raw_{name}");d.nodes.insert(field_id.clone(),field("s",output));d.nodes.insert(id(name),sample(&field_id,100.0));}
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    for (k,opcode,kind) in [("sm",10,1),("sx",9,1),("cm",10,3),("cx",9,3)]{
        assert_eq!(root(&p,k).class(),ExecutionClass::Dynamic);let program=renderer_poc::lower_root(&p,k,||false).unwrap();let last=program.instructions().last().unwrap();assert_eq!(last.meta()[0],opcode);assert_eq!(last.meta()[1],kind);assert!(!program.sources().is_empty());
    }
    let mut mixed=d.clone();mixed.nodes.insert(id("m"),field("s","mask"));assert_eq!(plan(&mixed,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");
}

#[test]
fn metric_plane_preview_reuses_exact_fields_and_typed_point_kernels(){
    let f=fields(32,1);let sources=BTreeMap::from([(id("s"),source(&f))]);
    let mapping=MetricSampling{repeat_mm:[600.0,300.0],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
    let d=graph(&[("raw",field("s","mask")),("s",Expr::Sample{field:id("raw"),mapping}),("inv",mask("mask.invert@1",&["s"])),("rgb",Expr::ValueMix{color:true,a:id("black"),b:id("white"),mask:id("inv")}),("black",color([0.0;3])),("white",color([1.0;3])),("normal",normal([0.0,0.0,1.0]))],&[("raw","raw"),("mask","inv"),("rgb","rgb"),("normal","normal")]);
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    let preview=evaluate_metric_preview(&p,"mask",[32,32],[600.0,300.0],&sources,||false).unwrap();
    let rgb=evaluate_metric_preview(&p,"rgb",[32,32],[600.0,300.0],&sources,||false).unwrap();
    let original=f.fields().iter().find(|f|f.id()=="mask").unwrap().pixels();
    for (i,c) in preview.into_iter().enumerate(){near(scalar(c),f64::from(1.0-original[i][0]));assert_eq!(rgb[i],Constant::Color([scalar(c);3]));}
    assert_eq!(evaluate_metric_preview(&p,"normal",[2,2],[100.0;2],&sources,||false).unwrap(),vec![Constant::Normal([0.0,0.0,1.0]);4]);
    assert!(evaluate_metric_preview(&p,"raw",[32,32],[600.0,300.0],&sources,||false).is_err());
    assert!(evaluate_metric_preview(&p,"mask",[32,32],[600.0,300.0],&BTreeMap::new(),||false).is_err());
    assert!(evaluate_metric_preview(&p,"mask",[513,1],[100.0;2],&sources,||false).is_err());
    assert!(evaluate_metric_preview(&p,"mask",[32,32],[0.0,300.0],&sources,||false).is_err());
    assert!(evaluate_metric_preview(&p,"mask",[32,32],[600.0,300.0],&sources,||true).is_err());
    let mut changed=d.clone();let shift=MetricSampling{transform:TextureUvTransform{rotation_deg:0.0,offset_u:0.5,offset_v:0.0},..mapping};changed.nodes.insert(id("s"),Expr::Sample{field:id("raw"),mapping:shift});
    let p=plan(&changed,&BTreeMap::new(),&sources,||false).unwrap();let shifted=evaluate_metric_preview(&p,"mask",[32,32],[600.0,300.0],&sources,||false).unwrap();
    for (i,c) in shifted.into_iter().enumerate(){let j=(i/32)*32+(i%32+16)%32;near(scalar(c),f64::from(1.0-original[j][0]));}
}

#[test]
fn metric_preview_composed_field_filters_after_lattice_math(){
    let f=fields(32,1);let sources=BTreeMap::from([(id("s"),source(&f))]);
    let mapping=MetricSampling{repeat_mm:[600.0,300.0],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
    let d=graph(&[("raw",field("s","mask")),("squared",mask("mask.multiply@1",&["raw","raw"])),("pre",Expr::Sample{field:id("squared"),mapping}),("sampled",Expr::Sample{field:id("raw"),mapping}),("post",mask("mask.multiply@1",&["sampled","sampled"]))],&[("pre","pre"),("post","post"),("raw","raw")]);
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    assert_eq!(root_route(&p,"pre").unwrap(),RootRoute::FixedLattice);assert_eq!(root_route(&p,"post").unwrap(),RootRoute::Dynamic);assert!(root_route(&p,"raw").is_err());
    // GPU program still refuses composed Field. CPU reference may render it
    // using the exact same prefilter lattice program as the fixed-slot route.
    assert!(renderer_poc::lower_root(&p,"pre",||false).is_err());
    let pre=evaluate_metric_preview(&p,"pre",[64,64],[600.0,300.0],&sources,||false).unwrap();
    let post=evaluate_metric_preview(&p,"post",[64,64],[600.0,300.0],&sources,||false).unwrap();
    let pixels=f.fields().iter().find(|f|f.id()=="mask").unwrap().pixels();
    let at=|x:usize,y:usize|pixels[(y%32)*32+x%32][0];
    let mut differs=false;
    for y in 0..64{for x in 0..64{
        let u=(x as f64+0.5)*0.5-0.5;let v=(y as f64+0.5)*0.5-0.5;
        let ix=u.floor() as i32;let iy=v.floor() as i32;let fx=(u-u.floor()) as f32;let fy=(v-v.floor()) as f32;
        let values=[at(ix.rem_euclid(32) as usize,iy.rem_euclid(32) as usize),at((ix+1).rem_euclid(32) as usize,iy.rem_euclid(32) as usize),at(ix.rem_euclid(32) as usize,(iy+1).rem_euclid(32) as usize),at((ix+1).rem_euclid(32) as usize,(iy+1).rem_euclid(32) as usize)];
        let bilinear=|a:[f32;4]|{let top=a[0]+(a[1]-a[0])*fx;let bottom=a[2]+(a[3]-a[2])*fx;top+(bottom-top)*fy};
        let expected=bilinear(values.map(|a|a*a));let after=bilinear(values).powi(2);
        near(scalar(pre[y*64+x]),f64::from(expected));near(scalar(post[y*64+x]),f64::from(after));
        differs|=(expected-after).abs()>1e-5;
    }}
    assert!(differs,"fixture must distinguish before and after filtering");
    assert!(evaluate_metric_preview(&p,"pre",[64,64],[600.0,300.0],&BTreeMap::new(),||false).is_err());
    assert!(evaluate_metric_preview(&p,"raw",[64,64],[600.0,300.0],&sources,||false).is_err());
    let mut visits=0;assert!(evaluate_metric_preview(&p,"pre",[64,64],[600.0,300.0],&sources,||{visits+=1;visits>20}).is_err());
}

/// Native-generated MG02R transport fixture, using ordinary IR scalar/color
/// lowering and the exact full property carrier. The C++ harness independently
/// constructs the expected wire rows and compares every byte before dispatch.
#[test]
fn pbr_uniform_native_gpu_fixture(){
 use rw_material_system::{surface_profile::PropertyBundle,property_transport::{PropertyPacket,Target,ROW_BYTES,UniformRow,uniform_bundle_from_plan}};
 // Same analytic case order as the independent C++ oracle; no shader results.
 let variants=[(1.0,1.5,false,[1.0;3]),(0.0,1.5,false,[1.0;3]),(0.25,1.5,false,[1.0;3]),(1.0,1.5,false,[0.5,0.8,1.0]),(1.0,1.5,false,[1.0;3]),(1.0,1.5,true,[1.0;3]),(1.0,1.0,false,[1.0;3]),(1.0,1.5,false,[1.0;3])];
 let mut bundles=Vec::new();for (opacity,ior,thin,tint) in variants{
  let d=graph(&[("opacity",Expr::Literal(Constant::Float(opacity))),("tint",Expr::Literal(Constant::Color(tint)))],&[("opacity","opacity"),("tint","tint")]);let plan=run(&d);
  let derived=uniform_bundle_from_plan(&plan,&BTreeMap::from([(id("geometry_opacity"),id("opacity")),(id("transmission_color"),id("tint"))])).unwrap();
  let explicit=PropertyBundle::from_constants(&BTreeMap::from([(id("base_weight"),json!(1.)),(id("base_metalness"),json!(0.)),(id("specular_weight"),json!(1.)),(id("specular_color"),json!([1.,1.,1.])),(id("specular_roughness"),json!(0.)),(id("specular_ior"),json!(ior)),(id("transmission_weight"),json!(1.)),(id("transmission_depth"),json!(10.)),(id("geometry_thin_walled"),json!(thin))])).unwrap();
  bundles.push(derived.combine(&explicit).unwrap());
 }
 let packet=PropertyPacket::from_bundles(&bundles,Target::SmoothOpticalDiagnostic,ROW_BYTES*8).unwrap();let mut bytes=Vec::new();for row in packet.rows(){let wire=row.bytes();assert_eq!(&UniformRow::decode(&wire).unwrap(),row);bytes.extend(wire);}assert_eq!(bytes.len(),5376);
 if let Some(dir)=std::env::var_os("RW_MATERIAL_EXECUTION_PROBE_DIR"){use std::io::Write;let path=std::path::PathBuf::from(dir).join("pbr_uniform.bin");let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap();file.write_all(&bytes).unwrap();file.sync_all().unwrap();}
}

#[test]
fn d27_sparse_bundle_and_receiver_defaults(){
 use rw_material_system::{smart_bundle::{self,Bundle,Entry,SurfaceInputs,Provenance},surface_profile::UniformValue};
 use std::collections::BTreeSet;
 let empty=Bundle::default();let a=Bundle::new([Entry::constant("base_metalness",&json!(0)).unwrap()]).unwrap();
 assert_ne!(empty.identity(),a.identity());assert!(a.combine(&a).is_err());
 let b=Bundle::new([Entry::constant("specular_roughness",&json!(0.7)).unwrap(),Entry::constant("rw.generator.mask/1",&json!(0.5)).unwrap()]).unwrap();
 let both=a.combine(&b).unwrap();assert_eq!(both.identity(),b.combine(&a).unwrap().identity());
 let (selected,remaining)=both.split(&BTreeSet::from(["base_metalness".into(),"coat_weight".into()])).unwrap();assert!(selected["coat_weight"].is_none());assert_eq!(remaining.len(),2);
 let newer=Bundle::new([Entry::constant("base_metalness",&json!(0.8)).unwrap()]).unwrap();assert_eq!(both.override_values(&newer).unwrap().get("base_metalness").unwrap().uniform(),Some(UniformValue::Number(0.8)));
 let (mix,one)=both.blend(&newer,0.5).unwrap();assert_eq!(mix.get("base_metalness").unwrap().uniform(),Some(UniformValue::Number(0.4)));assert_eq!(one.len(),2);
 let r=smart_bundle::resolve_surface(&SurfaceInputs{bundle:both,..Default::default()}).unwrap();assert_eq!(r.effective().len(),41);assert_eq!(r.properties().len(),2);assert_eq!(r.provenance("base_metalness"),Some(Provenance::Bundle));assert_eq!(r.provenance("geometry_normal"),Some(Provenance::ContextDefault));assert_eq!(r.effective().get("transmission_depth").unwrap().uniform(),Some(UniformValue::Number(0.0)));assert_eq!(r.effective().get("subsurface_radius").unwrap().uniform(),Some(UniformValue::Number(10.0)));assert_eq!(r.receipt()["unused"],json!(["rw.generator.mask/1"]));
 let registry=smart_bundle::registry_receipt().unwrap();let entries=registry["entries"].as_array().unwrap();
 let expected=rw_material_system::surface_profile::PROPERTIES.iter().map(|p|p.id).chain(["rw.generator.mask/1","rw.generator.color/1","rw.generator.normalTS/1","rw.generator.data/1","rw.generator.ao/1","rw.generator.emissionColor/1"]).collect::<BTreeSet<_>>();
 assert_eq!(entries.len(),47);assert_eq!(entries.iter().map(|e|e["descriptor"]["id"].as_str().unwrap()).collect::<BTreeSet<_>>(),expected);
}
#[test]
fn d27_activation_precedence_and_no_error_fallback(){
 use rw_material_system::{smart_bundle::{self,Bundle,Entry,SurfaceInputs,Mode,Candidate,Provenance},surface_profile::UniformValue};
 let e=|k:&str,v:f64|Entry::constant(k,&json!(v)).unwrap();let mut input=SurfaceInputs{bundle:Bundle::new([e("transmission_weight",0.8),e("specular_roughness",0.6)]).unwrap(),local:Bundle::new([e("specular_roughness",0.2)]).unwrap(),..Default::default()};
 let r=smart_bundle::resolve_surface(&input).unwrap();assert_eq!(r.receipt()["groups"]["Transmission"]["available"],true);assert_eq!(r.provenance("specular_roughness"),Some(Provenance::Bundle));
 input.overrides.insert("specular_roughness".into());assert_eq!(smart_bundle::resolve_surface(&input).unwrap().provenance("specular_roughness"),Some(Provenance::Override));input.overrides.clear();
 input.direct.insert("specular_roughness".into(),Candidate::Present(e("specular_roughness",0.1)));assert_eq!(smart_bundle::resolve_surface(&input).unwrap().provenance("specular_roughness"),Some(Provenance::Direct));
 input.direct.insert("specular_roughness".into(),Candidate::Invalid("bad source".into()));assert!(smart_bundle::resolve_surface(&input).is_err());input.direct.insert("specular_roughness".into(),Candidate::Absent);assert_eq!(smart_bundle::resolve_surface(&input).unwrap().provenance("specular_roughness"),Some(Provenance::Bundle));
 input.modes.insert("Transmission".into(),Mode::Off);input.direct.insert("transmission_weight".into(),Candidate::Invalid("masked".into()));let r=smart_bundle::resolve_surface(&input).unwrap();assert_eq!(r.properties().get("transmission_weight").unwrap().uniform(),Some(UniformValue::Number(0.0)));assert_eq!(r.provenance("transmission_weight"),Some(Provenance::ForcedOff));input.direct.remove("transmission_weight");input.modes.insert("Transmission".into(),Mode::Auto);assert_eq!(smart_bundle::resolve_surface(&input).unwrap().effective().get("transmission_weight").unwrap().uniform(),Some(UniformValue::Number(0.8)));
 let r=smart_bundle::resolve_authored(&json!({"contract":"rw.pbr.surface/2","properties":{"transmission_color":[0.8,1,1]},"groupModes":{"Coat":"ON"}})).unwrap();assert_eq!(r.receipt()["groups"]["Transmission"]["available"],true);assert_eq!(r.receipt()["groups"]["Transmission"]["featureMayBeActive"],false);assert_eq!(r.receipt()["groups"]["Coat"]["featureMayBeActive"],false);
}
#[test]
fn d27_typed_map_and_bounded_target(){
 use rw_material_system::{smart_bundle::{Entry,Rate},property_transport::authored_bundle,surface_profile::UniformValue};
 let d=graph(&[("v",Expr::Literal(Constant::Float(0.5)))],&[("value","v")]);let p=run(&d);let e=Entry::map_ir("specular_roughness",&p,"value").unwrap();assert_eq!(e.rate(),Rate::U);assert_eq!(e.uniform(),Some(UniformValue::Number(0.5)));assert!(Entry::map_ir("transmission_depth",&p,"value").is_err());assert!(Entry::constant("subsurface_radius_scale",&json!([2,1,1])).is_err());
 let mut v=json!({"contract":"rw.pbr.surface/2","properties":{},"groupModes":{}});assert!(authored_bundle(&v).is_err());v["properties"]["specular_roughness"]=json!(0);assert!(authored_bundle(&v).is_ok());v["properties"]["transmission_weight"]=json!(1);assert_eq!(authored_bundle(&v).unwrap().get("transmission_depth"),Some(UniformValue::Number(0.0)));v["properties"]["transmission_color"]=json!([0.8,1,1]);assert!(authored_bundle(&v).is_err());v["groupModes"]["Transmission"]=json!("OFF");assert!(authored_bundle(&v).is_ok());v["properties"]["fuzz_weight"]=json!(0.5);assert!(authored_bundle(&v).is_err());v["groupModes"]["Fuzz"]=json!("OFF");assert!(authored_bundle(&v).is_ok());
}

#[test]
fn s157_binding_postfilter_affine_and_direct_normal_strength(){
    let fields=fields(16,7);let sources=BTreeMap::from([(id("s"),source(&fields))]);
    let mapping=MetricSampling{repeat_mm:[600.,300.],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
    let modified=|field:&str,factor:f32,bias:f32|Expr::BindingSample{field:id(field),mapping,factor,bias};
    let mut d=graph(&[("raw",field("s","roughness")),("rgb",field("s","baseColor")),("n",field("s","normal")),("before",Expr::Sample{field:id("raw"),mapping}),("beforeRgb",Expr::Sample{field:id("rgb"),mapping}),("after",modified("raw",-0.6,0.8)),("afterRgb",modified("rgb",0.5,0.25)),("flat",modified("n",0.,0.)),("weak",modified("n",0.4,0.))],&[("before","before"),("beforeRgb","beforeRgb"),("after","after"),("afterRgb","afterRgb"),("flat","flat"),("weak","weak")]);
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    let preview=|root|evaluate_metric_preview(&p,root,[4,4],[600.,300.],&sources,||false).unwrap();
    for (a,b) in preview("before").into_iter().zip(preview("after")){let (Constant::Float(a),Constant::Float(b))=(a,b)else{panic!("scalar")};assert!((b-(0.8-0.6*a)).abs()<1e-6);}
    for (a,b) in preview("beforeRgb").into_iter().zip(preview("afterRgb")){let (Constant::Color(a),Constant::Color(b))=(a,b)else{panic!("color")};for i in 0..3{assert!((b[i]-(0.25+0.5*a[i])).abs()<1e-6);}}
    assert!(preview("flat").iter().all(|v|*v==Constant::Normal([0.,0.,1.])));
    assert_eq!(root_route(&p,"weak").unwrap(),RootRoute::DirectNormal);assert_eq!(root(&p,"weak").normal_strength(),0.4);
    assert_eq!(root_route(&p,"after").unwrap(),RootRoute::Dynamic);
    let prog=renderer_poc::lower_root(&p,"after",||false).unwrap();assert_eq!(prog.instructions().len(),2);assert_eq!(prog.instructions()[1].meta()[0],11);
    assert_eq!(prog.instructions()[1].bits()[..2],[(-0.6f32).to_bits(),0.8f32.to_bits()]);
    let original=root(&p,"after").identity().to_owned();d.nodes.insert(id("after"),modified("raw",0.6,0.2));let q=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();assert_ne!(root(&q,"after").identity(),original);assert_eq!(q.dependencies(),p.dependencies());
    d.nodes.insert(id("after"),modified("raw",1.,0.3));assert!(plan(&d,&BTreeMap::new(),&sources,||false).is_err());
    d.nodes.insert(id("after"),modified("raw",f32::NAN,0.));assert!(plan(&d,&BTreeMap::new(),&sources,||false).is_err());
    d.nodes.insert(id("after"),modified("raw",0.6,0.2));d.nodes.insert(id("weak"),modified("n",0.4,0.1));assert!(plan(&d,&BTreeMap::new(),&sources,||false).is_err());
}

#[test]
fn s161_explicit_normal_field_composition_preserves_fixed_route_and_rejects_mixed_lattices(){
    let a=fields(32,1);let b=fields(64,2);
    let sources=BTreeMap::from([(id("a"),source(&a)),(id("b"),source(&b))]);
    let mut d=graph(&[("a",field("a","normal")),("b",field("a","normal")),("m",field("a","mask")),("blend",Expr::NormalFieldBlend{base:id("a"),top:id("b"),mask:id("m")}), ("sample",sample("blend",100.0))],&[("raw","blend"),("normal","sample")]);
    let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    assert_eq!(root_route(&p,"normal").unwrap(),RootRoute::FixedLattice);assert!(root_route(&p,"raw").is_err());
    let FixedSlot::Sampled{field,..}=prepare_fixed_slot(&p,"normal",Slot::Normal,&sources,||false).unwrap() else{panic!("fixed normal")};
    let pixels=field.evaluate(64<<20,1<<20,||false).unwrap();assert_eq!(pixels.len(),32*32);
    for (i,pixel) in pixels.iter().enumerate(){
        let PointValue::Value(Constant::Normal(n))=evaluate_lattice_point(&p,"raw",[i%32,i/32],&sources,||false).unwrap() else{panic!("normal")};
        assert_eq!(&pixel[..3],&n);assert!(n[2]>=0.0);near(n[0].hypot(n[1]).hypot(n[2]),1.0);
    }
    assert_eq!(field.evaluate(64<<20,1<<20,||true).unwrap_err().code,"MAT_IR_CANCELLED");
    assert!(renderer_poc::lower_root(&p,"normal",||false).is_err());
    d.nodes.insert(id("b"),Expr::Field{source:id("b"),output:id("normal")} );
    assert_eq!(plan(&d,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");
    d.nodes.insert(id("b"),sample("a",100.0));assert_eq!(plan(&d,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");
    d.nodes.insert(id("b"),Expr::Field{source:id("a"),output:id("normal")} );
    d.nodes.insert(id("blend"),Expr::NormalBlend{base:id("a"),top:id("b"),mask:id("m")});
    assert_eq!(plan(&d,&BTreeMap::new(),&sources,||false).unwrap_err().code,"MAT_IR_DOMAIN");
}

#[test]
fn s163_selected_slot_kernels_preserve_bundle_identity_and_domain(){
    // Compare actual sealed root identities, not just numerical agreement.
    // A selected lane must retain the old slot-specific point operation.
    let f=fields(32,1);let sources=BTreeMap::from([(id("s"),source(&f))]);
    for slot in Slot::ALL {
        let (a,b,output)=match slot {
            Slot::BaseColor|Slot::EmissionColor=>(color([0.2,0.3,0.4]),color([0.8,0.6,0.5]),"baseColor"),
            Slot::Normal=>(normal([0.,0.,1.]),normal([0.6,0.,0.8]),"normal"),
            _=>(float(0.25),float(0.75),"roughness"),
        };
        let mut d=graph(&[("a",a),("b",b),("mask",literal(0.25)),
            ("left",Expr::Bundle(BTreeMap::from([(slot,id("a"))]))),
            ("right",Expr::Bundle(BTreeMap::from([(slot,id("b"))]))),
            ("blend",Expr::Blend{base:id("left"),top:id("right"),mask:id("mask")}),
            ("legacy",Expr::Slot{bundle:id("blend"),slot}),
            ("direct",Expr::SlotBlend{slot,base:id("a"),top:id("b"),mask:id("mask")})],&[("legacy","legacy"),("direct","direct")]);
        for weight in [0.,0.25,1.] {
            d.nodes.insert(id("mask"),literal(weight));let p=run(&d);
            assert_eq!(p.roots()["legacy"],p.roots()["direct"],"{slot:?} weight {weight}");
        }
        // Sampled normals remain rejected for nontrivial post-filter blend.
        d.nodes.insert(id("field"),field("s",output));d.nodes.insert(id("a"),sample("field",100.));d.nodes.insert(id("b"),sample("field",200.));
        for weight in [0.,0.25,1.] {
            d.nodes.insert(id("mask"),literal(weight));let p=plan(&d,&BTreeMap::new(),&sources,||false);
            if slot==Slot::Normal&&weight==0.25 {assert_eq!(p.unwrap_err().code,"MAT_IR_DOMAIN");continue;}
            let p=p.unwrap();assert_eq!(p.roots()["legacy"],p.roots()["direct"]);
            assert_eq!(root(&p,"direct").class(),ExecutionClass::Dynamic);
            if weight==0.25{assert_eq!(root(&p,"direct").detail()[0],json!(slot.id()));}
        }
        // Isolated private lane is itself type-checked, even at mask endpoints.
        let invalid=graph(&[("a",float(0.25)),("b",float(0.75)),("m",float(0.)),("direct",Expr::SlotBlend{slot,base:id("a"),top:id("b"),mask:id("m")})],&[("r","direct")]);
        assert_eq!(plan(&invalid,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap_err().code,"MAT_IR_TYPE");
        if slot==Slot::Normal{continue;}
        d.nodes.remove("blend");d.nodes.remove("legacy");
        d.nodes.insert(id("overlay"),Expr::Overlay{base:id("left"),detail:id("right"),modes:BTreeMap::from([(slot,OverlayMode::Multiply)])});
        d.nodes.insert(id("legacy"),Expr::Slot{bundle:id("overlay"),slot});
        d.nodes.insert(id("direct"),Expr::SlotMultiply{slot,base:id("a"),detail:id("b")});
        let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();assert_eq!(p.roots()["legacy"],p.roots()["direct"]);
        assert_eq!(root(&p,"direct").detail()[0],json!(slot.id()));
        d.nodes.insert(id("b"),if matches!(slot,Slot::BaseColor|Slot::EmissionColor){color([1.;3])}else{float(1.)});
        let p=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();assert_eq!(p.roots()["legacy"],p.roots()["direct"]);assert_eq!(root(&p,"direct").operation(),"sample/1");
    }
    let d=graph(&[("a",normal([0.,0.,1.])),("b",normal([0.,0.,1.])),("direct",Expr::SlotMultiply{slot:Slot::Normal,base:id("a"),detail:id("b")})],&[("r","direct")]);
    assert_eq!(plan(&d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap_err().code,"MAT_IR_TYPE");
}
