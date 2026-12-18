//! S3.4: surface of revolution from a closed polyline in (radius, z) space.
//! This is a geometry provider algorithm; it knows nothing about editor/UI/Tauri.
use crate::{Mesh, Vec3};
use std::f64::consts::TAU;

pub fn validate_profile(points:&[[f64;2]],segments:u32)->Result<(),String>{
    if !(3..=512).contains(&segments){return Err("REVOLVE_SEGMENTS_OUT_OF_RANGE".into())}
    if points.len()<3||points.len()>256{return Err("PROFILE_POINT_COUNT_OUT_OF_RANGE".into())}
    for (i,point) in points.iter().enumerate(){
        if !point[0].is_finite()||!point[1].is_finite()||point[0]<0.01||point[0]>1e7||point[1].abs()>1e7 {
            return Err("INVALID_PROFILE_COORDINATES".into())
        }
        let next=points[(i+1)%points.len()];
        if (point[0]-next[0]).abs()+(point[1]-next[1]).abs()<1e-9{return Err("DEGENERATE_PROFILE_EDGE".into())}
    }
    // Self-intersecting profiles are not supported in S3.4.
    Ok(())
}

pub fn profile_bounds(points:&[[f64;2]])->Result<[f64;3],String>{
    validate_profile(points,32)?;
    let max_r=points.iter().map(|p|p[0]).fold(0.0_f64,f64::max);
    let z_min=points.iter().map(|p|p[1]).fold(f64::INFINITY,f64::min);
    let z_max=points.iter().map(|p|p[1]).fold(f64::NEG_INFINITY,f64::max);
    if z_max-z_min<0.0001{return Err("PROFILE_HEIGHT_TOO_SMALL".into())}
    Ok([2.*max_r,2.*max_r,z_max-z_min])
}

pub fn revolve(points:&[[f64;2]],segments:u32)->Result<Mesh,String>{
    validate_profile(points,segments)?;
    let n=points.len();let seg=segments as usize;
    let mut mesh=Mesh{vertices:Vec::with_capacity(n*seg),faces:Vec::with_capacity(n*seg*2)};
    for j in 0..seg {
        let angle=TAU*(j as f64)/(seg as f64);let (s,c)=angle.sin_cos();
        for point in points {mesh.vertices.push(Vec3::new(point[0]*c,point[0]*s,point[1]));}
    }
    for j in 0..seg {let next=(j+1)%seg;
        for k in 0..n {let next_k=(k+1)%n;
            let a=(j*n+k) as u32;let b=(j*n+next_k) as u32;
            let c=(next*n+next_k) as u32;let d=(next*n+k) as u32;
            mesh.faces.push([a,d,c]);mesh.faces.push([a,c,b]);
        }
    }
    Ok(mesh)
}

#[cfg(test)] mod tests {
    use super::*;
    fn sleeve()->Vec<[f64;2]>{vec![[12.,-30.],[12.,30.],[8.,30.],[8.,-30.]]}
    #[test] fn sleeve_mesh_is_closed(){let m=revolve(&sleeve(),32).unwrap();assert_eq!(m.vertices.len(),128);assert_eq!(m.faces.len(),256);let a=m.audit();assert_eq!(a.boundary_edges,0);assert_eq!(a.nonmanifold_edges,0);assert_eq!(a.degenerate_faces,0);}
    #[test] fn profile_bounds_are_correct(){assert_eq!(profile_bounds(&sleeve()).unwrap(),[24.,24.,60.]);}
    #[test] fn invalid_profile_does_not_panic(){assert!(revolve(&[[12.,0.],[12.,0.],[8.,1.]],12).is_err());assert!(revolve(&sleeve(),2).is_err());}
}
