//! III-A1 renderer integration: authorized Generator Plan -> material lanes ->
//! existing typed artifact CAS. No PNG bundle, Texture Asset or alternate store.
use super::*;
use rw_kernel_gpu::compiled_material_packet::{INPUTS,SEMANTICS,MAX_IMAGES};
use rw_texture_engine::{AdmittedFields,Plan,ResourceRef};
use std::collections::VecDeque;

#[derive(Clone,Debug,PartialEq)]
pub struct MaterialLane {
    pub output: String,
    pub input: String,
    pub channels: String,
    pub settings: CompileSettings,
}
#[derive(Debug)]
pub struct NativeMaterialBatch {
    pub outputs: Vec<CompileOutput>,
    pub evaluated: bool,
    pub memo_hits: usize,
    pub resident_hits:usize,
    pub field_hits:u64,
    pub field_misses:u64,
    pub evaluate_ms:f64,
    pub artifact_ms:f64,
}
// Extend the existing request memo with bounded immutable payload retention.
// No second disk store. Source authorization and lane/budget admission still
// precede every hit. Cold/missing resident entries use verified CAS lookup.
#[derive(Clone,PartialEq)]
struct Key { source: ResourceRef, recipe:String, execution:String, lane: MaterialLane }
struct MemoRow {key:Key,request:CompileRequest,resident:Option<CompiledTextureArtifact>}
#[derive(Default)]
pub(super) struct RequestMemo {rows:VecDeque<MemoRow>,resident_bytes:u64}
const MAX_MEMO:usize=768;
const MAX_RESIDENT_BYTES:u64=64*1024*1024;
const FIELD_CACHE_BYTES:u64=64*1024*1024;
impl RequestMemo {
    fn get(&mut self,key:&Key)->Option<(CompileRequest,Option<CompiledTextureArtifact>)>{
        let i=self.rows.iter().position(|row|&row.key==key)?;
        let row=self.rows.remove(i).unwrap();let result=(row.request.clone(),row.resident.clone());self.rows.push_back(row);Some(result)
    }
    fn remember(&mut self,key:Key,a:&CompiledTextureArtifact){
        if let Some(i)=self.rows.iter().position(|row|row.key==key){
            let old=self.rows.remove(i).unwrap();self.resident_bytes-=old.resident.as_ref().map_or(0,CompiledTextureArtifact::payload_capacity_bytes);
        }
        if self.rows.len()>=MAX_MEMO {let old=self.rows.pop_front().unwrap();self.resident_bytes-=old.resident.as_ref().map_or(0,CompiledTextureArtifact::payload_capacity_bytes);}
        let bytes=a.payload_capacity_bytes();
        let resident=if bytes<=MAX_RESIDENT_BYTES{
            for row in &mut self.rows{
                if self.resident_bytes+bytes<=MAX_RESIDENT_BYTES{break;}
                if let Some(old)=row.resident.take(){self.resident_bytes-=old.payload_capacity_bytes();}
            }
            self.resident_bytes+=bytes;Some(a.clone())
        }else{None};
        self.rows.push_back(MemoRow{key,request:a.request().clone(),resident});
    }
}
fn invalid(code:&'static str)->CompilerError {CompilerError::Invalid(code)}

/// Shared normalized scalar/color carrier policy; semantic identity is not a
/// renderer slot. Existing V8 role admission remains in material_lane_settings.
pub(super) fn normalized_material_settings(semantic:Semantic,color:bool,scalar_channel:u8,profile:QualityProfile,build:Hash256)->std::result::Result<CompileSettings,&'static str>{
    if scalar_channel>3||(color&&scalar_channel!=0){return Err("RW_TX_MATERIAL_CHANNEL");}
    let (format,kind)=match (profile,color){
        (QualityProfile::High,true)=>(TextureFormat::Rgba8Srgb,EncoderKind::Typed),
        (QualityProfile::High,false)=>(TextureFormat::R8Unorm,EncoderKind::Typed),
        (QualityProfile::Balanced,true)=>(TextureFormat::Bc7Srgb,EncoderKind::Bc7Reference),
        (QualityProfile::Balanced,false)=>(TextureFormat::Bc4Unorm,EncoderKind::Bc45Reference),
        _=>return Err("RW_TX_QUALITY_PROFILE_INVALID"),
    };
    let (encoding,mip)=if color{(SampleEncoding::SrgbColor,MipRecipe::LinearColor)}else{(SampleEncoding::ScalarData,MipRecipe::ScalarData)};
    Ok(CompileSettings{semantic,alpha:AlphaPolicy::None,mip,profile,format,encoding,scalar_channel,encoder:EncoderIdentity{kind,build_sha256:build},canonical_normal_positive_y:false})
}
/// Shared V8 slot format policy for persisted textures and native fields.
pub fn material_lane_settings(slot:usize,channels:&str,profile:QualityProfile,build:Hash256)->std::result::Result<CompileSettings,&'static str> {
    match slot{
        0|5 if channels=="rgb"=>normalized_material_settings(SEMANTICS[slot],true,0,profile,build),
        1|2|3=>{let lane=match channels{"r"=>0,"g"=>1,"b"=>2,"a"=>3,_=>return Err("RW_TX_MATERIAL_CHANNEL")};normalized_material_settings(SEMANTICS[slot],false,lane,profile,build)},
        4 if channels=="rgb"=>{
            let (format,encoding,mip,kind)=match profile{
                QualityProfile::High=>(TextureFormat::Rgba8Unorm,SampleEncoding::NormalXyzUnorm,MipRecipe::NormalXyz,EncoderKind::Typed),
                QualityProfile::Balanced=>(TextureFormat::Bc5Unorm,SampleEncoding::NormalXyUnorm,MipRecipe::NormalXyPositiveZ,EncoderKind::Bc45Reference),
                _=>return Err("RW_TX_QUALITY_PROFILE_INVALID"),
            };
            Ok(CompileSettings{semantic:SEMANTICS[slot],alpha:AlphaPolicy::None,mip,profile,format,encoding,scalar_channel:0,encoder:EncoderIdentity{kind,build_sha256:build},canonical_normal_positive_y:slot==4})
        },_=>Err("RW_TX_MATERIAL_CHANNEL"),
    }
}
pub(super) fn validate_lane(semantic:&str,encoding:&str,ty:&str,input:&str,channels:&str,s:CompileSettings,build:Hash256)->Result<()> {
    let slot=INPUTS.iter().position(|&v|v==input).ok_or_else(||invalid("RW_TX_NATIVE_MATERIAL_SLOT"))?;
    if !rw_material_system::source_system::supports_material_input_for_field(semantic,encoding,input,channels)
        || rw_texture_engine::output_field_type(semantic,encoding)!=Some(ty)
        || material_lane_settings(slot,channels,s.profile,build).map_err(invalid)?!=s {
        return Err(invalid("RW_TX_NATIVE_MATERIAL_ROLE"));
    }
    Ok(())
}
impl TextureCompilerService {
    /// A sealed Plan must come from the exact authorized Host source resolver.
    /// Evaluate the demanded outputs once on a cold lane, using the existing
    /// incremental node cache. Unchanged output closures reuse sealed artifacts.
    /// Pixel budget is per job; payload budget covers the returned batch.
    pub fn compile_material_lanes(&self, plan:&Plan, lanes:&[MaterialLane], pixel_budget:u64,
        payload_budget:ArtifactBudget, mut cancel:impl FnMut()->bool)->Result<NativeMaterialBatch> {
        check(&mut cancel)?;
        if lanes.is_empty()||lanes.len()>MAX_IMAGES||pixel_budget==0 {return Err(invalid("RW_TX_NATIVE_MATERIAL_COUNT"));}
        let [w,h]=plan.dimensions();let w=u32::try_from(w).map_err(|_|invalid("RW_TX_NATIVE_MATERIAL_EXTENT"))?;
        let h=u32::try_from(h).map_err(|_|invalid("RW_TX_NATIVE_MATERIAL_EXTENT"))?;
        let (mut tight,mut copy)=(0u64,0u64);let mut keys=Vec::with_capacity(lanes.len());let mut peak_mips=0u64;
        for lane in lanes {
            check(&mut cancel)?;
            let (semantic,encoding,ty)=plan.selected_output(&lane.output).ok_or_else(||invalid("RW_TX_NATIVE_MATERIAL_OUTPUT"))?;
            validate_lane(semantic,encoding,ty,&lane.input,&lane.channels,lane.settings,self.build)?;
            if lane.settings.profile==QualityProfile::Balanced&&(w%4!=0||h%4!=0) {return Err(invalid("RW_TX_BALANCED_BC_EXTENT"));}
            let layout=stage(plan_layout(lane.settings.format,w,h,self.limits.artifact.max_tight,self.limits.artifact.max_copy))?;
            tight=tight.checked_add(layout.tight_bytes).filter(|v|*v<=payload_budget.max_tight).ok_or_else(||invalid("RW_TX_NATIVE_MATERIAL_TOTAL_BUDGET"))?;
            copy=copy.checked_add(layout.copy_bytes).filter(|v|*v<=payload_budget.max_copy).ok_or_else(||invalid("RW_TX_NATIVE_MATERIAL_TOTAL_BUDGET"))?;
            // Output closure keys include effective upstream parameters, exact
            // root, dimensions, seed, policy and the engine source identity.
            let execution=plan.selected_output_execution_key(&lane.output).ok_or_else(||invalid("RW_TX_NATIVE_MATERIAL_OUTPUT"))?;
            let mip=stage(rw_material_system::semantic_mips::plan_semantic_mips(w,h,policy(lane.settings.mip),self.limits.mip))?;
            peak_mips=peak_mips.max(mip.pixel_bytes);
            let key=Key{source:plan.resolved_recipe_ref().clone(),recipe:plan.semantic_identity().recipe_sha256.clone(),execution:execution.to_owned(),lane:lane.clone()};
            if keys.contains(&key){return Err(invalid("RW_TX_NATIVE_MATERIAL_DUPLICATE"));}keys.push(key);
        }
        let demanded=lanes.iter().map(|lane|lane.output.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>();
        let mut fields:Option<AdmittedFields>=None;let mut outputs=Vec::with_capacity(lanes.len());
        let (mut memo_hits,mut resident_hits)=(0,0);let(mut field_hits,mut field_misses)=(0,0);
        let (mut evaluate_ms,mut artifact_ms)=(0.,0.);
        // Charge cache capacity to the job, not the current occupancy. A
        // conservative 512 MiB ceiling also covers the reference/preview profiles.
        // Jobs that do not have room retain the existing uncached route.
        let reserve=if plan.memory_upper_bound().checked_add(FIELD_CACHE_BYTES).is_some_and(|n|n<=512*1024*1024&&n<=pixel_budget)
            &&plan.memory_upper_bound().checked_add(FIELD_CACHE_BYTES).and_then(|n|n.checked_add(peak_mips)).is_some_and(|n|n<=pixel_budget.min(self.limits.mip.max_pixel_bytes)) {FIELD_CACHE_BYTES}else{0};
        for key in keys {
            check(&mut cancel)?;
            let start=Instant::now();
            // Release metadata lock before CAS IO or evaluator work.
            let memo={self.material_requests.lock().map_err(|_|CompilerError::Poisoned)?.get(&key)};
            if let Some((request,resident))=memo {
                let was_resident=resident.is_some();
                let hit=match resident{Some(a)=>Some(a),None=>self.lookup_artifact(&request)?};
                if let Some(artifact)=hit {
                    check(&mut cancel)?;inc(&self.stats.calls);inc(&self.stats.hits);memo_hits+=1;
                    if was_resident{resident_hits+=1;}else{self.material_requests.lock().map_err(|_|CompilerError::Poisoned)?.remember(key,&artifact);}
                    artifact_ms+=start.elapsed().as_secs_f64()*1000.;
                    outputs.push(CompileOutput{artifact,status:CacheStatus::Hit,waited:false,elapsed:start.elapsed()});continue;
                }
            }
            if fields.is_none(){
                let t=Instant::now();
                let result=if reserve!=0{
                    let mut cache=self.material_fields_cache.lock().map_err(|_|CompilerError::Poisoned)?;
                    let before=(cache.hits,cache.misses);
                    let result=rw_texture_engine::evaluate_admitted_fields_cached_for_outputs(plan,&demanded,&mut cache,pixel_budget,&mut cancel);
                    field_hits=cache.hits-before.0;field_misses=cache.misses-before.1;result
                }else{
                    // Large uncached jobs must not keep the incremental cache's
                    // old strong pins. Existing Host jobs are serialized; this
                    // is not a global reservation for arbitrary service callers.
                    let mut cache=self.material_fields_cache.lock().map_err(|_|CompilerError::Poisoned)?;cache.clear();
                    rw_texture_engine::evaluate_admitted_fields_for_outputs(plan,&demanded,pixel_budget,&mut cancel)
                };
                fields=Some(result.map_err(|e|if e.code=="PT_CANCELLED"{CompilerError::Cancelled}else{CompilerError::Generator(e)})?);
                evaluate_ms+=t.elapsed().as_secs_f64()*1000.;
            }
            let t=Instant::now();let lane=&key.lane;inc(&self.stats.calls);
            let result=(||{
                let (r,src,budget)=super::native_field::prepare(fields.as_ref().unwrap(),&lane.output,lane.settings,self.build,self.limits,pixel_budget.min(self.limits.mip.max_pixel_bytes)-reserve,Some((&lane.input,&lane.channels)),&mut cancel)?;
                self.compile_cached(&r,None,&mut cancel,start,|cancel|self.compile_prepared(r.clone(),src,budget,None,cancel))
            })();
            match &result {Err(CompilerError::Cancelled)=>inc(&self.stats.cancelled),Err(_)=>inc(&self.stats.failed),Ok(_)=>{}}
            let out=result?;check(&mut cancel)?;
            self.material_requests.lock().map_err(|_|CompilerError::Poisoned)?.remember(key,&out.artifact);
            artifact_ms+=t.elapsed().as_secs_f64()*1000.;outputs.push(out);
        }
        check(&mut cancel)?;Ok(NativeMaterialBatch{outputs,evaluated:fields.is_some(),memo_hits,resident_hits,field_hits,field_misses,evaluate_ms,artifact_ms})
    }
}
