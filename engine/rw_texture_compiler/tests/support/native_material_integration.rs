//! Actual Generator lanes and explicit pre-filter composition into existing V8
//! packets. No simulated texture resource or renderer-dependent test fixture.
use super::*;
use rw_kernel_gpu::{compiled_material_packet::{MaterialMap,MaterialInstance,PacketBudget,TypedMaterialPacket,INPUTS},compiled_texture_ffi::NativeStageBudget};
use rw_material_system::{generator_sources::GeneratorAddressMode,material_ir::*,project_textures::TextureUvTransform};
use std::collections::BTreeMap;
fn lane(output:&str,slot:usize,channels:&str)->MaterialLane{MaterialLane{output:output.into(),input:INPUTS[slot].into(),channels:channels.into(),settings:material_lane_settings(slot,channels,QualityProfile::High,BUILD).unwrap()}}
fn packet_budget()->PacketBudget{PacketBudget{image:NativeStageBudget{carrier:limits().artifact,max_texture_allocation:8<<20,max_upload_allocation:8<<20},max_total_tight:2<<20,max_total_copy:2<<20}}
#[test]
fn a1_native_renderer_lanes_and_warm_mapping_reuse(){
    let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["baseColor","roughness","normal","mask"],32,16,42);
    let lanes=[lane("baseColor",0,"rgb"),lane("roughness",2,"r"),lane("normal",4,"rgb")];
    let batch=c.compile_material_lanes(&p,&lanes,p.memory_upper_bound().max(1<<20),limits().artifact,||false).unwrap();
    assert!(batch.evaluated);assert_eq!(batch.memo_hits,0);assert_eq!(batch.outputs.len(),3);
    let images:Vec<_>=batch.outputs.into_iter().map(|o|{assert_artifact(&o.artifact);o.artifact}).collect();
    let mut records=vec![MaterialInstance{slots:[MaterialMap::NONE;6]};100];
    for (i,row) in records.iter_mut().enumerate(){for (index,slot) in [0usize,2,4].into_iter().enumerate(){row.slots[slot]=MaterialMap{image_index:index as u32,repeat_mm:600.0+i as f32,repeat_v_mm:300.0,address_mode:(i%3) as u32,offset_u:0.125,..MaterialMap::NONE};}}
    let packet=TypedMaterialPacket::new_verified_scene(&images,&records,packet_budget()).unwrap();packet.with_request(|r|{assert_eq!(r.instance_count,100);assert_eq!(r.image_count,3);});
    let attempts=c.stats().attempts;let reverse=[lanes[2].clone(),lanes[1].clone(),lanes[0].clone()];
    let warm=c.compile_material_lanes(&p,&reverse,1,limits().artifact,||false).unwrap();
    assert!(!warm.evaluated);assert_eq!(warm.memo_hits,3);assert_eq!(warm.resident_hits,3);assert_eq!(c.stats().attempts,attempts);
    for (out,old) in warm.outputs.iter().zip(images.iter().rev()){assert_eq!(out.status,CacheStatus::Hit);assert_eq!(out.artifact.descriptor(),old.descriptor());assert_eq!(out.artifact.payload().as_ptr(),old.payload().as_ptr());}
    assert!(c.compile_material_lanes(&p,&[lane("mask",2,"r")],1<<20,limits().artifact,||false).is_err());
    assert!(c.compile_material_lanes(&p,&[lanes[0].clone(),lanes[0].clone()],1<<20,limits().artifact,||false).is_err());
    assert!(c.compile_material_lanes(&p,&lanes,1<<20,ArtifactBudget{max_tight:1,max_copy:1},||false).is_err());
    assert!(matches!(c.compile_material_lanes(&p,&lanes,1<<20,limits().artifact,||true),Err(CompilerError::Cancelled)));
    let stale=field_plan(brick(),&["baseColor","roughness","normal","mask"],32,16,43);
    assert!(c.compile_material_lanes(&stale,&lanes,1,limits().artifact,||false).is_err());
    drop(c);let c=service(&t,limits());let again=c.compile_material_lanes(&p,&lanes,p.memory_upper_bound().max(1<<20),limits().artifact,||false).unwrap();
    assert!(again.evaluated);assert_eq!(again.memo_hits,0);assert!(again.outputs.iter().all(|o|o.status==CacheStatus::Hit));
}
#[test]
fn a1_native_renderer_explicit_color_and_packed_projections(){
    let t=Temp::new();let c=service(&t,limits());
    let p=field_plan(constant_recipe("field.constant.vec3@1",serde_json::json!({"value":{"value":[0.2,0.4,0.6]}}),"packedData","data8.rgb"),&["result"],8,4,42);
    let lanes=[lane("result",1,"r"),lane("result",2,"g"),lane("result",3,"b")];
    let batch=c.compile_material_lanes(&p,&lanes,p.memory_upper_bound(),limits().artifact,||false).unwrap();
    for (o,v) in batch.outputs.iter().zip([51u8,102,153]){assert!(o.artifact.payload().iter().all(|&b|b==v));}
    let p=field_plan(constant_recipe("field.constant.color4@1",serde_json::json!({"value":{"value":[0.2,0.4,0.6,0.5]}}),"colorAlpha","srgb8.rgba"),&["result"],8,4,42);
    let batch=c.compile_material_lanes(&p,&[lane("result",0,"rgb"),lane("result",5,"rgb")],p.memory_upper_bound(),limits().artifact,||false).unwrap();
    assert_eq!(batch.outputs[0].artifact.payload(),batch.outputs[1].artifact.payload());
    assert!(batch.outputs[0].artifact.payload().chunks_exact(4).all(|p|p[3]==255));
    let p=field_plan(constant_recipe("field.constant.float@1",serde_json::json!({"value":{"value":0.5}}),"data","data8.r"),&["result"],8,4,42);
    let batch=c.compile_material_lanes(&p,&[lane("result",1,"r"),lane("result",2,"r"),lane("result",3,"r")],p.memory_upper_bound(),limits().artifact,||false).unwrap();
    assert!(batch.outputs.iter().all(|o|o.artifact.payload().iter().all(|&v|v==128)));
}
fn definition(mapping:MetricSampling)->Definition{
    let mut d=Definition::default();
    let lit=|v|Expr::Literal(v);let field=|output:&str|Expr::Field{source:"brick".into(),output:output.into()};
    for (id,rough) in [("a",0.2),("b",0.8)]{
        let mut slots=BTreeMap::new();
        for slot in Slot::ALL {let key=format!("{id}.{}",slot.id());let value=match slot{
            Slot::BaseColor if id=="a"=>field("baseColor"),Slot::BaseColor=>lit(Constant::Color([1.0,0.5,0.0])),
            Slot::Roughness=>lit(Constant::Float(rough)),Slot::Normal=>lit(Constant::Normal([0.0,0.0,1.0])),
            Slot::EmissionColor=>lit(Constant::Color([0.0;3])),_=>lit(Constant::Float(0.0))};d.nodes.insert(key.clone(),value);slots.insert(slot,key);}
        d.nodes.insert(id.into(),Expr::Bundle(slots));
    }
    d.nodes.insert("mask".into(),field("mask"));d.nodes.insert("blend".into(),Expr::Blend{base:"a".into(),top:"b".into(),mask:"mask".into()});
    for (root,slot) in [("color",Slot::BaseColor),("rough",Slot::Roughness)]{let raw=format!("raw_{root}");d.nodes.insert(raw.clone(),Expr::Slot{bundle:"blend".into(),slot});d.nodes.insert(root.into(),Expr::Sample{field:raw.clone(),mapping});d.roots.insert(root.into(),root.into());d.roots.insert(raw.clone(),raw);}
    d.roots.insert("uniform".into(),"blend".into());
    // Explicit dynamic blend of uniform properties after mask sampling.
    d.nodes.insert("sample_mask".into(),Expr::Sample{field:"mask".into(),mapping});
    d.nodes.insert("dynamic_base".into(),Expr::Literal(Constant::Color([0.0;3])));
    if let Expr::Bundle(s)=d.nodes["a"].clone(){let mut slots=s;slots.insert(Slot::BaseColor,"dynamic_base".into());d.nodes.insert("da".into(),Expr::Bundle(slots));}
    d.nodes.insert("dynamic".into(),Expr::Blend{base:"da".into(),top:"b".into(),mask:"sample_mask".into()});d.roots.insert("dynamic".into(),"dynamic".into());d
}
#[test]
fn a1_fixed_composition_compiles_real_v8_material_slots(){
    let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["baseColor","mask"],32,16,42);
    let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let sources=BTreeMap::from([("brick".into(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f})]);
    let mapping=MetricSampling{repeat_mm:[600.0,300.0],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
    let ir=plan(&definition(mapping),&BTreeMap::new(),&sources,||false).unwrap();
    let mut artifacts=Vec::new();let mut record=MaterialInstance{slots:[MaterialMap::NONE;6]};
    for (root,raw,slot,index) in [("color","raw_color",Slot::BaseColor,0usize),("rough","raw_rough",Slot::Roughness,2usize)]{
        let FixedSlot::Sampled{field,..}=prepare_fixed_slot(&ir,root,slot,&sources,||false).unwrap() else{panic!("sampled")};
        let data=field.evaluate(1<<20,1<<20,||false).unwrap();assert_eq!(data.len(),512);
        for (i,p) in data.iter().enumerate(){let PointValue::Value(v)=evaluate_lattice_point(&ir,raw,[i%32,i/32],&sources,||false).unwrap() else{panic!("point")};match v{Constant::Float(v)=>assert_eq!(p[0],v),Constant::Color(v)=>assert_eq!(&p[..3],v.as_slice()),_=>panic!("type")};}
        let result=c.compile_fixed_slot(&ir,root,slot,&sources,QualityProfile::High,1<<20,1<<20,||false).unwrap();
        record.slots[index]=result.material_map(artifacts.len() as u32).unwrap();let CompiledFixedSlot::Sampled{artifact,..}=result else{panic!("artifact")};assert_artifact(&artifact.artifact);artifacts.push(artifact.artifact);
    }
    let records=[record;100];let packet=TypedMaterialPacket::new_verified_scene(&artifacts,&records,packet_budget()).unwrap();packet.with_request(|r|{assert_eq!(r.image_count,2);assert_eq!(r.instance_count,100);});
    let uniform=c.compile_fixed_slot(&ir,"uniform",Slot::CoatWeight,&sources,QualityProfile::High,1<<20,1<<20,||false).unwrap();assert!(matches!(uniform,CompiledFixedSlot::Uniform(Constant::Float(v)) if v==0.0));
    for root in ["raw_color","dynamic"]{assert!(c.compile_fixed_slot(&ir,root,Slot::BaseColor,&sources,QualityProfile::High,1<<20,1<<20,||false).is_err());}
    assert!(c.compile_fixed_slot(&ir,"color",Slot::BaseColor,&BTreeMap::new(),QualityProfile::High,1<<20,1<<20,||false).is_err());
    assert!(c.compile_fixed_slot(&ir,"color",Slot::BaseColor,&sources,QualityProfile::High,1<<20,1,||false).is_err());
    assert!(c.compile_fixed_slot(&ir,"color",Slot::BaseColor,&sources,QualityProfile::High,1,1<<20,||false).is_err());
    let moved=plan(&definition(MetricSampling{repeat_mm:[20.0,40.0],..mapping}),&BTreeMap::new(),&sources,||false).unwrap();
    let new=c.compile_fixed_slot(&moved,"color",Slot::BaseColor,&sources,QualityProfile::High,1<<20,1<<20,||false).unwrap();assert_eq!(new.material_map(0).unwrap().repeat_mm,20.0);
    let CompiledFixedSlot::Sampled{artifact,..}=new else{panic!("artifact")};assert_eq!(artifact.status,CacheStatus::Hit);assert_eq!(artifact.artifact.descriptor(),artifacts[0].descriptor());
}

#[test]
fn interactive_hazard_stripes_demand_incremental_and_resident_parity(){
    let t=Temp::new();let mut l=limits();l.mip.max_pixel_bytes=128*1024*1024;
    let c=service(&t,l);let budget=128*1024*1024;
    let mut q=rw_texture_engine::BuiltinPreviewRequest{recipe_id:"psl_3ujqt7wos4wxsriyjehipjuzb7ybw5yd3k7rpp7d34uibh6ytm6a".into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[200.0,120.0],width:64,height:40,output:"baseColor".into()};
    let ids=["baseColor","normal","roughness","metalness"].map(str::to_owned);
    let full=rw_texture_engine::prepare_builtin_production(&q).unwrap();
    let a=rw_texture_engine::prepare_builtin_material_outputs(&q,&ids).unwrap();
    assert!(a.step_count()<full.step_count());assert!(a.selected_output("height").is_none());
    let lanes=[lane("baseColor",0,"rgb"),lane("normal",4,"rgb"),lane("roughness",2,"r"),lane("metalness",1,"r")];
    let before=c.compile_material_lanes(&a,&lanes,budget,l.artifact,||false).unwrap();
    assert!(before.evaluated);assert_eq!(before.memo_hits,0);assert!(before.field_misses>0);
    q.overrides.insert("markColor".into(),serde_json::json!([0.2,0.7,0.1]));
    let b=rw_texture_engine::prepare_builtin_material_outputs(&q,&ids).unwrap();
    assert_ne!(a.semantic_identity().generation_sha256,b.semantic_identity().generation_sha256);
    assert_ne!(a.selected_output_execution_key("baseColor"),b.selected_output_execution_key("baseColor"));
    for id in &ids[1..]{assert_eq!(a.selected_output_execution_key(id),b.selected_output_execution_key(id));}
    let next=c.compile_material_lanes(&b,&lanes,budget,l.artifact,||false).unwrap();
    assert!(next.evaluated);assert_eq!(next.memo_hits,3);assert_eq!(next.resident_hits,3);
    assert!(next.field_hits>0);assert!(next.field_misses>0);assert!(next.field_misses<before.field_misses);
    assert_ne!(next.outputs[0].artifact.descriptor().compile_key,before.outputs[0].artifact.descriptor().compile_key);
    for (x,y) in next.outputs[1..].iter().zip(&before.outputs[1..]){assert_eq!(x.artifact.descriptor(),y.artifact.descriptor());assert_eq!(x.artifact.payload().as_ptr(),y.artifact.payload().as_ptr());}
    let single=rw_texture_engine::prepare_builtin_material_outputs(&q,&ids[..1]).unwrap();
    assert_eq!(b.selected_output_execution_key("baseColor"),single.selected_output_execution_key("baseColor"));
    let hit=c.compile_material_lanes(&single,&lanes[..1],1,l.artifact,||false).unwrap();assert_eq!(hit.resident_hits,1);assert!(!hit.evaluated);
    // A separate service revalidates the actual CAS file. Same compile keys and payloads as incremental execution.
    let cold=service(&t,l).compile_material_lanes(&b,&lanes,budget,l.artifact,||false).unwrap();
    for (x,y) in cold.outputs.iter().zip(&next.outputs){assert_eq!(x.artifact.descriptor(),y.artifact.descriptor());assert_eq!(x.artifact.payload(),y.artifact.payload());}
    q.overrides.insert("stripeCount".into(),serde_json::json!(12));
    let changed=rw_texture_engine::prepare_builtin_material_outputs(&q,&ids).unwrap();
    assert_ne!(changed.selected_output_execution_key("normal"),b.selected_output_execution_key("normal"));
    assert_eq!(changed.selected_output_execution_key("roughness"),b.selected_output_execution_key("roughness"));
    assert_eq!(changed.selected_output_execution_key("metalness"),b.selected_output_execution_key("metalness"));
    assert!(matches!(c.compile_material_lanes(&b,&lanes,budget,l.artifact,||true),Err(CompilerError::Cancelled)));
}

#[test]
fn authored_bundle_graph_compiles_nested_programs_for_shared_owners(){
    use rw_material_system::material_graph::Document;
    let doc=Document::parse(include_str!("../../../rw_material_system/tests/support/material_graph_sampled.json")).unwrap();
    let t=Temp::new();let compiler=service(&t,limits());
    let mut fields=Vec::new();for (seed,output) in [(42,"baseColor"),(43,"baseColor"),(44,"mask")]{
        let p=field_plan(brick(),&[output],32,16,seed);fields.push(rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap());
    }
    let sources:BTreeMap<_,_>=["a","b","c"].into_iter().zip(fields.iter()).map(|(s,f)|(format!("gi_{}",s.repeat(32)),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:f})).collect();
    let owners=[Some("user:result");100];let surfaces=BTreeMap::from([("user:result".to_owned(),rw_material_system::material_definition::empty_surface())]);
    let batch=compiler.compile_authored_surfaces(&doc,&owners,&sources,&surfaces,QualityProfile::High,1<<20,packet_budget(),||false).unwrap();
    use rw_kernel_gpu::property_index_table::Source as IndexedSource;
    let table=batch.property_table();assert_eq!(table.owner_count(),100);assert_eq!(table.unique_count(),1);
    assert!(matches!(table.binding(0,1).unwrap().source,IndexedSource::Dynamic(_)));
    assert!(matches!(table.binding(0,6).unwrap().source,IndexedSource::Dynamic(_)));
    assert_eq!(table.binding(0,37).unwrap().source,IndexedSource::Context(0));
    assert_eq!(table.binding(99,1),table.binding(0,1));assert_eq!(table.bytes().len(),table.byte_count());
    assert_eq!(batch.uniforms()[0][4],Some(Constant::Normal([0.0,0.0,1.0])));assert_eq!(batch.uniforms()[0][0],None);assert_eq!(batch.uniforms()[0][2],None);
    {let bound=batch.packet().unwrap().packet().unwrap();
    bound.with_host_request(|r|{assert!(r.maps.is_null());assert!(!r.execution.is_null());let e=unsafe{&*r.execution};assert!(e.slots.is_null());assert_eq!(e.owner_count,100);assert_eq!(e.program_count,2);});}
    let (_,packet)=batch.into_parts();let (images,maps,execution)=packet.unwrap().into_parts();let execution=execution.unwrap();assert_eq!(images.len(),3);assert_eq!(maps.len(),100);assert_eq!(execution.spans().len(),2);assert_eq!(execution.sources().len(),3);assert!(execution.slots().windows(2).all(|w|w[0]==w[1]));
    assert!(compiler.compile_authored_materials(&doc,&owners,&BTreeMap::new(),QualityProfile::High,1<<20,packet_budget(),||false).is_err());
    assert!(compiler.compile_authored_materials(&doc,&owners,&sources,QualityProfile::High,1<<20,packet_budget(),||true).is_err());
    let uniform=Document::parse(include_str!("../../../rw_material_system/tests/support/material_graph_uniform.json")).unwrap();let b=compiler.compile_authored_materials(&uniform,&owners,&BTreeMap::new(),QualityProfile::High,1<<20,packet_budget(),||false).unwrap();assert!(b.packet().is_none());assert!(b.uniforms()[0].iter().all(Option::is_some));
    let canonical=compiler.compile_authored_surfaces(&uniform,&owners,&BTreeMap::new(),&surfaces,QualityProfile::High,1<<20,packet_budget(),||false).unwrap();
    let packet=canonical.packet().unwrap().packet().unwrap();packet.with_request(|r|{assert_eq!(r.image_count,0);assert_eq!(r.instance_count,100);assert!(r.indexed_size>0);assert!(r.execution.is_null());});
    packet.with_host_request(|r|{assert!(r.maps.is_null());assert!(r.execution.is_null());assert_eq!(r.instance_count,100);assert!(r.indexed_size>0);});
    assert_eq!(canonical.property_table().binding(0,rw_kernel_gpu::property_index_table::NORMAL_TS).unwrap().source,IndexedSource::Uniform([0.,0.,1.,0.]));
}

#[test]
fn authored_fields_share_bounded_incremental_cache(){
 let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["baseColor","roughness"],32,16,42);let reserve=c.composition_cache_reserve().unwrap();let budget=reserve+p.memory_upper_bound();
 assert!(c.admit_composition_plan(&p,budget-1,||false).is_err());
 let a=c.admit_composition_plan(&p,budget,||false).unwrap();let b=c.admit_composition_plan(&p,budget,||false).unwrap();assert_eq!(a.identity(),b.identity());assert_eq!(a.fields()[0].pixels().as_ptr(),b.fields()[0].pixels().as_ptr());assert!(matches!(c.admit_composition_plan(&p,budget,||true),Err(CompilerError::Cancelled)));
}

#[test]
fn authored_normal_fixed_and_dynamic_owner_packet(){
    use rw_material_system::material_graph::{Document,Node,Operator,FieldKind,Edge,Endpoint};
    fn with_normal(mut d:Document)->Document{
        for def in d.definitions.iter_mut().filter(|d|d.id=="steel"||d.id=="paint"){
            def.nodes.iter_mut().find(|n|n.id=="normal").unwrap().operation=Operator::Sample{field_type:FieldKind::Normal};
            def.nodes.push(Node{id:"normalField".into(),operation:Operator::Generator{instance_id:Some(format!("gi_{}","a".repeat(32))),output_id:Some("normal".into()),field_type:FieldKind::Normal}});
            def.nodes.push(Node{id:"normalMap".into(),operation:Operator::Metric{repeat_mm:[50.,100.],rotation_deg:90.,offset_u:0.125,offset_v:-0.25,address:GeneratorAddressMode::Mirror}});
            let edge=|node:&str,port:&str,target:&str|Edge{from:Endpoint{node:node.into(),port:port.into()},to:Endpoint{node:"normal".into(),port:target.into()}};
            def.edges.extend([edge("normalField","output","field"),edge("normalMap","mapping","mapping")]);
        }d
    }
    let t=Temp::new();let c=service(&t,limits());
    let plans=[field_plan(brick(),&["baseColor","normal"],32,16,42),field_plan(brick(),&["baseColor"],32,16,43),field_plan(brick(),&["mask"],32,16,44)];
    let fields:Vec<_>=plans.iter().map(|p|rw_texture_engine::evaluate_admitted_fields(p,p.memory_upper_bound(),||false).unwrap()).collect();
    let sources:BTreeMap<_,_>=["a","b","c"].into_iter().zip(&fields).map(|(s,f)|(format!("gi_{}",s.repeat(32)),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:f})).collect();
    let uniform=with_normal(Document::parse(include_str!("../../../rw_material_system/tests/support/material_graph_uniform.json")).unwrap());
    let sampled=with_normal(Document::parse(include_str!("../../../rw_material_system/tests/support/material_graph_sampled.json")).unwrap());
    let owners=[Some("user:steel"),None,Some("user:steel")];
    for profile in [QualityProfile::High,QualityProfile::Balanced]{
        let fixed=c.compile_authored_materials(&uniform,&owners,&sources,profile,1<<20,packet_budget(),||false).unwrap();
        let p=fixed.packet().unwrap();assert_eq!(p.bound_slots(0),Some([false,false,false,false,true,false]));assert_eq!(p.bound_slots(1),Some([false;6]));assert_eq!(p.bound_slots(2),p.bound_slots(0));assert_eq!(p.bound_slots(3),None);
        assert_eq!(fixed.uniforms()[0][4],None);assert!(fixed.uniforms()[1].iter().all(Option::is_none));
        p.packet().unwrap().with_request(|r|{assert!(r.execution.is_null());assert_eq!(r.image_count,1);assert_eq!(r.instance_count,3);});
        let (_,packet)=fixed.into_parts();let (images,maps,execution)=packet.unwrap().into_parts();assert!(execution.is_none());assert_eq!(maps[0].slots[4],maps[2].slots[4]);assert_eq!(maps[0].slots[4].repeat_mm,50.);assert_eq!(maps[0].slots[4].repeat_v_mm,100.);assert!((maps[0].slots[4].sin_rotation-1.).abs()<1e-6);assert_artifact(&images[0]);
        let mixed=c.compile_authored_materials(&sampled,&owners,&sources,profile,1<<20,packet_budget(),||false).unwrap();let p=mixed.packet().unwrap();assert_eq!(p.bound_slots(0),Some([true,false,false,false,true,false]));assert_eq!(p.bound_slots(1),Some([false;6]));p.packet().unwrap().with_request(|r|{assert!(!r.execution.is_null());assert_eq!(r.image_count,2);});
        // The ordinary canonical Host must consume the exact same bank, not
        // compile a separate slot-oriented resource path. Mixed owner rows
        // include an unbound draw and repeated material instances.
        let profiles=BTreeMap::from([("user:steel".into(),rw_material_system::material_definition::empty_surface())]);
        let canonical=c.compile_authored_surfaces(&sampled,&owners,&sources,&profiles,profile,1<<20,packet_budget(),||false).unwrap();
        let appearance=canonical.owner_appearance(0).unwrap();
        assert_eq!(appearance.0,mixed.uniforms()[0]);assert_eq!(appearance.1,mixed.packet().unwrap().bound_slots(0).unwrap());
        assert_eq!(canonical.owner_appearance(2).unwrap(),appearance);assert!(canonical.owner_appearance(1).is_err());
        assert_eq!(mixed.owner_appearance(0).unwrap(),appearance);
        assert_eq!(canonical.uniforms(),mixed.uniforms());
        let t=canonical.property_table();assert_eq!(t.binding(0,41),t.binding(2,41));assert!(t.binding(1,0).is_none());
        assert!(matches!(t.binding(0,41).unwrap().source,rw_kernel_gpu::property_index_table::Source::Fixed(_)));
        assert!(matches!(t.binding(0,1).unwrap().source,rw_kernel_gpu::property_index_table::Source::Dynamic(_)));
        assert_eq!(canonical.packet().unwrap().indexed().unwrap().bytes(),t.bytes());
        let (_,old)=mixed.into_parts();let (_,new)=canonical.into_parts();
        let (old_images,old_maps,old_exec)=old.unwrap().into_parts();let(new_images,new_maps,new_exec)=new.unwrap().into_parts();
        assert_eq!(old_maps,new_maps);assert_eq!(old_exec,new_exec);assert_eq!(old_images.len(),new_images.len());
        for (a,b) in old_images.iter().zip(&new_images){assert_eq!(a.descriptor(),b.descriptor());assert_eq!(a.payload(),b.payload());}
        // S157: modifiers remain in the common owner packet, not in image bytes.
        let mut modified=sampled.clone();
        let steel=modified.definitions.iter_mut().find(|d|d.id=="steel").unwrap();
        steel.nodes.iter_mut().find(|n|n.id=="color").unwrap().operation=Operator::BindingSample{field_type:FieldKind::Color,factor:-0.5,bias:0.75};
        steel.nodes.iter_mut().find(|n|n.id=="normal").unwrap().operation=Operator::BindingSample{field_type:FieldKind::Normal,factor:0.4,bias:0.};
        let b=c.compile_authored_surfaces(&modified,&owners,&sources,&profiles,profile,1<<20,packet_budget(),||false).unwrap();
        let t=b.property_table();assert_eq!(t.binding(0,41),t.binding(2,41));assert!(t.binding(1,0).is_none());
        assert!(matches!(t.binding(0,41).unwrap().source,rw_kernel_gpu::property_index_table::Source::Fixed(_)));
        assert!(matches!(t.binding(0,1).unwrap().source,rw_kernel_gpu::property_index_table::Source::Dynamic(_)));
        let (_,packet)=b.into_parts();let(images,maps,execution)=packet.unwrap().into_parts();
        assert_eq!(maps[0].slots[4].factor,0.4);assert_eq!(maps[0].slots[4],maps[2].slots[4]);
        assert_eq!(images.len(),new_images.len());
        for (a,b) in images.iter().zip(&new_images){assert_eq!(a.descriptor(),b.descriptor());assert_eq!(a.payload(),b.payload());}
        let execution=execution.unwrap();let op=execution.records().iter().find(|r|r.meta[0]==11).unwrap();
        assert_eq!(f32::from_bits(op.bits[0]),-0.5);assert_eq!(f32::from_bits(op.bits[1]),0.75);
        let mut tiny=packet_budget();tiny.max_total_tight=1;assert!(c.compile_authored_materials(&sampled,&owners,&sources,profile,1<<20,tiny,||false).is_err());
    }
    assert!(c.compile_authored_materials(&uniform,&owners,&BTreeMap::new(),QualityProfile::High,1<<20,packet_budget(),||false).is_err());
}

#[test]
fn explicit_spatial_generator_projection_keeps_lane_identity_and_typed_execution(){
    use renderer_poc::{lower_root,pack_owners};
    use serde_json::json;
    let t=Temp::new();let c=service(&t,limits());let mut recipe=brick();
    recipe["nodes"].as_array_mut().unwrap().push(json!({"id":"packed","op":"channel.packData@1","inputs":{"r":{"node":"brick_toScalar","port":"out"},"g":{"node":"rough","port":"out"},"b":{"node":"roughBrick","port":"out"}}}));
    recipe["outputs"].as_array_mut().unwrap().push(json!({"id":"packed","semantic":"packedData","encoding":"data8.rgb","source":{"node":"packed","port":"out"}}));
    let p=field_plan(recipe,&["packed"],32,16,42);
    let fields=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let pixels=fields.fields()[0].pixels();assert!(pixels.windows(2).any(|w|w[0][0]!=w[1][0]));
    let sources=BTreeMap::from([("packed".into(),Source{requested:fields.resolved_recipe_ref().clone(),expected_generation:fields.identity().generation_sha256.clone(),fields:&fields})]);
    let mapping=MetricSampling{repeat_mm:[600.,300.],transform:TextureUvTransform{rotation_deg:0.,offset_u:0.,offset_v:0.},address:GeneratorAddressMode::Wrap};
    let mut d=Definition::default();
    for (name,projection) in [("red",FieldProjection::Red),("green",FieldProjection::Green),("blue",FieldProjection::Blue)]{
        let raw=format!("raw_{name}");d.nodes.insert(raw.clone(),Expr::ProjectedField{source:"packed".into(),output:"packed".into(),projection});d.roots.insert(raw.clone(),raw.clone());
        d.nodes.insert(name.into(),Expr::Sample{field:raw,mapping});d.roots.insert(name.into(),name.into());
    }
    d.nodes.insert("product".into(),Expr::ValueMultiply{color:false,a:"red".into(),b:"green".into()});d.roots.insert("product".into(),"product".into());
    d.nodes.insert("raw_product".into(),Expr::ValueMultiply{color:false,a:"raw_red".into(),b:"raw_green".into()});
    d.nodes.insert("prefilter".into(),Expr::Sample{field:"raw_product".into(),mapping});d.roots.insert("prefilter".into(),"prefilter".into());
    let ir=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();assert_eq!(ir.dependencies().len(),3);
    assert_eq!(root_route(&ir,"prefilter").unwrap(),RootRoute::FixedLattice);assert_eq!(root_route(&ir,"product").unwrap(),RootRoute::Dynamic);
    let FixedSlot::Sampled{field,..}=prepare_fixed_slot(&ir,"prefilter",Slot::Roughness,&sources,||false).unwrap() else{panic!("prefilter")};
    let fixed=field.evaluate(1<<20,1<<20,||false).unwrap();for (i,pixel) in pixels.iter().enumerate(){assert_eq!(fixed[i][0],pixel[0]*pixel[1]);}
    for (channel,name) in ["red","green","blue"].into_iter().enumerate(){
        let raw=format!("raw_{name}");let FixedSlot::Sampled{field,..}=prepare_fixed_slot(&ir,name,Slot::Roughness,&sources,||false).unwrap() else{panic!("fixed field")};
        let fixed=field.evaluate(1<<20,1<<20,||false).unwrap();
        let preview=evaluate_metric_preview(&ir,name,[32,16],[600.,300.],&sources,||false).unwrap();
        for (i,pixel) in pixels.iter().enumerate(){
            assert_eq!(evaluate_lattice_point(&ir,&raw,[i%32,i/32],&sources,||false).unwrap(),PointValue::Value(Constant::Float(pixel[channel])));
            assert_eq!(fixed[i][0],pixel[channel]);let Constant::Float(value)=preview[i] else{panic!("scalar preview")};assert!((value-pixel[channel]).abs()<1e-5);
        }
    }
    let programs=["red","green","blue","product"].map(|root|lower_root(&ir,root,||false).unwrap());
    let refs=programs.iter().collect::<Vec<_>>();
    for profile in [QualityProfile::High,QualityProfile::Balanced]{
        let direct=["r","g","b"].map(|channels|MaterialLane{output:"packed".into(),input:"base_metalness".into(),channels:channels.into(),settings:material_lane_settings(1,channels,profile,BUILD).unwrap()});
        let batch=c.compile_material_lanes(&p,&direct,128<<20,limits().artifact,||false).unwrap();
        let bound=c.compile_bound_execution_profile(pack_owners(&refs,&[0,1,2,3,0]).unwrap(),&[&fields],profile,128<<20,limits().artifact,||false).unwrap();
        assert_eq!(bound.artifacts().len(),3);assert_eq!(bound.table().owners()[0],bound.table().owners()[4]);
        for (dep,artifact) in bound.table().sources().iter().zip(bound.artifacts()){
            let index=match dep.projection.unwrap(){FieldProjection::Red=>0,FieldProjection::Green=>1,FieldProjection::Blue=>2,_=>panic!("unexpected projection")};
            assert_eq!(artifact.descriptor(),batch.outputs[index].artifact.descriptor());assert_eq!(artifact.payload(),batch.outputs[index].artifact.payload());
        }
        let packet=bound.into_material_packet(vec![],vec![MaterialInstance{slots:[MaterialMap::NONE;6]};2],&[[None,Some(0),Some(1),Some(2),None,None],[None,Some(3),Some(4),None,None,None]],packet_budget()).unwrap();
        packet.packet().unwrap().with_request(|r|assert_eq!((r.image_count,r.instance_count),(3,2)));
    }
    let mut stale=fields.resolved_recipe_ref().clone();stale.accepted_revision+=1;
    let stale_sources=BTreeMap::from([("packed".into(),Source{requested:stale,expected_generation:fields.identity().generation_sha256.clone(),fields:&fields})]);
    assert!(plan(&d,&BTreeMap::new(),&stale_sources,||false).is_err());
    d.nodes.insert("raw_red".into(),Expr::ProjectedField{source:"packed".into(),output:"packed".into(),projection:FieldProjection::Rgb});
    assert!(plan(&d,&BTreeMap::new(),&sources,||false).is_err());
    d.nodes.insert("raw_red".into(),Expr::Field{source:"packed".into(),output:"packed".into()});assert!(plan(&d,&BTreeMap::new(),&sources,||false).is_err());
}

#[test]
fn explicit_rgba_field_projection_preserves_rgb_without_alpha_inference(){
    use renderer_poc::{lower_root,pack_owners};
    // Actual varying native producer; no fabricated field lease or Uniform shortcut.
    let t=Temp::new();let c=service(&t,limits());
    let mut recipe=constant_recipe("channel.withAlpha@1",serde_json::json!({}),"colorAlpha","srgb8.rgba");
    recipe["nodes"]=serde_json::json!([
        {"id":"uv","op":"coord.uv@1","inputs":{}},
        {"id":"split","op":"coord.split@1","inputs":{"uv":{"node":"uv","port":"out"}}},
        {"id":"half","op":"field.constant.float@1","inputs":{"value":{"value":0.5}}},
        {"id":"rgb","op":"channel.combineRGB@1","inputs":{"r":{"node":"split","port":"u"},"g":{"node":"split","port":"v"},"b":{"node":"half","port":"out"}}},
        {"id":"target","op":"channel.withAlpha@1","inputs":{"rgb":{"node":"rgb","port":"out"},"alpha":{"node":"split","port":"v"}}}
    ]);
    let p=field_plan(recipe,&["result"],32,16,42);
    let fields=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();let pixels=fields.fields()[0].pixels();
    for (i,pixel) in pixels.iter().enumerate(){let u=(i%32) as f32/32.+0.5/32.;let v=(i/32) as f32/16.+0.5/16.;assert_eq!(*pixel,[u,v,0.5,v]);}
    let sources=BTreeMap::from([("rgba".into(),Source{requested:fields.resolved_recipe_ref().clone(),expected_generation:fields.identity().generation_sha256.clone(),fields:&fields})]);
    let mapping=MetricSampling{repeat_mm:[600.,300.],transform:TextureUvTransform{rotation_deg:0.,offset_u:0.,offset_v:0.},address:GeneratorAddressMode::Wrap};
    let mut d=Definition::default();d.nodes.insert("raw".into(),Expr::ProjectedField{source:"rgba".into(),output:"result".into(),projection:FieldProjection::Rgb});
    d.nodes.insert("rgb".into(),Expr::Sample{field:"raw".into(),mapping});d.roots.insert("raw".into(),"raw".into());d.roots.insert("rgb".into(),"rgb".into());
    d.nodes.insert("raw_alpha".into(),Expr::ProjectedField{source:"rgba".into(),output:"result".into(),projection:FieldProjection::Alpha});
    d.nodes.insert("alpha".into(),Expr::Sample{field:"raw_alpha".into(),mapping});d.roots.insert("raw_alpha".into(),"raw_alpha".into());d.roots.insert("alpha".into(),"alpha".into());
    let ir=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    let FixedSlot::Sampled{field,..}=prepare_fixed_slot(&ir,"rgb",Slot::BaseColor,&sources,||false).unwrap() else{panic!("color lattice")};
    let fixed=field.evaluate(1<<20,1<<20,||false).unwrap();let preview=evaluate_metric_preview(&ir,"rgb",[32,16],[600.,300.],&sources,||false).unwrap();
    for (i,pixel) in pixels.iter().enumerate(){
        let rgb=[pixel[0],pixel[1],pixel[2]];assert_eq!(fixed[i],[rgb[0],rgb[1],rgb[2],1.]);
        assert_eq!(evaluate_lattice_point(&ir,"raw",[i%32,i/32],&sources,||false).unwrap(),PointValue::Value(Constant::Color(rgb)));
        let Constant::Color(v)=preview[i] else{panic!("color preview")};assert!(v.iter().zip(rgb).all(|(a,b)|(*a-b).abs()<1e-5));
    }
    let FixedSlot::Sampled{field,..}=prepare_fixed_slot(&ir,"alpha",Slot::Roughness,&sources,||false).unwrap() else{panic!("alpha lattice")};
    let fixed_alpha=field.evaluate(1<<20,1<<20,||false).unwrap();let alpha_preview=evaluate_metric_preview(&ir,"alpha",[32,16],[600.,300.],&sources,||false).unwrap();
    for (i,pixel) in pixels.iter().enumerate(){assert_eq!(fixed_alpha[i][0],pixel[3]);assert_eq!(evaluate_lattice_point(&ir,"raw_alpha",[i%32,i/32],&sources,||false).unwrap(),PointValue::Value(Constant::Float(pixel[3])));let Constant::Float(v)=alpha_preview[i] else{panic!("alpha preview")};assert!((v-pixel[3]).abs()<1e-5);}
    let program=lower_root(&ir,"rgb",||false).unwrap();let alpha=lower_root(&ir,"alpha",||false).unwrap();
    let uniform=field_plan(constant_recipe("field.constant.color4@1",serde_json::json!({"value":{"value":[0.2,0.4,0.6,0.75]}}),"colorAlpha","srgb8.rgba"),&["result"],8,4,42);
    assert_eq!(FieldProjection::Alpha.constant(&uniform,"result"),Some(Constant::Float(0.75)));assert_eq!(FieldProjection::Rgb.constant(&uniform,"result"),Some(Constant::Color([0.2,0.4,0.6])));
    for profile in [QualityProfile::High,QualityProfile::Balanced]{
        let direct=[MaterialLane{output:"result".into(),input:"base_color".into(),channels:"rgb".into(),settings:material_lane_settings(0,"rgb",profile,BUILD).unwrap()}];
        let batch=c.compile_material_lanes(&p,&direct,128<<20,limits().artifact,||false).unwrap();
        let bound=c.compile_bound_execution_profile(pack_owners(&[&program],&[0]).unwrap(),&[&fields],profile,128<<20,limits().artifact,||false).unwrap();
        assert_eq!(bound.artifacts()[0].descriptor(),batch.outputs[0].artifact.descriptor());assert_eq!(bound.artifacts()[0].payload(),batch.outputs[0].artifact.payload());
        let both=pack_owners(&[&program,&alpha],&[0,1,1]).unwrap();assert_eq!(both.sources().len(),2);
        let both=c.compile_bound_execution_profile(both,&[&fields],profile,128<<20,limits().artifact,||false).unwrap();
        assert_eq!(both.artifacts()[0].descriptor(),bound.artifacts()[0].descriptor());assert_ne!(both.artifacts()[0].descriptor().compile_key,both.artifacts()[1].descriptor().compile_key);
        let a=&both.artifacts()[1];assert_eq!(a.request().semantic,Semantic::ScalarData);assert_eq!(a.request().alpha,AlphaPolicy::None);assert_eq!(a.request().scalar_channel,0);
        if profile==QualityProfile::High{assert!(bound.artifacts()[0].payload().chunks_exact(4).all(|p|p[3]==255));assert_eq!(a.request().format,TextureFormat::R8Unorm);for (b,pixel) in a.payload()[..pixels.len()].iter().zip(pixels){assert!((*b as f32-(pixel[3]*255.).round()).abs()<=1.);}}else{assert_eq!(a.request().format,TextureFormat::Bc4Unorm);}
    }
    d.nodes.insert("raw".into(),Expr::ProjectedField{source:"rgba".into(),output:"result".into(),projection:FieldProjection::Red});assert!(plan(&d,&BTreeMap::new(),&sources,||false).is_err());
}

#[test]
fn universal_property_resource_bank_beyond_v8_slots(){
    use rw_texture_compiler::SemanticSurfaceInput;
    use rw_kernel_gpu::property_index_table as ix;
    let t=Temp::new();let c=service(&t,limits());
    let p=field_plan(brick(),&["baseColor","roughness","mask"],32,16,42);
    let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let sources=BTreeMap::from([("brick".into(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f})]);
    let mapping=MetricSampling{repeat_mm:[600.,300.],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
    let mut d=definition(mapping);
    d.nodes.insert("raw_direct".into(),Expr::Field{source:"brick".into(),output:"roughness".into()});
    d.nodes.insert("direct".into(),Expr::Sample{field:"raw_direct".into(),mapping});d.roots.insert("direct".into(),"direct".into());
    d.nodes.insert("literal".into(),Expr::Literal(Constant::Float(0.25)));d.roots.insert("literal".into(),"literal".into());
    let ir=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    assert_eq!(root_route(&ir,"rough").unwrap(),RootRoute::FixedLattice);
    assert_eq!(root_route(&ir,"color").unwrap(),RootRoute::FixedLattice);
    assert_eq!(root_route(&ir,"direct").unwrap(),RootRoute::Dynamic);
    let a=rw_material_system::material_definition::empty_surface();let mut b=a.clone();b["groupModes"]["Fuzz"]=serde_json::json!("OFF");
    let bindings=BTreeMap::from([("base_weight".into(),"rough".into()),("base_diffuse_roughness".into(),"rough".into()),("fuzz_color".into(),"color".into()),("coat_roughness".into(),"direct".into()),("geometry_opacity".into(),"direct".into()),("thin_film_weight".into(),"literal".into())]);
    let inputs=BTreeMap::from([("a",SemanticSurfaceInput{profile:&a,plan:&ir,bindings:&bindings}),("b",SemanticSurfaceInput{profile:&b,plan:&ir,bindings:&bindings})]);
    let owners=[Some("a"),None,Some("b"),Some("a")];
    for quality in [QualityProfile::High,QualityProfile::Balanced]{
        let bank=c.prepare_property_resources(&owners,&inputs,&sources,quality,128<<20,packet_budget(),||false).unwrap();
        let table=bank.table();assert_eq!(table.owner_count(),4);assert_eq!(table.unique_count(),2);assert!(table.binding(1,0).is_none());
        assert_eq!(table.binding(0,0),table.binding(3,0));
        let ix::Source::Fixed(base)=table.binding(0,0).unwrap().source else{panic!("base weight F")};
        let ix::Source::Fixed(diffuse)=table.binding(0,3).unwrap().source else{panic!("diffuse roughness F")};
        // Same underlying lattice, distinct named-property artifact identity.
        assert_ne!(base.image_index,diffuse.image_index);assert_eq!(bank.images()[base.image_index as usize].payload(),bank.images()[diffuse.image_index as usize].payload());
        assert!(matches!(table.binding(0,28).unwrap().source,ix::Source::Fixed(_)));
        assert!(matches!(table.binding(2,28).unwrap().source,ix::Source::Uniform(_)));
        let ix::Source::Dynamic(program)=table.binding(0,23).unwrap().source else{panic!("coat roughness D")};
        assert_eq!(table.binding(0,35).unwrap().source,ix::Source::Dynamic(program));
        assert_eq!(bank.programs().unwrap().spans().len(),1);assert_eq!(bank.program_source_images().len(),1);
        assert!((bank.program_source_images()[0] as usize)<bank.images().len());
        assert_eq!(table.binding(0,32).unwrap().source,ix::Source::Uniform([0.25,0.,0.,0.]));
        assert_eq!(table.binding(0,37).unwrap().source,ix::Source::Context(0));
        use rw_kernel_gpu::material_execution as exec;
        let vm=bank.programs().unwrap();
        let mut records=vm.instructions().iter().map(|v|exec::Instruction{meta:*v.meta(),bits:*v.bits()}).collect::<Vec<_>>();
        let spans=vm.spans().iter().map(|v|exec::Span{first:v.first,count:v.count}).collect::<Vec<_>>();
        table.validate_resource_bank(bank.images(),&records,&spans,bank.program_source_images()).unwrap();
        let ix::Source::Fixed(fuzz)=table.binding(0,28).unwrap().source else{panic!("fuzz F")};
        let mut remap=(0..bank.images().len() as u32).collect::<Vec<_>>();remap[base.image_index as usize]=fuzz.image_index;
        let wrong=table.remap_images(&remap,bank.images().len(),spans.len()).unwrap();
        assert_eq!(wrong.validate_resource_bank(bank.images(),&records,&spans,bank.program_source_images()),Err("RW_TX_PROPERTY_ARTIFACT_ROLE"));
        assert!(table.validate_resource_bank(bank.images(),&records,&spans,&[fuzz.image_index]).is_err());
        records.last_mut().unwrap().meta[1]=3;
        assert!(table.validate_resource_bank(bank.images(),&records,&spans,bank.program_source_images()).is_err());
        // Current target must not claim unsupported physical execution.
        assert_eq!(table.legacy_sources(0),Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED"));assert_eq!(table.legacy_sources(1).unwrap(),None);
        let maps=vec![MaterialInstance{slots:[MaterialMap::NONE;6]};owners.len()];
        assert!(table.validate_projection(&maps,bank.images().len(),None).is_err());
        let fixed=c.compile_fixed_property(&ir,"rough","specular_roughness",&sources,quality,128<<20,1<<20,||false).unwrap();
        let old=c.compile_fixed_slot(&ir,"rough",Slot::Roughness,&sources,quality,128<<20,1<<20,||false).unwrap();
        let (CompiledFixedSlot::Sampled{artifact:f,..},CompiledFixedSlot::Sampled{artifact:o,..})=(fixed,old) else{panic!("fixed parity")};
        assert_eq!(f.artifact.descriptor(),o.artifact.descriptor());assert_eq!(f.artifact.payload(),o.artifact.payload());
    }
    let bad=BTreeMap::from([("specular_ior".into(),"direct".into())]);
    let invalid=BTreeMap::from([("bad",SemanticSurfaceInput{profile:&a,plan:&ir,bindings:&bad})]);
    assert!(c.prepare_property_resources(&[Some("bad")],&invalid,&sources,QualityProfile::High,128<<20,packet_budget(),||false).is_err());
    let missing=BTreeMap::from([("fuzz_color".into(),"missing".into())]);
    let masked=BTreeMap::from([("b",SemanticSurfaceInput{profile:&b,plan:&ir,bindings:&missing})]);
    let bank=c.prepare_property_resources(&[Some("b")],&masked,&sources,QualityProfile::High,128<<20,packet_budget(),||false).unwrap();assert!(bank.images().is_empty());assert!(bank.programs().is_none());
    assert!(matches!(c.prepare_property_resources(&owners,&inputs,&sources,QualityProfile::High,128<<20,packet_budget(),||true),Err(CompilerError::Cancelled)));
    let mut tiny=packet_budget();tiny.max_total_tight=1;tiny.max_total_copy=1;
    assert!(c.prepare_property_resources(&owners,&inputs,&sources,QualityProfile::High,128<<20,tiny,||false).is_err());
}

// Complete matrix of currently representable normalized canonical properties.
// This is target-neutral bank preparation, NOT a renderer lobe qualification.
#[test]
fn s154_normalized_property_preparation_matrix(){
    use rw_texture_compiler::SemanticSurfaceInput;
    use rw_kernel_gpu::property_index_table as ix;
    use rw_material_system::surface_profile::{PROPERTIES,Kind};
    let t=Temp::new();let c=service(&t,limits());
    let p=field_plan(brick(),&["baseColor","roughness","mask"],32,16,42);
    let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let sources=BTreeMap::from([("brick".into(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f})]);
    let mapping=MetricSampling{repeat_mm:[600.,300.],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
    let mut d=definition(mapping);
    for (name,output) in [("scalar","roughness"),("rgb","baseColor")]{let raw=format!("direct_{name}");let root=format!("sample_{name}");d.nodes.insert(raw.clone(),Expr::Field{source:"brick".into(),output:output.into()});d.nodes.insert(root.clone(),Expr::Sample{field:raw,mapping});d.roots.insert(root.clone(),root);}
    for (name,value) in [("uniform_scalar",Constant::Float(0.25)),("uniform_rgb",Constant::Color([0.25,0.5,0.75]))]{d.nodes.insert(name.into(),Expr::Literal(value));d.roots.insert(name.into(),name.into());}
    let ir=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    let profile=rw_material_system::material_definition::empty_surface();
    // Fixed staging roles also include physical IOR (8/25), which MUST NOT
    // be admitted by the normalized carrier. Keep their tests separate.
    let staging=PROPERTIES.iter().enumerate().filter(|(i,_)|ix::fixed_artifact_semantic(*i).is_some()).map(|(i,_)|i).collect::<Vec<_>>();
    assert_eq!(staging,vec![0,1,2,3,4,5,6,7,8,9,16,21,22,23,24,25,26,27,28,29,31,32,35]);
    let ids=PROPERTIES.iter().enumerate().filter(|(i,_)|ix::fixed_artifact_semantic(*i).is_some()&&!matches!(*i,8|25)).collect::<Vec<_>>();assert_eq!(ids.len(),21);
    for key in ["specular_ior","coat_ior"]{for root in ["uniform_scalar","rough","sample_scalar"]{
        let bindings=BTreeMap::from([(key.to_owned(),root.to_owned())]);
        assert!(rw_material_system::property_pipeline::prepare_surface(&profile,&ir,&bindings).is_err(),"normalized IOR {key}/{root}");
    }}
    let bindings=|rate|ids.iter().map(|(_,p)|{let color=matches!(p.kind,Kind::ReflectanceRgb|Kind::HdrRgb);(p.id.to_owned(),match (rate,color){("U",false)=>"uniform_scalar",("U",true)=>"uniform_rgb",("F",false)=>"rough",("F",true)=>"color",("D",false)=>"sample_scalar",("D",true)=>"sample_rgb",_=>unreachable!()}.to_owned())}).collect::<BTreeMap<_,_>>();
    let (u,f,d)=(bindings("U"),bindings("F"),bindings("D"));
    let inputs=BTreeMap::from([("u",SemanticSurfaceInput{profile:&profile,plan:&ir,bindings:&u}),("f",SemanticSurfaceInput{profile:&profile,plan:&ir,bindings:&f}),("d",SemanticSurfaceInput{profile:&profile,plan:&ir,bindings:&d})]);
    for quality in [QualityProfile::High,QualityProfile::Balanced]{
        let bank=c.prepare_property_resources(&[Some("u"),Some("f"),Some("d"),None,Some("d")],&inputs,&sources,quality,128<<20,packet_budget(),||false).unwrap();let table=bank.table();
        assert_eq!(table.unique_count(),3);assert!(table.binding(3,0).is_none());
        for (i,p) in &ids{let color=matches!(p.kind,Kind::ReflectanceRgb|Kind::HdrRgb);assert_eq!(table.binding(0,*i).unwrap().source,ix::Source::Uniform(if color{[0.25,0.5,0.75,0.]}else{[0.25,0.,0.,0.]}),"{} U",p.id);assert!(matches!(table.binding(1,*i).unwrap().source,ix::Source::Fixed(_)),"{} F",p.id);assert!(matches!(table.binding(2,*i).unwrap().source,ix::Source::Dynamic(_)),"{} D",p.id);assert_eq!(table.binding(2,*i),table.binding(4,*i));}
        assert!(table.legacy_sources(0).is_ok());assert_eq!(table.legacy_sources(1),Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED"));assert_eq!(table.legacy_sources(2),Err("RW_TX_PROPERTY_TARGET_UNSUPPORTED"));
        assert_eq!(bank.programs().unwrap().spans().len(),2);
    }
}

#[test]
fn ordinary_compiler_named_roots_preserve_aux_and_reject_unimplemented_target(){
    use rw_material_system::material_graph::{Document,Endpoint,Node,Operator,named_property_root};
    use rw_kernel_gpu::property_index_table as ix;
    let t=Temp::new();let c=service(&t,limits());let owners=[Some("user:result"),None,Some("user:result")];
    let profile=rw_material_system::material_definition::empty_surface();let surfaces=BTreeMap::from([("user:result".to_owned(),profile.clone())]);
    let mut doc=Document::parse(include_str!("../../../rw_material_system/tests/support/material_graph_uniform.json")).unwrap();
    let d=doc.definitions.iter_mut().find(|d|d.id=="result").unwrap();d.nodes.push(Node{id:"physicalColor".into(),operation:Operator::Color{value:[0.125,0.25,0.5]}});
    let named=BTreeMap::from([("base_weight".to_owned(),Endpoint::new("factor","value")),("emission_color".to_owned(),Endpoint::new("physicalColor","value"))]);
    let plan=doc.plan_instance_with_roots("user:result",&named,&BTreeMap::new(),||false).unwrap();let old=doc.plan_instance("user:result",&BTreeMap::new(),||false).unwrap();
    for slot in Slot::ALL{assert_eq!(plan.nodes()[plan.roots()[slot.id()]].identity(),old.nodes()[old.roots()[slot.id()]].identity());}
    assert_ne!(plan.roots()[&named_property_root("emission_color")],plan.roots()["emission_color"]);
    let batch=c.compile_authored_surfaces_with_roots(&doc,&owners,&BTreeMap::new(),&surfaces,&BTreeMap::from([("user:result".to_owned(),named)]),QualityProfile::High,1<<20,packet_budget(),||false).unwrap();
    let table=batch.property_table();assert_eq!(table.unique_count(),1);assert!(table.binding(1,0).is_none());assert_eq!(table.binding(0,31).unwrap().source,ix::Source::Uniform([0.125,0.25,0.5,0.]));assert_eq!(table.binding(0,31),table.binding(2,31));assert_ne!(table.binding(0,31),table.binding(0,ix::LEGACY_EMISSION_COLOR));
    let doc=Document::parse(include_str!("../../../rw_material_system/tests/support/material_graph_sampled.json")).unwrap();
    let mut fields=Vec::new();for (seed,output) in [(42,"baseColor"),(43,"baseColor"),(44,"mask")]{let p=field_plan(brick(),&[output],32,16,seed);fields.push(rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap());}
    let sources:BTreeMap<_,_>=["a","b","c"].into_iter().zip(fields.iter()).map(|(s,f)|(format!("gi_{}",s.repeat(32)),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:f})).collect();
    let weight=BTreeMap::from([("base_weight".to_owned(),Endpoint::new("split","roughness"))]);
    let weighted=c.compile_authored_surfaces_with_roots(&doc,&owners,&sources,&surfaces,&BTreeMap::from([("user:result".to_owned(),weight)]),QualityProfile::High,128<<20,packet_budget(),||false).unwrap();
    assert!(matches!(weighted.property_table().binding(0,0).unwrap().source,ix::Source::Dynamic(_)));
    assert_eq!(weighted.property_table().binding(0,0),weighted.property_table().binding(2,0));
    let mut coated_profile=profile.clone();coated_profile["properties"]["coat_weight"]=serde_json::json!(0.5);coated_profile["properties"]["coat_ior"]=serde_json::json!(1.8);
    let coated_surfaces=BTreeMap::from([("user:result".to_owned(),coated_profile)]);
    let coat=BTreeMap::from([("base_weight".to_owned(),Endpoint::new("split","roughness")),("coat_roughness".to_owned(),Endpoint::new("split","roughness"))]);
    let coated=c.compile_authored_surfaces_with_roots(&doc,&owners,&sources,&coated_surfaces,&BTreeMap::from([("user:result".to_owned(),coat)]),QualityProfile::High,128<<20,packet_budget(),||false).unwrap();
    assert!(matches!(coated.property_table().binding(0,23).unwrap().source,ix::Source::Dynamic(_)));
    assert_eq!(coated.property_table().binding(0,23),coated.property_table().binding(2,23));
    assert_eq!(coated.property_table().binding(0,25).unwrap().source,ix::Source::Uniform([1.8,0.,0.,0.]));
    let mut spec_profile=profile.clone();spec_profile["properties"]["specular_weight"]=serde_json::json!(0.6);spec_profile["properties"]["specular_ior"]=serde_json::json!(1.8);
    let spec_surfaces=BTreeMap::from([("user:result".to_owned(),spec_profile)]);
    let named=BTreeMap::from([("base_diffuse_roughness".to_owned(),Endpoint::new("split","roughness")),("specular_color".to_owned(),Endpoint::new("split","baseColor"))]);
    let spec=c.compile_authored_surfaces_with_roots(&doc,&owners,&sources,&spec_surfaces,&BTreeMap::from([("user:result".to_owned(),named)]),QualityProfile::High,128<<20,packet_budget(),||false).unwrap();
    for id in [3usize,5]{assert!(matches!(spec.property_table().binding(0,id).unwrap().source,ix::Source::Fixed(_)|ix::Source::Dynamic(_)));assert_eq!(spec.property_table().binding(0,id),spec.property_table().binding(2,id));}
    assert_eq!(spec.property_table().binding(0,4).unwrap().source,ix::Source::Uniform([0.6,0.,0.,0.]));
    assert_eq!(spec.property_table().binding(0,8).unwrap().source,ix::Source::Uniform([1.8,0.,0.,0.]));
    let named=BTreeMap::from([("geometry_opacity".to_owned(),Endpoint::new("split","roughness"))]);
    let plan=doc.plan_instance_with_roots("user:result",&named,&sources,||false).unwrap();assert_eq!(root_route(&plan,&named_property_root("geometry_opacity")).unwrap(),RootRoute::Dynamic);
    let attempts=c.stats().attempts;let calls=c.stats().calls;
    let result=c.compile_authored_surfaces_with_roots(&doc,&owners,&sources,&surfaces,&BTreeMap::from([("user:result".to_owned(),named)]),QualityProfile::High,128<<20,packet_budget(),||false);
    assert!(matches!(result,Err(CompilerError::Invalid("RW_TX_PROPERTY_TARGET_UNSUPPORTED"))));assert_eq!(c.stats().attempts,attempts);assert_eq!(c.stats().calls,calls);
}

#[test]
fn s161_common_lattice_normal_high_balanced_verified_fixed_map(){
    let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["normal","mask"],32,16,42);
    let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let sources=BTreeMap::from([("brick".into(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f})]);
    let mut d=Definition::default();
    for (id,output) in [("n","normal"),("m","mask")]{d.nodes.insert(id.into(),Expr::Field{source:"brick".into(),output:output.into()});}
    d.nodes.insert("blend".into(),Expr::NormalFieldBlend{base:"n".into(),top:"n".into(),mask:"m".into()});
    let mapping=MetricSampling{repeat_mm:[600.,300.],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
    d.nodes.insert("normal".into(),Expr::Sample{field:"blend".into(),mapping});d.roots.insert("normal".into(),"normal".into());
    let ir=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    for (profile,format,channel) in [(QualityProfile::High,TextureFormat::Rgba8Unorm,0),(QualityProfile::Balanced,TextureFormat::Bc5Unorm,1)]{
        let result=c.compile_fixed_slot(&ir,"normal",Slot::Normal,&sources,profile,64<<20,1<<20,||false).unwrap();
        let map=result.material_map(0).unwrap();assert_eq!(map.channel,channel);assert_eq!(map.repeat_mm,600.);assert_eq!(map.repeat_v_mm,300.);
        let CompiledFixedSlot::Sampled{artifact,..}=result else{panic!("normal artifact")};
        assert_eq!(artifact.artifact.request().format,format);assert_artifact(&artifact.artifact);
        let mut row=MaterialInstance{slots:[MaterialMap::NONE;6]};row.slots[4]=map;
        let images=[artifact.artifact];let rows=[row;100];let packet=TypedMaterialPacket::new_verified_scene(&images,&rows,packet_budget()).unwrap();
        packet.with_request(|r|{assert_eq!(r.image_count,1);assert_eq!(r.instance_count,100);});
    }
}

#[test]
fn s165_physical_fixed_properties_from_exact_generator_and_cache(){
    let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["roughness","baseColor"],32,16,42);
    let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let sources=BTreeMap::from([("brick".into(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f})]);
    let mapping=MetricSampling{repeat_mm:[600.0,300.0],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
    let mut d=Definition::default();for (id,output) in [("s","roughness"),("c","baseColor")]{d.nodes.insert(id.into(),Expr::Field{source:"brick".into(),output:output.into()});d.nodes.insert(format!("{id}_sample"),Expr::Sample{field:id.into(),mapping});d.roots.insert(id.into(),format!("{id}_sample"));}
    d.roots.insert("raw".into(),"s".into());
    let alternate_mapping=MetricSampling{repeat_mm:[900.0,450.0],..mapping};
    d.nodes.insert("s_alt_sample".into(),Expr::Sample{field:"s".into(),mapping:alternate_mapping});d.roots.insert("alt".into(),"s_alt_sample".into());
    d.nodes.insert("squared".into(),Expr::ValueMultiply{color:false,a:"s".into(),b:"s".into()});
    d.nodes.insert("squared_sample".into(),Expr::Sample{field:"squared".into(),mapping});d.roots.insert("composed".into(),"squared_sample".into());
    d.nodes.insert("postfilter".into(),Expr::ValueMultiply{color:false,a:"s_sample".into(),b:"s_sample".into()});d.roots.insert("postfilter".into(),"postfilter".into());
    let ir=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();let mut keys=std::collections::BTreeSet::new();
    for property in PhysicalField::ALL{
        let (root,start,end)=if property.is_rgb(){("c",[2.0,4.0,8.0],[4.0,8.0,16.0])}else{("s",[1.25,0.0,0.0],[3.75,0.0,0.0])};
        let range=PhysicalRange::new(property,start,end).unwrap();
        let out=c.compile_physical_fixed_property(&ir,root,range,&sources,64<<20,1<<20,||false).unwrap();
        let a=&out.artifact().artifact;assert_artifact(a);assert!(keys.insert(a.descriptor().compile_key));
        assert_eq!(a.request().mip,MipRecipe::Physical(property));assert_eq!(out.mapping(),mapping);assert_eq!(out.receipt()["targetAdmission"],"UNQUALIFIED");
        let first=out.texel(0,0,0).unwrap();assert!(f64::from(first[0])>=start[0]&&f64::from(first[0])<=end[0]);assert!(property.valid_pixel(first));assert!(out.texel(0,32,0).is_none());
        let tail=out.texel(a.descriptor().mips.len()-1,0,0).unwrap();assert!(property.valid_pixel(tail));
        for channel in 0..(if property.is_rgb(){3}else{1}){let mean=(0..16).flat_map(|y|(0..32).map(move|x|(x,y))).map(|(x,y)|f64::from(out.texel(0,x,y).unwrap()[channel])).sum::<f64>()/512.0;assert!((f64::from(tail[channel])-mean).abs()<2e-6);}
        let warm=c.compile_physical_fixed_property(&ir,root,range,&sources,64<<20,1<<20,||false).unwrap();assert_eq!(warm.artifact().status,CacheStatus::Hit);assert_eq!(warm.artifact().artifact.payload(),a.payload());
        let images=[(*a).clone()];let rows=[MaterialInstance{slots:[MaterialMap::NONE;6]}];assert!(TypedMaterialPacket::new_verified_scene(&images,&rows,packet_budget()).is_err());
    }
    let r=PhysicalRange::new(PhysicalField::CoatIor,[1.0,0.0,0.0],[2.0,0.0,0.0]).unwrap();
    let direct=c.compile_physical_fixed_property(&ir,"s",r,&sources,64<<20,1<<20,||false).unwrap();
    let alt=c.compile_physical_fixed_property(&ir,"alt",r,&sources,64<<20,1<<20,||false).unwrap();
    assert_eq!(alt.mapping(),alternate_mapping);assert_eq!(alt.artifact().status,CacheStatus::Hit);
    assert_eq!(alt.artifact().artifact.descriptor().compile_key,direct.artifact().artifact.descriptor().compile_key);
    let composed=c.compile_physical_fixed_property(&ir,"composed",r,&sources,64<<20,1<<20,||false).unwrap();
    assert_ne!(composed.artifact().artifact.descriptor().compile_key,direct.artifact().artifact.descriptor().compile_key);
    for y in 0..16{for x in 0..32{let v=direct.texel(0,x,y).unwrap()[0]-1.0;assert!((composed.texel(0,x,y).unwrap()[0]-(1.0+v*v)).abs()<2e-6);}}
    assert!(c.compile_physical_fixed_property(&ir,"postfilter",r,&sources,64<<20,1<<20,||false).is_err());
    assert!(c.compile_physical_fixed_property(&ir,"raw",r,&sources,64<<20,1<<20,||false).is_err());
    assert!(c.compile_physical_fixed_property(&ir,"c",r,&sources,64<<20,1<<20,||false).is_err());
    assert!(c.compile_physical_fixed_property(&ir,"s",r,&sources,1,1<<20,||false).is_err());
    assert!(matches!(c.compile_physical_fixed_property(&ir,"s",r,&sources,64<<20,1<<20,||true),Err(CompilerError::Cancelled)));
}

#[test]
fn s166_physical_reference_exact_fixed_mips_and_postsample(){
    let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["roughness","baseColor"],32,16,42);
    let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let sources=BTreeMap::from([("brick".into(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f})]);
    let mapping=MetricSampling{repeat_mm:[600.,300.],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
    let mut d=Definition::default();for (id,output) in [("s","roughness"),("c","baseColor")]{d.nodes.insert(id.into(),Expr::Field{source:"brick".into(),output:output.into()});d.nodes.insert(format!("{id}_sample"),Expr::Sample{field:id.into(),mapping});d.roots.insert(id.into(),format!("{id}_sample"));}
    d.nodes.insert("square".into(),Expr::ValueMultiply{color:false,a:"s_sample".into(),b:"s_sample".into()});d.roots.insert("dynamic".into(),"square".into());
    d.nodes.insert("u".into(),Expr::Literal(Constant::Float(0.25)));d.roots.insert("u".into(),"u".into());
    let ir=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
    let mut q=PhysicalReferenceRequest{semantic:"emission_luminance".into(),start:[500.,0.,0.],end:[1500.,0.,0.],mode:PhysicalReferenceMode::Fixed,mip:0};
    let range=q.range().unwrap();let a=c.compile_physical_fixed_property(&ir,"s",range,&sources,64<<20,16<<20,||false).unwrap();
    for (x,y) in [(0,0),(31,15),(13,7)]{let mm=[(x as f64+0.5)*600./32.,(y as f64+0.5)*300./16.];let sampled=a.sample_metric(0,mm).unwrap();assert_eq!(sampled,a.texel(0,x,y).unwrap());}
    let fixed=c.physical_reference(&ir,"s",&q,[32,16],[600.,300.],&sources,64<<20,16<<20,||false).unwrap();
    assert_eq!(fixed.receipt()["artifact"]["compileKey"],a.receipt()["compileKey"]);assert_eq!(fixed.pixels()[0],a.texel(0,0,0).unwrap());
    q.mip=a.artifact().artifact.descriptor().mips.len()-1;let mip=c.physical_reference(&ir,"s",&q,[8,4],[600.,300.],&sources,64<<20,16<<20,||false).unwrap();
    assert!(mip.pixels().iter().all(|p|*p==a.texel(q.mip,0,0).unwrap()));assert!(mip.receipt()["stats"][0]["min"].as_f64().unwrap()>=500.);
    let wire=mip.into_wire(||false).unwrap();assert_eq!(&wire[..4],b"RWP1");let n=u32::from_le_bytes(wire[4..8].try_into().unwrap()) as usize;assert_eq!(wire.len(),8+n+8*4*4);
    // One authorized snapshot, two complete frames and no partial result.
    q.mode=PhysicalReferenceMode::Compare;
    let pair=c.physical_reference_compare_wire(&ir,"s",&q,[8,4],[600.,300.],&sources,128<<20,32<<20,||false).unwrap();
    assert_eq!(&pair[..4],b"RWP2");let l=u32::from_le_bytes(pair[4..8].try_into().unwrap()) as usize;let r=u32::from_le_bytes(pair[8..12].try_into().unwrap()) as usize;
    assert_eq!(pair.len(),12+l+r);assert_eq!(&pair[12..16],b"RWP1");assert_eq!(&pair[12+l..16+l],b"RWP1");
    let receipt=|frame:&[u8]|->serde_json::Value{let n=u32::from_le_bytes(frame[4..8].try_into().unwrap()) as usize;serde_json::from_slice(&frame[8..8+n]).unwrap()};
    let fixed_receipt=receipt(&pair[12..12+l]);let post_receipt=receipt(&pair[12+l..]);
    assert_eq!(fixed_receipt["source"],post_receipt["source"]);assert_eq!(fixed_receipt["mip"],q.mip);assert_eq!(post_receipt["mip"],0);assert_eq!(fixed_receipt["mode"],"fixed");assert_eq!(post_receipt["mode"],"postSample");
    let mut leg=q.clone();leg.mode=PhysicalReferenceMode::Fixed;
    let fixed_only=c.physical_reference(&ir,"s",&leg,[8,4],[600.,300.],&sources,128<<20,32<<20,||false).unwrap().into_wire(||false).unwrap();
    leg.mode=PhysicalReferenceMode::PostSample;leg.mip=0;
    let post_only=c.physical_reference(&ir,"s",&leg,[8,4],[600.,300.],&sources,128<<20,32<<20,||false).unwrap().into_wire(||false).unwrap();
    assert_eq!(&pair[12..12+l],fixed_only.as_slice());assert_eq!(&pair[12+l..],post_only.as_slice());
    assert!(matches!(c.physical_reference_compare_wire(&ir,"s",&q,[8,4],[600.,300.],&sources,128<<20,32<<20,||true),Err(CompilerError::Cancelled)));
    assert!(c.physical_reference_compare_wire(&ir,"s",&q,[8,4],[600.,300.],&sources,128<<20,1,||false).is_err());
    assert!(c.physical_reference_compare_wire(&ir,"dynamic",&q,[8,4],[600.,300.],&sources,128<<20,32<<20,||false).is_err());
    q.mode=PhysicalReferenceMode::PostSample;q.mip=0;
    let after=c.physical_reference(&ir,"dynamic",&q,[16,8],[600.,300.],&sources,64<<20,16<<20,||false).unwrap();
    let reference=evaluate_metric_preview(&ir,"dynamic",[16,8],[600.,300.],&sources,||false).unwrap();
    for (p,v) in after.pixels().iter().zip(reference){let Constant::Float(v)=v else{panic!("scalar")};assert_eq!(*p,range.map_pixel([v,0.,0.,1.]).unwrap());}
    assert!(after.receipt()["artifact"].is_null());let u=c.physical_reference(&ir,"u",&q,[4,4],[600.,300.],&sources,64<<20,16<<20,||false).unwrap();assert!(u.pixels().iter().all(|p|p[0]==750.));
    q.mode=PhysicalReferenceMode::Fixed;assert!(c.physical_reference(&ir,"dynamic",&q,[8,8],[600.,300.],&sources,64<<20,16<<20,||false).is_err());
    assert!(c.physical_reference(&ir,"u",&q,[8,8],[600.,300.],&sources,64<<20,16<<20,||false).is_err());
    assert!(c.physical_reference(&ir,"c",&q,[8,8],[600.,300.],&sources,64<<20,16<<20,||false).is_err());
    assert!(matches!(c.physical_reference(&ir,"s",&q,[8,8],[600.,300.],&sources,64<<20,16<<20,||true),Err(CompilerError::Cancelled)));
    q.semantic="emission_color".into();q.start=[2.,4.,8.];q.end=[4.,8.,16.];
    let color=c.physical_reference(&ir,"c",&q,[16,8],[600.,300.],&sources,64<<20,16<<20,||false).unwrap();assert_eq!(color.receipt()["channels"],3);assert!(color.pixels().iter().all(|p|p[0]>=2.&&p[1]>=4.&&p[2]>=8.&&p[3]==1.));
}

#[test]
fn s166_physical_reference_request_and_address_footprint(){
    use rw_material_system::texture::{bilinear_footprint,AddressMode};
    let q:PhysicalReferenceRequest=serde_json::from_value(serde_json::json!({"semantic":"coat_ior","start":[1,0,0],"end":[2,0,0],"mode":"postSample","mip":0})).unwrap();
    assert!(q.validate_kind("V.scalar").is_ok());assert!(q.validate_kind("V.color3").is_err());
    let mut bad=q.clone();bad.start=[0.,0.,0.];assert!(bad.range().is_err());bad.start=q.start;bad.mip=1;assert!(bad.range().is_err());
    for mode in [AddressMode::Repeat,AddressMode::Clamp,AddressMode::Mirror]{let p=bilinear_footprint(2,2,[-0.125,1.125],mode,mode).unwrap();assert!(p.iter().all(|(x,y,w)|*x<2&&*y<2&&*w>=0.));assert!((p.iter().map(|p|p.2).sum::<f64>()-1.).abs()<1e-12);}
    let p=bilinear_footprint(2,2,[0.25,0.25],AddressMode::Repeat,AddressMode::Repeat).unwrap();assert_eq!(p[0],(0,0,1.));
    assert!(bilinear_footprint(0,2,[0.,0.],AddressMode::Repeat,AddressMode::Repeat).is_err());
}


#[test]
fn s170_physical_coat_ior_authored_owner_packet(){
 use rw_material_system::{material_graph::{Document,Endpoint,Node,Operator,FieldKind,Edge,named_property_root},smart_bundle::{Entry,Rate},property_pipeline::{self,PreparedSource}};
 use rw_kernel_gpu::property_index_table as ix;
 let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["roughness"],32,16,42);
 let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();let id=format!("gi_{}","a".repeat(32));
 let sources=BTreeMap::from([(id.clone(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f})]);
 let mut doc=Document::parse(include_str!("../../../rw_material_system/tests/support/material_graph_uniform.json")).unwrap();
 let d=doc.definitions.iter_mut().find(|d|d.id=="result").unwrap();
 d.nodes.extend([Node{id:"physicalField".into(),operation:Operator::Generator{instance_id:Some(id),output_id:Some("roughness".into()),field_type:FieldKind::Scalar}},Node{id:"physicalMapping".into(),operation:Operator::Metric{repeat_mm:[200.,100.],rotation_deg:15.,offset_u:0.1,offset_v:0.,address:GeneratorAddressMode::Wrap}},Node{id:"physicalSample".into(),operation:Operator::Sample{field_type:FieldKind::Scalar}}]);
 d.edges.extend([Edge{from:Endpoint::new("physicalField","output"),to:Endpoint::new("physicalSample","field")},Edge{from:Endpoint::new("physicalMapping","mapping"),to:Endpoint::new("physicalSample","mapping")}]);
 let mut profile=rw_material_system::material_definition::empty_surface();profile["properties"]["coat_weight"]=serde_json::json!(0.0);
 let owners=[Some("user:result"),Some("user:result")];let key="coat_ior".to_owned();let root=named_property_root(&key);
 let named=BTreeMap::from([(key.clone(),Endpoint::new("physicalSample","value"))]);let plan=doc.plan_instance_with_roots("user:result",&named,&sources,||false).unwrap();
 let range=PhysicalRange::new(PhysicalField::CoatIor,[1.25,0.,0.],[2.5,0.,0.]).unwrap();let entry=Entry::map_physical_range(range,&plan,&root).unwrap();assert_eq!(entry.rate(),Rate::F);assert!(entry.ir_root().is_none());assert_eq!(entry.physical_root().unwrap().2,range);
 let bindings=BTreeMap::from([(key.clone(),root.clone())]);let ranges=BTreeMap::from([(key.clone(),range)]);
 let prepared=property_pipeline::prepare_surface_with_physical_ranges(&profile,&plan,&bindings,&ranges).unwrap();assert!(matches!(&prepared.get(&key).unwrap().source,PreparedSource::PhysicalFixed{range:r,..} if *r==range));
 let surfaces=BTreeMap::from([("user:result".to_owned(),profile)]);let names=BTreeMap::from([("user:result".to_owned(),named)]);let rs=BTreeMap::from([("user:result".to_owned(),ranges)]);
 // The fixture's original compatibility values must still match its profile.
 // Compile both quality profiles with the same exact physical FP32 carrier.
 let mut surfaces=surfaces;let p=surfaces.get_mut("user:result").unwrap();for key in ["base_color","base_metalness","specular_roughness","coat_weight"]{let n=&plan.nodes()[plan.roots()[key]];p["properties"][key]=match n.value(){PlanValue::Constant(Constant::Float(v))=>serde_json::json!(v),PlanValue::Constant(Constant::Color(v))=>serde_json::json!(v),_=>panic!("fixture expected Uniform")};}
 for quality in [QualityProfile::High,QualityProfile::Balanced]{let batch=c.compile_authored_surfaces_with_physical_roots(&doc,&owners,&sources,&surfaces,&names,&rs,quality,128<<20,packet_budget(),||false).unwrap();let table=batch.property_table();assert_eq!(table.unique_count(),1);assert_eq!(table.binding(0,ix::COAT_IOR),table.binding(1,ix::COAT_IOR));assert!(matches!(table.binding(0,ix::COAT_IOR).unwrap().source,ix::Source::Fixed(_)));let packet=batch.packet().unwrap().packet().unwrap();packet.with_request(|r|assert_eq!(r.image_count,1));
  // S195: native semantic and ordinary graph entry points must agree on every canonical owner binding.
  let bank_inputs=BTreeMap::from([("user:result",SemanticSurfaceInput{profile:&surfaces["user:result"],plan:&plan,bindings:&bindings})]);
  let bank=c.prepare_property_resources_with_physical_ranges(&owners,&bank_inputs,&sources,&rs,quality,128<<20,packet_budget(),||false).unwrap();
  assert_eq!(bank.images().len(),1);for i in 0..ix::SURFACE_COUNT{assert_eq!(table.binding(0,i),bank.table().binding(0,i));}
 }
 // S172: both additional authored physical fields share the exact same compiler.
 for (field,lo,hi) in [(PhysicalField::SpecularIor,1.1,2.4),(PhysicalField::SpecularWeight,0.2,0.9)]{
  let key=field.semantic().to_owned();let named=BTreeMap::from([(key.clone(),Endpoint::new("physicalSample","value"))]);
  let range=PhysicalRange::new(field,[lo,0.,0.],[hi,0.,0.]).unwrap();
  let names=BTreeMap::from([("user:result".to_owned(),named)]);let ranges=BTreeMap::from([("user:result".to_owned(),BTreeMap::from([(key,range)]))]);
  for quality in [QualityProfile::High,QualityProfile::Balanced]{let batch=c.compile_authored_surfaces_with_physical_roots(&doc,&owners,&sources,&surfaces,&names,&ranges,quality,128<<20,packet_budget(),||false).unwrap();assert!(matches!(batch.property_table().binding(0,field as usize).unwrap().source,ix::Source::Fixed(_)));assert!(batch.packet().unwrap().packet().is_ok());}
 }
 let mut bad=rs.clone();bad.get_mut("user:result").unwrap().insert(key.clone(),PhysicalRange::new(PhysicalField::CoatIor,[0.5,0.,0.],[2.5,0.,0.]).unwrap());assert!(c.compile_authored_surfaces_with_physical_roots(&doc,&owners,&sources,&surfaces,&names,&bad,QualityProfile::High,128<<20,packet_budget(),||false).is_err());
 // S171: genuinely post-sample arithmetic, not Fixed disguised as Dynamic.
 let d=doc.definitions.iter_mut().find(|d|d.id=="result").unwrap();
 d.nodes.extend([Node{id:"physicalScale".into(),operation:Operator::Float{value:0.5}},Node{id:"physicalMultiply".into(),operation:Operator::ScalarMultiply}]);
 d.edges.extend([Edge{from:Endpoint::new("physicalSample","value"),to:Endpoint::new("physicalMultiply","a")},Edge{from:Endpoint::new("physicalScale","value"),to:Endpoint::new("physicalMultiply","b")}]);
 let named=BTreeMap::from([(key.clone(),Endpoint::new("physicalMultiply","value"))]);
 let plan=doc.plan_instance_with_roots("user:result",&named,&sources,||false).unwrap();
 let entry=Entry::map_physical_range(range,&plan,&root).unwrap();assert_eq!(entry.rate(),Rate::D);
 let program=rw_material_system::material_ir::renderer_poc::lower_physical_coat_ior(&plan,&root,range,||false).unwrap();
 assert_eq!(program.instructions().last().unwrap().meta()[0..2],[12,4]);
 let reverse=PhysicalRange::new(PhysicalField::CoatIor,[2.5,0.,0.],[1.25,0.,0.]).unwrap();
 assert_ne!(program,rw_material_system::material_ir::renderer_poc::lower_physical_coat_ior(&plan,&root,reverse,||false).unwrap());
 assert!(rw_material_system::material_ir::renderer_poc::lower_physical_coat_ior(&plan,&root,range,||true).is_err());
 for (field,lo,hi,opcode,kind) in [(PhysicalField::SpecularIor,1.1,2.4,12,5),(PhysicalField::SpecularWeight,0.9,0.2,11,1)]{
  let key=field.semantic().to_owned();let named=BTreeMap::from([(key.clone(),Endpoint::new("physicalMultiply","value"))]);let root=named_property_root(&key);
  let plan=doc.plan_instance_with_roots("user:result",&named,&sources,||false).unwrap();let range=PhysicalRange::new(field,[lo,0.,0.],[hi,0.,0.]).unwrap();
  let program=rw_material_system::material_ir::renderer_poc::lower_physical_specular(&plan,&root,range,||false).unwrap();assert_eq!(program.instructions().last().unwrap().meta()[0..2],[opcode,kind]);
  let names=BTreeMap::from([("user:result".to_owned(),named)]);let ranges=BTreeMap::from([("user:result".to_owned(),BTreeMap::from([(key,range)]))]);
  for quality in [QualityProfile::High,QualityProfile::Balanced]{let batch=c.compile_authored_surfaces_with_physical_roots(&doc,&owners,&sources,&surfaces,&names,&ranges,quality,128<<20,packet_budget(),||false).unwrap();assert!(matches!(batch.property_table().binding(0,field as usize).unwrap().source,ix::Source::Dynamic(_)));assert!(batch.packet().unwrap().packet().is_ok());}
 }
 // S172: simultaneous mixed F/D physical properties in one owner plan.
 let mut mixed_names=BTreeMap::new();let mut mixed_ranges=BTreeMap::new();
 for (field,lo,hi,endpoint) in [(PhysicalField::SpecularIor,1.1,2.4,"physicalMultiply"),(PhysicalField::CoatIor,1.25,2.5,"physicalSample"),(PhysicalField::SpecularWeight,0.2,0.9,"physicalSample")]{let key=field.semantic().to_owned();mixed_names.insert(key.clone(),Endpoint::new(endpoint,"value"));mixed_ranges.insert(key,PhysicalRange::new(field,[lo,0.,0.],[hi,0.,0.]).unwrap());}
 let mixed_plan=doc.plan_instance_with_roots("user:result",&mixed_names,&sources,||false).unwrap();
 let mixed_bindings=mixed_ranges.keys().map(|k|(k.clone(),named_property_root(k))).collect();
 let prepared=property_pipeline::prepare_surface_with_physical_ranges(&surfaces["user:result"],&mixed_plan,&mixed_bindings,&mixed_ranges).unwrap();
 assert!(matches!(&prepared.get("specular_ior").unwrap().source,PreparedSource::PhysicalDynamic{..}));
 let mixed_names=BTreeMap::from([("user:result".to_owned(),mixed_names)]);let mixed_ranges=BTreeMap::from([("user:result".to_owned(),mixed_ranges)]);
 for quality in [QualityProfile::High,QualityProfile::Balanced]{let batch=c.compile_authored_surfaces_with_physical_roots(&doc,&owners,&sources,&surfaces,&mixed_names,&mixed_ranges,quality,128<<20,packet_budget(),||false).unwrap();let table=batch.property_table();assert_eq!(table.unique_count(),1);for field in [PhysicalField::SpecularIor,PhysicalField::CoatIor,PhysicalField::SpecularWeight]{assert_eq!(table.binding(0,field as usize),table.binding(1,field as usize));}assert!(matches!(table.binding(0,8).unwrap().source,ix::Source::Dynamic(_)));assert!(matches!(table.binding(0,25).unwrap().source,ix::Source::Fixed(_)));assert!(matches!(table.binding(0,4).unwrap().source,ix::Source::Fixed(_)));assert!(batch.packet().unwrap().packet().is_ok());}
 let names=BTreeMap::from([("user:result".to_owned(),named)]);
 for quality in [QualityProfile::High,QualityProfile::Balanced]{let batch=c.compile_authored_surfaces_with_physical_roots(&doc,&owners,&sources,&surfaces,&names,&rs,quality,128<<20,packet_budget(),||false).unwrap();let table=batch.property_table();assert_eq!(table.unique_count(),1);assert_eq!(table.binding(0,ix::COAT_IOR),table.binding(1,ix::COAT_IOR));assert!(matches!(table.binding(0,ix::COAT_IOR).unwrap().source,ix::Source::Dynamic(_)));let packet=batch.packet().unwrap().packet().unwrap();packet.with_request(|r|assert_eq!(r.image_count,1));}
 assert!(c.compile_authored_surfaces_with_physical_roots(&doc,&owners,&sources,&surfaces,&names,&bad,QualityProfile::High,128<<20,packet_budget(),||false).is_err());
}

#[test]
fn s173_physical_emission_paired_ufd_matrix(){
 use rw_material_system::smart_bundle::{Entry,Bundle,SurfaceInputs,resolve_surface,Rate};
 let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["roughness","baseColor"],32,16,42);
 let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
 let sources=BTreeMap::from([("brick".into(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f})]);
 let mapping=MetricSampling{repeat_mm:[600.,300.],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
 let mut d=Definition::default();for (id,output,color) in [("s","roughness",false),("c","baseColor",true)]{d.nodes.insert(id.into(),Expr::Field{source:"brick".into(),output:output.into()});let sample=format!("{id}_sample");d.nodes.insert(sample.clone(),Expr::Sample{field:id.into(),mapping});d.roots.insert(id.into(),sample.clone());let dynamic=format!("{id}_dynamic");d.nodes.insert(dynamic.clone(),Expr::ValueMultiply{color,a:sample.clone(),b:sample});d.roots.insert(dynamic.clone(),dynamic);}
 let ir=plan(&d,&BTreeMap::new(),&sources,||false).unwrap();
 let lr=PhysicalRange::new(PhysicalField::EmissionLuminance,[500.,0.,0.],[1500.,0.,0.]).unwrap();let cr=PhysicalRange::new(PhysicalField::EmissionColor,[2.,4.,8.],[4.,8.,16.]).unwrap();
 let l=[Entry::constant("emission_luminance",&serde_json::json!(1000.)).unwrap(),Entry::map_physical_range(lr,&ir,"s").unwrap(),Entry::map_physical_range(lr,&ir,"s_dynamic").unwrap()];
 let col=[Entry::constant("emission_color",&serde_json::json!([4.,2.,1.])).unwrap(),Entry::map_physical_range(cr,&ir,"c").unwrap(),Entry::map_physical_range(cr,&ir,"c_dynamic").unwrap()];
 for (i,a) in l.iter().enumerate(){for (j,b) in col.iter().enumerate(){assert_eq!(a.rate(),[Rate::U,Rate::F,Rate::D][i]);assert_eq!(b.rate(),[Rate::U,Rate::F,Rate::D][j]);let surface=resolve_surface(&SurfaceInputs{bundle:Bundle::new([a.clone(),b.clone()]).unwrap(),..Default::default()}).unwrap();
 let r=c.physical_emission_reference(&surface,&sources,256<<20,128<<20,||false).unwrap();assert_eq!(r["scope"],"UNLAYERED_CPU_EDF");assert_eq!(r["targetAdmission"],"UNQUALIFIED");assert_eq!(r["width"],if i==0&&j==0{1}else{64});
 let probe=&r["probe"];for k in 0..3{let expect=probe["luminance"].as_f64().unwrap()*probe["color"][k].as_f64().unwrap();assert_eq!(probe["edfRgb"][k].as_f64().unwrap(),expect);}
 for (index,key) in [(i,"luminance"),(j,"color")]{let receipt=&r[key]["reference"];match index{0=>assert_eq!(receipt["route"],"UNIFORM"),1=>{assert_eq!(receipt["mode"],"fixed");assert!(!receipt["artifact"].is_null());},_=>{assert_eq!(receipt["mode"],"postSample");assert!(receipt["artifact"].is_null());}}}
 // S177: exact arbitrary metric points, not a resampled preview image.
 let center=32.5*100.0/64.0;let points=[[center,center],[-25.0,325.0]];
 let (samples,receipts)=c.scene_emission_samples(&surface,&points,&sources,256<<20,128<<20,||false).unwrap();
 assert_eq!(samples.len(),2);assert_eq!(receipts.len(),5);assert_eq!(samples[0].luminance_cd_m2,probe["luminance"].as_f64().unwrap());for k in 0..3{assert_eq!(samples[0].color[k],probe["color"][k].as_f64().unwrap());}
 assert_eq!(receipts[0]["reference"]["route"],["UNIFORM","PHYSICAL_FIXED_BASE_MIP","PHYSICAL_POST_SAMPLE"][i]);assert_eq!(receipts[1]["reference"]["route"],["UNIFORM","PHYSICAL_FIXED_BASE_MIP","PHYSICAL_POST_SAMPLE"][j]);
 assert!(matches!(c.scene_emission_samples(&surface,&points,&sources,256<<20,128<<20,||true),Err(CompilerError::Cancelled)));assert!(c.scene_emission_samples(&surface,&[[f64::NAN,0.0],[0.0,0.0]],&sources,256<<20,128<<20,||false).is_err());
 // The same paired inputs, with independently selected U/F/D coat lanes.
 let coat_range=PhysicalRange::new(PhysicalField::CoatIor,[1.3,0.,0.],[1.8,0.,0.]).unwrap();
 let coat_ior=match (i+j)%3{0=>Entry::constant("coat_ior",&serde_json::json!(1.5)).unwrap(),1=>Entry::map_physical_range(coat_range,&ir,"s").unwrap(),_=>Entry::map_physical_range(coat_range,&ir,"s_dynamic").unwrap()};
 let coat_weight=if i==0{Entry::constant("coat_weight",&serde_json::json!(0.5)).unwrap()}else{Entry::map_ir("coat_weight",&ir,if i==1{"s"}else{"s_dynamic"}).unwrap()};
 let coat_color=if j==0{Entry::constant("coat_color",&serde_json::json!([0.25,0.5,1.])).unwrap()}else{Entry::map_ir("coat_color",&ir,if j==1{"c"}else{"c_dynamic"}).unwrap()};
 let layered=resolve_surface(&SurfaceInputs{bundle:Bundle::new([a.clone(),b.clone(),coat_ior,coat_weight,coat_color]).unwrap(),..Default::default()}).unwrap();
 let opts=rw_texture_compiler::EmissionLayerOptions{view_cosine:0.5,reference_white_cd_m2:500.0};
 let lr=c.layered_emission_reference(&layered,opts,&sources,256<<20,128<<20,||false).unwrap();assert_eq!(lr["scope"],"CPU_SINGLE_PASS_COAT");assert_eq!(lr["sources"].as_array().unwrap().len(),7);assert_eq!(lr["referencePatch"]["scope"],"REFERENCE_PATCH_ONLY");
 for k in 0..3{let p=&lr["probe"];let x=p["outgoingRgb"][k].as_f64().unwrap();assert!(x<=p["unlayeredRgb"][k].as_f64().unwrap());assert_eq!(p["relativeRgb"][k].as_f64().unwrap(),x/500.0);}
 assert!(matches!(c.layered_emission_reference(&layered,opts,&sources,256<<20,128<<20,||true),Err(CompilerError::Cancelled)));
 assert!(matches!(c.physical_emission_reference(&surface,&sources,256<<20,128<<20,||true),Err(CompilerError::Cancelled)));if i!=0||j!=0{assert!(c.physical_emission_reference(&surface,&sources,1,1,||false).is_err());}
 }}
}

// S195: one public semantic bank covers all three indexed physical fields at
// U/F/D without reinterpreting their normalized inputs as physical values.
#[test]
fn s195_semantic_physical_bank_ufd_matrix(){
    use rw_kernel_gpu::property_index_table as ix;
    let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["roughness"],32,16,42);
    let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let sources=BTreeMap::from([("brick".into(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f})]);
    let mapping=MetricSampling{repeat_mm:[600.,300.],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
    let mut def=Definition::default();def.nodes.insert("raw".into(),Expr::Field{source:"brick".into(),output:"roughness".into()});
    def.nodes.insert("fixed".into(),Expr::Sample{field:"raw".into(),mapping});
    def.nodes.insert("dynamic".into(),Expr::ValueMultiply{color:false,a:"fixed".into(),b:"fixed".into()});
    def.nodes.insert("uniform".into(),Expr::Literal(Constant::Float(0.25)));
    for id in ["fixed","dynamic","uniform"]{def.roots.insert(id.into(),id.into());}
    let ir=plan(&def,&BTreeMap::new(),&sources,||false).unwrap();
    let mut profile=rw_material_system::material_definition::empty_surface();profile["properties"]["coat_weight"]=serde_json::json!(0.5);
    let fields=[(PhysicalField::SpecularWeight,0.2,0.8),(PhysicalField::SpecularIor,2.5,1.5),(PhysicalField::CoatIor,1.75,1.75)];
    let ranges=fields.iter().map(|(field,a,b)|(field.semantic().to_owned(),PhysicalRange::new(*field,[*a,0.,0.],[*b,0.,0.]).unwrap())).collect::<BTreeMap<_,_>>();
    let bindings=|root:&str|fields.iter().map(|(field,_,_)|(field.semantic().to_owned(),root.to_owned())).collect::<BTreeMap<_,_>>();
    let (u,fixed,d)=(bindings("uniform"),bindings("fixed"),bindings("dynamic"));
    let owners=[Some("u"),Some("f"),Some("d"),None,Some("f")];
    let inputs=BTreeMap::from([("u",SemanticSurfaceInput{profile:&profile,plan:&ir,bindings:&u}),("f",SemanticSurfaceInput{profile:&profile,plan:&ir,bindings:&fixed}),("d",SemanticSurfaceInput{profile:&profile,plan:&ir,bindings:&d})]);
    let rs=["u","f","d"].into_iter().map(|id|(id.to_owned(),ranges.clone())).collect::<BTreeMap<_,_>>();
    for quality in [QualityProfile::High,QualityProfile::Balanced]{
        let bank=c.prepare_property_resources_with_physical_ranges(&owners,&inputs,&sources,&rs,quality,128<<20,packet_budget(),||false).unwrap();
        let table=bank.table();assert_eq!(table.unique_count(),3);assert!(table.binding(3,0).is_none());
        for (field,_,_) in fields{
            let id=field as usize;let r=ranges[field.semantic()];let v=r.map_pixel([0.25,0.,0.,1.]).unwrap()[0];
            assert_eq!(table.binding(0,id).unwrap().source,ix::Source::Uniform([v,0.,0.,0.]));
            let ix::Source::Fixed(map)=table.binding(1,id).unwrap().source else{panic!("physical fixed")};
            let artifact=&bank.images()[map.image_index as usize];assert_eq!(artifact.request().mip,MipRecipe::Physical(field));assert_eq!(artifact.request().format,TextureFormat::R32Float);
            let ix::Source::Dynamic(index)=table.binding(2,id).unwrap().source else{panic!("physical dynamic")};
            let p=bank.programs().unwrap();let span=p.spans()[index as usize];let instruction=&p.instructions()[(span.first+span.count-1) as usize];assert_eq!(instruction.meta()[1],ix::program_kind(id).unwrap());
            assert_eq!(table.binding(1,id),table.binding(4,id));
        }
        assert!(table.legacy_sources(0).is_ok());assert!(table.legacy_sources(1).is_ok());assert!(table.legacy_sources(2).is_ok());
    }
    let before=c.stats().calls;
    let bad=BTreeMap::from([("emission_luminance".to_owned(),"fixed".to_owned())]);
    let bad_inputs=BTreeMap::from([("f",SemanticSurfaceInput{profile:&profile,plan:&ir,bindings:&fixed}),("bad",SemanticSurfaceInput{profile:&profile,plan:&ir,bindings:&bad})]);
    let bad_ranges=BTreeMap::from([("f".to_owned(),ranges.clone()),("bad".to_owned(),BTreeMap::from([("emission_luminance".to_owned(),PhysicalRange::new(PhysicalField::EmissionLuminance,[500.,0.,0.],[1500.,0.,0.]).unwrap())]))]);
    assert!(matches!(c.prepare_property_resources_with_physical_ranges(&[Some("f"),Some("bad")],&bad_inputs,&sources,&bad_ranges,QualityProfile::High,128<<20,packet_budget(),||false),Err(CompilerError::Invalid("RW_TX_PHYSICAL_TARGET_UNQUALIFIED"))));
    assert_eq!(c.stats().calls,before);
}

// Reuse a full fixed root only if its range, semantic, mapping and sealed
// computation agree. Different mapping may reuse the immutable payload, not
// the owner's mapping record. No cross-request memo or hidden rebind.
#[test]
fn s195_fixed_root_reuse_and_owner_mapping_isolation(){
    use rw_kernel_gpu::property_index_table as ix;
    let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["baseColor","mask"],32,16,42);
    let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let sources=BTreeMap::from([("brick".into(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f})]);
    let mapping=MetricSampling{repeat_mm:[600.,300.],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
    let a=plan(&definition(mapping),&BTreeMap::new(),&sources,||false).unwrap();
    let b=plan(&definition(mapping),&BTreeMap::new(),&sources,||false).unwrap();
    let moved=plan(&definition(MetricSampling{repeat_mm:[200.,100.],..mapping}),&BTreeMap::new(),&sources,||false).unwrap();
    assert!(a.same_root_as("rough",&b,"rough"));assert!(!a.same_root_as("rough",&moved,"rough"));
    let profile=rw_material_system::material_definition::empty_surface();let bindings=BTreeMap::from([("specular_weight".to_owned(),"rough".to_owned())]);
    let inputs=BTreeMap::from([("a",SemanticSurfaceInput{profile:&profile,plan:&a,bindings:&bindings}),("b",SemanticSurfaceInput{profile:&profile,plan:&b,bindings:&bindings}),("c",SemanticSurfaceInput{profile:&profile,plan:&a,bindings:&bindings}),("d",SemanticSurfaceInput{profile:&profile,plan:&moved,bindings:&bindings})]);
    let rs=[("a",0.2,0.8),("b",0.2,0.8),("c",0.3,0.9),("d",0.2,0.8)].into_iter().map(|(id,lo,hi)|(id.to_owned(),BTreeMap::from([("specular_weight".to_owned(),PhysicalRange::new(PhysicalField::SpecularWeight,[lo,0.,0.],[hi,0.,0.]).unwrap())]))).collect::<BTreeMap<_,_>>();
    let before=c.stats().calls;
    let bank=c.prepare_property_resources_with_physical_ranges(&[Some("a"),Some("b"),Some("c"),Some("d")],&inputs,&sources,&rs,QualityProfile::High,128<<20,packet_budget(),||false).unwrap();
    let map=|i|{let ix::Source::Fixed(m)=bank.table().binding(i,4).unwrap().source else{panic!("fixed")};m};
    assert_eq!(c.stats().calls-before,3);assert_eq!(bank.images().len(),2);
    assert_eq!(map(0),map(1));assert_ne!(map(0).image_index,map(2).image_index);assert_eq!(map(0).image_index,map(3).image_index);assert_ne!(map(0).repeat_mm,map(3).repeat_mm);
}

#[test]
fn s195_batch_preflight_and_uniform_projection_parity(){
    use rw_kernel_gpu::property_index_table as ix;
    let t=Temp::new();let c=service(&t,limits());
    let p=field_plan(brick(),&["baseColor","mask","roughness"],32,16,42);let stale=field_plan(brick(),&["baseColor","mask","roughness"],32,16,43);
    let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();let g=rw_texture_engine::evaluate_admitted_fields(&stale,stale.memory_upper_bound(),||false).unwrap();
    let sources=BTreeMap::from([("brick".into(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f})]);
    let stale_sources=BTreeMap::from([("brick".into(),Source{requested:g.resolved_recipe_ref().clone(),expected_generation:g.identity().generation_sha256.clone(),fields:&g})]);
    let mapping=MetricSampling{repeat_mm:[600.,300.],transform:TextureUvTransform::default(),address:GeneratorAddressMode::Wrap};
    let ir=plan(&definition(mapping),&BTreeMap::new(),&sources,||false).unwrap();
    let mut late=definition(mapping);late.nodes.insert("lateRaw".into(),Expr::Field{source:"brick".into(),output:"roughness".into()});
    late.nodes.insert("lateSample".into(),Expr::Sample{field:"lateRaw".into(),mapping});late.nodes.insert("lateDynamic".into(),Expr::ValueMultiply{color:false,a:"lateSample".into(),b:"lateSample".into()});late.roots.insert("lateDynamic".into(),"lateDynamic".into());
    let missing=plan(&late,&BTreeMap::new(),&stale_sources,||false).unwrap();assert_ne!(ir.dependencies().iter().next().unwrap().generation,missing.dependencies().iter().next().unwrap().generation);
    let same=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let mut aliases=BTreeMap::from([("brick".into(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f}),("alias".into(),Source{requested:f.resolved_recipe_ref().clone(),expected_generation:f.identity().generation_sha256.clone(),fields:&f})]);
    assert!(ir.verify_selected_sources(&["rough"],&aliases,||false).is_ok());
    aliases.insert("alias".into(),Source{requested:same.resolved_recipe_ref().clone(),expected_generation:same.identity().generation_sha256.clone(),fields:&same});
    assert!(ir.verify_selected_sources(&["rough"],&aliases,||false).is_err());
    assert!(ir.verify_selected_sources(&["rough"],&sources,||true).is_err());
    let mut profile=rw_material_system::material_definition::empty_surface();profile["properties"]["coat_weight"]=serde_json::json!(0.5);let bindings=BTreeMap::from([("specular_roughness".to_owned(),"rough".to_owned())]);
    let other=BTreeMap::from([("coat_roughness".to_owned(),"lateDynamic".to_owned())]);
    let bad=BTreeMap::from([("a",SemanticSurfaceInput{profile:&profile,plan:&ir,bindings:&bindings}),("b",SemanticSurfaceInput{profile:&profile,plan:&missing,bindings:&other})]);
    assert!(c.prepare_property_resources(&[Some("a"),Some("b")],&bad,&sources,QualityProfile::High,128<<20,packet_budget(),||false).is_err());assert_eq!(c.stats().calls,0);
    let mut off=profile.clone();off["groupModes"]["Coat"]=serde_json::json!("OFF");
    let fixed=BTreeMap::from([("a",SemanticSurfaceInput{profile:&profile,plan:&ir,bindings:&bindings}),("b",SemanticSurfaceInput{profile:&off,plan:&missing,bindings:&other})]);
    let bank=c.prepare_property_resources(&[Some("a"),Some("b")],&fixed,&sources,QualityProfile::High,128<<20,packet_budget(),||false).unwrap();assert_eq!(bank.images().len(),1);
    assert!(matches!(bank.table().binding(1,23).unwrap().source,ix::Source::Uniform(_)));
    let empty=BTreeMap::new();let static_input=BTreeMap::from([("u",SemanticSurfaceInput{profile:&off,plan:&missing,bindings:&empty})]);
    let bank=c.prepare_property_resources(&[Some("u")],&static_input,&BTreeMap::new(),QualityProfile::High,128<<20,packet_budget(),||false).unwrap();
    let resolved=rw_material_system::smart_bundle::resolve_authored(&off).unwrap();let expected=uniform_property_bindings(&resolved).unwrap();
    assert_eq!(expected.len(),ix::PROPERTY_COUNT);assert!(bank.images().is_empty());assert!(bank.programs().is_none());
    for (i,binding) in expected.iter().enumerate(){assert_eq!(bank.table().binding(0,i),Some(*binding));}
}
