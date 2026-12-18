//! RW_KERNEL -> rw.render/0.8 integration boundary, owned by MAX.
//! One-way copy: no GPU type, DXR primitive, backend ID or COM pointer leaks
//! into the authoritative RW_KERNEL document. P20.2 legacy DXR remains intact.
use rw_kernel::render_scene as kernel;
use rw_render_contracts::{legacy_gpu_scene as gpu,wire as render};

pub fn kernel_to_gpu_scene(scene:kernel::NativeRenderScene)->Result<gpu::NativeRenderScene,String>{
 let converted=gpu::NativeRenderScene{
  document_revision:scene.document_revision,
  meshes:scene.meshes.into_iter().map(|m|gpu::NativeRenderMesh{
   geometry_key:m.geometry_key,vertices:m.vertices,indices:m.indices}).collect(),
  instances:scene.instances.into_iter().map(|i|gpu::NativeRenderInstance{
   object_id:i.object_id,geometry_key:i.geometry_key,geometry_revision:i.geometry_revision,
   world_transform:i.world_transform,display_color:i.display_color}).collect(),
  issues:scene.issues.into_iter().map(|issue|gpu::NativeRenderIssue{
   object_id:issue.object_id,code:issue.code}).collect(),
  geometry_bytes:scene.geometry_bytes,triangle_count:scene.triangle_count,
 };
 converted.validate()?;
 Ok(converted)
}

/// Canonical 0.8 snapshot is data-only and contains no GPU implementation.
/// Materials use only the intentionally limited legacy display-colour fallback;
/// actual RW_SURFACE transport will be wired by the later materials stage.
pub fn kernel_to_wire_scene(scene:&kernel::NativeRenderScene,scene_id:&str)
 ->Result<render::WireSceneSnapshot,String>{
 use std::collections::BTreeMap;
 let mut meshes=Vec::with_capacity(scene.meshes.len());
 let mut keys=BTreeMap::new();
 for mesh in &scene.meshes {
  let id=format!("mesh.{}",mesh.geometry_key);
  keys.insert(mesh.geometry_key,id.clone());
  meshes.push(render::WireMesh{id,
   positions:mesh.vertices.iter().flat_map(|v|v.iter().map(|n|*n as f64)).collect(),
   indices:mesh.indices.clone(),authored_uv:None,authored_frames:None});
 }
 let instances=scene.instances.iter().map(|i|{
  render::WireInstance{id:i.object_id.clone(),
   mesh_id:keys.get(&i.geometry_key).cloned().unwrap_or_default(),
   material_id:None,
   transform:i.world_transform.map(|v|v as f64)}
 }).collect();
 let snapshot=render::WireSceneSnapshot{
  contract:render::CONTRACT.into(),scene_id:scene_id.into(),revision:scene.document_revision,
  epochs:render::RenderEpochs{geometry:scene.document_revision,
    transform:scene.document_revision,appearance:0},
  units:"mm".into(),up:"Z".into(),handedness:"RH".into(),
  meshes,materials:vec![],lights:vec![],instances,
 };
 snapshot.validate().map_err(str::to_owned)?;
 Ok(snapshot)
}

/// Read explicit QA authoring marker from the same locked Document snapshot.
pub fn collect_uv_qa_fixtures(objects:&[rw_kernel::universal_object::ObjectRecord])->Result<std::collections::BTreeMap<String,String>,String>{
 let mut fixtures=std::collections::BTreeMap::new();
 for object in objects{
  if let Some(value)=object.extensions.get("rwUvQaFixture"){
   let variant=value.as_str().filter(|v|matches!(*v,"A"|"B")).ok_or("RW_UV181_QA_VARIANT_INVALID")?;
   if object.type_id!="rw.geometry.box"{return Err("RW_UV181_QA_BOX_REQUIRED".into());}
   fixtures.insert(object.id.clone(),variant.to_owned());
  }
 }
 if fixtures.len()>128{return Err("RW_UV181_QA_OBJECT_BUDGET".into());}
 Ok(fixtures)
}

/// QA-only chart generator on the exact evaluated triangles, not an importer.
/// Local millimetres -> metric metres. Alternating mirror + shear, B changes
/// only UV. A/B are intentionally visibly different from dominant-axis UV.
fn qa_uv(mesh:&render::WireMesh,variant:&str)->Result<render::WireAuthoredUv,String>{
 if !matches!(variant,"A"|"B")||mesh.indices.len()!=36||mesh.positions.len()>108||mesh.positions.len()%3!=0{
  return Err("RW_UV181_QA_SIMPLE_BOX_REQUIRED".into());
 }
 let mut uv=Vec::with_capacity(mesh.indices.len()*2);
 for (face,tri) in mesh.indices.chunks_exact(3).enumerate(){
  let point=|i:u32|->[f64;3]{let k=i as usize*3;[mesh.positions[k],mesh.positions[k+1],mesh.positions[k+2]]};
  let a=point(tri[0]);let b=point(tri[1]);let c=point(tri[2]);
  let e=[b[0]-a[0],b[1]-a[1],b[2]-a[2]];
  let f=[c[0]-a[0],c[1]-a[1],c[2]-a[2]];
  let n=[(e[1]*f[2]-e[2]*f[1]).abs(),(e[2]*f[0]-e[0]*f[2]).abs(),(e[0]*f[1]-e[1]*f[0]).abs()];
  let axis=if n[0]>=n[1]&&n[0]>=n[2]{0}else if n[1]>=n[2]{1}else{2};
  if n[axis]<=1e-12{return Err("RW_UV181_QA_DEGENERATE_TRIANGLE".into());}
  let sign=if face%2==0{1.}else{-1.};
  for &i in tri{
   let p=point(i);let x=p[(axis+1)%3]/1000.;let y=p[(axis+2)%3]/1000.;
   let (u,v)=if variant=="A"{(sign*(1.6*x+0.35*y),0.65*y)}else{(sign*(0.35*x-1.25*y),1.4*x+0.25*y)};
   uv.extend([u+face as f64*0.071,v+face as f64*0.037]);
  }
 }
 let result=render::WireAuthoredUv{contract:render::AUTHORED_UV_CONTRACT.into(),units:"METRIC_METRES".into(),reference_mm:1000.,corner_uv:uv};
 result.validate(mesh.indices.len()).map_err(str::to_owned)?;Ok(result)
}

/// Runs only after the canonical geometry projection. Mixed scenes retain
/// legacy meshes. A/B keep identical mesh UID and geometry, proving UV-only
/// cache invalidation. Never mutate RW_KERNEL geometry or share an override
/// with another object that happens to use the same geometric fingerprint.
pub fn apply_uv_qa_fixtures(scene:&mut render::WireSceneSnapshot,fixtures:&std::collections::BTreeMap<String,String>)->Result<(),String>{
 if fixtures.is_empty(){return Ok(());}
 scene.validate().map_err(str::to_owned)?;
 let original:std::collections::BTreeMap<String,usize>=scene.meshes.iter().enumerate().map(|(i,m)|(m.id.clone(),i)).collect();
 let mut additions=Vec::new();
 let mut replacements=Vec::new();
 for (i,inst) in scene.instances.iter().enumerate() {
  if let Some(variant)=fixtures.get(&inst.id){
   let index=*original.get(&inst.mesh_id).ok_or("RW_UV181_QA_MESH_MISSING")?;
   let source=&scene.meshes[index];
   let uv=qa_uv(source,variant)?;
   let mut mesh=source.clone();mesh.authored_uv=Some(uv);
   mesh.id=format!("{}.uvqa.{}",mesh.id,inst.id);
   replacements.push((i,mesh.id.clone()));additions.push(mesh);
  }
 }
 if additions.is_empty(){return Ok(());}
 if additions.len()>128||scene.meshes.len()+additions.len()>4096{return Err("RW_UV181_QA_OBJECT_BUDGET".into());}
 for (i,id) in replacements{scene.instances[i].mesh_id=id;}
 let used:std::collections::BTreeSet<&str>=scene.instances.iter().map(|i|i.mesh_id.as_str()).collect();
 scene.meshes.retain(|m|used.contains(m.id.as_str()));
 scene.meshes.extend(additions);scene.contract=render::AUTHORED_UV_SCENE.into();
 scene.validate().map_err(str::to_owned)
}

/// Explicit authored source uses the same immutable wire carrier as QA, but
/// never regenerates coordinates or trusts a recipe/geometry key alone.
pub fn apply_authored_uv_sources(scene:&mut render::WireSceneSnapshot,sources:&std::collections::BTreeMap<String,crate::editor_document::authored_uv::Source>)->Result<(),String>{
 if sources.is_empty(){return Ok(());}
 scene.validate().map_err(str::to_owned)?;
 let original:std::collections::BTreeMap<String,usize>=scene.meshes.iter().enumerate().map(|(i,m)|(m.id.clone(),i)).collect();
 let mut additions=Vec::new();let mut replacements=Vec::new();
 for (i,inst) in scene.instances.iter().enumerate(){if let Some(uv)=sources.get(&inst.id){
  let index=*original.get(&inst.mesh_id).ok_or("RW_UV182_MESH_MISSING")?;
  let source=&scene.meshes[index];uv.validate_geometry(&source.positions,&source.indices)?;
  let mut mesh=source.clone();mesh.authored_uv=Some(uv.uv.clone());mesh.authored_frames=uv.frames.clone();mesh.id=format!("{}.uvsrc.{}",mesh.id,inst.id);
  replacements.push((i,mesh.id.clone()));additions.push(mesh);
 }}
 if additions.is_empty(){return Ok(());}
 if scene.meshes.len()+additions.len()>4096{return Err("RW_UV182_MESH_BUDGET".into());}
 for (i,id) in replacements{scene.instances[i].mesh_id=id;}
 let used:std::collections::BTreeSet<&str>=scene.instances.iter().map(|i|i.mesh_id.as_str()).collect();
 scene.meshes.retain(|m|used.contains(m.id.as_str()));scene.meshes.extend(additions);scene.contract=(if scene.meshes.iter().any(|m|m.authored_frames.is_some()){render::AUTHORED_FRAME_SCENE}else{render::AUTHORED_UV_SCENE}).into();
 scene.validate().map_err(str::to_owned)
}

#[cfg(test)]
mod tests{
 use super::*;
 fn uv181_scene(doc:&crate::editor_document::DocumentState)->render::WireSceneSnapshot{
  let (r,objects,issues)=doc.native_beauty_inputs().unwrap();
  let native=kernel::assemble_render_scene(r,objects,issues).unwrap();
  let mut scene=kernel_to_wire_scene(&native,"qa.uv181").unwrap();
  apply_uv_qa_fixtures(&mut scene,&collect_uv_qa_fixtures(doc.objects()).unwrap()).unwrap();scene
 }
 #[test]fn uv181_document_command_mixed_scene_roundtrip_and_undo(){
  use serde_json::json;
  let mut doc=crate::editor_document::DocumentState::new();
  let create=||json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}});
  let id=doc.dispatch_authoritative(create()).unwrap()["selected"].as_str().unwrap().to_owned();
  let other=doc.dispatch_authoritative(create()).unwrap()["selected"].as_str().unwrap().to_owned();
  let command=|name:&str|json!({"id":name,"target":id});
  let legacy=uv181_scene(&doc);assert_eq!(legacy.contract,render::CONTRACT);
  doc.dispatch_authoritative(command("object.uv_qa_a")).unwrap();
  let a=uv181_scene(&doc);assert_eq!(a.contract,render::AUTHORED_UV_SCENE);
  let authored=|s:&render::WireSceneSnapshot|s.meshes.iter().find(|m|m.authored_uv.is_some()).unwrap().clone();
  let ma=authored(&a);assert_eq!(ma.indices.len(),36);
  let other_id=a.instances.iter().find(|i|i.id==other).unwrap().mesh_id.as_str();
  assert!(a.meshes.iter().find(|m|m.id==other_id).unwrap().authored_uv.is_none());
  doc.dispatch_authoritative(command("object.uv_qa_b")).unwrap();
  let b=uv181_scene(&doc);let mb=authored(&b);
  assert!(b.revision>a.revision);assert_eq!(ma.id,mb.id);assert_eq!(ma.positions,mb.positions);assert_eq!(ma.indices,mb.indices);
  assert_ne!(ma.authored_uv.as_ref().unwrap().corner_uv,mb.authored_uv.as_ref().unwrap().corner_uv);
  doc.dispatch_authoritative(json!({"id":"history.undo"})).unwrap();
  assert_eq!(authored(&uv181_scene(&doc)).authored_uv.unwrap().corner_uv,ma.authored_uv.unwrap().corner_uv);
  doc.dispatch_authoritative(json!({"id":"history.redo"})).unwrap();
  let saved=doc.export_authoritative_document();let mut reopened=crate::editor_document::DocumentState::new();
  reopened.import_authoritative_document(saved).unwrap();
  let restored=uv181_scene(&reopened);assert_eq!(authored(&restored).authored_uv.unwrap().corner_uv,mb.authored_uv.unwrap().corner_uv);
  reopened.dispatch_authoritative(command("object.uv_qa_clear")).unwrap();
  let clear=uv181_scene(&reopened);assert_eq!(clear.contract,render::CONTRACT);assert_eq!(clear.meshes.len(),legacy.meshes.len());
 }
 #[test]fn uv182_wire_mixed_scene_and_exact_geometry_guard(){
  use crate::editor_document::authored_uv as uv;
  let mut doc=crate::editor_document::DocumentState::new();
  let create=||serde_json::json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}});
  let id=doc.dispatch_authoritative(create()).unwrap()["selected"].as_str().unwrap().to_owned();
  let other=doc.dispatch_authoritative(create()).unwrap()["selected"].as_str().unwrap().to_owned();
  let legacy=uv181_scene(&doc);
  let mesh_id=&legacy.instances.iter().find(|i|i.id==id).unwrap().mesh_id;
  let mesh=legacy.meshes.iter().find(|m|&m.id==mesh_id).unwrap();
  let source=uv::Source{contract:uv::CONTRACT.into(),geometry_sha256:uv::geometry_hash(&mesh.positions,&mesh.indices).unwrap(),uv:qa_uv(mesh,"A").unwrap(),frames:None};
  let sources=std::collections::BTreeMap::from([(id.clone(),source.clone())]);
  let mut a=legacy.clone();apply_authored_uv_sources(&mut a,&sources).unwrap();
  let find=|scene:&render::WireSceneSnapshot,id:&str|scene.meshes.iter().find(|m|m.id==scene.instances.iter().find(|i|i.id==id).unwrap().mesh_id).unwrap().clone();
  let ma=find(&a,&id);assert!(ma.authored_uv.is_some());assert!(find(&a,&other).authored_uv.is_none());
  let mut changed=source.clone();changed.uv=qa_uv(mesh,"B").unwrap();let mut b=legacy.clone();
  apply_authored_uv_sources(&mut b,&std::collections::BTreeMap::from([(id.clone(),changed)])).unwrap();
  let mb=find(&b,&id);assert_eq!(ma.id,mb.id);assert_eq!(ma.positions,mb.positions);assert_ne!(ma.authored_uv.unwrap().corner_uv,mb.authored_uv.unwrap().corner_uv);
  let mut stale=legacy.clone();stale.meshes.iter_mut().find(|m|&m.id==mesh_id).unwrap().positions[0]+=1.;
  assert!(apply_authored_uv_sources(&mut stale,&sources).is_err());
 }
 #[test]fn uv182_frame188_document_wire_roundtrip_and_guards(){
  use crate::editor_document::authored_uv as uv;
  use serde_json::json;
  let mut doc=crate::editor_document::DocumentState::new();
  let create=||json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}});
  let id=doc.dispatch_authoritative(create()).unwrap()["selected"].as_str().unwrap().to_owned();
  let other=doc.dispatch_authoritative(create()).unwrap()["selected"].as_str().unwrap().to_owned();
  let template=doc.dispatch_authoritative(json!({"id":"object.uv_authored_template","target":id})).unwrap();
  let legacy=uv181_scene(&doc);let rev=legacy.revision;
  let mesh_id=&legacy.instances.iter().find(|i|i.id==id).unwrap().mesh_id;
  let mesh=legacy.meshes.iter().find(|m|&m.id==mesh_id).unwrap();
  let count=mesh.indices.len();
  let source=json!({"contract":uv::FRAME_CONTRACT,"geometrySha256":template["source"]["geometrySha256"],"uv":qa_uv(mesh,"A").unwrap(),
   "frames":{"contract":render::AUTHORED_FRAME_CONTRACT,"cornerNormals":([0.,0.,1.].repeat(count)),"cornerTangents":([1.,0.,0.,1.].repeat(count))}});
  let command=|revision:u64,v:&serde_json::Value|json!({"id":"object.uv_authored_set","target":id,"payload":{"expectedRevision":revision,"source":v}});
  let mut bad=source.clone();bad["frames"]["cornerTangents"][3]=json!(-1.);
  assert!(doc.dispatch_authoritative(command(rev,&bad)).is_err());
  let mut bad=source.clone();bad["contract"]=json!(uv::CONTRACT);assert!(doc.dispatch_authoritative(command(rev,&bad)).is_err());
  let mut bad=source.clone();bad["frames"]=serde_json::Value::Null;assert!(doc.dispatch_authoritative(command(rev,&bad)).is_err());
  let mut bad=source.clone();bad["frames"]["cornerNormals"][2]=json!(-1.);
  assert!(doc.dispatch_authoritative(command(rev,&bad)).unwrap_err().contains("RW_FRAME188_NORMAL_HEMISPHERE"));
  let mut bad=source.clone();bad["geometrySha256"]=json!("0".repeat(64));assert!(doc.dispatch_authoritative(command(rev,&bad)).is_err());
  assert!(doc.dispatch_authoritative(command(rev+1,&source)).is_err());
  doc.dispatch_authoritative(command(rev,&source)).unwrap();
  let project=|d:&crate::editor_document::DocumentState|{
   let mut scene=uv181_scene(d);apply_authored_uv_sources(&mut scene,&uv::collect(d.objects()).unwrap()).unwrap();scene
  };
  let a=project(&doc);assert_eq!(a.contract,render::AUTHORED_FRAME_SCENE);
  let find=|scene:&render::WireSceneSnapshot,id:&str|scene.meshes.iter().find(|m|m.id==scene.instances.iter().find(|i|i.id==id).unwrap().mesh_id).unwrap().clone();
  let ma=find(&a,&id);assert!(find(&a,&other).authored_frames.is_none());
  assert_eq!(ma.authored_frames.as_ref().unwrap().corner_normals,[0.,0.,1.].repeat(count));
  let mut changed=source.clone();changed["frames"]["cornerTangents"]=json!(([0.,1.,0.,1.].repeat(count)));
  doc.dispatch_authoritative(command(a.revision,&changed)).unwrap();
  let b=project(&doc);let mb=find(&b,&id);assert_eq!(ma.id,mb.id);assert_eq!(ma.positions,mb.positions);assert_eq!(ma.indices,mb.indices);
  assert_eq!(ma.authored_uv.as_ref().unwrap().corner_uv,mb.authored_uv.as_ref().unwrap().corner_uv);
  assert_ne!(ma.authored_frames.as_ref().unwrap().corner_tangents,mb.authored_frames.as_ref().unwrap().corner_tangents);
  doc.dispatch_authoritative(json!({"id":"history.undo"})).unwrap();assert_eq!(find(&project(&doc),&id).authored_frames.unwrap().corner_tangents,[1.,0.,0.,1.].repeat(count));
  doc.dispatch_authoritative(json!({"id":"history.redo"})).unwrap();
  let mut reopened=crate::editor_document::DocumentState::new();reopened.import_authoritative_document(doc.export_authoritative_document()).unwrap();
  assert_eq!(find(&project(&reopened),&id).authored_frames.unwrap().corner_tangents,[0.,1.,0.,1.].repeat(count));
  let t=reopened.dispatch_authoritative(json!({"id":"object.uv_authored_template","target":id})).unwrap();assert_eq!(t["source"]["frames"],changed["frames"]);
  reopened.dispatch_authoritative(json!({"id":"object.uv_authored_clear","target":id})).unwrap();assert_eq!(project(&reopened).contract,render::CONTRACT);
 }
 #[test]fn uv182_mikk190_wire_projection(){
  use crate::editor_document::authored_uv as uv;
  use serde_json::json;
  let mut doc=crate::editor_document::DocumentState::new();
  let id=doc.dispatch_authoritative(json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}})).unwrap()["selected"].as_str().unwrap().to_owned();
  let template=doc.dispatch_authoritative(json!({"id":"object.uv_authored_template","target":id})).unwrap();
  let mut scene=uv181_scene(&doc);
  let mesh_id=scene.instances.iter().find(|i|i.id==id).unwrap().mesh_id.clone();
  let mesh=scene.meshes.iter().find(|m|m.id==mesh_id).unwrap().clone();
  let source=json!({"contract":uv::CONTRACT,"geometrySha256":template["source"]["geometrySha256"],"uv":qa_uv(&mesh,"A").unwrap()});
  let result=doc.dispatch_authoritative(json!({"id":"object.uv_authored_set","target":id,"payload":{"expectedRevision":scene.revision,"source":source}})).unwrap();
  doc.dispatch_authoritative(json!({"id":"object.uv_mikk_generate","target":id,"payload":{"expectedRevision":result["revision"]}})).unwrap();
  scene=uv181_scene(&doc);apply_authored_uv_sources(&mut scene,&uv::collect(doc.objects()).unwrap()).unwrap();
  assert_eq!(scene.contract,render::AUTHORED_FRAME_SCENE);
  let generated=scene.meshes.iter().find(|m|m.id==scene.instances.iter().find(|i|i.id==id).unwrap().mesh_id).unwrap();
  assert_eq!(generated.positions,mesh.positions);assert_eq!(generated.indices,mesh.indices);
  assert_eq!(generated.authored_uv.as_ref().unwrap().corner_uv,qa_uv(&mesh,"A").unwrap().corner_uv);
  generated.authored_frames.as_ref().unwrap().validate(mesh.indices.len()).unwrap();
 }
 #[test]fn ii2b_empty_kernel_scene_is_a_valid_canonical_snapshot(){
  let source=kernel::NativeRenderScene{document_revision:31,
   meshes:vec![],instances:vec![],issues:vec![],geometry_bytes:0,triangle_count:0};
  let wire=kernel_to_wire_scene(&source,"scene.empty").unwrap();
  assert_eq!(wire.revision,31);
  assert!(wire.meshes.is_empty() && wire.instances.is_empty());
  assert!(render::WireSceneSnapshot::parse_json(&wire.json().unwrap()).unwrap().instances.is_empty());
 }
 #[test]fn stable_kernel_to_sdk_scene_identity(){
  let input=kernel::NativeRenderScene{document_revision:7,
   meshes:vec![kernel::NativeRenderMesh{geometry_key:23,
     vertices:vec![[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]],indices:vec![0,1,2]}],
   instances:vec![kernel::NativeRenderInstance{object_id:"box".into(),geometry_key:23,
    geometry_revision:1,world_transform:[1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.],
    display_color:[0.7,0.6,0.5]}],issues:vec![],geometry_bytes:48,triangle_count:1};
  let wire=kernel_to_wire_scene(&input,"scene.test").unwrap();
  assert_eq!(wire.instances[0].mesh_id,"mesh.23");
  assert_eq!(render::WireSceneSnapshot::parse_json(&wire.json().unwrap()).unwrap().revision,7);
  let gpu=kernel_to_gpu_scene(input).unwrap();
  assert_eq!(gpu.info().document_revision,7);
 }
}
