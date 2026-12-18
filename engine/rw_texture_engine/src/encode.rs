//! Checked PNG encoding. Only in-memory draft artifacts; no IO, publication or renderer import.
use crate::{contract::{error,Result},evaluate::{generate,generate_cached,FieldCache,Output},identity::{sha256,SemanticIdentity},plan::Plan};
use std::io::{self,Write};

use crate::field_admission::{ClippingPolicy,ChannelRange,validate_draft,visit_samples};
#[derive(Debug)]
pub struct EncodedOutput {pub id:String,pub semantic:String,pub encoding:String,pub png:Vec<u8>,pub sha256:String,pub channels:Vec<ChannelRange>,pub height_range:Option<crate::HeightRange>}
#[derive(Debug)]
pub struct EncodedDraft {pub width:usize,pub height:usize,pub profile:String,pub identity:SemanticIdentity,pub clipping_policy:ClippingPolicy,pub outputs:Vec<EncodedOutput>}
#[derive(Clone,Copy)]
struct Format {color:png::ColorType,depth:png::BitDepth,channels:usize,srgb:bool}
impl Format {
    fn from_encoding(s:&str)->Result<Self>{use png::{ColorType::*,BitDepth::*};let (color,depth,channels,srgb)=match s{
        "srgb8.rgb"=>(Rgb,Eight,3,true),"srgb8.rgba"=>(Rgba,Eight,4,true),
        "data8.r"=>(Grayscale,Eight,1,false),"data16.r"=>(Grayscale,Sixteen,1,false),
        "data8.rgb"=>(Rgb,Eight,3,false),"normal8.rgb"=>(Rgb,Eight,3,false),
        _=>return Err(error("PT_UNSUPPORTED","/outputs","unknown encoding")),};Ok(Self{color,depth,channels,srgb})
    }
    fn bytes(self,pixels:usize)->usize {pixels*self.channels*if self.depth==png::BitDepth::Sixteen{2}else{1}}
}
fn png_cap(raw:usize)->usize{raw+raw/8+256*1024}
struct BoundedBytes{bytes:Vec<u8>,cap:usize}
impl Write for BoundedBytes {
    fn write(&mut self,buf:&[u8])->io::Result<usize>{
        if buf.len()>self.cap-self.bytes.len(){return Err(io::Error::new(io::ErrorKind::Other,"PNG byte budget exceeded"));}
        self.bytes.try_reserve_exact(buf.len()).map_err(|_|io::Error::new(io::ErrorKind::Other,"PNG allocation failed"))?;
        self.bytes.extend_from_slice(buf);Ok(buf.len())
    }
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
fn srgb(x:f64)->f64{if x<=0.0031308{12.92*x}else{1.055*x.powf(1.0/2.4)-0.055}}
fn encode_one(output:&Output,w:usize,h:usize,format:Format,height_range:Option<crate::HeightRange>,policy:ClippingPolicy,cancelled:&mut impl FnMut()->bool)->Result<EncodedOutput>{
    let path=format!("/outputs/{}",output.id);let raw_size=format.bytes(w*h);
    let mut raw=Vec::new();raw.try_reserve_exact(raw_size).map_err(|_|error("PT_BUDGET",&path,"encoding allocation failed"))?;
    let ranges=visit_samples(output,w,policy,cancelled,|p| {
        for (c,&x) in p.iter().enumerate(){
            let mut x=x.clamp(0.,1.);if format.srgb&&c<3{x=srgb(x);}
            if format.depth==png::BitDepth::Sixteen{raw.extend_from_slice(&((x*65535.+0.5).floor() as u16).to_be_bytes());}else{raw.push((x*255.+0.5).floor() as u8);}
        }
    })?;
    let mut dst=BoundedBytes{bytes:Vec::new(),cap:png_cap(raw_size)};
    // Avoid repeated reallocations; conservative encoded size is included in admission.
    dst.bytes.try_reserve_exact(dst.cap).map_err(|_|error("PT_BUDGET",&path,"PNG allocation failed"))?;
    {
        let mut encoder=png::Encoder::new(&mut dst,w as u32,h as u32);encoder.set_color(format.color);encoder.set_depth(format.depth);
        if let Some(range)=height_range{encoder.add_text_chunk(crate::HEIGHT_RANGE_KEYWORD.to_owned(),range.png_text()).map_err(|e|error("PT_ENCODE",&path,e.to_string()))?;}
        if format.srgb{encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);}
        let mut writer=encoder.write_header().map_err(|e|error("PT_ENCODE",&path,e.to_string()))?;
        writer.write_image_data(&raw).map_err(|e|error("PT_ENCODE",&path,e.to_string()))?;
        writer.finish().map_err(|e|error("PT_ENCODE",&path,e.to_string()))?;
    }
    if cancelled(){return Err(error("PT_CANCELLED",&path,"encoding cancelled"));}
    let sha256=sha256(&dst.bytes);Ok(EncodedOutput{id:output.id.clone(),semantic:output.semantic.clone(),encoding:output.encoding.clone(),png:dst.bytes,sha256,channels:ranges,height_range})
}
/// Bake + encode atomically: no partial set on failure/cancellation. PNG16 is export-only.
/// The local semantic key is not proof of cross-platform reproducibility or a publication receipt.
pub fn generate_encoded(plan:&Plan,policy:ClippingPolicy,cancelled:impl FnMut()->bool)->Result<EncodedDraft>{generate_encoded_inner(plan,policy,None,cancelled)}
pub fn generate_encoded_cached(plan:&Plan,policy:ClippingPolicy,cache:&mut FieldCache,cancelled:impl FnMut()->bool)->Result<EncodedDraft>{generate_encoded_inner(plan,policy,Some(cache),cancelled)}
fn generate_encoded_inner(plan:&Plan,policy:ClippingPolicy,cache:Option<&mut FieldCache>,mut cancelled:impl FnMut()->bool)->Result<EncodedDraft>{
    let pixels=plan.width*plan.height;let formats:Vec<_>=plan.outputs.iter().map(|o|Format::from_encoding(&o.encoding)).collect::<Result<_>>()?;
    let total_caps:u64=formats.iter().map(|f|png_cap(f.bytes(pixels)) as u64).sum();
    let max_raw=formats.iter().map(|f|f.bytes(pixels) as u64).max().unwrap_or(0);
    // Conservative admission for evaluator fields + retained PNGs + encoder scratch allowance.
    // Not an allocator-level guarantee for third-party compression internals.
    if plan.bytes+total_caps+3*max_raw+16*1024*1024+cache.as_ref().map(|c|c.limit()).unwrap_or(0)>crate::plan::memory_limit(&plan.profile){return Err(error("PT_BUDGET","/bake","encoding memory upper estimate exceeds budget"));}
    if cancelled(){return Err(error("PT_CANCELLED","/bake","generation cancelled"));}
    let draft=match cache{Some(c)=>generate_cached(plan,c,&mut cancelled)?,None=>generate(plan,&mut cancelled)?};validate_draft(plan,&draft)?;let mut outputs=Vec::new();
    for ((output,format),selected) in draft.outputs.iter().zip(formats).zip(&plan.outputs){outputs.push(encode_one(output,draft.width,draft.height,format,selected.height_range,policy,&mut cancelled)?);}
    if cancelled(){return Err(error("PT_CANCELLED","/bake","encoding cancelled"));}
    Ok(EncodedDraft{width:draft.width,height:draft.height,profile:draft.profile,identity:plan.identity.clone(),clipping_policy:policy,outputs})
}
