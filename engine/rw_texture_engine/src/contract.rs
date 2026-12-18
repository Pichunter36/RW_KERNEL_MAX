use serde::{Deserialize, de::{self, MapAccess, SeqAccess, Visitor}};
use serde_json::Value;
use std::{collections::BTreeMap, fmt};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Diagnostic { pub code: &'static str, pub path: String, pub message: String }
pub type Result<T> = std::result::Result<T, Diagnostic>;
pub(crate) fn error(code: &'static str, path: impl Into<String>, message: impl Into<String>) -> Diagnostic {
    Diagnostic { code, path: path.into(), message: message.into() }
}
impl fmt::Display for Diagnostic {
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result { write!(f,"{} {}: {}",self.code,self.path,self.message) }
}
impl std::error::Error for Diagnostic {}

// Visit before deserializing DTOs: serde_json::Value alone silently drops duplicate keys.
struct Strict(Value);
impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: serde::Deserializer<'de>>(d:D)->std::result::Result<Self,D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value=Strict;
            fn expecting(&self,f:&mut fmt::Formatter<'_>)->fmt::Result { f.write_str("non-null JSON without duplicate keys") }
            fn visit_bool<E:de::Error>(self,v:bool)->std::result::Result<Strict,E>{Ok(Strict(Value::Bool(v)))}
            fn visit_i64<E:de::Error>(self,v:i64)->std::result::Result<Strict,E>{Ok(Strict(v.into()))}
            fn visit_u64<E:de::Error>(self,v:u64)->std::result::Result<Strict,E>{Ok(Strict(v.into()))}
            fn visit_f64<E:de::Error>(self,v:f64)->std::result::Result<Strict,E>{serde_json::Number::from_f64(v).map(|n|Strict(Value::Number(n))).ok_or_else(||E::custom("nonfinite number"))}
            fn visit_str<E:de::Error>(self,v:&str)->std::result::Result<Strict,E>{Ok(Strict(v.into()))}
            fn visit_string<E:de::Error>(self,v:String)->std::result::Result<Strict,E>{Ok(Strict(v.into()))}
            fn visit_seq<A:SeqAccess<'de>>(self,mut a:A)->std::result::Result<Strict,A::Error>{let mut v=Vec::new();while let Some(Strict(x))=a.next_element()?{v.push(x);}Ok(Strict(Value::Array(v)))}
            fn visit_map<A:MapAccess<'de>>(self,mut a:A)->std::result::Result<Strict,A::Error>{let mut v=serde_json::Map::new();while let Some((k,Strict(x)))=a.next_entry::<String,Strict>()?{if v.insert(k.clone(),x).is_some(){return Err(de::Error::custom(format!("duplicate key: {k}")));}}Ok(Strict(Value::Object(v)))}
        }
        d.deserialize_any(V)
    }
}
fn depth(v:&Value,n:usize)->bool { n<=32 && match v {Value::Array(a)=>a.iter().all(|x|depth(x,n+1)),Value::Object(a)=>a.values().all(|x|depth(x,n+1)),_=>true} }
pub(crate) fn parse<T:serde::de::DeserializeOwned>(json:&str)->Result<T>{
    if json.len()>1024*1024{return Err(error("PT_BUDGET","/","JSON > 1 MiB"));}
    let Strict(v)=serde_json::from_str(json).map_err(|e|error("PT_SCHEMA","/",e.to_string()))?;
    if !depth(&v,1){return Err(error("PT_BUDGET","/","JSON depth > 32"));}
    serde_json::from_value(v).map_err(|e|error("PT_SCHEMA","/",e.to_string()))
}
#[derive(Debug,Clone,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ResourceRef { pub scope:String, pub resource_uid:String, pub accepted_revision:u64, pub library_uid:Option<String> }
impl ResourceRef {pub(crate) fn validate(&self,path:&str)->Result<()> {
    let scope_valid=match self.scope.as_str(){"SELF"=>self.library_uid.is_none(),"LIBRARY"=>self.library_uid.as_ref().is_some_and(|s|!s.is_empty()&&s.len()<=256),_=>false};
    if self.resource_uid.is_empty()||self.resource_uid.len()>256||self.accepted_revision==0||self.accepted_revision>9_007_199_254_740_991||!scope_valid {return Err(error("PT_DEPENDENCY",path,"invalid pinned reference"));}Ok(())
}}
#[derive(Debug,Clone,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct Dependency { pub kind:String, pub r#ref:ResourceRef, #[serde(default)] pub image_operations:Vec<crate::ImageOperation> }
#[derive(Debug,Clone,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct Tile {pub default_size_mm:[f64;2],pub boundary:String}
#[derive(Debug,Clone,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct Parameter {pub id:String,#[serde(rename="type")]pub ty:String,pub default:Value,pub min:Option<Value>,pub max:Option<Value>,pub step:Option<f64>,pub values:Option<Vec<String>>,pub unit:Option<String>,pub label:Option<String>,pub group:Option<String>,pub tooltip:Option<String>}
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Link {pub node:String,pub port:String, #[serde(default)] pub conversion:Option<crate::authoring::Conversion>}
#[derive(Debug,Clone,Deserialize)]
#[serde(untagged,deny_unknown_fields)]
pub(crate) enum Input {Literal{value:Value},Param{param:String},Edge{node:String,port:String,#[serde(default)] local:Option<crate::authoring::Local>,#[serde(default)] conversion:Option<crate::authoring::Conversion>},Dependency{dependency:String}}
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Node {pub id:String,pub op:String,pub inputs:BTreeMap<String,Input>}
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OutputSpec {pub id:String,pub semantic:String,pub source:Link,pub encoding:String}
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CompositeInput {pub id:String,#[serde(rename="type")]pub ty:String,pub target:Link}
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CompositeExport {pub id:String,#[serde(rename="type")]pub ty:String,pub source:Link}
#[derive(Debug,Clone,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct Presentation {pub name:Option<String>,pub description:Option<String>,pub category:Option<String>,pub parameter_order:Option<Vec<String>>,pub node_positions:Option<BTreeMap<String,[f64;2]>>,pub node_labels:Option<BTreeMap<String,String>>}
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {pub(crate) schema:String,pub(crate) domain:String,pub(crate) id:String,pub(crate) tile:Tile,pub(crate) parameters:Vec<Parameter>,pub(crate) dependencies:BTreeMap<String,Dependency>,pub(crate) nodes:Vec<Node>,pub(crate) outputs:Vec<OutputSpec>,#[serde(default,rename="compositeInputs")]pub(crate) composite_inputs:Vec<CompositeInput>,#[serde(default,rename="compositeExports")]pub(crate) composite_exports:Vec<CompositeExport>,pub(crate) presentation:Option<Presentation>}
#[derive(Debug,Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bake {pub width:u32,pub height:u32,pub profile:String,pub outputs:Vec<String>}
#[derive(Debug,Clone,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Instance {pub(crate) schema:String,pub(crate) recipe_ref:ResourceRef,pub(crate) overrides:BTreeMap<String,Value>,pub(crate) seed:u32,pub(crate) tile_size_mm:[f64;2],pub(crate) bake:Bake}
impl Instance {
    /// Requested raster dimensions before planner admission. Does not expose or mutate Bake.
    pub fn requested_dimensions(&self)->[u32;2]{[self.bake.width,self.bake.height]}
}
pub const RECIPE_SCHEMA:&str="rw.texture.recipe/0.2";
pub fn parse_recipe(json:&str)->Result<Recipe>{
    let recipe:Recipe=parse(json)?;
    if !matches!(recipe.schema.as_str(),RECIPE_SCHEMA|crate::authoring::AUTHORING_SCHEMA)||recipe.domain!="texture2d" {return Err(error("PT_SCHEMA","/schema","unsupported recipe schema/domain"));}
    if recipe.schema==crate::authoring::AUTHORING_SCHEMA && recipe.nodes.iter().any(|n|crate::authoring::retired_authoring_operator(&n.op)) {
        return Err(error("PT_AUTHORING","/nodes","retired Mask Shape card; use corresponding analytic Shape with Mask output"));
    }
    // Smart metadata is not part of the strict private kernel format.
    if recipe.schema==RECIPE_SCHEMA && (recipe.nodes.iter().flat_map(|n|n.inputs.values()).any(|x|matches!(x,Input::Edge{local:Some(_),..}|Input::Edge{conversion:Some(_),..}))||recipe.outputs.iter().any(|o|o.source.conversion.is_some())||recipe.composite_exports.iter().any(|o|o.source.conversion.is_some())) {return Err(error("PT_SCHEMA","/schema","smart metadata requires 0.3"));}
    if recipe.composite_inputs.iter().any(|p|p.target.conversion.is_some()){return Err(error("PT_SCHEMA","/compositeInputs","conversion belongs to source, not target"));}
    Ok(recipe)
}
pub fn parse_instance(json:&str)->Result<Instance>{parse(json)}
pub(crate) fn valid_id(s:&str)->bool {let mut b=s.bytes();s.len()<=64&&b.next().is_some_and(|x|x.is_ascii_alphabetic())&&b.all(|x|x.is_ascii_alphanumeric()||b"_.-".contains(&x))}
pub(crate) fn number(v:&Value)->Option<f32>{let f=v.as_f64()?;let a=f as f32;if a.is_finite(){Some(a)}else{None}}
pub(crate) fn int(v:&Value)->Option<i32>{i32::try_from(v.as_i64()?).ok()}
pub(crate) fn vector(v:&Value,n:usize)->Option<[f32;4]>{let a=v.as_array()?;if a.len()!=n{return None;}let mut out=[0.;4];for(i,x)in a.iter().enumerate(){out[i]=number(x)?;}Some(out)}
/// Values resolved once during planning, not parsed from JSON per texel.
#[derive(Debug,Clone)]
pub(crate) enum Uniform { Bool(bool), Int(i32), Float(f32), Vector([f32;4]), IVec2([i32;2]), Enum(String), Ramp(Vec<(f32,[f32;4])>) }
pub(crate) fn parse_uniform(ty:&str,v:&Value)->Option<Uniform>{Some(match ty{
 "U.bool"=>Uniform::Bool(v.as_bool()?),
 "U.int"=>Uniform::Int(int(v)?),
 "U.float"=>Uniform::Float(number(v)?),
 "U.vec2"=>Uniform::Vector(vector(v,2)?),
 "U.vec3"|"U.color3"=>Uniform::Vector(vector(v,3)?),
 "U.color4"=>{let a=vector(v,4)?;if !(0.0..=1.0).contains(&v.as_array()?[3].as_f64()?){return None;}Uniform::Vector(a)},
 "U.ivec2"=>{let a=v.as_array()?;if a.len()!=2{return None;}Uniform::IVec2([int(&a[0])?,int(&a[1])?])},
 "U.enum"=>{let s=v.as_str()?;if s.is_empty(){return None;}Uniform::Enum(s.to_owned())},
 "U.ramp"=>{let a=v.as_array()?;if !(2..=64).contains(&a.len()){return None;}let mut prev=-1.;let mut stops=Vec::new();for x in a{let o=x.as_object()?;let p=number(o.get("position")?)?;if o.len()!=2||p<=prev||!(0.0..=1.0).contains(&o.get("position")?.as_f64()?){return None;}let color=vector(o.get("color")?,3)?;stops.push((p,color));prev=p;}Uniform::Ramp(stops)},
 _=>return None})}
pub(crate) fn uniform(ty:&str,v:&Value)->bool{parse_uniform(ty,v).is_some()}
pub(crate) fn tile_ok(s:[f64;2])->bool{s.iter().all(|x|(0.1..=100000.).contains(x))}
