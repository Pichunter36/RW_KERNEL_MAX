//! RW_KERNEL_GPU 0.7 portable scene transport (design-to-code contract 0.1).
//!
//! This data-only contract belongs to RW_KERNEL_GPU, not RW_KERNEL_MAX and
//! not RW_KERNEL's internal geometry implementation. An external host/game
//! can construct it without reading a RW_KERNEL document or linking Tauri.
//! It is NOT yet wired into the legacy DXR v1 ABI; this is the typed v2 input.
use serde::{Serialize,Deserialize};
use std::collections::BTreeSet;

pub const PORTABLE_SCENE_CONTRACT:&str="rw.kernel.gpu.render-snapshot/0.1";

/// Geometry coordinates and transforms use millimetres, right-handed +Z up.
/// Photometric integrators must explicitly convert path lengths to metres.
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct PhotorealMesh {
    pub mesh_id:String,
    pub positions_mm:Vec<[f32;3]>,
    pub indices:Vec<u32>,
    pub normals:Option<Vec<[f32;3]>>,
    pub uv0:Option<Vec<[f32;2]>>,
}

#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct PhotorealMaterial {
    pub material_id:String,
    pub base_color_linear:[f32;3],
    pub metallic:f32,
    pub roughness:f32,
    pub clearcoat:f32,
    pub emission_linear:[f32;3],
    pub emission_power:f32,
    pub ior:f32,
    pub transmission:f32,
}

#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct PhotorealInstance {
    pub instance_id:String,
    pub mesh_id:String,
    pub material_id:String,
    /// Column-major affine matrix, authored in RW millimetres.
    pub world_transform:[f32;16],
}

#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="SCREAMING_SNAKE_CASE")]
pub enum PhotorealLightKind { Point, Spot, Directional, Rectangle, Disk }

#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct PhotorealLight {
    pub light_id:String,
    pub kind:PhotorealLightKind,
    /// Stable world-space origin and orientation; physical dimensions in mm.
    pub world_transform:[f32;16],
    pub width_mm:f32,
    pub height_mm:f32,
    /// This v0.1 contract defines a linear RGB emission-scale value.
    /// Absolute radiometric units require a separately frozen light ABI.
    pub emission_linear:[f32;3],
    pub intensity:f32,
}

#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct PhotorealRenderSnapshot {
    pub contract:String,
    pub source_revision:u64,
    pub meshes:Vec<PhotorealMesh>,
    pub materials:Vec<PhotorealMaterial>,
    pub instances:Vec<PhotorealInstance>,
    pub lights:Vec<PhotorealLight>,
}

fn finite_matrix(m:&[f32;16])->bool{
    m.iter().all(|v|v.is_finite()) &&
    m[3]==0.0 && m[7]==0.0 && m[11]==0.0 && m[15]==1.0
}
fn finite_rgb(rgb:&[f32;3])->bool{rgb.iter().all(|v|v.is_finite()&&*v>=0.0)}
fn safe_id(s:&str)->bool{!s.is_empty()&&s.len()<=128&&!s.chars().any(char::is_control)}
impl PhotorealRenderSnapshot {
    /// Bounds are limited ahead of GPU allocation; untrusted clients must not
    /// cause enormous uploads by passing arbitrary scene payloads.
    pub fn validate(&self)->Result<(),&'static str>{
        if self.contract!=PORTABLE_SCENE_CONTRACT || self.source_revision==0 ||
            self.meshes.len()>10_000 || self.instances.len()>20_000 ||
            self.materials.len()>4096 || self.lights.len()>4096 {
            return Err("RW_GPU_SNAPSHOT_HEADER_INVALID");
        }
        let mut meshes=BTreeSet::new();
        let mut total_triangles=0usize;
        for m in &self.meshes {
            if !safe_id(&m.mesh_id)||!meshes.insert(m.mesh_id.as_str()) ||
                m.positions_mm.is_empty() || m.indices.is_empty() || m.indices.len()%3!=0 ||
                !m.positions_mm.iter().flatten().all(|v|v.is_finite()) ||
                m.indices.iter().any(|i|(*i as usize)>=m.positions_mm.len()) ||
                m.normals.as_ref().is_some_and(|n|n.len()!=m.positions_mm.len()||
                    !n.iter().flatten().all(|v|v.is_finite())) ||
                m.uv0.as_ref().is_some_and(|u|u.len()!=m.positions_mm.len()||
                    !u.iter().flatten().all(|v|v.is_finite())) {
                return Err("RW_GPU_SNAPSHOT_MESH_INVALID");
            }
            total_triangles=total_triangles.checked_add(m.indices.len()/3)
                .ok_or("RW_GPU_SNAPSHOT_TRIANGLE_LIMIT")?;
        }
        if total_triangles>2_000_000 {return Err("RW_GPU_SNAPSHOT_TRIANGLE_LIMIT");}
        let mut materials=BTreeSet::new();
        for m in &self.materials {
            if !safe_id(&m.material_id)||!materials.insert(m.material_id.as_str())||
                !finite_rgb(&m.base_color_linear)||!finite_rgb(&m.emission_linear)||
                !m.metallic.is_finite()||!(0.0..=1.0).contains(&m.metallic)||
                !m.roughness.is_finite()||!(0.0..=1.0).contains(&m.roughness)||
                !m.clearcoat.is_finite()||!(0.0..=1.0).contains(&m.clearcoat)||
                !m.transmission.is_finite()||!(0.0..=1.0).contains(&m.transmission)||
                !m.ior.is_finite()||m.ior<1.0||m.ior>3.0||
                !m.emission_power.is_finite()||m.emission_power<0.0 {
                return Err("RW_GPU_SNAPSHOT_MATERIAL_INVALID");
            }
        }
        let mut instances=BTreeSet::new();
        for i in &self.instances {
            if !safe_id(&i.instance_id)||!instances.insert(i.instance_id.as_str())||
                !meshes.contains(i.mesh_id.as_str())||!materials.contains(i.material_id.as_str())||
                !finite_matrix(&i.world_transform){return Err("RW_GPU_SNAPSHOT_INSTANCE_INVALID");}
        }
        let mut lights=BTreeSet::new();
        for l in &self.lights {
            if !safe_id(&l.light_id)||!lights.insert(l.light_id.as_str())||
                !finite_matrix(&l.world_transform)||!finite_rgb(&l.emission_linear)||
                !l.width_mm.is_finite()||l.width_mm<0.0||
                !l.height_mm.is_finite()||l.height_mm<0.0||
                !l.intensity.is_finite()||l.intensity<0.0{
                return Err("RW_GPU_SNAPSHOT_LIGHT_INVALID");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
 use super::*;
 const IDENTITY:[f32;16]=[1.0,0.0,0.0,0.0,0.0,1.0,0.0,0.0,0.0,0.0,1.0,0.0,0.0,0.0,0.0,1.0];
 fn scene()->PhotorealRenderSnapshot {
  PhotorealRenderSnapshot{contract:PORTABLE_SCENE_CONTRACT.into(),source_revision:1,
    meshes:vec![PhotorealMesh{mesh_id:"m".into(),positions_mm:vec![[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]],
      indices:vec![0,1,2],normals:None,uv0:None}],
    materials:vec![PhotorealMaterial{material_id:"s".into(),base_color_linear:[0.5,0.5,0.5],
      metallic:0.0,roughness:0.5,clearcoat:0.0,emission_linear:[0.;3],emission_power:0.0,
      ior:1.5,transmission:0.0}],
    instances:vec![PhotorealInstance{instance_id:"i".into(),mesh_id:"m".into(),material_id:"s".into(),world_transform:IDENTITY}],
    lights:vec![]}
 }
 #[test] fn accepts_portable_data_without_any_kernel_or_editor_types(){assert_eq!(scene().validate(),Ok(()));}
 #[test] fn unknown_material_fails(){let mut s=scene();s.instances[0].material_id="missing".into();assert_eq!(s.validate(),Err("RW_GPU_SNAPSHOT_INSTANCE_INVALID"));}
 #[test] fn invalid_geometry_fails(){let mut s=scene();s.meshes[0].indices[0]=9;assert_eq!(s.validate(),Err("RW_GPU_SNAPSHOT_MESH_INVALID"));}
}
