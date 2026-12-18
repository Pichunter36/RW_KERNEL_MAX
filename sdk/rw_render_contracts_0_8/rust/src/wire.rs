//! Canonical 0.8 JSON value transport shared between Rust and JS.
//! No RW_KERNEL, RW_KERNEL_GPU, RW_KERNEL_MAX, window or graphics API imports.
use serde::{Serialize,Deserialize};
use std::collections::BTreeSet;
pub const CONTRACT:&str="rw.render/0.8";
// Explicit variant: old consumers reject the scene rather than ignoring UV.
pub const AUTHORED_UV_SCENE:&str="rw.render/0.8+authored-uv/1";
pub const AUTHORED_UV_CONTRACT:&str="RW_AUTHORED_UV_0.1";
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct WireAuthoredUv {pub contract:String,pub units:String,pub reference_mm:f64,pub corner_uv:Vec<f64>}
fn present_uv<'de,D:serde::Deserializer<'de>>(d:D)->Result<Option<WireAuthoredUv>,D::Error>{
 WireAuthoredUv::deserialize(d).map(Some) // null is not an explicit absence
}
pub fn uv_f32(v:f64)->bool{let f=v as f32;v.is_finite()&&f.is_finite()&&(v==0.||f!=0.)}
impl WireAuthoredUv {
 pub fn validate(&self,count:usize)->Result<(),&'static str>{
  if self.contract!=AUTHORED_UV_CONTRACT||count==0||count%3!=0||count>6_000_000||
     self.corner_uv.len()!=count*2||!self.corner_uv.iter().copied().all(uv_f32)||
     !uv_f32(self.reference_mm)||(match self.units.as_str(){"METRIC_METRES"=>self.reference_mm!=1000.,"NORMALIZED"=>self.reference_mm<=0.,_=>true}){
   return Err("RW_RENDER_AUTHORED_UV_INVALID");
  } Ok(())
 }
}
pub const AUTHORED_FRAME_SCENE:&str="rw.render/0.8+authored-frames/1";
pub const AUTHORED_FRAME_CONTRACT:&str="RW_AUTHORED_SHADING_FRAME_0.1";
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct WireAuthoredFrames {pub contract:String,pub corner_normals:Vec<f64>,pub corner_tangents:Vec<f64>}
fn present_frames<'de,D:serde::Deserializer<'de>>(d:D)->Result<Option<WireAuthoredFrames>,D::Error>{
 WireAuthoredFrames::deserialize(d).map(Some)
}
impl WireAuthoredFrames {
 pub fn validate(&self,count:usize)->Result<(),&'static str>{
  let err="RW_RENDER_AUTHORED_FRAME_INVALID";
  if self.contract!=AUTHORED_FRAME_CONTRACT||count==0||count%3!=0||count>6_000_000||
     self.corner_normals.len()!=count*3||self.corner_tangents.len()!=count*4||
     !self.corner_normals.iter().chain(self.corner_tangents.iter()).copied().all(uv_f32){return Err(err);}
  for i in 0..count {
   let n=&self.corner_normals[i*3..i*3+3];let t=&self.corner_tangents[i*4..i*4+4];
   let n=[n[0],n[1],n[2]].map(|x|x as f32 as f64);
   let xyz=[t[0],t[1],t[2]].map(|x|x as f32 as f64);
   let nl=n.iter().map(|x|x*x).sum::<f64>().sqrt();let tl=xyz.iter().map(|x|x*x).sum::<f64>().sqrt();
   let nt=n.iter().zip(xyz.iter()).map(|(a,b)|a*b).sum::<f64>();
   if (nl-1.).abs()>1e-3||(tl-1.).abs()>1e-3||nt.abs()>1e-3||
      (t[3]!=1.&&t[3]!=-1.)||t[3]!=self.corner_tangents[(i-i%3)*4+3]{return Err(err);}
  }Ok(())
 }
}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase")]
pub struct RenderEpochs {pub geometry:u64,pub transform:u64,pub appearance:u64}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct WireMesh {pub id:String,pub positions:Vec<f64>,pub indices:Vec<u32>,
 #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="present_uv")]
 pub authored_uv:Option<WireAuthoredUv>,
 #[serde(default,skip_serializing_if="Option::is_none",deserialize_with="present_frames")]
 pub authored_frames:Option<WireAuthoredFrames>}

#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct WireMaterial {
 pub id:String,pub base_color:[f64;4],pub metallic:f64,pub roughness:f64,
}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct WireLight {pub id:String,pub kind:String,pub direction:Option<[f64;3]>}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct WireInstance {
 pub id:String,pub mesh_id:String,pub material_id:Option<String>,pub transform:[f64;16],
}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct WireSceneSnapshot {
 pub contract:String,pub scene_id:String,pub revision:u64,pub epochs:RenderEpochs,
 pub units:String,pub up:String,pub handedness:String,
 pub meshes:Vec<WireMesh>,pub materials:Vec<WireMaterial>,
 pub lights:Vec<WireLight>,pub instances:Vec<WireInstance>,
}
fn safe_id(v:&str)->bool{!v.is_empty()&&v.len()<=256&&!v.chars().any(char::is_control)}
impl WireSceneSnapshot {
 pub fn validate(&self)->Result<(),&'static str>{
  let has_uv=self.meshes.iter().any(|m|m.authored_uv.is_some());
  let has_frames=self.meshes.iter().any(|m|m.authored_frames.is_some());
  if self.contract!=(if has_frames{AUTHORED_FRAME_SCENE}else if has_uv{AUTHORED_UV_SCENE}else{CONTRACT})||!safe_id(&self.scene_id)||
     self.units!="mm"||self.up!="Z"||self.handedness!="RH"||
     self.meshes.len()>10_000||self.instances.len()>20_000||
     self.materials.len()>4096||self.lights.len()>4096 {
    return Err("RW_RENDER_SCENE_HEADER_INVALID");
  }
  let mut mesh_ids=BTreeSet::new();let mut mat_ids=BTreeSet::new();
  let mut instance_ids=BTreeSet::new();let mut light_ids=BTreeSet::new();
  let mut triangle_count=0usize;let mut payload_bytes=0usize;
  for m in &self.meshes {
   if !safe_id(&m.id)||!mesh_ids.insert(m.id.as_str())||
      m.positions.len()%3!=0||
      m.indices.len()%3!=0||
      m.positions.iter().any(|v|!v.is_finite())||
      m.indices.iter().any(|&idx|idx as usize>=m.positions.len()/3){
    return Err("RW_RENDER_MESH_INVALID");
   }
   triangle_count=triangle_count.checked_add(m.indices.len()/3).ok_or("RW_RENDER_MESH_INVALID")?;
   payload_bytes=payload_bytes.checked_add(m.positions.len()*8)
      .and_then(|n|n.checked_add(m.indices.len()*4)).ok_or("RW_RENDER_MESH_INVALID")?;
   if let Some(frames)=&m.authored_frames{
    if m.authored_uv.is_none(){return Err("RW_RENDER_AUTHORED_FRAME_INVALID");}
    frames.validate(m.indices.len())?;
    payload_bytes=payload_bytes.checked_add((frames.corner_normals.len()+frames.corner_tangents.len())*8).ok_or("RW_RENDER_AUTHORED_FRAME_INVALID")?;
   }
   if let Some(uv)=&m.authored_uv{
    uv.validate(m.indices.len())?;
    if m.positions.len()/3>2_000_000||m.positions.is_empty(){return Err("RW_RENDER_AUTHORED_UV_INVALID");}
    payload_bytes=payload_bytes.checked_add(uv.corner_uv.len()*8).ok_or("RW_RENDER_AUTHORED_UV_INVALID")?;
   }
  }
  if triangle_count>2_000_000||payload_bytes>256*1024*1024 {
   return Err("RW_RENDER_MESH_INVALID");
  }
  for m in &self.materials {
   if !safe_id(&m.id)||!mat_ids.insert(m.id.as_str())||
      m.base_color.iter().any(|v|!v.is_finite()||*v<0.||*v>1.)||
      !m.metallic.is_finite()||!(0.0..=1.0).contains(&m.metallic)||
      !m.roughness.is_finite()||!(0.0..=1.0).contains(&m.roughness) {
     return Err("RW_RENDER_MATERIAL_INVALID");
   }
  }
  for l in &self.lights {
   if !safe_id(&l.id)||!light_ids.insert(l.id.as_str())||
      l.direction.is_some_and(|v|v.iter().any(|x|!x.is_finite())){
    return Err("RW_RENDER_LIGHT_INVALID");
   }
  }
  for i in &self.instances {
   if !safe_id(&i.id)||!instance_ids.insert(i.id.as_str())||
      !mesh_ids.contains(i.mesh_id.as_str())||
      i.material_id.as_deref().is_some_and(|id|!mat_ids.contains(id))||
      i.transform.iter().any(|v|!v.is_finite()) {
     return Err("RW_RENDER_INSTANCE_INVALID");
   }
  }
  if self.meshes.iter().any(|m|m.authored_uv.is_some()&&!self.instances.iter().any(|i|i.mesh_id==m.id)){
   return Err("RW_RENDER_AUTHORED_UV_UNUSED_MESH");
  }
  Ok(())
 }
 pub fn parse_json(raw:&str)->Result<Self,String>{
  let value:Self=serde_json::from_str(raw).map_err(|_|"RW_RENDER_SCENE_JSON_INVALID".to_string())?;
  value.validate().map_err(str::to_owned)?;
  Ok(value)
 }
 pub fn json(&self)->Result<String,String>{
  self.validate().map_err(str::to_owned)?;
  serde_json::to_string(self).map_err(|_|"RW_RENDER_SCENE_JSON_INVALID".into())
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 const BOX:&str=include_str!("../../fixtures/box_scene.json");
 #[test]fn js_box_fixture_round_trips(){
  let scene=WireSceneSnapshot::parse_json(BOX).unwrap();
  assert_eq!(scene.scene_id,"synthetic.box.01");
  assert_eq!(scene.meshes[0].indices.len(),36);
  let reparsed=WireSceneSnapshot::parse_json(&scene.json().unwrap()).unwrap();
  assert_eq!(reparsed.epochs,scene.epochs);
 }
 #[test]fn authored_uv_variant_roundtrip_and_fail_closed(){
  let raw=include_str!("../../fixtures/authored_uv_scene.json");
  let scene=WireSceneSnapshot::parse_json(raw).unwrap();
  let re=WireSceneSnapshot::parse_json(&scene.json().unwrap()).unwrap();
  assert_eq!(re.meshes[0].authored_uv.as_ref().unwrap().corner_uv.len(),12);
  let mut invalid=scene.clone();invalid.contract=CONTRACT.into();assert!(invalid.validate().is_err());
  let mut invalid=scene.clone();invalid.meshes[0].authored_uv.as_mut().unwrap().corner_uv.pop();assert!(invalid.validate().is_err());
  let mut invalid=scene.clone();invalid.meshes[0].authored_uv.as_mut().unwrap().reference_mm=1e-100;assert!(invalid.validate().is_err());
  let mut invalid=scene.clone();invalid.instances.clear();assert!(invalid.validate().is_err());
  let mut value:serde_json::Value=serde_json::from_str(raw).unwrap();
  value["meshes"][0]["authoredUv"]=serde_json::Value::Null;
  assert!(WireSceneSnapshot::parse_json(&value.to_string()).is_err());
  let old=WireSceneSnapshot::parse_json(BOX).unwrap();assert!(!old.json().unwrap().contains("authoredUv"));
 }
 #[test]fn authored_frame_variant_roundtrip_and_rejection(){
  let raw=include_str!("../../fixtures/authored_frame_scene.json");
  let scene=WireSceneSnapshot::parse_json(raw).unwrap();
  let re=WireSceneSnapshot::parse_json(&scene.json().unwrap()).unwrap();
  assert_eq!(re.meshes[0].authored_frames.as_ref().unwrap().corner_tangents.len(),24);
  let mut bad=scene.clone();bad.contract=AUTHORED_UV_SCENE.into();assert!(bad.validate().is_err());
  let mut bad=scene.clone();bad.meshes[0].authored_uv=None;assert!(bad.validate().is_err());
  let mut bad=scene.clone();bad.meshes[0].authored_frames.as_mut().unwrap().corner_tangents[3]=-1.;assert!(bad.validate().is_err());
  let mut bad:serde_json::Value=serde_json::from_str(raw).unwrap();bad["meshes"][0]["authoredFrames"]=serde_json::Value::Null;
  assert!(WireSceneSnapshot::parse_json(&bad.to_string()).is_err());
 }
 #[test]fn rejects_bad_mesh_indices(){
  let mut scene=WireSceneSnapshot::parse_json(BOX).unwrap();
  scene.meshes[0].indices[0]=u32::MAX;
  assert_eq!(scene.validate(),Err("RW_RENDER_MESH_INVALID"));
 }
 #[test]fn rejects_missing_instance_mesh(){
  let mut scene=WireSceneSnapshot::parse_json(BOX).unwrap();
  scene.instances[0].mesh_id="missing".into();
  assert_eq!(scene.validate(),Err("RW_RENDER_INSTANCE_INVALID"));
 }
}
