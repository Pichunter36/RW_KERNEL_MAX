//! R3 J1 interchange and GLB export: detached validation and explicit commit.
use super::*;
impl DocumentState {
    /// J1: export portable authoring state only; derived runtime fields are excluded.
    pub fn export_construction(&self,id:&str)->Result<serde_json::Value,String>{
        let object=self.objects().iter().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
        let graph=object.construction.as_ref().ok_or("CONSTRUCTION_NOT_SUPPORTED")?;
        let packet=rw_kernel::construction_interchange::ConstructionInterchange::new(&object.type_id,&object.provider_id,graph,&object.graph_parameter_values);
        // Export remains possible even if a provider was disabled: portability is data-first.
        let file=serde_json::to_value(packet).map_err(|_|"J1_EXPORT_SERIALIZE".to_string())?;
        if serde_json::to_vec(&file).map_err(|_|"J1_EXPORT_SERIALIZE".to_string())?.len()>4*1024*1024 {return Err("J1_FILE_TOO_LARGE".into())}
        Ok(file)
    }
    /// Validate a detached candidate in the same native evaluation/mesh path before commit.
    /// Failure never modifies Document Authority, revision or Undo.
    pub(super) fn import_construction(&mut self,id:&str,payload:serde_json::Value)->Result<(),String>{
        let source=self.objects().iter().find(|o|o.id==id).cloned().ok_or("OBJECT_NOT_FOUND")?;
        if source.construction.is_none(){return Err("CONSTRUCTION_NOT_SUPPORTED".into())}
        let ops=self.operations.read().map_err(|_|"OPERATION_REGISTRY_LOCK_POISONED")?;
        let packet=rw_kernel::construction_interchange::ConstructionInterchange::parse(payload,&ops,&source.type_id,&source.provider_id)?;
        let mut candidate=source.clone();candidate.construction=Some(packet.construction.clone());
        candidate.graph_parameter_values=packet.parameter_values.clone();
        let registry=self.registry.read().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED")?;
        let geometry=Self::object_geometry(&candidate,&registry,&ops)?.ok_or("J1_GEOMETRY_UNAVAILABLE")?;
        let input=rw_kernel::evaluation::GeometryInput{object_id:id.into(),asset_id:id.into(),kind:geometry.kind,
            dimensions:geometry.dimensions,visible:true,profile:geometry.profile,segments:geometry.segments,
            regions:geometry.regions,bodies:geometry.bodies,sweep:geometry.sweep,primitive:geometry.primitive,topology_scope:None,operation_origin:None};
        let _mesh=rw_kernel::evaluation::build_primitive(&input)?;
        drop(registry);drop(ops);
        let revision=self.data.document.revision+1;
        let target=self.data.document.objects.iter_mut().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
        target.construction=Some(packet.construction);target.graph_parameter_values=packet.parameter_values;
        if let Some(o)=target.payload.as_object_mut(){o.insert("assetId".into(),serde_json::json!(format!("asset_j1_{}_{}",id,revision)));}
        self.data.document.revision=revision;
        Ok(())
    }
    /// Native GLB transport; uses the authoritative evaluated geometry, not cached viewport delta.
    /// BodySet retains distinct mesh nodes and per-body local translations.
    pub fn export_glb(&self,id:&str)->Result<Vec<u8>,String>{
        let object=self.objects().iter().find(|o|o.id==id).ok_or("OBJECT_NOT_FOUND")?;
        if object.extensions.contains_key(super::material_geometry::KEY){return Err("MG_GLB_TRANSPORT_REQUIRED".into())}
        if object.construction.is_none(){return Err("CONSTRUCTION_NOT_SUPPORTED".into())}
        let ops=self.operations.read().map_err(|_|"OPERATION_REGISTRY_LOCK_POISONED")?;
        let registry=self.registry.read().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED")?;
        let geometry=Self::object_geometry(object,&registry,&ops)?.ok_or("J1_GEOMETRY_UNAVAILABLE")?;
        use rw_kernel::glb_export::{GlbPart,encode_glb};
        let mut parts=vec![];
        if let Some(set)=geometry.bodies {
            set.validate()?;
            for body in set.bodies.into_iter().filter(|b|b.visible){
                let g=body.geometry;
                if g.kind=="body_set"{return Err("NESTED_BODY_SET_REQUIRES_EXPLICIT_ADAPTER".into())}
                let input=rw_kernel::evaluation::GeometryInput{object_id:body.body_uid.clone(),asset_id:body.body_uid.clone(),kind:g.kind,
                    dimensions:g.dimensions,visible:true,profile:g.profile,segments:g.segments,regions:g.regions,bodies:None,sweep:g.sweep,primitive:g.primitive,topology_scope:None,operation_origin:None};
                let mesh=rw_kernel::evaluation::build_primitive(&input)?;
                parts.push(GlbPart{name:body.body_uid,mesh,translation_mm:body.position});
            }
        }else{
            let input=rw_kernel::evaluation::GeometryInput{object_id:id.into(),asset_id:id.into(),kind:geometry.kind,
                dimensions:geometry.dimensions,visible:true,profile:geometry.profile,segments:geometry.segments,
                regions:geometry.regions,bodies:None,sweep:geometry.sweep,primitive:geometry.primitive,topology_scope:None,operation_origin:None};
            let mesh=rw_kernel::evaluation::build_primitive(&input)?;
            parts.push(GlbPart{name:object.name.clone(),mesh,translation_mm:[0.;3]});
        }
        encode_glb(&parts,&object.name)
    }
}
