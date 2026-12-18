//! Stage S0: precision-scalable analytic primitive tessellation.
//! No SDF sampling, Boolean solver, or OCCT dependency.
use crate::{Mesh, Vec3};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QualityProfile {
    /// Maximum radial chord deviation in millimeters.
    pub chord_error_mm: f64,
    /// Maximum turning angle of adjacent cylindrical segments in radians.
    pub angle_rad: f64,
    /// Upper bound to prevent unbounded output size.
    pub max_segments: usize,
}
impl QualityProfile {
    pub fn fast() -> Self { Self { chord_error_mm: 0.5, angle_rad: 0.35, max_segments: 128 } }
    pub fn working() -> Self { Self { chord_error_mm: 0.1, angle_rad: 0.15, max_segments: 512 } }
    pub fn final_quality() -> Self { Self { chord_error_mm: 0.01, angle_rad: 0.05, max_segments: 4096 } }
    pub fn validate(self) -> Result<Self, String> {
        if !self.chord_error_mm.is_finite() || self.chord_error_mm<=0.0 ||
           !self.angle_rad.is_finite() || self.angle_rad<=0.0 || self.angle_rad>std::f64::consts::PI ||
           self.max_segments<3 || self.max_segments>16384 {
            return Err("INVALID_QUALITY_PROFILE".into());
        }
        Ok(self)
    }
    pub fn cylinder_segments(self, radius_mm:f64) -> Result<usize,String> {
        self.validate()?;
        if !radius_mm.is_finite() || radius_mm<=0.0 {return Err("INVALID_CYLINDER_RADIUS".into());}
        let max_angle_by_chord=if self.chord_error_mm>=radius_mm {TAU/3.0} else {
            2.0*(1.0-self.chord_error_mm/radius_mm).clamp(-1.0,1.0).acos()
        };
        let step=self.angle_rad.min(max_angle_by_chord);
        let required=(TAU/step).ceil().max(3.0);
        if !required.is_finite() || required>self.max_segments as f64 {
            return Err("QUALITY_SEGMENT_BUDGET_EXCEEDED".into());
        }
        Ok(required as usize)
    }
}

#[derive(Clone, Debug)]
pub enum AnalyticPrimitive {
    Box { center: Vec3, half: Vec3 },
    CylinderZ { center: Vec3, radius_mm:f64, half_height_mm:f64 },
}

/// Compact producer-owned ranges in the emitted triangle order. A role is
/// NOT an authored feature UID until qualified by the actual topology scope.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct SurfaceRoleSection { pub role:&'static str, pub first_triangle:usize, pub triangle_count:usize }
pub struct SurfaceOutput { pub mesh: Mesh, pub primitive_key: String, pub segments: usize, pub surface_roles:Vec<SurfaceRoleSection> }

pub fn tessellate(primitive:&AnalyticPrimitive, profile:QualityProfile) -> Result<SurfaceOutput,String> {
    profile.validate()?;
    match primitive {
        AnalyticPrimitive::Box{center,half} => {
            if !center.is_finite() || !half.is_finite() || half.x<=0.0 || half.y<=0.0 || half.z<=0.0 {
                return Err("INVALID_BOX".into());
            }
            let mut vertices=Vec::new();
            for (x,y,z) in [(-1.,-1.,-1.),(1.,-1.,-1.),(1.,1.,-1.),(-1.,1.,-1.),
                            (-1.,-1.,1.),(1.,-1.,1.),(1.,1.,1.),(-1.,1.,1.)] {
                vertices.push(*center+Vec3::new(x*half.x,y*half.y,z*half.z));
            }
            let mut faces=Vec::new();
            let mut surface_roles=Vec::with_capacity(6);
            for (role,quad) in [("z-",[0,3,2,1]),("z+",[4,5,6,7]),("y-",[0,1,5,4]),("y+",[3,7,6,2]),("x-",[0,4,7,3]),("x+",[1,2,6,5])] {
                surface_roles.push(SurfaceRoleSection{role,first_triangle:faces.len(),triangle_count:2});
                faces.push([quad[0],quad[1],quad[2]]);
                faces.push([quad[0],quad[2],quad[3]]);
            }
            Ok(SurfaceOutput { mesh:Mesh{vertices,faces},primitive_key:"box".into(),segments:4,surface_roles })
        }
        AnalyticPrimitive::CylinderZ{center,radius_mm,half_height_mm} => {
            if !center.is_finite() || !half_height_mm.is_finite() || *half_height_mm<=0.0 {
                return Err("INVALID_CYLINDER".into());
            }
            let n=profile.cylinder_segments(*radius_mm)?;
            return tessellate_fixed_cylinder(*center,*radius_mm,*half_height_mm,n);
        }
    }
}

/// Explicit authored segmentation, 3..=256. Same polygon winding as quality mesher.
pub fn cylinder_with_radial_segments(radius_mm:f64,height_mm:f64,segments:u32)->Result<Mesh,String>{
    Ok(cylinder_with_radial_segments_output(radius_mm,height_mm,segments)?.mesh)
}
pub(crate) fn cylinder_with_radial_segments_output(radius_mm:f64,height_mm:f64,segments:u32)->Result<SurfaceOutput,String>{
    if !(3..=256).contains(&segments){return Err("PRIMITIVE_RADIAL_SEGMENTS_RANGE".into());}
    tessellate_fixed_cylinder(Vec3::new(0.,0.,0.),radius_mm,height_mm*0.5,segments as usize)
}

fn tessellate_fixed_cylinder(center:Vec3,radius_mm:f64,half_height_mm:f64,n:usize)->Result<SurfaceOutput,String>{
    if !center.is_finite()||!radius_mm.is_finite()||radius_mm<=0.0||
       !half_height_mm.is_finite()||half_height_mm<=0.0||n<3||n>16384{
        return Err("INVALID_CYLINDER".into());
    }
            let mut vertices=Vec::with_capacity(n*2+2);
            for z in [-half_height_mm,half_height_mm] {
                for i in 0..n {
                    let a=TAU*i as f64/n as f64;
                    vertices.push(center+Vec3::new(radius_mm*a.cos(),radius_mm*a.sin(),z));
                }
            }
            let bottom=(vertices.len()) as u32;
            vertices.push(center+Vec3::new(0.0,0.0,-half_height_mm));
            let top=(vertices.len()) as u32;
            vertices.push(center+Vec3::new(0.0,0.0,half_height_mm));
            let mut faces=Vec::with_capacity(4*n);
            let mut surface_roles=Vec::with_capacity(3*n);
            for i in 0..n {
                let j=(i+1)%n;
                let (a,b,c,d)=(i as u32,j as u32,(i+n) as u32,(j+n) as u32);
                surface_roles.push(SurfaceRoleSection{role:"side",first_triangle:faces.len(),triangle_count:2});
                faces.push([a,b,d]);faces.push([a,d,c]);
                surface_roles.push(SurfaceRoleSection{role:"cap.z-",first_triangle:faces.len(),triangle_count:1});
                faces.push([bottom,b,a]);
                surface_roles.push(SurfaceRoleSection{role:"cap.z+",first_triangle:faces.len(),triangle_count:1});
                faces.push([top,c,d]);
            }
            Ok(SurfaceOutput {mesh:Mesh{vertices,faces},primitive_key:"cylinder_z".into(),segments:n,surface_roles})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn box_topology_and_fixed_planarity() {
        for p in [QualityProfile::fast(),QualityProfile::final_quality()] {
            let out=tessellate(&AnalyticPrimitive::Box{center:Vec3::new(0.,0.,0.),half:Vec3::new(3.,4.,5.)},p).unwrap();
            assert_eq!(out.mesh.vertices.len(),8);
            assert_eq!(out.mesh.faces.len(),12);
            assert_eq!(out.mesh.audit(),Default::default());
        }
    }
    #[test] fn c1_explicit_radial_segments_preserve_winding_and_closed_topology(){
        for n in [3,4,8,32,64,128,256]{
            let m=cylinder_with_radial_segments(7.,14.,n).unwrap();
            assert_eq!(m.vertices.len(),(2*n+2) as usize);
            assert_eq!(m.faces.len(),(4*n) as usize);
            assert_eq!(m.audit(),Default::default());
        }
        assert_eq!(cylinder_with_radial_segments(7.,14.,2).unwrap_err(),"PRIMITIVE_RADIAL_SEGMENTS_RANGE");
        assert_eq!(cylinder_with_radial_segments(7.,14.,257).unwrap_err(),"PRIMITIVE_RADIAL_SEGMENTS_RANGE");
    }
    #[test] fn cylinder_quality_and_closed_topology() {
        let c=AnalyticPrimitive::CylinderZ{center:Vec3::new(0.,0.,0.),radius_mm:10.,half_height_mm:5.};
        let a=tessellate(&c,QualityProfile::fast()).unwrap();
        let b=tessellate(&c,QualityProfile::final_quality()).unwrap();
        assert!(b.segments>a.segments);
        assert_eq!(a.mesh.audit(),Default::default());
        assert_eq!(b.mesh.audit(),Default::default());
    }
    #[test] fn refuse_budget_instead_of_silent_quality_degradation() {
        let p=QualityProfile{chord_error_mm:0.000001,angle_rad:0.001,max_segments:12};
        assert_eq!(p.cylinder_segments(100.).unwrap_err(),"QUALITY_SEGMENT_BUDGET_EXCEEDED");
    }
    #[test] fn reject_invalid_inputs() {
        assert!(QualityProfile{chord_error_mm:f64::NAN,..QualityProfile::fast()}.validate().is_err());
        assert!(tessellate(&AnalyticPrimitive::CylinderZ{center:Vec3::default(),radius_mm:-1.,half_height_mm:1.},QualityProfile::fast()).is_err());
    }
}
