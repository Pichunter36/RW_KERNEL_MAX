//! A1.4 point semantics. All values are normalized authored properties except
//! signed unit normals in an abstract common frame. No BSDF or sampling kernel.
use super::{Constant, Slot, diagnostic};
use crate::contracts::Diagnostic;
use rw_texture_engine::PortType;
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, Diagnostic>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayMode { Replace, Multiply }
#[derive(Clone, Debug, PartialEq)]
pub enum PointValue { Value(Constant), Bundle(BTreeMap<Slot, Constant>) }

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PointOp { Mask(String), Blend(Slot), Multiply(Slot), Affine(Slot,u32,u32), RgbRebase([u32;3],[u32;3]), NormalCombine }
impl PointOp {
    pub(super) fn id(&self) -> &'static str { match self {
        Self::Mask(_) => "mask/1", Self::Blend(_) => "material-blend-slot/1",
        Self::Multiply(_) => "detail-multiply-slot/1", Self::Affine(..) => "binding-affine/1", Self::RgbRebase(..)=>"physical-rgb-rebase/1", Self::NormalCombine => "normal-combine/1",
    }}
    pub(super) fn key(&self) -> &str { match self {
        Self::Mask(id) => id, Self::Blend(slot)|Self::Multiply(slot)|Self::Affine(slot,..) => slot.id(),
        Self::RgbRebase(..)=>"base_color", Self::NormalCombine => "rnm-common-unit-frame/1",
    }}
    pub(super) fn affine(&self)->Option<(u32,u32)> {match self {Self::Affine(_,f,b)=>Some((*f,*b)),_=>None}}
    pub(super) fn result_type(&self, class: super::ExecutionClass) -> PortType {
        let uniform = class == super::ExecutionClass::Uniform;
        match self {
            Self::Mask(_) => PortType::FieldMask,
            Self::NormalCombine|Self::Blend(Slot::Normal) => PortType::FieldNormalTS,
            Self::Blend(Slot::BaseColor|Slot::EmissionColor)|Self::Multiply(Slot::BaseColor|Slot::EmissionColor)|Self::Affine(Slot::BaseColor|Slot::EmissionColor,..)|Self::RgbRebase(..) =>
                if uniform {PortType::Color3} else {PortType::FieldColor3},
            _ => if uniform {PortType::Float} else {PortType::FieldFloat},
        }
    }
}

pub(super) fn valid_normal(v: [f32;3]) -> bool {
    v.iter().all(|x|x.is_finite()) && (v[0].hypot(v[1]).hypot(v[2])-1.0).abs() <= 1e-5
}
fn fail(id:&str, msg:&str)->Diagnostic { diagnostic("MAT_IR_COMPOSITION",id,msg) }
/// Canonical +Y tangent-space field pixels are signed, not UNORM. The
/// composed route deliberately restricts both inputs and output to +Z so
/// HIGH XYZ and BALANCED BC5 describe the same hemisphere.
pub(super) fn field_normal(p:[f32;4],id:&str)->Result<Constant>{
    let v=[f64::from(p[0]),f64::from(p[1]),f64::from(p[2])];
    let len=v[0].hypot(v[1]).hypot(v[2]);
    if !len.is_finite()||len<=1e-12||v[2]<0.0{return Err(fail(id,"normal field requires finite upper-hemisphere tangent vector"));}
    Ok(Constant::Normal(v.map(|n|(n/len) as f32)))
}
pub(super) fn check_field_result(v:Constant,id:&str)->Result<Constant>{
    if matches!(v,Constant::Normal(n) if n[2]<0.){return Err(fail(id,"composed normal crosses the supported upper hemisphere"));}Ok(v)
}
fn lerp(a:f32,b:f32,m:f32)->f32 { ((1.0-f64::from(m))*f64::from(a)+f64::from(m)*f64::from(b)) as f32 }
fn normal_blend(a:[f32;3],b:[f32;3],m:f32,id:&str)->Result<Constant> {
    let v: [f64;3] = std::array::from_fn(|i|(1.0-f64::from(m))*f64::from(a[i])+f64::from(m)*f64::from(b[i]));
    let length=v[0].hypot(v[1]).hypot(v[2]);
    if !length.is_finite()||length<=1e-6 {return Err(fail(id,"degenerate normal interpolation"));}
    Ok(Constant::Normal(v.map(|x|(x/length) as f32)))
}
fn accepts_point(slot:Slot,c:Constant)->bool { slot.accepts(c.ty()) }

/// The same checked point operation is used by constant folding and the
/// lattice proof. Endpoint identity is preserved after *both* operands validate.
pub(super) fn evaluate(op:&PointOp,args:&[Constant],id:&str)->Result<Constant> {
    if args.iter().any(|c|!c.valid()) {return Err(fail(id,"nonfinite, out-of-range or nonunit operand"));}
    let value=match (op,args) {
        (PointOp::Mask(operator),args)=> {
            let mut values=[0.0;3];if args.len()>values.len(){return Err(fail(id,"mask operand count"));}
            for (dst,c) in values.iter_mut().zip(args){*dst=match c{Constant::Mask(v)=>*v,_=>return Err(fail(id,"mask operand required"))};}
            Constant::Mask(rw_texture_engine::evaluate_mask_point(operator,&values[..args.len()]).map_err(|e|fail(id,&format!("{e:?}")))?)
        },
        (PointOp::Blend(slot),[a,b,Constant::Mask(m)]) if accepts_point(*slot,*a)&&accepts_point(*slot,*b)=> {
            if *m==0.0 {*a} else if *m==1.0 {*b} else {match (*a,*b) {
                (Constant::Float(a),Constant::Float(b))=>Constant::Float(lerp(a,b,*m)),
                (Constant::Color(a),Constant::Color(b))=>Constant::Color(std::array::from_fn(|i|lerp(a[i],b[i],*m))),
                (Constant::Normal(a),Constant::Normal(b))=>if a.map(f32::to_bits)==b.map(f32::to_bits) {Constant::Normal(a)} else {normal_blend(a,b,*m,id)?},
                _=>return Err(fail(id,"incompatible blend values")),
            }}
        },
        (PointOp::Multiply(slot),[a,b]) if accepts_point(*slot,*a)&&accepts_point(*slot,*b)=>match (*a,*b) {
            (Constant::Float(a),Constant::Float(b))=>Constant::Float(a*b),
            (Constant::Color(a),Constant::Color(b))=>Constant::Color(std::array::from_fn(|i|a[i]*b[i])),
            _=>return Err(fail(id,"multiply supports scalar/color only")),
        },
        (PointOp::Affine(slot,f,b),[a]) if accepts_point(*slot,*a)=> {
            let (f,b)=(f32::from_bits(*f),f32::from_bits(*b));
            if !super::valid_binding_affine(f,b){return Err(fail(id,"invalid affine coefficients"));}
            // Clamp only endpoint roundoff; admission rejects out-of-range transforms.
            let apply=|x:f32|(x*f+b).clamp(0.,1.);
            match *a {Constant::Float(v)=>Constant::Float(apply(v)),Constant::Color(v)=>Constant::Color(v.map(apply)),_=>return Err(fail(id,"affine requires scalar or RGB"))}
        },
        (PointOp::RgbRebase(start,end),[Constant::Color(v)])=>{
            let start=start.map(f32::from_bits);let end=end.map(f32::from_bits);
            if !super::valid_rgb_rebase(start,end){return Err(fail(id,"invalid RGB rebase endpoints"));}
            Constant::Color(std::array::from_fn(|i|lerp(start[i],end[i],v[i])))
        },
        (PointOp::NormalCombine,[Constant::Normal(a),Constant::Normal(b)])=> {
            Constant::Normal(rw_texture_engine::evaluate_normal_combine_point(*a,*b).map_err(|e|fail(id,&format!("{e:?}")))?)
        },
        _=>return Err(fail(id,"unsupported composition signature")),
    };
    if !value.valid(){return Err(fail(id,"invalid composition result"));}
    Ok(value)
}
