//! Public, renderer-neutral edge extraction for any geometry consumer.
//! Editors use this API through the compiled rw_kernel crate, never via private
//! source-file inclusion. No Tauri/GPU dependency is introduced.
pub use crate::render_edges_impl::{classified_edges,crease_edges,DerivedEdge,EdgeView,
    EDGE_BOUNDARY,EDGE_NON_MANIFOLD,EDGE_CREASE,EDGE_SILHOUETTE,WORKING_CREASE_DEGREES};

#[cfg(test)]
mod tests {
 use super::*;
 use crate::{Vec3,surface::{tessellate,AnalyticPrimitive,QualityProfile}};
 fn local(primitive:AnalyticPrimitive)->(Vec<[f32;3]>,Vec<u32>){
  let mesh=tessellate(&primitive,QualityProfile::fast()).unwrap().mesh;
  (mesh.vertices.iter().map(|p|[p.x as f32,p.y as f32,p.z as f32]).collect(),
   mesh.faces.iter().flat_map(|f|f.iter().copied()).collect())
 }
 #[test] fn box_has_twelve_edges_and_no_six_face_diagonals(){
  let (v,i)=local(AnalyticPrimitive::Box{center:Vec3::default(),half:Vec3::new(2.,3.,4.)});
  assert_eq!(crease_edges(&v,&i,WORKING_CREASE_DEGREES).unwrap().len(),12);
  assert_eq!(crease_edges(&v,&i,WORKING_CREASE_DEGREES).unwrap(),
             crease_edges(&v,&i,WORKING_CREASE_DEGREES).unwrap());
 }
 #[test] fn cylinder_has_cap_rims_but_no_side_triangulation_or_vertical_facets(){
  let primitive=AnalyticPrimitive::CylinderZ{center:Vec3::default(),radius_mm:10.,half_height_mm:5.};
  let segments=tessellate(&primitive,QualityProfile::fast()).unwrap().segments;
  let (v,i)=local(primitive);
  assert_eq!(crease_edges(&v,&i,WORKING_CREASE_DEGREES).unwrap().len(),2*segments);
 }
 #[test] fn open_surface_keeps_boundary_edges(){
  assert_eq!(crease_edges(&[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]],&[0,1,2],40.).unwrap(),
             vec![[0,1],[0,2],[1,2]]);
 }
 #[test] fn rejects_invalid_indices_nan_angles_and_degenerate_faces(){
  assert!(crease_edges(&[[0.,0.,0.]],&[0,1,2],40.).is_err());
  assert!(crease_edges(&[[0.,0.,0.],[1.,0.,0.],[2.,0.,0.]],&[0,1,2],40.).is_err());
  assert!(crease_edges(&[[0.,0.,0.]],&[],f64::NAN).is_err());
  assert!(crease_edges(&[[0.,0.,0.]],&[],90.).is_err());
 }
}

#[cfg(test)]
mod classified_tests {
 use super::*;
 use crate::{Vec3,surface::{tessellate,AnalyticPrimitive,QualityProfile}};
 fn unit()->[f32;16]{
  [1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 0.,0.,0.,1.]
 }
 fn ortho_oblique()->[f32;16]{
  // x_clip = x + 0.6z; y_clip = y + 0.35z, w_clip = 1.
  [1.,0.,0.,0., 0.,1.,0.,0., 0.6,0.35,1.,0., 0.,0.,0.,1.]
 }
 fn geometry(primitive:AnalyticPrimitive)->(Vec<[f32;3]>,Vec<u32>,usize){
  let surface=tessellate(&primitive,QualityProfile::fast()).unwrap();
  let verts=surface.mesh.vertices.iter()
    .map(|p|[p.x as f32,p.y as f32,p.z as f32]).collect();
  let indices=surface.mesh.faces.iter().flat_map(|f|f.iter().copied()).collect();
  (verts,indices,surface.segments)
 }
 #[test]
 fn oblique_box_has_camera_silhouettes_and_stable_crease_edges(){
  let (v,i,_)=geometry(AnalyticPrimitive::Box{center:Vec3::default(),half:Vec3::new(2.,3.,4.)});
  let view=EdgeView{world_from_local:unit(),clip_from_world:ortho_oblique()};
  let edges=classified_edges(&v,&i,40.,Some(&view)).unwrap();
  assert_eq!(edges.len(),12); // no tessellation diagonals
  assert!(edges.iter().filter(|e|e.classes&EDGE_SILHOUETTE!=0).count()>=4);
  assert!(edges.iter().all(|e|e.classes&EDGE_CREASE!=0));
  let again=classified_edges(&v,&i,40.,Some(&view)).unwrap();
  assert_eq!(again,edges);
  let plain=classified_edges(&v,&i,40.,None).unwrap();
  assert_eq!(plain.len(),12);
  assert!(plain.iter().all(|e|e.classes&EDGE_SILHOUETTE==0));
 }
 #[test]
 fn camera_rotation_relocates_silhouette_without_changing_crease_topology(){
  let (v,i,_)=geometry(AnalyticPrimitive::Box{center:Vec3::default(),half:Vec3::new(2.,3.,4.)});
  let mut vp2=ortho_oblique();vp2[8]=-0.6;
  let a=classified_edges(&v,&i,40.,Some(&EdgeView{world_from_local:unit(),clip_from_world:ortho_oblique()})).unwrap();
  let b=classified_edges(&v,&i,40.,Some(&EdgeView{world_from_local:unit(),clip_from_world:vp2})).unwrap();
  let silhouette=|edges:&Vec<DerivedEdge>|edges.iter()
    .filter(|e|e.classes&EDGE_SILHOUETTE!=0).map(|e|e.vertices).collect::<Vec<_>>();
  assert_ne!(silhouette(&a),silhouette(&b));
  assert_eq!(crease_edges(&v,&i,40.).unwrap().len(),12);
 }
 #[test]
 fn cylinder_adds_two_visible_profile_edges_without_mesh_facets(){
  let (v,i,segments)=geometry(AnalyticPrimitive::CylinderZ{
    center:Vec3::default(),radius_mm:10.,half_height_mm:5.});
  let view=EdgeView{world_from_local:unit(),clip_from_world:ortho_oblique()};
  let result=classified_edges(&v,&i,40.,Some(&view)).unwrap();
  assert!(result.len()>2*segments); // 2 cap rims + profile silhouette
  assert!(result.len()<3*segments); // NOT every vertical tessellation edge
  assert_eq!(crease_edges(&v,&i,40.).unwrap().len(),2*segments);
 }
 #[test]
 fn coplanar_reversed_winding_does_not_create_false_silhouette(){
  let v=[[0.,0.,0.],[1.,0.,0.],[1.,1.,0.],[0.,1.,0.]];
  // Adjacent 0--2 edge: consistent coplanar geometry, reversed second winding.
  let i=[0,1,2, 0,3,2];
  let view=EdgeView{world_from_local:unit(),clip_from_world:ortho_oblique()};
  let edges=classified_edges(&v,&i,40.,Some(&view)).unwrap();
  assert_eq!(edges.len(),4);
  assert!(!edges.iter().any(|e|e.vertices==[0,2]));
  assert!(edges.iter().all(|e|e.classes==EDGE_BOUNDARY));
 }
 #[test]
 fn mirrored_parent_and_invalid_camera_are_handled_explicitly(){
  let (v,i,_)=geometry(AnalyticPrimitive::Box{center:Vec3::default(),half:Vec3::new(2.,3.,4.)});
  let mut mirror=unit();mirror[0]=-1.;
  let view=EdgeView{world_from_local:mirror,clip_from_world:ortho_oblique()};
  let edges=classified_edges(&v,&i,40.,Some(&view)).unwrap();
  assert!(edges.iter().any(|e|e.classes&EDGE_SILHOUETTE!=0));
  let mut invalid=view;invalid.clip_from_world[12]=f32::NAN;
  assert!(classified_edges(&v,&i,40.,Some(&invalid)).is_err());
 }
}

#[cfg(test)]
mod edge_class_budget_tests {
 use super::*;
 #[test]
 fn three_incident_faces_are_non_manifold_not_silent_crease(){
  let v=[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.],[0.,0.,1.],[0.,-1.,0.]];
  let i=[0,1,2,1,0,3,0,1,4];
  let result=classified_edges(&v,&i,40.,None).unwrap();
  let shared=result.iter().find(|e|e.vertices==[0,1]).unwrap();
  assert_eq!(shared.classes,EDGE_NON_MANIFOLD);
 }
 #[test]
 fn reject_unbounded_and_nonfinite_inputs(){
  let v=[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]];
  let oversized=vec![0u32;150_001*3];
  assert!(classified_edges(&v,&oversized,40.,None).is_err());
  assert!(classified_edges(&v,&[0,1,2],f64::INFINITY,None).is_err());
 }
}
