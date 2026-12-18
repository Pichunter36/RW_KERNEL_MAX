//! TX.5B.2b: explicit, transient published Base Color preview. No document edits.
use rw_kernel_gpu::{compiled_texture::{sha256,ArtifactBudget},compiled_texture_cas::TextureCas};
#[cfg(test)]
use rw_kernel_gpu::{compiled_texture::{AlphaPolicy,EncoderIdentity,EncoderKind,MipRecipe,QualityProfile,Semantic},compiled_texture_ffi::NativeStageBudget,typed_texture::{SampleEncoding,TextureFormat}};
use rw_material_system::semantic_mips::MipBudget;
#[cfg(test)]
use rw_material_system::{revision_binding::RevisionTextureBinding,resources::TextureResourceProvider};
use rw_texture_compiler::{CompilerLimits,TextureCompilerService};
#[cfg(test)]
use rw_texture_compiler::{CompileOutput,CompileSettings};
#[cfg(test)]
use serde::Deserialize;
use std::{path::Path,sync::{Arc,Mutex,OnceLock}};

#[cfg(test)]
#[derive(Clone,Copy,Debug,Deserialize)]
#[serde(rename_all="UPPERCASE")]
pub(crate) enum PublishedPreviewProfile { High, Balanced }
#[cfg(test)]
const MAX_EXTENT:u32=2048;
#[cfg(test)]
const ARTIFACT:ArtifactBudget=ArtifactBudget{max_tight:32*1024*1024,max_copy:40*1024*1024};
#[cfg(test)]
pub(crate) const NATIVE_BUDGET:NativeStageBudget=NativeStageBudget{carrier:ARTIFACT,max_texture_allocation:48*1024*1024,max_upload_allocation:48*1024*1024};
// One service for the explicit preview and the typed material candidate.
// Preview retains its own 2048/24 MiB admission; full material compilation
// requires separately planned budgets, including XYZ normal variance arrays.
fn limits()->CompilerLimits{CompilerLimits{max_encoded_bytes:80*1024*1024,max_decode_bytes:512*1024*1024,mip:MipBudget{max_pixel_bytes:768*1024*1024,max_sample_visits:300*1024*1024},artifact:ArtifactBudget{max_tight:96*1024*1024,max_copy:100*1024*1024},max_intermediate_tight:96*1024*1024,max_intermediate_copy:100*1024*1024,max_channel_blocks:3_000_000,max_bc7_blocks:1_500_000,max_external_decoded_mip:0,max_inflight_keys:1}}
// Content fingerprint of compilation inputs only, independent of application/doc/UI builds.
pub(crate) fn build()->[u8;32]{
    static BUILD:OnceLock<[u8;32]>=OnceLock::new();
    *BUILD.get_or_init(||{
        let parts:&[&[u8]]=&[
            b"rw.texture.compiler.host/2",include_bytes!("../../engine/rw_texture_compiler/src/lib.rs"),
            include_bytes!("../../engine/rw_texture_compiler/src/execution_poc.rs"),include_bytes!("../../engine/rw_texture_compiler/src/native_field.rs"),include_bytes!("../../engine/rw_texture_compiler/src/material_fields.rs"),
            include_bytes!("../../engine/rw_texture_compiler/src/fixed_material.rs"),
            include_bytes!("../../engine/rw_material_system/src/texture.rs"),include_bytes!("../../engine/rw_material_system/src/resources.rs"),
            include_bytes!("../../engine/rw_material_system/src/semantic_mips.rs"),include_bytes!("../../engine/rw_material_system/src/revision_binding.rs"),
            include_bytes!("../../engine/rw_material_system/src/prepare.rs"),include_bytes!("../../engine/rw_material_system/src/lib.rs"),
            include_bytes!("../../engine/rw_kernel_gpu/src/typed_texture.rs"),include_bytes!("../../engine/rw_kernel_gpu/src/typed_texture_bc.rs"),
            include_bytes!("../../engine/rw_kernel_gpu/src/typed_texture_bc7.rs"),include_bytes!("../../engine/rw_kernel_gpu/src/typed_texture_formats.generated.rs"),
            include_bytes!("../../engine/rw_kernel_gpu/src/compiled_texture.rs"),include_bytes!("../../engine/rw_kernel_gpu/src/compiled_texture_dds.rs"),
        ];
        let mut bytes=Vec::new();for p in parts{bytes.extend_from_slice(&(p.len() as u64).to_le_bytes());bytes.extend_from_slice(p);}sha256(&bytes)
    })
}
#[cfg(test)]
fn settings(profile:PublishedPreviewProfile)->CompileSettings{
    let (profile,format,kind)=match profile{PublishedPreviewProfile::High=>(QualityProfile::High,TextureFormat::Rgba8Srgb,EncoderKind::Typed),PublishedPreviewProfile::Balanced=>(QualityProfile::Balanced,TextureFormat::Bc7Srgb,EncoderKind::Bc7Reference)};
    CompileSettings{semantic:Semantic::BaseColor,alpha:AlphaPolicy::None,mip:MipRecipe::LinearColor,profile,format,encoding:SampleEncoding::SrgbColor,scalar_channel:0,encoder:EncoderIdentity{kind,build_sha256:build()},canonical_normal_positive_y:false}
}
#[cfg(test)]
pub(crate) fn admit(binding:&RevisionTextureBinding,profile:PublishedPreviewProfile)->Result<[f32;2],String>{
    binding.descriptor().map_err(|e|format!("{}: {}",e.code,e.message))?;
    if binding.reference.accepted_revision!=1||binding.input!="base_color"||!matches!(binding.semantic.as_str(),"baseColor"|"color")||binding.encoding!="srgb8.rgb"||binding.channels!="rgb"||binding.width>MAX_EXTENT||binding.height>MAX_EXTENT||!binding.repeat_size_mm.iter().all(|v|(1.0..=10000.0).contains(v)) {return Err("RW_TX_PUBLISHED_PREVIEW_SCOPE".into());}
    if matches!(profile,PublishedPreviewProfile::Balanced)&&(binding.width%4!=0||binding.height%4!=0){return Err("RW_TX_PUBLISHED_PREVIEW_BC_EXTENT".into());}
    Ok(binding.repeat_size_mm.map(|v|v as f32))
}
pub(crate) fn open(root:&Path)->Result<TextureCompilerService,String>{let cas=TextureCas::open(root).map_err(|e|format!("RW_TX_PREVIEW_CAS:{e:?}"))?;TextureCompilerService::new(cas,build(),limits()).map_err(|e|format!("RW_TX_PREVIEW_COMPILER:{e:?}"))}
// One app-local root selected by host, one service per process. No registry or GPU ownership.
pub(crate) fn service(root:&Path)->Result<Arc<TextureCompilerService>,String>{
    static SERVICE:OnceLock<Mutex<Option<(std::path::PathBuf,Arc<TextureCompilerService>)>>>=OnceLock::new();
    let mut slot=SERVICE.get_or_init(||Mutex::new(None)).lock().map_err(|_|"RW_TX_PREVIEW_COMPILER_LOCK")?;
    if let Some((path,c))=&*slot {if path!=root{return Err("RW_TX_PREVIEW_CAS_ROOT_CHANGED".into());}return Ok(Arc::clone(c));}
    let c=Arc::new(open(root)?);*slot=Some((root.to_path_buf(),Arc::clone(&c)));Ok(c)
}
#[cfg(test)]
pub(crate) fn compile(c:&TextureCompilerService,provider:&dyn TextureResourceProvider,binding:&RevisionTextureBinding,profile:PublishedPreviewProfile)->Result<CompileOutput,String>{
    admit(binding,profile)?;
    c.compile(provider,&binding.reference,settings(profile),None,||false).map_err(|e|format!("RW_TX_PUBLISHED_PREVIEW_COMPILE:{e:?}"))
}
#[cfg(test)]
mod tests{
    use super::*;
    fn binding()->RevisionTextureBinding{serde_json::from_value(serde_json::json!({"contract":"rw.material.textureReference/0.1","reference":{"scope":"SELF","resourceUid":format!("res_ptimg_{}","a".repeat(64)),"acceptedRevision":1},"contentHash":format!("sha256:{}","b".repeat(64)),"pngSha256":format!("sha256:{}","c".repeat(64)),"input":"base_color","semantic":"baseColor","encoding":"srgb8.rgb","channels":"rgb","width":2048,"height":2048,"repeatSizeMm":[100.0,50.0]})).unwrap()}
    #[test]fn tx5b2b_preview_admission(){let mut b=binding();assert_eq!(admit(&b,PublishedPreviewProfile::Balanced).unwrap(),[100.,50.]);b.width=7;assert!(admit(&b,PublishedPreviewProfile::High).is_ok());assert!(admit(&b,PublishedPreviewProfile::Balanced).is_err());b.width=4096;assert!(admit(&b,PublishedPreviewProfile::High).is_err());b.width=64;b.repeat_size_mm=[0.5,50.];assert!(admit(&b,PublishedPreviewProfile::High).is_err());b.repeat_size_mm=[100.,50.];b.semantic="colorAlpha".into();b.encoding="srgb8.rgba".into();assert!(admit(&b,PublishedPreviewProfile::High).is_err());}
    #[test]fn tx5b2b_preview_profiles(){let h=settings(PublishedPreviewProfile::High);let b=settings(PublishedPreviewProfile::Balanced);assert_eq!(h.format,TextureFormat::Rgba8Srgb);assert_eq!(b.format,TextureFormat::Bc7Srgb);assert_eq!(h.encoder.kind,EncoderKind::Typed);assert_eq!(b.encoder.kind,EncoderKind::Bc7Reference);assert_eq!(h.encoder.build_sha256,b.encoder.build_sha256);assert_ne!(h.encoder.build_sha256,[0;32]);}
}
