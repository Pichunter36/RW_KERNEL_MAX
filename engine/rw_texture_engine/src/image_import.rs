//! Canonical, bounded image admission. Original file ownership remains with the
//! source provider. Encoder output is a lossless interchange, never an original.
pub fn encode_import_samples(width:u32,height:u32,channels:u32,depth:u32,raw:&[u8])->Result<Vec<u8>,String>{
    if !(1..=4096).contains(&width)||!(1..=4096).contains(&height){return Err("RW_TX_IMPORT_EXTENT".into());}
    let color=match channels{1=>png::ColorType::Grayscale,2=>png::ColorType::GrayscaleAlpha,3=>png::ColorType::Rgb,4=>png::ColorType::Rgba,_=>return Err("RW_TX_IMPORT_CHANNELS".into())};
    let bit=match depth{8=>png::BitDepth::Eight,16=>png::BitDepth::Sixteen,_=>return Err("RW_TX_IMPORT_DEPTH".into())};
    if raw.len()!=width as usize*height as usize*channels as usize*(depth as usize/8){return Err("RW_TX_IMPORT_LAYOUT".into());}
    let mut out=Vec::new();{
        let mut enc=png::Encoder::new(&mut out,width,height);enc.set_color(color);enc.set_depth(bit);
        let mut writer=enc.write_header().map_err(|e|e.to_string())?;writer.write_image_data(raw).map_err(|e|e.to_string())?;writer.finish().map_err(|e|e.to_string())?;
    }
    if out.len()>80*1024*1024{return Err("RW_TX_IMPORT_DECODED_PNG_BUDGET".into());}Ok(out)
}
/// Static TGA, uncompressed or RLE, truecolor RGB(A) 24/32 and grayscale8.
/// Pixel order and origin bits are normalized; palette/interleave/ambiguous
/// alpha are not guessed. All arithmetic is bounded by the 4K policy.
pub fn decode_tga(bytes:&[u8])->Result<Vec<u8>,String>{
    if bytes.len()<18||bytes.len()>80*1024*1024{return Err("RW_TX_TGA_HEADER".into());}
    let kind=bytes[2];let gray=matches!(kind,3|11);let rle=matches!(kind,10|11);
    if bytes[1]!=0||!matches!(kind,2|3|10|11)||bytes[17]&0xc0!=0{return Err("RW_TX_TGA_FORMAT_UNSUPPORTED".into());}
    let width=u16::from_le_bytes([bytes[12],bytes[13]]) as u32;let height=u16::from_le_bytes([bytes[14],bytes[15]]) as u32;
    if !(1..=4096).contains(&width)||!(1..=4096).contains(&height){return Err("RW_TX_IMPORT_EXTENT".into());}
    let attrs=bytes[17]&15;let channels=match (gray,bytes[16],attrs){(true,8,0)=>1,(false,24,0)=>3,(false,32,8)=>4,(false,32,0)=>3,_=>return Err("RW_TX_TGA_DEPTH_OR_ALPHA_UNSUPPORTED".into())};
    let stride=(bytes[16]/8) as usize;let total=width as usize*height as usize;
    let mut at=18+bytes[0] as usize;if at>bytes.len(){return Err("RW_TX_TGA_TRUNCATED".into());}
    let mut raw=Vec::new();raw.try_reserve_exact(total*channels).map_err(|_|"RW_TX_IMAGE_MEMORY")?;raw.resize(total*channels,0);let mut i=0usize;
    // TGA 2.0 metadata can declare premultiplied/undefined alpha and gamma.
    // Fail explicitly for extension/developer areas until they are interpreted.
    if bytes.len()>=26&&bytes.ends_with(b"TRUEVISION-XFILE.\0"){
        let footer=bytes.len()-26;if bytes[footer..footer+8].iter().any(|&v|v!=0){return Err("RW_TX_TGA_EXTENSION_UNSUPPORTED".into());}
    }
    let data_end=if bytes.len()>=26&&bytes.ends_with(b"TRUEVISION-XFILE.\0"){bytes.len()-26}else{bytes.len()};
    while i<total{
        let (count,repeat)=if rle{let flag=*bytes.get(at).filter(|_|at<data_end).ok_or("RW_TX_TGA_TRUNCATED")?;at+=1;((flag as usize&127)+1,flag&128!=0)}else{(1,false)};
        if count>total-i{return Err("RW_TX_TGA_RLE_OVERRUN".into());}
        let consumed=if repeat{stride}else{stride*count};if at.checked_add(consumed).is_none_or(|v|v>data_end){return Err("RW_TX_TGA_TRUNCATED".into());}
        for j in 0..count{let s=at+if repeat{0}else{j*stride};let q=i+j;let x=q%width as usize;let y=q/width as usize;let x=if bytes[17]&16!=0{width as usize-1-x}else{x};let y=if bytes[17]&32!=0{y}else{height as usize-1-y};let p=(y*width as usize+x)*channels;
            if gray{raw[p]=bytes[s];}else{raw[p]=bytes[s+2];raw[p+1]=bytes[s+1];raw[p+2]=bytes[s];if channels==4{raw[p+3]=bytes[s+3];}}
        }at+=consumed;i+=count;
    }
    if at!=data_end{return Err("RW_TX_TGA_TRAILING_DATA".into());}
    encode_import_samples(width,height,channels as u32,8,&raw)
}
#[cfg(test)]
mod tests{use super::*;
    #[test]fn tga_rle_origin_and_alpha(){let mut b=vec![0u8;18];b[2]=10;b[12]=2;b[14]=1;b[16]=32;b[17]=0x38;b.extend_from_slice(&[1,3,2,1,42,6,5,4,43]);let p=decode_tga(&b).unwrap();let mut reader=png::Decoder::new(std::io::Cursor::new(p)).read_info().unwrap();let mut raw=vec![0;reader.output_buffer_size().unwrap()];reader.next_frame(&mut raw).unwrap();assert_eq!(raw,vec![4,5,6,43,1,2,3,42]);b[18]=3;assert!(decode_tga(&b).is_err());}
}
