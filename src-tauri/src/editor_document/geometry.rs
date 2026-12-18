//! R3 Geometry bridge: construction evaluation and preview inputs.
use super::*;

// II2-A: one inherited-visibility rule for evaluated geometry and native GPU.
// Missing parents or cycles are not permission to draw a detached child.
fn effective_geometry_visibility(objects:&[ObjectRecord])->std::collections::BTreeMap<String,bool>{
    use std::collections::{BTreeMap,BTreeSet};
    let by_id:BTreeMap<&str,&ObjectRecord>=objects.iter()
        .map(|o|(o.id.as_str(),o)).collect();
    let mut cached=BTreeMap::<String,bool>::new();
    for object in objects {
        let mut chain=Vec::new();
        let mut visiting=BTreeSet::new();
        let mut cursor=Some(object.id.as_str());
        let visible=loop {
            let Some(id)=cursor else {break true};
            if let Some(value)=cached.get(id){break *value;}
            if !visiting.insert(id.to_owned()){break false;}
            let Some(node)=by_id.get(id) else {break false};
            chain.push(id.to_owned());
            if !node.visible{break false;}
            cursor=node.parent.as_deref();
        };
        for id in chain {cached.insert(id,visible);}
    }
    cached
}

/// Only a single, directly published authored primitive qualifies for B2B2.
/// A modified/compound/unknown construction is explicitly unresolved: emitting
/// plausible IDs for the wrong construction would corrupt future CAD references.
fn authored_primitive_scope(object:&ObjectRecord,geometry:&GeometrySource)
 ->Option<rw_kernel::semantic_topology::OwnedTopologyScope>{
    use rw_kernel::operation_graph::{PRIMITIVE_BOX,PRIMITIVE_CYLINDER};
    let (effective_kind,body_is_unambiguous)=if geometry.kind=="body_set" {
        match geometry.bodies.as_ref() {
            Some(set) if set.bodies.len()==1&&set.bodies[0].visible&&
                set.bodies[0].position==[0.;3] =>(set.bodies[0].geometry.kind.as_str(),true),
            _=>("",false),
        }
    }else{(geometry.kind.as_str(),true)};
    if !body_is_unambiguous{return None}
    let operation_id=match (object.type_id.as_str(),effective_kind){
        (rw_kernel::providers::primitives::BOX,"box")=>PRIMITIVE_BOX,
        (rw_kernel::providers::primitives::CYLINDER,"cylinder")=>PRIMITIVE_CYLINDER,
        _=>return None,
    };
    let graph=object.construction.as_ref()?;
    if graph.nodes.len()!=2||graph.connections.len()!=1{return None}
    let source=graph.nodes.iter().find(|n|n.operation_id==operation_id)?;
    if source.id.is_empty()||graph.output_node.is_empty(){return None}
    let output=graph.nodes.iter().find(|n|n.id==graph.output_node)?;
    if output.operation_id!=rw_kernel::operation_graph::OUTPUT{return None}
    let connection=&graph.connections[0];
    if connection.from_node!=source.id||connection.to_node!=graph.output_node||
       connection.from_port!="geometry"{return None}
    Some(rw_kernel::semantic_topology::OwnedTopologyScope{
        body_uid:object.id.clone(),construction_uid:source.id.clone(),
        instance_uid:Some(object.id.clone()),
    })
}

impl DocumentState {
    /// Provider geometry plus optional typed construction. Missing operations do not alter stored data.
    pub(super) fn object_geometry(object:&ObjectRecord, registry:&ProviderRegistry, ops:&OperationRegistry)->Result<Option<GeometrySource>,String>{
        let base=match registry.geometry(object)?{Some(g)=>g,None=>return Ok(None)};
        let graph=match &object.construction{Some(g)=>g,None=>return Ok(Some(base))};
        let mut parameter_context=serde_json::Map::new();
        for param in &graph.interface_parameters {
            let value=rw_kernel::graph_parameters::effective_owned_value(graph,&object.graph_parameter_values,param)?;
            param.validate(&value)?;
            parameter_context.insert(param.uid.clone(),serde_json::json!({"value":value,"valueType":param.value_type,"unit":param.unit}));
        }
        let context=serde_json::json!({"geometry":base,"graphParameters":parameter_context});
        let resolved=rw_kernel::graph_parameters::resolve_graph(graph,&object.graph_parameter_values)?;
        let result=ops.evaluate(&resolved,&context)?;
        if result.type_id==BODY_SET_DATA {
            let set:rw_kernel::body_set::BodySet=serde_json::from_value(result.data).map_err(|e|format!("BODY_SET_OUTPUT_INVALID:{e}"))?;
            set.validate()?;
            return Ok(Some(GeometrySource{kind:"body_set".into(),dimensions:set.bounds(),asset_id:base.asset_id,profile:None,segments:None,regions:None,bodies:Some(set),sweep:None,primitive:None}))
        }
        if result.type_id!=GEOMETRY_DATA{return Err("CONSTRUCTION_OUTPUT_TYPE_MISMATCH".into())}
        let geometry=serde_json::from_value(result.data).map_err(|e|format!("CONSTRUCTION_OUTPUT_INVALID:{e}"))?;
        Ok(Some(geometry))
    }
    /// All objects get an input (including invisible placeholders for unavailable objects).
    /// Failed evaluations are returned as explicit per-object diagnostics, never dropped.
    pub fn geometry_inputs_with_diagnostics(&self)->(Vec<rw_kernel::evaluation::GeometryInput>,Vec<(String,String)>){
        let registry=self.registry.read().unwrap_or_else(|e|e.into_inner());
        let ops=self.operations.read().unwrap_or_else(|e|e.into_inner());
        let mut errors=Vec::new();
        let visibility=effective_geometry_visibility(self.objects());
        let inputs=self.objects().iter().map(|o|{
            let binding=match Self::object_geometry(o,&registry,&ops){
                Ok(binding)=>binding,
                Err(error)=>{errors.push((o.id.clone(),error));None}
            };
            // Authored operation-origin evidence is independent of mesh/cache
            // identity. Failure is diagnostic; never mint guessed CAD feature IDs.
            let operation_origin=o.construction.as_ref().and_then(|graph|{
                match rw_kernel::operation_origin::trace_operation_origin_with_values(&o.id,graph,&o.graph_parameter_values){
                    Ok(trace)=>Some(trace),
                    Err(code)=>{errors.push((o.id.clone(),code));None}
                }
            });
            rw_kernel::evaluation::GeometryInput{
                object_id:o.id.clone(),
                asset_id:binding.as_ref().and_then(|g|g.asset_id.clone()).unwrap_or_else(||o.id.clone()),
                kind:binding.as_ref().map(|g|g.kind.clone()).unwrap_or_else(||"group".into()),
                dimensions:binding.as_ref().map(|g|g.dimensions).unwrap_or([1.,1.,1.]),
                visible:visibility.get(&o.id).copied().unwrap_or(false)&&binding.is_some(),
                profile:binding.as_ref().and_then(|g|g.profile.clone()),
                segments:binding.as_ref().and_then(|g|g.segments),regions:binding.as_ref().and_then(|g|g.regions.clone()),bodies:binding.as_ref().and_then(|g|g.bodies.clone()),
                sweep:binding.as_ref().and_then(|g|g.sweep.clone()),
                primitive:binding.as_ref().and_then(|g|g.primitive.clone()),
                topology_scope:binding.as_ref().and_then(|g|authored_primitive_scope(o,g)),
                operation_origin,
            }
        }).collect();
        (inputs,errors)
    }
    pub fn geometry_inputs(&self)->Vec<rw_kernel::evaluation::GeometryInput>{
        self.geometry_inputs_with_diagnostics().0
    }
    /// For DIRECT / exact-pick callers, return the actual construction error instead
    /// of the generic DIRECT_OBJECT_NOT_VISIBLE used by the renderer fallback.
    pub fn geometry_input_for(&self,object_id:&str)->Result<rw_kernel::evaluation::GeometryInput,String>{
        let object=self.objects().iter().find(|o|o.id==object_id).ok_or("OBJECT_NOT_FOUND")?;
        let registry=self.registry.read().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED")?;
        let operations=self.operations.read().map_err(|_|"OPERATION_REGISTRY_LOCK_POISONED")?;
        let geometry=Self::object_geometry(object,&registry,&operations)?.ok_or("GEOMETRY_NOT_AVAILABLE")?;
        let topology_scope=authored_primitive_scope(object,&geometry);
        let operation_origin=object.construction.as_ref()
            .map(|g|rw_kernel::operation_origin::trace_operation_origin_with_values(&object.id,g,&object.graph_parameter_values)).transpose()?;
        Ok(rw_kernel::evaluation::GeometryInput{
            object_id:object.id.clone(),asset_id:geometry.asset_id.clone().unwrap_or(object.id.clone()),
            kind:geometry.kind.clone(),dimensions:geometry.dimensions,
            visible:effective_geometry_visibility(self.objects()).get(&object.id).copied().unwrap_or(false),
            profile:geometry.profile,segments:geometry.segments,regions:geometry.regions,
            bodies:geometry.bodies,sweep:geometry.sweep,primitive:geometry.primitive,
            topology_scope,operation_origin,
        })
    }
    /// Transaction-free preview for a single typed Graph Parameter. This method
    /// never mutates Document Authority, Undo/Redo, asset revision or provider cache.
    /// The caller must tag/reject stale asynchronous results on the client.
    pub fn preview_parameter_input(&self,object_id:&str,parameter_uid:&str,value:serde_json::Value)
      ->Result<rw_kernel::evaluation::GeometryInput,String>{
        let mut object=self.objects().iter().find(|o|o.id==object_id).cloned().ok_or("OBJECT_NOT_FOUND")?;
        let graph=object.construction.as_ref().ok_or("CONSTRUCTION_NOT_SUPPORTED")?;
        let descriptor=graph.interface_parameters.iter().find(|p|p.uid==parameter_uid).ok_or("GRAPH_PARAMETER_NOT_FOUND")?;
        if !descriptor.editable {return Err("PARAMETER_NOT_EDITABLE".into())}
        descriptor.validate(&value)?;
        let owner=descriptor.owner.clone();
        if let Some(owner)=owner {
          let graph=object.construction.as_mut().ok_or("CONSTRUCTION_NOT_SUPPORTED")?;
          let node=graph.nodes.iter_mut().find(|n|n.id==owner.node_id).ok_or("GRAPH_PARAMETER_OWNER_MISSING")?;
          node.parameters.as_object_mut().ok_or("GRAPH_NODE_PARAMETERS_INVALID")?.insert(owner.parameter_id,value);
        } else {object.graph_parameter_values.insert(parameter_uid.into(),value); }
        let registry=self.registry.read().map_err(|_|"PROVIDER_REGISTRY_LOCK_POISONED")?;
        let operations=self.operations.read().map_err(|_|"OPERATION_REGISTRY_LOCK_POISONED")?;
        let geom=Self::object_geometry(&object,&registry,&operations)?.ok_or("PREVIEW_GEOMETRY_UNAVAILABLE")?;
        let topology_scope=authored_primitive_scope(&object,&geom);
        let operation_origin=object.construction.as_ref()
            .map(|g|rw_kernel::operation_origin::trace_operation_origin_with_values(&object.id,g,&object.graph_parameter_values)).transpose()?;
        Ok(rw_kernel::evaluation::GeometryInput{
            object_id:object.id.clone(),asset_id:geom.asset_id.clone().unwrap_or(object.id.clone()),
            kind:geom.kind.clone(),dimensions:geom.dimensions,
            visible:effective_geometry_visibility(self.objects()).get(&object.id).copied().unwrap_or(false),
            profile:geom.profile.clone(),segments:geom.segments,regions:geom.regions.clone(),
            bodies:geom.bodies.clone(),sweep:geom.sweep.clone(),primitive:geom.primitive.clone(),
            topology_scope,operation_origin,
        })
    }
}

impl DocumentState {
    /// Read-only native Beauty capture. Geometry is resolved from the same
    /// canonical Document/Graph/Provider path as the editor viewport. World
    /// transforms use the shared Document command math, including pivots and
    /// parents, never a copied JavaScript transform implementation.
    pub fn native_beauty_inputs(&self)->Result<(u64,Vec<rw_kernel::native_beauty::RenderObjectInput>,Vec<rw_kernel::native_beauty::NativeRenderIssue>),String>{
        self.native_render_inputs(false)
    }
    /// Candidate-only capture: existing renderer still refuses MAS/GAS.
    pub(crate) fn native_material_geometry_inputs(&self)->Result<(u64,Vec<rw_kernel::native_beauty::RenderObjectInput>,Vec<rw_kernel::native_beauty::NativeRenderIssue>),String>{
        self.native_render_inputs(true)
    }
    fn native_render_inputs(&self,regional_candidate:bool)->Result<(u64,Vec<rw_kernel::native_beauty::RenderObjectInput>,Vec<rw_kernel::native_beauty::NativeRenderIssue>),String>{
        use rw_kernel::native_beauty::{RenderObjectInput,NativeRenderIssue};
        use std::collections::BTreeMap;
        let objects=self.objects();
        let lookup:BTreeMap<&str,usize>=objects.iter().enumerate().map(|(i,o)|(o.id.as_str(),i)).collect();
        if lookup.len()!=objects.len(){return Err("NATIVE_BEAUTY_DUPLICATE_OBJECT_UID".into())}
        // Iterative cached parent resolution: a deeply nested scene cannot
        // exhaust the stack. Reuse the Document command transform mathematics.
        fn world(
            id:&str,objects:&[ObjectRecord],lookup:&BTreeMap<&str,usize>,
            cache:&mut BTreeMap<String,[f64;16]>,
        )->Result<[f64;16],String>{
            let mut chain=Vec::new();
            let mut visiting=std::collections::BTreeSet::new();
            let mut cursor=Some(id);
            let mut base=[1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.];
            while let Some(current)=cursor{
                if let Some(cached)=cache.get(current){base=*cached;break;}
                if !visiting.insert(current.to_owned()){
                    return Err("NATIVE_BEAUTY_PARENT_CYCLE".into());
                }
                let index=*lookup.get(current).ok_or("NATIVE_BEAUTY_PARENT_MISSING")?;
                chain.push(index);
                cursor=objects[index].parent.as_deref();
            }
            for index in chain.into_iter().rev(){
                let obj=&objects[index];
                base=super::commands::mul4(&base,&super::commands::matrix_for(obj));
                cache.insert(obj.id.clone(),base);
            }
            Ok(base)
        }
        let (inputs,diagnostics)=self.geometry_inputs_with_diagnostics();
        let issues=diagnostics.into_iter().map(|(object_id,code)|NativeRenderIssue{object_id,code}).collect();
        let mut cache=BTreeMap::new();
        let mut result=Vec::with_capacity(inputs.len());
        for geometry in inputs {
            let object=&objects[*lookup.get(geometry.object_id.as_str()).ok_or("NATIVE_BEAUTY_OBJECT_MISSING")?];
            // Non-renderable placeholders and hidden nodes are deliberately
            // not included in BLAS/TLAS construction.
            if !geometry.visible{continue}
            // Legacy GPU transport has only object-level material owners and
            // no GAS stream. Never render an authored attachment as if absent.
            if !regional_candidate&&object.extensions.contains_key(super::material_geometry::KEY){return Err(format!("MG_GPU_TRANSPORT_REQUIRED:{}",object.id));}
            let world=world(&geometry.object_id,objects,&lookup,&mut cache)?;
            result.push(RenderObjectInput{geometry,world,display_color:object.display_color});
        }
        Ok((self.data.document.revision,result,issues))
    }
}

/// Transient GPU preview only. Does not edit DocumentState or history.
#[derive(Debug,Clone,serde::Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct NativeTransformPreview {
    pub id:String,
    pub position:[f64;3],
    pub rotation:[f64;3],
    pub scale:[f64;3],
}
impl DocumentState {
    pub fn preview_world_matrices(
        &self, overrides:&[NativeTransformPreview], instance_ids:&[String],
    )->Result<Vec<[f32;16]>,String> {
        use std::collections::{BTreeMap,BTreeSet};
        if overrides.len()>128{return Err("RC18_PREVIEW_TOO_MANY_TRANSFORMS".into());}
        let objects=self.objects();
        let indices:BTreeMap<&str,usize>=objects.iter().enumerate()
            .map(|(i,o)|(o.id.as_str(),i)).collect();
        let mut seen=BTreeSet::new();
        let mut local_overrides=BTreeMap::new();
        for item in overrides {
            if item.id.is_empty() || !seen.insert(item.id.as_str()){
                return Err("RC18_PREVIEW_DUPLICATE_OR_EMPTY_ID".into());
            }
            let ix=*indices.get(item.id.as_str()).ok_or("RC18_PREVIEW_OBJECT_NOT_FOUND")?;
            let mut o=objects.get(ix).ok_or("RC18_PREVIEW_OBJECT_NOT_FOUND")?.clone();
            if !item.position.iter().chain(item.rotation.iter()).chain(item.scale.iter())
                    .all(|n|n.is_finite()&&n.abs()<=1e8) ||
                item.scale.iter().any(|n|*n<0.0001) {
                return Err("RC18_PREVIEW_TRANSFORM_INVALID".into());
            }
            o.position=item.position;o.rotation=item.rotation;o.scale=item.scale;
            local_overrides.insert(ix,super::commands::matrix_for(&o));
        }
        // Use the SAME canonical parent/pivot transform math as normal editing.
        // Resolve each required world matrix iteratively (no recursion depth risk).
        let mut cache=BTreeMap::<String,[f64;16]>::new();
        let mut out=Vec::with_capacity(instance_ids.len());
        for id in instance_ids {
            let mut chain=Vec::new();let mut seen=BTreeSet::new();
            let mut cursor=Some(id.as_str());
            let mut base=[1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.];
            while let Some(now)=cursor {
                if let Some(existing)=cache.get(now){base=*existing;break;}
                if !seen.insert(now.to_owned()){return Err("RC18_PREVIEW_PARENT_CYCLE".into());}
                let ix=*indices.get(now).ok_or("RC18_PREVIEW_PARENT_MISSING")?;
                chain.push(ix);cursor=objects[ix].parent.as_deref();
            }
            for ix in chain.into_iter().rev(){
                let object=&objects[ix];
                let local=local_overrides.get(&ix).copied().unwrap_or_else(||super::commands::matrix_for(object));
                base=super::commands::mul4(&base,&local);
                cache.insert(object.id.clone(),base);
            }
            if !base.iter().all(|v|v.is_finite() && v.abs()<=f32::MAX as f64){
                return Err("RC18_PREVIEW_WORLD_INVALID".into());
            }
            out.push(base.map(|v|v as f32));
        }
        Ok(out)
    }
}
