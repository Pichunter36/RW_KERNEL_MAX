//! Native RW_PBR semantic descriptor authority. D27 defaults and source resolution
//! live in smart_bundle; target admission remains separate from hard domains.
use crate::contracts::{Diagnostic,Material,MaterialInput};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap,BTreeSet};
use sha2::{Digest,Sha256};

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Kind { Unit, Nonnegative, Positive, Signed, ReflectanceRgb, HdrRgb, NonnegativeRgb, Boolean, Direction }
#[derive(Clone,Copy,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Descriptor {pub id:&'static str,pub group:&'static str,pub kind:Kind,pub quantity:&'static str,pub unit:&'static str,pub frame:Option<&'static str>,pub rate:&'static str,pub reference:bool}
// All values here are explicit. Reference defaults, hard/soft domain policy and
// additional spatial rates need explicit policy and evidence before public freeze.
macro_rules! p {($id:literal,$g:literal,$k:ident,$q:literal,$u:literal,$r:expr)=>{Descriptor{id:$id,group:$g,kind:Kind::$k,quantity:$q,unit:$u,frame:None,rate:"U",reference:$r}};}
macro_rules! frame {($id:literal,$q:literal)=>{Descriptor{id:$id,group:"Geometry",kind:Kind::Direction,quantity:$q,unit:"1",frame:Some("explicit-world-direction"),rate:"U",reference:false}};}
pub const PROPERTIES:[Descriptor;41]=[
 p!("base_weight","Base",Unit,"weight","1",true),
 p!("base_color","Base",ReflectanceRgb,"base_reflectance","linear-srgb",false),
 p!("base_metalness","Base",Unit,"metalness","1",true),
 p!("base_diffuse_roughness","Base",Unit,"roughness","1",false),
 p!("specular_weight","Specular",Nonnegative,"weight","1",true),
 p!("specular_color","Specular",ReflectanceRgb,"specular_reflectance","linear-srgb",true),
 p!("specular_roughness","Specular",Unit,"roughness","1",true),
 p!("specular_roughness_anisotropy","Specular",Unit,"anisotropy","1",false),
 p!("specular_ior","Specular",Positive,"ior","1",true),
 p!("transmission_weight","Transmission",Unit,"weight","1",true),
 p!("transmission_color","Transmission",ReflectanceRgb,"attenuation_at_reference_distance","linear-srgb",true),
 p!("transmission_depth","Transmission",Nonnegative,"attenuation_reference_distance","mm",true),
 p!("transmission_scatter","Transmission",NonnegativeRgb,"scattering","linear-srgb",false),
 p!("transmission_scatter_anisotropy","Transmission",Signed,"scattering_anisotropy","1",false),
 p!("transmission_dispersion_scale","Transmission",Unit,"dispersion_scale","1",false),
 p!("transmission_dispersion_abbe_number","Transmission",Positive,"abbe_number","1",false),
 p!("subsurface_weight","Subsurface",Unit,"weight","1",false),
 p!("subsurface_color","Subsurface",ReflectanceRgb,"subsurface_reflectance","linear-srgb",false),
 p!("subsurface_radius","Subsurface",Nonnegative,"scattering_radius","mm",false),
 p!("subsurface_radius_scale","Subsurface",NonnegativeRgb,"radius_scale","1",false),
 p!("subsurface_scatter_anisotropy","Subsurface",Signed,"scattering_anisotropy","1",false),
 p!("coat_weight","Coat",Unit,"weight","1",false),
 p!("coat_color","Coat",ReflectanceRgb,"coat_reflectance","linear-srgb",false),
 p!("coat_roughness","Coat",Unit,"roughness","1",false),
 p!("coat_roughness_anisotropy","Coat",Unit,"anisotropy","1",false),
 p!("coat_ior","Coat",Positive,"ior","1",false),
 p!("coat_darkening","Coat",Unit,"darkening","1",false),
 p!("fuzz_weight","Fuzz",Unit,"weight","1",false),
 p!("fuzz_color","Fuzz",ReflectanceRgb,"fuzz_reflectance","linear-srgb",false),
 p!("fuzz_roughness","Fuzz",Unit,"roughness","1",false),
 p!("emission_luminance","Emission",Nonnegative,"luminance","cd/m2",false),
 p!("emission_color","Emission",HdrRgb,"emission_color","linear-srgb",false),
 p!("thin_film_weight","Thin Film",Unit,"weight","1",false),
 p!("thin_film_thickness","Thin Film",Nonnegative,"film_thickness","um",false),
 p!("thin_film_ior","Thin Film",Positive,"ior","1",false),
 p!("geometry_opacity","Geometry",Unit,"coverage","1",true),
 p!("geometry_thin_walled","Geometry",Boolean,"thin_walled","1",true),
 frame!("geometry_normal","normal"),frame!("geometry_tangent","tangent"),
 frame!("geometry_coat_normal","normal"),frame!("geometry_coat_tangent","tangent"),
];
pub fn descriptor(id:&str)->Option<&'static Descriptor>{PROPERTIES.iter().find(|d|d.id==id)}
/// Existing six-slot adapter remains a separate, explicitly bounded target.
/// Its geometry_normal means an admitted tangent-space normal map, NOT the
/// world-direction reference declaration above. No automatic promotion.
pub fn existing_input_semantic(id:&str)->Option<crate::contracts::prepared::InputSemantic>{
 use crate::contracts::prepared::InputSemantic;
 descriptor(id)?;
 match id{"base_color"|"emission_color"=>Some(InputSemantic::Color),"base_metalness"|"specular_roughness"|"coat_weight"=>Some(InputSemantic::Scalar),"geometry_normal"=>Some(InputSemantic::TangentNormal),_=>None}
}

fn fail(id:&str,msg:&str)->Diagnostic{crate::diagnostic("RW_PBR_REFERENCE_INVALID",id,msg)}
#[derive(Clone,Copy,Debug,PartialEq,Serialize)]
#[serde(tag="kind",content="value",rename_all="snake_case")]
pub enum UniformValue{Number(f64),Rgb([f64;3]),Bool(bool),WorldDirection([f64;3])}
fn finite_number(v:&Value,id:&str)->Result<f64,Diagnostic>{v.as_f64().filter(|n|n.is_finite()).map(|n|if n==0.0{0.0}else{n}).ok_or_else(||fail(id,"Expected finite number"))}
fn rgb(v:&Value,id:&str)->Result<[f64;3],Diagnostic>{let a=v.as_array().filter(|a|a.len()==3).ok_or_else(||fail(id,"Expected three components"))?;Ok([finite_number(&a[0],id)?,finite_number(&a[1],id)?,finite_number(&a[2],id)?])}
pub(crate) fn parse(d:&Descriptor,v:&Value)->Result<UniformValue,Diagnostic>{let id=d.id;let result=match d.kind{
 Kind::Boolean=>UniformValue::Bool(v.as_bool().ok_or_else(||fail(id,"Expected Bool, not a scalar"))?),
 Kind::Direction=>{let o=v.as_object().filter(|o|o.len()==2&&o.get("frame").and_then(Value::as_str)==d.frame).ok_or_else(||fail(id,"Explicit world-direction frame required"))?;let a=rgb(o.get("value").ok_or_else(||fail(id,"Missing direction"))?,id)?;let l=a.iter().map(|n|n*n).sum::<f64>();if !l.is_finite()||(l-1.0).abs()>1e-8{return Err(fail(id,"Expected unit direction"))}UniformValue::WorldDirection(a)},
 Kind::ReflectanceRgb|Kind::HdrRgb|Kind::NonnegativeRgb=>{let a=rgb(v,id)?;if a.iter().any(|n|*n<0.0||((d.kind==Kind::ReflectanceRgb||matches!(id,"transmission_scatter"|"subsurface_radius_scale"))&&*n>1.0)){return Err(fail(id,"Color outside explicit domain"))}UniformValue::Rgb(a)},
 k=>{let n=finite_number(v,id)?;let valid=match k{Kind::Unit=>(0.0..=1.0).contains(&n),Kind::Signed=>(-1.0..=1.0).contains(&n),Kind::Positive=>n>0.0,Kind::Nonnegative=>n>=0.0,_=>false};if !valid{return Err(fail(id,"Number outside explicit domain"))}UniformValue::Number(n)}
 };Ok(result)}
/// Immutable, validated explicit values. Missing and present-zero differ.
#[derive(Clone,Debug,Default,PartialEq,Serialize)]
#[serde(transparent)]
pub struct PropertyBundle(BTreeMap<String,UniformValue>);
impl PropertyBundle{
 pub fn from_constants(values:&BTreeMap<String,Value>)->Result<Self,Diagnostic>{if values.len()>PROPERTIES.len(){return Err(fail("inputs","Property budget exceeded"))}let mut out=BTreeMap::new();for (id,value) in values{let d=descriptor(id).ok_or_else(||fail(id,"Unknown property"))?;out.insert(id.clone(),parse(d,value)?);}Ok(Self(out))}
 pub fn from_material(m:&Material)->Result<Self,Diagnostic>{if m.contract!="rw.material/1.0"||m.model!="openpbr_surface"||m.model_version!="1.1.2"||m.profile!="rw.openpbr.surface/1"||m.working_color_space!="linear-srgb"||m.material_id.is_empty()||!m.textures.is_empty()||!m.mappings.is_empty()||!m.extensions.is_empty()||m.inputs.len()>PROPERTIES.len(){return Err(fail("profile","Explicit Uniform reference only; no resource or legacy projection"))}let mut values=BTreeMap::new();for (id,v) in &m.inputs{match serde_json::from_value::<MaterialInput>(v.clone()).map_err(|e|fail(id,&e.to_string()))?{MaterialInput::Constant{value}=>{values.insert(id.clone(),value);},_=>return Err(fail(id,"Spatial/graph inputs require native planner admission"))}}Self::from_constants(&values)}
 pub fn get(&self,id:&str)->Option<UniformValue>{self.0.get(id).copied()}
 pub fn ids(&self)->impl Iterator<Item=&str>{self.0.keys().map(String::as_str)}
 pub fn identity(&self)->Result<String,Diagnostic>{let bytes=serde_json::to_vec(self).map_err(|e|fail("identity",&e.to_string()))?;let mut h=Sha256::new();h.update(b"rw.pbr.uniform.reference/1\0");h.update(bytes);Ok(format!("{:x}",h.finalize()))}
 /// Split exact requested properties. Reject missing or duplicate IDs.
 pub fn select(&self,ids:&[&str])->Result<Self,Diagnostic>{let mut out=BTreeMap::new();for &id in ids{let value=self.get(id).ok_or_else(||fail(id,"Missing property"))?;if out.insert(id.to_owned(),value).is_some(){return Err(fail(id,"Duplicate selection"))}}Ok(Self(out))}
 /// Combine disjoint partial bundles; no implicit last-writer-wins.
 pub fn combine(&self,other:&Self)->Result<Self,Diagnostic>{let mut out=self.0.clone();for (id,value) in &other.0{if out.insert(id.clone(),*value).is_some(){return Err(fail(id,"Conflicting property presence"))}}Ok(Self(out))}
 /// Explicit override of already present properties only. A combine operation
 /// is required to add absent properties, preserving presence semantics.
 pub fn override_values(&self,other:&Self)->Result<Self,Diagnostic>{let mut out=self.0.clone();for (id,value) in &other.0{if !out.contains_key(id){return Err(fail(id,"Override target absent"))}out.insert(id.clone(),*value);}Ok(Self(out))}
 /// Property Blend, NOT optical Mix. Deliberately limited to normalized
 /// continuous weights/roughness and bounded linear RGB, not IOR/length/frames.
 pub fn blend(&self,other:&Self,weight:f64)->Result<Self,Diagnostic>{if !weight.is_finite()||!(0.0..=1.0).contains(&weight)||self.0.keys().ne(other.0.keys()){return Err(fail("blend","Exact matching presence and unit weight required"))}let mut out=BTreeMap::new();for (id,a) in &self.0{let b=other.0[id];let d=descriptor(id).ok_or_else(||fail(id,"Unknown property"))?;let mix=|a:f64,b:f64|if weight==0.0{a}else if weight==1.0{b}else{a*(1.0-weight)+b*weight};let value=match (*a,b,d.kind){(UniformValue::Number(a),UniformValue::Number(b),Kind::Unit)=>UniformValue::Number(mix(a,b)),(UniformValue::Rgb(a),UniformValue::Rgb(b),Kind::ReflectanceRgb)=>UniformValue::Rgb(std::array::from_fn(|i|mix(a[i],b[i]))),_ if *a==b=>*a,_=>return Err(fail(id,"Property needs explicit qualified interpolation rule"))};out.insert(id.clone(),value);}Ok(Self(out))}
 pub fn require_exact(&self,ids:&[&str])->Result<(),Diagnostic>{let expected=ids.iter().copied().collect::<BTreeSet<_>>();if self.ids().collect::<BTreeSet<_>>()!=expected{return Err(fail("inputs","Reference profile requires exact explicit property presence"))}Ok(())}
}
