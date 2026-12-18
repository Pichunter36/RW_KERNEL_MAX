//! Planar open mesh: local U=X, V=Y, Z=0. This is not a closed solid.
use crate::{Mesh,Vec3};

pub(super) fn plane(size_u:f64,size_v:f64,segments_u:u32,segments_v:u32)->Result<Mesh,String>{
    // The caller validates authored semantic ranges in PrimitiveSolid::dimensions.
    let cols=segments_u as usize+1;
    let rows=segments_v as usize+1;
    let mut mesh=Mesh{vertices:Vec::with_capacity(cols*rows),faces:Vec::with_capacity(2*segments_u as usize*segments_v as usize)};
    for v in 0..rows{
        let y=size_v*(v as f64/segments_v as f64-0.5);
        for u in 0..cols{
            let x=size_u*(u as f64/segments_u as f64-0.5);
            mesh.vertices.push(Vec3::new(x,y,0.));
        }
    }
    for v in 0..segments_v as usize {for u in 0..segments_u as usize {
        let a=(v*cols+u) as u32;
        let b=a+1;
        let c=a+cols as u32;
        let d=c+1;
        // Counter-clockwise when viewed from +Z (normal +Z).
        mesh.faces.push([a,b,d]);
        mesh.faces.push([a,d,c]);
    }}
    Ok(mesh)
}
