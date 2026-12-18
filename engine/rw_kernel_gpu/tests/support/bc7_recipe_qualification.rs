//! TX.3B.2b: real bundled recipe measurements; test-only, no renderer change.
use super::*;
use rw_texture_engine::{builtin_catalog,stage_builtin_production,BuiltinPreviewRequest};
use rw_material_system::texture::decode_png;
use rw_material_contracts::Texture;
use serde_json::Value;
use sha2::{Digest,Sha256};
use std::collections::BTreeMap;
const IDS:[&str;13]=["checker","grid","stripes","gradient","dots","perforation","brick","concrete","brushed_metal","powder_coating","rubber","fabric","tread_plate"];
fn digest(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
struct RecipeCase{ id:String,output:String,tile:[f64;2],png_sha:String,generation:String,prepared:PreparedImage,raw:TypedImage }
fn prepare_case(meta:&Value,size:u32)->RecipeCase{
    let id=meta["id"].as_str().unwrap();let scalar=id=="perforation";let output=if scalar{"mask"}else{"baseColor"};
    let tile:[f64;2]=serde_json::from_value(meta["tile"]["defaultSizeMm"].clone()).unwrap();
    let request=BuiltinPreviewRequest{recipe_id:id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:tile,width:size,height:size,output:output.into()};
    let set=stage_builtin_production(&request,||false).unwrap();let draft=set.draft();
    let image=draft.outputs.iter().find(|o|o.id==output).unwrap();
    assert_eq!(image.semantic,output);assert_eq!(image.encoding,if scalar{"data8.r"}else{"srgb8.rgb"});
    assert_eq!(digest(&image.png),image.sha256);assert_eq!((draft.width,draft.height),(size as usize,size as usize));
    let descriptor=Texture{contract:"rw.texture/1.0".into(),kind:"image2d".into(),image_entry:"qualification.png".into(),encoding:"png".into(),width:size,height:size,channels:if scalar{1}else{3},bit_depth:8,color_encoding:(if scalar{"data"}else{"srgb"}).into(),alpha_semantics:"none".into(),orientation:"top-left".into(),extensions:BTreeMap::new()};
    let decoded=decode_png(&image.png,&descriptor,1<<24).unwrap();
    let base=PreparedImage{identity:image.sha256.clone(),interpretation:if scalar{TextureInterpretation::Data}else{TextureInterpretation::LinearColor},levels:vec![PreparedMip{width:size,height:size,pixels:Arc::new(decoded.pixels().to_vec())}]};
    let chain=compile_semantic_mips(&base,if scalar{MipPolicy::ScalarData}else{MipPolicy::LinearColor},MipBudget{max_pixel_bytes:1<<25,max_sample_visits:1<<25},||false).unwrap();
    let raw=compile_typed_image(&chain.image,EncodeRequest{format:if scalar{TextureFormat::R8Unorm}else{TextureFormat::Rgba8Srgb},encoding:if scalar{SampleEncoding::ScalarData}else{SampleEncoding::SrgbColor},scalar_channel:0},1<<24,1<<25).unwrap();
    RecipeCase{id:id.into(),output:output.into(),tile,png_sha:image.sha256.clone(),generation:draft.identity.generation_sha256.clone(),prepared:chain.image,raw}
}
fn catalog()->Vec<Value>{let c=builtin_catalog().unwrap();assert_eq!(c.iter().map(|v|v["id"].as_str().unwrap()).collect::<Vec<_>>(),IDS.to_vec());c}
#[test]
fn tx3b2b_builtin_corpus_preparation(){
    for meta in catalog(){let c=prepare_case(&meta,64);assert_eq!(c.raw.mips.len(),7);assert_eq!(c.prepared.levels.len(),7);assert_eq!(c.png_sha.len(),64);assert_eq!(c.generation.len(),64);assert!(c.tile.iter().all(|v|v.is_finite()&&*v>0.0));println!("[PREPARED] {} {} {}",c.id,c.output,c.png_sha);}
}
#[cfg(all(windows,target_arch="x86_64"))]
mod windows_corpus {
    use super::*;
    use serde_json::json;
    use std::{ffi::c_void,os::windows::ffi::OsStrExt,time::Instant};
    #[link(name="kernel32")]
    extern "system"{fn LoadLibraryExW(name:*const u16,file:*mut c_void,flags:u32)->*mut c_void;fn GetProcAddress(module:*mut c_void,name:*const u8)->*mut c_void;fn FreeLibrary(module:*mut c_void)->i32;}
    struct Module(*mut c_void);impl Drop for Module{fn drop(&mut self){unsafe{FreeLibrary(self.0);}}}
    fn span<'a>(image:&'a TypedImage,m:&MipLayout)->&'a[u8]{&image.payload[m.offset as usize..(m.offset+m.byte_count) as usize]}
    fn ref_decoded(image:&TypedImage,m:&MipLayout)->Vec<u8>{
        let mut rgba=vec![0;4*m.width as usize*m.height as usize];
        for (i,block) in span(image,m).chunks_exact(16).enumerate(){let wire:&[u8;16]=block.try_into().unwrap();let decoded=decode_bc7_mode6(wire).unwrap();let bx=i%((m.width as usize+3)/4);let by=i/((m.width as usize+3)/4);
            for (k,p) in decoded.iter().enumerate(){let x=bx*4+k%4;let y=by*4+k/4;if x<m.width as usize&&y<m.height as usize{let off=4*(y*m.width as usize+x);rgba[off..off+4].copy_from_slice(p);}}
        }rgba
    }
    fn linear(code:u8)->f64{let x=f64::from(code)/255.0;if x<=0.04045{x/12.92}else{((x+0.055)/1.055).powf(2.4)}}
    fn linear_metrics(original:&PreparedMip,decoded:&[u8])->Value{
        assert_eq!(decoded.len(),original.pixels.len()*4);let mut abs=[0.0f64;3];let mut sq=[0.0f64;3];let mut max=[0.0f64;3];
        for (a,b) in original.pixels.iter().zip(decoded.chunks_exact(4)){for c in 0..3{let delta=(f64::from(a[c])-linear(b[c])).abs();abs[c]+=delta;sq[c]+=delta*delta;max[c]=max[c].max(delta);}}
        let n=original.pixels.len() as f64;json!({"mae":abs.map(|v|v/n),"rmse":sq.map(|v|(v/n).sqrt()),"maxAbs":max})
    }
    fn code_metrics(q:&Bc7MipQuality)->Value{json!({"mae":q.mean_abs,"rmse":q.rmse,"maxAbs":q.max_abs})}
    fn push_u32(dst:&mut Vec<u8>,v:u32){dst.extend_from_slice(&v.to_le_bytes());}
    #[test]
    #[ignore = "requires pinned DirectXTex DLL and fresh RW_BC7_CORPUS_DIR; invoked by -Qualification"]
    fn tx3b2b_directxtex_recipe_corpus(){
        let path=std::path::PathBuf::from(std::env::var_os("RW_BC7_TEST_DLL").unwrap());assert!(path.is_absolute());
        let dll=std::fs::read(&path).unwrap();let key:[u8;32]=Sha256::digest(&dll).into();
        let wide:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();let module=Module(unsafe{LoadLibraryExW(wide.as_ptr(),std::ptr::null_mut(),0x00000100|0x00001000)});assert!(!module.0.is_null());
        let a=unsafe{GetProcAddress(module.0,b"rw_bc7_codec_abi_v1\0".as_ptr())};let b=unsafe{GetProcAddress(module.0,b"rw_bc7_encode_decode_v1\0".as_ptr())};assert!(!a.is_null()&&!b.is_null());
        let encode=unsafe{std::mem::transmute::<*mut c_void,Bc7MipFn>(b)};
        let codec=unsafe{ExternalBc7Codec::new(&module,std::mem::transmute::<*mut c_void,Bc7AbiFn>(a),encode,key)}.unwrap();
        let dir=std::path::PathBuf::from(std::env::var_os("RW_BC7_CORPUS_DIR").unwrap());assert!(dir.is_absolute()&&dir.is_dir()&&dir.read_dir().unwrap().next().is_none());
        let mut wire=b"RWBC7Q01".to_vec();push_u32(&mut wire,24);let mut rows=Vec::new();let mut count=0u32;
        for size in [64u32,128]{for meta in catalog(){
            let start=Instant::now();let c=prepare_case(&meta,size);let preparation_ms=start.elapsed().as_secs_f64()*1000.0;
            let common=json!({"recipe":c.id,"output":c.output,"width":size,"height":size,"seed":0,"tileSizeMm":c.tile,"generationSha256":c.generation,"pngSha256":c.png_sha,"semanticIdentity":c.prepared.identity,"preparationMs":preparation_ms});
            if c.output=="mask"{
                let out=compile_bc45(&c.raw,TextureFormat::Bc4Unorm,BlockBudget{max_tight:1<<24,max_copy:1<<25,max_channel_blocks:1<<20},||false).unwrap();
                rows.push(json!({"source":common,"format":"BC4_UNORM","encoder":out.encoder,"payloadBytes":out.image.payload.len(),"payloadSha256":digest(&out.image.payload),"mips":out.quality.iter().map(|q|json!({"level":q.level,"mae":q.mean_abs[0],"rmse":q.rmse[0],"maxAbs":q.max_abs[0]})).collect::<Vec<_>>()}));
                println!("[MEASURED] {} mask {} BC4 control",c.id,size);continue;
            }
            let t=Instant::now();let reference=compile_bc7_reference(&c.raw,TextureFormat::Bc7Srgb,budget().output,||false).unwrap();let reference_ms=t.elapsed().as_secs_f64()*1000.0;
            let t=Instant::now();let external=compile_bc7_external(&c.raw,TextureFormat::Bc7Srgb,&codec,budget(),||false).unwrap();let external_ms=t.elapsed().as_secs_f64()*1000.0;
            assert_eq!(reference.image.header,external.image.header);assert_eq!(reference.image.mips,external.image.mips);
            let mut expected=Vec::new();let mut mips=Vec::new();let mut modes=[0u64;8];
            for block in external.image.payload.chunks_exact(16){assert_ne!(block[0],0);modes[block[0].trailing_zeros() as usize]+=1;}
            for (i,(raw,compressed)) in c.raw.mips.iter().zip(&external.image.mips).enumerate(){
                let input=span(&c.raw,raw);let mut repeated=vec![0;compressed.byte_count as usize];let mut decoded=vec![0;input.len()];
                assert_eq!(unsafe{encode(raw.width,raw.height,1,input.as_ptr(),input.len(),repeated.as_mut_ptr(),repeated.len(),decoded.as_mut_ptr(),decoded.len())},0);
                assert_eq!(repeated.as_slice(),span(&external.image,compressed),"same-build repeated encoding");
                let opaque_alpha_mismatches=decoded.chunks_exact(4).filter(|p|p[3]!=255).count();
                let rd=ref_decoded(&reference.image,compressed);assert!(rd.chunks_exact(4).all(|p|p[3]==255));
                let n=(raw.width as usize)*(raw.height as usize);let mut sq=[0.0f64;4];
                for (p,(&x,&y)) in input.iter().zip(&decoded).enumerate(){let d=f64::from(x.abs_diff(y))/255.0;sq[p%4]+=d*d;}
                for ch in 0..4{assert!(((sq[ch]/n as f64).sqrt()-external.quality[i].rmse[ch]).abs()<1e-12);}
                mips.push(json!({"level":i,"width":raw.width,"height":raw.height,"referenceCode":code_metrics(&reference.quality[i]),"externalCode":code_metrics(&external.quality[i]),"referenceLinear":linear_metrics(&c.prepared.levels[i],&rd),"externalLinear":linear_metrics(&c.prepared.levels[i],&decoded),"opaqueAlphaMismatches":opaque_alpha_mismatches}));
                expected.extend_from_slice(&decoded);
            }
            for v in [count,size,size,external.image.payload.len() as u32,expected.len() as u32]{push_u32(&mut wire,v);}
            wire.extend_from_slice(&external.image.payload);wire.extend_from_slice(&expected);
            rows.push(json!({"source":common,"caseIndex":count,"format":"BC7_UNORM_SRGB","referenceEncoder":reference.encoder,"externalEncoder":external.encoder,"payloadBytes":external.image.payload.len(),"referenceSha256":digest(&reference.image.payload),"externalSha256":digest(&external.image.payload),"decodedRgbaSha256":digest(&expected),"referenceMs":reference_ms,"externalMs":external_ms,"modes":modes,"mips":mips}));
            println!("[MEASURED] case={count} {} {} BC7 reference_ms={reference_ms:.3} external_ms={external_ms:.3} modes={modes:?}",c.id,size);count+=1;
        }}
        assert_eq!(count,24);assert_eq!(rows.len(),26);assert!(wire.len()<16*1024*1024);
        let report=json!({"contract":"rw.texture.codecQualification/0.1","build":"RC235","status":"MEASURED_NOT_QUALITY_QUALIFIED","gpuStatus":"NOT_RUN_IN_CPU_TEST","source":"bundled defaults, production PNG, seed 0","encoderBuildSha256":digest(&dll),"wireSha256":digest(&wire),"bc7Cases":24,"bc4Controls":2,"cases":rows});
        std::fs::write(dir.join("bc7_corpus.bin"),wire).unwrap();std::fs::write(dir.join("corpus_report.json"),serde_json::to_vec_pretty(&report).unwrap()).unwrap();
        println!("[PASS] TX.3B.2b CPU corpus measurement: 24 BC7 chains, 2 BC4 controls; quality thresholds NOT QUALIFIED");
    }
}
