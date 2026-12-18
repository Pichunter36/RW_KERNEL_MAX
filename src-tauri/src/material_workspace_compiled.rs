//! TA.2c: exact workspace Output -> common compiled material packet.
//! No scene mutation, registration, new service or embedded PNG bridge.
//! RC250: one compiled transport for workspace and imported PNG sources.
use crate::material_workspace_texture::{WorkspaceTextureRef,VerifiedWorkspaceBundle};
#[cfg(all(windows,feature="native-composition-wry"))]
use crate::material_workspace_texture::resolve_for_slot;
use rw_material_system::project_textures::{ProjectTextureBinding,WorkspaceTextureSource};
use rw_kernel_gpu::{compiled_material_packet::{MaterialMap,MaterialInstance,TypedMaterialPacket,PacketBudget,INPUTS,SEMANTICS},compiled_texture::{ArtifactBudget,CompiledTextureArtifact,QualityProfile},compiled_texture_ffi::NativeStageBudget,typed_texture::{SampleEncoding,plan_layout}};
use rw_texture_compiler::{CompileSettings,TextureCompilerService,CacheStatus};
use rw_kernel_gpu::material_execution as exec;
use rw_material_system::material_ir::Constant;
use rw_render_contracts::legacy_gpu_scene::{NativePreviewMaterial,NativeRenderAppearance};
pub(crate) type UniformRow=[Option<Constant>;6];

pub(crate) use rw_texture_compiler::ordinary_lane_off;
use rw_texture_compiler::indexed_uniform;

// One ordinary material-property projection for Preview and scene submission.
// A missing slot preserves the authored property. Emission strength is independent
// of its color source; never enable emission as an optimization side effect.
fn uniform_slot(slot:usize,value:Constant)->bool{
    match (slot,value){
        (0|5,Constant::Color(v))=>v.iter().all(|x|(0.0..=1.0).contains(x)),
        (1|2|3,Constant::Float(v))=>(0.0..=1.0).contains(&v),
        _=>false,
    }
}
pub(crate) fn apply_uniform_row(row:&UniformRow,material:&mut NativePreviewMaterial)->Result<(),String>{
    if row.iter().enumerate().any(|(slot,v)|v.is_some_and(|v|!uniform_slot(slot,v))){return Err("USS_UNIFORM_SLOT_TYPE".into());}
    for (slot,value) in row.iter().enumerate(){if let Some(value)=value{
        match (slot,*value){
            (0,Constant::Color(v))=>material.base_color_linear=v,
            (1,Constant::Float(v))=>material.metallic=v,
            (2,Constant::Float(v))=>material.roughness=v.max(0.04),
            (3,Constant::Float(v))=>material.clearcoat=v,
            (5,Constant::Color(v))=>material.emission_color_linear=Some(v),
            _=>return Err("USS_UNIFORM_SLOT_TYPE".into()),
        }
    }}Ok(())
}

pub(crate) const BUDGET:PacketBudget=PacketBudget{image:NativeStageBudget{carrier:ArtifactBudget{max_tight:96*1024*1024,max_copy:100*1024*1024},max_texture_allocation:128*1024*1024,max_upload_allocation:128*1024*1024},max_total_tight:512*1024*1024,max_total_copy:512*1024*1024};

/// Transient generator draft uses HIGH. Saved sources carry an explicit profile.
pub(crate) fn runtime_profile()->Result<QualityProfile,String>{Ok(QualityProfile::High)}
pub(crate) fn profile_label(profile:QualityProfile)->Result<&'static str,String>{match profile{QualityProfile::High=>Ok("HIGH"),QualityProfile::Balanced=>Ok("BALANCED"),_=>Err("RW_TX_QUALITY_PROFILE_INVALID".into())}}
fn settings(slot:usize,channels:&str)->Result<CompileSettings,String>{
    settings_for_profile(slot,channels,runtime_profile()?)
}
pub(crate) fn settings_for_profile(slot:usize,channels:&str,profile:QualityProfile)->Result<CompileSettings,String>{
    rw_texture_compiler::material_lane_settings(slot,channels,profile,crate::material_published_preview::build()).map_err(str::to_owned)
}

fn validate_mapping_group<'a>(bindings:impl IntoIterator<Item=&'a ProjectTextureBinding>)->Result<(),String>{
    let mut shared=None;
    for b in bindings{
        b.validate_workspace_mapping().map_err(|e|e.message)?;
        if b.mapping_set.is_some(){let next=(b.repeat_mm,b.repeat_v(),b.uv_transform.unwrap_or_default(),b.address_mode);
            if shared.replace(next).is_some_and(|old|old!=next){return Err("RW_TX_MATERIAL_SHARED_MAPPING".into());}
        }
    }
    Ok(())
}
fn map(b:&ProjectTextureBinding,index:u32)->Result<MaterialMap,String>{
    let (factor,bias)=if let Some(t)=b.value_transform{t.coefficients(&b.input).map_err(|e|e.message)?}else{(b.normal_strength.unwrap_or(1.0) as f32,0.0)};
    let uv=b.uv_transform.unwrap_or_default();let (sin,cos)=uv.rotation_deg.to_radians().sin_cos();
    // Source lane is baked into the scalar artifact. Only GPU R is sampled.
    Ok(MaterialMap{image_index:index,repeat_mm:b.repeat_mm as f32,repeat_v_mm:b.repeat_v() as f32,channel:0,factor,bias,cos_rotation:cos as f32,sin_rotation:sin as f32,offset_u:uv.offset_u as f32,offset_v:uv.offset_v as f32,address_mode:b.address_mode.map_or(0,|m|m.native_code())})
}
pub(crate) struct CompiledWorkspaceMaterial{pub images:Vec<CompiledTextureArtifact>,pub records:[MaterialInstance;1],pub statuses:Vec<CacheStatus>}
impl CompiledWorkspaceMaterial{
    pub(crate) fn packet(&self)->Result<TypedMaterialPacket<'_>,String>{TypedMaterialPacket::new(&self.images,&self.records,BUDGET).map_err(str::to_owned)}
}
/// Candidate for one material; no partial packet returned. Successful CAS
/// writes may survive a later error (derived data only). Caller supplies
/// exact authenticated domain reads and owns global scheduling.
pub(crate) fn prepare(service:&TextureCompilerService,bindings:&[(WorkspaceTextureSource,ProjectTextureBinding)],fetch:impl FnMut(&str)->Result<Vec<u8>,String>,cancelled:impl FnMut()->bool)->Result<CompiledWorkspaceMaterial,String>{
    prepare_verified(service,&bindings.iter().map(|(s,b)|(Some(s.clone()),b.clone())).collect::<Vec<_>>(),fetch,cancelled,None,None)
}
fn prepare_verified<B:AsRef<[u8]>>(service:&TextureCompilerService,bindings:&[(Option<WorkspaceTextureSource>,ProjectTextureBinding)],mut fetch:impl FnMut(&str)->Result<B,String>,mut cancelled:impl FnMut()->bool,receipts:Option<&std::collections::BTreeMap<&str,&WorkspacePreviewAsset>>,mut project:Option<&mut rw_pilot_client::PilotClient>)->Result<CompiledWorkspaceMaterial,String>{
    if bindings.is_empty()||bindings.len()>6{return Err("RW_TX_MATERIAL_SLOT_COUNT".into());}
    let owner=&bindings[0].1.material_id;
    if !owner.starts_with("user:"){return Err("RW_TX_MATERIAL_OWNER".into());}
    validate_mapping_group(bindings.iter().map(|(_,b)|b))?;
    let mut slots=[MaterialMap::NONE;6];let mut planned=Vec::new();let mut used=0u32;
    // Reject invalid identity/slot/mapping before requesting bytes. Existing
    // document validation remains authoritative for shared mapping/history.
    for (source,b) in bindings{
        let slot=INPUTS.iter().position(|&s|s==b.input).ok_or("RW_TX_MATERIAL_SLOT")?;
        if b.material_id!=*owner||used&(1u32<<slot)!=0||source.as_ref().is_none_or(|s|!s.allows(&b.input,&b.channels)||!s.accepts_logical_id(&b.asset_id)||(receipts.is_none()&&s.asset_id().ok().as_deref()!=Some(b.asset_id.as_str()))){return Err("RW_TX_MATERIAL_SOURCE".into());}
        used|=1u32<<slot;planned.push((slot,source,b,settings(slot,&b.channels)?));
    }
    planned.sort_by_key(|x|x.0);
    let mut last_manifest:Option<(String,serde_json::Value)>=None;let mut last:Option<VerifiedWorkspaceBundle<B>>=None;let mut table=ArtifactTable::default();let mut statuses=Vec::new();
    for (slot,source,b,s) in planned{
        if cancelled(){return Err("RW_TX_MATERIAL_CANCELLED".into());}
        let receipt=receipts.and_then(|rows|rows.get(b.asset_id.as_str()).copied());
        let source=source.as_ref().ok_or("RW_TEXTURE_SOURCE_ONLY_REQUIRED")?;
        if let Some(pilot)=project.as_deref_mut(){
            // All managed consumers use the exact same persisted artifact, including offline LINKED sources.
            if !last_manifest.as_ref().is_some_and(|(key,_)|key==&source.bundle_key){let m=crate::material_texture_storage::metadata(pilot,&source.bundle_key)?;last_manifest=Some((source.bundle_key.clone(),m));}
            let (_,manifest)=last_manifest.as_ref().ok_or("RW_TX_MATERIAL_SOURCE")?;
            let actual=crate::material_texture_storage::source_receipt(manifest,&source.bundle_key,&source.output,&b.input,&b.channels)?;
            if actual.workspace_source.as_ref()!=Some(source)||receipt.is_some_and(|r|r.descriptor!=actual.descriptor||r.image_sha256!=actual.image_sha256){return Err("RW_TX_MATERIAL_SOURCE_RECEIPT_MISMATCH".into());}
            let s=settings_for_profile(slot,&b.channels,crate::material_texture_storage::profile(manifest)?)?;
            let layout=plan_layout(s.format,actual.descriptor.width,actual.descriptor.height,BUDGET.image.carrier.max_tight,BUDGET.image.carrier.max_copy).map_err(str::to_owned)?;
            if layout.tight_bytes>table.remaining().max_tight{return Err("RW_TX_MATERIAL_TOTAL_BUDGET".into());}
            if layout.copy_bytes>table.remaining().max_copy{return Err("RW_TX_MATERIAL_TOTAL_BUDGET".into());}
            let out=crate::material_texture_storage::ensure(pilot,service,manifest,&source.bundle_key,&source.output,&b.input,&b.channels,None,&mut cancelled)?;
            slots[slot]=map(b,table.insert(out.artifact)?)?;if s.encoding==SampleEncoding::NormalXyUnorm{slots[slot].channel=1;}
            statuses.push(out.status);continue;
        }
        let (binding,provider)={
            if !last.as_ref().is_some_and(|v|v.matches_key(&source.bundle_key)){last=Some(VerifiedWorkspaceBundle::new(fetch(&source.bundle_key)?,&source.bundle_key)?);}
            let bundle=last.as_ref().ok_or("RW_TX_MATERIAL_SOURCE")?;
            let r=WorkspaceTextureRef{bundle_key:source.bundle_key.clone(),output:source.output.clone()};
            let (binding,provider)=bundle.resolve(&r,&b.input,&b.channels,80*1024*1024)?;
            if binding.semantic!=source.semantic||binding.encoding!=source.encoding{return Err("RW_TX_MATERIAL_SOURCE".into());}
            if let Some(receipt)=receipt{
                let mut descriptor=binding.descriptor().map_err(|e|e.message)?;
                descriptor.image_entry="image.png".into();
                if receipt.descriptor!=descriptor||binding.png_sha256.strip_prefix("sha256:")!=Some(receipt.image_sha256.as_str()){return Err("RW_TX_MATERIAL_SOURCE_RECEIPT_MISMATCH".into());}
            }
            (binding,provider)
        };
        let (width,height)=(binding.width,binding.height);
        if s.profile==QualityProfile::Balanced&&(width%4!=0||height%4!=0){return Err("RW_TX_BALANCED_BC_EXTENT: use dimensions divisible by 4, or select HIGH".into());}
        let layout=plan_layout(s.format,width,height,BUDGET.image.carrier.max_tight,BUDGET.image.carrier.max_copy).map_err(str::to_owned)?;
        if layout.tight_bytes>table.remaining().max_tight{return Err("RW_TX_MATERIAL_TOTAL_BUDGET".into());}
        if layout.copy_bytes>table.remaining().max_copy{return Err("RW_TX_MATERIAL_TOTAL_BUDGET".into());}
        let out=service.compile(&provider,&binding.reference,s,None,&mut cancelled).map_err(|e|format!("RW_TX_MATERIAL_COMPILE:{e:?}"))?;
        slots[slot]=map(b,table.insert(out.artifact)?)?;
        // Normal slot only: channel 1 is the XY +Z reconstruction tag.
        if s.encoding==SampleEncoding::NormalXyUnorm{slots[slot].channel=1;}
        statuses.push(out.status);
    }
    if cancelled(){return Err("RW_TX_MATERIAL_CANCELLED".into());}
    let result=CompiledWorkspaceMaterial{images:table.images,records:[MaterialInstance{slots}],statuses};result.packet()?;Ok(result)
}

/// Source-only preview DTO; this is transient IPC, not a document schema.
/// Workspace and imported PNG sources share one compiled ingress.
#[derive(Clone,Debug,PartialEq,serde::Deserialize,serde::Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct WorkspacePreviewAsset{pub id:String,pub image_sha256:String,pub descriptor:rw_material_system::contracts::Texture,#[serde(default)] pub workspace_source:Option<WorkspaceTextureSource>,#[serde(default)] pub data_base64:Option<String>}
impl WorkspacePreviewAsset{
    fn identity_valid(&self)->bool{
        match (&self.workspace_source,&self.data_base64){
            (Some(source),None)=>source.validate_receipt(&self.id,&self.image_sha256,&self.descriptor).is_ok(),
            _=>false,
        }
    }
    fn allows(&self,b:&ProjectTextureBinding)->bool{
        self.workspace_source.as_ref().is_some_and(|s|s.allows(&b.input,&b.channels))
    }
}
#[derive(Clone,Debug,PartialEq,serde::Deserialize,serde::Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct WorkspacePreviewDrafts{pub assets:Vec<WorkspacePreviewAsset>,pub bindings:Vec<ProjectTextureBinding>}
/// Exact source identities and canonical mapping are checked without decoding
/// the obsolete scene compatibility copy. Only a compiler MISS decodes pixels.
#[cfg(test)]
pub(crate) fn prepare_preview(service:&TextureCompilerService,d:&WorkspacePreviewDrafts,fetch:impl FnMut(&str)->Result<Vec<u8>,String>)->Result<CompiledWorkspaceMaterial,String>{
    prepare_preview_inner(service,d,fetch,None)
}
pub(crate) fn prepare_project_preview(service:&TextureCompilerService,d:&WorkspacePreviewDrafts,pilot:&mut rw_pilot_client::PilotClient)->Result<CompiledWorkspaceMaterial,String>{
    prepare_preview_inner(service,d,|_|Err::<Vec<u8>,String>("RW_TX_PROJECT_SOURCE_ONLY".into()),Some(pilot))
}
pub(crate) fn prepare_project(service:&TextureCompilerService,bindings:&[(WorkspaceTextureSource,ProjectTextureBinding)],pilot:&mut rw_pilot_client::PilotClient)->Result<CompiledWorkspaceMaterial,String>{
    prepare_verified(service,&bindings.iter().map(|(s,b)|(Some(s.clone()),b.clone())).collect::<Vec<_>>(),|_|Err::<Vec<u8>,String>("RW_TX_PROJECT_SOURCE_ONLY".into()),||false,None,Some(pilot))
}
fn prepare_preview_inner(service:&TextureCompilerService,d:&WorkspacePreviewDrafts,fetch:impl FnMut(&str)->Result<Vec<u8>,String>,project:Option<&mut rw_pilot_client::PilotClient>)->Result<CompiledWorkspaceMaterial,String>{
    let (assets,bindings)=validate_preview_inputs(d)?;
    prepare_verified(service,&bindings,fetch,||false,Some(&assets),project)
}
fn validate_preview_inputs(d:&WorkspacePreviewDrafts)->Result<(std::collections::BTreeMap<&str,&WorkspacePreviewAsset>,Vec<(Option<WorkspaceTextureSource>,ProjectTextureBinding)>),String>{
    use std::collections::{BTreeMap,BTreeSet};
    if d.assets.is_empty()||d.assets.len()>6||d.bindings.is_empty()||d.bindings.len()>6{return Err("RW_TX_MATERIAL_PREVIEW_COUNT".into());}
    let mut assets=BTreeMap::new();let mut used=BTreeSet::new();
    validate_mapping_group(&d.bindings)?;
    for a in &d.assets{
        if !a.identity_valid()||assets.insert(a.id.as_str(),a).is_some(){return Err("RW_TX_MATERIAL_SOURCE_IDENTITY".into());}
    }
    let mut bindings=Vec::new();
    for b in &d.bindings{
        let a=assets.get(b.asset_id.as_str()).ok_or("RW_TX_MATERIAL_SOURCE")?;
        if !a.allows(b){return Err("RW_TX_MATERIAL_SOURCE".into());}
        used.insert(b.asset_id.as_str());bindings.push((a.workspace_source.clone(),b.clone()));
    }
    if used.len()!=assets.len(){return Err("RW_TX_MATERIAL_UNUSED_SOURCE".into());}
    Ok((assets,bindings))
}

/// TA.2e: one compiled scene packet, one record per authoritative draw instance.
/// Source-only transport; compile each assigned material once; dedup artifacts
/// by compile identity with an exact descriptor check. No fallback on failure.
pub(crate) struct CompiledWorkspaceScene{images:Vec<CompiledTextureArtifact>,records:Vec<MaterialInstance>,execution:Option<rw_kernel_gpu::material_execution::Execution>,uniforms:Vec<UniformRow>,indexed:Option<std::sync::Arc<rw_kernel_gpu::property_index_table::IndexedPropertyTable>>}
impl CompiledWorkspaceScene{
    pub(crate) fn packet(&self)->Result<TypedMaterialPacket<'_>,String>{
        if self.images.is_empty(){return TypedMaterialPacket::new_indexed_uniform(&self.records,BUDGET,self.indexed.as_deref().ok_or("RW_TX_PROPERTY_BINDING_MISSING")?).map_err(str::to_owned);}
        TypedMaterialPacket::new_indexed_scene(&self.images,&self.records,BUDGET,true,self.execution.as_ref(),self.indexed.as_deref()).map_err(str::to_owned)
    }
    pub(crate) fn has_gpu_packet(&self)->bool{!self.images.is_empty()||self.indexed.is_some()}
    pub(crate) fn is_indexed_only(&self)->bool{self.images.is_empty()&&self.indexed.is_some()&&self.execution.is_none()}
    /// Optical authoring and the indexed owner table must describe the same
    /// resolved Surface. Compare every canonical lane, not only the optical
    /// target's sparse projection. A legacy /1 diagnostic may remain unbound.
    pub(crate) fn verify_optical_owner(&self,owner:usize,profile:&serde_json::Value)->Result<(),String>{
        use rw_kernel_gpu::property_index_table as ix;
        use rw_material_system::property_pipeline::{PreparedSource,PreparedSurface};
        if !self.is_indexed_only(){return Err("RW_PBR_OPTICAL_REQUIRES_UNIFORM".into());}
        let table=self.indexed.as_ref().ok_or("RW_TX_PROPERTY_BINDING_MISSING")?;
        if owner>=table.owner_count(){return Err("RW_TX_PROPERTY_OWNER_PARITY".into());}
        if profile["contract"].as_str()!=Some(rw_material_system::smart_bundle::SURFACE_CONTRACT){
            // Legacy /1 target fixtures cannot claim a canonical indexed row.
            return if table.binding(owner,0).is_none(){Ok(())}else{Err("RW_PBR_OPTICAL_INDEXED_LEGACY_OWNER".into())};
        }
        let resolved=rw_material_system::smart_bundle::resolve_authored(profile).map_err(|e|e.message)?;
        let prepared=PreparedSurface::from_resolved(&resolved).map_err(|e|e.message)?;
        for p in prepared.properties(){
            let expected=match &p.source{PreparedSource::Uniform(v)=>ix::Source::Uniform(*v),PreparedSource::Context(q)=>ix::Source::Context(*q as u32),_=>return Err("RW_PBR_OPTICAL_REQUIRES_UNIFORM".into())};
            if table.binding(owner,p.id as usize)!=Some(ix::Binding{kind:p.kind as u32,source:expected}){return Err("RW_PBR_OPTICAL_INDEXED_PARITY".into());}
        }
        for (id,value) in [(ix::NORMAL_TS,[0.,0.,1.,0.]),(ix::LEGACY_EMISSION_COLOR,[0.;4])]{
            if table.binding(owner,id)!=Some(ix::Binding{kind:ix::KINDS[id],source:ix::Source::Uniform(value)}){return Err("RW_PBR_OPTICAL_INDEXED_PARITY".into());}
        }
        Ok(())
    }
    fn validate_prepared(&self)->Result<(),String>{
        if self.records.len()!=self.uniforms.len()||self.records.len()>rw_kernel_gpu::compiled_material_packet::MAX_INSTANCES{return Err("USS_UNIFORM_OWNER_COUNT".into());}
        for (row,(uniforms,maps)) in self.uniforms.iter().zip(&self.records).enumerate(){
            for (slot,value) in uniforms.iter().enumerate(){if let Some(value)=value{
                if !uniform_slot(slot,*value){return Err("USS_UNIFORM_SLOT_TYPE".into());}
                if maps.slots[slot]!=MaterialMap::NONE||self.execution.as_ref().is_some_and(|e|e.slots().get(row).is_none_or(|s|s.programs[slot]!=exec::NONE)){return Err("USS_CONNECTION_INVALID_OR_OCCUPIED".into());}
                // A compatibility Uniform may not overwrite a different
                // authoritative indexed owner after a mixed-packet merge.
                if let Some(binding)=self.indexed.as_ref().and_then(|t|t.binding(row,rw_kernel_gpu::property_index_table::LEGACY_LANES[slot])){
                    if binding.source!=indexed_uniform(*value)?{return Err("RW_TX_PROPERTY_BINDING_PARITY".into());}
                }
            }}
        }
        if self.has_gpu_packet(){self.packet()?;}else if self.execution.is_some()||self.records.iter().any(|r|r.slots.iter().any(|s|*s!=MaterialMap::NONE))||!self.uniforms.iter().any(|r|r.iter().any(Option::is_some)){return Err("USS_EMPTY_PREPARED_MATERIAL".into());}
        Ok(())
    }
    pub(crate) fn apply_preview_uniforms(&self,material:&mut NativePreviewMaterial)->Result<(),String>{
        if self.uniforms.len()!=1{return Err("USS_PREVIEW_OWNER".into());}
        apply_uniform_row(&self.uniforms[0],material)
    }
    pub(crate) fn apply_scene_uniforms(&self,appearance:&mut NativeRenderAppearance,scene:&rw_render_contracts::wire::WireSceneSnapshot)->Result<(),String>{
        let owners=scene.instances.iter().map(|i|appearance.assignments.get(&i.id).cloned()).collect::<Vec<_>>();
        self.apply_owner_uniforms(appearance,&owners)
    }
    pub(crate) fn apply_owner_uniforms(&self,appearance:&mut NativeRenderAppearance,owners:&[Option<String>])->Result<(),String>{
        if self.uniforms.len()!=owners.len(){return Err("USS_UNIFORM_OWNER_COUNT".into());}
        if !self.uniforms.iter().any(|r|r.iter().any(Option::is_some)){return Ok(());}
        // Same immutable owner order as the compiled maps. Work on a copy so
        // an invalid owner cannot partially replace the render appearance.
        let mut materials=appearance.materials.clone();let mut unique=std::collections::BTreeMap::<&str,&UniformRow>::new();
        for (owner,row) in owners.iter().zip(&self.uniforms){
            let Some(id)=owner.as_deref() else{if row.iter().any(Option::is_some){return Err("RW_TX_MATERIAL_OWNER".into());}continue;};
            if let Some(previous)=unique.insert(id,row){if previous!=row{return Err("USS_UNIFORM_OWNER_PARITY".into());}}
        }
        for (id,row) in unique{if row.iter().all(Option::is_none){continue;}
            let mut matching=materials.iter_mut().filter(|m|m.id==id);let material=matching.next().ok_or("RW_TX_MATERIAL_OWNER")?;if matching.next().is_some(){return Err("RW_TX_MATERIAL_OWNER".into());}
            apply_uniform_row(row,material)?;
        }
        appearance.materials=materials;Ok(())
    }
    /// Composition Runtime hands off a fully bound scene, not a second graph.
    pub(crate) fn from_bound_execution(bound:rw_texture_compiler::BoundMaterialPacket)->Result<Self,String>{
        let indexed=bound.indexed().cloned();let (images,records,execution)=bound.into_parts();let uniforms=vec![[None;6];records.len()];let out=Self{images,records,execution,uniforms,indexed};out.validate_prepared()?;Ok(out)
    }
    #[cfg(all(windows,feature="native-composition-wry"))]
    pub(crate) fn resident_preview_packet(&self)->Result<TypedMaterialPacket<'_>,String>{
        if self.records.len()!=1{return Err("USS_PREVIEW_OWNER".into());}
        if self.images.is_empty(){return self.packet();}
        TypedMaterialPacket::new_indexed_scene(&self.images,&self.records,BUDGET,true,self.execution.as_ref(),self.indexed.as_deref()).map_err(str::to_owned)
    }
}

/// Complete the same canonical table for graph-free owners, including the
/// default-neutral owner. Existing graph rows are copied exactly, not resolved
/// a second time. Imported maps and direct Uniform bindings retain precedence.
/// No dummy images, synthetic graph nodes, or second packet ABI.
pub(crate) fn complete_indexed_owners(packet:Option<CompiledWorkspaceScene>,profiles:&[Option<&serde_json::Value>])->Result<Option<CompiledWorkspaceScene>,String>{
    if profiles.is_empty(){return Ok(packet);}
    if profiles.len()>rw_kernel_gpu::compiled_material_packet::MAX_INSTANCES{return Err("RW_TX_PROPERTY_OWNER_COUNT".into());}
    let mut scene=packet.unwrap_or_else(||CompiledWorkspaceScene{images:vec![],records:vec![MaterialInstance{slots:[MaterialMap::NONE;6]};profiles.len()],execution:None,uniforms:vec![[None;6];profiles.len()],indexed:None});
    if scene.records.len()!=profiles.len()||scene.uniforms.len()!=profiles.len(){return Err("RW_TX_PROPERTY_OWNER_PARITY".into());}
    scene.indexed=rw_texture_compiler::complete_owner_table(scene.indexed.take(),&scene.records,&scene.uniforms,scene.execution.as_ref(),scene.images.len(),profiles)?;
    if !scene.has_gpu_packet()&&!scene.uniforms.iter().any(|r|r.iter().any(Option::is_some)){return Ok(None);}
    scene.validate_prepared()?;Ok(Some(scene))
}

#[cfg(test)]
mod standalone_indexed_tests{
    use super::*;
    #[test]fn pcs_material_s196_canonical_owner_completion_preview_scene_parity(){
        use rw_kernel_gpu::property_index_table as ix;
        let a=rw_material_system::material_definition::empty_surface();let mut b=a.clone();b["properties"]["base_color"]=serde_json::json!([0.25,0.5,0.75]);
        let connection=rw_material_system::generator_sources::GeneratorConnection{instance_id:"fixture".into(),output_id:"rough".into(),material_id:"user:b".into(),input:"specular_roughness".into(),channels:"r".into()};
        let direct=|owners:&[Option<&str>]|{let mut builder=NativeSceneBuilder::new(owners).unwrap();builder.bind_uniform(&connection,Constant::Float(0.625)).unwrap();builder.finish().unwrap()};
        let preview=complete_indexed_owners(direct(&[Some("user:b")]),&[Some(&b)]).unwrap().unwrap();
        let graph=complete_indexed_owners(None,&[Some(&a),None,Some(&a),None]).unwrap();
        let mixed=merge_scene_packets(direct(&[None,Some("user:b"),None,Some("user:b")]),graph).unwrap();
        let scene=complete_indexed_owners(mixed,&[Some(&a),Some(&b),Some(&a),Some(&b)]).unwrap().unwrap();
        let table=scene.indexed.as_ref().unwrap();assert!(table.all_owners_bound());assert_eq!(table.unique_count(),2);
        for id in 0..ix::PROPERTY_COUNT{assert_eq!(table.binding(1,id),preview.indexed.as_ref().unwrap().binding(0,id));assert_eq!(table.binding(1,id),table.binding(3,id));assert_eq!(table.binding(0,id),table.binding(2,id));}
        assert_eq!(table.binding(1,6).unwrap().source,ix::Source::Uniform([0.625,0.,0.,0.]));
        scene.packet().unwrap().with_host_request(|r|{assert!(r.maps.is_null());assert!(!r.indexed.is_null());assert_eq!((r.instance_count,r.image_count),(4,0));});
        scene.packet().unwrap().with_request(|r|assert!(!r.maps.is_null()));
        let shared=table.clone();let scene=complete_indexed_owners(Some(scene),&[Some(&a),Some(&b),Some(&a),Some(&b)]).unwrap().unwrap();assert!(std::sync::Arc::ptr_eq(&shared,scene.indexed.as_ref().unwrap()));
        let legacy=complete_indexed_owners(None,&[Some(&a),None]).unwrap().unwrap();legacy.packet().unwrap().with_host_request(|r|assert!(!r.maps.is_null()));
        let conflict=complete_indexed_owners(None,&[Some(&b)]).unwrap();assert!(merge_scene_packets(direct(&[Some("user:b")]),conflict).is_err());
        let mut off=b;off["groupModes"]["Coat"]=serde_json::json!("OFF");let mut builder=NativeSceneBuilder::new(&[Some("user:b")]).unwrap();let mut c=connection;c.input="coat_weight".into();builder.bind_uniform(&c,Constant::Float(0.4)).unwrap();assert!(complete_indexed_owners(builder.finish().unwrap(),&[Some(&off)]).is_err());
    }
    #[test]fn pcs_material_s196_uniform_owner_projection_is_atomic(){
        let mut material=NativePreviewMaterial{id:"user:a".into(),base_color_linear:[0.5;3],metallic:0.,roughness:0.4,clearcoat:0.,emission_strength:0.,emission_color_linear:None,optical_profile:None};let before=material.clone();
        assert!(apply_uniform_row(&[Some(Constant::Color([0.2;3])),Some(Constant::Float(2.)),None,None,None,None],&mut material).is_err());assert_eq!(material,before);
        let mut appearance:NativeRenderAppearance=serde_json::from_value(serde_json::json!({"materials":[material],"assignments":{},"lighting":{"mode":"STUDIO","exposure":0.,"environment":1.,"key":1.,"fill":1.,"rim":1.,"ambient":1.}})).unwrap();let original=appearance.clone();
        let mut packet=CompiledWorkspaceScene{images:vec![],records:vec![MaterialInstance{slots:[MaterialMap::NONE;6]};2],execution:None,uniforms:vec![[None,None,Some(Constant::Float(0.25)),None,None,None],[None,None,Some(Constant::Float(0.75)),None,None,None]],indexed:None};
        assert!(packet.apply_owner_uniforms(&mut appearance,&[Some("user:a".into()),Some("user:a".into())]).is_err());assert_eq!(appearance,original);
        packet.uniforms[1]=packet.uniforms[0];assert!(packet.apply_owner_uniforms(&mut appearance,&[Some("user:a".into()),Some("user:missing".into())]).is_err());assert_eq!(appearance,original);
        packet.apply_owner_uniforms(&mut appearance,&[Some("user:a".into()),Some("user:a".into())]).unwrap();assert_eq!(appearance.materials[0].roughness,0.25);
    }

    #[test]fn ordinary_default_and_distinct_rows_without_images(){
        let a=rw_material_system::material_definition::empty_surface();let mut b=a.clone();b["properties"]["base_color"]=serde_json::json!([0.25,0.5,0.75]);
        let s=complete_indexed_owners(None,&[Some(&a),Some(&b),Some(&a)]).unwrap().unwrap();
        assert!(s.is_indexed_only());let t=s.indexed.as_ref().unwrap();assert_eq!(t.unique_count(),2);assert_eq!(t.owner_count(),3);
        assert_eq!(t.binding(1,1).unwrap().source,rw_kernel_gpu::property_index_table::Source::Uniform([0.25,0.5,0.75,0.]));
        assert!(s.packet().is_ok());
    }
    #[test]fn optical_owner_is_indexed_and_exact(){
        let mut glass=rw_material_system::material_definition::empty_surface();
        glass["properties"]["transmission_weight"]=serde_json::json!(1.0);
        glass["properties"]["specular_roughness"]=serde_json::json!(0.0);
        let neutral=rw_material_system::material_definition::empty_surface();
        let s=complete_indexed_owners(None,&[Some(&neutral),Some(&glass),None,Some(&glass)]).unwrap().unwrap();
        assert!(s.is_indexed_only());assert!(s.verify_optical_owner(1,&glass).is_ok());assert!(s.verify_optical_owner(3,&glass).is_ok());
        assert!(s.verify_optical_owner(0,&glass).is_err());assert!(s.verify_optical_owner(2,&glass).is_err());assert!(s.verify_optical_owner(4,&glass).is_err());
        let mut changed=glass.clone();changed["properties"]["specular_ior"]=serde_json::json!(1.7);
        assert!(s.verify_optical_owner(1,&changed).is_err());
    }
}

/// Shared bounded artifact table for all scene sources. Exact key reuse also
/// checks descriptor and payload; the existing GPU residency owns lifetime.
#[derive(Default)]
struct ArtifactTable {
    images:Vec<CompiledTextureArtifact>, tight:u64, copy:u64,
}
impl ArtifactTable {
    fn remaining(&self)->ArtifactBudget{ArtifactBudget{max_tight:BUDGET.max_total_tight-self.tight,max_copy:BUDGET.max_total_copy-self.copy}}
    fn remaining_images(&self)->usize{rw_kernel_gpu::compiled_material_packet::MAX_IMAGES-self.images.len()}
    fn insert(&mut self,artifact:CompiledTextureArtifact)->Result<u32,String>{
        rw_texture_compiler::intern_prepared_artifact(&mut self.images,artifact,BUDGET,&mut self.tight,&mut self.copy).map_err(str::to_owned)
    }
}
/// One scene carrier for directly compiled Generator fields. No synthetic
/// WorkspaceTextureSource or transient bundle is constructed.
pub(crate) struct NativeSceneBuilder<'a>{
    owners:std::collections::BTreeMap<&'a str,Vec<usize>>,
    table:ArtifactTable, records:Vec<MaterialInstance>,uniforms:Vec<UniformRow>,
}
impl<'a> NativeSceneBuilder<'a>{
    pub(crate) fn new(owners:&[Option<&'a str>])->Result<Self,String>{
        if owners.len()>rw_kernel_gpu::compiled_material_packet::MAX_INSTANCES{return Err("RW_TX_SCENE_COUNT".into());}
        let mut grouped=std::collections::BTreeMap::<&str,Vec<usize>>::new();
        for (row,owner) in owners.iter().enumerate(){if let Some(id)=owner{grouped.entry(*id).or_default().push(row);}}
        Ok(Self{owners:grouped,table:Default::default(),records:vec![MaterialInstance{slots:[MaterialMap::NONE;6]};owners.len()],uniforms:vec![[None;6];owners.len()]})
    }
    pub(crate) fn remaining(&self)->ArtifactBudget{self.table.remaining()}
    pub(crate) fn remaining_images(&self)->usize{self.table.remaining_images()}
    pub(crate) fn insert(&mut self,artifact:CompiledTextureArtifact)->Result<u32,String>{self.table.insert(artifact)}
    pub(crate) fn bind_uniform(&mut self,c:&rw_material_system::generator_sources::GeneratorConnection,value:Constant)->Result<(),String>{
        let slot=INPUTS.iter().position(|&s|s==c.input).ok_or("RW_TX_MATERIAL_SLOT")?;
        if !uniform_slot(slot,value){return Err("USS_UNIFORM_SLOT_TYPE".into());}
        let rows=self.owners.get(c.material_id.as_str()).ok_or("RW_TX_MATERIAL_OWNER")?;
        for &row in rows{if self.uniforms[row][slot].is_some()||self.records[row].slots[slot]!=MaterialMap::NONE{return Err("USS_CONNECTION_INVALID_OR_OCCUPIED".into());}}
        for &row in rows{self.uniforms[row][slot]=Some(value);}Ok(())
    }
    pub(crate) fn bind(&mut self,i:&rw_material_system::generator_sources::GeneratorInstance,c:&rw_material_system::generator_sources::GeneratorConnection,boundary:&str,index:u32)->Result<(),String>{
        let slot=INPUTS.iter().position(|&s|s==c.input).ok_or("RW_TX_MATERIAL_SLOT")?;
        let image=self.table.images.get(index as usize).ok_or("USS_IMAGE_INDEX")?;
        if image.request().semantic!=SEMANTICS[slot]{return Err("RW_TX_MATERIAL_SLOT_SEMANTIC".into());}
        let uv=i.uv_transform().unwrap_or_default();let (sin,cos)=uv.rotation_deg.to_radians().sin_cos();
        let map=MaterialMap{image_index:index,repeat_mm:i.tile_size_mm[0] as f32,repeat_v_mm:i.tile_size_mm[1] as f32,
            channel:u32::from(slot==4&&image.request().encoding==SampleEncoding::NormalXyUnorm),factor:1.0,bias:0.0,
            cos_rotation:cos as f32,sin_rotation:sin as f32,offset_u:uv.offset_u as f32,offset_v:uv.offset_v as f32,
            address_mode:i.address_mode(boundary).map_or(0,|m|m.native_code())};
        let rows=self.owners.get(c.material_id.as_str()).ok_or("RW_TX_MATERIAL_OWNER")?;
        for &row in rows{if self.uniforms[row][slot].is_some()||self.records[row].slots[slot]!=MaterialMap::NONE{return Err("USS_CONNECTION_INVALID_OR_OCCUPIED".into());}}
        for &row in rows{self.records[row].slots[slot]=map;}Ok(())
    }
    pub(crate) fn finish(self)->Result<Option<CompiledWorkspaceScene>,String>{
        if self.table.images.is_empty()&&!self.uniforms.iter().any(|r|r.iter().any(Option::is_some)){return Ok(None);}
        let result=CompiledWorkspaceScene{images:self.table.images,records:self.records,execution:None,uniforms:self.uniforms,indexed:None};result.validate_prepared()?;Ok(Some(result))
    }
}

pub(crate) fn prepare_project_scene_for_owners(service:&TextureCompilerService,d:&WorkspacePreviewDrafts,users:&std::collections::BTreeSet<&str>,owners:&[Option<&str>],pilot:&mut rw_pilot_client::PilotClient)->Result<Option<CompiledWorkspaceScene>,String>{
    prepare_scene_inner(service,d,users,owners,|_|Err::<Vec<u8>,String>("RW_TX_PROJECT_SOURCE_ONLY".into()),Some(pilot))
}
#[cfg(test)]
pub(crate) fn prepare_scene_for_owners(service:&TextureCompilerService,d:&WorkspacePreviewDrafts,users:&std::collections::BTreeSet<&str>,owners:&[Option<&str>],fetch:impl FnMut(&str)->Result<Vec<u8>,String>)->Result<Option<CompiledWorkspaceScene>,String>{
    prepare_scene_inner(service,d,users,owners,fetch,None)
}
fn prepare_scene_inner<B:AsRef<[u8]>>(service:&TextureCompilerService,d:&WorkspacePreviewDrafts,users:&std::collections::BTreeSet<&str>,owners:&[Option<&str>],mut fetch:impl FnMut(&str)->Result<B,String>,mut project:Option<&mut rw_pilot_client::PilotClient>)->Result<Option<CompiledWorkspaceScene>,String>{
    use std::collections::{BTreeMap,BTreeSet};
    if d.assets.is_empty()||d.assets.len()>1024||d.bindings.is_empty()||d.bindings.len()>rw_material_system::generator_sources::MAX_CONNECTIONS||owners.len()>20000{return Err("RW_TX_SCENE_COUNT".into());}
    let mut assets=BTreeMap::new();let mut used=BTreeSet::new();let mut groups:BTreeMap<&str,Vec<ProjectTextureBinding>>=BTreeMap::new();let mut slots=BTreeSet::new();
    for a in &d.assets{if !a.identity_valid()||assets.insert(a.id.as_str(),a).is_some(){return Err("RW_TX_SCENE_SOURCE_IDENTITY".into());}}
    for b in &d.bindings{
        let a=assets.get(b.asset_id.as_str()).ok_or("RW_TX_SCENE_SOURCE_MISSING")?;
        if !users.contains(b.material_id.as_str())||!slots.insert((b.material_id.as_str(),b.input.as_str()))||!a.allows(b){return Err("RW_TX_SCENE_BINDING".into());}
        used.insert(b.asset_id.as_str());groups.entry(b.material_id.as_str()).or_default().push(b.clone());
    }
    if used.len()!=assets.len(){return Err("RW_TX_SCENE_UNUSED_SOURCE".into());}
    // Validate all assigned mappings before fetching the first owner. Unassigned
    // sources remain deferred and never cause a resource read.
    for id in owners.iter().flatten().copied().collect::<BTreeSet<_>>(){if let Some(bs)=groups.get(id){validate_mapping_group(bs)?;}}
    let mut table=ArtifactTable::default();let mut records=Vec::new();let mut by_owner=BTreeMap::new();let mut by_lane:BTreeMap<(String,String,String),u32>=BTreeMap::new();
    for &owner in owners{
        let Some((id,bindings))=owner.and_then(|id|groups.get(id).map(|b|(id,b))) else{records.push(MaterialInstance{slots:[MaterialMap::NONE;6]});continue};
        if let Some(record)=by_owner.get(id){records.push(*record);continue;}
        let local_ids=bindings.iter().map(|b|b.asset_id.as_str()).collect::<BTreeSet<_>>();
        let local_assets=local_ids.iter().map(|id|assets.get(id).map(|a|(**a).clone()).ok_or("RW_TX_SCENE_SOURCE_MISSING")).collect::<Result<Vec<_>,_>>()?;
        let local=WorkspacePreviewDrafts{assets:local_assets,bindings:bindings.clone()};
        let (receipts,validated)=validate_preview_inputs(&local)?;
        let mut record=MaterialInstance{slots:[MaterialMap::NONE;6]};
        let pending=validated.iter().filter(|(_,b)|!by_lane.contains_key(&(b.asset_id.clone(),b.input.clone(),b.channels.clone()))).cloned().collect::<Vec<_>>();
        if !pending.is_empty(){
            // Prepare only missing lanes, grouped by owner so the existing bundle
            // receipt/read coalescing remains effective across multiple outputs.
            let prepared=prepare_verified(service,&pending,&mut fetch,||false,Some(&receipts),project.as_deref_mut())?;
            let prepared_record=prepared.records[0];let mut remap=Vec::new();
            for artifact in prepared.images{remap.push(table.insert(artifact)?);}
            for (_,b) in pending{let slot=INPUTS.iter().position(|&s|s==b.input).ok_or("RW_TX_MATERIAL_SLOT")?;let i=*remap.get(prepared_record.slots[slot].image_index as usize).ok_or("RW_TX_SCENE_ARTIFACT_MISSING")?;by_lane.insert((b.asset_id,b.input,b.channels),i);}
        }
        for (_,binding) in validated{
            let slot=INPUTS.iter().position(|&s|s==binding.input).ok_or("RW_TX_MATERIAL_SLOT")?;
            let lane=(binding.asset_id.clone(),binding.input.clone(),binding.channels.clone());
            let index=*by_lane.get(&lane).ok_or("RW_TX_SCENE_ARTIFACT_MISSING")?;
            let mut mapped=map(&binding,index)?;
            if slot==4&&table.images[index as usize].request().encoding==SampleEncoding::NormalXyUnorm{mapped.channel=1;}
            record.slots[slot]=mapped;
        }
        by_owner.insert(id,record);records.push(record);
    }
    if table.images.is_empty(){return Ok(None);}
    let uniforms=vec![[None;6];records.len()];let result=CompiledWorkspaceScene{images:table.images,records,execution:None,uniforms,indexed:None};result.validate_prepared()?;Ok(Some(result))
}

/// One transient image in the common material packet. No persistent CAS or
/// project DDS write. Native preview caller keeps at most one prepared result.
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn prepare_image_draft(service:&TextureCompilerService,bytes:&[u8],key:&str,input:&str,channels:&str,cancelled:impl FnMut()->bool)->Result<CompiledWorkspaceMaterial,String>{
    let slot=INPUTS.iter().position(|&s|s==input).ok_or("RW_TX_MATERIAL_SLOT")?;
    let reference=WorkspaceTextureRef{bundle_key:key.into(),output:"image".into()};
    let (binding,provider)=resolve_for_slot(bytes,&reference,input,channels,80*1024*1024)?;
    let source=WorkspaceTextureSource{bundle_key:key.into(),output:"image".into(),semantic:binding.semantic.clone(),encoding:binding.encoding.clone()};
    let asset_id=source.asset_id().map_err(|e|e.message)?;
    if !source.allows(input,channels){return Err("RW_TX_MATERIAL_SOURCE".into());}
    let b=ProjectTextureBinding{material_id:"user:generator-preview".into(),input:input.into(),asset_id,channels:channels.into(),repeat_mm:100.0,repeat_v_mm:None,mapping_set:None,value_transform:None,normal_strength:None,uv_transform:None,address_mode:None};
    let s=settings(slot,channels)?;
    let artifact=service.compile_transient(&provider,&binding.reference,s,cancelled).map_err(|e|format!("RW_TX_DRAFT_COMPILE:{e:?}"))?;
    let mut slots=[MaterialMap::NONE;6];slots[slot]=map(&b,0)?;
    let result=CompiledWorkspaceMaterial{images:vec![artifact],records:[MaterialInstance{slots}],statuses:vec![]};result.packet()?;Ok(result)
}

/// Merge independently authorized static and evaluated carriers into one existing
/// scene packet using the shared bounded image table. Exact compile keys are
/// only reused after comparing descriptors and payloads.
pub(crate) fn merge_scene_packets(a:Option<CompiledWorkspaceScene>,b:Option<CompiledWorkspaceScene>)->Result<Option<CompiledWorkspaceScene>,String>{
    let (a,b)=match (a,b){(Some(a),Some(b))=>(a,b),(Some(a),None)|(None,Some(a))=>return Ok(Some(a)),(None,None)=>return Ok(None)};
    // One dynamic table originates from the same live preparation; static
    // maps merge into its artifact table with exact index remapping.
    if a.execution.is_some()&&b.execution.is_some(){return Err("RW_TX_DYNAMIC_SCENE_MERGE_USE_COMPLETE_BOUND_PACKET".into());}
    if a.records.len()!=b.records.len(){return Err("USS_SCENE_RECORD_COUNT".into());}
    let mut table=ArtifactTable::default();let mut records=a.records;let mut indices=Vec::new();
    let mut uniforms=a.uniforms;
    for (row,other) in uniforms.iter_mut().zip(b.uniforms){for (slot,incoming) in row.iter_mut().zip(other){if incoming.is_some(){if slot.is_some(){return Err("USS_CONNECTION_INVALID_OR_OCCUPIED".into());}*slot=incoming;}}}
    let mut a_indices=Vec::new();for artifact in a.images{a_indices.push(table.insert(artifact)?);}
    // Preserve existing fixed row order even if a future caller provides
    // duplicated artifact identities in the first packet.
    for record in &mut records{for slot in &mut record.slots{if slot.image_index!=u32::MAX{slot.image_index=*a_indices.get(slot.image_index as usize).ok_or("USS_IMAGE_INDEX")?;}}}
    for artifact in b.images{indices.push(table.insert(artifact)?);}
    for (record,other) in records.iter_mut().zip(b.records){for (slot,mut incoming) in record.slots.iter_mut().zip(other.slots){
        if incoming.image_index==u32::MAX{continue;}if slot.image_index!=u32::MAX{return Err("USS_CONNECTION_INVALID_OR_OCCUPIED".into());}
        incoming.image_index=*indices.get(incoming.image_index as usize).ok_or("USS_IMAGE_INDEX")?;*slot=incoming;
    }}
    let program_count=a.execution.as_ref().or(b.execution.as_ref()).map_or(0,|e|e.spans().len());
    let indexed=match (a.indexed,b.indexed){(Some(t),None)=>Some((t,&a_indices)),(None,Some(t))=>Some((t,&indices)),(None,None)=>None,_=>return Err("RW_TX_INDEXED_SCENE_MERGE_USE_COMPLETE_BOUND_PACKET".into())}.map(|(t,remap)|t.remap_images(remap,table.images.len(),program_count).map(std::sync::Arc::new).map_err(str::to_owned)).transpose()?;
    let execution=match (a.execution,b.execution){
        (Some(e),None)=>Some((e,&a_indices)),(None,Some(e))=>Some((e,&indices)),(None,None)=>None,
        _=>return Err("RW_TX_DYNAMIC_SCENE_MERGE_USE_COMPLETE_BOUND_PACKET".into()),
    }.map(|(e,remap)|->Result<exec::Execution,String>{
        let sources=e.sources().iter().map(|&i|remap.get(i as usize).copied().ok_or("USS_IMAGE_INDEX".to_owned())).collect::<Result<Vec<_>,_>>()?;
        match indexed.as_deref(){Some(t)=>exec::Execution::new_indexed(e.records().to_vec(),e.spans().to_vec(),e.slots().to_vec(),sources,t),None=>exec::Execution::new(e.records().to_vec(),e.spans().to_vec(),e.slots().to_vec(),sources)}.map_err(str::to_owned)
    }).transpose()?;
    let result=CompiledWorkspaceScene{images:table.images,records,execution,uniforms,indexed};result.validate_prepared()?;Ok(Some(result))
}
/// Diagnostics for candidate admission without publishing GPU state.
pub(crate) fn scene_packet_counts(p:&Option<CompiledWorkspaceScene>)->(usize,usize){p.as_ref().map_or((0,0),|p|(p.images.len(),p.records.len()))}
