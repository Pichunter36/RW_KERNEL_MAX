//! F1: canonical analytic 3D primitive authoring payload and closed CPU mesh.
//! Source values are never inferred from triangle vertices or viewport transforms.
use serde::{Serialize,Deserialize};
use crate::Mesh;

#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(tag="shape",rename_all="camelCase")]
pub enum PrimitiveSolid {
    Plane { size_u_mm:f64, size_v_mm:f64, segments_u:u32, segments_v:u32 },
    Sphere { radius_mm:f64 },
    Ellipsoid { radii_mm:[f64;3] },
    Frustum { base_radius_mm:f64, top_radius_mm:f64, height_mm:f64 },
    Torus { major_radius_mm:f64, tube_radius_mm:f64 },
    SphericalCap { radius_mm:f64, height_mm:f64 },
    Capsule { radius_mm:f64, total_length_mm:f64 },
    PrismN { sides:u32, size_mm:f64, size_mode:PolygonSizeMode, height_mm:f64, rotation_deg:f64 },
    FrustumN { sides:u32, bottom_size_mm:f64, top_size_mm:f64, size_mode:PolygonSizeMode, height_mm:f64, rotation_deg:f64 },
    Wedge { width_mm:f64, depth_mm:f64, height_mm:f64 },
    Tetrahedron { radius_mm:f64 },
    Octahedron { radius_mm:f64 },
    Dodecahedron { radius_mm:f64 },
    Icosahedron { radius_mm:f64 },
    Icosphere { radius_mm:f64, subdivisions:u32 },
}
/// Reuse the RegularPolygon dimensional semantics. Across-flats requires an even N.
#[derive(Copy,Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub enum PolygonSizeMode { Circumradius, Inradius, AcrossFlats, Edge }
impl PolygonSizeMode {
    pub fn from_str(value:&str)->Result<Self,String>{match value{
        "circumradius"=>Ok(Self::Circumradius),"inradius"=>Ok(Self::Inradius),
        "acrossFlats"=>Ok(Self::AcrossFlats),"edge"=>Ok(Self::Edge),
        _=>Err("POLYGON_SIZE_MODE_UNKNOWN".into())}}
}

mod basic;
mod plane;
mod rounded;
mod polygonal;
mod platonic;
mod icosphere;
#[cfg(test)] mod tests;

use self::basic::{ellipsoid,frustum,torus};
use self::plane::plane;
use self::rounded::{spherical_cap,capsule};
use self::polygonal::{radius_of,polygon_bounds,polygonal_frustum,wedge};
use self::platonic::{regular_polyhedron,polyhedron_dimensions,PlatonicKind};
use self::icosphere::icosphere;
pub use self::icosphere::ICOSPHERE_MAX_SUBDIVISIONS;

fn positive(v:f64)->Result<f64,String>{if !v.is_finite()||v<0.001||v>1e8{Err("PRIMITIVE_FIELD_RANGE".into())}else{Ok(v)}}
impl PrimitiveSolid {
    pub fn dimensions(&self)->Result<[f64;3],String>{
        let d=match self {
            Self::Plane{size_u_mm:u,size_v_mm:v,segments_u:su,segments_v:sv}=>{
                positive(*u)?;positive(*v)?;
                if !(1..=256).contains(su)||!(1..=256).contains(sv){return Err("PLANE_SEGMENTS_RANGE".into())}
                // This is an open mathematical surface, exactly Z=0. The existing
                // positive-XYZ GeometrySource bounding envelope needs a nonzero Z.
                // This epsilon is ONLY metadata, never mesh thickness.
                [*u,*v,0.001]
            },
            Self::Sphere{radius_mm:r}=>{positive(*r)?;[2.*r,2.*r,2.*r]},
            Self::Ellipsoid{radii_mm:r}=>{for v in r{positive(*v)?;}[2.*r[0],2.*r[1],2.*r[2]]},
            Self::Frustum{base_radius_mm:b,top_radius_mm:t,height_mm:h}=>{
                positive(*b)?;positive(*h)?;
                if !t.is_finite()||*t<0.||*t>1e8{return Err("PRIMITIVE_FIELD_RANGE".into())}
                let radius=b.max(*t);[2.*radius,2.*radius,*h]
            },
            Self::SphericalCap{radius_mm:r,height_mm:h}=>{
                positive(*r)?;positive(*h)?;
                if *h>2.*r{return Err("SPHERICAL_CAP_HEIGHT_RANGE".into())}
                let width=if h>=r{2.*r}else{2.*(h*(2.*r-h)).sqrt()};
                [width,width,*h]
            },
            Self::Capsule{radius_mm:r,total_length_mm:l}=>{
                positive(*r)?;positive(*l)?;
                if *l<2.*r{return Err("CAPSULE_LENGTH_RANGE".into())}
                [2.*r,2.*r,*l]
            },
            Self::PrismN{sides,size_mm,size_mode,height_mm,rotation_deg}=>{
                positive(*height_mm)?;let r=radius_of(*sides,*size_mm,*size_mode,false)?;
                let xy=polygon_bounds(*sides,r,*rotation_deg)?;[xy[0],xy[1],*height_mm]
            },
            Self::FrustumN{sides,bottom_size_mm,top_size_mm,size_mode,height_mm,rotation_deg}=>{
                positive(*height_mm)?;let rb=radius_of(*sides,*bottom_size_mm,*size_mode,false)?;
                let rt=radius_of(*sides,*top_size_mm,*size_mode,true)?;
                let xy=polygon_bounds(*sides,rb.max(rt),*rotation_deg)?;[xy[0],xy[1],*height_mm]
            },
            Self::Wedge{width_mm,depth_mm,height_mm}=>{
                positive(*width_mm)?;positive(*depth_mm)?;positive(*height_mm)?;
                [*width_mm,*depth_mm,*height_mm]
            },
            Self::Tetrahedron{radius_mm:r}|Self::Octahedron{radius_mm:r}|Self::Dodecahedron{radius_mm:r}|Self::Icosahedron{radius_mm:r}=>{
                positive(*r)?;polyhedron_dimensions(self)?
            },
            Self::Icosphere{radius_mm:r,subdivisions:level}=>{
                positive(*r)?;
                if *level>ICOSPHERE_MAX_SUBDIVISIONS{return Err("ICOSPHERE_SUBDIVISIONS_RANGE".into());}
                // Base icosahedron has max coordinate phi/sqrt(1+phi²)*R.
                // First subdivision puts projected edge midpoints on each main
                // axis; the exact AABB is then [-R,R] on all three axes.
                let p=(1.+5_f64.sqrt())*0.5;
                let d=if *level==0{2.*r*p/(1.+p*p).sqrt()}else{2.*r};
                [d,d,d]
            },
            Self::Torus{major_radius_mm:r,tube_radius_mm:t}=>{
                positive(*r)?;positive(*t)?;
                if t>=r{return Err("TORUS_SELF_INTERSECTION".into())}
                [2.*(r+t),2.*(r+t),2.*t]
            }
        };
        if d.iter().any(|v|!v.is_finite()||*v>1e8){return Err("PRIMITIVE_DIMENSION_RANGE".into())}
        Ok(d)
    }
    pub fn matches_kind(&self,kind:&str)->bool{matches!((kind,self),
        ("plane",Self::Plane{..})|("sphere",Self::Sphere{..})|("ellipsoid",Self::Ellipsoid{..})|
        ("frustum",Self::Frustum{..})|("torus",Self::Torus{..})|
        ("spherical_cap",Self::SphericalCap{..})|("capsule",Self::Capsule{..})|
        ("prism_n",Self::PrismN{..})|("frustum_n",Self::FrustumN{..})|
        ("wedge",Self::Wedge{..})|("tetrahedron",Self::Tetrahedron{..})|
        ("octahedron",Self::Octahedron{..})|("dodecahedron",Self::Dodecahedron{..})|
        ("icosahedron",Self::Icosahedron{..})|("icosphere",Self::Icosphere{..})) ||
        matches!((kind,self),("hemisphere",Self::SphericalCap{radius_mm,height_mm}) if radius_mm==height_mm)}
    /// Supplied only by authored operation evaluation. Old persisted solids keep
    /// their canonical 48-sided frustum when the optional field is absent.
    pub fn mesh_with_radial_segments(&self,segments:Option<u32>)->Result<Mesh,String>{
        if let Some(n)=segments{if !(3..=256).contains(&n){return Err("PRIMITIVE_RADIAL_SEGMENTS_RANGE".into());}}
        if let Self::Frustum{base_radius_mm:b,top_radius_mm:t,height_mm:h}=self{
            self.dimensions()?;
            return frustum(*b,*t,*h,segments.unwrap_or(48) as usize);
        }
        self.mesh()
    }
    pub fn mesh(&self)->Result<Mesh,String>{
        // Icosphere has level-dependent exact AABB. Avoid constructing the mesh
        // twice: once for bounds and once for output. Both use the same authoring payload.
        if let Self::Icosphere{radius_mm,subdivisions}=self {
            positive(*radius_mm)?;return icosphere(*radius_mm,*subdivisions);
        }
        self.dimensions()?;
        match self{
            Self::Plane{size_u_mm:u,size_v_mm:v,segments_u:su,segments_v:sv}=>plane(*u,*v,*su,*sv),
            Self::Sphere{radius_mm:r}=>ellipsoid([*r;3]),
            Self::Ellipsoid{radii_mm:r}=>ellipsoid(*r),
            Self::Frustum{base_radius_mm:b,top_radius_mm:t,height_mm:h}=>frustum(*b,*t,*h,48),
            Self::Torus{major_radius_mm:r,tube_radius_mm:t}=>torus(*r,*t),
            Self::SphericalCap{radius_mm:r,height_mm:h}=>spherical_cap(*r,*h),
            Self::Capsule{radius_mm:r,total_length_mm:l}=>capsule(*r,*l),
            Self::PrismN{sides,size_mm,size_mode,height_mm,rotation_deg}=>{
                let radius=radius_of(*sides,*size_mm,*size_mode,false)?;
                polygonal_frustum(*sides,radius,radius,*height_mm,*rotation_deg)
            },
            Self::FrustumN{sides,bottom_size_mm,top_size_mm,size_mode,height_mm,rotation_deg}=>{
                let rb=radius_of(*sides,*bottom_size_mm,*size_mode,false)?;
                let rt=radius_of(*sides,*top_size_mm,*size_mode,true)?;
                polygonal_frustum(*sides,rb,rt,*height_mm,*rotation_deg)
            },
            Self::Wedge{width_mm,depth_mm,height_mm}=>wedge(*width_mm,*depth_mm,*height_mm),
            Self::Tetrahedron{radius_mm:r}=>regular_polyhedron(PlatonicKind::Tetrahedron,*r),
            Self::Octahedron{radius_mm:r}=>regular_polyhedron(PlatonicKind::Octahedron,*r),
            Self::Dodecahedron{radius_mm:r}=>regular_polyhedron(PlatonicKind::Dodecahedron,*r),
            Self::Icosahedron{radius_mm:r}=>regular_polyhedron(PlatonicKind::Icosahedron,*r),
            Self::Icosphere{..}=>unreachable!("handled by the Icosphere branch above")
        }
    }
}
