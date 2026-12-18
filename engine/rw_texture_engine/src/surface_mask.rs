//! Normalized mask point kernels. No allocation, image IO or implicit scalar conversion.
use crate::registry::Op;
pub(crate) fn invert(a:f32)->f32 {1.-a}

pub(crate) fn binary(op:Op,a:f32,b:f32)->f32 {
    match op {
        Op::MaskUnion=>a.max(b),
        Op::MaskIntersection=>a.min(b),
        Op::MaskDifference=>(a-b).max(0.),
        Op::MaskXor=>(a-b).abs(),
        Op::MaskMultiply=>a*b,
        Op::MaskAdd=>(a+b).min(1.),
        _=>unreachable!("typed binary mask operation"),
    }
}

pub(crate) fn range(v:f32,low:f32,high:f32)->f32 {if v>=low&&v<=high {1.}else{0.}}
pub(crate) fn blend(a:f32,b:f32,mask:f32,opacity:f32)->f32 {let t=mask*opacity;(a+(b-a)*t).clamp(0.,1.)}
#[cfg(test)]
mod tests {use super::*;#[test] fn semantic_range_and_blend(){assert_eq!(range(-1.,-1.,2.),1.);assert_eq!(range(2.,-1.,2.),1.);assert_eq!(range(2.1,-1.,2.),0.);assert_eq!(blend(0.2,0.8,0.5,0.),0.2);assert!((blend(0.2,0.8,0.5,0.5)-0.35).abs()<1e-6);}}

/// Bounded point-kernel subset of the existing executable Generator registry.
/// Returns arity, not a new operator definition or runtime capability.
pub fn mask_point_arity(id: &str) -> Option<usize> {
    match Op::from_id(id)? {
        Op::MaskInvert => Some(1),
        Op::MaskUnion | Op::MaskIntersection | Op::MaskDifference | Op::MaskXor |
        Op::MaskMultiply | Op::MaskAdd => Some(2),
        _ => None,
    }
}

/// Shared native kernel for material-planner constant folding.
/// The same point mathematics is used by Generator evaluation.
pub fn evaluate_mask_point(id: &str, values: &[f32]) -> crate::Result<f32> {
    let fail = || crate::contract::error("PT_TYPE", "/mask", "unsupported mask operator, arity or coverage");
    if mask_point_arity(id) != Some(values.len()) ||
        !values.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)) {
        return Err(fail());
    }
    match (Op::from_id(id), values) {
        (Some(Op::MaskInvert), [a]) => Ok(invert(*a)),
        (Some(op), [a, b]) => Ok(binary(op, *a, *b)),
        _ => Err(fail()),
    }
}
