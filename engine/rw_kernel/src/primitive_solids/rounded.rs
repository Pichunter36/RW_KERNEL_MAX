// R2: spherical segments and capsules sharing the revolved-ring topology.
use crate::{Mesh,Vec3};
use std::f64::consts::{PI,TAU};
use super::basic::ellipsoid;

// F1.2: revolved surfaces use a *single* pole vertex at either end.
// The last fan is either a flat cap (SphericalCap) or a curved pole (Capsule).
// No authored point lists are stored in the document; rings are derived mesh only.
fn revolved_rings(top_z:f64,rings:&[(f64,f64)],bottom_z:f64)->Result<Mesh,String>{
    if rings.is_empty(){return Err("PRIMITIVE_MESH_RINGS_EMPTY".into())}
    let sides=48usize;
    let mut mesh=Mesh::default();
    mesh.vertices.push(Vec3::new(0.,0.,top_z));
    for &(radius,z) in rings {
        if !radius.is_finite()||radius<=0.||!z.is_finite(){return Err("PRIMITIVE_MESH_RING_INVALID".into())}
        for i in 0..sides {
            let a=TAU*i as f64/sides as f64;
            mesh.vertices.push(Vec3::new(radius*a.cos(),radius*a.sin(),z));
        }
    }
    let bottom=mesh.vertices.len() as u32;
    mesh.vertices.push(Vec3::new(0.,0.,bottom_z));
    for i in 0..sides {let j=(i+1)%sides;
        mesh.faces.push([0,(i+1) as u32,(j+1) as u32]);
    }
    for ring in 0..(rings.len()-1) {for i in 0..sides {
        let j=(i+1)%sides;
        let a=(1+ring*sides+i) as u32;
        let b=(1+ring*sides+j) as u32;
        let c=(1+(ring+1)*sides+i) as u32;
        let d=(1+(ring+1)*sides+j) as u32;
        mesh.faces.push([a,c,d]);mesh.faces.push([a,d,b]);
    }}
    let start=1+(rings.len()-1)*sides;
    for i in 0..sides {let j=(i+1)%sides;
        mesh.faces.push([(start+i) as u32,bottom,(start+j) as u32]);
    }
    Ok(mesh)
}
pub(super) fn spherical_cap(radius:f64,height:f64)->Result<Mesh,String>{
    // Height is measured from the north pole towards the cut plane; at 2R
    // there is no planar cap, so reuse the ordinary exact-pole sphere mesh.
    if height==2.*radius{return ellipsoid([radius;3])}
    let theta=(1.-height/radius).acos();
    let steps=((24.*theta/PI).ceil() as usize).max(2);
    let mut angles=(1..=steps).map(|j|theta*j as f64/steps as f64).collect::<Vec<_>>();
    // For caps larger than a hemisphere, include the equator exactly: the
    // true radial bound is R, not the smaller radius at the cutting circle.
    if height>radius {
        angles.push(PI*0.5);
        angles.sort_by(|a,b|a.partial_cmp(b).expect("finite cap angles"));
        angles.dedup_by(|a,b|(*a-*b).abs()<1e-10);
    }
    let sphere_center=height*0.5-radius;
    let rings=angles.iter().map(|theta|(radius*theta.sin(),sphere_center+radius*theta.cos())).collect::<Vec<_>>();
    revolved_rings(height*0.5,&rings,-height*0.5)
}
pub(super) fn capsule(radius:f64,total_length:f64)->Result<Mesh,String>{
    let straight=total_length-2.*radius;
    if straight==0.{return ellipsoid([radius;3])}
    let steps=12usize;
    let mut rings=Vec::with_capacity(steps*2);
    for j in 1..=steps {
        let t=(PI*0.5)*j as f64/steps as f64;
        rings.push((radius*t.sin(),straight*0.5+radius*t.cos()));
    }
    for j in 0..steps {
        let t=(PI*0.5)*j as f64/steps as f64;
        rings.push((radius*t.cos(),-straight*0.5-radius*t.sin()));
    }
    revolved_rings(total_length*0.5,&rings,-total_length*0.5)
}
