//! S182/S188: bounded explicit UV and optional shading-frame attachment to the exact evaluated local mesh.
//! Geometry remains kernel-owned. No inferred correspondence or topology edits.
use super::DocumentState;
use rw_render_contracts::wire::{WireAuthoredUv,WireAuthoredFrames,uv_f32};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
pub const KEY:&str="rwAuthoredUvSource";
pub const CONTRACT:&str="RW_AUTHORED_UV_SOURCE_0.1";
pub const FRAME_CONTRACT:&str="RW_AUTHORED_UV_SOURCE_0.2";
pub const MAX_CORNERS:usize=12_288;
pub const MAX_TOTAL_CORNERS:usize=32_766;
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Source {pub contract:String,pub geometry_sha256:String,pub uv:WireAuthoredUv,
 #[serde(default,skip_serializing_if="Option::is_none")]
 pub frames:Option<WireAuthoredFrames>}
impl Source {
 pub fn parse(value:&serde_json::Value)->Result<Self,String>{
  let s:Self=serde_json::from_value(value.clone()).map_err(|_|"RW_UV182_SOURCE_INVALID")?;
  let count=s.uv.corner_uv.len()/2;
  if !((s.contract==CONTRACT && !value.as_object().is_some_and(|v|v.contains_key("frames"))) || (s.contract==FRAME_CONTRACT && s.frames.is_some()))||s.geometry_sha256.len()!=64||!s.geometry_sha256.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))||count>MAX_CORNERS{return Err("RW_UV182_SOURCE_INVALID".into());}
  s.uv.validate(count).map_err(str::to_owned)?;
  if let Some(f)=&s.frames{
   f.validate(count).map_err(str::to_owned)?;
   // Match the native raster common-hemisphere admission on FP32 normals.
   for tri in f.corner_normals.chunks_exact(9){
    let ns:Vec<[f64;3]>=tri.chunks_exact(3).map(|n|{
     let a=[n[0],n[1],n[2]].map(|v|v as f32 as f64);
     let l=a.iter().map(|v|v*v).sum::<f64>().sqrt();a.map(|v|v/l)
    }).collect();
    let sum=[ns[0][0]+ns[1][0]+ns[2][0],ns[0][1]+ns[1][1]+ns[2][1],ns[0][2]+ns[1][2]+ns[2][2]];
    if ns.iter().any(|n|n.iter().zip(sum.iter()).map(|(a,b)|a*b).sum::<f64>()<=1e-6){return Err("RW_FRAME188_NORMAL_HEMISPHERE".into());}
   }
  }
  // Same FP32 conversion and metric scaling as native S178.
  let factor=if s.uv.units=="NORMALIZED"{f64::from(s.uv.reference_mm as f32)*0.001}else{1.};
  for tri in s.uv.corner_uv.chunks_exact(6){
   let mut v=[0_f64;6];
   for (i,x) in tri.iter().enumerate(){let m=f64::from(*x as f32)*factor;if !uv_f32(m){return Err("RW_UV182_UV_RANGE".into());}v[i]=f64::from(m as f32);}
   let u=v[2]-v[0];let w=v[4]-v[0];let a=v[3]-v[1];let b=v[5]-v[1];
   let scale=u.hypot(a)*w.hypot(b);
   if scale<=0.|| (u*b-a*w).abs()<=1e-8*scale{return Err("RW_UV182_DEGENERATE_CHART".into());}
  }
  Ok(s)
 }
 pub fn validate_geometry(&self,positions:&[f64],indices:&[u32])->Result<(),String>{
  self.uv.validate(indices.len()).map_err(str::to_owned)?;
  if self.geometry_sha256!=geometry_hash(positions,indices)?{return Err("RW_UV182_GEOMETRY_MISMATCH_CLEAR_OR_REIMPORT".into());}
  // Reject zero-area geometric triangles before the Document commit.
  for t in indices.chunks_exact(3){
   let point=|i:u32|{let k=i as usize*3;[positions[k],positions[k+1],positions[k+2]]};
   let p=point(t[0]);let q=point(t[1]);let r=point(t[2]);
   let a=[q[0]-p[0],q[1]-p[1],q[2]-p[2]];let b=[r[0]-p[0],r[1]-p[1],r[2]-p[2]];
   let n=[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
   let area2=n.iter().map(|v|v*v).sum::<f64>();
   if !area2.is_finite()||area2<=0.{return Err("RW_UV182_DEGENERATE_GEOMETRY".into());}
  }
  Ok(())
 }
}
// Exact ordered FP32 positions (mm) and u32 indices, little-endian, length delimited.
pub fn geometry_hash(positions:&[f64],indices:&[u32])->Result<String,String>{
 if positions.is_empty()||positions.len()%3!=0||positions.len()/3>MAX_CORNERS||indices.is_empty()||indices.len()%3!=0||indices.len()>MAX_CORNERS||indices.iter().any(|&i|i as usize>=positions.len()/3)||positions.iter().any(|&p|!uv_f32(p)){return Err("RW_UV182_GEOMETRY_INVALID_OR_BUDGET".into());}
 let mut h=Sha256::new();h.update(b"RW_AUTHORED_UV_GEOMETRY_0.1\0");h.update((positions.len() as u64).to_le_bytes());
 for &p in positions{h.update((p as f32).to_bits().to_le_bytes());}
 h.update((indices.len() as u64).to_le_bytes());for &i in indices{h.update(i.to_le_bytes());}
 Ok(format!("{:x}",h.finalize()))
}
pub fn geometry_for(doc:&DocumentState,id:&str)->Result<(Vec<f64>,Vec<u32>),String>{
 let input=doc.geometry_input_for(id)?;
 let mesh=rw_kernel::evaluation::build_primitive(&input)?;
 if mesh.vertices.len()>MAX_CORNERS||mesh.faces.len()>MAX_CORNERS/3{return Err("RW_UV182_GEOMETRY_INVALID_OR_BUDGET".into());}
 let positions=mesh.vertices.iter().flat_map(|v|[v.x as f32 as f64,v.y as f32 as f64,v.z as f32 as f64]).collect::<Vec<_>>();
 let indices=mesh.faces.iter().flat_map(|f|f.iter().copied()).collect::<Vec<_>>();
 geometry_hash(&positions,&indices)?;Ok((positions,indices))
}
pub fn collect(objects:&[rw_kernel::universal_object::ObjectRecord])->Result<std::collections::BTreeMap<String,Source>,String>{
 let mut result=std::collections::BTreeMap::new();let mut total=0usize;
 for o in objects{if let Some(v)=o.extensions.get(KEY){
  if o.extensions.contains_key("rwUvQaFixture"){return Err("RW_UV182_CONFLICTING_SOURCES".into());}
  let source=Source::parse(v)?;total+=source.uv.corner_uv.len()/2;
  if total>MAX_TOTAL_CORNERS||result.len()>=128{return Err("RW_UV182_DOCUMENT_BUDGET".into());}
  result.insert(o.id.clone(),source);
 }}Ok(result)
}
pub fn template(doc:&DocumentState,id:&str)->Result<serde_json::Value,String>{
 let (p,i)=geometry_for(doc,id)?;let hash=geometry_hash(&p,&i)?;
 let current=doc.objects().iter().find(|o|o.id==id).and_then(|o|o.extensions.get(KEY));
 let source=if let Some(v)=current.and_then(|v|Source::parse(v).ok()).filter(|v|v.geometry_sha256==hash){
  serde_json::to_value(v).map_err(|_|"RW_UV182_SOURCE_INVALID")?
 }else{serde_json::json!({"contract":CONTRACT,"geometrySha256":hash,"uv":null})};
 Ok(serde_json::json!({"contract":"RW_AUTHORED_UV_TEMPLATE_0.1","source":source,"positionsMM":p,"indices":i}))
}

// S190: explicit authoring operation; no renderer-time tangent generation.
extern "C" {
 fn rw_mikk_generate_v1(positions:*const f32,vertex_count:u32,indices:*const u32,
  corner_count:u32,uv:*const f32,normals:*const f32,tangents:*mut f32,tangent_capacity:u32)->i32;
}
pub fn regenerate_mikk(doc:&DocumentState,id:&str)->Result<serde_json::Value,String>{
 let obj=doc.objects().iter().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
 let mut source=Source::parse(obj.extensions.get(KEY).ok_or("RW_MIKK190_EXPLICIT_UV_REQUIRED")?)?;
 let (positions,indices)=geometry_for(doc,id)?;
 source.validate_geometry(&positions,&indices)?;
 let normals=if let Some(f)=&source.frames {f.corner_normals.clone()} else {
  // UV-only source: explicit generation uses flat geometric normals, not inferred smoothing.
  let mut n=Vec::with_capacity(indices.len()*3);
  for tri in indices.chunks_exact(3){
   let p=|i:u32| {let k=i as usize*3;[positions[k],positions[k+1],positions[k+2]]};
   let a=p(tri[0]);let b=p(tri[1]);let c=p(tri[2]);
   let u=[b[0]-a[0],b[1]-a[1],b[2]-a[2]];let v=[c[0]-a[0],c[1]-a[1],c[2]-a[2]];
   let cross=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];
   let len=cross.iter().map(|x|x*x).sum::<f64>().sqrt();
   if !len.is_finite()||len<=0.{return Err("RW_MIKK190_DEGENERATE_GEOMETRY".into());}
   let unit=cross.map(|x|if x==0.{0.}else{x/len});
   for _ in 0..3{n.extend_from_slice(&unit);}
  }n
 };
 let p:Vec<f32>=positions.iter().map(|x|*x as f32).collect();
 let uv:Vec<f32>=source.uv.corner_uv.iter().map(|x|*x as f32).collect();
 let n:Vec<f32>=normals.iter().map(|x|*x as f32).collect();
 let mut t=vec![0_f32;indices.len()*4];
 // Safety: geometry_for/Source validate bounded sizes and exact corner counts;
 // all buffers are owned, disjoint and live throughout this synchronous call.
 let status=unsafe{rw_mikk_generate_v1(p.as_ptr(),(p.len()/3) as u32,indices.as_ptr(),
  indices.len() as u32,uv.as_ptr(),n.as_ptr(),t.as_mut_ptr(),t.len() as u32)};
 if status!=0{return Err(format!("RW_MIKK190_GENERATION_FAILED:{status}"));}
 source.contract=FRAME_CONTRACT.into();
 source.frames=Some(WireAuthoredFrames{contract:"RW_AUTHORED_SHADING_FRAME_0.1".into(),
  corner_normals:normals,corner_tangents:t.into_iter().map(f64::from).collect()});
 let value=serde_json::to_value(source).map_err(|_|"RW_MIKK190_SERIALIZE")?;
 Source::parse(&value)?.validate_geometry(&positions,&indices)?;
 Ok(value)
}

#[cfg(test)]
mod tests{
 use super::*;
 use serde_json::json;
 #[test]fn uv182_exact_geometry_identity(){
  let positions=[0.,0.,0.,1.,0.,0.,0.,1.,0.];let indices=[0,1,2];
  let hash=geometry_hash(&positions,&indices).unwrap();
  assert_ne!(hash,geometry_hash(&positions,&[0,2,1]).unwrap());
  let mut changed=positions;changed[3]=2.;assert_ne!(hash,geometry_hash(&changed,&indices).unwrap());
  assert!(geometry_hash(&positions,&[0,1,3]).is_err());
 }
 #[test]fn uv182_explicit_source_roundtrip_and_stale_rejection(){
  let mut doc=DocumentState::new();
  let id=doc.dispatch_authoritative(json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}})).unwrap()["selected"].as_str().unwrap().to_owned();
  let other=doc.dispatch_authoritative(json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}})).unwrap()["selected"].as_str().unwrap().to_owned();
  let template=doc.dispatch_authoritative(json!({"id":"object.uv_authored_template","target":id})).unwrap();
  let revision=doc.data.document.revision;
  let (positions,indices)=geometry_for(&doc,&id).unwrap();
  let uv=indices.chunks_exact(3).flat_map(|_|[0.,0.,1.,0.,0.,1.]).collect::<Vec<_>>();
  let mut source=template["source"].clone();source["uv"]=json!({"contract":"RW_AUTHORED_UV_0.1","units":"NORMALIZED","referenceMm":200.,"cornerUv":uv});
  let command=|r:u64,v:&serde_json::Value|json!({"id":"object.uv_authored_set","target":id,"payload":{"expectedRevision":r,"source":v}});
  assert!(doc.dispatch_authoritative(command(revision+1,&source)).is_err());
  let mut wrong=source.clone();wrong["geometrySha256"]=json!("0".repeat(64));assert!(doc.dispatch_authoritative(command(revision,&wrong)).is_err());
  let mut bad=source.clone();bad["uv"]["cornerUv"]=json!(vec![0.;indices.len()*2]);assert!(doc.dispatch_authoritative(command(revision,&bad)).is_err());
  assert_eq!(doc.data.document.revision,revision);
  doc.dispatch_authoritative(command(revision,&source)).unwrap();
  let collected=collect(doc.objects()).unwrap();assert_eq!(collected.len(),1);assert!(collected[&id].validate_geometry(&positions,&indices).is_ok());assert!(!collected.contains_key(&other));
  doc.dispatch_authoritative(json!({"id":"history.undo"})).unwrap();assert!(collect(doc.objects()).unwrap().is_empty());
  doc.dispatch_authoritative(json!({"id":"history.redo"})).unwrap();
  let mut reopened=DocumentState::new();reopened.import_authoritative_document(doc.export_authoritative_document()).unwrap();
  assert_eq!(collect(reopened.objects()).unwrap()[&id].uv.corner_uv,uv);
  reopened.dispatch_authoritative(json!({"id":"object.uv_authored_clear","target":id})).unwrap();assert!(collect(reopened.objects()).unwrap().is_empty());
 }
 #[test]fn uv182_mikk190_native_generation_transaction(){
  let mut doc=DocumentState::new();
  let id=doc.dispatch_authoritative(json!({"id":"object.create","payload":{"typeId":"rw.geometry.box"}})).unwrap()["selected"].as_str().unwrap().to_owned();
  let template=template(&doc,&id).unwrap();let (_,indices)=geometry_for(&doc,&id).unwrap();
  let mut source=template["source"].clone();
  source["uv"]=json!({"contract":"RW_AUTHORED_UV_0.1","units":"NORMALIZED","referenceMm":200.,"cornerUv":indices.chunks_exact(3).flat_map(|_|[0.,0.,1.,0.,0.,1.]).collect::<Vec<_>>()});
  doc.dispatch_authoritative(json!({"id":"object.uv_authored_set","target":id,"payload":{"expectedRevision":doc.data.document.revision,"source":source}})).unwrap();
  let rev=doc.data.document.revision;
  let cmd=|r:u64|json!({"id":"object.uv_mikk_generate","target":id,"payload":{"expectedRevision":r}});
  assert!(doc.dispatch_authoritative(cmd(rev+1)).is_err());assert_eq!(doc.data.document.revision,rev);
  doc.dispatch_authoritative(cmd(rev)).unwrap();
  let sources=collect(doc.objects()).unwrap();let generated=&sources[&id];
  assert_eq!(generated.contract,FRAME_CONTRACT);assert_eq!(generated.uv.corner_uv,Source::parse(&source).unwrap().uv.corner_uv);
  let frames=generated.frames.as_ref().unwrap();assert_eq!(frames.corner_tangents.len(),4*indices.len());
  let n=frames.corner_normals.clone();let t=frames.corner_tangents.clone();
  let rev=doc.data.document.revision;doc.dispatch_authoritative(cmd(rev)).unwrap();
  let sources=collect(doc.objects()).unwrap();let again=sources[&id].frames.as_ref().unwrap();assert_eq!(again.corner_normals,n);assert_eq!(again.corner_tangents,t);
  doc.dispatch_authoritative(json!({"id":"history.undo"})).unwrap();doc.dispatch_authoritative(json!({"id":"history.undo"})).unwrap();assert!(collect(doc.objects()).unwrap()[&id].frames.is_none());
  doc.dispatch_authoritative(json!({"id":"history.redo"})).unwrap();
  let mut reopened=DocumentState::new();reopened.import_authoritative_document(doc.export_authoritative_document()).unwrap();
  assert_eq!(collect(reopened.objects()).unwrap()[&id].frames.as_ref().unwrap().corner_tangents,t);
 }

}
