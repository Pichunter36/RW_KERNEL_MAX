//! S1.1 — deterministic round-section Sweep along resolved open/closed LOCAL_UV Path2D.
//! Mesh coordinates are mm: U→X, V→Z, section binormal → negative Y.
//! This is a proper rotation (winding preserved), matching the frozen RW scene basis.
//! No authoring points or parameters are modified by the builder.
use serde::{Serialize,Deserialize};
use crate::{Mesh,Vec3};

#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Sweep2DGeometry {
 pub path_points:Vec<[f64;2]>,
 pub radius_mm:f64,
 pub radial_segments:u32,
 pub closed:bool,
}
impl Sweep2DGeometry {
 pub fn validate(&self)->Result<(),String>{
  if !(8..=128).contains(&self.radial_segments){return Err("SWEEP_RADIAL_SEGMENTS_INVALID".into())}
  if !self.radius_mm.is_finite()||!(0.001..=1e7).contains(&self.radius_mm){return Err("SWEEP_RADIUS_INVALID".into())}
  if self.path_points.len()<(if self.closed{3}else{2})||self.path_points.len()>8192{return Err("SWEEP_PATH_POINT_COUNT".into())}
  for p in &self.path_points{if p.iter().any(|x|!x.is_finite()||x.abs()>1e8){return Err("SWEEP_PATH_COORDINATE_INVALID".into())}}
  for pair in self.path_points.windows(2){let dx=pair[1][0]-pair[0][0];let dy=pair[1][1]-pair[0][1];
   if dx*dx+dy*dy<1e-12{return Err("SWEEP_ZERO_LENGTH_SEGMENT".into())}}
  if self.closed {let first=self.path_points[0];let last=*self.path_points.last().unwrap();
   if (first[0]-last[0]).hypot(first[1]-last[1])<1e-6{return Err("SWEEP_CLOSED_DUPLICATE_SEAM".into())}
  }
  Ok(())
 }
 pub fn dimensions(&self)->Result<[f64;3],String>{
  self.validate()?;let r=self.radius_mm;
  let mut min=[f64::INFINITY;2];let mut max=[f64::NEG_INFINITY;2];
  for p in &self.path_points{for k in 0..2{min[k]=min[k].min(p[k]);max[k]=max[k].max(p[k]);}}
  let d=[max[0]-min[0]+2.0*r,2.0*r,max[1]-min[1]+2.0*r];
  if d.iter().any(|v|!v.is_finite()||*v<=0.0||*v>1e8){return Err("SWEEP_BOUNDS_INVALID".into())}Ok(d)
 }
}
fn unit(p:[f64;2],q:[f64;2])->Result<[f64;2],String>{let dx=q[0]-p[0];let dy=q[1]-p[1];let d=dx.hypot(dy);if d<1e-6{return Err("SWEEP_ZERO_LENGTH_SEGMENT".into())}Ok([dx/d,dy/d])}
/// A bounded miter of adjacent tangents yields a ring normal on every path sample.
/// Adjacent short fillet samples must not cause a twisted or inverted surface.
pub fn sweep_round(spec:&Sweep2DGeometry)->Result<Mesh,String>{
 spec.validate()?;
 let n=spec.path_points.len();let radial=spec.radial_segments as usize;
 if n.checked_mul(radial).map_or(true,|v|v>1_048_576){return Err("SWEEP_VERTEX_LIMIT".into())}
 let mut tangent=Vec::with_capacity(n);
 for i in 0..n {let t=if !spec.closed&&i==0{unit(spec.path_points[0],spec.path_points[1])?}
  else if !spec.closed&&i==n-1{unit(spec.path_points[n-2],spec.path_points[n-1])?}
  else {let a=unit(spec.path_points[(i+n-1)%n],spec.path_points[i])?;let b=unit(spec.path_points[i],spec.path_points[(i+1)%n])?;
   let dot=a[0]*b[0]+a[1]*b[1];if dot< -0.99{return Err("SWEEP_CUSP_UNSUPPORTED".into())}
   let s=[a[0]+b[0],a[1]+b[1]];let d=s[0].hypot(s[1]);if d<1e-6{return Err("SWEEP_CUSP_UNSUPPORTED".into())}
   [s[0]/d,s[1]/d]};tangent.push(t);}
 // Guard curvature smaller than section radius. End caps are flat and no ring may invert.
 for i in (if spec.closed{0}else{1})..(if spec.closed{n}else{n-1}){
  let prev=spec.path_points[(i+n-1)%n];let curr=spec.path_points[i];let next=spec.path_points[(i+1)%n];
  let a=unit(prev,curr)?;
  let b=unit(curr,next)?;
  let dot=(a[0]*b[0]+a[1]*b[1]).clamp(-1.0,1.0);
  let theta=dot.acos();let length=(curr[0]-prev[0]).hypot(curr[1]-prev[1]).min((next[0]-curr[0]).hypot(next[1]-curr[1]));
  if theta>0.05&&length/theta<spec.radius_mm*0.95{return Err("SWEEP_RADIUS_EXCEEDS_LOCAL_CURVATURE".into())}
 }
 let mut mesh=Mesh::default();mesh.vertices.reserve(n*radial+2);
 for (i,p) in spec.path_points.iter().enumerate(){let t=tangent[i];let normal=[-t[1],t[0]];
  for j in 0..radial{let angle=2.0*std::f64::consts::PI*j as f64/radial as f64;
   mesh.vertices.push(Vec3::new(p[0]+normal[0]*spec.radius_mm*angle.cos(),-spec.radius_mm*angle.sin(),p[1]+normal[1]*spec.radius_mm*angle.cos()));}
 }
 for i in 0..(if spec.closed{n}else{n-1}){let a=(i*radial) as u32;let b=(((i+1)%n)*radial) as u32;
  for j in 0..radial{let k=j as u32;let next=((j+1)%radial) as u32;
   mesh.faces.push([a+k,a+next,b+k]);mesh.faces.push([a+next,b+next,b+k]);}}
 if !spec.closed {
  let start=mesh.vertices.len() as u32;mesh.vertices.push(Vec3::new(spec.path_points[0][0],0.0,spec.path_points[0][1]));
  let end=mesh.vertices.len() as u32;mesh.vertices.push(Vec3::new(spec.path_points[n-1][0],0.0,spec.path_points[n-1][1]));
  let last=((n-1)*radial) as u32;
  for j in 0..radial{let k=j as u32;let next=((j+1)%radial) as u32;
   mesh.faces.push([start,next,k]);mesh.faces.push([end,last+k,last+next]);}
 }
 let audit=mesh.audit();if audit.invalid_indices>0||audit.degenerate_faces>0||audit.boundary_edges>0||audit.nonmanifold_edges>0||audit.inconsistent_edges>0{
  return Err(format!("SWEEP_MESH_INVALID:{audit:?}"))}
 Ok(mesh)
}

/// Only a single circular, centered, hole-free resolved region is admitted in S1.
/// The analytic Circle source is tessellated by Profile2D; verify circle-equivalent
/// uniform-radius and uniform angular pitch rather than guessing from a bounding box.
pub fn circle_radius(resolved:&crate::profile2d::ResolvedProfile2D)->Result<f64,String>{
 if resolved.regions.len()!=1||!resolved.regions[0].holes.is_empty(){return Err("SWEEP_SECTION_SINGLE_CIRCLE_REQUIRED".into())}
 let pts=&resolved.regions[0].outer_loop.points;let n=pts.len();if !(16..=256).contains(&n){return Err("SWEEP_SECTION_CIRCLE_REQUIRED".into())}
 let mut radius=0.0;for p in pts{radius+=p.u.hypot(p.v)}radius/=n as f64;
 if !radius.is_finite()||radius<=0.001{return Err("SWEEP_SECTION_RADIUS_INVALID".into())}
 let first=pts[0].v.atan2(pts[0].u);let step=2.0*std::f64::consts::PI/n as f64;
 for (i,p) in pts.iter().enumerate(){let dist=p.u.hypot(p.v);
  if (dist-radius).abs()>1e-5*radius.max(1.0){return Err("SWEEP_SECTION_CIRCLE_REQUIRED".into())}
  let expected=first+step*i as f64;let actual=p.v.atan2(p.u);
  if (actual-expected).sin().abs()>1e-5||(actual-expected).cos()<0.99999{return Err("SWEEP_SECTION_CIRCLE_REQUIRED".into())}
 }
 Ok(radius)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn straight_tube_is_watertight(){let spec=Sweep2DGeometry{path_points:vec![[0.,0.],[0.,70.]],radius_mm:7.,radial_segments:32,closed:false};let mesh=sweep_round(&spec).unwrap();assert_eq!(mesh.vertices.len(),66);assert_eq!(mesh.faces.len(),128);let audit=mesh.audit();assert_eq!(audit.boundary_edges,0);assert_eq!(audit.inconsistent_edges,0);assert!(mesh.vertices.iter().any(|p|p.z>20.));assert!(mesh.vertices.iter().any(|p|p.y.abs()>1.));}
 #[test]fn reject_zero_steps_and_invalid_closed_seams(){let mut spec=Sweep2DGeometry{path_points:vec![[0.,0.],[0.,0.]],radius_mm:7.,radial_segments:32,closed:false};assert_eq!(sweep_round(&spec).unwrap_err(),"SWEEP_ZERO_LENGTH_SEGMENT");spec.path_points=vec![[0.,0.],[100.,0.],[100.,100.],[0.,100.],[0.,0.]];spec.closed=true;assert_eq!(sweep_round(&spec).unwrap_err(),"SWEEP_CLOSED_DUPLICATE_SEAM");}
 #[test]fn closed_round_sweep_has_no_caps_and_is_manifold(){let spec=Sweep2DGeometry{path_points:vec![[-100.,-100.],[100.,-100.],[100.,100.],[-100.,100.]],radius_mm:7.,radial_segments:32,closed:true};let mesh=sweep_round(&spec).unwrap();assert_eq!(mesh.vertices.len(),128);assert_eq!(mesh.faces.len(),256);let audit=mesh.audit();assert_eq!(audit.boundary_edges,0);assert_eq!(audit.inconsistent_edges,0);assert_eq!(audit.nonmanifold_edges,0);assert_eq!(audit.degenerate_faces,0);}
 #[test]fn closed_ring_rejects_excessive_section_radius(){let spec=Sweep2DGeometry{path_points:vec![[0.,0.],[10.,0.],[10.,10.],[0.,10.]],radius_mm:10.,radial_segments:16,closed:true};assert_eq!(sweep_round(&spec).unwrap_err(),"SWEEP_RADIUS_EXCEEDS_LOCAL_CURVATURE");}
}
