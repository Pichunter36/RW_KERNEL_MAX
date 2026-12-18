use rw_kernel_gpu::{compiled_texture::*,compiled_texture_cas::*,typed_texture::*};
use rw_texture_compiler::*;
use rw_material_system::{contracts::{Diagnostic,PinnedTextureRef,ResourceScope,Texture},resources::{TexturePayload,TextureResourceProvider}};
use std::{fs,path::PathBuf,sync::{Arc,Barrier,atomic::{AtomicU64,Ordering}},thread};
const BUILD:Hash256=[7;32];
static NEXT:AtomicU64=AtomicU64::new(0);
struct Temp(PathBuf);
impl Temp{fn new()->Self{loop{let p=std::env::temp_dir().join(format!("rw-tx4d-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));match fs::create_dir(&p){Ok(())=>return Self(p),Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>panic!("{e}")}}}}
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn limits()->CompilerLimits{CompilerLimits{max_encoded_bytes:1<<20,max_decode_bytes:1<<20,mip:rw_material_system::semantic_mips::MipBudget{max_pixel_bytes:1<<20,max_sample_visits:1<<20},artifact:ArtifactBudget{max_tight:1<<20,max_copy:1<<20},max_intermediate_tight:1<<20,max_intermediate_copy:1<<20,max_channel_blocks:1<<20,max_bc7_blocks:1<<20,max_external_decoded_mip:1<<20,max_inflight_keys:16}}
fn reference()->PinnedTextureRef{PinnedTextureRef{scope:ResourceScope::Self_,library_uid:None,resource_uid:"res_tx4d".into(),accepted_revision:4}}
fn settings()->CompileSettings{CompileSettings{semantic:Semantic::BaseColor,alpha:AlphaPolicy::None,mip:MipRecipe::LinearColor,profile:QualityProfile::Balanced,format:TextureFormat::Bc7Srgb,encoding:SampleEncoding::SrgbColor,scalar_channel:0,encoder:EncoderIdentity{kind:EncoderKind::Bc7Reference,build_sha256:BUILD},canonical_normal_positive_y:false}}
fn hex(h:Hash256)->String{h.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("")}
struct Provider{bytes:Arc<[u8]>,meta:Texture,mode:u8,calls:AtomicU64}
impl Provider{fn new(color:&str,seed:u8)->Self{let mut b=vec![];{let mut enc=png::Encoder::new(&mut b,8,4);enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);let mut writer=enc.write_header().unwrap();let pixels:Vec<u8>=(0..32).flat_map(|i|[seed.wrapping_add(i*3),128,255,255]).collect();writer.write_image_data(&pixels).unwrap();}Self{bytes:b.into(),meta:Texture{contract:"rw.texture/1.0".into(),kind:"image2d".into(),image_entry:"images/tex.png".into(),encoding:"png".into(),width:8,height:4,channels:4,bit_depth:8,color_encoding:color.into(),alpha_semantics:"straight".into(),orientation:"top-left".into(),extensions:Default::default()},mode:0,calls:AtomicU64::new(0)}}}
impl TextureResourceProvider for Provider{fn resolve_texture(&self,r:&PinnedTextureRef,_:usize)->std::result::Result<TexturePayload,Diagnostic>{self.calls.fetch_add(1,Ordering::Relaxed);if self.mode==1{return Err(Diagnostic{code:"DENIED".into(),path:"resource".into(),message:"test denial".into()});}let mut accepted=r.clone();if self.mode==2{accepted.accepted_revision+=1;}Ok(TexturePayload{reference:accepted,descriptor_content_hash:"producer-v1".into(),image_sha256:if self.mode==3{"0".repeat(64)}else{hex(sha256(&self.bytes))},metadata:self.meta.clone(),bytes:self.bytes.clone()})}}
fn service(t:&Temp,l:CompilerLimits)->TextureCompilerService{TextureCompilerService::new(TextureCas::open(&t.0).unwrap(),BUILD,l).unwrap()}
#[test]
fn tx4d_real_png_miss_hit_restart_no_decode(){let t=Temp::new();let p=Provider::new("srgb",11);let c=service(&t,limits());let r=reference();let s=settings();let a=c.compile(&p,&r,s,None,||false).unwrap();assert_eq!(a.status,CacheStatus::CompiledPublished);assert_eq!(a.artifact.descriptor().mips.len(),4);assert_eq!(a.artifact.payload().len(),80);let b=c.compile(&p,&r,s,None,||false).unwrap();assert_eq!(b.status,CacheStatus::Hit);assert_eq!(a.artifact.payload(),b.artifact.payload());let stat=c.stats();assert_eq!((stat.calls,stat.hits,stat.misses,stat.attempts,stat.published),(2,1,1,1,1));drop(c);let c=service(&t,CompilerLimits{max_decode_bytes:0,..limits()});let b=c.compile(&p,&r,s,None,||false).unwrap();assert_eq!(b.status,CacheStatus::Hit);assert_eq!(b.artifact.descriptor(),a.artifact.descriptor());assert_eq!(p.calls.load(Ordering::Relaxed),3);}
#[test]
fn tx4d_provider_admission_even_on_hit(){let t=Temp::new();let mut p=Provider::new("srgb",11);let c=service(&t,limits());let r=reference();let s=settings();c.compile(&p,&r,s,None,||false).unwrap();for mode in [1,2,3]{p.mode=mode;assert!(matches!(c.compile(&p,&r,s,None,||false),Err(CompilerError::Resource(_))));}assert_eq!(c.stats().hits,0);assert_eq!(c.stats().attempts,1);assert_eq!(c.stats().failed,3);}
#[test]
fn tx4d_explicit_paths_and_key_invalidation(){let t=Temp::new();let p=Provider::new("srgb",11);let c=service(&t,limits());let r=reference();let s=settings();let a=c.compile(&p,&r,s,None,||false).unwrap();let typed=CompileSettings{encoder:EncoderIdentity{kind:EncoderKind::Typed,build_sha256:BUILD},format:TextureFormat::Rgba8Srgb,profile:QualityProfile::High,..s};let b=c.compile(&p,&r,typed,None,||false).unwrap();assert_ne!(a.artifact.descriptor().compile_key,b.artifact.descriptor().compile_key);let p2=Provider::new("srgb",12);let b=c.compile(&p2,&r,s,None,||false).unwrap();assert_ne!(a.artifact.descriptor().compile_key,b.artifact.descriptor().compile_key);let p=Provider::new("data",11);let bc4=CompileSettings{semantic:Semantic::Roughness,mip:MipRecipe::ScalarData,format:TextureFormat::Bc4Unorm,encoding:SampleEncoding::ScalarData,encoder:EncoderIdentity{kind:EncoderKind::Bc45Reference,build_sha256:BUILD},..s};assert_eq!(c.compile(&p,&r,bc4,None,||false).unwrap().artifact.descriptor().header.format,11);let bc5=CompileSettings{semantic:Semantic::RgData,mip:MipRecipe::PackedData,format:TextureFormat::Bc5Unorm,encoding:SampleEncoding::RgData,..bc4};assert_eq!(c.compile(&p,&r,bc5,None,||false).unwrap().artifact.descriptor().header.format,12);assert!(matches!(c.compile(&p,&r,s,None,||false),Err(CompilerError::Invalid(_))));}
#[test]
fn tx4d_single_flight_eight_threads(){let t=Temp::new();let c=Arc::new(service(&t,limits()));let p=Arc::new(Provider::new("srgb",11));let gate=Arc::new(Barrier::new(8));let mut jobs=vec![];for _ in 0..8{let(c,p,gate)=(c.clone(),p.clone(),gate.clone());jobs.push(thread::spawn(move||{gate.wait();c.compile(&*p,&reference(),settings(),None,||false).unwrap()}));}let outputs:Vec<_>=jobs.into_iter().map(|j|j.join().unwrap()).collect();assert_eq!(outputs.iter().filter(|o|o.status==CacheStatus::CompiledPublished).count(),1);assert_eq!(outputs.iter().filter(|o|o.status==CacheStatus::Hit).count(),7);assert!(outputs.iter().all(|o|o.artifact.payload()==outputs[0].artifact.payload()));assert_eq!(c.stats().attempts,1);assert_eq!(p.calls.load(Ordering::Relaxed),8);}
#[test]
fn tx4d_cancelled_miss_retry(){let t=Temp::new();let p=Provider::new("srgb",11);let c=service(&t,limits());let r=reference();let s=settings();assert!(matches!(c.compile(&p,&r,s,None,||c.stats().attempts>0),Err(CompilerError::Cancelled)));assert_eq!(c.stats().published,0);assert_eq!(c.stats().cancelled,1);assert_eq!(c.compile(&p,&r,s,None,||false).unwrap().status,CacheStatus::CompiledPublished);}
#[test]
fn tx4d_corruption_is_not_miss(){let t=Temp::new();let p=Provider::new("srgb",11);let c=service(&t,limits());let r=reference();let s=settings();let a=c.compile(&p,&r,s,None,||false).unwrap();let key=hex(a.artifact.descriptor().compile_key);let shard=t.0.join(&key[..2]);let name=fs::read_to_string(shard.join(format!("{key}.commit"))).unwrap();let path=shard.join(name).join("texture.dds");let mut bytes=fs::read(&path).unwrap();bytes[148]^=1;fs::write(path,bytes).unwrap();assert!(matches!(c.compile(&p,&r,s,None,||false),Err(CompilerError::Cas(CasError::Corrupt(_)))));assert_eq!(c.stats().attempts,1);}
unsafe extern "C" fn abi()->u32{EXTERNAL_BC7_ABI}
unsafe extern "C" fn mock(w:u32,h:u32,_:u32,_:*const u8,_:usize,b:*mut u8,bn:usize,d:*mut u8,dn:usize)->i32{
    if bn!=(((w+3)/4)*((h+3)/4)*16) as usize||dn!=(w*h*4) as usize{return -1;}
    let block=encode_bc7_mode6(&[[0,0,0,255];16]);let out=unsafe{std::slice::from_raw_parts_mut(b,bn)};for v in out.chunks_exact_mut(16){v.copy_from_slice(&block);}let decoded=unsafe{std::slice::from_raw_parts_mut(d,dn)};let pixel=decode_bc7_mode6(&block).unwrap()[0];for v in decoded.chunks_exact_mut(4){v.copy_from_slice(&pixel);}0
}
#[test]
fn tx4d_external_identity_no_fallback_and_offline_hit(){let t=Temp::new();let p=Provider::new("srgb",11);let c=service(&t,limits());let r=reference();let s=CompileSettings{encoder:EncoderIdentity{kind:EncoderKind::Bc7DirectXTex,build_sha256:[9;32]},..settings()};assert!(matches!(c.compile(&p,&r,s,None,||false),Err(CompilerError::Invalid(_))));let lease=();let wrong=unsafe{ExternalBc7Codec::new(&lease,abi,mock,[8;32])}.unwrap();assert!(c.compile(&p,&r,s,Some(&wrong),||false).is_err());assert_eq!(c.stats().attempts,0);let codec=unsafe{ExternalBc7Codec::new(&lease,abi,mock,[9;32])}.unwrap();let a=c.compile(&p,&r,s,Some(&codec),||false).unwrap();assert_eq!(a.status,CacheStatus::CompiledPublished);let b=c.compile(&p,&r,s,None,||false).unwrap();assert_eq!(b.status,CacheStatus::Hit);assert_eq!(a.artifact.payload(),b.artifact.payload());}
#[test]
fn tx4d_budget_and_build_fail_closed(){let t=Temp::new();let p=Provider::new("srgb",11);let c=service(&t,CompilerLimits{max_decode_bytes:1,..limits()});let r=reference();let s=settings();assert!(c.compile(&p,&r,s,None,||false).is_err());assert_eq!(c.stats().published,0);let c=service(&t,limits());let wrong=CompileSettings{encoder:EncoderIdentity{kind:EncoderKind::Bc7Reference,build_sha256:[3;32]},..s};assert!(c.compile(&p,&r,wrong,None,||false).is_err());assert_eq!(c.stats().attempts,0);assert_eq!(c.compile(&p,&r,s,None,||false).unwrap().status,CacheStatus::CompiledPublished);}
#[test]
fn tx4d_predecode_identity_golden(){let t=Temp::new();let mut p=Provider::new("srgb",11);let f:serde_json::Value=serde_json::from_str(include_str!("../contracts/compiler_service_golden_v1.json")).unwrap();let h=f["pngHex"].as_str().unwrap();p.bytes=(0..h.len()/2).map(|i|u8::from_str_radix(&h[2*i..2*i+2],16).unwrap()).collect::<Vec<_>>().into();let c=service(&t,limits());let out=c.compile(&p,&reference(),settings(),None,||false).unwrap();let r=out.artifact.request();for (name,value) in [("sourceSha256",r.source_content_sha256),("descriptorSha256",r.source_descriptor_sha256),("preparationSha256",r.preparation_sha256),("channelSha256",r.channel_schema_sha256),("preparedIdentity",r.prepared_identity),("compileKey",out.artifact.descriptor().compile_key)]{assert_eq!(hex(value),f[name].as_str().unwrap(),"{name}");}}

#[test]
fn tx5a_service_artifact_handoff(){
    use rw_kernel_gpu::compiled_texture_staging::NativeArtifactStage;
    use std::io::Write;
    let t=Temp::new();let mut p=Provider::new("srgb",11);
    let mut bytes=Vec::new();
    {let mut enc=png::Encoder::new(&mut bytes,8,4);enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);let mut writer=enc.write_header().unwrap();writer.write_image_data(&[255;128]).unwrap();}
    p.bytes=bytes.into();
    let c=service(&t,limits());let r=reference();let s=settings();
    let a=c.compile(&p,&r,s,None,||false).unwrap();assert_eq!(a.status,CacheStatus::CompiledPublished);drop(c);
    let c=service(&t,CompilerLimits{max_decode_bytes:0,..limits()});
    let hit=c.compile(&p,&r,s,None,||false).unwrap();assert_eq!(hit.status,CacheStatus::Hit);
    let v=NativeArtifactStage::new(&hit.artifact,limits().artifact).unwrap();
    assert_eq!(v.payload(),a.artifact.payload());assert_eq!(v.header().format,14);
    for block in v.payload().chunks_exact(16){let b=<&[u8;16]>::try_from(block).unwrap();assert_eq!(decode_bc7_mode6(b).unwrap(),[[255;4];16]);}
    if let Some(dir)=std::env::var_os("RW_TX5A_PROBE_DIR"){
        let mut f=fs::OpenOptions::new().write(true).create_new(true).open(PathBuf::from(dir).join("service.bin")).unwrap();
        f.write_all(&v.probe_prefix()).unwrap();f.write_all(v.payload()).unwrap();f.sync_all().unwrap();
    }
}

#[cfg(all(target_os="windows",target_arch="x86_64"))]
#[path="../../rw_kernel_gpu/tests/support/tx5b_raster_lease.rs"]
mod tx5b_raster_lease;
#[cfg(all(target_os="windows",target_arch="x86_64"))]
#[test]
#[ignore = "requires explicitly built native raster DLL and hardware D3D12"]
fn tx5b_compiler_cas_hit_native_ffi(){
    use rw_kernel_gpu::{compiled_texture_staging::NativeArtifactStage,compiled_texture_ffi::*};
    let t=Temp::new();let p=Provider::new("srgb",11);let c=service(&t,limits());let r=reference();let s=settings();
    let first=c.compile(&p,&r,s,None,||false).unwrap();assert_eq!(first.status,CacheStatus::CompiledPublished);drop(c);
    let c=service(&t,CompilerLimits{max_decode_bytes:0,..limits()});let hit=c.compile(&p,&r,s,None,||false).unwrap();assert_eq!(hit.status,CacheStatus::Hit);assert_eq!(first.artifact.descriptor(),hit.artifact.descriptor());
    let stage=NativeArtifactStage::new(&hit.artifact,limits().artifact).unwrap();let mut session=tx5b_raster_lease::Session::open();let id=session.id;let call=session.upload;
    let mut ep=unsafe{RasterArtifactEndpoint::new(&mut session,id,call)}.unwrap();let receipt=ep.upload(&stage,NativeStageBudget{carrier:limits().artifact,max_texture_allocation:8<<20,max_upload_allocation:8<<20}).unwrap();
    assert_eq!(receipt.dxgi_format,99);assert_eq!(receipt.tight_bytes,80);assert_eq!(c.stats().attempts,0);
    println!("[PASS] TX.5B.1 actual compiler CAS HIT -> raster DLL FFI; fence={}",receipt.completed_fence);
}

#[test]
fn tx5b2_preview_stage_admission(){
    use rw_kernel_gpu::{compiled_texture_preview::*,compiled_texture_ffi::NativeStageBudget};
    let t=Temp::new();let c=service(&t,limits());let p=Provider::new("srgb",11);
    let a=c.compile(&p,&reference(),settings(),None,||false).unwrap();
    let b=NativeStageBudget{carrier:limits().artifact,max_texture_allocation:8<<20,max_upload_allocation:8<<20};
    let stage=TypedPreviewStage::new(&a.artifact,b,[100.,50.]).unwrap();
    stage.with_request(|r|{assert_eq!(r.size,24);assert_eq!(r.repeat_u_mm,100.);assert_eq!(r.repeat_v_mm,50.);let x=unsafe{&*r.artifact};assert_eq!(x.payload,a.artifact.payload().as_ptr());assert_eq!(x.payload_len,80);});
    for repeat in [[0.,50.],[100.,10001.],[f32::NAN,50.]]{assert!(TypedPreviewStage::new(&a.artifact,b,repeat).is_err());}
    let p=Provider::new("data",11);
    let s=CompileSettings{semantic:Semantic::Roughness,mip:MipRecipe::ScalarData,format:TextureFormat::Bc4Unorm,encoding:SampleEncoding::ScalarData,encoder:EncoderIdentity{kind:EncoderKind::Bc45Reference,build_sha256:BUILD},..settings()};
    let a=c.compile(&p,&reference(),s,None,||false).unwrap();assert!(TypedPreviewStage::new(&a.artifact,b,[100.,50.]).is_err());
}

#[cfg(all(target_os="windows",target_arch="x86_64"))]
#[path="support/tx5b2_typed_preview.rs"]
mod tx5b2_typed_preview;
#[test]
fn image_draft_compile_never_publishes_to_cas(){let t=Temp::new();let p=Provider::new("srgb",11);let c=service(&t,limits());let r=reference();let s=settings();let a=c.compile_transient(&p,&r,s,||false).unwrap();assert!(c.lookup_artifact(a.request()).unwrap().is_none());assert_eq!(c.stats().published,0);let b=c.compile(&p,&r,s,None,||false).unwrap();assert_eq!(b.status,CacheStatus::CompiledPublished);assert_eq!(a.payload(),b.artifact.payload());assert!(matches!(c.compile_transient(&p,&r,s,||true),Err(CompilerError::Cancelled)));}

// III-A1.2: true evaluator outputs, not fabricated native leases. Same compiler
// service and actual encoded PNG input for comparison; no production Host.
fn field_plan(recipe:serde_json::Value, outputs:&[&str], width:u32,height:u32,seed:u32)->rw_texture_engine::Plan {
    let r=rw_texture_engine::parse_recipe(&recipe.to_string()).unwrap();
    let i=rw_texture_engine::parse_instance(&serde_json::json!({"schema":"rw.texture.instance/0.1","recipeRef":{"scope":"SELF","resourceUid":"res_brick_recipe_example","acceptedRevision":1},"overrides":{},"seed":seed,"tileSizeMm":[600,300],"bake":{"width":width,"height":height,"profile":"rw.pt.cpu.ref/1","outputs":outputs}}).to_string()).unwrap();
    let reference=rw_texture_engine::ResourceRef{scope:"SELF".into(),resource_uid:"res_brick_recipe_example".into(),accepted_revision:1,library_uid:None};
    rw_texture_engine::prepare(&r,&i,&reference).unwrap()
}
fn brick()->serde_json::Value {serde_json::from_str(include_str!("../../rw_texture_engine/tests/brick_recipe.json")).unwrap()}
fn constant_recipe(op:&str,inputs:serde_json::Value,semantic:&str,encoding:&str)->serde_json::Value {
    serde_json::json!({"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"fixture","tile":{"defaultSizeMm":[600,300],"boundary":"wrap"},"parameters":[],"dependencies":{},"nodes":[{"id":"target","op":op,"inputs":inputs}],"outputs":[{"id":"result","semantic":semantic,"encoding":encoding,"source":{"node":"target","port":"out"}}]})
}
fn png_provider(draft:&rw_texture_engine::EncodedDraft,id:&str)->Provider {
    let field=draft.outputs.iter().find(|f| f.id==id).unwrap();
    let (channels,depth,color)=match field.encoding.as_str(){"srgb8.rgb"=>(3,8,"srgb"),"srgb8.rgba"=>(4,8,"srgb"),"normal8.rgb"=>(3,8,"data"),"data8.r"=>(1,8,"data"),"data16.r"=>(1,16,"data"),_=>panic!("fixture encoding")};
    Provider{bytes:Arc::from(field.png.as_slice()),meta:Texture{contract:"rw.texture/1.0".into(),kind:"image2d".into(),
        image_entry:"images/tex.png".into(),encoding:"png".into(),width:draft.width as u32,height:draft.height as u32,
        channels,bit_depth:depth,color_encoding:color.into(),alpha_semantics:if channels==4{"straight"}else{"none"}.into(),
        orientation:"top-left".into(),extensions:Default::default()},mode:0,calls:AtomicU64::new(0)}
}
fn exact_settings(semantic:Semantic)->CompileSettings {
    let (mip,format,encoding,normal)=match semantic {
        Semantic::BaseColor|Semantic::Color|Semantic::EmissionColor=>(MipRecipe::LinearColor,TextureFormat::Rgba32Float,SampleEncoding::LinearColor,false),
        Semantic::NormalTs=>(MipRecipe::NormalXyz,TextureFormat::Rgba32Float,SampleEncoding::NormalXyzUnorm,true),
        _=>(MipRecipe::ScalarData,TextureFormat::R32Float,SampleEncoding::ScalarData,false),
    };
    CompileSettings{semantic,alpha:AlphaPolicy::None,mip,profile:QualityProfile::Exact,format,encoding,scalar_channel:0,encoder:EncoderIdentity{kind:EncoderKind::Typed,build_sha256:BUILD},canonical_normal_positive_y:normal}
}
fn floats(a:&CompiledTextureArtifact)->Vec<f32>{a.payload().chunks_exact(4).map(|p|f32::from_le_bytes(p.try_into().unwrap())).collect()}
fn assert_artifact(a:&CompiledTextureArtifact){validate_artifact(a.request(),a.descriptor(),a.payload(),limits().artifact).unwrap();}
#[test]
fn a12_real_fields_and_png_all_mips_parity() {
    let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["baseColor","roughness","mask","normal"],32,16,42);
    let fields=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let encoded=rw_texture_engine::evaluate_admitted_source(&p,||false).unwrap();
    for (id,semantic,tolerance) in [("baseColor",Semantic::BaseColor,0.005f32),("roughness",Semantic::Roughness,0.002),("mask",Semantic::Mask,0.0)] {
        let s=exact_settings(semantic);let old=c.compile(&png_provider(&encoded,id),&reference(),s,None,||false).unwrap();
        let new=c.compile_native_field(&fields,id,s,1<<20,None,||false).unwrap();
        assert_eq!(new.status,CacheStatus::CompiledPublished);assert_artifact(&new.artifact);
        assert_ne!(old.artifact.descriptor().compile_key,new.artifact.descriptor().compile_key);
        assert_eq!(old.artifact.descriptor().mips,new.artifact.descriptor().mips);
        let a=floats(&old.artifact);let b=floats(&new.artifact);assert_eq!(a.len(),b.len());
        for (x,y) in a.iter().zip(&b){assert!((x-y).abs()<=tolerance,"{id}: {x} vs {y}");}
        let hit=c.compile_native_field(&fields,id,s,1<<20,None,||false).unwrap();
        assert_eq!(hit.status,CacheStatus::Hit);assert_eq!(hit.artifact.descriptor(),new.artifact.descriptor());
    }
    let n=c.compile_native_field(&fields,"normal",exact_settings(Semantic::NormalTs),1<<20,None,||false).unwrap();assert_artifact(&n.artifact);
    for p in floats(&n.artifact).chunks_exact(4){let len=p[..3].iter().map(|x|(2.0*x-1.0).powi(2)).sum::<f32>();assert!((len-1.0).abs()<2e-5);assert_eq!(p[3],1.0);}
}
#[test]
fn a12_scalar_and_normal_do_not_roundtrip_through_png() {
    let t=Temp::new();let c=service(&t,limits());
    for (recipe,s,expected) in [
        (constant_recipe("field.constant.float@1",serde_json::json!({"value":{"value":0.5}}),"roughness","data8.r"),exact_settings(Semantic::Roughness),vec![0.5]),
        (constant_recipe("normal.flat@1",serde_json::json!({}),"normalTS","normal8.rgb"),exact_settings(Semantic::NormalTs),vec![0.5,0.5,1.0,1.0]),
    ] {
        let p=field_plan(recipe,&["result"],8,4,42);let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();let e=rw_texture_engine::evaluate_admitted_source(&p,||false).unwrap();
        let new=c.compile_native_field(&f,"result",s,1<<20,None,||false).unwrap();let old=c.compile(&png_provider(&e,"result"),&reference(),s,None,||false).unwrap();
        assert_eq!(&floats(&new.artifact)[..expected.len()],expected.as_slice());
        if s.semantic==Semantic::Roughness {assert_eq!(hex(new.artifact.request().source_content_sha256),"9d958e18293ad3ee5af91af9c5a129b7e440be23e97264aae4f11da60bed0b17");}
        assert_ne!(new.artifact.payload(),old.artifact.payload());
        let reopened=service(&t,limits());let hit=reopened.compile_native_field(&f,"result",s,1<<20,None,||false).unwrap();assert_eq!(hit.status,CacheStatus::Hit);assert_eq!(hit.artifact.payload(),new.artifact.payload());
    }
}
#[test]
fn a12_budget_identity_cancel_and_semantic_rejection() {
    let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["roughness","mask"],32,16,42);
    let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();let s=exact_settings(Semantic::Roughness);
    assert!(c.compile_native_field(&f,"missing",s,1<<20,None,||false).is_err());
    assert!(c.compile_native_field(&f,"mask",s,1<<20,None,||false).is_err());
    assert!(c.compile_native_field(&f,"roughness",s,f.retained_bytes(),None,||false).is_err());
    assert!(matches!(c.compile_native_field(&f,"roughness",s,1<<20,None,||true),Err(CompilerError::Cancelled)));
    assert!(matches!(c.compile_native_field(&f,"roughness",s,1<<20,None,||c.stats().attempts>0),Err(CompilerError::Cancelled)));
    assert_eq!(c.stats().published,0);
    let c=service(&t,limits());let a=c.compile_native_field(&f,"roughness",s,1<<20,None,||false).unwrap();assert_eq!(a.status,CacheStatus::CompiledPublished);
    // Same exact generation with different output ID or changed seed is not the same request.
    let other=c.compile_native_field(&f,"mask",exact_settings(Semantic::Mask),1<<20,None,||false).unwrap();assert_ne!(a.artifact.descriptor().compile_key,other.artifact.descriptor().compile_key);
    let p=field_plan(brick(),&["roughness","mask"],32,16,43);let f2=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let b=c.compile_native_field(&f2,"roughness",s,1<<20,None,||false).unwrap();assert_ne!(a.artifact.descriptor().compile_key,b.artifact.descriptor().compile_key);
    assert!(c.compile_native_field(&f,"roughness",s,f.retained_bytes(),None,||false).is_err()); // budget is enforced even on hit
}
#[test]
fn a12_height_requires_exact_metric_metadata() {
    let t=Temp::new();let c=service(&t,limits());let mut r=constant_recipe("height.encode@1",serde_json::json!({"height":{"node":"physical","port":"height"},"minHeightMm":{"value":-1},"maxHeightMm":{"value":3}}),"height","data16.r");
    r["nodes"].as_array_mut().unwrap().extend([serde_json::json!({"id":"scalar","op":"field.constant.float@1","inputs":{"value":{"value":0.5}}}),serde_json::json!({"id":"physical","op":"height.fromScalar@1","inputs":{"source":{"node":"scalar","port":"out"},"amplitudeMm":{"value":2},"baseMm":{"value":0}}})]);
    let p=field_plan(r,&["result"],8,4,42);let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let s=CompileSettings{mip:MipRecipe::HeightNormalized{min_mm:-1.0,max_mm:3.0},..exact_settings(Semantic::Height)};
    let a=c.compile_native_field(&f,"result",s,1<<20,None,||false).unwrap();assert!(floats(&a.artifact).iter().all(|v|*v==0.5));
    let wrong=CompileSettings{mip:MipRecipe::HeightNormalized{min_mm:0.0,max_mm:3.0},..s};assert!(c.compile_native_field(&f,"result",wrong,1<<20,None,||false).is_err());
    let p=field_plan(constant_recipe("field.constant.float@1",serde_json::json!({"value":{"value":0.5}}),"height","data16.r"),&["result"],8,4,42);let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();assert!(c.compile_native_field(&f,"result",s,1<<20,None,||false).is_err());
}
#[test]
fn a12_reference_compression_uses_existing_artifact_kernel() {
    let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["baseColor","roughness"],32,16,42);let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let color=c.compile_native_field(&f,"baseColor",settings(),1<<20,None,||false).unwrap();assert_artifact(&color.artifact);assert_eq!(color.artifact.descriptor().header.format,TextureFormat::Bc7Srgb as u32);
    let s=CompileSettings{format:TextureFormat::Bc4Unorm,profile:QualityProfile::Balanced,encoder:EncoderIdentity{kind:EncoderKind::Bc45Reference,build_sha256:BUILD},..exact_settings(Semantic::Roughness)};
    let scalar=c.compile_native_field(&f,"roughness",s,1<<20,None,||false).unwrap();assert_artifact(&scalar.artifact);assert_eq!(scalar.artifact.descriptor().header.format,TextureFormat::Bc4Unorm as u32);
}

#[test]
fn a12_color_alpha_and_unsupported_packed_roles() {
    let t=Temp::new();let c=service(&t,limits());
    let recipe=constant_recipe("field.constant.color4@1",serde_json::json!({"value":{"value":[0.2,0.4,0.6,0.5]}}),"colorAlpha","srgb8.rgba");
    let p=field_plan(recipe,&["result"],8,4,42);let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let s=exact_settings(Semantic::Color);assert!(c.compile_native_field(&f,"result",s,1<<20,None,||false).is_err());
    let s=CompileSettings{alpha:AlphaPolicy::Straight,mip:MipRecipe::StraightAlphaColor,..s};
    let a=c.compile_native_field(&f,"result",s,1<<20,None,||false).unwrap();assert_artifact(&a.artifact);
    for px in floats(&a.artifact).chunks_exact(4){for (x,y) in px.iter().zip([0.2f32,0.4,0.6,0.5]){assert!((x-y).abs()<1e-6);}}
    let p=field_plan(constant_recipe("field.constant.vec3@1",serde_json::json!({"value":{"value":[0.2,0.4,0.6]}}),"packedData","data8.rgb"),&["result"],8,4,42);
    let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let s=CompileSettings{semantic:Semantic::RgData,mip:MipRecipe::PackedData,encoding:SampleEncoding::RgData,format:TextureFormat::Rg8Unorm,profile:QualityProfile::High,..s};
    assert!(matches!(c.compile_native_field(&f,"result",s,1<<20,None,||false),Err(CompilerError::Invalid("RW_TX_NATIVE_FIELD_UNSUPPORTED"))));
}

/// Opt-in local CPU A/B; cold, separate cache roots, same Plan/settings/output.
/// Reports wall times and payload sizes, NOT peak RSS, GPU timing or Host/Pilot IO.
#[test]
#[ignore = "controlled native CPU A/B; run explicitly in release profile"]
fn a12_cold_cpu_ab() {
    use std::time::Instant;
    let mib=1024u64*1024;
    let l=CompilerLimits{max_encoded_bytes:128*mib as usize,max_decode_bytes:128*mib as usize,
        mip:rw_material_system::semantic_mips::MipBudget{max_pixel_bytes:256*mib,max_sample_visits:100*mib},
        artifact:ArtifactBudget{max_tight:128*mib,max_copy:128*mib},..limits()};
    let s=exact_settings(Semantic::BaseColor);
    for extent in [512,1024] {for run in 0..3 {
        let p=field_plan(brick(),&["baseColor"],extent,extent,42);
        let old_root=Temp::new();let old=service(&old_root,l);let new_root=Temp::new();let new=service(&new_root,l);
        let png_path=|| {let start=Instant::now();let e=rw_texture_engine::evaluate_admitted_source(&p,||false).unwrap();let source_ms=start.elapsed().as_secs_f64()*1000.0;
            let png_bytes=e.outputs[0].png.len();let start=Instant::now();let out=old.compile(&png_provider(&e,"baseColor"),&reference(),s,None,||false).unwrap();(source_ms,start.elapsed().as_secs_f64()*1000.0,png_bytes,out)};
        let field_path=|| {let start=Instant::now();let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();let source_ms=start.elapsed().as_secs_f64()*1000.0;
            let retained=f.retained_bytes();let start=Instant::now();let out=new.compile_native_field(&f,"baseColor",s,256*mib,None,||false).unwrap();(source_ms,start.elapsed().as_secs_f64()*1000.0,retained,out)};
        let (a,b)=if run%2==0{let a=png_path();let b=field_path();(a,b)}else{let b=field_path();let a=png_path();(a,b)};
        assert_eq!(a.3.status,CacheStatus::CompiledPublished);assert_eq!(b.3.status,CacheStatus::CompiledPublished);
        assert_eq!(a.3.artifact.descriptor().mips,b.3.artifact.descriptor().mips);
        let max_error=floats(&a.3.artifact).iter().zip(floats(&b.3.artifact)).map(|(x,y)|(x-y).abs()).fold(0.0f32,f32::max);
        assert!(max_error<=0.005);
        println!("A12_AB extent={extent} run={run} png_source_ms={:.3} png_compile_ms={:.3} field_source_ms={:.3} field_compile_ms={:.3} png_bytes={} field_retained_bytes={} plan_upper_bytes={} artifact_bytes={} max_linear_error={max_error}",a.0,a.1,b.0,b.1,a.2,b.2,p.memory_upper_bound(),b.3.artifact.payload().len());
    }}
}

#[test]
fn a15_direct_leaf_artifact_existing_v8_packet_admission() {
    use rw_kernel_gpu::{compiled_material_packet::{MaterialMap,MaterialInstance,PacketBudget,TypedMaterialPacket},compiled_texture_ffi::NativeStageBudget};
    let t=Temp::new();let c=service(&t,limits());let p=field_plan(brick(),&["baseColor","roughness"],32,16,42);
    let f=rw_texture_engine::evaluate_admitted_fields(&p,p.memory_upper_bound(),||false).unwrap();
    let color=c.compile_native_field(&f,"baseColor",settings(),1<<20,None,||false).unwrap().artifact;
    let s=CompileSettings{format:TextureFormat::Bc4Unorm,profile:QualityProfile::Balanced,encoder:EncoderIdentity{kind:EncoderKind::Bc45Reference,build_sha256:BUILD},..exact_settings(Semantic::Roughness)};
    let roughness=c.compile_native_field(&f,"roughness",s,1<<20,None,||false).unwrap().artifact;
    let images=[color,roughness];let mut map=MaterialInstance{slots:[MaterialMap::NONE;6]};
    map.slots[0]=MaterialMap{image_index:0,repeat_mm:600.0,repeat_v_mm:300.0,..MaterialMap::NONE};
    map.slots[2]=MaterialMap{image_index:1,repeat_mm:10.0,repeat_v_mm:20.0,address_mode:2,..MaterialMap::NONE};
    let maps=[map;100];let budget=PacketBudget{image:NativeStageBudget{carrier:limits().artifact,max_texture_allocation:8<<20,max_upload_allocation:8<<20},max_total_tight:2<<20,max_total_copy:2<<20};
    let packet=TypedMaterialPacket::new_verified_scene(&images,&maps,budget).unwrap();
    packet.with_request(|r|{assert_eq!(r.image_count,2);assert_eq!(r.instance_count,100);assert_eq!(r.maps,maps.as_ptr());});
    // Exact CPU-oracle float format must not masquerade as a supported V8 map.
    let exact=c.compile_native_field(&f,"baseColor",exact_settings(Semantic::BaseColor),1<<20,None,||false).unwrap().artifact;
    drop(packet);let [_,roughness]=images;let bad=[exact,roughness];assert!(TypedMaterialPacket::new_verified_scene(&bad,&maps,budget).is_err());
}

#[path="support/a15b_execution.rs"]
mod a15b_execution;

#[path="support/native_material_integration.rs"]
mod native_material_integration;

#[test]
fn f1_shared_prepared_artifact_bank_atomic_budget_and_conflict(){
    use rw_kernel_gpu::{compiled_material_packet::PacketBudget,compiled_texture_ffi::NativeStageBudget};
    let t=Temp::new();let c=service(&t,limits());
    let a=c.compile(&Provider::new("srgb",11),&reference(),settings(),None,||false).unwrap().artifact;
    let b=c.compile(&Provider::new("srgb",12),&reference(),settings(),None,||false).unwrap().artifact;
    let layout=plan_layout(a.request().format,a.request().width,a.request().height,1<<20,1<<20).unwrap();
    let budget=PacketBudget{image:NativeStageBudget{carrier:limits().artifact,max_texture_allocation:1<<20,max_upload_allocation:1<<20},max_total_tight:layout.tight_bytes,max_total_copy:layout.copy_bytes};
    let mut images=vec![];let(mut tight,mut copy)=(0,0);
    assert_eq!(intern_prepared_artifact(&mut images,a.clone(),budget,&mut tight,&mut copy),Ok(0));
    for _ in 0..100 {assert_eq!(intern_prepared_artifact(&mut images,a.clone(),budget,&mut tight,&mut copy),Ok(0));}
    assert_eq!((images.len(),tight,copy),(1,layout.tight_bytes,layout.copy_bytes));
    let (request,mut descriptor,mut payload)=a.clone().into_parts();
    // Alter a BC7 endpoint bit (not the mode bits); seal the conflicting but
    // structurally valid output of the same request to exercise the bank fence.
    payload[1]^=1;descriptor.payload_sha256=sha256(&payload);
    let conflict=CompiledTextureArtifact::from_verified_parts(request,descriptor,payload,limits().artifact).unwrap();
    assert_eq!(intern_prepared_artifact(&mut images,conflict,budget,&mut tight,&mut copy),Err("RW_TX_SCENE_ARTIFACT_CONFLICT"));
    assert_eq!(intern_prepared_artifact(&mut images,b.clone(),budget,&mut tight,&mut copy),Err("RW_TX_SCENE_TOTAL_BUDGET"));
    assert_eq!((images.len(),tight,copy),(1,layout.tight_bytes,layout.copy_bytes));
    assert_eq!(images[0].descriptor(),a.descriptor());assert_eq!(images[0].payload(),a.payload());
    let copy_limited=PacketBudget{max_total_tight:2*layout.tight_bytes,..budget};
    assert_eq!(intern_prepared_artifact(&mut images,b.clone(),copy_limited,&mut tight,&mut copy),Err("RW_TX_SCENE_TOTAL_BUDGET"));
    assert_eq!((images.len(),tight,copy),(1,layout.tight_bytes,layout.copy_bytes));
    let expanded=PacketBudget{max_total_tight:2*layout.tight_bytes,max_total_copy:2*layout.copy_bytes,..budget};
    assert_eq!(intern_prepared_artifact(&mut images,b.clone(),expanded,&mut tight,&mut copy),Ok(1));
    assert_eq!((images.len(),tight,copy),(2,2*layout.tight_bytes,2*layout.copy_bytes));
    assert_eq!(images[0].descriptor(),a.descriptor());assert_eq!(images[1].descriptor(),b.descriptor());
}
