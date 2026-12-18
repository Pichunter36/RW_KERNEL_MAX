//! J1-M: deterministic GLB 2.0 materialization of *evaluated* RW_KERNEL Mesh parts.
//! One glTF node and mesh per semantic Body, not a flattened viewport preview.
//! Local authored coordinates: mm, +Z. GLB: meters, +Y, `(x,y,z)->(x,z,-y)`.
//! Export-only smoothing: keep coplanar / curved surfaces smooth, split glTF
//! vertex indices across hard edges. Do NOT modify RW_KERNEL's indexed Mesh.
use crate::{Mesh,Vec3};
use serde_json::json;
use std::collections::HashMap;

pub struct GlbPart {pub name:String,pub mesh:Mesh,pub translation_mm:[f64;3]}
fn map(v:Vec3)->[f32;3]{[(v.x/1000.) as f32,(v.z/1000.) as f32,(-v.y/1000.) as f32]}
fn append_f32(bin:&mut Vec<u8>,value:f32){bin.extend_from_slice(&value.to_le_bytes());}
fn append_u32(bin:&mut Vec<u8>,value:u32){bin.extend_from_slice(&value.to_le_bytes());}
fn pad_bin(bin:&mut Vec<u8>){while bin.len()%4!=0{bin.push(0)}}
fn cross(a:[f64;3],b:[f64;3])->[f64;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn dot(a:[f64;3],b:[f64;3])->f64{a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn sub(a:[f64;3],b:[f64;3])->[f64;3]{[a[0]-b[0],a[1]-b[1],a[2]-b[2]]}
fn normalized(v:[f64;3])->Option<[f64;3]>{let n=dot(v,v).sqrt();if n<=1e-24||!n.is_finite(){None}else{Some([v[0]/n,v[1]/n,v[2]/n])}}
fn glb_basis_mm(v:Vec3)->[f64;3]{[v.x,v.z,-v.y]}

/// Union only the *corners* of adjacent triangles whose normals meet the
/// fixed crease threshold. This is export shading data, not a topology edit.
/// Connecting by common vertex alone would bleed a cap normal into a wall,
/// and connecting disconnected shells would mix unrelated surfaces.
struct CornerSets {parent:Vec<usize>}
impl CornerSets {
 fn new(size:usize)->Self{Self{parent:(0..size).collect()}}
 fn find(&mut self,x:usize)->usize{let p=self.parent[x];if p==x{x}else{let root=self.find(p);self.parent[x]=root;root}}
 fn union(&mut self,a:usize,b:usize){let x=self.find(a);let y=self.find(b);if x<y{self.parent[y]=x}else if y<x{self.parent[x]=y}}
}

/// Export-only indexed vertices + angle-weighted vertex normals.
/// Faces remain in the original order and orientation; multiple shading
/// vertices may reference the same position along a hard crease.
fn shade_mesh(m:&Mesh)->Result<(Vec<[f32;3]>,Vec<[f32;3]>,Vec<u32>),String>{
 // A 55-degree crease preserves circular / sweep curvature while separating
 // the ~90-degree boundaries of planar caps and straight sides.
 const CREASE_COS:f64=0.573576436351046; // cos(55 degrees)
 let mut face_normals=Vec::with_capacity(m.faces.len());
 let mut corner_angles=Vec::with_capacity(m.faces.len());
 let mut edge_corners:HashMap<(u32,u32),Vec<(usize,usize)>>=HashMap::new();
 for (fi,face) in m.faces.iter().enumerate(){
  let p=[glb_basis_mm(m.vertices[face[0] as usize]),glb_basis_mm(m.vertices[face[1] as usize]),glb_basis_mm(m.vertices[face[2] as usize])];
  let n=normalized(cross(sub(p[1],p[0]),sub(p[2],p[0]))).ok_or("GLB_FACE_NORMAL_INVALID")?;
  face_normals.push(n);
  let mut angles=[0f64;3];
  for c in 0..3 {
   let a=normalized(sub(p[(c+1)%3],p[c])).ok_or("GLB_FACE_NORMAL_INVALID")?;
   let b=normalized(sub(p[(c+2)%3],p[c])).ok_or("GLB_FACE_NORMAL_INVALID")?;
   // atan2 is stable for very narrow but still non-degenerate cap triangles.
   let tangent_cross=cross(a,b);
   angles[c]=dot(tangent_cross,tangent_cross).sqrt().atan2(dot(a,b));
   let vi=face[c];let vj=face[(c+1)%3];let low=vi.min(vj);let high=vi.max(vj);
   let low_corner=fi*3+if vi==low{c}else{(c+1)%3};
   let high_corner=fi*3+if vi==high{c}else{(c+1)%3};
   edge_corners.entry((low,high)).or_default().push((low_corner,high_corner));
  }
  corner_angles.push(angles);
 }
 let mut groups=CornerSets::new(m.faces.len()*3);
 for touches in edge_corners.values(){
  if touches.len()!=2{continue} // Never smooth a non-manifold or boundary edge.
  let a=touches[0];let b=touches[1];
  let na=face_normals[a.0/3];let nb=face_normals[b.0/3];
  if dot(na,nb)>=CREASE_COS {
   groups.union(a.0,b.0);groups.union(a.1,b.1);
  }
 }
 let mut source_to_export=HashMap::<usize,u32>::new();
 let mut positions=Vec::<[f32;3]>::new();
 let mut normal_sums=Vec::<[f64;3]>::new();
 let mut indices=Vec::<u32>::with_capacity(m.faces.len()*3);
 for (fi,face) in m.faces.iter().enumerate(){
  for corner in 0..3 {
   let root=groups.find(fi*3+corner);
   let idx=match source_to_export.get(&root){
    Some(&idx)=>idx,
    None=>{
     let idx=u32::try_from(positions.len()).map_err(|_|"GLB_VERTEX_LIMIT")?;
     positions.push(map(m.vertices[face[corner] as usize]));
     normal_sums.push([0.;3]);source_to_export.insert(root,idx);idx
    }
   };
   indices.push(idx);
   let weight=corner_angles[fi][corner];
   let sum=&mut normal_sums[idx as usize];
   for axis in 0..3{sum[axis]+=face_normals[fi][axis]*weight}
  }
 }
 let mut normals=Vec::with_capacity(normal_sums.len());
 for sum in normal_sums {
  let n=normalized(sum).ok_or("GLB_VERTEX_NORMAL_INVALID")?;
  normals.push([n[0] as f32,n[1] as f32,n[2] as f32]);
 }
 Ok((positions,normals,indices))
}

pub fn encode_glb(parts:&[GlbPart],object_name:&str)->Result<Vec<u8>,String>{
 encode_glb_inner(parts,object_name,None)
}
/// Candidate export profile: caller must supply an already resolved, admitted
/// uniform base/metal/roughness material for every referenced UID. No texture,
/// Normal, coat, opacity, optics or GAS export is implied. Never substitute this
/// profile automatically for a full authored material graph.
#[derive(Clone,Debug)]
pub struct GlbUniformMaterial{pub material_uid:Option<String>,pub base_color_linear:[f32;3],pub metallic:f32,pub roughness:f32}
pub fn encode_glb_regional_uniform(parts:&[GlbPart],object_name:&str,sections:&[Vec<crate::material_geometry::MaterialSection>],materials:&[GlbUniformMaterial])->Result<Vec<u8>,String>{
 encode_glb_inner(parts,object_name,Some((sections,materials)))
}
fn encode_glb_inner(parts:&[GlbPart],object_name:&str,regional:Option<(&[Vec<crate::material_geometry::MaterialSection>],&[GlbUniformMaterial])>)->Result<Vec<u8>,String>{
 use crate::material_geometry::{ResolvedMaterial,SectionPlan};
 if parts.is_empty()||parts.len()>64{return Err("GLB_PART_COUNT_INVALID".into())}
 let mut material_indices=std::collections::BTreeMap::new();let mut material_rows=Vec::new();
 if let Some((sections,materials))=regional{
  if sections.len()!=parts.len()||materials.is_empty()||materials.len()>256||sections.iter().try_fold(0usize,|sum,rows|sum.checked_add(rows.len())).is_none_or(|n|n>65_536){return Err("GLB_REGIONAL_BUDGET".into())}
  for (i,m) in materials.iter().enumerate(){
   if m.material_uid.as_deref().is_some_and(|id|id.is_empty()||id.len()>128||id.chars().any(char::is_control))||material_indices.insert(m.material_uid.clone(),i).is_some()||m.base_color_linear.iter().chain([&m.metallic,&m.roughness]).any(|v|!v.is_finite()||*v<0.||*v>1.){return Err("GLB_REGIONAL_MATERIAL_INVALID".into())}
   material_rows.push(json!({"name":m.material_uid.as_deref().unwrap_or("Default Neutral"),"pbrMetallicRoughness":{"baseColorFactor":[m.base_color_linear[0],m.base_color_linear[1],m.base_color_linear[2],1.],"metallicFactor":m.metallic,"roughnessFactor":m.roughness},"extras":{"rwMaterialUid":m.material_uid}}));
  }
 }

 let mut bin=Vec::<u8>::new();let mut views=vec![];let mut accessors=vec![];let mut meshes=vec![];let mut nodes=vec![];
 for (part_index,part) in parts.iter().enumerate() {
  let m=&part.mesh;
  if m.vertices.len()<3||m.faces.is_empty()||m.vertices.len()>1_000_000||m.faces.len()>2_000_000{return Err("GLB_MESH_LIMIT".into())}
  if part.translation_mm.iter().any(|v|!v.is_finite()||v.abs()>1e8){return Err("GLB_TRANSLATION_INVALID".into())}
  let audit=m.audit();if audit.invalid_indices!=0||audit.degenerate_faces!=0{return Err("GLB_MESH_INVALID".into())}
  let (pts,normals,indices)=shade_mesh(m)?;
  if pts.iter().flatten().any(|v|!v.is_finite())||normals.iter().flatten().any(|v|!v.is_finite()){return Err("GLB_VERTEX_INVALID".into())}
  let mut lo=[f32::INFINITY;3];let mut hi=[f32::NEG_INFINITY;3];
  for p in &pts{for a in 0..3{lo[a]=lo[a].min(p[a]);hi[a]=hi[a].max(p[a])}}
  let position_offset=bin.len();for p in &pts{for &v in p{append_f32(&mut bin,v)}}pad_bin(&mut bin);
  let pos_view=views.len();views.push(json!({"buffer":0,"byteOffset":position_offset,"byteLength":pts.len()*12,"target":34962}));
  let pos_acc=accessors.len();accessors.push(json!({"bufferView":pos_view,"componentType":5126,"count":pts.len(),"type":"VEC3","min":lo,"max":hi}));
  let normal_offset=bin.len();for n in &normals{for &v in n{append_f32(&mut bin,v)}}pad_bin(&mut bin);
  let normal_view=views.len();views.push(json!({"buffer":0,"byteOffset":normal_offset,"byteLength":normals.len()*12,"target":34962}));
  let normal_acc=accessors.len();accessors.push(json!({"bufferView":normal_view,"componentType":5126,"count":normals.len(),"type":"VEC3"}));
  let index_offset=bin.len();for &idx in &indices{append_u32(&mut bin,idx)}pad_bin(&mut bin);
  let idx_view=views.len();views.push(json!({"buffer":0,"byteOffset":index_offset,"byteLength":indices.len()*4,"target":34963}));
  // Shade the COMPLETE mesh first. Material boundaries must not introduce
  // artificial creases, vertex duplication or separate semantic objects.
  let primitives=if let Some((sections,_))=regional{
   let plan=SectionPlan::from_sections(m.faces.len(),sections[part_index].clone())?;
   let mut primitives=Vec::with_capacity(plan.bindings.len());
   for s in plan.bindings{
    let material_uid=match &plan.owners[s.owner_index as usize]{ResolvedMaterial::DefaultNeutral=>None,ResolvedMaterial::Local(uid)=>Some(uid.clone())};
    let material=*material_indices.get(&material_uid).ok_or("GLB_REGIONAL_MATERIAL_MISSING")?;
    let idx_acc=accessors.len();accessors.push(json!({"bufferView":idx_view,"byteOffset":s.first_triangle*12,"componentType":5125,"count":s.triangle_count*3,"type":"SCALAR"}));
    primitives.push(json!({"attributes":{"POSITION":pos_acc,"NORMAL":normal_acc},"indices":idx_acc,"mode":4,"material":material,"extras":{"rwSlotUid":s.slot_uid,"rwMaterialUid":material_uid,"firstTriangle":s.first_triangle,"triangleCount":s.triangle_count}}));
   }primitives
  }else{
   let idx_acc=accessors.len();accessors.push(json!({"bufferView":idx_view,"componentType":5125,"count":indices.len(),"type":"SCALAR"}));
   vec![json!({"attributes":{"POSITION":pos_acc,"NORMAL":normal_acc},"indices":idx_acc,"mode":4})]
  };
  let mesh_idx=meshes.len();meshes.push(json!({"name":part.name,"primitives":primitives}));
  let tr=map(Vec3::new(part.translation_mm[0],part.translation_mm[1],part.translation_mm[2]));
  nodes.push(json!({"name":part.name,"mesh":mesh_idx,"translation":tr,"extras":{"rwBodyUid":part.name}}));
 }
 let scene_nodes:Vec<usize>=(0..nodes.len()).collect();
 let mut root=json!({"asset":{"version":"2.0","generator":"RW_KERNEL_MAX J1 GLB 0.2"},
  "scene":0,"scenes":[{"name":object_name,"nodes":scene_nodes}],"nodes":nodes,"meshes":meshes,
  "accessors":accessors,"bufferViews":views,"buffers":[{"byteLength":bin.len()}],
  "extras":{"rwExport":{"units":"m","up":"+Y","basis":"x,z,-y","sourceUnits":"mm","space":"OBJECT_LOCAL","meshOnly":true,"normalPolicy":"ANGLE_WEIGHTED_55_DEGREE_CREASE"}}});
 if regional.is_some(){root["materials"]=json!(material_rows);root["extras"]["rwExport"]["meshOnly"]=json!(false);root["extras"]["rwExport"]["materialProfile"]=json!("REGIONAL_UNIFORM_BASE_METAL_ROUGHNESS_CANDIDATE");}
 let mut json_bytes=serde_json::to_vec(&root).map_err(|_|"GLB_JSON_ENCODE")?;
 while json_bytes.len()%4!=0{json_bytes.push(b' ')}
 let total=12usize.checked_add(8+json_bytes.len()).and_then(|n|n.checked_add(8+bin.len())).ok_or("GLB_SIZE_LIMIT")?;
 if total>32*1024*1024{return Err("GLB_SIZE_LIMIT".into())}
 let mut out=Vec::with_capacity(total);out.extend_from_slice(b"glTF");out.extend_from_slice(&2u32.to_le_bytes());out.extend_from_slice(&(total as u32).to_le_bytes());
 out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());out.extend_from_slice(b"JSON");out.extend_from_slice(&json_bytes);
 out.extend_from_slice(&(bin.len() as u32).to_le_bytes());out.extend_from_slice(b"BIN\0");out.extend_from_slice(&bin);Ok(out)
}
#[cfg(test)]mod tests{
 use super::*;
 use serde_json::Value;
 fn decode(bytes:&[u8])->(Value,&[u8]){
  assert_eq!(&bytes[..4],b"glTF");
  assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize,bytes.len());
  let json_len=u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
  let root:Value=serde_json::from_slice(&bytes[20..20+json_len]).unwrap();
  let start=20+json_len;assert_eq!(&bytes[start+4..start+8],b"BIN\0");
  (root,&bytes[start+8..])
 }
 fn floats(root:&Value,bin:&[u8],accessor:usize)->Vec<[f32;3]>{
  let a=&root["accessors"][accessor];let view=&root["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
  let offset=view["byteOffset"].as_u64().unwrap() as usize;
  (0..a["count"].as_u64().unwrap() as usize).map(|i|{
   let s=offset+i*12;
   std::array::from_fn(|j|f32::from_le_bytes(bin[s+j*4..s+j*4+4].try_into().unwrap()))
  }).collect()
 }
 fn single(mesh:Mesh)->(Value,Vec<u8>){
  let bytes=encode_glb(&[GlbPart{name:"test_part".into(),mesh,translation_mm:[0.;3]}],"test").unwrap();
  let (root,bin)=decode(&bytes);(root,bin.to_vec())
 }
 #[test]fn glb_has_two_distinct_meshes_and_is_aligned(){
  let mesh=Mesh{vertices:vec![Vec3::new(0.,0.,0.),Vec3::new(1000.,0.,0.),Vec3::new(0.,1000.,0.)],faces:vec![[0,1,2]]};
  let parts=[GlbPart{name:"a".into(),mesh:mesh.clone(),translation_mm:[0.;3]},GlbPart{name:"b".into(),mesh,translation_mm:[0.,0.,1000.]}];
  let data=encode_glb(&parts,"test").unwrap();let (v,_)=decode(&data);
  assert_eq!(v["meshes"].as_array().unwrap().len(),2);assert_eq!(v["nodes"].as_array().unwrap().len(),2);
  assert_eq!(v["accessors"][0]["max"],json!([1.,0.,0.]));
 }
 #[test]fn coplanar_cap_has_one_normal_even_across_diagonal(){
  let mesh=Mesh{vertices:vec![Vec3::new(0.,0.,0.),Vec3::new(1000.,0.,0.),Vec3::new(1000.,1000.,0.),Vec3::new(0.,1000.,0.)],faces:vec![[0,1,2],[0,2,3]]};
  let (root,bin)=single(mesh);
  let positions=floats(&root,&bin,0);let normals=floats(&root,&bin,1);
  assert_eq!(positions.len(),4);
  for n in normals{assert!(n[1] > 0.99999,"coplanar cap normal: {n:?}");}
 }
 #[test]fn ninety_degree_cap_to_wall_duplicates_only_shading_vertices(){
  let mesh=Mesh{vertices:vec![Vec3::new(0.,0.,0.),Vec3::new(1000.,0.,0.),Vec3::new(0.,1000.,0.),Vec3::new(0.,0.,1000.)],faces:vec![[0,1,2],[1,0,3]]};
  let (root,bin)=single(mesh);
  let positions=floats(&root,&bin,0);let normals=floats(&root,&bin,1);
  assert_eq!(positions.len(),6,"hard shared edge must split glTF vertices");
  let origin_normals:Vec<_>=positions.iter().enumerate().filter(|(_,p)|p.iter().all(|x|x.abs()<1e-6)).map(|(i,_)|normals[i]).collect();
  assert_eq!(origin_normals.len(),2);
  assert!(dot(origin_normals[0].map(f64::from),origin_normals[1].map(f64::from)).abs()<1e-6);
 }
 #[test]fn gently_bending_faces_share_shading_vertices(){
  // Two faces join with an angle well below 55 degrees, like adjacent sweep rings.
  let mesh=Mesh{vertices:vec![Vec3::new(0.,0.,0.),Vec3::new(1000.,0.,0.),Vec3::new(0.,1000.,0.),Vec3::new(0.,-1000.,350.)],faces:vec![[0,1,2],[1,0,3]]};
  let (root,bin)=single(mesh);
  let positions=floats(&root,&bin,0);
  assert_eq!(positions.len(),4,"smooth shared edge must keep the same shading vertices");
 }
 #[test]fn regional_uniform_primitives_share_shading_vertices_and_reject_missing_material(){
  use crate::material_geometry::{MaterialSection,ResolvedMaterial};
  let mesh=Mesh{vertices:vec![Vec3::new(0.,0.,0.),Vec3::new(1000.,0.,0.),Vec3::new(0.,1000.,0.),Vec3::new(0.,-1000.,350.)],faces:vec![[0,1,2],[1,0,3]]};
  let parts=[GlbPart{name:"body".into(),mesh,translation_mm:[0.;3]}];
  let mut sections=vec![vec![MaterialSection{first_triangle:0,triangle_count:1,slot_uid:Some("paint".into()),material:ResolvedMaterial::Local("user:paint".into())},MaterialSection{first_triangle:1,triangle_count:1,slot_uid:None,material:ResolvedMaterial::DefaultNeutral}]];
  let materials=[GlbUniformMaterial{material_uid:None,base_color_linear:[0.5;3],metallic:0.,roughness:0.5},GlbUniformMaterial{material_uid:Some("user:paint".into()),base_color_linear:[0.1,0.2,0.3],metallic:0.8,roughness:0.2}];
  let bytes=encode_glb_regional_uniform(&parts,"object",&sections,&materials).unwrap();let (root,bin)=decode(&bytes);
  assert_eq!(root["nodes"].as_array().unwrap().len(),1);let p=root["meshes"][0]["primitives"].as_array().unwrap();assert_eq!(p.len(),2);assert_eq!(p[0]["material"],1);assert_eq!(p[1]["material"],0);assert_eq!(p[0]["attributes"],p[1]["attributes"]);assert_eq!(p[0]["extras"]["rwSlotUid"],"paint");
  assert_eq!(floats(&root,bin,0).len(),4);assert_eq!(root["accessors"][2]["byteOffset"],0);assert_eq!(root["accessors"][3]["byteOffset"],12);assert_eq!(root["accessors"][2]["count"],3);assert_eq!(root["accessors"][3]["count"],3);
  assert!(encode_glb_regional_uniform(&parts,"object",&sections,&materials[..1]).is_err());sections[0][1].first_triangle=0;assert!(encode_glb_regional_uniform(&parts,"object",&sections,&materials).is_err());
 }

}
