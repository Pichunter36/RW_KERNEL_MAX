// R2: canonical Platonic solids and derived dual dodecahedron.
use crate::{Mesh,Vec3};
use super::PrimitiveSolid;

#[derive(Copy,Clone,Debug,PartialEq,Eq)]
pub(super) enum PlatonicKind{Tetrahedron,Octahedron,Dodecahedron,Icosahedron}
pub(super) fn polyhedron_dimensions(solid:&PrimitiveSolid)->Result<[f64;3],String>{
    let vertices=match solid{
        PrimitiveSolid::Tetrahedron{radius_mm:r}=>platonic_vertices(PlatonicKind::Tetrahedron,*r),
        PrimitiveSolid::Octahedron{radius_mm:r}=>platonic_vertices(PlatonicKind::Octahedron,*r),
        PrimitiveSolid::Dodecahedron{radius_mm:r}=>platonic_vertices(PlatonicKind::Dodecahedron,*r),
        PrimitiveSolid::Icosahedron{radius_mm:r}=>platonic_vertices(PlatonicKind::Icosahedron,*r),
        _=>return Err("POLYHEDRON_DIMENSIONS_UNSUPPORTED".into())
    };
    Ok(bounds_of(&vertices))
}
pub(super) fn bounds_of(vertices:&[Vec3])->[f64;3]{
    let (mut minx,mut maxx,mut miny,mut maxy,mut minz,mut maxz)=(f64::INFINITY,f64::NEG_INFINITY,f64::INFINITY,f64::NEG_INFINITY,f64::INFINITY,f64::NEG_INFINITY);
    for v in vertices{minx=minx.min(v.x);maxx=maxx.max(v.x);miny=miny.min(v.y);maxy=maxy.max(v.y);minz=minz.min(v.z);maxz=maxz.max(v.z);}
    [maxx-minx,maxy-miny,maxz-minz]
}
fn v3(x:f64,y:f64,z:f64)->Vec3{Vec3::new(x,y,z)}
fn dot(a:Vec3,b:Vec3)->f64{a.x*b.x+a.y*b.y+a.z*b.z}
fn cross(a:Vec3,b:Vec3)->Vec3{Vec3::new(a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x)}
fn platonic_vertices(kind:PlatonicKind,radius:f64)->Vec<Vec3>{
    let phi=(1.+5_f64.sqrt())*0.5;
    match kind{
        PlatonicKind::Tetrahedron=>{
            let s=radius/3_f64.sqrt();
            vec![v3( s, s, s),v3(-s,-s, s),v3(-s, s,-s),v3( s,-s,-s)]
        },
        PlatonicKind::Octahedron=>vec![v3(radius,0.,0.),v3(-radius,0.,0.),v3(0.,radius,0.),v3(0.,-radius,0.),v3(0.,0.,radius),v3(0.,0.,-radius)],
        PlatonicKind::Icosahedron=>{
            let n=(1.+phi*phi).sqrt();let s=radius/n;
            vec![
                v3(-1., phi,0.),v3( 1., phi,0.),v3(-1.,-phi,0.),v3( 1.,-phi,0.),
                v3(0.,-1., phi),v3(0., 1., phi),v3(0.,-1.,-phi),v3(0., 1.,-phi),
                v3( phi,0.,-1.),v3( phi,0., 1.),v3(-phi,0.,-1.),v3(-phi,0., 1.),
            ].into_iter().map(|p|v3(p.x*s,p.y*s,p.z*s)).collect()
        },
        PlatonicKind::Dodecahedron=>{
            let a=1./phi;let b=phi;let raw=vec![
                v3(-1.,-1.,-1.),v3(-1.,-1., 1.),v3(-1., 1.,-1.),v3(-1., 1., 1.),
                v3( 1.,-1.,-1.),v3( 1.,-1., 1.),v3( 1., 1.,-1.),v3( 1., 1., 1.),
                v3(0.,-a,-b),v3(0.,-a, b),v3(0., a,-b),v3(0., a, b),
                v3(-a,-b,0.),v3(-a, b,0.),v3( a,-b,0.),v3( a, b,0.),
                v3(-b,0.,-a),v3( b,0.,-a),v3(-b,0., a),v3( b,0., a),
            ];
            let s=radius/3_f64.sqrt();raw.into_iter().map(|p|v3(p.x*s,p.y*s,p.z*s)).collect()
        }
    }
}
pub(super) fn regular_polyhedron(kind:PlatonicKind,radius:f64)->Result<Mesh,String>{
    let vertices=platonic_vertices(kind,radius);
    match kind{
        PlatonicKind::Tetrahedron=>mesh_from_faces(vertices,&[vec![0,2,1],vec![0,1,3],vec![0,3,2],vec![1,2,3]]),
        PlatonicKind::Octahedron=>mesh_from_faces(vertices,&[vec![0,4,2],vec![2,4,1],vec![1,4,3],vec![3,4,0],vec![0,2,5],vec![2,1,5],vec![1,3,5],vec![3,0,5]]),
        PlatonicKind::Icosahedron=>mesh_from_faces(vertices,&[
            vec![0,11,5],vec![0,5,1],vec![0,1,7],vec![0,7,10],vec![0,10,11],
            vec![1,5,9],vec![5,11,4],vec![11,10,2],vec![10,7,6],vec![7,1,8],
            vec![3,9,4],vec![3,4,2],vec![3,2,6],vec![3,6,8],vec![3,8,9],
            vec![4,9,5],vec![2,4,11],vec![6,2,10],vec![8,6,7],vec![9,8,1]
        ]),
        PlatonicKind::Dodecahedron=>dodecahedron_mesh(radius)
    }
}
fn mesh_from_faces(vertices:Vec<Vec3>,faces:&[Vec<usize>])->Result<Mesh,String>{
    let mut mesh=Mesh::default();mesh.vertices=vertices;
    for face in faces{
        if face.len()<3{continue;}
        let centroid=face.iter().fold(Vec3::new(0.,0.,0.),|acc,&i|Vec3::new(acc.x+mesh.vertices[i].x,acc.y+mesh.vertices[i].y,acc.z+mesh.vertices[i].z));
        let centroid=Vec3::new(centroid.x/face.len() as f64,centroid.y/face.len() as f64,centroid.z/face.len() as f64);
        for i in 1..face.len()-1{
            let a=face[0] as u32;let mut b=face[i] as u32;let mut c=face[i+1] as u32;
            let pa=mesh.vertices[a as usize];let pb=mesh.vertices[b as usize];let pc=mesh.vertices[c as usize];
            let n=cross(pb-pa,pc-pa);
            if dot(n,centroid)<0.{std::mem::swap(&mut b,&mut c);}
            mesh.faces.push([a,b,c]);
        }
    }
    Ok(mesh)
}
fn dodecahedron_mesh(radius:f64)->Result<Mesh,String>{
    let ico=platonic_vertices(PlatonicKind::Icosahedron,1.0);
    let ico_faces=[
        [0usize,11,5],[0,5,1],[0,1,7],[0,7,10],[0,10,11],[1,5,9],[5,11,4],[11,10,2],[10,7,6],[7,1,8],
        [3,9,4],[3,4,2],[3,2,6],[3,6,8],[3,8,9],[4,9,5],[2,4,11],[6,2,10],[8,6,7],[9,8,1]
    ];
    let mut verts=Vec::with_capacity(20);
    for face in ico_faces{
        let c=Vec3::new((ico[face[0]].x+ico[face[1]].x+ico[face[2]].x)/3.,(ico[face[0]].y+ico[face[1]].y+ico[face[2]].y)/3.,(ico[face[0]].z+ico[face[1]].z+ico[face[2]].z)/3.);
        let len=(c.x*c.x+c.y*c.y+c.z*c.z).sqrt();let s=radius/len;verts.push(v3(c.x*s,c.y*s,c.z*s));
    }
    let mut faces:Vec<Vec<usize>>=Vec::with_capacity(12);
    for vi in 0..ico.len(){
        let mut incident:Vec<usize>=ico_faces.iter().enumerate().filter_map(|(fi,f)|if f.contains(&vi){Some(fi)}else{None}).collect();
        let n=ico[vi];
        let first=verts[incident[0]];
        let mut tangent=Vec3::new(first.x-n.x*dot(n,first),first.y-n.y*dot(n,first),first.z-n.z*dot(n,first));
        let tlen=(tangent.x*tangent.x+tangent.y*tangent.y+tangent.z*tangent.z).sqrt();tangent=Vec3::new(tangent.x/tlen,tangent.y/tlen,tangent.z/tlen);
        let bitangent=cross(n,tangent);
        incident.sort_by(|&a,&b|{
            let pa=verts[a];let pb=verts[b];
            let va=Vec3::new(pa.x-n.x*dot(n,pa),pa.y-n.y*dot(n,pa),pa.z-n.z*dot(n,pa));
            let vb=Vec3::new(pb.x-n.x*dot(n,pb),pb.y-n.y*dot(n,pb),pb.z-n.z*dot(n,pb));
            let aa=dot(va,bitangent).atan2(dot(va,tangent));
            let bb=dot(vb,bitangent).atan2(dot(vb,tangent));
            aa.partial_cmp(&bb).unwrap()
        });
        faces.push(incident);
    }
    mesh_from_faces(verts,&faces)
}
