//! Explicit optional native BC7 CPU codec adapter. No library discovery or
//! fallback. Caller owns trusted DLL lifetime and the scheduler admission.
use super::{plan_layout,validate_carrier,Bc7Budget,Bc7MipQuality,SampleEncoding,TextureFormat,TextureResult,TypedImage};
pub const EXTERNAL_BC7_ABI:u32=0x0001_0001;
pub const DIRECTXTEX_BC7_ENCODER_ID:&str="rw.bc7.directxtex.a8e5dbf42909aeeb9fcf9c2ae399ae3c06737379.full_modes_serial_code_values/1";
pub type Bc7AbiFn=unsafe extern "C" fn()->u32;
pub type Bc7MipFn=unsafe extern "C" fn(u32,u32,u32,*const u8,usize,*mut u8,usize,*mut u8,usize)->i32;
pub struct ExternalBc7Codec<'a>{encode:Bc7MipFn,build_sha256:[u8;32],_lease:std::marker::PhantomData<&'a ()>}
impl<'a> ExternalBc7Codec<'a>{
    pub fn build_sha256(&self) -> [u8;32] { self.build_sha256 }
    /// # Safety
    /// Both symbols must come from the same trusted adapter of the exact ABI;
    /// `lease` keeps the module loaded for this object's entire lifetime. The
    /// adapter must obey the borrowed non-overlapping buffer contract, never
    /// retain pointers or unwind across FFI. Hash is the verified DLL SHA256.
    pub unsafe fn new<T>(_: &'a T,abi:Bc7AbiFn,encode:Bc7MipFn,build_sha256:[u8;32])->TextureResult<Self>{
        if unsafe{abi()}!=EXTERNAL_BC7_ABI||build_sha256==[0;32]{return Err("RW_TX_BC7_EXTERNAL_IDENTITY_INVALID");}
        Ok(Self{encode,build_sha256,_lease:std::marker::PhantomData})
    }
}
#[derive(Clone,Debug)]
pub struct ExternalBc7Compilation{pub image:TypedImage,pub encoder:&'static str,pub encoder_build_sha256:[u8;32],pub blocks:u64,pub quality:Vec<Bc7MipQuality>}
#[derive(Clone,Copy,Debug)]
pub struct ExternalBc7Budget{pub output:Bc7Budget, pub max_input_bytes:u64,pub max_decoded_mip_bytes:u64}
fn zeroed(n:usize)->TextureResult<Vec<u8>>{let mut v=Vec::new();v.try_reserve_exact(n).map_err(|_|"RW_TX_ALLOCATION_FAILED")?;v.resize(n,0);Ok(v)}
/// Single-threaded adapter, full prefiltered chain, no resampling. The budget
/// covers caller-owned arrays, not DirectXTex's internal allocations. Cancellation
/// is cooperative between native mip calls. No output on any failure.
pub fn compile_bc7_external(src:&TypedImage,target:TextureFormat,codec:&ExternalBc7Codec<'_>,budget:ExternalBc7Budget,mut cancelled:impl FnMut()->bool)->TextureResult<ExternalBc7Compilation>{
    let f=TextureFormat::from_raw(src.header.format).ok_or("RW_TX_FORMAT_UNSUPPORTED")?;
    let e=SampleEncoding::from_raw(src.header.encoding).ok_or("RW_TX_ENCODING_UNSUPPORTED")?;
    if !matches!((f,target),(TextureFormat::Rgba8Unorm,TextureFormat::Bc7Unorm)|(TextureFormat::Rgba8Srgb,TextureFormat::Bc7Srgb))||!target.accepts(e){return Err("RW_TX_BC7_SOURCE_FORMAT_INVALID");}
    if src.header.width>4096||src.header.height>4096{return Err("RW_TX_BC7_EXTERNAL_EXTENT");}
    validate_carrier(&src.header,&src.mips,src.payload.len() as u64,budget.max_input_bytes,u64::MAX)?;
    let l=plan_layout(target,src.header.width,src.header.height,budget.output.max_tight,budget.output.max_copy)?;
    let blocks=l.tight_bytes/16;
    if blocks>budget.output.max_blocks||src.mips.iter().any(|m|m.byte_count>budget.max_decoded_mip_bytes){return Err("RW_TX_BC7_EXTERNAL_BUDGET");}
    if cancelled(){return Err("RW_TX_CANCELLED");}
    let mut payload=zeroed(usize::try_from(l.tight_bytes).map_err(|_|"RW_TX_SIZE_OVERFLOW")?)?;
    let mut quality=Vec::new();
    for (s,d) in src.mips.iter().zip(&l.mips){
        if cancelled(){return Err("RW_TX_CANCELLED");}
        let input=&src.payload[s.offset as usize..(s.offset+s.byte_count) as usize];
        let output=&mut payload[d.offset as usize..(d.offset+d.byte_count) as usize];
        let mut decoded=zeroed(input.len())?;
        let rc=unsafe{(codec.encode)(s.width,s.height,1,input.as_ptr(),input.len(),output.as_mut_ptr(),output.len(),decoded.as_mut_ptr(),decoded.len())};
        if rc!=0{return Err("RW_TX_BC7_EXTERNAL_FAILED");}
        if cancelled(){return Err("RW_TX_CANCELLED");}
        if output.chunks_exact(16).any(|b|b[0]==0){return Err("RW_TX_BC7_EXTERNAL_BLOCK_INVALID");}
        let mut abs=[0.0f64;4];let mut sq=[0.0f64;4];let mut max=[0.0f64;4];
        for (i,(&a,&b)) in input.iter().zip(&decoded).enumerate(){let c=i%4;let delta=f64::from(a.abs_diff(b))/255.0;abs[c]+=delta;sq[c]+=delta*delta;max[c]=max[c].max(delta);}
        let texels=u64::from(s.width)*u64::from(s.height);let n=texels as f64;
        quality.push(Bc7MipQuality{level:s.level,texels,mean_abs:abs.map(|v|v/n),rmse:sq.map(|v|(v/n).sqrt()),max_abs:max});
    }
    let mut header=src.header;header.format=target as u32;header.payload_bytes=l.tight_bytes;
    validate_carrier(&header,&l.mips,payload.len() as u64,budget.output.max_tight,budget.output.max_copy)?;
    Ok(ExternalBc7Compilation{image:TypedImage{header,mips:l.mips,payload},encoder:DIRECTXTEX_BC7_ENCODER_ID,encoder_build_sha256:codec.build_sha256,blocks,quality})
}
