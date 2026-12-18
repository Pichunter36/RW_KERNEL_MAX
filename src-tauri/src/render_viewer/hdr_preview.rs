//! VIEW-0D2-HF1: bounded, CPU-only display preview from immutable viewer-owned FP32 OpenEXR.
//! This is an sRGB tonemapped *preview*, never a replacement for scene-linear EXR.
use std::io::{Read,Seek,SeekFrom};
use super::exr;
const MAX_PREVIEW_PIXELS:u64=1_600_000;
const MAX_PREVIEW_EDGE:u32=1600;

fn preview_extent(w:u32,h:u32,thumbnail:bool)->(u32,u32){
 let (max_edge,max_pixels)=if thumbnail{(160u32,16_000u64)}else{(MAX_PREVIEW_EDGE,MAX_PREVIEW_PIXELS)};
 let scale=(w as f64/max_edge as f64).max(h as f64/max_edge as f64)
     .max(((w as u64*h as u64) as f64/max_pixels as f64).sqrt()).max(1.0);
 ((w as f64/scale).floor().max(1.0) as u32,(h as f64/scale).floor().max(1.0) as u32)
}
/// ACES-fitted preview curve followed by standard sRGB encoding, not the RW08 display transform.
pub(super) fn display_byte(v:f32,exposure_gain:f32)->u8{
 let x=if v.is_finite(){(v.max(0.0)*exposure_gain).clamp(0.0,65_536.0)}else{0.0};
 let linear=(x*(2.51*x+0.03)/(x*(2.43*x+0.59)+0.14)).clamp(0.0,1.0);
 let srgb=if linear<=0.0031308{12.92*linear}else{1.055*linear.powf(1.0/2.4)-0.055};
 (srgb*255.0+0.5).floor().clamp(0.0,255.0) as u8
}
/// Validates the exact header, offsets and scanline layout written by our EXR encoder.
/// Memory is O(one EXR row + <= 1.6 MP RGBA8) rather than an entire FP32 image.
#[cfg(test)]
pub fn render_exr_preview<R:Read+Seek>(file:&mut R,w:u32,h:u32,exposure:f32,thumbnail:bool)
 ->Result<(u32,u32,Vec<u8>),String>{
 render_exr_preview_metadata(file,w,h,exposure,thumbnail,None)
}
pub fn render_exr_preview_metadata<R:Read+Seek>(file:&mut R,w:u32,h:u32,exposure:f32,thumbnail:bool,metadata:Option<&str>)
 ->Result<(u32,u32,Vec<u8>),String>{
 if metadata.is_some_and(|m|m.len()>16384){return Err("FINAL_EXR_METADATA_SIZE".into());}
 if !exr::valid_full_extent(w,h)||!exposure.is_finite()||!(-8.0..=8.0).contains(&exposure){
  return Err("VIEW0D2_PREVIEW_INPUT_INVALID".into());
 }
 let (pw,ph)=preview_extent(w,h,thumbnail);
 let header=exr::full_header_metadata(w,h,metadata);
 let mut found=vec![0u8;header.len()];
 file.seek(SeekFrom::Start(0)).map_err(|e|format!("VIEW0D2_PREVIEW_SEEK:{e}"))?;
 file.read_exact(&mut found).map_err(|e|format!("VIEW0D2_PREVIEW_HEADER:{e}"))?;
 if found!=header{return Err("VIEW0D2_PREVIEW_EXR_HEADER_INVALID".into());}
 let row_bytes=w as usize*16;
 let first=header.len() as u64+h as u64*8;
 let mut rgba=vec![0u8;pw as usize*ph as usize*4];
 let mut row=vec![0u8;row_bytes];
 let gain=exposure.exp2();
 for py in 0..ph{
  let y=(((py as u64*2+1)*h as u64)/(ph as u64*2)).min(h as u64-1);
  let offset=first+y*(8+row_bytes as u64);
  file.seek(SeekFrom::Start(offset)).map_err(|e|format!("VIEW0D2_PREVIEW_ROW_SEEK:{e}"))?;
  let mut chunk=[0u8;8];file.read_exact(&mut chunk).map_err(|e|format!("VIEW0D2_PREVIEW_CHUNK:{e}"))?;
  if u32::from_le_bytes(chunk[0..4].try_into().unwrap())!=y as u32 ||
     u32::from_le_bytes(chunk[4..8].try_into().unwrap())!=row_bytes as u32{
   return Err("VIEW0D2_PREVIEW_ROW_INVALID".into());
  }
  file.read_exact(&mut row).map_err(|e|format!("VIEW0D2_PREVIEW_PIXELS:{e}"))?;
  for px in 0..pw{
   let x=(((px as u64*2+1)*w as u64)/(pw as u64*2)).min(w as u64-1) as usize;
   let dst=(py as usize*pw as usize+px as usize)*4;
   // OpenEXR channel order A B G R (planar), preview output order R G B A.
   for (channel,source_plane) in [3usize,2,1].into_iter().enumerate(){
    let at=(source_plane*w as usize+x)*4;
    let value=f32::from_le_bytes(row[at..at+4].try_into().unwrap());
    rgba[dst+channel]=display_byte(value,gain);
   }
   rgba[dst+3]=255;
  }
 }
 Ok((pw,ph,rgba))
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn preview_validates_channels_exposure_and_white(){
  let raw=[2.0f32,0.5,0.25,1.0].into_iter().flat_map(|f|f.to_le_bytes()).collect::<Vec<_>>();
  let mut encoded=Vec::new();exr::write_full_rgba32f(1,1,&mut raw.as_slice(),&mut encoded).unwrap();
  let (w,h,rgba)=render_exr_preview(&mut std::io::Cursor::new(encoded.clone()),1,1,0.0,false).unwrap();
  assert_eq!((w,h),(1,1));assert_eq!(rgba[3],255);assert!(rgba[0]>rgba[1]&&rgba[1]>rgba[2]);
  let bright=render_exr_preview(&mut std::io::Cursor::new(encoded.clone()),1,1,2.0,false).unwrap();
  assert!(bright.2[0]>=rgba[0]);
  assert!(render_exr_preview(&mut std::io::Cursor::new(encoded),1,1,f32::NAN,false).is_err());
 }
 #[test]fn large_preview_is_bounded(){
  let (w,h)=preview_extent(4096,2048,false);assert!(u64::from(w)*u64::from(h)<=MAX_PREVIEW_PIXELS);assert!(w<=1600);
 }
}
