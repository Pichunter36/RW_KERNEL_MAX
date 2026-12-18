//! Metric raster morphology, using a separable weighted squared Euclidean distance transform.
//! Distances are to opposite-class texel centers, NOT to an analytic contour.
use crate::{contract::{error,Result,Uniform},ops::{Fields,Pixel},plan::{Arg,Plan,Step},registry::Op};

pub(crate) fn is_distance_op(op:Op)->bool {matches!(op,Op::SdfRedistance|Op::MaskDistance|Op::MaskDilate|Op::MaskErode|Op::MaskOutline|Op::MaskFeather|Op::MaskInnerEdge|Op::MaskOuterEdge)}
const ABSENT_MM:f32=1_000_000.; // finite sentinel exceeds any admitted tile diagonal and radius/feather

/// Lower envelope of parabolas. Infinite inputs are absent sites. Caller provides reusable scratch.
fn line_edt(src:&[f64],dst:&mut [f64],sites:&mut Vec<usize>,cuts:&mut Vec<f64>,spacing:f64){
    sites.clear();cuts.clear();let a=spacing*spacing;
    for (q,&fq) in src.iter().enumerate(){
        if !fq.is_finite(){continue;}
        let x=q as f64;
        let mut cut=f64::NEG_INFINITY;
        while let Some(&p)=sites.last(){
            let y=p as f64;
            cut=((fq-src[p])+a*(x-y)*(x+y))/(2.*a*(x-y));
            if cut> *cuts.last().unwrap(){break;}
            sites.pop();cuts.pop();
        }
        if sites.is_empty(){cut=f64::NEG_INFINITY;}
        sites.push(q);cuts.push(cut);
    }
    if sites.is_empty(){dst.fill(f64::INFINITY);return;}
    let mut k=0;
    for (q,out) in dst.iter_mut().enumerate(){let x=q as f64;while k+1<sites.len()&&cuts[k+1]<x{k+=1;}let p=sites[k];let d=x-p as f64;*out=src[p]+a*d*d;}
}
fn check_cancel(cancelled:&mut impl FnMut()->bool)->Result<()>{if cancelled(){Err(error("PT_CANCELLED","/bake","distance transform cancelled"))}else{Ok(())}}
fn allocate<T:Clone>(len:usize,value:T)->Result<Vec<T>>{let mut v=Vec::new();v.try_reserve_exact(len).map_err(|_|error("PT_BUDGET","/bake","distance allocation failed"))?;v.resize(len,value);Ok(v)}

/// Each periodic axis is solved on three copies of the same line and cropped to its middle.
/// Clamp searches only the tile (constant extension of the edge classification).
fn signed_distances(source:&[Pixel],width:usize,height:usize,tile:[f32;2],wrap:bool,threshold:f32,cancelled:&mut impl FnMut()->bool)->Result<Vec<Pixel>>{
    distances_by_class(source,width,height,tile,wrap,|v|v>=threshold,cancelled)
}
fn distances_by_class(source:&[Pixel],width:usize,height:usize,tile:[f32;2],wrap:bool,is_inside:impl Fn(f32)->bool,cancelled:&mut impl FnMut()->bool)->Result<Vec<Pixel>>{
    let len=width*height;let factor=if wrap{3}else{1};let nmax=factor*width.max(height);
    let mut grid=allocate(len,f64::INFINITY)?;let mut output=allocate(len,[0.;4])?;
    let mut input=allocate(nmax,0f64)?;let mut result=allocate(nmax,0f64)?;
    let mut sites=Vec::new();let mut cuts=Vec::new();
    sites.try_reserve_exact(nmax).map_err(|_|error("PT_BUDGET","/bake","distance site allocation failed"))?;
    cuts.try_reserve_exact(nmax).map_err(|_|error("PT_BUDGET","/bake","distance cut allocation failed"))?;
    let sx=f64::from(tile[0])/width as f64;let sy=f64::from(tile[1])/height as f64;
    for target in [true,false] {
        let offset=if wrap{width}else{0};let count=width*factor;
        for y in 0..height {check_cancel(cancelled)?;
            for q in 0..count {input[q]=if is_inside(source[y*width+q%width][0])==target {0.}else{f64::INFINITY};}
            line_edt(&input[..count],&mut result[..count],&mut sites,&mut cuts,sx);
            grid[y*width..(y+1)*width].copy_from_slice(&result[offset..offset+width]);
        }
        let offset=if wrap{height}else{0};let count=height*factor;
        for x in 0..width {check_cancel(cancelled)?;
            for q in 0..count{input[q]=grid[(q%height)*width+x];}
            line_edt(&input[..count],&mut result[..count],&mut sites,&mut cuts,sy);
            for y in 0..height{let i=y*width+x;let inside=is_inside(source[i][0]);if inside!=target {
                let d=result[offset+y].sqrt();let d=if d.is_finite(){d as f32}else{ABSENT_MM};output[i][0]=if inside{-d}else{d};
            }}
        }
    }
    Ok(output)
}
pub(crate) fn evaluate(step:&Step,plan:&Plan,fields:&Fields,cancelled:&mut impl FnMut()->bool)->Result<Vec<Pixel>>{
    if step.op==Op::SdfRedistance {
        let Arg::Field(slot)=&step.args["sdf"] else{unreachable!("typed sdf")};
        return distances_by_class(fields[*slot].as_ref().unwrap(),plan.width,plan.height,plan.tile,plan.wrap,|v|v<=0.,cancelled);
    }
    let Arg::Field(slot)=&step.args["mask"] else{unreachable!("typed mask")};
    let f=|key:&str|match &step.args[key]{Arg::Uniform(Uniform::Float(v))=>*v,_=>unreachable!("typed float")};
    let mut out=signed_distances(fields[*slot].as_ref().unwrap(),plan.width,plan.height,plan.tile,plan.wrap,f("threshold"),cancelled)?;
    if step.op==Op::MaskDistance{return Ok(out);}
    let radius=f("distanceMm");
    for row in out.chunks_mut(plan.width){check_cancel(cancelled)?;for p in row{let d=p[0];p[0]=match step.op{
        Op::MaskDilate=>if d<=radius{1.}else{0.},
        Op::MaskErode=>if d< -radius{1.}else{0.},
        Op::MaskOutline=>if d.abs()<=radius{1.}else{0.},
        Op::MaskInnerEdge=>if d<0.&&d>= -radius{1.}else{0.},
        Op::MaskOuterEdge=>if d>0.&&d<=radius{1.}else{0.},
        Op::MaskFeather=>crate::surface_shape::distance_mask(d,radius),
        _=>unreachable!("distance mask operation"),
    };}}
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn metric_distance_matches_brute_force(){
        let (w,h)=(7,5);let tile=[14.,15.];let src:Vec<Pixel>=(0..w*h).map(|i|[if (i*13+3)%7<3{1.}else{0.},0.,0.,0.]).collect();
        for wrap in [false,true]{let out=signed_distances(&src,w,h,tile,wrap,0.5,&mut ||false).unwrap();for y in 0..h{for x in 0..w{let i=y*w+x;let inside=src[i][0]>=0.5;let mut best=f32::INFINITY;for v in 0..h{for u in 0..w{if (src[v*w+u][0]>=0.5)!=inside{let mut dx=x.abs_diff(u);let mut dy=y.abs_diff(v);if wrap{dx=dx.min(w-dx);dy=dy.min(h-dy);}best=best.min((dx as f32*2.).hypot(dy as f32*3.));}}}assert!((out[i][0]-if inside{-best}else{best}).abs()<1e-5);}}}
    }
    #[test] fn constant_and_cancel(){for value in [0.,1.]{let out=signed_distances(&[[value,0.,0.,0.];9],3,3,[3.,6.],true,0.5,&mut ||false).unwrap();assert!(out.iter().all(|p|p[0]==if value==0.{ABSENT_MM}else{-ABSENT_MM}));}assert_eq!(signed_distances(&[[0.;4];9],3,3,[3.,3.],false,0.5,&mut ||true).unwrap_err().code,"PT_CANCELLED");}
    #[test] fn redistance_preserves_class_and_uses_metric_pitch(){
        let src=[[-99.,0.,0.,0.],[0.,0.,0.,0.],[0.1,0.,0.,0.],[99.,0.,0.,0.]];
        let out=distances_by_class(&src,4,1,[8.,3.],false,|v|v<=0.,&mut ||false).unwrap();
        assert_eq!(out.iter().map(|p|p[0]).collect::<Vec<_>>(),vec![-4.,-2.,2.,4.]);
        let twice=distances_by_class(&out,4,1,[8.,3.],false,|v|v<=0.,&mut ||false).unwrap();assert_eq!(out,twice);
        let wrap=distances_by_class(&src,4,1,[8.,3.],true,|v|v<=0.,&mut ||false).unwrap();assert_eq!(wrap.iter().map(|p|p[0]).collect::<Vec<_>>(),vec![-2.,-2.,2.,2.]);
    }
    #[test] fn diagonal_and_wrap(){let mut src=[[0.;4];9];src[0][0]=1.;let a=signed_distances(&src,3,3,[3.,6.],false,0.5,&mut ||false).unwrap();let b=signed_distances(&src,3,3,[3.,6.],true,0.5,&mut ||false).unwrap();assert!((a[8][0]-20f32.sqrt()).abs()<1e-5);assert!((b[8][0]-5f32.sqrt()).abs()<1e-5);}
}
