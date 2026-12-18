//! Canonical DAG -> existing native planner -> immutable renderer packet.
//! No effect-specific material kinds, alternate CAS, or scene publication.
use super::*;
use rw_kernel_gpu::compiled_material_packet::{MaterialInstance,MaterialMap,PacketBudget,MAX_INSTANCES};
use rw_material_system::{material_graph::Document,material_ir::{self,Constant,RootRoute,PlanValue,Slot,renderer_poc::{self,ResourceProgram}}};
use std::collections::BTreeMap;
use rw_material_system::property_pipeline::{self,PreparedSource};
use rw_kernel_gpu::property_index_table::{self as indexed,IndexedPropertyTable};
use serde_json::Value;
const SURFACE_LANES:[&str;4]=["base_color","base_metalness","specular_roughness","coat_weight"];


/// Canonical graph owners have a single source of material values and rates.
/// The old Uniform array is materialized only for an explicitly requested
/// compatibility API. Profile-less owners are staged but not published as
/// canonical owners; they use the same already-admitted staging row.
pub struct AuthoredMaterialBatch {
    compatibility_uniforms: std::sync::OnceLock<Vec<[Option<Constant>;6]>>,
    packet: Option<BoundMaterialPacket>,
    properties: std::sync::Arc<IndexedPropertyTable>,
    staged_owners: std::sync::Arc<IndexedPropertyTable>,
}
fn uniform_constant(slot:usize,v:[f32;4])->Constant{
    match slot{0|5=>Constant::Color([v[0],v[1],v[2]]),4=>Constant::Normal([v[0],v[1],v[2]]),_=>Constant::Float(v[0])}
}
/// A checked, transient appearance projection. F/D occupancy and U values
/// come from the same semantic owner, never from an independent V8 packet.
fn canonical_owner_appearance(table:&IndexedPropertyTable,owner:usize)->Result<([Option<Constant>;6],[bool;6])>{
    match stage(table.legacy_sources(owner))?{Some(sources)=>project_owner_appearance(sources),None=>Ok(([None;6],[false;6]))}
}
fn project_owner_appearance(sources:[indexed::Source;6])->Result<([Option<Constant>;6],[bool;6])>{
    let mut values=[None;6];let mut spatial=[false;6];
    for (slot,source) in sources.into_iter().enumerate(){match source{
            indexed::Source::Uniform(v)=>values[slot]=Some(uniform_constant(slot,v)),
            indexed::Source::Fixed(_)|indexed::Source::Dynamic(_)=>spatial[slot]=true,
            indexed::Source::Context(_)=>return Err(CompilerError::Invalid("RW_TX_PROPERTY_TARGET_UNSUPPORTED")),
    }}
    Ok((values,spatial))
}
impl AuthoredMaterialBatch {
    pub fn uniforms(&self)->&[[Option<Constant>;6]]{
        // Every row was admitted before batch construction. The immutable
        // table cannot change under this compatibility accessor.
        self.compatibility_uniforms.get_or_init(||(0..self.staged_owners.owner_count()).map(|i|canonical_owner_appearance(&self.staged_owners,i).expect("admitted authored owner").0).collect())
    }
    pub fn packet(&self)->Option<&BoundMaterialPacket>{self.packet.as_ref()}
    pub fn property_table(&self)->&IndexedPropertyTable{&self.properties}
    pub fn owner_appearance(&self,owner:usize)->Result<([Option<Constant>;6],[bool;6])>{
        if self.staged_owners.binding(owner,0).is_none(){return Err(CompilerError::Invalid("RW_TX_PROPERTY_OWNER_PARITY"));}
        canonical_owner_appearance(&self.staged_owners,owner)
    }
    pub fn into_packet(self)->Option<BoundMaterialPacket>{self.packet}
    pub fn into_parts(self)->(Vec<[Option<Constant>;6]>,Option<BoundMaterialPacket>){let values=self.uniforms().to_vec();(values,self.packet)}
}
impl TextureCompilerService {
    /// Share the existing bounded incremental FieldCache, not a second cache.
    /// Caller reserves the cache across all retained leases and compilation.
    pub fn composition_cache_reserve(&self)->Result<u64>{Ok(self.material_fields_cache.lock().map_err(|_|CompilerError::Poisoned)?.limit())}
    pub fn admit_composition_plan(&self,plan:&rw_texture_engine::Plan,budget:u64,mut cancel:impl FnMut()->bool)->Result<rw_texture_engine::AdmittedFields>{
        check(&mut cancel)?;let mut cache=self.material_fields_cache.lock().map_err(|_|CompilerError::Poisoned)?;
        rw_texture_engine::evaluate_admitted_fields_cached(plan,&mut cache,budget,&mut cancel).map_err(|e|if e.code=="PT_CANCELLED"{CompilerError::Cancelled}else{CompilerError::Generator(e)})
    }
    /// Compile the material instances requested by actual owner order. One
    /// generic plan per material, exact shared programs, and a single mixed
    /// packet. No fallback to missing uniforms or postfilter flattening. This
    /// adapter is shared by single-owner preview and multi-owner scene admission.
    pub fn compile_authored_materials(&self,doc:&Document,owners:&[Option<&str>],sources:&BTreeMap<String,material_ir::Source<'_>>,profile:QualityProfile,
        pixel_budget:u64,budget:PacketBudget,cancel:impl FnMut()->bool)->Result<AuthoredMaterialBatch>{
        self.compile_authored_surfaces(doc,owners,sources,&BTreeMap::new(),profile,pixel_budget,budget,cancel)
    }
    /// Ordinary Host passes the sparse effective Surface definition for each
    /// graph owner. Internal POC fixtures may omit it; no alternate authoring
    /// schema is accepted here. All canonical owners enter the same preparation.
    pub fn compile_authored_surfaces(&self,doc:&Document,owners:&[Option<&str>],sources:&BTreeMap<String,material_ir::Source<'_>>,surfaces:&BTreeMap<String,Value>,profile:QualityProfile,
        pixel_budget:u64,budget:PacketBudget,cancel:impl FnMut()->bool)->Result<AuthoredMaterialBatch>{
        self.compile_authored_surfaces_with_roots(doc,owners,sources,surfaces,&BTreeMap::new(),profile,pixel_budget,budget,cancel)
    }
    pub fn compile_authored_surfaces_with_roots(&self,doc:&Document,owners:&[Option<&str>],sources:&BTreeMap<String,material_ir::Source<'_>>,surfaces:&BTreeMap<String,Value>,
        named:&BTreeMap<String,BTreeMap<String,rw_material_system::material_graph::Endpoint>>,profile:QualityProfile,pixel_budget:u64,budget:PacketBudget,cancel:impl FnMut()->bool)->Result<AuthoredMaterialBatch>{
        self.compile_authored_surfaces_with_physical_roots(doc,owners,sources,surfaces,named,&BTreeMap::new(),profile,pixel_budget,budget,cancel)
    }
    /// Explicit physical range sidecar; no untyped promotion of normalized maps.
    pub fn compile_authored_surfaces_with_physical_roots(&self,doc:&Document,owners:&[Option<&str>],sources:&BTreeMap<String,material_ir::Source<'_>>,surfaces:&BTreeMap<String,Value>,
        named:&BTreeMap<String,BTreeMap<String,rw_material_system::material_graph::Endpoint>>,ranges:&BTreeMap<String,BTreeMap<String,PhysicalRange>>,profile:QualityProfile,pixel_budget:u64,budget:PacketBudget,mut cancel:impl FnMut()->bool)->Result<AuthoredMaterialBatch>{
        if ranges.iter().any(|(id,rs)|named.get(id).is_none_or(|ns|rs.keys().any(|key|!ns.contains_key(key)))){return Err(CompilerError::Invalid("RW_TX_PHYSICAL_BINDING_PARITY"));}
        check(&mut cancel)?;
        if named.keys().any(|id|!surfaces.contains_key(id)||!owners.contains(&Some(id.as_str()))){return Err(CompilerError::Invalid("RW_TX_PROPERTY_OWNER_PARITY"));}
        if owners.is_empty()||owners.len()>MAX_INSTANCES||!matches!(profile,QualityProfile::High|QualityProfile::Balanced){return Err(CompilerError::Invalid("RW_TX_AUTHORED_MATERIAL_BUDGET"));}
        doc.validate().map_err(CompilerError::MaterialIr)?;
        let (plans,bindings)=seal_authored_owners(doc,owners,sources,named,&mut cancel)?;
        let default_profile=rw_material_system::material_definition::empty_surface();
        let inputs=plans.iter().map(|(&id,plan)|(id,SemanticSurfaceInput{
            profile:surfaces.get(id).unwrap_or(&default_profile),plan,bindings:&bindings[id],
        })).collect();
        let bank=self.prepare_property_resources_impl(owners,&inputs,sources,ranges,profile,pixel_budget,budget,true,None,&mut cancel)?;
        let batch=bank.into_authored_batch(owners,surfaces,budget,&mut cancel)?;
        check(&mut cancel)?;Ok(batch)
    }
}

/// Shared sealing path for ordinary and private contextual native authoring.
fn seal_authored_owners<'a>(doc:&Document,owners:&[Option<&'a str>],sources:&BTreeMap<String,material_ir::Source<'_>>,
    named:&BTreeMap<String,BTreeMap<String,rw_material_system::material_graph::Endpoint>>,mut cancel:impl FnMut()->bool)
    ->Result<(BTreeMap<&'a str,material_ir::ExecutionPlan>,BTreeMap<&'a str,BTreeMap<String,String>>)> {
    let mut plans=BTreeMap::new();let mut bindings=BTreeMap::new();let empty=BTreeMap::new();
    for &owner in owners{check(&mut cancel)?;if let Some(id)=owner{if !plans.contains_key(id){
        let extra=named.get(id).unwrap_or(&empty);
        plans.insert(id,doc.plan_instance_with_roots(id,extra,sources,&mut cancel).map_err(CompilerError::MaterialIr)?);
        bindings.insert(id,SURFACE_LANES.into_iter().map(|k|(k.to_owned(),k.to_owned())).chain(extra.keys().map(|k|(k.clone(),rw_material_system::material_graph::named_property_root(k)))).collect());
    }}}
    Ok((plans,bindings))
}
impl TextureCompilerService {
    /// Native in-memory authoring ingress. The same sealed owner roots and
    /// UMP implementation as ordinary graph compilation, but no six-slot
    /// projection or context-free packet. Caller owns exact source admission.
    pub fn prepare_regional_authored_surfaces<'a>(&self,doc:&Document,scene:&'a rw_kernel_gpu::regional_material::RegionalScenePlan,
        sources:&BTreeMap<String,material_ir::Source<'_>>,surfaces:&BTreeMap<String,Value>,
        named:&BTreeMap<String,BTreeMap<String,rw_material_system::material_graph::Endpoint>>,
        ranges:&BTreeMap<String,BTreeMap<String,PhysicalRange>>,profile:QualityProfile,pixel_budget:u64,budget:PacketBudget,
        mut cancel:impl FnMut()->bool)->Result<PreparedRegionalResources<'a>>{
        check(&mut cancel)?;doc.validate().map_err(CompilerError::MaterialIr)?;
        let owners=scene.owners().iter().map(|o|o.as_deref()).collect::<Vec<_>>();
        if owners.is_empty()||owners.len()>MAX_INSTANCES||owners.iter().flatten().any(|id|!surfaces.contains_key(*id))||
            named.keys().any(|id|!surfaces.contains_key(id)||!owners.contains(&Some(id.as_str())))||
            ranges.iter().any(|(id,rs)|named.get(id).is_none_or(|ns|rs.keys().any(|key|!ns.contains_key(key)))){
            return Err(CompilerError::Invalid("RW_TX_PROPERTY_OWNER_PARITY"));
        }
        let(plans,bindings)=seal_authored_owners(doc,&owners,sources,named,&mut cancel)?;
        let inputs=plans.iter().map(|(&id,plan)|(id,SemanticSurfaceInput{profile:&surfaces[id],plan,bindings:&bindings[id]})).collect();
        self.prepare_regional_property_resources(scene,&inputs,sources,ranges,profile,pixel_budget,budget,true,&mut cancel)
    }
}
fn intern_program(programs:&mut Vec<ResourceProgram>,plan:&material_ir::ExecutionPlan,root:&str,semantic:u32,selectors:Option<&[material_ir::GeometrySelector]>,mut cancel:impl FnMut()->bool)->Result<u32>{
    let program=if !plan.geometry_demands(root).map_err(preparation_error)?.is_empty(){
        ResourceProgram::Geometry(renderer_poc::lower_geometry_root(plan,root,selectors.ok_or(CompilerError::Invalid("MAT_GPU_CONTEXT_TRANSPORT_PENDING"))?,&mut cancel).map_err(preparation_error)?)
    }else{ResourceProgram::Texture(renderer_poc::lower_root(plan,root,&mut cancel).map_err(preparation_error)?)};
    intern_property_program(programs,program,semantic)
}
fn intern_property_program(programs:&mut Vec<ResourceProgram>,program:ResourceProgram,semantic:u32)->Result<u32>{
    let kind=program.instructions().last().map(|i|i.meta()[1]);
    if kind.is_none()||kind!=indexed::program_kind(semantic as usize){return Err(CompilerError::Invalid("RW_TX_PROPERTY_PROGRAM_TYPE"));}
    intern_lowered_program(programs,program)
}
fn intern_lowered_program(programs:&mut Vec<ResourceProgram>,program:ResourceProgram)->Result<u32>{
    if let Some(i)=programs.iter().position(|v|v==&program){return Ok(i as u32);}
    if programs.len()>=renderer_poc::MAX_PROGRAMS{return Err(CompilerError::Invalid("RW_TX_DYNAMIC_PROGRAM_LIMIT"));}
    let i=programs.len();programs.push(program);Ok(i as u32)
}

/// Exact deduplication and one aggregate budget shared by fixed and VM images.
fn insert_fixed(images:&mut Vec<CompiledTextureArtifact>,artifact:CompiledTextureArtifact,budget:PacketBudget,tight:&mut u64,copy:&mut u64)->Result<u32>{
    crate::intern_prepared_artifact(images,artifact,budget,tight,copy).map_err(|e|CompilerError::Invalid(match e{
        "RW_TX_SCENE_ARTIFACT_CONFLICT"=>"RW_TX_FIXED_ARTIFACT_CONFLICT",
        "RW_TX_SCENE_IMAGE_COUNT"=>"RW_TX_FIXED_IMAGE_LIMIT",
        "RW_TX_SCENE_TOTAL_BUDGET"=>"RW_TX_FIXED_PACKET_BUDGET",
        other=>other,
    }))
}

/// Target-neutral compilation input. The trusted Host supplies one sealed DAG
/// and explicit canonical semantic-to-root bindings; no persistent schema.
pub struct SemanticSurfaceInput<'a>{
    pub profile:&'a Value,
    pub plan:&'a material_ir::ExecutionPlan,
    pub bindings:&'a BTreeMap<String,String>,
}
/// Exact indexed resource bank before target admission. The current renderer
/// still requires six-slot projection parity; this type cannot become an FFI
/// packet directly. It shares the existing artifact CAS and VM compiler.
pub struct PreparedPropertyResources{
    table:IndexedPropertyTable,
    images:Vec<CompiledTextureArtifact>,
    programs:Option<renderer_poc::OwnerTable>,
    program_source_images:Vec<u32>,
    gas:Option<rw_kernel_gpu::gas_transport::GasBank>,
}
/// A context-bearing resource bank deliberately has no ordinary packet adapter.
/// Its exact scene remains borrowed; no stale scene/owner order can be swapped.
pub struct PreparedRegionalResources<'a>{resources:PreparedPropertyResources,scene:&'a rw_kernel_gpu::regional_material::RegionalScenePlan,budget:PacketBudget}
impl<'a> PreparedRegionalResources<'a>{
    pub fn table(&self)->&IndexedPropertyTable{&self.resources.table}
    /// Compatibility carrier only; the contextual snapshot independently admits
    /// every canonical owner, including explicit World frame directions.
    pub fn owner_appearance(&self,owner:usize)->Result<([Option<Constant>;6],[bool;6])>{
        let mut sources=[indexed::Source::Uniform([0.;4]);6];
        for (slot,id) in indexed::LEGACY_LANES.into_iter().enumerate(){sources[slot]=self.table().binding(owner,id).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_OWNER_PARITY"))?.source;}
        project_owner_appearance(sources)
    }
    pub fn images(&self)->&[CompiledTextureArtifact]{&self.resources.images}
    pub fn programs(&self)->Option<&renderer_poc::OwnerTable>{self.resources.programs.as_ref()}
    pub fn program_source_images(&self)->&[u32]{&self.resources.program_source_images}
    pub fn gas(&self)->&rw_kernel_gpu::gas_transport::GasBank{self.resources.gas.as_ref().expect("admitted regional GAS bank")}
    pub fn scene(&self)->&rw_kernel_gpu::regional_material::RegionalScenePlan{self.scene}
    /// Candidate callback carries the exact scene with the same UMP packet.
    /// No raw pointers may survive the call; no ordinary renderer export.
    pub fn with_candidate_request<T>(&self,call:impl FnOnce(&rw_kernel_gpu::compiled_material_packet::MaterialPacketRequest,&[u32],&rw_kernel_gpu::regional_material::RegionalScenePlan)->T)->Result<T>{
        self.with_pinned_candidate_request(|request,gas,scene|call(request,gas.words(),scene))
    }
    /// Trusted synchronous Host handoff: scene revision and semantic identity
    /// remain available alongside the exact packet and original scene.
    pub fn with_pinned_candidate_request<T>(&self,call:impl FnOnce(&rw_kernel_gpu::compiled_material_packet::MaterialPacketRequest,&rw_kernel_gpu::gas_transport::GasBank,&rw_kernel_gpu::regional_material::RegionalScenePlan)->T)->Result<T>{
        use rw_kernel_gpu::{material_execution as exec,compiled_material_packet::ContextMaterialPacket};
        let p=self.programs().ok_or(CompilerError::Invalid("MAT_GAS_DEMAND_MISSING"))?;
        let records=p.instructions().iter().map(|v|exec::Instruction{meta:*v.meta(),bits:*v.bits()}).collect::<Vec<_>>();
        let spans=p.spans().iter().map(|v|exec::Span{first:v.first,count:v.count}).collect::<Vec<_>>();
        let packet=stage(ContextMaterialPacket::new(self.images(),self.table(),&records,&spans,self.program_source_images(),self.budget))?;
        Ok(packet.with_candidate_request(|request|call(request,self.gas(),self.scene)))
    }
}
impl PreparedPropertyResources{
    pub fn table(&self)->&IndexedPropertyTable{&self.table}
    pub fn images(&self)->&[CompiledTextureArtifact]{&self.images}
    pub fn programs(&self)->Option<&renderer_poc::OwnerTable>{self.programs.as_ref()}
    pub fn program_source_images(&self)->&[u32]{&self.program_source_images}
    /// One target adapter. Reject unsupported spatial semantics before
    /// constructing the old FFI shape; never discard an active resource.
    fn into_authored_batch(self,owners:&[Option<&str>],profiles:&BTreeMap<String,Value>,budget:PacketBudget,
        mut cancel:impl FnMut()->bool)->Result<AuthoredMaterialBatch>{
        use rw_kernel_gpu::material_execution as exec;
        let Self{table,images,programs,program_source_images,gas}=self;
        if gas.is_some(){return Err(CompilerError::Invalid("MAT_GPU_CONTEXT_TRANSPORT_PENDING"));}
        if table.owner_count()!=owners.len(){return Err(CompilerError::Invalid("RW_TX_PROPERTY_OWNER_PARITY"));}
        let mut maps=Vec::with_capacity(owners.len());let mut slots=Vec::with_capacity(owners.len());
        let full_canonical=owners.iter().flatten().all(|id|profiles.contains_key(*id));
        let mut published=Vec::with_capacity(owners.len());let mut shared=BTreeMap::<&str,std::sync::Arc<[indexed::Binding]>>::new();
        for (i,&owner) in owners.iter().enumerate(){check(&mut cancel)?;
            let mut map=MaterialInstance{slots:[MaterialMap::NONE;6]};let mut row_slots=exec::Slots::NONE;
            if let Some(id)=owner{
                let sources=stage(table.legacy_sources(i))?.ok_or(CompilerError::Invalid("RW_TX_PROPERTY_OWNER_PARITY"))?;
                for (slot,source) in sources.into_iter().enumerate(){match source{
                    indexed::Source::Uniform(_)=>{},
                    indexed::Source::Fixed(m)=>map.slots[slot]=m,
                    indexed::Source::Dynamic(p)=>row_slots.programs[slot]=p,
                    indexed::Source::Context(_)=>return Err(CompilerError::Invalid("RW_TX_PROPERTY_TARGET_UNSUPPORTED")),
                }}
                if !full_canonical&&profiles.contains_key(id){
                    let bindings=(0..indexed::PROPERTY_COUNT).map(|semantic|table.binding(i,semantic).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_OWNER_PARITY"))).collect::<Result<Vec<_>>>()?;
                    if let Some(row)=shared.get(id){if row.as_ref()!=bindings.as_slice(){return Err(CompilerError::Invalid("RW_TX_PROPERTY_OWNER_PARITY"));}published.push(Some(row.clone()));}else{let row:std::sync::Arc<[indexed::Binding]>=bindings.into();shared.insert(id,row.clone());published.push(Some(row));}
                }else{published.push(None);}
            }else{if table.binding(i,0).is_some(){return Err(CompilerError::Invalid("RW_TX_PROPERTY_OWNER_PARITY"));}published.push(None);}
            maps.push(map);slots.push(row_slots);
        }
        // Publish the exact canonical rows before validating the VM bank.
        let staged_owners=std::sync::Arc::new(table);
        let properties=if full_canonical{staged_owners.clone()}else{std::sync::Arc::new(stage(IndexedPropertyTable::new(&published,images.len(),programs.as_ref().map_or(0,|p|p.spans().len())))?)};
        let execution=if let Some(programs)=programs{
            let records=programs.instructions().iter().map(|v|exec::Instruction{meta:*v.meta(),bits:*v.bits()}).collect();
            let spans=programs.spans().iter().map(|v|exec::Span{first:v.first,count:v.count}).collect();
            Some(stage(exec::Execution::new_indexed(records,spans,slots,program_source_images,&properties))?)
        }else{if !program_source_images.is_empty()||slots.iter().any(|s|*s!=exec::Slots::NONE){return Err(CompilerError::Invalid("RW_TX_PROPERTY_PROGRAM_MISSING"));}None};
        stage(staged_owners.validate_projection(&maps,images.len(),execution.as_ref()))?;
        let packet=if images.is_empty()&&properties.unique_count()==0{if execution.is_some(){return Err(CompilerError::Invalid("RW_TX_PROPERTY_PROGRAM_MISSING"));}None}else{
            Some(BoundMaterialPacket::from_resources(images,maps,execution,if properties.unique_count()==0{None}else{Some(properties.clone())},budget)?)
        };
        let compatibility_uniforms=std::sync::OnceLock::new();
        check(&mut cancel)?;Ok(AuthoredMaterialBatch{compatibility_uniforms,packet,properties,staged_owners})
    }
}
/// Canonical static binding projection, shared by graph and graph-free owners.
fn static_property_source(source:&PreparedSource)->Option<indexed::Source>{match source{
    PreparedSource::Uniform(v)=>Some(indexed::Source::Uniform(*v)),
    PreparedSource::Context(q)=>Some(indexed::Source::Context(*q as u32)),_=>None,
}}
fn neutral_auxiliary(semantic:usize)->indexed::Binding{
    indexed::Binding{kind:indexed::KINDS[semantic],source:indexed::Source::Uniform(if semantic==indexed::NORMAL_TS{[0.,0.,1.,0.]}else{[0.;4]})}
}
/// A resolved graph-free row uses exactly the same canonical FP32 transport
/// and neutral auxiliary roles as a sealed semantic plan. This is a staging
/// row, not target admission. The Host may explicitly overlay legacy maps.
pub fn uniform_property_bindings(surface:&rw_material_system::smart_bundle::ResolvedSurface<'_>)->Result<Vec<indexed::Binding>>{
    let prepared=property_pipeline::PreparedSurface::from_resolved(surface).map_err(CompilerError::MaterialIr)?;
    let mut row=prepared.properties().iter().map(|p|Ok(indexed::Binding{kind:p.kind as u32,source:static_property_source(&p.source).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_TARGET_UNSUPPORTED"))?})).collect::<Result<Vec<_>>>()?;
    row.extend([neutral_auxiliary(indexed::NORMAL_TS),neutral_auxiliary(indexed::LEGACY_EMISSION_COLOR)]);Ok(row)
}
fn preparation_error(e:Diagnostic)->CompilerError{if matches!(e.code.as_str(),"MAT_IR_CANCELLED"|"MAT_GPU_CANCELLED"){CompilerError::Cancelled}else{CompilerError::MaterialIr(e)}}
/// Request-local key for a fully sealed fixed root. Includes property role,
/// complete sampling identity and explicit physical endpoints (not only the
/// source image). Shared by multiple owners, never persisted across requests.
type FixedRootKey=(u32,String,Option<([u64;3],[u64;3])>);
fn fixed_root_key(id:u32,identity:&str,range:Option<PhysicalRange>)->FixedRootKey{
    (id,identity.to_owned(),range.map(|r|{let(a,b)=r.endpoints();(a.map(f64::to_bits),b.map(f64::to_bits))}))
}
impl TextureCompilerService{
    /// Compile applicable normalized U/F/D properties by semantic ID, not
    /// by slot position. All owners share exact images and VM program indices.
    /// Explicit bounded physical ranges use the companion method below; a
    /// successful resource bank is not a claim of shading or target admission.
    pub fn prepare_property_resources(&self,owners:&[Option<&str>],inputs:&BTreeMap<&str,SemanticSurfaceInput<'_>>,
        sources:&BTreeMap<String,material_ir::Source<'_>>,profile:QualityProfile,pixel_budget:u64,budget:PacketBudget,
        cancel:impl FnMut()->bool)->Result<PreparedPropertyResources>{
        self.prepare_property_resources_with_physical_ranges(owners,inputs,sources,&BTreeMap::new(),profile,pixel_budget,budget,cancel)
    }
    /// Same bank for native semantic consumers and ordinary graph preparation.
    /// Physical spatial ranges are restricted to the three indexed carriers;
    /// other physical quantities retain their explicit CPU reference route.
    pub fn prepare_property_resources_with_physical_ranges(&self,owners:&[Option<&str>],inputs:&BTreeMap<&str,SemanticSurfaceInput<'_>>,
        sources:&BTreeMap<String,material_ir::Source<'_>>,ranges:&BTreeMap<String,BTreeMap<String,PhysicalRange>>,profile:QualityProfile,pixel_budget:u64,budget:PacketBudget,
        cancel:impl FnMut()->bool)->Result<PreparedPropertyResources>{
        self.prepare_property_resources_impl(owners,inputs,sources,ranges,profile,pixel_budget,budget,false,None,cancel)
    }
    /// One UMP for a regional scene. The exact owner ordinals come from MAS,
    /// not an independent user-supplied array. Graph-free neutral is explicit.
    pub fn prepare_regional_property_resources<'a>(&self,scene:&'a rw_kernel_gpu::regional_material::RegionalScenePlan,inputs:&BTreeMap<&str,SemanticSurfaceInput<'_>>,
        sources:&BTreeMap<String,material_ir::Source<'_>>,ranges:&BTreeMap<String,BTreeMap<String,PhysicalRange>>,profile:QualityProfile,pixel_budget:u64,budget:PacketBudget,graph_aux:bool,
        cancel:impl FnMut()->bool)->Result<PreparedRegionalResources<'a>>{
        let owners=scene.owners().iter().map(|o|o.as_deref()).collect::<Vec<_>>();
        let resources=self.prepare_property_resources_impl(&owners,inputs,sources,ranges,profile,pixel_budget,budget,graph_aux,Some(scene),cancel)?;
        if resources.gas.is_none(){return Err(CompilerError::Invalid("MAT_GAS_DEMAND_MISSING"));}
        Ok(PreparedRegionalResources{resources,scene,budget})
    }
    fn prepare_property_resources_impl(&self,owners:&[Option<&str>],inputs:&BTreeMap<&str,SemanticSurfaceInput<'_>>,
        sources:&BTreeMap<String,material_ir::Source<'_>>,ranges:&BTreeMap<String,BTreeMap<String,PhysicalRange>>,profile:QualityProfile,pixel_budget:u64,budget:PacketBudget,
        graph_aux:bool,scene:Option<&rw_kernel_gpu::regional_material::RegionalScenePlan>,mut cancel:impl FnMut()->bool)->Result<PreparedPropertyResources>{
        check(&mut cancel)?;
        if owners.is_empty()||owners.len()>MAX_INSTANCES||inputs.len()>MAX_INSTANCES||sources.len()>material_ir::MAX_SOURCES||
            budget.image.max_texture_allocation==0||budget.image.max_upload_allocation==0||
            !matches!(profile,QualityProfile::High|QualityProfile::Balanced){return Err(CompilerError::Invalid("RW_TX_PROPERTY_RESOURCE_BUDGET"));}
        if ranges.keys().any(|id|!owners.contains(&Some(id.as_str()))||!inputs.contains_key(id.as_str())){return Err(CompilerError::Invalid("RW_TX_PHYSICAL_BINDING_PARITY"));}
        let mut prepared=BTreeMap::new();let mut auxiliary_routes=BTreeMap::new();let no_ranges=BTreeMap::new();
        let mut programs:Vec<ResourceProgram>=Vec::new();let mut geometry_selectors=BTreeMap::<&str,Vec<material_ir::GeometrySelector>>::new();let mut program_roots=BTreeMap::<(&str,u32),u32>::new();
        // Validate every effective row before starting compilation. OFF and
        // retained defaults are resolved here, never by the artifact encoder.
        for &owner in owners{check(&mut cancel)?;if let Some(id)=owner{if !prepared.contains_key(id){
            let input=inputs.get(id).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_OWNER_MISSING"))?;
            let row=property_pipeline::prepare_surface_with_physical_ranges(input.profile,input.plan,input.bindings,ranges.get(id).unwrap_or(&no_ranges)).map_err(CompilerError::MaterialIr)?;
            if scene.is_some(){for key in ["fuzz_weight","fuzz_color","fuzz_roughness"]{let p=row.get(key).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_BINDING_MISSING"))?;if !matches!(&p.source,PreparedSource::Uniform(v) if key!="fuzz_weight"||v==&[0.;4]){return Err(CompilerError::Invalid("RW_TX_PROPERTY_TARGET_UNSUPPORTED"));}}}
            // Reject unsupported indexed physical carriers for BOTH entry
            // points before any artifact work; reference-only fields are not
            // fabricated as ordinary indexed records. Normalized staging-only
            // semantics remain legal for a non-target bank.
            for p in row.properties(){match &p.source{
                PreparedSource::PhysicalFixed{range,..}|PreparedSource::PhysicalDynamic{range,..} if p.id==range.field() as u32 && range.ordinary_specular()=>{},
                PreparedSource::PhysicalFixed{..}|PreparedSource::PhysicalDynamic{..}=>return Err(CompilerError::Invalid("RW_TX_PHYSICAL_TARGET_UNQUALIFIED")),
                PreparedSource::Fixed{..}|PreparedSource::Dynamic{..} if (graph_aux||scene.is_some())&&!indexed::target_spatial(p.id as usize)=>return Err(CompilerError::Invalid("RW_TX_PROPERTY_TARGET_UNSUPPORTED")),_=>{}}}
            if graph_aux{
                for slot in [Slot::Normal,Slot::EmissionColor]{let (_,route)=property_pipeline::auxiliary_root(slot,input.plan,slot.id()).map_err(CompilerError::MaterialIr)?;auxiliary_routes.insert((id,slot),route);}
                // The old graph sink is still bounded to six values. Do not
                // silently change its meaning when the effective profile differs.
                for key in SURFACE_LANES{
                    let node=&input.plan.nodes()[input.plan.roots()[key]];
                    let route=material_ir::root_route(input.plan,key).map_err(CompilerError::MaterialIr)?;
                    let property=row.get(key).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_BINDING_MISSING"))?;
                    let exact=match (&property.source,route){
                        (PreparedSource::Uniform(v),RootRoute::Uniform)=>match node.value(){PlanValue::Constant(Constant::Float(n))=>*v==[*n,0.,0.,0.],PlanValue::Constant(Constant::Color(c))=>*v==[c[0],c[1],c[2],0.],_=>false},
                        (PreparedSource::Fixed{root,identity},RootRoute::FixedLattice)|(PreparedSource::Dynamic{root,identity},RootRoute::Dynamic)=>root.as_str()==key&&identity.as_str()==node.identity(),
                        _=>false,
                    };if !exact{return Err(CompilerError::Invalid("RW_TX_PROPERTY_BINDING_PARITY"));}
                }
            }
            // Demand is derived from the RESOLVED row, not all authored
            // bindings. Recheck all live leases and lower every D root before
            // the first Fixed artifact, even for later owners.
            let mut selected=Vec::<&str>::new();
            for p in row.properties(){match &p.source{
                PreparedSource::Fixed{root,..}|PreparedSource::PhysicalFixed{root,..}|PreparedSource::Dynamic{root,..}|PreparedSource::PhysicalDynamic{root,..}=>selected.push(root.as_str()),_=>{}}}
            if graph_aux{selected.extend([Slot::Normal.id(),Slot::EmissionColor.id()]);}
            input.plan.verify_selected_sources(&selected,sources,&mut cancel).map_err(preparation_error)?;
            // Demand is computed from exactly the selected effective roots.
            let mut ds=BTreeMap::<String,material_ir::GeometrySelector>::new();
            for root in &selected{for mut d in input.plan.geometry_demands(root).map_err(preparation_error)?{
                use material_ir::GeometryProjection as P;
                if d.projection!=P::Mask{d.projection=P::Rgb;}
                if let Some(old)=ds.insert(d.uid.clone(),d.clone()){if old!=d{return Err(CompilerError::Invalid("MAT_GAS_SELECTOR_CONFLICT"));}}
            }}
            if !ds.is_empty(){if scene.is_none(){return Err(CompilerError::Invalid("MAT_GPU_CONTEXT_TRANSPORT_PENDING"));}geometry_selectors.insert(id,ds.into_values().collect());}
            let selectors=geometry_selectors.get(id).map(Vec::as_slice);
            for p in row.properties(){check(&mut cancel)?;let semantic=rw_material_system::surface_profile::PROPERTIES[p.id as usize].id;
                match &p.source{
                    PreparedSource::Fixed{root,..}=>{material_ir::prepare_fixed_property_root(input.plan,root,semantic,sources,&mut cancel).map_err(preparation_error)?;},
                    PreparedSource::PhysicalFixed{root,range,..}=>{material_ir::prepare_physical_range_root(input.plan,root,*range,sources,&mut cancel).map_err(preparation_error)?;},
                    PreparedSource::Dynamic{root,..}=>{let i=intern_program(&mut programs,input.plan,root,p.id,selectors,&mut cancel)?;program_roots.insert((id,p.id),i);},
                    PreparedSource::PhysicalDynamic{root,range,..}=>{let program=if !input.plan.geometry_demands(root).map_err(preparation_error)?.is_empty(){ResourceProgram::Geometry(renderer_poc::lower_geometry_physical(input.plan,root,*range,selectors.ok_or(CompilerError::Invalid("MAT_GPU_CONTEXT_TRANSPORT_PENDING"))?,&mut cancel).map_err(preparation_error)?)}else{ResourceProgram::Texture(renderer_poc::lower_physical_specular(input.plan,root,*range,&mut cancel).map_err(preparation_error)?)};let i=intern_property_program(&mut programs,program,p.id)?;program_roots.insert((id,p.id),i);},_=>{}}}
            if graph_aux{for (slot,ordinal) in [(Slot::Normal,indexed::NORMAL_TS),(Slot::EmissionColor,indexed::LEGACY_EMISSION_COLOR)]{
                match auxiliary_routes[&(id,slot)]{
                    RootRoute::FixedLattice=>{material_ir::prepare_fixed_slot(input.plan,slot.id(),slot,sources,&mut cancel).map_err(preparation_error)?;},
                    RootRoute::DirectNormal=>{material_ir::direct_normal_sample(input.plan,slot.id(),sources).map_err(preparation_error)?;},
                    RootRoute::Dynamic if slot==Slot::EmissionColor=>{let i=intern_program(&mut programs,input.plan,slot.id(),ordinal as u32,selectors,&mut cancel)?;program_roots.insert((id,ordinal as u32),i);},_=>{}}}}
            prepared.insert(id,row);
        }}}
        // Combined program/source limits and owner reference counts are also
        // known without building an image. Fail closed before publishing a
        // partial set of unrelated artifacts on these structural errors.
        let gas=if let Some(scene)=scene{
            use rw_kernel_gpu::{gas_transport::{GasBank,GasSelector},regional_material::{Domain,Semantic}};
            let demands=owners.iter().enumerate().filter_map(|(i,o)|geometry_selectors.get(o.as_ref()?).map(|s|(i as u32,s.iter().map(|d|GasSelector{uid:d.uid.clone(),domain:match d.domain{material_ir::GeometryDomain::Point=>Domain::Point,material_ir::GeometryDomain::Corner=>Domain::Corner},semantic:if d.projection==material_ir::GeometryProjection::Mask{Semantic::Mask}else{Semantic::LinearRgba}}).collect::<Vec<_>>()))).collect();
            Some(GasBank::prepare(scene,&demands).map_err(|_|CompilerError::Invalid("MAT_GAS_REQUIRED_ATTRIBUTE"))?.ok_or(CompilerError::Invalid("MAT_GAS_DEMAND_MISSING"))?)
        }else{None};
        let packed_programs=if programs.is_empty(){None}else{Some(renderer_poc::pack_resource_programs(&programs).map_err(preparation_error)?)};
        let(mut fixed_refs,mut dynamic_refs)=(0usize,0usize);
        for &owner in owners{check(&mut cancel)?;if let Some(id)=owner{
            for p in prepared[id].properties(){match &p.source{PreparedSource::Fixed{..}|PreparedSource::PhysicalFixed{..}=>fixed_refs+=1,PreparedSource::Dynamic{..}|PreparedSource::PhysicalDynamic{..}=>dynamic_refs+=1,_=>{}}}
            if graph_aux{for slot in [Slot::Normal,Slot::EmissionColor]{match auxiliary_routes[&(id,slot)]{RootRoute::FixedLattice|RootRoute::DirectNormal=>fixed_refs+=1,RootRoute::Dynamic=>dynamic_refs+=1,_=>{}}}}
            if (!graph_aux&&fixed_refs>rw_kernel_gpu::compiled_material_packet::MAX_BINDINGS)||dynamic_refs>rw_kernel_gpu::material_execution::MAX_BINDINGS{return Err(CompilerError::Invalid("RW_TX_PROPERTY_BINDING_BUDGET"));}
        }}
        let mut rows_by_id:BTreeMap<&str,Vec<indexed::Binding>>=BTreeMap::new();
        let mut images=Vec::new();let(mut tight,mut copy)=(0u64,0u64);
        let mut fixed_roots=BTreeMap::<FixedRootKey,(MaterialMap,&material_ir::ExecutionPlan,String)>::new();
        let mut normal_indices:BTreeMap<material_ir::Dependency,u32>=BTreeMap::new();
        for &owner in owners{
            check(&mut cancel)?;let Some(id)=owner else{continue;};
            if !rows_by_id.contains_key(id){
                let input=&inputs[id];let mut row=Vec::with_capacity(indexed::PROPERTY_COUNT);
                for p in prepared[id].properties(){
                    check(&mut cancel)?;
                    let semantic=rw_material_system::surface_profile::PROPERTIES[p.id as usize].id;
                    let source=match &p.source{
                        PreparedSource::Uniform(_)|PreparedSource::Context(_)=>static_property_source(&p.source).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_BINDING_PARITY"))?,
                        PreparedSource::PhysicalFixed{root,identity,range} if p.id==range.field() as u32 && range.ordinary_specular()=>{
                            if input.plan.nodes()[input.plan.roots()[root]].identity()!=identity.as_str(){return Err(CompilerError::Invalid("RW_TX_PROPERTY_BINDING_PARITY"));}
                            let key=fixed_root_key(p.id,identity,Some(*range));
                            let map=if let Some((m,prior,prior_root))=fixed_roots.get(&key){
                                if !input.plan.same_root_as(root,prior,prior_root){return Err(CompilerError::Invalid("RW_TX_FIXED_ROOT_CONFLICT"));}*m
                            }else{
                                let compiled=self.compile_physical_fixed_property(input.plan,root,*range,sources,pixel_budget,self.limits.mip.max_sample_visits,&mut cancel)?;
                                let mapping=compiled.mapping();let(sin,cos)=mapping.transform.rotation_deg.to_radians().sin_cos();
                                let index=insert_fixed(&mut images,compiled.into_artifact(),budget,&mut tight,&mut copy)?;
                                let m=MaterialMap{image_index:index,repeat_mm:mapping.repeat_mm[0] as f32,repeat_v_mm:mapping.repeat_mm[1] as f32,cos_rotation:cos as f32,sin_rotation:sin as f32,offset_u:mapping.transform.offset_u as f32,offset_v:mapping.transform.offset_v as f32,address_mode:mapping.address.resolve().map_or(0,|m|m.native_code()),..MaterialMap::NONE};fixed_roots.insert(key,(m,input.plan,root.clone()));m
                            };indexed::Source::Fixed(map)
                        },
                        PreparedSource::PhysicalDynamic{root,identity,range} if p.id==range.field() as u32 && range.ordinary_specular()=>{
                            if input.plan.nodes()[input.plan.roots()[root]].identity()!=identity.as_str(){return Err(CompilerError::Invalid("RW_TX_PROPERTY_BINDING_PARITY"));}
                            indexed::Source::Dynamic(*program_roots.get(&(id,p.id)).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_PROGRAM_MISSING"))?)
                        },
                        PreparedSource::PhysicalFixed{..}|PreparedSource::PhysicalDynamic{..}=>return Err(CompilerError::Invalid("RW_TX_PHYSICAL_TARGET_UNQUALIFIED")),
                        PreparedSource::Fixed{root,identity}=>{
                            if input.plan.nodes()[input.plan.roots()[root]].identity()!=identity.as_str(){return Err(CompilerError::Invalid("RW_TX_PROPERTY_BINDING_PARITY"));}
                            let key=fixed_root_key(p.id,identity,None);
                            let map=if let Some((m,prior,prior_root))=fixed_roots.get(&key){
                                if !input.plan.same_root_as(root,prior,prior_root){return Err(CompilerError::Invalid("RW_TX_FIXED_ROOT_CONFLICT"));}*m
                            }else{
                                let compiled=self.compile_fixed_property(input.plan,root,semantic,sources,profile,pixel_budget,self.limits.mip.max_sample_visits,&mut cancel)?;
                                let mut map=compiled.material_map(0).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_FIXED_ROUTE"))?;
                                let CompiledFixedSlot::Sampled{artifact,..}=compiled else{return Err(CompilerError::Invalid("RW_TX_PROPERTY_FIXED_ROUTE"));};
                                map.image_index=insert_fixed(&mut images,artifact.artifact,budget,&mut tight,&mut copy)?;fixed_roots.insert(key,(map,input.plan,root.clone()));map
                            };indexed::Source::Fixed(map)
                        },
                        PreparedSource::Dynamic{root,identity}=>{
                            if input.plan.nodes()[input.plan.roots()[root]].identity()!=identity.as_str(){return Err(CompilerError::Invalid("RW_TX_PROPERTY_BINDING_PARITY"));}
                            indexed::Source::Dynamic(*program_roots.get(&(id,p.id)).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_PROGRAM_MISSING"))?)
                        }
                    };row.push(indexed::Binding{kind:p.kind as u32,source});
                }
                // NormalTS and legacy unitless emission remain independent
                // auxiliary semantics. A surface-only caller has neutral aux;
                // ordinary graph compilation uses the actual admitted roots.
                for (slot,semantic) in [(Slot::Normal,indexed::NORMAL_TS),(Slot::EmissionColor,indexed::LEGACY_EMISSION_COLOR)]{
                    let source=if graph_aux{
                        let root=slot.id();
                        let route=*auxiliary_routes.get(&(id,slot)).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_BINDING_MISSING"))?;
                        let node=&input.plan.nodes()[input.plan.roots()[root]];
                        match route{
                            RootRoute::Uniform=>match node.value(){
                                PlanValue::Constant(Constant::Normal(v)) if slot==Slot::Normal&&*v==[0.,0.,1.]=>indexed::Source::Uniform([0.,0.,1.,0.]),
                                PlanValue::Constant(Constant::Color(v)) if slot==Slot::EmissionColor=>indexed::Source::Uniform([v[0],v[1],v[2],0.].map(|x|if x==0.{0.}else{x})),
                                _=>return Err(CompilerError::Invalid("RW_TX_AUTHORED_PROPERTY_TYPE")),
                            },
                            RootRoute::DirectNormal=>{
                                if slot!=Slot::Normal{return Err(CompilerError::Invalid("RW_TX_AUTHORED_MATERIAL_ROUTE"));}
                                let(fields,dep,mapping)=material_ir::direct_normal_sample(input.plan,root,sources).map_err(CompilerError::MaterialIr)?;
                                let settings=material_lane_settings(4,"rgb",profile,self.build).map_err(CompilerError::Invalid)?;
                                let index=if let Some(&j)=normal_indices.get(&dep){j}else{
                                    let [w,h]=fields.dimensions();let w=u32::try_from(w).map_err(|_|CompilerError::Invalid("RW_TX_FIXED_EXTENT"))?;let h=u32::try_from(h).map_err(|_|CompilerError::Invalid("RW_TX_FIXED_EXTENT"))?;
                                    stage(plan_layout(settings.format,w,h,budget.max_total_tight,budget.max_total_copy))?;
                                    let artifact=self.compile_admitted_material_lane(fields,&dep.output,root,"rgb",settings,pixel_budget,&mut cancel)?.artifact;
                                    let j=insert_fixed(&mut images,artifact,budget,&mut tight,&mut copy)?;normal_indices.insert(dep,j);j
                                };
                                let(sin,cos)=mapping.transform.rotation_deg.to_radians().sin_cos();
                                indexed::Source::Fixed(MaterialMap{image_index:index,repeat_mm:mapping.repeat_mm[0] as f32,repeat_v_mm:mapping.repeat_mm[1] as f32,channel:u32::from(settings.encoding==SampleEncoding::NormalXyUnorm),factor:node.normal_strength(),cos_rotation:cos as f32,sin_rotation:sin as f32,offset_u:mapping.transform.offset_u as f32,offset_v:mapping.transform.offset_v as f32,address_mode:mapping.address.resolve().map_or(0,|m|m.native_code()),..MaterialMap::NONE})
                            },
                            RootRoute::FixedLattice=>{
                                if !matches!(slot,Slot::EmissionColor|Slot::Normal){return Err(CompilerError::Invalid("RW_TX_AUTHORED_MATERIAL_ROUTE"));}
                                let compiled=self.compile_fixed_slot(input.plan,root,slot,sources,profile,pixel_budget,self.limits.mip.max_sample_visits,&mut cancel)?;
                                let mut map=compiled.material_map(0).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_FIXED_ROUTE"))?;
                                let CompiledFixedSlot::Sampled{artifact,..}=compiled else{return Err(CompilerError::Invalid("RW_TX_PROPERTY_FIXED_ROUTE"));};
                                map.image_index=insert_fixed(&mut images,artifact.artifact,budget,&mut tight,&mut copy)?;indexed::Source::Fixed(map)
                            },
                            RootRoute::Dynamic=>{
                                if slot!=Slot::EmissionColor{return Err(CompilerError::Invalid("MAT_GRAPH_NORMAL_FRAME_PENDING"));}
                                indexed::Source::Dynamic(*program_roots.get(&(id,semantic as u32)).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_PROGRAM_MISSING"))?)
                            }
                        }
                    }else{neutral_auxiliary(semantic).source};
                    row.push(indexed::Binding{kind:indexed::KINDS[semantic],source});
                }
                rows_by_id.insert(id,row);
            }
        }
        let (images,programs,program_source_images)=if let Some(table)=packed_programs{
            let mut sets:Vec<&rw_texture_engine::AdmittedFields>=Vec::new();for s in sources.values(){if !sets.iter().any(|f|std::ptr::eq(*f,s.fields)){sets.push(s.fields);}}
            let bound=self.compile_bound_execution_profile(table,&sets,profile,pixel_budget,ArtifactBudget{max_tight:budget.max_total_tight.saturating_sub(tight),max_copy:budget.max_total_copy.saturating_sub(copy)},&mut cancel)?;
            let (images,table,indices)=bound.into_resources(images,budget)?;
            // The final VM program ID is the table's deduplicated span index,
            // not the compiler's temporary program list position.
            for row in rows_by_id.values_mut(){for b in row{if let indexed::Source::Dynamic(i)=b.source{
                b.source=indexed::Source::Dynamic(*table.owners().get(i as usize).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_PROGRAM_MISSING"))?);
            }}}
            (images,Some(table),indices)
        }else{(images,None,vec![])};
        // Repeat the actual carrier admission against the final deduplicated
        // image bank (no GPU allocation is claimed at this boundary).
        let(mut total_tight,mut total_copy)=(0u64,0u64);
        for a in &images{check(&mut cancel)?;
            let r=a.request();if r.width>4096||r.height>4096{return Err(CompilerError::Invalid("RW_TX_PROPERTY_IMAGE_EXTENT"));}
            stage(validate_artifact(r,a.descriptor(),a.payload(),budget.image.carrier))?;
            let l=stage(plan_layout(r.format,r.width,r.height,budget.image.carrier.max_tight,budget.image.carrier.max_copy))?;
            total_tight=total_tight.checked_add(l.tight_bytes).filter(|n|*n<=budget.max_total_tight).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_RESOURCE_BUDGET"))?;
            total_copy=total_copy.checked_add(l.copy_bytes).filter(|n|*n<=budget.max_total_copy).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_RESOURCE_BUDGET"))?;
        }
        let rows_by_id=rows_by_id.into_iter().map(|(id,row)|(id,std::sync::Arc::<[indexed::Binding]>::from(row))).collect::<BTreeMap<_,_>>();
        let neutral=if gas.is_some()&&owners.iter().any(Option::is_none){
            let profile=rw_material_system::material_definition::empty_surface();let surface=rw_material_system::smart_bundle::resolve_authored(&profile).map_err(CompilerError::MaterialIr)?;
            Some(std::sync::Arc::<[indexed::Binding]>::from(uniform_property_bindings(&surface)?))
        }else{None};
        let rows=owners.iter().map(|owner|owner.map(|id|rows_by_id[id].clone()).or_else(||neutral.clone())).collect::<Vec<_>>();
        let table=stage(IndexedPropertyTable::new(&rows,images.len(),programs.as_ref().map_or(0,|p|p.spans().len())))?;
        use rw_kernel_gpu::material_execution as exec;
        let (records,spans)=if let Some(p)=programs.as_ref(){
            (p.instructions().iter().map(|v|exec::Instruction{meta:*v.meta(),bits:*v.bits()}).collect::<Vec<_>>(),
             p.spans().iter().map(|v|exec::Span{first:v.first,count:v.count}).collect::<Vec<_>>())
        }else{(vec![],vec![])};
        if gas.is_some(){stage(table.validate_context_resource_bank(&images,&records,&spans,&program_source_images))?;}else{stage(table.validate_resource_bank(&images,&records,&spans,&program_source_images))?;}
        check(&mut cancel)?;Ok(PreparedPropertyResources{table,images,programs,program_source_images,gas})
    }
}

#[cfg(test)]
mod producer_owner_preparation_tests{
    use super::*;
    #[test]
    fn s233_owner_preparation_canonical_appearance(){
        let surface=rw_material_system::material_definition::empty_surface();
        let resolved=rw_material_system::smart_bundle::resolve_authored(&surface).unwrap();
        let mut row=uniform_property_bindings(&resolved).unwrap();
        row[1].source=indexed::Source::Uniform([0.25,0.5,0.75,0.]);
        row[6].source=indexed::Source::Fixed(MaterialMap{image_index:0,repeat_mm:25.,repeat_v_mm:50.,..MaterialMap::NONE});
        row[21].source=indexed::Source::Dynamic(0);
        let table=IndexedPropertyTable::new(&[Some(row),None],1,1).unwrap();
        let staged_owners=std::sync::Arc::new(table);
        let batch=AuthoredMaterialBatch{compatibility_uniforms:std::sync::OnceLock::new(),packet:None,properties:staged_owners.clone(),staged_owners};
        assert!(std::sync::Arc::ptr_eq(&batch.properties,&batch.staged_owners));
        let (values,spatial)=batch.owner_appearance(0).unwrap();
        assert_eq!(values[0],Some(Constant::Color([0.25,0.5,0.75])));
        assert_eq!(values[2],None);assert_eq!(values[3],None);
        assert_eq!(values[4],Some(Constant::Normal([0.,0.,1.])));
        assert_eq!(spatial,[false,false,true,true,false,false]);
        assert!(batch.compatibility_uniforms.get().is_none());
        assert!(batch.owner_appearance(1).is_err());assert!(batch.owner_appearance(2).is_err());
        assert_eq!(batch.uniforms()[0],values);assert_eq!(batch.uniforms()[1],[None;6]);
        let legacy=AuthoredMaterialBatch{compatibility_uniforms:std::sync::OnceLock::new(),packet:None,
            properties:std::sync::Arc::new(IndexedPropertyTable::new(&[None::<Vec<indexed::Binding>>,None],1,1).unwrap()),staged_owners:batch.staged_owners.clone()};
        assert!(legacy.property_table().binding(0,0).is_none());
        assert_eq!(legacy.owner_appearance(0).unwrap(),(values,spatial));
        assert!(legacy.owner_appearance(1).is_err());
    }
}
