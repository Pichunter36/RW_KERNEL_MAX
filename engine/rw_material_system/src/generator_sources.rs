//! USS Stage I: scene-authoring identities, not runtime images or resource paths.
//! Exact source authorization and native Plan validation belong to the Host.
use serde::{Deserialize,Serialize};
use serde_json::Value;
use std::collections::{BTreeMap,BTreeSet};
use crate::project_textures::{ProjectTextureBinding,TextureUvTransform,TextureAddressMode};

// GEN-A: legacy wire spelling is intentional; not the native entity name.
pub const SCHEMA:&str="rw.scene.generatorSources/1";
pub const MAX_INSTANCES:usize=128;
pub const MAX_CONNECTIONS:usize=768;
// Initial explicit runtime admission envelope; not an implicit downscale.
pub const MAX_RUNTIME_EXTENT:u32=1024;
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum SourceKind { System, Project }
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct DefinitionRef {pub kind:SourceKind,pub id:String,pub revision:String}
/// The default centers the metric tile on local UV zero. Authored UVs with a
/// corner origin can opt out without touching the source formula or its maps.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub enum GeneratorMappingOrigin { #[default] Centered, UvOrigin }
impl GeneratorMappingOrigin {
 fn is_centered(&self)->bool{*self==Self::Centered}
 pub fn uv_transform(self)->Option<TextureUvTransform>{match self{
  Self::Centered=>Some(TextureUvTransform{rotation_deg:0.0,offset_u:0.5,offset_v:0.5}),
  Self::UvOrigin=>None,
 }}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum GeneratorAddressMode { Wrap, Clamp, Mirror }
impl GeneratorAddressMode {
 pub fn resolve(self)->Option<TextureAddressMode>{match self{Self::Wrap=>None,Self::Clamp=>Some(TextureAddressMode::Clamp),Self::Mirror=>Some(TextureAddressMode::Mirror)}}
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct GeneratorInstance {
 pub id:String,pub name:String,pub definition:DefinitionRef,
 pub overrides:BTreeMap<String,Value>,pub seed:u32,pub tile_size_mm:[f64;2],
 pub width:u32,pub height:u32,
 #[serde(default,skip_serializing_if="GeneratorMappingOrigin::is_centered")] pub mapping_origin:GeneratorMappingOrigin,
 // Absolute normalized offset/rotation, using the same contract as static maps.
 // Explicit identity is allowed here: it overrides the centered default.
 #[serde(default,skip_serializing_if="Option::is_none")] pub mapping_transform:Option<TextureUvTransform>,
 #[serde(default,skip_serializing_if="Option::is_none")] pub mapping_address:Option<GeneratorAddressMode>,
}
impl GeneratorInstance {
 pub fn uv_transform(&self)->Option<TextureUvTransform>{self.mapping_transform.or_else(||self.mapping_origin.uv_transform()).filter(|v|*v!=TextureUvTransform::default())}
 pub fn address_mode(&self,boundary:&str)->Option<TextureAddressMode>{match self.mapping_address{Some(m)=>m.resolve(),None=>(boundary=="clamp").then_some(TextureAddressMode::Clamp)}}
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct GeneratorConnection {pub instance_id:String,pub output_id:String,pub material_id:String,pub input:String,pub channels:String}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct SceneGeneratorSources {pub schema:String,pub instances:Vec<GeneratorInstance>,pub connections:Vec<GeneratorConnection>}
impl Default for SceneGeneratorSources{fn default()->Self{Self{schema:SCHEMA.into(),instances:Vec::new(),connections:Vec::new()}}}
fn hex(s:&str,n:usize)->bool{s.len()==n&&s.bytes().all(|c|c.is_ascii_digit()||(b'a'..=b'f').contains(&c))}
fn id(s:&str)->bool{s.len()<=64&&s.as_bytes().first().is_some_and(|c|c.is_ascii_alphabetic())&&s.bytes().all(|c|c.is_ascii_alphanumeric()||b"_.-".contains(&c))}
fn value(v:&Value)->bool{
 match v{
  Value::Bool(_)=>true,
  Value::Number(n)=>n.as_f64().is_some_and(f64::is_finite),
  Value::String(s)=>s.len()<=256&&!s.chars().any(char::is_control),
  Value::Array(a)=>{
   if (1..=4).contains(&a.len())&&a.iter().all(|x|x.is_number()&&value(x)){return true;}
   (2..=64).contains(&a.len())&&a.iter().all(|x|{
    let Some(o)=x.as_object() else{return false;};
    o.len()==2&&o.get("position").and_then(Value::as_f64).is_some_and(|p|(0.0..=1.0).contains(&p))&&
     o.get("color").and_then(Value::as_array).is_some_and(|c|c.len()==3&&c.iter().all(|n|n.is_number()&&value(n)))
   })
  },
  _=>false,
 }
}
impl SceneGeneratorSources{
 pub fn validate(&self,users:&BTreeSet<&str>,static_bindings:&[ProjectTextureBinding])->Result<(),String>{
  if self.schema!=SCHEMA||self.instances.len()>MAX_INSTANCES||self.connections.len().saturating_add(static_bindings.len())>MAX_CONNECTIONS{return Err("USS_SCENE_SOURCE_BUDGET".into());}
  let mut instances=BTreeSet::new();
  for i in &self.instances{
   if !i.id.strip_prefix("gi_").is_some_and(|s|hex(s,32))||!instances.insert(i.id.as_str())||i.name.trim().is_empty()||i.name.chars().count()>160||i.name.chars().any(char::is_control)||!id(&i.definition.id)||!hex(&i.definition.revision,64)||i.definition.kind==SourceKind::Project&&!i.definition.id.strip_prefix("graph_").is_some_and(|s|hex(s,32))||i.overrides.len()>128||!i.overrides.iter().all(|(k,v)|id(k)&&value(v))||!i.tile_size_mm.iter().all(|v|v.is_finite()&&(1.0..=10000.0).contains(v))||!(1..=MAX_RUNTIME_EXTENT).contains(&i.width)||!(1..=MAX_RUNTIME_EXTENT).contains(&i.height){return Err("USS_INSTANCE_INVALID".into());}
  }
  if self.instances.iter().any(|i|i.mapping_transform.is_some_and(|m|m!=TextureUvTransform::default()&&m.validate().is_err())){return Err("USS_MAPPING_INVALID".into());}
  let mut occupied:BTreeSet<(&str,&str)>=static_bindings.iter().map(|b|(b.material_id.as_str(),b.input.as_str())).collect();
  for c in &self.connections{
   if !instances.contains(c.instance_id.as_str())||!users.contains(c.material_id.as_str())||!c.material_id.starts_with("user:")||!id(&c.output_id)||!occupied.insert((c.material_id.as_str(),c.input.as_str()))||!(match c.input.as_str(){"base_color"|"emission_color"|"geometry_normal"=>c.channels=="rgb","base_metalness"|"specular_roughness"|"coat_weight"=>matches!(c.channels.as_str(),"r"|"g"|"b"),_=>false}){return Err("USS_CONNECTION_INVALID_OR_OCCUPIED".into());}
  }
  Ok(())
 }
}
#[cfg(test)]mod tests{
 use super::*;use serde_json::json;
 #[test]fn metric_origin_is_explicit_and_anisotropic_scale_is_unchanged(){
  let centered=GeneratorMappingOrigin::default().uv_transform().unwrap();
  assert_eq!([centered.offset_u,centered.offset_v],[0.5,0.5]);assert!(centered.validate().is_ok());
  assert_eq!(centered.metric_offset_axes([0.1,0.06]).unwrap(),[0.05,0.03]);
  assert!(GeneratorMappingOrigin::UvOrigin.uv_transform().is_none());
  assert_eq!(serde_json::to_value(GeneratorMappingOrigin::UvOrigin).unwrap(),json!("uvOrigin"));
 }
 #[test]fn exact_scene_authoring_has_no_generated_texture_identity(){
  let i=json!({"id":format!("gi_{}","a".repeat(32)),"name":"Panel","definition":{"kind":"system","id":"checker","revision":"a".repeat(64)},"overrides":{},"seed":0,"tileSizeMm":[100,100],"width":128,"height":128});
  let c=json!({"instanceId":i["id"],"outputId":"color","materialId":"user:a","input":"base_color","channels":"rgb"});
  let mut v=json!({"schema":SCHEMA,"instances":[i],"connections":[c]});let users=BTreeSet::from(["user:a","user:b"]);
  let d:SceneGeneratorSources=serde_json::from_value(v.clone()).unwrap();assert!(d.validate(&users,&[]).is_ok());
  let mut second=v["connections"][0].clone();second["materialId"]=json!("user:b");v["connections"].as_array_mut().unwrap().push(second);assert!(serde_json::from_value::<SceneGeneratorSources>(v.clone()).unwrap().validate(&users,&[]).is_ok());
  v["connections"][1]["materialId"]=json!("user:a");assert!(serde_json::from_value::<SceneGeneratorSources>(v.clone()).unwrap().validate(&users,&[]).is_err());
  v["instances"][0]["dataBase64"]=json!("bad");assert!(serde_json::from_value::<SceneGeneratorSources>(v).is_err());
 }
}
