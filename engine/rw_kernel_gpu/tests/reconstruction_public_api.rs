//! External consumer of the exact public API used by the Tauri adapter.
use rw_render_contracts::reconstruction::{ReconstructionAvailability, ReconstructionRequest};
use rw_kernel_gpu::reconstruction::{resolve_interactive, validate_legacy_selector, unavailable_reconstructions};

#[test]
fn public_api_and_wire_roundtrip() {
    for (reconstruction, aa, selector) in [
        ("NVIDIA_RELAX", "OFF", 154), ("NVIDIA_RELAX", "TEMPORAL", 153),
        ("NVIDIA_RELAX", "DLAA", 169), ("NVIDIA_REBLUR", "OFF", 166),
        ("NVIDIA_REBLUR", "TEMPORAL", 165), ("NVIDIA_REBLUR", "DLAA", 170),
    ] {
        let request: ReconstructionRequest = serde_json::from_value(serde_json::json!({
            "reconstruction": reconstruction, "aa": aa
        })).unwrap();
        assert_eq!(resolve_interactive(&request), Ok(selector));
        assert!(validate_legacy_selector(selector).is_ok());
    }
    let request = ReconstructionRequest { reconstruction: "NVIDIA_DLSS_RR".into(), aa: "OFF".into(), debug_view:None };
    assert_eq!(resolve_interactive(&request),Ok(175));
    assert!(resolve_interactive(&ReconstructionRequest{reconstruction:"NVIDIA_DLSS_RR".into(),aa:"DLAA".into(),debug_view:None}).is_err());
    assert!(validate_legacy_selector(175).is_err());
    for (index,view) in rw_kernel_gpu::reconstruction::reconstruction_availability(0,"ready".into())[0].debug_views.iter().enumerate(){
        let mut selected=request.clone();selected.debug_view=Some(view.id.into());
        assert_eq!(resolve_interactive(&selected),Ok(175+index as u32));
        assert!(validate_legacy_selector(175+index as u32).is_err());
    }
    let mut invalid=request.clone();invalid.debug_view=Some("BOGUS".into());assert!(resolve_interactive(&invalid).is_err());
    invalid.reconstruction="NVIDIA_RELAX".into();invalid.debug_view=Some("RAW_INPUT".into());assert!(resolve_interactive(&invalid).is_err());
    let unavailable: Vec<ReconstructionAvailability> = unavailable_reconstructions();
    let status = serde_json::to_value(unavailable).unwrap();
    assert_eq!(status[0]["id"], "NVIDIA_DLSS_RR");
    assert_eq!(status[0]["selectable"], false);
    assert_eq!(status[0]["diagnostic"], "NATIVE_SESSION_UNAVAILABLE");
    let ready=rw_kernel_gpu::reconstruction::reconstruction_availability(0,"READY_GPU_UNVERIFIED".into());
    assert!(ready[0].selectable && ready[0].aa_locked && ready[0].native_scale);
    for code in [1,2,3,-1]{assert!(!rw_kernel_gpu::reconstruction::reconstruction_availability(code,"not ready".into())[0].selectable);}
}

// The existing mandatory PREPARE gate also compiles the new public diagnostics API.
#[test]
fn public_runtime_log_contract() {
    use rw_kernel_gpu::diagnostics::{RuntimeLogSnapshot, runtime_log_snapshot};
    let _reader: fn()->Result<RuntimeLogSnapshot,String> = runtime_log_snapshot;
    let snapshot=RuntimeLogSnapshot{path:"runtime.log".into(),process_id:7,lines:vec!["event".into()],truncated:false};
    let wire=serde_json::to_value(snapshot).unwrap();
    assert_eq!(wire["processId"],7);
    assert_eq!(wire["lines"][0],"event");
}

#[test]
fn temporal_capture_api_compiles(){
 use rw_kernel_gpu::diagnostics::{TemporalCaptureSnapshot,request_temporal_capture,temporal_capture_snapshot};
 let _:fn(bool,u32,u32)->Result<(),String>=request_temporal_capture;
 let _:fn()->Result<TemporalCaptureSnapshot,String>=temporal_capture_snapshot;
 let v=TemporalCaptureSnapshot{state:"IDLE".into(),capture_path:"capture.rwcap".into(),report:String::new()};
 assert_eq!(serde_json::to_value(v).unwrap()["capturePath"],"capture.rwcap");
}

// MAT-1D external consumer: real encoded PNG -> verified lease -> prepared
// material inputs -> GPU-owned D3D12 staging -> explicit metric mesh/tangents.
#[test]
fn material_texture_staging_and_metric_frame_public_api(){
    use rw_material_system::contracts::{Material,Diagnostic,PinnedTextureRef,Texture};
    use rw_material_system::prepare::{inspect_png,prepare_inputs,sample_prepared_input};
    use rw_material_system::resources::{TextureResourceProvider,TexturePayload};
    use rw_material_system::contracts::prepared::PreparedValue;
    use rw_kernel_gpu::texture_input::{compile_texture_packet,GpuInputValue};
    use rw_kernel_gpu::material_mesh::{planar_metric_uv,prepare_material_mesh};
    use std::sync::Arc;
    use sha2::{Digest,Sha256};
    use serde_json::json;
    use std::cell::Cell;
    struct Provider{bytes:Arc<[u8]>,meta:Texture,calls:Cell<usize>}
    impl TextureResourceProvider for Provider{
        fn resolve_texture(&self,r:&PinnedTextureRef,budget:usize)->Result<TexturePayload,Diagnostic>{
            self.calls.set(self.calls.get()+1);
            if self.bytes.len()>budget{return Err(Diagnostic{code:"BUDGET".into(),path:"image".into(),message:"fixture".into()});}
            Ok(TexturePayload{reference:r.clone(),descriptor_content_hash:"fixture-v1".into(),image_sha256:format!("{:x}",Sha256::digest(&self.bytes[..])),metadata:self.meta.clone(),bytes:self.bytes.clone()})
        }
    }
    let mut bytes=Vec::new();{let mut e=png::Encoder::new(&mut bytes,3,1);e.set_color(png::ColorType::Rgb);e.set_depth(png::BitDepth::Eight);let mut w=e.write_header().unwrap();w.write_image_data(&[128,0,255,128,128,0,128,255,128]).unwrap();w.finish().unwrap();}
    let budget=2*1024*1024;
    let meta=inspect_png(&bytes,"maps/orm.png","data",budget).unwrap();assert_eq!((meta.width,meta.height,meta.channels),(3,1,3));
    assert!(inspect_png(&bytes[..20],"maps/orm.png","data",budget).is_err());
    let provider=Provider{bytes:Arc::from(bytes),meta,calls:Cell::new(0)};
    let mut m:Material=serde_json::from_value(json!({"contract":"rw.material/1.0","materialId":"mat_fixture","name":"Fixture","model":"openpbr_surface","modelVersion":"1.1.2","profile":"rw.openpbr.surface/1","workingColorSpace":"linear-srgb",
      "inputs":{"base_color":{"kind":"constant","value":[0.25,0.5,0.75]},"base_metalness":{"kind":"texture","textureKey":"metal","channels":"b","mappingSlot":"surface"},"specular_roughness":{"kind":"texture","textureKey":"rough","channels":"g","factor":0.5,"bias":0.25,"mappingSlot":"surface","sampler":{"wrapU":"clamp","wrapV":"repeat","min":"linear-mipmap-linear","mag":"linear"}}},
      "textures":{"rough":{"scope":"SELF","resourceUid":"res_fixture","acceptedRevision":2},"metal":{"scope":"SELF","resourceUid":"res_fixture","acceptedRevision":2}},
      "mappings":{"surface":{"contract":"rw.mapping/1.0","mode":"uv","space":"uv","uvSet":0,"uvDomain":"metric-m","repeatSizeM":[0.1,0.2]}}})).unwrap();
    let prepared=prepare_inputs(&m,&provider,budget,budget).unwrap();assert_eq!(provider.calls.get(),1);assert_eq!(prepared.images.len(),1);assert_eq!(prepared.images[0].levels.len(),2);
    let rough=sample_prepared_input(&prepared,"specular_roughness",0,[0.05,0.1],0.0).unwrap();assert!((rough[0]-(0.25+0.5*128.0/255.0)).abs()<1e-6);
    assert_eq!(sample_prepared_input(&prepared,"base_color",0,[0.0,0.0],0.0).unwrap(),[0.25,0.5,0.75]);
    assert!(sample_prepared_input(&prepared,"specular_roughness",1,[0.0,0.0],0.0).is_err());
    // TX.1A exercises the same real PNG preparation as the unchanged V8 path.
    {
        use rw_kernel_gpu::typed_texture::{compile_typed_image,EncodeRequest,TextureFormat,SampleEncoding};
        let typed=compile_typed_image(&prepared.images[0],EncodeRequest{format:TextureFormat::R8Unorm,encoding:SampleEncoding::ScalarData,scalar_channel:1},4,768).unwrap();
        assert_eq!(typed.payload,vec![0,128,255,128]);
        assert_eq!(typed.header.mip_count,2);assert_eq!(typed.header.payload_bytes,4);
        assert_eq!(typed.mips[1].offset,3);
        let packed=compile_typed_image(&prepared.images[0],EncodeRequest{format:TextureFormat::Rgba8Unorm,encoding:SampleEncoding::RgbaData,scalar_channel:0},16,768).unwrap();
        assert_eq!(&packed.payload[..12],&[128,0,255,255,128,128,0,255,128,255,128,255]);
        assert_eq!(&packed.payload[12..],&[128,128,128,255]);
    }
    let packet=compile_texture_packet(&prepared,768).unwrap();let image=&packet.images[0];
    assert_eq!(image.levels.len(),2);assert_eq!((image.levels[0].offset,image.levels[0].row_pitch,image.levels[0].row_bytes),(0,256,48));
    assert_eq!((image.levels[1].offset,image.levels[1].row_pitch,image.levels[1].row_bytes),(512,256,16));assert_eq!(image.bytes.len(),768);
    assert_eq!(f32::from_le_bytes(image.bytes[8..12].try_into().unwrap()),1.0);assert!(image.bytes[48..512].iter().all(|&b|b==0));
    let mean=f32::from_le_bytes(image.bytes[516..520].try_into().unwrap());assert!((mean-(0.0+128.0/255.0+1.0)/3.0).abs()<1e-6);
    assert!(compile_texture_packet(&prepared,767).is_err());
    let mut invalid=prepared.clone();invalid.images[0].levels.pop();assert!(compile_texture_packet(&invalid,4096).is_err());
    let mut invalid=prepared.clone();for i in &mut invalid.inputs {if let PreparedValue::Map(map)=&mut i.value{map.image_index=99;}}
    assert!(compile_texture_packet(&invalid,4096).is_err());
    let map=packet.inputs.iter().find_map(|i|match &i.value{GpuInputValue::Map(m)=>Some(m),_=>None}).unwrap();
    let pos=[[0.0,0.0,0.0],[1000.0,0.0,0.0],[0.0,1000.0,0.0]];
    let uv=pos.map(|p|planar_metric_uv(p,[0.0;3],[1.0,0.0,0.0],[0.0,1.0,0.0]).unwrap());assert_eq!(uv,[[0.0,0.0],[1.0,0.0],[0.0,1.0]]);
    let normals=[[0.0,0.0,1.0];3];let mesh=prepare_material_mesh(&pos,&[0,1,2],&normals,&uv,0,map,1024).unwrap();
    assert_eq!(mesh.vertices[0].tangent,[1.0,0.0,0.0,1.0]);assert_eq!(mesh.vertices[1].position_mm,[1000.0,0.0,0.0]);
    let mirrored=uv.map(|u|[u[0],-u[1]]);assert_eq!(prepare_material_mesh(&pos,&[0,1,2],&normals,&mirrored,0,map,1024).unwrap().vertices[0].tangent,[1.0,0.0,0.0,-1.0]);
    assert!(prepare_material_mesh(&pos,&[0,1,2],&normals,&[[0.0;2];3],0,map,1024).is_err());
    assert!(prepare_material_mesh(&pos,&[0,1,2],&normals,&uv,0,map,1).is_err());
    let collapsed=[[1e9,1e9,0.0],[1e9+1.0,1e9,0.0],[1e9,1e9+1.0,0.0]];
    assert!(prepare_material_mesh(&collapsed,&[0,1,2],&normals,&uv,0,map,1024).is_err());
    m.inputs.insert("unknown".into(),json!({"kind":"constant","value":1}));assert!(prepare_inputs(&m,&provider,budget,budget).is_err());
}
