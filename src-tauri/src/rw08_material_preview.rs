//! VS2-MP: explicitly requested, bounded native material swatches. Only the
//! thumbnail/preview service reads back small RGBA frames; the main viewport
//! retains its zero-readback GPU lease / DirectComposition presentation.
use serde::{Serialize,Deserialize};
use tauri::Manager;
use crate::material_published_preview as published;
#[cfg(test)]
use crate::material_published_preview::PublishedPreviewProfile;
#[cfg(test)]
use rw_material_system::revision_binding::RevisionTextureBinding;
use rw_texture_compiler::CacheStatus;
#[cfg(test)]
use rw_texture_compiler::CompileOutput;
#[cfg(all(test,windows,feature="native-composition-wry"))]
fn single_map_records(repeat:[f32;2])->[rw_kernel_gpu::compiled_material_packet::MaterialInstance;1]{
    use rw_kernel_gpu::compiled_material_packet::{MaterialMap,MaterialInstance};
    let mut slots=[MaterialMap::NONE;6];
    slots[0]=MaterialMap{image_index:0,repeat_mm:repeat[0],repeat_v_mm:repeat[1],..MaterialMap::NONE};
    [MaterialInstance{slots}]
}
#[cfg(all(windows,feature="native-composition-wry"))]
use std::sync::{Mutex,OnceLock};

#[derive(Clone,Copy,Default,Deserialize)]
#[serde(rename_all="camelCase")]
enum PreviewRequestClass { #[default] Interactive, Thumbnail }
#[derive(Clone,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct MaterialPreviewInput {
    #[serde(default)] request_class:PreviewRequestClass,
    width:u32,height:u32,shape:String,
    angle:f32,pitch:f32,zoom:f32,
    #[serde(default)] preview_mapping:Option<String>,
    #[serde(default)] sample_size_mm:Option<f32>,
    base_color_linear:[f32;3],metallic:f32,roughness:f32,clearcoat:f32,
    #[serde(default)] emission_strength:f32,
    #[serde(default)] emission_color_linear:Option<[f32;3]>,
    #[serde(default)] optical_profile:Option<serde_json::Value>,
    lighting:PreviewLighting,
    // GEN-A: retain legacy transport spelling until versioned GEN-B ingress.
    #[serde(default, rename="generatorSources")] generator_sources:Option<rw_material_system::generator_sources::SceneGeneratorSources>,
    #[serde(default)] workspace_textures:Option<crate::material_workspace_compiled::WorkspacePreviewDrafts>,
    #[serde(default)] composition_preview:Option<crate::material_composition_host::Preview>,
}
#[derive(Clone,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct PreviewLighting {
    mode:String,exposure:f32,ambient:f32,environment:f32,key:f32,fill:f32,rim:f32,
    #[serde(default)] environment_rotation_deg:f32,
    #[serde(default)] environment_asset_id:String,
}
impl MaterialPreviewInput {
    fn native_material(&self)->rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial{
        rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial{id:String::new(),base_color_linear:self.base_color_linear,metallic:self.metallic,roughness:self.roughness,clearcoat:self.clearcoat,emission_strength:self.emission_strength,emission_color_linear:self.emission_color_linear,optical_profile:self.optical_profile.clone()}
    }
    fn set_native_material(&mut self,material:rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial)->Result<(),String>{
        self.optical_profile=material.optical_profile;
        self.base_color_linear=material.base_color_linear;self.metallic=material.metallic;self.roughness=material.roughness;self.clearcoat=material.clearcoat;self.emission_color_linear=material.emission_color_linear;self.emission_strength=material.emission_strength;
        self.validate()
    }
    fn apply_prepared_uniforms(&mut self,prepared:&crate::material_workspace_compiled::CompiledWorkspaceScene)->Result<(),String>{
        let mut material=self.native_material();prepared.apply_preview_uniforms(&mut material)?;self.set_native_material(material)
    }
    fn validate(&self)->Result<(),String>{
        if let Some(profile)=&self.optical_profile{
            rw_material_system::property_transport::validate_authored_carrier(profile,self.metallic,self.clearcoat,self.emission_strength,self.emission_color_linear.is_some()).map_err(|e|format!("{}:{}",e.code,e.message))?;
            if self.composition_preview.is_none()&&(self.shape!="sphere"||self.lighting.mode!="HDRI"||self.width>256||self.height>256||self.workspace_textures.is_some()||self.generator_sources.is_some()||self.preview_mapping.is_some()||self.sample_size_mm.is_some()){return Err("RW_PBR_OPTICAL_PREVIEW_REQUIRES_SPHERE_HDRI_UNIFORM".into());}
        }
        if self.width<32||self.height<32||self.width>768||self.height>768||
           u64::from(self.width)*u64::from(self.height)>768*768||
           !matches!(self.shape.as_str(),"sphere"|"box"|"cylinder"|"plane"|"slab"|"relay")||
           self.preview_mapping.as_deref().is_some_and(|m|!matches!(m,"single"|"repeat"))||
           self.sample_size_mm.is_some_and(|n|!bounded(n,1.,10000.))||
           !matches!(self.lighting.mode.as_str(),"HDRI"|"STUDIO"|"STUDIO_HDRI"|"LIGHTS")||
           !self.angle.is_finite()||self.angle.abs()>1000.||
           !self.pitch.is_finite()||self.pitch.abs()>1.41||
           !bounded(self.zoom,0.35,2.8)||
           !self.base_color_linear.iter().all(|v|bounded(*v,0.,1.))||
           !bounded(self.metallic,0.,1.)||!bounded(self.roughness,0.04,1.)||
           !bounded(self.clearcoat,0.,1.)||!bounded(self.emission_strength,0.,16.)||
           self.emission_color_linear.is_some_and(|c|!c.iter().all(|v|bounded(*v,0.,1.)))||
           !bounded(self.lighting.exposure,0.25,4.)||
           !bounded(self.lighting.ambient,0.,2.)||
           !bounded(self.lighting.environment,0.,3.)||
           !bounded(self.lighting.environment_rotation_deg,0.,360.)||
           (!self.lighting.environment_asset_id.is_empty() &&
            (self.lighting.environment_asset_id.len()!=21 ||
             !self.lighting.environment_asset_id.starts_with("rwib_") ||
             !self.lighting.environment_asset_id[5..].bytes().all(|v|v.is_ascii_hexdigit())))||
           !bounded(self.lighting.key,0.,8.)||!bounded(self.lighting.fill,0.,8.)||
           !bounded(self.lighting.rim,0.,8.){
            return Err("RW08_MP_INPUT_INVALID".into());
        }
        Ok(())
    }
}
fn bounded(v:f32,lo:f32,hi:f32)->bool{v.is_finite()&&v>=lo&&v<=hi}

// Explicitly bounded data encoding, no new dependency or binary-wire change.
fn base64_rgba(bytes:&[u8])->String{
    const TABLE:&[u8;64]=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result=String::with_capacity((bytes.len()+2)/3*4);
    for group in bytes.chunks(3){
        let n=(u32::from(group[0])<<16)|
          (u32::from(*group.get(1).unwrap_or(&0))<<8)|
          u32::from(*group.get(2).unwrap_or(&0));
        result.push(TABLE[((n>>18)&63) as usize] as char);
        result.push(TABLE[((n>>12)&63) as usize] as char);
        result.push(if group.len()>1{TABLE[((n>>6)&63) as usize] as char}else{'='});
        result.push(if group.len()>2{TABLE[(n&63) as usize] as char}else{'='});
    }
    result
}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct MaterialPreviewFrame {
    contract:&'static str,width:u32,height:u32,rgba_base64:String,
    #[serde(skip_serializing_if="Option::is_none")] compiled_texture:Option<PublishedPreviewReceipt>,
    #[serde(skip_serializing_if="Option::is_none")] texture_profile:Option<&'static str>,
    #[serde(skip_serializing_if="Option::is_none")] source_representation:Option<&'static str>,
    #[serde(skip_serializing_if="Option::is_none")] performance:Option<PreviewPerformance>,
}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
struct PreviewPerformance {draw_readback_ms:f64,encode_ms:f64,prepared_hit:Option<bool>,prepare_ms:Option<f64>}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
struct PublishedPreviewReceipt {profile:&'static str,cache_status:&'static str,compile_key:String,payload_sha256:String,payload_bytes:usize,mip_count:usize,elapsed_ms:f64}
fn actual_profile(p:&crate::material_workspace_compiled::CompiledWorkspaceMaterial)->Option<&'static str>{
    let first=p.images.first()?.request().profile;
    if p.images.iter().any(|a|a.request().profile!=first){Some("MIXED")}else{crate::material_workspace_compiled::profile_label(first).ok()}
}
fn cache_label(s:CacheStatus)->&'static str{match s{CacheStatus::Hit=>"HIT",CacheStatus::CompiledPublished=>"PUBLISHED",CacheStatus::CompiledReused=>"REUSED"}}
fn hex(h:&[u8;32])->String{h.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("")}
#[cfg(test)]
fn receipt(o:&CompileOutput,profile:PublishedPreviewProfile)->PublishedPreviewReceipt{
    let d=o.artifact.descriptor();PublishedPreviewReceipt{profile:match profile{PublishedPreviewProfile::High=>"HIGH",PublishedPreviewProfile::Balanced=>"BALANCED"},cache_status:match o.status{CacheStatus::Hit=>"HIT",CacheStatus::CompiledPublished=>"PUBLISHED",CacheStatus::CompiledReused=>"REUSED"},compile_key:hex(&d.compile_key),payload_sha256:hex(&d.payload_sha256),payload_bytes:o.artifact.payload().len(),mip_count:d.mips.len(),elapsed_ms:o.elapsed.as_secs_f64()*1000.0}
}
/// Foreground Base Color audition, same runtime profile and source preparation as Texture Viewer.
#[tauri::command]
pub async fn rw08_material_preview_workspace_frame(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,mut input:MaterialPreviewInput,reference:crate::material_workspace_texture::WorkspaceTextureRef)->Result<MaterialPreviewFrame,String>{
    crate::procedural_texture_preview::editor(&window)?;input.validate()?;
    if input.optical_profile.is_some()||input.generator_sources.is_some()||input.workspace_textures.is_some()||input.composition_preview.is_some()||!matches!(input.request_class,PreviewRequestClass::Interactive){return Err("RW_TX_PUBLISHED_PREVIEW_MIXED_OR_BACKGROUND".into());}
    #[cfg(not(all(windows,feature="native-composition-wry")))]{let _=(app,session,reference,input);Err("RW08_MP_NATIVE_PROVIDER_UNAVAILABLE".into())}
    #[cfg(all(windows,feature="native-composition-wry"))]{
        if !crate::rw_gpu_editor_adapter::review_requested(){return Err("RW08_MP_REVIEW_NOT_ENABLED".into());}
        let lease=crate::material_gpu_admission::admission().preview(false)?;
        let client=session.production_connection()?;
        let root=app.path().app_local_data_dir().map_err(|e|format!("RW_TX_PREVIEW_LOCAL:{e}"))?.join("compiled_texture_cas").join("v1");
        let selected=if matches!(input.lighting.mode.as_str(),"HDRI"|"STUDIO_HDRI"){crate::rw08_hdri_library::resolve_asset(&app,&input.lighting.environment_asset_id)?}else{None};
        tauri::async_runtime::spawn_blocking(move||{
            let _lease=lease;
            crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
            let start=std::time::Instant::now();
            let key=format!("audition:{}",serde_json::to_string(&(&reference.bundle_key,&reference.output)).map_err(|e|e.to_string())?);
            let (prepared,token,hit)=prepare_resident_source(Some(&client),key,||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
                prepare_texture_bundle(&root,&mut input,&[],&reference.bundle_key,Some(&reference.output),Some("base_color"),Some("rgb"),false,Some(pilot))})?;
            let elapsed=start.elapsed().as_secs_f64()*1000.0;
            let a=prepared.images.first().ok_or("PT_PREVIEW_MISSING")?;
            let d=a.descriptor();
            let telemetry=PublishedPreviewReceipt{profile:crate::material_workspace_compiled::profile_label(a.request().profile)?,cache_status:cache_label(prepared.statuses[0]),compile_key:hex(&d.compile_key),payload_sha256:hex(&d.payload_sha256),payload_bytes:a.payload().len(),mip_count:d.mips.len(),elapsed_ms:elapsed};
            crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
            let mut frame=render_resident_source(input,selected,&prepared,token,hit,start)?;frame.compiled_texture=Some(telemetry);Ok(frame)
        }).await.map_err(|_|"RW08_MP_WORKER_FAILED".to_owned())?
    }
}
/// Explicit editor-only candidate route. Same admission, native module and frame contract.
#[cfg(test)]
pub async fn rw08_material_preview_published_frame(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,input:MaterialPreviewInput,binding:RevisionTextureBinding,profile:PublishedPreviewProfile)->Result<MaterialPreviewFrame,String>{
    crate::procedural_texture_preview::editor(&window)?;
    input.validate()?;
    if input.generator_sources.is_some()||input.workspace_textures.is_some()||input.composition_preview.is_some()||!matches!(input.request_class,PreviewRequestClass::Interactive){return Err("RW_TX_PUBLISHED_PREVIEW_MIXED_OR_BACKGROUND".into());}
    let repeat=published::admit(&binding,profile)?;
    #[cfg(not(all(windows,feature="native-composition-wry")))]{let _=(app,session,repeat);Err("RW08_MP_NATIVE_PROVIDER_UNAVAILABLE".into())}
    #[cfg(all(windows,feature="native-composition-wry"))]{
        if !crate::rw_gpu_editor_adapter::review_requested(){return Err("RW08_MP_REVIEW_NOT_ENABLED".into());}
        let lease=crate::material_gpu_admission::admission().preview(false)?;
        let client=session.production_connection()?;
        let root=app.path().app_local_data_dir().map_err(|e|format!("RW_TX_PREVIEW_LOCAL:{e}"))?.join("compiled_texture_cas").join("v1");
        let selected=if matches!(input.lighting.mode.as_str(),"HDRI"|"STUDIO_HDRI"){crate::rw08_hdri_library::resolve_asset(&app,&input.lighting.environment_asset_id)?}else{None};
        tauri::async_runtime::spawn_blocking(move||{
            let _lease=lease;
            crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
            let provider={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;crate::procedural_texture_registry::resolve_verified_image(pilot,&binding)?};
            let compiler=published::service(&root)?;
            let output=published::compile(&compiler,&provider,&binding,profile)?;
            let records=single_map_records(repeat);
            let budget=rw_kernel_gpu::compiled_material_packet::PacketBudget{image:published::NATIVE_BUDGET,max_total_tight:published::NATIVE_BUDGET.carrier.max_tight,max_total_copy:published::NATIVE_BUDGET.carrier.max_copy};
            let stage=rw_kernel_gpu::compiled_material_packet::TypedMaterialPacket::new(std::slice::from_ref(&output.artifact),&records,budget).map_err(str::to_owned)?;
            crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
            let mut frame=stage.with_host_request(|r|native::render_compiled(input,selected,r))?;
            frame.compiled_texture=Some(receipt(&output,profile));Ok(frame)
        }).await.map_err(|_|"RW08_MP_WORKER_FAILED".to_owned())?
    }
}
#[cfg(all(windows,feature="native-composition-wry"))]
fn assigned_preview(app:&tauri::AppHandle,input:MaterialPreviewInput,asset:Option<std::path::PathBuf>,graph:&crate::material_composition_host::Preview,root:&std::path::Path,start:std::time::Instant)->Result<MaterialPreviewFrame,String>{
 if input.optical_profile.is_some(){return Err("RW08_MP_GAS_OPTICAL_SCOPE".into());}
 let document=app.state::<Mutex<crate::editor_document::DocumentState>>();
 let (revision,plan)={let doc=document.lock().map_err(|_|"RW08_MP_GAS_DOCUMENT_LOCK")?;let revision=doc.data.document.revision;
  (revision,crate::editor_document::material_geometry::capture_photometric_scene(&doc,revision,&graph.project)?)};
 let owner=plan.owners().iter().position(|v|v.as_deref()==Some(graph.material_id.as_str())).ok_or("MAT_PREVIEW_REQUIRES_ASSIGNED_SCENE_GEOMETRY")? as u32;
 let lighting=serde_json::from_value(serde_json::json!({"mode":input.lighting.mode,"exposure":input.lighting.exposure,"ambient":input.lighting.ambient,"environment":input.lighting.environment,"key":input.lighting.key,"fill":input.lighting.fill,"rim":input.lighting.rim})).map_err(|_|"RW08_MP_GAS_LIGHTING")?;
 let mut appearance=crate::material_composition_host::assigned_preview_appearance(&graph.project,&plan,lighting)?;
 let service=crate::material_published_preview::service(root)?;
 let session=app.state::<crate::rw_pilot_session::PilotSessionState>();let client=session.production_connection()?;
 let (context,resolved)={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;crate::material_composition_host::prepare_context_scene(&graph.project,&plan,lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?,&service)?.ok_or("MAT_PREVIEW_REQUIRES_ASSIGNED_SCENE_GEOMETRY")?};
 resolved.apply(&mut appearance)?;
 let fresh=||->Result<(),String>{if document.lock().map_err(|_|"RW08_MP_GAS_DOCUMENT_LOCK")?.data.document.revision!=revision{return Err("RW08_MP_GAS_STALE_DOCUMENT".into());}Ok(())};
 fresh()?;crate::rw_gpu_editor_adapter::managed::material_preview_final_check(app)?;
 let prepare_ms=start.elapsed().as_secs_f64()*1000.;
 let mut frame=context.with_pinned_candidate_request(|packet,gas,pinned|{
  crate::rw_gpu_editor_adapter::with_assigned_preview_draw(pinned,&appearance,input.width,input.height,|records,uv_uids,instances,meshes|native::render_assigned(input,asset,packet,gas,records,uv_uids,instances,meshes,owner))?
 }).map_err(|e|format!("MAT_GRAPH_CONTEXT_PACKET: {e:?}"))??;
 fresh()?;if let Some(p)=frame.performance.as_mut(){p.prepared_hit=Some(false);p.prepare_ms=Some(prepare_ms);}Ok(frame)
}
#[tauri::command]
pub async fn rw08_material_preview_frame(app:tauri::AppHandle,input:MaterialPreviewInput)->Result<MaterialPreviewFrame,String>{
    input.validate()?;
    #[cfg(not(all(windows,feature="native-composition-wry")))]{let _=&app;
        let _=input;Err("RW08_MP_NATIVE_PROVIDER_UNAVAILABLE".into())
    }
    #[cfg(all(windows,feature="native-composition-wry"))]{
        if !crate::rw_gpu_editor_adapter::review_requested(){return Err("RW08_MP_REVIEW_NOT_ENABLED".into());}
        // Admission before asset lookup, texture decode and blocking worker creation.
        let lease=crate::material_gpu_admission::admission().preview(matches!(input.request_class,PreviewRequestClass::Thumbnail))?;
        let selected=if matches!(input.lighting.mode.as_str(),"HDRI"|"STUDIO_HDRI"){
            crate::rw08_hdri_library::resolve_asset(
                &app,&input.lighting.environment_asset_id)?
        }else{None};
        tauri::async_runtime::spawn_blocking(move||{
            let _lease=lease;
            crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
            let mut input=input;
            if let Some(graph)=input.composition_preview.take(){
                let authored=graph.project["userMaterials"].as_array().into_iter().flatten().find(|m|m["id"].as_str()==Some(graph.material_id.as_str())).and_then(|m|m.get("opticalProfile"));
                if authored!=input.optical_profile.as_ref(){return Err("RW_PBR_PREVIEW_PROFILE_MISMATCH".into());}
                if input.generator_sources.is_some()||input.workspace_textures.is_some()||input.preview_mapping.is_some()||input.sample_size_mm.is_some()||!matches!(input.request_class,PreviewRequestClass::Interactive){return Err("MAT_GRAPH_PREVIEW_SCOPE".into());}
                let session=app.state::<crate::rw_pilot_session::PilotSessionState>();let client=session.production_connection()?;
                let root=app.path().app_local_data_dir().map_err(|e|e.to_string())?.join("compiled_texture_cas").join("v1");
                // Reuse only an admitted exact composition snapshot in the current Pilot session.
                // The global preview admission lease keeps this one-entry cache serialized.
                *PROCEDURAL_DRAFT.lock().map_err(|_|"PT_WORKER_FAILED")?=None;
                let start=std::time::Instant::now();
                let ordinary={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;
                    let mut cache=GRAPH_PREVIEW.lock().map_err(|_|"PT_WORKER_FAILED")?;
                    crate::live_generator_runtime::prepare_cached_graph_preview(cache.get_or_insert_with(Default::default),lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?,crate::live_generator_runtime::GraphPreviewRequest::Composition(&graph),&root,next_preview_token)};
                let (prepared,hit)=match ordinary{Ok(value)=>value,Err(e) if e=="MAT_PREVIEW_REQUIRES_ASSIGNED_SCENE_GEOMETRY"=>return assigned_preview(&app,input,selected,&graph,&root,start),Err(e)=>return Err(e)};
                let resolved=prepared.properties.as_ref().ok_or("MAT_GRAPH_PREVIEW_PACKET")?;
                input.set_native_material(resolved.clone())?;crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
                let prepare_ms=start.elapsed().as_secs_f64()*1000.0;
                let mut frame=if let Some(scene)=prepared.packet.as_ref(){let packet=scene.resident_preview_packet()?;packet.with_host_request(|r|native::render_resident(input,selected,r,prepared.token))?}else{native::render(input,selected)?};
                if let Some(p)=frame.performance.as_mut(){p.prepared_hit=Some(hit);p.prepare_ms=Some(prepare_ms);}
                return Ok(frame);
            }
            if let Some(live)=input.generator_sources.as_ref(){
                // Scene material preview uses the same metric chart as the scene.
                // RC305 authored sample mapping is a distinct Library/Construction route.
                if input.preview_mapping.is_some(){return Err("USS_PREVIEW_MAPPING_SCOPE".into());}
                let owners=live.connections.iter().map(|c|c.material_id.as_str()).collect::<std::collections::BTreeSet<_>>();
                if owners.len()!=1{return Err("USS_PREVIEW_OWNER".into());}
                let owner_rows=owners.iter().map(|id|Some(*id)).collect::<Vec<_>>();
                let session=app.state::<crate::rw_pilot_session::PilotSessionState>();let client=session.production_connection()?;
                let root=app.path().app_local_data_dir().map_err(|e|format!("USS_RUNTIME_LOCAL:{e}"))?.join("compiled_texture_cas").join("v1");
                // Interactive PARAMETERS preview owns one sealed packet. Thumbnail
                // work must never replace that CPU entry with another material.
                if matches!(input.request_class,PreviewRequestClass::Interactive){
                    *PROCEDURAL_DRAFT.lock().map_err(|_|"PT_WORKER_FAILED")?=None;
                    let start=std::time::Instant::now();
                    let (prepared,hit)={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
                        let mut cache=GRAPH_PREVIEW.lock().map_err(|_|"PT_WORKER_FAILED")?;
                        crate::live_generator_runtime::prepare_cached_graph_preview(cache.get_or_insert_with(Default::default),pilot,crate::live_generator_runtime::GraphPreviewRequest::Live{sources:live,drafts:input.workspace_textures.as_ref(),users:&owners,owners:&owner_rows},&root,next_preview_token)?};
                    crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
                    let scene=prepared.packet.as_ref().ok_or("USS_PREVIEW_NO_MAPS")?;
                    input.apply_prepared_uniforms(scene)?;
                    let prepare_ms=start.elapsed().as_secs_f64()*1000.0;
                    let mut frame=if scene.has_gpu_packet(){let packet=scene.resident_preview_packet()?;packet.with_host_request(|r|native::render_resident(input,selected,r,prepared.token))?}else{native::render(input,selected)?};
                    if let Some(p)=frame.performance.as_mut(){p.prepared_hit=Some(hit);p.prepare_ms=Some(prepare_ms);}
                    return Ok(frame);
                }
                let compiler=published::service(&root)?;
                let prepared={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
                    crate::live_generator_runtime::prepare_combined(&compiler,pilot,live,input.workspace_textures.as_ref(),&owners,&owner_rows)?.ok_or("USS_PREVIEW_NO_MAPS")?};
                crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
                input.apply_prepared_uniforms(&prepared)?;return if prepared.has_gpu_packet(){let packet=prepared.packet()?;packet.with_host_request(|r|native::render_compiled(input,selected,r))}else{native::render(input,selected)};
            }
            if let Some(d)=input.workspace_textures.as_ref(){
                let session=app.state::<crate::rw_pilot_session::PilotSessionState>();
                let client=if d.assets.iter().any(|a|a.workspace_source.is_some()){Some(session.production_connection()?)}else{None};
                let root=app.path().app_local_data_dir().map_err(|e|format!("RW_TX_PREVIEW_LOCAL:{e}"))?.join("compiled_texture_cas").join("v1");
                let prepare=||{let compiler=published::service(&root)?;let mut lock=client.as_ref().ok_or("PT_WORKSPACE_SESSION_REQUIRED")?.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;
                    let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
                    crate::material_workspace_compiled::prepare_project_preview(&compiler,d,pilot)};
                if matches!(input.request_class,PreviewRequestClass::Interactive){
                    if d.assets.is_empty()||d.assets.len()>6||d.bindings.is_empty()||d.bindings.len()>6||d.assets.iter().any(|a|a.data_base64.is_some()){return Err("RW_TX_MATERIAL_PREVIEW_COUNT".into());}
                    let start=std::time::Instant::now();let key=format!("static:{}",serde_json::to_string(d).map_err(|e|e.to_string())?);
                    let (prepared,token,hit)=prepare_resident_source(client.as_ref(),key,prepare)?;
                    crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
                    return render_resident_source(input,selected,&prepared,token,hit,start);
                }
                let prepared=prepare()?;
                crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
                let packet=prepared.packet()?;
                let mut frame=packet.with_host_request(|r|native::render_compiled(input,selected,r))?;frame.texture_profile=actual_profile(&prepared);return Ok(frame);
            }
            native::render(input,selected)
        })
            .await.map_err(|_|"RW08_MP_WORKER_FAILED".to_string())?
    }
}
#[tauri::command]
pub async fn rw08_material_preview_close()->Result<(),String>{
    #[cfg(all(windows,feature="native-composition-wry"))]{
        let lease=crate::material_gpu_admission::admission().preview(false)?;
        tauri::async_runtime::spawn_blocking(move||{let _lease=lease;*GRAPH_PREVIEW.lock().map_err(|_|"PT_WORKER_FAILED")?=None;*PROCEDURAL_DRAFT.lock().map_err(|_|"PT_WORKER_FAILED")?=None;native::close()})
            .await.map_err(|_|"RW08_MP_WORKER_FAILED".to_string())?
    }
    #[cfg(not(all(windows,feature="native-composition-wry")))]{Ok(())}
}
#[cfg(all(windows,feature="native-composition-wry"))]
mod native {
 use super::*;
 use std::{ffi::{c_void,c_char},mem,os::windows::ffi::OsStrExt};
 use rw_kernel_gpu::compiled_material_packet::MaterialPacketRequest;
 #[link(name="kernel32")]
 unsafe extern "system" {
    fn LoadLibraryW(path:*const u16)->*mut c_void;
    fn GetProcAddress(handle:*mut c_void,name:*const c_char)->*mut c_void;
    fn FreeLibrary(handle:*mut c_void)->i32;
 }
 #[repr(C)]
 struct Request {
    size:u32,abi_version:u32,shape:u32,width:u32,height:u32,lighting_mode:u32,
    angle:f32,pitch:f32,zoom:f32,base_color_linear:[f32;3],
    metallic:f32,roughness:f32,clearcoat:f32,exposure:f32,
    ambient:f32,environment:f32,key:f32,fill:f32,rim:f32,
    emission_strength:f32,emission_rgb:[f32;3],emission_enabled:u32,
 }
 #[repr(C)]
 struct ResultInfo {
    size:u32,abi_version:u32,status:i32,width:u32,height:u32,byte_count:u32,
    diagnostic:[u8;128],
 }
 type CompiledRender=unsafe extern "C" fn(*const u16,*const Request,f32,*mut u8,u64,*mut ResultInfo,*const MaterialPacketRequest)->i32;
 type ResidentRender=unsafe extern "C" fn(*const u16,*const Request,f32,*mut u8,u64,*mut ResultInfo,*const MaterialPacketRequest,u64,u32)->i32;
 type SizedRender=unsafe extern "C" fn(*const u16,*const Request,f32,*mut u8,u64,*mut ResultInfo,*const MaterialPacketRequest,u64,u32,f32)->i32;
 type OpticalRender=unsafe extern "C" fn(*const u16,*const Request,f32,*mut u8,u64,*mut ResultInfo,*const rw_material_system::property_transport::UniformRow)->i32;
 type OpticalIndexedRender=unsafe extern "C" fn(*const u16,*const Request,f32,*mut u8,u64,*mut ResultInfo,*const rw_material_system::property_transport::UniformRow,*const MaterialPacketRequest)->i32;
 type Close=unsafe extern "C" fn()->i32;
 type SetAsset=unsafe extern "C" fn(*const u16)->i32;
 struct Module {handle:*mut c_void,compiled:CompiledRender,resident:ResidentRender,sized:SizedRender,optical:OpticalRender,optical_indexed:OpticalIndexedRender,set_asset:SetAsset,close:Close}
 // Every call and unload is serialised behind the same Mutex.
 unsafe impl Send for Module {}
 impl Drop for Module {
    fn drop(&mut self){unsafe{FreeLibrary(self.handle);}}
 }
 static MODULE:OnceLock<Mutex<Option<Module>>>=OnceLock::new();
 fn stored()->&'static Mutex<Option<Module>>{MODULE.get_or_init(||Mutex::new(None))}
 fn load()->Result<Module,String>{
    let dir=std::env::current_exe().map_err(|_|"RW08_MP_EXE_UNAVAILABLE")?
        .parent().ok_or("RW08_MP_EXE_PARENT")?.to_path_buf();
    let dll=dir.join("rw08_viewport_host.dll");
    if !dll.is_file(){return Err("RW08_MP_HOST_MISSING".into());}
    let wide:Vec<u16>=dll.as_os_str().encode_wide().chain([0]).collect();
    let handle=unsafe{LoadLibraryW(wide.as_ptr())};
    if handle.is_null(){return Err("RW08_MP_HOST_LOAD_FAILED".into());}
    unsafe fn symbol<T:Copy>(handle:*mut c_void,name:&'static [u8])->Result<T,String>{
        let ptr=GetProcAddress(handle,name.as_ptr().cast::<c_char>());
        if ptr.is_null(){return Err("RW08_MP_EXPORT_NOT_FOUND".into());}
        Ok(mem::transmute_copy::<*mut c_void,T>(&ptr))
    }
    let funcs=unsafe{(
        symbol::<CompiledRender>(handle,b"rw08_host_material_preview_compiled_v1\0"),
        symbol::<ResidentRender>(handle,b"rw08_host_material_preview_resident_v1\0"),
        symbol::<SizedRender>(handle,b"rw08_host_material_preview_sized_v1\0"),
        symbol::<OpticalRender>(handle,b"rw08_host_material_preview_optical_v1\0"),
        symbol::<OpticalIndexedRender>(handle,b"rw08_host_material_preview_optical_indexed_v1\0"),
        symbol::<SetAsset>(handle,b"rw08_host_material_preview_asset_v1\0"),
        symbol::<Close>(handle,b"rw08_host_material_preview_close_v1\0"),
    )};
    match funcs{
        (Ok(compiled),Ok(resident),Ok(sized),Ok(optical),Ok(optical_indexed),Ok(set_asset),Ok(close))=>Ok(Module{handle,compiled,resident,sized,optical,optical_indexed,set_asset,close}),
        _=>{unsafe{FreeLibrary(handle)};Err("RW08_MP_SYMBOL_MISSING".into())}
    }
 }
 fn diagnostic(bytes:&[u8;128])->String{
    String::from_utf8_lossy(&bytes[..bytes.iter().position(|x|*x==0).unwrap_or(128)]).into_owned()
 }
 pub(super) fn render(input:MaterialPreviewInput,asset:Option<std::path::PathBuf>)->Result<MaterialPreviewFrame,String>{
    if let Some(profile)=input.optical_profile.as_ref().filter(|p|p["contract"].as_str()==Some(rw_material_system::smart_bundle::SURFACE_CONTRACT)){
        let scene=crate::material_workspace_compiled::complete_indexed_owners(None,&[Some(profile)])?.ok_or("RW_TX_PROPERTY_BINDING_MISSING")?;
        scene.verify_optical_owner(0,profile)?;
        return scene.packet()?.with_host_request(|r|render_impl(input,asset,Some(r),0));
    }
    render_impl(input,asset,None,0)
 }
 pub(super) fn render_compiled(input:MaterialPreviewInput,asset:Option<std::path::PathBuf>,compiled:&MaterialPacketRequest)->Result<MaterialPreviewFrame,String>{render_impl(input,asset,Some(compiled),0)}
 pub(super) fn render_resident(input:MaterialPreviewInput,asset:Option<std::path::PathBuf>,compiled:&MaterialPacketRequest,token:u64)->Result<MaterialPreviewFrame,String>{
    // Optical preview has its own synchronous RAW107 scene revision, not the
    // ordinary raster residency token. Keep the actual indexed packet.
    let token=if input.optical_profile.is_some(){0}else{token};render_impl(input,asset,Some(compiled),token)
 }
 fn render_impl(input:MaterialPreviewInput,asset:Option<std::path::PathBuf>,compiled:Option<&MaterialPacketRequest>,token:u64)->Result<MaterialPreviewFrame,String>{
    if compiled.is_none()&&input.preview_mapping.is_some(){return Err("RW08_MP_SAMPLE_REQUIRES_TEXTURE".into());}
    let optical=if let Some(profile)=&input.optical_profile{
       if token!=0||compiled.is_some_and(|p|p.image_count!=0||!p.execution.is_null()||p.indexed.is_null()||p.indexed_size==0||p.instance_count!=1){return Err("RW_PBR_OPTICAL_PREVIEW_REQUIRES_UNIFORM".into());}
       let b=rw_material_system::property_transport::authored_bundle(profile).map_err(|e|format!("{}:{}",e.code,e.message))?;
       Some(rw_material_system::property_transport::UniformRow::encode(&b).map_err(|e|format!("{}:{}",e.code,e.message))?)
    }else{None};
    let mut guard=stored().lock().map_err(|_|"RW08_MP_LOCK_POISONED")?;
    if guard.is_none(){*guard=Some(load()?);}
    let module=guard.as_ref().ok_or("RW08_MP_HOST_UNAVAILABLE")?;
    let wide_asset=asset.as_ref().map(|p|p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>());
    let asset_ptr=wide_asset.as_ref().map_or(std::ptr::null(),|p|p.as_ptr());
    if unsafe{(module.set_asset)(asset_ptr)}!=0{
        return Err("RW08_MP_HDRI_ASSET_HOT_SWAP_FAILED".into());
    }
    let path=std::env::current_exe().map_err(|_|"RW08_MP_EXE_UNAVAILABLE")?
       .parent().ok_or("RW08_MP_EXE_PARENT")?.join("rw08_shaders");
    if !path.is_dir(){return Err("RW08_MP_SHADER_DIRECTORY_MISSING".into());}
    let wide:Vec<u16>=path.as_os_str().encode_wide().chain([0]).collect();
    let request=Request{
        size:mem::size_of::<Request>() as u32,abi_version:0x00080511,
        shape:match input.shape.as_str(){"sphere"=>1,"box"=>2,"cylinder"=>3,"plane"=>4,"slab"=>5,"relay"=>6,_=>unreachable!()},
        width:input.width,height:input.height,
        lighting_mode:match input.lighting.mode.as_str(){"STUDIO"|"LIGHTS"=>1,"STUDIO_HDRI"=>2,_=>0},
        angle:input.angle,pitch:input.pitch,zoom:input.zoom,
        base_color_linear:input.base_color_linear,metallic:input.metallic,
        roughness:input.roughness,clearcoat:input.clearcoat,
        exposure:input.lighting.exposure,ambient:input.lighting.ambient,
        environment:input.lighting.environment,key:input.lighting.key,
        fill:input.lighting.fill,rim:input.lighting.rim,
        emission_strength:input.emission_strength,emission_rgb:input.emission_color_linear.unwrap_or([0.;3]),emission_enabled:u32::from(input.emission_color_linear.is_some()),
    };
    let mut pixels=vec![0u8;input.width as usize*input.height as usize*4];
    let mut info=ResultInfo{size:mem::size_of::<ResultInfo>() as u32,abi_version:0,
        status:0,width:0,height:0,byte_count:0,diagnostic:[0;128]};
    let mapping=match input.preview_mapping.as_deref(){Some("single")=>1,Some("repeat")=>2,_=>0};
    let draw_start=std::time::Instant::now();
    let code=unsafe{if let Some(row)=&optical{if let Some(packet)=compiled{(module.optical_indexed)(wide.as_ptr(),&request,input.lighting.environment_rotation_deg,pixels.as_mut_ptr(),pixels.len() as u64,&mut info,row,packet)}else{(module.optical)(wide.as_ptr(),&request,input.lighting.environment_rotation_deg,pixels.as_mut_ptr(),pixels.len() as u64,&mut info,row)}}else if let Some(extent)=input.sample_size_mm{(module.sized)(wide.as_ptr(),&request,input.lighting.environment_rotation_deg,pixels.as_mut_ptr(),pixels.len() as u64,&mut info,compiled.map_or(std::ptr::null(),std::ptr::from_ref),token,mapping,extent)}else if token!=0||mapping!=0{(module.resident)(wide.as_ptr(),&request,input.lighting.environment_rotation_deg,pixels.as_mut_ptr(),pixels.len() as u64,&mut info,compiled.map_or(std::ptr::null(),std::ptr::from_ref),token,mapping)}else{(module.compiled)(wide.as_ptr(),&request,input.lighting.environment_rotation_deg,pixels.as_mut_ptr(),pixels.len() as u64,&mut info,compiled.map_or(std::ptr::null(),std::ptr::from_ref))}};
    let draw_ms=draw_start.elapsed().as_secs_f64()*1000.0;
    if code!=0{return Err(format!("RW08_MP_NATIVE_DRAW:{}",diagnostic(&info.diagnostic)));}
    if info.status!=0||info.abi_version!=0x00080510||info.width!=input.width||info.height!=input.height||
       info.byte_count as usize!=pixels.len(){return Err("RW08_MP_RESULT_MISMATCH".into());}
    if optical.is_some()&&diagnostic(&info.diagnostic)!="RW08_MP_OPTICAL_RAW107_RGBA8"{return Err("RW_PBR_OPTICAL_PREVIEW_RECEIPT_MISMATCH".into());}
    if optical.is_none()&&compiled.is_some()&&diagnostic(&info.diagnostic)!="RW08_MP_COMPILED_MATERIAL_RGBA8"{return Err("RW_TX_MATERIAL_PREVIEW_RECEIPT_MISMATCH".into());}
    // Release the native module lock BEFORE base64 encoding a high-DPI frame.
    // Native drawing remains serialized, but payload encoding does not hold
    // back the next thumbnail / interactive request.
    drop(guard);
    let encode_start=std::time::Instant::now();let rgba_base64=base64_rgba(&pixels);
    let encode_ms=encode_start.elapsed().as_secs_f64()*1000.0;
    Ok(MaterialPreviewFrame{contract:"rw.material-preview/0.1",width:input.width,
       height:input.height,rgba_base64,compiled_texture:None,texture_profile:None,source_representation:if optical.is_some(){Some("RAW107_OPTICAL")}else{None},
       performance:if token!=0||mapping!=0{Some(PreviewPerformance{draw_readback_ms:draw_ms,encode_ms,prepared_hit:None,prepare_ms:None})}else{None}})
 }
 pub(super) fn render_assigned(input:MaterialPreviewInput,asset:Option<std::path::PathBuf>,packet:&MaterialPacketRequest,gas:&rw_kernel_gpu::gas_transport::GasBank,records:[*const c_void;5],uv_uids:*const u64,instances:*const *const c_char,meshes:*const *const c_char,owner:u32)->Result<MaterialPreviewFrame,String>{
    type DrawGas=unsafe extern "C" fn(*const u16,*const c_void,*const c_void,*const c_void,*const MaterialPacketRequest,*const u32,usize,*const u8,*const *const c_char,*const *const c_char,*const c_void,*const u64,*const c_void,u32,f32,f32,f32,f32,*mut u8,u64,*mut ResultInfo)->i32;
    let mut guard=stored().lock().map_err(|_|"RW08_MP_LOCK_POISONED")?;
    if guard.is_none(){*guard=Some(load()?);}
    let module=guard.as_ref().ok_or("RW08_MP_HOST_UNAVAILABLE")?;
    let address=unsafe{GetProcAddress(module.handle,b"rw08_host_material_preview_gas_workbench_v1\0".as_ptr().cast())};
    if address.is_null(){return Err("RW_GPU_GAS_CANDIDATE_DLL_REQUIRED".into());}
    let draw=unsafe{mem::transmute_copy::<*mut c_void,DrawGas>(&address)};
    let wide_asset=asset.as_ref().map(|p|p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>());
    if unsafe{(module.set_asset)(wide_asset.as_ref().map_or(std::ptr::null(),|p|p.as_ptr()))}!=0{return Err("RW08_MP_HDRI_ASSET_HOT_SWAP_FAILED".into());}
    let path=std::env::current_exe().map_err(|_|"RW08_MP_EXE_UNAVAILABLE")?.parent().ok_or("RW08_MP_EXE_PARENT")?.join("rw08_shaders");
    if !path.is_dir(){return Err("RW08_MP_SHADER_DIRECTORY_MISSING".into());}
    let wide:Vec<u16>=path.as_os_str().encode_wide().chain([0]).collect();let digest=gas.identity_bytes();
    let mut pixels=vec![0u8;input.width as usize*input.height as usize*4];
    let mut info=ResultInfo{size:mem::size_of::<ResultInfo>() as u32,abi_version:0,status:0,width:0,height:0,byte_count:0,diagnostic:[0;128]};
    let start=std::time::Instant::now();let code=unsafe{draw(wide.as_ptr(),records[0],records[1],records[2],packet,gas.words().as_ptr(),gas.words().len(),digest.as_ptr(),instances,meshes,records[3],uv_uids,records[4],owner,input.angle,input.pitch,input.zoom,input.lighting.environment_rotation_deg,pixels.as_mut_ptr(),pixels.len() as u64,&mut info)};
    let draw_ms=start.elapsed().as_secs_f64()*1000.;
    if code!=0{return Err(format!("RW08_MP_NATIVE_DRAW:{}",diagnostic(&info.diagnostic)));}
    if info.status!=0||info.abi_version!=0x00080510||info.width!=input.width||info.height!=input.height||info.byte_count as usize!=pixels.len()||diagnostic(&info.diagnostic)!="RW08_MP_GAS_ASSIGNED_GEOMETRY_RGBA8"{return Err("RW08_MP_GAS_RESULT_MISMATCH".into());}
    drop(guard);let encode=std::time::Instant::now();let rgba_base64=base64_rgba(&pixels);
    Ok(MaterialPreviewFrame{contract:"rw.material-preview/0.1",width:input.width,height:input.height,rgba_base64,compiled_texture:None,texture_profile:None,source_representation:Some("GAS_ASSIGNED_GEOMETRY"),performance:Some(PreviewPerformance{draw_readback_ms:draw_ms,encode_ms:encode.elapsed().as_secs_f64()*1000.,prepared_hit:None,prepare_ms:None})})
 }
 pub(super) fn close()->Result<(),String>{
    let mut guard=stored().lock().map_err(|_|"RW08_MP_LOCK_POISONED")?;
    if let Some(module)=guard.as_ref(){if unsafe{(module.close)()}!=0{return Err("RW_TX_PREVIEW_CLOSE_DEFERRED".into());}}
    *guard=None;Ok(())
 }
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test]fn base64_encode_lengths_and_padding(){
    assert_eq!(base64_rgba(b""),"");assert_eq!(base64_rgba(b"a"),"YQ==");
    assert_eq!(base64_rgba(b"ab"),"YWI=");assert_eq!(base64_rgba(b"abc"),"YWJj");
 }
 #[test]fn rejects_invalid_preview_input(){
    let sample=MaterialPreviewInput{request_class:PreviewRequestClass::Interactive,width:128,height:128,shape:"sphere".into(),
      angle:0.4,pitch:0.3,zoom:1.,preview_mapping:None,sample_size_mm:None,base_color_linear:[0.4,0.5,0.6],
      metallic:0.,roughness:0.7,clearcoat:0.,emission_strength:0.,emission_color_linear:None,optical_profile:None,generator_sources:None,workspace_textures:None,composition_preview:None,lighting:PreviewLighting{
        mode:"HDRI".into(),exposure:1.,ambient:0.4,environment:1.,key:2.,fill:1.,rim:1.,environment_rotation_deg:0.,environment_asset_id:String::new()}};
    assert!(sample.validate().is_ok());
    let mut relay=sample.clone();relay.shape="relay".into();assert!(relay.validate().is_ok());
    let mut constant=sample.clone();constant.preview_mapping=Some("repeat".into());constant.emission_strength=1.;
    use rw_material_system::material_ir::Constant;
    apply_uniform_pbr_preview(&mut constant,[Some(Constant::Color([0.18,0.4,0.7])),None,Some(Constant::Float(0.35)),None,None,None]).unwrap();
    assert_eq!(constant.base_color_linear,[0.18,0.4,0.7]);assert_eq!(constant.roughness,0.35);assert_eq!(constant.metallic,0.);assert_eq!(constant.emission_strength,0.);assert!(constant.preview_mapping.is_none());
    let mut broken=sample.clone();broken.width=8192;assert!(broken.validate().is_err());
    broken=sample.clone();broken.roughness=f32::NAN;assert!(broken.validate().is_err());
    broken=sample.clone();broken.shape="mesh".into();assert!(broken.validate().is_err());
 }
}

#[cfg(all(windows,feature="native-composition-wry"))]
type PreviewClient=Mutex<Option<rw_pilot_client::PilotClient>>;
#[cfg(all(windows,feature="native-composition-wry"))]
#[derive(Clone)]
enum PreparedPreviewSource { Texture(std::sync::Arc<crate::material_workspace_compiled::CompiledWorkspaceMaterial>), Uniform([Option<rw_material_system::material_ir::Constant>;6]) }
#[cfg(all(windows,feature="native-composition-wry"))]
struct PreparedDraft {owner:Option<std::sync::Weak<PreviewClient>>,request:String,material:PreparedPreviewSource,token:u64}
#[cfg(all(windows,feature="native-composition-wry"))]
static PROCEDURAL_DRAFT:Mutex<Option<PreparedDraft>>=Mutex::new(None);
#[cfg(all(windows,feature="native-composition-wry"))]
static NEXT_PREVIEW_TOKEN:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
#[cfg(all(windows,feature="native-composition-wry"))]
static GRAPH_PREVIEW:Mutex<Option<crate::live_generator_runtime::GraphPreviewCache>>=Mutex::new(None);
#[cfg(all(windows,feature="native-composition-wry"))]
fn next_preview_token()->Result<u64,String>{
    // Checked CAS loop keeps the original fetch_update semantics without requiring
    // the newer try_update API or suppressing the deprecation warning.
    use std::sync::atomic::Ordering::Relaxed;
    let mut current=NEXT_PREVIEW_TOKEN.load(Relaxed);
    loop {
        let next=current.checked_add(1).ok_or("RW08_MP_TOKEN_EXHAUSTED")?;
        match NEXT_PREVIEW_TOKEN.compare_exchange_weak(current,next,Relaxed,Relaxed) {
            Ok(previous)=>return Ok(previous),
            Err(observed)=>current=observed,
        }
    }
}

/// Foreground source preparation is shared by the static, audition, edit and
/// procedural adapters. The session owns exact resources; presentation and
/// camera state are deliberately absent from the source key.
#[cfg(all(windows,feature="native-composition-wry"))]
fn prepare_resident_source(client:Option<&std::sync::Arc<PreviewClient>>,cache_request:String,prepare:impl FnOnce()->Result<crate::material_workspace_compiled::CompiledWorkspaceMaterial,String>)->Result<(std::sync::Arc<crate::material_workspace_compiled::CompiledWorkspaceMaterial>,u64,bool),String>{
    let (source,token,hit)=prepare_resident_source_data(client,cache_request,||prepare().map(|p|PreparedPreviewSource::Texture(std::sync::Arc::new(p))))?;
    match source{PreparedPreviewSource::Texture(p)=>Ok((p,token,hit)),_=>Err("PT_PREVIEW_SOURCE_MISMATCH".into())}
}
#[cfg(all(windows,feature="native-composition-wry"))]
fn prepare_resident_source_data(client:Option<&std::sync::Arc<PreviewClient>>,cache_request:String,prepare:impl FnOnce()->Result<PreparedPreviewSource,String>)->Result<(PreparedPreviewSource,u64,bool),String>{
    use std::sync::Arc;
    *GRAPH_PREVIEW.lock().map_err(|_|"PT_WORKER_FAILED")?=None;
    let mut cache=PROCEDURAL_DRAFT.lock().map_err(|_|"PT_WORKER_FAILED")?;
    let owner=client.map(Arc::downgrade);
    let hit=cache.as_ref().is_some_and(|d|d.request==cache_request&&match(&d.owner,&owner){(None,None)=>true,(Some(a),Some(b))=>a.ptr_eq(b),_=>false});
    if !hit{
        *cache=None;
        let material=prepare()?;
        let token=next_preview_token()?;
        *cache=Some(PreparedDraft{owner,request:cache_request,material,token});
    }
    let d=cache.as_ref().ok_or("PT_PREVIEW_MISSING")?;Ok((d.material.clone(),d.token,hit))
}

#[cfg(all(windows,feature="native-composition-wry"))]
fn render_resident_source(input:MaterialPreviewInput,asset:Option<std::path::PathBuf>,prepared:&crate::material_workspace_compiled::CompiledWorkspaceMaterial,token:u64,hit:bool,start:std::time::Instant)->Result<MaterialPreviewFrame,String>{
    let packet=rw_kernel_gpu::compiled_material_packet::TypedMaterialPacket::new_resident_preview(&prepared.images,&prepared.records,crate::material_workspace_compiled::BUDGET).map_err(str::to_owned)?;
    let prepare_ms=start.elapsed().as_secs_f64()*1000.0;
    let mut frame=packet.with_host_request(|r|native::render_resident(input,asset,r,token))?;
    if let Some(p)=frame.performance.as_mut(){p.prepared_hit=Some(hit);p.prepare_ms=Some(prepare_ms);}
    frame.texture_profile=actual_profile(prepared);Ok(frame)
}

/// Constants are already linear, typed, and admitted by the native plan. Missing
/// semantics retain the existing preview defaults; emission is disabled when absent.
/// A constant has no texture chart, so Single Tile/Repeat cannot change its value.
fn apply_uniform_pbr_preview(input:&mut MaterialPreviewInput,mut values:[Option<rw_material_system::material_ir::Constant>;6])->Result<(),String>{
    use rw_material_system::material_ir::Constant;
    if values[4].is_some_and(|v|v!=Constant::Normal([0.,0.,1.]))||input.sample_size_mm.is_some(){return Err("PT_OUTPUT_TYPE_MISMATCH".into());}
    let mut material=input.native_material();material.emission_color_linear=None;material.emission_strength=if values[5].is_some(){1.}else{0.};
    values[4]=None;crate::material_workspace_compiled::apply_uniform_row(&values,&mut material).map_err(|_|"PT_OUTPUT_TYPE_MISMATCH")?;
    input.preview_mapping=None;input.set_native_material(material)
}

/// T2: live complete procedural material preview. Uses the common packet and
/// existing native preview renderer; draft source is bounded and never saved.
#[tauri::command]
pub async fn rw08_material_preview_procedural_frame(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,mut input:MaterialPreviewInput,request_json:String,graph_recipe_json:Option<String>)->Result<MaterialPreviewFrame,String>{
    crate::procedural_texture_preview::editor(&window)?;input.validate()?;
    if input.generator_sources.is_some()||input.workspace_textures.is_some()||input.composition_preview.is_some()||!matches!(input.request_class,PreviewRequestClass::Interactive)||request_json.len()>32768||graph_recipe_json.as_ref().is_some_and(|s|s.len()>1024*1024){return Err("PT_PREVIEW_SCOPE".into());}
    #[cfg(not(all(windows,feature="native-composition-wry")))]{let _=(app,session,input,request_json,graph_recipe_json);Err("RW08_MP_NATIVE_PROVIDER_UNAVAILABLE".into())}
    #[cfg(all(windows,feature="native-composition-wry"))]{
        let request=rw_texture_engine::parse_builtin_preview(&request_json).map_err(|e|e.to_string())?;
        let client=if graph_recipe_json.is_some()||request.recipe_id.starts_with("custom_"){Some(session.production_connection()?)}else{None};
        let cache_request=match graph_recipe_json.as_ref(){Some(s)=>format!("graph:{}:{}",request_json.len(),request_json)+s,None=>request_json.clone()};
        if !crate::rw_gpu_editor_adapter::review_requested(){return Err("RW08_MP_REVIEW_NOT_ENABLED".into());}
        let lease=crate::material_gpu_admission::admission().preview(false)?;
        let root=app.path().app_local_data_dir().map_err(|e|format!("RW_TX_PREVIEW_LOCAL:{e}"))?.join("compiled_texture_cas").join("v1");
        let cache_dir=crate::preview_disk_cache::root(&app,crate::preview_disk_cache::Kind::Pbr);
        let selected=if matches!(input.lighting.mode.as_str(),"HDRI"|"STUDIO_HDRI"){crate::rw08_hdri_library::resolve_asset(&app,&input.lighting.environment_asset_id)?}else{None};
        tauri::async_runtime::spawn_blocking(move||{
            let _lease=lease;
            crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
            let start=std::time::Instant::now();
            // Explicit physical sample sizing still uses the existing sized texture route.
            let allow_uniform=input.sample_size_mm.is_none();
            let (prepared,token,hit)=prepare_resident_source_data(client.as_ref(),format!("procedural:{allow_uniform}:{cache_request}"),||{
                let bytes=if let Some(source)=graph_recipe_json.as_deref(){match crate::texture_graph::transient_graph_bundle(client.as_ref().ok_or("PT_PREVIEW_SCOPE")?,source,&request,cache_dir.as_deref(),allow_uniform)?{
                    crate::texture_graph::GraphPbrSource::Uniform(values)=>return Ok(PreparedPreviewSource::Uniform(values)),
                    crate::texture_graph::GraphPbrSource::Bundle(bytes)=>bytes,
                }}else if let Some(c)=client.as_ref(){crate::texture_recipe_catalog::transient_recipe_bundle(c,&request,cache_dir.as_deref())?}else{crate::procedural_texture_production::transient_preview_bundle(&request_json,cache_dir.as_deref())?};
                let key=crate::procedural_texture_production::hash(&bytes)[7..].to_owned();
                prepare_texture_bundle(&root,&mut input,&bytes,&key,None,None,None,true,None).map(|p|PreparedPreviewSource::Texture(std::sync::Arc::new(p)))
            })?;
            crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
            match prepared{
                PreparedPreviewSource::Uniform(values)=>{
                    apply_uniform_pbr_preview(&mut input,values)?;
                    let mut frame=native::render(input,selected)?;
                    frame.source_representation=Some("Uniform");
                    Ok(frame)
                },
                PreparedPreviewSource::Texture(prepared)=>{
                    if prepared.records[0].slots[5].image_index==u32::MAX{input.emission_strength=0.0;input.emission_color_linear=None;}
                    render_resident_source(input,selected,&prepared,token,hit,start)
                },
            }
        }).await.map_err(|_|"RW08_MP_WORKER_FAILED".to_owned())?
    }
}

/// Common texture-viewer preparation. The selected output may be explicitly
/// interpreted as an admitted material slot; complete sets use declared semantics.
#[cfg(all(windows,feature="native-composition-wry"))]
fn prepare_texture_bundle(root:&std::path::Path,input:&mut MaterialPreviewInput,bytes:&[u8],key:&str,output:Option<&str>,slot:Option<&str>,channels:Option<&str>,neutral:bool,mut project:Option<&mut rw_pilot_client::PilotClient>)->Result<crate::material_workspace_compiled::CompiledWorkspaceMaterial,String>{
    use rw_material_system::project_textures::ProjectTextureBinding;
    let manifest=if let Some(p)=project.as_deref_mut(){crate::material_texture_storage::metadata(p,key)?}else{{let (m,_)=crate::procedural_texture_production::read_bundle(bytes,key)?;m}};
    let slots=if let Some(output)=output{
        let entry=manifest["outputs"].as_array().ok_or("PT_BUNDLE_INVALID")?.iter().find(|e|e["id"].as_str()==Some(output)).ok_or("PT_OUTPUT_MISSING")?;
        let semantic=entry["semantic"].as_str().ok_or("PT_BUNDLE_INVALID")?;
        let (target,lane)=match (slot,channels){
            (Some(s),Some(c))=>(s,c),
            (None,None) if manifest["recipeId"]=="imported"&&manifest["importInput"].is_string()=>(manifest["importInput"].as_str().ok_or("PT_VIEWER_SLOT_INVALID")?,manifest["importChannels"].as_str().ok_or("PT_VIEWER_SLOT_INVALID")?),
            (None,None)=>match semantic{
                "baseColor"|"color"|"colorAlpha"|"importColor"=>("base_color","rgb"),
                "roughness"|"importData"|"data"|"packedData"=>("specular_roughness","r"),
                "metalness"=>("base_metalness","r"),"coat"=>("coat_weight","r"),
                "normalTS"=>("geometry_normal","rgb"),"emissionColor"=>("emission_color","rgb"),
                _=>return Err("PT_VIEWER_NO_PBR_SEMANTIC".into()),
            },_=>return Err("PT_VIEWER_SLOT_INVALID".into()),
        };vec![(output.to_owned(),target.to_owned(),lane.to_owned())]
    }else{
        if slot.is_some()||channels.is_some(){return Err("PT_VIEWER_SLOT_INVALID".into());}
        let slots=if manifest["recipeId"].as_str().is_some_and(crate::texture_graph::is_graph_id){let (slots,_)=crate::material_workspace_texture::set_slots_manifest(&manifest)?;slots}else{crate::material_texture_storage::canonical_slots(&manifest)?};
        if manifest["recipeId"]=="imported"||slots.is_empty(){return Err("PT_SET_NO_SUPPORTED_OUTPUTS".into());}slots
    };
            if neutral&&!slots.iter().any(|(_,slot,_)|slot=="emission_color"){input.emission_strength=0.0;input.emission_color_linear=None;}
            let mut bindings=Vec::new();
            for (output,slot,channels) in slots{
                let reference=crate::material_workspace_texture::WorkspaceTextureRef{bundle_key:key.to_owned(),output};
                let revision=crate::material_texture_storage::binding(&manifest,key,&reference.output,&slot,&channels)?;
                let source=rw_material_system::project_textures::WorkspaceTextureSource{bundle_key:key.to_owned(),output:reference.output,semantic:revision.semantic,encoding:revision.encoding};
                let asset_id=source.asset_id().map_err(|e|e.message)?;
                let repeat=revision.repeat_size_mm;
                // The renderer's admitted physical range is also the assignment range.
                let b=ProjectTextureBinding{material_id:"user:generator-preview".into(),input:slot,asset_id,channels,repeat_mm:repeat[0],repeat_v_mm:if repeat[0]==repeat[1]{None}else{Some(repeat[1])},mapping_set:None,value_transform:None,normal_strength:None,uv_transform:None,address_mode:None};
                bindings.push((source,b));
            }
            let compiler=published::service(root)?;
            let prepared=if let Some(p)=project{crate::material_workspace_compiled::prepare_project(&compiler,&bindings,p)?}else{crate::material_workspace_compiled::prepare(&compiler,&bindings,|requested|if requested==key{Ok(bytes.to_vec())}else{Err("PT_PREVIEW_SOURCE_MISMATCH".into())},||false)?};
    Ok(prepared)
}

/// Viewer of a saved exact source, independent of document and material selection.
#[tauri::command]
pub async fn rw08_texture_viewer_pbr_frame(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,mut input:MaterialPreviewInput,bundle_key:String,output:Option<String>,slot:Option<String>,channels:Option<String>)->Result<MaterialPreviewFrame,String>{
    crate::procedural_texture_preview::editor(&window)?;input.validate()?;
    if input.generator_sources.is_some()||input.workspace_textures.is_some()||input.composition_preview.is_some()||!matches!(input.request_class,PreviewRequestClass::Interactive){return Err("PT_PREVIEW_SCOPE".into());}
    #[cfg(not(all(windows,feature="native-composition-wry")))]{let _=(app,session,input,bundle_key,output,slot,channels);Err("RW08_MP_NATIVE_PROVIDER_UNAVAILABLE".into())}
    #[cfg(all(windows,feature="native-composition-wry"))]{
        if !crate::rw_gpu_editor_adapter::review_requested(){return Err("RW08_MP_REVIEW_NOT_ENABLED".into());}
        let lease=crate::material_gpu_admission::admission().preview(false)?;
        let client=session.production_connection()?;
        let root=app.path().app_local_data_dir().map_err(|e|format!("RW_TX_PREVIEW_LOCAL:{e}"))?.join("compiled_texture_cas").join("v1");
        let selected=if matches!(input.lighting.mode.as_str(),"HDRI"|"STUDIO_HDRI"){crate::rw08_hdri_library::resolve_asset(&app,&input.lighting.environment_asset_id)?}else{None};
        tauri::async_runtime::spawn_blocking(move||{
            let _lease=lease;
            crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
            let start=std::time::Instant::now();let key=format!("saved:{}",serde_json::to_string(&(&bundle_key,&output,&slot,&channels)).map_err(|e|e.to_string())?);
            let (prepared,token,hit)=prepare_resident_source(Some(&client),key,||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
                prepare_texture_bundle(&root,&mut input,&[],&bundle_key,output.as_deref(),slot.as_deref(),channels.as_deref(),true,Some(pilot))})?;
            if prepared.records[0].slots[5].image_index==u32::MAX{input.emission_strength=0.0;input.emission_color_linear=None;}
            crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
            render_resident_source(input,selected,&prepared,token,hit,start)
        }).await.map_err(|_|"RW08_MP_WORKER_FAILED".to_owned())?
    }
}

/// Image Tools PBR uses a bounded exact edit result and a memory-only compiler
/// artifact. Camera motion reuses the most recent packet, never project DDS.
#[tauri::command]
pub async fn rw08_image_edit_pbr_frame(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,mut input:MaterialPreviewInput,key:String,output:String,edit_input:String,edit_channels:String,slot:String,channels:String,operations:Vec<rw_texture_engine::ImageOperation>,draft_id:String)->Result<MaterialPreviewFrame,String>{
    crate::procedural_texture_preview::editor(&window)?;input.validate()?;
    if input.generator_sources.is_some()||input.workspace_textures.is_some()||input.composition_preview.is_some()||!matches!(input.request_class,PreviewRequestClass::Interactive)||draft_id.is_empty()||draft_id.len()>96||operations.is_empty()||operations.len()>rw_texture_engine::MAX_IMAGE_OPERATIONS{return Err("PT_PREVIEW_SCOPE".into());}
    #[cfg(not(all(windows,feature="native-composition-wry")))]{let _=(app,session,input,key,output,edit_input,edit_channels,slot,channels,operations,draft_id);Err("RW08_MP_NATIVE_PROVIDER_UNAVAILABLE".into())}
    #[cfg(all(windows,feature="native-composition-wry"))]{
        if !crate::rw_gpu_editor_adapter::review_requested(){return Err("RW08_MP_REVIEW_NOT_ENABLED".into());}
        let lease=crate::material_gpu_admission::admission().preview(false)?;
        let client=session.production_connection()?;
        let selected=if matches!(input.lighting.mode.as_str(),"HDRI"|"STUDIO_HDRI"){crate::rw08_hdri_library::resolve_asset(&app,&input.lighting.environment_asset_id)?}else{None};
        let signature=serde_json::to_string(&(&key,&output,&edit_input,&edit_channels,&slot,&channels,&operations,&draft_id)).map_err(|e|e.to_string())?;
        tauri::async_runtime::spawn_blocking(move||{
            let _lease=lease;
            crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
            let start=std::time::Instant::now();let (prepared,token,hit)=prepare_resident_source(Some(&client),format!("edit:{signature}"),||{
                    let (_job,cancelled)=crate::procedural_texture_preview::acquire_job(draft_id).map_err(|e|if e=="PT_BUSY"{"RW08_MP_SCHEDULER_DEFERRED".into()}else{e})?;
                    let cancel=||cancelled.load(std::sync::atomic::Ordering::Relaxed);
                    let (draft_key,bytes)={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
                        crate::material_texture_storage::transient_image_edit_bundle(p,&key,&output,&edit_input,&edit_channels,&operations,cancel)?};
                    let compiler=crate::material_texture_storage::service(&app)?;
                    crate::material_workspace_compiled::prepare_image_draft(&compiler,&bytes,&draft_key,&slot,&channels,cancel)
                })?;
            if slot!="emission_color"{input.emission_strength=0.0;input.emission_color_linear=None;}
            crate::rw_gpu_editor_adapter::managed::material_preview_final_check(&app)?;
            render_resident_source(input,selected,&prepared,token,hit,start)
        }).await.map_err(|_|"RW08_MP_WORKER_FAILED".to_owned())?
    }
}
