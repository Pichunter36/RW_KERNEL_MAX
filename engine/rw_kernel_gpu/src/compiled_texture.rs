//! TX.4A: canonical compilation identity and validated, owned typed artifact.
//! No file IO, cache lookup, permission checks, decoder, or GPU allocation.
use crate::typed_texture::{plan_layout, validate_carrier, MipLayout, SampleEncoding,
    TextureFormat, TextureHeader, TextureResult, TypedImage, ENCODER_ID,
    BC7_REFERENCE_ENCODER_ID, DIRECTXTEX_BC7_ENCODER_ID, CARRIER_VERSION};
use sha2::{Digest, Sha256};
use rw_material_contracts::physical_field::PhysicalField;

pub type Hash256 = [u8; 32];
pub const COMPILE_DOMAIN: &[u8] = b"rw.texture.compile/1\0";
pub const DESCRIPTOR_VERSION: u32 = 1;
pub const MAX_DEPENDENCIES: usize = 16;
pub const TARGET_ID: &str = "rw.d3d12.typed-artifact/1";
pub const MIP_VERSION: &str = "rw.texture.mips.area.base/1";
pub const PROFILE_VERSION: &str = "rw.texture.quality-profile/1";
pub const REGISTRY_ID: &str = "rw.gpu.typedTextureFormats/0.1";
pub const PACKER_ID: &str = "rw.texture.typed.pack/1";

pub fn sha256(bytes: &[u8]) -> Hash256 { Sha256::digest(bytes).into() }
fn valid_hash(h: &Hash256) -> bool { *h != [0; 32] }

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualityProfile { Exact = 1, High = 2, Balanced = 3, Compact = 4 }
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Semantic {
    BaseColor = 1, Color = 2, EmissionColor = 3, Roughness = 4, Metalness = 5,
    AmbientOcclusion = 6, Mask = 7, Opacity = 8, NormalTs = 9, Height = 10,
    HeightBounds = 11, PackedData = 12, ScalarData = 13, RgData = 14,
    CoatWeight = 15, CoatRoughness = 16, TransmissionWeight = 17, AnisotropyStrength = 18,
}
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlphaPolicy { None = 1, Straight = 2, Cutout = 3, Data = 4 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MipRecipe {
    LinearColor, StraightAlphaColor, ScalarData, PackedData, NormalXyz,
    Physical(PhysicalField),
    HeightNormalized { min_mm: f64, max_mm: f64 }, NormalXyPositiveZ,
    CutoutColor { threshold: f32 }, HeightBounds { min_mm: f64, max_mm: f64 },
}
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncoderKind { Typed = 1, Bc45Reference = 2, Bc7Reference = 3, Bc7DirectXTex = 4 }
impl EncoderKind {
    pub fn id(self) -> &'static str { match self {
        Self::Typed => PACKER_ID, Self::Bc45Reference => ENCODER_ID,
        Self::Bc7Reference => BC7_REFERENCE_ENCODER_ID, Self::Bc7DirectXTex => DIRECTXTEX_BC7_ENCODER_ID,
    }}
    fn accepts(self, f: TextureFormat) -> bool { match self {
        Self::Typed => f.block_extent() == 1,
        Self::Bc45Reference => matches!(f, TextureFormat::Bc4Unorm | TextureFormat::Bc5Unorm),
        Self::Bc7Reference | Self::Bc7DirectXTex => matches!(f, TextureFormat::Bc7Unorm | TextureFormat::Bc7Srgb),
    }}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncoderIdentity { pub kind: EncoderKind, pub build_sha256: Hash256 }
impl EncoderIdentity {
    /// Existing external result provides the actual verified DLL digest.
    pub fn from_external(result: &crate::typed_texture::ExternalBc7Compilation) -> TextureResult<Self> {
        if result.encoder != DIRECTXTEX_BC7_ENCODER_ID || !valid_hash(&result.encoder_build_sha256) {
            return Err("RW_TX_ARTIFACT_ENCODER_IDENTITY");
        }
        Ok(Self { kind: EncoderKind::Bc7DirectXTex, build_sha256: result.encoder_build_sha256 })
    }
}
/// A semantic role, not a UID/path. Role order is canonicalized; roles must be unique.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceDependency {
    pub role: String,
    pub content_sha256: Hash256,
    pub descriptor_sha256: Hash256,
}
/// All hashes supplied by the verified preparation/host boundary. This module
/// does not establish source authenticity or permission, nor prove an encoder ran.
/// Upstream canonical descriptor/recipe schemes must be versioned and pinned.
#[derive(Clone, Debug, PartialEq)]
pub struct CompileRequest {
    pub source_content_sha256: Hash256,
    pub source_descriptor_sha256: Hash256,
    /// Existing semantic mip identity expected in TextureHeader.source_identity.
    pub prepared_identity: Hash256,
    /// Versioned canonical upstream decode/transform/packing options receipt.
    pub preparation_sha256: Hash256,
    /// Versioned output channel semantic schema (including lane order).
    pub channel_schema_sha256: Hash256,
    pub compiler_build_sha256: Hash256,
    pub dependencies: Vec<SourceDependency>,
    /// No resize in TX.4A. These must equal the verified source extent.
    pub width: u32,
    pub height: u32,
    pub semantic: Semantic,
    pub alpha: AlphaPolicy,
    pub mip: MipRecipe,
    pub profile: QualityProfile,
    pub format: TextureFormat,
    pub encoding: SampleEncoding,
    pub scalar_channel: u8,
    pub encoder: EncoderIdentity,
}
#[derive(Clone, Copy, Debug)]
pub struct ArtifactBudget { pub max_tight: u64, pub max_copy: u64 }
/// Logical in-memory descriptor; NOT a serialized native struct or DDS header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactDescriptor {
    pub version: u32,
    pub compile_key: Hash256,
    pub payload_sha256: Hash256,
    pub header: TextureHeader,
    pub mips: Vec<MipLayout>,
}
/// Validated immutable output. Clones share the sealed payload, not mutable bytes.
#[derive(Debug,Clone)]
pub struct CompiledTextureArtifact {
    request: CompileRequest,
    descriptor: ArtifactDescriptor,
    payload: std::sync::Arc<Vec<u8>>,
}
fn put_token(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}
fn f64_canonical(v: f64) -> [u8; 8] { (if v == 0.0 { 0.0 } else { v }).to_le_bytes() }
fn valid_role(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.as_bytes()[0].is_ascii_lowercase()
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.'))
}
impl CompileRequest {
    fn validate(&self) -> TextureResult<()> {
        use AlphaPolicy as A;
        use MipRecipe as M;
        use SampleEncoding as E;
        use Semantic as S;
        use TextureFormat as F;
        if [self.source_content_sha256, self.source_descriptor_sha256, self.prepared_identity,
            self.preparation_sha256, self.channel_schema_sha256, self.compiler_build_sha256,
            self.encoder.build_sha256].iter().any(|h| !valid_hash(h)) {
            return Err("RW_TX_ARTIFACT_IDENTITY_INVALID");
        }
        if self.dependencies.len() > MAX_DEPENDENCIES { return Err("RW_TX_ARTIFACT_DEPENDENCIES_INVALID"); }
        for (i,d) in self.dependencies.iter().enumerate() {
            if !valid_role(&d.role) || d.role == "primary" || !valid_hash(&d.content_sha256)
                || !valid_hash(&d.descriptor_sha256) || self.dependencies[..i].iter().any(|p| p.role == d.role) {
                return Err("RW_TX_ARTIFACT_DEPENDENCIES_INVALID");
            }
        }
        if !self.format.accepts(self.encoding) || !self.encoder.kind.accepts(self.format) {
            return Err("RW_TX_ARTIFACT_FORMAT_ENCODER");
        }
        if (self.encoding == E::ScalarData && self.scalar_channel > 3)
            || (self.encoding != E::ScalarData && self.scalar_channel != 0) {
            return Err("RW_TX_CHANNEL_INVALID");
        }
        if self.encoder.kind == EncoderKind::Bc7DirectXTex && (self.width > 4096 || self.height > 4096) {
            return Err("RW_TX_BC7_EXTERNAL_EXTENT");
        }
        if (self.profile == QualityProfile::Exact && !matches!(self.format, F::R32Float | F::Rgba32Float))
            || (self.profile == QualityProfile::High && self.format.block_extent() != 1) {
            return Err("RW_TX_ARTIFACT_PROFILE_FORMAT");
        }
        if let M::CutoutColor { threshold } = self.mip {
            if !threshold.is_finite() || threshold <= 0.0 || threshold > 1.0 {
                return Err("RW_TX_MIP_CUTOUT_THRESHOLD_INVALID");
            }
        }
        if let M::HeightNormalized { min_mm, max_mm } | M::HeightBounds { min_mm, max_mm } = self.mip {
            if !min_mm.is_finite() || !max_mm.is_finite() || max_mm <= min_mm || !(max_mm-min_mm).is_finite() {
                return Err("RW_TX_MIP_HEIGHT_RANGE_INVALID");
            }
        }
        let compatible = if let M::Physical(field)=self.mip {
            self.alpha==A::None && self.scalar_channel==0 && self.profile==QualityProfile::Exact && self.encoder.kind==EncoderKind::Typed &&
            (if field.is_rgb(){self.semantic==S::EmissionColor && self.encoding==E::LinearColor && self.format==F::Rgba32Float}
            else{self.semantic==S::ScalarData && self.encoding==E::ScalarData && self.format==F::R32Float})
        }else{match self.semantic {
            S::BaseColor | S::Color | S::EmissionColor => matches!(self.encoding, E::LinearColor | E::SrgbColor)
                && matches!((self.alpha,self.mip), (A::None,M::LinearColor) | (A::Straight,M::StraightAlphaColor) | (A::Cutout,M::CutoutColor{..})),
            S::NormalTs => self.alpha == A::None && matches!((self.encoding,self.mip),
                (E::NormalXyzUnorm,M::NormalXyz) | (E::NormalXyUnorm,M::NormalXyPositiveZ)),
            S::Height => self.alpha == A::None && self.encoding == E::ScalarData && matches!(self.mip,M::HeightNormalized{..}),
            S::HeightBounds => self.alpha == A::None && self.encoding == E::HeightBoundsRgUnorm && matches!(self.mip,M::HeightBounds{..}),
            S::PackedData => self.alpha == A::Data && matches!(self.encoding,E::RgData | E::RgbaData) && self.mip == M::PackedData,
            S::RgData => self.alpha == A::None && self.encoding == E::RgData && self.mip == M::PackedData,
            _ => self.alpha == A::None && self.encoding == E::ScalarData && self.mip == M::ScalarData,
        }};
        // Height bounds occupy R=min/G=max; normalized height policy defines R.
        if !compatible || (self.semantic == S::Height && self.scalar_channel != 0) {
            return Err("RW_TX_ARTIFACT_SEMANTIC_MISMATCH");
        }
        plan_layout(self.format,self.width,self.height,u64::MAX,u64::MAX)?;
        Ok(())
    }
    /// Canonical binary preimage (not a container). Independent of host endian,
    /// struct padding, JSON object ordering, locales and dependency enumeration order.
    pub fn canonical_bytes(&self) -> TextureResult<Vec<u8>> {
        self.validate()?;
        let mut b = Vec::new();
        b.extend_from_slice(COMPILE_DOMAIN);
        for token in [TARGET_ID, PROFILE_VERSION, REGISTRY_ID, MIP_VERSION, PACKER_ID, self.encoder.kind.id()] { put_token(&mut b,token); }
        for hash in [self.source_content_sha256,self.source_descriptor_sha256,self.prepared_identity,
            self.preparation_sha256,self.channel_schema_sha256,self.compiler_build_sha256,self.encoder.build_sha256] {
            b.extend_from_slice(&hash);
        }
        for v in [CARRIER_VERSION,self.width,self.height,self.format as u32,self.encoding as u32] { b.extend_from_slice(&v.to_le_bytes()); }
        b.extend_from_slice(&[self.profile as u8,self.semantic as u8,self.alpha as u8,self.scalar_channel,self.encoder.kind as u8]);
        use MipRecipe::*;
        b.push(match self.mip { LinearColor=>1,StraightAlphaColor=>2,ScalarData=>3,PackedData=>4,
            NormalXyz=>5,HeightNormalized{..}=>6,NormalXyPositiveZ=>7,CutoutColor{..}=>8,HeightBounds{..}=>9,Physical(_)=>10 });
        match self.mip {
            Physical(field)=>b.push(field as u8),
            CutoutColor{threshold} => b.extend_from_slice(&threshold.to_le_bytes()),
            HeightNormalized{min_mm,max_mm} | HeightBounds{min_mm,max_mm} => {
                b.extend_from_slice(&f64_canonical(min_mm)); b.extend_from_slice(&f64_canonical(max_mm));
            }, _=>(),
        }
        let mut deps: Vec<&SourceDependency> = self.dependencies.iter().collect();
        deps.sort_unstable_by(|a,b| a.role.cmp(&b.role));
        b.extend_from_slice(&(deps.len() as u32).to_le_bytes());
        for d in deps { put_token(&mut b,&d.role); b.extend_from_slice(&d.content_sha256); b.extend_from_slice(&d.descriptor_sha256); }
        Ok(b)
    }
    pub fn compile_key(&self) -> TextureResult<Hash256> { Ok(sha256(&self.canonical_bytes()?)) }
    fn normalize(mut self) -> Self {
        self.dependencies.sort_unstable_by(|a,b| a.role.cmp(&b.role));
        match &mut self.mip {
            MipRecipe::HeightNormalized{min_mm,max_mm} | MipRecipe::HeightBounds{min_mm,max_mm} => {
                if *min_mm == 0.0 { *min_mm = 0.0; }
                if *max_mm == 0.0 { *max_mm = 0.0; }
            }, _=>(),
        }
        self
    }
}
fn validate_shape(request: &CompileRequest, header: &TextureHeader, mips: &[MipLayout], payload: &[u8], budget: ArtifactBudget) -> TextureResult<()> {
    if header.source_identity != request.prepared_identity || header.format != request.format as u32
        || header.encoding != request.encoding as u32 || header.width != request.width || header.height != request.height {
        return Err("RW_TX_ARTIFACT_HEADER_MISMATCH");
    }
    validate_carrier(header,mips,payload.len() as u64,budget.max_tight,budget.max_copy)?;
    use TextureFormat as F;
    // Reject invalid BC7 reserved mode, not a full decoder/visual-quality test.
    if matches!(request.format,F::Bc7Unorm | F::Bc7Srgb) && payload.chunks_exact(16).any(|b| b[0] == 0) {
        return Err("RW_TX_ARTIFACT_BC7_MODE_INVALID");
    }
    if request.encoder.kind == EncoderKind::Bc7Reference && payload.chunks_exact(16).any(|b| b[0] & 0x7f != 0x40) {
        return Err("RW_TX_ARTIFACT_BC7_REFERENCE_MODE");
    }
    // Physical artifacts are CPU preparation candidates only. Their exact
    // property policy is part of the key and rechecked for every mip on load.
    if let MipRecipe::Physical(field)=request.mip {
        let stride=if field.is_rgb(){16}else{4};
        for b in payload.chunks_exact(stride){
            let read=|i:usize|f32::from_le_bytes(b[i..i+4].try_into().unwrap());
            let p=if field.is_rgb(){[read(0),read(4),read(8),read(12)]}else{[read(0),0.0,0.0,1.0]};
            if !field.valid_pixel(p){return Err("RW_TX_ARTIFACT_PHYSICAL_RANGE");}
        }
    }
    // Ordinary TX.1–3 remain normalized-only; allow both signs of zero, not HDR/NaN/Inf.
    if matches!(request.format,F::R16Float | F::Rgba16Float) && payload.chunks_exact(2).any(|b| {
        let v = u16::from_le_bytes([b[0],b[1]]); v != 0x8000 && v > 0x3c00
    }) { return Err("RW_TX_ARTIFACT_TEXEL_RANGE"); }
    if !matches!(request.mip,MipRecipe::Physical(_)) && matches!(request.format,F::R32Float | F::Rgba32Float) && payload.chunks_exact(4).any(|b| {
        let v = f32::from_le_bytes([b[0],b[1],b[2],b[3]]); !v.is_finite() || !(0.0..=1.0).contains(&v)
    }) { return Err("RW_TX_ARTIFACT_TEXEL_RANGE"); }
    if request.encoding == SampleEncoding::HeightBoundsRgUnorm && payload.chunks_exact(4).any(|b| {
        u16::from_le_bytes([b[0],b[1]]) > u16::from_le_bytes([b[2],b[3]])
    }) { return Err("RW_TX_ARTIFACT_HEIGHT_BOUNDS"); }
    Ok(())
}
/// Revalidate loaded descriptor and bytes against an independently reconstructed
/// expected request. This is integrity, not authentication or permission.
pub fn validate_artifact(request: &CompileRequest, descriptor: &ArtifactDescriptor, payload: &[u8], budget: ArtifactBudget) -> TextureResult<()> {
    if descriptor.version != DESCRIPTOR_VERSION { return Err("RW_TX_ARTIFACT_VERSION"); }
    if request.compile_key()? != descriptor.compile_key { return Err("RW_TX_ARTIFACT_KEY_MISMATCH"); }
    validate_shape(request,&descriptor.header,&descriptor.mips,payload,budget)?;
    if sha256(payload) != descriptor.payload_sha256 { return Err("RW_TX_ARTIFACT_PAYLOAD_HASH"); }
    Ok(())
}
impl CompiledTextureArtifact {
    /// Trusted caller attests actual producer/build (for external see from_external).
    /// Moves payload; no file IO or additional full-size buffer.
    pub fn seal(request: CompileRequest, image: TypedImage, producer: EncoderIdentity, budget: ArtifactBudget) -> TextureResult<Self> {
        let key = request.compile_key()?;
        if producer != request.encoder { return Err("RW_TX_ARTIFACT_ENCODER_IDENTITY"); }
        validate_shape(&request,&image.header,&image.mips,&image.payload,budget)?;
        let descriptor = ArtifactDescriptor { version: DESCRIPTOR_VERSION, compile_key: key,
            payload_sha256: sha256(&image.payload), header: image.header, mips: image.mips };
        Ok(Self { request: request.normalize(), descriptor, payload: std::sync::Arc::new(image.payload) })
    }
    pub fn seal_external(request: CompileRequest, result: crate::typed_texture::ExternalBc7Compilation, budget: ArtifactBudget) -> TextureResult<Self> {
        let producer = EncoderIdentity::from_external(&result)?;
        Self::seal(request,result.image,producer,budget)
    }
    pub fn from_verified_parts(request: CompileRequest, descriptor: ArtifactDescriptor, payload: Vec<u8>, budget: ArtifactBudget) -> TextureResult<Self> {
        validate_artifact(&request,&descriptor,&payload,budget)?;
        Ok(Self { request: request.normalize(), descriptor, payload:std::sync::Arc::new(payload) })
    }
    pub fn request(&self) -> &CompileRequest { &self.request }
    pub fn descriptor(&self) -> &ArtifactDescriptor { &self.descriptor }
    pub fn payload(&self) -> &[u8] { self.payload.as_slice() }
    pub fn payload_capacity_bytes(&self)->u64 {self.payload.capacity() as u64}
    pub fn into_parts(self) -> (CompileRequest, ArtifactDescriptor, Vec<u8>) { (self.request,self.descriptor,std::sync::Arc::unwrap_or_clone(self.payload)) }
}
