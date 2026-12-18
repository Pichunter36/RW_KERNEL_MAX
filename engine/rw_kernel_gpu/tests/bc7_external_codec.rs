use rw_kernel_gpu::typed_texture::*;
use rw_material_contracts::prepared::{PreparedImage,PreparedMip,TextureInterpretation};
use rw_material_system::semantic_mips::{compile_semantic_mips,MipPolicy,MipBudget};
use std::sync::Arc;
fn budget()->ExternalBc7Budget{ExternalBc7Budget{output:Bc7Budget{max_tight:1<<24,max_copy:1<<25,max_blocks:1<<20},max_input_bytes:1<<25,max_decoded_mip_bytes:1<<24}}
fn fixture(w:u32,h:u32,kind:u32,srgb:bool)->TypedImage{
    let pixels=(0..w*h).map(|i|{
        let (x,y)=(i%w,i/w);let u=x as f32/(w-1).max(1) as f32;let v=y as f32/(h-1).max(1) as f32;
        match kind{0=>[0.21,0.51,0.83,1.0],1=>[u,v,1.0-u,1.0],2=>[if x%2==0{1.0}else{0.0},if y%2==0{1.0}else{0.0},u,1.0],3=>[u,0.2,v,if (x+y)%3==0{0.0}else{1.0}],4=>[u,v,((x*13+y*7)%23) as f32/22.0,((x*3+y*11)%17) as f32/16.0],_=>[0.0,1.0,0.0,0.0]}
    }).collect();
    let src=PreparedImage{identity:format!("{:064x}",kind+1),interpretation:if srgb{TextureInterpretation::LinearColor}else{TextureInterpretation::Data},levels:vec![PreparedMip{width:w,height:h,pixels:Arc::new(pixels)}]};
    let policy=if srgb{MipPolicy::StraightAlphaColor}else{MipPolicy::PackedData};
    let chain=compile_semantic_mips(&src,policy,MipBudget{max_pixel_bytes:1<<25,max_sample_visits:1<<25},||false).unwrap();
    compile_typed_image(&chain.image,EncodeRequest{format:if srgb{TextureFormat::Rgba8Srgb}else{TextureFormat::Rgba8Unorm},encoding:if srgb{SampleEncoding::SrgbColor}else{SampleEncoding::RgbaData},scalar_channel:0},1<<25,1<<25).unwrap()
}
unsafe extern "C" fn abi()->u32{EXTERNAL_BC7_ABI}
unsafe extern "C" fn wrong_abi()->u32{0x0001_0000}
unsafe extern "C" fn fail(_:u32,_:u32,_:u32,_:*const u8,_:usize,_:*mut u8,_:usize,_:*mut u8,_:usize)->i32{-2}
unsafe extern "C" fn malformed(_:u32,_:u32,_:u32,_:*const u8,_:usize,_:*mut u8,_:usize,_:*mut u8,_:usize)->i32{0}
// Test-only ABI fixture uses the known reference implementation, not DirectXTex.
unsafe extern "C" fn reference_fixture(w:u32,h:u32,_:u32,p:*const u8,n:usize,b:*mut u8,bn:usize,d:*mut u8,dn:usize)->i32{
    let (w,h)=(w as usize,h as usize);
    if n!=w*h*4||dn!=n||bn!=((w+3)/4)*((h+3)/4)*16{return -1;}
    let input=unsafe{std::slice::from_raw_parts(p,n)};let blocks=unsafe{std::slice::from_raw_parts_mut(b,bn)};let decoded=unsafe{std::slice::from_raw_parts_mut(d,dn)};
    for by in 0..(h+3)/4{for bx in 0..(w+3)/4{
        let pixels:[[u8;4];16]=std::array::from_fn(|i|{let x=(bx*4+i%4).min(w-1);let y=(by*4+i/4).min(h-1);let at=4*(y*w+x);[input[at],input[at+1],input[at+2],input[at+3]]});
        let wire=encode_bc7_mode6(&pixels);let at=16*(by*((w+3)/4)+bx);blocks[at..at+16].copy_from_slice(&wire);
        let Ok(out)=decode_bc7_mode6(&wire)else{return -2;};
        for (i,v) in out.iter().enumerate(){let x=bx*4+i%4;let y=by*4+i/4;if x<w&&y<h{let at=4*(y*w+x);decoded[at..at+4].copy_from_slice(v);}}
    }}0
}
#[test]
fn tx3b2_external_contract_and_fail_closed(){
    let lease=();let key=[7u8;32];
    assert!(unsafe{ExternalBc7Codec::new(&lease,wrong_abi,reference_fixture,key)}.is_err());
    assert!(unsafe{ExternalBc7Codec::new(&lease,abi,reference_fixture,[0;32])}.is_err());
    let codec=unsafe{ExternalBc7Codec::new(&lease,abi,reference_fixture,key)}.unwrap();
    for srgb in [false,true]{
        let raw=fixture(12,8,4,srgb);let target=if srgb{TextureFormat::Bc7Srgb}else{TextureFormat::Bc7Unorm};
        let out=compile_bc7_external(&raw,target,&codec,budget(),||false).unwrap();
        let reference=compile_bc7_reference(&raw,target,budget().output,||false).unwrap();
        assert_eq!(out.image.payload,reference.image.payload);assert_eq!(out.image.header,reference.image.header);
        assert_eq!(out.encoder_build_sha256,key);assert_eq!(out.blocks,10);assert_eq!(out.quality.len(),4);
        for (a,b) in out.quality.iter().zip(reference.quality){for c in 0..4{assert!((a.rmse[c]-b.rmse[c]).abs()<1e-12);}}
        assert!(compile_bc7_external(&raw,target,&codec,ExternalBc7Budget{max_decoded_mip_bytes:1,..budget()},||false).is_err());
        assert!(compile_bc7_external(&raw,target,&codec,ExternalBc7Budget{max_input_bytes:1,..budget()},||false).is_err());
        let mut calls=0;assert_eq!(compile_bc7_external(&raw,target,&codec,budget(),||{calls+=1;calls==3}).unwrap_err(),"RW_TX_CANCELLED");
        let bad=unsafe{ExternalBc7Codec::new(&lease,abi,fail,key)}.unwrap();assert_eq!(compile_bc7_external(&raw,target,&bad,budget(),||false).unwrap_err(),"RW_TX_BC7_EXTERNAL_FAILED");
        let bad=unsafe{ExternalBc7Codec::new(&lease,abi,malformed,key)}.unwrap();assert_eq!(compile_bc7_external(&raw,target,&bad,budget(),||false).unwrap_err(),"RW_TX_BC7_EXTERNAL_BLOCK_INVALID");
    }
}
#[cfg(all(windows,target_arch="x86_64"))]
#[test]
#[ignore = "requires explicitly built pinned DirectXTex DLL; set RW_BC7_TEST_DLL"]
fn tx3b2_directxtex_benchmark(){
    use std::{ffi::c_void,os::windows::ffi::OsStrExt,time::Instant};
    use sha2::{Digest,Sha256};
    #[link(name="kernel32")]
    extern "system"{fn LoadLibraryExW(name:*const u16,file:*mut c_void,flags:u32)->*mut c_void;fn GetProcAddress(module:*mut c_void,name:*const u8)->*mut c_void;fn FreeLibrary(module:*mut c_void)->i32;}
    struct Module(*mut c_void);impl Drop for Module{fn drop(&mut self){unsafe{FreeLibrary(self.0);}}}
    let path=std::path::PathBuf::from(std::env::var_os("RW_BC7_TEST_DLL").expect("explicit trusted DLL path required"));assert!(path.is_absolute());
    let bytes=std::fs::read(&path).unwrap();let key:[u8;32]=Sha256::digest(&bytes).into();
    let wide:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
    let module=Module(unsafe{LoadLibraryExW(wide.as_ptr(),std::ptr::null_mut(),0x00000100|0x00001000)});assert!(!module.0.is_null(),"DLL load failed: {}",std::io::Error::last_os_error());
    let a=unsafe{GetProcAddress(module.0,b"rw_bc7_codec_abi_v1\0".as_ptr())};let b=unsafe{GetProcAddress(module.0,b"rw_bc7_encode_decode_v1\0".as_ptr())};assert!(!a.is_null()&&!b.is_null());
    let codec=unsafe{ExternalBc7Codec::new(&module,std::mem::transmute::<*mut c_void,Bc7AbiFn>(a),std::mem::transmute::<*mut c_void,Bc7MipFn>(b),key)}.unwrap();
    println!("encoder_build_sha256={:02x?}",key);
    for (w,h) in [(12,8),(64,64)]{for kind in 0..6{for srgb in [false,true]{
        let raw=fixture(w,h,kind,srgb);let target=if srgb{TextureFormat::Bc7Srgb}else{TextureFormat::Bc7Unorm};
        let t=Instant::now();let a=compile_bc7_reference(&raw,target,budget().output,||false).unwrap();let ref_ms=t.elapsed().as_secs_f64()*1000.0;
        let t=Instant::now();let b=compile_bc7_external(&raw,target,&codec,budget(),||false).unwrap();let ext_ms=t.elapsed().as_secs_f64()*1000.0;
        let again=compile_bc7_external(&raw,target,&codec,budget(),||false).unwrap();assert_eq!(b.image.payload,again.image.payload,"same-build determinism");assert_eq!(b.image.header,a.image.header);
        let mut modes=[0usize;8];for block in b.image.payload.chunks_exact(16){modes[block[0].trailing_zeros() as usize]+=1;}
        for (r,q) in a.quality.iter().zip(&b.quality){assert!(q.rmse.iter().all(|v|v.is_finite()&&*v>=0.0&&*v<=1.0));
            println!("fixture={kind} srgb={srgb} size={w}x{h} mip={} ref_rmse={:?} dx_rmse={:?} dx_max={:?}",q.level,r.rmse,q.rmse,q.max_abs);}
        println!("[MEASURED] ref_ms={ref_ms:.3} dx_ms={ext_ms:.3} bytes={} modes={modes:?}",b.image.payload.len());
    }}}
    println!("[PASS] TX.3B.2a external adapter smoke: 24 synthetic chains; quality qualification NOT RUN");
}

#[path="support/bc7_recipe_qualification.rs"]
mod recipe_qualification;
