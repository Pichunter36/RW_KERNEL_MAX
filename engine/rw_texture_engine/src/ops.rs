//! Mathematical kernels; the plan is the only caller allowed to construct arguments.
use crate::{contract::{Uniform,error,Result},plan::{Arg,Step,Plan},registry::Op};
mod rng;
mod microstructure;
mod periodic_surface;
mod advanced;
pub(crate) use advanced::filter_field;
pub(crate) fn linear_luminance(rgb:[f32;3])->f32 { advanced::luminance([rgb[0],rgb[1],rgb[2],0.]) }
use rng::{cell_hash,indices,noise};
use std::collections::BTreeMap;
pub(crate) type Pixel=[f32;4];
pub(crate) type Fields=Vec<Option<std::sync::Arc<Vec<Pixel>>>>;
struct Uniforms<'a>(&'a BTreeMap<String,Arg>);
impl<'a> Uniforms<'a>{
    fn get(&self,k:&str)->&Uniform {match &self.0[k]{Arg::Uniform(v)=>v,_=>unreachable!("typed uniform")}}
    fn f(&self,k:&str)->f32 {match self.get(k){Uniform::Float(v)=>*v,_=>unreachable!("typed float")}}
    fn i(&self,k:&str)->i32 {match self.get(k){Uniform::Int(v)=>*v,_=>unreachable!("typed int")}}
    fn vec(&self,k:&str,_n:usize)->Pixel {match self.get(k){Uniform::Vector(v)=>*v,_=>unreachable!("typed vector")}}
    fn custom_points(&self)->[[f32;2];5]{["knot0","knot1","knot2","knot3","knot4"].map(|k|{let v=self.vec(k,2);[v[0],v[1]]})}
    fn cells(&self)->[i32;2]{match self.get("cells"){Uniform::IVec2(v)=>*v,_=>unreachable!("typed ivec2")}}
    fn s(&self,k:&str)->&str{match self.get(k){Uniform::Enum(v)=>v,_=>unreachable!("typed enum")}}
    fn b(&self,k:&str)->bool{match self.get(k){Uniform::Bool(v)=>*v,_=>unreachable!("typed bool")}}
    fn ramp(&self,k:&str)->&[(f32,Pixel)]{match self.get(k){Uniform::Ramp(v)=>v,_=>unreachable!("typed ramp")}}

}
pub(crate) fn validate(op:Op,args:&BTreeMap<String,Arg>,wrap:bool,path:&str)->Result<()> {
    use Op::*;let u=Uniforms(args);let range=|k:&str,a:f32,b:f32|(a..=b).contains(&u.f(k));let count=|k:&str|(1..=4096).contains(&u.i(k));let cells=||u.cells().iter().all(|x|(1..=4096).contains(x));let axis=||matches!(u.s("axis"),"u"|"v");
    let ok=match op {
        PeriodicDistance=>{let p=u.vec("periodMm",2);let s=u.vec("featureSizeMm",2);periodic_surface::valid_shape(u.s("periodicShape"),[p[0],p[1]],[s[0],s[1]])},
        PeriodicRelief=>{let p=u.vec("periodMm",2);let s=u.vec("featureSizeMm",2);periodic_surface::valid_relief(u.s("periodicRelief"),[p[0],p[1]],[s[0],s[1]],u.f("heightMm"))},
        SurfaceMicrostructure=>microstructure::valid_mode(u.s("microMode"))&&axis()&&u.vec("periodMm",2)[..2].iter().all(|p|(0.001..=100000.).contains(p)),
        ProfileCustom=>crate::surface_profile::valid_custom(&u.custom_points())&&matches!(u.s("customInterpolation"),"linear"|"smooth"),
        ProfileRaised|ProfileRecess=>range("bevelWidthMm",0.001,100000.)&&range("heightMm",0.,100000.)&&matches!(u.s("profileMode"),"linear"|"smooth"|"round"),
        ProfileVGroove=>range("widthMm",0.001,100000.)&&range("heightMm",0.,100000.),
        ProfileUGroove|ProfileRim=>range("widthMm",0.001,100000.)&&range("heightMm",0.,100000.)&&range("coreFraction",0.,0.95),
        ProfileCountersink|ProfileStepped=>range("bevelWidthMm",0.001,100000.)&&range("shelfWidthMm",0.,100000.)&&range("innerWidthMm",0.001,100000.)&&range("heightMm",0.,100000.)&&range("stepHeightMm",0.,u.f("heightMm")),
        HeightBlend=>range("opacity",0.,1.),
        HeightFromScalar=>range("amplitudeMm",-100000.,100000.)&&range("baseMm",-100000.,100000.),
        HeightEncode=>crate::HeightRange{min_mm:u.f("minHeightMm"),max_mm:u.f("maxHeightMm")}.valid(),
        InstanceSelect=>(1..=16384).contains(&u.i("instanceId")),
        MaskDistance=>range("threshold",0.,1.),
        MaskDilate|MaskErode|MaskOutline|MaskFeather|MaskInnerEdge|MaskOuterEdge=>range("threshold",0.,1.)&&range("distanceMm",0.,100000.),
        SdfOffset=>range("offsetMm",-100000.,100000.),
        SdfOutline=>range("widthMm",0.,100000.)&&u.f("widthMm")>0.,
        SdfMask=>range("featherMm",0.,100000.),
        MaskRange=>u.f("low")<=u.f("high"),
        MaskBlend=>range("opacity",0.,1.),
        MaskConstant=>range("value",0.,1.),
        MaskThreshold=>range("threshold",0.,1.),
        CoordTransform=>u.vec("scale",2)[..2].iter().all(|x|*x>0.),
        PatternChecker=>u.cells().iter().all(|x|(2..=4096).contains(x)&&(!wrap||x%2==0)),
        PatternStripe=>count("count")&&range("duty",0.,1.)&&axis(),
        PatternGrid=>cells()&&range("lineFraction",0.,1.),
        PatternGradient=>axis()&&matches!(u.s("mode"),"linear"|"saw"|"triangle"),
        PatternBrick=>count("columns")&&count("rows")&&range("mortar",0.,0.95)&&(!wrap||!u.b("stagger")||u.i("rows")%2==0),
        PatternDot=>cells()&&range("radius",0.,0.5),
        NoiseValue=>cells(),NoiseFbm=>{let n=u.i("octaves");let l=u.i("lacunarity");cells()&&(1..=8).contains(&n)&&(2..=4).contains(&l)&&range("gain",0.,1.)&&u.cells().iter().all(|c|i64::from(*c)*i64::from(l).pow((n-1) as u32)<=4096)},
        MathClamp=>u.f("low")<=u.f("high"),MathSmoothstep=>u.f("low")<u.f("high"),MathRemap=>u.f("inMin")<u.f("inMax"),
        NormalFromHeight=>u.f("amplitudeMm")>=0.&&matches!(u.s("boundary"),"wrap"|"clamp")&&(!wrap||u.s("boundary")=="wrap"),
        ImageSampleColor|ImageSampleData|ImageSampleScalar|ImageSampleNormal=>matches!(u.s("interpolation"),"nearest"|"bilinear")&&valid_boundary(&u,wrap)&&matches!(args.get("image"),Some(Arg::Image(im)) if im.compatible(op,if op==ImageSampleScalar{Some(u.s("channel"))}else{None})),
        FieldResampleFloat|FieldResampleColor3|FieldResampleColor4=>matches!(u.s("interpolation"),"nearest"|"bilinear")&&valid_boundary(&u,wrap),
        NoiseWorley=>u.cells().iter().all(|x|(2..=4096).contains(x))&&range("jitter",0.,1.),
        NoiseGradient=>cells(),
        ColorSaturation=>range("amount",0.,4.),ColorGamma=>u.f("gamma")>0.&&u.f("gamma").recip().is_finite(),
        FilterBlur|FilterBlurColor=>range("sigmaPx",0.,32.)&&valid_boundary(&u,wrap),
        FilterDilate|FilterErode=>(0..=64).contains(&u.i("radiusPx"))&&valid_boundary(&u,wrap),
        FilterLevels=>u.f("black")<u.f("white")&&(u.f("white")-u.f("black")).is_finite()&&u.f("gamma")>0.&&u.f("gamma").recip().is_finite(),
        FilterCurves|ColorCurves=>["y0","y1","y2","y3","y4"].iter().all(|k|range(k,0.,1.)),
        MathBlend|ColorBlend=>range("opacity",0.,1.)&&matches!(u.s("blendMode"),"mix"|"multiply"|"screen"|"add"|"subtract"|"min"|"max"),
        NormalStrength=>range("strength",0.,4.),
        _=>true,
    };if !ok{return Err(error("PT_RANGE",path,"operator constraint or periodicity violation"));}Ok(())
}
/// Effective root tile, not the module fixture. Reject incompatible Wrap rather than resize the lattice.
pub(crate) fn validate_metric(op:Op,args:&BTreeMap<String,Arg>,tile:[f64;2],wrap:bool,path:&str)->Result<()> {
    if op==Op::SurfaceMicrostructure {let u=Uniforms(args);let p=u.vec("periodMm",2);let tile=if u.s("axis")=="v"{[tile[1],tile[0]]}else{tile};if microstructure::cell_counts(tile.map(|v|v as f32),[p[0],p[1]],wrap).is_none(){return Err(error("PT_RANGE",path,"metric microstructure requires bounded periods and integer repeats for Wrap"));}}
    if matches!(op,Op::PeriodicDistance|Op::PeriodicRelief){let u=Uniforms(args);let p=u.vec("periodMm",2);if microstructure::cell_counts(tile.map(|v|v as f32),[p[0],p[1]],wrap).is_none(){return Err(error("PT_RANGE",path,"periodic surface requires integer physical repeat cells for Wrap"));}}
    Ok(())
}
fn valid_boundary(u:&Uniforms<'_>,wrap:bool)->bool{matches!(u.s("boundary"),"wrap"|"clamp")&&(!wrap||u.s("boundary")=="wrap")}
/// Dispatch is independent of temporary memory: global normalization uses
/// two passes over the input and allocates only the result field.
pub(crate) fn whole_field(op:Op)->bool{op==Op::FilterNormalize||scratch_fields(op)>0}
pub(crate) fn scratch_fields(op:Op)->u64{if crate::surface_distance::is_distance_op(op){1}else if matches!(op,Op::FilterBlur|Op::FilterBlurColor|Op::FilterDilate|Op::FilterErode){1}else{0}}
pub(crate) fn cost(op:Op,args:&BTreeMap<String,Arg>)->u64{let u=Uniforms(args);match op{Op::PeriodicDistance=>4096,Op::PeriodicRelief=>512,Op::SurfaceMicrostructure=>2048,Op::SdfRedistance|Op::MaskDistance|Op::MaskDilate|Op::MaskErode|Op::MaskOutline|Op::MaskFeather|Op::MaskInnerEdge|Op::MaskOuterEdge=>768,Op::ArrayInstanceData=>match &args["shape"]{Arg::Shape(s)=>32*s.sample_cost+64,_=>unreachable!("lowered array")},Op::AnalyticCoverage|Op::AnalyticDistance=>match &args["shape"]{Arg::Shape(s)=>if op==Op::AnalyticCoverage {64*s.sample_cost} else {16*s.sample_cost},_=>unreachable!("lowered shape")},Op::NoiseFbm=>1024*Uniforms(args).i("octaves") as u64,Op::NoiseValue=>1024,Op::PatternBrick=>256,Op::ColorRamp=>128,Op::NormalFromHeight|Op::HeightNormal=>32,Op::ProfileRaised|Op::ProfileRecess|Op::ProfileVGroove|Op::ProfileUGroove|Op::ProfileRim|Op::ProfileCountersink|Op::ProfileStepped|Op::ProfileCustom=>128,Op::NoiseWorley=>49*2*256+256+49*32,Op::NoiseGradient=>1152,Op::ImageSampleColor|Op::ImageSampleData|Op::ImageSampleScalar|Op::ImageSampleNormal=>256,Op::FieldResampleFloat|Op::FieldResampleColor3=>128,Op::FieldResampleColor4=>256,Op::ColorOver|Op::FilterNormalize=>64,Op::FilterBlur|Op::FilterBlurColor=>64*(2*(3.*u.f("sigmaPx")).ceil() as u64+1),Op::FilterDilate|Op::FilterErode=>16*(2*u.i("radiusPx") as u64+1),_=>16}}
fn scalar(x:f32)->Pixel{[x,0.,0.,0.]}
fn xy(x:f32,y:f32)->Pixel{[x,y,0.,0.]}
fn xyz(x:f32,y:f32,z:f32)->Pixel{[x,y,z,0.]}
fn frac(x:f32)->f32{x-x.floor()}
fn cell_fraction(x:f32)->Result<f32>{lattice(x)?;Ok(frac(x))}
fn mix(a:f32,b:f32,t:f32)->f32{a+(b-a)*t}
fn smooth(lo:f32,hi:f32,x:f32)->f32{let t=((x-lo)/(hi-lo)).clamp(0.,1.);t*t*(3.-2.*t)}
fn bit(b:bool)->f32{if b{1.}else{0.}}
fn lattice(x:f32)->Result<i32>{let a=x.floor() as f64;if a>=i32::MIN as f64&&a<i32::MAX as f64{Ok(a as i32)}else{Err(error("PT_RANGE","/nodes","lattice index outside i32 range"))}}
fn boundary(x:i64,n:usize,wrap:bool)->usize{if wrap{x.rem_euclid(n as i64) as usize}else{x.clamp(0,n as i64-1) as usize}}
fn checked_pixel(p:Pixel)->Result<Pixel>{if p.iter().all(|v|v.is_finite()){Ok(p)}else{Err(error("PT_NONFINITE","/nodes","nonfinite field sample"))}}
/// Point/neighbor kernel. Returned values follow the registry's exact port ordering.
pub(crate) fn pixel(step:&Step,plan:&Plan,fields:&Fields,x:usize,y:usize)->Result<(Pixel,Option<Pixel>,Option<Pixel>)>{
    use Op::*;let u=Uniforms(&step.args);let ix=y*plan.width+x;
    let f=|k:&str|match step.args.get(k).unwrap(){Arg::Field(n)=>fields[*n].as_ref().unwrap()[ix],_=>unreachable!("typed field")};
    let a=|k:&str|f(k)[0];let uv=||f("uv");let mut second=None;let mut third=None;
    let out=match step.op{
        MaskCircle|MaskRectangle|MaskRoundedRect|MaskPolygon|MaskSlot|MaskRing|MaskChamferedRect|MaskEllipse|MaskLine|MaskArc|MaskSector|SdfRedistance|MaskDistance|MaskDilate|MaskErode|MaskOutline|MaskFeather|MaskInnerEdge|MaskOuterEdge=>unreachable!("lowered or whole field surface operator"),
        AnalyticCircle|AnalyticRectangle|AnalyticRoundedRect|AnalyticPolygon|AnalyticSlot|AnalyticRing|AnalyticChamferedRect|AnalyticEllipse|AnalyticLine|AnalyticArc|AnalyticSector|AnalyticUnion|AnalyticIntersection|AnalyticDifference|AnalyticTranslate|AnalyticRotate|AnalyticScale|AnalyticMirror|AnalyticOffset|AnalyticOutline|AnalyticSmoothUnion|AnalyticSmoothIntersection|AnalyticSmoothDifference|AnalyticInvert|AnalyticChamferUnion|AnalyticChamferIntersection|AnalyticChamferDifference|AnalyticLinearArray|AnalyticRectangularArray|AnalyticRadialArray|AnalyticStaggeredArray|AnalyticConcentricArray|AnalyticMirrorArray|AnalyticBorderArray|AnalyticCornerArray|AnalyticScatterArray|AnalyticPathArray|InstanceSuppress|InstancesToShape=>unreachable!("lowered analytic node"),
        ProfileRaised|ProfileRecess=>{let h=u.f("heightMm")*if step.op==ProfileRecess{-1.}else{1.};let (height,feature,edge)=crate::surface_profile::profile(a("sdf"),u.f("bevelWidthMm"),h,u.s("profileMode"));second=Some(scalar(feature));third=Some(scalar(edge));scalar(height)},
        ProfileVGroove|ProfileUGroove|ProfileRim=>{
            let core=if step.op==ProfileVGroove{0.}else{u.f("coreFraction")};
            let sign=if step.op==ProfileRim{1.}else{-1.};
            let (height,feature,edge)=crate::surface_profile::band(a("sdf"),u.f("widthMm"),core,sign*u.f("heightMm"),step.op!=ProfileVGroove);
            second=Some(scalar(feature));third=Some(scalar(edge));scalar(height)
        },
        ProfileCountersink|ProfileStepped=>{
            let sign=if step.op==ProfileCountersink{-1.}else{1.};
            let (height,feature,edge)=crate::surface_profile::tiered(a("sdf"),u.f("bevelWidthMm"),u.f("shelfWidthMm"),u.f("innerWidthMm"),sign*u.f("stepHeightMm"),sign*u.f("heightMm"));
            second=Some(scalar(feature));third=Some(scalar(edge));scalar(height)
        },
        HeightMin=>scalar(a("a").min(a("b"))),
        HeightMax=>scalar(a("a").max(a("b"))),
        HeightBlend=>{let t=a("mask")*u.f("opacity");scalar(a("a")*(1.-t)+a("b")*t)},
        ProfileCustom=>{let (height,feature,edge)=crate::surface_profile::custom(a("sdf"),&u.custom_points(),u.s("customInterpolation")=="smooth");second=Some(scalar(feature));third=Some(scalar(edge));scalar(height)},
        HeightFromScalar=>scalar(a("source")*u.f("amplitudeMm")+u.f("baseMm")),
        HeightAdd=>scalar(a("a")+a("b")),
        HeightEncode=>scalar(crate::surface_profile::encode(a("height"),u.f("minHeightMm"),u.f("maxHeightMm"))),
        InstanceSelect=>scalar(bit(a("id")==u.i("instanceId") as f32)),
        InstanceVisualize=>{let id=a("id") as u32;scalar(if id==0{0.}else{0.2+0.8*crate::surface_array::instance_random(0,id,0x49445649)})},
        ArrayInstanceData=>{let Arg::Shape(shape)=&step.args["shape"] else{unreachable!("lowered array")};let (key,random,uv)=shape.instance_data(x,y,plan.width,plan.height,plan.tile,plan.seed,u.i("seedOffset"));second=Some(scalar(random));third=Some(xy(uv[0],uv[1]));scalar(key)},
        AnalyticCoverage=>{let Arg::Shape(shape)=&step.args["shape"] else{unreachable!("lowered shape")};scalar(shape.coverage(x,y,plan.width,plan.height,plan.tile))},
        AnalyticDistance=>{let Arg::Shape(shape)=&step.args["shape"] else{unreachable!("lowered shape")};scalar(shape.sample_distance(x,y,plan.width,plan.height,plan.tile))},
        SdfOffset=>scalar(a("sdf")-u.f("offsetMm")),
        SdfOutline=>scalar(a("sdf").abs()-u.f("widthMm")*0.5),
        SdfMask=>scalar(crate::surface_shape::distance_mask(a("sdf"),u.f("featherMm"))),
        MaskToScalar=>scalar(a("mask")),
        MaskConstant=>scalar(u.f("value")),
        MaskFromScalar=>scalar(a("source").clamp(0.,1.)),
        MaskThreshold=>scalar(bit(a("source")>=u.f("threshold"))),
        MaskRange=>scalar(crate::surface_mask::range(a("source"),u.f("low"),u.f("high"))),
        MaskBlend=>scalar(crate::surface_mask::blend(a("a"),a("b"),a("mask"),u.f("opacity"))),
        MaskInvert=>scalar(crate::surface_mask::invert(a("mask"))),
        MaskUnion|MaskIntersection|MaskDifference|MaskXor|MaskMultiply|MaskAdd=>scalar(crate::surface_mask::binary(step.op,a("a"),a("b"))),
        MaskColorize=>{let t=a("mask");let bg=u.vec("background",3);let fg=u.vec("foreground",3);xyz(mix(bg[0],fg[0],t),mix(bg[1],fg[1],t),mix(bg[2],fg[2],t))},
        PeriodicDistance=>{let p=u.vec("periodMm",2);let s=u.vec("featureSizeMm",2);scalar(periodic_surface::sample_distance(u.s("periodicShape"),[p[0],p[1]],[s[0],s[1]],plan.tile,[plan.width,plan.height],[x,y],plan.wrap))},
        PeriodicRelief=>{let p=u.vec("periodMm",2);let s=u.vec("featureSizeMm",2);let (h,f,o)=periodic_surface::sample_relief(u.s("periodicRelief"),[p[0],p[1]],[s[0],s[1]],u.f("heightMm"),plan.tile,[plan.width,plan.height],[x,y],plan.wrap);second=Some(scalar(f));third=Some(scalar(o));scalar(h)},
        SurfaceMicrostructure=>{let p=u.vec("periodMm",2);let (tile,res,at)=if u.s("axis")=="v"{([plan.tile[1],plan.tile[0]],[plan.height,plan.width],[y,x])}else{(plan.tile,[plan.width,plan.height],[x,y])};scalar(microstructure::sample(u.s("microMode"),[p[0],p[1]],tile,res,at,plan.wrap,plan.seed,u.i("seedOffset")))},
        CoordUv=>xy((x as f32+0.5)/plan.width as f32,(y as f32+0.5)/plan.height as f32),
        CoordTransform=>{let v=uv();let p=u.vec("pivot",2);let s=u.vec("scale",2);let o=u.vec("offset",2);let (sin,cos)=u.f("rotationRad").sin_cos();let a=(v[0]-p[0])*s[0];let b=(v[1]-p[1])*s[1];xy(p[0]+cos*a-sin*b+o[0],p[1]+sin*a+cos*b+o[1])},
        CoordWrap=>{let v=uv();xy(frac(v[0]),frac(v[1]))},CoordSplit=>{let v=uv();second=Some(scalar(v[1]));scalar(v[0])},CoordCombine=>xy(a("u"),a("v")),
        FieldConstantFloat=>scalar(u.f("value")),FieldConstantVec2=>u.vec("value",2),FieldConstantVec3|FieldConstantColor3=>u.vec("value",3),FieldConstantColor4=>u.vec("value",4),
        PatternChecker=>{let v=uv();let c=u.cells();let x=lattice(v[0]*c[0] as f32)?;let y=lattice(v[1]*c[1] as f32)?;scalar(((i64::from(x)+i64::from(y)).rem_euclid(2)) as f32)},
        PatternStripe=>{let v=uv()[if u.s("axis")=="u"{0}else{1}];scalar(bit(cell_fraction(v*u.i("count") as f32)?<u.f("duty")))},
        PatternGrid=>{let v=uv();let c=u.cells();let a=cell_fraction(v[0]*c[0] as f32)?;let b=cell_fraction(v[1]*c[1] as f32)?;scalar(bit(a.min(1.-a).min(b.min(1.-b))<u.f("lineFraction")*0.5))},
        PatternGradient=>{let v=uv()[if u.s("axis")=="u"{0}else{1}];scalar(match u.s("mode"){"linear"=>v.clamp(0.,1.),"saw"=>frac(v),_=>1.-(2.*frac(v)-1.).abs()})},
        PatternBrick=>{let v=uv();let c=[u.i("columns"),u.i("rows")];let qy=v[1]*c[1] as f32;let row=lattice(qy)?;let qx=v[0]*c[0] as f32+if u.b("stagger"){0.5*row.rem_euclid(2) as f32}else{0.};let col=lattice(qx)?;let [cx,cy]=indices(col,row,c,plan.wrap);second=Some(scalar(cell_hash(&step.id,plan.seed,0,0,cx,cy,0)));let lo=u.f("mortar")*0.5;let hi=1.-lo;let a=frac(qx);let b=frac(qy);scalar(bit(a>=lo&&a<hi&&b>=lo&&b<hi))},
        PatternDot=>{let v=uv();let c=u.cells();let a=cell_fraction(v[0]*c[0] as f32)?-0.5;let b=cell_fraction(v[1]*c[1] as f32)?-0.5;scalar(bit(a.hypot(b)<u.f("radius")))},
        NoiseValue=>scalar(noise(&step.id,plan.seed,u.i("seedOffset"),0,uv(),u.cells(),plan.wrap)?),
        NoiseFbm=>{let mut c=u.cells();let mut weight=1.;let mut total=0.;let mut sum=0.;for o in 0..u.i("octaves"){total+=weight*noise(&step.id,plan.seed,u.i("seedOffset"),o as u32,uv(),c,plan.wrap)?;sum+=weight;weight*=u.f("gain");c=c.map(|x|x*u.i("lacunarity"));}scalar(total/sum)},
        MathAdd=>scalar(a("a")+a("b")),MathSubtract=>scalar(a("a")-a("b")),MathMultiply=>scalar(a("a")*a("b")),MathDivide=>{let b=a("b");if b==0.{return Err(error("PT_RANGE","/nodes","divide by zero"));}scalar(a("a")/b)},MathMin=>scalar(a("a").min(a("b"))),MathMax=>scalar(a("a").max(a("b"))),MathAbs=>scalar(a("x").abs()),MathOneMinus=>scalar(1.-a("x")),MathScaleBias=>scalar(a("x")*u.f("scale")+u.f("bias")),MathClamp=>scalar(a("x").clamp(u.f("low"),u.f("high"))),MathMix=>scalar(mix(a("a"),a("b"),a("t").clamp(0.,1.))),MathRemap=>{let mut t=(a("x")-u.f("inMin"))/(u.f("inMax")-u.f("inMin"));if u.b("clamp"){t=t.clamp(0.,1.);}scalar(mix(u.f("outMin"),u.f("outMax"),t))},MathSmoothstep=>scalar(smooth(u.f("low"),u.f("high"),a("x"))),MathThreshold=>scalar(bit(a("x")>=u.f("threshold"))),
        ColorMix=>{let a=f("a");let b=f("b");let t=f("t")[0].clamp(0.,1.);xyz(mix(a[0],b[0],t),mix(a[1],b[1],t),mix(a[2],b[2],t))},
        ColorRamp=>{let x=a("x");let stops=u.ramp("stops");let stop=|i:usize|stops[i];let(mut p,mut c)=stop(0);let mut out=c;for i in 1..stops.len(){let(q,d)=stop(i);if x<=q{let t=((x-p)/(q-p)).clamp(0.,1.);out=xyz(mix(c[0],d[0],t),mix(c[1],d[1],t),mix(c[2],d[2],t));break;}out=d;p=q;c=d;}out},
        NormalFlat=>xyz(0.,0.,1.),NormalFromHeight|HeightNormal=>{let Arg::Field(slot)=&step.args["height"] else{unreachable!()};let h=fields[*slot].as_ref().unwrap();let physical=step.op==HeightNormal;let wrap=if physical{plan.wrap}else{u.s("boundary")=="wrap"};let amplitude=if physical{1.}else{u.f("amplitudeMm")};let sample=|x,y|h[boundary(y,plan.height,wrap)*plan.width+boundary(x,plan.width,wrap)][0]*amplitude;let x=x as i64;let y=y as i64;let dx=(sample(x+1,y)-sample(x-1,y))/(2.*plan.tile[0]/plan.width as f32);let dy=(sample(x,y+1)-sample(x,y-1))/(2.*plan.tile[1]/plan.height as f32);if !dx.is_finite()||!dy.is_finite(){return Err(error("PT_NONFINITE","/nodes","height gradient overflow"));}let n=dx.hypot(dy).hypot(1.);if !n.is_finite(){return Err(error("PT_NONFINITE","/nodes","normal length overflow"));}xyz(-dx/n,-dy/n,1./n)},
        ImageSampleColor|ImageSampleData|ImageSampleScalar|ImageSampleNormal=>{let Arg::Image(im)=&step.args["image"] else{unreachable!("typed image")};im.sample(step.op,if step.op==ImageSampleScalar{Some(u.s("channel"))}else{None},uv(),u.s("interpolation")=="bilinear",u.s("boundary")=="wrap")?},
        FieldResampleFloat|FieldResampleColor3|FieldResampleColor4=>{let Arg::Field(slot)=&step.args["source"] else{unreachable!()};advanced::resample(fields[*slot].as_ref().unwrap(),plan,uv(),u.s("interpolation")=="bilinear",u.s("boundary")=="wrap",step.op==FieldResampleColor4)?},
        NoiseWorley=>{let [d1,d2,id]=advanced::worley(&step.id,plan.seed,u.i("seedOffset"),uv(),u.cells(),plan.wrap,u.f("jitter"))?;second=Some(scalar(d2));third=Some(scalar(id));scalar(d1)},
        NoiseGradient=>scalar(advanced::gradient(&step.id,plan.seed,u.i("seedOffset"),uv(),u.cells(),plan.wrap)?),
        MathPow=>{let x=a("a");let y=a("b");if (x==0.&&y<=0.)||(x<0.&&y.fract()!=0.){return Err(error("PT_RANGE","/nodes","undefined real power"));}scalar(x.powf(y))},MathNegate=>scalar(-a("x")),MathFract=>scalar(frac(a("x"))),MathFloor=>scalar(a("x").floor()),MathSqrt=>{let x=a("x");if x<0.{return Err(error("PT_RANGE","/nodes","negative square root"));}scalar(x.sqrt())},
        VectorAdd2=>{let v=f("a");let w=f("b");xy(v[0]+w[0],v[1]+w[1])},VectorScale2=>{let v=f("v");let k=u.f("scale");xy(v[0]*k,v[1]*k)},VectorLength2=>{let v=f("v");scalar(v[0].hypot(v[1]))},
        ColorMultiply=>{let v=f("a");let w=f("b");xyz(v[0]*w[0],v[1]*w[1],v[2]*w[2])},ColorScaleBias=>{let v=f("color");let k=u.f("scale");let b=u.f("bias");xyz(v[0]*k+b,v[1]*k+b,v[2]*k+b)},
        ColorLuminance=>scalar(advanced::luminance(f("color"))),ColorSaturation=>{let v=f("color");let l=advanced::luminance(v);let k=u.f("amount");xyz(mix(l,v[0],k),mix(l,v[1],k),mix(l,v[2],k))},
        ColorGamma=>{let v=f("color");let p=u.f("gamma").recip();if v[..3].iter().any(|x|*x<0.){return Err(error("PT_RANGE","/nodes","negative color gamma input"));}xyz(v[0].powf(p),v[1].powf(p),v[2].powf(p))},
        ChannelSplitRGB|ChannelSplitData=>{let v=f(if step.op==ChannelSplitRGB{"color"}else{"data"});second=Some(scalar(v[1]));third=Some(scalar(v[2]));scalar(v[0])},
        ChannelCombineRGB|ChannelPackData=>xyz(a("r"),a("g"),a("b")),
        ChannelWithAlpha=>{let rgb=f("rgb");let p=[rgb[0],rgb[1],rgb[2],a("alpha")];advanced::validate_rgba(p)?;p},
        ChannelSplitRGBA=>{let p=f("rgba");advanced::validate_rgba(p)?;second=Some(scalar(p[3]));xyz(p[0],p[1],p[2])},
        ColorOver=>advanced::source_over(f("foreground"),f("background"))?,
        WarpDisplace=>{let v=uv();let d=f("displacement");let k=u.f("strength");xy(v[0]+d[0]*k,v[1]+d[1]*k)},
        FilterCurves|ColorCurves=>{let v=f("source");let ys=["y0","y1","y2","y3","y4"].map(|k|f64::from(u.f(k)));let curve=|x:f32|crate::image_edit::tone_curve(f64::from(x),ys) as f32;if step.op==FilterCurves{scalar(curve(v[0]))}else{xyz(curve(v[0]),curve(v[1]),curve(v[2]))}},
        MathBlend|ColorBlend=>{let va=f("a");let vb=f("b");let t=a("mask").clamp(0.,1.)*u.f("opacity");let blend=|a:f32,b:f32|{let v=match u.s("blendMode"){"multiply"=>a*b,"screen"=>1.-(1.-a)*(1.-b),"add"=>a+b,"subtract"=>a-b,"min"=>a.min(b),"max"=>a.max(b),_=>b};mix(a,v,t)};if step.op==MathBlend{scalar(blend(va[0],vb[0]))}else{xyz(blend(va[0],vb[0]),blend(va[1],vb[1]),blend(va[2],vb[2]))}},
        FilterLevels=>{let t=((a("source")-u.f("black"))/(u.f("white")-u.f("black"))).clamp(0.,1.).powf(u.f("gamma").recip());scalar(mix(u.f("outLow"),u.f("outHigh"),t))},
        NormalStrength=>{let n=f("normal");let k=u.f("strength");advanced::normalize(xyz(n[0]*k,n[1]*k,n[2]))?},NormalFlipGreen=>{let n=f("normal");xyz(n[0],-n[1],n[2])},
        NormalCombine=>normal_combine(f("base"),f("detail"))?,
        FilterBlur|FilterBlurColor|FilterDilate|FilterErode|FilterNormalize=>unreachable!("whole field kernel"),
    };
    Ok((checked_pixel(out)?,second.map(checked_pixel).transpose()?,third.map(checked_pixel).transpose()?))
}

// The Generator and Material IR reference share one RNM point kernel.
fn normal_combine(b: Pixel, d: Pixel) -> Result<Pixel> {
    let t=xyz(b[0],b[1],b[2]+1.);
    let u=xyz(-d[0],-d[1],d[2]);
    if t[2]<=1e-6 {return Err(error("PT_RANGE","/nodes","RNM singular base"));}
    let k=(t[0]*u[0]+t[1]*u[1]+t[2]*u[2])/t[2];
    advanced::normalize(xyz(t[0]*k-u[0],t[1]*k-u[1],t[2]*k-u[2]))
}

/// Checked point adapter, not a frame conversion or new operator.
pub fn evaluate_normal_combine_point(base:[f32;3],detail:[f32;3])->Result<[f32;3]> {
    let unit=|v:[f32;3]| v.iter().all(|x|x.is_finite()) &&
        (v[0].hypot(v[1]).hypot(v[2])-1.).abs()<=1e-5;
    if !unit(base)||!unit(detail) {return Err(error("PT_RANGE","/normal","expected unit signed normals"));}
    // A neutral detail is an exact identity for an already admitted unit vector.
    // The singular base is rejected even on a neutral detail, consistently with RNM.
    if base[2]+1.0<=1e-6 {return Err(error("PT_RANGE","/normal","RNM singular base"));}
    if detail==[0.0,0.0,1.0] {return Ok(base);}
    if base==[0.0,0.0,1.0] {return Ok(detail);}
    let v=normal_combine(xyz(base[0],base[1],base[2]),xyz(detail[0],detail[1],detail[2]))?;
    Ok([v[0],v[1],v[2]])
}
