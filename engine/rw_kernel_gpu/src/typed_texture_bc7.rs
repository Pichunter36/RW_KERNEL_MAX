//! TX.3B.1 explicit bounded BC7 mode-6 reference. NOT a full-mode or
//! production-quality encoder. Source is already typed RGBA8; no resampling,
//! automatic fallback, color reinterpretation, or HDR.
use super::{plan_layout, validate_carrier, SampleEncoding, TextureFormat, TextureResult, TypedImage};

pub const BC7_REFERENCE_ENCODER_ID: &str = "rw.bc7.mode6.reference/1";
const WEIGHTS: [u32;16] = [0,4,9,13,17,21,26,30,34,38,43,47,51,55,60,64];
type Pixel = [u8;4];
fn interpolate(a:Pixel,b:Pixel,i:usize)->Pixel {
    let w=WEIGHTS[i];
    std::array::from_fn(|c| (((64-w)*u32::from(a[c])+w*u32::from(b[c])+32)>>6) as u8)
}
fn distance(a:Pixel,b:Pixel)->u32 {
    a.iter().zip(b).map(|(&x,y)| { let d=i32::from(x)-i32::from(y); (d*d) as u32 }).sum()
}
// Closest byte representable by a 7-bit endpoint plus its shared P-bit.
fn endpoint(v:Pixel,p:u8)->Pixel {
    v.map(|x| if x&1==p {x} else if x==0 {1} else {x-1})
}
fn put(bits:&mut u128,at:&mut u32,v:u32,n:u32){*bits|=u128::from(v)<<*at;*at+=n;}
fn get(bits:u128,at:&mut u32,n:u32)->u32 {let v=((bits>>*at)&((1u128<<n)-1)) as u32;*at+=n;v}
fn pack(mut a:Pixel,mut b:Pixel,mut indices:[u8;16])->[u8;16] {
    // Fixup index 0 omits its high bit. Endpoint reversal is exactly equivalent.
    if indices[0]>=8 { std::mem::swap(&mut a,&mut b); for i in &mut indices {*i=15-*i;} }
    let mut bits=0u128; let mut at=0u32;
    put(&mut bits,&mut at,64,7);
    for c in 0..4 {put(&mut bits,&mut at,u32::from(a[c]>>1),7);put(&mut bits,&mut at,u32::from(b[c]>>1),7);}
    put(&mut bits,&mut at,u32::from(a[0]&1),1);put(&mut bits,&mut at,u32::from(b[0]&1),1);
    for (i,&v) in indices.iter().enumerate(){put(&mut bits,&mut at,u32::from(v),if i==0{3}else{4});}
    debug_assert_eq!(at,128); bits.to_le_bytes()
}
/// Only mode 6 is supported; another valid BC7 mode is not a decode error in
/// general, but is explicitly outside this reference decoder's contract.
pub fn decode_bc7_mode6(block:&[u8;16])->TextureResult<[[u8;4];16]> {
    let bits=u128::from_le_bytes(*block); let mut at=0u32;
    if get(bits,&mut at,7)!=64 {return Err("RW_TX_BC7_MODE_UNSUPPORTED");}
    let mut a=[0u8;4];let mut b=[0u8;4];
    for c in 0..4 {a[c]=(get(bits,&mut at,7) as u8)<<1;b[c]=(get(bits,&mut at,7) as u8)<<1;}
    let pa=get(bits,&mut at,1) as u8;let pb=get(bits,&mut at,1) as u8;
    for c in 0..4 {a[c]|=pa;b[c]|=pb;}
    let out=std::array::from_fn(|i| interpolate(a,b,get(bits,&mut at,if i==0{3}else{4}) as usize));
    debug_assert_eq!(at,128); Ok(out)
}
/// Three endpoint pairs, four P-bit combinations, exact integer RGBA SSE.
/// Constant opaque/transparent alpha is constrained to remain exact.
/// Equal scores retain the first candidate. No random seed or SIMD variation.
pub fn encode_bc7_mode6(values:&[[u8;4];16])->[u8;16] {
    let lo:Pixel=std::array::from_fn(|c|values.iter().map(|p|p[c]).min().unwrap());
    let hi:Pixel=std::array::from_fn(|c|values.iter().map(|p|p[c]).max().unwrap());
    let mean:Pixel=std::array::from_fn(|c|((values.iter().map(|p|u32::from(p[c])).sum::<u32>()+8)/16) as u8);
    let mut far=(0u32,values[0],values[0]);
    for i in 0..16 {for j in i+1..16 {let d=distance(values[i],values[j]);if d>far.0 {far=(d,values[i],values[j]);}}}
    let fixed_alpha=if lo[3]==hi[3] && (lo[3]==0||lo[3]==255){Some(lo[3]&1)}else{None};
    let mut best=(u64::MAX,[0u8;16]);
    for (a,b) in [(lo,hi),(far.1,far.2),(mean,mean)] {
        for pa in 0..=1 {for pb in 0..=1 {
            if fixed_alpha.is_some_and(|p|pa!=p||pb!=p){continue;}
            let a=endpoint(a,pa);let b=endpoint(b,pb);
            let palette:[Pixel;16]=std::array::from_fn(|i|interpolate(a,b,i));
            let mut indices=[0u8;16];let mut score=0u64;
            for (i,&v) in values.iter().enumerate(){
                let mut nearest=(u32::MAX,0u8);
                for (j,&q) in palette.iter().enumerate(){let d=distance(v,q);if d<nearest.0{nearest=(d,j as u8);}}
                indices[i]=nearest.1;score+=u64::from(nearest.0);
            }
            if score<best.0{best=(score,pack(a,b,indices));}
        }}
    }
    best.1
}
#[derive(Clone,Copy,Debug)]
pub struct Bc7Budget {pub max_tight:u64,pub max_copy:u64,pub max_blocks:u64}
#[derive(Clone,Debug)]
pub struct Bc7MipQuality {
    pub level:u32,pub texels:u64,
    /// Normalized code-value errors (sRGB code values for RGB on BC7_SRGB).
    pub mean_abs:[f64;4],pub rmse:[f64;4],pub max_abs:[f64;4],
}
#[derive(Clone,Debug)]
pub struct Bc7Compilation {pub image:TypedImage,pub encoder:&'static str,pub blocks:u64,pub quality:Vec<Bc7MipQuality>}
/// Explicit reference compilation of the complete prefiltered mip-chain.
/// BC7_UNORM accepts LinearColor/RgbaData; BC7_SRGB accepts only SrgbColor.
/// The block budget bounds work (at most 12 candidates per block). No partial
/// result, implicit fallback, or automatic quality acceptance.
pub fn compile_bc7_reference(src:&TypedImage,target:TextureFormat,budget:Bc7Budget,mut cancelled:impl FnMut()->bool)->TextureResult<Bc7Compilation>{
    let source=TextureFormat::from_raw(src.header.format).ok_or("RW_TX_FORMAT_UNSUPPORTED")?;
    let encoding=SampleEncoding::from_raw(src.header.encoding).ok_or("RW_TX_ENCODING_UNSUPPORTED")?;
    if !matches!((source,target),(TextureFormat::Rgba8Unorm,TextureFormat::Bc7Unorm)|(TextureFormat::Rgba8Srgb,TextureFormat::Bc7Srgb)) {return Err("RW_TX_BC7_SOURCE_FORMAT_INVALID");}
    if !target.accepts(encoding){return Err("RW_TX_FORMAT_ENCODING_MISMATCH");}
    validate_carrier(&src.header,&src.mips,src.payload.len() as u64,u64::MAX,u64::MAX)?;
    let layout=plan_layout(target,src.header.width,src.header.height,budget.max_tight,budget.max_copy)?;
    let blocks=layout.tight_bytes/16;
    if blocks>budget.max_blocks{return Err("RW_TX_BC7_WORK_BUDGET_EXCEEDED");}
    if cancelled(){return Err("RW_TX_CANCELLED");}
    let mut payload=Vec::new();payload.try_reserve_exact(usize::try_from(layout.tight_bytes).map_err(|_|"RW_TX_SIZE_OVERFLOW")?).map_err(|_|"RW_TX_ALLOCATION_FAILED")?;
    let mut quality=Vec::new();
    for (input,output) in src.mips.iter().zip(&layout.mips){
        let w=input.width as usize;let h=input.height as usize;
        let mut abs=[0.0f64;4];let mut sq=[0.0f64;4];let mut max=[0.0f64;4];
        for by in 0..output.row_count as usize{for bx in 0..(w+3)/4{
            if cancelled(){return Err("RW_TX_CANCELLED");}
            let mut pixels=[[0u8;4];16];
            for (i,p) in pixels.iter_mut().enumerate(){
                let x=(bx*4+i%4).min(w-1);let y=(by*4+i/4).min(h-1);
                let at=input.offset as usize+y*input.row_bytes as usize+4*x;
                p.copy_from_slice(&src.payload[at..at+4]);
            }
            let block=encode_bc7_mode6(&pixels);let decoded=decode_bc7_mode6(&block)?;
            payload.extend_from_slice(&block);
            for i in 0..16{if bx*4+i%4>=w||by*4+i/4>=h{continue;}
                for c in 0..4{let d=f64::from(pixels[i][c].abs_diff(decoded[i][c]))/255.0;abs[c]+=d;sq[c]+=d*d;max[c]=max[c].max(d);}
            }
        }}
        let texels=u64::from(input.width)*u64::from(input.height);let n=texels as f64;
        quality.push(Bc7MipQuality{level:input.level,texels,mean_abs:abs.map(|v|v/n),rmse:sq.map(|v|(v/n).sqrt()),max_abs:max});
    }
    if cancelled(){return Err("RW_TX_CANCELLED");}
    let mut header=src.header;header.format=target as u32;header.payload_bytes=layout.tight_bytes;
    validate_carrier(&header,&layout.mips,payload.len() as u64,budget.max_tight,budget.max_copy)?;
    Ok(Bc7Compilation{image:TypedImage{header,mips:layout.mips,payload},encoder:BC7_REFERENCE_ENCODER_ID,blocks,quality})
}
