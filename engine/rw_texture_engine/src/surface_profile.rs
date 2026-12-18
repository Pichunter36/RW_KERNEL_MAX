//! Signed physical height (mm). Shared one-dimensional cross-sections over sampled distance.
fn mask(b:bool)->f32{if b{1.}else{0.}}
fn curve(t:f32,mode:&str)->f32{
    let t=t.clamp(0.,1.);
    match mode {"linear"=>t,"smooth"=>t*t*(3.-2.*t),"round"=>(t*(2.-t)).sqrt(),_=>unreachable!("validated profile mode")}
}
/// Interior ramp: round is an elliptical quarter arc (circular only if width equals height magnitude).
pub(crate) fn profile(d:f32,width:f32,height:f32,mode:&str)->(f32,f32,f32){
    let t=(-d/width).clamp(0.,1.);
    (height*curve(t,mode),mask(d<=0.),mask(t>0.&&t<1.))
}
/// Contour-centered band, width is total width. Flat core fraction in [0,1).
/// V groove has zero core and linear slopes; U groove/rim use smooth shoulders.
pub(crate) fn band(d:f32,width:f32,core:f32,height:f32,smooth:bool)->(f32,f32,f32){
    let q=d.abs()/width*2.;
    let t=((1.-q)/(1.-core)).clamp(0.,1.);
    (height*curve(t,if smooth{"smooth"}else{"linear"}),mask(q<1.),mask(t>0.&&t<1.))
}
/// Two interior ramps separated by a shelf. Height sign determines raised or recessed.
/// Both slopes have finite width, so no discontinuous depth step is introduced.
pub(crate) fn tiered(d:f32,first_width:f32,shelf:f32,second_width:f32,first:f32,total:f32)->(f32,f32,f32){
    let q=-d;
    let a=(q/first_width).clamp(0.,1.);
    let b=((q-first_width-shelf)/second_width).clamp(0.,1.);
    (first*a+(total-first)*b,mask(q>=0.),mask((a>0.&&a<1.)||(b>0.&&b<1.)))
}
/// Five knots in signed distance (mm), height (mm). Hold the interior endpoint;
/// exterior endpoint is zero. Feature means nonzero relief; edge means active non-flat ramp.
pub(crate) fn valid_custom(points:&[[f32;2];5])->bool{
    points.iter().flatten().all(|v|v.is_finite()&&(-100000.0..=100000.0).contains(v))&&points.windows(2).all(|p|p[1][0]-p[0][0]>=0.001)&&points[4][1]==0.
}
pub(crate) fn custom(d:f32,points:&[[f32;2];5],smooth:bool)->(f32,f32,f32){
    if d<=points[0][0]{let h=points[0][1];return (h,mask(h!=0.),0.);}
    if d>=points[4][0]{return (0.,0.,0.);}
    let pair=points.windows(2).find(|p|d<p[1][0]).expect("validated sorted knots");
    let t=(d-pair[0][0])/(pair[1][0]-pair[0][0]);
    let h=pair[0][1]+(pair[1][1]-pair[0][1])*curve(t,if smooth{"smooth"}else{"linear"});
    (h,mask(h!=0.),mask(t>0.&&t<1.&&pair[0][1]!=pair[1][1]))
}
/// Normalize without silently clipping; existing encoder policy handles out-of-range values.
pub(crate) fn encode(h:f32,min:f32,max:f32)->f32{(h-min)/(max-min)}
#[cfg(test)]
mod tests{use super::*;
 #[test]fn custom_knots(){let points=[[-8.,2.],[-5.,2.],[-3.,1.],[-1.,0.5],[0.,0.]];assert!(valid_custom(&points));assert_eq!(custom(-10.,&points,false),(2.,1.,0.));assert_eq!(custom(-4.,&points,false),(1.5,1.,1.));assert_eq!(custom(1.,&points,true),(0.,0.,0.));let mut bad=points;bad[1][0]=bad[0][0];assert!(!valid_custom(&bad));}
 #[test]fn cross_section(){assert_eq!(profile(1.,4.,2.,"linear"),(0.,0.,0.));assert_eq!(profile(-2.,4.,2.,"linear"),(1.,1.,1.));assert_eq!(profile(-5.,4.,-2.,"linear"),(-2.,1.,0.));assert_eq!(profile(-1.,4.,2.,"smooth").0,0.3125);assert_eq!(encode(-2.,-2.,0.),0.);assert_eq!(encode(0.,-2.,0.),1.);assert!(encode(1.,-2.,0.)>1.);}
 #[test]fn bands_and_round(){assert_eq!(band(0.,8.,0.,-2.,false),(-2.,1.,0.));assert_eq!(band(-2.,8.,0.,-2.,false),(-1.,1.,1.));assert_eq!(band(2.,8.,0.,-2.,false),(-1.,1.,1.));assert_eq!(band(4.,8.,0.5,-2.,true),(0.,0.,0.));assert_eq!(band(1.,8.,0.5,2.,true),(2.,1.,0.));assert_eq!(band(3.,8.,0.5,2.,true),(1.,1.,1.));assert!((profile(-1.,2.,2.,"round").0-3.0f32.sqrt()).abs()<1e-6);}
 #[test]fn tiers(){assert_eq!(tiered(1.,2.,3.,1.,1.,3.),(0.,0.,0.));assert_eq!(tiered(-1.,2.,3.,1.,1.,3.),(0.5,1.,1.));assert_eq!(tiered(-4.,2.,3.,1.,1.,3.),(1.,1.,0.));assert_eq!(tiered(-5.5,2.,3.,1.,-1.,-3.),(-2.,1.,1.));assert_eq!(tiered(-8.,2.,3.,1.,-1.,-3.),(-3.,1.,0.));}
}
