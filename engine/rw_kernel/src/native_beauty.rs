//! RW_KERNEL native Beauty scene contract (0.1).
//!
//! A read-only consumer of canonical GeometryInput and Object transforms. The
//! renderer never owns authored data, and no editor-specific transport is required.
//! The public render scene contains unique local-space meshes and generic
//! world-space instances. GPU-specific formats live in RW_KERNEL_GPU.
//! 
//! No GPU backend implementation is supplied by this module.
//! A separate consumer may use the public read-only scene data.
use crate::{Mesh,evaluation::{build_primitive,GeometryInput}};
use serde::Serialize;
use std::collections::{BTreeMap,BTreeSet};

pub const SCENE_CONTRACT:&str="rw.kernel.render-scene/0.2";
pub const MAX_RENDER_OBJECTS:usize=20_000;
pub const MAX_RENDER_MESHES:usize=10_000;
pub const MAX_RENDER_TRIANGLES:usize=2_000_000;
pub const MAX_RENDER_VERTICES:usize=3_000_000;
// Includes both packed vertex and index payloads. A bounded CPU scene is
// essential before allocating any GPU BLAS/TLAS resources.
pub const MAX_SCENE_GEOMETRY_BYTES:usize=192*1024*1024;

#[derive(Debug,Clone)]
pub struct RenderObjectInput {
    pub geometry:GeometryInput,
    /// Column-major RW world matrix: parent * T * Pivot * R * S * -Pivot.
    pub world:[f64;16],
    /// Viewer appearance, not a production RW_SURFACE or Document binding.
    pub display_color:[f32;3],
}

/// Local-space geometry retained exactly once per geometric fingerprint.
/// Units remain native RW millimetres, Z up. No hidden mm->m conversion.
#[derive(Debug,Clone)]
pub struct NativeRenderMesh {
    pub geometry_key:u64,
    pub vertices:Vec<[f32;3]>,
    pub indices:Vec<u32>,
}

/// Renderer-independent column-major 4x4 world transform (Z-up, millimetres).
/// GPU-specific transform packing belongs to the GPU backend.
#[derive(Debug,Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub struct NativeRenderInstance {
    pub object_id:String,
    pub geometry_key:u64,
    pub geometry_revision:u64,
    pub world_transform:[f32;16],
    pub display_color:[f32;3],
}

#[derive(Debug,Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub struct NativeRenderIssue {pub object_id:String,pub code:String}

#[derive(Debug,Clone)]
pub struct NativeRenderScene {
    pub document_revision:u64,
    pub meshes:Vec<NativeRenderMesh>,
    pub instances:Vec<NativeRenderInstance>,
    pub issues:Vec<NativeRenderIssue>,
    pub geometry_bytes:usize,
    pub triangle_count:usize,
}

#[derive(Debug,Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub struct NativeRenderSceneInfo {
    pub contract:&'static str,
    pub document_revision:u64,
    pub unique_meshes:usize,
    pub instances:usize,
    pub triangles:usize,
    pub geometry_bytes:usize,
    pub issues:Vec<NativeRenderIssue>,
}
impl NativeRenderScene {
    pub fn info(&self)->NativeRenderSceneInfo{
        NativeRenderSceneInfo{contract:SCENE_CONTRACT,document_revision:self.document_revision,
            unique_meshes:self.meshes.len(),instances:self.instances.len(),
            triangles:self.triangle_count,geometry_bytes:self.geometry_bytes,
            issues:self.issues.clone()}
    }
}


// RC82-S4B: Viewer PBR Appearance is owned by RW_RENDER_CONTRACTS.
// RW_KERNEL exports canonical geometry and instances, never UI/render DTOs.

pub fn validate_world_transform(world:&[f64;16])->Result<[f32;16],String>{
    if !world.iter().all(|v|v.is_finite()&&v.abs()<=f32::MAX as f64)
       ||world[3].abs()>1e-9||world[7].abs()>1e-9
       ||world[11].abs()>1e-9||(world[15]-1.).abs()>1e-9{
        return Err("RW_KERNEL_RENDER_TRANSFORM_INVALID".into());
    }
    let mut result=[0.0_f32;16];
    for (target,value) in result.iter_mut().zip(world.iter()) {*target=*value as f32;}
    Ok(result)
}

/// Assemble a CPU/GPU-ready scene from authoritative Rust geometry. A mesh
/// is evaluated once for all objects sharing the exact geometry fingerprint.
/// A single broken object is diagnosed and skipped, not silently discarded.
pub fn assemble_render_scene(
    document_revision:u64,
    items:Vec<RenderObjectInput>,
    issues:Vec<NativeRenderIssue>,
)->Result<NativeRenderScene,String>{
    assemble_render_scene_with(document_revision,items,issues,build_primitive)
}

/// Inject the canonical GeometryEvaluator content-cache loader for production.
/// Unit tests can use the same typed build_primitive path directly.
pub fn assemble_render_scene_with<F>(
    document_revision:u64,
    items:Vec<RenderObjectInput>,
    mut issues:Vec<NativeRenderIssue>,
    mut build:F,
)->Result<NativeRenderScene,String> where F:FnMut(&GeometryInput)->Result<Mesh,String>{
    if items.len()>MAX_RENDER_OBJECTS {return Err("NATIVE_BEAUTY_OBJECT_BUDGET".into())}
    let mut meshes=Vec::new();
    let mut instances=Vec::new();
    let mut by_key=BTreeMap::<u64,usize>::new();
    let mut seen_ids=BTreeSet::new();
    let mut geometry_bytes=0usize;
    let mut triangle_count=0usize;
    let mut vertex_count=0usize;
    for item in items {
        let input=item.geometry;
        if !seen_ids.insert(input.object_id.clone()) {
            return Err("NATIVE_BEAUTY_DUPLICATE_OBJECT_UID".into());
        }
        if !input.visible {continue}
        let world_transform=validate_world_transform(&item.world)?;
        let key=input.geometry_key();
        if !by_key.contains_key(&key){
            if meshes.len()>=MAX_RENDER_MESHES {return Err("NATIVE_BEAUTY_MESH_BUDGET".into())}
            let mesh=match build(&input){
                Ok(mesh)=>mesh,
                Err(code)=>{
                    issues.push(NativeRenderIssue{object_id:input.object_id.clone(),code});
                    continue;
                }
            };
            if mesh.vertices.is_empty()||mesh.faces.is_empty(){
                issues.push(NativeRenderIssue{object_id:input.object_id.clone(),code:"NATIVE_BEAUTY_EMPTY_MESH".into()});
                continue;
            }
            if mesh.faces.iter().any(|t|t.iter().any(|&i|i as usize>=mesh.vertices.len())){
                issues.push(NativeRenderIssue{object_id:input.object_id.clone(),code:"NATIVE_BEAUTY_INVALID_INDEX".into()});
                continue;
            }
            if mesh.vertices.iter().any(|v|{
                [v.x,v.y,v.z].iter().any(|&x|!x.is_finite()||x.abs()>f32::MAX as f64)
            }){
                issues.push(NativeRenderIssue{object_id:input.object_id.clone(),code:"NATIVE_BEAUTY_VERTEX_NONFINITE".into()});
                continue;
            }
            let next_triangles=triangle_count.checked_add(mesh.faces.len()).ok_or("NATIVE_BEAUTY_TRIANGLE_BUDGET")?;
            let next_vertices=vertex_count.checked_add(mesh.vertices.len()).ok_or("NATIVE_BEAUTY_VERTEX_BUDGET")?;
            let next_bytes=geometry_bytes
                .checked_add(mesh.vertices.len().checked_mul(12).ok_or("NATIVE_BEAUTY_MEMORY_BUDGET")?)
                .and_then(|n|n.checked_add(mesh.faces.len().checked_mul(12)?))
                .ok_or("NATIVE_BEAUTY_MEMORY_BUDGET")?;
            if next_triangles>MAX_RENDER_TRIANGLES{return Err("NATIVE_BEAUTY_TRIANGLE_BUDGET".into())}
            if next_vertices>MAX_RENDER_VERTICES{return Err("NATIVE_BEAUTY_VERTEX_BUDGET".into())}
            if next_bytes>MAX_SCENE_GEOMETRY_BYTES{return Err("NATIVE_BEAUTY_MEMORY_BUDGET".into())}
            let vertices=mesh.vertices.iter().map(|v|[v.x as f32,v.y as f32,v.z as f32]).collect();
            let mut indices=Vec::with_capacity(mesh.faces.len()*3);
            for triangle in mesh.faces {indices.extend_from_slice(&triangle)}
            by_key.insert(key,meshes.len());
            meshes.push(NativeRenderMesh{geometry_key:key,vertices,indices});
            geometry_bytes=next_bytes;triangle_count=next_triangles;vertex_count=next_vertices;
        }
        // An invalid shared geometry must not produce an instance with an
        // unresolved BLAS key (e.g. after a failed mesh evaluation).
        if by_key.contains_key(&key) {
            // Compute revision before moving the String out of GeometryInput.
            // Without this order Rust correctly reports E0382 (partial move).
            let geometry_revision=input.asset_revision();
            let object_id=input.object_id;
            instances.push(NativeRenderInstance{object_id,
                geometry_key:key,geometry_revision,world_transform,
                display_color:item.display_color});
        } else {
            issues.push(NativeRenderIssue{object_id:input.object_id,code:"NATIVE_BEAUTY_MESH_UNAVAILABLE".into()});
        }
    }
    Ok(NativeRenderScene{document_revision,meshes,instances,issues,geometry_bytes,triangle_count})
}

#[cfg(test)]
mod tests{
    use super::*;
    fn cube(id:&str)->RenderObjectInput{
        RenderObjectInput{geometry:GeometryInput{object_id:id.into(),asset_id:"asset_box".into(),kind:"box".into(),dimensions:[2.,3.,4.],visible:true,profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive:None,topology_scope:None,operation_origin:None},
        world:[1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.],display_color:[0.4,0.5,0.6]}
    }
    #[test]fn ii2b_hidden_and_empty_native_scene_keeps_revision(){
        let blank=assemble_render_scene(44,vec![],vec![]).unwrap();
        assert_eq!(blank.document_revision,44);
        assert!(blank.meshes.is_empty() && blank.instances.is_empty());
        let mut hidden=cube("hidden");hidden.geometry.visible=false;
        let cleared=assemble_render_scene(45,vec![hidden],vec![]).unwrap();
        assert_eq!(cleared.document_revision,45);
        assert!(cleared.meshes.is_empty() && cleared.instances.is_empty());
    }
    #[test]fn shares_mesh_but_retains_distinct_instances(){
        let mut b=cube("b");b.world[12]=20.;
        let scene=assemble_render_scene(8,vec![cube("a"),b],vec![]).unwrap();
        assert_eq!(scene.meshes.len(),1);
        assert_eq!(scene.instances.len(),2);
        assert_eq!(scene.instances[1].world_transform[12],20.);
        assert_eq!(scene.info().document_revision,8);
        assert!(scene.triangle_count>0);
    }
    #[test]fn world_transform_remains_canonical_column_major(){
        let world=[2.,0.,0.,0.,0.,3.,0.,0.,0.,0.,4.,0.,7.,8.,9.,1.];
        assert_eq!(validate_world_transform(&world).unwrap(),world.map(|value|value as f32));
    }
    #[test]fn invalid_transform_or_uid_is_rejected(){
        let mut bad=cube("x");bad.world[15]=0.;
        assert_eq!(assemble_render_scene(1,vec![bad],vec![]).unwrap_err(),"RW_KERNEL_RENDER_TRANSFORM_INVALID");
        assert_eq!(assemble_render_scene(1,vec![cube("x"),cube("x")],vec![]).unwrap_err(),"NATIVE_BEAUTY_DUPLICATE_OBJECT_UID");
    }
    #[test]fn invisible_object_never_allocates_gpu_geometry(){
        let mut hidden=cube("hidden");hidden.geometry.visible=false;
        let scene=assemble_render_scene(1,vec![hidden],vec![]).unwrap();
        assert_eq!(scene.meshes.len(),0);assert_eq!(scene.instances.len(),0);
    }
}
