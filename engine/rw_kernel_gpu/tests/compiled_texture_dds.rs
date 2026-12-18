use rw_kernel_gpu::compiled_texture::*;
use rw_kernel_gpu::compiled_texture_dds::*;
use rw_kernel_gpu::typed_texture::*;
const B:ArtifactBudget=ArtifactBudget{max_tight:65536,max_copy:65536};
fn request(f:TextureFormat,w:u32,h:u32)->CompileRequest {
    use TextureFormat as F;use SampleEncoding as E;
    let (semantic,encoding,mip)=match f {
        F::R8Unorm|F::R16Unorm|F::R16Float|F::R32Float|F::Bc4Unorm=>(Semantic::Roughness,E::ScalarData,MipRecipe::ScalarData),
        F::Rg8Unorm|F::Rg16Unorm|F::Bc5Unorm=>(Semantic::NormalTs,E::NormalXyUnorm,MipRecipe::NormalXyPositiveZ),
        F::Rgba8Srgb|F::Bc7Srgb=>(Semantic::BaseColor,E::SrgbColor,MipRecipe::LinearColor),
        _=>(Semantic::BaseColor,E::LinearColor,MipRecipe::LinearColor),
    };
    let kind=match f {F::Bc4Unorm|F::Bc5Unorm=>EncoderKind::Bc45Reference,F::Bc7Unorm|F::Bc7Srgb=>EncoderKind::Bc7Reference,_=>EncoderKind::Typed};
    CompileRequest{source_content_sha256:[1;32],source_descriptor_sha256:[2;32],prepared_identity:[3;32],preparation_sha256:[4;32],channel_schema_sha256:[5;32],compiler_build_sha256:[6;32],dependencies:vec![],width:w,height:h,semantic,alpha:AlphaPolicy::None,mip,profile:QualityProfile::Balanced,format:f,encoding,scalar_channel:0,encoder:EncoderIdentity{kind,build_sha256:[7;32]}}
}
fn artifact(r:CompileRequest)->CompiledTextureArtifact {
    let l=plan_layout(r.format,r.width,r.height,B.max_tight,B.max_copy).unwrap();
    let mut p=vec![0;l.tight_bytes as usize];
    if matches!(r.format,TextureFormat::Bc7Unorm|TextureFormat::Bc7Srgb){for b in p.chunks_exact_mut(16){b[0]=0x40;}}
    else if !matches!(r.format,TextureFormat::R16Float|TextureFormat::R32Float|TextureFormat::Rgba16Float|TextureFormat::Rgba32Float){for (i,b) in p.iter_mut().enumerate(){*b=(i%251) as u8;}}
    let image=TypedImage{header:TextureHeader{version:CARRIER_VERSION,struct_size:72,format:r.format as u32,encoding:r.encoding as u32,width:r.width,height:r.height,mip_count:l.mips.len() as u32,reserved:0,payload_bytes:l.tight_bytes,source_identity:r.prepared_identity},mips:l.mips,payload:p};
    let e=r.encoder;CompiledTextureArtifact::seal(r,image,e,B).unwrap()
}
fn pair(a:&CompiledTextureArtifact)->(Vec<u8>,Vec<u8>){let v=encode_dds(a).unwrap();assert_eq!(v.payload.as_ptr(),a.payload().as_ptr());let mut d=v.header.to_vec();d.extend_from_slice(v.payload);(d,v.sidecar_json)}
fn hex(b:&[u8])->String{b.iter().map(|x|format!("{x:02x}")).collect::<Vec<_>>().join("")}
#[test]
fn tx4b_all_formats_golden_roundtrip(){
    let fixture:serde_json::Value=serde_json::from_str(include_str!("../contracts/texture/dds_golden_v1.json")).unwrap();
    let cases=fixture["cases"].as_array().unwrap();assert_eq!(cases.len(),38);
    for c in cases {
        let f=TextureFormat::from_raw(c["format"].as_u64().unwrap() as u32).unwrap();
        let r=request(f,c["width"].as_u64().unwrap() as u32,c["height"].as_u64().unwrap() as u32);
        let a=artifact(r.clone());let(d,s)=pair(&a);
        assert_eq!(dxgi_format(f) as u64,c["dxgi"].as_u64().unwrap());
        assert_eq!(hex(&d[..148]),c["headerHex"].as_str().unwrap());assert_eq!(a.payload().len() as u64,c["payloadBytes"].as_u64().unwrap());
        let ptr=d.as_ptr();let loaded=decode_dds(r,d,&s,B).unwrap();assert_eq!(loaded.payload().as_ptr(),ptr);
        assert_eq!(a.payload(),loaded.payload());assert_eq!(a.descriptor(),loaded.descriptor());assert_eq!(pair(&a),pair(&loaded));
    }
}
#[test]
fn tx4b_every_header_byte_and_size_rejected(){
    let r=request(TextureFormat::Bc7Srgb,12,8);let a=artifact(r.clone());let(d,s)=pair(&a);
    for i in 0..DDS_HEADER_BYTES {let mut x=d.clone();x[i]^=1;assert!(decode_dds(r.clone(),x,&s,B).is_err(),"header byte {i}");}
    for n in [0,4,127,147,d.len()-1] {assert!(decode_dds(r.clone(),d[..n].to_vec(),&s,B).is_err());}
    let mut x=d.clone();x.push(0);assert!(decode_dds(r,x,&s,B).is_err());
}
#[test]
fn tx4b_sidecar_and_payload_integrity(){
    let r=request(TextureFormat::Rgba8Srgb,7,5);let a=artifact(r.clone());let(d,s)=pair(&a);
    let mut x=d.clone();x[148]^=1;assert!(decode_dds(r.clone(),x,&s,B).is_err());
    let v:serde_json::Value=serde_json::from_slice(&s).unwrap();
    for k in v.as_object().unwrap().keys(){let mut x=v.clone();x.as_object_mut().unwrap().remove(k);assert!(decode_dds(r.clone(),d.clone(),&serde_json::to_vec(&x).unwrap(),B).is_err(),"missing {k}");}
    for k in ["compileKey","canonicalRequestHex","ddsSha256","payloadSha256","encoderBuildSha256","preparedIdentity"]{let mut x=v.clone();x[k]=serde_json::json!("bad");assert!(decode_dds(r.clone(),d.clone(),&serde_json::to_vec(&x).unwrap(),B).is_err());}
    let mut x=v.clone();x["mips"][1]["offset"]=serde_json::json!(0);assert!(decode_dds(r.clone(),d.clone(),&serde_json::to_vec(&x).unwrap(),B).is_err());
    let mut x=v.clone();x["unknown"]=serde_json::json!(1);assert!(decode_dds(r.clone(),d.clone(),&serde_json::to_vec(&x).unwrap(),B).is_err());
    let dup=format!("{{\"contract\":\"rw.texture.ddsArtifact/1\",{}",std::str::from_utf8(&s).unwrap().trim_start_matches('{'));
    assert!(decode_dds(r.clone(),d.clone(),dup.as_bytes(),B).is_err());
    assert!(decode_dds(r.clone(),d.clone(),&vec![b' ';MAX_SIDECAR_BYTES+1],B).is_err());
    let mut reordered=r.clone();reordered.source_content_sha256[0]^=1;assert!(decode_dds(reordered,d.clone(),&s,B).is_err());
    assert!(decode_dds(r,d,&s,ArtifactBudget{max_tight:1,max_copy:65536}).is_err());
}
#[test]
fn tx4b_alpha_metadata_and_physical_semantics(){
    let mut r=request(TextureFormat::Bc7Srgb,12,8);r.alpha=AlphaPolicy::Cutout;r.mip=MipRecipe::CutoutColor{threshold:0.5};
    let a=artifact(r.clone());let(d,s)=pair(&a);assert_eq!(&d[144..148],&1u32.to_le_bytes());assert!(decode_dds(r,d,&s,B).is_ok());
    let mut r=request(TextureFormat::Rgba8Unorm,7,5);r.alpha=AlphaPolicy::Data;r.semantic=Semantic::PackedData;r.encoding=SampleEncoding::RgbaData;r.mip=MipRecipe::PackedData;
    let a=artifact(r.clone());let(d,s)=pair(&a);assert_eq!(&d[144..148],&4u32.to_le_bytes());assert!(decode_dds(r,d,&s,B).is_ok());
    let mut r=request(TextureFormat::R16Unorm,7,5);r.semantic=Semantic::Height;r.mip=MipRecipe::HeightNormalized{min_mm:-2.0,max_mm:4.0};
    let a=artifact(r.clone());let(d,s)=pair(&a);let mut other=r.clone();other.mip=MipRecipe::HeightNormalized{min_mm:-2.0,max_mm:5.0};assert!(decode_dds(other,d.clone(),&s,B).is_err());assert!(decode_dds(r,d,&s,B).is_ok());
}
#[test]
fn tx4b_rehashed_invalid_bc7_still_rejected(){
    let r=request(TextureFormat::Bc7Unorm,12,8);let a=artifact(r.clone());let(mut d,s)=pair(&a);d[148]=0;
    let mut v:serde_json::Value=serde_json::from_slice(&s).unwrap();v["ddsSha256"]=serde_json::json!(hex(&sha256(&d)));v["payloadSha256"]=serde_json::json!(hex(&sha256(&d[148..])));
    assert_eq!(decode_dds(r,d,&serde_json::to_vec(&v).unwrap(),B).unwrap_err(),"RW_TX_ARTIFACT_BC7_MODE_INVALID");
}
