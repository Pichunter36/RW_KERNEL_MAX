//! TX.5B.1: private synchronous x64 raster provider boundary, no file transport.
//! Successful receipt proves upload/fence only, not a material binding or draw.
use crate::{compiled_texture::ArtifactBudget,compiled_texture_dds::dxgi_format,
    compiled_texture_staging::NativeArtifactStage,typed_texture::{TextureHeader,MipLayout,TextureFormat,validate_carrier}};
use std::marker::PhantomData;
pub const ARTIFACT_FFI_ABI:u32=0x0001_0000;
#[repr(C)]
pub struct ArtifactFfiRequest {
    pub size:u32,pub abi:u32,pub header:*const TextureHeader,pub mips:*const MipLayout,
    pub count:u32,pub reserved:u32,pub payload:*const u8,pub payload_len:u64,
    pub compile_key:*const u8,pub payload_sha256:*const u8,
    pub max_tight:u64,pub max_copy:u64,pub max_texture_allocation:u64,pub max_upload_allocation:u64,
}
#[repr(C)]
#[derive(Clone,Debug)]
pub struct ArtifactFfiReceipt {
    pub size:u32,pub abi:u32,pub status:i32,pub dxgi_format:u32,
    pub completed_fence:u64,pub tight_bytes:u64,pub upload_bytes:u64,pub texture_allocation:u64,pub upload_allocation:u64,
    pub compile_key:[u8;32],pub payload_sha256:[u8;32],pub diagnostic:[u8;128],
}
impl ArtifactFfiReceipt {
    pub fn empty()->Self {Self{size:std::mem::size_of::<Self>() as u32,abi:0,status:0,dxgi_format:0,completed_fence:0,tight_bytes:0,upload_bytes:0,texture_allocation:0,upload_allocation:0,compile_key:[0;32],payload_sha256:[0;32],diagnostic:[0;128]}}
}
const _:()={
    assert!(std::mem::size_of::<ArtifactFfiRequest>()==96);assert!(std::mem::size_of::<ArtifactFfiReceipt>()==248);
    assert!(std::mem::offset_of!(ArtifactFfiRequest,payload)==32);assert!(std::mem::offset_of!(ArtifactFfiRequest,max_tight)==64);
    assert!(std::mem::offset_of!(ArtifactFfiReceipt,completed_fence)==16);assert!(std::mem::offset_of!(ArtifactFfiReceipt,compile_key)==56);assert!(std::mem::offset_of!(ArtifactFfiReceipt,diagnostic)==120);
};
pub type ArtifactStageFn=unsafe extern "C" fn(u64,*const ArtifactFfiRequest,*mut ArtifactFfiReceipt)->i32;
#[derive(Clone,Copy,Debug)]
pub struct NativeStageBudget {pub carrier:ArtifactBudget,pub max_texture_allocation:u64,pub max_upload_allocation:u64}
#[derive(Debug)]
pub enum NativeStageError {Invalid(&'static str),Native{code:i32,diagnostic:String},InvalidReceipt}
/// A borrowed, existing session, NOT a session/device owner or a loader.
pub struct RasterArtifactEndpoint<'a>{session:u64,call:ArtifactStageFn,_owner:PhantomData<&'a mut ()>}
impl<'a> RasterArtifactEndpoint<'a>{
    /// # Safety
    /// `call` is the exact trusted provider export for `session`; owner keeps
    /// both DLL and session alive and exclusively available for this lifetime.
    /// Native code must not retain pointers after returning, even on failure.
    pub unsafe fn new<T>(_owner:&'a mut T,session:u64,call:ArtifactStageFn)->Result<Self,NativeStageError>{
        if session==0{return Err(NativeStageError::Invalid("RW_TX_FFI_SESSION"));}
        Ok(Self{session,call,_owner:PhantomData})
    }
    pub fn upload(&mut self,stage:&NativeArtifactStage<'_>,budget:NativeStageBudget)->Result<ArtifactFfiReceipt,NativeStageError>{
        let b=budget.carrier;
        let layout=validate_carrier(stage.header(),stage.mips(),stage.payload().len() as u64,b.max_tight,b.max_copy).map_err(NativeStageError::Invalid)?;
        if budget.max_texture_allocation==0||budget.max_upload_allocation==0{return Err(NativeStageError::Invalid("RW_TX_FFI_ALLOCATION_BUDGET"));}
        let req=ArtifactFfiRequest{size:std::mem::size_of::<ArtifactFfiRequest>() as u32,abi:ARTIFACT_FFI_ABI,header:stage.header(),mips:stage.mips().as_ptr(),count:stage.mips().len() as u32,reserved:0,payload:stage.payload().as_ptr(),payload_len:stage.payload().len() as u64,compile_key:stage.compile_key().as_ptr(),payload_sha256:stage.payload_sha256().as_ptr(),max_tight:b.max_tight,max_copy:b.max_copy,max_texture_allocation:budget.max_texture_allocation,max_upload_allocation:budget.max_upload_allocation};
        let mut out=ArtifactFfiReceipt::empty();
        let rc=unsafe{(self.call)(self.session,&req,&mut out)};
        if out.size!=std::mem::size_of::<ArtifactFfiReceipt>() as u32||out.abi!=ARTIFACT_FFI_ABI||out.status!=rc{return Err(NativeStageError::InvalidReceipt);}
        if rc!=0{let n=out.diagnostic.iter().position(|&x|x==0).unwrap_or(out.diagnostic.len());return Err(NativeStageError::Native{code:rc,diagnostic:String::from_utf8_lossy(&out.diagnostic[..n]).into_owned()});}
        let format=TextureFormat::from_raw(stage.header().format).ok_or(NativeStageError::InvalidReceipt)?;
        if out.dxgi_format!=dxgi_format(format)||out.completed_fence==0||out.tight_bytes!=layout.tight_bytes||out.upload_bytes<layout.tight_bytes||out.upload_bytes>b.max_copy||out.texture_allocation==0||out.texture_allocation>budget.max_texture_allocation||out.upload_allocation<out.upload_bytes||out.upload_allocation>budget.max_upload_allocation||out.compile_key!=*stage.compile_key()||out.payload_sha256!=*stage.payload_sha256(){return Err(NativeStageError::InvalidReceipt);}
        Ok(out)
    }
}
