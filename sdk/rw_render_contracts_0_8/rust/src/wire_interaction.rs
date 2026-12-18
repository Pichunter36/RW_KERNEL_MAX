//! 0.8 portable JSON DTOs for physical viewport, overlay, picking and previews.
//! Validated independently of RW_KERNEL, MAX, Wry and DXR.
use serde::{Serialize,Deserialize};
use std::collections::BTreeSet;
use crate::wire::CONTRACT;
fn safe_id(v:&str)->bool{!v.is_empty()&&v.len()<=256&&!v.chars().any(char::is_control)}
fn finite_matrix(m:&[f64;16])->bool{m.iter().all(|v|v.is_finite())}

#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct PhysicalRect {pub x:f64,pub y:f64,pub width:u32,pub height:u32}
#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct CoordinateFrame {pub units:String,pub handedness:String,pub up:String}
#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct CameraState {pub kind:String,pub view:[f64;16],pub projection:[f64;16]}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct WireViewportState {
 pub contract:String,pub viewport_id:String,pub epoch:u64,pub rect:PhysicalRect,
 pub dpr:f64,pub frame:CoordinateFrame,pub camera:CameraState,
}
impl WireViewportState {
 pub fn validate(&self)->Result<(),&'static str>{
  if self.contract!=CONTRACT||!safe_id(&self.viewport_id)||self.epoch>9_007_199_254_740_991||
     !self.rect.x.is_finite()||!self.rect.y.is_finite()||
     self.rect.width==0||self.rect.height==0||
     self.rect.width>32768||self.rect.height>32768||
     !self.dpr.is_finite()||self.dpr<=0.0||self.dpr>16.0||
     self.frame.units!="mm"||self.frame.handedness!="RH"||self.frame.up!="Z"||
     self.camera.kind!="ortho"&&self.camera.kind!="perspective"||
     !finite_matrix(&self.camera.view)||!finite_matrix(&self.camera.projection){
    return Err("RW_RENDER_VIEWPORT_INVALID");
  }
  Ok(())
 }
 pub fn parse_json(s:&str)->Result<Self,String>{
  let v:Self=serde_json::from_str(s).map_err(|_|"RW_RENDER_VIEWPORT_JSON_INVALID".to_string())?;
  v.validate().map_err(|e|e.to_string())?;Ok(v)
 }
 pub fn json(&self)->Result<String,String>{
  self.validate().map_err(|e|e.to_string())?;
  serde_json::to_string(self).map_err(|_|"RW_RENDER_VIEWPORT_JSON_INVALID".into())
 }
}

#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct WireOverlayCommand {
 pub id:String,pub kind:String,pub space:String,
 #[serde(default)]pub priority:u64,
 #[serde(default)]pub color:Option<[f64;4]>,
 #[serde(default)]pub width_px:Option<f64>,
 // I4 additive, renderer-neutral geometry: one topological edge or one gizmo stroke.
 #[serde(default)]pub points_world:Option<[[f64;3];2]>,
 #[serde(default)]pub anchor_world:Option<[f64;3]>,
 #[serde(default)]pub offsets_px:Option<[[f64;2];2]>,
 #[serde(default)]pub semantic_key:Option<String>,
}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct WireOverlayBuffer {
 pub contract:String,pub viewport_id:String,pub epoch:u64,pub commands:Vec<WireOverlayCommand>,
}
impl WireOverlayBuffer {
 pub fn validate(&self)->Result<(),&'static str>{
  if self.contract!=CONTRACT||!safe_id(&self.viewport_id)||self.epoch>9_007_199_254_740_991||
     self.commands.len()>250_000{return Err("RW_RENDER_OVERLAY_INVALID")}
  let kinds=["line","polyline","arc","marker","bounds","gizmo","grid","label-anchor"];
  let mut ids=BTreeSet::new();
  for command in &self.commands {
   if !safe_id(&command.id)||!ids.insert(command.id.as_str())||
      !kinds.contains(&command.kind.as_str())||
      command.space!="world"&&command.space!="screen"||
      command.priority>9_007_199_254_740_991||
      command.color.as_ref().is_some_and(|c|c.iter().any(|v|!v.is_finite()))||
      command.width_px.is_some_and(|n|!n.is_finite()||n<=0.0)||
      command.semantic_key.as_ref().is_some_and(|k|!safe_id(k))||
      command.points_world.as_ref().is_some_and(|pts|
          pts.iter().flat_map(|p|p.iter()).any(|n|!n.is_finite()))||
      command.anchor_world.as_ref().is_some_and(|p|p.iter().any(|n|!n.is_finite()))||
      command.offsets_px.as_ref().is_some_and(|pts|
          pts.iter().flat_map(|p|p.iter()).any(|n|!n.is_finite()))||
      (command.anchor_world.is_some()!=command.offsets_px.is_some()){
    return Err("RW_RENDER_OVERLAY_COMMAND_INVALID");
   }
  }
  Ok(())
 }
 pub fn parse_json(s:&str)->Result<Self,String>{
  let v:Self=serde_json::from_str(s).map_err(|_|"RW_RENDER_OVERLAY_JSON_INVALID".to_string())?;
  v.validate().map_err(|e|e.to_string())?;Ok(v)
 }
}

#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct WirePickRequest {
 pub contract:String,pub viewport_id:String,pub epoch:u64,
 pub pointer_epoch:u64,pub xy_physical:[f64;2],pub filters:Vec<String>,
}
impl WirePickRequest {
 pub fn validate(&self)->Result<(),&'static str>{
  if self.contract!=CONTRACT||!safe_id(&self.viewport_id)||
    self.epoch>9_007_199_254_740_991||self.pointer_epoch>9_007_199_254_740_991||
    self.xy_physical.iter().any(|v|!v.is_finite())||
    self.filters.iter().any(|id|!safe_id(id)){
   return Err("RW_RENDER_PICK_REQUEST_INVALID")
  }
  Ok(())
 }
}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct WireMaterialPreviewRequest {
 pub contract:String,pub request_id:String,pub material_id:String,
 pub primitive:String,pub width:u32,pub height:u32,pub environment_id:String,
}
impl WireMaterialPreviewRequest{
 pub fn validate(&self)->Result<(),&'static str>{
  if self.contract!=CONTRACT||!safe_id(&self.request_id)||!safe_id(&self.material_id)||
    !["box","sphere","cylinder","custom"].contains(&self.primitive.as_str())||
    self.width==0||self.height==0||self.width>4096||self.height>4096||
    !safe_id(&self.environment_id){return Err("RW_RENDER_MATERIAL_PREVIEW_INVALID")}
  Ok(())
 }
}

#[cfg(test)]
mod tests{
 use super::*;
 const VIEW:&str=include_str!("../../fixtures/viewport_4k.json");
 const OVERLAY:&str=include_str!("../../fixtures/overlay.json");
 #[test]fn physical_4k_viewport_round_trips_js_fixture(){
  let v=WireViewportState::parse_json(VIEW).unwrap();
  assert_eq!(v.rect.width,3840);assert_eq!(v.dpr,2.0);
  assert_eq!(WireViewportState::parse_json(&v.json().unwrap()).unwrap().camera.kind,"ortho");
 }
 #[test]fn overlay_fixture_preserves_native_gizmo_style(){
  let o=WireOverlayBuffer::parse_json(OVERLAY).unwrap();
  assert_eq!(o.commands.len(),3);assert_eq!(o.commands[2].kind,"gizmo");
  assert_eq!(o.commands[2].width_px,Some(1.5));
 }
 #[test]fn invalid_frame_and_negative_line_width_are_rejected(){
  let mut view=WireViewportState::parse_json(VIEW).unwrap();view.frame.up="Y".into();
  assert_eq!(view.validate(),Err("RW_RENDER_VIEWPORT_INVALID"));
  let mut overlay=WireOverlayBuffer::parse_json(OVERLAY).unwrap();
  overlay.commands[1].width_px=Some(-1.0);
  assert_eq!(overlay.validate(),Err("RW_RENDER_OVERLAY_COMMAND_INVALID"));
 }
}
