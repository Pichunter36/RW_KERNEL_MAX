//! RC82-S4C: editor-local POD adapter for the independent C++ managed session.
//! Geometry backing is immutable and session-cached; POD descriptors are transient.
//! C++ retains only copy-owned or its own previously validated immutable storage.
//! No frame scheduler, no present/temporal ACK and no deprecated host DLL loading.
use super::*;
use std::{mem,ptr};
use std::sync::{Arc,Weak};
use rw_render_contracts::wire::WireSceneSnapshot;
use std::ffi::c_void;
use std::collections::{BTreeMap,BTreeSet};
use rw_kernel::render_edges as rw08_native_edges;

 #[link(name="ole32")]
 unsafe extern "system"{
    fn CoInitializeEx(reserved:*mut c_void,coinit:u32)->i32;
    fn CoUninitialize();
 }
 pub(super) struct ComWorker;
 impl ComWorker {pub fn enter()->Result<Self,String>{
    let hr=unsafe{CoInitializeEx(ptr::null_mut(),0)};
    if hr<0{return Err(format!("RW08_I5_GPU_WORKER_COM_INIT_{:08X}",hr as u32));}
    Ok(Self)
 }}
 impl Drop for ComWorker{fn drop(&mut self){unsafe{CoUninitialize();}}}

 #[repr(C)]
 #[derive(Clone,Copy)]
 pub(super) struct Mesh {pub positions:*const f32,pub vertices:u32,pub indices:*const u32,pub index_count:u32}
 // S179: borrowed versioned UV records, indexed by the exact draw mesh array.
 #[repr(C)]
 pub(super) struct AuthoredUvMesh {
    mesh_index:u32,units:u32,mesh_uid:u64,corner_count:u32,reference_mm:f32,corner_uv:*const f32,
 }
 #[repr(C)]
 pub(super) struct AuthoredUvSet {
    size:u32,abi:u32,mesh_count:u32,reserved:u32,scene_revision:u64,meshes:*const AuthoredUvMesh,
 }
 #[repr(C)]
 pub(super) struct AuthoredFrameMesh {mesh_index:u32,corner_count:u32,mesh_uid:u64,normals:*const f32,tangents:*const f32}
 #[repr(C)]
 pub(super) struct AuthoredFrameSet {size:u32,abi:u32,mesh_count:u32,reserved:u32,scene_revision:u64,meshes:*const AuthoredFrameMesh}
 const _:()={assert!(mem::size_of::<AuthoredFrameMesh>()==32);assert!(mem::size_of::<AuthoredFrameSet>()==32);};
 const _:()={assert!(mem::size_of::<AuthoredUvMesh>()==32);assert!(mem::size_of::<AuthoredUvSet>()==32);};
 #[repr(C)]
 #[derive(Clone,Copy)]
 pub(super) struct Instance {pub mesh_index:u32,pub matrix:[f32;16],pub rgba:[f32;4]}
 #[repr(C)]
 pub(super) struct BeautyMaterial {
    pub base_color_linear:[f32;3],pub metallic:f32,
    pub roughness:f32,pub clearcoat:f32,pub opacity:f32,pub reserved:f32,
 }
 #[repr(C)]
 pub(super) struct EmissionColor {pub rgb:[f32;3],pub enabled:u32}
 /// Exact ordered owner rows, independent from WireInstance order. No first-
 /// material fallback for unresolved IDs; Default Neutral is explicit.
 pub(super) fn regional_material_rows(plan:&rw_kernel_gpu::regional_material::RegionalScenePlan,appearance:&rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance)->Result<(Vec<BeautyMaterial>,Vec<EmissionColor>),String>{
    let mut owners=Vec::with_capacity(plan.owners().len());let mut colors=Vec::with_capacity(plan.owners().len());
    for id in plan.owners(){
        let material=appearance.materials.iter().find(|m|m.id==id.as_deref().unwrap_or("builtin:default-neutral")).ok_or("MG_MANAGED_MATERIAL_OWNER_MISSING")?;
        owners.push(BeautyMaterial{base_color_linear:material.base_color_linear,metallic:material.metallic,roughness:material.roughness,clearcoat:material.clearcoat,opacity:1.,reserved:material.emission_strength});
        colors.push(EmissionColor{rgb:material.emission_color_linear.unwrap_or([0.;3]),enabled:u32::from(material.emission_color_linear.is_some())});
    }
    Ok((owners,colors))
 }
 pub(super) fn regional_optical_packet(plan:&rw_kernel_gpu::regional_material::RegionalScenePlan,appearance:&rw_render_contracts::legacy_gpu_scene::NativeRenderAppearance)->Result<Option<rw_material_system::property_transport::PropertyPacket>,String>{
    use rw_material_system::{property_transport as pt,surface_profile::PropertyBundle};
    let mut bundles=Vec::with_capacity(plan.owners().len());let mut active=false;
    for id in plan.owners(){let m=appearance.materials.iter().find(|m|m.id==id.as_deref().unwrap_or("builtin:default-neutral")).ok_or("MG_MANAGED_MATERIAL_OWNER_MISSING")?;
      if let Some(profile)=&m.optical_profile{if !m.id.starts_with("user:"){return Err("RW_PBR_USER_ONLY".into());}active=true;bundles.push(pt::validate_authored_carrier(profile,m.metallic,m.clearcoat,m.emission_strength,m.emission_color_linear.is_some()).map_err(|e|format!("{}:{}",e.code,e.message))?);}else{bundles.push(PropertyBundle::default());}}
    if !active{return Ok(None)}
    pt::PropertyPacket::from_bundles(&bundles,pt::Target::ProgressiveRt,pt::MAX_OWNERS*pt::ROW_BYTES).map(Some).map_err(|e|format!("{}:{}",e.code,e.message))
 }
 const _:()={assert!(mem::size_of::<BeautyMaterial>()==32);assert!(mem::size_of::<EmissionColor>()==16);};
 #[repr(C)]
 #[derive(Clone,Copy)]
 pub(super) struct StudioLightDetail {
    pub color_linear:[f32;3],pub width_scale:f32,pub height_scale:f32,
 }
 #[repr(C)]
 #[derive(Clone,Copy)]
 pub(super) struct StudioLightPose {pub offset_r:[f32;3],pub rotation_deg_xyz:[f32;3]}
 // GPU-owned transport: one 64-byte user rectangle, no JS or Rust pointers
 // beyond the synchronous set_scene call. DComp copies every element.
 #[repr(C)]
 #[derive(Clone,Copy)]
 pub(super) struct StudioUserLight {
   pub offset_intensity:[f32;4],pub color_width:[f32;4],
   pub height_reserved:[f32;4],pub rotation_enabled:[f32;4],
 }
 #[repr(C)]
 pub(super) struct Beauty {
    pub size:u32,pub abi:u32,pub material_count:u32,pub lighting_mode:u32,
    pub materials:*const BeautyMaterial,pub camera_position:[f32;3],
    pub exposure:f32,pub ambient:f32,pub environment:f32,
    pub key:f32,pub fill:f32,pub rim:f32,
    // Explicit V1 trailing alignment (offset 60..63). Without it the first
    // V2 field would overwrite C++'s V1 padding and misalign ALL three sizes.
    pub v1_padding:u32,
    // RT6-1B V2 tail (only active for mode 11). Old 64-byte ABI prefix intact.
    pub key_size:f32,pub fill_size:f32,pub rim_size:f32,pub reserved:f32,
    // RT6-1B2 V3 tail (V1 64 B + V2 16 B + V3 8 B).
    pub studio_rig_azimuth_deg:f32,pub studio_rig_mode:u32,
    pub studio_lights:[StudioLightDetail;3],pub v4_padding:u32,
    pub studio_poses:[StudioLightPose;3],
    // LIGHT-3 V6 tail: pointer is borrowed synchronously and deep copied by DComp.
    pub user_lights:*const StudioUserLight,pub user_light_count:u32,pub v6_reserved:u32,
    // RT6-2A: session-local budget (not an authored Appearance setting).
    pub quality_preset:u32,pub target_spp:u32,
    // V8 session-only depth limit, never persisted as Lighting/Appearance.
    pub max_indirect_depth:u32,pub reserved_v8:u32,
    // V9: viewport-only DXR/NRD internal resolution scale.
    pub render_scale_percent:u32,pub reserved_v9:u32,
    // V10 session-only custom accumulation budget.
    pub custom_target_spp:u32,pub reserved_v10:u32,
    // RT6-2C2A: viewport-only diagnostic view, no project persistence.
    pub diagnostic_view:u32,pub reserved_v11:u32,
    // GEOM-SMOOTH-1: V12 viewer-only crease threshold, no Document write.
    pub smooth_angle_degrees:f32,pub reserved_v12:u32,
    pub emission_colors:*const EmissionColor,pub emission_color_count:u32,pub reserved_v13:u32,
 }
 #[repr(C)]
 pub(super) struct Draw {
    pub size:u32,pub abi:u32,pub width:u32,pub height:u32,pub mode:u32,
    pub mesh_count:u32,pub instance_count:u32,pub meshes:*const Mesh,
    pub instances:*const Instance,pub vp:[f32;16],pub scene_revision:u64,
 }
 // S164: authored coat reaches the immutable managed scene. Flag 2 in V12
 // makes DComp extract it for FINAL, then zero the live RT material.
 // No authored appearance mutation; native NRD/RR guard stays fail-closed.
 const _:()={assert!(std::mem::size_of::<Beauty>()==304);assert!(std::mem::size_of::<StudioLightDetail>()==20);
   assert!(std::mem::size_of::<StudioLightPose>()==24);assert!(std::mem::size_of::<StudioUserLight>()==64);};
 pub(super) fn stable_temporal_uid(id:&str)->u64 {
    let mut hash=0xcbf29ce484222325u64;
    for byte in id.as_bytes(){hash=(hash^u64::from(*byte)).wrapping_mul(0x100000001b3);}
    hash.max(1)
 }
 #[repr(C)]
 pub(super) struct Grid {
    pub size:u32,pub abi:u32,pub plane_z:f32,pub minor_step:f32,
    pub major_every:u32,pub opacity:f32,pub line_width_px:f32,pub reserved:u32,
    pub vp:[f32;16],
 }
 #[repr(C)]
 #[derive(Clone,Copy)]
 pub(super) struct Stroke {
    pub id:u64,pub start:[f32;3],pub end:[f32;3],pub rgba:[f32;4],
    pub width_px:f32,pub kind:u32,pub flags:u32,
    pub start_px:[f32;2],pub end_px:[f32;2],pub reserved:u32,
 }
 #[repr(C)]
 pub(super) struct Overlay {
    pub size:u32,pub abi:u32,pub stroke_count:u32,pub reserved:u32,
    pub strokes:*const Stroke,pub vp:[f32;16],pub scene_revision:u64,pub overlay_revision:u64,
 }
pub(super) fn shader_directory()->Result<Vec<u16>,String>{
    let path=std::env::current_exe().map_err(|e|e.to_string())?
      .parent().ok_or("RW08_I5_EXE_PARENT")?.join("rw08_shaders");
    if !path.is_dir(){return Err("RW08_I5_SHADER_DIRECTORY_MISSING".into());}
    use std::os::windows::ffi::OsStrExt;
    Ok(path.as_os_str().encode_wide().chain([0]).collect())
}
 // S196: keep only pointer-free, immutable FP32/indices/UV/N/T backing.
 // Cache identity is the exact Arc allocation of the already assembled Wire
 // snapshot, not a revision/hash or an externally supplied pointer. A Weak
 // reference prevents an allocation identity from being recycled while cached.
 struct GeometryPodMesh {
    xyz:Vec<f32>,indices:Vec<u32>,uv:Option<Vec<f32>>,frames:Option<(Vec<f32>,Vec<f32>)>,
 }
 struct GeometryPodBacking {meshes:Vec<GeometryPodMesh>}
 #[derive(Default)]
 pub(super) struct GeometryPodCache {
    source:Option<Weak<WireSceneSnapshot>>,backing:Option<Arc<GeometryPodBacking>>,
 }
 impl GeometryPodCache {
    pub(super) fn clear(&mut self){self.source=None;self.backing=None;}
    fn prepare(&mut self,scene:&Arc<WireSceneSnapshot>)->Result<Arc<GeometryPodBacking>,String>{
      let identity=Arc::downgrade(scene);
      if let (Some(previous),Some(backing))=(&self.source,&self.backing){
        if previous.ptr_eq(&identity){return Ok(Arc::clone(backing));}
      }
      self.clear();
      if scene.contract!=rw_render_contracts::wire::CONTRACT||scene.meshes.iter().any(|m|m.authored_uv.is_some()||m.authored_frames.is_some()){
        scene.validate().map_err(str::to_owned)?;
      }
      let mut backing=GeometryPodBacking{meshes:Vec::with_capacity(scene.meshes.len())};
      let mut elements=0usize;
      for m in &scene.meshes{
        let xyz:Vec<f32>=m.positions.iter().map(|&v|v as f32).collect();
        if xyz.iter().any(|v|!v.is_finite()){return Err("RW08_I5_VERTEX_FLOAT_OVERFLOW".into());}
        let uv=m.authored_uv.as_ref().map(|u|u.corner_uv.iter().map(|&v|v as f32).collect::<Vec<_>>());
        let frames=m.authored_frames.as_ref().map(|f|(
          f.corner_normals.iter().map(|&v|v as f32).collect::<Vec<_>>(),
          f.corner_tangents.iter().map(|&v|v as f32).collect::<Vec<_>>()));
        elements=elements.saturating_add(xyz.len()).saturating_add(m.indices.len())
          .saturating_add(uv.as_ref().map_or(0,Vec::len))
          .saturating_add(frames.as_ref().map_or(0,|(n,t)|n.len().saturating_add(t.len())));
        backing.meshes.push(GeometryPodMesh{xyz,indices:m.indices.clone(),uv,frames});
      }
      let backing=Arc::new(backing);
      // No extra persistent unbounded geometry cache. Larger inputs retain the
      // original transient path and must still pass native admission/budgets.
      if elements<=256*1024*1024/4{
        self.source=Some(identity);self.backing=Some(Arc::clone(&backing));
      }
      Ok(backing)
    }
 }
 // III-PERF: only selection strokes and gizmo lines in Beauty/RT. Cache
 // exact local bounds once per accepted Wire geometry, no POD/material rebuild.
 pub(super) struct BeautyOverlayCache {bounds:Vec<Option<([f64;3],[f64;3])>>}
 pub(super) struct BeautyOverlay { _strokes:Vec<Stroke>,pub overlay:Overlay }
 impl BeautyOverlayCache {
    pub(super) fn new(scene:&WireSceneSnapshot)->Result<Self,String>{
      let local=scene.meshes.iter().map(|mesh|{
        if mesh.positions.len()<3{return None;}
        let mut lo=[f64::INFINITY;3];let mut hi=[f64::NEG_INFINITY;3];
        for v in mesh.positions.chunks_exact(3){for a in 0..3{lo[a]=lo[a].min(v[a]);hi[a]=hi[a].max(v[a]);}}
        Some((lo,hi))
      }).collect::<Vec<_>>();
      let by_id=scene.meshes.iter().zip(local).map(|(m,b)|(m.id.as_str(),b)).collect::<BTreeMap<_,_>>();
      let bounds=scene.instances.iter().map(|i|by_id.get(i.mesh_id.as_str()).copied().ok_or("RW_PERF_OVERLAY_MESH_MISSING".to_owned())).collect::<Result<Vec<_>,_>>()?;
      Ok(Self{bounds})
    }
    pub(super) fn prepare(&self,scene:&WireSceneSnapshot,input:&Rw08FrameInput,matrices:Option<&[[f32;16]]>)->Result<BeautyOverlay,String>{
      if self.bounds.len()!=scene.instances.len()||matrices.is_some_and(|m|m.len()!=scene.instances.len()){return Err("RW_PERF_OVERLAY_OWNER_COUNT".into());}
      let selected:BTreeSet<&str>=input.selection_ids.iter().map(String::as_str).collect();
      let mut strokes=Vec::new();
      for (i,wire_inst) in scene.instances.iter().enumerate(){
        if !selected.contains(wire_inst.id.as_str()){continue;}
        let Some((lo,hi))=self.bounds[i] else{continue};
        let m=matrices.map_or(wire_inst.transform,|v|v[i].map(f64::from));
        let mut corners=[[0f32;3];8];
        for (j,world) in corners.iter_mut().enumerate(){
          let p=[if j&1!=0{hi[0]}else{lo[0]},if j&2!=0{hi[1]}else{lo[1]},if j&4!=0{hi[2]}else{lo[2]}];
          for axis in 0..3{world[axis]=(m[axis]*p[0]+m[4+axis]*p[1]+m[8+axis]*p[2]+m[12+axis]) as f32;}
        }
        for &(a,b) in &[(0,1),(0,2),(1,3),(2,3),(4,5),(4,6),(5,7),(6,7),(0,4),(1,5),(2,6),(3,7)]{
          strokes.push(Stroke{id:semantic_id(&wire_inst.id,a*8+b),start:corners[a],end:corners[b],rgba:[1.,0.77,0.49,0.85],width_px:1.4,kind:2,flags:0,start_px:[0.,0.],end_px:[0.,0.],reserved:0});
        }
      }
      for line in &input.gizmo_lines{strokes.push(Stroke{id:semantic_id(&line.id,0),start:line.start,end:line.end,rgba:line.rgba,width_px:line.width_px,kind:3,flags:(if line.depth_mode=="ALWAYS"{1}else{0})|(if line.pickable{2}else{0}),start_px:[0.,0.],end_px:[0.,0.],reserved:0});}
      if strokes.len()>8192{return Err("RW08_II3B_TOTAL_OVERLAY_STROKE_BUDGET".into());}
      let overlay=Overlay{size:mem::size_of::<Overlay>() as u32,abi:0x00080401,stroke_count:strokes.len() as u32,reserved:0,strokes:strokes.as_ptr(),vp:input.view_projection,scene_revision:scene.revision,overlay_revision:input.viewport_epoch};
      Ok(BeautyOverlay{_strokes:strokes,overlay})
    }
 }
 pub(super) fn scene_to_draw(scene:&Arc<WireSceneSnapshot>,
     input:&Rw08FrameInput,mode:u32,cache:&mut GeometryPodCache)->Result<PreparedScene,String>{
    scene_to_draw_impl(scene,input,mode,cache,false,None)
 }
 pub(super) fn scene_to_draw_materials(scene:&Arc<WireSceneSnapshot>,
     input:&Rw08FrameInput,mode:u32,cache:&mut GeometryPodCache,matrices:Option<&[[f32;16]]>)->Result<PreparedScene,String>{
    if !matches!(mode,10|11){return Err("RW_PERF_MATERIAL_MODE".into());}
    scene_to_draw_impl(scene,input,mode,cache,true,matrices)
 }
 fn scene_to_draw_impl(scene:&Arc<WireSceneSnapshot>,input:&Rw08FrameInput,mode:u32,cache:&mut GeometryPodCache,retain_geometry:bool,matrices:Option<&[[f32;16]]>)->Result<PreparedScene,String>{
    if matrices.is_some_and(|v|v.len()!=scene.instances.len()){return Err("RW_PERF_MATERIAL_OWNER_COUNT".into());}
    let geometry=if retain_geometry{Arc::new(GeometryPodBacking{meshes:Vec::new()})}else{cache.prepare(scene)?};
    let mut uv_records=Vec::new();let mut frame_records=Vec::new();
    if !retain_geometry&&(scene.contract==rw_render_contracts::wire::AUTHORED_UV_SCENE||scene.contract==rw_render_contracts::wire::AUTHORED_FRAME_SCENE) {
      let mut uids=BTreeSet::new();
      for (i,m) in scene.meshes.iter().enumerate(){
        if !uids.insert(stable_temporal_uid(&m.id)){return Err("RW_UV179_MESH_UID_COLLISION".into());}
        if let Some(uv)=&m.authored_uv{
          let data=geometry.meshes[i].uv.as_ref().ok_or("RW_MAT196_UV_BACKING_MISSING")?;
          uv_records.push(AuthoredUvMesh{mesh_index:i as u32,units:if uv.units=="METRIC_METRES"{0}else{1},
            mesh_uid:stable_temporal_uid(&m.id),corner_count:m.indices.len() as u32,
            reference_mm:uv.reference_mm as f32,corner_uv:data.as_ptr()});
          if m.authored_frames.is_some(){
            let (n,t)=geometry.meshes[i].frames.as_ref().ok_or("RW_MAT196_FRAME_BACKING_MISSING")?;
            frame_records.push(AuthoredFrameMesh{mesh_index:i as u32,corner_count:m.indices.len() as u32,mesh_uid:stable_temporal_uid(&m.id),normals:n.as_ptr(),tangents:t.as_ptr()});
          }
        }
      }
    }
    let mut mapping=BTreeMap::<&str,u32>::new();
    for (i,m) in scene.meshes.iter().enumerate(){mapping.insert(&m.id,i as u32);}
    let meshes=geometry.meshes.iter().map(|m|Mesh{
      positions:m.xyz.as_ptr(),vertices:(m.xyz.len()/3) as u32,
      indices:m.indices.as_ptr(),index_count:m.indices.len() as u32}).collect::<Vec<_>>();
    let instances=scene.instances.iter().enumerate().map(|(i,instance)|{
        let mesh_index=*mapping.get(instance.mesh_id.as_str()).ok_or("RW08_I5_MISSING_MESH")?;
        Ok(Instance{mesh_index,matrix:matrices.map_or_else(||instance.transform.map(|v|v as f32),|m|m[i]),
            rgba:[0.62,0.68,0.73,1.0]})
    }).collect::<Result<Vec<_>,String>>()?;
    if instances.iter().flat_map(|i|i.matrix).any(|v|!v.is_finite()){
      return Err("RW08_I5_MATRIX_FLOAT_OVERFLOW".into());}
    let mut emission_colors=Vec::new();
    let beauty_materials=if matches!(mode,1|4|5|10|11)&&input.appearance.is_some() {
       let appearance=input.appearance.as_ref().ok_or("RW08_II4_APPEARANCE_MISSING")?;
       let lookup:BTreeMap<&str,&rw_render_contracts::legacy_gpu_scene::NativePreviewMaterial>=
           appearance.materials.iter().map(|m|(m.id.as_str(),m)).collect();
       let default=lookup.get("builtin:default-neutral").copied()
           .or_else(||appearance.materials.first())
           .ok_or("RW08_II4_DEFAULT_MATERIAL_MISSING")?;
       scene.instances.iter().map(|inst|{
           let picked=appearance.assignments.get(&inst.id)
               .and_then(|id|lookup.get(id.as_str())).copied().unwrap_or(default);
           if matches!(mode,10|11) {emission_colors.push(EmissionColor{rgb:picked.emission_color_linear.unwrap_or([0.;3]),enabled:u32::from(picked.emission_color_linear.is_some())});}
           BeautyMaterial{base_color_linear:picked.base_color_linear,
               metallic:picked.metallic,roughness:picked.roughness,
               clearcoat:picked.clearcoat,
               opacity:1.,reserved:if matches!(mode,10|11){picked.emission_strength}else{0.}}
       }).collect::<Vec<_>>()
    }else{Vec::new()};
    if !emission_colors.iter().any(|c|c.enabled!=0){emission_colors.clear();}
    let studio_user_lights=if mode==11&&input.appearance.is_some(){
       input.appearance.as_ref().ok_or("RW_LIGHT3_NATIVE_APPEARANCE_MISSING")?.lighting.user_studio_lights.iter()
        .map(|l|StudioUserLight{
         offset_intensity:[l.offset_r[0],l.offset_r[1],l.offset_r[2],l.intensity],
         color_width:[l.color_linear[0],l.color_linear[1],l.color_linear[2],l.width_scale],
         height_reserved:[l.height_scale,0.,0.,0.],
         rotation_enabled:[l.rotation_deg_xyz[0],l.rotation_deg_xyz[1],l.rotation_deg_xyz[2],
           if l.enabled{1.}else{0.}],
       }).collect::<Vec<_>>()
    }else{Vec::new()};
    let quality=match input.rt_quality_preset.as_str(){
        "FAST"=>(0u32,16u32),"PREVIEW"=>(1,32),"BALANCED"=>(2,128),
        "HIGH"=>(3,512),"ULTRA"=>(4,2048),
        "CUSTOM"=>(5,input.rt_quality_target_spp),_=>return Err("RW_RT6_QUALITY_PRESET_INVALID".into())};
    let beauty=if matches!(mode,1|4|5|10|11)&&input.appearance.is_some() {
       let l=&input.appearance.as_ref().ok_or("RW08_II4_APPEARANCE_MISSING")?.lighting;
       Some(Beauty{size:if !emission_colors.is_empty(){mem::size_of::<Beauty>() as u32}else if matches!(mode,10|11){288}else{64},
           abi:if !emission_colors.is_empty(){0x0008061C}else if matches!(mode,10|11){0x0008061B}else{0x00080410},
           // RT6-1A: Progressive consumes real Studio/Studio+HDRI modes.
           // Its camera-following finite area lights are generated by the GPU
           // adapter without changing authored lighting or public POD layout.
           material_count:beauty_materials.len() as u32,
           lighting_mode:match l.mode.as_str(){"STUDIO"|"LIGHTS"=>1,"STUDIO_HDRI"=>2,_=>0},
           materials:if beauty_materials.is_empty(){ptr::null()}else{beauty_materials.as_ptr()},
           camera_position:input.camera_position.ok_or("RW08_II4_CAMERA_MISSING")?,
           exposure:l.exposure,ambient:l.ambient,environment:l.environment,
           key:l.key,fill:l.fill,rim:l.rim,v1_padding:0,
           key_size:l.key_size,fill_size:l.fill_size,rim_size:l.rim_size,reserved:0.,
           studio_rig_azimuth_deg:l.studio_rig_azimuth_deg,
           studio_rig_mode:if l.studio_rig_mode=="WORLD_LOCKED" {1}else{0},
           studio_lights:std::array::from_fn(|i|StudioLightDetail{
               color_linear:l.studio_light_details[i].color_linear,
               width_scale:l.studio_light_details[i].width_scale,
               height_scale:l.studio_light_details[i].height_scale,
           }),v4_padding:0,
           studio_poses:std::array::from_fn(|i|StudioLightPose{
               offset_r:l.studio_light_poses[i].offset_r,
               rotation_deg_xyz:l.studio_light_poses[i].rotation_deg_xyz,
           }),user_lights:if studio_user_lights.is_empty(){ptr::null()}else{studio_user_lights.as_ptr()},
           user_light_count:studio_user_lights.len() as u32,v6_reserved:0,
           quality_preset:quality.0,target_spp:quality.1,
           max_indirect_depth:input.rt_quality_depth,reserved_v8:0,
           render_scale_percent:input.rt_quality_scale_percent,reserved_v9:0,
           custom_target_spp:if quality.0==5 {quality.1}else{0},reserved_v10:0,
           diagnostic_view:input.rt_diagnostic_view,reserved_v11:0,
           smooth_angle_degrees:input.smooth_angle_degrees,reserved_v12:(if matches!(mode,10|11)&&beauty_materials.iter().any(|m|m.reserved>0.){1}else{0}) | (if mode==11 {2}else{0}),
           emission_colors:if emission_colors.is_empty(){ptr::null()}else{emission_colors.as_ptr()},
           emission_color_count:emission_colors.len() as u32,reserved_v13:0})
    }else{None};
    let draw=Draw{size:mem::size_of::<Draw>() as u32,abi:0x00080001,
      width:input.width,height:input.height,mode,
      mesh_count:scene.meshes.len() as u32,instance_count:instances.len() as u32,
      // ABI-compliant no-geometry frame: zero counts carry NULL pointers.
      meshes:if meshes.is_empty(){ptr::null()}else{meshes.as_ptr()},
      instances:if instances.is_empty(){ptr::null()}else{instances.as_ptr()},
      vp:input.view_projection,scene_revision:scene.revision};
    // II3-B1: derive angle/crease topology from authoritative local RW_KERNEL
    // meshes; native stroke overlay uses exactly this frame's world matrices.
    // No persistent CAD feature IDs are inferred from triangle index values.
    // These strokes are deliberately NON-PICKABLE, including for shared instances.
    let selected:BTreeSet<&str>=input.selection_ids.iter().map(String::as_str).collect();
    let mut strokes=Vec::new();
    if mode==5||mode==6||mode==7 {
      // II3-B2A: camera-dependent silhouette and crease classification share
      // one kernel implementation. No authored edge ID is manufactured here.
      // View is derived from the SAME camera VP and world transform as D3D12.
      let typed_vertices=scene.meshes.iter().map(|mesh|
        mesh.positions.chunks_exact(3).map(|p|[p[0] as f32,p[1] as f32,p[2] as f32])
          .collect::<Vec<_>>()).collect::<Vec<_>>();
      let mut processed_triangles=0usize;
      for (instance,wire_inst) in instances.iter().zip(&scene.instances){
        let mesh_index=instance.mesh_index as usize;
        let mesh=&scene.meshes[mesh_index];
        processed_triangles=processed_triangles.saturating_add(mesh.indices.len()/3);
        if processed_triangles>350_000 {
          return Err("RW08_II3B2_EDGE_CLASSIFICATION_BUDGET".into());
        }
        let view=rw08_native_edges::EdgeView{
          world_from_local:instance.matrix,clip_from_world:input.view_projection};
        let edges=rw08_native_edges::classified_edges(&typed_vertices[mesh_index],
          &mesh.indices,rw08_native_edges::WORKING_CREASE_DEGREES,Some(&view))?;
        for edge in &edges {
          // Every edge is either authored-independent boundary, non-manifold,
          // crease or silhouette. Never silently truncate a silhouette.
          if strokes.len()>=8000 {return Err("RW08_II3B_CREASE_STROKE_BUDGET".into());}
          let vertex=|idx:u32|->Result<[f32;3],String>{
            let i=idx as usize*3;
            let p=&mesh.positions[i..i+3];
            let m=&wire_inst.transform;
            let v=[m[0]*p[0]+m[4]*p[1]+m[8]*p[2]+m[12],
                   m[1]*p[0]+m[5]*p[1]+m[9]*p[2]+m[13],
                   m[2]*p[0]+m[6]*p[1]+m[10]*p[2]+m[14]];
            if v.iter().any(|x|!x.is_finite()||x.abs()>f32::MAX as f64){
              return Err("RW08_II3B_EDGE_TRANSFORM_OVERFLOW".into());
            }
            Ok(v.map(|x|x as f32))
          };
          let silhouette=edge.classes & rw08_native_edges::EDGE_SILHOUETTE!=0;
          strokes.push(Stroke{id:derived_edge_stroke_id(&wire_inst.id,edge.vertices),
            start:vertex(edge.vertices[0])?,end:vertex(edge.vertices[1])?,
            rgba:if mode==6 {[0.90,0.93,0.96,0.96]}else if mode==7 {[0.45,0.78,0.96,0.82]}else{[0.08,0.13,0.18,0.93]},
            width_px:if silhouette{1.8}else{1.4},kind:1,flags:if mode==7{1}else{0}, // X-Ray occluded edges; non-pickable
            start_px:[0.,0.],end_px:[0.,0.],reserved:0});
        }
      }
    }
    for (instance,wire_inst) in instances.iter().zip(&scene.instances){
      if retain_geometry{break;}
      if !selected.contains(wire_inst.id.as_str()) {continue;}
      let mesh=&scene.meshes[instance.mesh_index as usize];
      if mesh.positions.len()<3 {continue;}
      let mut lo=[f64::INFINITY;3];let mut hi=[f64::NEG_INFINITY;3];
      for v in mesh.positions.chunks_exact(3){for a in 0..3 {lo[a]=lo[a].min(v[a]);hi[a]=hi[a].max(v[a]);}}
      let mut corners=[[0f32;3];8];
      for (i,world) in corners.iter_mut().enumerate(){
        let p=[if i&1!=0 {hi[0]} else {lo[0]},
               if i&2!=0 {hi[1]} else {lo[1]},
               if i&4!=0 {hi[2]} else {lo[2]}];
        for axis in 0..3 {let m=&wire_inst.transform;
          world[axis]=(m[axis]*p[0]+m[4+axis]*p[1]+m[8+axis]*p[2]+m[12+axis]) as f32;}
      }
      for &(a,b) in &[(0,1),(0,2),(1,3),(2,3),(4,5),(4,6),(5,7),(6,7),
                       (0,4),(1,5),(2,6),(3,7)]{
        strokes.push(Stroke{id:semantic_id(&wire_inst.id,a*8+b),start:corners[a],end:corners[b],
          rgba:[1.,0.77,0.49,0.85],width_px:1.4,kind:2,flags:0,
          start_px:[0.,0.],end_px:[0.,0.],reserved:0});
      }
    }
    for line in &input.gizmo_lines {
      strokes.push(Stroke{id:semantic_id(&line.id,0),start:line.start,end:line.end,
        rgba:line.rgba,width_px:line.width_px,kind:3,
        flags:(if line.depth_mode=="ALWAYS"{1}else{0})|(if line.pickable{2}else{0}),
        start_px:[0.,0.],end_px:[0.,0.],reserved:0});
    }
    if strokes.len()>8192{return Err("RW08_II3B_TOTAL_OVERLAY_STROKE_BUDGET".into());}
    let overlay=Overlay{size:mem::size_of::<Overlay>() as u32,abi:0x00080401,
        stroke_count:strokes.len() as u32,reserved:0,strokes:strokes.as_ptr(),
        vp:input.view_projection,scene_revision:scene.revision,
        overlay_revision:input.viewport_epoch};
    let grid=Grid{size:mem::size_of::<Grid>() as u32,abi:0x00080301,
      plane_z:0.,minor_step:50.,major_every:5,opacity:0.33,
      line_width_px:0.55,reserved:0,vp:input.view_projection};
    Ok(PreparedScene{_geometry:geometry,_meshes:meshes,_instances:instances,
       _beauty_materials:beauty_materials,_studio_user_lights:studio_user_lights,_emission_colors:emission_colors,
       beauty,draw,_strokes:strokes,overlay,grid,uv_records,frame_records})
 }
 // Render-only stable key for a fixed mesh topology and instance; NOT an
 // authored CAD edge identity. Survives camera orbit without ordinal changes.
 fn derived_edge_stroke_id(id:&str,edge:[u32;2])->u64{
    let mut h=0xcbf29ce484222325u64;
    for b in id.bytes().chain(edge[0].to_le_bytes()).chain(edge[1].to_le_bytes()){
      h=(h^b as u64).wrapping_mul(0x100000001b3);
    }
    h.max(1)
 }
 fn semantic_id(id:&str,part:usize)->u64{
    let mut h=0xcbf29ce484222325u64;
    for b in id.bytes().chain((part as u64).to_le_bytes()){
      h=(h^b as u64).wrapping_mul(0x100000001b3);
    }
    h.max(1)
 }
 pub(super) struct PreparedScene {
    _geometry:Arc<GeometryPodBacking>,
    _meshes:Vec<Mesh>,_instances:Vec<Instance>,pub(super) draw:Draw,
    _beauty_materials:Vec<BeautyMaterial>,_studio_user_lights:Vec<StudioUserLight>,_emission_colors:Vec<EmissionColor>,
    pub(super) beauty:Option<Beauty>,
    _strokes:Vec<Stroke>,pub(super) overlay:Overlay,pub(super) grid:Grid,
    uv_records:Vec<AuthoredUvMesh>,frame_records:Vec<AuthoredFrameMesh>,
 }
 impl PreparedScene {
    pub(super) fn authored_frame_set(&self)->Option<AuthoredFrameSet>{
      if self.frame_records.is_empty(){return None;}
      Some(AuthoredFrameSet{size:mem::size_of::<AuthoredFrameSet>() as u32,abi:0x00010001,mesh_count:self.frame_records.len() as u32,reserved:0,scene_revision:self.draw.scene_revision,meshes:self.frame_records.as_ptr()})
    }
    pub(super) fn authored_uv_set(&self)->Option<AuthoredUvSet>{
      if self.uv_records.is_empty(){return None;}
      Some(AuthoredUvSet{size:mem::size_of::<AuthoredUvSet>() as u32,abi:0x00010001,
       mesh_count:self.uv_records.len() as u32,reserved:0,scene_revision:self.draw.scene_revision,
       meshes:self.uv_records.as_ptr()})
    }
 }

#[cfg(test)]
mod mat196_tests {
 use super::*;
 #[test]
 fn mat196_geometry_pod_arc_identity_and_lifetime(){
   let wire:WireSceneSnapshot=serde_json::from_str(include_str!("../../sdk/rw_render_contracts_0_8/fixtures/authored_frame_scene.json")).unwrap();
   let scene=Arc::new(wire);let mut cache=GeometryPodCache::default();
   let first=cache.prepare(&scene).unwrap();
   let again=cache.prepare(&Arc::clone(&scene)).unwrap();
   assert!(Arc::ptr_eq(&first,&again));
   assert!(first.meshes[0].uv.is_some()&&first.meshes[0].frames.is_some());
   // Same revision is not authority: a different Arc with new content misses.
   let mut changed=(*scene).clone();changed.meshes[0].positions[0]+=0.125;
   let replacement=Arc::new(changed);
   let next=cache.prepare(&replacement).unwrap();
   assert!(!Arc::ptr_eq(&first,&next));
   assert_ne!(first.meshes[0].xyz[0],next.meshes[0].xyz[0]);
   let old_ptr=first.meshes[0].xyz.as_ptr();
   cache.clear();drop(scene);drop(again);
   assert_eq!(old_ptr,first.meshes[0].xyz.as_ptr());
   let mut invalid=(*replacement).clone();invalid.meshes[0].authored_frames.as_mut().unwrap().corner_tangents[3]=0.;
   assert!(cache.prepare(&Arc::new(invalid)).is_err());
   assert!(cache.backing.is_none());
 }
}
