// R2: exact regular-polygon dimensions and N-prism / N-frustum / wedge meshing.
use crate::{Mesh,Vec3};
use std::f64::consts::{PI,TAU};
use super::{positive,PolygonSizeMode};

pub(super) fn radius_of(sides:u32,size:f64,mode:PolygonSizeMode,allow_zero:bool)->Result<f64,String>{
    if !(3..=64).contains(&sides){return Err("POLYGON_SIDES_RANGE".into())}
    if allow_zero&&size==0. {return Ok(0.)}
    positive(size)?;
    let a=PI/sides as f64;
    if mode==PolygonSizeMode::AcrossFlats&&sides%2!=0{return Err("POLYGON_ACROSS_FLATS_REQUIRES_EVEN_N".into())}
    let radius=match mode{
        PolygonSizeMode::Circumradius=>size,
        PolygonSizeMode::Inradius=>size/a.cos(),
        PolygonSizeMode::AcrossFlats=>size/(2.*a.cos()),
        PolygonSizeMode::Edge=>size/(2.*a.sin())
    };
    positive(radius)
}
fn polygon_ring(n:u32,r:f64,rotation_deg:f64,z:f64)->Result<Vec<Vec3>,String>{
    if !rotation_deg.is_finite()||rotation_deg.abs()>1e8{return Err("POLYGON_ROTATION_INVALID".into())}
    let offset=rotation_deg.to_radians();
    Ok((0..n).map(|j|{let a=offset+TAU*j as f64/n as f64;Vec3::new(r*a.cos(),r*a.sin(),z)}).collect())
}
pub(super) fn polygon_bounds(sides:u32,r:f64,rotation_deg:f64)->Result<[f64;2],String>{
    let v=polygon_ring(sides,r,rotation_deg,0.)?;
    let (mut lowx,mut highx,mut lowy,mut highy)=(f64::INFINITY,f64::NEG_INFINITY,f64::INFINITY,f64::NEG_INFINITY);
    for p in v {lowx=lowx.min(p.x);highx=highx.max(p.x);lowy=lowy.min(p.y);highy=highy.max(p.y);}
    Ok([highx-lowx,highy-lowy])
}
// F1.3: exact polygonal solids; no authored sampled vertices. Shared N-prism / N-frustum / N-pyramid.
pub(super) fn polygonal_frustum(n:u32,base:f64,top:f64,height:f64,rotation_deg:f64)->Result<Mesh,String>{
    let mut mesh=Mesh::default();
    let bottom=polygon_ring(n,base,rotation_deg,-height*0.5)?;
    mesh.vertices.extend(bottom);
    if top>0.{mesh.vertices.extend(polygon_ring(n,top,rotation_deg,height*0.5)?);}
    let apex=if top==0.{let i=mesh.vertices.len() as u32;mesh.vertices.push(Vec3::new(0.,0.,height*0.5));Some(i)}else{None};
    let bottom_center=mesh.vertices.len() as u32;mesh.vertices.push(Vec3::new(0.,0.,-height*0.5));
    let top_center=if top>0.{let i=mesh.vertices.len() as u32;mesh.vertices.push(Vec3::new(0.,0.,height*0.5));Some(i)}else{None};
    let n=n as usize;
    for i in 0..n {
        let next=(i+1)%n;let a=i as u32;let b=next as u32;
        mesh.faces.push([bottom_center,b,a]);
        if let Some(pole)=apex {mesh.faces.push([a,b,pole]);}
        else {
            let c=(n+i) as u32;let d=(n+next) as u32;
            mesh.faces.push([a,b,d]);mesh.faces.push([a,d,c]);
            mesh.faces.push([top_center.expect("top ring has top center"),c,d]);
        }
    }
    Ok(mesh)
}
pub(super) fn wedge(w:f64,d:f64,h:f64)->Result<Mesh,String>{
    // Right triangular prism: width X, depth Y, vertical Z. Centered local origin.
    let mut mesh=Mesh::default();
    let points=[[-w/2.,-h/2.],[w/2.,-h/2.],[-w/2.,h/2.]];
    for y in [-d/2.,d/2.] {for p in points {mesh.vertices.push(Vec3::new(p[0],y,p[1]));}}
    // XZ section is CCW when viewed from -Y; winding is explicitly audited.
    mesh.faces.extend_from_slice(&[[0,1,2],[3,5,4],
       [0,3,4],[0,4,1],[1,4,5],[1,5,2],[2,5,3],[2,3,0]]);
    Ok(mesh)
}
