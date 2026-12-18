//! Compatibility DTO for the already Windows-validated 0.7 DXR plugin.
//! These are DATA types, not RW_KERNEL types. This module is intentionally
//! quarantined from the canonical rw.render/0.8 scene/wire DTOs and will be
//! retired after native raster + Beauty accept RenderSceneSnapshot directly.
use serde::{Serialize,Deserialize};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_RENDER_OBJECTS:usize=20_000;
pub const MAX_SCENE_GEOMETRY_BYTES:usize=192*1024*1024;
#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct NativeRenderMesh {pub geometry_key:u64,pub vertices:Vec<[f32;3]>,pub indices:Vec<u32>}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct NativeRenderInstance {
 pub object_id:String,pub geometry_key:u64,pub geometry_revision:u64,
 pub world_transform:[f32;16],pub display_color:[f32;3],
}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct NativeRenderIssue {pub object_id:String,pub code:String}
#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct NativeRenderScene {
 pub document_revision:u64,pub meshes:Vec<NativeRenderMesh>,
 pub instances:Vec<NativeRenderInstance>,pub issues:Vec<NativeRenderIssue>,
 pub geometry_bytes:usize,pub triangle_count:usize,
}
#[derive(Debug,Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub struct NativeRenderSceneInfo {
 pub contract:&'static str,pub document_revision:u64,pub unique_meshes:usize,
 pub instances:usize,pub triangles:usize,pub geometry_bytes:usize,
 pub issues:Vec<NativeRenderIssue>,
}
impl NativeRenderScene{
 pub fn info(&self)->NativeRenderSceneInfo {
  NativeRenderSceneInfo{contract:"rw.kernel.render-scene/0.2",
   document_revision:self.document_revision,unique_meshes:self.meshes.len(),
   instances:self.instances.len(),triangles:self.triangle_count,
   geometry_bytes:self.geometry_bytes,issues:self.issues.clone()}
 }
 pub fn validate(&self)->Result<(),String>{
  if self.meshes.len()>10_000||self.instances.len()>MAX_RENDER_OBJECTS ||
     self.geometry_bytes>MAX_SCENE_GEOMETRY_BYTES{return Err("RW_GPU_SCENE_BUDGET".into())}
  let mut keys=BTreeSet::new();let mut actual_bytes=0usize;let mut tris=0usize;
  for mesh in &self.meshes {
   if !keys.insert(mesh.geometry_key)||mesh.vertices.is_empty()||mesh.indices.is_empty()||
      mesh.indices.len()%3!=0||mesh.indices.iter().any(|&n|n as usize>=mesh.vertices.len())||
      mesh.vertices.iter().flatten().any(|v|!v.is_finite()){
      return Err("RW_GPU_INVALID_MESH".into());
   }
   actual_bytes=actual_bytes.checked_add(mesh.vertices.len().checked_mul(12).ok_or("RW_GPU_MEMORY_OVERFLOW")?)
       .and_then(|n|n.checked_add(mesh.indices.len().checked_mul(4)?))
       .ok_or("RW_GPU_MEMORY_OVERFLOW")?;
   tris=tris.checked_add(mesh.indices.len()/3).ok_or("RW_GPU_MEMORY_OVERFLOW")?;
  }
  let mut ids=BTreeSet::new();
  for i in &self.instances {
   if i.object_id.is_empty()||!ids.insert(i.object_id.as_str())||!keys.contains(&i.geometry_key)||
      i.world_transform.iter().any(|v|!v.is_finite())||
      i.display_color.iter().any(|v|!v.is_finite()){
      return Err("RW_GPU_INVALID_INSTANCE".into())
   }
  }
  if actual_bytes!=self.geometry_bytes||tris!=self.triangle_count {
   return Err("RW_GPU_SCENE_COUNTER_MISMATCH".into());
  }
  Ok(())
 }
}
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct NativePreviewMaterial {
 pub id:String,pub base_color_linear:[f32;3],pub metallic:f32,
 pub roughness:f32,pub clearcoat:f32,
 /// Scene-linear radiance scale; zero preserves legacy material.
 #[serde(default)] pub emission_strength:f32,
 #[serde(default,skip_serializing_if="Option::is_none")] pub emission_color_linear:Option<[f32;3]>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub optical_profile:Option<serde_json::Value>,
}
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct NativeStudioLightDetail {
 pub color_linear:[f32;3],pub width_scale:f32,pub height_scale:f32,
}
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct NativeStudioLightPose {
 pub offset_r:[f32;3],
 // Serde camelCase would emit rotationDegXyz, which breaks the public JS/Appearance
 // rotationDegXYZ field and fails Tauri deny_unknown_fields during viewport startup.
 // Read the accidentally exposed spelling for compatibility; write the canonical key.
 #[serde(rename="rotationDegXYZ",alias="rotationDegXyz")]
 pub rotation_deg_xyz:[f32;3],
}
// LIGHT-3: transient native view of persistent Studio user lights.
// Never author a Scene Light or mutate geometry through this DTO.
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct NativeStudioUserLight {
 pub light_uid:String,pub name:String,pub enabled:bool,pub intensity:f32,
 pub color_linear:[f32;3],pub width_scale:f32,pub height_scale:f32,
 pub offset_r:[f32;3],
 #[serde(rename="rotationDegXYZ",alias="rotationDegXyz")]
 pub rotation_deg_xyz:[f32;3],
}
pub fn default_studio_light_poses()->[NativeStudioLightPose;3]{
 std::array::from_fn(|_|NativeStudioLightPose{offset_r:[0.;3],rotation_deg_xyz:[0.;3]})
}
pub fn default_studio_light_details()->[NativeStudioLightDetail;3]{
 [NativeStudioLightDetail{color_linear:[1.,0.96,0.91],width_scale:1.,height_scale:1.},
  NativeStudioLightDetail{color_linear:[0.76,0.84,1.],width_scale:1.,height_scale:1.},
  NativeStudioLightDetail{color_linear:[1.,1.,1.],width_scale:1.,height_scale:1.}]
}
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct NativePreviewLighting {
 pub mode:String,pub exposure:f32,pub environment:f32,
 pub key:f32,pub fill:f32,pub rim:f32,pub ambient:f32,
 #[serde(default="rt6_default_softbox_size")]pub key_size:f32,
 #[serde(default="rt6_default_softbox_size")]pub fill_size:f32,
 #[serde(default="rt6_default_softbox_size")]pub rim_size:f32,
 #[serde(default="rt6_default_rig_mode")]pub studio_rig_mode:String,
 #[serde(default)]pub studio_rig_azimuth_deg:f32,
 #[serde(default="default_studio_light_details")]pub studio_light_details:[NativeStudioLightDetail;3],
 #[serde(default="default_studio_light_poses")]pub studio_light_poses:[NativeStudioLightPose;3],
 #[serde(default)]pub user_studio_lights:Vec<NativeStudioUserLight>,
}
fn rt6_default_softbox_size()->f32{1.0}
fn rt6_default_rig_mode()->String{"CAMERA_FOLLOW".into()}
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct NativeRenderAppearance {
 pub materials:Vec<NativePreviewMaterial>,
 pub assignments:BTreeMap<String,String>,pub lighting:NativePreviewLighting,
}
impl NativeRenderAppearance {
 pub fn has_assigned_optics(&self)->bool{self.assignments.values().any(|id|self.materials.iter().any(|m|m.id==*id&&m.optical_profile.is_some()))}
 pub fn reject_assigned_optics(&self)->Result<(),String>{if self.has_assigned_optics(){Err("RW_PBR_TARGET_REQUIRES_RAW107".into())}else{Ok(())}}
 pub fn validate(&self,scene:&NativeRenderScene)->Result<(),String>{
  let instances=scene.instances.iter().map(|i|i.object_id.as_str()).collect::<BTreeSet<_>>();
  self.validate_for_instance_ids(&instances)
 }
 /// Scene-independent appearance validation for the RW_KERNEL_MAX marshalling boundary.
 /// Only borrowed instance IDs are inspected: no GPU mesh clone or kernel dependency.
 pub fn validate_for_instance_ids(&self,instances:&BTreeSet<&str>)->Result<(),String>{
  if self.materials.len()>256||self.assignments.len()>MAX_RENDER_OBJECTS {
   return Err("NATIVE_BEAUTY_APPEARANCE_BUDGET".into())
  }
  let range=|v:f32,low:f32,high:f32|v.is_finite()&&v>=low&&v<=high;
  let mut ids=BTreeSet::new();
  for m in &self.materials {
   if m.id.is_empty()||m.id.len()>128||!ids.insert(m.id.as_str()){
    return Err("NATIVE_BEAUTY_MATERIAL_ID_INVALID".into())
   }
   if m.emission_color_linear.is_some_and(|c|c.iter().any(|&v|!range(v,0.,1.)))||m.base_color_linear.iter().any(|&v|!range(v,0.,1.))||
      !range(m.metallic,0.,1.)||!range(m.roughness,0.04,1.)||!range(m.clearcoat,0.,1.)||!range(m.emission_strength,0.,16.){
    return Err("NATIVE_BEAUTY_MATERIAL_VALUE_INVALID".into())
   }
  }
  for (id,mid) in &self.assignments {
   if !instances.contains(id.as_str())||!ids.contains(mid.as_str()){
    return Err("NATIVE_BEAUTY_MATERIAL_ASSIGNMENT_INVALID".into())
   }
  }
  let l=&self.lighting;
  if !matches!(l.mode.as_str(),"HDRI"|"STUDIO"|"STUDIO_HDRI"|"LIGHTS") ||
     !range(l.exposure,0.25,4.)||!range(l.environment,0.,3.)||
     ![l.key,l.fill,l.rim].iter().all(|&v|range(v,0.,8.))||
     !range(l.ambient,0.,2.)||
     ![l.key_size,l.fill_size,l.rim_size].iter().all(|&v|range(v,0.25,3.0))||
     !matches!(l.studio_rig_mode.as_str(),"CAMERA_FOLLOW"|"WORLD_LOCKED")||
     !range(l.studio_rig_azimuth_deg,0.,360.)||
     l.studio_light_details.iter().any(|d|
       d.color_linear.iter().any(|&v|!range(v,0.,1.))||
       !range(d.width_scale,0.25,3.)||!range(d.height_scale,0.25,3.))||
     l.studio_light_poses.iter().any(|p|
       p.offset_r.iter().any(|&v|!range(v,-3.,3.))||
       p.rotation_deg_xyz.iter().any(|&v|!range(v,-180.,180.)))||
     l.user_studio_lights.len()>253 {

     return Err("NATIVE_BEAUTY_LIGHTING_INVALID".into());
  }
  let mut seen_users=BTreeSet::new();
  for light in &l.user_studio_lights {
   if !light.light_uid.starts_with("studio:user-")||light.light_uid.len()>48||
      (light.light_uid.len()<16||!light.light_uid[12..].bytes().all(|b|b.is_ascii_digit()))||
      !seen_users.insert(light.light_uid.as_str())||
      light.name.trim().is_empty()||light.name.len()>64||light.name.chars().any(char::is_control)||
      !range(light.intensity,0.,8.)||!range(light.width_scale,0.25,3.)||!range(light.height_scale,0.25,3.)||
      light.color_linear.iter().any(|&v|!range(v,0.,1.))||
      light.offset_r.iter().any(|&v|!range(v,-3.,3.))||
      light.rotation_deg_xyz.iter().any(|&v|!range(v,-180.,180.)) {
       return Err("NATIVE_BEAUTY_STUDIO_USER_LIGHT_INVALID".into());
   }
  }
  Ok(())
 }
}

#[cfg(test)]
mod s4b_appearance_tests {
 use super::*;
 #[test]
 fn appearance_abi_validates_without_a_geometry_copy() {
  let mut ids=BTreeSet::new();ids.insert("object-1");
  let mut a=NativeRenderAppearance{
   materials:vec![NativePreviewMaterial{id:"mat".into(),base_color_linear:[0.5,0.3,0.1],metallic:0.,roughness:0.5,clearcoat:0.,emission_strength:0.,emission_color_linear:None,optical_profile:None}],
   assignments:BTreeMap::from([("object-1".into(),"mat".into())]),
   lighting:NativePreviewLighting{mode:"STUDIO".into(),exposure:1.,environment:1.,key:1.,fill:1.,rim:1.,ambient:0.4,key_size:1.,fill_size:1.,rim_size:1.,studio_rig_mode:"CAMERA_FOLLOW".into(),studio_rig_azimuth_deg:0.,studio_light_details:default_studio_light_details(),studio_light_poses:default_studio_light_poses(),user_studio_lights:vec![]},
  };
  assert!(a.validate_for_instance_ids(&ids).is_ok());
  a.materials[0].emission_strength=8.;
  assert!(a.validate_for_instance_ids(&ids).is_ok());
  a.materials[0].emission_strength=17.;
  assert_eq!(a.validate_for_instance_ids(&ids).unwrap_err(),"NATIVE_BEAUTY_MATERIAL_VALUE_INVALID");
  a.materials[0].emission_strength=0.;
  a.materials[0].emission_color_linear=Some([0.0,0.5,1.0]);
  assert!(a.validate_for_instance_ids(&ids).is_ok());
  a.materials[0].emission_color_linear=Some([0.0,1.1,0.0]);
  assert_eq!(a.validate_for_instance_ids(&ids).unwrap_err(),"NATIVE_BEAUTY_MATERIAL_VALUE_INVALID");
  a.materials[0].emission_color_linear=None;
  a.materials[0].metallic=f32::NAN;
  assert_eq!(a.validate_for_instance_ids(&ids).unwrap_err(),"NATIVE_BEAUTY_MATERIAL_VALUE_INVALID");
  a.materials[0].metallic=0.;
  a.assignments.insert("missing".into(),"mat".into());
  assert_eq!(a.validate_for_instance_ids(&ids).unwrap_err(),"NATIVE_BEAUTY_MATERIAL_ASSIGNMENT_INVALID");
 }
}

#[cfg(test)]
mod light2b_pose_serde_wire_tests {
 use super::*;
 #[test]
 fn canonical_pose_key_roundtrips_in_tauri_appearance_dto() {
  let pose=NativeStudioLightPose{offset_r:[0.,0.5,0.],rotation_deg_xyz:[0.,30.,0.]};
  let value=serde_json::to_value(&pose).unwrap();
  assert!(value.get("rotationDegXYZ").is_some());
  assert!(value.get("rotationDegXyz").is_none());
  let restored:NativeStudioLightPose=serde_json::from_value(value).unwrap();
  assert_eq!(restored,pose);
 }
 #[test]
 fn canonical_ui_wire_is_accepted_and_unknown_fields_are_rejected() {
  let canonical=serde_json::json!({"offsetR":[0.,0.,0.],"rotationDegXYZ":[0.,0.,0.]});
  assert!(serde_json::from_value::<NativeStudioLightPose>(canonical).is_ok());
  let historical=serde_json::json!({"offsetR":[0.,0.,0.],"rotationDegXyz":[0.,0.,0.]});
  assert!(serde_json::from_value::<NativeStudioLightPose>(historical).is_ok());
  let invalid=serde_json::json!({"offsetR":[0.,0.,0.],"rotationDegXYZZ":[0.,0.,0.]});
  assert!(serde_json::from_value::<NativeStudioLightPose>(invalid).is_err());
 }
}
