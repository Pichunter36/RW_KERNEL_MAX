// R2: indexed subdivided Icosahedron; midpoint cache preserves shared topology.
use crate::{Mesh,Vec3};
use std::collections::BTreeMap;
use super::positive;
use super::platonic::{regular_polyhedron,PlatonicKind};

// F1.5: an indexed geodesic Icosphere. Authored fields are Radius and
// Subdivision Level only. Vertex positions and midpoint identities are derived.
// A shared edge midpoint is created exactly once per level, preserving manifold
// topology; every new vertex is projected to the exact authored radius.
pub const ICOSPHERE_MAX_SUBDIVISIONS:u32=5;
fn midpoint_projected(mesh:&mut Mesh,cache:&mut BTreeMap<(u32,u32),u32>,a:u32,b:u32,radius:f64)->u32{
    let edge=(a.min(b),a.max(b));
    if let Some(&index)=cache.get(&edge){return index;}
    let pa=mesh.vertices[a as usize];let pb=mesh.vertices[b as usize];
    let middle=Vec3::new((pa.x+pb.x)*0.5,(pa.y+pb.y)*0.5,(pa.z+pb.z)*0.5);
    let length=(middle.x*middle.x+middle.y*middle.y+middle.z*middle.z).sqrt();
    let ratio=radius/length;
    let index=mesh.vertices.len() as u32;
    mesh.vertices.push(Vec3::new(middle.x*ratio,middle.y*ratio,middle.z*ratio));
    cache.insert(edge,index);index
}
pub(super) fn icosphere(radius:f64,level:u32)->Result<Mesh,String>{
    positive(radius)?;
    if level>ICOSPHERE_MAX_SUBDIVISIONS{return Err("ICOSPHERE_SUBDIVISIONS_RANGE".into());}
    let mut mesh=regular_polyhedron(PlatonicKind::Icosahedron,radius)?;
    for _ in 0..level{
        let faces=std::mem::take(&mut mesh.faces);
        let mut cache=BTreeMap::new();
        mesh.faces.reserve(faces.len()*4);
        for [a,b,c] in faces{
            let ab=midpoint_projected(&mut mesh,&mut cache,a,b,radius);
            let bc=midpoint_projected(&mut mesh,&mut cache,b,c,radius);
            let ca=midpoint_projected(&mut mesh,&mut cache,c,a,radius);
            mesh.faces.extend([[a,ab,ca],[b,bc,ab],[c,ca,bc],[ab,bc,ca]]);
        }
    }
    Ok(mesh)
}
