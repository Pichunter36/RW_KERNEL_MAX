//! Private CPU reference for independent authored base/coat shading frames.
//! No production BSDF/BTDF/EDF or renderer admission changes.
use crate::regional_material::{AuthoredFrameSample,RegionalScenePlan};
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Direction{Context,World([f64;3])}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct FrameRequest{pub normal:Direction,pub tangent:Direction,pub normal_ts:Option<[f64;3]>}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct WorldFrame{pub normal:[f64;3],pub tangent:[f64;3],pub bitangent:[f64;3],pub handedness:f64}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct SurfaceFrames{pub base:WorldFrame,pub coat:Option<WorldFrame>}
fn dot(a:[f64;3],b:[f64;3])->f64{(0..3).map(|i|a[i]*b[i]).sum()}
fn cross(a:[f64;3],b:[f64;3])->[f64;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn unit(v:[f64;3])->Result<[f64;3],String>{let l=v[0].hypot(v[1]).hypot(v[2]);if !l.is_finite()||l<=1e-12{return Err("SC_FRAME_DEGENERATE".into())}Ok(v.map(|x|x/l))}
fn tangent(n:[f64;3],t:[f64;3])->Result<[f64;3],String>{let t=unit(t)?;let d=dot(n,t);unit(std::array::from_fn(|i|t[i]-n[i]*d))}
fn frame(n:[f64;3],t:[f64;3],sign:f64)->Result<WorldFrame,String>{let n=unit(n)?;let t=tangent(n,t)?;Ok(WorldFrame{normal:n,tangent:t,bitangent:cross(n,t).map(|v|v*sign),handedness:sign})}
fn resolve(context:WorldFrame,request:FrameRequest)->Result<WorldFrame,String>{
 let n=match request.normal{Direction::Context=>context.normal,Direction::World(v)=>unit(v)?};
 let t=match request.tangent{Direction::Context=>context.tangent,Direction::World(v)=>v};
 let f=frame(n,t,context.handedness)?;
 if let Some(m)=request.normal_ts{if m[2]<0.||m.iter().any(|v|!v.is_finite()){return Err("SC_NORMAL_TS_INVALID".into())}let m=unit(m)?;
  let mapped=unit(std::array::from_fn(|i|f.tangent[i]*m[0]+f.bitangent[i]*m[1]+f.normal[i]*m[2]))?;
  if dot(mapped,n) < -1e-12{return Err("SC_NORMAL_TS_HEMISPHERE".into())}frame(mapped,f.tangent,f.handedness)
 }else{Ok(f)}
}
/// Column-major instance transform. Covector normal uses inverse transpose;
/// tangent uses forward transform; mirrored handedness follows determinant.
/// Both lobe frames start from the same unperturbed authored context. Caller
/// owns front/back face orientation and the normal-map sampling/rotation policy.
pub fn independent_frames(authored:AuthoredFrameSample,m:&[f64;16],base:FrameRequest,coat:Option<FrameRequest>)->Result<SurfaceFrames,String>{
 if authored.space!="OBJECT"||(authored.handedness!=1.0&&authored.handedness!= -1.0)||m.iter().any(|v|!v.is_finite())||m[3]!=0.||m[7]!=0.||m[11]!=0.||m[15]!=1.{return Err("SC_FRAME_TRANSFORM".into())}
 let scale=[0,1,2,4,5,6,8,9,10].iter().map(|&i|m[i].abs()).fold(0.0_f64,f64::max);if scale==0.{return Err("SC_FRAME_TRANSFORM".into())}
 let a=[m[0]/scale,m[1]/scale,m[2]/scale];let b=[m[4]/scale,m[5]/scale,m[6]/scale];let c=[m[8]/scale,m[9]/scale,m[10]/scale];
 let cof=[cross(b,c),cross(c,a),cross(a,b)];let det=dot(a,cof[0]);if !det.is_finite()||det.abs()<=1e-12{return Err("SC_FRAME_TRANSFORM".into())}
 let n=std::array::from_fn(|i|(0..3).map(|j|cof[j][i]*authored.normal[j]).sum::<f64>()*det.signum());
 let t=std::array::from_fn(|i|a[i]*authored.tangent[0]+b[i]*authored.tangent[1]+c[i]*authored.tangent[2]);
 let context=frame(n,t,authored.handedness*det.signum())?;
 Ok(SurfaceFrames{base:resolve(context,base)?,coat:coat.map(|r|resolve(context,r)).transpose()?})
}
pub fn sample_independent_frames(plan:&RegionalScenePlan,instance:usize,mesh:u32,first:u32,count:u32,primitive:u32,bary:[f64;3],base:FrameRequest,coat:Option<FrameRequest>)->Result<SurfaceFrames,String>{
 let f=plan.sample_surface_frame(instance,mesh,first,count,primitive,bary)?;
 let wire=plan.scene().instances.get(instance).ok_or("SC_FRAME_INSTANCE")?;
 independent_frames(f,&wire.transform,base,coat)
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn s236_independent_frames_mirrored_and_degenerate(){
  let f=AuthoredFrameSample{space:"OBJECT",normal:[0.,0.,1.],tangent:[1.,0.,0.],bitangent:[0.,1.,0.],handedness:1.,uv_metric_metres:[0.,0.],uv_corners_metric_mm:[[0.,0.],[1.,0.],[0.,1.]]};
  let m=[-2.,0.,0.,0.,0.,3.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.];
  let r=FrameRequest{normal:Direction::Context,tangent:Direction::Context,normal_ts:None};
  let out=independent_frames(f,&m,FrameRequest{normal_ts:Some([0.6,0.,0.8]),..r},Some(r)).unwrap();
  let coat=out.coat.unwrap();assert_eq!(coat.normal,[0.,0.,1.]);assert_eq!(coat.tangent,[-1.,0.,0.]);assert_eq!(coat.bitangent,[0.,1.,0.]);assert_eq!(coat.handedness,-1.);assert!((out.base.normal[0]+0.6).abs()<1e-12);
  assert!(independent_frames(f,&m,r,Some(FrameRequest{tangent:Direction::World([0.,0.,1.]),..r})).is_err());
  assert!(independent_frames(f,&[0.;16],r,None).is_err());assert!(independent_frames(f,&m,FrameRequest{normal_ts:Some([0.,0.,-1.]),..r},None).is_err());
 }
}
