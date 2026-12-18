//! Sealed Generator output -> common prepared image; exact and explicit material projections.
//! No texture resource, PNG or authoring write; renderer admission remains separate.
use super::{check, digest_tuple, hex, inc, policy, stage, unhex, CompileOutput, CompileSettings,
    CompilerError, CompilerLimits, Result, TextureCompilerService};
use rw_kernel_gpu::{compiled_texture::{sha256, AlphaPolicy, CompileRequest, EncoderKind, Hash256, MipRecipe, Semantic},
    typed_texture::{ExternalBc7Codec, SampleEncoding}};
use rw_material_system::{contracts::prepared::{PreparedImage, PreparedMip, TextureInterpretation},
    semantic_mips::{semantic_mip_identity, MipBudget}};
use std::{sync::Arc, time::Instant};
use rw_texture_engine::{AdmittedFields, FieldLease};
use sha2::{Digest, Sha256};

const PREPARATION: &str = "rw.texture.nativeFieldPreparation/1";

fn validate_settings(field: &FieldLease, s: CompileSettings, build: Hash256) -> Result<()> {
    use Semantic as S;
    use AlphaPolicy as A;
    if matches!(s.mip,MipRecipe::Physical(_)){return Err(CompilerError::Invalid("RW_TX_PHYSICAL_EXPLICIT_SOURCE_REQUIRED"));}
    // First POC: exact named semantic roles only. No implicit swizzle, mask
    // conversion, dropped packed channels or inferred height units.
    let semantic = match field.semantic() {
        "baseColor" => S::BaseColor, "color" | "colorAlpha" => S::Color,
        "emissionColor" => S::EmissionColor, "roughness" => S::Roughness,
        "metalness" => S::Metalness, "coat" => S::CoatWeight,
        "ao" => S::AmbientOcclusion, "mask" => S::Mask, "data" => S::ScalarData,
        "height" if s.semantic == S::HeightBounds => S::HeightBounds,
        "height" => S::Height, "normalTS" => S::NormalTs,
        _ => return Err(CompilerError::Invalid("RW_TX_NATIVE_FIELD_UNSUPPORTED")),
    };
    if s.semantic != semantic || s.scalar_channel != 0
        || s.canonical_normal_positive_y != (semantic == S::NormalTs)
        || (field.field_type() == "F.color4" && !matches!(s.alpha,A::Straight|A::Cutout))
        || (field.field_type() != "F.color4" && s.alpha != A::None) {
        return Err(CompilerError::Invalid("RW_TX_NATIVE_FIELD_SEMANTICS"));
    }
    if matches!(semantic,S::Height|S::HeightBounds) {
        let range = field.height_range().ok_or(CompilerError::Invalid("RW_TX_NATIVE_FIELD_HEIGHT_RANGE"))?;
        let (min,max) = match s.mip {
            MipRecipe::HeightNormalized{min_mm,max_mm} | MipRecipe::HeightBounds{min_mm,max_mm} => (min_mm,max_mm),
            _ => return Err(CompilerError::Invalid("RW_TX_NATIVE_FIELD_HEIGHT_RANGE")),
        };
        if min != f64::from(range.min_mm) || max != f64::from(range.max_mm) {
            return Err(CompilerError::Invalid("RW_TX_NATIVE_FIELD_HEIGHT_RANGE"));
        }
    }
    if s.encoder.kind != EncoderKind::Bc7DirectXTex && s.encoder.build_sha256 != build {
        return Err(CompilerError::Invalid("RW_TX_SERVICE_BUILD_IDENTITY"));
    }
    Ok(())
}

/// Canonical base representation required by the existing semantic mip engine.
/// Color remains linear; scalar is replicated (PNG grayscale convention);
/// normal storage becomes normalized [0,1] XYZ, without 8-bit quantization.
fn base_pixel(field: &FieldLease, p: [f32;4]) -> Result<[f32;4]> {
    Ok(match field.field_type() {
        "F.float" | "F.mask" => [p[0],p[0],p[0],1.0],
        "F.color3" => [p[0],p[1],p[2],1.0],
        "F.color4" => p,
        "F.normalTS" => {
            canonical_normal_pixel(p,false)?
        }
        _ => return Err(CompilerError::Invalid("RW_TX_NATIVE_FIELD_UNSUPPORTED")),
    })
}

/// Shared signed tangent-normal to semantic mip base conversion. Existing
/// direct HIGH remains unchanged; composed fields require +Z for BC5 parity.
pub(super) fn canonical_normal_pixel(p:[f32;4],upper_only:bool)->Result<[f32;4]>{
    let n=[f64::from(p[0]),f64::from(p[1]),f64::from(p[2])];
    let len=n[0].hypot(n[1]).hypot(n[2]);
    if !len.is_finite()||len==0.0||(upper_only&&n[2]<0.){return Err(CompilerError::Invalid("RW_TX_NATIVE_FIELD_NORMAL"));}
    let rgb=n.map(|v|((v/len+1.0)*0.5) as f32);Ok([rgb[0],rgb[1],rgb[2],1.0])
}

/// Borrow the entire admitted set so descriptor and pixels cannot be mixed
/// between different jobs. Pixel-phase cap includes retained source buffers plus
/// existing semantic mip upper bound. Packer/CAS limits remain separate.
pub(super) fn prepare(fields:&AdmittedFields,output:&str,s:CompileSettings,build:Hash256,l:CompilerLimits,
    pixel_budget:u64,projection:Option<(&str,&str)>,cancel:&mut impl FnMut()->bool)->Result<(CompileRequest,PreparedImage,MipBudget)> {
    check(cancel)?;
    let field=fields.fields().iter().find(|f| f.id()==output).ok_or(CompilerError::Invalid("RW_TX_NATIVE_FIELD_OUTPUT"))?;
    if let Some((input,channels))=projection {
        if input=="rw.generator.alpha/1"{
            if channels!="a"||!rw_material_system::material_ir::FieldProjection::Alpha.admits(field.semantic(),field.declared_encoding(),field.field_type())||
                s!=super::material_fields::normalized_material_settings(Semantic::ScalarData,false,0,s.profile,build).map_err(CompilerError::Invalid)?{
                return Err(CompilerError::Invalid("RW_TX_NATIVE_FIELD_ALPHA_PROJECTION"));
            }
        }else{super::material_fields::validate_lane(field.semantic(),field.declared_encoding(),field.field_type(),input,channels,s,build)?;}
    } else { validate_settings(field,s,build)?; }
    let [w,h]=fields.dimensions();
    let width=u32::try_from(w).map_err(|_|CompilerError::Invalid("RW_TX_NATIVE_FIELD_EXTENT"))?;
    let height=u32::try_from(h).map_err(|_|CompilerError::Invalid("RW_TX_NATIVE_FIELD_EXTENT"))?;
    let count=w.checked_mul(h).filter(|n|*n!=0 && *n==field.pixels().len()).ok_or(CompilerError::Invalid("RW_TX_NATIVE_FIELD_EXTENT"))?;
    let bytes=count.checked_mul(16).ok_or(CompilerError::Invalid("RW_TX_NATIVE_FIELD_BUDGET"))?;
    let available=pixel_budget.min(l.mip.max_pixel_bytes).checked_sub(fields.retained_bytes()).ok_or(CompilerError::Invalid("RW_TX_NATIVE_FIELD_BUDGET"))?;
    let visits=l.mip.max_sample_visits.checked_sub(count as u64).ok_or(CompilerError::Invalid("RW_TX_NATIVE_FIELD_BUDGET"))?;
    let mip_budget=MipBudget{max_pixel_bytes:available,max_sample_visits:visits};
    stage(rw_material_system::semantic_mips::plan_semantic_mips(width,height,policy(s.mip),mip_budget))?;
    if bytes>l.max_decode_bytes {return Err(CompilerError::Invalid("RW_TX_NATIVE_FIELD_BUDGET"));}
    let range=field.height_range().map(|r|[r.min_mm.to_bits(),r.max_mm.to_bits()]);
    let descriptor=digest_tuple(b"rw.texture.nativeFieldDescriptor/1\0",(
        fields.identity().scheme,&fields.identity().recipe_sha256,&fields.identity().generation_sha256,
        field.id(),field.semantic(),field.field_type(),field.declared_encoding(),width,height,
        fields.tile_mm().map(f32::to_bits),fields.wraps(),fields.profile(),range))?;
    let descriptor=if let Some((input,channels))=projection {
        digest_tuple(b"rw.texture.materialFieldProjection/2\0",(field.execution_key(),input,channels))?
    }else{descriptor};
    let preparation=digest_tuple(b"rw.texture.nativeFieldPreparation/1\0",(PREPARATION,sha256(include_bytes!("native_field.rs")),field.field_type(),s.canonical_normal_positive_y))?;
    let channel=digest_tuple(b"rw.texture.nativeFieldChannels/1\0",(field.field_type(),s.semantic as u8,s.alpha as u8,s.encoding as u32,s.scalar_channel))?;
    let mut pixels=Vec::new();
    pixels.try_reserve_exact(count).map_err(|_|CompilerError::Invalid("RW_TX_NATIVE_FIELD_ALLOCATION"))?;
    // Reject unexpected allocator capacity before filling. Current mip planner
    // estimates pixel payload, not allocator or metadata overhead.
    if pixels.capacity()!=count {return Err(CompilerError::Invalid("RW_TX_NATIVE_FIELD_ALLOCATION"));}
    let mut hasher=Sha256::new();hasher.update(b"rw.texture.nativeFieldPreparedPixels/1\0");
    for row in field.pixels().chunks_exact(w) {
        check(cancel)?;
        for &p in row {
            if s.encoding==SampleEncoding::NormalXyUnorm && p[2]<0.0 {return Err(CompilerError::Invalid("RW_TX_NATIVE_FIELD_NORMAL_HEMISPHERE"));}
            let p=if projection.is_some() {
                match field.field_type() {
                    "F.vec3" => [p[0],p[1],p[2],1.0], // explicit scalar_channel in the shared packer
                    "F.color4" if projection==Some(("rw.generator.alpha/1","a")) => [p[3],p[3],p[3],1.0], // scalar data, not coverage or color alpha
                    "F.color4" => [p[0],p[1],p[2],1.0], // explicit RGB projection
                    _ => base_pixel(field,p)?,
                }
            } else { base_pixel(field,p)? };
            let mut raw=[0u8;16];
            for (lane,v) in raw.chunks_exact_mut(4).zip(p) {lane.copy_from_slice(&v.to_le_bytes());}
            hasher.update(raw);
            pixels.push(p);
        }
    }
    check(cancel)?;
    let source:Hash256=hasher.finalize().into();
    finish_prepared(width,height,pixels,FieldIdentity{source,descriptor,preparation,channel},s,build,mip_budget)
}

pub(super) struct FieldIdentity {pub source:Hash256,pub descriptor:Hash256,pub preparation:Hash256,pub channel:Hash256}
/// Shared endpoint for exact Generator projections and evaluated F-composition.
/// Caller has already admitted pixels and their budget; only the compiler can
/// turn this representation into a sealed CAS artifact.
pub(super) fn finish_prepared(width:u32,height:u32,pixels:Vec<[f32;4]>,identity:FieldIdentity,s:CompileSettings,build:Hash256,mip_budget:MipBudget)->Result<(CompileRequest,PreparedImage,MipBudget)> {
    let FieldIdentity{source,descriptor,preparation,channel}=identity;
    let base_id=hex(digest_tuple(b"rw.texture.nativeFieldBase/1\0",(source,descriptor,preparation))?);
    let prepared=unhex(&stage(semantic_mip_identity(&base_id,policy(s.mip),width,height))?)?;
    let r=CompileRequest{source_content_sha256:source,source_descriptor_sha256:descriptor,prepared_identity:prepared,
        preparation_sha256:preparation,channel_schema_sha256:channel,compiler_build_sha256:build,dependencies:vec![],
        width,height,semantic:s.semantic,alpha:s.alpha,mip:s.mip,profile:s.profile,format:s.format,encoding:s.encoding,
        scalar_channel:s.scalar_channel,encoder:s.encoder};
    stage(r.compile_key())?;
    let interpretation=if matches!(s.encoding,SampleEncoding::LinearColor|SampleEncoding::SrgbColor){TextureInterpretation::LinearColor}else{TextureInterpretation::Data};
    Ok((r,PreparedImage{identity:base_id,interpretation,levels:vec![PreparedMip{width,height,pixels:Arc::new(pixels)}]},mip_budget))
}

impl TextureCompilerService {
    /// Reuse the ordinary direct material-lane projection from a sealed field
    /// lease. Mapping is deliberately not part of artifact identity.
    pub(super) fn compile_admitted_material_lane(&self,fields:&AdmittedFields,output:&str,input:&str,channels:&str,settings:CompileSettings,
        pixel_budget:u64,mut cancel:impl FnMut()->bool)->Result<CompileOutput>{
        inc(&self.stats.calls);let start=Instant::now();
        let result=(||{let (r,src,budget)=prepare(fields,output,settings,self.build,self.limits,pixel_budget,Some((input,channels)),&mut cancel)?;
            self.compile_cached(&r,None,&mut cancel,start,|cancel|self.compile_prepared(r.clone(),src,budget,None,cancel))})();
        match &result {Err(CompilerError::Cancelled)=>inc(&self.stats.cancelled),Err(_)=>inc(&self.stats.failed),Ok(_)=>{}}result
    }
    /// Native-only isolated POC. Same compiler/CAS as encoded sources, distinct
    /// key namespace. No permission token: Host still owns source authorization.
    /// A hit requires an admitted set and canonical preparation; no warm-path
    /// optimization or aggregate cross-job reservation claimed here.
    pub fn compile_native_field(&self,fields:&AdmittedFields,output:&str,settings:CompileSettings,
        pixel_budget:u64,codec:Option<&ExternalBc7Codec<'_>>,mut cancel:impl FnMut()->bool)->Result<CompileOutput>{
        inc(&self.stats.calls);
        let start=Instant::now();
        let result=(|| {
            let (r,src,budget)=prepare(fields,output,settings,self.build,self.limits,pixel_budget,None,&mut cancel)?;
            self.compile_cached(&r,codec,&mut cancel,start,|cancel|self.compile_prepared(r.clone(),src,budget,codec,cancel))
        })();
        match &result {Err(CompilerError::Cancelled)=>inc(&self.stats.cancelled),Err(_)=>inc(&self.stats.failed),Ok(_)=>{}}
        result
    }
}
