//! RW_KERNEL: independent CPU surface geometry, no SDF and no CAD dependency.
pub mod surface;
pub mod spatial;
pub mod csg;
pub mod mesh_csg;
pub mod evaluation;
pub mod native_beauty;
mod render_edges_impl;
pub mod render_edges;
// II3-B2B1 authored Box/Cylinder CAD face/edge UID contract (not mesh indices).
pub mod semantic_topology;
pub mod topology_provenance;
pub mod operation_origin;
pub mod extrude_topology;
/// Stable, renderer-independent public scene data consumed by RW_KERNEL_GPU.
/// The old source module supplies the implementation; GPU backends cannot
/// depend on any editor-facing API.
pub mod render_scene { pub use crate::native_beauty::*; }
pub mod provider_registry;
pub mod providers;
pub mod universal_object;
pub mod operation_graph;
pub mod construction_interchange;
pub mod glb_export;
pub mod node_contract;
pub mod graph_parameters;
pub mod expression;
pub mod body_set;
pub mod material_geometry;
pub mod profile;
pub mod profile2d;
pub mod profile2d_junctions;
pub mod profile2d_corners;
mod profile2d_point_behaviors;
pub mod curve2d;
pub mod path2d;
pub mod region2d;
pub mod extrude2d;
pub mod sweep2d;
pub mod geometry_builders;
pub mod primitive_solids;
mod primitive_operations;
pub mod primitive_definition_registry;
#[cfg(test)] mod profile2d_c12_tests;
use std::collections::HashMap;
use std::fmt::Write;
use std::ops::{Add,Sub};

#[derive(Clone,Copy,Default,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
pub struct Vec3 {pub x:f64,pub y:f64,pub z:f64}
impl Vec3 {
    pub const fn new(x:f64,y:f64,z:f64)->Self{Self{x,y,z}}
    pub fn is_finite(self)->bool {self.x.is_finite()&&self.y.is_finite()&&self.z.is_finite()}
}
impl Add for Vec3 {type Output=Self;fn add(self,b:Self)->Self{Self::new(self.x+b.x,self.y+b.y,self.z+b.z)}}
impl Sub for Vec3 {type Output=Self;fn sub(self,b:Self)->Self{Self::new(self.x-b.x,self.y-b.y,self.z-b.z)}}

#[derive(Clone,Debug,Default,PartialEq,serde::Serialize,serde::Deserialize)]
pub struct Mesh {pub vertices:Vec<Vec3>,pub faces:Vec<[u32;3]>}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub struct TopologyAudit {pub boundary_edges:usize,pub nonmanifold_edges:usize,pub inconsistent_edges:usize,pub degenerate_faces:usize,pub invalid_indices:usize}
impl Mesh {
    pub fn audit(&self)->TopologyAudit {
        let mut a=TopologyAudit::default();
        let mut edges:HashMap<(u32,u32),(usize,isize)>=HashMap::new();
        for f in &self.faces {
            if f.iter().any(|&i|i as usize>=self.vertices.len()){a.invalid_indices+=1;continue;}
            if f[0]==f[1]||f[1]==f[2]||f[2]==f[0] {a.degenerate_faces+=1;continue;}
            let p=self.vertices[f[0] as usize];let q=self.vertices[f[1] as usize];let r=self.vertices[f[2] as usize];
            let u=q-p;let v=r-p;
            let nx=u.y*v.z-u.z*v.y;let ny=u.z*v.x-u.x*v.z;let nz=u.x*v.y-u.y*v.x;
            if !p.is_finite()||!q.is_finite()||!r.is_finite()||nx*nx+ny*ny+nz*nz<=1e-24{a.degenerate_faces+=1;continue;}
            for (i,j) in [(f[0],f[1]),(f[1],f[2]),(f[2],f[0])] {
                let key=(i.min(j),i.max(j));let e=edges.entry(key).or_insert((0,0));e.0+=1;e.1+=if i<j{1}else{-1};
            }
        }
        for (_, (count,orientation)) in edges {if count==1{a.boundary_edges+=1;}else if count>2{a.nonmanifold_edges+=1;}else if orientation!=0{a.inconsistent_edges+=1;}}
        a
    }
    pub fn append(&mut self,other:Mesh)->Result<(),String>{
        let start=u32::try_from(self.vertices.len()).map_err(|_|"VERTEX_BUDGET_EXCEEDED")?;
        let total=self.vertices.len().checked_add(other.vertices.len()).ok_or("VERTEX_BUDGET_EXCEEDED")?;
        if total>u32::MAX as usize{return Err("VERTEX_BUDGET_EXCEEDED".into());}
        for f in &other.faces{if f.iter().any(|&i|i as usize>=other.vertices.len()){return Err("INVALID_MESH_INDEX".into());}}
        self.vertices.extend(other.vertices);
        self.faces.extend(other.faces.into_iter().map(|f|[f[0]+start,f[1]+start,f[2]+start]));Ok(())
    }
    pub fn obj(&self)->String{
        let mut out=String::from("# RW_KERNEL indexed CPU surface mesh; units mm, Z up\n");
        for v in &self.vertices{let _=writeln!(out,"v {:.9} {:.9} {:.9}",v.x,v.y,v.z);}
        for f in &self.faces{let _=writeln!(out,"f {} {} {}",f[0]+1,f[1]+1,f[2]+1);}
        out
    }
}

pub mod asset_registry;
pub mod scheduler;
