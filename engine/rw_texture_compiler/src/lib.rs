//! TX.4D candidate. Trusted host supplies the exact-revision provider and build identity.
//! No global resource store, runtime staging, network access or implicit fallback.
use rw_kernel_gpu::{compiled_texture::*, compiled_texture_cas::{CasError,PublishOutcome,TextureCas}, typed_texture::*};
use rw_material_system::{contracts::{Diagnostic,PinnedTextureRef,prepared::{PreparedImage,TextureInterpretation}}, resources::{resolve_texture_lease,TextureLease,TextureResourceProvider}, semantic_mips::{compile_semantic_mips,semantic_mip_identity,MipPolicy,MipBudget}, texture::decode_texture};
mod native_field;
mod execution_poc;
mod authoring_graph;
mod owner_preparation;
pub mod geometry_context;
pub use owner_preparation::{complete_owner_table,ordinary_lane_off,indexed_uniform,intern_prepared_artifact};
pub use authoring_graph::{AuthoredMaterialBatch,PreparedPropertyResources,PreparedRegionalResources,SemanticSurfaceInput,uniform_property_bindings};
mod material_fields;
mod fixed_material;
mod physical_material;
mod physical_reference;
pub use physical_reference::{PhysicalReferenceRequest, PhysicalReferenceMode, PhysicalReferenceFrame, uniform_physical_emission, EmissionLayerOptions, uniform_layered_emission, uniform_emitter_reference};
pub use physical_material::CompiledPhysicalField;
pub use rw_material_system::contracts::physical_field::{PhysicalField,PhysicalRange};
pub use fixed_material::CompiledFixedSlot;
pub use material_fields::{material_lane_settings, MaterialLane, NativeMaterialBatch};
pub use execution_poc::{BoundExecution,BoundMaterialPacket};

use std::{collections::HashMap, sync::{Arc,Weak,Mutex,TryLockError,atomic::{AtomicU64,Ordering}},thread,time::{Duration,Instant}};

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct CompileSettings {
    pub semantic: Semantic, pub alpha: AlphaPolicy, pub mip: MipRecipe,
    pub profile: QualityProfile, pub format: TextureFormat, pub encoding: SampleEncoding,
    pub scalar_channel: u8, pub encoder: EncoderIdentity,
    /// Explicit attestation for tangent-space RGB sources. No conversion is performed.
    pub canonical_normal_positive_y: bool,
}
#[derive(Clone,Copy,Debug)]
pub struct CompilerLimits {
    pub max_encoded_bytes: usize, pub max_decode_bytes: usize, pub mip: MipBudget,
    pub artifact: ArtifactBudget, pub max_intermediate_tight: u64, pub max_intermediate_copy: u64,
    pub max_channel_blocks: u64, pub max_bc7_blocks: u64, pub max_external_decoded_mip: u64,
    pub max_inflight_keys: usize,
}
#[derive(Debug)]
pub enum CompilerError { Resource(Diagnostic), Generator(rw_texture_engine::Diagnostic), MaterialIr(Diagnostic), Invalid(&'static str), Cas(CasError), Cancelled, Busy, Poisoned }
impl From<CasError> for CompilerError { fn from(e:CasError)->Self{Self::Cas(e)} }
type Result<T> = std::result::Result<T,CompilerError>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CacheStatus { Hit, CompiledPublished, CompiledReused }
#[derive(Debug)]
pub struct CompileOutput {pub artifact:CompiledTextureArtifact,pub status:CacheStatus,pub waited:bool,pub elapsed:Duration}
#[derive(Clone,Copy,Debug,Default)]
pub struct CompilerStats {pub calls:u64,pub hits:u64,pub misses:u64,pub attempts:u64,pub published:u64,pub reused:u64,pub waited:u64,pub failed:u64,pub cancelled:u64}
#[derive(Default)]
struct Counters {calls:AtomicU64,hits:AtomicU64,misses:AtomicU64,attempts:AtomicU64,published:AtomicU64,reused:AtomicU64,waited:AtomicU64,failed:AtomicU64,cancelled:AtomicU64}
fn inc(c:&AtomicU64){c.fetch_add(1,Ordering::Relaxed);}
fn check(cancel:&mut impl FnMut()->bool)->Result<()> {if cancel(){Err(CompilerError::Cancelled)}else{Ok(())}}
fn stage<T>(r:TextureResult<T>)->Result<T>{r.map_err(|e|if matches!(e,"RW_TX_CANCELLED"|"RW_TX_MIP_CANCELLED"){CompilerError::Cancelled}else{CompilerError::Invalid(e)})}
fn hex(h:Hash256)->String{h.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("")}
fn unhex(s:&str)->Result<Hash256>{if s.len()!=64||!s.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase()){return Err(CompilerError::Invalid("RW_TX_SERVICE_IDENTITY"));}let mut h=[0;32];for(i,v)in h.iter_mut().enumerate(){*v=u8::from_str_radix(&s[i*2..i*2+2],16).map_err(|_|CompilerError::Invalid("RW_TX_SERVICE_IDENTITY"))?;}Ok(h)}
fn policy(m:MipRecipe)->MipPolicy{match m{
    MipRecipe::Physical(field)=>MipPolicy::Physical(field),
    MipRecipe::LinearColor=>MipPolicy::LinearColor,MipRecipe::StraightAlphaColor=>MipPolicy::StraightAlphaColor,
    MipRecipe::ScalarData=>MipPolicy::ScalarData,MipRecipe::PackedData=>MipPolicy::PackedData,
    MipRecipe::NormalXyz=>MipPolicy::NormalXyz,MipRecipe::NormalXyPositiveZ=>MipPolicy::NormalXyPositiveZ,
    MipRecipe::CutoutColor{threshold}=>MipPolicy::CutoutColor{threshold},
    MipRecipe::HeightNormalized{min_mm,max_mm}=>MipPolicy::HeightNormalized{min_mm,max_mm},
    MipRecipe::HeightBounds{min_mm,max_mm}=>MipPolicy::HeightBounds{min_mm,max_mm},
}}
// Fixed ordered tuple of integer/string fields only; no arbitrary JSON objects or floats.
fn digest_tuple<T:serde::Serialize>(domain:&[u8],v:T)->Result<Hash256>{let mut b=domain.to_vec();b.extend(serde_json::to_vec(&v).map_err(|_|CompilerError::Invalid("RW_TX_SERVICE_DESCRIPTOR"))?);Ok(sha256(&b))}
fn request(lease:&TextureLease,s:CompileSettings,build:Hash256)->Result<(CompileRequest,String,TextureInterpretation)> {
    request_from_descriptor(lease.metadata(),lease.entry_sha256(),lease.descriptor_content_hash(),s,build)
}
// Trusted Host metadata: callers must authenticate the immutable source record.
// This constructs an identity for a stored artifact; it does not admit pixels.
fn request_from_descriptor(m:&rw_material_system::contracts::Texture,entry_sha256:&str,descriptor_content_hash:&str,s:CompileSettings,build:Hash256)->Result<(CompileRequest,String,TextureInterpretation)> {
    if matches!(s.mip,MipRecipe::Physical(_)){return Err(CompilerError::Invalid("RW_TX_PHYSICAL_EXPLICIT_SOURCE_REQUIRED"));}
    rw_material_system::validate_texture_metadata(m).map_err(CompilerError::Resource)?;
    let color=matches!(s.encoding,SampleEncoding::LinearColor|SampleEncoding::SrgbColor);
    let alpha_present=matches!(m.channels,2|4);
    if m.encoding!="png" || color!=(m.color_encoding!="data") || alpha_present!=(m.alpha_semantics=="straight")
        || (matches!(s.alpha,AlphaPolicy::Straight|AlphaPolicy::Cutout)&&!alpha_present)
        || (s.semantic==Semantic::NormalTs && (!s.canonical_normal_positive_y||m.channels<3))
        || (s.semantic!=Semantic::NormalTs && s.canonical_normal_positive_y)
        || (matches!(s.encoding,SampleEncoding::RgData|SampleEncoding::RgbaData)&&m.channels<3)
        || (s.encoding==SampleEncoding::RgbaData && m.channels!=4)
        || (s.encoding==SampleEncoding::ScalarData && ((s.scalar_channel==3&&!alpha_present)||(s.scalar_channel>0&&s.scalar_channel<3&&m.channels<3))) {
        return Err(CompilerError::Invalid("RW_TX_SERVICE_SOURCE_SEMANTICS"));
    }
    if s.encoder.kind!=EncoderKind::Bc7DirectXTex && s.encoder.build_sha256!=build{return Err(CompilerError::Invalid("RW_TX_SERVICE_BUILD_IDENTITY"));}
    let source=unhex(entry_sha256)?;
    let descriptor=digest_tuple(b"rw.texture.leaseDescriptor/1\0",(&m.contract,&m.kind,&m.encoding,m.width,m.height,m.channels,m.bit_depth,&m.color_encoding,&m.alpha_semantics,&m.orientation,descriptor_content_hash))?;
    let preparation=digest_tuple(b"rw.texture.directPngPreparation/1\0",(m.color_encoding.as_str(),s.canonical_normal_positive_y))?;
    let channel=digest_tuple(b"rw.texture.directChannels/1\0",(m.channels,s.semantic as u8,s.alpha as u8,s.encoding as u32,s.scalar_channel))?;
    let base=digest_tuple(b"rw.texture.decodedBase/1\0",(source,descriptor,preparation))?;
    let base_id=hex(base);
    let prepared=unhex(&stage(semantic_mip_identity(&base_id,policy(s.mip),m.width,m.height))?)?;
    let r=CompileRequest{source_content_sha256:source,source_descriptor_sha256:descriptor,prepared_identity:prepared,preparation_sha256:preparation,channel_schema_sha256:channel,compiler_build_sha256:build,dependencies:vec![],width:m.width,height:m.height,semantic:s.semantic,alpha:s.alpha,mip:s.mip,profile:s.profile,format:s.format,encoding:s.encoding,scalar_channel:s.scalar_channel,encoder:s.encoder};
    stage(r.compile_key())?;
    Ok((r,base_id,if color{TextureInterpretation::LinearColor}else{TextureInterpretation::Data}))
}
/// One instance per trusted host/cache root. Flights coordinate threads in this
/// instance only; cross-process publication is still enforced by TX.4C.
pub struct TextureCompilerService {cas:TextureCas,build:Hash256,limits:CompilerLimits,flights:Mutex<HashMap<Hash256,Weak<Mutex<()>>>>,stats:Counters,material_requests:Mutex<material_fields::RequestMemo>,material_fields_cache:Mutex<rw_texture_engine::FieldCache>}
impl TextureCompilerService {
    pub fn new(cas:TextureCas,build:Hash256,limits:CompilerLimits)->Result<Self>{
        if build==[0;32]||limits.max_inflight_keys==0{return Err(CompilerError::Invalid("RW_TX_SERVICE_CONFIG"));}
        Ok(Self{cas,build,limits,flights:Mutex::new(HashMap::new()),stats:Counters::default(),material_requests:Mutex::new(Default::default()),material_fields_cache:Mutex::new(rw_texture_engine::FieldCache::new(64*1024*1024))})
    }
    pub fn request_for_descriptor(&self,metadata:&rw_material_system::contracts::Texture,entry_sha256:&str,descriptor_content_hash:&str,settings:CompileSettings)->Result<CompileRequest>{
        request_from_descriptor(metadata,entry_sha256,descriptor_content_hash,settings,self.build).map(|v|v.0)
    }
    /// Local acceleration only; the Host validates project commit receipts first.
    pub fn lookup_artifact(&self,r:&CompileRequest)->Result<Option<CompiledTextureArtifact>>{Ok(self.cas.lookup(r,self.limits.artifact)?)}
    pub fn remember_artifact(&self,a:&CompiledTextureArtifact)->Result<()>{self.cas.publish(a,self.limits.artifact)?;Ok(())}
    pub fn stats(&self)->CompilerStats{let s=&self.stats;let get=|v:&AtomicU64|v.load(Ordering::Relaxed);CompilerStats{calls:get(&s.calls),hits:get(&s.hits),misses:get(&s.misses),attempts:get(&s.attempts),published:get(&s.published),reused:get(&s.reused),waited:get(&s.waited),failed:get(&s.failed),cancelled:get(&s.cancelled)}}
    fn flight(&self,key:Hash256)->Result<Arc<Mutex<()>>>{let mut m=self.flights.lock().map_err(|_|CompilerError::Poisoned)?;m.retain(|_,w|w.strong_count()!=0);if let Some(v)=m.get(&key).and_then(Weak::upgrade){return Ok(v);}if m.len()>=self.limits.max_inflight_keys{return Err(CompilerError::Busy);}let v=Arc::new(Mutex::new(()));m.insert(key,Arc::downgrade(&v));Ok(v)}
    pub fn compile(&self,provider:&dyn TextureResourceProvider,reference:&PinnedTextureRef,settings:CompileSettings,codec:Option<&ExternalBc7Codec<'_>>,mut cancel:impl FnMut()->bool)->Result<CompileOutput>{
        inc(&self.stats.calls);let start=Instant::now();let result=self.compile_inner(provider,reference,settings,codec,&mut cancel,start);
        match &result {Err(CompilerError::Cancelled)=>inc(&self.stats.cancelled),Err(_)=>inc(&self.stats.failed),Ok(_)=>{}}
        result
    }
    /// Draft preview only: same exact lease, settings and compiler kernel, no
    /// cache lookup or publication. Caller owns bounded lifetime and admission.
    pub fn compile_transient(&self,provider:&dyn TextureResourceProvider,reference:&PinnedTextureRef,settings:CompileSettings,mut cancel:impl FnMut()->bool)->Result<CompiledTextureArtifact>{
        check(&mut cancel)?;
        let lease=resolve_texture_lease(reference,provider,self.limits.max_encoded_bytes).map_err(CompilerError::Resource)?;
        let (r,base_id,interpretation)=request(&lease,settings,self.build)?;
        if r.encoder.kind==EncoderKind::Bc7DirectXTex{return Err(CompilerError::Invalid("RW_TX_SERVICE_EXTERNAL_CODEC_REQUIRED"));}
        check(&mut cancel)?;
        let artifact=self.compile_miss(r,&lease,base_id,interpretation,None,&mut cancel)?;
        check(&mut cancel)?;Ok(artifact)
    }
    fn compile_inner(&self,provider:&dyn TextureResourceProvider,reference:&PinnedTextureRef,s:CompileSettings,codec:Option<&ExternalBc7Codec<'_>>,cancel:&mut impl FnMut()->bool,start:Instant)->Result<CompileOutput>{
        check(cancel)?;
        let lease=resolve_texture_lease(reference,provider,self.limits.max_encoded_bytes).map_err(CompilerError::Resource)?;
        check(cancel)?;
        let (r,base_id,interpretation)=request(&lease,s,self.build)?;
        self.compile_cached(&r,codec,cancel,start,|cancel|self.compile_miss(r.clone(),&lease,base_id,interpretation,codec,cancel))
    }
    /// Both admitted source paths use the same cache, flight and publication policy.
    fn compile_cached<C:FnMut()->bool>(&self,r:&CompileRequest,codec:Option<&ExternalBc7Codec<'_>>,cancel:&mut C,start:Instant,compile:impl FnOnce(&mut C)->Result<CompiledTextureArtifact>)->Result<CompileOutput>{
        let key=stage(r.compile_key())?;
        let flight=self.flight(key)?;
        let mut waited=false;
        let _guard=loop{check(cancel)?;match flight.try_lock(){Ok(g)=>break g,Err(TryLockError::Poisoned(_))=>return Err(CompilerError::Poisoned),Err(TryLockError::WouldBlock)=>{if !waited{waited=true;inc(&self.stats.waited);}thread::sleep(Duration::from_millis(5));}}};
        check(cancel)?;
        if let Some(artifact)=self.cas.lookup(r,self.limits.artifact)?{check(cancel)?;inc(&self.stats.hits);return Ok(CompileOutput{artifact,status:CacheStatus::Hit,waited,elapsed:start.elapsed()});}
        inc(&self.stats.misses);
        if r.encoder.kind==EncoderKind::Bc7DirectXTex && !codec.is_some_and(|c|c.build_sha256()==r.encoder.build_sha256){return Err(CompilerError::Invalid("RW_TX_SERVICE_EXTERNAL_CODEC_REQUIRED"));}
        check(cancel)?;
        inc(&self.stats.attempts);
        let artifact=compile(cancel)?;
        check(cancel)?;
        // Cancellation stops before publication. Once commit starts, report its actual outcome.
        let status=match self.cas.publish(&artifact,self.limits.artifact)?{PublishOutcome::Published=>{inc(&self.stats.published);CacheStatus::CompiledPublished},PublishOutcome::Reused=>{inc(&self.stats.reused);CacheStatus::CompiledReused}};
        Ok(CompileOutput{artifact,status,waited,elapsed:start.elapsed()})
    }
    fn compile_miss(&self,r:CompileRequest,lease:&TextureLease,base_id:String,interpretation:TextureInterpretation,codec:Option<&ExternalBc7Codec<'_>>,cancel:&mut impl FnMut()->bool)->Result<CompiledTextureArtifact>{
        let l=self.limits;
        // Admission before decoding; separate stage limits, not a global memory reservation.
        stage(rw_material_system::semantic_mips::plan_semantic_mips(r.width,r.height,policy(r.mip),l.mip))?;
        let base=decode_texture(lease,l.max_decode_bytes).map_err(CompilerError::Resource)?.into_prepared_base();
        check(cancel)?;
        let src=PreparedImage{identity:base_id,interpretation,levels:vec![base]};
        self.compile_prepared(r,src,l.mip,codec,cancel)
    }
    fn compile_prepared(&self,r:CompileRequest,src:PreparedImage,mip_budget:MipBudget,codec:Option<&ExternalBc7Codec<'_>>,cancel:&mut impl FnMut()->bool)->Result<CompiledTextureArtifact>{
        let l=self.limits;
        let chain=stage(compile_semantic_mips(&src,policy(r.mip),mip_budget,&mut *cancel))?;
        drop(src);check(cancel)?;
        let input=match r.format{TextureFormat::Bc4Unorm=>TextureFormat::R8Unorm,TextureFormat::Bc5Unorm=>TextureFormat::Rg8Unorm,TextureFormat::Bc7Unorm=>TextureFormat::Rgba8Unorm,TextureFormat::Bc7Srgb=>TextureFormat::Rgba8Srgb,f=>f};
        let (tight,copy)=if input==r.format{(l.artifact.max_tight,l.artifact.max_copy)}else{(l.max_intermediate_tight,l.max_intermediate_copy)};
        let packed=stage(if let MipRecipe::Physical(field)=r.mip {compile_physical_typed_image(&chain.image,field,tight,copy)} else {compile_typed_image(&chain.image,EncodeRequest{format:input,encoding:r.encoding,scalar_channel:r.scalar_channel},tight,copy)})?;
        drop(chain);check(cancel)?;
        let producer=r.encoder;let b=Bc7Budget{max_tight:l.artifact.max_tight,max_copy:l.artifact.max_copy,max_blocks:l.max_bc7_blocks};
        match producer.kind{
            EncoderKind::Typed=>stage(CompiledTextureArtifact::seal(r,packed,producer,l.artifact)),
            EncoderKind::Bc45Reference=>{let out=stage(compile_bc45(&packed,r.format,BlockBudget{max_tight:b.max_tight,max_copy:b.max_copy,max_channel_blocks:l.max_channel_blocks},&mut *cancel))?;stage(CompiledTextureArtifact::seal(r,out.image,producer,l.artifact))},
            EncoderKind::Bc7Reference=>{let out=stage(compile_bc7_reference(&packed,r.format,b,&mut *cancel))?;stage(CompiledTextureArtifact::seal(r,out.image,producer,l.artifact))},
            EncoderKind::Bc7DirectXTex=>{let c=codec.ok_or(CompilerError::Invalid("RW_TX_SERVICE_EXTERNAL_CODEC_REQUIRED"))?;let out=stage(compile_bc7_external(&packed,r.format,c,ExternalBc7Budget{output:b,max_input_bytes:l.max_intermediate_tight,max_decoded_mip_bytes:l.max_external_decoded_mip},&mut *cancel))?;stage(CompiledTextureArtifact::seal_external(r,out,l.artifact))},
        }
    }
}
