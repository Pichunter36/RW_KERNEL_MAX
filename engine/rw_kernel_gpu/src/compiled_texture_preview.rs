//! TX.5B.2a: synchronous borrowed Base Color preview ingress. Host owns DLL/session.
//! No production resource/provider selection or UI switch at this layer.
use crate::{compiled_texture::{AlphaPolicy,CompiledTextureArtifact,Semantic},
    compiled_texture_ffi::{ArtifactFfiRequest,NativeStageBudget,ARTIFACT_FFI_ABI},
    compiled_texture_staging::NativeArtifactStage,typed_texture::{SampleEncoding,TextureFormat,TextureResult}};
use std::marker::PhantomData;
pub const TYPED_PREVIEW_ABI:u32=0x0001_0000;
#[repr(C)]
#[derive(Clone,Copy)]
pub struct TypedPreviewRequest {
    pub size:u32,pub abi:u32,pub artifact:*const ArtifactFfiRequest,
    pub repeat_u_mm:f32,pub repeat_v_mm:f32,
}
const _:()={assert!(std::mem::size_of::<TypedPreviewRequest>()==24);assert!(std::mem::offset_of!(TypedPreviewRequest,artifact)==8);};
pub struct TypedPreviewStage<'a>{stage:NativeArtifactStage<'a>,budget:NativeStageBudget,repeat:[f32;2],_borrow:PhantomData<&'a CompiledTextureArtifact>}
impl<'a> TypedPreviewStage<'a>{
    pub fn new(artifact:&'a CompiledTextureArtifact,budget:NativeStageBudget,repeat:[f32;2])->TextureResult<Self>{
        let request=artifact.request();
        if request.semantic!=Semantic::BaseColor||request.alpha!=AlphaPolicy::None||request.encoding!=SampleEncoding::SrgbColor||
            !matches!(request.format,TextureFormat::Rgba8Srgb|TextureFormat::Bc7Srgb)||
            !repeat.iter().all(|v|(1.0..=10000.0).contains(v))||budget.max_texture_allocation==0||budget.max_upload_allocation==0{
            return Err("RW_TX_PREVIEW_SEMANTIC_OR_MAPPING");
        }
        Ok(Self{stage:NativeArtifactStage::new(artifact,budget.carrier)?,budget,repeat,_borrow:PhantomData})
    }
    /// Both PODs and their pointees are live only for this synchronous callback.
    /// A native caller must not store pointers; invoking FFI remains unsafe.
    pub fn with_request<T>(&self,call:impl FnOnce(&TypedPreviewRequest)->T)->T{
        let s=&self.stage;let b=self.budget;
        let artifact=ArtifactFfiRequest{size:std::mem::size_of::<ArtifactFfiRequest>() as u32,abi:ARTIFACT_FFI_ABI,
            header:s.header(),mips:s.mips().as_ptr(),count:s.mips().len() as u32,reserved:0,payload:s.payload().as_ptr(),payload_len:s.payload().len() as u64,
            compile_key:s.compile_key().as_ptr(),payload_sha256:s.payload_sha256().as_ptr(),max_tight:b.carrier.max_tight,max_copy:b.carrier.max_copy,
            max_texture_allocation:b.max_texture_allocation,max_upload_allocation:b.max_upload_allocation};
        let r=TypedPreviewRequest{size:std::mem::size_of::<TypedPreviewRequest>() as u32,abi:TYPED_PREVIEW_ABI,artifact:&artifact,repeat_u_mm:self.repeat[0],repeat_v_mm:self.repeat[1]};
        call(&r)
    }
}
