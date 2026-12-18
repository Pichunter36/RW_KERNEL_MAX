//! TX.3A bounded reference BC4/BC5 UNORM encoder. Input is validated R8/RG8
//! tight mip data. No source decoding, implicit conversion, cache or GPU calls.
use super::{plan_layout, validate_carrier, SampleEncoding, TextureFormat, TextureResult, TypedImage};

pub const ENCODER_ID: &str = "rw.bc45.unorm.reference/1";

// All palette entries expressed in units of 1/(35*255). 35 is the common
// denominator for the two BC4 interpolation modes. No float encoder decisions.
fn palette(a: u8, b: u8) -> [u32; 8] {
    let a = u32::from(a);
    let b = u32::from(b);
    let mut p = [a * 35, b * 35, 0, 0, 0, 0, 0, 0];
    if a > b {
        for i in 1..=6 { p[i+1] = ((7-i as u32)*a + i as u32*b)*5; }
    } else {
        for i in 1..=4 { p[i+1] = ((5-i as u32)*a + i as u32*b)*7; }
        p[7] = 255*35;
    }
    p
}

fn candidate(values: &[u8;16], a: u8, b: u8) -> (u64,[u8;8]) {
    let p = palette(a,b);
    let mut score = 0u64;
    let mut bits = 0u64;
    for (i,&v) in values.iter().enumerate() {
        let v = u32::from(v)*35;
        let mut best = (u32::MAX,0usize);
        for (j,&entry) in p.iter().enumerate() {
            let delta = entry.abs_diff(v);
            if delta < best.0 { best = (delta,j); }
        }
        score += u64::from(best.0)*u64::from(best.0);
        bits |= (best.1 as u64) << (3*i);
    }
    let mut block = [0u8;8];
    block[0]=a; block[1]=b;
    block[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    (score,block)
}

/// Fixed candidate order: eight-entry extrema, six-entry extrema, and
/// six-entry interior extrema (if present). First candidate wins equal SSE.
pub fn encode_bc4_block(values: &[u8;16]) -> [u8;8] {
    let lo = *values.iter().min().unwrap();
    let hi = *values.iter().max().unwrap();
    if lo==hi { return [lo,hi,0,0,0,0,0,0]; }
    let mut best = candidate(values,hi,lo);
    let reverse = candidate(values,lo,hi);
    if reverse.0 < best.0 { best=reverse; }
    if let (Some(&a),Some(&b)) = (values.iter().filter(|&&v|v>0&&v<255).min(), values.iter().filter(|&&v|v>0&&v<255).max()) {
        let interior = candidate(values,a,b);
        if interior.0 < best.0 { best=interior; }
    }
    best.1
}

/// Ideal UNORM reference decode; device interpolation tolerances are tested
/// independently. Row-major indices, least significant bit first.
pub fn decode_bc4_block(block: &[u8;8]) -> [f32;16] {
    let p = palette(block[0],block[1]);
    let mut bytes = [0u8;8];
    bytes[..6].copy_from_slice(&block[2..]);
    let bits = u64::from_le_bytes(bytes);
    std::array::from_fn(|i| p[((bits>>(3*i))&7) as usize] as f32 / 8925.0)
}
pub fn encode_bc5_block(r: &[u8;16], g: &[u8;16]) -> [u8;16] {
    let mut block = [0u8;16];
    block[..8].copy_from_slice(&encode_bc4_block(r));
    block[8..].copy_from_slice(&encode_bc4_block(g));
    block
}
pub fn decode_bc5_block(block: &[u8;16]) -> [[f32;2];16] {
    let r=decode_bc4_block(block[..8].try_into().unwrap());
    let g=decode_bc4_block(block[8..].try_into().unwrap());
    std::array::from_fn(|i| [r[i],g[i]])
}

#[derive(Clone,Copy,Debug)]
pub struct BlockBudget {
    pub max_tight: u64,
    pub max_copy: u64,
    /// Number of BC4 channel blocks (BC5 counts twice).
    pub max_channel_blocks: u64,
}
#[derive(Clone,Debug)]
pub struct MipQuality {
    pub level: u32,
    pub texels: u64,
    pub mean_abs: [f64;2],
    pub rmse: [f64;2],
    pub max_abs: [f64;2],
    /// Relative to input quantized XY, not original float XYZ.
    pub normal_mean_degrees: Option<f64>,
    pub normal_max_degrees: Option<f64>,
}
#[derive(Clone,Debug)]
pub struct BlockCompilation {
    pub image: TypedImage,
    pub encoder: &'static str,
    pub channel_blocks: u64,
    pub quality: Vec<MipQuality>,
}
fn normal(xy: [f32;2]) -> [f64;3] {
    let x=2.0*f64::from(xy[0])-1.0;
    let y=2.0*f64::from(xy[1])-1.0;
    let z=(1.0-x*x-y*y).max(0.0).sqrt();
    let norm=(x*x+y*y+z*z).sqrt();
    [x/norm,y/norm,z/norm]
}
fn angle(a: [f32;2], b: [f32;2]) -> f64 {
    let a=normal(a); let b=normal(b);
    (a[0]*b[0]+a[1]*b[1]+a[2]*b[2]).clamp(-1.0,1.0).acos().to_degrees()
}

/// Explicit R8->BC4 or RG8->BC5 only. The caller supplies the validated
/// immutable typed input and decides whether reported quality is acceptable.
/// Edge texels replicate within each mip block; logical extent is unchanged.
/// No partial result returned on cancellation or validation failure.
pub fn compile_bc45(src: &TypedImage, target: TextureFormat, budget: BlockBudget, mut cancelled: impl FnMut()->bool) -> TextureResult<BlockCompilation> {
    let source_format=TextureFormat::from_raw(src.header.format).ok_or("RW_TX_FORMAT_UNSUPPORTED")?;
    let encoding=SampleEncoding::from_raw(src.header.encoding).ok_or("RW_TX_ENCODING_UNSUPPORTED")?;
    let channels=match (source_format,target) {
        (TextureFormat::R8Unorm,TextureFormat::Bc4Unorm)=>1usize,
        (TextureFormat::Rg8Unorm,TextureFormat::Bc5Unorm)=>2usize,
        _=>return Err("RW_TX_BC_SOURCE_FORMAT_INVALID"),
    };
    if !target.accepts(encoding) { return Err("RW_TX_FORMAT_ENCODING_MISMATCH"); }
    // The output ceilings are intentionally separate from caller-owned input.
    validate_carrier(&src.header,&src.mips,src.payload.len() as u64,u64::MAX,u64::MAX)?;
    let layout=plan_layout(target,src.header.width,src.header.height,budget.max_tight,budget.max_copy)?;
    let channel_blocks=layout.tight_bytes/8;
    if channel_blocks>budget.max_channel_blocks { return Err("RW_TX_BC_WORK_BUDGET_EXCEEDED"); }
    if cancelled() { return Err("RW_TX_CANCELLED"); }
    let size=usize::try_from(layout.tight_bytes).map_err(|_|"RW_TX_SIZE_OVERFLOW")?;
    let mut payload=Vec::new();
    payload.try_reserve_exact(size).map_err(|_|"RW_TX_ALLOCATION_FAILED")?;
    let mut quality=Vec::new();
    let is_normal=encoding==SampleEncoding::NormalXyUnorm;
    for (input,output) in src.mips.iter().zip(&layout.mips) {
        let mut abs=[0.0f64;2]; let mut sq=[0.0f64;2]; let mut max=[0.0f64;2];
        let mut normal_sum=0.0f64; let mut normal_max=0.0f64;
        let w=input.width as usize; let h=input.height as usize;
        for by in 0..output.row_count as usize { for bx in 0..(w+3)/4 {
            if cancelled() { return Err("RW_TX_CANCELLED"); }
            let mut lanes=[[0u8;16];2];
            for i in 0..16 {
                let x=(bx*4+i%4).min(w-1); let y=(by*4+i/4).min(h-1);
                let start=input.offset as usize+y*input.row_bytes as usize+x*channels;
                for c in 0..channels { lanes[c][i]=src.payload[start+c]; }
            }
            let r=encode_bc4_block(&lanes[0]); payload.extend_from_slice(&r);
            let mut decoded=[[0.0f32;16];2]; decoded[0]=decode_bc4_block(&r);
            if channels==2 { let g=encode_bc4_block(&lanes[1]); payload.extend_from_slice(&g); decoded[1]=decode_bc4_block(&g); }
            for i in 0..16 {
                if bx*4+i%4>=w || by*4+i/4>=h { continue; }
                for c in 0..channels {
                    let d=(f64::from(decoded[c][i])-f64::from(lanes[c][i])/255.0).abs();
                    abs[c]+=d; sq[c]+=d*d; max[c]=max[c].max(d);
                }
                if is_normal {
                    let d=angle([f32::from(lanes[0][i])/255.0,f32::from(lanes[1][i])/255.0],[decoded[0][i],decoded[1][i]]);
                    normal_sum+=d; normal_max=normal_max.max(d);
                }
            }
        }}
        let texels=(w*h) as u64; let n=texels as f64;
        quality.push(MipQuality{level:output.level,texels,mean_abs:abs.map(|v|v/n),rmse:sq.map(|v|(v/n).sqrt()),max_abs:max,normal_mean_degrees:is_normal.then_some(normal_sum/n),normal_max_degrees:is_normal.then_some(normal_max)});
    }
    if cancelled() { return Err("RW_TX_CANCELLED"); }
    let mut header=src.header;
    header.format=target as u32; header.payload_bytes=layout.tight_bytes;
    validate_carrier(&header,&layout.mips,payload.len() as u64,budget.max_tight,budget.max_copy)?;
    Ok(BlockCompilation{image:TypedImage{header,mips:layout.mips,payload},encoder:ENCODER_ID,channel_blocks,quality})
}
