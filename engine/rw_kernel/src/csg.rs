//! Stage S3A: exact planar/orthogonal Box-Box Difference.
//! This is a specialized CSG solver, NOT arbitrary triangle-mesh Boolean.
use crate::{Mesh,Vec3};
use std::collections::HashMap;
#[derive(Clone,Copy,Debug)]
pub struct BoxBounds {pub min:Vec3,pub max:Vec3}
impl BoxBounds {
 pub fn new(min:Vec3,max:Vec3)->Result<Self,String>{
  if !min.is_finite()||!max.is_finite()||min.x>=max.x||min.y>=max.y||min.z>=max.z{return Err("INVALID_BOX_BOUNDS".into());}Ok(Self{min,max})
 }
 pub fn from_center_half(center:Vec3,half:Vec3)->Result<Self,String>{Self::new(center-half,center+half)}
}
fn in_box(b:BoxBounds,x:f64,y:f64,z:f64)->bool{x>b.min.x&&x<b.max.x&&y>b.min.y&&y<b.max.y&&z>b.min.z&&z<b.max.z}
fn cells_axis(a:f64,b:f64,c:f64,d:f64)->Vec<f64>{
 let mut values=vec![a,b];for p in [c,d]{if p>a&&p<b {values.push(p);}}
 values.sort_by(|a,b|a.total_cmp(b));values.dedup();values
}
/// Exact axis-aligned boundary arrangement, no SDF and no uniform voxel sampling.
/// Each face is emitted where an occupied cell meets an empty cell.
pub fn difference_boxes(base:BoxBounds,tool:BoxBounds)->Result<Mesh,String>{
 let base=BoxBounds::new(base.min,base.max)?;let tool=BoxBounds::new(tool.min,tool.max)?;
 if tool.max.x<=base.min.x||tool.min.x>=base.max.x||tool.max.y<=base.min.y||tool.min.y>=base.max.y||tool.max.z<=base.min.z||tool.min.z>=base.max.z {
  return Ok(crate::surface::tessellate(&crate::surface::AnalyticPrimitive::Box{center:Vec3::new((base.min.x+base.max.x)*0.5,(base.min.y+base.max.y)*0.5,(base.min.z+base.max.z)*0.5),half:Vec3::new((base.max.x-base.min.x)*0.5,(base.max.y-base.min.y)*0.5,(base.max.z-base.min.z)*0.5)},crate::surface::QualityProfile::fast())?.mesh);
 }
 let xs=cells_axis(base.min.x,base.max.x,tool.min.x,tool.max.x);
 let ys=cells_axis(base.min.y,base.max.y,tool.min.y,tool.max.y);
 let zs=cells_axis(base.min.z,base.max.z,tool.min.z,tool.max.z);
 let nx=xs.len()-1;let ny=ys.len()-1;let nz=zs.len()-1;
 let mut filled=vec![false;nx*ny*nz];
 let idx=|x:usize,y:usize,z:usize|(z*ny+y)*nx+x;
 for z in 0..nz{for y in 0..ny{for x in 0..nx{
  let mx=(xs[x]+xs[x+1])*0.5;let my=(ys[y]+ys[y+1])*0.5;let mz=(zs[z]+zs[z+1])*0.5;
  filled[idx(x,y,z)]=!in_box(tool,mx,my,mz);
 }}}
 let mut mesh=Mesh::default();let mut vertices:HashMap<(usize,usize,usize),u32>=HashMap::new();
 fn vertex(mesh:&mut Mesh,cache:&mut HashMap<(usize,usize,usize),u32>,xs:&[f64],ys:&[f64],zs:&[f64],p:(usize,usize,usize))->u32{
  if let Some(&i)=cache.get(&p){return i;}
  let i=mesh.vertices.len() as u32;mesh.vertices.push(Vec3::new(xs[p.0],ys[p.1],zs[p.2]));cache.insert(p,i);i
 }
 fn quad(mesh:&mut Mesh,cache:&mut HashMap<(usize,usize,usize),u32>,xs:&[f64],ys:&[f64],zs:&[f64],q:[(usize,usize,usize);4]){
  let [a,b,c,d]=q.map(|p|vertex(mesh,cache,xs,ys,zs,p));mesh.faces.push([a,b,c]);mesh.faces.push([a,c,d]);
 }
 for z in 0..nz{for y in 0..ny{for x in 0..nx{
  if !filled[idx(x,y,z)]{continue;}
  let (x0,x1,y0,y1,z0,z1)=(x,x+1,y,y+1,z,z+1);
  if x==0||!filled[idx(x-1,y,z)]{quad(&mut mesh,&mut vertices,&xs,&ys,&zs,[(x0,y0,z0),(x0,y0,z1),(x0,y1,z1),(x0,y1,z0)]);}
  if x+1==nx||!filled[idx(x+1,y,z)]{quad(&mut mesh,&mut vertices,&xs,&ys,&zs,[(x1,y0,z0),(x1,y1,z0),(x1,y1,z1),(x1,y0,z1)]);}
  if y==0||!filled[idx(x,y-1,z)]{quad(&mut mesh,&mut vertices,&xs,&ys,&zs,[(x0,y0,z0),(x1,y0,z0),(x1,y0,z1),(x0,y0,z1)]);}
  if y+1==ny||!filled[idx(x,y+1,z)]{quad(&mut mesh,&mut vertices,&xs,&ys,&zs,[(x0,y1,z0),(x0,y1,z1),(x1,y1,z1),(x1,y1,z0)]);}
  if z==0||!filled[idx(x,y,z-1)]{quad(&mut mesh,&mut vertices,&xs,&ys,&zs,[(x0,y0,z0),(x0,y1,z0),(x1,y1,z0),(x1,y0,z0)]);}
  if z+1==nz||!filled[idx(x,y,z+1)]{quad(&mut mesh,&mut vertices,&xs,&ys,&zs,[(x0,y0,z1),(x1,y0,z1),(x1,y1,z1),(x0,y1,z1)]);}
 }}}
 Ok(mesh)
}
#[cfg(test)] mod tests {
 use super::*;
 fn box_at(c:[f64;3],h:[f64;3])->BoxBounds{BoxBounds::from_center_half(Vec3::new(c[0],c[1],c[2]),Vec3::new(h[0],h[1],h[2])).unwrap()}
 fn closed(m:&Mesh){assert!(!m.faces.is_empty());assert_eq!(m.audit(),Default::default(),"{:?}",m.audit());}
 #[test] fn disjoint_box(){let m=difference_boxes(box_at([0.,0.,0.],[5.,5.,5.]),box_at([20.,0.,0.],[2.,2.,2.])).unwrap();closed(&m);assert_eq!(m.faces.len(),12);}
 #[test] fn through_slot(){let m=difference_boxes(box_at([0.,0.,0.],[5.,5.,5.]),box_at([0.,0.,0.],[2.,2.,8.])).unwrap();closed(&m);}
 #[test] fn partial_overlap(){let m=difference_boxes(box_at([0.,0.,0.],[5.,5.,5.]),box_at([4.,0.,0.],[2.,2.,3.])).unwrap();closed(&m);}
 #[test] fn interior_cavity(){let m=difference_boxes(box_at([0.,0.,0.],[5.,5.,5.]),box_at([0.,0.,0.],[2.,2.,2.])).unwrap();closed(&m);}
 #[test] fn complete_removal(){let m=difference_boxes(box_at([0.,0.,0.],[5.,5.,5.]),box_at([0.,0.,0.],[6.,6.,6.])).unwrap();assert!(m.faces.is_empty());}
 #[test] fn deterministic(){let a=box_at([0.,0.,0.],[6.,5.,4.]);let b=box_at([2.,2.,0.],[3.,3.,5.]);assert_eq!(difference_boxes(a,b).unwrap(),difference_boxes(a,b).unwrap());}
}
