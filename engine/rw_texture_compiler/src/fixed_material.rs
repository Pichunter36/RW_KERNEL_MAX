//! Native U/F material roots -> existing production V8 slot representation.
//! Explicit prefilter lattice composition only; dynamic sample arithmetic is
//! not silently flattened. No scene schema, UI or alternate renderer.
use super::*;
use rw_material_system::material_ir::{prepare_fixed_slot,prepare_fixed_property_root,Constant,ExecutionPlan,FixedSlot,MetricSampling,Slot,Source};
use rw_kernel_gpu::compiled_material_packet::{MaterialMap,INPUTS};
use std::collections::BTreeMap;
use sha2::{Digest,Sha256};

fn ir_error(e:Diagnostic)->CompilerError{if e.code=="MAT_IR_CANCELLED"{CompilerError::Cancelled}else{CompilerError::MaterialIr(e)}}

#[derive(Debug)]
pub enum CompiledFixedSlot {
    Uniform(Constant),
    Sampled { artifact:CompileOutput, mapping:MetricSampling },
}
impl CompiledFixedSlot {
    /// Assign a table-local image index; TypedMaterialPacket still admits
    /// exact role, format, all maps and the aggregate payload before native IO.
    pub fn material_map(&self,index:u32)->Option<MaterialMap> {
        match self {
            Self::Uniform(_)=>None,
            Self::Sampled{mapping,artifact}=>{
                let (sin,cos)=mapping.transform.rotation_deg.to_radians().sin_cos();
                Some(MaterialMap{image_index:index,channel:u32::from(artifact.artifact.request().encoding==SampleEncoding::NormalXyUnorm),repeat_mm:mapping.repeat_mm[0] as f32,repeat_v_mm:mapping.repeat_mm[1] as f32,
                    cos_rotation:cos as f32,sin_rotation:sin as f32,offset_u:mapping.transform.offset_u as f32,offset_v:mapping.transform.offset_v as f32,
                    address_mode:mapping.address.resolve().map_or(0,|m|m.native_code()),..MaterialMap::NONE})
            }
        }
    }
}
impl TextureCompilerService {
    /// Compile a selected root or Bundle slot using the same semantic mip and
    /// artifact pipeline as ordinary materials. Source authorization and the
    /// final owner/scene commit remain caller responsibilities.
    pub fn compile_fixed_slot(&self,plan:&ExecutionPlan,root:&str,slot:Slot,sources:&BTreeMap<String,Source<'_>>,
        profile:QualityProfile,pixel_budget:u64,work_budget:u64,mut cancel:impl FnMut()->bool)->Result<CompiledFixedSlot> {
        check(&mut cancel)?;
        let prepared=prepare_fixed_slot(plan,root,slot,sources,&mut cancel).map_err(ir_error)?;
        if let FixedSlot::Uniform(c)=&prepared{return Ok(CompiledFixedSlot::Uniform(*c));}
        let slot_index=INPUTS.iter().position(|&s|s==slot.id()).ok_or(CompilerError::Invalid("RW_TX_FIXED_SLOT"))?;
        let channels=if matches!(slot,Slot::BaseColor|Slot::EmissionColor|Slot::Normal){"rgb"}else{"r"};
        let settings=material_lane_settings(slot_index,channels,profile,self.build).map_err(CompilerError::Invalid)?;
        self.compile_fixed_property_impl(prepared,slot.id(),settings,pixel_budget,work_budget,&mut cancel)
    }
    /// A named canonical property is typed by the registry, not by a V8 slot.
    /// Normalized scalar/reflectance fields reuse the existing lattice and
    /// encoder. Physical lengths, IOR, world directions and HDR carrier changes
    /// are deliberately not inferred from normalized IR types.
    pub fn compile_fixed_property(&self,plan:&ExecutionPlan,root:&str,semantic:&str,sources:&BTreeMap<String,Source<'_>>,
        profile:QualityProfile,pixel_budget:u64,work_budget:u64,mut cancel:impl FnMut()->bool)->Result<CompiledFixedSlot>{
        use rw_material_system::surface_profile::{descriptor,Kind};
        check(&mut cancel)?;
        let d=descriptor(semantic).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_UNKNOWN"))?;
        let prepared=prepare_fixed_property_root(plan,root,semantic,sources,&mut cancel).map_err(ir_error)?;
        let id=rw_material_system::surface_profile::PROPERTIES.iter().position(|p|p.id==semantic).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_UNKNOWN"))?;
        let role=rw_kernel_gpu::property_index_table::fixed_artifact_semantic(id).ok_or(CompilerError::Invalid("RW_TX_PROPERTY_FIXED_TYPE"))?;
        let color=matches!(d.kind,Kind::ReflectanceRgb|Kind::HdrRgb);
        let settings=crate::material_fields::normalized_material_settings(role,color,0,profile,self.build).map_err(CompilerError::Invalid)?;
        self.compile_fixed_property_impl(prepared,semantic,settings,pixel_budget,work_budget,&mut cancel)
    }
    fn compile_fixed_property_impl(&self,prepared:FixedSlot<'_>,semantic:&str,s:CompileSettings,
        pixel_budget:u64,work_budget:u64,mut cancel:impl FnMut()->bool)->Result<CompiledFixedSlot>{
        check(&mut cancel)?;
        let (field,mapping)=match prepared{FixedSlot::Uniform(c)=>return Ok(CompiledFixedSlot::Uniform(c)),FixedSlot::Sampled{field,mapping}=>(field,mapping)};
        let start=Instant::now();inc(&self.stats.calls);
        let result=(||{

            let [w,h]=field.dimensions();let width=u32::try_from(w).map_err(|_|CompilerError::Invalid("RW_TX_FIXED_EXTENT"))?;let height=u32::try_from(h).map_err(|_|CompilerError::Invalid("RW_TX_FIXED_EXTENT"))?;
            if s.profile==QualityProfile::Balanced&&(width%4!=0||height%4!=0){return Err(CompilerError::Invalid("RW_TX_BALANCED_BC_EXTENT"));}
            let count=u64::from(width)*u64::from(height);
            let limit=pixel_budget.min(self.limits.mip.max_pixel_bytes);
            let available=limit.checked_sub(field.retained_bytes()).ok_or(CompilerError::Invalid("RW_TX_FIXED_BUDGET"))?;
            let visits=self.limits.mip.max_sample_visits.checked_sub(count).ok_or(CompilerError::Invalid("RW_TX_FIXED_BUDGET"))?;
            let budget=MipBudget{max_pixel_bytes:available,max_sample_visits:visits};
            stage(rw_material_system::semantic_mips::plan_semantic_mips(width,height,policy(s.mip),budget))?;
            stage(plan_layout(s.format,width,height,self.limits.artifact.max_tight,self.limits.artifact.max_copy))?;
            if count*16>self.limits.max_decode_bytes as u64{return Err(CompilerError::Invalid("RW_TX_FIXED_BUDGET"));}
            let mut pixels=field.evaluate(limit,work_budget,&mut cancel).map_err(ir_error)?;
            if field.field_type()==rw_texture_engine::PortType::FieldNormalTS{
                if !matches!(s.encoding,SampleEncoding::NormalXyzUnorm|SampleEncoding::NormalXyUnorm){return Err(CompilerError::Invalid("RW_TX_FIXED_NORMAL_ENCODING"));}
                for row in pixels.chunks_exact_mut(w){check(&mut cancel)?;for p in row{
                    *p=super::native_field::canonical_normal_pixel(*p,true)?;
                }}
            }
            let mut hasher=Sha256::new();hasher.update(b"rw.texture.nativeFieldPreparedPixels/1\0");
            for row in pixels.chunks_exact(w){check(&mut cancel)?;for p in row{let mut raw=[0u8;16];for (lane,v) in raw.chunks_exact_mut(4).zip(p){lane.copy_from_slice(&v.to_le_bytes());}hasher.update(raw);}}
            let source=hasher.finalize().into();
            // Expression identity contains every transitive exact source, op,
            // lattice and constant. Sampling mapping is intentionally separate.
            let descriptor=digest_tuple(b"rw.texture.fixedLatticeDescriptor/1\0",(field.identity(),field.field_type().as_str(),width,height,field.tile_mm().map(f32::to_bits),field.wraps(),field.profile(),semantic))?;
            let preparation=digest_tuple(b"rw.texture.fixedLatticePreparation/1\0",(sha256(include_bytes!("fixed_material.rs")),sha256(include_bytes!("native_field.rs")),sha256(include_bytes!("../../rw_material_system/src/material_ir/fixed_lattice.rs")),sha256(include_bytes!("../../rw_material_system/src/material_ir/composition.rs")),sha256(include_bytes!("../../rw_material_system/src/material_ir/planner.rs"))))?;
            let channel=digest_tuple(b"rw.texture.fixedLatticeChannels/1\0",(semantic,s.semantic as u8,s.encoding as u32,s.scalar_channel))?;
            let (r,src,budget)=super::native_field::finish_prepared(width,height,pixels,super::native_field::FieldIdentity{source,descriptor,preparation,channel},s,self.build,budget)?;
            let artifact=self.compile_cached(&r,None,&mut cancel,start,|cancel|self.compile_prepared(r.clone(),src,budget,None,cancel))?;
            Ok(CompiledFixedSlot::Sampled{artifact,mapping})
        })();
        match &result {Err(CompilerError::Cancelled)=>inc(&self.stats.cancelled),Err(_)=>inc(&self.stats.failed),Ok(_)=>{}}
        result
    }
}
