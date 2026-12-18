//! Explicit physical Fixed preparation using the existing sealed IR, lattice,
//! semantic mip, typed packer and CAS. No persisted authoring or renderer admission.
use super::*;
use rw_material_system::material_ir::{prepare_physical_range_root,ExecutionPlan,FixedSlot,MetricSampling,Source};
use std::collections::BTreeMap;
use sha2::{Digest,Sha256};

#[derive(Debug)]
pub struct CompiledPhysicalField {
    artifact: CompileOutput,
    mapping: MetricSampling,
    range: PhysicalRange,
    source_readback: serde_json::Value,
}
impl CompiledPhysicalField {
    pub fn artifact(&self)->&CompileOutput{&self.artifact}
    pub(crate) fn into_artifact(self)->CompiledTextureArtifact{self.artifact.artifact}
    pub fn mapping(&self)->MetricSampling{self.mapping}
    pub fn range(&self)->PhysicalRange{self.range}
    pub fn field(&self)->PhysicalField{self.range.field()}
    /// A receipt for an already prepared, sealed CPU artifact, never a GPU result.
    pub fn receipt(&self)->serde_json::Value{
        let d=self.artifact.artifact.descriptor();let (a,b)=self.range.endpoints();
        serde_json::json!({"semantic":self.field().semantic(),"unit":self.field().unit(),
            "range":{"start":a,"end":b},"format":if self.field().is_rgb(){"RGBA32_FLOAT"}else{"R32_FLOAT"},
            "mapping":{"repeatMm":self.mapping.repeat_mm,"rotationDeg":self.mapping.transform.rotation_deg,"offset":[self.mapping.transform.offset_u,self.mapping.transform.offset_v],"addressMode":match self.mapping.address{rw_material_system::generator_sources::GeneratorAddressMode::Wrap=>"wrap",rw_material_system::generator_sources::GeneratorAddressMode::Clamp=>"clamp",rw_material_system::generator_sources::GeneratorAddressMode::Mirror=>"mirror"}},
            "compileKey":hex(d.compile_key),"payloadSha256":hex(d.payload_sha256),"mipCount":d.mips.len(),
            "source":&self.source_readback,"scope":"CPU_FIXED_PREPARED","targetAdmission":"UNQUALIFIED"})
    }
    /// Direct readback of stored FP32 texels, not a second filtering/evaluation path.
    pub fn texel(&self,level:usize,x:u32,y:u32)->Option<[f32;4]>{
        let artifact=&self.artifact.artifact;let m=artifact.descriptor().mips.get(level)?;
        if x>=m.width||y>=m.height{return None;}
        let stride=if self.field().is_rgb(){16u64}else{4u64};
        let offset=usize::try_from(m.offset.checked_add(u64::from(y).checked_mul(m.row_bytes)?)?.checked_add(u64::from(x).checked_mul(stride)?)?).ok()?;
        let bytes=artifact.payload().get(offset..offset.checked_add(stride as usize)?)?;
        let v=|i:usize|f32::from_le_bytes(bytes[i..i+4].try_into().unwrap());
        Some(if self.field().is_rgb(){[v(0),v(4),v(8),v(12)]}else{[v(0),0.0,0.0,1.0]})
    }
    /// Sample the actual immutable FP32 artifact at an explicit mip and
    /// metric-plane coordinate. No automatic LOD or scene/GPU parity claim.
    pub fn sample_metric(&self,level:usize,mm:[f64;2])->Result<[f32;4]>{
        use rw_material_system::{texture::{bilinear_footprint,AddressMode},generator_sources::GeneratorAddressMode};
        let m=self.artifact.artifact.descriptor().mips.get(level).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_MIP"))?;
        let t=self.mapping.transform;let (s,c)=t.rotation_deg.to_radians().sin_cos();
        let uv=[(c*mm[0]-s*mm[1])/self.mapping.repeat_mm[0]+t.offset_u,(s*mm[0]+c*mm[1])/self.mapping.repeat_mm[1]+t.offset_v];
        let mode=match self.mapping.address{GeneratorAddressMode::Wrap=>AddressMode::Repeat,GeneratorAddressMode::Clamp=>AddressMode::Clamp,GeneratorAddressMode::Mirror=>AddressMode::Mirror};
        let footprint=bilinear_footprint(m.width,m.height,uv,mode,mode).map_err(CompilerError::MaterialIr)?;
        let n=if self.field().is_rgb(){3}else{1};let mut sum=[0.0f64;3];let mut low=[f64::INFINITY;3];let mut high=[f64::NEG_INFINITY;3];
        for (x,y,w) in footprint{let p=self.texel(level,x as u32,y as u32).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_LAYOUT"))?;
            if !self.field().valid_pixel(p){return Err(CompilerError::Invalid("RW_TX_PHYSICAL_RANGE"));}
            for i in 0..n{let v=f64::from(p[i]);sum[i]+=w*v;low[i]=low[i].min(v);high[i]=high[i].max(v);}
        }
        let mut out=[0.0,0.0,0.0,1.0];for i in 0..n{out[i]=self.field().narrow(sum[i].clamp(low[i],high[i])).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_RANGE"))?;}Ok(out)
    }

}
impl TextureCompilerService {
    /// A native caller explicitly supplies the exact physical property and
    /// endpoints, and an admitted, normalized scalar/RGB Sample(F) root (direct or composed).
    /// The range is applied before the base-referenced area mip filter. This
    /// operation cannot reinterpret a raw field, a medium, or postfilter arithmetic.
    /// Source authorization remains the caller's responsibility. The returned
    /// CPU/CAS artifact is not a MaterialMap or a production packet binding.
    pub fn compile_physical_fixed_property(&self,plan:&ExecutionPlan,root:&str,range:PhysicalRange,
        sources:&BTreeMap<String,Source<'_>>,pixel_budget:u64,work_budget:u64,mut cancel:impl FnMut()->bool)->Result<CompiledPhysicalField>{
        inc(&self.stats.calls);let start=Instant::now();
        let result=(||{
            check(&mut cancel)?;
            let property=range.field();
            let source_readback=plan.root_readback(root).map_err(CompilerError::MaterialIr)?;
            let prepared=prepare_physical_range_root(plan,root,range,sources,&mut cancel)
                .map_err(|e|if e.code=="MAT_IR_CANCELLED"{CompilerError::Cancelled}else{CompilerError::MaterialIr(e)})?;
            let FixedSlot::Sampled{field,mapping}=prepared else{return Err(CompilerError::Invalid("RW_TX_PHYSICAL_FIXED_REQUIRED"));};
            let [w,h]=field.dimensions();let width=u32::try_from(w).map_err(|_|CompilerError::Invalid("RW_TX_PHYSICAL_EXTENT"))?;
            let height=u32::try_from(h).map_err(|_|CompilerError::Invalid("RW_TX_PHYSICAL_EXTENT"))?;
            let count=u64::from(width)*u64::from(height);
            let limit=pixel_budget.min(self.limits.mip.max_pixel_bytes);
            let available=limit.checked_sub(field.retained_bytes()).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;
            let visits=self.limits.mip.max_sample_visits.checked_sub(count).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;
            let budget=MipBudget{max_pixel_bytes:available,max_sample_visits:visits};
            let s=CompileSettings{semantic:if property.is_rgb(){Semantic::EmissionColor}else{Semantic::ScalarData},
                alpha:AlphaPolicy::None,mip:MipRecipe::Physical(property),profile:QualityProfile::Exact,
                format:if property.is_rgb(){TextureFormat::Rgba32Float}else{TextureFormat::R32Float},
                encoding:if property.is_rgb(){SampleEncoding::LinearColor}else{SampleEncoding::ScalarData},
                scalar_channel:0,encoder:EncoderIdentity{kind:EncoderKind::Typed,build_sha256:self.build},canonical_normal_positive_y:false};
            stage(rw_material_system::semantic_mips::plan_semantic_mips(width,height,policy(s.mip),budget))?;
            stage(plan_layout(s.format,width,height,self.limits.artifact.max_tight,self.limits.artifact.max_copy))?;
            if count.checked_mul(16).is_none_or(|v|v>self.limits.max_decode_bytes as u64){return Err(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"));}
            // Lattice execution plus explicit range transform both consume work.
            let eval_work=work_budget.checked_sub(count).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_WORK"))?;
            let mut pixels=field.evaluate(limit,eval_work,&mut cancel).map_err(|e|if e.code=="MAT_IR_CANCELLED"{CompilerError::Cancelled}else{CompilerError::MaterialIr(e)})?;
            let mut hash=Sha256::new();hash.update(b"rw.texture.physicalFieldPixels/1\0");
            for row in pixels.chunks_exact_mut(w){check(&mut cancel)?;for p in row{
                *p=range.map_pixel(*p).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_RANGE"))?;
                for v in *p{hash.update(v.to_le_bytes());}
            }}
            let (a,b)=range.endpoints();
            let descriptor=digest_tuple(b"rw.texture.physicalFieldDescriptor/1\0",(property.semantic(),property.unit(),a.map(f64::to_bits),b.map(f64::to_bits),field.identity(),field.field_type().as_str(),width,height,field.tile_mm().map(f32::to_bits),field.wraps(),field.profile()))?;
            let preparation=digest_tuple(b"rw.texture.physicalFieldPreparation/1\0",(sha256(include_bytes!("physical_material.rs")),sha256(include_bytes!("../../rw_material_system/src/semantic_mips.rs")),sha256(include_bytes!("../../../sdk/rw_material_contracts_1_0/src/physical_field.rs"))))?;
            let channel=digest_tuple(b"rw.texture.physicalFieldChannels/1\0",(property as u8,property.semantic(),property.unit(),s.format as u32,s.encoding as u32))?;
            let (request,src,budget)=super::native_field::finish_prepared(width,height,pixels,super::native_field::FieldIdentity{source:hash.finalize().into(),descriptor,preparation,channel},s,self.build,budget)?;
            let artifact=self.compile_cached(&request,None,&mut cancel,start,|cancel|self.compile_prepared(request.clone(),src,budget,None,cancel))?;
            Ok(CompiledPhysicalField{artifact,mapping,range,source_readback})
        })();
        match &result {Err(CompilerError::Cancelled)=>inc(&self.stats.cancelled),Err(_)=>inc(&self.stats.failed),Ok(_)=>{}}
        result
    }
}
