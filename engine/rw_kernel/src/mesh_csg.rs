//! S3B experimental triangle-mesh Boolean via BSP polygon splitting.
//! No SDF, no voxel grid. Intended for transversal mesh intersections only.
//! Exact predicates, coplanar remediation and T-junction stitching are NOT guaranteed.
use crate::{Mesh, Vec3, TopologyAudit};
use std::collections::HashMap;
const EPS: f64 = 1e-7;
const MAX_POLYGONS: usize = 250_000;
const MAX_DEPTH: usize = 256;

#[derive(Clone,Copy,Debug)]
struct Plane { n: Vec3, w: f64 }
fn dot(a: Vec3,b: Vec3)->f64 {a.x*b.x+a.y*b.y+a.z*b.z}
fn cross(a: Vec3,b: Vec3)->Vec3 {Vec3::new(a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x)}
fn scale(a: Vec3,s:f64)->Vec3 {Vec3::new(a.x*s,a.y*s,a.z*s)}
fn plane_of(v:&[Vec3])->Result<Plane,String> {
    let n=cross(v[1]-v[0],v[2]-v[0]);
    let len=dot(n,n).sqrt();
    if !len.is_finite()||len<EPS*EPS{return Err("CSG_DEGENERATE_POLYGON".into())}
    let n=scale(n,1.0/len);
    Ok(Plane{n,w:dot(n,v[0])})
}
#[derive(Clone,Debug)]
struct Polygon {v:Vec<Vec3>, plane:Plane}
impl Polygon {
    fn new(v:Vec<Vec3>)->Result<Self,String>{if v.len()<3{return Err("CSG_INVALID_POLYGON".into())}let plane=plane_of(&v)?;Ok(Self{v,plane})}
    fn flip(&mut self){self.v.reverse();self.plane.n=scale(self.plane.n,-1.);self.plane.w= -self.plane.w;}
}
fn split(p: &Plane, poly: Polygon, cop_front:&mut Vec<Polygon>,cop_back:&mut Vec<Polygon>,front:&mut Vec<Polygon>,back:&mut Vec<Polygon>)->Result<(),String>{
    let types:Vec<u8>=poly.v.iter().map(|&v|{let d=dot(p.n,v)-p.w;if d>EPS{1}else if d< -EPS{2}else{0}}).collect();
    let kind=types.iter().fold(0u8,|a,&b|a|b);
    match kind {
        0=>{if dot(p.n,poly.plane.n)>0.{cop_front.push(poly)}else{cop_back.push(poly)}},
        1=>front.push(poly),
        2=>back.push(poly),
        _=>{
            let mut f=Vec::new();let mut b=Vec::new();
            for i in 0..poly.v.len(){
                let j=(i+1)%poly.v.len();let ti=types[i];let tj=types[j];let vi=poly.v[i];let vj=poly.v[j];
                if ti!=2{f.push(vi)}
                if ti!=1{b.push(vi)}
                if (ti|tj)==3 {
                    let direction=vj-vi;let denominator=dot(p.n,direction);
                    if denominator.abs()<1e-15 {return Err("CSG_UNSTABLE_INTERSECTION".into())}
                    let t=((p.w-dot(p.n,vi))/denominator).clamp(0.,1.);
                    let v=vi+scale(direction,t); f.push(v);b.push(v);
                }
            }
            if f.len()>=3{front.push(Polygon::new(f)?)}
            if b.len()>=3{back.push(Polygon::new(b)?)}
        }
    }
    Ok(())
}
/// Select a reasonably balanced partition among deterministically sampled face planes.
/// Avoid the linear-depth BSP chain produced by choosing the first triangle.
fn choose_plane(polys:&[Polygon])->Plane {
    let count=polys.len();
    let samples=count.min(24);
    let mut best=polys[0].plane;
    let mut best_score=u64::MAX;
    for i in 0..samples {
        let candidate=polys[i*count/samples].plane;
        let (mut front,mut back,mut spanning)=(0u64,0u64,0u64);
        for poly in polys {
            let mut flags=0u8;
            for &v in &poly.v {
                let d=dot(candidate.n,v)-candidate.w;
                if d>EPS { flags|=1; }
                else if d < -EPS { flags|=2; }
                if flags==3 {break;}
            }
            match flags {1=>front+=1,2=>back+=1,3=>spanning+=1,_=>{}}
        }
        // Penalize polygon splitting, while balancing the depth of both children.
        let score=spanning*8+front.abs_diff(back);
        if score<best_score {best_score=score;best=candidate;}
    }
    best
}

#[derive(Default)]
struct Node {plane:Option<Plane>, polys:Vec<Polygon>, front:Option<Box<Node>>,back:Option<Box<Node>>}
impl Node {
    fn build(&mut self,polys:Vec<Polygon>,depth:usize)->Result<(),String>{
        if polys.is_empty(){return Ok(())}
        if depth>MAX_DEPTH{return Err("CSG_BSP_DEPTH_EXCEEDED".into())}
        if self.plane.is_none(){self.plane=Some(choose_plane(&polys))}
        let plane=self.plane.unwrap();let mut f=Vec::new();let mut b=Vec::new();
        for poly in polys{{ let mut cop_back=Vec::new(); split(&plane,poly,&mut self.polys,&mut cop_back,&mut f,&mut b)?; self.polys.extend(cop_back); };}
        if !f.is_empty(){self.front.get_or_insert_with(||Box::new(Node::default())).build(f,depth+1)?}
        if !b.is_empty(){self.back.get_or_insert_with(||Box::new(Node::default())).build(b,depth+1)?}
        Ok(())
    }
    fn all(&self)->Vec<Polygon>{let mut p=self.polys.clone();if let Some(f)=&self.front{p.extend(f.all())}if let Some(b)=&self.back{p.extend(b.all())}p}
    fn invert(&mut self){for p in &mut self.polys{p.flip()}if let Some(pl)=&mut self.plane{pl.n=scale(pl.n,-1.);pl.w= -pl.w;}if let Some(f)=&mut self.front{f.invert()}if let Some(b)=&mut self.back{b.invert()}std::mem::swap(&mut self.front,&mut self.back);}
    fn clip_polygons(&self,polys:Vec<Polygon>)->Result<Vec<Polygon>,String>{
        let Some(p)=self.plane else{return Ok(polys)};
        let (mut f,mut b)=(Vec::new(),Vec::new());
        for poly in polys{{let mut ff=Vec::new();let mut bb=Vec::new();split(&p,poly,&mut f,&mut b,&mut ff,&mut bb)?;f.extend(ff);b.extend(bb); }}
        if let Some(next)=&self.front{f=next.clip_polygons(f)?}
        if let Some(next)=&self.back{b=next.clip_polygons(b)?}else{b.clear()}
        f.extend(b);Ok(f)
    }
    fn clip_to(&mut self,other:&Node)->Result<(),String>{self.polys=other.clip_polygons(std::mem::take(&mut self.polys))?;if let Some(f)=&mut self.front{f.clip_to(other)?}if let Some(b)=&mut self.back{b.clip_to(other)?}Ok(())}
}
fn to_polys(mesh:&Mesh)->Result<Vec<Polygon>,String>{
    if mesh.faces.len()>MAX_POLYGONS{return Err("CSG_INPUT_BUDGET_EXCEEDED".into())}
    let mut result=Vec::with_capacity(mesh.faces.len());
    for f in &mesh.faces{
        let v=f.iter().map(|&i|mesh.vertices.get(i as usize).copied().ok_or("CSG_INVALID_INDEX".to_string())).collect::<Result<Vec<_>,_>>()?;
        result.push(Polygon::new(v)?);
    }
    Ok(result)
}
fn mesh_from_polys(polys:Vec<Polygon>)->Result<Mesh,String>{
    let mut mesh=Mesh::default();
    let mut keys=HashMap::<(i64,i64,i64),u32>::new();
    for p in polys {
        let mut ids=Vec::with_capacity(p.v.len());
        for v in p.v{
            if !v.is_finite(){return Err("CSG_NONFINITE_RESULT".into())}
            let q=(v.x/EPS).round();let r=(v.y/EPS).round();let s=(v.z/EPS).round();
            if [q,r,s].iter().any(|c|c.abs()>i64::MAX as f64/2.){return Err("CSG_COORD_RANGE".into())}
            let key=(q as i64,r as i64,s as i64);
            let id=*keys.entry(key).or_insert_with(||{let i=mesh.vertices.len() as u32;mesh.vertices.push(v);i});
            ids.push(id);
        }
        for i in 1..ids.len()-1 {if ids[0]!=ids[i]&&ids[i]!=ids[i+1]&&ids[0]!=ids[i+1]{mesh.faces.push([ids[0],ids[i],ids[i+1]])}}
    }
    Ok(mesh)
}
#[derive(Debug)]
pub struct ExperimentalCsgResult {pub mesh:Mesh,pub topology:TopologyAudit,pub input_a_triangles:usize,pub input_b_triangles:usize}
/// Experimental general triangle-mesh A − B. Rejects invalid input topology.
/// Output is *diagnostic*, not production-certified; topology is reported explicitly.
pub fn difference_meshes(a:&Mesh,b:&Mesh)->Result<ExperimentalCsgResult,String>{
    if a.audit()!=TopologyAudit::default()||b.audit()!=TopologyAudit::default(){return Err("CSG_INPUT_NOT_CLOSED_MANIFOLD".into())}
    let mut an=Node::default();an.build(to_polys(a)?,0)?;
    let mut bn=Node::default();bn.build(to_polys(b)?,0)?;
    an.invert();an.clip_to(&bn)?;bn.clip_to(&an)?;bn.invert();bn.clip_to(&an)?;bn.invert();an.build(bn.all(),0)?;an.invert();
    let output=an.all();
    if output.len()>MAX_POLYGONS{return Err("CSG_OUTPUT_BUDGET_EXCEEDED".into())}
    let mesh=mesh_from_polys(output)?;
    let topology=mesh.audit();
    Ok(ExperimentalCsgResult{mesh,topology,input_a_triangles:a.faces.len(),input_b_triangles:b.faces.len()})
}

#[cfg(test)] mod tests {
    use super::*;
    use crate::surface::{tessellate,AnalyticPrimitive,QualityProfile};
    fn box_mesh(center:Vec3,half:Vec3)->Mesh {tessellate(&AnalyticPrimitive::Box{center,half},QualityProfile::fast()).unwrap().mesh}
    #[test] fn reject_open_input(){
        let a=Mesh{vertices:vec![Vec3::new(0.,0.,0.),Vec3::new(1.,0.,0.),Vec3::new(0.,1.,0.)],faces:vec![[0,1,2]]};
        let b=box_mesh(Vec3::new(0.,0.,0.),Vec3::new(1.,1.,1.));
        assert_eq!(difference_meshes(&a,&b).unwrap_err(),"CSG_INPUT_NOT_CLOSED_MANIFOLD");
    }
    #[test] fn disjoint_boxes_keep_nonempty_geometry(){
        let a=box_mesh(Vec3::new(0.,0.,0.),Vec3::new(2.,2.,2.));
        let b=box_mesh(Vec3::new(20.,0.,0.),Vec3::new(2.,2.,2.));
        let out=difference_meshes(&a,&b).unwrap();
        assert!(!out.mesh.faces.is_empty());
        assert_eq!(out.input_a_triangles,12);
    }
    #[test] fn final_cylinder_box_must_not_exceed_bsp_depth(){
        let a=tessellate(&AnalyticPrimitive::CylinderZ{center:Vec3::default(),radius_mm:10.,half_height_mm:7.},QualityProfile::final_quality()).unwrap().mesh;
        let b=box_mesh(Vec3::new(4.,0.,0.),Vec3::new(7.,3.5,10.));
        let out=difference_meshes(&a,&b).expect("FINAL CSG must not exhaust the BSP depth budget");
        assert!(!out.mesh.faces.is_empty());
    }
    #[test] fn cylinder_box_has_clipped_output(){
        let a=tessellate(&AnalyticPrimitive::CylinderZ{center:Vec3::default(),radius_mm:10.,half_height_mm:7.},QualityProfile::fast()).unwrap().mesh;
        let b=box_mesh(Vec3::new(4.,0.,0.),Vec3::new(7.,3.5,10.));
        let out=difference_meshes(&a,&b).unwrap();
        assert!(!out.mesh.faces.is_empty());
    }
}
