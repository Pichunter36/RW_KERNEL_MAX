//! Tauri editor document adapter. State, UI selection, and Undo are editor concerns;
//! the canonical object data model lives in RW_KERNEL::universal_object.
use std::sync::{Arc,Mutex,RwLock};
use serde::Deserialize;
#[cfg(not(feature = "bridge-no-tauri"))]
use tauri::State;
use rw_kernel::universal_object::{ObjectRecord,ObjectDocument};
use rw_kernel::provider_registry::{ProviderRegistry,GeometrySource};
use rw_kernel::operation_graph::{OperationRegistry,OperationNode,Connection,GEOMETRY_DATA,BODY_SET_DATA,OUTPUT};
use std::collections::BTreeMap;
pub type SharedOperations=Arc<RwLock<OperationRegistry>>;
pub type SharedRegistry=Arc<RwLock<ProviderRegistry>>;

#[derive(Clone)]
pub struct DocumentData {
    pub document: ObjectDocument,
    selected: Option<String>,
    selected_ids: Vec<String>,
}
// Cached read-only projection; never owns or mutates authoring data.
#[derive(Clone)]
struct CachedSnapshotProjection {
    revision: u64,
    objects: Vec<serde_json::Value>,
    object_nodes: Vec<serde_json::Value>,
}
#[derive(Default)]
struct SnapshotCache {
    projection: Option<Arc<CachedSnapshotProjection>>,
    builds: u64,
    hits: u64,
}
pub struct DocumentState {
    pub data: DocumentData,
    undo: Vec<DocumentData>,
    redo: Vec<DocumentData>,
    registry: SharedRegistry,
    operations: SharedOperations,
    snapshot_cache: Mutex<SnapshotCache>,
    // Non-persisted proof of contiguous transform-only document revisions.
    // Any untracked revision (including registry change/import) breaks the span.
    transform_span: Option<(u64,u64)>,
}
impl DocumentState {
    pub fn new() -> Self {Self::with_registry(
        Arc::new(RwLock::new(ProviderRegistry::with_builtins())),
        Arc::new(RwLock::new(OperationRegistry::with_builtins()))) }
    pub fn with_registry(registry:SharedRegistry,operations:SharedOperations)->Self{
        Self{data:DocumentData{document:ObjectDocument::default(),selected:None,selected_ids:Vec::new()},undo:Vec::new(),redo:Vec::new(),registry,operations,snapshot_cache:Mutex::new(SnapshotCache::default()),transform_span:None}
    }
    fn insert(&mut self,name:&str,type_id:&str,payload:Option<serde_json::Value>)->Result<String,String>{
        let (provider_id,default_payload,_) = self.registry.read().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED")?.create(type_id)?;
        let content=payload.unwrap_or(default_payload);
        let id=self.data.document.insert(name,type_id,&provider_id,content);
        let new_asset_id=format!("asset_{}",self.data.document.next_id);
        if let Some(obj)=self.data.document.objects.iter_mut().find(|o|o.id==id){
            if self.registry.read().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED")?.geometry(obj)?.is_some(){
                if let Some(map)=obj.payload.as_object_mut(){map.entry("assetId").or_insert_with(||serde_json::json!(new_asset_id));}
            }
            obj.construction=self.registry.read().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED")?.default_construction(obj)?;
        }
        Ok(id)
    }
    pub fn touch_registry(&mut self){self.data.document.revision+=1;self.transform_span=None;}
    pub(crate) fn execution_geometry_revision(&self)->u64{
        let current=self.data.document.revision;
        self.transform_span.filter(|(_,end)|*end==current).map_or(current,|(base,_)|base)
    }
    fn record_transform_transition(&mut self,from:u64,eligible:bool){
        let to=self.data.document.revision;
        self.transform_span=if eligible&&from.checked_add(1)==Some(to){
            Some((self.transform_span.filter(|(_,end)|*end==from).map_or(from,|(base,_)|base),to))
        }else{None};
    }
    // Undo/Redo may restore arbitrary authoring data. Compare the entire
    // document with only the four known local transform components normalized.
    // No registry/payload/extension/visibility/parent change is silently admitted.
    fn same_non_transform_document(a:&ObjectDocument,b:&ObjectDocument)->bool{
        fn canonical(doc:&ObjectDocument)->Option<Vec<u8>>{
            let mut d=doc.clone();d.revision=0;
            for o in &mut d.objects{o.position=[0.;3];o.rotation=[0.;3];o.scale=[1.;3];o.pivot=[0.;3];}
            serde_json::to_vec(&d).ok()
        }
        match (canonical(a),canonical(b)){(Some(a),Some(b))=>a==b,_=>false}
    }
    fn duplicate_object(&mut self, original:&ObjectRecord, offset:[f64;3])->Result<String,String> {
        let doc=&mut self.data.document;
        doc.next_id+=1;
        let id=format!("obj_{:04}",doc.next_id);
        let mut clone=original.clone();
        clone.id=id.clone();clone.name=format!("{} Copy",original.name);
        for (value,delta) in clone.position.iter_mut().zip(offset) {*value+=delta;}
        doc.objects.push(clone);doc.revision+=1;
        if let Some(value)=material_geometry::remap_copy(self,&original.id,&id)?{
            self.data.document.objects.iter_mut().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?.extensions.insert(material_geometry::KEY.into(),value);
        }
        Ok(id)
    }
    pub fn objects(&self)->&[ObjectRecord] {&self.data.document.objects}
    fn restore(&mut self,mut old:DocumentData){old.document.revision=self.data.document.revision+1;self.data=old;}
    fn validate_parent(&self,id:&str,parent:&str)->Result<(),String>{
        if parent==id {return Err("PARENT_CYCLE".into())}
        let mut p=Some(parent.to_string());let mut visits=0;
        while let Some(pid)=p {if pid==id{return Err("PARENT_CYCLE".into())}
            visits+=1;if visits>self.data.document.objects.len(){return Err("PARENT_CYCLE".into())}
            let o=self.objects().iter().find(|o|o.id==pid).ok_or("PARENT_NOT_FOUND")?;
            p=o.parent.clone();
        } Ok(())
    }
}
// Explicit source-relative submodule paths are required when this shared
// Document module is loaded by the standalone `src/bin` bridge via #[path].
// Without them, Rust looks for geometry.rs, snapshot.rs, etc. beside
// `src/bin/../editor_document.rs` rather than under editor_document/.
#[path = "editor_document/geometry.rs"]
pub(crate) mod geometry;
#[path = "editor_document/snapshot.rs"]
mod snapshot;
#[path = "editor_document/interchange.rs"]
mod interchange;
#[path = "editor_document/commands.rs"]
mod commands;
#[path = "editor_document/authored_uv.rs"]
pub(crate) mod authored_uv;
#[path = "editor_document/material_geometry.rs"]
pub(crate) mod material_geometry;

// RC15: reuse the canonical DocumentState transaction/Undo implementation.
// This is a real associated method, not a free function with an invalid `self`.
impl DocumentState {
    // Used by the separate RW_KERNEL_DOCUMENT_BRIDGE binary (different crate target).
    #[allow(dead_code)]
    pub fn dispatch_authoritative(&mut self, command_json:serde_json::Value)->Result<serde_json::Value,String>{
        let command:EditorCommand=serde_json::from_value(command_json).map_err(|_|"RC15_INVALID_COMMAND")?;
        commands::apply_command(self,command)
    }
}
impl DocumentState {
    // Used by the separate RW_KERNEL_DOCUMENT_BRIDGE binary (different crate target).
    #[allow(dead_code)]
    pub fn export_authoritative_document(&self)->serde_json::Value{
        serde_json::to_value(&self.data.document).expect("ObjectDocument serializes")
    }
    // Used by the separate RW_KERNEL_DOCUMENT_BRIDGE binary (different crate target).
    #[allow(dead_code)]
    pub fn import_authoritative_document(&mut self,raw:serde_json::Value)->Result<serde_json::Value,String>{
        let mut next:ObjectDocument=serde_json::from_value(raw).map_err(|_|"RC15_INVALID_DOCUMENT")?;
        // Validate the entire candidate before replacing authoring state or clearing Undo.
        // Both RW_PILOT Open and the standalone document bridge use this gate.
        validate_imported_object_document(&next)?;
        // Acquire the only fallible state lock BEFORE committing the document swap.
        let mut cache=self.snapshot_cache.lock().map_err(|_|"RC15_SNAPSHOT_CACHE_LOCK")?;
        next.revision=self.data.document.revision.saturating_add(1);
        self.data.document=next;
        self.data.selected=None;
        self.data.selected_ids.clear();
        self.undo.clear();
        self.redo.clear();
        self.transform_span=None;
        cache.projection=None;
        drop(cache);
        Ok(self.current_snapshot())
    }
}

/// Validate a complete candidate document before any live-state mutation.
/// Parent links form a directed forest (each object has at most one parent).
/// Fail-closed on cycles and on a counter that could regenerate an existing ID.
fn validate_imported_object_document(next:&ObjectDocument)->Result<(),String>{
    use std::collections::{HashMap,HashSet};
    if next.schema!="rw.kernel.max.document/0.3" || next.objects.len()>2048 {
        return Err("RC15_UNSUPPORTED_DOCUMENT".into());
    }
    let mut ids=HashSet::with_capacity(next.objects.len());
    for object in &next.objects {
        if !ids.insert(object.id.as_str()) || object.id.len()>128 || object.name.len()>4096 ||
            object.position.iter().chain(object.rotation.iter()).chain(object.scale.iter()).chain(object.pivot.iter()).any(|v|!v.is_finite()) ||
            object.scale.iter().any(|v|*v<0.0001) || object.display_color.iter().any(|v|!v.is_finite()) {
            return Err("RC15_INVALID_DOCUMENT_OBJECT".into());
        }
    }
    let mut uv_qa_count=0usize;
    for object in &next.objects {
        if let Some(value)=object.extensions.get("rwUvQaFixture"){
            uv_qa_count+=1;
            if object.type_id!="rw.geometry.box"||!matches!(value.as_str(),Some("A"|"B"))||uv_qa_count>128{
                return Err("RW_UV181_QA_DOCUMENT_INVALID".into());
            }
        }
    }
    authored_uv::collect(&next.objects)?;
    material_geometry::collect(&next.objects)?;
    // ObjectDocument::insert and duplicate_object generate obj_{:04} from next_id+1.
    // Custom / provider-defined IDs remain valid; only generated IDs constrain the counter.
    if next.next_id==u64::MAX {return Err("RC15_NEXT_ID_EXHAUSTED".into());}
    for object in &next.objects {
        if let Some(n)=object.id.strip_prefix("obj_").and_then(|s|s.parse::<u64>().ok()) {
            if n!=0 && object.id==format!("obj_{:04}",n) && n>next.next_id {
                return Err("RC15_NEXT_ID_CONFLICT".into());
            }
        }
    }
    let parents:HashMap<&str,Option<&str>>=next.objects.iter()
        .map(|o|(o.id.as_str(),o.parent.as_deref())).collect();
    for object in &next.objects {
        if let Some(parent)=object.parent.as_deref() {
            if !parents.contains_key(parent) {return Err("RC15_INVALID_PARENT".into());}
        }
    }
    // Linear-time three-state traversal (unseen / visiting / done), no recursion.
    // A second encounter with a visiting node proves a cycle even across components.
    let mut marks:HashMap<&str,u8>=HashMap::with_capacity(next.objects.len());
    for object in &next.objects {
        let mut cursor=Some(object.id.as_str());
        let mut path=Vec::new();
        while let Some(id)=cursor {
            match marks.get(id).copied() {
                Some(1)=>return Err("RC15_PARENT_CYCLE".into()),
                Some(2)=>break,
                _=>{}
            }
            marks.insert(id,1);
            path.push(id);
            cursor=*parents.get(id).ok_or("RC15_INVALID_PARENT")?;
        }
        for id in path {marks.insert(id,2);}
    }
    Ok(())
}

// Re-export the exact Tauri command API from the canonical Document module.
#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub struct EditorCommand{id:String,target:Option<String>,payload:Option<serde_json::Value>}
#[cfg(not(feature = "bridge-no-tauri"))]
fn with_lock<T>(state:&State<'_,Mutex<DocumentState>>,f:impl FnOnce(&mut DocumentState)->Result<T,String>)->Result<T,String>{
    let mut s=state.lock().map_err(|_|"SCENE_LOCK_POISONED")?;f(&mut s)
}
#[cfg(not(feature = "bridge-no-tauri"))]
#[tauri::command]
pub fn scene_snapshot(state:State<'_,Mutex<DocumentState>>)->Result<serde_json::Value,String>{with_lock(&state,|s|Ok(s.snap()))}
#[cfg(not(feature = "bridge-no-tauri"))]
#[tauri::command]
pub fn construction_export_json(object_id:String,state:State<'_,Mutex<DocumentState>>)->Result<serde_json::Value,String>{with_lock(&state,|s|s.export_construction(&object_id))}
#[cfg(not(feature = "bridge-no-tauri"))]
#[tauri::command]
pub fn construction_export_glb(object_id:String,state:State<'_,Mutex<DocumentState>>)->Result<Vec<u8>,String>{with_lock(&state,|s|s.export_glb(&object_id))}
#[cfg(not(feature = "bridge-no-tauri"))]
#[tauri::command]
pub fn editor_dispatch(command:EditorCommand,state:State<'_,Mutex<DocumentState>>,
 evaluator:State<'_,Arc<Mutex<rw_kernel::evaluation::GeometryEvaluator>>>)->Result<serde_json::Value,String>{
    let new_document=command.id=="document.new";
    let result=with_lock(&state,|s|commands::apply_command(s,command))?;
    // New document is an explicit content-cache boundary, not another editor authority.
    if new_document {evaluator.lock().map_err(|_|"EVALUATION_LOCK_POISONED")?.invalidate_all();}
    Ok(result)
}
// Existing Document tests reference transform helpers in the parent test scope.
#[cfg(test)]
use commands::{rotated_scaled,matrix_for,mul4,inverse4,world_for,decompose_world_local};

#[cfg(test)]
mod tests {
 #[test]fn selection_commands_preserve_undo_revision_and_reject_invalid_without_mutation(){
  let mut doc=super::DocumentState::new();
  let id=doc.insert("Box",rw_kernel::providers::primitives::BOX,None).unwrap();
  let revision=doc.data.document.revision;
  assert!(doc.undo.is_empty());
  let select=super::EditorCommand{id:"object.select".into(),target:Some(id.clone()),payload:None};
  let snapshot=super::commands::apply_command(&mut doc,select).unwrap();
  assert_eq!(snapshot["selected"],id);
  assert_eq!(snapshot["schema"],"rw.kernel.max.selection-delta/0.1");
  assert!(snapshot.get("objects").is_none());
  let set=super::EditorCommand{id:"selection.set".into(),target:None,payload:Some(serde_json::json!({"ids":[id.clone(),id.clone(),"unknown"]}))};
  let snapshot=super::commands::apply_command(&mut doc,set).unwrap();
  assert_eq!(snapshot["selectedIds"],serde_json::json!([id]));
  assert_eq!(doc.data.document.revision,revision);
  assert!(doc.undo.is_empty());assert!(doc.redo.is_empty());
  let before=doc.current_snapshot();
  let invalid=super::EditorCommand{id:"selection.set".into(),target:None,payload:Some(serde_json::json!({"ids":"not-array"}))};
  assert!(super::commands::apply_command(&mut doc,invalid).is_err());
  assert_eq!(doc.current_snapshot(),before);
 }
 #[test]fn snapshot_arc_cache_is_shared_across_selection_and_snapshot_values_are_detached(){
  use std::sync::Arc;
  let mut doc=super::DocumentState::new();
  let id=doc.insert("Box",rw_kernel::providers::primitives::BOX,None).unwrap();
  let first=doc.current_snapshot();
  let cached_before=Arc::clone(doc.snapshot_cache.lock().unwrap().projection.as_ref().unwrap());
  let mut edited_response=first.clone();
  edited_response["objects"][0]["name"]=serde_json::json!("client changed");
  let selected=super::commands::apply_command(&mut doc,super::EditorCommand{id:"object.select".into(),target:Some(id),payload:None}).unwrap();
  let cached_after=Arc::clone(doc.snapshot_cache.lock().unwrap().projection.as_ref().unwrap());
  assert!(Arc::ptr_eq(&cached_before,&cached_after));
  assert_eq!(selected["schema"],"rw.kernel.max.selection-delta/0.1");
  assert!(selected.get("objects").is_none());
  assert_eq!(doc.current_snapshot()["objects"],first["objects"]);
  assert_ne!(doc.current_snapshot()["objects"],edited_response["objects"]);
  assert_eq!(doc.snapshot_cache.lock().unwrap().builds,1);
 }
 #[test]
 #[ignore = "manual Windows timing; run cargo test -p rw_kernel_max snapshot_selection_perf -- --ignored --nocapture"]
 fn snapshot_selection_perf_large_scenes(){
  use std::time::Instant;
  for size in [100usize,500,1000] {
   let mut doc=super::DocumentState::new();
   for i in 0..size {doc.insert(&format!("Box {i}"),rw_kernel::providers::primitives::BOX,None).unwrap();}
   let started=Instant::now();
   let first=doc.current_snapshot();
   let cold_ms=started.elapsed().as_secs_f64()*1000.;
   let id=doc.data.document.objects[0].id.clone();
   let start=Instant::now();
   for _ in 0..40 {
    let snap=super::commands::apply_command(&mut doc,super::EditorCommand{id:"object.select".into(),target:Some(id.clone()),payload:None}).unwrap();
    assert_eq!(snap["revision"],first["revision"]);
   }
   let warm_avg_ms=start.elapsed().as_secs_f64()*1000./40.;
   assert_eq!(doc.snapshot_cache.lock().unwrap().builds,1);
   println!("[RW_PERF] scene_objects={size} cold_snapshot_ms={cold_ms:.3} warm_selection_avg_ms={warm_avg_ms:.3} repeats=40");
  }
 }
 #[test]fn selection_delta_is_bounded_for_large_scenes_and_preserves_full_snapshot(){
  let mut doc=super::DocumentState::new();
  for i in 0..1000 {doc.insert(&format!("Box {i}"),rw_kernel::providers::primitives::BOX,None).unwrap();}
  let full=doc.current_snapshot();
  let initial_revision=doc.data.document.revision;
  let id=doc.data.document.objects[999].id.clone();
  let result=super::commands::apply_command(&mut doc,super::EditorCommand{id:"object.select".into(),target:Some(id.clone()),payload:None}).unwrap();
  assert_eq!(result["schema"],"rw.kernel.max.selection-delta/0.1");
  assert_eq!(result["selected"],id);
  assert_eq!(result["revision"].as_u64(),Some(initial_revision));
  assert!(result.get("objects").is_none());
  assert!(serde_json::to_vec(&result).unwrap().len()<300);
  assert_eq!(doc.current_snapshot()["objects"],full["objects"]);
  assert_eq!(doc.data.document.revision,initial_revision);
  assert!(doc.undo.is_empty());
 }
 #[test]fn snapshot_projection_cache_reuses_only_same_revision_and_never_caches_selection_or_history(){
  let mut doc=super::DocumentState::new();
  for i in 0..16 {doc.insert(&format!("Box {i}"),rw_kernel::providers::primitives::BOX,None).unwrap();}
  let before=doc.current_snapshot();
  let revision=before["revision"].as_u64().unwrap();
  assert_eq!(doc.snapshot_cache.lock().unwrap().builds,1);
  let a=doc.data.document.objects[0].id.clone();
  let b=doc.data.document.objects[1].id.clone();
  let selected=super::commands::apply_command(&mut doc,super::EditorCommand{id:"object.select".into(),target:Some(a.clone()),payload:None}).unwrap();
  assert_eq!(selected["selected"],a);
  assert_eq!(selected["revision"].as_u64(),Some(revision));
  assert_eq!(selected["schema"],"rw.kernel.max.selection-delta/0.1");
  assert_eq!(selected["revision"],before["revision"]);
  assert!(selected.get("objects").is_none());
  assert_eq!(doc.snapshot_cache.lock().unwrap().builds,1);
  let selected=super::commands::apply_command(&mut doc,super::EditorCommand{id:"object.select".into(),target:Some(b),payload:None}).unwrap();
  assert_ne!(selected["selected"],a);
  assert_eq!(doc.snapshot_cache.lock().unwrap().builds,1);
  assert_eq!(doc.snapshot_cache.lock().unwrap().hits,0); // selection builds no full Snapshot
  let changed=super::commands::apply_command(&mut doc,super::EditorCommand{id:"object.set_position".into(),target:Some(a.clone()),payload:Some(serde_json::json!({"position":[25.,0.,0.]}))}).unwrap();
  assert_eq!(changed["revision"].as_u64(),Some(revision+1));
  assert_eq!(doc.snapshot_cache.lock().unwrap().builds,2);
  assert_ne!(changed["objects"],before["objects"]);
  let undone=super::commands::apply_command(&mut doc,super::EditorCommand{id:"history.undo".into(),target:None,payload:None}).unwrap();
  assert_eq!(doc.snapshot_cache.lock().unwrap().builds,3);
  assert_eq!(undone["objects"],before["objects"]);
  let invalid=super::commands::apply_command(&mut doc,super::EditorCommand{id:"object.select".into(),target:Some("missing".into()),payload:None});
  assert!(invalid.is_err());
  assert_eq!(doc.snapshot_cache.lock().unwrap().builds,3);
  doc.touch_registry();
  doc.current_snapshot();
  assert_eq!(doc.snapshot_cache.lock().unwrap().builds,4);
 }
 #[test]fn j1_document_import_roundtrip_for_all_registered_primitive_object_types() {
  let mut doc=DocumentState::new();let mut tested=std::collections::BTreeSet::new();
  for definition in rw_kernel::primitive_definition_registry::definitions() {
   for object in &definition.object_types {
    let id=doc.insert(&object.label,&object.type_id,None).unwrap();
    let source=doc.export_construction(&id).unwrap();
    let before=doc.data.document.revision;
    doc.import_construction(&id,source.clone()).unwrap_or_else(|e|panic!("J1 document import {}: {}",object.type_id,e));
    assert_eq!(doc.data.document.revision,before+1);
    assert_eq!(doc.export_construction(&id).unwrap()["construction"],source["construction"]);
    assert!(doc.geometry_input_for(&id).is_ok());
    assert!(tested.insert(object.type_id.clone()),"duplicate CREATE type id in Primitive Registry: {}",object.type_id);
   }
  }
  let declared=rw_kernel::primitive_definition_registry::definitions().iter()
   .map(|definition|definition.object_types.len()).sum::<usize>();
  assert!(declared>0,"canonical Primitive Registry is empty");
  assert_eq!(tested.len(),declared,"J1 round-trip did not cover every unique CREATE type");
 }
 #[test]fn j1_roundtrip_is_native_and_failed_import_leaves_document_unchanged(){
  let mut s=DocumentState::new();
  let id=s.insert("H1",rw_kernel::providers::profiles::HANDLE_TYPE_ID,None).unwrap();
  let exported=s.export_construction(&id).unwrap();
  assert_eq!(exported["contract"],"RW_CONSTRUCTION_JSON_1.0");
  assert_eq!(exported["source"]["objectTypeId"],"rw.geometry.swept_handle");
  let previous_revision=s.data.document.revision;
  let before=s.export_construction(&id).unwrap();
  let mut broken=exported.clone();broken["construction"]["connections"][0]["fromNode"]=serde_json::json!("node_missing");
  assert!(s.import_construction(&id,broken).is_err());
  assert_eq!(s.data.document.revision,previous_revision);
  assert_eq!(s.export_construction(&id).unwrap(),before);
  let mut invalid=exported.clone();invalid["parameterValues"]["gp_handle_w"]=serde_json::json!(-4);
  assert!(s.import_construction(&id,invalid).is_err());
  assert_eq!(s.export_construction(&id).unwrap(),before);
  let mut changed=exported.clone();changed["parameterValues"]["gp_handle_w"]=serde_json::json!(180);
  s.import_construction(&id,changed).unwrap();
  assert_eq!(s.data.document.revision,previous_revision+1);
  assert_eq!(s.geometry_inputs()[0].dimensions,[194.,14.,59.]);
  let glb=s.export_glb(&id).unwrap();
  assert_eq!(&glb[..4],b"glTF");assert_eq!(u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize,glb.len());
  let json_size=u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
  let json:serde_json::Value=serde_json::from_slice(&glb[20..20+json_size]).unwrap();
  assert_eq!(json["asset"]["version"],"2.0");
  assert_eq!(json["extras"]["rwExport"]["space"],"OBJECT_LOCAL");
  assert_eq!(json["meshes"].as_array().unwrap().len(),1);
 }
 use super::*;
 use rw_kernel::providers::primitives::{BOX,CYLINDER};
 fn near(a:f64,b:f64)->bool{(a-b).abs()<1e-6}
 #[test]fn multi_body_graph_is_one_scene_object_with_two_independent_bodies(){
  use rw_kernel::operation_graph::{PROFILE2D_SOURCE,PROFILE2D_TO_RZ,REVOLVE,MAKE_BODY,TRANSFORM_BODY};
  let mut s=DocumentState::new();let id=s.insert("Double Sleeve",rw_kernel::providers::profiles::TYPE_ID,None).unwrap();
  let ops=s.operations.read().unwrap();
  let graph=s.data.document.objects.iter_mut().find(|o|o.id==id).unwrap().construction.as_mut().unwrap();
  for (name,op,parameters,x) in [
    ("profile_extra",PROFILE2D_SOURCE,serde_json::json!({"profile2d":{
      "contract":"RW_KERNEL_PROFILE2D_2.0","profileUid":"profile_second","units":"mm","coordinateFrame":"LOCAL_UV",
      "elements":[{"elementUid":"element_second_outer","operation":"ADD","loopUid":"second_outer","points":[
       {"pointUid":"q1","u":5.,"v":-8.,"treatment":{"kind":"corner"}},
       {"pointUid":"q2","u":5.,"v":8.,"treatment":{"kind":"corner"}},
       {"pointUid":"q3","u":3.,"v":8.,"treatment":{"kind":"corner"}},
       {"pointUid":"q4","u":3.,"v":-8.,"treatment":{"kind":"corner"}}]}]}}),36.),
    ("adapter_extra",PROFILE2D_TO_RZ,serde_json::json!({}),168.),
    ("revolve_extra",REVOLVE,serde_json::json!({"segments":24}),290.),
    ("body_extra",MAKE_BODY,serde_json::json!({}),505.),
    ("transform_extra",TRANSFORM_BODY,serde_json::json!({"x":35.,"y":0.,"z":0.}),720.)] {
    graph.insert(OperationNode{id:name.into(),operation_id:op.into(),parameters,position:[x,255.],extensions:BTreeMap::new()}).unwrap();
  }
  for (from,fp,to,tp) in [("profile_extra","profile2d","adapter_extra","profile2d"),("adapter_extra","profile","revolve_extra","profile"),("revolve_extra","geometry","body_extra","geometry"),("body_extra","body","transform_extra","body")] {
    graph.connect(&ops,Connection{from_node:from.into(),from_port:fp.into(),to_node:to.into(),to_port:tp.into()}).unwrap();
  }
  let port=graph.add_port(&ops,"output","bodies").unwrap();
  graph.connect(&ops,Connection{from_node:"transform_extra".into(),from_port:"body".into(),to_node:"output".into(),to_port:port.clone()}).unwrap();
  drop(ops);
  let inputs=s.geometry_inputs();assert_eq!(inputs.len(),1);assert_eq!(inputs[0].kind,"body_set");
  let bodies=&inputs[0].bodies.as_ref().unwrap().bodies;assert_eq!(bodies.len(),2);assert_eq!(bodies[1].body_uid,port);assert_eq!(bodies[1].position,[35.,0.,0.]);
  assert_eq!(s.snap()["objects"][0]["bodyCount"],serde_json::json!(2));
 }
 #[test]fn profile_object_evaluates_as_revolve_and_edits_are_local(){
  use rw_kernel::providers::profiles::TYPE_ID;
  let mut s=DocumentState::new();s.insert("Sleeve",TYPE_ID,None).unwrap();s.insert("Box",BOX,None).unwrap();
  let initial=s.geometry_inputs();assert_eq!(initial[0].kind,"body_set");assert_eq!(initial[0].dimensions,[24.,24.,60.]);
  assert_eq!(initial[0].bodies.as_ref().unwrap().bodies[0].geometry.profile.as_ref().unwrap().len(),4);
  let object=&mut s.data.document.objects[0];
  object.graph_parameter_values.insert("gp_outer".into(),serde_json::json!(32.));
  let new_inputs=s.geometry_inputs();assert_eq!(new_inputs[0].dimensions,[32.,32.,60.]);assert_eq!(new_inputs[1].kind,"body_set");
 }
 #[test] fn perf_b_transform_lineage_commit_undo_redo_and_geometry_invalidation(){
  let mut s=DocumentState::new();let id=s.insert("A",BOX,None).unwrap();
  let start=s.data.document.revision;assert_eq!(s.execution_geometry_revision(),start);
  let cmd=serde_json::json!({"id":"object.set_position","target":id,"payload":{"position":[12.,0.,0.]}});
  s.dispatch_authoritative(cmd).unwrap();assert_eq!(s.execution_geometry_revision(),start);
  s.dispatch_authoritative(serde_json::json!({"id":"history.undo"})).unwrap();assert_eq!(s.execution_geometry_revision(),start);
  s.dispatch_authoritative(serde_json::json!({"id":"history.redo"})).unwrap();assert_eq!(s.execution_geometry_revision(),start);
  s.dispatch_authoritative(serde_json::json!({"id":"object.toggle_visibility","target":id})).unwrap();
  let changed=s.data.document.revision;assert_eq!(s.execution_geometry_revision(),changed);
  s.dispatch_authoritative(serde_json::json!({"id":"history.undo"})).unwrap();assert_eq!(s.execution_geometry_revision(),s.data.document.revision);
  s.touch_registry();assert_eq!(s.execution_geometry_revision(),s.data.document.revision);
 }
 #[test] fn empty_document_is_explicit(){let s=DocumentState::new();assert!(s.objects().is_empty());}
 #[test] fn parent_world_rebase_preserves_position(){
  let mut s=DocumentState::new();s.insert("A",BOX,None).unwrap();s.insert("B",CYLINDER,None).unwrap();
  s.data.document.objects[0].position=[10.,0.,0.];s.data.document.objects[0].rotation=[0.,0.,90.];
  s.data.document.objects[1].position=[2.,3.,1.];
  let before=world_for(s.objects(),"obj_0002",10).unwrap();
  let parent=world_for(s.objects(),"obj_0001",10).unwrap();
  let local=mul4(&inverse4(&parent).unwrap(),&before);
  let (p,r,k)=decompose_world_local(&local,[0.,0.,0.]).unwrap();
  s.data.document.objects[1].parent=Some("obj_0001".into());
  s.data.document.objects[1].position=p;s.data.document.objects[1].rotation=r;s.data.document.objects[1].scale=k;
  let after=world_for(s.objects(),"obj_0002",10).unwrap();
  for i in 0..16{assert!(near(before[i],after[i]),"element {i} changed: {} {}",before[i],after[i]);}
 }
 #[test] fn pivot_change_can_preserve_geometry(){
  let mut s=DocumentState::new();s.insert("Box",BOX,None).unwrap();
  let o=&mut s.data.document.objects[0];o.rotation=[15.,0.,45.];o.scale=[1.,2.,1.];
  let before=matrix_for(o);let new_pivot=[2.,3.,4.];let delta=new_pivot;
  let shift=rotated_scaled(delta,o.rotation,o.scale);
  for i in 0..3{o.position[i]+=shift[i]-delta[i]};o.pivot=new_pivot;
  let after=matrix_for(o);for i in 0..16{assert!(near(before[i],after[i]),"element {i}");}
 }
 #[test] fn ii2a_hidden_group_hides_descendant_geometry_and_native_instances(){
  let mut s=DocumentState::new();
  let parent=s.insert("Parent",BOX,None).unwrap();
  let child=s.insert("Child",CYLINDER,None).unwrap();
  s.data.document.objects.iter_mut().find(|o|o.id==child).unwrap().parent=Some(parent.clone());
  assert!(s.geometry_inputs().iter().find(|g|g.object_id==child).unwrap().visible);
  s.data.document.objects.iter_mut().find(|o|o.id==parent).unwrap().visible=false;
  assert!(!s.geometry_inputs().iter().find(|g|g.object_id==child).unwrap().visible);
  let (_,native,_) = s.native_beauty_inputs().unwrap();
  assert!(!native.iter().any(|g|g.geometry.object_id==child));
  s.data.document.objects.iter_mut().find(|o|o.id==parent).unwrap().visible=true;
  assert!(s.geometry_inputs().iter().find(|g|g.object_id==child).unwrap().visible);
  let (_,native,_) = s.native_beauty_inputs().unwrap();
  assert!(native.iter().any(|g|g.geometry.object_id==child));
 }
 #[test] fn ii2a_missing_parent_fails_closed_for_geometry_inputs(){
  let mut s=DocumentState::new();
  let child=s.insert("Child",BOX,None).unwrap();
  s.data.document.objects.iter_mut().find(|o|o.id==child).unwrap().parent=Some("absent".into());
  assert!(!s.geometry_inputs()[0].visible);
  let (_,native,_) = s.native_beauty_inputs().unwrap();
  assert!(native.is_empty());
 }
 #[test] fn ii2b2_shared_mesh_instances_follow_parent_transform_and_undo(){
  use rw_kernel::native_beauty::assemble_render_scene;
  let mut s=DocumentState::new();
  let parent=s.insert("Parent",BOX,None).unwrap();
  let child=s.insert("Child",BOX,None).unwrap();
  let second=s.insert("Second",BOX,None).unwrap();
  s.data.document.objects.iter_mut().find(|o|o.id==child).unwrap().parent=Some(parent.clone());
  s.data.document.objects.iter_mut().find(|o|o.id==parent).unwrap().position=[100.,0.,0.];
  s.data.document.objects.iter_mut().find(|o|o.id==child).unwrap().position=[20.,0.,0.];
  let (revision,inputs,issues)=s.native_beauty_inputs().unwrap();
  let scene=assemble_render_scene(revision,inputs,issues).unwrap();
  assert_eq!(scene.instances.len(),3);
  assert_eq!(scene.meshes.len(),1,"identical local geometry shares one mesh while retaining object instances");
  let original=scene.instances.iter().find(|i|i.object_id==child).unwrap().world_transform[12];
  assert!((original-120.).abs()<0.001);
  let reordered=vec![child.clone(),second.clone(),parent.clone()];
  let previews=s.preview_world_matrices(&[geometry::NativeTransformPreview{
   id:parent.clone(),position:[180.,0.,0.],rotation:[0.,0.,0.],scale:[1.,1.,1.]
  }],&reordered).unwrap();
  assert!((previews[0][12]-200.).abs()<0.001,"child receives parent preview in instance ID order");
  assert!((previews[1][12]-0.).abs()<0.001,"unrelated instance remains unchanged");
  assert!((previews[2][12]-180.).abs()<0.001);
  assert!((s.objects().iter().find(|o|o.id==parent).unwrap().position[0]-100.).abs()<0.001,
   "transient preview must not mutate authoritative parent transform");
  s.dispatch_authoritative(serde_json::json!({"id":"object.set_position", "target":parent,
   "payload":{"position":[180.,0.,0.]}})).unwrap();
  let (_,committed,_)=s.native_beauty_inputs().unwrap();
  assert!((committed.iter().find(|i|i.geometry.object_id==child).unwrap().world[12]-200.).abs()<0.001);
  s.dispatch_authoritative(serde_json::json!({"id":"history.undo"})).unwrap();
  let (_,restored,_)=s.native_beauty_inputs().unwrap();
  assert!((restored.iter().find(|i|i.geometry.object_id==child).unwrap().world[12]-120.).abs()<0.001);
  s.dispatch_authoritative(serde_json::json!({"id":"history.redo"})).unwrap();
  let (_,redone,_)=s.native_beauty_inputs().unwrap();
  assert!((redone.iter().find(|i|i.geometry.object_id==child).unwrap().world[12]-200.).abs()<0.001);
 }
 #[test] fn cycles_are_rejected(){let mut s=DocumentState::new();s.insert("A",BOX,None).unwrap();s.insert("B",CYLINDER,None).unwrap();s.data.document.objects[1].parent=Some("obj_0001".into());assert!(s.validate_parent("obj_0001","obj_0002").is_err());}
 #[test] fn provider_disable_preserves_scene_and_reenable_restores_geometry(){
  let mut s=DocumentState::new();s.insert("A",BOX,None).unwrap();
  let payload=s.objects()[0].payload.clone();
  assert!(s.geometry_inputs()[0].visible);
  s.registry.write().unwrap().set_enabled("rw.provider.primitives",false).unwrap();
  s.touch_registry();
  assert!(!s.geometry_inputs()[0].visible);
  assert_eq!(s.snap()["objects"][0]["providerStatus"],"disabled");
  assert_eq!(s.objects()[0].payload,payload);
  s.registry.write().unwrap().set_enabled("rw.provider.primitives",true).unwrap();
  s.touch_registry();
  assert!(s.geometry_inputs()[0].visible);
  assert_eq!(s.objects()[0].payload,payload);
 }
 #[test] fn direct_mutation_requires_registered_provider(){
  let mut s=DocumentState::new();s.insert("A",BOX,None).unwrap();
  s.registry.write().unwrap().set_enabled("rw.provider.primitives",false).unwrap();
  let object=s.data.document.objects.first_mut().unwrap();
  assert!(s.registry.read().unwrap().direct_set(object,[2.,2.,2.]).is_err());
 }
 #[test] fn preview_graph_parameter_is_native_and_does_not_change_document_or_undo(){
  let mut s=DocumentState::new();
  let id=s.insert("Live Handle",rw_kernel::providers::profiles::HANDLE_TYPE_ID,None).unwrap();
  let revision=s.data.document.revision;
  let original=s.geometry_inputs().into_iter().find(|g|g.object_id==id).unwrap();
  assert_eq!(original.kind,"body_set");
  let preview=s.preview_parameter_input(&id,"gp_handle_w",serde_json::json!(180)).unwrap();
  assert_eq!(preview.kind,"body_set");
  assert_eq!(preview.dimensions,[194.,14.,59.]);
  assert_eq!(s.data.document.revision,revision);
  assert!(s.data.document.objects[0].graph_parameter_values.get("gp_handle_w").is_none());
  assert_eq!(s.geometry_inputs()[0].dimensions,original.dimensions);
  let mesh=rw_kernel::evaluation::build_primitive(&preview).unwrap();
  let audit=mesh.audit();assert_eq!(audit.boundary_edges,0);
  assert_eq!(audit.nonmanifold_edges,0);
  assert!(s.preview_parameter_input(&id,"gp_handle_w",serde_json::json!(-100)).is_err());
 }
 #[test] fn primitive_owned_preview_edits_local_and_does_not_modify_document(){
  let mut s=DocumentState::new();let id=s.insert("Owned Box",BOX,None).unwrap();
  let before=s.data.document.revision;
  let baseline=s.geometry_inputs().into_iter().find(|g|g.object_id==id).unwrap();
  assert_eq!(baseline.dimensions,[20.,13.,8.]);
  let p=s.preview_parameter_input(&id,"gp_primitive_width",serde_json::json!(41.)).unwrap();
  assert_eq!(p.dimensions,[41.,13.,8.]);
  assert_eq!(s.data.document.revision,before);
  assert_eq!(s.data.document.objects[0].construction.as_ref().unwrap().node("primitive").unwrap().parameters["width"],serde_json::json!(20.));
  assert!(s.data.document.objects[0].graph_parameter_values.is_empty());
 }
 #[test] fn i6c_c0_box_anchored_direct_is_one_undo_inspector_is_centered(){
  let mut s=DocumentState::new();let id=s.insert("C0 Box",rw_kernel::providers::primitives::BOX,None).unwrap();
  let revision=s.data.document.revision;
  let cmd=super::EditorCommand{id:"graph.direct_primitive_form".into(),target:Some(id.clone()),
    payload:Some(serde_json::json!({"baseRevision":revision,"parameterUid":"gp_primitive_width",
       "axis":0,"side":1,"deltaMM":10.0,"mode":"BOX_FACE"}))};
  super::commands::apply_command(&mut s,cmd).unwrap();
  let o=&s.data.document.objects[0];
  assert_eq!(o.position,[5.,0.,0.]);
  assert_eq!(o.construction.as_ref().unwrap().node("primitive").unwrap().parameters["width"],serde_json::json!(30.));
  assert_eq!(s.undo.len(),1);
  super::commands::apply_command(&mut s,super::EditorCommand{id:"history.undo".into(),target:None,payload:None}).unwrap();
  let o=&s.data.document.objects[0];assert_eq!(o.position,[0.,0.,0.]);
  assert_eq!(o.construction.as_ref().unwrap().node("primitive").unwrap().parameters["width"],serde_json::json!(20.));
  let rev=s.data.document.revision;
  super::commands::apply_command(&mut s,super::EditorCommand{id:"graph.set_parameter".into(),target:Some(id),
    payload:Some(serde_json::json!({"parameterUid":"gp_primitive_width","value":30.0}))}).unwrap();
  assert!(s.data.document.revision>rev);
  assert_eq!(s.data.document.objects[0].position,[0.,0.,0.]);
 }
 #[test] fn i6c_c0_cylinder_cap_and_rejected_stale_commit(){
  let mut s=DocumentState::new();let id=s.insert("C0 Cylinder",rw_kernel::providers::primitives::CYLINDER,None).unwrap();
  let revision=s.data.document.revision;
  let payload=serde_json::json!({"baseRevision":revision,"parameterUid":"gp_primitive_height",
      "axis":2,"side":-1,"deltaMM":12.0,"mode":"CYL_CAP"});
  let bad=super::EditorCommand{id:"graph.direct_primitive_form".into(),target:Some(id.clone()),
    payload:Some(serde_json::json!({"baseRevision":revision+1,"parameterUid":"gp_primitive_height",
      "axis":2,"side":-1,"deltaMM":12.0,"mode":"CYL_CAP"}))};
  assert!(super::commands::apply_command(&mut s,bad).is_err());
  assert!(s.undo.is_empty());assert_eq!(s.data.document.revision,revision);
  super::commands::apply_command(&mut s,super::EditorCommand{id:"graph.direct_primitive_form".into(),target:Some(id.clone()),payload:Some(payload)}).unwrap();
  let o=&s.data.document.objects[0];assert_eq!(o.position,[0.,0.,-6.]);
  assert_eq!(o.construction.as_ref().unwrap().node("primitive").unwrap().parameters["height"],serde_json::json!(26.));
  assert_eq!(s.undo.len(),1);
 }
 #[test] fn f14_polyhedra_native_create_has_construction_radius_and_mesh_immediately(){
  use rw_kernel::providers::primitives::{TETRAHEDRON,OCTAHEDRON,DODECAHEDRON,ICOSAHEDRON};
  let mut s=DocumentState::new();
  for (kind,type_id) in [("tetrahedron",TETRAHEDRON),("octahedron",OCTAHEDRON),("dodecahedron",DODECAHEDRON),("icosahedron",ICOSAHEDRON)]{
   let id=s.insert(kind,type_id,None).expect("F14 provider creates object");
   let object=s.objects().iter().find(|o|o.id==id).expect("F14 object in scene");
   let graph=object.construction.as_ref().expect("F14 construction must exist immediately");
   assert!(graph.nodes.iter().any(|n|n.operation_id==format!("rw.operation.primitive.{kind}")),"{kind}");
   assert!(graph.interface_parameters.iter().any(|p|p.owner.as_ref().is_some_and(|o|o.node_id=="primitive"&&o.parameter_id=="radius")),"{kind}");
   let input=s.geometry_inputs().into_iter().find(|g|g.object_id==id).expect("F14 GeometryInput");
   assert!(input.visible,"F14 {kind} hidden after create: {:?}",s.snap()["objects"]);
   assert_eq!(input.kind,"body_set", "F14 {kind} native Construction evaluated");
   let mesh=rw_kernel::evaluation::build_primitive(&input).expect("F14 native mesher ready on create");
   let audit=mesh.audit();
   assert_eq!((audit.invalid_indices,audit.degenerate_faces,audit.boundary_edges,audit.nonmanifold_edges,audit.inconsistent_edges),(0,0,0,0,0),"F14 {kind}: {audit:?}");
  }
 }
 #[test] fn f15_icosphere_native_create_has_owned_fields_and_immediate_closed_mesh(){
  use rw_kernel::providers::primitives::ICOSPHERE;
  let mut state=DocumentState::new();
  let id=state.insert("Icosphere",ICOSPHERE,None).expect("F15 provider creates object");
  let obj=state.objects().iter().find(|o|o.id==id).expect("F15 object in Scene");
  let graph=obj.construction.as_ref().expect("F15 Construction immediately available");
  assert!(graph.nodes.iter().any(|n|n.operation_id==rw_kernel::operation_graph::PRIMITIVE_ICOSPHERE));
  assert_eq!(graph.interface_parameters.len(),2);
  assert!(graph.interface_parameters.iter().any(|p|p.owner.as_ref().is_some_and(|o|o.parameter_id=="radius")&&p.direct_handle.is_some()));
  assert!(graph.interface_parameters.iter().any(|p|p.owner.as_ref().is_some_and(|o|o.parameter_id=="subdivisions")&&p.value_type=="integer"&&p.direct_handle.is_none()));
  let initial=state.geometry_inputs().into_iter().find(|g|g.object_id==id).expect("F15 native GeometryInput");
  assert!(initial.visible);
  assert_eq!(initial.kind,"body_set");
  assert_eq!(initial.dimensions,[20.,20.,20.]);
  let mesh=rw_kernel::evaluation::build_primitive(&initial).expect("F15 native mesher immediately available");
  assert_eq!(mesh.faces.len(),320);
  let audit=mesh.audit();
  assert_eq!((audit.invalid_indices,audit.degenerate_faces,audit.boundary_edges,audit.nonmanifold_edges,audit.inconsistent_edges),(0,0,0,0,0),"{audit:?}");
  let before=state.data.document.revision;
  let level0=state.preview_parameter_input(&id,"gp_primitive_subdivisions",serde_json::json!(0)).expect("level 0 preview");
  let level0_mesh=rw_kernel::evaluation::build_primitive(&level0).expect("level 0 mesher");
  assert_eq!(level0_mesh.faces.len(),20);
  let bigger=state.preview_parameter_input(&id,"gp_primitive_radius",serde_json::json!(15.0)).expect("radius live preview");
  assert_eq!(bigger.dimensions,[30.,30.,30.]);
  assert_eq!(state.data.document.revision,before);
  assert_eq!(state.data.document.objects[0].construction.as_ref().unwrap().node("primitive").unwrap().parameters["subdivisions"],serde_json::json!(2.));
  assert_eq!(state.data.document.objects[0].construction.as_ref().unwrap().node("primitive").unwrap().parameters["radius"],serde_json::json!(10.));
  assert!(state.preview_parameter_input(&id,"gp_primitive_subdivisions",serde_json::json!(6)).is_err());
 }
 #[test] fn typed_construction_changes_only_selected_object_geometry(){
  use rw_kernel::operation_graph::{OperationNode,Connection,SCALE};
  let mut s=DocumentState::new();s.insert("A",BOX,None).unwrap();s.insert("B",BOX,None).unwrap();
  let initial=s.geometry_inputs();assert_eq!(initial[0].dimensions,[20.,13.,8.]);
  {
   let ops=s.operations.read().unwrap();
   let graph=s.data.document.objects[0].construction.as_mut().unwrap();
   graph.insert(OperationNode{id:"scale_01".into(),operation_id:SCALE.into(),parameters:serde_json::json!({"factor":2.0}),position:[220.,48.],extensions:BTreeMap::new()}).unwrap();
   graph.connect(&ops,Connection{from_node:"primitive".into(),from_port:"geometry".into(),to_node:"scale_01".into(),to_port:"geometry".into()}).unwrap();
   graph.connect(&ops,Connection{from_node:"scale_01".into(),from_port:"geometry".into(),to_node:"output".into(),to_port:"port_0001".into()}).unwrap();
  }
  let evaluated=s.geometry_inputs();assert_eq!(evaluated[0].dimensions,[40.,26.,16.]);assert_eq!(evaluated[1].dimensions,[20.,13.,8.]);
  assert_eq!(s.snap()["objects"][0]["construction"]["nodes"].as_array().unwrap().len(),3);
 }
 #[test] fn disabled_operation_provider_preserves_graph_but_skips_mesh(){
  let mut s=DocumentState::new();s.insert("Box",BOX,None).unwrap();
  let before=s.objects()[0].construction.clone();
  s.operations.write().unwrap().set_enabled("rw.provider.operations.primitives",false).unwrap();
  assert!(!s.geometry_inputs()[0].visible);
  assert_eq!(s.snap()["objects"][0]["constructionError"],"OPERATION_PROVIDER_DISABLED");
  s.operations.write().unwrap().set_enabled("rw.provider.operations.primitives",true).unwrap();
  assert!(s.geometry_inputs()[0].visible);
  assert_eq!(s.objects()[0].construction,before);
 }
 #[test] fn unknown_objects_never_reach_geometry_provider(){
  let mut s=DocumentState::new();s.data.document.insert("External VDB","future.vdb","mod.vdb",serde_json::json!({"layers":["fog"]}));
  let input=s.geometry_inputs(); assert!(!input[0].visible);assert_eq!(input[0].kind,"group");
  let snapshot=s.snap();assert_eq!(snapshot["objects"][0]["providerAvailable"],false);
  assert_eq!(snapshot["objects"][0]["payload"]["layers"][0],"fog");
 }

 #[test] fn r3_failed_object_is_diagnosed_without_hiding_valid_geometry(){
  let mut state=DocumentState::new();
  let good=state.insert("Stable box",BOX,None).unwrap();
  let broken=state.insert("Invalid graph",BOX,None).unwrap();
  {
    let object=state.data.document.objects.iter_mut().find(|o|o.id==broken).unwrap();
    let graph=object.construction.as_mut().unwrap();
    graph.nodes.iter_mut().find(|n|n.id=="primitive").unwrap().parameters["width"]=serde_json::json!(-2.);
  }
  let (inputs,errors)=state.geometry_inputs_with_diagnostics();
  assert_eq!(inputs.len(),2);
  assert_eq!(errors.len(),1);
  assert_eq!(errors[0].0,broken);
  assert!(inputs.iter().find(|i|i.object_id==good).unwrap().visible);
  assert!(!inputs.iter().find(|i|i.object_id==broken).unwrap().visible);
  assert!(state.geometry_input_for(&broken).is_err());
  let view=state.current_snapshot();
  let broken_view=view["objects"].as_array().unwrap().iter().find(|o|o["id"].as_str()==Some(broken.as_str())).unwrap();
  assert!(broken_view["geometryError"].as_str().is_some());
  assert_eq!(state.data.document.revision,2);
 }
}

#[cfg(test)]
mod import_integrity_tests {
    use super::*;
    use rw_kernel::providers::primitives::BOX;

    fn state_with_three_objects()->DocumentState {
        let mut state=DocumentState::new();
        for name in ["A","B","C"] {state.insert(name,BOX,None).unwrap();}
        state
    }

    fn assert_rejected_atomically(state:&mut DocumentState,candidate:serde_json::Value,expected:&str){
        state.data.selected=Some("obj_0001".into());
        state.data.selected_ids=vec!["obj_0001".into()];
        state.undo.push(state.data.clone());
        state.redo.push(state.data.clone());
        let before=state.export_authoritative_document();
        let _=state.current_snapshot();
        let builds_before=state.snapshot_cache.lock().unwrap().builds;
        let result=state.import_authoritative_document(candidate);
        assert_eq!(result.unwrap_err(),expected);
        assert_eq!(state.export_authoritative_document(),before,"failed import changed document");
        assert_eq!(state.data.selected.as_deref(),Some("obj_0001"));
        assert_eq!(state.data.selected_ids,vec!["obj_0001".to_string()]);
        assert_eq!(state.undo.len(),1);
        assert_eq!(state.redo.len(),1);
        assert_eq!(state.snapshot_cache.lock().unwrap().builds,builds_before);
        assert!(state.snapshot_cache.lock().unwrap().projection.is_some());
    }

    #[test]
    fn import_rejects_two_object_parent_cycle_without_mutating_current_document(){
        let mut state=state_with_three_objects();
        let mut raw=state.export_authoritative_document();
        raw["objects"][0]["parent"]=serde_json::json!("obj_0002");
        raw["objects"][1]["parent"]=serde_json::json!("obj_0001");
        assert_rejected_atomically(&mut state,raw,"RC15_PARENT_CYCLE");
    }

    #[test]
    fn import_rejects_self_parent_and_three_object_cycle(){
        let mut state=state_with_three_objects();
        let mut self_parent=state.export_authoritative_document();
        self_parent["objects"][2]["parent"]=serde_json::json!("obj_0003");
        assert_eq!(state.import_authoritative_document(self_parent).unwrap_err(),"RC15_PARENT_CYCLE");
        let mut cycle=state.export_authoritative_document();
        cycle["objects"][0]["parent"]=serde_json::json!("obj_0002");
        cycle["objects"][1]["parent"]=serde_json::json!("obj_0003");
        cycle["objects"][2]["parent"]=serde_json::json!("obj_0001");
        assert_eq!(state.import_authoritative_document(cycle).unwrap_err(),"RC15_PARENT_CYCLE");
    }

    #[test]
    fn import_rejects_stale_next_id_and_exhausted_counter(){
        let mut state=state_with_three_objects();
        let mut stale=state.export_authoritative_document();
        stale["nextId"]=serde_json::json!(0);
        assert_rejected_atomically(&mut state,stale,"RC15_NEXT_ID_CONFLICT");
        let mut gap=state.export_authoritative_document();
        gap["nextId"]=serde_json::json!(2); // obj_0003 exists; next insert could recycle it.
        assert_eq!(state.import_authoritative_document(gap).unwrap_err(),"RC15_NEXT_ID_CONFLICT");
        let mut exhausted=state.export_authoritative_document();
        exhausted["nextId"]=serde_json::json!(u64::MAX);
        assert_eq!(state.import_authoritative_document(exhausted).unwrap_err(),"RC15_NEXT_ID_EXHAUSTED");
    }

    #[test]
    fn import_rejects_missing_parent_without_state_change(){
        let mut state=state_with_three_objects();
        let mut bad=state.export_authoritative_document();
        bad["objects"][1]["parent"]=serde_json::json!("obj_missing");
        assert_rejected_atomically(&mut state,bad,"RC15_INVALID_PARENT");
    }

    #[test]
    fn import_accepts_valid_chain_and_next_insert_uses_new_unique_id(){
        let source=state_with_three_objects();
        let mut valid=source.export_authoritative_document();
        valid["objects"][1]["parent"]=serde_json::json!("obj_0001");
        valid["objects"][2]["parent"]=serde_json::json!("obj_0002");
        let mut target=DocumentState::new();
        target.import_authoritative_document(valid).unwrap();
        let next_id=target.insert("D",BOX,None).unwrap();
        assert_eq!(next_id,"obj_0004");
        let unique:std::collections::HashSet<_>=target.objects().iter().map(|o|o.id.as_str()).collect();
        assert_eq!(unique.len(),4);
    }

    #[test]
    fn import_preserves_custom_ids_and_counter_gaps_without_renumbering(){
        let source=state_with_three_objects();
        let mut valid=source.export_authoritative_document();
        valid["objects"][2]["id"]=serde_json::json!("external_asset_uid");
        valid["nextId"]=serde_json::json!(10);
        let mut target=DocumentState::new();
        target.import_authoritative_document(valid).unwrap();
        assert_eq!(target.objects()[2].id,"external_asset_uid");
        assert_eq!(target.insert("D",BOX,None).unwrap(),"obj_0011");
    }
}

#[cfg(test)]
mod authored_topology_persistence_tests {
    use super::*;
    #[test]
    fn primitive_construction_scopes_survive_document_json_roundtrip(){
        let mut source=DocumentState::new();
        let id=source.insert("Box",rw_kernel::providers::primitives::BOX,None).unwrap();
        let original=source.geometry_input_for(&id).unwrap();
        assert_eq!(original.topology_snapshot().unwrap().features.len(),18);
        let old_uid=original.topology_snapshot().unwrap().features[0].uid.clone();
        let saved=source.export_authoritative_document();
        let mut restored=DocumentState::new();
        restored.import_authoritative_document(saved).unwrap();
        let reopened=restored.geometry_input_for(&id).unwrap();
        assert_eq!(reopened.topology_snapshot().unwrap().features[0].uid,old_uid);
    }
}
