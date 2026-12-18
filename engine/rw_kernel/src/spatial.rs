//! S2: deterministic triangle AABB BVH. Broad-phase only; not triangle intersection or Boolean CSG.
use crate::{Mesh,Vec3};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb { pub min:Vec3, pub max:Vec3 }
impl Aabb {
    pub fn empty()->Self {Self{min:Vec3::new(f64::INFINITY,f64::INFINITY,f64::INFINITY),max:Vec3::new(f64::NEG_INFINITY,f64::NEG_INFINITY,f64::NEG_INFINITY)}}
    pub fn point(mut self,p:Vec3)->Self {self.min=Vec3::new(self.min.x.min(p.x),self.min.y.min(p.y),self.min.z.min(p.z));self.max=Vec3::new(self.max.x.max(p.x),self.max.y.max(p.y),self.max.z.max(p.z));self}
    pub fn union(self,b:Self)->Self {self.point(b.min).point(b.max)}
    pub fn overlaps(&self,b:&Self)->bool {self.min.x<=b.max.x&&b.min.x<=self.max.x&&self.min.y<=b.max.y&&b.min.y<=self.max.y&&self.min.z<=b.max.z&&b.min.z<=self.max.z}
    fn center_axis(&self,axis:usize)->f64 {match axis {0=>(self.min.x+self.max.x)*0.5,1=>(self.min.y+self.max.y)*0.5,_=>(self.min.z+self.max.z)*0.5}}
    fn extent(&self,axis:usize)->f64 {match axis {0=>self.max.x-self.min.x,1=>self.max.y-self.min.y,_=>self.max.z-self.min.z}}
    pub fn finite(&self)->bool {self.min.is_finite()&&self.max.is_finite()}
}
#[derive(Clone,Debug)]
pub struct BvhNode {pub bounds:Aabb, pub left:Option<usize>,pub right:Option<usize>,pub start:usize,pub end:usize}
#[derive(Clone,Debug)]
pub struct TriangleBvh {pub nodes:Vec<BvhNode>,pub triangle_indices:Vec<usize>,pub triangle_bounds:Vec<Aabb>}
impl TriangleBvh {
    pub fn build(mesh:&Mesh)->Result<Self,String>{
        if mesh.faces.is_empty(){return Err("BVH_EMPTY_MESH".into());}
        if mesh.faces.len()>4_000_000{return Err("BVH_TRIANGLE_BUDGET".into());}
        let mut boxes=Vec::with_capacity(mesh.faces.len());
        for f in &mesh.faces {
            let [a,b,c]=*f;
            let (a,b,c)=(mesh.vertices.get(a as usize).ok_or("BVH_INVALID_INDEX")?,mesh.vertices.get(b as usize).ok_or("BVH_INVALID_INDEX")?,mesh.vertices.get(c as usize).ok_or("BVH_INVALID_INDEX")?);
            if !a.is_finite()||!b.is_finite()||!c.is_finite(){return Err("BVH_NONFINITE_VERTEX".into());}
            boxes.push(Aabb::empty().point(*a).point(*b).point(*c));
        }
        let mut bvh=Self{nodes:Vec::new(),triangle_indices:(0..mesh.faces.len()).collect(),triangle_bounds:boxes};
        bvh.subdivide(0,mesh.faces.len(),0)?;
        Ok(bvh)
    }
    fn subdivide(&mut self,start:usize,end:usize,depth:usize)->Result<usize,String>{
        let mut bounds=Aabb::empty();let mut centers=Aabb::empty();
        for &t in &self.triangle_indices[start..end]{let b=self.triangle_bounds[t];bounds=bounds.union(b);let c=Vec3::new(b.center_axis(0),b.center_axis(1),b.center_axis(2));centers=centers.point(c);}
        let id=self.nodes.len();self.nodes.push(BvhNode{bounds,left:None,right:None,start,end});
        if end-start<=8||depth>=64{return Ok(id)}
        let mut axis=0;for i in 1..3 {if centers.extent(i)>centers.extent(axis){axis=i;}}
        if centers.extent(axis)==0. {return Ok(id)}
        self.triangle_indices[start..end].sort_unstable_by(|&a,&b|self.triangle_bounds[a].center_axis(axis).total_cmp(&self.triangle_bounds[b].center_axis(axis)).then(a.cmp(&b)));
        let mid=start+(end-start)/2;
        let left=self.subdivide(start,mid,depth+1)?;let right=self.subdivide(mid,end,depth+1)?;
        self.nodes[id].left=Some(left);self.nodes[id].right=Some(right);Ok(id)
    }
    /// Conservative candidates only. Sorted triangle ids for deterministic downstream processing.
    pub fn query(&self,query:&Aabb)->Vec<usize>{
        if !query.finite()||self.nodes.is_empty(){return Vec::new()}
        let mut result=Vec::new();let mut stack=vec![0];
        while let Some(id)=stack.pop(){let n=&self.nodes[id];if !n.bounds.overlaps(query){continue}
            if let (Some(l),Some(r))=(n.left,n.right){stack.push(r);stack.push(l)}
            else {for &t in &self.triangle_indices[n.start..n.end]{if self.triangle_bounds[t].overlaps(query){result.push(t)}}}
        }
        result.sort_unstable();result
    }
    pub fn overlapping_pairs(&self,other:&TriangleBvh)->Vec<(usize,usize)> {
        let mut pairs=Vec::new();
        for (j,b) in other.triangle_bounds.iter().enumerate(){for i in self.query(b){pairs.push((i,j));}}
        pairs.sort_unstable();pairs
    }
}
#[cfg(test)] mod tests {
    use super::*;
    use crate::surface::{AnalyticPrimitive,QualityProfile,tessellate};
    fn boxmesh()->Mesh{tessellate(&AnalyticPrimitive::Box{center:Vec3::new(0.,0.,0.),half:Vec3::new(2.,3.,4.)},QualityProfile::fast()).unwrap().mesh}
    #[test]fn query_matches_brute_force(){let m=boxmesh();let b=TriangleBvh::build(&m).unwrap();assert!(!b.nodes.is_empty());for q in [Aabb{min:Vec3::new(-1.,-1.,-1.),max:Vec3::new(1.,1.,1.)},Aabb{min:Vec3::new(-10.,-10.,-10.),max:Vec3::new(10.,10.,10.)},Aabb{min:Vec3::new(3.,3.,3.),max:Vec3::new(4.,4.,4.)}] {let expected:Vec<usize>=b.triangle_bounds.iter().enumerate().filter(|(_,x)|x.overlaps(&q)).map(|(i,_)|i).collect();assert_eq!(b.query(&q),expected);}}
    #[test]fn pair_query_matches_brute_force(){let a=TriangleBvh::build(&boxmesh()).unwrap();let mut m=boxmesh();for p in &mut m.vertices{p.x+=1.}let b=TriangleBvh::build(&m).unwrap();let expected:Vec<_>=a.triangle_bounds.iter().enumerate().flat_map(|(i,x)|b.triangle_bounds.iter().enumerate().filter_map(move |(j,y)|if x.overlaps(y){Some((i,j))}else{None})).collect();assert_eq!(a.overlapping_pairs(&b),expected);}
    #[test]fn deterministic_and_invalid(){let m=boxmesh();let a=TriangleBvh::build(&m).unwrap();let b=TriangleBvh::build(&m).unwrap();assert_eq!(a.triangle_indices,b.triangle_indices);assert_eq!(a.query(&a.nodes[0].bounds),b.query(&b.nodes[0].bounds));let mut broken=m.clone();broken.faces[0][0]=999;assert_eq!(TriangleBvh::build(&broken).unwrap_err(),"BVH_INVALID_INDEX");}
    #[test]fn large_array_coverage(){let template=boxmesh();let mut m=Mesh::default();
        for i in 0..50 {
            let mut part=template.clone();
            for p in &mut part.vertices {p.x += i as f64 * 3.0;}
            m.append(part).unwrap();
        }let b=TriangleBvh::build(&m).unwrap();let q=Aabb{min:Vec3::new(60.,-2.,-2.),max:Vec3::new(65.,2.,2.)};let brute:Vec<_>=b.triangle_bounds.iter().enumerate().filter_map(|(i,a)|a.overlaps(&q).then_some(i)).collect();assert_eq!(b.query(&q),brute);assert!(b.query(&q).len()<m.faces.len());}
}
