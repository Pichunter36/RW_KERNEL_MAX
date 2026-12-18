//! R3 Snapshot projection: read-only editor view; preserves Document Authority.
use super::*;
impl DocumentState {
    fn build_snapshot_projection(&self)->CachedSnapshotProjection {
        let registry=self.registry.read().unwrap_or_else(|e|e.into_inner());
        let ops=self.operations.read().unwrap_or_else(|e|e.into_inner());
        let objects:Vec<serde_json::Value>=self.objects().iter().map(|object|{
            let mut view=serde_json::to_value(object).expect("valid object record");
            let props=view.as_object_mut().expect("object map");
            let source=registry.geometry(object);
            let binding_result=Self::object_geometry(object,&registry,&ops);
            let geometry_error=binding_result.as_ref().err().cloned();
            let provider_error=source.as_ref().err().cloned();
            let construction_error=if source.as_ref().ok().and_then(|v|v.as_ref()).is_some() {binding_result.as_ref().err().cloned()}else{None};
            let binding=binding_result.ok().flatten();
            let status=registry.status(object);
            props.insert("kind".into(),serde_json::json!(binding.as_ref().map(|g|g.kind.as_str()).unwrap_or(if registry.capabilities(object).iter().any(|cap|cap=="hierarchy"){"group"}else{"unavailable"})));
            props.insert("dimensions".into(),serde_json::json!(binding.as_ref().map(|g|g.dimensions)));
            props.insert("bodyCount".into(),serde_json::json!(binding.as_ref().and_then(|g|g.bodies.as_ref()).map(|s|s.bodies.len()).unwrap_or(0)));
            props.insert("bodies".into(),serde_json::json!(binding.as_ref().and_then(|g|g.bodies.as_ref()).map(|s|&s.bodies)));
            props.insert("geometryAsset".into(),serde_json::json!(binding.and_then(|g|g.asset_id)));
            props.insert("providerAvailable".into(),serde_json::json!(status=="available"));
            props.insert("providerStatus".into(),serde_json::json!(status));
            props.insert("providerError".into(),serde_json::json!(provider_error));
            props.insert("constructionError".into(),serde_json::json!(construction_error));
            props.insert("geometryError".into(),serde_json::json!(geometry_error));
            props.insert("capabilities".into(),serde_json::json!(registry.capabilities(object)));

            view
        }).collect();
        let object_nodes:Vec<serde_json::Value>=self.objects().iter().flat_map(|o|{
            if let Some(graph)=&o.construction{
                graph.nodes.iter().map(|node|{
                    let (name,enabled)=match ops.operation(&node.operation_id){Ok(desc)=>(desc.label.clone(),true),Err(e)=>(format!("{} · {}",node.operation_id,e),false)};
                    serde_json::json!({"id":format!("{}:{}",o.id,node.id),"name":name,"kind":"operation","parent":null,"enabled":enabled})
                }).collect()
            }else if let Err(error)=registry.geometry(o){vec![serde_json::json!({"id":format!("{}:missing",o.id),"name":format!("Provider {}: {} / {}",registry.status(o),o.provider_id,error),"kind":"missing","parent":null,"enabled":false})]}
            else{vec![]}
        }).collect();
        CachedSnapshotProjection {
            revision:self.data.document.revision,
            objects,
            object_nodes,
        }
    }
    // The existing editor_dispatch command returns a compact, revision-bound
    // selection update. It never contains cached objects or alternate authoring data.
    pub(super) fn selection_delta(&self)->serde_json::Value {
        serde_json::json!({"schema":"rw.kernel.max.selection-delta/0.1",
            "revision":self.data.document.revision,
            "selected":&self.data.selected,"selectedIds":&self.data.selected_ids,
            "canUndo":!self.undo.is_empty(),"canRedo":!self.redo.is_empty()})
    }
    fn snapshot(&self)->serde_json::Value{
        let started=std::time::Instant::now();
        let revision=self.data.document.revision;
        // The cache owns one immutable Arc projection; selection snapshots only
        // clone the pointer, not every per-object JSON Value in the projection.
        let cached={
            let mut cache=self.snapshot_cache.lock().unwrap_or_else(|poisoned|poisoned.into_inner());
            let hit=cache.projection.as_ref().filter(|entry|entry.revision==revision).cloned();
            if hit.is_some(){cache.hits+=1;}
            hit
        };
        let cache_hit=cached.is_some();
        let projection=if let Some(entry)=cached {entry} else {
            let entry=Arc::new(self.build_snapshot_projection());
            let mut cache=self.snapshot_cache.lock().unwrap_or_else(|poisoned|poisoned.into_inner());
            cache.projection=Some(Arc::clone(&entry));
            cache.builds+=1;
            entry
        };
        // Serialize a fresh response: an IPC caller never receives a reference
        // into the authoritative Document or the cached projection.
        let result=serde_json::json!({"schema":"rw.kernel.max.document/0.3","version":"0.3.15","revision":self.data.document.revision,
            "objects":&projection.objects,"objectNodes":&projection.object_nodes,"selected":self.data.selected,
            "selectedIds":self.data.selected_ids,"canUndo":!self.undo.is_empty(),"canRedo":!self.redo.is_empty()});
        if std::env::var_os("RW_KERNEL_PERF_TRACE").is_some(){eprintln!("[RW_PERF] document.snapshot objects={} nodes={} projection_cache={} elapsed_ms={:.3}",self.data.document.objects.len(),result["objectNodes"].as_array().map_or(0,Vec::len),if cache_hit {"HIT"} else {"BUILD"},started.elapsed().as_secs_f64()*1000.);}
        result
    }
    pub(super) fn snap(&self)->serde_json::Value {self.snapshot()}
    pub fn current_snapshot(&self)->serde_json::Value{self.snapshot()}
}
