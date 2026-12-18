use rw_kernel_gpu::compiled_texture::*;
use rw_kernel_gpu::typed_texture::*;
use rw_material_contracts::prepared::{PreparedImage,PreparedMip,TextureInterpretation};
use rw_material_system::semantic_mips::{compile_semantic_mips,MipPolicy,MipBudget};
use std::sync::Arc;
const B: ArtifactBudget = ArtifactBudget { max_tight: 65536, max_copy: 65536 };
fn dependency(role:&str,a:u8,b:u8)->SourceDependency {
    SourceDependency {role:role.into(),content_sha256:[a;32],descriptor_sha256:[b;32]}
}
fn request()->CompileRequest {
    CompileRequest { source_content_sha256:[1;32],source_descriptor_sha256:[2;32],prepared_identity:[3;32],
        preparation_sha256:[4;32],channel_schema_sha256:[5;32],compiler_build_sha256:[6;32],
        dependencies:vec![dependency("z-aux",10,11),dependency("a-aux",8,9)],width:4,height:4,
        semantic:Semantic::BaseColor,alpha:AlphaPolicy::None,mip:MipRecipe::LinearColor,profile:QualityProfile::High,
        format:TextureFormat::Rgba8Srgb,encoding:SampleEncoding::SrgbColor,scalar_channel:0,
        encoder:EncoderIdentity{kind:EncoderKind::Typed,build_sha256:[7;32]} }
}
fn hex(bytes:&[u8])->String { bytes.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("") }
fn raw(req:&CompileRequest)->TypedImage {
    let l=plan_layout(req.format,req.width,req.height,B.max_tight,B.max_copy).unwrap();
    let mut payload=vec![0;l.tight_bytes as usize];
    if matches!(req.format,TextureFormat::Bc7Unorm|TextureFormat::Bc7Srgb) {
        for b in payload.chunks_exact_mut(16){b[0]=0x40;}
    }
    TypedImage{header:TextureHeader{version:CARRIER_VERSION,struct_size:72,format:req.format as u32,
        encoding:req.encoding as u32,width:req.width,height:req.height,mip_count:l.mips.len() as u32,reserved:0,
        payload_bytes:l.tight_bytes,source_identity:req.prepared_identity},mips:l.mips,payload}
}
#[test]
fn tx4a_key_golden_and_order(){
    let r=request();
    let f:serde_json::Value=serde_json::from_str(include_str!("../contracts/texture/compiled_key_golden_v1.json")).unwrap();
    assert_eq!(hex(&r.canonical_bytes().unwrap()),f["canonicalBytesHex"].as_str().unwrap());
    assert_eq!(hex(&r.compile_key().unwrap()),f["sha256"].as_str().unwrap());
    let mut s=r.clone();s.dependencies.reverse();assert_eq!(r.compile_key().unwrap(),s.compile_key().unwrap());
    s.dependencies[0].role="b-aux".into();assert_ne!(r.compile_key().unwrap(),s.compile_key().unwrap());
}
#[test]
fn tx4a_key_invalidates_all_payload_inputs(){
    let r=request();let k=r.compile_key().unwrap();
    let mut variants=Vec::new();
    for i in 0..7 {let mut s=r.clone();match i{
        0=>s.source_content_sha256[0]^=1,1=>s.source_descriptor_sha256[0]^=1,2=>s.prepared_identity[0]^=1,
        3=>s.preparation_sha256[0]^=1,4=>s.channel_schema_sha256[0]^=1,5=>s.compiler_build_sha256[0]^=1,
        _=>s.encoder.build_sha256[0]^=1,
    }variants.push(s);}
    let mut s=r.clone();s.width=8;variants.push(s);
    let mut s=r.clone();s.height=8;variants.push(s);
    let mut s=r.clone();s.profile=QualityProfile::Balanced;variants.push(s);
    let mut s=r.clone();s.semantic=Semantic::Color;variants.push(s);
    let mut s=r.clone();s.alpha=AlphaPolicy::Straight;s.mip=MipRecipe::StraightAlphaColor;variants.push(s);
    let mut s=r.clone();s.format=TextureFormat::Rgba8Unorm;s.encoding=SampleEncoding::LinearColor;variants.push(s);
    let mut s=r.clone();s.dependencies[0].content_sha256[0]^=1;variants.push(s);
    let mut s=r.clone();s.dependencies[0].descriptor_sha256[0]^=1;variants.push(s);
    let mut s=r.clone();s.dependencies.pop();variants.push(s);
    for s in variants { assert_ne!(s.compile_key().unwrap(),k); }
    let mut a=r.clone();a.profile=QualityProfile::Balanced;a.format=TextureFormat::Bc7Srgb;a.encoder.kind=EncoderKind::Bc7Reference;
    let mut b=a.clone();b.encoder.kind=EncoderKind::Bc7DirectXTex;
    assert_ne!(a.compile_key().unwrap(),b.compile_key().unwrap());
    let mut a=r.clone();a.alpha=AlphaPolicy::Cutout;a.mip=MipRecipe::CutoutColor{threshold:0.5};
    let mut b=a.clone();b.mip=MipRecipe::CutoutColor{threshold:0.6};assert_ne!(a.compile_key().unwrap(),b.compile_key().unwrap());
    let mut a=r.clone();a.semantic=Semantic::Roughness;a.mip=MipRecipe::ScalarData;a.format=TextureFormat::R8Unorm;a.encoding=SampleEncoding::ScalarData;
    let mut b=a.clone();b.scalar_channel=1;assert_ne!(a.compile_key().unwrap(),b.compile_key().unwrap());
    a.semantic=Semantic::Height;a.mip=MipRecipe::HeightNormalized{min_mm:-0.0,max_mm:2.0};
    let mut b=a.clone();b.mip=MipRecipe::HeightNormalized{min_mm:0.0,max_mm:2.0};assert_eq!(a.compile_key().unwrap(),b.compile_key().unwrap());
    b.mip=MipRecipe::HeightNormalized{min_mm:0.0,max_mm:3.0};assert_ne!(a.compile_key().unwrap(),b.compile_key().unwrap());
}
#[test]
fn tx4a_invalid_requests(){
    let r=request();
    let mut variants=Vec::new();
    let mut s=r.clone();s.source_content_sha256=[0;32];variants.push(s);
    let mut s=r.clone();s.encoder.build_sha256=[0;32];variants.push(s);
    let mut s=r.clone();s.dependencies.push(s.dependencies[0].clone());variants.push(s);
    let mut s=r.clone();s.dependencies[0].role="../evil".into();variants.push(s);
    let mut s=r.clone();s.dependencies[0].role="primary".into();variants.push(s);
    let mut s=r.clone();s.dependencies[0].role="UPPER".into();variants.push(s);
    let mut s=r.clone();s.dependencies[0].role="é".into();variants.push(s);
    let mut s=r.clone();s.dependencies[0].descriptor_sha256=[0;32];variants.push(s);
    let mut s=r.clone();s.dependencies=(0..17).map(|i|dependency(&format!("r{i}"),1,2)).collect();variants.push(s);
    let mut s=r.clone();s.width=0;variants.push(s);
    let mut s=r.clone();s.height=16385;variants.push(s);
    let mut s=r.clone();s.scalar_channel=1;variants.push(s);
    let mut s=r.clone();s.semantic=Semantic::NormalTs;variants.push(s);
    let mut s=r.clone();s.alpha=AlphaPolicy::Data;variants.push(s);
    let mut s=r.clone();s.alpha=AlphaPolicy::Cutout;s.mip=MipRecipe::CutoutColor{threshold:f32::NAN};variants.push(s);
    let mut s=r.clone();s.alpha=AlphaPolicy::Cutout;s.mip=MipRecipe::CutoutColor{threshold:0.0};variants.push(s);
    let mut s=r.clone();s.profile=QualityProfile::Exact;variants.push(s);
    let mut s=r.clone();s.format=TextureFormat::Bc7Srgb;variants.push(s);
    let mut s=r.clone();s.format=TextureFormat::Bc7Srgb;s.encoder.kind=EncoderKind::Bc7Reference;variants.push(s);
    let mut s=r.clone();s.profile=QualityProfile::Balanced;s.format=TextureFormat::Bc7Srgb;s.encoder.kind=EncoderKind::Bc7Reference;s.width=5;variants.push(s);
    let mut s=r.clone();s.profile=QualityProfile::Balanced;s.format=TextureFormat::Bc7Srgb;s.encoder.kind=EncoderKind::Bc7DirectXTex;s.width=4100;variants.push(s);
    for s in variants {assert!(s.compile_key().is_err(),"accepted {s:?}");}
}
#[test]
fn tx4a_seal_and_revalidate_corruption(){
    let r=request();let img=raw(&r);let ptr=img.payload.as_ptr();
    let a=CompiledTextureArtifact::seal(r.clone(),img,r.encoder,B).unwrap();
    assert_eq!(a.payload().as_ptr(),ptr);assert_eq!(a.descriptor().payload_sha256,sha256(a.payload()));
    assert_eq!(a.request().compile_key().unwrap(),r.compile_key().unwrap());
    assert_eq!(a.request().dependencies[0].role,"a-aux");validate_artifact(&r,a.descriptor(),a.payload(),B).unwrap();
    let mut d=a.descriptor().clone();let mut bytes=a.payload().to_vec();bytes[0]^=1;
    assert_eq!(validate_artifact(&r,&d,&bytes,B),Err("RW_TX_ARTIFACT_PAYLOAD_HASH"));
    let mut changed=r.clone();changed.source_content_sha256[0]^=1;
    assert_eq!(validate_artifact(&changed,&d,a.payload(),B),Err("RW_TX_ARTIFACT_KEY_MISMATCH"));
    assert!(validate_artifact(&r,&d,&a.payload()[1..],B).is_err());
    assert!(validate_artifact(&r,&d,a.payload(),ArtifactBudget{max_tight:1,max_copy:65536}).is_err());
    assert!(validate_artifact(&r,&d,a.payload(),ArtifactBudget{max_tight:65536,max_copy:1}).is_err());
    d.version+=1;assert!(validate_artifact(&r,&d,a.payload(),B).is_err());
    d=a.descriptor().clone();d.header.source_identity[0]^=1;assert!(validate_artifact(&r,&d,a.payload(),B).is_err());
    d=a.descriptor().clone();d.header.reserved=1;assert!(validate_artifact(&r,&d,a.payload(),B).is_err());
    d=a.descriptor().clone();d.header.format=3;assert!(validate_artifact(&r,&d,a.payload(),B).is_err());
    d=a.descriptor().clone();d.mips[1].offset+=1;assert!(validate_artifact(&r,&d,a.payload(),B).is_err());
    d=a.descriptor().clone();d.mips.pop();assert!(validate_artifact(&r,&d,a.payload(),B).is_err());
    let mut e=r.encoder;e.build_sha256[0]^=1;assert!(CompiledTextureArtifact::seal(r.clone(),raw(&r),e,B).is_err());
    let (r,d,p)=a.into_parts();let loaded=CompiledTextureArtifact::from_verified_parts(r,d,p,B).unwrap();
    assert_eq!(loaded.payload().as_ptr(),ptr);
}
#[test]
fn tx4a_all_registered_formats_and_payload_semantics(){
    use SampleEncoding as E;use TextureFormat as F;
    for id in 1..=14 {
        let mut r=request();r.format=F::from_raw(id).unwrap();
        match r.format {
            F::R8Unorm|F::R16Unorm|F::R16Float|F::R32Float|F::Bc4Unorm => {
                r.semantic=Semantic::Roughness;r.encoding=E::ScalarData;r.mip=MipRecipe::ScalarData;
            },
            F::Rg8Unorm|F::Rg16Unorm|F::Bc5Unorm => {
                r.semantic=Semantic::NormalTs;r.encoding=E::NormalXyUnorm;r.mip=MipRecipe::NormalXyPositiveZ;
            },
            F::Rgba8Srgb|F::Bc7Srgb=>(),
            _=>r.encoding=E::LinearColor,
        }
        if r.format.block_extent()>1 {r.profile=QualityProfile::Balanced;r.encoder.kind=if id<13{EncoderKind::Bc45Reference}else{EncoderKind::Bc7Reference};}
        let a=CompiledTextureArtifact::seal(r.clone(),raw(&r),r.encoder,B).unwrap();
        validate_artifact(&r,a.descriptor(),a.payload(),B).unwrap();
    }
    let mut r=request();r.format=F::Rgba16Float;r.encoding=E::LinearColor;
    let mut img=raw(&r);img.payload[0..2].copy_from_slice(&0x7c00u16.to_le_bytes());
    assert!(CompiledTextureArtifact::seal(r.clone(),img,r.encoder,B).is_err());
    r.format=F::Rgba32Float;let mut img=raw(&r);img.payload[0..4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(CompiledTextureArtifact::seal(r.clone(),img,r.encoder,B).is_err());
    r.format=F::Bc7Unorm;r.profile=QualityProfile::Balanced;r.encoder.kind=EncoderKind::Bc7Reference;
    let mut img=raw(&r);img.payload[0]=0;assert!(CompiledTextureArtifact::seal(r.clone(),img,r.encoder,B).is_err());
    let mut img=raw(&r);img.payload[0]=8;assert!(CompiledTextureArtifact::seal(r.clone(),img,r.encoder,B).is_err());
    r.encoder.kind=EncoderKind::Bc7DirectXTex;let mut img=raw(&r);img.payload[0]=8;assert!(CompiledTextureArtifact::seal(r.clone(),img,r.encoder,B).is_ok());
    r.semantic=Semantic::HeightBounds;r.mip=MipRecipe::HeightBounds{min_mm:-1.0,max_mm:3.0};r.format=F::Rg16Unorm;r.encoding=E::HeightBoundsRgUnorm;r.encoder.kind=EncoderKind::Typed;
    let mut img=raw(&r);img.payload[0]=1;assert!(CompiledTextureArtifact::seal(r.clone(),img,r.encoder,B).is_err());
}
#[test]
fn tx4a_real_semantic_mips_to_reference_artifact(){
    let input=PreparedImage{identity:"ab".repeat(32),interpretation:TextureInterpretation::LinearColor,
        levels:vec![PreparedMip{width:4,height:4,pixels:Arc::new((0..16).map(|i|[i as f32/15.0,0.5,0.25,1.0]).collect())}]};
    let chain=compile_semantic_mips(&input,MipPolicy::LinearColor,MipBudget{max_pixel_bytes:65536,max_sample_visits:65536},||false).unwrap();
    let typed=compile_typed_image(&chain.image,EncodeRequest{format:TextureFormat::Rgba8Srgb,encoding:SampleEncoding::SrgbColor,scalar_channel:0},B.max_tight,B.max_copy).unwrap();
    let mut r=request();r.prepared_identity=typed.header.source_identity;r.dependencies.clear();
    let a=CompiledTextureArtifact::seal(r.clone(),typed.clone(),r.encoder,B).unwrap();
    let bc=compile_bc7_reference(&typed,TextureFormat::Bc7Srgb,Bc7Budget{max_tight:B.max_tight,max_copy:B.max_copy,max_blocks:100},||false).unwrap();
    assert_eq!(bc.encoder,BC7_REFERENCE_ENCODER_ID);
    r.profile=QualityProfile::Balanced;r.format=TextureFormat::Bc7Srgb;r.encoder.kind=EncoderKind::Bc7Reference;
    let b=CompiledTextureArtifact::seal(r.clone(),bc.image,r.encoder,B).unwrap();
    assert_eq!(b.payload().len(),48);assert_ne!(a.descriptor().compile_key,b.descriptor().compile_key);
    validate_artifact(&r,b.descriptor(),b.payload(),B).unwrap();
}
#[test]
fn tx4a_external_receipt_must_match(){
    let mut r=request();r.format=TextureFormat::Bc7Srgb;r.profile=QualityProfile::Balanced;r.encoder.kind=EncoderKind::Bc7DirectXTex;
    let make=|sha,encoder| ExternalBc7Compilation{image:raw(&r),encoder,encoder_build_sha256:sha,blocks:3,quality:Vec::new()};
    assert!(CompiledTextureArtifact::seal_external(r.clone(),make([7;32],DIRECTXTEX_BC7_ENCODER_ID),B).is_ok());
    assert!(CompiledTextureArtifact::seal_external(r.clone(),make([8;32],DIRECTXTEX_BC7_ENCODER_ID),B).is_err());
    assert!(CompiledTextureArtifact::seal_external(r.clone(),make([7;32],BC7_REFERENCE_ENCODER_ID),B).is_err());
}
#[test]
fn tx4a_real_bc45_and_alpha_payload_preservation(){
    use SampleEncoding as E;use TextureFormat as F;
    for normal in [false,true] {
        let input=PreparedImage{identity:"ab".repeat(32),interpretation:TextureInterpretation::Data,
            levels:vec![PreparedMip{width:4,height:4,pixels:Arc::new((0..16).map(|i|if normal {[0.5,0.5,1.0,1.0]}else{[i as f32/15.0,0.0,0.0,1.0]}).collect())}]};
        let chain=compile_semantic_mips(&input,if normal{MipPolicy::NormalXyPositiveZ}else{MipPolicy::ScalarData},
            MipBudget{max_pixel_bytes:65536,max_sample_visits:65536},||false).unwrap();
        let encoding=if normal{E::NormalXyUnorm}else{E::ScalarData};
        let typed=compile_typed_image(&chain.image,EncodeRequest{format:if normal{F::Rg8Unorm}else{F::R8Unorm},encoding,scalar_channel:0},B.max_tight,B.max_copy).unwrap();
        let format=if normal{F::Bc5Unorm}else{F::Bc4Unorm};
        let compiled=compile_bc45(&typed,format,BlockBudget{max_tight:B.max_tight,max_copy:B.max_copy,max_channel_blocks:100},||false).unwrap();
        assert_eq!(compiled.encoder,ENCODER_ID);
        let mut r=request();r.prepared_identity=compiled.image.header.source_identity;r.dependencies.clear();
        r.profile=QualityProfile::Balanced;r.format=format;r.encoding=encoding;r.encoder.kind=EncoderKind::Bc45Reference;
        r.semantic=if normal{Semantic::NormalTs}else{Semantic::Roughness};r.mip=if normal{MipRecipe::NormalXyPositiveZ}else{MipRecipe::ScalarData};
        let a=CompiledTextureArtifact::seal(r.clone(),compiled.image,r.encoder,B).unwrap();
        assert_eq!(a.payload().len(),if normal{48}else{24});
        validate_artifact(&r,a.descriptor(),a.payload(),B).unwrap();
    }
    let r=request();let mut img=raw(&r);img.payload[3]=254;
    let a=CompiledTextureArtifact::seal(r.clone(),img,r.encoder,B).unwrap();
    assert_eq!(a.payload()[3],254); // None is semantic metadata, no alpha rewrite.
}

#[test]
fn s165_physical_fp32_artifact_and_dds_fail_closed(){
    use rw_material_contracts::physical_field::PhysicalField as P;
    use rw_kernel_gpu::compiled_texture_dds::{encode_dds,decode_dds};
    let mut r=request();r.width=2;r.height=1;r.semantic=Semantic::ScalarData;r.profile=QualityProfile::Exact;r.format=TextureFormat::R32Float;r.encoding=SampleEncoding::ScalarData;r.mip=MipRecipe::Physical(P::CoatIor);
    let src=PreparedImage{identity:"ab".repeat(32),interpretation:TextureInterpretation::Data,levels:vec![PreparedMip{width:2,height:1,pixels:Arc::new(vec![[1.25,0.0,0.0,1.0],[2.75,0.0,0.0,1.0]])}]};
    let chain=compile_semantic_mips(&src,MipPolicy::Physical(P::CoatIor),MipBudget{max_pixel_bytes:4096,max_sample_visits:4096},||false).unwrap();
    assert!(compile_typed_image(&chain.image,EncodeRequest{format:r.format,encoding:r.encoding,scalar_channel:0},B.max_tight,B.max_copy).is_err());
    let img=compile_physical_typed_image(&chain.image,P::CoatIor,B.max_tight,B.max_copy).unwrap();r.prepared_identity=img.header.source_identity;
    let a=CompiledTextureArtifact::seal(r.clone(),img,r.encoder,B).unwrap();
    assert_eq!(a.payload().chunks_exact(4).map(|p|f32::from_le_bytes(p.try_into().unwrap())).collect::<Vec<_>>(),vec![1.25,2.75,2.0]);
    let d=encode_dds(&a).unwrap();let mut bytes=d.header.to_vec();bytes.extend_from_slice(d.payload);
    let copy=decode_dds(r.clone(),bytes,&d.sidecar_json,B).unwrap();assert_eq!(copy.payload(),a.payload());
    let mut wrong=r.clone();wrong.mip=MipRecipe::Physical(P::ThinFilmIor);assert_ne!(wrong.compile_key().unwrap(),r.compile_key().unwrap());
    let mut wrong=r.clone();wrong.mip=MipRecipe::ScalarData;let mut desc=a.descriptor().clone();desc.compile_key=wrong.compile_key().unwrap();assert!(validate_artifact(&wrong,&desc,a.payload(),B).is_err());
    let mut bad=a.payload().to_vec();bad[..4].copy_from_slice(&0.0f32.to_le_bytes());let mut desc=a.descriptor().clone();desc.payload_sha256=sha256(&bad);assert!(validate_artifact(&r,&desc,&bad,B).is_err());
    let mut wrong=r.clone();wrong.format=TextureFormat::R8Unorm;wrong.profile=QualityProfile::High;assert!(wrong.compile_key().is_err());
    assert!(rw_kernel_gpu::compiled_texture_staging::NativeArtifactStage::new(&a,B).is_err());
}
