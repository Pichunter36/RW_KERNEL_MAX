// R2: UV-sphere / ellipsoid / analytic frustum and torus mesh algorithms.
use crate::{Mesh,Vec3};
use std::f64::consts::{PI,TAU};

pub(super) fn ellipsoid(r:[f64;3])->Result<Mesh,String>{
    // Poles are single vertices: no degenerates around the UV sphere's Z axis.
    let sides=48usize;let rings=24usize;
    let mut mesh=Mesh::default();mesh.vertices.push(Vec3::new(0.,0.,r[2]));
    for j in 1..rings{let phi=PI*j as f64/rings as f64;
        for i in 0..sides{let a=TAU*i as f64/sides as f64;
            mesh.vertices.push(Vec3::new(r[0]*phi.sin()*a.cos(),r[1]*phi.sin()*a.sin(),r[2]*phi.cos()));
        }
    }
    let bottom=mesh.vertices.len() as u32;mesh.vertices.push(Vec3::new(0.,0.,-r[2]));
    for i in 0..sides{let next=(i+1)%sides;
        mesh.faces.push([0,(i+1) as u32,(next+1) as u32]);
    }
    for j in 0..rings-2{for i in 0..sides{let next=(i+1)%sides;
        let a=(1+j*sides+i) as u32;let b=(1+j*sides+next) as u32;
        let c=(1+(j+1)*sides+i) as u32;let d=(1+(j+1)*sides+next) as u32;
        mesh.faces.push([a,c,d]);mesh.faces.push([a,d,b]);
    }}
    let start=1+(rings-2)*sides;
    for i in 0..sides{let next=(i+1)%sides;
        mesh.faces.push([(start+i) as u32,bottom,(start+next) as u32]);
    }
    Ok(mesh)
}
pub(super) fn frustum(base:f64,top:f64,height:f64,sides:usize)->Result<Mesh,String>{
    if !(3..=256).contains(&sides){return Err("PRIMITIVE_RADIAL_SEGMENTS_RANGE".into());}
    let mut mesh=Mesh::default();
    for (radius,z) in [(base,-height*0.5),(top,height*0.5)]{if radius==0.{continue;}
        for i in 0..sides{let a=TAU*i as f64/sides as f64;
            mesh.vertices.push(Vec3::new(radius*a.cos(),radius*a.sin(),z));}
    }
    // For a cylinder with coincident radii, above loop must still author both rings.
    if (base-top).abs()<1e-12 {
        mesh.vertices.clear();for (radius,z) in [(base,-height*0.5),(top,height*0.5)]{
            for i in 0..sides{let a=TAU*i as f64/sides as f64;
                mesh.vertices.push(Vec3::new(radius*a.cos(),radius*a.sin(),z));}
        }
    }
    let base_center=mesh.vertices.len() as u32;mesh.vertices.push(Vec3::new(0.,0.,-height*0.5));
    let apex_or_top_center=mesh.vertices.len() as u32;
    mesh.vertices.push(Vec3::new(0.,0.,height*0.5));
    for i in 0..sides {let j=(i+1)%sides;let a=i as u32;let b=j as u32;
        mesh.faces.push([base_center,b,a]);
        if top==0. {mesh.faces.push([a,b,apex_or_top_center]);}
        else {let c=(sides+i) as u32;let d=(sides+j) as u32;
            mesh.faces.push([a,b,d]);mesh.faces.push([a,d,c]);
            mesh.faces.push([apex_or_top_center,c,d]);
        }
    }
    Ok(mesh)
}
pub(super) fn torus(major:f64,tube:f64)->Result<Mesh,String>{
    let outer=64usize;let inner=24usize;
    let mut mesh=Mesh::default();
    for i in 0..outer {let a=TAU*i as f64/outer as f64;
        for j in 0..inner {let b=TAU*j as f64/inner as f64;
            let radius=major+tube*b.cos();
            mesh.vertices.push(Vec3::new(radius*a.cos(),radius*a.sin(),tube*b.sin()));
        }
    }
    for i in 0..outer {for j in 0..inner {
        let a=(i*inner+j) as u32;let b=(((i+1)%outer)*inner+j) as u32;
        let c=(((i+1)%outer)*inner+(j+1)%inner) as u32;let d=(i*inner+(j+1)%inner) as u32;
        mesh.faces.push([a,b,c]);mesh.faces.push([a,c,d]);
    }}
    Ok(mesh)
}
