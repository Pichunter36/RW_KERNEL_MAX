//! Bounded CPU reference texture pipeline. No GPU upload, host filesystem or
//! runtime material execution. Explicit descriptor interpretation, not ICC inference.
use crate::{diagnostic, validate_texture_metadata};
use crate::contracts::{Diagnostic, Texture};
use crate::resources::TextureLease;
use png::{BitDepth, ColorType, Decoder, Limits, Transformations};
use std::io::Cursor;

pub use crate::contracts::prepared::AddressMode;

/// Top-left row order, RGBA32F. Missing alpha is 1; grayscale is replicated.
/// RGB is linear for color textures, unchanged normalized values for data.
/// Alpha is always linear, straight. No normal-map renormalization or opacity coverage.
pub struct DecodedTexture {
    width: u32,
    height: u32,
    pixels: Vec<[f32; 4]>,
}
impl DecodedTexture {
    pub fn width(&self) -> u32 { self.width }
    pub fn height(&self) -> u32 { self.height }
    pub fn pixels(&self) -> &[[f32; 4]] { &self.pixels }
    /// Normalized UV, top-left origin, half-texel center convention. CPU reference
    /// only; actual RT ray footprints and GPU mip filters are still to be implemented.
    pub fn sample_bilinear(&self, uv: [f64; 2], u: AddressMode, v: AddressMode) -> Result<[f32; 4], Diagnostic> {
        sample_rgba(&self.pixels,self.width,self.height,uv,u,v)
    }
}
/// Shared CPU reference for decoded and prepared mip images.
pub(crate) fn sample_rgba(pixels:&[[f32;4]],width:u32,height:u32,uv:[f64;2],u:AddressMode,v:AddressMode)->Result<[f32;4],Diagnostic>{
    sample_rgba_mapped(pixels,width,height,uv,u,v,|p|p)
}
/// Transform each of the four source texels before bilinear filtering. Used by
/// signed normal reference preview; no temporary full image or second sampler.
pub(crate) fn sample_rgba_mapped(pixels:&[[f32;4]],width:u32,height:u32,uv:[f64;2],u:AddressMode,v:AddressMode,map:impl Fn([f32;4])->[f32;4])->Result<[f32;4],Diagnostic>{
    if width==0||height==0||(width as usize).checked_mul(height as usize)!=Some(pixels.len())||!uv.iter().all(|x| x.is_finite()) { return Err(fail("TEXTURE_UV_INVALID", "Invalid image layout or non-finite texture coordinate")); }
    let (x0,x1,fx)=axis(uv[0],width,u);
    let (y0,y1,fy)=axis(uv[1],height,v);
    let texel=|x:usize,y:usize| map(pixels[y*width as usize+x]);
    let (a,b,c,d)=(texel(x0,y0),texel(x1,y0),texel(x0,y1),texel(x1,y1));
    Ok(std::array::from_fn(|i| { let top=a[i]+(b[i]-a[i])*fx; let bottom=c[i]+(d[i]-c[i])*fx; top+(bottom-top)*fy }))
}
/// Shared top-left texel-center footprint for verified non-normalized physical
/// artifacts. The caller must validate layout and texels. Coordinates use the
/// same addressing as the ordinary CPU sampler; weights are convex FP64.
pub fn bilinear_footprint(width:u32,height:u32,uv:[f64;2],u:AddressMode,v:AddressMode)->Result<[(usize,usize,f64);4],Diagnostic>{
    if width==0||height==0||!uv.iter().all(|x|x.is_finite()){return Err(fail("TEXTURE_UV_INVALID","Invalid physical image layout or coordinate"));}
    let (x0,x1,fx)=axis(uv[0],width,u);let (y0,y1,fy)=axis(uv[1],height,v);
    let (fx,fy)=(f64::from(fx),f64::from(fy));
    Ok([(x0,y0,(1.0-fx)*(1.0-fy)),(x1,y0,fx*(1.0-fy)),(x0,y1,(1.0-fx)*fy),(x1,y1,fx*fy)])
}
fn axis(t:f64, n:u32, mode:AddressMode)->(usize,usize,f32) {
    let t=match mode { AddressMode::Repeat=>t.rem_euclid(1.0), AddressMode::Clamp=>t.clamp(0.0,1.0), AddressMode::Mirror=>{let p=t.rem_euclid(2.0);if p>1.0 {2.0-p}else{p}} };
    let x=t*f64::from(n)-0.5;
    let i=x.floor() as i64;
    let n=i64::from(n);
    let addr=|i:i64| -> usize { (match mode {AddressMode::Repeat=>i.rem_euclid(n), _=>i.clamp(0,n-1)}) as usize };
    (addr(i),addr(i+1),(x-i as f64) as f32)
}
fn fail(code:&str,message:&str)->Diagnostic { diagnostic(code,"imageEntry",message) }
fn srgb_to_linear(x:f32)->f32 { if x<=0.04045 { x/12.92 } else { ((x+0.055)/1.055).powf(2.4) } }
fn channels(c:ColorType)->Option<u8> { match c {ColorType::Grayscale=>Some(1),ColorType::GrayscaleAlpha=>Some(2),ColorType::Rgb=>Some(3),ColorType::Rgba=>Some(4),ColorType::Indexed=>None} }
fn bits(d:BitDepth)->Option<u8> { match d {BitDepth::Eight=>Some(8),BitDepth::Sixteen=>Some(16),_=>None} }
/// Strict first executable subset: static PNG, grayscale/GA/RGB/RGBA 8 or 16
/// bit. No implicit profile or alpha reinterpretation; palette/tRNS/APNG/ICC
/// are rejected rather than silently normalized. Metadata must match payload.
/// max_working_bytes includes raw output, RGBA32F and decoder allowance;
/// caller owns encoded input memory and total multi-image cache policy.
pub fn decode_png(bytes:&[u8], meta:&Texture, max_working_bytes:usize)->Result<DecodedTexture,Diagnostic> {
    validate_texture_metadata(meta)?;
    if meta.encoding!="png" { return Err(fail("TEXTURE_DECODER_UNSUPPORTED","Only static PNG is executable in MAT-1C")); }
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") { return Err(fail("TEXTURE_SIGNATURE_INVALID","Invalid PNG signature")); }
    if (matches!(meta.channels,2|4))!=(meta.alpha_semantics=="straight") {return Err(fail("TEXTURE_ALPHA_UNSUPPORTED","Explicit straight alpha required for GA/RGBA"));}
    let count=(meta.width as usize).checked_mul(meta.height as usize).ok_or_else(||fail("TEXTURE_BUDGET_EXCEEDED","Pixel count overflow"))?;
    let stride=usize::from(meta.channels)*usize::from(meta.bit_depth/8);
    let raw_len=count.checked_mul(stride).ok_or_else(||fail("TEXTURE_BUDGET_EXCEEDED","Raw size overflow"))?;
    let output_len=count.checked_mul(16).ok_or_else(||fail("TEXTURE_BUDGET_EXCEEDED","Output size overflow"))?;
    let caller_bytes=raw_len.checked_add(output_len).ok_or_else(||fail("TEXTURE_BUDGET_EXCEEDED","Working size overflow"))?;
    let decoder_bytes=max_working_bytes.checked_sub(caller_bytes).filter(|v| *v>=64*1024).ok_or_else(||fail("TEXTURE_BUDGET_EXCEEDED","Insufficient decoded image and decoder budget"))?;
    // Decoder's limits are best-effort for its own internal allocations.
    let mut decoder=Decoder::new_with_limits(Cursor::new(bytes),Limits{bytes:decoder_bytes});
    decoder.set_transformations(Transformations::IDENTITY);
    decoder.set_ignore_text_chunk(true);
    let mut reader=decoder.read_info().map_err(|e|fail("TEXTURE_DECODE_FAILED",&e.to_string()))?;
    let info=reader.info();
    if info.width!=meta.width || info.height!=meta.height || channels(info.color_type)!=Some(meta.channels) || bits(info.bit_depth)!=Some(meta.bit_depth) {
        return Err(fail("TEXTURE_DESCRIPTOR_MISMATCH","PNG header differs from pinned descriptor or unsupported storage format"));
    }
    if info.animation_control.is_some() || info.trns.is_some() || info.icc_profile.is_some() {
        return Err(fail("TEXTURE_PNG_FEATURE_UNSUPPORTED","APNG, tRNS and embedded ICC profiles require an explicit import conversion"));
    }
    if reader.output_buffer_size()!=Some(raw_len) {return Err(fail("TEXTURE_DESCRIPTOR_MISMATCH","Unexpected PNG output size"));}
    let mut raw=Vec::new();raw.try_reserve_exact(raw_len).map_err(|_|fail("TEXTURE_ALLOCATION_FAILED","PNG output allocation failed"))?;raw.resize(raw_len,0);
    let frame=reader.next_frame(&mut raw).map_err(|e|fail("TEXTURE_DECODE_FAILED",&e.to_string()))?;
    if frame.width!=meta.width || frame.height!=meta.height || frame.buffer_size()!=raw_len {return Err(fail("TEXTURE_DESCRIPTOR_MISMATCH","Unexpected PNG frame layout"));}
    reader.finish().map_err(|e|fail("TEXTURE_DECODE_FAILED",&e.to_string()))?;
    drop(reader);
    let mut pixels=Vec::new();pixels.try_reserve_exact(count).map_err(|_|fail("TEXTURE_ALLOCATION_FAILED","RGBA allocation failed"))?;
    for pixel in raw.chunks_exact(stride) {
        let read=|i:usize| if meta.bit_depth==8 {f32::from(pixel[i])/255.0} else {f32::from(u16::from_be_bytes([pixel[i*2],pixel[i*2+1]]))/65535.0};
        let color=|i:usize| {let x=read(i);if meta.color_encoding=="srgb" {srgb_to_linear(x)} else {x}};
        let rgba=match meta.channels {1=>[color(0),color(0),color(0),1.0],2=>[color(0),color(0),color(0),read(1)],3=>[color(0),color(1),color(2),1.0],4=>[color(0),color(1),color(2),read(3)],_=>unreachable!()};
        pixels.push(rgba);
    }
    Ok(DecodedTexture{width:meta.width,height:meta.height,pixels})
}
/// Decode already verified immutable bytes without reopening a file or changing revision.
pub fn decode_texture(lease:&TextureLease,max_working_bytes:usize)->Result<DecodedTexture,Diagnostic>{
    match lease.metadata().encoding.as_str(){
        "png"=>decode_png(lease.bytes(),lease.metadata(),max_working_bytes),
        _=>Err(fail("TEXTURE_DECODER_UNSUPPORTED","No executable decoder for source encoding")),
    }
}

/// Reference mip pyramid for linear/data scalar and color signals. Semantic
/// normal, straight-alpha and opacity coverage filtering are not implemented.
pub struct TextureMipChain { levels: Vec<DecodedTexture> }
impl TextureMipChain {
    pub fn levels(&self)->&[DecodedTexture] { &self.levels }
    pub(crate) fn into_prepared(self)->Vec<crate::contracts::prepared::PreparedMip> {
        self.levels.into_iter().map(|m|crate::contracts::prepared::PreparedMip{width:m.width,height:m.height,pixels:std::sync::Arc::new(m.pixels)}).collect()
    }
    pub fn sample_trilinear(&self,uv:[f64;2],lod:f64,u:AddressMode,v:AddressMode)->Result<[f32;4],Diagnostic>{
        if !lod.is_finite(){return Err(fail("TEXTURE_LOD_INVALID","Non-finite LOD"));}
        let level=lod.clamp(0.0,(self.levels.len()-1) as f64);
        let lo=level.floor() as usize;let hi=(lo+1).min(self.levels.len()-1);
        let a=self.levels[lo].sample_bilinear(uv,u,v)?;let b=self.levels[hi].sample_bilinear(uv,u,v)?;
        let f=(level-lo as f64) as f32;
        Ok(std::array::from_fn(|i|a[i]+(b[i]-a[i])*f))
    }
}
impl DecodedTexture {
    /// Transfer decoded base pixels without building the legacy mip chain.
    pub fn into_prepared_base(self) -> crate::contracts::prepared::PreparedMip {
        crate::contracts::prepared::PreparedMip { width: self.width, height: self.height, pixels: std::sync::Arc::new(self.pixels) }
    }
    /// Consumes the base image; budget covers all retained RGBA32F pixel arrays.
    pub fn into_mip_chain(self,max_rgba_bytes:usize)->Result<TextureMipChain,Diagnostic>{
        let mut w=self.width;let mut h=self.height;let mut needed=0usize;
        loop {
            let n=(w as usize).checked_mul(h as usize).and_then(|v|v.checked_mul(16)).ok_or_else(||fail("TEXTURE_BUDGET_EXCEEDED","Mip size overflow"))?;
            needed=needed.checked_add(n).ok_or_else(||fail("TEXTURE_BUDGET_EXCEEDED","Mip chain size overflow"))?;
            if needed>max_rgba_bytes{return Err(fail("TEXTURE_BUDGET_EXCEEDED","Mip chain exceeds retained pixel budget"));}
            if w==1&&h==1{break;}
            w=(w/2).max(1);h=(h/2).max(1);
        }
        let mut levels=vec![self];
        while levels.last().unwrap().width>1||levels.last().unwrap().height>1 {
            let src=levels.last().unwrap();let w=(src.width/2).max(1);let h=(src.height/2).max(1);
            let mut pixels=Vec::new();pixels.try_reserve_exact(w as usize*h as usize).map_err(|_|fail("TEXTURE_ALLOCATION_FAILED","Mip allocation failed"))?;
            let sw=u64::from(src.width);let sh=u64::from(src.height);let dw=u64::from(w);let dh=u64::from(h);
            for y in 0..dh {for x in 0..dw {
                // Integer overlap in scaled source coordinates: no lost NPOT edge texels.
                let x0=x*sw;let x1=(x+1)*sw;let y0=y*sh;let y1=(y+1)*sh;
                let mut acc=[0.0f64;4];
                for sy in y0/dh..(y1+dh-1)/dh {for sx in x0/dw..(x1+dw-1)/dw {
                    let wx=x1.min((sx+1)*dw)-x0.max(sx*dw);
                    let wy=y1.min((sy+1)*dh)-y0.max(sy*dh);
                    let weight=(wx*wy) as f64;let p=src.pixels[(sy*sw+sx) as usize];
                    for c in 0..4{acc[c]+=f64::from(p[c])*weight;}
                }}
                pixels.push(acc.map(|v|(v/(sw*sh) as f64) as f32));
            }}
            levels.push(DecodedTexture{width:w,height:h,pixels});
        }
        Ok(TextureMipChain{levels})
    }
}
