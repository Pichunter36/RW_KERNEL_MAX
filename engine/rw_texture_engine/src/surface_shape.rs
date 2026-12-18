//! Finite metric analytic shapes. Negative inside, positive outside. No raster until explicit sampling.
use crate::{contract::{error,Result,Uniform},plan::{Arg,Step},registry::Op};
use crate::surface_shape_ops::{ShapeOperation,smooth_min,smooth_max,chamfer_min,chamfer_max};
use crate::surface_array::{ArrayLayout,MAX_SHAPE_QUERY_COST};
use std::{sync::Arc,collections::BTreeMap};
pub(crate) fn circle_distance(delta:[f32;2],radius:f32)->f32 {delta[0].hypot(delta[1])-radius}
pub(crate) fn rectangle_distance(delta:[f32;2],half:[f32;2])->f32 {let x=delta[0].abs()-half[0];let y=delta[1].abs()-half[1];x.max(0.).hypot(y.max(0.))+x.max(y).min(0.)}
fn polygon_distance(p:[f32;2], radius:f32, sides:i32, rotation:f32)->f32 {
    // Fold into the angular sector of the nearest edge; clamp projection to its finite segment.
    let sector=std::f64::consts::TAU/f64::from(sides);let half=sector*0.5;
    let angle=(f64::from(p[1]).atan2(f64::from(p[0]))-f64::from(rotation)).rem_euclid(sector)-half;
    let rho=f64::from(p[0]).hypot(f64::from(p[1]));let r=f64::from(radius);
    let x=rho*angle.cos()-r*half.cos();let y=(rho*angle.sin()).abs()-r*half.sin();
    let d=x.hypot(y.max(0.));if x<=0. {-(d as f32)}else{d as f32}
}
fn rotate_inverse(p:[f32;2], sin:f32, cos:f32)->[f32;2]{[cos*p[0]+sin*p[1],-sin*p[0]+cos*p[1]]}
fn segment_distance(p:[f32;2],a:[f32;2],b:[f32;2])->f32 {
    let v=[b[0]-a[0],b[1]-a[1]];let q=[p[0]-a[0],p[1]-a[1]];
    let denom=v[0]*v[0]+v[1]*v[1];let t=if denom>0. {((q[0]*v[0]+q[1]*v[1])/denom).clamp(0.,1.)}else{0.};
    (q[0]-v[0]*t).hypot(q[1]-v[1]*t)
}
fn chamfer_distance(p:[f32;2],h:[f32;2],c:f32)->f32 {
    if c==0. {return rectangle_distance(p,h);}
    let q=[p[0].abs(),p[1].abs()];let a=[h[0],0.];let b=[h[0],h[1]-c];let d=[h[0]-c,h[1]];let e=[0.,h[1]];
    let distance=segment_distance(q,a,b).min(segment_distance(q,b,d)).min(segment_distance(q,d,e));
    if q[0]<=h[0]&&q[1]<=h[1]&&q[0]+q[1]<=h[0]+h[1]-c {-distance}else{distance}
}
// A conservative implicit ellipse, not an exact Euclidean distance. Zero set is exact.
fn ellipse_distance(p:[f32;2],h:[f32;2])->f32 {(((f64::from(p[0])/f64::from(h[0])).hypot(f64::from(p[1])/f64::from(h[1]))-1.)*f64::from(h[0].min(h[1]))) as f32}
// The arc lies around the positive X axis, with half sweep in [0,pi].
fn arc_centerline_distance(p:[f32;2],r:f32,half:f32)->f32 {
    let angle=p[1].abs().atan2(p[0]);let rho=p[0].hypot(p[1]);
    if half>=std::f32::consts::PI||angle<=half {(rho-r).abs()}else{let (s,c)=half.sin_cos();(p[0]-r*c).hypot(p[1].abs()-r*s)}
}
fn sector_distance(p:[f32;2],r:f32,half:f32)->f32 {
    if half>=std::f32::consts::PI {return circle_distance(p,r);}
    let (s,c)=half.sin_cos();let q=[p[0],p[1].abs()];let rho=q[0].hypot(q[1]);
    let angle=q[1].atan2(q[0]);let d=arc_centerline_distance(q,r,half).min(segment_distance(q,[0.,0.],[r*c,r*s]));
    if rho<=r&&angle<=half {-d}else{d}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(crate) enum DistanceQuality { Exact, Implicit }
#[derive(Debug)]
enum Geometry { Circle([f32;2],f32), Rectangle([f32;2],[f32;2]), RoundedRect([f32;2],[f32;2],f32), Polygon([f32;2],f32,i32,f32), Slot([f32;2],f32,f32,f32,f32), Ring([f32;2],f32,f32), ChamferedRect([f32;2],[f32;2],f32), Ellipse([f32;2],[f32;2],f32,f32), ArcStroke([f32;2],f32,f32,f32,f32,f32), Sector([f32;2],f32,f32,f32,f32), Operation(ShapeOperation,Arc<Shape>), Array(ArrayLayout,Arc<Shape>), Boolean(Op,Arc<Shape>,Arc<Shape>,f32) }
#[derive(Debug)]
pub(crate) struct Shape { geometry:Geometry, pub(crate) complexity:u64, pub(crate) sample_cost:u64, depth:u32, pub(crate) quality:DistanceQuality }
impl Shape {
    fn distance(&self,p:[f32;2])->f32 {let delta=|c:&[f32;2]|[p[0]-c[0],p[1]-c[1]];match &self.geometry {
        Geometry::Circle(c,r)=>circle_distance(delta(c),*r),
        Geometry::Rectangle(c,h)=>rectangle_distance(delta(c),*h),
        Geometry::RoundedRect(c,h,r)=>rectangle_distance(delta(c),[h[0]-r,h[1]-r])-r,
        Geometry::Polygon(c,r,n,rot)=>polygon_distance(delta(c),*r,*n,*rot),
        Geometry::Slot(c,half_segment,r,sin,cos)=>{let q=rotate_inverse(delta(c),*sin,*cos);(q[0].abs()-half_segment).max(0.).hypot(q[1])-r},
        Geometry::Ring(c,outer,inner)=>{let q=delta(c);let rho=q[0].hypot(q[1]);(rho-outer).max(inner-rho)},
        Geometry::ChamferedRect(c,h,cut)=>chamfer_distance(delta(c),*h,*cut),
        Geometry::Ellipse(c,h,sin,cos)=>ellipse_distance(rotate_inverse(delta(c),*sin,*cos),*h),
        Geometry::ArcStroke(c,r,half,w,sin,cos)=>arc_centerline_distance(rotate_inverse(delta(c),*sin,*cos),*r,*half)-w,
        Geometry::Sector(c,r,half,sin,cos)=>sector_distance(rotate_inverse(delta(c),*sin,*cos),*r,*half),
        Geometry::Array(layout,a)=>layout.distance(p,|q|a.distance(q)),
        Geometry::Operation(op,a)=>op.evaluate(p,|q|a.distance(q)),
        Geometry::Boolean(op,a,b,k)=>{let x=a.distance(p);let y=b.distance(p);match op {Op::AnalyticUnion=>x.min(y),Op::AnalyticIntersection=>x.max(y),Op::AnalyticDifference=>x.max(-y),Op::AnalyticSmoothUnion=>smooth_min(x,y,*k),Op::AnalyticSmoothIntersection=>smooth_max(x,y,*k),Op::AnalyticSmoothDifference=>smooth_max(x,-y,*k),Op::AnalyticChamferUnion=>chamfer_min(x,y,*k),Op::AnalyticChamferIntersection=>chamfer_max(x,y,*k),Op::AnalyticChamferDifference=>chamfer_max(x,-y,*k),_=>unreachable!("analytic boolean")}},
    }}
    fn position(x:f32,y:f32,width:usize,height:usize,tile:[f32;2])->[f32;2]{[(x/width as f32-0.5)*tile[0],(y/height as f32-0.5)*tile[1]]}
    pub(crate) fn sample_distance(&self,x:usize,y:usize,width:usize,height:usize,tile:[f32;2])->f32 {self.distance(Self::position(x as f32+0.5,y as f32+0.5,width,height,tile))}
    pub(crate) fn instance_data(&self,x:usize,y:usize,width:usize,height:usize,tile:[f32;2],seed:u32,salt:i32)->(f32,f32,[f32;2]){
        let Geometry::Array(layout,child)=&self.geometry else{unreachable!("admitted direct array")};
        let p=Self::position(x as f32+0.5,y as f32+0.5,width,height,tile);
        match layout.owner(p,|q|child.distance(q)){
            Some((key,q))=>(key as f32,crate::surface_array::instance_random(seed,key,salt as u32),[q[0]/tile[0]+0.5,q[1]/tile[1]+0.5]),
            None=>(0.,0.,[0.,0.]),
        }
    }
    pub(crate) fn coverage(&self,x:usize,y:usize,width:usize,height:usize,tile:[f32;2])->f32 {
        let mut count=0;for dy in [0.25,0.75] {for dx in [0.25,0.75] {if self.distance(Self::position(x as f32+dx,y as f32+dy,width,height,tile))<=0. {count+=1;}}}count as f32*0.25
    }
}
pub(crate) fn distance_mask(d:f32,w:f32)->f32 {if w==0. {if d<=0. {1.}else{0.}}else{let t=(0.5-d/w).clamp(0.,1.);t*t*(3.-2.*t)}}
pub(crate) fn is_shape(op:Op)->bool {matches!(op,Op::AnalyticCircle|Op::AnalyticRectangle|Op::AnalyticRoundedRect|Op::AnalyticPolygon|Op::AnalyticSlot|Op::AnalyticRing|Op::AnalyticChamferedRect|Op::AnalyticEllipse|Op::AnalyticLine|Op::AnalyticArc|Op::AnalyticSector|Op::AnalyticUnion|Op::AnalyticIntersection|Op::AnalyticDifference|Op::AnalyticTranslate|Op::AnalyticRotate|Op::AnalyticScale|Op::AnalyticMirror|Op::AnalyticOffset|Op::AnalyticOutline|Op::AnalyticSmoothUnion|Op::AnalyticSmoothIntersection|Op::AnalyticSmoothDifference|Op::AnalyticInvert|Op::AnalyticChamferUnion|Op::AnalyticChamferIntersection|Op::AnalyticChamferDifference|Op::AnalyticLinearArray|Op::AnalyticRectangularArray|Op::AnalyticRadialArray|Op::AnalyticStaggeredArray|Op::AnalyticConcentricArray|Op::AnalyticMirrorArray|Op::AnalyticBorderArray|Op::AnalyticCornerArray|Op::AnalyticScatterArray|Op::AnalyticPathArray|Op::InstanceSuppress|Op::InstancesToShape)}
/// Lower shape-only nodes into bounded immutable handles in the existing topological planner.
pub(crate) fn lower(step:&mut Step,shapes:&mut BTreeMap<usize,Arc<Shape>>,wrap:bool)->Result<bool>{
    use Op::*;
    let direct_mask=match step.op {MaskCircle=>Some(AnalyticCircle),MaskRectangle=>Some(AnalyticRectangle),MaskRoundedRect=>Some(AnalyticRoundedRect),MaskPolygon=>Some(AnalyticPolygon),MaskSlot=>Some(AnalyticSlot),MaskRing=>Some(AnalyticRing),MaskChamferedRect=>Some(AnalyticChamferedRect),MaskEllipse=>Some(AnalyticEllipse),MaskLine=>Some(AnalyticLine),MaskArc=>Some(AnalyticArc),MaskSector=>Some(AnalyticSector),_=>None};
    if let Some(op)=direct_mask {step.op=op;}
    if !is_shape(step.op)&&!matches!(step.op,AnalyticCoverage|AnalyticDistance|ArrayInstanceData) {return Ok(false);}
    let path=format!("/nodes/{}",step.id);
    if wrap {return Err(error("PT_RANGE",&path,"analytic shapes require clamp boundary"));}
    let shape=|key:&str|match step.args.get(key){Some(Arg::Field(slot))=>shapes.get(slot).cloned().ok_or_else(||error("PT_TYPE",&path,"missing analytic shape")),_=>Err(error("PT_TYPE",&path,"expected shape edge"))};
    if matches!(step.op,AnalyticCoverage|AnalyticDistance|ArrayInstanceData) {let value=shape(if step.op==ArrayInstanceData{"instances"}else{"shape"})?;if step.op==ArrayInstanceData&&!matches!(&value.geometry,Geometry::Array(..)){return Err(error("PT_TYPE",&path,"Instance Data requires an instance descriptor"));}if step.op==ArrayInstanceData{step.args.remove("instances");}step.args.insert("shape".into(),Arg::Shape(value));return Ok(false);}
    if step.op==InstancesToShape{let value=shape("instances")?;shapes.insert(step.slots[0],value);return Ok(true);}
    let v=|key:&str|match step.args.get(key){Some(Arg::Uniform(Uniform::Vector(a)))=>Ok([a[0],a[1]]),_=>Err(error("PT_TYPE",&path,"expected metric vector"))};
    let f=|key:&str|match step.args.get(key){Some(Arg::Uniform(Uniform::Float(a)))=>Ok(*a),_=>Err(error("PT_TYPE",&path,"expected metric scalar"))};
    let valid=|a:f32|a.is_finite()&&a.abs()<=100000.;
    let invalid=||error("PT_RANGE",&path,"invalid metric shape parameters");
    let center=||{let c=v("centerMm")?;if !c.into_iter().all(valid){return Err(invalid());}Ok(c)};
    let positive=|key:&str|{let a=f(key)?;if !valid(a)||a<=0. {return Err(invalid());}Ok(a)};
    let half=||{let s=v("sizeMm")?;if !s.into_iter().all(|x|valid(x)&&x*0.5>0.){return Err(invalid());}Ok([s[0]*0.5,s[1]*0.5])};
    let angle=||{let a=f("rotationDeg")?;if !valid(a){return Err(invalid());}Ok(a.rem_euclid(360.).to_radians())};
    let sweep=||{let a=f("sweepDeg")?;if !a.is_finite()||a<=0.||a>360. {return Err(invalid());}Ok(if a==360. {std::f32::consts::PI}else{a.to_radians()*0.5})};
    let primitive=|geometry,work|(geometry,1,work,1,DistanceQuality::Exact);
    let (geometry,complexity,sample_cost,depth,quality)=match step.op {
        AnalyticCircle=>primitive(Geometry::Circle(center()?,positive("radiusMm")?),1),
        AnalyticRectangle=>primitive(Geometry::Rectangle(center()?,half()?),1),
        AnalyticRoundedRect=>{let h=half()?;let r=f("cornerRadiusMm")?;if !valid(r)||r<0.||r>h[0].min(h[1]){return Err(invalid());}primitive(Geometry::RoundedRect(center()?,h,r),1)},
        AnalyticPolygon=>{let n=match step.args.get("sides"){Some(Arg::Uniform(Uniform::Int(n))) if (3..=64).contains(n)=>*n,_=>return Err(invalid())};primitive(Geometry::Polygon(center()?,positive("radiusMm")?,n,angle()?),8)},
        AnalyticSlot=>{let l=positive("lengthMm")?;let w=positive("widthMm")?;if l<w{return Err(invalid());}let (sin,cos)=angle()?.sin_cos();primitive(Geometry::Slot(center()?,(l-w)*0.5,w*0.5,sin,cos),2)},
        AnalyticRing=>{let outer=positive("outerRadiusMm")?;let inner=positive("innerRadiusMm")?;if inner>=outer{return Err(invalid());}primitive(Geometry::Ring(center()?,outer,inner),1)},
        AnalyticChamferedRect=>{let h=half()?;let c=f("chamferMm")?;if !valid(c)||c<0.||c>h[0].min(h[1]){return Err(invalid());}primitive(Geometry::ChamferedRect(center()?,h,c),8)},
        AnalyticEllipse=>{let (sin,cos)=angle()?.sin_cos();(Geometry::Ellipse(center()?,half()?,sin,cos),1,3,1,DistanceQuality::Implicit)},
        AnalyticLine=>{let l=positive("lengthMm")?;let w=positive("widthMm")?;let (sin,cos)=angle()?.sin_cos();primitive(Geometry::Slot(center()?,l*0.5,w*0.5,sin,cos),2)},
        AnalyticArc=>{let r=positive("radiusMm")?;let w=positive("widthMm")?;if w>=2.*r{return Err(invalid());}let (sin,cos)=angle()?.sin_cos();(Geometry::ArcStroke(center()?,r,sweep()?,w*0.5,sin,cos),1,8,1,DistanceQuality::Implicit)},
        AnalyticSector=>{let (sin,cos)=angle()?.sin_cos();primitive(Geometry::Sector(center()?,positive("radiusMm")?,sweep()?,sin,cos),10)},
        AnalyticLinearArray|AnalyticRectangularArray|AnalyticRadialArray|AnalyticStaggeredArray|AnalyticConcentricArray|AnalyticMirrorArray|AnalyticBorderArray|AnalyticCornerArray|AnalyticScatterArray|AnalyticPathArray=>{
            let a=shape("shape")?;
            let mode=|key:&str|match step.args.get(key){Some(Arg::Uniform(Uniform::Enum(s)))=>Ok(s.as_str()),_=>Err(invalid())};
            let integer=|key:&str|match step.args.get(key){Some(Arg::Uniform(Uniform::Int(n)))=>Ok(*n),_=>Err(invalid())};
            let counts=||match step.args.get("arrayCounts"){Some(Arg::Uniform(Uniform::IVec2(n)))=>Ok(*n),_=>Err(invalid())};
            let layout=match step.op {
                AnalyticLinearArray=>ArrayLayout::new([integer("arrayCount")?,1],[f("pitchOrExtentMm")?,0.],mode("spacingMode")?,mode("alignment")?,f("rotationDeg")?),
                AnalyticRectangularArray=>ArrayLayout::new(counts()?,v("pitchOrExtentXYMm")?,mode("spacingMode")?,mode("alignment")?,f("rotationDeg")?),
                AnalyticStaggeredArray=>ArrayLayout::staggered(counts()?,v("pitchXYMm")?,f("rowShift")?,mode("alignment")?,f("rotationDeg")?),
                AnalyticRadialArray|AnalyticConcentricArray=>ArrayLayout::polar(integer("arrayCount")?,if step.op==AnalyticConcentricArray{integer("ringCount")?}else{1},f("pcdMm")?,if step.op==AnalyticConcentricArray{f("ringPitchMm")?}else{0.},v("sourcePivotMm")?,v("centerMm")?,f("startAngleDeg")?,f("sweepDeg")?,mode("orientation")?),
                AnalyticMirrorArray=>ArrayLayout::mirrored(v("pivotMm")?,f("rotationDeg")?,mode("mirrorAxes")?),
                AnalyticBorderArray|AnalyticCornerArray=>ArrayLayout::border(if step.op==AnalyticCornerArray{[2,2]}else{counts()?},v("spanMm")?,v("sourcePivotMm")?,v("centerMm")?,f("rotationDeg")?),
                AnalyticScatterArray=>ArrayLayout::scatter(integer("arrayCount")?,v("spanMm")?,v("sourcePivotMm")?,v("centerMm")?,f("rotationDeg")?,integer("scatterSeed")?),
                AnalyticPathArray=>ArrayLayout::polyline(integer("arrayCount")?,[v("pathStartMm")?,v("pathCornerMm")?,v("pathEndMm")?],v("sourcePivotMm")?,mode("pathOrientation")?),
                _=>unreachable!("analytic array"),
            }.ok_or_else(invalid)?;
            let work=layout.query_cost(a.sample_cost).ok_or_else(||error("PT_BUDGET",&path,"array query work limit"))?;
            // Count the compact array once structurally; separately charge every repeated sample.
            let cost=1+a.complexity;let depth=1+a.depth;let quality=if layout.count()==1 {a.quality}else{DistanceQuality::Implicit};
            (Geometry::Array(layout,a),cost,work,depth,quality)
        },
        InstanceSuppress=>{
            let a=shape("instances")?;
            let key=match step.args.get("instanceId"){Some(Arg::Uniform(Uniform::Int(n))) if (1..=16384).contains(n)=>*n as u32,_=>return Err(invalid())};
            let Geometry::Array(layout,child)=&a.geometry else{return Err(error("PT_TYPE",&path,"expected instance descriptor"));};
            let layout=layout.without(key).ok_or_else(||error("PT_RANGE",&path,"instance key missing or removal would empty layout"))?;
            let work=layout.query_cost(child.sample_cost).ok_or_else(||error("PT_BUDGET",&path,"filtered array query work limit"))?;
            let quality=if layout.count()==1{child.quality}else{DistanceQuality::Implicit};
            (Geometry::Array(layout,child.clone()),a.complexity+1,work,a.depth+1,quality)
        },
        AnalyticTranslate|AnalyticRotate|AnalyticScale|AnalyticMirror|AnalyticOffset|AnalyticOutline|AnalyticInvert=>{
            let a=shape("shape")?;
            let metric=|key:&str|{let p=v(key)?;if !p.into_iter().all(valid){return Err(invalid());}Ok(p)};
            let (op,quality,extra)=match step.op {
                AnalyticTranslate=>(ShapeOperation::Translate(metric("translationMm")?),a.quality,2),
                AnalyticRotate=>{let (sin,cos)=angle()?.sin_cos();(ShapeOperation::Rotate{pivot:metric("pivotMm")?,sin,cos},a.quality,4)},
                AnalyticScale=>{let factor=f("scaleFactor")?;if !(0.25..=4.).contains(&factor){return Err(invalid());}(ShapeOperation::Scale{pivot:metric("pivotMm")?,factor},a.quality,4)},
                AnalyticMirror=>{let (sin,cos)=angle()?.sin_cos();(ShapeOperation::Mirror{pivot:metric("pivotMm")?,sin,cos},a.quality,4)},
                AnalyticInvert=>(ShapeOperation::Invert,a.quality,1),
                AnalyticOffset=>{let offset=f("offsetMm")?;if !valid(offset){return Err(invalid());}(ShapeOperation::Offset(offset),DistanceQuality::Implicit,1)},
                AnalyticOutline=>(ShapeOperation::Outline(positive("widthMm")?),DistanceQuality::Implicit,2),
                _=>unreachable!("shape operation"),
            };
            let cost=1+a.complexity;let work=extra+a.sample_cost;let depth=1+a.depth;
            if cost>64||depth>16{return Err(error("PT_BUDGET",&path,"analytic expansion or depth limit"));}
            (Geometry::Operation(op,a),cost,work,depth,quality)
        },
        AnalyticUnion|AnalyticIntersection|AnalyticDifference|AnalyticSmoothUnion|AnalyticSmoothIntersection|AnalyticSmoothDifference|AnalyticChamferUnion|AnalyticChamferIntersection|AnalyticChamferDifference=>{let a=shape("a")?;let b=shape("b")?;let cost=1+a.complexity+b.complexity;let smooth=matches!(step.op,AnalyticSmoothUnion|AnalyticSmoothIntersection|AnalyticSmoothDifference|AnalyticChamferUnion|AnalyticChamferIntersection|AnalyticChamferDifference);let k=if smooth{let k=f("blendMm")?;if !valid(k)||k<0. {return Err(invalid());}k}else{0.};let work=(if smooth{8}else{1})+a.sample_cost+b.sample_cost;let depth=1+a.depth.max(b.depth);if cost>64||depth>16{return Err(error("PT_BUDGET",&path,"analytic expansion or depth limit"));}(Geometry::Boolean(step.op,a,b,k),cost,work,depth,DistanceQuality::Implicit)},
        _=>unreachable!("shape planner"),
    };
    if complexity>64||depth>16||sample_cost>MAX_SHAPE_QUERY_COST{return Err(error("PT_BUDGET",&path,"analytic expansion, depth or query work limit"));}
    let value=Arc::new(Shape{geometry,complexity,sample_cost,depth,quality});
    if direct_mask.is_some(){step.op=AnalyticCoverage;step.args.clear();step.args.insert("shape".into(),Arg::Shape(value));return Ok(false);}
    for &slot in &step.slots{shapes.insert(slot,value.clone());}Ok(true)
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn polygon_metric(){assert!((polygon_distance([0.,0.],50.,4,0.)+50./2f32.sqrt()).abs()<1e-5);assert!(polygon_distance([50.,0.],50.,4,0.).abs()<1e-5);assert!((polygon_distance([60.,0.],50.,4,0.)-10.).abs()<1e-5);}
 #[test] fn extended_metric_reference(){
    assert!((chamfer_distance([10.,10.],[10.,10.],4.)-4./2f32.sqrt()).abs()<1e-5);
    assert_eq!(chamfer_distance([0.,0.],[10.,8.],2.),-8.);
    assert_eq!(chamfer_distance([10.,0.],[10.,8.],0.),0.);
    assert_eq!(ellipse_distance([20.,0.],[20.,10.]),0.);assert_eq!(ellipse_distance([0.,10.],[20.,10.]),0.);
    assert_eq!(ellipse_distance([0.,0.],[20.,10.]),-10.);
    let half=std::f32::consts::FRAC_PI_2;
    assert!(arc_centerline_distance([10.,0.],10.,half).abs()<1e-6);
    assert!((arc_centerline_distance([-10.,0.],10.,half)-200f32.sqrt()).abs()<1e-5);
    assert!(sector_distance([5.,0.],10.,half)<0.);assert!(sector_distance([-5.,0.],10.,half)>0.);
    assert_eq!(sector_distance([0.,0.],10.,std::f32::consts::PI),-10.);
 }
 #[test] fn signed_mask(){assert_eq!(distance_mask(-1.,2.),1.);assert_eq!(distance_mask(0.,2.),0.5);assert_eq!(distance_mask(1.,2.),0.);assert_eq!(distance_mask(0.,0.),1.);}
}
