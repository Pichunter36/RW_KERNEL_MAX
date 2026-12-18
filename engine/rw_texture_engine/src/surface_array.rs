//! Bounded finite analytic arrays; immutable placement descriptors share one source shape.
#[derive(Debug)]
struct Lattice { counts:[u32;2], first:[f32;2], dx:[f32;2], dy:[f32;2], stagger:[f32;2] }
#[derive(Debug,Clone)]
struct Pose { key:u32, source:[f32;2], target:[f32;2], inverse:[[f32;2];2] }
impl Pose {
    fn query(&self,p:[f32;2])->[f32;2] {
        let x=p[0]-self.target[0];let y=p[1]-self.target[1];
        [self.source[0]+self.inverse[0][0]*x+self.inverse[0][1]*y,self.source[1]+self.inverse[1][0]*x+self.inverse[1][1]*y]
    }
}
#[derive(Debug)]
enum Layout { Lattice(Lattice), Poses(Vec<Pose>) }
#[derive(Debug)]
pub(crate) struct ArrayLayout { kind:Layout }
pub(crate) const MAX_ARRAY_INSTANCES:u64=128;
pub(crate) const MAX_SHAPE_QUERY_COST:u64=1024;
fn metric(v:f32)->bool{v.is_finite()&&v.abs()<=100000.}
/// Versioned local instance mixer, independent from the general noise RNG. Top 24 bits → [0,1).
pub(crate) fn instance_random(seed:u32,key:u32,salt:u32)->f32{
    let mut x=seed^key.wrapping_mul(0x9e3779b9)^salt.wrapping_mul(0x85ebca6b);
    x^=x>>16;x=x.wrapping_mul(0x7feb352d);x^=x>>15;x=x.wrapping_mul(0x846ca68b);x^=x>>16;
    (x>>8) as f32*(1.0/16777216.0)
}
fn counts_valid(counts:[i32;2])->bool{counts.iter().all(|&n|(1..=128).contains(&n))&&(counts[0] as u64)*(counts[1] as u64)<=MAX_ARRAY_INSTANCES}
fn anchor(alignment:&str)->Option<f32>{match alignment {"start"=>Some(0.),"center"=>Some(0.5),"end"=>Some(1.),_=>None}}
impl Lattice {
    fn translation(&self,x:u32,y:u32)->[f32;2]{let mut t=[self.first[0]+self.dx[0]*(x as f32)+self.dy[0]*(y as f32),self.first[1]+self.dx[1]*(x as f32)+self.dy[1]*(y as f32)];if y%2==1&&self.stagger!=[0.,0.]{t[0]+=self.stagger[0];t[1]+=self.stagger[1];}t}
}
impl ArrayLayout {
    /// Extent denotes first-to-last translation span, not the bounding size of the child geometry.
    pub(crate) fn new(counts:[i32;2], spacing:[f32;2], mode:&str, alignment:&str, rotation_deg:f32)->Option<Self>{
        if !counts_valid(counts)||!metric(rotation_deg){return None;}
        let anchor=anchor(alignment)?;let mut pitch=[0.;2];let mut span=[0.;2];
        for i in 0..2 {
            let s=spacing[i];let n=counts[i]-1;
            if !s.is_finite()||!(0.0..=100000.).contains(&s){return None;}
            match mode {
                "pitch"=>{if n>0&&s<=0. {return None;}pitch[i]=if n==0{0.}else{s};span[i]=pitch[i]*(n as f32);},
                "extent"=>{if (n==0&&s!=0.)||(n>0&&s<=0.){return None;}span[i]=s;pitch[i]=if n==0{0.}else{s/(n as f32)};},
                _=>return None,
            }
            if !span[i].is_finite()||span[i]>100000. {return None;}
        }
        let (sin,cos)=rotation_deg.rem_euclid(360.).to_radians().sin_cos();
        let first=[-anchor*(cos*span[0]-sin*span[1]),-anchor*(sin*span[0]+cos*span[1])];
        Some(Self{kind:Layout::Lattice(Lattice{counts:counts.map(|n|n as u32),first,dx:[cos*pitch[0],sin*pitch[0]],dy:[-sin*pitch[1],cos*pitch[1]],stagger:[0.,0.]})})
    }
    /// Odd rows shift by fraction * X pitch, including one-column layouts. Alignment uses the
    /// local lattice AABB of instance positions, not the geometry bounds or last visited point.
    pub(crate) fn staggered(counts:[i32;2],pitch:[f32;2],fraction:f32,alignment:&str,rotation_deg:f32)->Option<Self>{
        if !counts_valid(counts)||!metric(rotation_deg)||!pitch.iter().all(|&v|metric(v)&&v>0.)||!(0.0..=1.).contains(&fraction){return None;}
        let a=anchor(alignment)?;let shift=if counts[1]>1{pitch[0]*fraction}else{0.};
        let span=[pitch[0]*((counts[0]-1) as f32)+shift,pitch[1]*((counts[1]-1) as f32)];
        if !span.into_iter().all(metric){return None;}
        let (s,c)=rotation_deg.rem_euclid(360.).to_radians().sin_cos();
        Some(Self{kind:Layout::Lattice(Lattice{counts:counts.map(|n|n as u32),first:[-a*(c*span[0]-s*span[1]),-a*(s*span[0]+c*span[1])],dx:[c*pitch[0],s*pitch[0]],dy:[-s*pitch[1],c*pitch[1]],stagger:[c*shift,s*shift]})})
    }
    /// Place source pivot on one or more rings. Full circles omit duplicated end; partial
    /// sweeps include both ends for count>1. Source local +X is the orientation reference.
    pub(crate) fn polar(count:i32,rings:i32,pcd:f32,ring_pitch:f32,source:[f32;2],center:[f32;2],start:f32,sweep:f32,orientation:&str)->Option<Self>{
        if !counts_valid([count,rings])||!source.into_iter().chain(center).all(metric)||!metric(pcd)||pcd<=0.||!metric(ring_pitch)||ring_pitch<0.||(rings>1&&ring_pitch<=0.)||!metric(start)||!sweep.is_finite()||sweep<=0.||sweep>360.{return None;}
        let last_radius=pcd*0.5+ring_pitch*((rings-1) as f32);if !metric(last_radius){return None;}
        if !matches!(orientation,"fixed"|"radial"|"tangential"){return None;}
        let denom=if sweep==360.{count}else{(count-1).max(1)};
        let mut poses=Vec::with_capacity((count*rings) as usize);
        for ring in 0..rings {let radius=pcd*0.5+ring_pitch*(ring as f32);
            for i in 0..count {let angle=(start.rem_euclid(360.)+sweep*(i as f32)/(denom as f32)).to_radians();let (s,c)=angle.sin_cos();
                let inverse=match orientation {"fixed"=>[[1.,0.],[0.,1.]],"radial"=>[[c,s],[-s,c]],"tangential"=>[[-s,c],[-c,-s]],_=>return None};
                poses.push(Pose{key:1+(ring as u32)*128+i as u32,source,target:[center[0]+radius*c,center[1]+radius*s],inverse});
            }
        }
        Some(Self{kind:Layout::Poses(poses)})
    }
    /// Union original and reflections about rotated local X, Y or both axes through pivot.
    pub(crate) fn mirrored(pivot:[f32;2],rotation_deg:f32,mode:&str)->Option<Self>{
        if !pivot.into_iter().all(metric)||!metric(rotation_deg){return None;}
        let signs:&[[f32;2]]=match mode {"x"=>&[[1.,1.],[1.,-1.]],"y"=>&[[1.,1.],[-1.,1.]],"both"=>&[[1.,1.],[1.,-1.],[-1.,1.],[-1.,-1.]],_=>return None};
        let (s,c)=rotation_deg.rem_euclid(360.).to_radians().sin_cos();
        let poses=signs.iter().map(|&[x,y]|{let inverse=if x==y{[[x,0.],[0.,y]]}else{[[c*c*x+s*s*y,c*s*(x-y)],[c*s*(x-y),s*s*x+c*c*y]]};Pose{key:1+(y<0.) as u32+2*(x<0.) as u32,source:pivot,target:pivot,inverse}}).collect();
        Some(Self{kind:Layout::Poses(poses)})
    }
    pub(crate) fn count(&self)->u64{match &self.kind{Layout::Lattice(l)=>u64::from(l.counts[0])*u64::from(l.counts[1]),Layout::Poses(p)=>p.len() as u64}}
    #[cfg(test)] fn translation(&self,x:u32,y:u32)->[f32;2]{match &self.kind{Layout::Lattice(l)=>l.translation(x,y),_=>panic!("not a lattice")}}
    /// Rectangular perimeter of source-pivot positions, not geometry bounds. Corners appear once.
    pub(crate) fn border(counts:[i32;2],span:[f32;2],source:[f32;2],center:[f32;2],rotation:f32)->Option<Self>{
        if !counts.iter().all(|n|(2..=128).contains(n))||!span.into_iter().all(|v|metric(v)&&v>0.)||!source.into_iter().chain(center).all(metric)||!metric(rotation){return None;}
        let count=2*(counts[0]+counts[1])-4;if count as u64>MAX_ARRAY_INSTANCES{return None;}
        let (s,c)=rotation.rem_euclid(360.).to_radians().sin_cos();let mut poses=Vec::with_capacity(count as usize);
        for y in 0..counts[1]{for x in 0..counts[0]{if x!=0&&x!=counts[0]-1&&y!=0&&y!=counts[1]-1{continue;}
            let a=span[0]*(x as f32/(counts[0]-1) as f32-0.5);let b=span[1]*(y as f32/(counts[1]-1) as f32-0.5);
            let target=[center[0]+c*a-s*b,center[1]+s*a+c*b];if !target.into_iter().all(metric){return None;}
            poses.push(Pose{key:1+y as u32*128+x as u32,source,target,inverse:[[1.,0.],[0.,1.]]});
        }}Some(Self{kind:Layout::Poses(poses)})
    }
    /// Uniform seeded placements in a rectangle. No minimum separation or hidden rejection.
    pub(crate) fn scatter(count:i32,span:[f32;2],source:[f32;2],center:[f32;2],rotation:f32,seed:i32)->Option<Self>{
        if !counts_valid([count,1])||!span.into_iter().all(|v|metric(v)&&v>0.)||!source.into_iter().chain(center).all(metric)||!metric(rotation){return None;}
        let (s,c)=rotation.rem_euclid(360.).to_radians().sin_cos();let mut poses=Vec::with_capacity(count as usize);
        for i in 0..count{let key=1+i as u32;let a=span[0]*(instance_random(seed as u32,key,0x53434158)-0.5);let b=span[1]*(instance_random(seed as u32,key,0x53434159)-0.5);
            let target=[center[0]+c*a-s*b,center[1]+s*a+c*b];if !target.into_iter().all(metric){return None;}
            poses.push(Pose{key,source,target,inverse:[[1.,0.],[0.,1.]]});}
        Some(Self{kind:Layout::Poses(poses)})
    }
    /// Open, three-point polyline. Count samples equally spaced by arc length; corner uses
    /// outgoing tangent, final sample uses final segment tangent. No hidden rounding/spline.
    pub(crate) fn polyline(count:i32,points:[[f32;2];3],source:[f32;2],orientation:&str)->Option<Self>{
        if !counts_valid([count,1])||!points.into_iter().flatten().chain(source).all(metric)||!matches!(orientation,"fixed"|"tangent"){return None;}
        let segments=[0,1].map(|i|{let d=[f64::from(points[i+1][0])-f64::from(points[i][0]),f64::from(points[i+1][1])-f64::from(points[i][1])];let len=d[0].hypot(d[1]);(d,len)});
        if segments.iter().any(|(_,len)|*len<=0.||!len.is_finite()){return None;}
        let total=segments[0].1+segments[1].1;if total>100000.{return None;}
        let mut poses=Vec::with_capacity(count as usize);
        for i in 0..count {
            let distance=if count==1{0.}else{total*f64::from(i)/f64::from(count-1)};
            let seg=if distance<segments[0].1{0}else{1};let (d,len)=segments[seg];
            let t=((distance-if seg==0{0.}else{segments[0].1})/len).clamp(0.,1.);
            let target=[(f64::from(points[seg][0])+d[0]*t) as f32,(f64::from(points[seg][1])+d[1]*t) as f32];
            let (c,s)=if orientation=="fixed"{(1.,0.)}else{((d[0]/len) as f32,(d[1]/len) as f32)};
            poses.push(Pose{key:1+i as u32,source,target,inverse:[[c,s],[-s,c]]});
        }Some(Self{kind:Layout::Poses(poses)})
    }
    /// Remove one existing key without compacting IDs. Empty layouts are deliberately rejected.
    /// Lattice is converted to bounded poses; cost is re-admitted by the planner.
    pub(crate) fn without(&self,key:u32)->Option<Self>{
        if key==0||self.count()<=1{return None;}
        let mut poses=Vec::with_capacity(self.count() as usize);
        match &self.kind {
            Layout::Lattice(l)=>{for y in 0..l.counts[1]{for x in 0..l.counts[0]{let k=1+y*128+x;if k!=key{poses.push(Pose{key:k,source:[0.,0.],target:l.translation(x,y),inverse:[[1.,0.],[0.,1.]]});}}}},
            Layout::Poses(p)=>poses.extend(p.iter().filter(|pose|pose.key!=key).cloned()),
        }
        if poses.len()+1!=self.count() as usize{return None;}
        Some(Self{kind:Layout::Poses(poses)})
    }
    fn visit_queries(&self,p:[f32;2],mut visit:impl FnMut(u32,[f32;2])){
        match &self.kind {
            Layout::Lattice(l)=>{for y in 0..l.counts[1]{for x in 0..l.counts[0]{let t=l.translation(x,y);visit(1+y*128+x,[p[0]-t[0],p[1]-t[1]]);}}},
            Layout::Poses(poses)=>{for pose in poses{visit(pose.key,pose.query(p));}},
        }
    }
    pub(crate) fn distance(&self,p:[f32;2],sample:impl Fn([f32;2])->f32)->f32{
        let mut result=f32::INFINITY;self.visit_queries(p,|_,q|result=result.min(sample(q)));result
    }
    /// Center-sampled ownership of a direct array. Deepest field wins; exact ties use lowest key.
    pub(crate) fn owner(&self,p:[f32;2],sample:impl Fn([f32;2])->f32)->Option<(u32,[f32;2])>{
        let mut best=f32::INFINITY;let mut key=0;let mut local=[0.,0.];
        self.visit_queries(p,|k,q|{let d=sample(q);if d<best||(d==best&&k<key){best=d;key=k;local=q;}});
        if best<=0.&&key!=0{Some((key,local))}else{None}
    }
    pub(crate) fn query_cost(&self,child:u64)->Option<u64>{
        let overhead=match &self.kind{Layout::Lattice(l) if l.stagger==[0.,0.]=>3,Layout::Lattice(_)=>6,Layout::Poses(_)=>8};
        let n=self.count().checked_mul(child.checked_add(overhead)?)?.checked_add(1)?;if n>MAX_SHAPE_QUERY_COST{None}else{Some(n)}
    }
}
#[cfg(test)]
mod tests {
 use super::*;
 fn circle(p:[f32;2])->f32{p[0].hypot(p[1])-4.}
 #[test] fn placement_and_extent(){
   let a=ArrayLayout::new([3,1],[10.,0.],"pitch","center",90.).unwrap();
   assert!((a.distance([0.,10.],circle)+4.).abs()<1e-5);assert!(a.distance([10.,0.],circle)>5.);
   let b=ArrayLayout::new([3,1],[20.,0.],"extent","end",0.).unwrap();assert_eq!(b.translation(0,0),[-20.,0.]);assert_eq!(b.translation(2,0),[0.,0.]);
   let c=ArrayLayout::new([3,2],[10.,8.],"pitch","start",0.).unwrap();assert_eq!(c.translation(2,1),[20.,8.]);
 }
 #[test] fn overlap_and_unbounded_child(){
   let a=ArrayLayout::new([3,1],[5.,0.],"pitch","center",0.).unwrap();
   for x in -20..=20{let p=[x as f32,0.];let expected=[-5.,0.,5.].into_iter().map(|t|circle([p[0]-t,0.])).fold(f32::INFINITY,f32::min);assert_eq!(a.distance(p,circle),expected);}
   assert_eq!(a.distance([0.,0.],|p|-circle(p)),-1.);
 }
 #[test] fn rejection_and_budget(){
   assert!(ArrayLayout::new([16,16],[1.,1.],"pitch","start",0.).is_none());
   assert!(ArrayLayout::new([0,1],[1.,0.],"pitch","start",0.).is_none());
   assert!(ArrayLayout::new([2,1],[0.,0.],"pitch","center",0.).is_none());
   assert!(ArrayLayout::new([1,1],[1.,0.],"extent","center",0.).is_none());
   assert!(ArrayLayout::new([2,1],[1.,0.],"bogus","center",0.).is_none());
   let a=ArrayLayout::new([128,1],[1.,0.],"pitch","center",0.).unwrap();assert_eq!(a.query_cost(1),Some(513));assert_eq!(a.query_cost(10),None);
 }
}

#[cfg(test)]
mod advanced_tests {
 use super::*;
 fn near(a:[f32;2],b:[f32;2]){assert!((a[0]-b[0]).abs()<0.0001);assert!((a[1]-b[1]).abs()<0.0001);}
 #[test] fn polar_endpoints_pivot_orientation_and_rings(){
   let a=ArrayLayout::polar(4,1,20.,0.,[2.,3.],[4.,5.],0.,360.,"radial").unwrap();
   let Layout::Poses(p)=&a.kind else{panic!("expected poses")};assert_eq!(p.len(),4);near(p[0].target,[14.,5.]);near(p[1].target,[4.,15.]);near(p[1].query([4.,17.]),[4.,3.]);
   let b=ArrayLayout::polar(3,2,20.,5.,[0.,0.],[0.,0.],0.,180.,"tangential").unwrap();let Layout::Poses(p)=&b.kind else{panic!("expected poses")};near(p[2].target,[-10.,0.]);near(p[3].target,[15.,0.]);near(p[0].query([10.,2.]),[2.,0.]);
   let c=ArrayLayout::polar(1,1,20.,0.,[2.,3.],[4.,5.],90.,90.,"fixed").unwrap();let Layout::Poses(p)=&c.kind else{panic!("expected poses")};near(p[0].query([5.,17.]),[3.,5.]);
 }
 #[test] fn stagger_alignment_and_overlap(){
   let a=ArrayLayout::staggered([3,2],[10.,8.],0.5,"center",0.).unwrap();near(a.translation(0,0),[-12.5,-4.]);near(a.translation(2,1),[12.5,4.]);
   let b=ArrayLayout::staggered([1,2],[10.,8.],0.5,"start",90.).unwrap();near(b.translation(0,1),[-8.,5.]);
   let circle=|p:[f32;2]|p[0].hypot(p[1])-6.;for x in -20..20 {let p=[x as f32,0.];let mut expected=f32::INFINITY;for y in 0..2{for i in 0..3{let t=a.translation(i,y);expected=expected.min(circle([p[0]-t[0],p[1]-t[1]]));}}assert_eq!(a.distance(p,circle),expected);}
 }
 #[test] fn mirror_axes_and_invalid_inputs(){
   let a=ArrayLayout::mirrored([2.,3.],0.,"both").unwrap();assert_eq!(a.count(),4);let child=|p:[f32;2]|(p[0]-6.).hypot(p[1]-8.)-1.;for p in [[6.,8.],[-2.,8.],[6.,-2.],[-2.,-2.]]{assert!((a.distance(p,child)+1.).abs()<0.0001);}
   let b=ArrayLayout::mirrored([0.,0.],90.,"x").unwrap();let Layout::Poses(p)=&b.kind else{panic!("expected poses")};near(p[1].query([3.,4.]),[-3.,4.]);
   assert!(ArrayLayout::polar(128,2,20.,5.,[0.,0.],[0.,0.],0.,360.,"fixed").is_none());assert!(ArrayLayout::polar(4,1,20.,0.,[0.,0.],[0.,0.],0.,0.,"fixed").is_none());assert!(ArrayLayout::polar(4,1,20.,0.,[0.,0.],[0.,0.],0.,360.,"bad").is_none());assert!(ArrayLayout::staggered([3,2],[10.,8.],1.1,"start",0.).is_none());assert!(ArrayLayout::mirrored([0.,0.],0.,"bad").is_none());
   let large=ArrayLayout::polar(128,1,20.,0.,[0.,0.],[0.,0.],0.,360.,"fixed").unwrap();assert_eq!(large.query_cost(1),None);
 }
}

#[cfg(test)]
mod distribution_tests {
 use super::*;
 fn circle(p:[f32;2])->f32{p[0].hypot(p[1])-4.}
 #[test] fn unique_perimeter_and_corner_keys(){
   let a=ArrayLayout::border([5,3],[40.,20.],[0.,0.],[0.,0.],0.).unwrap();assert_eq!(a.count(),12);
   let Layout::Poses(p)=&a.kind else{panic!("expected poses")};let keys:std::collections::BTreeSet<_>=p.iter().map(|p|p.key).collect();assert_eq!(keys.len(),12);
   assert_eq!(a.owner([-20.,-10.],circle).unwrap().0,1);assert_eq!(a.owner([20.,10.],circle).unwrap().0,261);assert!(a.owner([0.,0.],circle).is_none());
   assert_eq!(ArrayLayout::border([2,2],[40.,20.],[0.,0.],[0.,0.],0.).unwrap().count(),4);assert!(ArrayLayout::border([128,128],[40.,20.],[0.,0.],[0.,0.],0.).is_none());
 }
 #[test] fn scatter_determinism_and_prefix_keys(){
   let a=ArrayLayout::scatter(4,[40.,20.],[0.,0.],[0.,0.],0.,42).unwrap();let b=ArrayLayout::scatter(8,[40.,20.],[0.,0.],[0.,0.],0.,42).unwrap();let c=ArrayLayout::scatter(4,[40.,20.],[0.,0.],[0.,0.],0.,43).unwrap();
   let (Layout::Poses(a),Layout::Poses(b),Layout::Poses(c))=(&a.kind,&b.kind,&c.kind) else{panic!("expected poses")};for (i,p) in a.iter().enumerate(){assert_eq!(p.key,b[i].key);assert_eq!(p.target,b[i].target);assert!(p.target[0].abs()<=20.&&p.target[1].abs()<=10.);}assert_ne!(a[0].target,c[0].target);assert_ne!(instance_random(0,1,0),instance_random(0,1,1));
 }
 #[test] fn ownership_tie_and_inverse_coordinate(){
   let a=ArrayLayout::new([2,1],[4.,0.],"pitch","center",0.).unwrap();assert_eq!(a.owner([0.,0.],circle),Some((1,[2.,0.])));assert_eq!(a.owner([1.,0.],circle),Some((2,[-1.,0.])));assert!(a.owner([10.,0.],circle).is_none());
   let b=ArrayLayout::mirrored([0.,0.],0.,"y").unwrap();let child=|p:[f32;2]|(p[0]-10.).hypot(p[1])-1.;assert_eq!(b.owner([-10.,0.],child),Some((3,[10.,0.])));
 }
}

#[cfg(test)]
mod instance_contract_tests {
 use super::*;
 #[test] fn polyline_spacing_and_tangent(){
  let a=ArrayLayout::polyline(4,[[0.,0.],[10.,0.],[10.,20.]],[1.,2.],"tangent").unwrap();let Layout::Poses(p)=&a.kind else{panic!("poses")};
  assert_eq!(p.iter().map(|p|p.target).collect::<Vec<_>>(),vec![[0.,0.],[10.,0.],[10.,10.],[10.,20.]]);assert_eq!(p[1].query([10.,2.]),[3.,2.]);
  assert!(ArrayLayout::polyline(2,[[0.,0.],[0.,0.],[1.,0.]],[0.,0.],"fixed").is_none());
  let one=ArrayLayout::polyline(1,[[0.,0.],[1.,0.],[1.,1.]],[0.,0.],"fixed").unwrap();assert_eq!(one.count(),1);
 }
 #[test] fn suppression_preserves_keys_and_poses(){
  let a=ArrayLayout::new([3,1],[10.,0.],"pitch","center",0.).unwrap();let b=a.without(2).unwrap();let circle=|q:[f32;2]|q[0].hypot(q[1])-2.;
  assert_eq!(a.count(),3);assert_eq!(b.count(),2);assert!(b.owner([0.,0.],circle).is_none());assert_eq!(b.owner([10.,0.],circle),Some((3,[0.,0.])));assert_eq!(a.owner([10.,0.],circle),b.owner([10.,0.],circle));assert!(b.without(2).is_none());assert!(b.without(1).unwrap().without(3).is_none());
 }
}
