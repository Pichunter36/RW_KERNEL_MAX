//! Exact native artifact binding for bounded sampled material execution.
//! Compiler owns source authorization; the compiled packet owns renderer admission.
use super::{check, stage, CompileSettings, CompilerError, Result, TextureCompilerService};
use rw_kernel_gpu::{compiled_texture::*, typed_texture::{plan_layout, SampleEncoding, TextureFormat}};
use rw_material_system::material_ir::renderer_poc::OwnerTable;
use rw_texture_engine::AdmittedFields;

/// The table and its table-local artifacts are admitted together. Neither the
/// instruction/source ordering nor the artifact payload is mutable by callers.
#[derive(Debug)]
pub struct BoundExecution {
    table: OwnerTable,
    artifacts: Vec<CompiledTextureArtifact>,
}
impl BoundExecution {
    pub fn table(&self) -> &OwnerTable { &self.table }
    pub fn artifacts(&self) -> &[CompiledTextureArtifact] { &self.artifacts }
    /// Rebase the exact VM source image indices into the common image bank.
    /// This does not admit a render target or introduce a second artifact cache.
    pub(super) fn into_resources(self,mut images:Vec<CompiledTextureArtifact>,budget:rw_kernel_gpu::compiled_material_packet::PacketBudget)->Result<(Vec<CompiledTextureArtifact>,OwnerTable,Vec<u32>)>{
        use rw_kernel_gpu::compiled_material_packet as packet;
        if images.len()>packet::MAX_IMAGES{return Err(CompilerError::Invalid("RW_TX_DYNAMIC_IMAGE_LIMIT"));}
        // Existing image indices belong to Fixed owners. Do not reorder or
        // compact them here. Account for their actual layouts before rebasing
        // VM sources into the same immutable bank.
        let(mut tight,mut copy)=(0u64,0u64);
        for a in &images{
            let req=a.request();let layout=stage(plan_layout(req.format,req.width,req.height,budget.image.carrier.max_tight,budget.image.carrier.max_copy))?;
            tight=tight.checked_add(layout.tight_bytes).filter(|v|*v<=budget.max_total_tight).ok_or(CompilerError::Invalid("RW_TX_EXECUTION_PACKET_BUDGET"))?;
            copy=copy.checked_add(layout.copy_bytes).filter(|v|*v<=budget.max_total_copy).ok_or(CompilerError::Invalid("RW_TX_EXECUTION_PACKET_BUDGET"))?;
        }
        let mut sources=Vec::new();
        for a in self.artifacts{
            let index=crate::intern_prepared_artifact(&mut images,a,budget,&mut tight,&mut copy).map_err(|e|CompilerError::Invalid(match e{
                "RW_TX_SCENE_ARTIFACT_CONFLICT"=>"RW_TX_DYNAMIC_ARTIFACT_CONFLICT",
                "RW_TX_SCENE_IMAGE_COUNT"=>"RW_TX_DYNAMIC_IMAGE_LIMIT",
                "RW_TX_SCENE_TOTAL_BUDGET"=>"RW_TX_EXECUTION_PACKET_BUDGET",
                other=>other,
            }))?;
            sources.push(index);
        }
        Ok((images,self.table,sources))
    }
    /// Map table owner indices to actual draw rows and six typed material slots.
    /// None denotes the existing fixed/uniform path. Exact artifacts are retained,
    /// deduplicated against existing scene images, and the complete packet is
    /// admitted before being returned. All programs/sources must be demanded.
    pub fn into_material_packet(self,images:Vec<CompiledTextureArtifact>,maps:Vec<rw_kernel_gpu::compiled_material_packet::MaterialInstance>,
        bindings:&[[Option<usize>;6]],budget:rw_kernel_gpu::compiled_material_packet::PacketBudget)->Result<BoundMaterialPacket>{
        use rw_kernel_gpu::{material_execution as exec,compiled_material_packet as packet};
        if bindings.len()!=maps.len()||images.len()>packet::MAX_IMAGES{return Err(CompilerError::Invalid("RW_TX_DYNAMIC_OWNERS"));}
        let (images,table,sources)=self.into_resources(images,budget)?;
        let slots=bindings.iter().map(|row|{let mut out=exec::Slots::NONE;for(i,&owner)in row.iter().enumerate(){if let Some(owner)=owner{out.programs[i]=*table.owners().get(owner).ok_or(CompilerError::Invalid("RW_TX_DYNAMIC_OWNER"))?;}}Ok(out)}).collect::<Result<Vec<_>>>()?;
        let records=table.instructions().iter().map(|v|exec::Instruction{meta:*v.meta(),bits:*v.bits()}).collect();
        let spans=table.spans().iter().map(|v|exec::Span{first:v.first,count:v.count}).collect();
        let execution=stage(exec::Execution::new(records,spans,slots,sources))?;
        let result=BoundMaterialPacket{images,maps,execution:Some(execution),budget,indexed:None};result.packet()?;Ok(result)
    }
}

/// Own the complete packet through synchronous FFI or a native scene snapshot.
/// No GPU ownership, second cache, or authoring document in this type.
pub struct BoundMaterialPacket{images:Vec<CompiledTextureArtifact>,maps:Vec<rw_kernel_gpu::compiled_material_packet::MaterialInstance>,execution:Option<rw_kernel_gpu::material_execution::Execution>,budget:rw_kernel_gpu::compiled_material_packet::PacketBudget,indexed:Option<std::sync::Arc<rw_kernel_gpu::property_index_table::IndexedPropertyTable>>}
impl BoundMaterialPacket{
    pub(super) fn from_resources(images:Vec<CompiledTextureArtifact>,maps:Vec<rw_kernel_gpu::compiled_material_packet::MaterialInstance>,execution:Option<rw_kernel_gpu::material_execution::Execution>,indexed:Option<std::sync::Arc<rw_kernel_gpu::property_index_table::IndexedPropertyTable>>,budget:rw_kernel_gpu::compiled_material_packet::PacketBudget)->Result<Self>{
        if images.is_empty()&&execution.is_some(){return Err(CompilerError::Invalid("RW_TX_PROPERTY_PROGRAM_MISSING"));}
        let out=Self{images,maps,execution,budget,indexed};out.packet()?;Ok(out)
    }
    pub fn packet(&self)->Result<rw_kernel_gpu::compiled_material_packet::TypedMaterialPacket<'_>>{use rw_kernel_gpu::compiled_material_packet::TypedMaterialPacket;
        if self.images.is_empty(){return stage(TypedMaterialPacket::new_indexed_uniform(&self.maps,self.budget,self.indexed.as_deref().ok_or(CompilerError::Invalid("RW_TX_PROPERTY_BINDING_MISSING"))?));}
        stage(TypedMaterialPacket::new_indexed_scene(&self.images,&self.maps,self.budget,false,self.execution.as_ref(),self.indexed.as_deref()))}
    pub fn indexed(&self)->Option<&std::sync::Arc<rw_kernel_gpu::property_index_table::IndexedPropertyTable>>{self.indexed.as_ref()}
    pub fn bound_slots(&self,row:usize)->Option<[bool;6]>{
        if let Some(t)=self.indexed.as_ref(){
            if let Some(lanes)=t.legacy_sources(row).ok()?{return Some(lanes.map(|source|matches!(source,rw_kernel_gpu::property_index_table::Source::Fixed(_)|rw_kernel_gpu::property_index_table::Source::Dynamic(_))));}
        }
        let maps=self.maps.get(row)?;Some(std::array::from_fn(|i|maps.slots[i].image_index!=u32::MAX||self.execution.as_ref().is_some_and(|e|e.slots()[row].programs[i]!=u32::MAX)))
    }
    pub fn into_parts(self)->(Vec<CompiledTextureArtifact>,Vec<rw_kernel_gpu::compiled_material_packet::MaterialInstance>,Option<rw_kernel_gpu::material_execution::Execution>){(self.images,self.maps,self.execution)}
}
impl TextureCompilerService {
    /// Bounded scalar/mask/color sampled leaves, reference BC4/BC7.
    /// No normal/frame assumptions or arbitrary texture substitution. Host authorization and aggregate job/VRAM admission are
    /// still external; `packet_budget` bounds only tight and copy payloads.
    pub fn compile_bound_execution(&self, table: OwnerTable, sets: &[&AdmittedFields],
        pixel_budget: u64, packet_budget: ArtifactBudget, cancel: impl FnMut() -> bool) -> Result<BoundExecution> {
        self.compile_bound_execution_profile(table,sets,QualityProfile::Balanced,pixel_budget,packet_budget,cancel)
    }
    /// Same exact dependency binding for HIGH or BALANCED. No new per-effect path.
    pub fn compile_bound_execution_profile(&self, table: OwnerTable, sets: &[&AdmittedFields], profile:QualityProfile,
        pixel_budget:u64, packet_budget:ArtifactBudget, mut cancel:impl FnMut()->bool)->Result<BoundExecution>{
        if !matches!(profile,QualityProfile::High|QualityProfile::Balanced){return Err(CompilerError::Invalid("RW_TX_EXECUTION_PROFILE"));}
        let invalid = |code| CompilerError::Invalid(code);
        let mut jobs = Vec::new();
        let (mut tight, mut copy) = (0u64, 0u64);
        if sets.len() > rw_material_system::material_ir::MAX_SOURCES {
            return Err(invalid("RW_TX_EXECUTION_SOURCE_LIMIT"));
        }
        // Preflight every exact dependency before starting any compilation.
        for dep in table.sources() {
            check(&mut cancel)?;
            let mut candidates = sets.iter().copied().filter(|f| {
                let r = f.resolved_recipe_ref();
                r.scope == dep.scope && r.library_uid == dep.library_uid && r.resource_uid == dep.resource_uid
                    && r.accepted_revision == dep.revision && f.identity().generation_sha256 == dep.generation
            });
            let fields = candidates.next().ok_or_else(|| invalid("RW_TX_EXECUTION_DEPENDENCY"))?;
            if candidates.next().is_some() { return Err(invalid("RW_TX_EXECUTION_AMBIGUOUS")); }
            let field = fields.fields().iter().find(|f| f.id() == dep.output)
                .ok_or_else(|| invalid("RW_TX_EXECUTION_OUTPUT"))?;
            let projection=dep.projection.map(|p|{
                if !p.admits(field.semantic(),field.declared_encoding(),field.field_type()){return Err(invalid("RW_TX_EXECUTION_UNQUALIFIED_ROLE"));}
                let (input,channels,slot)=p.carrier();
                let settings=if p==rw_material_system::material_ir::FieldProjection::Alpha{
                    crate::material_fields::normalized_material_settings(Semantic::ScalarData,false,0,profile,self.build).map_err(invalid)?
                }else{crate::material_fields::material_lane_settings(slot,channels,profile,self.build).map_err(invalid)?};
                Ok((input,channels,settings))
            }).transpose()?;
            let settings=if let Some((_,_,settings))=projection{settings}else{
            let (semantic, mip, format, encoding, kind) = match (field.field_type(), field.semantic()) {
                ("F.mask", "mask") => (Semantic::Mask, MipRecipe::ScalarData, TextureFormat::Bc4Unorm, SampleEncoding::ScalarData, EncoderKind::Bc45Reference),
                ("F.color3", "baseColor"|"color"|"emissionColor") => (match field.semantic(){"baseColor"=>Semantic::BaseColor,"emissionColor"=>Semantic::EmissionColor,_=>Semantic::Color}, MipRecipe::LinearColor, TextureFormat::Bc7Srgb, SampleEncoding::SrgbColor, EncoderKind::Bc7Reference),
                ("F.float", "roughness"|"metalness"|"coat"|"ao"|"data") => (match field.semantic(){"roughness"=>Semantic::Roughness,"metalness"=>Semantic::Metalness,"coat"=>Semantic::CoatWeight,"ao"=>Semantic::AmbientOcclusion,_=>Semantic::ScalarData}, MipRecipe::ScalarData, TextureFormat::Bc4Unorm, SampleEncoding::ScalarData, EncoderKind::Bc45Reference),
                _ => return Err(invalid("RW_TX_EXECUTION_UNQUALIFIED_ROLE")),
            };
            let (format,kind)=if profile==QualityProfile::High{(if encoding==SampleEncoding::SrgbColor{TextureFormat::Rgba8Srgb}else{TextureFormat::R8Unorm},EncoderKind::Typed)}else{(format,kind)};
            CompileSettings { semantic, alpha: AlphaPolicy::None, mip, profile,
                format, encoding, scalar_channel: 0, encoder: EncoderIdentity { kind, build_sha256: self.build }, canonical_normal_positive_y: false }};
            let [w,h] = fields.dimensions();
            if projection.is_some()&&profile==QualityProfile::Balanced&&(w%4!=0||h%4!=0){return Err(invalid("RW_TX_BALANCED_BC_EXTENT"));}
            let width = u32::try_from(w).map_err(|_| invalid("RW_TX_EXECUTION_EXTENT"))?;
            let height = u32::try_from(h).map_err(|_| invalid("RW_TX_EXECUTION_EXTENT"))?;
            let layout = stage(plan_layout(settings.format,width,height,packet_budget.max_tight,packet_budget.max_copy))?;
            tight = tight.checked_add(layout.tight_bytes).filter(|n| *n <= packet_budget.max_tight).ok_or_else(|| invalid("RW_TX_EXECUTION_PACKET_BUDGET"))?;
            copy = copy.checked_add(layout.copy_bytes).filter(|n| *n <= packet_budget.max_copy).ok_or_else(|| invalid("RW_TX_EXECUTION_PACKET_BUDGET"))?;
            jobs.push((fields, dep.output.as_str(), settings, projection.map(|(input,channels,_)|(input,channels))));
        }
        let mut artifacts = Vec::with_capacity(jobs.len());
        for (fields, output, settings, projection) in jobs {
            check(&mut cancel)?;
            artifacts.push(if let Some((input,channels))=projection{self.compile_admitted_material_lane(fields,output,input,channels,settings,pixel_budget,&mut cancel)?.artifact}else{self.compile_native_field(fields, output, settings, pixel_budget, None, &mut cancel)?.artifact});
        }
        check(&mut cancel)?;
        Ok(BoundExecution { table, artifacts })
    }
}
