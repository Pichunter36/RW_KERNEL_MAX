//! RW_2D_PRECONSTRUCTION: mesh consumer for an evaluated Boolean Region2D.
//! Authored shapes, intersections and 2D operators never mutate here.
//! XY = authoring U/V, Z = extrusion depth, centered about Z = 0.
use crate::{Mesh,Vec3};
use crate::profile2d::{ResolvedLoop,ResolvedRegion2D};

fn ring_points(loop_data:&ResolvedLoop, clockwise:bool)->Result<Vec<[f64;2]>,String>{
 let mut pts=loop_data.points.iter().map(|p|[p.u,p.v]).collect::<Vec<_>>();
 if pts.len()<3||pts.len()>8192||pts.iter().any(|p|p.iter().any(|v|!v.is_finite()||v.abs()>1e9)){
  return Err("EXTRUDE_CONTOUR_INVALID".into())
 }
 if loop_data.points.iter().any(|p|p.treatment.kind!="corner"){
  return Err("EXTRUDE_TREATMENT_PENDING".into())
 }
 let twice=pts.iter().enumerate().map(|(i,p)|{
  let q=pts[(i+1)%pts.len()];p[0]*q[1]-q[0]*p[1]
 }).sum::<f64>();
 if twice.abs()<1e-10{return Err("EXTRUDE_ZERO_AREA".into())}
 if (twice<0.0)!=clockwise{pts.reverse()}
 Ok(pts)
}
fn twice_area(ring:&[[f64;2]])->f64{
 ring.iter().enumerate().map(|(i,p)|{
  let q=ring[(i+1)%ring.len()];p[0]*q[1]-q[0]*p[1]
 }).sum()
}

/// Oriented twice-area; all inputs remain original resolved contour coordinates.
fn triangle_area2(a:[f64;2],b:[f64;2],c:[f64;2])->f64{
 (b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0])
}

/// Reject self-crossings and non-adjacent touches before running the fallback.
/// A malformed ring must not become "valid" merely because an ear sequence
/// happens to cover its algebraic area.
fn ring_is_simple(points:&[[f64;2]])->bool{
 const EPS:f64=1e-12;
 fn on_segment(a:[f64;2],b:[f64;2],p:[f64;2])->bool{
  triangle_area2(a,b,p).abs()<=1e-12 &&
  p[0]>=a[0].min(b[0])-1e-12 && p[0]<=a[0].max(b[0])+1e-12 &&
  p[1]>=a[1].min(b[1])-1e-12 && p[1]<=a[1].max(b[1])+1e-12
 }
 for i in 0..points.len(){
  let a=points[i];let b=points[(i+1)%points.len()];
  for j in (i+1)..points.len(){
   if j==i+1||(i==0&&j==points.len()-1){continue}
   let c=points[j];let d=points[(j+1)%points.len()];
   let x=triangle_area2(a,b,c);let y=triangle_area2(a,b,d);
   let z=triangle_area2(c,d,a);let w=triangle_area2(c,d,b);
   if (x>EPS&&y< -EPS||x< -EPS&&y>EPS) &&
      (z>EPS&&w< -EPS||z< -EPS&&w>EPS){return false}
   if on_segment(a,b,c)||on_segment(a,b,d)||on_segment(c,d,a)||on_segment(c,d,b){return false}
  }
 }
 true
}

/// A bounded, deterministic second triangulation strategy for *simple,
/// hole-free* polygons only. The robust fallback chooses convex ears whose
/// triangles contain no other input vertex, including vertices on the ear's
/// edges. That last condition prevents Earcut's near-collinear zero-area ear.
/// No vertex is removed, moved, merged, or approximated: every original ring
/// edge remains a boundary edge in the cap triangulation.
///
/// This is NOT an alternative Boolean evaluator, and MUST NOT be used when
/// holes exist. O(n^3) is bounded to <= 512 vertices to avoid UI stalls.
fn triangulate_simple_ring_fallback(points:&[[f64;2]])->Result<Vec<usize>,String>{
 const MIN_AREA2:f64=1e-12;const MAX_POINTS:usize=512;
 if points.len()<3||points.len()>MAX_POINTS{return Err("EXTRUDE_FALLBACK_VERTEX_LIMIT".into())}
 if points.iter().flatten().any(|x|!x.is_finite())||twice_area(points)<=1e-10{
  return Err("EXTRUDE_FALLBACK_RING_INVALID".into())
 }
 // An invalid duplicate/zero-length boundary edge must never be 'repaired'.
 for i in 0..points.len(){
  let a=points[i];let b=points[(i+1)%points.len()];
  let dx=a[0]-b[0];let dy=a[1]-b[1];
  if dx*dx+dy*dy<=1e-24{return Err("EXTRUDE_FALLBACK_RING_INVALID".into())}
 }
 if !ring_is_simple(points){return Err("EXTRUDE_FALLBACK_SELF_INTERSECTION".into())}
 let mut active=(0..points.len()).collect::<Vec<_>>();
 let mut result=Vec::with_capacity((points.len()-2)*3);
 while active.len()>3{
  let mut best: Option<(f64,usize,[usize;3])> = None;
  for i in 0..active.len(){
   let a=active[(i+active.len()-1)%active.len()];
   let b=active[i];let c=active[(i+1)%active.len()];
   let signed=triangle_area2(points[a],points[b],points[c]);
   if signed<=MIN_AREA2{continue}
   // Inclusive test: an unused boundary vertex on a proposed ear edge
   // would otherwise produce a T junction / missing cap edge.
   let blocked=active.iter().any(|&p|{
    if p==a||p==b||p==c{return false}
    triangle_area2(points[a],points[b],points[p])>=-MIN_AREA2 &&
    triangle_area2(points[b],points[c],points[p])>=-MIN_AREA2 &&
    triangle_area2(points[c],points[a],points[p])>=-MIN_AREA2
   });
   if blocked{continue}
   // Select a wide valid ear. Deterministic tie handling follows ring order.
   if best.as_ref().map(|(area,_,_)|signed>*area).unwrap_or(true){
    best=Some((signed,i,[a,b,c]));
   }
  }
  let (_,middle,triangle)=best.ok_or("EXTRUDE_FALLBACK_NO_VALID_EAR")?;
  result.extend_from_slice(&triangle);
  active.remove(middle);
 }
 let last=triangle_area2(points[active[0]],points[active[1]],points[active[2]]);
 if last<=MIN_AREA2{return Err("EXTRUDE_FALLBACK_DEGENERATE_LAST_EAR".into())}
 result.extend_from_slice(&active);
 Ok(result)
}

/// Build both end caps and every side wall from precisely the SAME indexed
/// boundary vertices. Checking each cap, the exact total area and the final
/// mesh prevents a nominally successful triangulation from leaving a hole.
fn mesh_from_triangles(vertices2d:&[[f64;2]],ranges:&[(usize,usize)],
 indices:&[usize],target_area:f64,depth:f64)->Result<Mesh,String>{
 if indices.is_empty()||indices.len()%3!=0{return Err("EXTRUDE_TRIANGULATION_EMPTY".into())}
 let n=vertices2d.len();let mut mesh=Mesh::default();let mut cap_area=0.0;
 for &z in &[-depth*0.5,depth*0.5]{
  mesh.vertices.extend(vertices2d.iter().map(|p|Vec3::new(p[0],p[1],z)));
 }
 for triangle in indices.chunks_exact(3){
  let a=triangle[0];let b=triangle[1];let c=triangle[2];
  if a>=n||b>=n||c>=n{return Err("EXTRUDE_TRIANGULATION_INDEX".into())}
  let signed=triangle_area2(vertices2d[a],vertices2d[b],vertices2d[c]);
  // Mirrors Mesh::audit's squared-cross threshold of 1e-24.
  if signed.abs()<=1e-12{return Err("EXTRUDE_TRIANGULATION_DEGENERATE".into())}
  cap_area+=signed.abs()*0.5;
  let [a,b,c]=[a as u32,b as u32,c as u32];let top=n as u32;
  if signed>0.0{mesh.faces.push([a+top,b+top,c+top]);mesh.faces.push([c,b,a]);}
  else{mesh.faces.push([c+top,b+top,a+top]);mesh.faces.push([a,b,c]);}
 }
 if (cap_area-target_area).abs()>1e-8+target_area*1e-8{
  return Err("EXTRUDE_TRIANGULATION_AREA_MISMATCH".into())
 }
 for &(start,count) in ranges{
  for j in 0..count{
   let a=(start+j) as u32;let b=(start+(j+1)%count) as u32;let top=n as u32;
   mesh.faces.push([a,b,b+top]);mesh.faces.push([a,b+top,a+top]);
  }
 }
 let audit=mesh.audit();
 if audit.boundary_edges>0||audit.nonmanifold_edges>0||audit.invalid_indices>0||audit.degenerate_faces>0||audit.inconsistent_edges>0{
  return Err(format!("EXTRUDE_MESH_INVALID:{audit:?}"))
 }
 Ok(mesh)
}

fn extrude_one_region(rings:&[Vec<[f64;2]>],depth:f64)->Result<Mesh,String>{
 let mut vertices2d=Vec::<[f64;2]>::new();let mut holes=Vec::new();let mut ranges=Vec::new();
 let mut target_area=0.0;
 for (i,ring) in rings.iter().enumerate(){
  let start=vertices2d.len();if i>0{holes.push(start)}
  vertices2d.extend_from_slice(ring);ranges.push((start,ring.len()));
  let area=twice_area(ring).abs()*0.5;
  target_area+=if i==0{area}else{-area};
 }
 if vertices2d.len()>100_000{return Err("EXTRUDE_VERTEX_LIMIT".into())}
 if target_area<=1e-12{return Err("EXTRUDE_ZERO_AREA".into())}
 let mut flat=Vec::with_capacity(vertices2d.len()*2);
 for p in &vertices2d{flat.extend_from_slice(p);}
 let earcut_result=earcutr::earcut(&flat,&holes,2)
  .map_err(|_|"EXTRUDE_TRIANGULATION_FAILED".to_string())
  .and_then(|indices|mesh_from_triangles(&vertices2d,&ranges,&indices,target_area,depth));
 match earcut_result{
  Ok(mesh)=>Ok(mesh),
  Err(original)=>{
   // A single ring can be triangulated directly without hole bridges.
   // Do not attempt a hole-blind recovery for a ring with inner boundaries.
   let retry=original=="EXTRUDE_TRIANGULATION_DEGENERATE"||
    original=="EXTRUDE_TRIANGULATION_AREA_MISMATCH"||
    original=="EXTRUDE_TRIANGULATION_EMPTY"||
    original=="EXTRUDE_TRIANGULATION_FAILED"||
    original.starts_with("EXTRUDE_MESH_INVALID:");
   if !retry||rings.len()!=1||vertices2d.len()>512{return Err(original)}
   let recovered=triangulate_simple_ring_fallback(&vertices2d)
    .map_err(|e|format!("EXTRUDE_FALLBACK_FAILED:{e}; original={original}"))?;
   mesh_from_triangles(&vertices2d,&ranges,&recovered,target_area,depth)
  }
 }
}

/// The authored Polygon, Curve2D, Boolean Region and all of their points are
/// unchanged. Earcut is preferred; if it produces a degenerate cap for a
/// valid hole-free resolved contour, a bounded deterministic ear clipper
/// triangulates the SAME indexed boundary, preserving all original wall edges.
/// Holes always use the original Earcut path and retain strict mesh auditing.
pub fn extrude_regions(regions:&[ResolvedRegion2D],depth:f64)->Result<Mesh,String>{
 if !depth.is_finite()||!(0.001..=1e8).contains(&depth){return Err("EXTRUDE_DEPTH_INVALID".into())}
 if regions.is_empty()||regions.len()>64{return Err("EXTRUDE_REGION_COUNT_INVALID".into())}
 let mut result=Mesh::default();
 for region in regions{
  let mut rings=vec![ring_points(&region.outer_loop,false)?];
  for hole in &region.holes{rings.push(ring_points(hole,true)?)}
  result.append(extrude_one_region(&rings,depth)?)?;
 }
 Ok(result)
}

#[cfg(test)]mod tests {
 use super::*;
 use crate::profile2d::{ResolvedPoint,VertexTreatment};
 fn lp(uid:&str,points:&[[f64;2]])->ResolvedLoop {
  ResolvedLoop{loop_uid:uid.into(),points:points.iter().enumerate().map(|(i,p)|ResolvedPoint{point_uid:format!("{uid}_{i}"),u:p[0],v:p[1],treatment:VertexTreatment::default()}).collect()}
 }
 #[test]fn panel_with_center_hole_is_watertight() {
  let p=ResolvedRegion2D{outer_loop:lp("wall",&[[-50.,-30.],[50.,-30.],[50.,30.],[-50.,30.]]),holes:vec![lp("hole",&[[10.,-10.],[-10.,-10.],[-10.,10.],[10.,10.]])]};
  let m=extrude_regions(&[p],12.).unwrap();let audit=m.audit();
  assert_eq!((audit.boundary_edges,audit.nonmanifold_edges,audit.inconsistent_edges,audit.degenerate_faces),(0,0,0,0));
  assert!(!m.faces.is_empty());
 }
 #[test]fn two_islands_and_boundary_cut() {
  let region=ResolvedRegion2D{outer_loop:lp("notch",&[[-20.,-10.],[5.,-10.],[5.,-5.],[0.,-5.],[0.,5.],[5.,5.],[5.,10.],[-20.,10.]]),holes:vec![]};
  let second=ResolvedRegion2D{outer_loop:lp("island",&[[30.,-10.],[40.,-10.],[40.,10.],[30.,10.]]),holes:vec![]};
  let mesh=extrude_regions(&[region,second],8.).unwrap();assert_eq!(mesh.audit().boundary_edges,0);
  assert!(extrude_regions(&[],8.).is_err());
 }
 #[test]fn smooth_boundary_cut_triangulates_at_multiple_cyclic_starts(){
  // C1.2 fixture: this is a *valid* smooth/Boolean contour, but Earcut may
  // select a degenerate ear for some equivalent start indices.
  let data:serde_json::Value=serde_json::from_str(include_str!(
   "../../../doc/EXAMPLES/RW_CURVE2D_C1_2_PROFILE_REGION_FIXTURES.json"
  )).unwrap();
  let case=data["cases"].as_array().unwrap().iter()
   .find(|c|c["name"]=="smooth_with_boundary_cut").unwrap();
  let source=case["expected"]["regions"][0]["outerLoop"]["points"].as_array().unwrap();
  let points=source.iter().map(|p|[p["u"].as_f64().unwrap(),p["v"].as_f64().unwrap()]).collect::<Vec<_>>();
  assert!(points.len()>40);
  for phase in [0usize,1,2,3,5,8,13,21,34]{
   let mut current=points.clone();let shift=phase%current.len();current.rotate_left(shift);
   let region=ResolvedRegion2D{outer_loop:lp("smooth_cut",&current),holes:vec![]};
   let mesh=extrude_regions(&[region],12.0)
    .unwrap_or_else(|e|panic!("phase {phase}: {e}"));
   let audit=mesh.audit();
   assert_eq!((audit.boundary_edges,audit.nonmanifold_edges,audit.inconsistent_edges,
              audit.degenerate_faces,audit.invalid_indices),(0,0,0,0,0),"phase {phase}: {audit:?}");
   assert_eq!(mesh.vertices.len(),points.len()*2);
  }
 }
 #[test]fn fallback_is_exact_and_independent_of_cyclic_start(){
  let data:serde_json::Value=serde_json::from_str(include_str!(
   "../../../doc/EXAMPLES/RW_CURVE2D_C1_2_PROFILE_REGION_FIXTURES.json"
  )).unwrap();
  let case=data["cases"].as_array().unwrap().iter()
   .find(|c|c["name"]=="smooth_with_boundary_cut").unwrap();
  let source=case["expected"]["regions"][0]["outerLoop"]["points"].as_array().unwrap();
  let points=source.iter().map(|p|[p["u"].as_f64().unwrap(),p["v"].as_f64().unwrap()]).collect::<Vec<_>>();
  let expected_area=twice_area(&points).abs()*0.5;
  for phase in [0usize,1,2,3,5,8,13,21,34]{
   let mut ring=points.clone();let shift=phase%ring.len();ring.rotate_left(shift);
   let triangles=triangulate_simple_ring_fallback(&ring)
    .unwrap_or_else(|e|panic!("phase {phase}: {e}"));
   assert_eq!(triangles.len(),3*(ring.len()-2));
   let area=triangles.chunks_exact(3).map(|t|{
    let a=triangle_area2(ring[t[0]],ring[t[1]],ring[t[2]]);
    assert!(a>1e-12,"phase {phase}: degenerate fallback triangle: {t:?}");
    a*0.5
   }).sum::<f64>();
   assert!((area-expected_area).abs()<expected_area*1e-10);
   let mesh=mesh_from_triangles(&ring,&[(0,ring.len())],&triangles,expected_area,12.0)
    .unwrap_or_else(|e|panic!("phase {phase}: mesh {e}"));
   assert_eq!(mesh.vertices.len(),2*ring.len());
   assert_eq!(mesh.audit(),crate::TopologyAudit::default());
   let volume=mesh.faces.iter().map(|f|{
    let p=mesh.vertices[f[0] as usize];
    let q=mesh.vertices[f[1] as usize];
    let r=mesh.vertices[f[2] as usize];
    (p.x*(q.y*r.z-q.z*r.y)+p.y*(q.z*r.x-q.x*r.z)+
     p.z*(q.x*r.y-q.y*r.x))/6.0
   }).sum::<f64>();
   let expected_volume=expected_area*12.0;
   assert!((volume-expected_volume).abs()<=1e-8+expected_volume*1e-8,
    "phase {phase}: volume={volume} expected={expected_volume}");
  }
 }
 #[test]fn fallback_never_rewrites_an_invalid_contour(){
  let collapsed=[[0.,0.],[10.,0.],[20.,0.]];
  assert!(triangulate_simple_ring_fallback(&collapsed).is_err());
  let duplicate=[[0.,0.],[10.,0.],[10.,0.],[10.,10.],[0.,10.]];
  assert!(triangulate_simple_ring_fallback(&duplicate).is_err());
  let clockwise=[[0.,0.],[0.,10.],[10.,10.],[10.,0.]];
  assert!(triangulate_simple_ring_fallback(&clockwise).is_err());
  let crossed=[[0.,0.],[10.,0.],[0.,10.],[10.,10.],[2.,5.]];
  assert!(!ring_is_simple(&crossed));
 }
 #[test]fn no_geometry_repair_for_degenerate_rings(){
  let collinear=ResolvedRegion2D{outer_loop:lp("collapsed",&[[0.,0.],[10.,0.],[20.,0.]]),holes:vec![]};
  assert!(extrude_regions(&[collinear],5.).is_err());
 }

}
