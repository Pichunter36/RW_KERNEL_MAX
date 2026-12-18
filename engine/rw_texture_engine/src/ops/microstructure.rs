//! PSL-1 metric microstructure. Bounded analytic / hashed repeat cells, no raster intermediates.
//! All modes return an appearance field [0,1], not measured Ra or a BRDF. Centered root mm.
use std::f64::consts::TAU;
pub(super) fn valid_mode(mode:&str)->bool{matches!(mode,"flat"|"rolled"|"brushed"|"satin"|"ground"|"blast"|"cast"|"milled"|"circular"|"turned"|"engineTurned"|"galvanized"|"hotRolled"|"heatTint"|"powder"|"hammer"|"weavePlain"|"weaveTwill"|"weaveSatin"|"unidirectional"|"forged"|"molded"|"elastomer"|"grit")}
// Limit lattice range independently of output resolution. Integral tolerance is absolute in cells.
// Periods are f32 uniforms. Wrap snaps only numerical roundoff (never a user-visible stretch).
pub(super) fn cell_counts(tile:[f32;2],period:[f32;2],wrap:bool)->Option<[f64;2]>{
    let q=[f64::from(tile[0])/f64::from(period[0]),f64::from(tile[1])/f64::from(period[1])];
    if q.iter().any(|v|!v.is_finite()||*v<=0.||*v>1_000_000.){return None;}
    if wrap {if q.iter().any(|v|v.round()<1.||(*v-v.round()).abs()>0.0001){return None;}Some(q.map(f64::round))}else{Some(q)}
}
fn fract(v:f64)->f64{v-v.floor()}
fn lerp(a:f64,b:f64,t:f64)->f64{a+(b-a)*t}
fn smooth(t:f64)->f64{let t=t.clamp(0.,1.);t*t*(3.-2.*t)}
fn wave(v:f64)->f64{0.5+0.5*(TAU*v).cos()}
fn hash(mut x:u64)->u64{x=(x^(x>>30)).wrapping_mul(0xbf58476d1ce4e5b9);x=(x^(x>>27)).wrapping_mul(0x94d049bb133111eb);x^(x>>31)}
fn random(x:i64,y:i64,seed:u64,lane:u64,counts:Option<[i64;2]>)->f64{
    let (x,y)=if let Some(c)=counts{(x.rem_euclid(c[0]),y.rem_euclid(c[1]))}else{(x,y)};
    let h=hash((x as u64).wrapping_mul(0x9e3779b97f4a7c15)^(y as u64).wrapping_mul(0xd1b54a32d192ed03)^seed^lane.wrapping_mul(0x94d049bb133111eb));
    ((h>>40) as f64)/16_777_216.
}
fn noise(q:[f64;2],seed:u64,counts:Option<[i64;2]>,lane:u64)->f64{
    let i=q[0].floor() as i64;let j=q[1].floor() as i64;let u=smooth(fract(q[0]));let v=smooth(fract(q[1]));
    let r=|x,y|random(x,y,seed,lane,counts);
    lerp(lerp(r(i,j),r(i+1,j),u),lerp(r(i,j+1),r(i+1,j+1),u),v)
}
// Nearest and second nearest jittered sites. Fixed 3x3 local neighborhood, approximate cells.
fn cellular(q:[f64;2],seed:u64,counts:Option<[i64;2]>)->(f64,f64,f64){
    let i=q[0].floor() as i64;let j=q[1].floor() as i64;let mut a=f64::INFINITY;let mut b=f64::INFINITY;let mut tone=0.;
    for dy in -1..=1{for dx in -1..=1{let x=i+dx;let y=j+dy;
        let px=x as f64+0.25+0.5*random(x,y,seed,1,counts);let py=y as f64+0.25+0.5*random(x,y,seed,2,counts);
        let d=(q[0]-px).powi(2)+(q[1]-py).powi(2);
        if d<a{b=a;a=d;tone=random(x,y,seed,3,counts);}else if d<b{b=d;}
    }}(a.sqrt(),b.sqrt(),tone)
}
fn weave(q:[f64;2],n:i64,over:i64,satin:bool)->f64{
    let x=fract(q[0])*n as f64;let y=fract(q[1])*n as f64;
    let i=x.floor() as i64;let j=y.floor() as i64;
    let warp=if satin{(i+2*j).rem_euclid(n)!=0}else{(i+j).rem_euclid(n)<over};
    let (cross,long)=if warp{(x,y)}else{(y,x)};
    let tow=(std::f64::consts::PI*fract(cross)).sin().max(0.).powf(0.65);
    // Tow crown and crossover compression, not a checker color substitution.
    tow*(0.78+0.22*(std::f64::consts::PI*fract(long)).sin().abs())
}
fn field(mode:&str,q:[f64;2],seed:u64,counts:Option<[i64;2]>)->f64{
    let x=q[0];let y=q[1];let n=noise(q,seed,counts,0);
    match mode {
        "flat"=>0.5,
        "rolled"=>0.7*n+0.3*wave(y),
        "brushed"=>0.78*n+0.22*wave(y+0.18*n),
        "satin"=>0.45*n+0.55*wave(y+0.08*n),
        "ground"=>0.55*n+0.45*wave(y+0.28*n).powi(3),
        "blast"=>{let (d,_,_)=cellular(q,seed,counts);1.-smooth(d*1.6)},
        "cast"=>{let (d,_,tone)=cellular(q,seed,counts);0.55*n+0.3*smooth(d)+0.15*tone},
        "milled"=>0.72*wave(x+0.15*wave(y))+0.28*n,
        "circular"|"engineTurned"=>{let dx=fract(x+0.5)-0.5;let dy=fract(y+0.5)-0.5;let r=dx.hypot(dy);let w=wave(r*if mode=="circular"{6.}else{3.});let edge=smooth((0.5-dx.abs().max(dy.abs()))*8.);lerp(n,w,edge*0.85)},
        "turned"=>0.85*wave(y+0.03*wave(x))+0.15*n,
        "galvanized"=>{let (a,b,t)=cellular(q,seed,counts);lerp(0.35,t,smooth((b-a)*7.))},
        "hotRolled"=>0.65*n+0.35*smooth(n*1.5-0.25),
        "heatTint"=>0.55*wave(x+0.3*wave(y))+0.45*n,
        "powder"=>{let (a,b,_)=cellular(q,seed,counts);0.6*smooth((b-a)*4.)+0.4*n},
        "hammer"=>{let (a,b,t)=cellular(q,seed,counts);0.72*smooth(a*1.5)+0.2*smooth((b-a)*3.)+0.08*t},
        "weavePlain"=>weave(q,2,1,false),
        "weaveTwill"=>weave(q,4,2,false),
        "weaveSatin"=>weave(q,5,4,true),
        "unidirectional"=>0.75*wave(y)+0.25*n,
        "forged"=>{let (a,b,t)=cellular(q,seed,counts);let dir=TAU*t;let chip=wave(4.*(fract(x)*dir.cos()+fract(y)*dir.sin()));lerp(0.4,0.65*t+0.35*chip,smooth((b-a)*5.))},
        "molded"=>0.7*n+0.3*wave(x)*wave(y),
        "elastomer"=>0.55*n+0.45*wave(x)*wave(y),
        "grit"=>{let (a,_,t)=cellular(q,seed,counts);(1.-smooth(a*2.))*0.8+0.2*t},
        _=>unreachable!("validated microstructure mode"),
    }.clamp(0.,1.)
}
pub(super) fn sample(mode:&str,period:[f32;2],tile:[f32;2],res:[usize;2],at:[usize;2],wrap:bool,seed:u32,offset:i32)->f32{
    let c=cell_counts(tile,period,wrap).expect("validated metric context");
    let q=[((at[0] as f64+0.5)/res[0] as f64-0.5)*c[0],((at[1] as f64+0.5)/res[1] as f64-0.5)*c[1]];
    let counts=wrap.then(||[c[0] as i64,c[1] as i64]);
    let seed=hash(u64::from(seed)^((offset as u32 as u64)<<32));
    // Conservative fade of unresolved structure. Not a claim of exact bandlimited integration.
    let subdivisions=match mode{"weavePlain"=>2.,"weaveTwill"=>4.,"weaveSatin"=>5.,"circular"=>6.,"engineTurned"=>3.,"forged"=>4.,_=>1.};
    let footprint=(res[0] as f64/c[0]).min(res[1] as f64/c[1])/subdivisions;
    let gain=smooth((footprint-2.)/2.);
    if gain==0.{return 0.5;}
    lerp(0.5,field(mode,q,seed,counts),gain) as f32
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn integral_wrap_and_clamp(){assert!(cell_counts([10.,8.],[2.,2.],true).is_some());assert!(cell_counts([10.,9.],[2.,2.],true).is_none());assert!(cell_counts([10.,9.],[2.,2.],false).is_some());}
 #[test]fn repeat_field_and_seed(){for mode in ["brushed","cast","weaveTwill","galvanized","forged","engineTurned"]{let p=[0.375,-1.23];let c=Some([4,8]);let a=field(mode,p,9,c);assert!((a-field(mode,[p[0]+4.,p[1]+8.],9,c)).abs()<0.000001,"{mode}");assert!((0. ..=1.).contains(&a));}assert_ne!(field("cast",[0.2,0.7],9,None),field("cast",[0.2,0.7],10,None));}
 #[test]fn same_physical_point_different_tile_and_unresolved_detail(){let a=sample("brushed",[1.,1.],[8.,8.],[64,64],[32,32],false,7,0);let b=sample("brushed",[1.,1.],[16.,16.],[128,128],[64,64],false,7,0);assert_eq!(a,b);assert_eq!(sample("brushed",[0.125,0.125],[128.,128.],[64,64],[32,32],false,7,0),0.5);}
}
