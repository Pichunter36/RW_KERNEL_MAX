//! Independent RW_KERNEL geometry evaluation cache and dependency invalidation foundation.
//! No Tauri/GUI dependency. Geometry keys deliberately exclude scene transforms.
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::hash::{Hash, Hasher};
use crate::{Mesh, geometry_builders::GeometryBuilderRegistry};
use crate::material_geometry::{EvaluatedMesh, GeometrySnapshot};

#[derive(Clone, Debug, PartialEq)]
pub struct GeometryInput { pub primitive:Option<crate::primitive_solids::PrimitiveSolid>, pub object_id:String, pub asset_id:String, pub kind:String, pub dimensions:[f64;3], pub visible:bool, pub profile:Option<Vec<[f64;2]>>, pub segments:Option<u32>, pub regions:Option<Vec<crate::profile2d::ResolvedRegion2D>>, pub bodies:Option<crate::body_set::BodySet>, pub sweep:Option<crate::sweep2d::Sweep2DGeometry>, pub topology_scope:Option<crate::semantic_topology::OwnedTopologyScope>, pub operation_origin:Option<crate::operation_origin::OperationOriginTrace> }
impl GeometryInput {
    pub fn asset_revision(&self)->u64 {
        let mut h=std::collections::hash_map::DefaultHasher::new();
        self.asset_id.hash(&mut h); self.kind.hash(&mut h); self.topology_scope.hash(&mut h);
        if let Some(origin)=&self.operation_origin {serde_json::to_vec(origin).expect("OriginTrace serializes").hash(&mut h);}
        for d in self.dimensions { d.to_bits().hash(&mut h); }
        if let Some(profile)=&self.profile{for p in profile{p[0].to_bits().hash(&mut h);p[1].to_bits().hash(&mut h)}}
        self.segments.hash(&mut h);hash_primitive(self.primitive.as_ref(),&mut h); hash_regions(self.regions.as_ref(),&mut h);
        hash_bodies(self.bodies.as_ref(),&mut h); hash_sweep(self.sweep.as_ref(),&mut h);
        h.finish()
    }
    /// Semantic sidecar is derived from the *authored* geometry input. One
    /// directly published BodySet primitive is valid; composite/offset bodies
    /// require provenance (B2B3) and therefore stay explicitly unresolved.
    pub fn topology_snapshot(&self)->Result<crate::semantic_topology::EvaluatedTopology,String> {
        let supported=if self.kind=="body_set" {
            self.bodies.as_ref().and_then(|set|{
                if set.bodies.len()!=1{return None}
                let body=&set.bodies[0];
                if !body.visible||body.position!=[0.;3] {return None}
                Some((body.geometry.kind.as_str(),body.geometry.dimensions))
            })
        }else{Some((self.kind.as_str(),self.dimensions))};
        let mut result=if let Some((kind,dimensions))=supported {
            crate::semantic_topology::evaluated_primitive_topology(self.topology_scope.as_ref(),kind,dimensions)?
        }else {
            crate::semantic_topology::evaluated_primitive_topology(None,"unsupported",self.dimensions)?
        };
        if result.status=="UNRESOLVED_TOPOLOGY" {
            if let Some(proven)=crate::extrude_topology::proven_extrude_topology(self){return Ok(proven)}
        }
        result.operation_origin=self.operation_origin.clone();
        Ok(result)
    }
    pub fn geometry_key(&self)->u64 {
        let mut h=std::collections::hash_map::DefaultHasher::new();
        self.kind.hash(&mut h); for d in self.dimensions {d.to_bits().hash(&mut h);} if let Some(profile)=&self.profile{for p in profile{p[0].to_bits().hash(&mut h);p[1].to_bits().hash(&mut h)}}self.segments.hash(&mut h);hash_primitive(self.primitive.as_ref(),&mut h);hash_regions(self.regions.as_ref(),&mut h);hash_bodies(self.bodies.as_ref(),&mut h); hash_sweep(self.sweep.as_ref(),&mut h);h.finish()
    }
}
fn hash_primitive(p:Option<&crate::primitive_solids::PrimitiveSolid>,h:&mut impl Hasher){if let Some(v)=p{serde_json::to_vec(v).expect("PrimitiveSolid serializes").hash(h)}}
fn hash_regions(regions:Option<&Vec<crate::profile2d::ResolvedRegion2D>>,h:&mut impl Hasher){
 if let Some(r)=regions {
  // All resolved contours, including holes and derived intersections, affect mesh cache identity.
  serde_json::to_vec(r).expect("ResolvedRegion2D serializes").hash(h);
 }
}
fn hash_sweep(sweep:Option<&crate::sweep2d::Sweep2DGeometry>,h:&mut impl Hasher){
 if let Some(data)=sweep{serde_json::to_vec(data).expect("Sweep2D serializes").hash(h)}
}
fn hash_bodies(bodies:Option<&crate::body_set::BodySet>,h:&mut impl Hasher){
 if let Some(set)=bodies {for b in &set.bodies{
  b.body_uid.hash(h);b.visible.hash(h);for v in b.position {v.to_bits().hash(h)}
  b.geometry.kind.hash(h);for v in b.geometry.dimensions{v.to_bits().hash(h)}
  b.geometry.segments.hash(h);hash_primitive(b.geometry.primitive.as_ref(),h);hash_regions(b.geometry.regions.as_ref(),h);hash_sweep(b.geometry.sweep.as_ref(),h);
  if let Some(profile)=&b.geometry.profile {for p in profile {p[0].to_bits().hash(h);p[1].to_bits().hash(h)}}
  // Appearance/material bindings intentionally do not change geometric fingerprints.
 }}
}
#[derive(Clone, Debug)]
pub struct MeshDelta {pub object_id:String,pub asset_revision:u64,pub mesh:Mesh,pub topology:crate::semantic_topology::EvaluatedTopology}
#[derive(Clone, Debug, Default)]
pub struct EvaluationDelta {pub changed:Vec<MeshDelta>,pub removed:Vec<String>,
 pub topology_exits:Vec<crate::topology_provenance::TopologyPublicationExit>,
 pub revision:u64,pub cache_hits:usize,pub built:usize,pub reused:usize}

/// The published map is an ACKNOWLEDGED WebView state, not an evaluated state.
/// An abandoned/stale evaluation is never counted as delivered. Geometry cache is
/// independent of publication and is bounded by its approximate mesh payload bytes.
const DEFAULT_CONTENT_LIMIT_BYTES:usize=128*1024*1024;
const MAX_PENDING_REVISIONS:usize=16;
struct CachedMesh { evaluated:EvaluatedMesh, bytes:usize, used_at:u64 }
/// A candidate publication becomes baseline ONLY upon ACK, never upon evaluate.
struct PendingPublication {
    assets:BTreeMap<String,u64>,
    topology:BTreeMap<String,crate::semantic_topology::EvaluatedTopology>,
}
pub struct GeometryEvaluator {
    content:BTreeMap<u64,CachedMesh>,
    content_bytes:usize,
    content_limit_bytes:usize,
    access_clock:u64,
    published:BTreeMap<String,u64>,
    published_topology:BTreeMap<String,crate::semantic_topology::EvaluatedTopology>,
    pending:BTreeMap<u64,PendingPublication>,
    last_ack:u64,
    revision:u64,
    builders:GeometryBuilderRegistry,
}
impl Default for GeometryEvaluator {
    fn default()->Self { Self {
        content:BTreeMap::new(),content_bytes:0,content_limit_bytes:DEFAULT_CONTENT_LIMIT_BYTES,
        access_clock:0,published:BTreeMap::new(),published_topology:BTreeMap::new(),pending:BTreeMap::new(),last_ack:0,
        revision:0,builders:GeometryBuilderRegistry::with_builtins()
    }}
}
impl GeometryEvaluator {
    pub fn new()->Self {Self::default()}
    pub fn register_builder(&mut self,kind:&str,builder:std::sync::Arc<dyn crate::geometry_builders::MeshBuilder>)->Result<(),String>{self.builders.register(kind,builder)}
    /// Read-only consumer API for the native Beauty renderer. Reuse the same
    /// bounded Geometry content cache, but NEVER mark a delta as delivered to
    /// WebView2 and never advance publication/acknowledgement revisions.
    pub fn native_mesh(&mut self,input:&GeometryInput)->Result<Mesh,String>{
        if !input.visible{return Err("NATIVE_BEAUTY_OBJECT_HIDDEN".into())}
        let mut accounting=EvaluationDelta::default();
        Ok(self.cached_or_build(input,&mut accounting)?.mesh)
    }
    /// Read the exact same cached geometry with its producer-owned body ranges.
    /// This does not acknowledge WebView state or rebuild geometry on assignment edits.
    pub fn native_geometry(&mut self,input:&GeometryInput)->Result<GeometrySnapshot,String>{
        if !input.visible{return Err("NATIVE_BEAUTY_OBJECT_HIDDEN".into())}
        let mut accounting=EvaluationDelta::default();
        GeometrySnapshot::new(input,self.cached_or_build(input,&mut accounting)?)
    }
    pub fn set_content_limit_bytes(&mut self,limit:usize) {
        self.content_limit_bytes=limit;
        self.enforce_limit();
    }
    fn mesh_bytes(mesh:&Mesh)->usize {
        mesh.vertices.len().saturating_mul(std::mem::size_of::<crate::Vec3>())
            .saturating_add(mesh.faces.len().saturating_mul(std::mem::size_of::<[u32;3]>()))
    }
    fn enforce_limit(&mut self) {
        while self.content_bytes>self.content_limit_bytes {
            let oldest=self.content.iter().min_by_key(|(_,entry)|entry.used_at).map(|(key,_)|*key);
            let Some(key)=oldest else {break};
            if let Some(entry)=self.content.remove(&key) {self.content_bytes=self.content_bytes.saturating_sub(entry.bytes)}
        }
    }
    fn cached_or_build(&mut self,input:&GeometryInput,delta:&mut EvaluationDelta)->Result<EvaluatedMesh,String> {
        let key=input.geometry_key();
        self.access_clock=self.access_clock.wrapping_add(1);
        if let Some(entry)=self.content.get_mut(&key) {
            entry.used_at=self.access_clock;delta.cache_hits+=1;return Ok(entry.evaluated.clone())
        }
        let evaluated=self.builders.build_with_regions(input)?;
        delta.built+=1;
        let bytes=Self::mesh_bytes(&evaluated.mesh).saturating_add(evaluated.section_bytes());
        if bytes<=self.content_limit_bytes && bytes>0 {
            self.content_bytes=self.content_bytes.saturating_add(bytes);
            self.content.insert(key,CachedMesh{evaluated:evaluated.clone(),bytes,used_at:self.access_clock});
            self.enforce_limit();
        }
        Ok(evaluated)
    }
    pub fn evaluate(&mut self,inputs:&[GeometryInput])->Result<EvaluationDelta,String>{
        let mut delta=EvaluationDelta::default();
        let mut seen=BTreeMap::<String,u64>::new();
        let mut next_topology=BTreeMap::new();
        for input in inputs {
            if !input.visible || !self.builders.has_kind(&input.kind) {continue;}
            let revision=input.asset_revision();
            if seen.insert(input.object_id.clone(),revision).is_some(){return Err("DUPLICATE_OBJECT_UID".into())}
            if self.published.get(&input.object_id)==Some(&revision) {
                // The unchanged canonical mesh retains its ACK-published topology;
                // speculative evaluations must not become a lineage baseline.
                let old=self.published_topology.get(&input.object_id)
                    .ok_or("RW_KERNEL_LINEAGE_ACK_TOPOLOGY_MISSING")?;
                next_topology.insert(input.object_id.clone(),old.clone());
                delta.reused+=1;continue;
            }
            let mesh=self.cached_or_build(input,&mut delta)?.mesh;
            let mut topology=input.topology_snapshot()?;
            let lineage=crate::topology_provenance::classify_publication_lineage(
                self.published_topology.get(&input.object_id),&topology)?;
            topology.provenance=Some(lineage);
            next_topology.insert(input.object_id.clone(),topology.clone());
            delta.changed.push(MeshDelta{object_id:input.object_id.clone(),asset_revision:revision,mesh,topology});
        }
        delta.removed=self.published.keys().filter(|id|!seen.contains_key(*id)).cloned().collect();
        delta.topology_exits=delta.removed.iter().filter_map(|id|
            self.published_topology.get(id).map(|topology|
                crate::topology_provenance::publication_exit(id,topology))).collect();
        self.revision=self.revision.checked_add(1).ok_or("GEOMETRY_REVISION_EXHAUSTED")?;
        delta.revision=self.revision;
        // This snapshot is a delivery candidate only. Never mutate `published` here.
        self.pending.insert(delta.revision,PendingPublication{assets:seen,topology:next_topology});
        while self.pending.len()>MAX_PENDING_REVISIONS {self.pending.pop_first();}
        Ok(delta)
    }
    /// Call only after the client successfully applied the whole delta to its GPU state.
    /// A rejected/stale result must never reach this method.
    pub fn acknowledge(&mut self,revision:u64)->Result<(),String> {
        if revision<=self.last_ack{return Err("GEOMETRY_ACK_OUT_OF_ORDER".into())}
        let snapshot=self.pending.remove(&revision).ok_or("GEOMETRY_ACK_UNKNOWN_REVISION")?;
        self.published=snapshot.assets;
        self.published_topology=snapshot.topology;
        self.last_ack=revision;
        self.pending.retain(|key,_|*key>revision);
        Ok(())
    }
    pub fn invalidate_object(&mut self,id:&str) {self.published.remove(id);self.published_topology.remove(id);self.pending.clear();}
    /// A new working Document invalidates acknowledged client state AND cached content.
    pub fn invalidate_all(&mut self) {
        self.published.clear();self.published_topology.clear();self.pending.clear();self.content.clear();self.content_bytes=0;
    }
    pub fn cached_content_count(&self)->usize {self.content.len()}
    pub fn cached_content_bytes(&self)->usize {self.content_bytes}
    pub fn content_limit_bytes(&self)->usize {self.content_limit_bytes}
}
/// Legacy command adapter: dispatches via the same builder registry, not a hard-coded kind match.
pub fn build_primitive(i:&GeometryInput)->Result<Mesh,String>{
    GeometryBuilderRegistry::with_builtins().build(i)
}

/// Dependency DAG primitive used by future Feature Graph scheduler.
#[derive(Default, Debug)]
pub struct DependencyDag {outgoing:BTreeMap<String,BTreeSet<String>>, incoming:BTreeMap<String,BTreeSet<String>>}
impl DependencyDag {
    pub fn add_node(&mut self,id:&str){self.outgoing.entry(id.to_owned()).or_default();self.incoming.entry(id.to_owned()).or_default();}
    pub fn link(&mut self,source:&str,dependent:&str)->Result<(),String>{
        if source==dependent{return Err("DEPENDENCY_CYCLE".into());}
        self.add_node(source);self.add_node(dependent);
        if self.affected_by(dependent).contains(source) {return Err("DEPENDENCY_CYCLE".into())}
        self.outgoing.get_mut(source).unwrap().insert(dependent.into());
        self.incoming.get_mut(dependent).unwrap().insert(source.into());Ok(())
    }
    pub fn affected_by(&self,id:&str)->BTreeSet<String>{
        let mut visited=BTreeSet::new();let mut q=VecDeque::from([id.to_owned()]);
        while let Some(cur)=q.pop_front(){if !visited.insert(cur.clone()){continue;}if let Some(next)=self.outgoing.get(&cur){q.extend(next.iter().cloned());}}
        visited
    }
    pub fn topo_order(&self)->Result<Vec<String>,String>{
        let mut indegree:BTreeMap<String,usize>=self.incoming.iter().map(|(id,deps)|(id.clone(),deps.len())).collect();
        let mut ready:VecDeque<String>=indegree.iter().filter(|(_,n)|**n==0).map(|(id,_)|id.clone()).collect();let mut result=Vec::new();
        while let Some(id)=ready.pop_front(){result.push(id.clone());if let Some(deps)=self.outgoing.get(&id){for next in deps {let n=indegree.get_mut(next).unwrap();*n-=1;if *n==0{ready.push_back(next.clone())}}}}
        if result.len()!=indegree.len(){return Err("DEPENDENCY_CYCLE".into())}Ok(result)
    }
}
#[cfg(test)]mod tests{
 use super::*;
 fn item(n:usize)->GeometryInput{GeometryInput{object_id:format!("obj_{n}"),asset_id:format!("asset_{n}"),kind:"box".into(),dimensions:[20.,13.,8.],visible:true,profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive:None,topology_scope:None,operation_origin:None}}
 #[test]fn native_read_does_not_acknowledge_webview_geometry(){
  let mut e=GeometryEvaluator::new();let a=item(1);
  let mesh=e.native_mesh(&a).unwrap();assert!(!mesh.faces.is_empty());
  let delta=e.evaluate(&[a]).unwrap();
  assert_eq!(delta.changed.len(),1);
 }
 #[test]fn thousand_objects_transform_does_not_rebuild(){let mut e=GeometryEvaluator::new();let objects:Vec<_>=(0..1000).map(item).collect();let a=e.evaluate(&objects).unwrap();assert_eq!(a.changed.len(),1000);assert_eq!(a.built,1);assert_eq!(a.cache_hits,999);e.acknowledge(a.revision).unwrap();let b=e.evaluate(&objects).unwrap();assert_eq!(b.changed.len(),0);assert_eq!(b.built,0);assert_eq!(b.reused,1000);}
 #[test]fn modifying_one_asset_only_updates_one_object(){let mut e=GeometryEvaluator::new();let mut objects:Vec<_>=(0..1000).map(item).collect();let first=e.evaluate(&objects).unwrap();e.acknowledge(first.revision).unwrap();objects[42].dimensions[0]=31.;let b=e.evaluate(&objects).unwrap();assert_eq!(b.changed.len(),1);assert_eq!(b.changed[0].object_id,"obj_42");assert_eq!(b.built,1);}
 #[test]fn profile_change_rebuilds_only_profile_object(){
  let mut e=GeometryEvaluator::new();
  let mut objects=vec![item(0),GeometryInput{object_id:"profile".into(),asset_id:"pipe".into(),kind:"revolve".into(),dimensions:[24.,24.,60.],visible:true,profile:Some(vec![[12.,-30.],[12.,30.],[8.,30.],[8.,-30.]]),segments:Some(32),regions:None,bodies:None,sweep:None,primitive:None,topology_scope:None,operation_origin:None}];
  let init=e.evaluate(&objects).unwrap();assert_eq!(init.changed.len(),2);
  e.acknowledge(init.revision).unwrap();
  objects[1].segments=Some(64);
  let delta=e.evaluate(&objects).unwrap();assert_eq!(delta.changed.len(),1);assert_eq!(delta.changed[0].object_id,"profile");assert_eq!(delta.built,1);
  e.acknowledge(delta.revision).unwrap();let stable=e.evaluate(&objects).unwrap();assert_eq!(stable.changed.len(),0);
 }
 #[test]fn removal_and_visibility_are_deltas(){let mut e=GeometryEvaluator::new();let initial=e.evaluate(&[item(1),item(2)]).unwrap();e.acknowledge(initial.revision).unwrap();let x=e.evaluate(&[item(1)]).unwrap();assert_eq!(x.removed,vec!["obj_2"]);}
 #[test]fn abandoned_delta_is_redelivered_until_ack() {
  let mut e=GeometryEvaluator::new();let one=item(1);
  let lost=e.evaluate(&[one.clone()]).unwrap();assert_eq!(lost.changed.len(),1);
  let retry=e.evaluate(&[one.clone()]).unwrap();assert_eq!(retry.changed.len(),1);
  assert!(e.acknowledge(lost.revision).is_ok());
  // A late ACK is rejected after a newer ACK and cannot regress the client base.
  assert!(e.acknowledge(retry.revision).is_ok());
  assert!(e.acknowledge(lost.revision).is_err());
  assert_eq!(e.evaluate(&[one]).unwrap().reused,1);
 }
 #[test]fn stale_delta_with_other_object_edit_does_not_lose_mesh() {
  let mut e=GeometryEvaluator::new();let a=item(1);let mut b=item(2);
  let base=e.evaluate(&[a.clone(),b.clone()]).unwrap();e.acknowledge(base.revision).unwrap();
  let mut changed_a=a.clone();changed_a.dimensions[0]=25.;
  let abandoned=e.evaluate(&[changed_a.clone(),b.clone()]).unwrap();
  assert_eq!(abandoned.changed.len(),1);
  b.dimensions[1]=18.;
  let retry=e.evaluate(&[changed_a,b]).unwrap();
  assert_eq!(retry.changed.len(),2);
  e.acknowledge(retry.revision).unwrap();
  assert!(e.acknowledge(abandoned.revision).is_err());
 }
 #[test]fn deletion_undo_and_stale_deletion_are_delivery_safe() {
  let mut evaluator=GeometryEvaluator::new();let a=item(1);let b=item(2);
  let initial=evaluator.evaluate(&[a.clone(),b.clone()]).unwrap();evaluator.acknowledge(initial.revision).unwrap();
  let ignored_deletion=evaluator.evaluate(&[a.clone()]).unwrap();
  assert_eq!(ignored_deletion.removed,vec!["obj_2"]);
  let redelete=evaluator.evaluate(&[a.clone()]).unwrap();
  assert_eq!(redelete.removed,vec!["obj_2"]);
  evaluator.acknowledge(redelete.revision).unwrap();
  let restored=evaluator.evaluate(&[a,b]).unwrap();
  assert_eq!(restored.changed.len(),1);
  assert_eq!(restored.changed[0].object_id,"obj_2");
 }
 #[test]fn bounded_cache_evicts_old_mesh_and_new_document_clears() {
  let mut e=GeometryEvaluator::new();e.set_content_limit_bytes(20000);
  let mut obj=item(1);
  for i in 0..500 {obj.dimensions[0]=20.+i as f64;let d=e.evaluate(&[obj.clone()]).unwrap();e.acknowledge(d.revision).unwrap();}
  assert!(e.cached_content_bytes()<=20000);
  assert!(e.cached_content_count()<500);
  e.invalidate_all();assert_eq!(e.cached_content_bytes(),0);assert_eq!(e.cached_content_count(),0);
  assert_eq!(e.evaluate(&[obj]).unwrap().changed.len(),1);
 }
 #[test]fn dag_propagates_and_rejects_cycle(){let mut dag=DependencyDag::default();dag.link("A","B").unwrap();dag.link("B","C").unwrap();assert_eq!(dag.affected_by("A").len(),3);assert!(dag.link("C","A").is_err());assert_eq!(dag.topo_order().unwrap(),vec!["A","B","C"]);}
}

#[cfg(test)]mod body_set_tests {
 use super::*;
 use crate::body_set::{BodyRecord,BodySet};
 use crate::provider_registry::GeometrySource;
 fn body(id:&str,dx:f64)->BodyRecord {
  BodyRecord{body_uid:id.into(),name:id.into(),geometry:GeometrySource{kind:"box".into(),dimensions:[10.,10.,10.],asset_id:None,profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive:None},position:[dx,0.,0.],visible:true,material_bindings:vec![]}
 }
 fn input()->GeometryInput{
  let set=BodySet::new(vec![body("shell",0.),body("cap",35.)]).unwrap();
  GeometryInput{object_id:"assembly".into(),asset_id:"assembly_asset".into(),kind:"body_set".into(),dimensions:set.bounds(),visible:true,profile:None,segments:None,regions:None,bodies:Some(set),sweep:None,primitive:None,topology_scope:None,operation_origin:None}
 }
 #[test]fn composite_render_preserves_distinct_mesh_surfaces(){
  let mesh=build_primitive(&input()).unwrap();
  assert_eq!(mesh.faces.len(),24);
  let x:Vec<f64>=mesh.vertices.iter().map(|v|v.x).collect();
  assert!(x.iter().any(|v|*v<0.));assert!(x.iter().any(|v|*v>30.));
  assert_eq!(mesh.audit().invalid_indices,0);
 }
 #[test]fn only_modified_assembly_rebuilds(){
  let mut eval=GeometryEvaluator::new();let mut a=input();let mut b=input();b.object_id="unchanged".into();
  let first=eval.evaluate(&[a.clone(),b.clone()]).unwrap();assert_eq!(first.built,1);assert_eq!(first.changed.len(),2);
  eval.acknowledge(first.revision).unwrap();
  a.bodies.as_mut().unwrap().bodies[1].position[0]+=5.;
  let second=eval.evaluate(&[a,b]).unwrap();assert_eq!(second.built,1);assert_eq!(second.changed.len(),1);assert_eq!(second.changed[0].object_id,"assembly");
 }
}

#[cfg(test)]
mod evaluated_topology_delivery_tests {
    use super::*;
    use crate::semantic_topology::OwnedTopologyScope;
    fn box_input()->GeometryInput {
        GeometryInput{primitive:None,object_id:"obj_0001".into(),asset_id:"asset_1".into(),
          kind:"box".into(),dimensions:[10.,15.,20.],visible:true,profile:None,
          segments:None,regions:None,bodies:None,sweep:None,
          topology_scope:Some(OwnedTopologyScope{body_uid:"obj_0001".into(),
            construction_uid:"primitive".into(),instance_uid:Some("obj_0001".into())}),operation_origin:None}
    }
    #[test] fn evaluator_carries_analytic_topology_across_ack_resize_and_undo(){
        let mut evaluator=GeometryEvaluator::new();let before=box_input();
        let a=evaluator.evaluate(&[before.clone()]).unwrap();
        let uid=a.changed[0].topology.features[0].uid.clone();
        assert_eq!(a.changed[0].topology.status,"RESOLVED");
        evaluator.acknowledge(a.revision).unwrap();
        let mut resized=before.clone();resized.dimensions[0]=55.;
        let b=evaluator.evaluate(&[resized]).unwrap();
        assert_eq!(b.changed[0].topology.features[0].uid,uid);
        evaluator.acknowledge(b.revision).unwrap();
        let c=evaluator.evaluate(&[before]).unwrap();
        assert_eq!(c.changed[0].topology.features[0].uid,uid);
    }
    #[test] fn authored_topology_is_independent_of_shared_mesh_cache(){
        let mut evaluator=GeometryEvaluator::new();let a=box_input();
        let mut b=a.clone();b.object_id="obj_0002".into();
        b.topology_scope=Some(OwnedTopologyScope{body_uid:"obj_0002".into(),
          construction_uid:"primitive".into(),instance_uid:Some("obj_0002".into())});
        let batch=evaluator.evaluate(&[a,b]).unwrap();
        assert_eq!(batch.built,1);assert_eq!(batch.cache_hits,1);
        assert_ne!(batch.changed[0].topology.features[0].uid,batch.changed[1].topology.features[0].uid);
    }
    #[test] fn single_body_construction_is_resolved_but_multi_body_is_not(){
        use crate::body_set::{BodyRecord,BodySet};
        use crate::provider_registry::GeometrySource;
        let mut input=box_input();
        let primitive=|uid:&str|BodyRecord{body_uid:uid.into(),name:uid.into(),
          geometry:GeometrySource{kind:"box".into(),dimensions:[20.,12.,7.],asset_id:None,
            profile:None,segments:None,regions:None,bodies:None,sweep:None,primitive:None},
          position:[0.;3],visible:true,material_bindings:vec![]};
        let single=BodySet::new(vec![primitive("port_0001")]).unwrap();
        input.kind="body_set".into();input.dimensions=single.bounds();input.bodies=Some(single);
        assert_eq!(input.topology_snapshot().unwrap().features.len(),18);
        input.bodies=Some(BodySet::new(vec![primitive("a"),primitive("b")]).unwrap());
        assert_eq!(input.topology_snapshot().unwrap().status,"UNRESOLVED_TOPOLOGY");
    }
}

#[cfg(test)]
mod topology_provenance_ack_tests {
    use super::*;
    use crate::semantic_topology::OwnedTopologyScope;
    fn input(node:&str)->GeometryInput {
        GeometryInput{object_id:"obj".into(),asset_id:"asset".into(),kind:"box".into(),
          dimensions:[10.,10.,10.],visible:true,profile:None,segments:None,regions:None,
          bodies:None,sweep:None,primitive:None,
          topology_scope:Some(OwnedTopologyScope{body_uid:"obj".into(),construction_uid:node.into(),instance_uid:Some("obj".into())}),operation_origin:None}
    }
    #[test] fn rejected_or_unacked_geometry_cannot_change_topology_lineage(){
        let mut e=GeometryEvaluator::new();let original=input("primitive");
        let initial=e.evaluate(&[original.clone()]).unwrap();
        assert_eq!(initial.changed[0].topology.provenance.as_ref().unwrap().status,"INITIAL");
        let mut resized=original.clone();resized.dimensions[0]=40.;
        // Prior unacknowledged evaluation must NOT become a previous scope.
        let abandoned=e.evaluate(&[resized.clone()]).unwrap();
        assert_eq!(abandoned.changed[0].topology.provenance.as_ref().unwrap().status,"INITIAL");
        e.acknowledge(initial.revision).unwrap();
        let accepted=e.evaluate(&[resized]).unwrap();
        let lineage=accepted.changed[0].topology.provenance.as_ref().unwrap();
        assert_eq!(lineage.status,"TRACKED");assert_eq!(lineage.retained.len(),18);
        e.acknowledge(accepted.revision).unwrap();
        assert!(e.acknowledge(abandoned.revision).is_err());
    }
    #[test] fn graph_replacement_and_undo_require_explicit_source_transition(){
        let mut e=GeometryEvaluator::new();
        let before=input("node-a");let start=e.evaluate(&[before.clone()]).unwrap();
        e.acknowledge(start.revision).unwrap();
        let replaced=input("node-b");let b=e.evaluate(&[replaced]).unwrap();
        let lineage=b.changed[0].topology.provenance.as_ref().unwrap();
        assert_eq!(lineage.status,"REPLACED_SOURCE");assert_eq!(lineage.no_longer_published.len(),18);
        e.acknowledge(b.revision).unwrap();
        let undo=e.evaluate(&[before]).unwrap();
        assert_eq!(undo.changed[0].topology.provenance.as_ref().unwrap().status,"REPLACED_SOURCE");
    }
    #[test] fn hidden_and_removed_are_publication_exits_not_permanent_retirements(){
        let mut e=GeometryEvaluator::new();let before=input("node-a");
        let a=e.evaluate(&[before.clone()]).unwrap();e.acknowledge(a.revision).unwrap();
        let mut hidden=before.clone();hidden.visible=false;
        let gone=e.evaluate(&[hidden]).unwrap();
        assert_eq!(gone.removed,vec!["obj"]);
        assert_eq!(gone.topology_exits[0].status,"NO_LONGER_PUBLISHED");
        assert_eq!(gone.topology_exits[0].previous_feature_uids.len(),18);
        // A speculative hide is not a confirmed exit.
        let recovered=e.evaluate(&[before.clone()]).unwrap();
        assert_eq!(recovered.changed.len(),0);
        assert!(recovered.topology_exits.is_empty());
        e.acknowledge(gone.revision).unwrap();
        let returned=e.evaluate(&[before]).unwrap();
        assert_eq!(returned.changed[0].topology.provenance.as_ref().unwrap().status,"INITIAL");
    }
    #[test] fn unsupported_operation_unresolved_and_cannot_rebind_old_features(){
        let mut e=GeometryEvaluator::new();let original=input("primitive");
        let a=e.evaluate(&[original.clone()]).unwrap();e.acknowledge(a.revision).unwrap();
        let mut changed=original;
        // Sweep must never inherit the Box's 18 authored edge/face IDs.
        changed.kind="sweep".into();
        // Exercise kernel lineage independently from availability of source sweep inputs.
        let unknown=crate::semantic_topology::evaluated_primitive_topology(
            changed.topology_scope.as_ref(),"sweep",[10.;3]).unwrap();
        let old=e.published_topology.get("obj").unwrap();
        let transition=crate::topology_provenance::classify_publication_lineage(Some(old),&unknown).unwrap();
        assert_eq!(transition.status,"UNRESOLVED_LINEAGE");
        assert_eq!(transition.unresolved_previous.len(),18);
        assert!(transition.retained.is_empty());
    }
    #[test] fn new_document_invalidation_does_not_inherit_old_feature_baseline(){
        let mut e=GeometryEvaluator::new();let a=e.evaluate(&[input("old")]).unwrap();
        e.acknowledge(a.revision).unwrap();e.invalidate_all();
        let b=e.evaluate(&[input("new")]).unwrap();
        assert_eq!(b.changed[0].topology.provenance.as_ref().unwrap().status,"INITIAL");
    }
}

#[cfg(test)]
mod authored_operation_origin_ack_tests {
    use super::*;
    use crate::operation_origin::{OperationOriginTrace,OriginNodeEvidence,ORIGIN_SCHEMA};
    fn origin(source:&str)->OperationOriginTrace {
        OperationOriginTrace{schema:ORIGIN_SCHEMA,status:"ORIGIN_EVIDENCE_ONLY",
            object_uid:"obj".into(),output_node_uid:"out".into(),profiles:Vec::new(),
            nodes:vec![OriginNodeEvidence{node_uid:"out".into(),
              operation_id:source.into(),effect:"UNKNOWN",source_node_uids:Vec::new()}]}
    }
    #[test]fn metadata_only_operation_change_republishes_without_mesh_rebuild(){
        let mut input=GeometryInput{object_id:"obj".into(),asset_id:"asset".into(),
            kind:"box".into(),dimensions:[10.,10.,10.],visible:true,profile:None,
            segments:None,regions:None,bodies:None,sweep:None,primitive:None,
            topology_scope:None,operation_origin:Some(origin("old_operation"))};
        let mut eval=GeometryEvaluator::new();
        let first=eval.evaluate(&[input.clone()]).unwrap();
        assert_eq!(first.changed[0].topology.operation_origin.as_ref().unwrap().nodes[0].operation_id,"old_operation");
        eval.acknowledge(first.revision).unwrap();
        let old_revision=input.asset_revision();
        let same_mesh=input.geometry_key();
        input.operation_origin=Some(origin("replacement_operation"));
        assert_ne!(input.asset_revision(),old_revision);
        assert_eq!(input.geometry_key(),same_mesh);
        let changed=eval.evaluate(&[input.clone()]).unwrap();
        assert_eq!(changed.built,0);
        assert_eq!(changed.cache_hits,1);
        assert_eq!(changed.changed[0].topology.operation_origin.as_ref().unwrap().nodes[0].operation_id,"replacement_operation");
        // An evaluation is only a candidate. A later, identical candidate can
        // still be ACKed after an earlier one; revisions are ordered, not
        // single-use delivery slots. Both carry the same authored evidence.
        let pending=eval.evaluate(&[input.clone()]).unwrap();
        assert_eq!(pending.changed.len(),1);
        assert!(pending.revision>changed.revision);
        eval.acknowledge(changed.revision).unwrap();
        let accepted=eval.evaluate(&[input.clone()]).unwrap();
        assert_eq!(accepted.changed.len(),0);
        eval.acknowledge(pending.revision).unwrap();
        assert!(eval.acknowledge(changed.revision).is_err());
        assert_eq!(eval.published.get("obj"),Some(&input.asset_revision()));
        assert_eq!(eval.published_topology.get("obj").unwrap()
            .operation_origin.as_ref().unwrap().nodes[0].operation_id,"replacement_operation");
        // A newer ACK invalidates every earlier candidate, even if its mesh
        // and operation evidence were identical to the acknowledged state.
        let latest=eval.evaluate(&[input.clone()]).unwrap();
        assert_eq!(latest.changed.len(),0);
        eval.acknowledge(latest.revision).unwrap();
        assert!(eval.acknowledge(accepted.revision).is_err());
        // Undo produces a changed source origin, not a fabricated edge rebind.
        input.operation_origin=Some(origin("old_operation"));
        let undone=eval.evaluate(&[input]).unwrap();
        assert_eq!(undone.changed[0].topology.operation_origin.as_ref().unwrap().nodes[0].operation_id,"old_operation");
        assert_eq!(undone.changed[0].topology.status,"UNRESOLVED_TOPOLOGY");
    }
    #[test]fn newer_metadata_ack_rejects_older_candidate_without_mesh_rebuild(){
        let mut input=GeometryInput{object_id:"obj".into(),asset_id:"asset".into(),
            kind:"box".into(),dimensions:[10.,10.,10.],visible:true,profile:None,
            segments:None,regions:None,bodies:None,sweep:None,primitive:None,
            topology_scope:None,operation_origin:Some(origin("first_operation"))};
        let mut eval=GeometryEvaluator::new();
        let initial=eval.evaluate(&[input.clone()]).unwrap();
        eval.acknowledge(initial.revision).unwrap();
        input.operation_origin=Some(origin("outdated_operation"));
        let outdated=eval.evaluate(&[input.clone()]).unwrap();
        assert_eq!(outdated.built,0);
        input.operation_origin=Some(origin("latest_operation"));
        let latest=eval.evaluate(&[input.clone()]).unwrap();
        assert!(latest.revision>outdated.revision);
        assert_eq!(latest.built,0);
        eval.acknowledge(latest.revision).unwrap();
        assert!(eval.acknowledge(outdated.revision).is_err());
        assert_eq!(eval.published_topology.get("obj").unwrap()
            .operation_origin.as_ref().unwrap().nodes[0].operation_id,"latest_operation");
        assert_eq!(eval.evaluate(&[input]).unwrap().changed.len(),0);
    }
}
