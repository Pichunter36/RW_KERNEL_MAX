//! PSL-2: bounded metric lattice sampling, independent of total repeat count.
//! No geometry or opacity is inferred from a negative height or Opening Mask.
use super::microstructure::cell_counts;
const MIN:f32=0.001;
pub(super) const SHAPES:&[&str]=&["circle","rectangle","diamond","hexagon","capsule","circleStaggered","capsuleStaggered","treadSingle","treadTwo","treadFive"];
pub(super) const RELIEFS:&[&str]=&["sinusoidal","trapezoidal","rib","bead","straightKnurl","diamondKnurl","expandedMesh","wovenMesh","weldedGrid"];
fn bounded(p:[f32;2],s:[f32;2])->bool{p.into_iter().chain(s).all(|v|v.is_finite()&&(MIN..=100000.).contains(&v))}
fn bars(mode:&str)->usize{match mode{"treadSingle"=>1,"treadTwo"=>2,"treadFive"=>5,_=>0}}
pub(super) fn valid_shape(mode:&str,p:[f32;2],s:[f32;2])->bool{
 if !SHAPES.contains(&mode)||!bounded(p,s){return false;}
 let n=bars(mode);
 if n>0 {let group=(p[0].min(p[1]))*0.5;return p[0]==p[1]&&s[0]>=s[1]&&s[0]<group&&(s[1]*(1.+(n-1) as f32*1.6))<group;}
 let dy=if mode.ends_with("Staggered"){p[1]*0.5}else{p[1]};
 s[0]<p[0]&&s[1]<dy&&(!mode.starts_with("circle")||s[0]==s[1])&&(!mode.starts_with("capsule")||s[0]>=s[1])
}
pub(super) fn valid_relief(mode:&str,p:[f32;2],s:[f32;2],h:f32)->bool{
 if !RELIEFS.contains(&mode)||!bounded(p,s)||!(0.0..=20.).contains(&h){return false;}
 if mode=="wovenMesh" {return s[0]<p[0]*0.5&&s[1]<p[1]*0.5;}
 if matches!(mode,"expandedMesh"|"diamondKnurl") {let span=1./(1./f64::from(p[0]).powi(2)+1./f64::from(p[1]).powi(2)).sqrt();return s.iter().all(|v|f64::from(*v)<span);}
 s[0]<p[0]&&s[1]<p[1]
}
fn centered(q:f64)->f64{q-(q+0.5).floor()}
fn smooth(t:f64)->f64{let t=t.clamp(0.,1.);t*t*(3.-2.*t)}
fn capsule(x:f64,y:f64,l:f64,w:f64)->f64{(x.abs()-(l-w)*0.5).max(0.).hypot(y)-w*0.5}
fn rect(x:f64,y:f64,w:f64,h:f64)->f64{let a=x.abs()-w*0.5;let b=y.abs()-h*0.5;a.max(0.).hypot(b.max(0.))+a.max(b).min(0.)}
// Convex counterclockwise polygon; Euclidean distance to segments with sign from half planes.
fn polygon(x:f64,y:f64,vs:&[[f64;2]])->f64{
 let mut inside=true;let mut best=f64::INFINITY;
 for i in 0..vs.len(){let a=vs[i];let b=vs[(i+1)%vs.len()];let u=[b[0]-a[0],b[1]-a[1]];let v=[x-a[0],y-a[1]];inside&=u[0]*v[1]-u[1]*v[0]>=0.;let t=((u[0]*v[0]+u[1]*v[1])/(u[0]*u[0]+u[1]*u[1])).clamp(0.,1.);best=best.min((v[0]-t*u[0]).powi(2)+(v[1]-t*u[1]).powi(2));}
 best.sqrt()*if inside{-1.}else{1.}
}
fn primitive(mode:&str,x:f64,y:f64,w:f64,h:f64)->f64{let a=w*0.5;let b=h*0.5;match mode{
 "circle"|"circleStaggered"=>x.hypot(y)-a,
 "rectangle"=>rect(x,y,w,h),
 "diamond"=>polygon(x,y,&[[a,0.],[0.,b],[-a,0.],[0.,-b]]),
 "hexagon"=>polygon(x,y,&[[a,0.],[a*0.5,b],[-a*0.5,b],[-a,0.],[-a*0.5,-b],[a*0.5,-b]]),
 "capsule"|"capsuleStaggered"=>capsule(x,y,w,h),_=>unreachable!("validated periodic shape")}}
/// Complete repeat cells. Mirror-symmetric convex primitives: closest lattice
/// center per parity sublattice minimizes signed distance. Tread uses 3x3 groups,
/// choosing the nearest parallel capsule analytically (no per-bar loop).
/// Quality is conservatively SampledImplicit for the entire operator.
fn distance(mode:&str,q:[f64;2],p:[f64;2],s:[f64;2])->f64{
 let n=bars(mode);
 if n==0 {
  let nearest=|ox:f64,oy:f64|primitive(mode,centered(q[0]-ox)*p[0],centered(q[1]-oy)*p[1],s[0],s[1]);
  let d=nearest(0.,0.);return if mode.ends_with("Staggered"){d.min(nearest(0.5,0.5))}else{d};
 }
 let step=[p[0]*0.5,p[1]*0.5];let x=q[0]*p[0];let y=q[1]*p[1];
 let row=(y/step[1]+0.5).floor() as i64;let col=(x/step[0]+0.5).floor() as i64;let mut d=f64::INFINITY;
 for j in row-1..=row+1{for i in col-1..=col+1{
  let lx=x-i as f64*step[0];let ly=y-j as f64*step[1];let (u,v)=if (i+j).rem_euclid(2)==0{(lx,ly)}else{(ly,lx)};
  let spacing=s[1]*1.6;let center=(n-1) as f64*0.5;
  let k=(v/spacing+center).round().clamp(0.,(n-1) as f64);d=d.min(capsule(u,v-(k-center)*spacing,s[0],s[1]));
 }}d
}
fn coords(p:[f32;2],tile:[f32;2],res:[usize;2],at:[usize;2],wrap:bool)->[f64;2]{let c=cell_counts(tile,p,wrap).expect("validated period lattice");[0,1].map(|i|((at[i] as f64+0.5)/res[i] as f64-0.5)*c[i])}
pub(super) fn sample_distance(mode:&str,p:[f32;2],s:[f32;2],tile:[f32;2],res:[usize;2],at:[usize;2],wrap:bool)->f32{distance(mode,coords(p,tile,res,at,wrap),p.map(f64::from),s.map(f64::from)) as f32}
fn crown(d:f64,w:f64)->f64{(1.-(2.*d/w).powi(2)).max(0.).sqrt()}
fn relief(mode:&str,q:[f64;2],p:[f64;2],s:[f64;2])->(f64,bool,bool){
 let x=centered(q[0]).abs()*p[0];let y=centered(q[1]).abs()*p[1];
 let diagonal=||{let pitch=1./(1./p[0].powi(2)+1./p[1].powi(2)).sqrt();[centered(q[0]+q[1]).abs()*pitch,centered(q[0]-q[1]).abs()*pitch]};
 let h=match mode{
  "sinusoidal"=>0.5+0.5*(std::f64::consts::TAU*q[0]).cos(),
  "trapezoidal"=>{let shoulder=(p[0]-s[0])*0.25;(1.-(x-s[0]*0.5).max(0.)/shoulder).clamp(0.,1.)},
  "rib"=>{let t=(1.-2.*x/s[0]).clamp(0.,1.);smooth((t*3.).min(1.))},
  "bead"=>crown(x,s[0]),
  "straightKnurl"=>(1.-2.*x/s[0]).max(0.),
  "diamondKnurl"=>{let d=diagonal();(1.-2.*d[0]/s[0]).max(0.).min((1.-2.*d[1]/s[1]).max(0.))},
  "expandedMesh"=>{let d=diagonal();let a=crown(d[0],s[0]);let b=crown(d[1],s[1]);let solid=d[0]<=s[0]*0.5||d[1]<=s[1]*0.5;return (a.max(b),solid,!solid);},
  "weldedGrid"=>{let a=crown(x,s[0]);let b=crown(y,s[1]);let solid=x<=s[0]*0.5||y<=s[1]*0.5;return (a.max(b),solid,!solid);},
  "wovenMesh"=>{let a=q[0]*2.;let b=q[1]*2.;let dx=centered(a).abs()*p[0]*0.5;let dy=centered(b).abs()*p[1]*0.5;let vx=crown(dx,s[0]);let vy=crown(dy,s[1]);let parity=((a+0.5).floor() as i64+(b+0.5).floor() as i64).rem_euclid(2);let (top,bottom)=if parity==0{(vx,vy)}else{(vy,vx)};let solid=dx<=s[0]*0.5||dy<=s[1]*0.5;return (top.max(bottom*(1.-0.45*top)),solid,!solid);},
  _=>unreachable!("validated periodic relief")};(h,h>0.,false)
}
pub(super) fn sample_relief(mode:&str,p:[f32;2],s:[f32;2],h:f32,tile:[f32;2],res:[usize;2],at:[usize;2],wrap:bool)->(f32,f32,f32){let (v,f,o)=relief(mode,coords(p,tile,res,at,wrap),p.map(f64::from),s.map(f64::from));(v.clamp(0.,1.) as f32*h,if f{1.}else{0.},if o{1.}else{0.})}
#[cfg(test)]mod tests{use super::*;
 #[test]fn metric_distance_and_periodicity(){let p=[10.,12.];let s=[4.,4.];assert!((distance("circle",[0.,0.],p,s)+2.).abs()<1e-10);assert!((distance("circle",[0.2,0.],p,s)).abs()<1e-10);for mode in SHAPES{let p=[40.,40.];let s=if mode.starts_with("circle"){[4.,4.]}else{[6.,2.]};assert!(valid_shape(mode,p.map(|v|v as f32),s.map(|v|v as f32)));for q in [[0.,0.],[0.2,-0.43],[0.499,0.499]]{let a=distance(mode,q,p,s);assert!((a-distance(mode,[q[0]+1.,q[1]-1.],p,s)).abs()<1e-8,"{mode}");}}assert!(!valid_shape("circleStaggered",[10.,10.],[6.,6.]));assert!(!valid_shape("treadFive",[20.,20.],[8.,2.]));}
 #[test]fn relief_bounds_and_openings(){let p=[20.,20.];let s=[2.,2.];for mode in RELIEFS{assert!(valid_relief(mode,[20.,20.],[2.,2.],3.));for x in -12..12{for y in -12..12{let q=[(x as f64+0.173)/12.,(y as f64+0.319)/12.];let (h,f,o)=relief(mode,q,p,s);assert!((0. ..=1.).contains(&h));assert!(!(f&&o));let (r,a,b)=relief(mode,[q[0]+1.,q[1]-1.],p,s);assert!((h-r).abs()<1e-6&&f==a&&o==b,"{mode}");}}}assert_eq!(relief("weldedGrid",[0.25,0.25],p,s),(0.,false,true));assert_eq!(relief("sinusoidal",[0.,0.],p,s).0,1.);}
}
