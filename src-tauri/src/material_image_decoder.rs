//! Source decoder registry. The original source is hashed independently of
//! the canonical PNG used by the existing Viewer and Texture Compiler.
use std::path::Path;
pub(crate) fn format_for(name:&str)->Result<&'static str,String>{
    let ext=Path::new(name).extension().and_then(|v|v.to_str()).unwrap_or_default().to_ascii_lowercase();
    match ext.as_str(){"png"=>Ok("PNG"),"jpg"|"jpeg"=>Ok("JPEG"),"tga"=>Ok("TGA"),"tif"|"tiff"=>Ok("TIFF"),_=>Err("RW_TX_IMAGE_FORMAT_UNSUPPORTED: PNG, JPEG, TGA, TIFF".into())}
}
pub(crate) fn decode(bytes:&[u8],format:&str)->Result<Vec<u8>,String>{
    if bytes.len()<18||bytes.len()>80*1024*1024{return Err("RW_TX_IMPORT_BUDGET".into());}
    match format{
        "PNG" if bytes.len()>=33&&bytes.starts_with(b"\x89PNG\r\n\x1a\n")=>Ok(bytes.to_vec()),
        "TGA"=>rw_texture_engine::decode_tga(bytes),
        "JPEG" if bytes.starts_with(&[0xff,0xd8,0xff])=>decode_wic(bytes,1),
        "TIFF" if bytes.starts_with(b"II\x2a\0")||bytes.starts_with(b"MM\0\x2a")=>decode_wic(bytes,2),
        _=>Err("RW_TX_IMAGE_SIGNATURE_MISMATCH".into())
    }
}
#[cfg(all(target_os="windows",target_env="msvc"))]
fn decode_wic(bytes:&[u8],kind:u32)->Result<Vec<u8>,String>{
    #[repr(C)]#[derive(Default)]struct Info{width:u32,height:u32,channels:u32,depth:u32}
    unsafe extern "C"{fn rw_texture_wic_decode(src:*const u8,len:u32,kind:u32,info:*mut Info,out:*mut u8,cap:u32)->i32;}
    fn error(code:i32)->String{let message=match code{5=>"Multi-frame image",6=>"Image dimensions must be 1–4096",7=>"Non-default image orientation",8=>"ICC / non-sRGB profile not supported",9=>"Unsupported pixel format",_=>"Decoder rejected the image"};format!("RW_TX_IMAGE_DECODE: {message} ({code})")}
    let mut info=Info::default();let code=unsafe{rw_texture_wic_decode(bytes.as_ptr(),bytes.len() as u32,kind,&mut info,std::ptr::null_mut(),0)};if code!=0{return Err(error(code));}
    if !(1..=4096).contains(&info.width)||!(1..=4096).contains(&info.height)||!(1..=4).contains(&info.channels)||!matches!(info.depth,8|16){return Err("RW_TX_IMAGE_LAYOUT".into());}
    let len=info.width as usize*info.height as usize*info.channels as usize*(info.depth as usize/8);let mut raw=Vec::new();raw.try_reserve_exact(len).map_err(|_|"RW_TX_IMAGE_MEMORY")?;raw.resize(len,0);
    let code=unsafe{rw_texture_wic_decode(bytes.as_ptr(),bytes.len() as u32,kind,&mut info,raw.as_mut_ptr(),len as u32)};if code!=0{return Err(error(code));}
    // WIC returns little-endian 16-bit integers; PNG encodes network-order samples.
    if info.depth==16{for p in raw.chunks_exact_mut(2){p.swap(0,1);}}
    rw_texture_engine::encode_import_samples(info.width,info.height,info.channels,info.depth,&raw)
}
#[cfg(not(all(target_os="windows",target_env="msvc")))]
fn decode_wic(_bytes:&[u8],_kind:u32)->Result<Vec<u8>,String>{Err("RW_TX_IMAGE_WIC_WINDOWS_REQUIRED".into())}
