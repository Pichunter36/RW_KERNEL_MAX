//! Native planning, point proof, fixed-lattice execution and private dynamic renderer candidate.
//! No serde reader, Host IO or dynamic production program. The existing
//! Generator evaluator and point kernels remain the computational authority.
mod planner;
mod composition;
pub mod renderer_poc;
pub use composition::{OverlayMode, PointValue};
pub use planner::{root_route, RootRoute, direct_normal_sample, plan, changed_nodes, ExecutionPlan, PlannedNode, PlanValue, Dependency, evaluate_lattice_point, evaluate_metric_preview, evaluate_metric_points, evaluate_context_points, prepare_fixed_slot, prepare_fixed_property_root, prepare_physical_range_root, FixedSlot, LatticeProgram};
use crate::{contracts::Diagnostic, generator_sources::GeneratorAddressMode, project_textures::TextureUvTransform};
use rw_texture_engine::{AdmittedFields, ResourceRef, PortType};
use std::collections::BTreeMap;

pub const MAX_NODES: usize = 256;
/// Each authored node expands to at most six slot records and one bundle.
pub const MAX_EXECUTION_RECORDS: usize = 7 * MAX_NODES;
/// Semantic roots are not restricted to the old six-slot carrier.
pub const MAX_ROOTS: usize = 256;
pub const MAX_PARAMETERS: usize = 128;
pub const MAX_SOURCES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExecutionClass { Uniform, Field, Dynamic }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Constant { Float(f32), Color([f32;3]), Mask(f32), Normal([f32;3]) }
impl Constant {
    pub fn ty(self)->PortType {match self {Self::Float(_)=>PortType::Float,Self::Color(_)=>PortType::Color3,Self::Mask(_)=>PortType::FieldMask,Self::Normal(_)=>PortType::FieldNormalTS}}
    fn valid(self)->bool {let v=match self {Self::Float(v)|Self::Mask(v)=>[v;3],Self::Color(v)=>v,Self::Normal(v)=>return composition::valid_normal(v)};v.iter().all(|x|x.is_finite()&&(0.0..=1.0).contains(x))}
    fn key(self)->serde_json::Value {use serde_json::json;let bits=|v:f32|v.to_bits();match self {Self::Float(v)|Self::Mask(v)=>json!([self.ty().as_str(),bits(v)]),Self::Color(v)|Self::Normal(v)=>json!([self.ty().as_str(),v.map(bits)])}}
}
/// Shared material admission for a proven constant Generator output. This is
/// a value classification, not a render mode. Physical height is deliberately
/// excluded: its encoded field is not a dimensionless material property.
/// Unknown producers retain their existing field representation. The caller
/// still owns exact resource authorization, mapping and target admission.
pub fn generator_material_constant(plan:&rw_texture_engine::Plan,id:&str)->Option<Constant>{
    use rw_texture_engine::ConstantOutput;
    let (semantic,_,ty)=plan.selected_output(id)?;
    if semantic=="height" {return None;}
    let value=match (ty,plan.constant_output(id)?){
        ("F.float",ConstantOutput::Float(v))=>Constant::Float(v),
        ("F.color3",ConstantOutput::Color3(v))=>Constant::Color(v),
        ("F.mask",ConstantOutput::Mask(v))=>Constant::Mask(v),
        ("F.normalTS",ConstantOutput::FlatNormal)=>Constant::Normal([0.,0.,1.]),
        _=>return None,
    };
    value.valid().then_some(value)
}
/// Existing direct binding projection, not a new conversion policy. Only exact
/// source/target/channel pairs already admitted by USS can yield a constant.
/// Range-check all original lanes, including unused alpha/packed components,
/// just as sealed field admission would. Normal still needs its frame carrier.
pub fn generator_material_binding_constant(plan:&rw_texture_engine::Plan,id:&str,input:&str,channels:&str)->Option<Constant>{
    let (semantic,encoding,ty)=plan.selected_output(id)?;
    if !crate::source_system::supports_material_input_for_field(semantic,encoding,input,channels)||rw_texture_engine::output_field_type(semantic,encoding)!=Some(ty){return None;}
    let color_target=matches!(input,"base_color"|"emission_color");
    let scalar_target=matches!(input,"base_metalness"|"specular_roughness"|"coat_weight");
    let value=match (color_target,scalar_target,channels,generator_material_constant(plan,id)){
        (true,false,"rgb",Some(v@Constant::Color(_)))=>Some(v),
        (false,true,"r",Some(v@Constant::Float(_)))=>Some(v),
        _ if color_target||scalar_target=>FieldProjection::from_binding(semantic,encoding,input,channels).and_then(|projection|projection.constant(plan,id)).filter(|value|matches!((color_target,scalar_target,value),(true,false,Constant::Color(_))|(false,true,Constant::Float(_)))),
        _=>None,
    }?;
    value.valid().then_some(value)
}
/// Explicit, already-admitted Generator lane projection. This is a private
/// compiler descriptor. Explicit authoring endpoint names resolve to this
/// descriptor; it is not a resource or an implicit material assignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all="lowercase")]
pub enum FieldProjection { Rgb, Red, Green, Blue, Alpha }
impl FieldProjection {
    pub const ALL:[Self;5]=[Self::Rgb,Self::Alpha,Self::Red,Self::Green,Self::Blue];
    pub fn from_binding(semantic:&str,encoding:&str,input:&str,channels:&str)->Option<Self>{
        if !crate::source_system::supports_material_input_for_field(semantic,encoding,input,channels){return None;}
        match (rw_texture_engine::output_field_type(semantic,encoding)?,channels){
            ("F.color4","rgb")=>Some(Self::Rgb), ("F.vec3","r")=>Some(Self::Red),
            ("F.vec3","g")=>Some(Self::Green), ("F.vec3","b")=>Some(Self::Blue), _=>None,
        }
    }
    pub fn source_type(self)->&'static str{match self{Self::Rgb|Self::Alpha=>"F.color4",_=>"F.vec3"}}
    pub fn from_port_name(name:&str)->Option<Self>{match name{"rgb"=>Some(Self::Rgb),"r"=>Some(Self::Red),"g"=>Some(Self::Green),"b"=>Some(Self::Blue),"a"=>Some(Self::Alpha),_=>None}}
    pub fn port_name(self)->&'static str{match self{Self::Rgb=>"rgb",Self::Red=>"r",Self::Green=>"g",Self::Blue=>"b",Self::Alpha=>"a"}}
    /// A proved constant uses the very same projection as an admitted lattice.
    /// Do not skip range checks on the unused original lanes.
    pub fn constant(self,plan:&rw_texture_engine::Plan,id:&str)->Option<Constant>{
        use rw_texture_engine::ConstantOutput;
        let (semantic,encoding,ty)=plan.selected_output(id)?;
        if !self.admits(semantic,encoding,ty){return None;}
        let q=match plan.constant_output(id)?{
            ConstantOutput::Color4(v) if self.source_type()=="F.color4"&&v.iter().all(|v|(0.0..=1.0).contains(v))=>v,
            ConstantOutput::Vec3(v) if self.source_type()=="F.vec3"&&v.iter().all(|v|(0.0..=1.0).contains(v))=>[v[0],v[1],v[2],1.],
            _=>return None,
        };let value=self.point(q);value.valid().then_some(value)
    }
    pub fn result_type(self)->PortType{match self{Self::Rgb=>PortType::FieldColor3,_=>PortType::FieldFloat}}
    /// A canonical carrier role, not the destination material property. The
    /// existing lane compiler uses identical linear RGB/scalar mip semantics.
    pub fn carrier(self)->(&'static str,&'static str,usize){match self{
        Self::Rgb=>("base_color","rgb",0),Self::Red=>("base_metalness","r",1),
        Self::Green=>("base_metalness","g",1),Self::Blue=>("base_metalness","b",1),
        Self::Alpha=>("rw.generator.alpha/1","a",1),
    }}
    pub fn admits(self,semantic:&str,encoding:&str,ty:&str)->bool{
        ty==self.source_type()&&rw_texture_engine::output_field_type(semantic,encoding)==Some(ty)&&match self{
            Self::Rgb|Self::Alpha=>semantic=="colorAlpha"&&encoding=="srgb8.rgba",
            _=>semantic=="packedData"&&encoding=="data8.rgb",
        }
    }
    fn point(self,q:[f32;4])->Constant{match self{Self::Rgb=>Constant::Color([q[0],q[1],q[2]]),Self::Red=>Constant::Float(q[0]),Self::Green=>Constant::Float(q[1]),Self::Blue=>Constant::Float(q[2]),Self::Alpha=>Constant::Float(q[3])}}
}
/// Explicit sampled metric UV0, normalized post-rotation offset, inherited
/// existing mapping math. No implicit resampling or alternative coordinates.
/// Filter/LOD policy is reserved: this only classifies an unqualified D expression.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetricSampling {pub repeat_mm:[f64;2],pub transform:TextureUvTransform,pub address:GeneratorAddressMode}
impl MetricSampling {
    fn valid(self)->bool {self.transform.metric_offset_axes(self.repeat_mm.map(|v|v/1000.0)).is_ok()}
    fn key(self)->serde_json::Value {use serde_json::json;json!(["metric-uv0-m/post-rotation-cycles/unqualified-lod/1", self.repeat_mm.map(f64::to_bits),self.transform.rotation_deg.to_bits(),self.transform.offset_u.to_bits(),self.transform.offset_v.to_bits(),match self.address {GeneratorAddressMode::Wrap=>"wrap",GeneratorAddressMode::Clamp=>"clamp",GeneratorAddressMode::Mirror=>"mirror"}])}
}
/// Binding-local post-filter transform. Exact source field identity is independent.
/// Endpoints follow the existing MaterialMap normalized affine contract.
pub fn valid_binding_affine(factor:f32,bias:f32)->bool {
    factor.is_finite()&&(0.0..=1.0).contains(&bias)&&(-1e-7..=1.0000001).contains(&(factor+bias))
}
/// Componentwise normalized endpoints, only used by the private CPU RGB rebase.
pub fn valid_rgb_rebase(start:[f32;3],end:[f32;3])->bool {
    start.into_iter().chain(end).all(|v|(0.0..=1.0).contains(&v))
}
/// Caller must have resolved the exact immutable input and produced the sealed
/// admitted set. The planner checks consistency, not external authorization.
/// Keeping leases borrowed prevents an IR from becoming a pixel owner/cache.
pub struct Source<'a> {pub requested:ResourceRef,pub expected_generation:String,pub fields:&'a AdmittedFields}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot { BaseColor, Metalness, Roughness, CoatWeight, Normal, EmissionColor }
impl Slot {
    pub const ALL: [Self;6] = [Self::BaseColor,Self::Metalness,Self::Roughness,Self::CoatWeight,Self::Normal,Self::EmissionColor];
    pub fn id(self)->&'static str {match self {Self::BaseColor=>"base_color",Self::Metalness=>"base_metalness",Self::Roughness=>"specular_roughness",Self::CoatWeight=>"coat_weight",Self::Normal=>"geometry_normal",Self::EmissionColor=>"emission_color"}}
    fn accepts(self,ty:PortType)->bool {match self {Self::BaseColor|Self::EmissionColor=>matches!(ty,PortType::Color3|PortType::FieldColor3),Self::Normal=>ty==PortType::FieldNormalTS,_=>matches!(ty,PortType::Float|PortType::FieldFloat)}}
}
/// Candidate nodes, not a second authoring document. Mask operations explicitly
/// name the existing registry ID. Class determines lattice vs sample ordering;
/// mixed lattice/sample operands are rejected until explicitly sampled.
/// Native, typed surface demand shared with source.geometryAttribute@1.
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,serde::Serialize,serde::Deserialize)]
pub enum GeometryDomain { Point, Corner }
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,serde::Serialize,serde::Deserialize)]
pub enum GeometryProjection { Rgb, Red, Green, Blue, Alpha, Mask }
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeometrySelector { pub uid:String, pub domain:GeometryDomain, pub projection:GeometryProjection }
impl GeometrySelector {
    pub fn valid(&self)->bool{!self.uid.is_empty()&&self.uid.len()<=256&&!self.uid.chars().any(char::is_control)}
    pub fn result_type(&self)->PortType{match self.projection{GeometryProjection::Rgb=>PortType::FieldColor3,GeometryProjection::Mask=>PortType::FieldMask,_=>PortType::FieldFloat}}
    pub fn project(&self,q:[f32;4])->Result<Constant,Diagnostic>{
        use GeometryProjection::*;
        let c=match self.projection{Rgb=>Constant::Color([q[0],q[1],q[2]]),Red=>Constant::Float(q[0]),Green=>Constant::Float(q[1]),Blue=>Constant::Float(q[2]),Alpha=>Constant::Float(q[3]),Mask=>Constant::Mask(q[0])};
        if !self.valid()||!c.valid(){return Err(diagnostic("MAT_IR_GEOMETRY_RANGE",&self.uid,"Invalid normalized geometry projection"));}Ok(c)
    }
}
#[derive(Clone, Debug)]
pub enum Expr {
    GeometryAttribute(GeometrySelector),
    Literal(Constant), Parameter(String),
    Field {source:String,output:String},
    ProjectedField {source:String,output:String,projection:FieldProjection},
    Sample {field:String,mapping:MetricSampling},
    BindingSample {field:String,mapping:MetricSampling,factor:f32,bias:f32},
    Mask {operator:String, inputs:Vec<String>},
    ConvertUniform {source:String,conversion:rw_texture_engine::Conversion},
    // Reuse existing normalized slot point kernels, without constructing a Bundle.
    ValueMultiply {color:bool,a:String,b:String},
    ValueMix {color:bool,a:String,b:String,mask:String},
    // Selected compatibility lane: same slot identity and point semantics as
    // Bundle Blend / Overlay Multiply, without transient bundle records.
    SlotBlend {slot:Slot,base:String,top:String,mask:String},
    SlotMultiply {slot:Slot,base:String,detail:String},
    /// Private normalized affine on an admitted value; shares the binding kernel.
    SlotAffine {slot:Slot,source:String,factor:f32,bias:f32},
    /// Private normalized RGB rebase; no renderer opcode.
    RgbRebase {source:String,start:[f32;3],end:[f32;3]},
    Bundle(BTreeMap<Slot,String>),
    Slot {bundle:String,slot:Slot},
    /// Both bundles must explicitly contain all six POC slots. No implicit defaults.
    Blend {base:String,top:String,mask:String},
    /// Partial detail bundle: exact explicit operations for each affected slot.
    Overlay {base:String,detail:String,modes:BTreeMap<Slot,OverlayMode>},
    /// Canonical abstract common-frame unit normals only, pending renderer proof.
    NormalCombine {base:String,detail:String},
    NormalBlend {base:String,top:String,mask:String},
    /// Explicit common tangent-plane lattice, before any Metric Sample.
    NormalFieldCombine {base:String,detail:String},
    NormalFieldBlend {base:String,top:String,mask:String},
}
impl Expr {
    fn parents(&self)->Vec<&str>{match self {Self::GeometryAttribute(_)|Self::Literal(_)|Self::Parameter(_)|Self::Field{..}|Self::ProjectedField{..}=>vec![],Self::Sample{field,..}|Self::BindingSample{field,..}=>vec![field],Self::ConvertUniform{source,..}|Self::SlotAffine{source,..}|Self::RgbRebase{source,..}=>vec![source],Self::Mask{inputs,..}=>inputs.iter().map(String::as_str).collect(),Self::ValueMultiply{a,b,..}=>vec![a,b],Self::ValueMix{a,b,mask,..}=>vec![a,b,mask],Self::Bundle(slots)=>slots.values().map(String::as_str).collect(),Self::Slot{bundle,..}=>vec![bundle],Self::Blend{base,top,mask}|Self::SlotBlend{base,top,mask,..}|Self::NormalBlend{base,top,mask}|Self::NormalFieldBlend{base,top,mask}=>vec![base,top,mask],Self::Overlay{base,detail,..}|Self::SlotMultiply{base,detail,..}|Self::NormalCombine{base,detail}|Self::NormalFieldCombine{base,detail}=>vec![base,detail]}}
}
#[derive(Clone, Debug, Default)]
pub struct Definition {pub nodes:BTreeMap<String,Expr>,pub parameters:BTreeMap<String,Constant>,pub roots:BTreeMap<String,String>}
/// Effective typed overrides are resolved here. Instance identity and persistence
/// remain Host concerns; no format migration or synthetic legacy material.
fn diagnostic(code:&str,path:&str,msg:&str)->Diagnostic {Diagnostic{code:code.into(),path:path.into(),message:msg.into()}}
fn valid_id(id:&str)->bool {!id.is_empty()&&id.len()<=128&&id.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b':'|b'.'))}
