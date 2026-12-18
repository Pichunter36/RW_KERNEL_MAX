//! Pure inverse-coordinate and implicit contour operations for the shared analytic DAG.
#[derive(Debug,Clone,Copy)]
pub(crate) enum ShapeOperation {
    Translate([f32;2]), Rotate{pivot:[f32;2],sin:f32,cos:f32},
    Scale{pivot:[f32;2],factor:f32}, Mirror{pivot:[f32;2],sin:f32,cos:f32},
    Offset(f32), Outline(f32), Invert,
}
impl ShapeOperation {
    pub(crate) fn evaluate(&self,p:[f32;2],distance:impl FnOnce([f32;2])->f32)->f32 {
        match *self {
            Self::Translate(t)=>distance([p[0]-t[0],p[1]-t[1]]),
            Self::Rotate{pivot,sin,cos}=>{let x=p[0]-pivot[0];let y=p[1]-pivot[1];distance([pivot[0]+cos*x+sin*y,pivot[1]-sin*x+cos*y])},
            Self::Scale{pivot,factor}=>distance([pivot[0]+(p[0]-pivot[0])/factor,pivot[1]+(p[1]-pivot[1])/factor])*factor,
            Self::Mirror{pivot,sin,cos}=>{let x=p[0]-pivot[0];let y=p[1]-pivot[1];let normal=-sin*x+cos*y;distance([p[0]+2.*sin*normal,p[1]-2.*cos*normal])},
            Self::Invert=>-distance(p),
            Self::Offset(offset)=>distance(p)-offset,
            Self::Outline(width)=>distance(p).abs()-width*0.5,
        }
    }
}
pub(crate) fn smooth_min(a:f32,b:f32,k:f32)->f32 {
    if k==0. {return a.min(b);}
    let h=(1.-(a-b).abs()/k).max(0.);a.min(b)-k*0.25*h*h
}
pub(crate) fn smooth_max(a:f32,b:f32,k:f32)->f32 {-smooth_min(-a,-b,k)}
/// Level-set chamfer: width is a blend distance, not a guaranteed CAD radius.
pub(crate) fn chamfer_min(a:f32,b:f32,k:f32)->f32 {
    if k==0. {return a.min(b);}
    a.min(b).min((a+b-k)*std::f32::consts::FRAC_1_SQRT_2)
}
pub(crate) fn chamfer_max(a:f32,b:f32,k:f32)->f32 {-chamfer_min(-a,-b,k)}
#[cfg(test)]
mod tests {
 use super::*;
 fn circle(p:[f32;2])->f32 {p[0].hypot(p[1])-10.}
 #[test] fn metric_inverse_queries(){
  assert_eq!(ShapeOperation::Translate([20.,0.]).evaluate([20.,0.],circle),-10.);
  assert_eq!(ShapeOperation::Scale{pivot:[0.,0.],factor:2.}.evaluate([20.,0.],circle),0.);
  assert_eq!(ShapeOperation::Scale{pivot:[0.,0.],factor:2.}.evaluate([0.,0.],circle),-20.);
  let asymmetric=|p:[f32;2]|p[0]+2.*p[1];
  assert_eq!(ShapeOperation::Rotate{pivot:[1.,1.],sin:1.,cos:0.}.evaluate([1.,2.],asymmetric),4.);
  assert_eq!(ShapeOperation::Mirror{pivot:[0.,2.],sin:0.,cos:1.}.evaluate([3.,5.],asymmetric),1.);
 }
 #[test] fn chamfer_duality_and_invert(){
  assert_eq!(chamfer_min(2.,3.,0.),2.);assert_eq!(chamfer_max(2.,3.,0.),3.);
  assert!((chamfer_min(0.,0.,4.)+4.*std::f32::consts::FRAC_1_SQRT_2).abs()<1e-6);
  assert_eq!(chamfer_max(-1.,3.,4.),-chamfer_min(1.,-3.,4.));
  assert_eq!(ShapeOperation::Invert.evaluate([0.,0.],circle),10.);
 }
 #[test] fn level_shifts_and_smooth_limits(){
  assert_eq!(ShapeOperation::Offset(3.).evaluate([13.,0.],circle),0.);
  assert_eq!(ShapeOperation::Outline(4.).evaluate([10.,0.],circle),-2.);
  assert_eq!(ShapeOperation::Outline(4.).evaluate([8.,0.],circle),0.);
  assert_eq!(smooth_min(1.,2.,0.),1.);assert_eq!(smooth_max(1.,2.,0.),2.);
  assert_eq!(smooth_min(0.,0.,4.),-1.);assert_eq!(smooth_max(0.,0.,4.),1.);
  assert_eq!(smooth_min(-3.,8.,4.),-3.);
 }
}
