//! RC353 unified authoring DAG and disposable compiler graph. Material entities
//! are real scene endpoints; operators produce typed values/bundles, never
//! assignable scene materials. The compiler graph is not persisted. Assignment
//! and library publication remain fenced until viewport/FINAL share this graph.
use crate::{contracts::Diagnostic, generator_sources::GeneratorAddressMode,
    material_ir::{self as ir, Constant, Expr, MetricSampling, Slot},
    project_textures::TextureUvTransform};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, Diagnostic>;
pub const SCHEMA: &str = "rw.material.compilerGraph/1";
pub const MAX_DOCUMENT_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_DEFINITIONS: usize = 128;
pub const MAX_INSTANCES: usize = 128;
pub const MAX_DOCUMENT_NODES: usize = 4096;
pub const MAX_GRAPH_EDGES: usize = 6 * ir::MAX_NODES;
pub const MAX_EXPANSION_DEPTH: usize = 64;
fn err(code: &str, path: &str, message: &str) -> Diagnostic {
    Diagnostic { code: code.into(), path: path.into(), message: message.into() }
}
fn node_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.as_bytes()[0].is_ascii_alphabetic()
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn material_id(id: &str) -> bool {
    id.len() <= 96 && id.strip_prefix("user:").is_some_and(|s| !s.is_empty() &&
        s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}
fn generator_id(id: &str) -> bool {
    id.strip_prefix("gi_").is_some_and(|s| s.len() == 32 &&
        s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}
fn output_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.as_bytes()[0].is_ascii_alphabetic()
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

/// Authoring socket families. A value is not a raw field; a mapping is not a value.
/// Execution class (U/F/D) is resolved only by the existing native IR planner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Socket { Bundle, Scalar, Color, Mask, Normal, FieldScalar, FieldColor, FieldMask, FieldNormal, MetricMapping }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldKind {
    #[serde(rename="F.float")] Scalar,
    #[serde(rename="F.color3")] Color,
    #[serde(rename="F.mask")] Mask,
    #[serde(rename="F.normalTS")] Normal,
}
impl FieldKind {
    pub fn from_field_type(ty:&str)->Option<Self>{match ty{"F.float"=>Some(Self::Scalar),"F.color3"=>Some(Self::Color),"F.mask"=>Some(Self::Mask),"F.normalTS"=>Some(Self::Normal),_=>None}}
    pub fn field_type(self) -> &'static str { match self { Self::Scalar=>"F.float", Self::Color=>"F.color3", Self::Mask=>"F.mask", Self::Normal=>"F.normalTS" } }
    fn field(self) -> Socket { match self { Self::Scalar=>Socket::FieldScalar, Self::Color=>Socket::FieldColor, Self::Mask=>Socket::FieldMask, Self::Normal=>Socket::FieldNormal } }
    fn sampled(self) -> Socket { match self { Self::Scalar=>Socket::Scalar, Self::Color=>Socket::Color, Self::Mask=>Socket::Mask, Self::Normal=>Socket::Normal } }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all="camelCase")]
pub enum Channel { BaseColor, Metalness, Roughness, CoatWeight, Normal, Emission }
impl Channel {
    pub const ALL: [Self;6] = [Self::BaseColor,Self::Metalness,Self::Roughness,Self::CoatWeight,Self::Normal,Self::Emission];
    pub fn port(self) -> &'static str { match self { Self::BaseColor=>"baseColor", Self::Metalness=>"metalness", Self::Roughness=>"roughness", Self::CoatWeight=>"coatWeight", Self::Normal=>"normal", Self::Emission=>"emission" } }
    fn from_port(port: &str) -> Option<Self> { Self::ALL.into_iter().find(|c| c.port() == port) }
    fn socket(self) -> Socket { match self { Self::BaseColor|Self::Emission=>Socket::Color, Self::Normal=>Socket::Normal, _=>Socket::Scalar } }
    fn slot(self) -> Slot { match self { Self::BaseColor=>Slot::BaseColor, Self::Metalness=>Slot::Metalness, Self::Roughness=>Slot::Roughness, Self::CoatWeight=>Slot::CoatWeight, Self::Normal=>Slot::Normal, Self::Emission=>Slot::EmissionColor } }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag="type", content="value", deny_unknown_fields)]
pub enum Value {
    #[serde(rename="V.scalar")] Scalar(f32),
    #[serde(rename="V.color3")] Color([f32;3]),
    #[serde(rename="V.mask")] Mask(f32),
    #[serde(rename="V.normalTS")] Normal([f32;3]),
}
impl Value {
    fn socket(self) -> Socket { match self { Self::Scalar(_)=>Socket::Scalar,Self::Color(_)=>Socket::Color,Self::Mask(_)=>Socket::Mask,Self::Normal(_)=>Socket::Normal } }
    fn constant(self) -> Constant { match self { Self::Scalar(v)=>Constant::Float(v), Self::Color(v)=>Constant::Color(v),Self::Mask(v)=>Constant::Mask(v),Self::Normal(v)=>Constant::Normal(v) } }
    fn valid(self) -> bool {
        match self {
            Self::Normal(v)=>v.iter().all(|v|v.is_finite()) && (v[0].hypot(v[1]).hypot(v[2])-1.0).abs()<=1e-5,
            Self::Scalar(v)|Self::Mask(v)=>(0.0..=1.0).contains(&v),
            Self::Color(v)=>v.iter().all(|v|(0.0..=1.0).contains(v)),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="lowercase")]
pub enum OverlayMode { Replace, Multiply }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotMode { pub channel: Channel, pub mode: OverlayMode }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag="operator", rename_all_fields="camelCase", deny_unknown_fields)]
pub enum Operator {
    #[serde(rename="source.material@1")] Material { material_id: Option<String> },
    #[serde(rename="source.generator@1")] Generator { instance_id: Option<String>, output_id: Option<String>, field_type: FieldKind },
    /// Scene-bound typed attribute demand. No payload, index or GPU address is persisted.
    #[serde(rename="source.geometryAttribute@1")] GeometryAttribute { selector: ir::GeometrySelector },
    #[serde(rename="compiler.staticImage@1")] StaticImage { source_id: String, field_type: FieldKind },
    #[serde(rename="compiler.bindingSample@1")] BindingSample { field_type: FieldKind, factor:f32, bias:f32 },
    #[serde(rename="compiler.projectedGenerator@1")] ProjectedGenerator { instance_id: String, output_id: String, projection: ir::FieldProjection },
    #[serde(rename="value.float@1")] Float { value: f32 },
    #[serde(rename="value.color@1")] Color { value: [f32;3] },
    #[serde(rename="value.mask@1")] MaskValue { value: f32 },
    #[serde(rename="value.normal@1")] Normal { value: [f32;3] },
    #[serde(rename="value.parameter@1")] Parameter { default: Value },
    #[serde(rename="mapping.metric@1")] Metric { repeat_mm: [f64;2], rotation_deg: f64, offset_u: f64, offset_v: f64, address: GeneratorAddressMode },
    #[serde(rename="mapping.sample@1")] Sample { field_type: FieldKind },
    #[serde(rename="compiler.convertUniform@1")] ConvertUniform { conversion: rw_texture_engine::Conversion },
    // Private resolved-graph operations. No authored palette/socket contract.
    #[serde(rename="compiler.laneBlend@1")] LaneBlend { channel: Channel },
    #[serde(rename="compiler.laneMultiply@1")] LaneMultiply { channel: Channel },
    #[serde(rename="compiler.laneAffine@1")] LaneAffine { channel: Channel, factor:f32, bias:f32 },
    // CPU-only private physical RGB rebase. No persisted authoring or VM opcode.
    #[serde(rename="compiler.rgbRebase@1")] RgbRebase { start:[f32;3], end:[f32;3] },
    #[serde(rename="material.combine@1")] Combine { channels: Vec<Channel> },
    #[serde(rename="material.split@1")] Split,
    #[serde(rename="material.blend@1")] Blend,
    #[serde(rename="material.overlay@1")] Overlay { slot_modes: Vec<SlotMode> },
    /// Exact sparse physical constants. This is an authoring Bundle, not a second material definition.
    #[serde(rename="bundle.uniform@1")] BundleUniform { properties: BTreeMap<String,serde_json::Value> },
    #[serde(rename="bundle.physicalRange@1")] BundlePhysicalRange { semantic: String, start: [f64;3], end: [f64;3] },
    #[serde(rename="bundle.combine@1")] BundleCombine,
    #[serde(rename="bundle.override@1")] BundleOverride,
    #[serde(rename="bundle.filter@1")] BundleFilter { keys: Vec<String>, allow: bool },
    /// Explicit destination -> source map. Preserves exact typed values/roots.
    #[serde(rename="bundle.route@1")] BundleRoute { routes: BTreeMap<String,String> },
    #[serde(rename="bundle.map@1")] BundleMap { semantic: String },
    #[serde(rename="bundle.split@1")] BundleSplit { keys: Vec<String> },
    #[serde(rename="material.output@1")] Output,
    #[serde(rename="mask.invert@1")] Invert,
    #[serde(rename="mask.union@1")] Union,
    #[serde(rename="mask.intersect@1")] Intersect,
    #[serde(rename="mask.subtract@1")] Subtract,
    #[serde(rename="mask.multiply@1")] MultiplyMask,
    #[serde(rename="mask.xor@1")] Xor,
    #[serde(rename="mask.add@1")] AddMask,
    #[serde(rename="mask.mix@1")] MaskMix,
    #[serde(rename="mask.colorize@1")] MaskColorize,
    #[serde(rename="scalar.multiply@1")] ScalarMultiply,
    #[serde(rename="scalar.mix@1")] ScalarMix,
    #[serde(rename="color.mix@1")] ColorMix,
    #[serde(rename="color.tint@1")] ColorTint,
    #[serde(rename="normal.blend@1")] NormalBlend,
    #[serde(rename="normal.combine@1")] NormalCombine,
    #[serde(rename="scalar.fieldMultiply@1")] ScalarFieldMultiply,
    #[serde(rename="scalar.fieldMix@1")] ScalarFieldMix,
    #[serde(rename="color.fieldMix@1")] ColorFieldMix,
    #[serde(rename="color.fieldTint@1")] ColorFieldTint,
    #[serde(rename="mask.fieldMix@1")] MaskFieldMix,
    #[serde(rename="mask.fieldMultiply@1")] MaskFieldMultiply,
    #[serde(rename="mask.fieldInvert@1")] MaskFieldInvert,
    #[serde(rename="normal.fieldCombine@1")] NormalFieldCombine,
    #[serde(rename="normal.fieldBlend@1")] NormalFieldBlend,
}
/// Internal namespace separates canonical property roots from V8 sink IDs,
/// especially physical emission_color versus legacy radiance color.
pub fn named_property_root(key:&str)->String{format!("property.{key}")}
pub fn semantic_value_socket(key:&str)->Option<(&str,Socket)>{
    use crate::smart_bundle::{sampled_kind,SampledKind};
    let socket=match sampled_kind(key)?{SampledKind::Scalar=>Socket::Scalar,SampledKind::Color=>Socket::Color,SampledKind::Mask=>Socket::Mask,SampledKind::NormalTs=>Socket::Normal};Some((key,socket))
}
impl Operator {
    pub fn id(&self) -> &'static str {
        match self {
            Self::GeometryAttribute{..}=>"source.geometryAttribute@1",Self::Material{..}=>"source.material@1", Self::Generator{..}=>"source.generator@1", Self::ProjectedGenerator{..}=>"compiler.projectedGenerator@1", Self::StaticImage{..}=>"compiler.staticImage@1", Self::BindingSample{..}=>"compiler.bindingSample@1", Self::Float{..}=>"value.float@1", Self::Color{..}=>"value.color@1", Self::MaskValue{..}=>"value.mask@1",Self::Normal{..}=>"value.normal@1",Self::Parameter{..}=>"value.parameter@1", Self::Metric{..}=>"mapping.metric@1",Self::Sample{..}=>"mapping.sample@1",Self::ConvertUniform{..}=>"compiler.convertUniform@1", Self::LaneBlend{..}=>"compiler.laneBlend@1",Self::LaneMultiply{..}=>"compiler.laneMultiply@1",Self::LaneAffine{..}=>"compiler.laneAffine@1",Self::RgbRebase{..}=>"compiler.rgbRebase@1",Self::Combine{..}=>"material.combine@1",Self::Split=>"material.split@1",Self::Blend=>"material.blend@1",Self::Overlay{..}=>"material.overlay@1",Self::BundleUniform{..}=>"bundle.uniform@1",Self::BundlePhysicalRange{..}=>"bundle.physicalRange@1",Self::BundleCombine=>"bundle.combine@1",Self::BundleOverride=>"bundle.override@1",Self::BundleFilter{..}=>"bundle.filter@1",Self::BundleRoute{..}=>"bundle.route@1",Self::BundleMap{..}=>"bundle.map@1",Self::BundleSplit{..}=>"bundle.split@1",Self::Output=>"material.output@1",Self::Invert=>"mask.invert@1",Self::Union=>"mask.union@1",Self::Intersect=>"mask.intersect@1",Self::Subtract=>"mask.subtract@1",Self::MultiplyMask=>"mask.multiply@1",Self::Xor=>"mask.xor@1",Self::AddMask=>"mask.add@1",Self::MaskMix=>"mask.mix@1",Self::MaskColorize=>"mask.colorize@1",Self::ScalarMultiply=>"scalar.multiply@1",Self::ScalarMix=>"scalar.mix@1",Self::ColorMix=>"color.mix@1",Self::ColorTint=>"color.tint@1",Self::NormalBlend=>"normal.blend@1",Self::NormalCombine=>"normal.combine@1",Self::ScalarFieldMultiply=>"scalar.fieldMultiply@1",Self::ScalarFieldMix=>"scalar.fieldMix@1",Self::ColorFieldMix=>"color.fieldMix@1",Self::ColorFieldTint=>"color.fieldTint@1",Self::MaskFieldMix=>"mask.fieldMix@1",Self::MaskFieldMultiply=>"mask.fieldMultiply@1",Self::MaskFieldInvert=>"mask.fieldInvert@1",Self::NormalFieldCombine=>"normal.fieldCombine@1",Self::NormalFieldBlend=>"normal.fieldBlend@1"
        }
    }
    fn literal(&self) -> Option<Value> { match self { Self::Float{value}=>Some(Value::Scalar(*value)),Self::Color{value}=>Some(Value::Color(*value)),Self::MaskValue{value}=>Some(Value::Mask(*value)),Self::Normal{value}=>Some(Value::Normal(*value)),Self::Parameter{default}=>Some(*default),_=>None } }
    fn metric(&self) -> Option<MetricSampling> { match self { Self::Metric{repeat_mm,rotation_deg,offset_u,offset_v,address}=>Some(MetricSampling{repeat_mm:*repeat_mm,transform:TextureUvTransform{rotation_deg:*rotation_deg,offset_u:*offset_u,offset_v:*offset_v},address:*address}), _=>None } }
    fn mask_operator(&self) -> Option<&'static str> { match self { Self::Invert|Self::MaskFieldInvert=>Some("mask.invert@1"),Self::Union=>Some("mask.union@1"),Self::Intersect=>Some("mask.intersection@1"),Self::Subtract=>Some("mask.difference@1"),Self::MultiplyMask|Self::MaskFieldMultiply=>Some("mask.multiply@1"),Self::Xor=>Some("mask.xor@1"),Self::AddMask=>Some("mask.add@1"),_=>None } }
    pub fn inputs(&self) -> Vec<(&'static str, Socket)> {
        use Socket::*;
        match self {
            Self::Sample{field_type}|Self::BindingSample{field_type,..}=>vec![("field",field_type.field()),("mapping",MetricMapping)],
            Self::ConvertUniform{conversion}=>uniform_conversion_kinds(conversion).map(|(from,_)|vec![("source",from.sampled())]).unwrap_or_default(),
            Self::LaneBlend{channel}=>vec![("base",channel.socket()),("top",channel.socket()),("mask",Mask)],
            Self::LaneMultiply{channel}=>vec![("base",channel.socket()),("detail",channel.socket())],
            Self::LaneAffine{channel,..}=>vec![("source",channel.socket())],
            Self::RgbRebase{..}=>vec![("source",Color)],
            Self::Combine{channels}=>channels.iter().map(|c|(c.port(),c.socket())).collect(),
            Self::Split|Self::Output|Self::BundleFilter{..}|Self::BundleRoute{..}|Self::BundleSplit{..}=>vec![("material",Bundle)],
            Self::BundleCombine=>vec![("a",Bundle),("b",Bundle)],
            Self::BundleOverride=>vec![("base",Bundle),("detail",Bundle)],
            Self::BundlePhysicalRange{semantic,..}=>crate::contracts::physical_field::PhysicalField::from_semantic(semantic).map(|p|vec![("value",if p.is_rgb(){Color}else{Scalar})]).unwrap_or_default(),
            Self::BundleMap{semantic}=>semantic_value_socket(semantic).map(|(_,t)|vec![("value",t)]).unwrap_or_default(),
            Self::Blend=>vec![("base",Bundle),("top",Bundle),("mask",Mask)],
            Self::Overlay{..}=>vec![("base",Bundle),("detail",Bundle)],
            Self::MaskMix=>vec![("a",Mask),("b",Mask),("mask",Mask)],
            Self::MaskColorize=>vec![("background",Color),("foreground",Color),("mask",Mask)],
            Self::ScalarMultiply=>vec![("a",Scalar),("b",Scalar)],
            Self::ScalarMix=>vec![("a",Scalar),("b",Scalar),("mask",Mask)],
            Self::ColorMix=>vec![("a",Color),("b",Color),("mask",Mask)],
            Self::ColorTint=>vec![("color",Color),("tint",Color)],
            Self::NormalBlend=>vec![("base",Normal),("top",Normal),("mask",Mask)],
            Self::NormalCombine=>vec![("base",Normal),("detail",Normal)],
            Self::ScalarFieldMultiply=>vec![("a",FieldScalar),("b",FieldScalar)],
            Self::ScalarFieldMix=>vec![("a",FieldScalar),("b",FieldScalar),("mask",FieldMask)],
            Self::ColorFieldMix=>vec![("a",FieldColor),("b",FieldColor),("mask",FieldMask)],
            Self::ColorFieldTint=>vec![("color",FieldColor),("tint",FieldColor)],
            Self::MaskFieldMix=>vec![("a",FieldMask),("b",FieldMask),("mask",FieldMask)],
            Self::MaskFieldMultiply=>vec![("a",FieldMask),("b",FieldMask)],
            Self::MaskFieldInvert=>vec![("a",FieldMask)],
            Self::NormalFieldCombine=>vec![("base",FieldNormal),("detail",FieldNormal)],
            Self::NormalFieldBlend=>vec![("base",FieldNormal),("top",FieldNormal),("mask",FieldMask)],
            Self::Invert=>vec![("a",Mask)],
            op if op.mask_operator().is_some()=>vec![("a",Mask),("b",Mask)],
            _=>vec![],
        }
    }
    pub fn outputs(&self) -> Vec<(&str, Socket)> {
        use Socket::*;
        if let Some(value)=self.literal(){return vec![("value",value.socket())];}
        match self {
            Self::Material{..}|Self::Combine{..}|Self::Blend|Self::Overlay{..}|Self::BundleUniform{..}|Self::BundlePhysicalRange{..}|Self::BundleCombine|Self::BundleOverride|Self::BundleFilter{..}|Self::BundleRoute{..}|Self::BundleMap{..}=>vec![("material",Bundle)],
            Self::BundleSplit{keys}=>keys.iter().filter_map(|k|semantic_value_socket(k)).chain(std::iter::once(("remaining",Bundle))).collect(),
            Self::GeometryAttribute{selector}=>vec![("value",match selector.projection{ir::GeometryProjection::Rgb=>Color,ir::GeometryProjection::Mask=>Mask,_=>Scalar})],
            Self::Generator{field_type,..}|Self::StaticImage{field_type,..}=>vec![("output",field_type.field())],
            Self::ProjectedGenerator{projection,..}=>vec![("output",if *projection==ir::FieldProjection::Rgb{FieldKind::Color.field()}else{FieldKind::Scalar.field()})],
            Self::Metric{..}=>vec![("mapping",MetricMapping)],
            Self::Sample{field_type}|Self::BindingSample{field_type,..}=>vec![("value",field_type.sampled())],
            Self::ConvertUniform{conversion}=>uniform_conversion_kinds(conversion).map(|(_,to)|vec![("value",to.sampled())]).unwrap_or_default(),
            Self::LaneBlend{channel}|Self::LaneMultiply{channel}|Self::LaneAffine{channel,..}=>vec![("value",channel.socket())],
            Self::RgbRebase{..}=>vec![("value",Color)],
            Self::Split=>Channel::ALL.iter().map(|c|(c.port(),c.socket())).collect(),
            Self::ScalarMultiply|Self::ScalarMix=>vec![("value",Scalar)],
            Self::MaskMix=>vec![("mask",Mask)],
            Self::ColorMix|Self::ColorTint|Self::MaskColorize=>vec![("color",Color)],
            Self::NormalBlend|Self::NormalCombine=>vec![("normal",Normal)],
            Self::ScalarFieldMultiply|Self::ScalarFieldMix=>vec![("value",FieldScalar)],
            Self::ColorFieldMix|Self::ColorFieldTint=>vec![("color",FieldColor)],
            Self::MaskFieldMix|Self::MaskFieldMultiply|Self::MaskFieldInvert=>vec![("mask",FieldMask)],
            Self::NormalFieldBlend|Self::NormalFieldCombine=>vec![("normal",FieldNormal)],
            op if op.mask_operator().is_some()=>vec![("mask",Mask)],
            _=>vec![],
        }
    }
    fn validate(&self, id: &str) -> Result<()> {
        let valid=match self {
            Self::Material{material_id:m}=>m.as_deref().map_or(true,material_id),
            Self::GeometryAttribute{selector}=>selector.valid(),
            Self::StaticImage{source_id,field_type}=>*field_type!=FieldKind::Mask&&source_id.strip_prefix("si_").is_some_and(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))),
            Self::ProjectedGenerator{instance_id,output_id:output,..}=>generator_id(instance_id)&&output_id(output),
            Self::Generator{instance_id,output_id:output,..}=>match (instance_id,output){(None,None)=>true,(Some(i),Some(o))=>generator_id(i)&&output_id(o),_=>false},
            Self::BindingSample{field_type,factor,bias}=>match field_type {
                FieldKind::Scalar|FieldKind::Color=>ir::valid_binding_affine(*factor,*bias),
                FieldKind::Normal=>(0.0..=1.0).contains(factor)&&*bias==0.,
                FieldKind::Mask=>false,
            },
            Self::ConvertUniform{conversion}=>uniform_conversion_kinds(conversion).is_some(),
            Self::LaneMultiply{channel}=>*channel!=Channel::Normal,
            Self::LaneAffine{channel,factor,bias}=>*channel!=Channel::Normal&&ir::valid_binding_affine(*factor,*bias),
            Self::RgbRebase{start,end}=>ir::valid_rgb_rebase(*start,*end),
            Self::Combine{channels}=>channels.len()<=6&&channels.iter().collect::<BTreeSet<_>>().len()==channels.len(),
            Self::BundleUniform{properties}=>crate::smart_bundle::canonical_uniform_bundle(properties).is_ok(),
            Self::BundlePhysicalRange{semantic,start,end}=>crate::contracts::physical_field::PhysicalField::from_semantic(semantic).and_then(|p|crate::contracts::physical_field::PhysicalRange::new(p,*start,*end)).is_some(),
            Self::BundleRoute{routes}=>crate::smart_bundle::validate_routes(routes).is_ok(),
            Self::BundleFilter{keys,..}=>keys.len()<=crate::smart_bundle::MAX_ENTRIES&&keys.iter().all(|k|crate::smart_bundle::descriptor(k).is_some())&&keys.iter().collect::<BTreeSet<_>>().len()==keys.len(),
            Self::BundleSplit{keys}=>keys.len()<=crate::smart_bundle::MAX_ENTRIES&&keys.iter().all(|k|semantic_value_socket(k).is_some())&&keys.iter().collect::<BTreeSet<_>>().len()==keys.len(),
            Self::BundleMap{semantic}=>semantic_value_socket(semantic).is_some(),
            Self::Overlay{slot_modes}=>!slot_modes.is_empty()&&slot_modes.len()<=6&&slot_modes.iter().map(|m|m.channel).collect::<BTreeSet<_>>().len()==slot_modes.len()&&slot_modes.iter().all(|m|m.channel!=Channel::Normal||m.mode!=OverlayMode::Multiply),
            op if op.literal().is_some()=>op.literal().is_some_and(Value::valid),
            op if op.metric().is_some()=>op.metric().is_some_and(|m|m.transform.metric_offset_axes(m.repeat_mm.map(|v|v/1000.0)).is_ok()),
            _=>true,
        };
        if valid{Ok(())}else{Err(err("MAT_GRAPH_PARAMETER",id,"invalid operator parameters"))}
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node { pub id: String, pub operation: Operator }
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint { pub node: String, pub port: String }
impl Endpoint { pub fn new(node: &str,port: &str)->Self{Self{node:node.into(),port:port.into()}} }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge { pub from: Endpoint, pub to: Endpoint }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition { pub id: String, pub nodes: Vec<Node>, pub edges: Vec<Edge> }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Override { pub parameter: String, pub value: Value }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Instance { pub material_id: String, pub definition_id: String, pub overrides: Vec<Override> }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document { pub schema: String, pub definitions: Vec<Definition>, pub instances: Vec<Instance> }

fn acyclic(count: usize, edges: &[(usize,usize)], path: &str) -> Result<()> {
    let mut incoming=vec![0usize;count];let mut children=vec![Vec::new();count];
    for &(a,b) in edges {incoming[b]+=1;children[a].push(b);}
    let mut ready:BTreeSet<_>=incoming.iter().enumerate().filter_map(|(i,&n)|(n==0).then_some(i)).collect();
    let mut visited=0;
    while let Some(i)=ready.pop_first(){visited+=1;for &j in &children[i]{incoming[j]-=1;if incoming[j]==0{ready.insert(j);}}}
    if visited==count{Ok(())}else{Err(err("MAT_GRAPH_CYCLE",path,"cycle, including disconnected nodes"))}
}
impl Definition {
    fn node(&self,id:&str)->Option<&Node>{self.nodes.iter().find(|n|n.id==id)}
    fn parent(&self,node:&str,port:&str)->Option<&Endpoint>{self.edges.iter().find(|e|e.to.node==node&&e.to.port==port).map(|e|&e.from)}
    /// Drafts may contain unconnected operators. Wrong types, duplicate inputs,
    /// cycles, missing endpoint IDs and invalid parameters are never drafts.
    pub fn validate(&self)->Result<()> {
        if !node_id(&self.id)||self.nodes.len()>ir::MAX_NODES||self.edges.len()>MAX_GRAPH_EDGES{return Err(err("MAT_GRAPH_BUDGET",&self.id,"definition identity or count"));}
        let mut index=BTreeMap::new();let mut outputs=0;
        for (i,n) in self.nodes.iter().enumerate(){
            if !node_id(&n.id)||index.insert(n.id.as_str(),i).is_some(){return Err(err("MAT_GRAPH_NODE",&n.id,"invalid or duplicate node id"));}
            n.operation.validate(&n.id)?;
            if matches!(&n.operation,Operator::Output){outputs+=1;}
        }
        if outputs>1{return Err(err("MAT_GRAPH_OUTPUT",&self.id,"only one material output"));}
        let mut occupied=BTreeSet::new();let mut dependencies=Vec::new();
        for e in &self.edges {
            let a=*index.get(e.from.node.as_str()).ok_or_else(||err("MAT_GRAPH_EDGE",&e.from.node,"source missing"))?;
            let b=*index.get(e.to.node.as_str()).ok_or_else(||err("MAT_GRAPH_EDGE",&e.to.node,"target missing"))?;
            let from=self.nodes[a].operation.outputs().into_iter().find(|(p,_)|*p==e.from.port.as_str()).map(|(_,t)|t);
            let to=self.nodes[b].operation.inputs().into_iter().find(|(p,_)|*p==e.to.port.as_str()).map(|(_,t)|t);
            if from.is_none()||from!=to{return Err(err("MAT_GRAPH_TYPE",&e.to.node,"incompatible or absent port; no implicit conversion"));}
            if !occupied.insert(&e.to){return Err(err("MAT_GRAPH_EDGE",&e.to.node,"input already connected"));}
            dependencies.push((a,b));
        }
        acyclic(self.nodes.len(),&dependencies,&self.id)
    }
}
/// Candidate edits, not a replacement document or UI authority. Node placement
/// belongs to graphPresentation; callers commit semantic edit + position once.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag="kind",rename_all="camelCase",deny_unknown_fields)]
pub enum Edit {
    Insert { node: Node },
    SetOperation { node: String, operation: Operator },
    Connect { edge: Edge, replace: bool },
    Disconnect { edge: Edge },
    Delete { node: String },
}
impl Definition {
    pub fn edited(&self,edit:Edit)->Result<Self>{
        self.validate()?;let mut next=self.clone();
        match edit {
            Edit::Insert{node}=>next.nodes.push(node),
            Edit::SetOperation{node,operation}=>{let n=next.nodes.iter_mut().find(|n|n.id==node).ok_or_else(||err("MAT_GRAPH_NODE",&node,"unknown node"))?;if n.operation.id()!=operation.id(){return Err(err("MAT_GRAPH_NODE",&node,"cannot change operator kind"));}n.operation=operation;},
            Edit::Connect{edge,replace}=>{if replace{next.edges.retain(|e|e.to!=edge.to);}next.edges.push(edge);},
            Edit::Disconnect{edge}=>{let i=next.edges.iter().position(|e|*e==edge).ok_or_else(||err("MAT_GRAPH_EDGE",&edge.to.node,"stale connection"))?;next.edges.remove(i);},
            Edit::Delete{node}=>{let i=next.nodes.iter().position(|n|n.id==node).ok_or_else(||err("MAT_GRAPH_NODE",&node,"unknown node"))?;next.nodes.remove(i);next.edges.retain(|e|e.from.node!=node&&e.to.node!=node);},
        }
        next.validate()?;Ok(next)
    }
}
impl Document {
    pub fn parse(json: &str)->Result<Self>{
        if json.len()>MAX_DOCUMENT_BYTES{return Err(err("MAT_GRAPH_BUDGET","/","document byte limit"));}
        let value:Self=serde_json::from_str(json).map_err(|e|err("MAT_GRAPH_SCHEMA","/",&e.to_string()))?;
        value.validate()?;Ok(value)
    }
    fn definition(&self,instance:usize)->&Definition{let id=&self.instances[instance].definition_id;self.definitions.iter().find(|d|&d.id==id).expect("validated instance definition")}
    fn instance_index(&self,id:&str)->Option<usize>{self.instances.iter().position(|i|i.material_id==id)}
    pub fn validate(&self)->Result<()> {self.validate_with_external(&BTreeSet::new())}
    pub fn validate_with_external(&self,external:&BTreeSet<&str>)->Result<()> {
        if self.schema!=SCHEMA||self.definitions.len()>MAX_DEFINITIONS||self.instances.len()>MAX_INSTANCES||self.definitions.iter().map(|d|d.nodes.len()).sum::<usize>()>MAX_DOCUMENT_NODES{return Err(err("MAT_GRAPH_BUDGET","/","schema or document count"));}
        let mut definitions=BTreeMap::new();let mut instances=BTreeMap::new();
        for d in &self.definitions{d.validate()?;if definitions.insert(d.id.as_str(),d).is_some(){return Err(err("MAT_GRAPH_DEFINITION",&d.id,"duplicate definition"));}}
        for (i,m) in self.instances.iter().enumerate(){
            if !material_id(&m.material_id)||instances.insert(m.material_id.as_str(),i).is_some(){return Err(err("MAT_GRAPH_INSTANCE",&m.material_id,"invalid or duplicate material instance"));}
            let d=definitions.get(m.definition_id.as_str()).ok_or_else(||err("MAT_GRAPH_DEFINITION",&m.definition_id,"missing definition"))?;
            if m.overrides.len()>ir::MAX_PARAMETERS{return Err(err("MAT_GRAPH_BUDGET",&m.material_id,"override count"));}
            let mut seen=BTreeSet::new();for o in &m.overrides{
                if !seen.insert(&o.parameter)||!o.value.valid()||!d.node(&o.parameter).is_some_and(|n|matches!(&n.operation,Operator::Parameter{default} if default.socket()==o.value.socket())){return Err(err("MAT_GRAPH_PARAMETER",&o.parameter,"unknown, duplicate or incompatible override"));}
            }
        }
        // All material references, including dead nodes, are checked against
        // instance IDs. They do not snapshot, copy, or silently resolve by name.
        for d in &self.definitions{for n in &d.nodes{if let Operator::Material{material_id:Some(m)}=&n.operation{if !instances.contains_key(m.as_str())&&!external.contains(m.as_str()){return Err(err("MAT_GRAPH_INSTANCE",m,"missing referenced material"));}}}}
        let mut dependencies=Vec::new();
        for (i,m) in self.instances.iter().enumerate(){for n in &definitions[m.definition_id.as_str()].nodes{if let Operator::Material{material_id:Some(m)}=&n.operation{if let Some(&j)=instances.get(m.as_str()){dependencies.push((j,i));}}}}
        acyclic(self.instances.len(),&dependencies,"/instances")
    }
    /// Validate a complete document candidate; no implicit mutation of another
    /// definition or material instance. Graph edit and document-wide cycle checks
    /// occur before a Host can admit or commit the candidate.
    pub fn edited_definition(&self,id:&str,edit:Edit)->Result<Self>{
        self.validate()?;let mut next=self.clone();let d=next.definitions.iter_mut().find(|d|d.id==id).ok_or_else(||err("MAT_GRAPH_DEFINITION",id,"unknown definition"))?;
        *d=d.edited(edit)?;next.validate()?;Ok(next)
    }
    /// Lower a material instance and its live upstream references to the existing
    /// IR. Exact Generator leases are supplied by the trusted Host, keyed by
    /// logical instance ID. Missing/unresolved reachable inputs fail closed.
    /// Compile arbitrary named semantic roots using the same typed DAG lowerer.
    /// A property value does not need a dummy six-slot material or Output node.
    /// Roots are endpoint identities supplied by the validated native host.
    pub fn plan_roots(&self,id:&str,roots:&BTreeMap<String,Endpoint>,sources:&BTreeMap<String,ir::Source<'_>>,mut cancel:impl FnMut()->bool)->Result<ir::ExecutionPlan>{
        if cancel(){return Err(err("MAT_GRAPH_CANCELLED",id,"cancelled"));}
        if roots.is_empty()||roots.len()>ir::MAX_ROOTS||sources.len()>ir::MAX_SOURCES{return Err(err("MAT_GRAPH_BUDGET",id,"root or source count"));}
        self.validate()?;
        let index=self.instance_index(id).ok_or_else(||err("MAT_GRAPH_INSTANCE",id,"unknown material"))?;
        let mut lower=Lowerer{doc:self,sources,ir:ir::Definition::default(),memo:BTreeMap::new(),materials:BTreeMap::new(),depth:0,cancel:&mut cancel};
        for (semantic,endpoint) in roots{let key=lower.port(index,endpoint)?;lower.ir.roots.insert(semantic.clone(),key);}
        ir::plan(&lower.ir,&BTreeMap::new(),sources,&mut *lower.cancel)
    }
    pub fn plan_instance(&self,id:&str,sources:&BTreeMap<String,ir::Source<'_>>,cancel:impl FnMut()->bool)->Result<ir::ExecutionPlan>{
        self.plan_instance_with_roots(id,&BTreeMap::new(),sources,cancel)
    }
    /// Append explicitly selected canonical property endpoints to the same
    /// sealed ordinary owner plan. Compatibility sinks retain exact identities.
    pub fn plan_instance_with_roots(&self,id:&str,roots:&BTreeMap<String,Endpoint>,sources:&BTreeMap<String,ir::Source<'_>>,mut cancel:impl FnMut()->bool)->Result<ir::ExecutionPlan>{
        if roots.len()>crate::surface_profile::PROPERTIES.len()||roots.keys().any(|k|crate::surface_profile::descriptor(k).is_none()||matches!(k.as_str(),"base_color"|"base_metalness"|"specular_roughness"|"coat_weight")){return Err(err("MAT_GRAPH_PROPERTY_ROOT",id,"Invalid additional semantic root"));}
        if cancel(){return Err(err("MAT_GRAPH_CANCELLED",id,"cancelled"));}if sources.len()>ir::MAX_SOURCES{return Err(err("MAT_GRAPH_BUDGET",id,"source count"));}self.validate()?;
        let index=self.instance_index(id).ok_or_else(||err("MAT_GRAPH_INSTANCE",id,"unknown material"))?;
        let mut lower=Lowerer{doc:self,sources,ir:ir::Definition::default(),memo:BTreeMap::new(),materials:BTreeMap::new(),depth:0,cancel:&mut cancel};
        let root=lower.material(index)?;lower.ir.roots.insert("material".into(),root);
        for channel in Channel::ALL{let key=format!("i{index}.__sink.{}",channel.port());lower.ir.roots.insert(channel.slot().id().into(),key);}
        for (semantic,endpoint) in roots{let key=lower.port(index,endpoint)?;lower.ir.roots.insert(named_property_root(semantic),key);}
        ir::plan(&lower.ir,&BTreeMap::new(),sources,&mut *lower.cancel)
    }
}
struct Lowerer<'d,'s,'f,'c> {
    doc:&'d Document, sources:&'s BTreeMap<String,ir::Source<'f>>,ir:ir::Definition,
    memo:BTreeMap<(usize,Endpoint),String>,materials:BTreeMap<usize,String>,depth:usize,cancel:&'c mut dyn FnMut()->bool,
}
impl Lowerer<'_,'_,'_,'_> {
    fn add(&mut self,id:String,expr:Expr)->Result<String>{
        if self.ir.nodes.len()>=ir::MAX_NODES||self.ir.nodes.insert(id.clone(),expr).is_some(){return Err(err("MAT_GRAPH_BUDGET",&id,"expanded IR node limit or duplicate"));}Ok(id)
    }
    fn input(&mut self,i:usize,node:&str,port:&str)->Result<String>{
        let e=self.doc.definition(i).parent(node,port).cloned().ok_or_else(||err("MAT_GRAPH_INCOMPLETE",node,&format!("missing input {port}")))?;self.port(i,&e)
    }
    fn material(&mut self,i:usize)->Result<String>{
        if let Some(root)=self.materials.get(&i){return Ok(root.clone());}
        let output=self.doc.definition(i).nodes.iter().find(|n|matches!(&n.operation,Operator::Output)).map(|n|n.id.clone()).ok_or_else(||err("MAT_GRAPH_INCOMPLETE",&self.doc.instances[i].material_id,"missing material output"))?;
        let root=self.input(i,&output,"material")?;
        // Every assignable/referenceable material must explicitly supply all six
        // slots. A partial detail bundle may exist only between operators.
        let mut slots=BTreeMap::new();for c in Channel::ALL{let key=self.add(format!("i{i}.__sink.{}",c.port()),Expr::Slot{bundle:root.clone(),slot:c.slot()})?;slots.insert(c.slot(),key);}
        let key=self.add(format!("i{i}.__sink.material"),Expr::Bundle(slots))?;self.materials.insert(i,key.clone());Ok(key)
    }
    fn port(&mut self,i:usize,e:&Endpoint)->Result<String>{
        if self.depth>=MAX_EXPANSION_DEPTH{return Err(err("MAT_GRAPH_BUDGET",&e.node,"expanded graph depth limit"));}
        self.depth+=1;let result=self.port_inner(i,e);self.depth-=1;result
    }
    fn port_inner(&mut self,i:usize,e:&Endpoint)->Result<String>{
        if (self.cancel)(){return Err(err("MAT_GRAPH_CANCELLED",&e.node,"cancelled"));}
        if let Some(key)=self.memo.get(&(i,e.clone())){return Ok(key.clone());}
        // Bound recursion before expanding untrusted connected chains. The
        // document graph has already passed whole-graph cycle checks.
        let n=self.doc.definition(i).node(&e.node).cloned().ok_or_else(||err("MAT_GRAPH_EDGE",&e.node,"missing node"))?;
        if !n.operation.outputs().iter().any(|(p,_)|*p==e.port.as_str()){return Err(err("MAT_GRAPH_TYPE",&e.node,"unknown output port"));}
        let key=format!("i{i}.{}.{}",e.node,e.port);
        let expr=match &n.operation {
            Operator::Material{material_id:Some(m)}=>{let j=self.doc.instance_index(m).ok_or_else(||err("MAT_GRAPH_INSTANCE",m,"reference missing"))?;let root=self.material(j)?;self.memo.insert((i,e.clone()),root.clone());return Ok(root);},
            Operator::Generator{instance_id:Some(g),output_id:Some(o),field_type}=>{
                let source=self.sources.get(g).ok_or_else(||err("MAT_GRAPH_SOURCE",g,"missing exact admitted generator"))?;
                let actual=source.fields.fields().iter().find(|f|f.id()==o.as_str()).ok_or_else(||err("MAT_GRAPH_SOURCE",g,"missing output"))?;
                if actual.field_type()!=field_type.field_type(){return Err(err("MAT_GRAPH_TYPE",g,"declared field type differs from admitted interface"));}
                Expr::Field{source:g.clone(),output:o.clone()}
            },
            Operator::GeometryAttribute{selector}=>Expr::GeometryAttribute(selector.clone()),
            Operator::StaticImage{source_id,field_type}=>{
                let source=self.sources.get(source_id).ok_or_else(||err("MAT_GRAPH_SOURCE",source_id,"missing exact admitted image"))?;
                let expected_uid=format!("rw_static_image_{}",&source_id[3..]);
                if source.requested.scope!="SELF"||source.requested.library_uid.is_some()||source.requested.resource_uid!=expected_uid||source.requested.accepted_revision!=1{return Err(err("MAT_GRAPH_SOURCE",source_id,"image lease identity mismatch"));}
                let actual=source.fields.fields().iter().find(|f|f.id()=="image").ok_or_else(||err("MAT_GRAPH_SOURCE",source_id,"missing image field"))?;
                let expected=match field_type{FieldKind::Color=>("color","srgb8.rgb"),FieldKind::Scalar=>("data","data16.r"),FieldKind::Normal=>("normalTS","normal8.rgb"),FieldKind::Mask=>return Err(err("MAT_GRAPH_TYPE",source_id,"invalid image field kind"))};
                if actual.field_type()!=field_type.field_type()||(actual.semantic(),actual.declared_encoding())!=expected{return Err(err("MAT_GRAPH_TYPE",source_id,"image field type mismatch"));}
                Expr::Field{source:source_id.clone(),output:"image".into()}
            },
            Operator::ProjectedGenerator{instance_id:g,output_id:o,projection}=>{
                let source=self.sources.get(g).ok_or_else(||err("MAT_GRAPH_SOURCE",g,"missing exact admitted generator"))?;
                let actual=source.fields.fields().iter().find(|f|f.id()==o.as_str()).ok_or_else(||err("MAT_GRAPH_SOURCE",g,"missing output"))?;
                if !projection.admits(actual.semantic(),actual.declared_encoding(),actual.field_type()){return Err(err("MAT_GRAPH_TYPE",g,"invalid explicit field projection"));}
                Expr::ProjectedField{source:g.clone(),output:o.clone(),projection:*projection}
            },
            Operator::Parameter{default}=>{let value=self.doc.instances[i].overrides.iter().find(|o|o.parameter==n.id).map_or(*default,|o|o.value);Expr::Literal(value.constant())},
            op if op.literal().is_some()=>Expr::Literal(op.literal().unwrap().constant()),
            Operator::Sample{..}|Operator::BindingSample{..}=>{
                let map=self.doc.definition(i).parent(&n.id,"mapping").and_then(|p|self.doc.definition(i).node(&p.node)).and_then(|n|n.operation.metric()).ok_or_else(||err("MAT_GRAPH_INCOMPLETE",&n.id,"missing metric mapping"))?;
                let field=self.input(i,&n.id,"field")?;
                match &n.operation {Operator::BindingSample{factor,bias,..}=>Expr::BindingSample{field,mapping:map,factor:*factor,bias:*bias},_=>Expr::Sample{field,mapping:map}}
            },
            Operator::ConvertUniform{conversion}=>Expr::ConvertUniform{source:self.input(i,&n.id,"source")?,conversion:conversion.clone()},
            Operator::LaneBlend{channel}=>Expr::SlotBlend{slot:channel.slot(),base:self.input(i,&n.id,"base")?,top:self.input(i,&n.id,"top")?,mask:self.input(i,&n.id,"mask")?},
            Operator::LaneMultiply{channel}=>Expr::SlotMultiply{slot:channel.slot(),base:self.input(i,&n.id,"base")?,detail:self.input(i,&n.id,"detail")?},
            Operator::LaneAffine{channel,factor,bias}=>Expr::SlotAffine{slot:channel.slot(),source:self.input(i,&n.id,"source")?,factor:*factor,bias:*bias},
            Operator::RgbRebase{start,end}=>Expr::RgbRebase{source:self.input(i,&n.id,"source")?,start:*start,end:*end},
            Operator::Combine{channels}=>{let mut slots=BTreeMap::new();for c in channels{slots.insert(c.slot(),self.input(i,&n.id,c.port())?);}Expr::Bundle(slots)},
            Operator::Split=>{let c=Channel::from_port(&e.port).ok_or_else(||err("MAT_GRAPH_TYPE",&n.id,"unknown channel"))?;Expr::Slot{bundle:self.input(i,&n.id,"material")?,slot:c.slot()}},
            Operator::Blend=>Expr::Blend{base:self.input(i,&n.id,"base")?,top:self.input(i,&n.id,"top")?,mask:self.input(i,&n.id,"mask")?},
            Operator::Overlay{slot_modes}=>Expr::Overlay{base:self.input(i,&n.id,"base")?,detail:self.input(i,&n.id,"detail")?,modes:slot_modes.iter().map(|m|(m.channel.slot(),match m.mode{OverlayMode::Replace=>ir::OverlayMode::Replace,OverlayMode::Multiply=>ir::OverlayMode::Multiply})).collect()},
            Operator::MaskMix|Operator::MaskFieldMix=>{
                let a=self.input(i,&n.id,"a")?;let b=self.input(i,&n.id,"b")?;let m=self.input(i,&n.id,"mask")?;
                let inv=self.add(format!("{key}.not"),Expr::Mask{operator:"mask.invert@1".into(),inputs:vec![m.clone()]})?;
                let aw=self.add(format!("{key}.weightedA"),Expr::Mask{operator:"mask.multiply@1".into(),inputs:vec![a,inv]})?;
                let bw=self.add(format!("{key}.weightedB"),Expr::Mask{operator:"mask.multiply@1".into(),inputs:vec![b,m]})?;
                Expr::Mask{operator:"mask.add@1".into(),inputs:vec![aw,bw]}
            },
            Operator::MaskColorize=>Expr::ValueMix{color:true,a:self.input(i,&n.id,"background")?,b:self.input(i,&n.id,"foreground")?,mask:self.input(i,&n.id,"mask")?},
            Operator::ScalarMultiply|Operator::ScalarFieldMultiply=>Expr::ValueMultiply{color:false,a:self.input(i,&n.id,"a")?,b:self.input(i,&n.id,"b")?},
            Operator::ScalarMix|Operator::ScalarFieldMix=>Expr::ValueMix{color:false,a:self.input(i,&n.id,"a")?,b:self.input(i,&n.id,"b")?,mask:self.input(i,&n.id,"mask")?},
            Operator::ColorMix|Operator::ColorFieldMix=>Expr::ValueMix{color:true,a:self.input(i,&n.id,"a")?,b:self.input(i,&n.id,"b")?,mask:self.input(i,&n.id,"mask")?},
            Operator::ColorTint|Operator::ColorFieldTint=>Expr::ValueMultiply{color:true,a:self.input(i,&n.id,"color")?,b:self.input(i,&n.id,"tint")?},
            Operator::NormalBlend=>Expr::NormalBlend{base:self.input(i,&n.id,"base")?,top:self.input(i,&n.id,"top")?,mask:self.input(i,&n.id,"mask")?},
            Operator::NormalCombine=>Expr::NormalCombine{base:self.input(i,&n.id,"base")?,detail:self.input(i,&n.id,"detail")?},
            Operator::NormalFieldCombine=>Expr::NormalFieldCombine{base:self.input(i,&n.id,"base")?,detail:self.input(i,&n.id,"detail")?},
            Operator::NormalFieldBlend=>Expr::NormalFieldBlend{base:self.input(i,&n.id,"base")?,top:self.input(i,&n.id,"top")?,mask:self.input(i,&n.id,"mask")?},
            op if op.mask_operator().is_some()=>{let mut args=vec![self.input(i,&n.id,"a")?];if !matches!(op,Operator::Invert|Operator::MaskFieldInvert){args.push(self.input(i,&n.id,"b")?);}Expr::Mask{operator:op.mask_operator().unwrap().into(),inputs:args}},
            _=>return Err(err("MAT_GRAPH_INCOMPLETE",&n.id,"unbound source or non-value output")),
        };
        let key=self.add(key,expr)?;self.memo.insert((i,e.clone()),key.clone());Ok(key)
    }
}

// Scene-wide authoring contract. Definition/Instance above are private lowering
// records, never read from scene Appearance in the active Host.
// Transient resolved graph only; not an accepted scene authoring schema.
pub const UNIFIED_SCHEMA: &str = "rw.material.resolvedGraph/1";
pub const MATERIAL_PORTS: [&str;6]=["base_color","base_metalness","specular_roughness","coat_weight","geometry_normal","emission_color"];
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnifiedGraph { pub schema:String,pub nodes:Vec<CompositionNode>,pub edges:Vec<CompositionEdge> }
/// Same policy record used by Generator authoring; sampled cross-kind remains fenced.
pub type CompositionConversion = rw_texture_engine::Conversion;
pub(crate) fn uniform_conversion_kinds(c:&CompositionConversion)->Option<(FieldKind,FieldKind)> {
    let (a,b)=rw_texture_engine::conversion_signature(&c.policy)?;
    let (from,to)=(FieldKind::from_field_type(a)?,FieldKind::from_field_type(b)?);
    if matches!(from,FieldKind::Normal)||matches!(to,FieldKind::Normal)||!rw_texture_engine::connection_valid(a,b,Some(c)){return None;}
    Some((from,to))
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositionEdge {pub from:Endpoint,pub to:Endpoint,#[serde(default,skip_serializing_if="Option::is_none")] pub conversion:Option<CompositionConversion>}
impl CompositionEdge {pub fn implicit_sample(&self)->bool{self.conversion.as_ref().is_some_and(|c|c.policy=="fieldSample@1"&&c.channel.is_none())}}
/// Authoring-only retained values. The existing compiler Node stays unchanged.
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositionNode {pub id:String,pub operation:Operator,#[serde(default,skip_serializing_if="BTreeMap::is_empty")] pub locals:BTreeMap<String,Value>}
/// Native-owned exact Material authoring descriptors. JS is a generated
/// presentation projection; the existing compiler and physical validators stay authoritative.
fn material_authoring_metadata() -> &'static serde_json::Value {
    static TABLE: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!("../resources/RW_ARTIST_MATERIAL_METADATA_1.json")).expect("Material authoring metadata"))
}
fn material_local_default(op:&Operator,port:&str)->Option<Value>{
    let meta=material_authoring_metadata().get("operators")?.get(op.id())?.get("locals")?.get(port)?;
    let v:Value=serde_json::from_value(serde_json::json!({"type":meta.get("type")?,"value":meta.get("default")?})).ok()?;
    if !v.valid()||!op.inputs().iter().any(|(p,s)|*p==port&&*s==v.socket()){return None;}Some(v)
}
impl CompositionNode {
    pub fn local_operator(&self,port:&str)->Option<Operator>{
        let default=material_local_default(&self.operation,port)?;
        let v=self.locals.get(port).copied().unwrap_or(default);
        if !v.valid()||v.socket()!=default.socket(){return None;}
        match v {Value::Mask(v)=>Some(Operator::MaskValue{value:v}),Value::Scalar(v)=>Some(Operator::Float{value:v}),Value::Color(v)=>Some(Operator::Color{value:v}),Value::Normal(v)=>Some(Operator::Normal{value:v})}
    }
    fn validate_locals(&self)->Result<()> {
        for (port,v) in &self.locals {
            if !v.valid()||!material_local_default(&self.operation,port).is_some_and(|d|d.socket()==v.socket()){return Err(err("MAT_GRAPH_LOCAL",&self.id,"invalid retained local value"));}
        } Ok(())
    }
}
pub fn raw_field_port(port:&str)->Option<(&str,FieldKind)> {
    let mut it=port.split(':');if it.next()? != "raw" {return None;}
    let kind=match it.next()? {"F.float"=>FieldKind::Scalar,"F.color3"=>FieldKind::Color,"F.mask"=>FieldKind::Mask,"F.normalTS"=>FieldKind::Normal,_=>return None};
    let id=it.next()?;if it.next().is_some()||!output_id(id){return None;}Some((id,kind))
}
/// Explicit projections are authoring endpoints on exact Generator outputs,
/// never standalone compiler nodes in the saved document.
pub type GeneratorFieldDemand=(String,FieldKind,Option<ir::FieldProjection>);
pub fn generator_field_port(port:&str)->Option<(&str,FieldKind,Option<ir::FieldProjection>)>{
    if let Some((id,kind))=raw_field_port(port){return Some((id,kind,None));}
    let mut it=port.split(':');if it.next()? != "projected"{return None;}
    let p=ir::FieldProjection::from_port_name(it.next()?)?;let id=it.next()?;
    if it.next().is_some()||!output_id(id){return None;}
    Some((id,FieldKind::from_field_type(p.result_type().as_str())?,Some(p)))
}
/// Shared validation of a declared endpoint against an exact admitted recipe.
pub fn generator_field_matches(kind:FieldKind,projection:Option<ir::FieldProjection>,semantic:&str,encoding:&str,ty:&str)->bool{
    if let Some(p)=projection{p.result_type().as_str()==kind.field_type()&&p.admits(semantic,encoding,ty)}
    else{semantic!="height"&&ty==kind.field_type()&&rw_texture_engine::output_field_type(semantic,encoding)==Some(ty)}
}
/// Additional direct inputs use a separate namespace from the six compatibility
/// slots (in particular physical emission_color is NOT legacy radiance).
/// Only existing normalized sampled-value semantics are offered. Medium,
/// dimensional, signed and structural quantities need their own typed carrier.
pub fn named_surface_socket(key:&str)->Option<Socket>{
    if MATERIAL_PORTS[..4].contains(&key)||crate::surface_profile::descriptor(key).is_none()||crate::smart_bundle::rate_policy(key)!=crate::smart_bundle::RatePolicy::Surface{return None;}
    let (_,socket)=semantic_value_socket(key)?; match socket{Socket::Scalar=>Some(Socket::Scalar),Socket::Color=>Some(Socket::Color),_=>None}
}
pub fn surface_property_input(port:&str)->Option<&str>{let key=port.strip_prefix("property:")?;named_surface_socket(key)?;Some(key)}
fn material_socket(port:&str,output:bool)->Option<Socket>{if port=="bundle"{Some(Socket::Bundle)}else if let Some(i)=MATERIAL_PORTS.iter().position(|p|*p==port){Some(Channel::ALL[i].socket())}else if !output{named_surface_socket(surface_property_input(port)?)}else{None}}
impl UnifiedGraph {
    pub fn validate(&self,users:&BTreeSet<&str>,systems:&BTreeSet<&str>,generators:&BTreeSet<&str>)->Result<()> {
        if self.schema!=UNIFIED_SCHEMA||self.nodes.len()>1024||self.edges.len()>3072{return Err(err("MAT_GRAPH_SCHEMA","composition","unified document schema or count"));}
        let mut ops=BTreeMap::new();let mut index=BTreeMap::new();
        for n in &self.nodes {
            if !node_id(&n.id)||matches!(&n.operation,Operator::Material{..}|Operator::Generator{..}|Operator::ProjectedGenerator{..}|Operator::StaticImage{..}|Operator::BindingSample{..}|Operator::LaneBlend{..}|Operator::LaneMultiply{..}|Operator::LaneAffine{..}|Operator::RgbRebase{..}|Operator::Output|Operator::ConvertUniform{..})||ops.insert(format!("operator/{}",n.id),&n.operation).is_some(){return Err(err("MAT_GRAPH_NODE",&n.id,"invalid standalone operator"));}
            n.operation.validate(&n.id)?;n.validate_locals()?;index.insert(format!("operator/{}",n.id),index.len());
        }
        for id in users.iter().chain(systems.iter()){index.insert(format!("material/{id}"),index.len());}
        for id in generators{index.insert(format!("generator/{id}"),index.len());}
        let socket=|ep:&Endpoint,output:bool|->Option<Socket>{
            if let Some(op)=ops.get(&ep.node){return (if output{op.outputs()}else{op.inputs()}).into_iter().find(|(p,_)|*p==ep.port.as_str()).map(|(_,s)|s);}
            if let Some(id)=ep.node.strip_prefix("material/"){if users.contains(id)||output&&systems.contains(id){return material_socket(&ep.port,output);}return None;}
            if output&&ep.node.strip_prefix("generator/").is_some_and(|id|generators.contains(id)){return if ep.port=="bundle"{Some(Socket::Bundle)}else{generator_field_port(&ep.port).map(|(_,kind,_)|kind.field())};}None
        };
        let mut occupied=BTreeSet::new();let mut deps=Vec::new();
        for e in &self.edges{let a=socket(&e.from,true);let b=socket(&e.to,false);let direct=a.is_some()&&a==b&&e.conversion.is_none();let sampled=e.implicit_sample()&&e.from.node.starts_with("generator/")&&matches!((a,b),(Some(Socket::FieldMask),Some(Socket::Mask))|(Some(Socket::FieldColor),Some(Socket::Color))|(Some(Socket::FieldScalar),Some(Socket::Scalar))|(Some(Socket::FieldNormal),Some(Socket::Normal)));let uniform=e.conversion.as_ref().and_then(uniform_conversion_kinds).is_some_and(|(from,to)|a==Some(from.sampled())&&b==Some(to.sampled()));if !(direct||sampled||uniform)||!occupied.insert(&e.to){return Err(err("MAT_GRAPH_TYPE",&e.to.node,"missing/incompatible/occupied endpoint"));}let i=index.get(&e.from.node).ok_or_else(||err("MAT_GRAPH_EDGE",&e.from.node,"source missing"))?;let j=index.get(&e.to.node).ok_or_else(||err("MAT_GRAPH_EDGE",&e.to.node,"target missing"))?;deps.push((*i,*j));}
        acyclic(index.len(),&deps,"composition")
    }
    pub fn connected_material(&self,id:&str)->bool{let key=format!("material/{id}");self.edges.iter().any(|e|e.to.node==key)}
    pub fn generator_demand(&self)->BTreeMap<String,Vec<GeneratorFieldDemand>>{let mut d:BTreeMap<String,Vec<GeneratorFieldDemand>>=BTreeMap::new();for e in &self.edges{if let Some(id)=e.from.node.strip_prefix("generator/"){if let Some((port,kind,projection))=generator_field_port(&e.from.port){let rows=d.entry(id.into()).or_default();let row=(port.into(),kind,projection);if !rows.contains(&row){rows.push(row);}}}}d}
}
#[cfg(test)]
mod unified_tests {
    use super::*;
    #[test]fn material_authoring_metadata_matches_native_operations_and_local_sockets(){
        let table=material_authoring_metadata();assert_eq!(table["schema"],"rw.artist.materialMetadata/1");let rows=table["operators"].as_object().unwrap();assert_eq!(rows.len(),43);
        let expected= BTreeSet::from(["source.geometryAttribute@1", "value.float@1", "value.color@1", "value.mask@1", "value.normal@1", "value.parameter@1", "mapping.metric@1", "mapping.sample@1", "material.combine@1", "material.split@1", "material.blend@1", "material.overlay@1", "mask.invert@1", "mask.union@1", "mask.intersect@1", "mask.subtract@1", "mask.multiply@1", "mask.xor@1", "mask.add@1", "normal.blend@1", "normal.fieldCombine@1", "normal.fieldBlend@1", "normal.combine@1", "scalar.multiply@1", "scalar.mix@1", "color.mix@1", "color.tint@1", "mask.mix@1", "mask.colorize@1", "bundle.combine@1", "bundle.override@1", "bundle.filter@1", "bundle.uniform@1", "bundle.map@1", "bundle.split@1", "scalar.fieldMultiply@1", "scalar.fieldMix@1", "color.fieldMix@1", "color.fieldTint@1", "mask.fieldMix@1", "mask.fieldMultiply@1", "mask.fieldInvert@1", "bundle.route@1", "bundle.physicalRange@1"]);
        assert_eq!(rows.keys().map(String::as_str).collect::<BTreeSet<_>>(),expected);
        for (id,row) in rows {let mut encoded=row["defaults"].clone();encoded.as_object_mut().unwrap().insert("operator".into(),serde_json::json!(id));let op:Operator=serde_json::from_value(encoded).unwrap();assert_eq!(op.id(),id.as_str());op.validate(id).unwrap();
            let n=CompositionNode{id:"test".into(),operation:op.clone(),locals:BTreeMap::new()};for (port,_) in row["locals"].as_object().unwrap(){assert!(material_local_default(&op,port).is_some(),"{id}:{port}");assert!(n.local_operator(port).is_some());}
            for (port,_) in op.inputs(){assert_eq!(n.local_operator(port).is_some(),row["locals"].get(port).is_some(),"{id}:{port}");}
        }
        let n=CompositionNode{id:"blend".into(),operation:Operator::Blend,locals:BTreeMap::new()};assert_eq!(n.local_operator("mask"),Some(Operator::MaskValue{value:0.5}));assert_eq!(n.local_operator("base"),None);
    }
    #[test]fn s155_explicit_generator_projection_demand_and_types(){
        use ir::FieldProjection as P;
        for (port,kind,p,semantic,encoding,ty) in [("rgb",FieldKind::Color,P::Rgb,"colorAlpha","srgb8.rgba","F.color4"),("a",FieldKind::Scalar,P::Alpha,"colorAlpha","srgb8.rgba","F.color4"),("r",FieldKind::Scalar,P::Red,"packedData","data8.rgb","F.vec3"),("g",FieldKind::Scalar,P::Green,"packedData","data8.rgb","F.vec3"),("b",FieldKind::Scalar,P::Blue,"packedData","data8.rgb","F.vec3")]{
            let endpoint=format!("projected:{port}:result");assert_eq!(generator_field_port(&endpoint),Some(("result",kind,Some(p))));assert_eq!(p.port_name(),port);
            assert!(generator_field_matches(kind,Some(p),semantic,encoding,ty));assert!(!generator_field_matches(kind,Some(p),"height","data8.r","F.float"));
            assert!(!generator_field_matches(kind,Some(p),semantic,encoding,"F.float"));
        }
        assert!(!generator_field_matches(FieldKind::Scalar,Some(P::Red),"colorAlpha","srgb8.rgba","F.color4"));assert!(!generator_field_matches(FieldKind::Scalar,Some(P::Alpha),"packedData","data8.rgb","F.vec3"));
        for p in ["projected:x:result","projected:a:","projected:a:result:extra"]{assert!(generator_field_port(p).is_none());}
        let users=BTreeSet::from(["user:result"]);let generators=BTreeSet::from(["gi_00000000000000000000000000000001"]);
        let edge=|port,target|CompositionEdge{from:Endpoint::new("generator/gi_00000000000000000000000000000001",port),to:Endpoint::new("material/user:result",target),conversion:Some(CompositionConversion{policy:"fieldSample@1".into(),channel:None})};
        let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![],edges:vec![edge("projected:a:result","property:base_weight"),edge("projected:a:result","specular_roughness"),edge("projected:rgb:result","base_color")]};
        graph.validate(&users,&BTreeSet::new(),&generators).unwrap();assert_eq!(graph.generator_demand().values().next().unwrap().len(),2);
        graph.edges[0].from.port="projected:rgb:result".into();assert!(graph.validate(&users,&BTreeSet::new(),&generators).is_err());
    }
    #[test]fn direct_named_surface_inputs_are_typed_and_input_only(){
        let keys=crate::surface_profile::PROPERTIES.iter().filter(|d|named_surface_socket(d.id).is_some()).collect::<Vec<_>>();assert_eq!(keys.len(),17);assert_eq!(named_surface_socket("specular_weight"),Some(Socket::Scalar));
        for d in keys{let port=format!("property:{}",d.id);assert_eq!(material_socket(&port,false),named_surface_socket(d.id));assert_eq!(material_socket(&port,true),None);}
        assert_eq!(material_socket("property:base_weight",false),Some(Socket::Scalar));assert_eq!(material_socket("property:emission_color",false),Some(Socket::Color));
        for p in ["property:specular_ior","property:geometry_normal","property:base_color","property:unknown"]{assert_eq!(material_socket(p,false),None);}
        let users=BTreeSet::from(["user:result"]);let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![CompositionNode{id:"weight".into(),operation:Operator::Float{value:0.5},locals:BTreeMap::new()}],edges:vec![CompositionEdge{from:Endpoint::new("operator/weight","value"),to:Endpoint::new("material/user:result","property:base_weight"),conversion:None}]};
        graph.validate(&users,&BTreeSet::new(),&BTreeSet::new()).unwrap();assert!(graph.connected_material("user:result"));graph.edges[0].to.port="property:coat_color".into();assert!(graph.validate(&users,&BTreeSet::new(),&BTreeSet::new()).is_err());
    }
    #[test]fn flat_document_exact_types_and_global_cycles(){
        let users=BTreeSet::from(["user:paint","user:result"]);let systems=BTreeSet::from(["builtin:steel-satin"]);let generators=BTreeSet::new();
        let mut graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![CompositionNode{id:"blend".into(),operation:Operator::Blend,locals:BTreeMap::new()},CompositionNode{id:"mask".into(),operation:Operator::MaskValue{value:0.5},locals:BTreeMap::new()}],edges:vec![]};
        graph.validate(&users,&systems,&generators).unwrap();
        let edge=|a:&str,ap:&str,b:&str,bp:&str|CompositionEdge{from:Endpoint::new(a,ap),to:Endpoint::new(b,bp),conversion:None};
        graph.edges=vec![edge("material/builtin:steel-satin","bundle","operator/blend","base"),edge("material/user:paint","bundle","operator/blend","top"),edge("operator/mask","value","operator/blend","mask"),edge("operator/blend","material","material/user:result","bundle")];
        graph.validate(&users,&systems,&generators).unwrap();assert!(graph.connected_material("user:result"));assert!(!graph.connected_material("user:paint"));
        graph.edges.push(edge("material/user:result","bundle","material/user:paint","bundle"));assert!(graph.validate(&users,&systems,&generators).is_err());graph.edges.pop();
        graph.edges.push(edge("material/user:result","bundle","material/builtin:steel-satin","bundle"));assert!(graph.validate(&users,&systems,&generators).is_err());graph.edges.pop();
        graph.nodes.push(CompositionNode{id:"old".into(),operation:Operator::Output,locals:BTreeMap::new()});assert!(graph.validate(&users,&systems,&generators).is_err());
    }
}

// Internal I-B qualification adapter; active UnifiedGraph /3 is unchanged.
mod pcs_candidate;
pub use pcs_candidate::{complete_material_controls_with_context, complete_material_local_controls, prepare_material_candidate, prepare_material_candidate_with_generators, prepare_material_candidate_with_generator_closure, MaterialCandidatePlan, prepare_material_edit_candidate, MaterialCandidateEdit, MATERIAL_CANDIDATE_SCHEMA};

pub use pcs_candidate::{material_module_closure, material_module_resource_context, validate_material_module_generator_controls, material_module_from_selection_with_generator_controls, prepare_material_candidate_with_module_and_generator_closure, prepare_material_candidate_with_modules, MaterialModuleCall, MaterialModuleInterface, MaterialModulePayload, MaterialModulePort, MaterialModuleUniformPort, MaterialModuleSocket, ResolvedMaterialModuleRevision, SceneMaterialModuleRevision, MaterialModuleEdit, edit_material_module_document, edit_material_module_document_with_sources, material_module_from_selection, material_module_from_selection_with_sources, material_module_from_extract_selection, material_module_from_extract_selection_with_sources, MATERIAL_MODULE_CONTRACT};

#[cfg(test)]
mod gas_graph_tests {
 use super::*;
 #[test]fn s236_public_geometry_graph_roundtrips_and_composes(){
  let op=Operator::GeometryAttribute{selector:ir::GeometrySelector{uid:"paint".into(),domain:ir::GeometryDomain::Corner,projection:ir::GeometryProjection::Red}};
  let encoded=serde_json::to_value(&op).unwrap();assert_eq!(encoded,serde_json::json!({"operator":"source.geometryAttribute@1","selector":{"uid":"paint","domain":"Corner","projection":"Red"}}));assert_eq!(serde_json::from_value::<Operator>(encoded.clone()).unwrap(),op);let mut invalid=encoded;invalid["selector"]["payload"]=serde_json::json!([1]);assert!(serde_json::from_value::<Operator>(invalid).is_err());assert!(serde_json::from_str::<Operator>(r#"{"operator":"compiler.geometryAttribute@1","selector":{"uid":"paint","domain":"Corner","projection":"Red"}}"#).is_err());
  let public=serde_json::json!({"schema":MATERIAL_CANDIDATE_SCHEMA,"nodes":[{"id":"attr","operation":op.clone()}],"edges":[{"from":{"node":"operator/attr","port":"value"},"to":{"node":"material/user:test","port":"specular_roughness"}}],"controls":{"nodes":[],"parameters":[],"slots":[]}});
  let authored=prepare_material_candidate(&public.to_string(),&BTreeSet::from(["user:test"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();assert_eq!(authored.nodes[0].operation,op);
  let graph=UnifiedGraph{schema:UNIFIED_SCHEMA.into(),nodes:vec![CompositionNode{id:"attr".into(),operation:op.clone(),locals:BTreeMap::new()}],edges:vec![CompositionEdge{from:Endpoint::new("operator/attr","value"),to:Endpoint::new("material/user:test","specular_roughness"),conversion:None}]};
  let graph:UnifiedGraph=serde_json::from_str(&serde_json::to_string(&graph).unwrap()).unwrap();graph.validate(&BTreeSet::from(["user:test"]),&BTreeSet::new(),&BTreeSet::new()).unwrap();
  let doc=Document{schema:SCHEMA.into(),definitions:vec![Definition{id:"d".into(),nodes:vec![Node{id:"attr".into(),operation:op},Node{id:"half".into(),operation:Operator::Float{value:0.5}},Node{id:"mul".into(),operation:Operator::ScalarMultiply}],edges:vec![Edge{from:Endpoint::new("attr","value"),to:Endpoint::new("mul","a")},Edge{from:Endpoint::new("half","value"),to:Endpoint::new("mul","b")}]}],instances:vec![Instance{material_id:"user:test".into(),definition_id:"d".into(),overrides:vec![]}]};
  let plan=doc.plan_roots("user:test",&BTreeMap::from([("rough".into(),Endpoint::new("mul","value"))]),&BTreeMap::new(),||false).unwrap();
  assert_eq!(plan.geometry_demands("rough").unwrap()[0].uid,"paint");
  assert_eq!(ir::root_route(&plan,"rough").unwrap(),ir::RootRoute::Dynamic);
 }
}
