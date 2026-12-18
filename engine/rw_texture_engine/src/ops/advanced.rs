//! PT.1B reference kernels. Only validated plans enter this module.
use super::{boundary, checked_pixel, frac, lattice, mix, scalar, xyz, Fields, Pixel, Uniforms};
use super::rng::{cell_hash, indices};
use crate::{contract::{error, Result}, plan::{Arg, Plan, Step}, registry::Op};

pub(super) fn luminance(v: Pixel) -> f32 { v[0]*0.2126 + v[1]*0.7152 + v[2]*0.0722 }
pub(super) fn normalize(v: Pixel) -> Result<Pixel> {
    let n = v[0].hypot(v[1]).hypot(v[2]);
    if !n.is_finite() || n <= 1e-6 { return Err(error("PT_RANGE", "/nodes", "degenerate normal")); }
    Ok(xyz(v[0]/n, v[1]/n, v[2]/n))
}

/// Straight alpha has a hard coverage domain even for intermediate fields.
/// RGB remains linear and is not clipped here; encoding owns its RGB range.
pub(super) fn validate_rgba(p:Pixel)->Result<()> {
    checked_pixel(p)?;
    if !(0.0..=1.0).contains(&p[3]) {return Err(error("PT_RANGE","/nodes","RGBA alpha outside [0,1]"));}
    Ok(())
}
fn premultiply(p:Pixel)->Result<[f64;4]> {
    validate_rgba(p)?;
    let a=f64::from(p[3]);
    Ok([f64::from(p[0])*a,f64::from(p[1])*a,f64::from(p[2])*a,a])
}
fn straight(p:[f64;4])->Result<Pixel> {
    // Zero alpha has no visible color. Canonicalize it only for compositing
    // and sampling, never for a plain combine/split of authored straight RGBA.
    if !p.iter().all(|v|v.is_finite())||!(0.0..=1.0).contains(&p[3]){return Err(error("PT_RANGE","/nodes","invalid premultiplied RGBA"));}
    if p[3]==0.0 {return Ok([0.;4]);}
    let a=p[3] as f32;
    if a==0.0{return Ok([0.;4]);} // no representable coverage in FP32
    checked_pixel([(p[0]/p[3]) as f32,(p[1]/p[3]) as f32,(p[2]/p[3]) as f32,a])
}
pub(super) fn source_over(fg:Pixel,bg:Pixel)->Result<Pixel> {
    let f=premultiply(fg)?;let b=premultiply(bg)?;
    straight(std::array::from_fn(|k|f[k]+b[k]*(1.0-f[3])))
}
pub(super) fn resample(src: &[Pixel], plan: &Plan, uv: Pixel, bilinear: bool, wrap: bool, rgba:bool) -> Result<Pixel> {
    let q = [uv[0]*plan.width as f32-0.5, uv[1]*plan.height as f32-0.5];
    let at = |x:i64,y:i64| src[boundary(y,plan.height,wrap)*plan.width+boundary(x,plan.width,wrap)];
    if !bilinear {
        let p=at(i64::from(lattice(q[0]+0.5)?),i64::from(lattice(q[1]+0.5)?));
        if rgba{validate_rgba(p)?;if p[3]==0.0{return Ok([0.;4]);}}
        return Ok(p);
    }
    let x = i64::from(lattice(q[0])?); let y = i64::from(lattice(q[1])?);
    let tx=frac(q[0]); let ty=frac(q[1]);
    let a=at(x,y); let b=at(x+1,y); let c=at(x,y+1); let d=at(x+1,y+1);
    if rgba {
        let a=premultiply(a)?;let b=premultiply(b)?;let c=premultiply(c)?;let d=premultiply(d)?;
        let tx=f64::from(tx);let ty=f64::from(ty);
        let lerp=|a:f64,b:f64,t:f64|a+(b-a)*t;
        return straight(std::array::from_fn(|k|lerp(lerp(a[k],b[k],tx),lerp(c[k],d[k],tx),ty)));
    }
    Ok(std::array::from_fn(|k|mix(mix(a[k],b[k],tx),mix(c[k],d[k],tx),ty)))
}

pub(super) fn worley(id:&str,seed:u32,offset:i32,uv:Pixel,c:[i32;2],wrap:bool,jitter:f32)->Result<[f32;3]> {
    let q=[uv[0]*c[0] as f32,uv[1]*c[1] as f32];let x=lattice(q[0])?;let y=lattice(q[1])?;
    let pos=[frac(q[0]),frac(q[1])];
    let mut first=(f32::INFINITY,[0,0]);let mut second=(f32::INFINITY,[0,0]);
    // Lexicographic unwrapped tie break, wrapped feature hash. Guard offset overflow.
    for dx in -3i32..=3 { for dy in -3i32..=3 {
        let ix=x.checked_add(dx).ok_or_else(||error("PT_RANGE","/nodes","Worley lattice overflow"))?;
        let iy=y.checked_add(dy).ok_or_else(||error("PT_RANGE","/nodes","Worley lattice overflow"))?;
        let [a,b]=indices(ix,iy,c,wrap);
        let fx=0.5+jitter*(cell_hash(id,seed,offset,0,a,b,0)-0.5);
        let fy=0.5+jitter*(cell_hash(id,seed,offset,0,a,b,1)-0.5);
        let d=(dx as f32+fx-pos[0]).hypot(dy as f32+fy-pos[1]); let key=[ix,iy];
        if d<first.0 || (d==first.0 && key<first.1) {second=first;first=(d,key);}
        else if d<second.0 || (d==second.0 && key<second.1) {second=(d,key);}
    }}
    let [a,b]=indices(first.1[0],first.1[1],c,wrap);
    Ok([first.0,second.0,cell_hash(id,seed,offset,0,a,b,2)])
}

pub(super) fn gradient(id:&str,seed:u32,offset:i32,uv:Pixel,c:[i32;2],wrap:bool)->Result<f32> {
    const D:f32=std::f32::consts::FRAC_1_SQRT_2;
    const DIRECTIONS:[[f32;2];8]=[[1.,0.],[D,D],[0.,1.],[-D,D],[-1.,0.],[-D,-D],[0.,-1.],[D,-D]];
    let q=[uv[0]*c[0] as f32,uv[1]*c[1] as f32];let x=lattice(q[0])?;let y=lattice(q[1])?;
    let p=[frac(q[0]),frac(q[1])];
    let dot=|dx:i32,dy:i32|{let [a,b]=indices(x+dx,y+dy,c,wrap);let v=DIRECTIONS[(8.*cell_hash(id,seed,offset,0,a,b,0)) as usize];v[0]*(p[0]-dx as f32)+v[1]*(p[1]-dy as f32)};
    let fade=|t:f32|t*t*t*(t*(t*6.-15.)+10.);
    Ok(mix(mix(dot(0,0),dot(1,0),fade(p[0])),mix(dot(0,1),dot(1,1),fade(p[0])),fade(p[1])))
}

/// Global extrema over the complete admitted bake lattice, never a per-row
/// or per-work-tile stretch. FP64 subtraction handles the whole finite FP32
/// range, including opposite-sign extrema and subnormal intervals.
fn normalize_field(source:&[Pixel],width:usize,cancelled:&mut impl FnMut()->bool)->Result<Vec<Pixel>> {
    if width==0||source.is_empty()||source.len()%width!=0{return Err(error("PT_SCHEMA","/nodes","invalid normalization lattice"));}
    let mut lo=f64::INFINITY;let mut hi=f64::NEG_INFINITY;
    for row in source.chunks_exact(width){
        if cancelled(){return Err(error("PT_CANCELLED","/bake","generation cancelled"));}
        for p in row{let v=f64::from(p[0]);if !v.is_finite(){return Err(error("PT_NONFINITE","/nodes","nonfinite normalization source"));}lo=lo.min(v);hi=hi.max(v);}
    }
    let span=hi-lo;
    let mut result=Vec::new();result.try_reserve_exact(source.len()).map_err(|_|error("PT_BUDGET","/bake","normalization allocation failed"))?;
    for row in source.chunks_exact(width){
        if cancelled(){return Err(error("PT_CANCELLED","/bake","generation cancelled"));}
        for p in row{let v=if span==0.0{0.0}else{((f64::from(p[0])-lo)/span) as f32};result.push(scalar(v));}
    }
    Ok(result)
}

/// Separable Gaussian or square max/min. At most one intermediate full field
/// plus the result, explicitly charged by the planner. Cancellation each row.
pub(crate) fn filter_field(step:&Step,plan:&Plan,fields:&Fields,cancelled:&mut impl FnMut()->bool)->Result<Vec<Pixel>> {
    if crate::surface_distance::is_distance_op(step.op){return crate::surface_distance::evaluate(step,plan,fields,cancelled);}
    let u=Uniforms(&step.args);let Arg::Field(slot)=&step.args["source"] else {unreachable!("typed source")};
    let source=fields[*slot].as_ref().unwrap();
    if step.op==Op::FilterNormalize{return normalize_field(source,plan.width,cancelled);}
    let wrap=u.s("boundary")=="wrap";
    let blur=matches!(step.op,Op::FilterBlur|Op::FilterBlurColor);let channels=if step.op==Op::FilterBlurColor {3}else{1};
    let sigma=if blur{u.f("sigmaPx")}else{0.};
    let radius=if blur{(3.*sigma).ceil() as i64}else{i64::from(u.i("radiusPx"))};
    let len=plan.width*plan.height;
    let mut weights=Vec::<f64>::new();
    if blur && radius>0 { for k in -radius..=radius {let d=k as f64/f64::from(sigma);weights.push((-0.5*d*d).exp());}let total:f64=weights.iter().sum();for w in &mut weights{*w/=total;} }
    let pass=|src:&[Pixel],horizontal:bool,cancelled:&mut dyn FnMut()->bool|->Result<Vec<Pixel>>{
        let mut dst=Vec::new();dst.try_reserve_exact(len).map_err(|_|error("PT_BUDGET","/bake","filter allocation failed"))?;
        for y in 0..plan.height {if cancelled(){return Err(error("PT_CANCELLED","/bake","generation cancelled"));}
            for x in 0..plan.width {if radius==0{dst.push(src[y*plan.width+x]);continue;}
                let sample=|k:i64|{let sx=boundary(x as i64+if horizontal{k}else{0},plan.width,wrap);let sy=boundary(y as i64+if horizontal{0}else{k},plan.height,wrap);src[sy*plan.width+sx]};
                let pixel=if blur {let mut sum=[0f64;3];for (k,w) in (-radius..=radius).zip(&weights){let p=sample(k);for c in 0..channels{sum[c]+=f64::from(p[c])*w;}}xyz(sum[0] as f32,sum[1] as f32,sum[2] as f32)}
                else {let mut v=sample(-radius)[0];for k in (-radius+1)..=radius{let s=sample(k)[0];v=if step.op==Op::FilterDilate{v.max(s)}else{v.min(s)};}scalar(v)};
                dst.push(checked_pixel(pixel)?);
            }
        }Ok(dst)
    };
    let tmp=pass(source,true,cancelled)?;if radius==0{return Ok(tmp);}pass(&tmp,false,cancelled)
}

#[cfg(test)]
mod normalize_tests {
    use super::*;
    #[test]
    fn global_range_fp32_extremes_constant_and_subnormal() {
        let source=[scalar(-f32::MAX),scalar(0.),scalar(-f32::MAX/2.),scalar(f32::MAX)];
        assert_eq!(normalize_field(&source,2,&mut ||false).unwrap(),vec![scalar(0.),scalar(0.5),scalar(0.25),scalar(1.)]);
        let tiny=f32::from_bits(1);
        assert_eq!(normalize_field(&[scalar(tiny),scalar(tiny*2.)],1,&mut ||false).unwrap(),vec![scalar(0.),scalar(1.)]);
        for v in [-7.,-0.,0.,99.] {let result=normalize_field(&[scalar(v);6],3,&mut ||false).unwrap();assert!(result.iter().all(|p|p.iter().all(|v|v.to_bits()==0)));}
        assert_eq!(normalize_field(&[scalar(f32::NAN)],1,&mut ||false).unwrap_err().code,"PT_NONFINITE");
        assert_eq!(normalize_field(&source,3,&mut ||false).unwrap_err().code,"PT_SCHEMA");
    }
    #[test]
    fn both_passes_cancel_without_partial_result(){
        let source=[scalar(1.);12];
        for stop in 1..=6 {let mut polls=0;assert_eq!(normalize_field(&source,4,&mut ||{polls+=1;polls==stop}).unwrap_err().code,"PT_CANCELLED");}
    }
}
