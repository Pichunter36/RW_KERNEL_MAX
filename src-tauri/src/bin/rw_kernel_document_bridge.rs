//! RC15 native Composition Host: stdio JSON-lines bridge to the SAME Rust Document
//! implementation used by the Tauri editor. No browser-preview authoring authority.
//! A single process/reader owns the mutable DocumentState and GeometryEvaluator.
// Both executable roots supply the same document and scene adapter.
use crate::editor_document;
use editor_document::{DocumentState,SharedRegistry,SharedOperations};
use rw_kernel::provider_registry::ProviderRegistry;
use rw_kernel::operation_graph::OperationRegistry;
use rw_kernel::evaluation::GeometryEvaluator;
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::io::{self,BufRead,Write};
use std::sync::{Arc,RwLock};
use std::time::Instant;

const MAX_REQUEST_BYTES:usize=4*1024*1024;
#[derive(Deserialize)]
struct Request {id:u64,cmd:String,#[serde(default)]args:Value}
#[derive(Serialize)]
struct Response {schema:&'static str,id:u64,ok:bool,#[serde(skip_serializing_if="Option::is_none")]result:Option<Value>,#[serde(skip_serializing_if="Option::is_none")]error:Option<String>}
pub(crate) struct Authority {document:DocumentState,evaluator:GeometryEvaluator,providers:SharedRegistry,operations:SharedOperations}
impl Authority {
 pub(crate) fn new()->Self {
  let providers:SharedRegistry=Arc::new(RwLock::new(ProviderRegistry::with_builtins()));
  let operations:SharedOperations=Arc::new(RwLock::new(OperationRegistry::with_builtins()));
  Self{document:DocumentState::with_registry(Arc::clone(&providers),Arc::clone(&operations)),evaluator:GeometryEvaluator::new(),providers,operations}
 }
 fn geometry(&mut self)->Result<Value,String>{
  let start=Instant::now();
  // Capture authoring revision together with evaluated geometry for parity
  // with Tauri scene_geometry and stale-document rejection in the UI.
  let document_revision=self.document.data.document.revision;
  let inputs=self.document.geometry_inputs();
  let batch=self.evaluator.evaluate(&inputs)?;
  let mut meshes=Vec::with_capacity(batch.changed.len());
  for changed in batch.changed {
   let mut positions=Vec::with_capacity(changed.mesh.vertices.len()*3);
   for v in changed.mesh.vertices {positions.extend_from_slice(&[v.x as f32,v.y as f32,v.z as f32]);}
   let mut indices=Vec::with_capacity(changed.mesh.faces.len()*3);
   for f in changed.mesh.faces {indices.extend_from_slice(&f);}
   meshes.push(json!({"objectId":changed.object_id,"positions":positions,"indices":indices,"revision":changed.asset_revision,"topology":changed.topology}));
  }
  Ok(json!({"revision":batch.revision,"documentRevision":document_revision,"meshes":meshes,"removed":batch.removed,"topologyExits":batch.topology_exits,
   "buildMs":start.elapsed().as_secs_f64()*1000.,"cacheHits":batch.cache_hits,"built":batch.built,"reused":batch.reused}))
 }
 fn exact(&mut self,id:&str,preview:Option<(&str,Value)>)->Result<Value,String>{
  let input=match preview {
   Some((uid,value))=>self.document.preview_parameter_input(id,uid,value)?,
   None=>self.document.geometry_input_for(id)?
  };
  if !input.visible{return Err("RC15_OBJECT_NOT_VISIBLE".into())}
  let revision=input.asset_revision();
  let mesh=self.evaluator.native_mesh(&input)?;
  let mut positions=Vec::with_capacity(mesh.vertices.len()*3);
  for v in mesh.vertices{positions.extend_from_slice(&[v.x as f32,v.y as f32,v.z as f32]);}
  let mut indices=Vec::with_capacity(mesh.faces.len()*3);
  for f in mesh.faces{indices.extend_from_slice(&f);}
  let topology=input.topology_snapshot()?;
  Ok(json!({"objectId":id,"positions":positions,"indices":indices,"revision":revision,"topology":topology}))
 }
 fn handle(&mut self,cmd:&str,args:Value)->Result<Value,String>{
  match cmd {
   "compiled_source_identity"=>{
    let identity:Value=serde_json::from_str(include_str!("../../../SOURCE_IDENTITY.json")).map_err(|_|"RC15_SOURCE_IDENTITY_INVALID")?;
    Ok(json!({"contract":"RW_KERNEL_MAX_COMPILED_SOURCE_0.1","version":env!("CARGO_PKG_VERSION"),"sourceIdentity":identity}))
   },
   "scene_snapshot"=>Ok(self.document.current_snapshot()),
   "editor_dispatch"=>{
    let is_new=args.get("command").and_then(|v|v.get("id")).and_then(Value::as_str)==Some("document.new");
    let answer=self.document.dispatch_authoritative(args.get("command").cloned().ok_or("RC15_MISSING_COMMAND")?)?;
    if is_new{self.evaluator.invalidate_all();}
    Ok(answer)
   },
   "provider_catalog"=>serde_json::to_value(self.providers.read().map_err(|_|"RC15_PROVIDER_LOCK")?.snapshot()).map_err(|_|"RC15_PROVIDER_SERIALIZE".into()),
   "operation_catalog"=>serde_json::to_value(self.operations.read().map_err(|_|"RC15_OPERATION_LOCK")?.snapshot()).map_err(|_|"RC15_OPERATION_SERIALIZE".into()),
   "provider_set_enabled"=>{
    let id=args.get("providerId").and_then(Value::as_str).ok_or("RC15_PROVIDER_ID")?;
    if id.is_empty()||id.len()>128{return Err("RC15_PROVIDER_ID".into())}
    let enabled=args.get("enabled").and_then(Value::as_bool).ok_or("RC15_PROVIDER_ENABLED")?;
    self.providers.write().map_err(|_|"RC15_PROVIDER_LOCK")?.set_enabled(id,enabled)?;
    self.document.touch_registry();self.evaluator.invalidate_all();
    Ok(json!({"scene":self.document.current_snapshot(),"registry":self.providers.read().map_err(|_|"RC15_PROVIDER_LOCK")?.snapshot()}))
   },
   "operation_set_enabled"=>{
    let id=args.get("providerId").and_then(Value::as_str).ok_or("RC15_OPERATION_ID")?;
    if id.is_empty()||id.len()>128{return Err("RC15_OPERATION_ID".into())}
    let enabled=args.get("enabled").and_then(Value::as_bool).ok_or("RC15_OPERATION_ENABLED")?;
    self.operations.write().map_err(|_|"RC15_OPERATION_LOCK")?.set_enabled(id,enabled)?;
    self.document.touch_registry();self.evaluator.invalidate_all();
    Ok(json!({"scene":self.document.current_snapshot(),"registry":self.operations.read().map_err(|_|"RC15_OPERATION_LOCK")?.snapshot()}))
   },
   "scene_geometry"=>self.geometry(),
   "scene_geometry_ack"=>{
    let revision=args.get("revision").and_then(Value::as_u64).ok_or("RC15_GEOMETRY_REVISION")?;
    self.evaluator.acknowledge(revision)?;Ok(Value::Null)
   },
   "scene_geometry_exact"=>self.exact(args.get("objectId").and_then(Value::as_str).ok_or("RC15_OBJECT_ID")?,None),
   "scene_geometry_preview"=>{
    let id=args.get("objectId").and_then(Value::as_str).ok_or("RC15_OBJECT_ID")?.to_owned();
    let uid=args.get("parameterUid").and_then(Value::as_str).ok_or("RC15_PARAMETER_ID")?.to_owned();
    let value=args.get("value").cloned().ok_or("RC15_PREVIEW_VALUE")?;
    self.exact(&id,Some((&uid,value)))
   },
   "construction_export_json"=>self.document.export_construction(args.get("objectId").and_then(Value::as_str).ok_or("RC15_OBJECT_ID")?),
   "document_export_project"=>Ok(self.document.export_authoritative_document()),
   "document_import_project"=>{
    let raw=args.get("document").cloned().ok_or("RC15_IMPORT_MISSING_DOCUMENT")?;
    let result=self.document.import_authoritative_document(raw)?;
    self.evaluator.invalidate_all();Ok(result)
   },
   _=>Err(format!("RC15_UNSUPPORTED_COMMAND:{cmd}")),
  }
 }
}
// RC17: the *same* authoritative command dispatcher can run in the main
// RW_KERNEL_MAX.exe process. No stdio, sidecar, second document or GPU pixels.
// All panics are caught before crossing the C ABI boundary.
pub(crate) fn dispatch_inline(authority:&mut Authority,request_bytes:&[u8])->Vec<u8> {
 if request_bytes.len()>MAX_REQUEST_BYTES {
  return b"{\"schema\":\"rw.kernel.max.document-response/0.1\",\"id\":0,\"ok\":false,\"error\":\"RC17_REQUEST_TOO_LARGE\"}".to_vec();
 }
 let request=serde_json::from_slice::<Request>(request_bytes);
 let (id,result)=match request {
  Ok(r) => (r.id,std::panic::catch_unwind(std::panic::AssertUnwindSafe(||authority.handle(&r.cmd,r.args)))
      .unwrap_or_else(|_|Err("RC17_AUTHORITY_PANIC".into()))),
  Err(_) => (0,Err("RC17_INVALID_REQUEST".into())),
 };
 let response=match result {Ok(value)=>Response{schema:"rw.kernel.max.document-response/0.1",id,ok:true,result:Some(value),error:None},
  Err(error)=>Response{schema:"rw.kernel.max.document-response/0.1",id,ok:false,result:None,error:Some(error)}};
 serde_json::to_vec(&response).unwrap_or_else(|_|b"{\"schema\":\"rw.kernel.max.document-response/0.1\",\"id\":0,\"ok\":false,\"error\":\"RC17_SERIALIZE_FAILED\"}".to_vec())
}

fn respond<W:Write>(writer:&mut W,id:u64,result:Result<Value,String>)->io::Result<()>{
 let response=match result {Ok(value)=>Response{schema:"rw.kernel.max.document-response/0.1",id,ok:true,result:Some(value),error:None},
 Err(error)=>Response{schema:"rw.kernel.max.document-response/0.1",id,ok:false,result:None,error:Some(error)}};
 let data=serde_json::to_vec(&response).map_err(io::Error::other)?;writer.write_all(&data)?;writer.write_all(b"\n")?;writer.flush()
}
pub(crate) fn main(){
 let stdin=io::stdin();let output=io::stdout();let mut stdout=io::BufWriter::new(output.lock());
 let mut authority=Authority::new();
 eprintln!("[RC15] Rust authoritative Document bridge ready; build={}",env!("CARGO_PKG_VERSION"));
 for line in stdin.lock().lines(){
  let Ok(line)=line else {break};
  if line.len()>MAX_REQUEST_BYTES{let _=respond(&mut stdout,0,Err("RC15_REQUEST_TOO_LARGE".into()));continue}
  let request:Request=match serde_json::from_str(&line){Ok(r)=>r,Err(_)=>{let _=respond(&mut stdout,0,Err("RC15_INVALID_REQUEST".into()));continue}};
  let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||authority.handle(&request.cmd,request.args)))
   .unwrap_or_else(|_|Err("RC15_AUTHORITY_PANIC".into()));
  if respond(&mut stdout,request.id,result).is_err(){break}
 }
}
