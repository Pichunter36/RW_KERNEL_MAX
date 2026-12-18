//! TA.2c: common typed material transport candidate. The existing V8 shader
//! records are preserved; images are borrowed compiled artifacts, never RGBA32F
//! projections. No actual renderer export or GPU ownership in this module.
use crate::{compiled_texture::{CompiledTextureArtifact, Semantic},compiled_texture_ffi::{ArtifactFfiRequest,NativeStageBudget,ARTIFACT_FFI_ABI},compiled_texture_staging::NativeArtifactStage,typed_texture::{SampleEncoding,TextureFormat,TextureResult,validate_carrier}};
use std::collections::BTreeSet;
use crate::material_execution::{Execution,Request as ExecutionRequest};
pub const MATERIAL_PACKET_ABI:u32=0x00030004;
pub const MAX_IMAGES:usize=112;
pub const MAX_BINDINGS:usize=768;
pub const MAX_INSTANCES:usize=20000;
pub const INPUTS:[&str;6]=["base_color","base_metalness","specular_roughness","coat_weight","geometry_normal","emission_color"];
pub const SEMANTICS:[Semantic;6]=[Semantic::BaseColor,Semantic::Metalness,Semantic::Roughness,Semantic::CoatWeight,Semantic::NormalTs,Semantic::EmissionColor];
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct MaterialMap{pub image_index:u32,pub repeat_mm:f32,pub channel:u32,pub factor:f32,pub bias:f32,pub cos_rotation:f32,pub sin_rotation:f32,pub offset_u:f32,pub offset_v:f32,pub address_mode:u32,pub repeat_v_mm:f32}
impl MaterialMap{pub const NONE:Self=Self{image_index:u32::MAX,repeat_mm:0.0,channel:0,factor:1.0,bias:0.0,cos_rotation:1.0,sin_rotation:0.0,offset_u:0.0,offset_v:0.0,address_mode:0,repeat_v_mm:0.0};}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct MaterialInstance{pub slots:[MaterialMap;6]}
#[repr(C)]
pub struct MaterialImage{pub artifact:ArtifactFfiRequest,pub semantic:u32,pub reserved:u32}
#[repr(C)]
pub struct MaterialPacketRequest{pub size:u32,pub abi:u32,pub image_count:u32,pub instance_count:u32,pub images:*const MaterialImage,pub maps:*const MaterialInstance,pub max_total_tight:u64,pub max_total_copy:u64,pub execution:*const ExecutionRequest,pub indexed:*const u8,pub indexed_size:u64}
const _:()={assert!(std::mem::size_of::<MaterialMap>()==44);assert!(std::mem::size_of::<MaterialInstance>()==264);assert!(std::mem::size_of::<MaterialImage>()==104);assert!(std::mem::size_of::<MaterialPacketRequest>()==72);assert!(std::mem::offset_of!(MaterialPacketRequest,max_total_tight)==32);assert!(std::mem::offset_of!(MaterialPacketRequest,indexed)==56);assert!(std::mem::offset_of!(MaterialPacketRequest,indexed_size)==64);};
#[derive(Clone,Copy,Debug)]
pub struct PacketBudget{pub image:NativeStageBudget,pub max_total_tight:u64,pub max_total_copy:u64}
fn compatible(slot:usize,a:&CompiledTextureArtifact)->bool{
    let r=a.request();r.semantic==SEMANTICS[slot]&&match slot{
        0|5=>r.encoding==SampleEncoding::SrgbColor&&matches!(r.format,TextureFormat::Rgba8Srgb|TextureFormat::Bc7Srgb),
        1|2|3=>r.encoding==SampleEncoding::ScalarData&&matches!(r.format,TextureFormat::R8Unorm|TextureFormat::Bc4Unorm),
        4=>matches!((r.encoding,r.format),(SampleEncoding::NormalXyzUnorm,TextureFormat::Rgba8Unorm)|(SampleEncoding::NormalXyUnorm,TextureFormat::Bc5Unorm)),
        _=>false,
    }
}
fn valid_map(m:&MaterialMap,slot:usize)->bool{
    if m.image_index==u32::MAX{return *m==MaterialMap::NONE;}
    (m.channel==0||(slot==4&&m.channel==1))&&(1.0..=10000.0).contains(&m.repeat_mm)&&(1.0..=10000.0).contains(&m.repeat_v_mm)&&
    (0.0..=1.0).contains(&m.bias)&&(-1e-7..=1.0000001).contains(&(m.factor+m.bias))&&
    (slot!=4||((0.0..=1.0).contains(&m.factor)&&m.bias==0.0))&&
    m.cos_rotation.is_finite()&&m.sin_rotation.is_finite()&&(m.cos_rotation*m.cos_rotation+m.sin_rotation*m.sin_rotation-1.0).abs()<=1e-5&&
    (-1.0..=1.0).contains(&m.offset_u)&&(-1.0..=1.0).contains(&m.offset_v)&&m.address_mode<=2
}
/// One resource admission path for initial and late indexed attachment.
/// Exact compatibility parity remains mandatory. Only unbound owners may
/// contribute legacy map references; canonical rows own their Fixed resources.
fn collect_owner_resources(images:&[CompiledTextureArtifact],maps:&[MaterialInstance],execution:Option<&Execution>,indexed:Option<&crate::property_index_table::IndexedPropertyTable>)->TextureResult<()> {
    let mut used=vec![false;images.len()];
    if let Some(table)=indexed{table.validate_projection(maps,images.len(),execution)?;}
    for (owner,instance) in maps.iter().enumerate(){
        if indexed.is_some_and(|table|table.binding(owner,0).is_some()){continue;}
        for (slot,m) in instance.slots.iter().enumerate(){
            if !valid_map(m,slot){return Err("RW_TX_MATERIAL_MAPPING");}
            if m.image_index==u32::MAX{continue;}
            let a=images.get(m.image_index as usize).ok_or("RW_TX_MATERIAL_INDEX")?;
            if !compatible(slot,a)||m.channel!=u32::from(slot==4&&a.request().encoding==SampleEncoding::NormalXyUnorm){return Err("RW_TX_MATERIAL_SLOT_SEMANTIC");}
            used[m.image_index as usize]=true;
        }
    }
    if let Some(table)=indexed{
        table.mark_fixed_images(images,&mut used)?;
        if let Some(e)=execution{e.validate_indexed_scene(images,maps,&mut used,table)?;}
    }else if let Some(e)=execution{e.validate_scene(images,maps,&mut used)?;}
    if used.iter().any(|v|!*v){return Err("RW_TX_MATERIAL_UNUSED_IMAGE");}
    Ok(())
}
// Common artifact staging for ordinary and private contextual candidates.
fn stage_images<'a>(images:&'a [CompiledTextureArtifact],budget:PacketBudget,resident:bool,indexed:bool)->TextureResult<(Vec<NativeArtifactStage<'a>>,Vec<u32>)>{
        let mut keys=BTreeSet::new();let mut stages=Vec::new();let mut semantics=Vec::new();let mut tight=0u64;let mut copy=0u64;
        for a in images{
            let physical=matches!(a.request().mip,crate::compiled_texture::MipRecipe::Physical(_));
            if physical&&!(indexed&&matches!(a.request().mip,crate::compiled_texture::MipRecipe::Physical(rw_material_contracts::physical_field::PhysicalField::CoatIor|rw_material_contracts::physical_field::PhysicalField::SpecularIor|rw_material_contracts::physical_field::PhysicalField::SpecularWeight))){return Err("RW_TX_PHYSICAL_TARGET_UNQUALIFIED");}
            if physical&&!resident{crate::compiled_texture::validate_artifact(a.request(),a.descriptor(),a.payload(),budget.image.carrier)?;}
            let s=if resident||physical{NativeArtifactStage::from_immutable(a)}else{NativeArtifactStage::new(a,budget.image.carrier)?};
            if s.header().width>4096||s.header().height>4096||!keys.insert(*s.compile_key()){return Err("RW_TX_MATERIAL_IMAGE_IDENTITY");}
            let layout=validate_carrier(s.header(),s.mips(),s.payload().len() as u64,budget.image.carrier.max_tight,budget.image.carrier.max_copy)?;
            tight=tight.checked_add(layout.tight_bytes).filter(|v|*v<=budget.max_total_tight).ok_or("RW_TX_MATERIAL_TOTAL_BUDGET")?;
            copy=copy.checked_add(layout.copy_bytes).filter(|v|*v<=budget.max_total_copy).ok_or("RW_TX_MATERIAL_TOTAL_BUDGET")?;
            semantics.push(a.request().semantic as u32);stages.push(s);
        }
    Ok((stages,semantics))
}
/// Ownership stays with the caller. A packet is admitted atomically; unused
/// or duplicate images and incorrect slot semantics cannot enter native code.
pub struct TypedMaterialPacket<'a>{images:&'a [CompiledTextureArtifact],stages:Vec<NativeArtifactStage<'a>>,semantics:Vec<u32>,maps:&'a [MaterialInstance],budget:PacketBudget,execution:Option<&'a Execution>,indexed:Option<&'a crate::property_index_table::IndexedPropertyTable>}
impl<'a> TypedMaterialPacket<'a>{
    pub fn new(images:&'a [CompiledTextureArtifact],maps:&'a [MaterialInstance],budget:PacketBudget)->TextureResult<Self>{
        Self::build(images,maps,budget,false,None,None)
    }
    /// Preview only: reuse sealed immutable artifacts; all metadata/slot/budget
    /// checks still run. Native cold ingress independently hashes the bytes.
    pub fn new_resident_preview(images:&'a [CompiledTextureArtifact],maps:&'a [MaterialInstance],budget:PacketBudget)->TextureResult<Self>{
        Self::build(images,maps,budget,true,None,None)
    }
    /// Managed scene transport from sealed artifacts. No external receipt or
    /// caller-supplied digest can construct CompiledTextureArtifact unchecked.
    /// Per-packet carrier/slot/budget admission remains; native cold ingress
    /// independently verifies bytes. The conventional new() stays available.
    pub fn new_verified_scene(images:&'a [CompiledTextureArtifact],maps:&'a [MaterialInstance],budget:PacketBudget)->TextureResult<Self>{
        Self::build(images,maps,budget,true,None,None)
    }
    /// Same artifact residency and owner records, with an optional bounded
    /// sampled execution table. No parallel texture transport.
    pub fn new_with_execution(images:&'a [CompiledTextureArtifact],maps:&'a [MaterialInstance],budget:PacketBudget,execution:&'a Execution)->TextureResult<Self>{
        Self::build(images,maps,budget,false,Some(execution),None)
    }
    pub fn new_verified_execution_scene(images:&'a [CompiledTextureArtifact],maps:&'a [MaterialInstance],budget:PacketBudget,execution:&'a Execution)->TextureResult<Self>{
        Self::build(images,maps,budget,true,Some(execution),None)
    }
    /// Atomic bank admission, before requiring any resource to be live in V8.
    pub fn new_indexed_scene(images:&'a [CompiledTextureArtifact],maps:&'a [MaterialInstance],budget:PacketBudget,resident:bool,execution:Option<&'a Execution>,indexed:Option<&'a crate::property_index_table::IndexedPropertyTable>)->TextureResult<Self>{
        Self::build(images,maps,budget,resident,execution,indexed)
    }
    fn build(images:&'a [CompiledTextureArtifact],maps:&'a [MaterialInstance],budget:PacketBudget,resident:bool,execution:Option<&'a Execution>,indexed:Option<&'a crate::property_index_table::IndexedPropertyTable>)->TextureResult<Self>{
        if images.is_empty()||images.len()>MAX_IMAGES||maps.is_empty()||maps.len()>MAX_INSTANCES||budget.image.max_texture_allocation==0||budget.image.max_upload_allocation==0{return Err("RW_TX_MATERIAL_COUNT_OR_BUDGET");}
        let (stages,semantics)=stage_images(images,budget,resident,indexed.is_some())?;
        collect_owner_resources(images,maps,execution,indexed)?;
        Ok(Self{images,stages,semantics,maps,budget,execution,indexed})
    }
    /// Zero-image packet is admitted only with a nonempty canonical indexed
    /// table. No dummy image, map or dynamic program is manufactured.
    pub fn new_indexed_uniform(maps:&'a [MaterialInstance],budget:PacketBudget,table:&'a crate::property_index_table::IndexedPropertyTable)->TextureResult<Self>{
        if maps.is_empty()||maps.len()>MAX_INSTANCES||table.unique_count()==0||budget.image.max_texture_allocation==0||budget.image.max_upload_allocation==0||maps.iter().any(|m|m.slots.iter().any(|s|*s!=MaterialMap::NONE)){return Err("RW_TX_MATERIAL_COUNT_OR_BUDGET");}
        table.validate_projection(maps,0,None)?;
        Ok(Self{images:&[],stages:vec![],semantics:vec![],maps,budget,execution:None,indexed:Some(table)})
    }
    pub fn with_indexed(mut self,indexed:Option<&'a crate::property_index_table::IndexedPropertyTable>)->TextureResult<Self>{
        if self.stages.is_empty()&&indexed.is_none_or(|t|t.unique_count()==0){return Err("RW_TX_MATERIAL_COUNT_OR_BUDGET");}
        collect_owner_resources(self.images,self.maps,self.execution,indexed)?;
        self.indexed=indexed;Ok(self)
    }
    /// Synchronous private call only; no pointer retention. Native code must
    /// independently admit the packet, hash payloads, and own fence lifetime.
    pub fn with_request<T>(&self,call:impl FnOnce(&MaterialPacketRequest)->T)->T{
        self.with_request_impl(false,call)
    }
    /// Managed scene snapshot / foreground Preview only. Low-level Raster
    /// callers must continue using with_request, which carries V8 records.
    pub fn with_host_request<T>(&self,call:impl FnOnce(&MaterialPacketRequest)->T)->T{
        self.with_request_impl(true,call)
    }
    fn with_request_impl<T>(&self,host:bool,call:impl FnOnce(&MaterialPacketRequest)->T)->T{
        let canonical=host&&self.indexed.is_some_and(|t|t.all_owners_bound());
        let b=self.budget.image;
        let images=self.stages.iter().zip(&self.semantics).map(|(s,&semantic)|ffi_image(s,semantic,b)).collect::<Vec<_>>();
        let mut execution=self.execution.map(Execution::request);
        if canonical{if let Some(e)=execution.as_mut(){e.slots=std::ptr::null();}}
        let indexed=self.indexed.map(crate::property_index_table::IndexedPropertyTable::bytes);
        let req=MaterialPacketRequest{size:std::mem::size_of::<MaterialPacketRequest>() as u32,abi:MATERIAL_PACKET_ABI,image_count:images.len() as u32,instance_count:self.maps.len() as u32,images:images.as_ptr(),maps:if canonical{std::ptr::null()}else{self.maps.as_ptr()},max_total_tight:self.budget.max_total_tight,max_total_copy:self.budget.max_total_copy,execution:execution.as_ref().map_or(std::ptr::null(),std::ptr::from_ref),indexed:indexed.as_ref().map_or(std::ptr::null(),|v|v.as_ptr()),indexed_size:indexed.as_ref().map_or(0,|v|v.len() as u64)};call(&req)
    }
}

fn ffi_image(s:&NativeArtifactStage<'_>,semantic:u32,b:NativeStageBudget)->MaterialImage{
    MaterialImage{artifact:ArtifactFfiRequest{size:std::mem::size_of::<ArtifactFfiRequest>() as u32,abi:ARTIFACT_FFI_ABI,header:s.header(),mips:s.mips().as_ptr(),count:s.mips().len() as u32,reserved:0,payload:s.payload().as_ptr(),payload_len:s.payload().len() as u64,compile_key:s.compile_key().as_ptr(),payload_sha256:s.payload_sha256().as_ptr(),max_tight:b.carrier.max_tight,max_copy:b.carrier.max_copy,max_texture_allocation:b.max_texture_allocation,max_upload_allocation:b.max_upload_allocation},semantic,reserved:0}
}
/// Private synchronous contextual candidate, NOT an ordinary scene packet.
/// No renderer export admits this yet; the native GAS snapshot must additionally
/// prove the exact scene, selectors and immutable image residency.
pub struct ContextMaterialPacket<'a>{stages:Vec<NativeArtifactStage<'a>>,semantics:Vec<u32>,budget:PacketBudget,table:&'a crate::property_index_table::IndexedPropertyTable,records:&'a [crate::material_execution::Instruction],spans:&'a [crate::material_execution::Span],sources:&'a [u32]}
impl<'a> ContextMaterialPacket<'a>{
    pub fn new(images:&'a [CompiledTextureArtifact],table:&'a crate::property_index_table::IndexedPropertyTable,records:&'a [crate::material_execution::Instruction],spans:&'a [crate::material_execution::Span],sources:&'a [u32],budget:PacketBudget)->TextureResult<Self>{
        if images.len()>MAX_IMAGES||table.owner_count()==0||table.owner_count()>MAX_INSTANCES||budget.image.max_texture_allocation==0||budget.image.max_upload_allocation==0{return Err("RW_TX_MATERIAL_COUNT_OR_BUDGET");}
        table.validate_context_resource_bank(images,records,spans,sources)?;
        let(stages,semantics)=stage_images(images,budget,true,true)?;
        Ok(Self{stages,semantics,budget,table,records,spans,sources})
    }
    pub fn with_candidate_request<T>(&self,call:impl FnOnce(&MaterialPacketRequest)->T)->T{
        let images=self.stages.iter().zip(&self.semantics).map(|(s,&semantic)|ffi_image(s,semantic,self.budget.image)).collect::<Vec<_>>();
        let indexed=self.table.bytes();
        let execution=ExecutionRequest{record_count:self.records.len() as u32,program_count:self.spans.len() as u32,source_count:self.sources.len() as u32,owner_count:0,records:self.records.as_ptr(),spans:self.spans.as_ptr(),slots:std::ptr::null(),sources:if self.sources.is_empty(){std::ptr::null()}else{self.sources.as_ptr()}};
        let req=MaterialPacketRequest{size:std::mem::size_of::<MaterialPacketRequest>() as u32,abi:MATERIAL_PACKET_ABI,image_count:images.len() as u32,instance_count:self.table.owner_count() as u32,images:if images.is_empty(){std::ptr::null()}else{images.as_ptr()},maps:std::ptr::null(),max_total_tight:self.budget.max_total_tight,max_total_copy:self.budget.max_total_copy,execution:&execution,indexed:indexed.as_ptr(),indexed_size:indexed.len() as u64};
        call(&req)
    }
}
