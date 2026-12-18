use rw_kernel_gpu::{compiled_texture::*,compiled_texture_dds::*,compiled_texture_staging::*,typed_texture::*};
use rw_material_contracts::prepared::{PreparedImage,PreparedMip,TextureInterpretation};
use std::{io::Write,sync::Arc,path::Path};
const B:ArtifactBudget=ArtifactBudget{max_tight:8<<20,max_copy:8<<20};
fn fixture(format:TextureFormat,w:u32,h:u32)->CompiledTextureArtifact {
    use TextureFormat as F;use SampleEncoding as E;
    let (semantic,encoding,mip,alpha)=match format {
        F::R8Unorm|F::R16Unorm|F::R16Float|F::R32Float|F::Bc4Unorm=>(Semantic::Roughness,E::ScalarData,MipRecipe::ScalarData,AlphaPolicy::None),
        F::Rg8Unorm|F::Rg16Unorm|F::Bc5Unorm=>(Semantic::RgData,E::RgData,MipRecipe::PackedData,AlphaPolicy::None),
        F::Rgba8Srgb|F::Bc7Srgb=>(Semantic::BaseColor,E::SrgbColor,MipRecipe::StraightAlphaColor,AlphaPolicy::Straight),
        _=>(Semantic::BaseColor,E::LinearColor,MipRecipe::StraightAlphaColor,AlphaPolicy::Straight),
    };
    let (input,kind)=match format {
        F::Bc4Unorm=>(F::R8Unorm,EncoderKind::Bc45Reference),F::Bc5Unorm=>(F::Rg8Unorm,EncoderKind::Bc45Reference),
        F::Bc7Unorm=>(F::Rgba8Unorm,EncoderKind::Bc7Reference),F::Bc7Srgb=>(F::Rgba8Srgb,EncoderKind::Bc7Reference),
        _=>(format,EncoderKind::Typed),
    };
    // Deliberately independent mip patterns, not a semantic-mip quality test.
    let layout=plan_layout(input,w,h,B.max_tight,B.max_copy).unwrap();
    let levels=layout.mips.iter().map(|m|PreparedMip{width:m.width,height:m.height,
        pixels:Arc::new((0..m.width*m.height).map(|i|{let v=((i%m.width+i/m.width+m.level)%2) as f32;[v;4]}).collect())}).collect();
    let src=PreparedImage{identity:"ab".repeat(32),interpretation:if matches!(encoding,E::LinearColor|E::SrgbColor){TextureInterpretation::LinearColor}else{TextureInterpretation::Data},levels};
    let typed=compile_typed_image(&src,EncodeRequest{format:input,encoding,scalar_channel:0},B.max_tight,B.max_copy).unwrap();
    let image=match kind {
        EncoderKind::Typed=>typed,
        EncoderKind::Bc45Reference=>compile_bc45(&typed,format,BlockBudget{max_tight:B.max_tight,max_copy:B.max_copy,max_channel_blocks:4096},||false).unwrap().image,
        EncoderKind::Bc7Reference=>compile_bc7_reference(&typed,format,Bc7Budget{max_tight:B.max_tight,max_copy:B.max_copy,max_blocks:4096},||false).unwrap().image,
        _=>unreachable!(),
    };
    let encoder=EncoderIdentity{kind,build_sha256:[7;32]};
    let r=CompileRequest{source_content_sha256:[1;32],source_descriptor_sha256:[2;32],prepared_identity:image.header.source_identity,
        preparation_sha256:[4;32],channel_schema_sha256:[5;32],compiler_build_sha256:[6;32],dependencies:vec![],width:w,height:h,
        semantic,alpha,mip,profile:QualityProfile::Balanced,format,encoding,scalar_channel:0,encoder};
    CompiledTextureArtifact::seal(r,image,encoder,B).unwrap()
}
fn write_fixture(dir:&Path,index:u32,v:&NativeArtifactStage<'_>){
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(dir.join(format!("stage-{index}.bin"))).unwrap();
    f.write_all(&v.probe_prefix()).unwrap();f.write_all(v.payload()).unwrap();f.sync_all().unwrap();
}
#[test]
fn tx5a_all_formats_borrow_restore_and_export(){
    let dir=std::env::var_os("RW_TX5A_PROBE_DIR");
    for id in 1..=14 {
        let f=TextureFormat::from_raw(id).unwrap();
        let extents=if id<11 {[(7,5),(1,9),(257,3)]}else{[(4,4),(12,8),(260,4)]};
        for (case,(w,h)) in extents.into_iter().enumerate(){
            let a=fixture(f,w,h);let v=NativeArtifactStage::new(&a,B).unwrap();
            assert_eq!(v.payload().as_ptr(),a.payload().as_ptr());assert_eq!(v.mips().as_ptr(),a.descriptor().mips.as_ptr());
            assert_eq!(v.header(),&a.descriptor().header);assert_eq!(v.compile_key(),&a.descriptor().compile_key);
            assert_eq!(v.payload_sha256(),&sha256(v.payload()));
            let prefix=v.probe_prefix();assert_eq!(prefix.len(),144+40*v.mips().len());
            assert_eq!(&prefix[..8],b"RWSTAGE1");assert_eq!(&prefix[80..112],v.compile_key());assert_eq!(&prefix[112..144],v.payload_sha256());
            let d=encode_dds(&a).unwrap();let mut bytes=d.header.to_vec();bytes.extend_from_slice(d.payload);
            let restored=decode_dds(a.request().clone(),bytes,&d.sidecar_json,B).unwrap();
            let restored_view=NativeArtifactStage::new(&restored,B).unwrap();
            assert_eq!(restored_view.probe_prefix(),prefix);assert_eq!(restored_view.payload(),v.payload());
            if let Some(dir)=&dir{write_fixture(Path::new(dir),(id-1)*3+case as u32,&restored_view);}
        }
    }
}
#[test]
fn tx5a_budget_rechecked_at_handoff(){
    let a=fixture(TextureFormat::Bc7Srgb,12,8);
    assert!(NativeArtifactStage::new(&a,ArtifactBudget{max_tight:a.payload().len() as u64-1,max_copy:B.max_copy}).is_err());
    assert!(NativeArtifactStage::new(&a,ArtifactBudget{max_tight:B.max_tight,max_copy:1}).is_err());
    assert!(NativeArtifactStage::new(&a,B).is_ok());
}
#[test]
fn tx5a_prefix_matches_independent_golden(){
    let a=fixture(TextureFormat::R8Unorm,1,1);let v=NativeArtifactStage::new(&a,B).unwrap();
    let mut expected=vec![];expected.extend_from_slice(b"RWSTAGE1");
    // 1x1 R8 scalar, one byte, one mip. Independent literal layout.
    for x in [65536u32,72,1,3,1,1,1,0] {expected.extend_from_slice(&x.to_le_bytes());}
    expected.extend_from_slice(&1u64.to_le_bytes());expected.extend_from_slice(&[0xab;32]);
    expected.extend_from_slice(&a.request().compile_key().unwrap());expected.extend_from_slice(&sha256(&[0]));
    for x in [0u32,1,1,1] {expected.extend_from_slice(&x.to_le_bytes());}
    for x in [0u64,1,1] {expected.extend_from_slice(&x.to_le_bytes());}
    assert_eq!(v.probe_prefix(),expected);assert_eq!(v.payload(),&[0]);
}

use rw_kernel_gpu::compiled_texture_ffi::*;
const N:NativeStageBudget=NativeStageBudget{carrier:B,max_texture_allocation:8<<20,max_upload_allocation:8<<20};
unsafe extern "C" fn ffi_mock(session:u64,req:*const ArtifactFfiRequest,out:*mut ArtifactFfiReceipt)->i32{
    let (r,o)=unsafe{(&*req,&mut *out)};
    assert_eq!(r.size,96);assert_eq!(r.abi,ARTIFACT_FFI_ABI);assert_eq!(r.reserved,0);
    let h=unsafe{&*r.header};let m=unsafe{std::slice::from_raw_parts(r.mips,r.count as usize)};
    let p=unsafe{std::slice::from_raw_parts(r.payload,r.payload_len as usize)};
    let layout=validate_carrier(h,m,p.len() as u64,r.max_tight,r.max_copy).unwrap();
    let hash=sha256(p);assert_eq!(hash.as_slice(),unsafe{std::slice::from_raw_parts(r.payload_sha256,32)});
    o.abi=ARTIFACT_FFI_ABI;
    if session==2{o.status=-2;return -2;}
    o.dxgi_format=dxgi_format(TextureFormat::from_raw(h.format).unwrap());o.completed_fence=1;
    o.tight_bytes=layout.tight_bytes;o.upload_bytes=layout.copy_bytes;o.texture_allocation=65536;o.upload_allocation=65536;
    o.compile_key.copy_from_slice(unsafe{std::slice::from_raw_parts(r.compile_key,32)});o.payload_sha256=hash;
    if session==3{o.payload_sha256[0]^=1;}
    if session==4{o.completed_fence=0;}
    if session==5{o.abi=0;}
    if session==6{o.upload_allocation=0;}
    0
}
#[test]
fn tx5b_ffi_wrapper_receipt_and_layout(){
    let a=fixture(TextureFormat::Bc7Srgb,12,8);let stage=NativeArtifactStage::new(&a,B).unwrap();let mut lease=();
    let mut ep=unsafe{RasterArtifactEndpoint::new(&mut lease,1,ffi_mock)}.unwrap();let r=ep.upload(&stage,N).unwrap();
    assert_eq!(r.dxgi_format,99);assert_eq!(r.completed_fence,1);assert_eq!(r.compile_key,*stage.compile_key());assert_eq!(r.payload_sha256,*stage.payload_sha256());
}
#[test]
fn tx5b_ffi_wrapper_fail_closed(){
    let a=fixture(TextureFormat::Bc7Srgb,12,8);let stage=NativeArtifactStage::new(&a,B).unwrap();let mut lease=();
    assert!(unsafe{RasterArtifactEndpoint::new(&mut lease,0,ffi_mock)}.is_err());
    for id in 2..=6{let mut ep=unsafe{RasterArtifactEndpoint::new(&mut lease,id,ffi_mock)}.unwrap();let e=ep.upload(&stage,N).unwrap_err();
        if id==2{assert!(matches!(e,NativeStageError::Native{code:-2,..}));}else{assert!(matches!(e,NativeStageError::InvalidReceipt));}}
    let mut ep=unsafe{RasterArtifactEndpoint::new(&mut lease,1,ffi_mock)}.unwrap();
    assert!(matches!(ep.upload(&stage,NativeStageBudget{carrier:ArtifactBudget{max_tight:1,max_copy:1},..N}),Err(NativeStageError::Invalid(_))));
    assert!(matches!(ep.upload(&stage,NativeStageBudget{max_texture_allocation:0,..N}),Err(NativeStageError::Invalid(_))));
}

#[cfg(all(target_os="windows",target_arch="x86_64"))]
#[path="support/tx5b_raster_lease.rs"]
mod tx5b_raster_lease;
#[cfg(all(target_os="windows",target_arch="x86_64"))]
#[test]
#[ignore = "requires explicitly built native raster DLL and hardware D3D12"]
fn tx5b_raster_dll_fenced_upload(){
    let mut session=tx5b_raster_lease::Session::open();let id=session.id;let upload=session.upload;let mut fence=0;
    for f in 1..=14{let format=TextureFormat::from_raw(f).unwrap();let (w,h)=if f<11{(7,5)}else{(12,8)};let a=fixture(format,w,h);let s=NativeArtifactStage::new(&a,B).unwrap();
        let mut ep=unsafe{RasterArtifactEndpoint::new(&mut session,id,upload)}.unwrap();let r=ep.upload(&s,N).unwrap();assert!(r.completed_fence>fence);fence=r.completed_fence;
        println!("[PASS] native raster FFI format={} DXGI={} fence={} tight={} allocation={}",f,r.dxgi_format,fence,r.tight_bytes,r.texture_allocation);
    }
    let a=fixture(TextureFormat::Bc7Srgb,12,8);let s=NativeArtifactStage::new(&a,B).unwrap();let bad=[0xff;32];
    let mut req=ArtifactFfiRequest{size:96,abi:ARTIFACT_FFI_ABI,header:s.header(),mips:s.mips().as_ptr(),count:s.mips().len() as u32,reserved:0,payload:s.payload().as_ptr(),payload_len:s.payload().len() as u64,compile_key:s.compile_key().as_ptr(),payload_sha256:bad.as_ptr(),max_tight:B.max_tight,max_copy:B.max_copy,max_texture_allocation:N.max_texture_allocation,max_upload_allocation:N.max_upload_allocation};
    let mut out=ArtifactFfiReceipt::empty();assert_eq!(unsafe{upload(id,&req,&mut out)},-2);assert_eq!(out.completed_fence,0);
    req.payload_sha256=s.payload_sha256().as_ptr();req.abi=0;out=ArtifactFfiReceipt::empty();assert_eq!(unsafe{upload(id,&req,&mut out)},-1);
    req.abi=ARTIFACT_FFI_ABI;out=ArtifactFfiReceipt::empty();assert_eq!(unsafe{upload(0,&req,&mut out)},-3);
    let mut ep=unsafe{RasterArtifactEndpoint::new(&mut session,id,upload)}.unwrap();assert!(matches!(ep.upload(&s,NativeStageBudget{max_texture_allocation:1,..N}),Err(NativeStageError::Native{code:-2,..})));
    let next=ep.upload(&s,N).unwrap();assert_eq!(next.completed_fence,fence+1);
    println!("[PASS] TX.5B.1 actual raster DLL FFI: 14 formats, 4 negative calls, recovery upload; same session fenced");
}
