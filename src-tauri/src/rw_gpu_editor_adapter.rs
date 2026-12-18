//! RC82-S4C editor-owned native viewport state and authoritative scene adapter.
//! RW_KERNEL remains geometry authority; GPU C++ owns the frame lifecycle.
use serde::{Serialize,Deserialize};
use tauri::AppHandle;
#[cfg(all(windows,feature="native-composition-wry"))]
use tauri::Manager;
#[cfg(all(windows,feature="native-composition-wry"))]
use std::sync::Mutex;

pub(crate) fn review_requested()->bool {
    cfg!(all(windows,feature="native-composition-wry")) &&
    (crate::rw_pilot_session::authenticated() ||
     std::env::args_os().any(|s|s.as_os_str()==std::ffi::OsStr::new("--rw08-native-viewport-review")))
}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct Rw08Status {
    contract:&'static str,enabled:bool,compiled:bool,review:bool,
    controller_ready:bool,reason:&'static str,
}
#[tauri::command]
pub fn rw08_viewport_status(app:AppHandle)->Rw08Status {
    let compiled=cfg!(all(windows,feature="native-composition-wry"));
    let requested=review_requested();
    #[cfg(all(windows,feature="native-composition-wry"))]
    let ready=app.state::<crate::rc18_wry_composition::WryCompositionProof>().is_verified();
    #[cfg(not(all(windows,feature="native-composition-wry")))]
    let ready=false;
    let _=&app;
    Rw08Status{contract:"rw.render.viewport-host/0.8",compiled,review:requested,
      controller_ready:ready,enabled:compiled&&requested&&ready,
      reason:if !requested{"NOT_REQUESTED"}else if !compiled{"NOT_COMPILED"}
       else if !ready{"WRY_CONTROLLER_PENDING"}else{"READY"}}
}

// Preserves the existing managed UI state-update wire, not a Frame/ACK gateway.
#[derive(Clone,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Rw08FrameInput {
    width:u32,height:u32,left:f32,top:f32,
    viewport_epoch:u64,
    // Accept the historical UI hint for DTO compatibility; native C++ independently
    // decides overlay-only rendering from dirty scene/effects/camera state.
    #[serde(rename="overlayOnly",default)] _legacy_overlay_only:bool,
    mode:String,
    view_projection:[f32;16],
    // VS4-AA1/B: host-side separate camera/projection epoch evidence. No GPU jitter.
    #[serde(default)] camera_view:Option<[f32;16]>,
    #[serde(default)] camera_projection:Option<[f32;16]>,
    #[serde(default)] camera_cut:bool,
    #[serde(default)] grid:bool,
    #[serde(default)] selection_ids:Vec<String>,
    #[serde(default)] preview_transforms:Vec<crate::editor_document::geometry::NativeTransformPreview>,
    #[serde(default)] preview_geometry:Option<Rw08DirectGeometryPreview>,
    #[serde(default)] gizmo_lines:Vec<Rw08GizmoLine>,
    // II4-M1 is viewer-only metadata. It never changes the kernel document.
    #[serde(default)] appearance:Option<rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance>,
    // S193: managed optical draft, never admissible as a new FINAL source.
    #[serde(default)] material_preview_active:bool,
    // GEN-A: retain legacy transport spelling until versioned GEN-B ingress.
    #[serde(default, rename="generatorSources")] generator_sources:Option<rw_material_system::generator_sources::SceneGeneratorSources>,
    #[serde(default)] workspace_textures:Option<crate::material_workspace_compiled::WorkspacePreviewDrafts>,
    #[serde(default)] composition_project:Option<serde_json::Value>,
    #[serde(default)] composition_required:bool,
    #[serde(default)] camera_position:Option<[f32;3]>,
    #[serde(default)] environment_rotation_deg:f32,
    #[serde(default)] environment_asset_id:String,
    #[serde(default)] effects:Rw08EffectsInput,
    #[serde(default="rw_rt6_default_quality_preset")] rt_quality_preset:String,
    #[serde(default="rw_rt6_default_quality_target")] rt_quality_target_spp:u32,
    #[serde(default="rw_rt6_default_quality_depth")] rt_quality_depth:u32,
    #[serde(default="rw_rt6_default_quality_scale")] rt_quality_scale_percent:u32,
    #[serde(default)] rt_diagnostic_view:u32,
    #[serde(default)] rt_reconstruction:Option<rw_render_contracts::reconstruction::ReconstructionRequest>,
    #[serde(default="rw_rt_default_render_profile")] rt_render_profile:String,
    #[serde(default="rw_geom_default_smooth_angle")] smooth_angle_degrees:f32,

}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Rw08EffectsInput {
    #[serde(default)] aa:bool,
    #[serde(default)] dlaa:bool,
    #[serde(default)] dlss_sr:bool,
    #[serde(default)] ao:bool,
    #[serde(default)] contact:bool,
    #[serde(default)] shadows:bool,
    #[serde(default)] reflections:bool,
    #[serde(default="rw08_reflection_strength")] reflection_strength:f32,
    #[serde(default="rw08_reflection_distance")] reflection_distance:f32,
    #[serde(default="rw08_reflection_roughness")] reflection_roughness:f32,
    #[serde(default="rw08_reflection_quality")] reflection_quality:u32,
    #[serde(default="rw08_default_shadow_strength")] shadow_strength:f32,
    #[serde(default="rw08_default_ao_strength")] ao_strength:f32,
    #[serde(default="rw08_default_ao_radius")] ao_radius:f32,
    #[serde(default="rw08_default_contact_strength")] contact_strength:f32,
}
fn rw_geom_default_smooth_angle()->f32{25.0}
fn rw_rt_default_render_profile()->String{"PROGRESSIVE_RT".into()}
fn rw_rt6_default_quality_preset()->String{"BALANCED".into()}
fn rw_rt6_default_quality_target()->u32{128}
fn rw_rt6_default_quality_depth()->u32{3}
fn rw_rt6_default_quality_scale()->u32{100}
fn rw08_default_ao_strength()->f32{0.55}
fn rw08_default_ao_radius()->f32{8.0}
fn rw08_default_contact_strength()->f32{0.5}
fn rw08_default_shadow_strength()->f32{0.85}
fn rw08_reflection_strength()->f32{0.85}
fn rw08_reflection_distance()->f32{25.}
fn rw08_reflection_roughness()->f32{0.55}
fn rw08_reflection_quality()->u32{32}
impl Default for Rw08EffectsInput {
 fn default()->Self{Self{aa:false,dlaa:false,dlss_sr:false,ao:false,contact:false,shadows:false,shadow_strength:0.85,reflections:false,reflection_strength:0.85,reflection_distance:25.,reflection_roughness:0.55,reflection_quality:32,
 ao_strength:0.55,ao_radius:8.0,contact_strength:0.5}}
}
impl Rw08EffectsInput {
 fn flags(&self,mode:&str)->Result<u32,String>{
  let opaque=matches!(mode,"solid"|"solid-wire"|"solid-feature"|"clay"|"beauty");
  let aa=matches!(mode,"solid"|"solid-wire"|"solid-feature"|"wire"|"x-ray"|"ghost"|"clay"|"beauty");
  let cast=matches!(mode,"solid"|"solid-wire"|"solid-feature"|"beauty");
  let reflection=mode=="beauty";
  if ((self.dlaa||self.dlss_sr)&&(mode!="beauty"||self.aa))||(self.dlaa&&self.dlss_sr)||(!opaque&&(self.ao||self.contact))||(!aa&&self.aa)||(self.shadows&&!cast)||(self.reflections&&!reflection)||
     !self.reflection_strength.is_finite()||self.reflection_strength<0.||self.reflection_strength>1.||
     !self.reflection_distance.is_finite()||self.reflection_distance<0.5||self.reflection_distance>100.||
     !self.reflection_roughness.is_finite()||self.reflection_roughness<0.08||self.reflection_roughness>0.9||
     !matches!(self.reflection_quality,16|32|48|64)||
     !self.ao_strength.is_finite()||self.ao_strength<0.||self.ao_strength>1.||
     !self.ao_radius.is_finite()||self.ao_radius<2.||self.ao_radius>24.||
     !self.contact_strength.is_finite()||self.contact_strength<0.||self.contact_strength>1.||
     !self.shadow_strength.is_finite()||self.shadow_strength<0.||self.shadow_strength>1. {
    return Err("RW08_VS3_EFFECTS_UNSUPPORTED_OR_INVALID".into());
  }
  Ok(u32::from(self.aa)|u32::from(self.ao)<<1|u32::from(self.contact)<<2|u32::from(self.dlaa)<<3|u32::from(self.dlss_sr)<<4)
 }
}
/// One transient primitive-size override. Geometry is evaluated by RW_KERNEL
/// against a read-only authoring snapshot. No Document/History/Resource writes.
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Rw08DirectGeometryPreview {
    object_id:String,parameter_uid:String,base_revision:u64,value:f64,
}
/// Editor-generated strokes derived from the SAME pointer geometry as hit testing.
/// Overlay-only: these are not persisted Document/MESH resources.
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Rw08GizmoLine {
    id:String,start:[f32;3],end:[f32;3],rgba:[f32;4],width_px:f32,
    // Non-breaking adapter hints, NOT changes to the public raster Stroke ABI.
    #[serde(default="rw08_default_overlay_depth_mode")] depth_mode:String,
    #[serde(default="rw08_default_overlay_pickable")] pickable:bool,
}
fn progressive_texture_view(view:u32)->bool{matches!(view,0|105|106|107|158)}
fn rt_texture_view(profile:&str,view:u32)->bool{
    match profile {"PROGRESSIVE_RT"=>progressive_texture_view(view),"INTERACTIVE_RT"=>matches!(view,0|153|154|164|165|166|167|168|169|170|175..=185),_=>false}
}
fn rw08_default_overlay_depth_mode()->String{"ALWAYS".into()}
fn rw08_default_overlay_pickable()->bool{true}
impl Rw08FrameInput {
    fn validate(&self)->Result<u32,String>{
        if self.width<1||self.height<1||self.width>8192||self.height>8192||
          u64::from(self.width)*u64::from(self.height)>16_777_216||
          !self.left.is_finite()||!self.top.is_finite()||
          self.left.abs()>16384.||self.top.abs()>16384.||
          self.viewport_epoch==0||self.view_projection.iter().any(|x|!x.is_finite())||
          self.camera_view.as_ref().is_some_and(|m|m.iter().any(|x|!x.is_finite()))||
          self.camera_projection.as_ref().is_some_and(|m|m.iter().any(|x|!x.is_finite()))||
          self.selection_ids.len()>4096||self.selection_ids.iter().any(|s|s.len()>256||s.is_empty()){
            return Err("RW08_I5_FRAME_INPUT_INVALID".into());
        }
        if self.rt_quality_preset=="CUSTOM" && (!(16..=2048).contains(&self.rt_quality_target_spp)||self.rt_quality_target_spp%16!=0) {
            return Err("RW_RT6_CUSTOM_SPP_INVALID".into());
        }
        if !matches!(self.rt_quality_scale_percent,50|75|100) {
            return Err("RW_RT6_QUALITY_SCALE_INVALID".into());
        }
        if let Some(selection)=&self.rt_reconstruction {
            if self.rt_render_profile!="INTERACTIVE_RT"||self.rt_diagnostic_view!=0 {return Err("RW_RT_RECONSTRUCTION_REQUEST_CONFLICT".into());}
            rw_kernel_gpu::reconstruction::resolve_interactive(selection)?;
        }
        rw_kernel_gpu::reconstruction::validate_legacy_selector(self.rt_diagnostic_view)?;
        if self.rt_diagnostic_view>175 {return Err("RW_RT6_DENOISE_DIAGNOSTIC_VIEW_INVALID".into());}
        if !matches!(self.rt_render_profile.as_str(),"PROGRESSIVE_RT"|"INTERACTIVE_RT") ||
           (self.rt_render_profile=="INTERACTIVE_RT" &&
            !matches!(self.rt_diagnostic_view,0|153|154|155|156|164|165|166|167|168|169|170|171|172|173|174|175)) {
            return Err("RW_RT_UI_PROFILE_UNSUPPORTED_OR_RECONSTRUCTION_INVALID".into());
        }
        if !self.smooth_angle_degrees.is_finite() || self.smooth_angle_degrees<1.0 ||
           self.smooth_angle_degrees>89.0 {return Err("RW_GEOM_SMOOTH_ANGLE_INVALID".into());}
        if !(1..=5).contains(&self.rt_quality_depth) {
            return Err("RW_RT6_QUALITY_DEPTH_INVALID".into());
        }
        if self.preview_transforms.len()>128 || self.gizmo_lines.len()>1024 {
            return Err("RW08_I6_INTERACTION_LIMIT_EXCEEDED".into());
        }
        let mut preview_ids=std::collections::BTreeSet::new();
        for t in &self.preview_transforms {
            if t.id.is_empty()||t.id.len()>256||!preview_ids.insert(&t.id)||
               t.position.iter().chain(t.rotation.iter()).chain(t.scale.iter())
                .any(|v|!v.is_finite()||v.abs()>1e8)||
               t.scale.iter().any(|v|*v<0.0001) {
                return Err("RW08_I6_PREVIEW_INVALID".into());
            }
        }
        if let Some(p)=&self.preview_geometry {
            if p.object_id.is_empty()||p.object_id.len()>256||
               p.parameter_uid.is_empty()||p.parameter_uid.len()>256||
               !p.value.is_finite()||p.value<=0.||p.value>1e8 ||
               !self.preview_transforms.iter().any(|t|t.id==p.object_id) {
                return Err("RW08_I6C_DIRECT_PREVIEW_INVALID".into());
            }
        }
        let mut line_ids=std::collections::BTreeSet::new();
        for line in &self.gizmo_lines {
            if line.id.is_empty()||line.id.len()>256||!line_ids.insert(&line.id)||
               !line.width_px.is_finite()||line.width_px<=0.||line.width_px>12.||
               line.start.iter().chain(line.end.iter()).chain(line.rgba.iter())
                 .any(|v|!v.is_finite())||
               line.rgba.iter().any(|v|*v<0.||*v>1.)||
               !matches!(line.depth_mode.as_str(),"ALWAYS"|"TEST") {
                return Err("RW08_I6_GIZMO_LINE_INVALID".into());
            }
        }
        if matches!(self.mode.as_str(),"beauty"|"beauty-progressive") && self.appearance.is_none() {
            return Err("RW08_II4_BEAUTY_INPUT_REQUIRED".into());
        }
        if self.composition_required&&matches!(self.mode.as_str(),"beauty"|"beauty-progressive")&&self.composition_project.is_none(){return Err("MAT_GRAPH_SCENE_TRANSPORT".into());}
        if let Some(project)=&self.composition_project{
            let view=match &self.rt_reconstruction{Some(selection)=>rw_kernel_gpu::reconstruction::resolve_interactive(selection)?,None=>self.rt_diagnostic_view};
            if !self.composition_required||self.appearance.is_none()||self.workspace_textures.is_some()||self.generator_sources.is_some()||project.to_string().len()>1536*1024||!(self.mode=="beauty"||(self.mode=="beauty-progressive"&&rt_texture_view(&self.rt_render_profile,view))){return Err("MAT_GRAPH_SCENE_TRANSPORT".into());}
        }
        if self.generator_sources.is_some(){
            let view=match &self.rt_reconstruction{Some(selection)=>rw_kernel_gpu::reconstruction::resolve_interactive(selection)?,None=>self.rt_diagnostic_view};
            if self.appearance.is_none()||!(self.mode=="beauty"||(self.mode=="beauty-progressive"&&rt_texture_view(&self.rt_render_profile,view))){return Err("USS_SCENE_TRANSPORT".into());}
        }
        if let Some(d)=&self.workspace_textures{
            let view=match &self.rt_reconstruction{Some(selection)=>rw_kernel_gpu::reconstruction::resolve_interactive(selection)?,None=>self.rt_diagnostic_view};
            if self.appearance.is_none()||!(self.mode=="beauty"||(self.mode=="beauty-progressive"&&rt_texture_view(&self.rt_render_profile,view)))||d.assets.is_empty()||d.assets.len()>1024||d.bindings.is_empty()||d.bindings.len()>rw_material_system::generator_sources::MAX_CONNECTIONS{return Err("RW_TX_SCENE_TRANSPORT".into());}
        }
        if !self.environment_rotation_deg.is_finite()||
           self.environment_rotation_deg<0.0||self.environment_rotation_deg>360.0||
           (self.appearance.is_none()&&self.environment_rotation_deg!=0.0){
            return Err("RW08_VS2_ENVIRONMENT_ROTATION_INVALID".into());
        }
        if !self.environment_asset_id.is_empty() && (
            self.appearance.is_none() || !self.environment_asset_id.starts_with("rwib_") ||
            self.environment_asset_id.len()!=21 ||
            !self.environment_asset_id[5..].bytes().all(|v|v.is_ascii_hexdigit())){
            return Err("RW08_HDRI_ASSET_ID_INVALID".into());
        }
        if self.appearance.is_some() {
            if !matches!(self.mode.as_str(),"solid"|"solid-wire"|"solid-feature"|"beauty"|"beauty-progressive") ||
               self.camera_position.map_or(true,|p|
                 p.iter().any(|v|!v.is_finite()||v.abs()>1.0e8)) {
                return Err("RW08_II4_BEAUTY_MODE_MISMATCH".into());
            }
        }else if self.camera_position.is_some(){
            return Err("RW08_II4_BEAUTY_MODE_MISMATCH".into());
        }
        self.effects.flags(&self.mode)?;
        match self.mode.as_str(){"solid"=>Ok(1),"wire"=>Ok(2),"depth"=>Ok(3),
          "solid-wire"=>Ok(4),
          "solid-feature"=>Ok(5),"hidden-line"=>Ok(6),
          "x-ray"=>Ok(7),"ghost"=>Ok(8),"clay"=>Ok(9),"beauty"=>Ok(10),"beauty-progressive"=>Ok(11),
          _=>Err("RW08_I5_MODE_UNSUPPORTED".into())}
    }
}

// MAX -> public kernel scene -> independent render contract.
#[cfg(all(windows,feature="native-composition-wry"))]
fn assemble_authoritative_wire_scene(app:&AppHandle,input:&mut Rw08FrameInput,mode:u32)
 ->Result<(rw_render_contracts::wire::WireSceneSnapshot,usize,usize,usize),String>{
 use rw_kernel::render_scene::assemble_render_scene_with;
     let (revision,objects,issues,uv_fixtures,uv_sources)={
       let doc=app.state::<Mutex<crate::editor_document::DocumentState>>();
       let guard=doc.lock().map_err(|_|"RW08_I5_DOCUMENT_LOCK_POISONED")?;
       let (revision,objects,issues)=guard.native_beauty_inputs()?;
       let fixtures=crate::render_scene_adapter::collect_uv_qa_fixtures(guard.objects())?;
       let sources=crate::editor_document::authored_uv::collect(guard.objects())?;
       (revision,objects,issues,fixtures,sources)
     };
     let mut objects=objects;
     // This is a transient source override, not a second Document authority.
     // Match revision before evaluation; late GPU frames are rejected again
     // after prepare and before Present by the existing revision barrier.
     if let Some(preview)=&input.preview_geometry {
       let doc=app.state::<Mutex<crate::editor_document::DocumentState>>();
       let guard=doc.lock().map_err(|_|"RW08_I6C_DOCUMENT_LOCK_POISONED")?;
       if guard.data.document.revision!=revision||preview.base_revision!=revision {
         return Err("RW08_I6C_DIRECT_PREVIEW_STALE".into());
       }
       let object=guard.data.document.objects.iter()
           .find(|o|o.id==preview.object_id).ok_or("RW08_I6C_DIRECT_PREVIEW_TARGET_MISSING")?;
       if !matches!(object.type_id.as_str(),"rw.geometry.box"|"rw.geometry.cylinder") {
         return Err("RW08_I6C_DIRECT_PREVIEW_PRIMITIVE_UNSUPPORTED".into());
       }
       let primitive=object.construction.as_ref().ok_or("RW08_I6C_DIRECT_PREVIEW_SOURCE_MISSING")?;
       let parameter=primitive.interface_parameters.iter()
           .find(|p|p.uid==preview.parameter_uid).ok_or("RW08_I6C_DIRECT_PREVIEW_PARAMETER_MISSING")?;
       if !parameter.editable||parameter.value_type!="length"||parameter.unit!="mm"||
          !matches!(parameter.owner.as_ref().map(|o|o.parameter_id.as_str()),Some("width"|"depth"|"height"|"radius")) {
         return Err("RW08_I6C_DIRECT_PREVIEW_AUTHORITY_INVALID".into());
       }
       let override_input=guard.preview_parameter_input(&preview.object_id,&preview.parameter_uid,
          serde_json::json!(preview.value))?;
       let target=objects.iter_mut().find(|o|o.geometry.object_id==preview.object_id)
           .ok_or("RW08_I6C_DIRECT_PREVIEW_TARGET_MISSING")?;
       target.geometry=override_input;
     }
     let requested_objects=objects.len();
     let transient_object=input.preview_geometry.as_ref().map(|p|p.object_id.as_str());
     let kernel_scene={
       let eval=app.state::<std::sync::Arc<Mutex<rw_kernel::evaluation::GeometryEvaluator>>>();
       let mut eval=eval.lock().map_err(|_|"RW08_I5_EVALUATOR_LOCK_POISONED")?;
       assemble_render_scene_with(revision,objects,issues,|obj|{
         if transient_object==Some(obj.object_id.as_str()) {
           // Never let preview shape pollute evaluator's canonical geometry cache.
           rw_kernel::evaluation::build_primitive(obj)
         }else{eval.native_mesh(obj)}
       })?
     };
     let mesh_count=kernel_scene.meshes.len();
     let instance_count=kernel_scene.instances.len();
     let issue_count=kernel_scene.issues.len();
     // A genuinely empty canonical scene must clear the *same* native surface.
     // The D3D12 raster backend explicitly supports the clear-only request.
     // Never infer success from a zero-draw report for a NON-empty scene.
     if (mesh_count==0)!=(instance_count==0) {
       return Err("RW08_II2B_SCENE_COUNTS_INCONSISTENT".into());
     }
     if instance_count==0 {
       eprintln!("[RW08] II2B_EMPTY_SCENE_CLEAR; sourceObjects={}; meshes=0; instances=0; issues={}",
         requested_objects,issue_count);
       for issue in kernel_scene.issues.iter().take(8){
         eprintln!("[RW08][ISSUE] object={}; code={}",issue.object_id,issue.code);
       }
     }
     if mode==10||mode==11 {
       // Viewer assignments can outlive a renderable mesh (hidden object,
       // group, or a failed geometry evaluation). Filter only this FRAME copy.
       // Never mutate the session material store or source Document.
       let mut viewer=input.appearance.clone()
           .ok_or("RW08_II4_APPEARANCE_MISSING")?;
       let visible:std::collections::BTreeSet<&str>=kernel_scene.instances.iter()
           .map(|instance|instance.object_id.as_str()).collect();
       viewer.assignments.retain(|id,_|visible.contains(id.as_str()));
       viewer.validate_for_instance_ids(&visible)?;
       input.appearance=Some(viewer);
     }
     let mut scene=crate::render_scene_adapter::kernel_to_wire_scene(&kernel_scene,"rw.max.main")?;
     crate::render_scene_adapter::apply_uv_qa_fixtures(&mut scene,&uv_fixtures)?;
     crate::render_scene_adapter::apply_authored_uv_sources(&mut scene,&uv_sources)?;
     let mesh_count=scene.meshes.len();
     if !input.preview_transforms.is_empty() {
       // Preview uses canonical DocumentState and local overrides with shared
       // parent/pivot mathematics; absolutely no Undo or revision write.
       let ids=scene.instances.iter().map(|i|i.id.clone()).collect::<Vec<_>>();
       let doc=app.state::<Mutex<crate::editor_document::DocumentState>>();
       let guard=doc.lock().map_err(|_|"RW08_I6_DOCUMENT_LOCK_POISONED")?;
       if guard.data.document.revision!=scene.revision {
         return Err("RW08_I6_PREVIEW_SCENE_STALE".into());
       }
       let matrices=guard.preview_world_matrices(&input.preview_transforms,&ids)?;
       for (instance,world) in scene.instances.iter_mut().zip(matrices) {
         instance.transform=world.map(f64::from);
       }
     }
     scene.validate().map_err(str::to_owned)?;
     Ok((scene,mesh_count,instance_count,issue_count))
}

#[cfg(all(windows,feature="native-composition-wry"))]
#[path="rw_gpu_scene_pod.rs"]
mod native;

#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn with_assigned_preview_draw<T>(plan:&rw_kernel_gpu::regional_material::RegionalScenePlan,appearance:&rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance,width:u32,height:u32,call:impl FnOnce([*const std::ffi::c_void;5],*const u64,*const *const std::ffi::c_char,*const *const std::ffi::c_char)->T)->Result<T,String>{
 use std::{ffi::{c_void,CString},ptr};
 #[repr(C)] struct Regional{size:u32,abi:u32,instance_count:u32,span_count:u32,owner_count:u32,reserved:u32,instances:*const c_void,spans:*const c_void,owners:*const c_void}
 const _:()=assert!(std::mem::size_of::<Regional>()==48);
 let wire=plan.scene_arc();
 let input:Rw08FrameInput=serde_json::from_value(serde_json::json!({"width":width,"height":height,"left":0.,"top":0.,"viewportEpoch":1,"mode":"beauty","viewProjection":[1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.],"cameraPosition":[0.,0.,1.],"appearance":appearance})).map_err(|_|"RW08_MP_GAS_DRAW_INPUT")?;
 let mut cache=native::GeometryPodCache::default();let resources=native::scene_to_draw(&wire,&input,10,&mut cache)?;
 let (owners,_colors)=native::regional_material_rows(plan,appearance)?;
 let regional=Regional{size:48,abi:0x00080901,instance_count:plan.instances().len() as u32,span_count:plan.spans().len() as u32,owner_count:owners.len() as u32,reserved:0,instances:plan.instances().as_ptr().cast(),spans:plan.spans().as_ptr().cast(),owners:owners.as_ptr().cast()};
 let uv=resources.authored_uv_set();let frames=resources.authored_frame_set();
 let instances=wire.instances.iter().map(|i|CString::new(i.id.as_str())).collect::<Result<Vec<_>,_>>().map_err(|_|"MG_REGIONAL_INSTANCE_UID")?;
 let meshes=wire.meshes.iter().map(|m|CString::new(m.id.as_str())).collect::<Result<Vec<_>,_>>().map_err(|_|"MG_REGIONAL_MESH_UID")?;
 let instance_uids=instances.iter().map(|i|i.as_ptr()).collect::<Vec<_>>();let mesh_uids=meshes.iter().map(|m|m.as_ptr()).collect::<Vec<_>>();
 let uv_uids=wire.instances.iter().map(|i|native::stable_temporal_uid(&i.mesh_id)).collect::<Vec<_>>();
 let beauty=resources.beauty.as_ref().ok_or("RW08_MP_GAS_APPEARANCE")?;
 Ok(call([ptr::from_ref(&resources.draw).cast(),ptr::from_ref(beauty).cast(),ptr::from_ref(&regional).cast(),uv.as_ref().map_or(ptr::null(),|v|ptr::from_ref(v).cast()),frames.as_ref().map_or(ptr::null(),|v|ptr::from_ref(v).cast())],uv_uids.as_ptr(),instance_uids.as_ptr(),mesh_uids.as_ptr()))
}

#[path="rw_gpu_managed_viewport.rs"]
pub(crate) mod managed;
pub(crate) use managed::RwGpuManagedState;

#[cfg(test)]
mod mat144_texture_routes {
    use super::*;
    #[test]
    fn actual_interactive_requests_and_rr_are_distinct() {
        for backend in ["NVIDIA_RELAX","NVIDIA_REBLUR"] {
            for aa in ["OFF","TEMPORAL","DLAA"] {
                let request=rw_render_contracts::reconstruction::ReconstructionRequest{reconstruction:backend.into(),aa:aa.into(),debug_view:None};
                let view=rw_kernel_gpu::reconstruction::resolve_interactive(&request).unwrap();
                assert!(rt_texture_view("INTERACTIVE_RT",view));
                assert!(!rt_texture_view("PROGRESSIVE_RT",view));
            }
        }
        let rr=rw_render_contracts::reconstruction::ReconstructionRequest{reconstruction:"NVIDIA_DLSS_RR".into(),aa:"OFF".into(),debug_view:None};
        assert!(rt_texture_view("INTERACTIVE_RT",rw_kernel_gpu::reconstruction::resolve_interactive(&rr).unwrap()));
        for view in 175..=185 {assert!(rt_texture_view("INTERACTIVE_RT",view));assert!(!rt_texture_view("PROGRESSIVE_RT",view));}
        for view in [0,105,106,107,158] {assert!(rt_texture_view("PROGRESSIVE_RT",view));}
        for view in [155,156,171,172,173,174,186] {assert!(!rt_texture_view("INTERACTIVE_RT",view));}
    }
}
