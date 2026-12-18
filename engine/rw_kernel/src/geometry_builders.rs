//! Geometry mesher registry: extensible mesh builders, independent of Object/Operation/UI providers.
//! S3.4 wire format GeometryInput remains temporary; next adapter will transport opaque typed payload.
use std::{collections::BTreeMap,sync::Arc};
use crate::{Mesh,Vec3};
use crate::material_geometry::{EvaluatedMesh,BodySection,BodyRoleSection};
use crate::evaluation::GeometryInput;
use crate::surface::{tessellate,AnalyticPrimitive,QualityProfile,SurfaceOutput,SurfaceRoleSection};

pub trait MeshBuilder:Send+Sync {
 fn build(&self,input:&GeometryInput)->Result<Mesh,String>;
 // A provider without proven semantic roles returns none; never infer roles
 // from triangle ordinal or treat a custom mesh as an analytic primitive.
 fn build_with_surface_roles(&self,input:&GeometryInput)->Result<(Mesh,Vec<SurfaceRoleSection>),String>{Ok((self.build(input)?,Vec::new()))}
}
#[derive(Default)]
pub struct GeometryBuilderRegistry {builders:BTreeMap<String,Arc<dyn MeshBuilder>>}
impl GeometryBuilderRegistry {
 pub fn with_builtins()->Self {
  let mut registry=Self::default();
  registry.register("box",Arc::new(BoxBuilder)).expect("builtin box builder");
  registry.register("mesh",Arc::new(BoxBuilder)).expect("builtin preview mesh builder");
  registry.register("cylinder",Arc::new(CylinderBuilder)).expect("builtin cylinder builder");
  // Analytic kinds are derived from ONE manifest, including future primitives.
  // Box/Cylinder retain their dedicated mesh builders (they are already registered).
  for kind in crate::primitive_definition_registry::definitions().iter()
      .flat_map(|def|def.object_types.iter().map(|obj|obj.preview_kind.as_str())) {
   if !registry.has_kind(kind){registry.register(kind,Arc::new(AnalyticSolidBuilder)).expect("canonical primitive builder");}
  }
  registry.register("revolve",Arc::new(RevolveBuilder)).expect("builtin revolve builder");
  registry.register("extrude",Arc::new(ExtrudeBuilder)).expect("builtin extrude builder");
  registry.register("sweep2d",Arc::new(Sweep2DBuilder)).expect("builtin sweep builder");
  registry
 }
 pub fn register(&mut self,kind:&str,builder:Arc<dyn MeshBuilder>)->Result<(),String>{
  if kind.trim().is_empty()||self.builders.contains_key(kind){return Err("GEOMETRY_BUILDER_DUPLICATE_OR_EMPTY".into())}
  self.builders.insert(kind.to_string(),builder);Ok(())
 }
 pub fn has_kind(&self,kind:&str)->bool{kind=="body_set"||self.builders.contains_key(kind)}
 pub fn build(&self,input:&GeometryInput)->Result<Mesh,String>{Ok(self.build_with_regions(input)?.mesh)}
 /// Same mesher and append order as the ordinary geometry path. The sidecar
 /// records actual emitted ranges, never reconstructs identity from coordinates.
 pub(crate) fn build_with_regions(&self,input:&GeometryInput)->Result<EvaluatedMesh,String>{
  if input.kind=="body_set" {return self.build_body_set(input)}
  let (mesh,surface_roles)=self.builders.get(&input.kind).ok_or("GEOMETRY_BUILDER_UNAVAILABLE")?.build_with_surface_roles(input)?;
  let evaluated=EvaluatedMesh{mesh,body_sections:Vec::new(),surface_roles,body_roles:Vec::new()};
  evaluated.validate_sections()?;
  Ok(evaluated)
 }
 fn build_body_set(&self,input:&GeometryInput)->Result<EvaluatedMesh,String>{
  let set=input.bodies.as_ref().ok_or("BODY_SET_MISSING")?;set.validate()?;
  let mut result=Mesh::default();let mut sections=Vec::with_capacity(set.bodies.len());let mut surface_roles=Vec::new();let mut body_roles=Vec::new();
  for body in &set.bodies{
   let first_triangle=result.faces.len();let first_vertex=result.vertices.len();
   if body.visible {
    if body.geometry.kind=="body_set" {return Err("NESTED_BODY_SET_REQUIRES_EXPLICIT_ADAPTER".into())}
    let source=&body.geometry;
    let leaf=GeometryInput{object_id:body.body_uid.clone(),asset_id:source.asset_id.clone().unwrap_or_else(||body.body_uid.clone()),kind:source.kind.clone(),dimensions:source.dimensions,visible:true,profile:source.profile.clone(),segments:source.segments,regions:source.regions.clone(),bodies:None,sweep:source.sweep.clone(),primitive:source.primitive.clone(),topology_scope:None,operation_origin:None};
    let builder=self.builders.get(&leaf.kind).ok_or("BODY_BUILDER_UNAVAILABLE")?;
    // Keep actual producer roles for every visible body, before translation
    // and append. Only an existing qualified single-body scope can promote
    // these roles to persistent semantic Surface UIDs.
    let (mut mesh,roles)=builder.build_with_surface_roles(&leaf)?;
    for role in &roles{body_roles.push(BodyRoleSection{body_uid:body.body_uid.clone(),role:role.role,first_triangle:first_triangle.checked_add(role.first_triangle).ok_or("MAS_BODY_ROLE_BOUNDS")?,triangle_count:role.triangle_count});}
    if set.bodies.len()==1&&body.position==[0.;3]{surface_roles=roles;}
    for vertex in &mut mesh.vertices {vertex.x+=body.position[0];vertex.y+=body.position[1];vertex.z+=body.position[2];}
    result.append(mesh)?;
   }
   sections.push(BodySection{body_uid:body.body_uid.clone(),visible:body.visible,first_triangle,triangle_count:result.faces.len()-first_triangle,first_vertex,vertex_count:result.vertices.len()-first_vertex});
  }
  let evaluated=EvaluatedMesh{mesh:result,body_sections:sections,surface_roles,body_roles};
  evaluated.validate_sections()?;
  Ok(evaluated)
 }
}
fn validate_dims(i:&GeometryInput)->Result<(),String>{
 if i.dimensions.iter().any(|d|!d.is_finite()||*d<=0.||*d>1e8){return Err("INVALID_GEOMETRY_DIMENSIONS".into())}Ok(())
}
struct BoxBuilder;
impl BoxBuilder {
 fn surface(i:&GeometryInput)->Result<SurfaceOutput,String>{
  validate_dims(i)?;let d=i.dimensions;
  tessellate(&AnalyticPrimitive::Box{center:Vec3::new(0.,0.,0.),half:Vec3::new(d[0]*0.5,d[1]*0.5,d[2]*0.5)},QualityProfile::fast())
 }
}
impl MeshBuilder for BoxBuilder {
 fn build(&self,i:&GeometryInput)->Result<Mesh,String>{Ok(Self::surface(i)?.mesh)}
 fn build_with_surface_roles(&self,i:&GeometryInput)->Result<(Mesh,Vec<SurfaceRoleSection>),String>{
  let out=Self::surface(i)?;
  Ok((out.mesh,if i.kind=="box"{out.surface_roles}else{Vec::new()}))
 }
}
struct CylinderBuilder;
impl CylinderBuilder {
 fn surface(i:&GeometryInput)->Result<SurfaceOutput,String>{
  validate_dims(i)?;let d=i.dimensions;
  if let Some(segments)=i.segments{
   crate::surface::cylinder_with_radial_segments_output(d[0]*0.5,d[2],segments)
  }else{
   tessellate(&AnalyticPrimitive::CylinderZ{center:Vec3::new(0.,0.,0.),radius_mm:d[0]*0.5,half_height_mm:d[2]*0.5},QualityProfile::fast())
  }
 }
}
impl MeshBuilder for CylinderBuilder {
 fn build(&self,i:&GeometryInput)->Result<Mesh,String>{Ok(Self::surface(i)?.mesh)}
 fn build_with_surface_roles(&self,i:&GeometryInput)->Result<(Mesh,Vec<SurfaceRoleSection>),String>{let out=Self::surface(i)?;Ok((out.mesh,out.surface_roles))}
}
struct AnalyticSolidBuilder;
impl MeshBuilder for AnalyticSolidBuilder {
 fn build(&self,i:&GeometryInput)->Result<Mesh,String>{
  let solid=i.primitive.as_ref().ok_or("PRIMITIVE_SEMANTIC_PAYLOAD_MISSING")?;
  if !solid.matches_kind(&i.kind){return Err("PRIMITIVE_KIND_MISMATCH".into())}
  if solid.dimensions()?.iter().zip(i.dimensions).any(|(a,b)| (*a-b).abs()>1e-7*(*a).max(1.)){return Err("PRIMITIVE_BOUNDS_MISMATCH".into())}
  solid.mesh_with_radial_segments(i.segments)
 }
}
struct ExtrudeBuilder;
impl MeshBuilder for ExtrudeBuilder {
 fn build(&self,i:&GeometryInput)->Result<Mesh,String>{
  crate::extrude2d::extrude_regions(i.regions.as_deref().ok_or("EXTRUDE_REGIONS_MISSING")?,i.dimensions[2])
 }
}
struct Sweep2DBuilder;
impl MeshBuilder for Sweep2DBuilder {
 fn build(&self,i:&GeometryInput)->Result<Mesh,String>{
  crate::sweep2d::sweep_round(i.sweep.as_ref().ok_or("SWEEP_PAYLOAD_MISSING")?)
 }
}
struct RevolveBuilder;
impl MeshBuilder for RevolveBuilder {
 fn build(&self,i:&GeometryInput)->Result<Mesh,String>{
  crate::profile::revolve(i.profile.as_ref().ok_or("PROFILE_MISSING")?,i.segments.ok_or("REVOLVE_SEGMENTS_MISSING")?)
 }
}
#[cfg(test)] mod tests {
 use super::*;
 struct Empty;
 impl MeshBuilder for Empty {fn build(&self,_:&GeometryInput)->Result<Mesh,String>{Ok(Mesh::default())}}
 #[test]fn dynamic_builder_registration_does_not_require_evaluator_changes(){
  let mut r=GeometryBuilderRegistry::with_builtins();r.register("test.points",Arc::new(Empty)).unwrap();
  let i=GeometryInput{object_id:"o".into(),asset_id:"a".into(),kind:"test.points".into(),dimensions:[1.;3],visible:true,profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive:None,topology_scope:None,operation_origin:None};
  assert!(r.has_kind("test.points"));assert!(r.build(&i).unwrap().vertices.is_empty());
  assert!(r.register("test.points",Arc::new(Empty)).is_err());
 }
}
