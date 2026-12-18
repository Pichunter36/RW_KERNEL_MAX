//! Resolved, immutable canonical image supplied by Host. No file IO.
use crate::{contract::{error,Result,ResourceRef},image_edit::{Samples,process_png},registry::Op};
use std::sync::Arc;
#[derive(Clone)]
pub struct ResolvedImage { pub reference:ResourceRef, pub(crate) samples:Arc<Samples>, pub(crate) sha256:String, pub(crate) semantic:String, pub(crate) preparation_sha256:String }
impl std::fmt::Debug for ResolvedImage {fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("ResolvedImage").field("reference",&self.reference).field("sha256",&self.sha256).finish()}}
pub(crate) fn preparation_identity(operations:&[crate::ImageOperation])->Result<String>{Ok(crate::identity::sha256(&serde_json::to_vec(operations).map_err(|e|error("PT_DEPENDENCY","/dependencies",e.to_string()))?))}
impl ResolvedImage {
 pub fn decode(reference:ResourceRef,png:&[u8],semantic:&str,cancel:impl FnMut()->bool)->Result<Self>{Self::decode_prepared(reference,png,semantic,&[],cancel)}
 pub fn decode_prepared(reference:ResourceRef,png:&[u8],semantic:&str,operations:&[crate::ImageOperation],cancel:impl FnMut()->bool)->Result<Self>{
  if !matches!(semantic,"COLOR"|"DATA"|"NORMAL"){return Err(error("PT_DEPENDENCY","/dependencies","unknown image semantic"));}
  let samples=process_png(png,operations,semantic=="COLOR",semantic=="NORMAL",cancel).map_err(|e|error("PT_IMAGE","/dependencies",e))?;
  Ok(Self{reference,samples:Arc::new(samples),sha256:crate::identity::sha256(png),semantic:semantic.into(),preparation_sha256:preparation_identity(operations)?})
 }
 pub fn memory_bytes(&self)->u64{self.samples.raw.len() as u64}
 pub(crate) fn compatible(&self,op:Op,channel:Option<&str>)->bool{use Op::*;let c=self.samples.channels;match op{ImageSampleColor=>self.semantic=="COLOR",ImageSampleData=>self.semantic=="DATA"&&c>=3,ImageSampleScalar=>self.semantic=="DATA"&&match channel{Some("r")=>true,Some("g"|"b")=>c>=3,Some("a")=>c==2||c==4,_=>false},ImageSampleNormal=>self.semantic=="NORMAL"&&c>=3,_=>false}}
 pub(crate) fn sample(&self,op:Op,channel:Option<&str>,uv:[f32;4],bilinear:bool,wrap:bool)->Result<[f32;4]>{
  use Op::*;let s=&self.samples;let w=s.width as i64;let h=s.height as i64;
  let coord=|u:f32,n:i64|->f64{let u=f64::from(u);(if wrap{u.rem_euclid(1.)}else{u.clamp(0.,1.)})*n as f64-0.5};
  let x=coord(uv[0],w);let y=coord(uv[1],h);let bound=|i:i64,n:i64|if wrap{i.rem_euclid(n)}else{i.clamp(0,n-1)};
  let at=|x:i64,y:i64|->Result<[f32;4]>{let stride=s.channels*s.step;let i=(bound(y,h)*w+bound(x,w)) as usize*stride;let v=|c:usize|->f32{let p=i+c*s.step;if s.step==1{s.raw[p] as f32/255.}else{u16::from_be_bytes([s.raw[p],s.raw[p+1]]) as f32/65535.}};
   Ok(match op{ImageSampleColor=>{let linear=|x:f32|if x<=0.04045{x/12.92}else{((x+0.055)/1.055).powf(2.4)};[linear(v(0)),linear(v(if s.channels>=3{1}else{0})),linear(v(if s.channels>=3{2}else{0})),0.]},ImageSampleScalar=>[v(match channel{Some("g")=>1,Some("b")=>2,Some("a")=>s.channels-1,_=>0}),0.,0.,0.],ImageSampleData=>[v(0),v(1),v(2),0.],ImageSampleNormal=>{let n=[2.*v(0)-1.,2.*v(1)-1.,2.*v(2)-1.,0.];if n[2]<0.||n[0].hypot(n[1]).hypot(n[2])<=1e-6{return Err(error("PT_RANGE","/nodes","invalid source normal"));}n},_=>return Err(error("PT_TYPE","/nodes","invalid image op"))})};
  let mut v=if bilinear{let ix=x.floor() as i64;let iy=y.floor() as i64;let tx=(x-x.floor()) as f32;let ty=(y-y.floor()) as f32;let a=at(ix,iy)?;let b=at(ix+1,iy)?;let c=at(ix,iy+1)?;let d=at(ix+1,iy+1)?;std::array::from_fn(|k|{let l=a[k]+(b[k]-a[k])*tx;let r=c[k]+(d[k]-c[k])*tx;l+(r-l)*ty})}else{at((x+0.5).floor() as i64,(y+0.5).floor() as i64)?};
  if op==ImageSampleNormal{let n=v[0].hypot(v[1]).hypot(v[2]);if n<=1e-6||v[2]<0.{return Err(error("PT_RANGE","/nodes","degenerate sampled normal"));}for k in 0..3{v[k]/=n;}}
  Ok(v)
 }
}
