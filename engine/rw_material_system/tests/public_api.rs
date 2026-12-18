use rw_material_system::{catalog, migrate_legacy, evaluate_legacy, legacy_fingerprint, validate_material, metric_uv, validate_binding};
use rw_material_system::contracts::{Mapping, Binding, Material};
use serde_json::json;
#[test]
fn catalog_migrates_without_physical_reinterpretation() {
    let list = catalog().unwrap(); assert_eq!(list.len(), 44);
    for m in list {
        let candidate = migrate_legacy(&m).unwrap();
        let roundtrip: Material = serde_json::from_str(&serde_json::to_string(&candidate).unwrap()).unwrap();
        assert_eq!(candidate, roundtrip);
        assert_eq!(evaluate_legacy(&roundtrip).unwrap().emission_strength, m.emission_strength);
        assert_eq!(legacy_fingerprint(&candidate).unwrap(), legacy_fingerprint(&roundtrip).unwrap());
        assert!(validate_material(&candidate).is_empty());
    }
}
#[test]
fn exact_legacy_and_fail_closed() {
    let mut m = catalog().unwrap().remove(0); m.color = "#ff8000".into(); m.emission_strength = 4.5;
    let mut doc = migrate_legacy(&m).unwrap();
    let rgb = evaluate_legacy(&doc).unwrap().base_color_linear;
    assert!((rgb[1]-0.21586050011389926).abs()<1e-12);
    doc.inputs.insert("unknown".into(), json!({"kind":"future","value":12}));
    assert!(evaluate_legacy(&doc).is_err());
    doc.model = "openpbr_surface".into();
    assert_eq!(validate_material(&doc).len(), 2);
}
#[test]
fn mapping_and_binding_contract() {
    let m: Mapping = serde_json::from_value(json!({"contract":"rw.mapping/1.0","mode":"uv","space":"uv","uvSet":0,"uvDomain":"metric-m","repeatSizeM":[0.1,0.2]})).unwrap();
    assert_eq!(metric_uv(&m,[1.0,1.0]).unwrap(), [10.0,5.0]);
    let mut b: Binding = serde_json::from_value(json!({"contract":"rw.material.binding/1.0","target":{"kind":"meshPart","meshNodeId":"n","partId":"p"},"surfaceId":"s"})).unwrap();
    assert!(validate_binding(&b).is_ok()); b.material_ref=Some(json!({"id":"m"})); assert!(validate_binding(&b).is_err());
}

#[test]
fn metadata_not_a_decoder() {
    let mut t: rw_material_system::contracts::Texture = serde_json::from_value(json!({"contract":"rw.texture/1.0","kind":"image2d","imageEntry":"maps/base.png","encoding":"png","width":1024,"height":1024,"channels":3,"bitDepth":8,"colorEncoding":"srgb","alphaSemantics":"none","orientation":"top-left"})).unwrap();
    assert!(rw_material_system::validate_texture_metadata(&t).is_ok());
    t.image_entry="../secret.png".into(); assert!(rw_material_system::validate_texture_metadata(&t).is_err());
}

#[test]
fn pinned_texture_dependency_leases_are_transactional_and_deduplicated() {
    use rw_material_system::contracts::{Diagnostic, PinnedTextureRef, Texture};
    use rw_material_system::resources::{resolve_texture_dependencies, TexturePayload, TextureResourceProvider};
    use std::{cell::Cell, sync::Arc};
    use sha2::{Digest, Sha256};
    struct Mock { calls: Cell<usize>, mode: u8, bytes: Arc<[u8]> }
    impl TextureResourceProvider for Mock {
        fn resolve_texture(&self, r: &PinnedTextureRef, budget: usize) -> Result<TexturePayload, Diagnostic> {
            self.calls.set(self.calls.get()+1);
            if self.mode==3 || self.bytes.len()>budget { return Err(Diagnostic{code:"MOCK_MISSING_OR_BUDGET".into(),path:"texture".into(),message:"not available".into()}); }
            let metadata: Texture=serde_json::from_value(json!({"contract":"rw.texture/1.0","kind":"image2d","imageEntry":"maps/rough.png","encoding":"png","width":1,"height":1,"channels":3,"bitDepth":8,"colorEncoding":"data","alphaSemantics":"none","orientation":"top-left"})).unwrap();
            let mut reference=r.clone(); if self.mode==1 { reference.accepted_revision+=1; }
            let image_sha256=if self.mode==2 { "00".repeat(32) } else {format!("{:x}",Sha256::digest(&self.bytes[..]))};
            Ok(TexturePayload{reference,descriptor_content_hash:"producer-hash-v1".into(),image_sha256,metadata,bytes:self.bytes.clone()})
        }
    }
    // Header-only byte fixture: signature/hash gate, deliberately not decoder acceptance.
    let bytes: Arc<[u8]>=Arc::from(&b"\x89PNG\r\n\x1a\nfixture"[..]);
    let provider=Mock{calls:Cell::new(0),mode:0,bytes:bytes.clone()};
    let mut m=migrate_legacy(&catalog().unwrap()[0]).unwrap();
    m.model="openpbr_surface".into();
    let reference=json!({"scope":"LIBRARY","libraryUid":"lib_mats","resourceUid":"res_rough","acceptedRevision":4});
    m.textures.insert("rough".into(),reference.clone()); m.textures.insert("metal".into(),reference.clone());
    let resolved=resolve_texture_dependencies(&m,&provider,bytes.len()).unwrap();
    assert_eq!(provider.calls.get(),1);assert_eq!(resolved.entries().len(),2);assert_eq!(resolved.encoded_bytes(),bytes.len());
    assert_eq!(resolved.get("rough").unwrap().bytes(),&bytes[..]);
    let again=resolve_texture_dependencies(&m,&provider,bytes.len()).unwrap();assert_eq!(resolved.fingerprint(),again.fingerprint());
    drop(provider);assert_eq!(resolved.get("metal").unwrap().reference().accepted_revision,4);
    for mode in [1,2,3] { let bad=Mock{calls:Cell::new(0),mode,bytes:bytes.clone()};assert!(resolve_texture_dependencies(&m,&bad,bytes.len()).is_err()); }
    let provider=Mock{calls:Cell::new(0),mode:0,bytes:bytes.clone()};
    assert!(resolve_texture_dependencies(&m,&provider,bytes.len()-1).is_err());
    m.textures.insert("rough".into(),json!({"scope":"SELF","resourceUid":"res_rough"}));assert!(resolve_texture_dependencies(&m,&provider,100).is_err());
    m.textures.insert("rough".into(),json!({"scope":"SELF","libraryUid":"lib_mats","resourceUid":"res_rough","acceptedRevision":4}));assert!(resolve_texture_dependencies(&m,&provider,100).is_err());
}

#[test]
fn png_decoder_linear_color_and_reference_sampling() {
    use rw_material_system::contracts::Texture;
    use rw_material_system::texture::{decode_png, AddressMode};
    fn encode(width:u32,height:u32,ct:png::ColorType,depth:png::BitDepth,bytes:&[u8])->Vec<u8>{
        let mut out=Vec::new();
        { let mut e=png::Encoder::new(&mut out,width,height);e.set_color(ct);e.set_depth(depth);
          let mut w=e.write_header().unwrap();w.write_image_data(bytes).unwrap();w.finish().unwrap(); }
        out
    }
    let data=encode(2,2,png::ColorType::Rgba,png::BitDepth::Eight,&[128,0,0,128, 0,255,0,255, 0,0,255,0, 255,255,255,255]);
    let mut t:Texture=serde_json::from_value(json!({"contract":"rw.texture/1.0","kind":"image2d","imageEntry":"maps/base.png","encoding":"png","width":2,"height":2,"channels":4,"bitDepth":8,"colorEncoding":"srgb","alphaSemantics":"straight","orientation":"top-left"})).unwrap();
    let budget=2*1024*1024;
    let im=decode_png(&data,&t,budget).unwrap();assert_eq!((im.width(),im.height()),(2,2));
    let near=|a:f32,b:f32|assert!((a-b).abs()<0.00001,"{a} != {b}");
    near(im.pixels()[0][0],0.2158605);near(im.pixels()[0][3],128.0/255.0);
    assert_eq!(im.pixels()[1],[0.0,1.0,0.0,1.0]);assert_eq!(im.pixels()[2],[0.0,0.0,1.0,0.0]);
    let clamp=AddressMode::Clamp;let repeat=AddressMode::Repeat;let mirror=AddressMode::Mirror;
    let sample=|uv,u,v|im.sample_bilinear(uv,u,v).unwrap();
    assert_eq!(sample([0.25,0.25],clamp,clamp),im.pixels()[0]);
    assert_eq!(sample([1.25,0.25],repeat,clamp),im.pixels()[0]);
    assert_eq!(sample([-0.25,0.25],repeat,clamp),im.pixels()[1]);
    assert_eq!(sample([1.25,0.25],mirror,clamp),im.pixels()[1]);
    assert_eq!(sample([-0.25,0.25],mirror,clamp),im.pixels()[0]);
    assert_eq!(sample([4.0,-3.0],clamp,clamp),im.pixels()[1]);
    near(sample([0.0,0.25],repeat,clamp)[1],0.5);
    near(sample([0.5,0.5],clamp,clamp)[0],(1.0+0.2158605)/4.0);
    assert!(im.sample_bilinear([f64::NAN,0.0],clamp,clamp).is_err());
    let mips=im.into_mip_chain(80).unwrap();assert_eq!(mips.levels().len(),2);
    near(mips.levels()[1].pixels()[0][0],(1.0+0.2158605)/4.0);
    near(mips.sample_trilinear([0.25,0.25],0.5,clamp,clamp).unwrap()[0],(0.2158605+(1.0+0.2158605)/4.0)*0.5);
    assert!(mips.sample_trilinear([0.0,0.0],f64::INFINITY,clamp,clamp).is_err());
    assert!(decode_png(&data,&t,budget).unwrap().into_mip_chain(79).is_err());
    let odd=encode(3,1,png::ColorType::Rgb,png::BitDepth::Eight,&[255,0,0,0,255,0,0,0,255]);
    let mut odd_meta=t.clone();odd_meta.width=3;odd_meta.height=1;odd_meta.channels=3;odd_meta.alpha_semantics="none".into();
    let odd_mips=decode_png(&odd,&odd_meta,budget).unwrap().into_mip_chain(64).unwrap();
    for c in 0..3{near(odd_mips.levels()[1].pixels()[0][c],1.0/3.0);}
    t.color_encoding="data".into();near(decode_png(&data,&t,budget).unwrap().pixels()[0][0],128.0/255.0);
    assert!(decode_png(&data,&t,16).is_err());assert!(decode_png(&data[..data.len()/2],&t,budget).is_err());
    let mut corrupt=data.clone();let index=corrupt.windows(4).position(|p|p==b"IDAT").unwrap();corrupt[index+4]^=0xff;assert!(decode_png(&corrupt,&t,budget).is_err());
    t.width=3;assert!(decode_png(&data,&t,budget).is_err());t.width=2;
    t.alpha_semantics="none".into();assert!(decode_png(&data,&t,budget).is_err());
    t.encoding="jpeg".into();assert!(decode_png(&data,&t,budget).is_err());
    let gray=encode(1,1,png::ColorType::Grayscale,png::BitDepth::Sixteen,&[0x12,0x34]);
    t.encoding="png".into();t.width=1;t.height=1;t.channels=1;t.bit_depth=16;
    let one=decode_png(&gray,&t,budget).unwrap();near(one.pixels()[0][0],4660.0/65535.0);assert_eq!(one.pixels()[0][3],1.0);
    assert_eq!(one.sample_bilinear([100.0,-100.0],repeat,mirror).unwrap(),one.pixels()[0]);
}

#[test]
fn png_decode_pinned_lease_does_not_reopen_provider() {
    use rw_material_system::contracts::{Diagnostic, PinnedTextureRef, Texture};
    use rw_material_system::resources::{TextureResourceProvider, TexturePayload, resolve_texture_dependencies};
    use rw_material_system::texture::decode_texture;
    use sha2::{Digest,Sha256};
    use std::sync::Arc;
    struct Provider {bytes:Arc<[u8]>}
    impl TextureResourceProvider for Provider {
        fn resolve_texture(&self,r:&PinnedTextureRef,budget:usize)->Result<TexturePayload,Diagnostic>{
            assert!(budget>=self.bytes.len());
            let metadata:Texture=serde_json::from_value(json!({"contract":"rw.texture/1.0","kind":"image2d","imageEntry":"maps/one.png","encoding":"png","width":1,"height":1,"channels":3,"bitDepth":8,"colorEncoding":"data","alphaSemantics":"none","orientation":"top-left"})).unwrap();
            Ok(TexturePayload{reference:r.clone(),descriptor_content_hash:"fixture-revision-1".into(),image_sha256:format!("{:x}",Sha256::digest(&self.bytes[..])),metadata,bytes:self.bytes.clone()})
        }
    }
    let mut bytes=Vec::new();{let mut e=png::Encoder::new(&mut bytes,1,1);e.set_color(png::ColorType::Rgb);e.set_depth(png::BitDepth::Eight);let mut w=e.write_header().unwrap();w.write_image_data(&[255,0,255]).unwrap();w.finish().unwrap();}
    let p=Provider{bytes:Arc::from(bytes)};
    let mut m=migrate_legacy(&catalog().unwrap()[0]).unwrap();m.textures.insert("base".into(),json!({"scope":"SELF","resourceUid":"res_base","acceptedRevision":1}));
    let set=resolve_texture_dependencies(&m,&p,1024*1024).unwrap();drop(p);
    let im=decode_texture(set.get("base").unwrap(),1024*1024).unwrap();assert_eq!(im.pixels(),&[[1.0,0.0,1.0,1.0]]);
}

#[test]
fn prepare_typed_normal_and_color_from_actual_png(){
    use rw_material_system::contracts::{Diagnostic,PinnedTextureRef,Texture};
    use rw_material_system::prepare::{inspect_png,prepare_inputs,sample_prepared_input};
    use rw_material_system::resources::{TextureResourceProvider,TexturePayload};
    use std::sync::Arc;
    use sha2::{Digest,Sha256};
    struct Provider{bytes:Arc<[u8]>,meta:Texture}
    impl TextureResourceProvider for Provider{
        fn resolve_texture(&self,r:&PinnedTextureRef,budget:usize)->Result<TexturePayload,Diagnostic>{
            if self.bytes.len()>budget{return Err(Diagnostic{code:"BUDGET".into(),path:"image".into(),message:"fixture".into()});}
            Ok(TexturePayload{reference:r.clone(),descriptor_content_hash:"fixture-v1".into(),image_sha256:format!("{:x}",Sha256::digest(&self.bytes[..])),metadata:self.meta.clone(),bytes:self.bytes.clone()})
        }
    }
    let mut bytes=Vec::new();{let mut e=png::Encoder::new(&mut bytes,1,1);e.set_color(png::ColorType::Rgb);e.set_depth(png::BitDepth::Eight);let mut w=e.write_header().unwrap();w.write_image_data(&[128,128,255]).unwrap();w.finish().unwrap();}
    let budget=1024*1024;
    let meta=inspect_png(&bytes,"maps/normal.png","data",budget).unwrap();
    let p=Provider{bytes:Arc::from(bytes),meta};
    let mut m:Material=serde_json::from_value(json!({"contract":"rw.material/1.0","materialId":"mat_normal","name":"Normal","model":"openpbr_surface","modelVersion":"1.1.2","profile":"rw.openpbr.surface/1","workingColorSpace":"linear-srgb","inputs":{"geometry_normal":{"kind":"texture","textureKey":"normal","channels":"rgb","mappingSlot":"surface"}},"textures":{"normal":{"scope":"SELF","resourceUid":"res_normal","acceptedRevision":1}},"mappings":{"surface":{"contract":"rw.mapping/1.0","mode":"uv","space":"uv","uvSet":0,"uvDomain":"metric-m","repeatSizeM":[0.1,0.2]}}})).unwrap();
    let prepared=prepare_inputs(&m,&p,budget,budget).unwrap();let n=sample_prepared_input(&prepared,"geometry_normal",0,[0.0,0.0],0.0).unwrap();assert!(n[2]>0.9999);assert!((n.iter().map(|x|x*x).sum::<f32>()-1.0).abs()<1e-6);
    // Uncalibrated color data cannot silently become a color input.
    let input=m.inputs.remove("geometry_normal").unwrap();m.inputs.insert("base_color".into(),input.clone());assert!(prepare_inputs(&m,&p,budget,budget).is_err());
    let mut color=p.meta.clone();color.color_encoding="srgb".into();let p=Provider{bytes:p.bytes,meta:color};
    let prepared=prepare_inputs(&m,&p,budget,budget).unwrap();let c=sample_prepared_input(&prepared,"base_color",0,[0.0,0.0],0.0).unwrap();assert!((c[0]-0.2158605).abs()<1e-6);assert_eq!(c[2],1.0);
    m.inputs.remove("base_color");m.inputs.insert("geometry_normal".into(),input);assert!(prepare_inputs(&m,&p,budget,budget).is_err());
}

#[test]
fn project_texture_import_and_persisted_drafts_roundtrip(){
    use base64::{Engine as _,engine::general_purpose::STANDARD};
    use rw_material_system::project_textures::{import_png,validate_project_drafts,ProjectTextureDrafts,ProjectTextureBinding};
    use rw_material_system::prepare::sample_prepared_input;
    use std::collections::BTreeSet;
    let mut png=Vec::new();{let mut e=png::Encoder::new(&mut png,2,1);e.set_color(png::ColorType::Rgb);e.set_depth(png::BitDepth::Eight);let mut w=e.write_header().unwrap();w.write_image_data(&[128,64,0,255,128,255]).unwrap();w.finish().unwrap();}
    let encoded=STANDARD.encode(&png);
    let (base,p)=import_png(&encoded,"base_color","rgb",100.0).unwrap();
    let c=sample_prepared_input(&p,"base_color",0,[0.025,0.05],0.0).unwrap();assert!((c[0]-0.2158605).abs()<1e-6);assert_eq!(c[2],0.0);
    let (data,p)=import_png(&encoded,"specular_roughness","g",100.0).unwrap();
    assert_eq!(base.image_sha256,data.image_sha256);assert_ne!(base.id,data.id);
    assert!((sample_prepared_input(&p,"specular_roughness",0,[0.025,0.05],0.0).unwrap()[0]-64.0/255.0).abs()<1e-6);
    let bind=|input:&str,asset_id:String,channels:&str|ProjectTextureBinding{material_id:"user:fixture".into(),input:input.into(),asset_id,channels:channels.into(),repeat_mm:100.0,repeat_v_mm:None,mapping_set:None,value_transform:None,normal_strength:None,uv_transform:None,address_mode:None};
    let drafts=ProjectTextureDrafts{assets:vec![base.clone(),data.clone()],bindings:vec![bind("base_color",base.id.clone(),"rgb"),bind("specular_roughness",data.id.clone(),"g"),bind("base_metalness",data.id.clone(),"b")],scene_sets:vec![]};
    let ids=BTreeSet::from(["user:fixture".to_owned()]);
    let round:ProjectTextureDrafts=serde_json::from_str(&serde_json::to_string(&drafts).unwrap()).unwrap();assert_eq!(round,drafts);validate_project_drafts(&round,&ids).unwrap();
    // V8 membership validates every linked repeat before preparing the typed inputs.
    let mut linked=round.clone();linked.bindings[0].mapping_set=Some("shared".into());linked.bindings[1].mapping_set=Some("shared".into());
    let validate=|d:&ProjectTextureDrafts|rw_material_system::project_textures::validate_project_texture_assets(d,&ids,false);
    validate(&linked).unwrap();assert!(validate_project_drafts(&linked,&ids).is_err());
    let json=serde_json::to_value(&linked).unwrap();assert_eq!(json["bindings"][0]["mappingSet"],"shared");assert!(json["bindings"][2].get("mappingSet").is_none());
    let linked_round:ProjectTextureDrafts=serde_json::from_value(json.clone()).unwrap();assert_eq!(linked_round,linked);
    let mut malformed=json;malformed["bindings"][0]["mappingSet"]=serde_json::Value::Null;assert!(serde_json::from_value::<ProjectTextureDrafts>(malformed).is_err());
    let mut mismatch=linked.clone();mismatch.bindings[1].repeat_mm=200.0;assert!(validate(&mismatch).is_err());
    let mut unknown=linked.clone();unknown.bindings[1].mapping_set=Some("other".into());assert!(validate(&unknown).is_err());
    let mut bad=round.clone();bad.assets[0].image_sha256="0".repeat(64);assert!(validate_project_drafts(&bad,&ids).is_err());
    let mut bad=round.clone();bad.bindings.push(bad.bindings[0].clone());assert!(validate_project_drafts(&bad,&ids).is_err());
    let mut bad=round.clone();bad.bindings[0].asset_id="missing".into();assert!(validate_project_drafts(&bad,&ids).is_err());
    assert!(validate_project_drafts(&round,&BTreeSet::new()).is_err());
    let unused=ProjectTextureDrafts{assets:round.assets.clone(),bindings:vec![],scene_sets:vec![]};
    assert!(validate_project_drafts(&unused,&ids).is_err());
    rw_material_system::project_textures::validate_project_texture_assets(&unused,&BTreeSet::new(),false).unwrap();
    let mut corrupted=unused.clone();corrupted.assets[0].image_sha256="0".repeat(64);
    assert!(rw_material_system::project_textures::validate_project_texture_assets(&corrupted,&ids,false).is_err());
    assert!(import_png(&encoded,"base_metalness","a",100.0).is_err());assert!(import_png(&encoded,"base_color","rgb",0.0).is_err());
    assert!(import_png(&STANDARD.encode(&png[..20]),"base_color","rgb",100.0).is_err());
    use rw_material_system::project_textures::{TextureValueTransform,import_png_with_transform,preview_map_with_transform};
    let transform=TextureValueTransform{factor:0.5,bias:0.25,invert:true};
    let (same,transformed)=import_png_with_transform(&encoded,"specular_roughness","g",100.0,Some(transform)).unwrap();assert_eq!(same,data);
    for lod in [0.0,0.5,1.0]{let original=sample_prepared_input(&p,"specular_roughness",0,[0.025,0.05],lod).unwrap()[0];let mapped=sample_prepared_input(&transformed,"specular_roughness",0,[0.025,0.05],lod).unwrap()[0];assert!((mapped-(0.75-0.5*original)).abs()<1e-6);}
    let mut adjusted=round.clone();adjusted.bindings[1].value_transform=Some(transform);validate(&adjusted).unwrap();assert!(validate_project_drafts(&adjusted,&ids).is_err());
    let adjusted_json=serde_json::to_value(&adjusted).unwrap();assert_eq!(adjusted_json["bindings"][1]["valueTransform"]["invert"],true);assert_eq!(serde_json::from_value::<ProjectTextureDrafts>(adjusted_json).unwrap(),adjusted);
    let mut malformed=serde_json::to_value(&adjusted).unwrap();malformed["bindings"][1]["valueTransform"]=serde_json::Value::Null;assert!(serde_json::from_value::<ProjectTextureDrafts>(malformed).is_err());
    let bad_transform=TextureValueTransform{factor:1.0,bias:0.5,invert:false};assert!(import_png_with_transform(&encoded,"base_color","rgb",100.0,Some(bad_transform)).is_err());assert!(import_png_with_transform(&encoded,"geometry_normal","rgb",100.0,Some(transform)).is_err());
    let preview=preview_map_with_transform(&encoded,"specular_roughness","g",100.0,Some(transform)).unwrap();assert_eq!(STANDARD.decode(preview.rgba_base64).unwrap().len(),96*96*4);
    let pv=rw_material_system::project_textures::preview_map(&encoded,"specular_roughness","g",100.0).unwrap();
    let raw=STANDARD.decode(pv.rgba_base64).unwrap();assert_eq!(raw.len(),96*96*4);assert!(raw.chunks_exact(4).all(|p|p[0]==p[1]&&p[1]==p[2]&&p[3]==255));
    assert!(raw.chunks_exact(4).any(|p|p[0]>100));
    use rw_material_system::project_textures::{validate_normal_strength,preview_map_with_options};
    let mut normal=round.clone();normal.bindings[1].input="geometry_normal".into();normal.bindings[1].channels="rgb".into();normal.bindings[1].normal_strength=Some(0.0);
    validate(&normal).unwrap();assert!(validate_project_drafts(&normal,&ids).is_err());
    let json=serde_json::to_value(&normal).unwrap();assert_eq!(json["bindings"][1]["normalStrength"],0.0);assert_eq!(serde_json::from_value::<ProjectTextureDrafts>(json.clone()).unwrap(),normal);
    let mut malformed=json;malformed["bindings"][1]["normalStrength"]=serde_json::Value::Null;assert!(serde_json::from_value::<ProjectTextureDrafts>(malformed).is_err());
    for bad in [-0.1,1.0,1.1,f64::NAN]{assert!(validate_normal_strength("geometry_normal",Some(bad)).is_err());}
    assert!(validate_normal_strength("base_color",Some(0.5)).is_err());
    let pv=preview_map_with_options(&encoded,"geometry_normal","rgb",100.0,None,Some(0.0)).unwrap();
    let raw=STANDARD.decode(pv.rgba_base64).unwrap();assert!(raw.chunks_exact(4).all(|p|p==[128,128,255,255]));

}

#[test]
fn s161_authored_uv_mapping_matches_post_rotation_cycles(){
 use rw_material_system::project_textures::{TextureUvTransform,import_png_with_mapping,ProjectTextureDrafts,ProjectTextureBinding,validate_project_texture_assets,validate_project_drafts};
 use rw_material_system::contracts::prepared::PreparedValue;
 use std::collections::BTreeSet;
 let png="iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGNocGD43/AfAAlDAz983xaNAAAAAElFTkSuQmCC";
 let t=TextureUvTransform{rotation_deg:37.5,offset_u:0.25,offset_v:-0.5};
 let (asset,p)=import_png_with_mapping(png,"specular_roughness","g",100.0,None,Some(t)).unwrap();
 let PreparedValue::Map(m)=&p.inputs[0].value else{panic!("map")};
 assert!((m.translation[0]-t.offset_u).abs()<1e-12);assert!((m.translation[1]-t.offset_v).abs()<1e-12);
 let (s,c)=t.rotation_deg.to_radians().sin_cos();assert!((m.matrix[0][0]-c*10.0).abs()<1e-12);assert!((m.matrix[1][0]-s*10.0).abs()<1e-12);
 let b=ProjectTextureBinding{material_id:"user:uv".into(),input:"specular_roughness".into(),asset_id:asset.id.clone(),channels:"g".into(),repeat_mm:100.0,repeat_v_mm:None,mapping_set:Some("shared".into()),value_transform:None,normal_strength:None,uv_transform:Some(t),address_mode:None};
 let mut other=b.clone();other.input="base_metalness".into();let mut d=ProjectTextureDrafts{assets:vec![asset],bindings:vec![b,other],scene_sets:vec![]};let ids=BTreeSet::from(["user:uv".into()]);
 assert!(validate_project_texture_assets(&d,&ids,true).is_ok());assert!(validate_project_drafts(&d,&ids).is_err());
 d.bindings[1].uv_transform=None;assert!(validate_project_texture_assets(&d,&ids,true).is_err());
 assert!(TextureUvTransform::default().validate().is_err());assert!(TextureUvTransform{rotation_deg:181.0,..t}.validate().is_err());
}

#[test]
fn s163_address_mode_prepared_sampler_and_persistence(){
 use rw_material_system::project_textures::{TextureAddressMode,import_png_with_address,ProjectTextureDrafts,ProjectTextureBinding,validate_project_texture_assets,validate_project_drafts};
 use rw_material_system::contracts::prepared::{PreparedValue,AddressMode};
 use rw_material_system::prepare::sample_prepared_input;
 use std::collections::BTreeSet;
 let png="iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGNocGD43/AfAAlDAz983xaNAAAAAElFTkSuQmCC";
 let (asset,repeat)=import_png_with_address(png,"specular_roughness","g",100.0,None,None,None).unwrap();
 let (same,clamp)=import_png_with_address(png,"specular_roughness","g",100.0,None,None,Some(TextureAddressMode::Clamp)).unwrap();
 let (_,mirror)=import_png_with_address(png,"specular_roughness","g",100.0,None,None,Some(TextureAddressMode::Mirror)).unwrap();
 assert_eq!(same,asset);
 for (p,mode) in [(&repeat,AddressMode::Repeat),(&clamp,AddressMode::Clamp),(&mirror,AddressMode::Mirror)]{let PreparedValue::Map(m)=&p.inputs[0].value else{panic!("map")};assert_eq!(m.wrap,[mode;2]);}
 let sample=|p:&rw_material_system::contracts::prepared::PreparedInputs,u:f64|sample_prepared_input(p,"specular_roughness",0,[u*0.1,0.05],0.0).unwrap()[0];
 assert!((sample(&repeat,1.25)-sample(&repeat,0.25)).abs()<1e-6);
 assert!((sample(&clamp,1.25)-sample(&clamp,0.75)).abs()<1e-6);
 assert!((sample(&mirror,1.25)-sample(&mirror,0.75)).abs()<1e-6);
 assert!((sample(&mirror,-0.25)-sample(&mirror,0.25)).abs()<1e-6);
 let b=ProjectTextureBinding{material_id:"user:wrap".into(),input:"specular_roughness".into(),asset_id:asset.id.clone(),channels:"g".into(),repeat_mm:100.0,repeat_v_mm:None,mapping_set:Some("shared".into()),value_transform:None,normal_strength:None,uv_transform:None,address_mode:Some(TextureAddressMode::Mirror)};
 let mut other=b.clone();other.input="base_metalness".into();let mut d=ProjectTextureDrafts{assets:vec![asset],bindings:vec![b,other],scene_sets:vec![]};let ids=BTreeSet::from(["user:wrap".into()]);
 assert!(validate_project_texture_assets(&d,&ids,true).is_ok());assert!(validate_project_drafts(&d,&ids).is_err());
 let json=serde_json::to_value(&d).unwrap();assert_eq!(json["bindings"][0]["addressMode"],"mirror");assert_eq!(serde_json::from_value::<ProjectTextureDrafts>(json.clone()).unwrap(),d);
 for bad in [serde_json::Value::Null,json!("repeat"),json!("border"),json!(2)]{let mut j=json.clone();j["bindings"][0]["addressMode"]=bad;assert!(serde_json::from_value::<ProjectTextureDrafts>(j).is_err());}
 d.bindings[1].address_mode=Some(TextureAddressMode::Clamp);assert!(validate_project_texture_assets(&d,&ids,true).is_err());
}

#[test]
fn s173_emission_color_is_optional_and_independent() {
    let mut m = catalog().unwrap().remove(0);
    assert_eq!(evaluate_legacy(&migrate_legacy(&m).unwrap()).unwrap().emission_color_linear,None);
    m.color="#ff0000".into();m.emission_color=Some("#0080ff".into());m.emission_strength=4.0;
    let e=evaluate_legacy(&migrate_legacy(&m).unwrap()).unwrap();
    assert_eq!(e.base_color_linear,[1.0,0.0,0.0]);
    let c=e.emission_color_linear.unwrap();assert_eq!(c[0],0.0);assert_eq!(c[2],1.0);assert!((c[1]-0.21586050011389926).abs()<1e-12);
    m.emission_color=Some("#000000".into());assert_eq!(evaluate_legacy(&migrate_legacy(&m).unwrap()).unwrap().emission_color_linear,Some([0.0;3]));
    m.emission_color=Some("bad".into());assert!(migrate_legacy(&m).is_err());
}

#[test]
fn mat200_axis_repeat_metric_offset_reference(){
 use rw_material_system::project_textures::TextureUvTransform;
 let t=TextureUvTransform{rotation_deg:37.0,offset_u:0.25,offset_v:-0.4};
 for sizes in [[0.02,0.3],[0.3,0.02],[0.1,0.1],[0.001,10.0]]{
  let offset=t.metric_offset_axes(sizes).unwrap();
  let m:Mapping=serde_json::from_value(json!({"contract":"rw.mapping/1.0","mode":"uv","space":"uv","uvSet":0,"uvDomain":"metric-m","repeatSizeM":sizes,"offsetM":offset,"rotationRad":t.rotation_deg.to_radians()})).unwrap();
  let (s,c)=t.rotation_deg.to_radians().sin_cos();
  for uv in [[0.0,0.0],[0.13,-0.09],[-0.3,0.8]]{
   let expected=[(c*uv[0]-s*uv[1])/sizes[0]+t.offset_u,(s*uv[0]+c*uv[1])/sizes[1]+t.offset_v];
   let actual=metric_uv(&m,uv).unwrap();
   for i in 0..2{assert!((actual[i]-expected[i]).abs()<1e-10);}
  }
 }
 assert_eq!(t.metric_offset_axes([0.1,0.1]).unwrap(),t.metric_offset(0.1));
 assert_eq!(TextureUvTransform::default().metric_offset_axes([0.1,0.2]).unwrap(),[0.0,0.0]);
 for invalid in [[0.0,1.0],[0.1,f64::NAN],[0.1,10.01],[0.0009,0.1]]{assert!(t.metric_offset_axes(invalid).is_err());}
 assert!(TextureUvTransform{rotation_deg:181.0,..t}.metric_offset_axes([0.1,0.2]).is_err());
}

#[test]
fn s203_explicit_repeat_axes_and_persistence(){
 use rw_material_system::project_textures::*;
 use rw_material_system::contracts::prepared::PreparedValue;
 use std::collections::BTreeSet;
 let png="iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGNocGD43/AfAAlDAz983xaNAAAAAElFTkSuQmCC";
 let t=TextureUvTransform{rotation_deg:37.5,offset_u:0.25,offset_v:-0.5};
 let (asset,p)=import_png_with_axes(png,"specular_roughness","g",100.0,Some(250.0),None,Some(t),None).unwrap();
 let PreparedValue::Map(m)=&p.inputs[0].value else{panic!("map")};
 let (s,c)=t.rotation_deg.to_radians().sin_cos();
 assert!((m.matrix[0][0]-c*10.0).abs()<1e-12);assert!((m.matrix[0][1]+s*10.0).abs()<1e-12);
 assert!((m.matrix[1][0]-s*4.0).abs()<1e-12);assert!((m.matrix[1][1]-c*4.0).abs()<1e-12);
 assert!((m.translation[0]-t.offset_u).abs()<1e-12);assert!((m.translation[1]-t.offset_v).abs()<1e-12);
 let b=ProjectTextureBinding{material_id:"user:axes".into(),input:"specular_roughness".into(),asset_id:asset.id.clone(),channels:"g".into(),repeat_mm:100.0,repeat_v_mm:Some(250.0),mapping_set:Some("shared".into()),value_transform:None,normal_strength:None,uv_transform:Some(t),address_mode:None};
 let mut other=b.clone();other.input="base_metalness".into();let mut d=ProjectTextureDrafts{assets:vec![asset],bindings:vec![b,other],scene_sets:vec![]};let users=BTreeSet::from(["user:axes".into()]);
 assert!(validate_project_texture_assets(&d,&users,true).is_ok());assert!(validate_project_drafts(&d,&users).is_err());
 let json=serde_json::to_value(&d).unwrap();assert_eq!(json["bindings"][0]["repeatVMm"],250.0);assert_eq!(serde_json::from_value::<ProjectTextureDrafts>(json.clone()).unwrap(),d);
 let mut bad=json;bad["bindings"][0]["repeatVMm"]=serde_json::Value::Null;assert!(serde_json::from_value::<ProjectTextureDrafts>(bad).is_err());
 d.bindings[1].repeat_v_mm=Some(300.0);assert!(validate_project_texture_assets(&d,&users,true).is_err());
 for v in [0.0,10001.0,100.0,f64::NAN]{assert!(import_png_with_axes(png,"specular_roughness","g",100.0,Some(v),None,None,None).is_err());}
 assert!(preview_map_with_axes(png,"specular_roughness","g",100.0,Some(250.0),None,None,Some(t),None).is_ok());
}

#[test]
fn revision_binding_exact_scope_hash_and_metric_input(){
    use rw_material_system::{revision_binding::RevisionTextureBinding,contracts::{Diagnostic,PinnedTextureRef,Texture},resources::{TexturePayload,TextureResourceProvider},prepare::sample_prepared_input};
    use std::sync::Arc;
    use sha2::{Digest,Sha256};
    struct Provider{reference:PinnedTextureRef,meta:Texture,bytes:Arc<[u8]>,content:String,entry:String}
    impl TextureResourceProvider for Provider{
        fn resolve_texture(&self,_:&PinnedTextureRef,_:usize)->Result<TexturePayload,Diagnostic>{Ok(TexturePayload{reference:self.reference.clone(),metadata:self.meta.clone(),bytes:self.bytes.clone(),descriptor_content_hash:self.content.clone(),image_sha256:self.entry.clone()})}
    }
    let mut bytes=Vec::new();{let mut e=png::Encoder::new(&mut bytes,2,1);e.set_color(png::ColorType::Rgb);e.set_depth(png::BitDepth::Eight);let mut w=e.write_header().unwrap();w.write_image_data(&[128,64,0,255,128,255]).unwrap();w.finish().unwrap();}
    let entry=format!("{:x}",Sha256::digest(&bytes));let content=format!("sha256:{}","a".repeat(64));
    let b:RevisionTextureBinding=serde_json::from_value(json!({"contract":"rw.material.textureReference/0.1","reference":{"scope":"LIBRARY","libraryUid":"lib_fixture","resourceUid":"res_image","acceptedRevision":1},"contentHash":content,"pngSha256":format!("sha256:{entry}"),"input":"base_color","semantic":"baseColor","encoding":"srgb8.rgb","channels":"rgb","width":2,"height":1,"repeatSizeMm":[100.0,50.0]})).unwrap();
    let round:RevisionTextureBinding=serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();assert_eq!(round,b);
    let mut p=Provider{reference:b.reference.clone(),meta:b.descriptor().unwrap(),bytes:Arc::from(bytes),content:content.clone(),entry:entry.clone()};
    let prepared=b.prepare(&p).unwrap();assert_eq!(prepared.images[0].levels.len(),2);assert_eq!(prepared.fingerprint,b.prepare(&p).unwrap().fingerprint);
    let c=sample_prepared_input(&prepared,"base_color",0,[0.025,0.025],0.0).unwrap();assert!((c[0]-0.2158605).abs()<1e-6);assert_eq!(c[2],0.0);
    let wrapped=sample_prepared_input(&prepared,"base_color",0,[0.125,0.075],0.0).unwrap();assert!(c.iter().zip(wrapped).all(|(a,b)|(*a-b).abs()<1e-6));
    p.reference.library_uid=Some("lib_other".into());assert!(b.prepare(&p).is_err());p.reference=b.reference.clone();
    p.reference.accepted_revision=2;assert!(b.prepare(&p).is_err());p.reference=b.reference.clone();
    p.content=format!("sha256:{}","b".repeat(64));assert!(b.prepare(&p).is_err());p.content=content;
    p.entry="0".repeat(64);assert!(b.prepare(&p).is_err());p.entry=entry;
    p.meta.width=1;assert!(b.prepare(&p).is_err());p.meta=b.descriptor().unwrap();
    let mut packed=b.clone();packed.input="specular_roughness".into();packed.semantic="packedData".into();packed.encoding="data8.rgb".into();packed.channels="g".into();p.meta=packed.descriptor().unwrap();
    let result=packed.prepare(&p).unwrap();assert!((sample_prepared_input(&result,"specular_roughness",0,[0.025,0.025],0.0).unwrap()[0]-64.0/255.0).abs()<1e-6);
    packed.channels="a".into();assert!(packed.descriptor().is_err());packed.channels="r".into();packed.encoding="data16.r".into();assert!(packed.descriptor().is_err());
    let mut malformed=serde_json::to_value(&b).unwrap();malformed["dataBase64"]=json!("not allowed");assert!(serde_json::from_value::<RevisionTextureBinding>(malformed).is_err());
}

#[path = "support/semantic_mips_cases.rs"]
mod semantic_mips_cases;

#[test]
fn workspace_4k_png_receipt_has_no_embedded_data(){
    use rw_material_system::project_textures::{workspace_asset_from_png,WorkspaceTextureSource};
    let source=WorkspaceTextureSource{bundle_key:"a".repeat(64),output:"roughness".into(),semantic:"roughness".into(),encoding:"data8.r".into()};
    for extent in [2048,4096]{
        let mut bytes=Vec::new();{let mut encoder=png::Encoder::new(&mut bytes,extent,extent);encoder.set_color(png::ColorType::Grayscale);encoder.set_depth(png::BitDepth::Eight);let mut writer=encoder.write_header().unwrap();writer.write_image_data(&vec![128;extent as usize*extent as usize]).unwrap();}
        let asset=workspace_asset_from_png(&bytes,&source).unwrap();assert_eq!((asset.descriptor.width,asset.descriptor.height),(extent,extent));assert!(asset.data_base64.is_none());let value=serde_json::to_value(&asset).unwrap();assert!(value.get("dataBase64").is_none());assert!(serde_json::to_vec(&value).unwrap().len()<2048);
    }
}

#[test]
fn wb43_canonical_matched_sss_rough_diffuse() {
    use rw_material_system::property_transport::{authored_bundle, PropertyPacket, Target, ROW_BYTES};
    let profile = json!({"contract":"rw.pbr.surface/2","properties":{
        "base_weight":1,"base_color":[1,1,1],"base_metalness":0,"base_diffuse_roughness":0.8,
        "specular_weight":1,"specular_color":[1,1,1],"specular_roughness":0,"specular_ior":1,
        "transmission_weight":0,"subsurface_weight":0.5,"subsurface_color":[0.6,0.6,0.6],
        "subsurface_radius":2,"subsurface_radius_scale":[1,0.5,0.25],"subsurface_scatter_anisotropy":0.3,
        "coat_weight":0,"fuzz_weight":0,"emission_luminance":0,"geometry_opacity":1,"geometry_thin_walled":false
    },"groupModes":{}});
    let bundle=authored_bundle(&profile).unwrap();
    let packet=PropertyPacket::from_bundles(&[bundle],Target::ProgressiveRt,ROW_BYTES).unwrap();
    assert_eq!(packet.rows()[0].property("base_diffuse_roughness"),Some([0.8,0.,0.,0.]));
    assert_eq!(packet.rows()[0].property("subsurface_weight"),Some([0.5,0.,0.,0.]));
    assert!(packet.final_sss_candidate([0]));
    assert!(!packet.final_sss_candidate([]));
    assert!(!packet.final_sss_candidate([0,1]));
    assert!(packet.final_optical_candidate([0]));
    // WB46 extends the canonical /2 route; keep the narrow WB43/WB44
    // selector's original meaning and verify the actual FP32 packet.
    use rw_material_system::{surface_profile::PropertyBundle, property_transport::UniformRow};
    for ior in [1.0_f64, 1.5, 2.0, 3.0] {
        for roughness in [0.04_f64, 0.2, 0.4, 1.0] {
            for weight in [0.01_f64, 0.25, 0.5, 0.75, 0.99, 1.0] {
                let mut finite = profile.clone();
                finite["properties"]["specular_ior"] = json!(ior);
                finite["properties"]["specular_roughness"] = json!(roughness);
                finite["properties"]["subsurface_weight"] = json!(weight);
                let bundle = authored_bundle(&finite).unwrap_or_else(|e| panic!("finite SSS ior={ior} roughness={roughness} weight={weight}: {e:?}"));
                let packet = PropertyPacket::from_bundles(&[bundle, PropertyBundle::default()], Target::ProgressiveRt, 2*ROW_BYTES).unwrap();
                let row = &packet.rows()[0];
                assert_eq!(row.property("specular_ior"), Some([ior as f32,0.,0.,0.]));
                assert_eq!(row.property("specular_roughness"), Some([roughness as f32,0.,0.,0.]));
                assert_eq!(row.property("subsurface_weight"), Some([weight as f32,0.,0.,0.]));
                assert_eq!(row.property("base_diffuse_roughness"), Some([0.8,0.,0.,0.]));
                assert_eq!(&UniformRow::decode(&row.bytes()).unwrap(), row);
                assert!(packet.final_optical_candidate([0]));
                assert!(packet.final_optical_candidate([0,1]));
                assert!(!packet.final_sss_candidate([0]));
                assert!(!packet.final_optical_candidate([1]));
                assert!(!packet.final_optical_candidate([0,2]));
                let mut below = finite.clone();
                below["properties"]["specular_roughness"] = json!(0.02);
                assert!(authored_bundle(&below).is_err());
            }
        }
    }
    // Preserve the original negatives in the matched smooth domain.
    for (key,value) in [("specular_ior",json!(1.5)),("specular_roughness",json!(0.02)),("transmission_weight",json!(0.2)),("coat_weight",json!(0.5)),("fuzz_weight",json!(0.5)),("geometry_opacity",json!(0.5)),("geometry_thin_walled",json!(true))] {
        let mut bad=profile.clone();bad["properties"][key]=value;
        assert!(authored_bundle(&bad).is_err(),"matched {key}");
    }
    let mut finite = profile.clone();
    finite["properties"]["specular_ior"] = json!(1.5);
    finite["properties"]["specular_roughness"] = json!(0.2);
    for (key,value) in [("specular_roughness",json!(0)),("specular_roughness",json!(0.02)),("specular_weight",json!(0.5)),("specular_color",json!([0.8,1,1])),("base_metalness",json!(0.2)),("transmission_weight",json!(0.2)),("coat_weight",json!(0.5)),("fuzz_weight",json!(0.5)),("geometry_opacity",json!(0.5)),("geometry_thin_walled",json!(true))] {
        let mut bad=finite.clone();bad["properties"][key]=value;
        assert!(authored_bundle(&bad).is_err(),"finite {key}");
    }
    // At zero SSS the existing ordinary carrier is the authoring route,
    // not a fabricated optical row with an inactive medium.
    finite["properties"]["subsurface_weight"] = json!(0);
    let resolved=rw_material_system::smart_bundle::resolve_authored(&finite).unwrap();
    assert!(rw_material_system::material_definition::project_simple(&resolved).unwrap().is_some());
}
