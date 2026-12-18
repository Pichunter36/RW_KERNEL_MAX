//! D26/D27 ONE MATERIAL CONTRACT. The sparse Surface is the source of truth.
//! The old four Uniform fields remain a temporary execution/display carrier,
//! not a second authoring model. Do not extend its physical coverage here.
use crate::{contracts::{Diagnostic,LegacyMaterial},smart_bundle::{self,ResolvedSurface,Entry},surface_profile::{PROPERTIES,UniformValue}};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::{collections::BTreeSet,sync::OnceLock};
type Result<T> = std::result::Result<T,Diagnostic>;
fn err(key:&str,msg:&str)->Diagnostic{crate::diagnostic("RW_PBR_MATERIAL_DEFINITION",key,msg)}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialDefinition{pub id:String,pub name:String,pub category:String,pub surface:Value}
#[derive(Clone,Debug,PartialEq)]
pub struct SimpleCarrier{pub base_color_linear:[f64;3],pub metallic:f64,pub roughness:f64,pub clearcoat:f64}
const GATES:[(&str,&str);6]=[("Transmission","transmission_weight"),("Subsurface","subsurface_weight"),("Coat","coat_weight"),("Fuzz","fuzz_weight"),("Emission","emission_luminance"),("Thin Film","thin_film_weight")];
fn number(s:&ResolvedSurface<'_>,k:&str)->Result<f64>{match s.effective().get(k).and_then(Entry::uniform){Some(UniformValue::Number(v))=>Ok(v),_=>Err(err(k,"Expected resolved Uniform scalar"))}}
fn color(s:&ResolvedSurface<'_>)->Result<[f64;3]>{match s.effective().get("base_color").and_then(Entry::uniform){Some(UniformValue::Rgb(v))=>Ok(v),_=>Err(err("base_color","Expected resolved Uniform RGB"))}}
fn gate(group:&str)->Option<&'static str>{GATES.iter().find(|(g,_)|*g==group).map(|(_,k)|*k)}
fn display_hex(rgb:[f64;3])->String{let c=rgb.map(|x|{let v=if x<=0.0031308{12.92*x}else{1.055*x.powf(1.0/2.4)-0.055};(255.0*v).round() as u8});format!("#{:02x}{:02x}{:02x}",c[0],c[1],c[2])}
pub fn empty_surface()->Value{json!({"contract":smart_bundle::SURFACE_CONTRACT,"properties":{},"groupModes":{}})}
/// Same resolved closure admission for SYSTEM and USER; absence is never a
/// renderer discriminator. Return None if the old carrier cannot express it.
/// Legacy coat weight is an existing approximate evaluation, not qualified
/// OpenPBR layering. Only II-B may replace that shader authority.
pub fn project_simple(s:&ResolvedSurface<'_>)->Result<Option<SimpleCarrier>>{
 let defaults=smart_bundle::resolve_authored(&empty_surface())?;
 if number(s,"coat_weight")?>0.0&&!(1.0..=3.0).contains(&number(s,"coat_ior")?){return Ok(None)}
 if !(0.0..=1.0).contains(&number(s,"specular_weight")?)||!(1.0..=3.0).contains(&number(s,"specular_ior")?){return Ok(None)}
 for d in &PROPERTIES{
  let k=d.id;
  if matches!(k,"base_weight"|"base_color"|"base_metalness"|"base_diffuse_roughness"|"specular_weight"|"specular_color"|"specular_ior"|"specular_roughness"|"coat_weight"|"coat_roughness"|"coat_ior"|"coat_color"|"coat_darkening"|"specular_roughness_anisotropy"|"coat_roughness_anisotropy"|"geometry_tangent"|"geometry_coat_tangent"|"fuzz_weight"|"fuzz_color"|"fuzz_roughness"){continue}
  let group=if matches!(k,"geometry_coat_normal"|"geometry_coat_tangent"){"Coat"}else{d.group};
  if let Some(g)=gate(group){if s.effective().get(g).and_then(Entry::uniform)==Some(UniformValue::Number(0.0)){continue}}
  let a=s.effective().get(k).ok_or_else(||err(k,"Missing effective property"))?;
  let b=defaults.effective().get(k).ok_or_else(||err(k,"Missing normative property"))?;
  if a.rate()!=b.rate()||a.uniform()!=b.uniform()||a.uniform().is_none()&&a.receipt()["source"]!=b.receipt()["source"]{return Ok(None)}
 }
 let roughness=number(s,"specular_roughness")?;
 if roughness<0.04{return Ok(None)}
 Ok(Some(SimpleCarrier{base_color_linear:color(s)?,metallic:number(s,"base_metalness")?,roughness,clearcoat:number(s,"coat_weight")?}))
}
impl SimpleCarrier{
 pub fn color_hex(&self)->String{display_hex(self.base_color_linear)}
 fn legacy(&self,m:&MaterialDefinition)->LegacyMaterial{LegacyMaterial{id:m.id.clone(),name:m.name.clone(),category:m.category.clone(),color:self.color_hex(),metallic:self.metallic,roughness:self.roughness,clearcoat:self.clearcoat,emission_strength:0.0,emission_color:None}}
}
/// Native catalog is authored exclusively in Surface /2. All shipped system
/// rows currently use the bounded simple projection; no hidden legacy source.
fn catalog_entries()->Result<&'static [(MaterialDefinition,SimpleCarrier)]>{
 static CATALOG:OnceLock<Result<Vec<(MaterialDefinition,SimpleCarrier)>>>=OnceLock::new();
 match CATALOG.get_or_init(||{
  let list:Vec<MaterialDefinition>=serde_json::from_str(crate::CATALOG_JSON).map_err(|e|err("catalog",&e.to_string()))?;
  let mut ids=BTreeSet::new();let mut out=Vec::with_capacity(list.len());
  for m in list{
   let p=project_simple(&smart_bundle::resolve_authored(&m.surface)?)?.ok_or_else(||err(&m.id,"SYSTEM target not yet admitted"))?;
   crate::validate_legacy(&p.legacy(&m))?;
   if !m.id.starts_with("builtin:")||!ids.insert(m.id.clone()){return Err(err(&m.id,"SYSTEM identity conflict"))}
   out.push((m,p));
  }
  Ok(out)
 }){Ok(rows)=>Ok(rows.as_slice()),Err(e)=>Err(e.clone())}
}
pub fn surface_catalog()->Result<Vec<MaterialDefinition>>{Ok(catalog_entries()?.iter().map(|(m,_)|m.clone()).collect())}
pub fn catalog_carriers()->Result<Vec<LegacyMaterial>>{Ok(catalog_entries()?.iter().map(|(m,p)|p.legacy(m)).collect())}
pub fn catalog_rows()->Result<Vec<Value>>{catalog_entries()?.iter().map(|(m,p)|{let mut row=serde_json::to_value(p.legacy(m)).map_err(|e|err(&m.id,&e.to_string()))?;row["surface"]=m.surface.clone();Ok(row)}).collect()}
/// Validate the temporary project carrier against the sole canonical source.
/// This cannot be bypassed by sending a different six-slot value or profile.
/// Absence is temporarily allowed for internal S122A fixtures/callers only;
/// it is not a second authoring format or a promised migration route.
pub fn validate_row(row:&Value)->Result<()> {
 let Some(def)=row.get("surface")else{return Ok(())};
 let resolved=smart_bundle::resolve_authored(def)?;
 if row.get("emissionStrength").is_some()||row.get("emissionColor").is_some(){return Err(err("emission","Legacy unitless emission is not a Surface property"))}
 let simple=project_simple(&resolved)?;
 let (metallic,roughness,coat)=if let Some(p)=simple{
  if row.get("opticalProfile").is_some(){return Err(err("opticalProfile","Unexpected optical carrier for simple Surface"))}
  (p.metallic,p.roughness,p.clearcoat)
 }else{
  if row.get("opticalProfile")!=Some(def){return Err(err("opticalProfile","Optical carrier differs from Surface"))}
  crate::property_transport::authored_bundle(def)?;
  (0.0,number(&resolved,"specular_roughness")?.max(0.04),0.0)
 };
 let close=|k:&str,v:f64|row[k].as_f64().is_some_and(|x|(x-v).abs()<=1e-12);
 if row["color"].as_str()!=Some(display_hex(color(&resolved)?).as_str())||!close("metallic",metallic)||!close("roughness",roughness)||!close("clearcoat",coat){return Err(err("carrier","Derived carrier does not match canonical Surface"))}
 Ok(())
}
/// Hydrate a sparse persisted row into the current internal carrier. Not a
/// legacy scene migration: the Surface remains the only input authority.
pub fn hydrate_row(row:&Value)->Result<Value>{
 if row.get("surface").is_none(){return Ok(row.clone())}
 if !row.as_object().is_some_and(|o|o.len()==4&&["id","name","category","surface"].iter().all(|k|o.contains_key(*k))){validate_row(row)?;return Ok(row.clone())}
 let m:MaterialDefinition=serde_json::from_value(row.clone()).map_err(|e|err("surface",&e.to_string()))?;
 let resolved=smart_bundle::resolve_authored(&m.surface)?;
 let mut out=row.clone();out["color"]=json!(display_hex(color(&resolved)?));
 if let Some(p)=project_simple(&resolved)?{out["metallic"]=json!(p.metallic);out["roughness"]=json!(p.roughness);out["clearcoat"]=json!(p.clearcoat);}
 else{crate::property_transport::authored_bundle(&m.surface)?;out["metallic"]=json!(0.0);out["roughness"]=json!(number(&resolved,"specular_roughness")?.max(0.04));out["clearcoat"]=json!(0.0);out["opticalProfile"]=m.surface;}
 validate_row(&out)?;Ok(out)
}
pub fn hydrate_appearance(value:&Value)->Result<Value>{let mut out=value.clone();if let Some(rows)=out.get_mut("userMaterials").and_then(Value::as_array_mut){for row in rows{*row=hydrate_row(row)?;}}Ok(out)}
pub fn sparse_appearance(value:&Value)->Result<Value>{let mut out=hydrate_appearance(value)?;if let Some(rows)=out.get_mut("userMaterials").and_then(Value::as_array_mut){for row in rows{if row.get("surface").is_some(){let m=json!({"id":row["id"],"name":row["name"],"category":row["category"],"surface":row["surface"]});*row=m;}}}Ok(out)}
/// Exact linear RGB for ordinary native graph and preview; the hex value is UI
/// display only, not a second quantization of the authored constant.
pub fn base_color(row:&Value)->Result<Option<[f32;3]>>{row.get("surface").map(|s|color(&smart_bundle::resolve_authored(s)?).map(|c|c.map(|x|x as f32))).transpose()}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn system_catalog_is_sparse_and_default_is_empty(){let list=surface_catalog().unwrap();assert_eq!(list.len(),44);assert_eq!(list[0].surface,empty_surface());let p=project_simple(&smart_bundle::resolve_authored(&list[0].surface).unwrap()).unwrap().unwrap();assert_eq!(p.base_color_linear,[0.8;3]);assert_eq!(p.roughness,0.3);assert_eq!(catalog_rows().unwrap().len(),44);for row in catalog_rows().unwrap(){validate_row(&row).unwrap();}}
 #[test]fn source_selects_target_not_presence(){let mut p=empty_surface();p["properties"]["transmission_color"]=json!([0.1,0.2,0.3]);assert!(project_simple(&smart_bundle::resolve_authored(&p).unwrap()).unwrap().is_some());p["properties"]["transmission_weight"]=json!(1.0);assert!(project_simple(&smart_bundle::resolve_authored(&p).unwrap()).unwrap().is_none());p["groupModes"]["Transmission"]=json!("OFF");assert!(project_simple(&smart_bundle::resolve_authored(&p).unwrap()).unwrap().is_some());}
 #[test]fn canonical_opaque_base_specular_parameters_keep_simple_projection(){let mut p=empty_surface();p["properties"]["base_diffuse_roughness"]=json!(0.7);p["properties"]["specular_color"]=json!([0.2,0.5,0.9]);p["properties"]["specular_weight"]=json!(0.6);p["properties"]["specular_ior"]=json!(1.8);assert!(project_simple(&smart_bundle::resolve_authored(&p).unwrap()).unwrap().is_some());p["properties"]["specular_weight"]=json!(1.1);assert!(project_simple(&smart_bundle::resolve_authored(&p).unwrap()).unwrap().is_none());}
 #[test]fn canonical_opaque_coat_parameters_keep_simple_projection(){let mut p=empty_surface();p["properties"]["coat_weight"]=json!(0.7);p["properties"]["coat_roughness"]=json!(0.4);p["properties"]["coat_ior"]=json!(1.8);let r=smart_bundle::resolve_authored(&p).unwrap();assert_eq!(project_simple(&r).unwrap().unwrap().clearcoat,0.7);p["properties"]["coat_ior"]=json!(0.5);assert!(project_simple(&smart_bundle::resolve_authored(&p).unwrap()).unwrap().is_none());}
 #[test]fn canonical_anisotropy_and_independent_world_tangents_are_opaque_only(){
  let mut p=empty_surface();p["properties"]["specular_roughness_anisotropy"]=json!(0.8);p["properties"]["coat_weight"]=json!(0.5);p["properties"]["coat_roughness_anisotropy"]=json!(0.6);
  p["properties"]["geometry_tangent"]=json!({"frame":"explicit-world-direction","value":[1,0,0]});p["properties"]["geometry_coat_tangent"]=json!({"frame":"explicit-world-direction","value":[0,1,0]});
  let r=smart_bundle::resolve_authored(&p).unwrap();assert!(project_simple(&r).unwrap().is_some());assert!(smart_bundle::project_raw107(&r).is_err());
  p["properties"]["geometry_coat_normal"]=json!({"frame":"explicit-world-direction","value":[0,0,1]});assert!(project_simple(&smart_bundle::resolve_authored(&p).unwrap()).unwrap().is_none());
 }
 #[test]fn sparse_roundtrip_removes_derived_fields(){let row=catalog_rows().unwrap().remove(0);let a=json!({"userMaterials":[row]});let disk=sparse_appearance(&a).unwrap();assert_eq!(disk["userMaterials"][0].as_object().unwrap().len(),4);assert_eq!(hydrate_appearance(&disk).unwrap(),a);}
 #[test]fn rejects_inconsistent_carrier(){let mut row=catalog_rows().unwrap().remove(0);row["roughness"]=json!(0.7);assert!(validate_row(&row).is_err());}
}
