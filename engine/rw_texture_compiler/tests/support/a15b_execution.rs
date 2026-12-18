//! End-to-end QA fixture: actual Rust IR lowering and native BC4/BC7 compiler
//! artifacts. The CPU oracle samples decoded artifacts, not GPU instructions.
use super::*;
use rw_material_system::{generator_sources::GeneratorAddressMode as Address, material_ir::*, project_textures::TextureUvTransform};
use rw_material_system::material_ir::renderer_poc::{lower_root, pack_owners};
use rw_kernel_gpu::compiled_texture_staging::NativeArtifactStage;
use std::{collections::BTreeMap, io::Write};

fn map(field: &str, repeat_mm: [f64;2], address: Address, rotation_deg:f64, offset:[f64;2]) -> Expr {
    Expr::Sample { field:field.into(), mapping:MetricSampling { repeat_mm,address,
        transform:TextureUvTransform {rotation_deg,offset_u:offset[0],offset_v:offset[1]} } }
}
fn field(output:&str)->Expr { Expr::Field{source:"brick".into(),output:output.into()} }
fn literal(v:Constant)->Expr { Expr::Literal(v) }
fn bundle(d:&mut Definition, id:&str, color:Expr, rough:f32) {
    let mut slots=BTreeMap::new();
    for (slot,value) in [(Slot::BaseColor,color),(Slot::Metalness,literal(Constant::Float(0.0))),
        (Slot::Roughness,literal(Constant::Float(rough))),(Slot::CoatWeight,literal(Constant::Float(0.0))),
        (Slot::Normal,literal(Constant::Normal([0.0,0.0,1.0]))),(Slot::EmissionColor,literal(Constant::Color([0.0;3])))] {
        let key=format!("{id}.{}",slot.id());d.nodes.insert(key.clone(),value);slots.insert(slot,key);
    }
    d.nodes.insert(id.into(),Expr::Bundle(slots));
}
const ROOTS:[&str;6]=["mask_a","product","color","blend_color","blend_rough","uniform"];
fn definition()->Definition {
    let mut d=Definition::default();
    d.nodes=BTreeMap::from([
        ("mask_field".into(),field("mask")),("color_field".into(),field("baseColor")),
        ("mask_a".into(),map("mask_field",[1000.0,1000.0],Address::Wrap,0.0,[0.0,0.0])),
        ("mask_b".into(),map("mask_field",[500.0,1000.0],Address::Mirror,90.0,[0.25,-0.25])),
        ("color".into(),map("color_field",[1000.0,500.0],Address::Clamp,0.0,[0.0,0.0])),
        ("product".into(),Expr::Mask{operator:"mask.multiply@1".into(),inputs:vec!["mask_a".into(),"mask_b".into()]}),
        ("uniform".into(),literal(Constant::Float(0.375))),
    ]);
    // Bundle references a sampled color with an independently mapped mask.
    let mut base=BTreeMap::new();
    bundle(&mut d,"a",literal(Constant::Color([0.0;3])),0.2);
    if let Expr::Bundle(s)=&d.nodes["a"] {base.extend(s.clone());}
    base.insert(Slot::BaseColor,"color".into());d.nodes.insert("a".into(),Expr::Bundle(base));
    bundle(&mut d,"b",literal(Constant::Color([1.0,0.5,0.0])),0.8);
    d.nodes.insert("blend".into(),Expr::Blend{base:"a".into(),top:"b".into(),mask:"product".into()});
    d.nodes.insert("blend_color".into(),Expr::Slot{bundle:"blend".into(),slot:Slot::BaseColor});
    d.nodes.insert("blend_rough".into(),Expr::Slot{bundle:"blend".into(),slot:Slot::Roughness});
    d.roots=ROOTS.into_iter().map(|r|(r.into(),r.into())).collect();d
}

// Decode the admitted artifact payload at a texel. Oracle deliberately uses
// the existing codec reference, then independent f64 bilinear sampling.
fn texel(a:&CompiledTextureArtifact,mip:usize,x:usize,y:usize)->[f64;3] {
    let m=&a.descriptor().mips[mip];let lane=(y%4)*4+x%4;
    let b=(m.offset+(y/4) as u64*m.row_bytes) as usize;
    match a.request().format {
        TextureFormat::Bc4Unorm=>{let start=b+(x/4)*8;[f64::from(decode_bc4_block(a.payload()[start..start+8].try_into().unwrap())[lane]),0.0,0.0]},
        TextureFormat::Bc7Srgb=>{let start=b+(x/4)*16;let rgb=decode_bc7_mode6(a.payload()[start..start+16].try_into().unwrap()).unwrap()[lane];
            std::array::from_fn(|i|{let v=f64::from(rgb[i])/255.0;if v<=0.04045 {v/12.92}else{((v+0.055)/1.055).powf(2.4)}})},
        _=>panic!("fixture format"),
    }
}
fn address(i:i64,n:i64,mode:Address)->usize {
    match mode {
        Address::Wrap=>i.rem_euclid(n) as usize,
        Address::Clamp=>i.clamp(0,n-1) as usize,
        Address::Mirror=>{let j=i.rem_euclid(2*n);if j<n {j as usize}else{(2*n-1-j) as usize}},
    }
}
fn sample(a:&CompiledTextureArtifact,mip:usize,uv:[f64;2],mode:Address)->[f64;3] {
    let m=&a.descriptor().mips[mip];let n=[i64::from(m.width),i64::from(m.height)];
    let xy=[uv[0]*n[0] as f64-0.5,uv[1]*n[1] as f64-0.5];
    let lo=xy.map(|v|v.floor() as i64);let f=[xy[0]-lo[0] as f64,xy[1]-lo[1] as f64];
    let mut out=[0.0;3];
    for dy in 0..2 {for dx in 0..2 {
        let p=texel(a,mip,address(lo[0]+dx,n[0],mode),address(lo[1]+dy,n[1],mode));
        let w=(if dx==0 {1.0-f[0]}else{f[0]})*(if dy==0 {1.0-f[1]}else{f[1]});
        for c in 0..3 {out[c]+=p[c]*w;}
    }}out
}
fn expected(mask:&CompiledTextureArtifact,color:&CompiledTextureArtifact,root:usize,mip:usize,u:f32,v:f32)->[f32;4] {
    let (u,v)=(f64::from(u),f64::from(v));
    let a=sample(mask,mip,[u,v],Address::Wrap)[0];
    let b=sample(mask,mip,[-2.0*v+0.25,u-0.25],Address::Mirror)[0];
    let c=sample(color,mip,[u,2.0*v],Address::Clamp);let p=a*b;
    let x=match root {0=>[a,0.0,0.0],1=>[p,0.0,0.0],2=>c,
        3=>[c[0]*(1.0-p)+p,c[1]*(1.0-p)+0.5*p,c[2]*(1.0-p)],4=>[0.2+0.6*p,0.0,0.0],5=>[0.375,0.0,0.0],_=>unreachable!()};
    [x[0] as f32,x[1] as f32,x[2] as f32,0.0]
}
fn push32(out:&mut Vec<u8>, values:impl IntoIterator<Item=u32>) {for x in values {out.extend_from_slice(&x.to_le_bytes());}}
fn write_new(dir:&std::path::Path,name:&str,parts:&[&[u8]]) {
    let mut f=fs::OpenOptions::new().create_new(true).write(true).open(dir.join(name)).unwrap();
    for p in parts {f.write_all(p).unwrap();}f.sync_all().unwrap();
}
#[test]
fn a15b_exact_compiler_artifacts_and_rust_program_fixture() {
    let temp=Temp::new();let c=service(&temp,limits());
    let p=field_plan(brick(),&["mask","baseColor","roughness","height"],32,16,42);
    let fields=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let stale_p=field_plan(brick(),&["mask","baseColor","roughness","height"],32,16,43);
    let stale=rw_texture_engine::evaluate_admitted_fields(&stale_p,stale_p.memory_upper_bound(),||false).unwrap();
    let sources=BTreeMap::from([("brick".into(),Source{requested:fields.resolved_recipe_ref().clone(),expected_generation:fields.identity().generation_sha256.clone(),fields:&fields})]);
    let execution_plan=plan(&definition(),&BTreeMap::new(),&sources,||false).unwrap();
    let programs:Vec<_>=ROOTS.iter().map(|r|lower_root(&execution_plan,r,||false).unwrap()).collect();
    let refs:Vec<_>=programs.iter().collect();let owners:Vec<_>=(0..100).map(|i|i%ROOTS.len()).collect();
    let table=||pack_owners(&refs,&owners).unwrap();let budget=limits().artifact;
    assert!(matches!(c.compile_bound_execution(table(),&[&stale],1<<20,budget,||false),Err(CompilerError::Invalid("RW_TX_EXECUTION_DEPENDENCY"))));
    assert!(matches!(c.compile_bound_execution(table(),&[&fields,&fields],1<<20,budget,||false),Err(CompilerError::Invalid("RW_TX_EXECUTION_AMBIGUOUS"))));
    assert!(c.compile_bound_execution(table(),&[&fields],1<<20,ArtifactBudget{max_tight:1,max_copy:1},||false).is_err());
    assert!(matches!(c.compile_bound_execution(table(),&[&fields],1<<20,budget,||true),Err(CompilerError::Cancelled)));
    let mut unsupported=Definition::default();unsupported.nodes.insert("f".into(),field("height"));unsupported.nodes.insert("s".into(),map("f",[1000.0,1000.0],Address::Wrap,0.0,[0.0,0.0]));unsupported.roots.insert("out".into(),"s".into());
    assert_eq!(plan(&unsupported,&BTreeMap::new(),&sources,||false).err().unwrap().code,"MAT_IR_TYPE");
    let uniform=c.compile_bound_execution(pack_owners(&[&programs[5]],&[0]).unwrap(),&[],1<<20,budget,||false).unwrap();assert!(uniform.artifacts().is_empty());
    assert_eq!(c.stats().calls,0);
    let bound=c.compile_bound_execution(table(),&[&fields],1<<20,budget,||false).unwrap();
    let table=bound.table();let artifacts=bound.artifacts();assert_eq!(table.spans().len(),6);assert_eq!(artifacts.len(),2);
    assert_eq!(table.sources()[0].output,"mask");assert_eq!(table.sources()[1].output,"baseColor");
    assert_eq!(artifacts[0].request().semantic,Semantic::Mask);assert_eq!(artifacts[1].request().semantic,Semantic::BaseColor);
    assert_eq!(artifacts[0].request().format,TextureFormat::Bc4Unorm);assert_eq!(artifacts[1].request().format,TextureFormat::Bc7Srgb);
    assert_eq!(c.stats().published,2);
    // Reordering owners reorders table-local bindings, not the exact artifacts.
    let reordered=c.compile_bound_execution(pack_owners(&refs,&[2,0,3,1,4,5]).unwrap(),&[&fields],1<<20,budget,||false).unwrap();
    assert_eq!(reordered.table().sources()[0].output,"baseColor");
    assert_eq!(reordered.artifacts()[0].descriptor().compile_key,artifacts[1].descriptor().compile_key);
    assert_eq!(reordered.artifacts()[1].descriptor().compile_key,artifacts[0].descriptor().compile_key);assert_eq!(c.stats().hits,2);
    let mip_count=artifacts[0].descriptor().mips.len();assert_eq!(mip_count,6);
    let mut queries=Vec::new();let mut oracle=Vec::new();
    for owner in 0..owners.len() {for mip in 0..mip_count {for u in [-0.75f32,-0.125,0.0,0.25,0.5,1.0,1.25] {
        let v=0.375-u*0.5;queries.push([owner as u32,mip as u32,u.to_bits(),v.to_bits()]);
        let e=expected(&artifacts[0],&artifacts[1],owners[owner],mip,u,v);assert!(e.iter().all(|v|v.is_finite()&&(0.0..=1.0).contains(v)));oracle.push(e);
    }}}
    assert_eq!(queries.len(),4200);
    // Guard: invalid owner; absent mip on a sampled root; nonfinite UV.
    queries.extend([[100,0,0,0],[0,mip_count as u32,0,0],[0,0,f32::NAN.to_bits(),0]]);oracle.extend([[0.0,0.0,0.0,-1.0];3]);
    if let Some(dir)=std::env::var_os("RW_MATERIAL_EXECUTION_PROBE_DIR") {
        let dir=PathBuf::from(dir);
        let mut bytes=b"RWA15B01".to_vec();push32(&mut bytes,[table.instructions().len() as u32,table.spans().len() as u32,table.owners().len() as u32,artifacts.len() as u32,queries.len() as u32]);
        for (i,artifact) in artifacts.iter().enumerate() {
            let stage=NativeArtifactStage::new(artifact,budget).unwrap();
            bytes.extend_from_slice(stage.compile_key());bytes.extend_from_slice(stage.payload_sha256());push32(&mut bytes,[stage.header().format]);
            write_new(&dir,&format!("image-{i}.bin"),&[&stage.probe_prefix(),stage.payload()]);
        }
        for r in table.instructions() {push32(&mut bytes,r.meta().iter().chain(r.bits()).copied());}
        for s in table.spans() {push32(&mut bytes,[s.first,s.count]);}
        push32(&mut bytes,table.owners().iter().copied());
        for (q,e) in queries.into_iter().zip(oracle) {push32(&mut bytes,q);push32(&mut bytes,e.map(f32::to_bits));}
        // Manifest last. Diagnostic-only transport, never an authoring reader.
        write_new(&dir,"execution.bin",&[&bytes]);
    }
    // The production packet uses the exact same compiler output, not the diagnostic transport.
    use rw_kernel_gpu::{compiled_material_packet::{MaterialInstance,MaterialMap,PacketBudget},compiled_texture_ffi::NativeStageBudget};
    let rows=vec![MaterialInstance{slots:[MaterialMap::NONE;6]};100];
    let bindings=vec![[Some(0),None,Some(1),None,None,None];100];
    let packet_budget=PacketBudget{image:NativeStageBudget{carrier:budget,max_texture_allocation:8<<20,max_upload_allocation:8<<20},max_total_tight:2<<20,max_total_copy:2<<20};
    let make=||c.compile_bound_execution(pack_owners(&[&programs[3],&programs[4]],&[0,1]).unwrap(),&[&fields],1<<20,budget,||false).unwrap();
    let production=make().into_material_packet(vec![],rows.clone(),&bindings,packet_budget).unwrap();
    production.packet().unwrap().with_request(|req|{assert_eq!(req.image_count,2);assert_eq!(req.instance_count,100);let e=unsafe{&*req.execution};assert_eq!(e.program_count,2);assert_eq!(e.owner_count,100);});
    let wrong=vec![[Some(1),None,Some(0),None,None,None];100];
    assert!(make().into_material_packet(vec![],rows,&wrong,packet_budget).is_err());
    let mut scalar=Definition::default();scalar.nodes.insert("f".into(),field("roughness"));scalar.nodes.insert("s".into(),map("f",[1000.0,1000.0],Address::Wrap,0.0,[0.0,0.0]));scalar.roots.insert("out".into(),"s".into());
    let sp=plan(&scalar,&BTreeMap::new(),&sources,||false).unwrap();let sp=lower_root(&sp,"out",||false).unwrap();
    let scalar=c.compile_bound_execution(pack_owners(&[&sp],&[0]).unwrap(),&[&fields],1<<20,budget,||false).unwrap();assert_eq!(scalar.artifacts()[0].request().semantic,Semantic::Roughness);
}
