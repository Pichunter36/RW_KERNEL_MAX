use rw_material_system::semantic_mips::*;
use rw_material_system::contracts::prepared::{PreparedImage,PreparedMip,TextureInterpretation};
use std::sync::Arc;
const BUDGET: MipBudget=MipBudget{max_pixel_bytes:1024*1024*1024,max_sample_visits:500_000_000};
fn image(w:u32,h:u32,kind:TextureInterpretation,p:Vec<[f32;4]>)->PreparedImage {
    PreparedImage{identity:"ab".repeat(32),interpretation:kind,levels:vec![PreparedMip{width:w,height:h,pixels:Arc::new(p)}]}
}
fn close(a:f32,b:f32){assert!((a-b).abs()<2.0e-6,"{a} != {b}");}
fn last(c:&SemanticMipChain)->[f32;4]{c.image.levels.last().unwrap().pixels[0]}
#[test]
fn tx2a_plan_and_npot(){
    let p=plan_semantic_mips(7,5,MipPolicy::ScalarData,BUDGET).unwrap();
    assert_eq!(p.extents,vec![[7,5],[3,2],[1,1]]);
    assert_eq!(p.pixel_bytes,42*16);
    assert_eq!(p.sample_visits,35+9*6+35);
    let mut values=vec![[0.0,0.25,0.75,1.0];35]; values[34][0]=1.0;
    let mut src=image(7,5,TextureInterpretation::Data,values);
    // A bogus legacy lower level must not enter the new pyramid.
    src.levels.push(PreparedMip{width:1,height:1,pixels:Arc::new(vec![[1.0;4]])});
    let c=compile_semantic_mips(&src,MipPolicy::PackedData,BUDGET,||false).unwrap();
    close(last(&c)[0],1.0/35.0); close(last(&c)[1],0.25); close(last(&c)[2],0.75);
    close(c.image.levels[1].pixels[5][0],6.0/35.0);
    assert!(Arc::ptr_eq(&src.levels[0].pixels,&c.image.levels[0].pixels));
    assert_ne!(src.identity,c.image.identity);
    for (w,h) in [(1,9),(9,1),(7,5),(1,1),(64,32)] {
        let s=image(w,h,TextureInterpretation::Data,vec![[0.25,0.5,0.75,1.0];(w*h) as usize]);
        let c=compile_semantic_mips(&s,MipPolicy::ScalarData,BUDGET,||false).unwrap();
        assert!(c.image.levels.iter().all(|l|l.pixels.iter().all(|p|*p==[0.25,0.5,0.75,1.0])));
        assert_eq!(last(&c),[0.25,0.5,0.75,1.0]);
    }
}
#[test]
fn tx2a_color_alpha_and_packed(){
    let src=image(2,1,TextureInterpretation::LinearColor,vec![[1.0,0.0,0.0,1.0],[0.0,0.0,1.0,0.0]]);
    let c=compile_semantic_mips(&src,MipPolicy::LinearColor,BUDGET,||false).unwrap();
    assert_eq!(last(&c),[0.5,0.0,0.5,0.5]);
    let a=compile_semantic_mips(&src,MipPolicy::StraightAlphaColor,BUDGET,||false).unwrap();
    assert_eq!(last(&a),[1.0,0.0,0.0,0.5]); assert_ne!(a.image.identity,c.image.identity);
    assert_eq!(a.image.levels[0].pixels[1],[0.0,0.0,1.0,0.0]);
    let transparent=image(2,1,TextureInterpretation::LinearColor,vec![[1.0,0.0,0.0,0.0],[0.0,1.0,0.0,0.0]]);
    assert_eq!(last(&compile_semantic_mips(&transparent,MipPolicy::StraightAlphaColor,BUDGET,||false).unwrap()),[0.0;4]);
    let packed=image(2,1,TextureInterpretation::Data,vec![[0.0,1.0,0.5,0.0],[1.0,0.0,0.5,1.0]]);
    assert_eq!(last(&compile_semantic_mips(&packed,MipPolicy::PackedData,BUDGET,||false).unwrap()),[0.5;4]);
}
#[test]
fn tx2a_normal_variance_and_degeneracy(){
    let plus_x=[1.0,0.5,0.5,1.0]; let minus_x=[0.0,0.5,0.5,1.0]; let plus_z=[0.5,0.5,1.0,1.0];
    let s=image(4,1,TextureInterpretation::Data,vec![plus_x,minus_x,plus_z,plus_z]);
    let c=compile_semantic_mips(&s,MipPolicy::NormalXyz,BUDGET,||false).unwrap();
    assert_eq!(c.image.levels[1].pixels[0],plus_z); assert_eq!(last(&c),plus_z);
    let v=c.normal_variance.as_ref().unwrap(); assert_eq!(v[0],vec![0.0;4]); assert_eq!(v[1],vec![1.0,0.0]); close(v[2][0],0.5);
    let s=image(2,1,TextureInterpretation::Data,vec![plus_x,plus_z]);
    let c=compile_semantic_mips(&s,MipPolicy::NormalXyz,BUDGET,||false).unwrap();
    close(last(&c)[0],0.5+0.5/std::f32::consts::SQRT_2); close(last(&c)[1],0.5); close(last(&c)[2],last(&c)[0]);
    close(c.normal_variance.as_ref().unwrap()[1][0],1.0-1.0/std::f32::consts::SQRT_2);
    let s=image(1,1,TextureInterpretation::Data,vec![[0.5,0.5,0.5,1.0]]);
    assert_eq!(compile_semantic_mips(&s,MipPolicy::NormalXyz,BUDGET,||false).unwrap_err(),"RW_TX_MIP_ZERO_SOURCE_NORMAL");
    let neg=image(1,1,TextureInterpretation::Data,vec![[0.5,0.5,0.0,1.0]]);
    assert_eq!(last(&compile_semantic_mips(&neg,MipPolicy::NormalXyz,BUDGET,||false).unwrap()),[0.5,0.5,0.0,1.0]);
}
#[test]
fn tx2a_height_identity_budget_and_cancel(){
    let src=image(2,1,TextureInterpretation::Data,vec![[0.0,0.0,0.0,1.0],[1.0,1.0,1.0,1.0]]);
    let p=MipPolicy::HeightNormalized{min_mm:-2.0,max_mm:6.0};
    let c=compile_semantic_mips(&src,p,BUDGET,||false).unwrap(); close(-2.0+8.0*last(&c)[0],2.0);
    assert_eq!(c.image.identity,compile_semantic_mips(&src,p,BUDGET,||false).unwrap().image.identity);
    assert_ne!(c.image.identity,compile_semantic_mips(&src,MipPolicy::HeightNormalized{min_mm:-2.0,max_mm:7.0},BUDGET,||false).unwrap().image.identity);
    assert!(plan_semantic_mips(2,1,MipPolicy::HeightNormalized{min_mm:0.0,max_mm:f64::INFINITY},BUDGET).is_err());
    assert!(plan_semantic_mips(2,1,p,MipBudget{max_pixel_bytes:47,max_sample_visits:4}).is_err());
    assert!(plan_semantic_mips(2,1,p,MipBudget{max_pixel_bytes:48,max_sample_visits:3}).is_err());
    assert!(compile_semantic_mips(&src,MipPolicy::LinearColor,BUDGET,||false).is_err());
    let mut bad=src.clone();bad.levels[0].pixels=Arc::new(vec![[f32::NAN;4];2]);
    assert!(compile_semantic_mips(&bad,p,BUDGET,||false).is_err());
    bad.levels[0].pixels=Arc::new(vec![[0.0;4]]);assert!(compile_semantic_mips(&bad,p,BUDGET,||false).is_err());
    let src=image(129,65,TextureInterpretation::Data,vec![[0.2;4];129*65]);
    let mut calls=0;
    assert_eq!(compile_semantic_mips(&src,MipPolicy::ScalarData,BUDGET,||{calls+=1;calls==7}).unwrap_err(),"RW_TX_MIP_CANCELLED");
}
#[test]
fn tx2a_4k_planning(){
    let p=plan_semantic_mips(4096,4096,MipPolicy::ScalarData,BUDGET).unwrap();
    assert_eq!(p.extents.len(),13);assert_eq!(p.pixel_bytes,22_369_621*16);assert_eq!(p.sample_visits,13*4096*4096);
    let n=plan_semantic_mips(4096,4096,MipPolicy::NormalXyz,BUDGET).unwrap();
    assert_eq!(n.pixel_bytes,4096*4096*16+22_369_621*20);
    assert!(plan_semantic_mips(16385,1,MipPolicy::ScalarData,BUDGET).is_err());
}
#[test]
#[ignore = "large allocation and timing; run explicitly in release mode"]
fn tx2a_profile_4k(){
    let src=image(4096,4096,TextureInterpretation::Data,vec![[0.5,0.5,1.0,1.0];4096*4096]);
    for policy in [MipPolicy::ScalarData,MipPolicy::NormalXyz] {
        let start=std::time::Instant::now();
        let out=compile_semantic_mips(&src,policy,BUDGET,||false).unwrap();
        assert_eq!(last(&out),[0.5,0.5,1.0,1.0]);
        println!("{policy:?}: {:?}, pixel bytes {}, visits {}",start.elapsed(),out.plan.pixel_bytes,out.plan.sample_visits);
    }
}

#[test]
fn tx2b_cutout_coverage_and_ties(){
    let pixels=[1.0,0.3,0.8,0.0,1.0,1.0,0.0,0.0].map(|a|[1.0,0.0,0.0,a]).to_vec();
    let src=image(8,1,TextureInterpretation::LinearColor,pixels);
    let p=MipPolicy::CutoutColor{threshold:0.75};
    let c=compile_semantic_mips(&src,p,BUDGET,||false).unwrap();
    let report=c.cutout_coverage.as_ref().unwrap();
    assert_eq!(report[0],CoverageLevel{texels:8,covered_before:4,covered_after:4,gain:1.0});
    assert_eq!(report[1],CoverageLevel{texels:4,covered_before:1,covered_after:2,gain:1.5});
    assert_eq!(report[2].gain,1.0); // discrete gains can tie; neutral wins
    assert_eq!(report[3].gain,1.0); // 1x1 cannot represent 50%; neutral wins
    for (l,r) in c.image.levels.iter().zip(report) {
        assert_eq!(l.pixels.iter().filter(|p|p[3]>=0.75).count() as u64,r.covered_after);
        assert!((r.covered_after*8).abs_diff(4*r.texels)<=(r.covered_before*8).abs_diff(4*r.texels));
    }
    assert!(Arc::ptr_eq(&src.levels[0].pixels,&c.image.levels[0].pixels));
    assert_eq!(c.plan.sample_visits,8+8*3+10*7);
    assert!(compile_semantic_mips(&src,p,MipBudget{max_pixel_bytes:c.plan.pixel_bytes,max_sample_visits:c.plan.sample_visits-1},||false).is_err());
    assert_ne!(c.image.identity,compile_semantic_mips(&src,MipPolicy::CutoutColor{threshold:0.5},BUDGET,||false).unwrap().image.identity);
    for threshold in [0.0,1.1,f32::NAN] {assert!(compile_semantic_mips(&src,MipPolicy::CutoutColor{threshold},BUDGET,||false).is_err());}
}
#[test]
fn tx2b_height_bounds_npot(){
    let mut p=vec![[0.4,0.8,0.9,0.0];35];p[34][0]=1.0;p[0][0]=0.0;
    let src=image(7,5,TextureInterpretation::Data,p);
    let policy=MipPolicy::HeightBounds{min_mm:-2.0,max_mm:6.0};
    let c=compile_semantic_mips(&src,policy,BUDGET,||false).unwrap();
    assert_eq!(last(&c),[0.0,1.0,0.0,1.0]);
    assert_eq!(c.image.levels[1].pixels[0],[0.0,0.4,0.0,1.0]);
    assert_eq!(c.image.levels[1].pixels[5],[0.4,1.0,0.0,1.0]);
    assert_eq!(c.image.levels[0].pixels[1],[0.4,0.4,0.0,1.0]);
    assert_eq!(c.plan.pixel_bytes,(35*2+6+1)*16);
    assert_ne!(c.image.identity,compile_semantic_mips(&src,MipPolicy::HeightNormalized{min_mm:-2.0,max_mm:6.0},BUDGET,||false).unwrap().image.identity);
}
#[test]
fn tx2b_normal_xy_eligibility(){
    let src=image(2,1,TextureInterpretation::Data,vec![[1.0,0.5,0.5,1.0],[0.5,0.5,1.0,1.0]]);
    let c=compile_semantic_mips(&src,MipPolicy::NormalXyPositiveZ,BUDGET,||false).unwrap();
    close(last(&c)[0],0.5+0.5/std::f32::consts::SQRT_2);
    assert!(last(&c)[2]>=0.5);
    assert_ne!(c.image.identity,compile_semantic_mips(&src,MipPolicy::NormalXyz,BUDGET,||false).unwrap().image.identity);
    let neg=image(1,1,TextureInterpretation::Data,vec![[0.5,0.5,0.49,1.0]]);
    assert_eq!(compile_semantic_mips(&neg,MipPolicy::NormalXyPositiveZ,BUDGET,||false).unwrap_err(),"RW_TX_MIP_NORMAL_NEGATIVE_Z");
}
#[test]
fn tx2b_joint_roughness_candidate(){
    let rough=image(2,1,TextureInterpretation::Data,vec![[0.3,0.5,0.8,1.0];2]);
    let normal=image(2,1,TextureInterpretation::Data,vec![[1.0,0.5,0.5,1.0],[0.0,0.5,0.5,1.0]]);
    let req=JointRoughnessRequest{channel:1,variance_weight:0.5,compatible_mapping:true};
    let c=compile_joint_roughness_mips(&rough,&normal,req,BUDGET,||false).unwrap();
    close(last(&c)[1],(0.5f32.powi(4)+0.5).sqrt().sqrt());
    assert_eq!(last(&c)[0],0.3);assert_eq!(last(&c)[2],0.8);
    assert_eq!(c.image.levels[0].pixels[0],[0.3,0.5,0.8,1.0]);
    let zero=compile_joint_roughness_mips(&rough,&normal,JointRoughnessRequest{variance_weight:0.0,..req},BUDGET,||false).unwrap();
    assert_eq!(last(&zero),[0.3,0.5,0.8,1.0]);assert_ne!(zero.image.identity,c.image.identity);
    let flat=image(2,1,TextureInterpretation::Data,vec![[0.5,0.5,1.0,1.0];2]);
    assert_eq!(last(&compile_joint_roughness_mips(&rough,&flat,req,BUDGET,||false).unwrap()),last(&zero));
    assert!(compile_joint_roughness_mips(&rough,&normal,JointRoughnessRequest{compatible_mapping:false,..req},BUDGET,||false).is_err());
    assert!(compile_joint_roughness_mips(&rough,&normal,req,MipBudget{max_pixel_bytes:c.plan.pixel_bytes-1,max_sample_visits:c.plan.sample_visits},||false).is_err());
    let mut calls=0;assert_eq!(compile_joint_roughness_mips(&rough,&normal,req,BUDGET,||{calls+=1;calls>=5}).unwrap_err(),"RW_TX_MIP_CANCELLED");
}

#[test]
fn s165_physical_mips_preserve_magnitude_and_reject_wrong_semantics(){
    use rw_material_system::contracts::physical_field::PhysicalField as P;
    let src=image(3,1,TextureInterpretation::Data,vec![[100.0,0.0,0.0,1.0],[500.0,0.0,0.0,1.0],[900.0,0.0,0.0,1.0]]);
    let c=compile_semantic_mips(&src,MipPolicy::Physical(P::EmissionLuminance),BUDGET,||false).unwrap();
    assert_eq!(last(&c),[500.0,0.0,0.0,1.0]);assert_eq!(c.image.levels[0].pixels[2][0],900.0);
    assert!(compile_semantic_mips(&src,MipPolicy::ScalarData,BUDGET,||false).is_err());
    let hdr=image(3,1,TextureInterpretation::LinearColor,vec![[2.0,4.0,8.0,1.0],[8.0,16.0,32.0,1.0],[2.0,4.0,8.0,1.0]]);
    assert_eq!(last(&compile_semantic_mips(&hdr,MipPolicy::Physical(P::EmissionColor),BUDGET,||false).unwrap()),[4.0,8.0,16.0,1.0]);
    assert!(compile_semantic_mips(&hdr,MipPolicy::LinearColor,BUDGET,||false).is_err());
    assert!(compile_semantic_mips(&hdr,MipPolicy::Physical(P::SpecularWeight),BUDGET,||false).is_err());
    let zero=image(1,1,TextureInterpretation::Data,vec![[0.0,0.0,0.0,1.0]]);
    assert!(compile_semantic_mips(&zero,MipPolicy::Physical(P::CoatIor),BUDGET,||false).is_err());
    let invalid=image(1,1,TextureInterpretation::Data,vec![[2.0,1.0,0.0,1.0]]);
    assert!(compile_semantic_mips(&invalid,MipPolicy::Physical(P::ThinFilmIor),BUDGET,||false).is_err());
    assert_ne!(semantic_mip_identity(&src.identity,MipPolicy::Physical(P::CoatIor),3,1).unwrap(),semantic_mip_identity(&src.identity,MipPolicy::Physical(P::ThinFilmIor),3,1).unwrap());
    assert!(compile_semantic_mips(&src,MipPolicy::Physical(P::EmissionLuminance),BUDGET,||true).is_err());
}
