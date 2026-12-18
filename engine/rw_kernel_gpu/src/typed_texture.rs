//! TX.1A: typed, tightly packed CPU payload candidate. Not the active V8 ABI.
//! Input is already prepared normalized RGBA32F; no decoding, mip generation,
//! GPU allocation, resource publication or implicit format selection here.
#[path = "typed_texture_formats.generated.rs"]
mod formats;
pub use formats::{SampleEncoding, TextureFormat};
use rw_material_contracts::{prepared::{PreparedImage, TextureInterpretation}, physical_field::PhysicalField};

pub const CARRIER_VERSION: u32 = 0x0001_0000;
pub const MAX_EXTENT: u32 = 16384;
pub const MAX_MIPS: u32 = 15;
pub type TextureResult<T> = Result<T, &'static str>;

/// In-process candidate metadata (not a serialized file or exported DLL ABI).
/// Payload/mip slices are separately borrowed; no pointer is stored here.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureHeader {
    pub version: u32,
    pub struct_size: u32,
    pub format: u32,
    pub encoding: u32,
    pub width: u32,
    pub height: u32,
    pub mip_count: u32,
    pub reserved: u32,
    pub payload_bytes: u64,
    pub source_identity: [u8; 32],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MipLayout {
    pub level: u32,
    pub width: u32,
    pub height: u32,
    pub row_count: u32,
    pub offset: u64,
    pub row_bytes: u64,
    pub byte_count: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopyLayout {
    pub offset: u64,
    pub row_pitch: u64,
    pub row_bytes: u64,
    pub row_count: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextureLayout {
    pub mips: Vec<MipLayout>,
    pub copy: Vec<CopyLayout>,
    pub tight_bytes: u64,
    /// Conservative aligned copy buffer size, NOT GetCopyableFootprints or VRAM.
    pub copy_bytes: u64,
}
fn mul(a: u64, b: u64) -> TextureResult<u64> { a.checked_mul(b).ok_or("RW_TX_SIZE_OVERFLOW") }
fn add(a: u64, b: u64) -> TextureResult<u64> { a.checked_add(b).ok_or("RW_TX_SIZE_OVERFLOW") }
fn align(a: u64, b: u64) -> TextureResult<u64> { Ok(add(a,b-1)? & !(b-1)) }

/// Full, canonical mip-chain, including NPOT and 1xN. Both budgets checked
/// before payload allocation; tight and predicted padded footprints are distinct.
pub fn plan_layout(format: TextureFormat, width: u32, height: u32, max_tight: u64, max_copy: u64) -> TextureResult<TextureLayout> {
    if width == 0 || height == 0 || width > MAX_EXTENT || height > MAX_EXTENT {
        return Err("RW_TX_EXTENT_INVALID");
    }
    let block = format.block_extent();
    if width % block != 0 || height % block != 0 { return Err("RW_TX_BC_BASE_ALIGNMENT"); }
    let (mut w, mut h) = (width, height);
    let (mut tight, mut copy_bytes) = (0u64, 0u64);
    let mut mips = Vec::new();
    let mut copy = Vec::new();
    loop {
        let rows = (h + block - 1) / block;
        let row_bytes = mul(u64::from((w + block - 1) / block), u64::from(format.bytes_per_block()))?;
        let byte_count = mul(row_bytes, u64::from(rows))?;
        let row_pitch = align(row_bytes, 256)?;
        let copy_offset = align(copy_bytes, 512)?;
        let next_tight = add(tight, byte_count)?;
        let next_copy = add(copy_offset, mul(row_pitch, u64::from(rows))?)?;
        if next_tight > max_tight || next_copy > max_copy { return Err("RW_TX_BUDGET_EXCEEDED"); }
        mips.push(MipLayout { level: mips.len() as u32, width:w, height:h, row_count:rows, offset:tight, row_bytes, byte_count });
        copy.push(CopyLayout { offset:copy_offset, row_pitch, row_bytes, row_count:rows });
        tight = next_tight;
        copy_bytes = next_copy;
        if w == 1 && h == 1 { break; }
        w = (w/2).max(1);
        h = (h/2).max(1);
    }
    Ok(TextureLayout { mips, copy, tight_bytes:tight, copy_bytes })
}

pub fn validate_carrier(header: &TextureHeader, mips: &[MipLayout], payload_len: u64, max_tight: u64, max_copy: u64) -> TextureResult<TextureLayout> {
    if header.version != CARRIER_VERSION || header.struct_size != 72 || header.reserved != 0 || header.mip_count == 0 || header.mip_count > MAX_MIPS || mips.len() != header.mip_count as usize {
        return Err("RW_TX_HEADER_INVALID");
    }
    let format = TextureFormat::from_raw(header.format).ok_or("RW_TX_FORMAT_UNSUPPORTED")?;
    let encoding = SampleEncoding::from_raw(header.encoding).ok_or("RW_TX_ENCODING_UNSUPPORTED")?;
    if !format.accepts(encoding) { return Err("RW_TX_FORMAT_ENCODING_MISMATCH"); }
    let layout = plan_layout(format,header.width,header.height,max_tight,max_copy)?;
    if layout.mips.as_slice() != mips || layout.tight_bytes != header.payload_bytes || payload_len != header.payload_bytes { return Err("RW_TX_MIP_LAYOUT_INVALID"); }
    Ok(layout)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncodeRequest {
    pub format: TextureFormat,
    pub encoding: SampleEncoding,
    /// Only ScalarData uses this selection. Other encodings require zero.
    pub scalar_channel: u8,
}
#[derive(Clone, Debug)]
pub struct TypedImage {
    pub header: TextureHeader,
    pub mips: Vec<MipLayout>,
    pub payload: Vec<u8>,
}
fn parse_identity(s: &str) -> TextureResult<[u8;32]> {
    if s.len()!=64 || !s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) { return Err("RW_TX_SOURCE_IDENTITY_INVALID"); }
    let mut out = [0u8;32];
    for (i,b) in out.iter_mut().enumerate() { *b = u8::from_str_radix(&s[i*2..i*2+2],16).map_err(|_|"RW_TX_SOURCE_IDENTITY_INVALID")?; }
    Ok(out)
}
fn srgb(x: f32) -> f32 { if x <= 0.0031308 { 12.92*x } else { 1.055*x.powf(1.0/2.4)-0.055 } }
fn unorm8(x: f32) -> u8 { (f64::from(x)*255.0).round() as u8 }
fn unorm16(x: f32) -> u16 { (f64::from(x)*65535.0).round() as u16 }
/// IEEE binary16, round to nearest ties to even. Restricted by admission to
/// finite normalized [0,1] input; no HDR/signed metric support claimed in TX.1A.
fn half(x: f32) -> u16 {
    let bits = x.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 255) as i32 - 127 + 15;
    let frac = bits & 0x7fffff;
    if exp < -10 { return sign; }
    let rounded = |value: u32, shift: u32| {
        let q = value >> shift;
        let tail = value & ((1u32 << shift)-1);
        let midpoint = 1u32 << (shift-1);
        q + if tail > midpoint || (tail == midpoint && q & 1 != 0) { 1 } else { 0 }
    };
    if exp <= 0 { return sign | rounded(frac | 0x800000, (14-exp) as u32) as u16; }
    sign | (((exp as u32) << 10) + rounded(frac,13)) as u16
}

/// Explicit typed packing of already-prepared data. This is not a semantic mip
/// compiler: the input mip chain is retained exactly (except requested quantization).
/// Full XYZ normal encoding preserves the input channels; positive-Z XY reconstruction
/// is admitted only for unit XYZ with nonnegative Z. Source interpretation must match.
pub fn compile_typed_image(src: &PreparedImage, req: EncodeRequest, max_tight: u64, max_copy: u64) -> TextureResult<TypedImage> {
    compile_typed_image_impl(src,req,None,max_tight,max_copy)
}
/// Separate explicit entry; ordinary typed packing remains normalized-only.
pub fn compile_physical_typed_image(src:&PreparedImage, field:PhysicalField, max_tight:u64,max_copy:u64)->TextureResult<TypedImage>{
    let req=if field.is_rgb(){EncodeRequest{format:TextureFormat::Rgba32Float,encoding:SampleEncoding::LinearColor,scalar_channel:0}}else{EncodeRequest{format:TextureFormat::R32Float,encoding:SampleEncoding::ScalarData,scalar_channel:0}};
    compile_typed_image_impl(src,req,Some(field),max_tight,max_copy)
}
fn compile_typed_image_impl(src:&PreparedImage,req:EncodeRequest,physical:Option<PhysicalField>,max_tight:u64,max_copy:u64)->TextureResult<TypedImage>{
    use SampleEncoding::*;
    use TextureFormat::*;
    if req.format.block_extent()!=1 { return Err("RW_TX_USE_BLOCK_COMPILER"); }
    if !req.format.accepts(req.encoding) { return Err("RW_TX_FORMAT_ENCODING_MISMATCH"); }
    if (req.encoding==ScalarData && req.scalar_channel>3) || (req.encoding!=ScalarData && req.scalar_channel!=0) { return Err("RW_TX_CHANNEL_INVALID"); }
    let interpretation = if matches!(req.encoding,LinearColor|SrgbColor) { TextureInterpretation::LinearColor } else { TextureInterpretation::Data };
    if src.interpretation!=interpretation { return Err("RW_TX_INTERPRETATION_INVALID"); }
    let identity = parse_identity(&src.identity)?;
    let base = src.levels.first().ok_or("RW_TX_MIP_LAYOUT_INVALID")?;
    let layout = plan_layout(req.format,base.width,base.height,max_tight,max_copy)?;
    if src.levels.len()!=layout.mips.len() { return Err("RW_TX_MIP_LAYOUT_INVALID"); }
    for (l,m) in src.levels.iter().zip(&layout.mips) {
        if l.width!=m.width || l.height!=m.height || l.pixels.len() as u64!=mul(u64::from(m.width),u64::from(m.height))? { return Err("RW_TX_MIP_LAYOUT_INVALID"); }
        if l.pixels.iter().any(|p| !physical.map_or_else(||p.iter().all(|v|v.is_finite()&&(0.0..=1.0).contains(v)),|field|field.valid_pixel(*p))) { return Err("RW_TX_TEXEL_RANGE_INVALID"); }
        if req.encoding==NormalXyUnorm {
            for p in l.pixels.iter() {
                let norm2=p[..3].iter().map(|&v|(f64::from(v)*2.0-1.0).powi(2)).sum::<f64>();
                if p[2]<0.5 || (norm2-1.0).abs()>2.0e-5 {return Err("RW_TX_NORMAL_XY_NOT_RECONSTRUCTIBLE");}
            }
        }
        if req.encoding==HeightBoundsRgUnorm && l.pixels.iter().any(|p|p[0]>p[1] || p[2]!=0.0 || p[3]!=1.0) {return Err("RW_TX_HEIGHT_BOUNDS_INVALID");}
    }
    let size = usize::try_from(layout.tight_bytes).map_err(|_|"RW_TX_SIZE_OVERFLOW")?;
    let mut payload = Vec::new();
    payload.try_reserve_exact(size).map_err(|_|"RW_TX_ALLOCATION_FAILED")?;
    for l in &src.levels { for p in l.pixels.iter() {
        let scalar = p[usize::from(req.scalar_channel)];
        match req.format {
            Bc4Unorm | Bc5Unorm | Bc7Unorm | Bc7Srgb => return Err("RW_TX_USE_BLOCK_COMPILER"),
            R8Unorm => payload.push(unorm8(scalar)),
            Rg8Unorm => payload.extend_from_slice(&[unorm8(p[0]),unorm8(p[1])]),
            Rgba8Unorm => payload.extend_from_slice(&p.map(unorm8)),
            Rgba8Srgb => payload.extend_from_slice(&[unorm8(srgb(p[0])),unorm8(srgb(p[1])),unorm8(srgb(p[2])),unorm8(p[3])]),
            R16Unorm => payload.extend_from_slice(&unorm16(scalar).to_le_bytes()),
            Rg16Unorm if req.encoding==HeightBoundsRgUnorm => {
                // Directional rounding preserves conservative normalized bounds.
                payload.extend_from_slice(&((f64::from(p[0])*65535.0).floor() as u16).to_le_bytes());
                payload.extend_from_slice(&((f64::from(p[1])*65535.0).ceil() as u16).to_le_bytes());
            },
            Rg16Unorm => for v in &p[..2] { payload.extend_from_slice(&unorm16(*v).to_le_bytes()); },
            R16Float => payload.extend_from_slice(&half(scalar).to_le_bytes()),
            R32Float => payload.extend_from_slice(&scalar.to_le_bytes()),
            Rgba16Float => for v in p { payload.extend_from_slice(&half(*v).to_le_bytes()); },
            Rgba32Float => for v in p { payload.extend_from_slice(&v.to_le_bytes()); },
        }
    }}
    let header = TextureHeader { version:CARRIER_VERSION,struct_size:72,format:req.format as u32,encoding:req.encoding as u32,width:base.width,height:base.height,mip_count:layout.mips.len() as u32,reserved:0,payload_bytes:layout.tight_bytes,source_identity:identity };
    validate_carrier(&header,&layout.mips,payload.len() as u64,max_tight,max_copy)?;
    Ok(TypedImage {header,mips:layout.mips,payload})
}

#[path = "typed_texture_bc.rs"]
mod bc;
pub use bc::{compile_bc45, decode_bc4_block, decode_bc5_block, encode_bc4_block, encode_bc5_block, BlockBudget, BlockCompilation, MipQuality, ENCODER_ID};

#[path = "typed_texture_bc7.rs"]
mod bc7;
pub use bc7::{compile_bc7_reference, decode_bc7_mode6, encode_bc7_mode6, Bc7Budget, Bc7Compilation, Bc7MipQuality, BC7_REFERENCE_ENCODER_ID};

#[path = "typed_texture_bc7_external.rs"]
mod bc7_external;
pub use bc7_external::{compile_bc7_external,ExternalBc7Codec,ExternalBc7Budget,ExternalBc7Compilation,Bc7AbiFn,Bc7MipFn,EXTERNAL_BC7_ABI,DIRECTXTEX_BC7_ENCODER_ID};
