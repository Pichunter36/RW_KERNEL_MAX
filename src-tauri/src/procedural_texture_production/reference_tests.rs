//! Actual generator + exact bundle + persistence integration fixtures.
use super::*;
    #[test]
    fn tx_authoring_workspace_reference_save_open_and_existing_consumers(){
        use rw_material_system::project_textures::{ProjectTextureDrafts,validate_project_texture_assets};
        use crate::material_workspace_persistence::{verify,CONTRACT};
        let request=parse_builtin_preview(r#"{"recipeId":"checker","overrides":{},"seed":0,"tileSizeMm":[100,50],"width":16,"height":16,"output":"baseColor"}"#).unwrap();
        let first=pack_named(stage_builtin_production(&request,||false).unwrap(),"first".into(),Some("First".into())).unwrap();
        let second=pack_named(stage_builtin_production(&request,||false).unwrap(),"second".into(),Some("Second".into())).unwrap();
        let akey=hash(&first.bytes)[7..].to_owned();let bkey=hash(&second.bytes)[7..].to_owned();
        let a=crate::material_workspace_texture::import_scene_map(&first.bytes,&crate::material_workspace_texture::WorkspaceTextureRef{bundle_key:akey.clone(),output:"baseColor".into()},"base_color","rgb",None).unwrap().asset;
        let b=crate::material_workspace_texture::import_scene_map(&second.bytes,&crate::material_workspace_texture::WorkspaceTextureRef{bundle_key:bkey.clone(),output:"baseColor".into()},"base_color","rgb",None).unwrap().asset;
        assert_eq!(a.image_sha256,b.image_sha256);assert_ne!(a.id,b.id);assert_eq!(a.workspace_source.as_ref().unwrap().asset_id().unwrap(),a.id);
        let (manifest,base)=read_bundle(&first.bytes,&akey).unwrap();let e=manifest["outputs"].as_array().unwrap().iter().find(|e|e["id"]=="baseColor").unwrap();let start=base+e["offset"].as_u64().unwrap() as usize;let end=start+e["length"].as_u64().unwrap() as usize;
        let (legacy,_)=rw_material_system::project_textures::import_png_bytes_with_axes(&first.bytes[start..end],"base_color","rgb",100.0,None,None,None,None).unwrap();
        assert!(legacy.workspace_source.is_none());
        let document=json!({"objects":[{"id":"body"}]});
        let runtime=json!({"contract":CONTRACT,
            "userMaterials":[{"id":"user:a","name":"Checker","category":"Custom","color":"#ffffff","metallic":0.0,"roughness":0.5,"clearcoat":0.0}],
            "assignments":[{"objectId":"body","materialId":"user:a"}],
            "lighting":{"studioLightDetails":vec![json!({"colorLinear":[1.0,1.0,1.0],"widthScale":1.0,"heightScale":1.0});3],"studioLightPoses":vec![json!({"offsetR":[0.0,0.0,0.0],"rotationDegXYZ":[0.0,0.0,0.0]});3],"userStudioLights":[],"userStudioNextOrdinal":1},
            "textureDrafts":{"assets":[a,b],"bindings":[{"materialId":"user:a","input":"base_color","assetId":a.id,"channels":"rgb","repeatMm":100.0,"repeatVMm":50.0}]}});
        assert!(crate::rw_pilot_session::validate_project_appearance(&runtime,&document).is_ok());
        let mut old_version=runtime.clone();old_version["contract"]=json!("rw.kernel.max.appearance/0.14");assert!(crate::rw_pilot_session::validate_project_appearance(&old_version,&document).is_err());
        let fetch=|key:&str|if key==akey.as_str(){Ok(first.bytes.clone())}else if key==bkey.as_str(){Ok(second.bytes.clone())}else{Err("missing".into())};
        let disk=verify(runtime.clone(),fetch).unwrap();assert_eq!(disk,runtime);
        assert!(disk["textureDrafts"]["assets"][0].get("dataBase64").is_none());assert!(disk["textureDrafts"]["assets"][1].get("dataBase64").is_none());
        let mut embedded=runtime.clone();embedded["textureDrafts"]["assets"].as_array_mut().unwrap().push(json!(legacy));assert!(verify(embedded,fetch).is_err());
        let reopened=verify(serde_json::from_slice(&serde_json::to_vec(&disk).unwrap()).unwrap(),fetch).unwrap();assert_eq!(reopened,runtime);assert!(crate::rw_pilot_session::validate_project_appearance(&reopened,&document).is_ok());
        let drafts:ProjectTextureDrafts=serde_json::from_value(reopened["textureDrafts"].clone()).unwrap();
        let users=std::collections::BTreeSet::from(["user:a".to_owned()]);assert!(validate_project_texture_assets(&drafts,&users,false).is_ok());
        let mut bad=drafts.clone();bad.bindings[0].input="emission_color".into();assert!(validate_project_texture_assets(&bad,&users,false).is_err());
        assert!(drafts.assets[0].data_base64.is_none());
    }
    #[test]
    fn tx_authoring_workspace_reference_rejects_missing_corrupt_or_injected_sources(){
        use crate::material_workspace_persistence::{verify,CONTRACT};
        let request=parse_builtin_preview(r#"{"recipeId":"checker","overrides":{},"seed":0,"tileSizeMm":[100,50],"width":16,"height":16,"output":"baseColor"}"#).unwrap();
        let stage=pack_named(stage_builtin_production(&request,||false).unwrap(),"ref".into(),Some("Reference".into())).unwrap();
        let key=hash(&stage.bytes)[7..].to_owned();let reference=crate::material_workspace_texture::WorkspaceTextureRef{bundle_key:key.clone(),output:"baseColor".into()};
        let a=crate::material_workspace_texture::import_scene_map(&stage.bytes,&reference,"base_color","rgb",None).unwrap().asset;
        let runtime=json!({"contract":CONTRACT,"textureDrafts":{"assets":[a],"bindings":[]}});
        let fetch=|k:&str|if k==key.as_str(){Ok(stage.bytes.clone())}else{Err("missing".into())};
        let disk=verify(runtime.clone(),fetch).unwrap();assert_eq!(disk,runtime);
        assert!(verify(runtime.clone(),fetch).is_ok()); // RAM and disk share one representation
        assert!(verify(disk.clone(),|_|Err("not found".into())).is_err());
        assert!(verify(runtime.clone(),|_|Err("not found".into())).is_err());
        let mut corrupt=stage.bytes.clone();let last=corrupt.len()-1;corrupt[last]^=1;
        assert!(verify(disk.clone(),|_|Ok(corrupt.clone())).is_err());
        for (field,value) in [("id",json!("forged")),("imageSha256",json!("a".repeat(64))), ("descriptor",json!({})),("dataBase64",json!("fake"))]{
            let mut bad=disk.clone();bad["textureDrafts"]["assets"][0][field]=value;assert!(verify(bad,fetch).is_err());
        }
        let mut bad=disk.clone();bad["textureDrafts"]["assets"][0]["workspaceSource"]["output"]=json!("../escape");assert!(verify(bad,|_|panic!("invalid reference must not fetch")).is_err());
        let mut bad=disk.clone();bad["textureDrafts"]["assets"][0]["workspaceSource"]["semantic"]=json!("emissionColor");assert!(verify(bad,fetch).is_err());
        let mut bad=runtime.clone();bad["textureDrafts"]["assets"][0]["dataBase64"]=json!("forged");assert!(verify(bad,fetch).is_err());
        let old=json!({"contract":"rw.kernel.max.appearance/0.14","textureDrafts":{"assets":[],"bindings":[]}});
        assert!(verify(old,|_|panic!("obsolete schema must not fetch")).is_err());
    }

#[test]
fn tx_authoring_compiled_workspace_material_four_slots_and_cache(){
    use rw_material_system::project_textures::{ProjectTextureBinding,WorkspaceTextureSource};
    use rw_texture_compiler::CacheStatus;
    use crate::material_workspace_compiled::prepare;
    let request=parse_builtin_preview(r#"{"recipeId":"tread_plate","overrides":{},"seed":0,"tileSizeMm":[100,50],"width":16,"height":16,"output":"baseColor"}"#).unwrap();
    let stage=pack_named(stage_builtin_production(&request,||false).unwrap(),"typed".into(),Some("Typed".into())).unwrap();
    let key=hash(&stage.bytes)[7..].to_owned();
    let (manifest,_)=read_bundle(&stage.bytes,&key).unwrap();
    let bindings=[("baseColor","base_color","rgb"),("metalness","base_metalness","r"),("roughness","specular_roughness","r"),("normal","geometry_normal","rgb")].into_iter().map(|(output,input,channels)|{
        let entry=manifest["outputs"].as_array().unwrap().iter().find(|e|e["id"]==output).unwrap();
        let source=WorkspaceTextureSource{bundle_key:key.clone(),output:output.into(),semantic:entry["semantic"].as_str().unwrap().into(),encoding:entry["encoding"].as_str().unwrap().into()};
        let b=ProjectTextureBinding{material_id:"user:typed".into(),input:input.into(),asset_id:source.asset_id().unwrap(),channels:channels.into(),repeat_mm:100.0,repeat_v_mm:Some(50.0),mapping_set:None,value_transform:None,normal_strength:None,uv_transform:None,address_mode:None};(source,b)
    }).collect::<Vec<_>>();
    let root=std::env::temp_dir().join(format!("rw-ta2c-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let service=crate::material_published_preview::open(&root).unwrap();
    let fetch=|k:&str|{assert_eq!(k,key.as_str());Ok(stage.bytes.clone())};
    // Direct source ingress must reject every invalid mapping before reading
    // bytes or compiling an earlier valid binding in the same candidate.
    for mode in 0..7{
        let mut bad=bindings.clone();
        match mode{
            0=>bad[3].1.repeat_v_mm=Some(bad[3].1.repeat_mm),
            1=>bad[3].1.normal_strength=Some(1.0),
            2=>bad[3].1.normal_strength=Some(f64::NAN),
            3=>bad[2].1.value_transform=Some(rw_material_system::project_textures::TextureValueTransform{factor:0.9,bias:0.2,invert:false}),
            4=>bad[2].1.uv_transform=Some(Default::default()),
            5=>bad[2].1.mapping_set=Some("unknown".into()),
            _=>{bad[0].1.mapping_set=Some("shared".into());bad[3].1.mapping_set=Some("shared".into());bad[3].1.repeat_mm=200.0;},
        }
        assert!(prepare(&service,&bad,|_|panic!("invalid mapping reached source fetch"),||false).is_err());
    }
    assert_eq!(service.stats().calls,0);
    let first=prepare(&service,&bindings,fetch,||false).unwrap();
    assert_eq!(first.images.len(),4);assert!(first.statuses.iter().all(|s|*s==CacheStatus::CompiledPublished));
    assert_eq!(service.stats().attempts,4);assert_eq!(first.records[0].slots[4].repeat_v_mm,50.0);
    first.packet().unwrap().with_request(|r|assert_eq!((r.image_count,r.instance_count),(4,1)));
    let mut changed=bindings.clone();changed[0].1.repeat_mm=125.0;
    let second=prepare(&service,&changed,fetch,||false).unwrap();assert!(second.statuses.iter().all(|s|*s==CacheStatus::Hit));assert_eq!(service.stats().attempts,4);
    assert_eq!(second.records[0].slots[0].repeat_mm,125.0);for (a,b) in first.images.iter().zip(&second.images){assert_eq!(a.descriptor().compile_key,b.descriptor().compile_key);}
    assert!(prepare(&service,&bindings,|_|Err("not authorized".into()),||false).is_err());
    assert!(prepare(&service,&bindings,fetch,||true).is_err());
    let mut invalid=bindings.clone();invalid[0].0.semantic="roughness".into();assert!(prepare(&service,&invalid,|_|panic!("invalid source reached fetch"),||false).is_err());
    // RC248 actual Host preview preparation receives source-only receipts.
    use crate::material_workspace_compiled::{WorkspacePreviewAsset,WorkspacePreviewDrafts,prepare_preview};
    let drafts=WorkspacePreviewDrafts{assets:bindings.iter().map(|(source,_)|{
        let asset=crate::material_workspace_texture::verify_scene_asset(&stage.bytes,source).unwrap();
        WorkspacePreviewAsset{id:asset.id,image_sha256:asset.image_sha256,descriptor:asset.descriptor,workspace_source:Some(source.clone()),data_base64:None}
    }).collect(),bindings:bindings.iter().map(|(_,b)|b.clone()).collect()};
    for mode in 0..5{
        let mut bad=drafts.clone();
        match mode{
            0=>bad.assets[3].image_sha256="not-a-digest".into(),
            1=>bad.assets[3].descriptor.image_entry="unexpected.png".into(),
            2=>bad.assets[3].descriptor.width=4097,
            3=>bad.assets[3].descriptor.color_encoding="srgb".into(),
            _=>bad.assets[3].descriptor.bit_depth=16,
        }
        assert!(prepare_preview(&service,&bad,|_|panic!("malformed receipt reached fetch")).is_err());
    }
    let prepared=prepare_preview(&service,&drafts,fetch).unwrap();
    assert!(prepared.statuses.iter().all(|s|*s==CacheStatus::Hit));
    assert_eq!(service.stats().attempts,4);
    let mut bad=drafts.clone();bad.assets[0].image_sha256="0".repeat(64);assert!(prepare_preview(&service,&bad,fetch).is_err());
    let mut bad=drafts.clone();bad.assets[0].descriptor.width+=1;assert!(prepare_preview(&service,&bad,fetch).is_err());
    let mut bad=drafts.clone();bad.bindings[0].repeat_v_mm=Some(bad.bindings[0].repeat_mm);assert!(prepare_preview(&service,&bad,|_|panic!("invalid mapping reached fetch")).is_err());
    assert!(prepare_preview(&service,&drafts,|_|Err("not authorized".into())).is_err());
    // RC249: two material owners share the exact compiled images, but keep
    // independent per-instance records. Hidden/untextured owners do not draw.
    use crate::material_workspace_compiled::prepare_scene_for_owners;
    let mut scene=drafts.clone();scene.bindings.extend(drafts.bindings.iter().cloned().map(|mut b|{b.material_id="user:other".into();b.repeat_mm=200.0;b}));
    let users=std::collections::BTreeSet::from(["user:typed","user:other"]);
    let owners=[Some("user:typed"),Some("user:other"),None,Some("user:typed")];
    // A bad later assigned owner must fail before the first valid owner reads
    // any bytes, while an unassigned owner's resources remain deferred.
    let mut bad_mapping=scene.clone();
    bad_mapping.bindings.iter_mut().find(|b|b.material_id=="user:other").unwrap().repeat_mm=0.0;
    assert!(prepare_scene_for_owners(&service,&bad_mapping,&users,&owners,|_|panic!("invalid assigned mapping reached source fetch")).is_err());
    assert!(prepare_scene_for_owners(&service,&bad_mapping,&users,&[Some("user:typed")],fetch).unwrap().is_some());
    let compiled=prepare_scene_for_owners(&service,&scene,&users,&owners,fetch).unwrap().unwrap();
    compiled.packet().unwrap().with_request(|r|assert_eq!((r.image_count,r.instance_count),(4,4)));
    assert_eq!(service.stats().attempts,4);
    assert!(prepare_scene_for_owners(&service,&scene,&users,&[None],|_|panic!("unassigned source fetched")).unwrap().is_none());
    assert!(prepare_scene_for_owners(&service,&scene,&users,&owners,|_|Err("not authorized".into())).is_err());
    // Persisted/preview bundle transport remains verified; live Generators
    // no longer create or consume these intermediate bundles.
    let mut broken=stage.bytes.clone();let last=broken.len()-1;broken[last]^=1;
    assert!(crate::material_workspace_texture::VerifiedWorkspaceBundle::new(broken.as_slice(),&key).is_err());
    assert!(crate::material_workspace_texture::VerifiedWorkspaceBundle::new(stage.bytes.as_slice(),&"0".repeat(64)).is_err());

    let mut bad=scene.clone();bad.bindings.push(scene.bindings[0].clone());
    assert!(prepare_scene_for_owners(&service,&bad,&users,&owners,|_|panic!("duplicate slot reached fetch")).is_err());
    // T1: imported original and generated outputs use the same exact lease.
    let (_,base)=read_bundle(&stage.bytes,&key).unwrap();let e=manifest["outputs"].as_array().unwrap().iter().find(|e|e["id"]=="baseColor").unwrap();let start=base+e["offset"].as_u64().unwrap() as usize;let end=start+e["length"].as_u64().unwrap() as usize;
    let (import_key,import_bytes)=pack_imported_png(&stage.bytes[start..end],"Imported.png","base_color","rgb").unwrap();
    let reference=crate::material_workspace_texture::WorkspaceTextureRef{bundle_key:import_key.clone(),output:"image".into()};
    let imported=crate::material_workspace_texture::import_scene_map(&import_bytes,&reference,"base_color","rgb",None).unwrap().asset;
    let (_,offset)=read_bundle(&import_bytes,&import_key).unwrap();assert_eq!(&import_bytes[offset..],&stage.bytes[start..end]);
    let mut mixed=drafts.clone();mixed.bindings[0].asset_id=imported.id.clone();
    mixed.assets[0]=WorkspacePreviewAsset{id:imported.id,image_sha256:imported.image_sha256,descriptor:imported.descriptor,workspace_source:imported.workspace_source,data_base64:None};
    let fetch_mixed=|k:&str|if k==import_key.as_str(){Ok(import_bytes.clone())}else{fetch(k)};
    prepare_preview(&service,&mixed,fetch_mixed).unwrap().packet().unwrap().with_request(|r|assert_eq!((r.image_count,r.instance_count),(4,1)));
    prepare_scene_for_owners(&service,&mixed,&users,&owners,fetch_mixed).unwrap().unwrap().packet().unwrap().with_request(|r|assert_eq!((r.image_count,r.instance_count),(4,4)));
    let local=WorkspacePreviewDrafts{assets:vec![mixed.assets[0].clone()],bindings:vec![mixed.bindings[0].clone()]};
    prepare_preview(&service,&local,fetch_mixed).unwrap();
    let mut bad=local.clone();bad.assets[0].data_base64=Some("embedded".into());assert!(prepare_preview(&service,&bad,|_|panic!("dual source reached fetch")).is_err());
    let mut bad=local;bad.assets[0].descriptor.width+=1;assert!(prepare_preview(&service,&bad,fetch_mixed).is_err());
    // Direct Generator carrier uses the same owner order and merge admission.
    // A disjoint static/live scene shares one V8 table, not a synthetic source.
    use crate::material_workspace_compiled::{NativeSceneBuilder,merge_scene_packets,settings_for_profile,runtime_profile};
    use rw_material_system::generator_sources::{GeneratorInstance,GeneratorConnection};
    use rw_texture_compiler::MaterialLane;
    let plan=rw_texture_engine::prepare_builtin_production(&request).unwrap();
    let lane=MaterialLane{output:"baseColor".into(),input:"base_color".into(),channels:"rgb".into(),settings:settings_for_profile(0,"rgb",runtime_profile().unwrap()).unwrap()};
    let mut builder=NativeSceneBuilder::new(&owners).unwrap();
    let batch=service.compile_material_lanes(&plan,&[lane],plan.memory_upper_bound().max(1<<20),builder.remaining(),||false).unwrap();
    let artifact=batch.outputs.into_iter().next().unwrap().artifact;let index=builder.insert(artifact).unwrap();
    let instance:GeneratorInstance=serde_json::from_value(json!({"id":format!("gi_{}","a".repeat(32)),"name":"Native","definition":{"kind":"system","id":"tread_plate","revision":"a".repeat(64)},"overrides":{},"seed":0,"tileSizeMm":[100,50],"width":16,"height":16})).unwrap();
    let connection=GeneratorConnection{instance_id:instance.id.clone(),output_id:"baseColor".into(),material_id:"user:other".into(),input:"base_color".into(),channels:"rgb".into()};
    builder.bind(&instance,&connection,"wrap",index).unwrap();assert!(builder.bind(&instance,&connection,"wrap",index).is_err());
    let live=builder.finish().unwrap().unwrap();live.packet().unwrap().with_request(|r|{
        assert_eq!(r.instance_count,4);let rows=unsafe{std::slice::from_raw_parts(r.maps,r.instance_count as usize)};
        assert_eq!(rows[1].slots[0].repeat_v_mm,50.0);assert_eq!(rows[1].slots[0].offset_u,0.5);
        assert_eq!(rows[0].slots[0].image_index,u32::MAX);assert_eq!(rows[2].slots[0].image_index,u32::MAX);
    });
    let static_only=prepare_scene_for_owners(&service,&drafts,&users,&owners,fetch).unwrap();
    let merged=merge_scene_packets(static_only,Some(live)).unwrap().unwrap();merged.packet().unwrap().with_request(|r|{assert_eq!((r.image_count,r.instance_count),(5,4));
        let rows=unsafe{std::slice::from_raw_parts(r.maps,r.instance_count as usize)};assert_eq!(rows[1].slots[0].image_index,4);assert_eq!(rows[0],rows[3]);
    });
    drop(merged);drop(compiled);
    drop(first);drop(second);drop(prepared);drop(service);std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn t4b_imported_tga_preserves_original_and_canonical_png(){
    let mut tga=vec![0u8;18];tga[2]=2;tga[12]=2;tga[14]=1;tga[16]=24;tga[17]=32;tga.extend_from_slice(&[0,0,255,255,0,0]);
    let (key,bytes)=pack_imported_image(&tga,"TGA","test.tga","base_color","rgb").unwrap();let (m,base)=read_bundle(&bytes,&key).unwrap();assert_eq!(original_format(&m),"TGA");assert_eq!(original_bytes(&m,&bytes,base).unwrap(),tga.as_slice());
    let len=m["outputs"][0]["length"].as_u64().unwrap() as usize;assert!(bytes[base..base+len].starts_with(b"\x89PNG\r\n\x1a\n"));
    let (key,linked)=crate::material_texture_storage::configure_bundle(bytes,rw_kernel_gpu::compiled_texture::QualityProfile::High,Some(std::path::Path::new(if cfg!(windows){"C:/test.tga"}else{"/test.tga"})),Some(("base_color","rgb"))).unwrap();let (m,base)=read_bundle(&linked,&key).unwrap();assert_eq!(original_bytes(&m,&linked,base).unwrap(),tga.as_slice());
}
