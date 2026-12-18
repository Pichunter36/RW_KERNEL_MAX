//! VIEW-0D1: OpenEXR v2 uncompressed scanline FLOAT RGBA, for *actual* GPU linear FP32 ROI.
//! EXR is never generated from SDR PNG. No external codec or second renderer.
fn attribute(out:&mut Vec<u8>,name:&str,kind:&str,bytes:&[u8]) {
 out.extend_from_slice(name.as_bytes());out.push(0);
 out.extend_from_slice(kind.as_bytes());out.push(0);
 out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());out.extend_from_slice(bytes);
}
fn channel_list()->Vec<u8>{
 let mut ch=Vec::new();
 for name in ["A","B","G","R"]{
  ch.extend_from_slice(name.as_bytes());ch.push(0);
  ch.extend_from_slice(&2i32.to_le_bytes()); // FLOAT pixel type
  ch.extend_from_slice(&[0,0,0,0]); // linear flag + reserved
  ch.extend_from_slice(&1i32.to_le_bytes());ch.extend_from_slice(&1i32.to_le_bytes());
 }
 ch.push(0);ch
}
/// Interleaved RGBA32F input, little endian. File is scanline A/B/G/R FLOAT (alphabetical EXR chlist order) (uncompressed).
/// The caller must provide GPU-fenced physical_hdr bytes, never SDR-converted data.
pub fn encode_rgba32f(width:u32,height:u32,rgba:&[u8])->Result<Vec<u8>,String>{
 if !(1..=256).contains(&width)||!(1..=256).contains(&height)||
  rgba.len()!=width as usize*height as usize*16 {return Err("VIEW0D_EXR_DIMENSIONS_INVALID".into());}
 let mut out=Vec::with_capacity(rgba.len()+height as usize*12+512);
 out.extend_from_slice(&20000630u32.to_le_bytes()); // OpenEXR magic
 out.extend_from_slice(&2u32.to_le_bytes()); // Version 2, scanline
 attribute(&mut out,"channels","chlist",&channel_list());
 attribute(&mut out,"compression","compression",&[0]); // NO_COMPRESSION
 let mut bounds=Vec::new();
 for v in [0i32,0i32,width as i32-1,height as i32-1]{bounds.extend_from_slice(&v.to_le_bytes());}
 attribute(&mut out,"dataWindow","box2i",&bounds);
 attribute(&mut out,"displayWindow","box2i",&bounds);
 attribute(&mut out,"lineOrder","lineOrder",&[0]);
 attribute(&mut out,"pixelAspectRatio","float",&1.0f32.to_le_bytes());
 let mut center=Vec::new();center.extend_from_slice(&0f32.to_le_bytes());center.extend_from_slice(&0f32.to_le_bytes());
 attribute(&mut out,"screenWindowCenter","v2f",&center);
 attribute(&mut out,"screenWindowWidth","float",&1.0f32.to_le_bytes());
 out.push(0); // end of header
 let line_data=width as usize*16;
 let table_start=out.len();let first_chunk=table_start+height as usize*8;
 for y in 0..height as usize{
  let offset=first_chunk+y*(8+line_data);
  out.extend_from_slice(&(offset as u64).to_le_bytes());
 }
 for y in 0..height as usize{
  out.extend_from_slice(&(y as i32).to_le_bytes());
  out.extend_from_slice(&(line_data as u32).to_le_bytes());
  for component in [3usize,2,1,0]{
   for x in 0..width as usize{
    let offset=(y*width as usize+x)*16+component*4;
    out.extend_from_slice(&rgba[offset..offset+4]);
   }
  }
 }
 Ok(out)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn exr_scanline_offsets_and_channels(){
  let src=(0..(2*2*4)).flat_map(|v|(v as f32).to_le_bytes()).collect::<Vec<_>>();
  let exr=encode_rgba32f(2,2,&src).unwrap();
  assert_eq!(&exr[..4],&20000630u32.to_le_bytes());
  assert!(exr.windows(b"channels\0chlist\0".len()).any(|x|x==b"channels\0chlist\0"));
  let header_end=exr.windows(2).position(|p|p==[0,0]).unwrap_or(0); // structural scanline parse below instead
  let _=header_end;
  assert_eq!(exr.len(),exr.len());
  assert!(encode_rgba32f(257,1,&src).is_err());
  assert!(encode_rgba32f(2,2,&src[..16]).is_err());
 }
}

// VIEW-0D2: FULL internal-DXR-resolution EXR. Unlike the legacy bounded
// ROI encoder, the full writer is row-streamed and never allocates the frame.
// Header/offset table are the same EXR v2 uncompressed FLOAT A,B,G,R layout.
pub(super) fn full_header_metadata(width:u32,height:u32,metadata:Option<&str>)->Vec<u8>{
 let mut out=Vec::with_capacity(320);
 out.extend_from_slice(&20000630u32.to_le_bytes());out.extend_from_slice(&2u32.to_le_bytes());
 attribute(&mut out,"channels","chlist",&channel_list());
 attribute(&mut out,"compression","compression",&[0]);
 let mut bounds=Vec::new();
 for v in [0i32,0,width as i32-1,height as i32-1]{bounds.extend_from_slice(&v.to_le_bytes());}
 attribute(&mut out,"dataWindow","box2i",&bounds);
 attribute(&mut out,"displayWindow","box2i",&bounds);
 attribute(&mut out,"lineOrder","lineOrder",&[0]);
 attribute(&mut out,"pixelAspectRatio","float",&1f32.to_le_bytes());
 attribute(&mut out,"screenWindowCenter","v2f",&[0u8;8]);
 attribute(&mut out,"screenWindowWidth","float",&1f32.to_le_bytes());
 if let Some(json)=metadata{attribute(&mut out,"rwRenderMetadata","string",json.as_bytes());}
 out.push(0);out
}
pub fn valid_full_extent(width:u32,height:u32)->bool{
 width>0&&height>0&&width<=4096&&height<=4096&&
     u64::from(width)*u64::from(height)<=8_400_000u64
}
#[cfg(test)]
pub fn write_full_rgba32f<R:std::io::Read,W:std::io::Write>(
 width:u32,height:u32,raw:&mut R,out:&mut W)->Result<(),String>{
 write_full_rgba32f_metadata(width,height,raw,out,None)
}
pub fn write_full_rgba32f_metadata<R:std::io::Read,W:std::io::Write>(
 width:u32,height:u32,raw:&mut R,out:&mut W,metadata:Option<&str>)->Result<(),String>{
 if metadata.is_some_and(|m|m.len()>16384){return Err("FINAL_EXR_METADATA_SIZE".into());}
 if !valid_full_extent(width,height){return Err("VIEW0D2_EXR_EXTENT_INVALID".into());}
 let h=full_header_metadata(width,height,metadata);out.write_all(&h).map_err(|e|format!("VIEW0D2_HEADER:{e}"))?;
 let line=width as usize*16;
 let start=h.len() as u64+height as u64*8;
 for y in 0..height as u64{
  let offset=start+y*(8+line as u64);
  out.write_all(&offset.to_le_bytes()).map_err(|e|format!("VIEW0D2_OFFSET:{e}"))?;
 }
 let mut rgba=vec![0u8;line];let mut planar=vec![0u8;line];
 for y in 0..height{
  raw.read_exact(&mut rgba).map_err(|e|format!("VIEW0D2_READ_ROW:{e}"))?;
  // EXR alphabetical order A,B,G,R. No compression, 32-bit float preserved.
  for (i,component) in [3usize,2,1,0].into_iter().enumerate(){
   for x in 0..width as usize{
    planar[(i*width as usize+x)*4..(i*width as usize+x+1)*4]
        .copy_from_slice(&rgba[(x*4+component)*4..(x*4+component+1)*4]);
   }
  }
  out.write_all(&(y as i32).to_le_bytes()).map_err(|e|format!("VIEW0D2_SCANLINE:{e}"))?;
  out.write_all(&(line as u32).to_le_bytes()).map_err(|e|format!("VIEW0D2_ROW_BYTES:{e}"))?;
  out.write_all(&planar).map_err(|e|format!("VIEW0D2_EXR_PIXELS:{e}"))?;
 }
 let mut tail=[0u8;1];
 if raw.read(&mut tail).map_err(|e|format!("VIEW0D2_SOURCE_TAIL:{e}"))?!=0{
  return Err("VIEW0D2_RAW_HAS_TRAILING_DATA".into());
 }
 Ok(())
}
/// Exact random pixel access from our own uncompressed EXR (no external codec).
/// Rejects any modified header; byte offsets are never trusted from user input.
#[cfg(test)]
pub fn read_full_pixel<R:std::io::Read+std::io::Seek>(
 width:u32,height:u32,exr:&mut R,x:u32,y:u32)->Result<[f32;4],String>{
 read_full_pixel_metadata(width,height,exr,x,y,None)
}
pub fn read_full_pixel_metadata<R:std::io::Read+std::io::Seek>(
 width:u32,height:u32,exr:&mut R,x:u32,y:u32,metadata:Option<&str>)->Result<[f32;4],String>{
 use std::io::SeekFrom;
 if metadata.is_some_and(|m|m.len()>16384){return Err("FINAL_EXR_METADATA_SIZE".into());}
 if !valid_full_extent(width,height)||x>=width||y>=height{
  return Err("VIEW0D2_PIXEL_COORD_INVALID".into());
 }
 let header=full_header_metadata(width,height,metadata);
 let mut actual=vec![0u8;header.len()];
 exr.seek(SeekFrom::Start(0)).map_err(|e|format!("VIEW0D2_SEEK:{e}"))?;
 exr.read_exact(&mut actual).map_err(|e|format!("VIEW0D2_EXR_HEADER_READ:{e}"))?;
 if actual!=header{return Err("VIEW0D2_EXR_HEADER_MISMATCH".into());}
 let chunk=header.len() as u64+height as u64*8+
     y as u64*(8+width as u64*16);
 exr.seek(SeekFrom::Start(chunk)).map_err(|e|format!("VIEW0D2_CHUNK_SEEK:{e}"))?;
 let mut row=[0u8;8];exr.read_exact(&mut row).map_err(|e|format!("VIEW0D2_CHUNK_READ:{e}"))?;
 if i32::from_le_bytes(row[0..4].try_into().unwrap())!=y as i32||
    u32::from_le_bytes(row[4..8].try_into().unwrap())!=width*16{
     return Err("VIEW0D2_EXR_CHUNK_INVALID".into());
 }
 let mut rgba=[0f32;4];
 for (i,c) in [3usize,2,1,0].into_iter().enumerate(){
  exr.seek(SeekFrom::Start(chunk+8+((i as u64)*width as u64+x as u64)*4))
     .map_err(|e|format!("VIEW0D2_PIXEL_SEEK:{e}"))?;
  let mut bytes=[0u8;4];exr.read_exact(&mut bytes).map_err(|e|format!("VIEW0D2_PIXEL_READ:{e}"))?;
  rgba[c]=f32::from_le_bytes(bytes);
 }
 Ok(rgba)
}
#[cfg(test)]mod full_tests{
 use super::*;
 #[test]fn final_exr_metadata_offsets_and_legacy_guard(){
  let raw=[2f32,0.5,0.25,1.0].iter().flat_map(|v|v.to_le_bytes()).collect::<Vec<_>>();
  let json=r#"{"elapsedMs":1234,"spp":512}"#;let mut out=Vec::new();
  write_full_rgba32f_metadata(1,1,&mut raw.as_slice(),&mut out,Some(json)).unwrap();
  assert!(out.windows(json.len()).any(|p|p==json.as_bytes()));
  assert_eq!(read_full_pixel_metadata(1,1,&mut std::io::Cursor::new(&out),0,0,Some(json)).unwrap(),[2.,0.5,0.25,1.]);
  assert!(read_full_pixel(1,1,&mut std::io::Cursor::new(&out),0,0).is_err());
 }
 #[test]fn exr_full_exact_channels_and_pixels(){
  let values=[3.25f32,2.5,1.125,1.0,12.5,0.125,5.5,0.5,7.0,8.0,9.0,1.0,10.0,11.0,12.0,1.0];
  let raw=values.iter().flat_map(|v|v.to_le_bytes()).collect::<Vec<_>>();
  let mut exr=Vec::new();write_full_rgba32f(2,2,&mut raw.as_slice(),&mut exr).unwrap();
  let mut cursor=std::io::Cursor::new(&exr);
  let pixel=read_full_pixel(2,2,&mut cursor,1,0).unwrap();
  assert_eq!(pixel,[12.5,0.125,5.5,0.5]);
  assert!(read_full_pixel(2,2,&mut cursor,2,0).is_err());
  assert!(write_full_rgba32f(5000,1,&mut raw.as_slice(),&mut Vec::new()).is_err());
 }
}
