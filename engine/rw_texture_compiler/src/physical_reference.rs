//! Transient physical readback for an explicitly selected normalized Material
//! root. Fixed maps before mip filtering, PostSample maps the existing metric
//! reference value afterwards. Neither is a persisted binding or GPU program.
use super::*;
use rw_material_system::material_ir::{evaluate_metric_preview,Constant,ExecutionPlan,PlanValue,Source};
use rw_texture_engine::PortType;
use serde::Deserialize;
use serde_json::{json,Value};
use std::collections::BTreeMap;

#[derive(Clone,Copy,Debug,PartialEq,Eq,Deserialize)]
#[serde(rename_all="camelCase")]
pub enum PhysicalReferenceMode { Fixed, PostSample, Compare }
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct PhysicalReferenceRequest { pub semantic:String,pub start:[f64;3],pub end:[f64;3],pub mode:PhysicalReferenceMode,pub mip:usize }
impl PhysicalReferenceRequest {
    pub fn range(&self)->Result<PhysicalRange>{
        let field=PhysicalField::from_semantic(&self.semantic).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_SEMANTIC"))?;
        if self.mip>31 || self.mode==PhysicalReferenceMode::PostSample&&self.mip!=0{return Err(CompilerError::Invalid("RW_TX_PHYSICAL_MIP"));}
        PhysicalRange::new(field,self.start,self.end).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_RANGE"))
    }
    pub fn validate_kind(&self,kind:&str)->Result<()> {let r=self.range()?;if kind==(if r.field().is_rgb(){"V.color3"}else{"V.scalar"}){Ok(())}else{Err(CompilerError::Invalid("RW_TX_PHYSICAL_TYPE"))}}
}
/// Dedicated bounded CPU preview envelope, raw little-endian FP32 payload.
/// No display normalization is performed here. The receiver can show values
/// without pretending that an 8-bit visualization is the physical artifact.
#[derive(Debug)]
pub struct PhysicalReferenceFrame {receipt:Value, pixels:Vec<[f32;4]>, channels:usize}
impl PhysicalReferenceFrame {
    pub fn receipt(&self)->&Value{&self.receipt}
    pub fn pixels(&self)->&[[f32;4]]{&self.pixels}
    pub fn into_wire(self,mut cancel:impl FnMut()->bool)->Result<Vec<u8>>{
        check(&mut cancel)?;
        let header=serde_json::to_vec(&self.receipt).map_err(|_|CompilerError::Invalid("RW_TX_PHYSICAL_RECEIPT"))?;
        if header.len()>64*1024{return Err(CompilerError::Invalid("RW_TX_PHYSICAL_RECEIPT"));}
        let mut bytes=Vec::new();bytes.try_reserve_exact(8+header.len()+self.pixels.len()*self.channels*4).map_err(|_|CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;
        bytes.extend_from_slice(b"RWP1");bytes.extend_from_slice(&(header.len() as u32).to_le_bytes());bytes.extend_from_slice(&header);
        for (i,p) in self.pixels.iter().enumerate(){if i%1024==0{check(&mut cancel)?;}for v in &p[..self.channels]{bytes.extend_from_slice(&v.to_le_bytes());}}
        check(&mut cancel)?;Ok(bytes)
    }
}
impl TextureCompilerService {
    /// `remaining_bytes` is the available budget after admitted source leases
    /// and retained cache reserve. Fixed compiler budgets include borrowed
    /// sources; reserve 16 MiB for frame, receipt and serialization first.
    /// PostSample uses the existing bounded 32 MiB normalized reference.
    pub fn physical_reference(&self,plan:&ExecutionPlan,root:&str,request:&PhysicalReferenceRequest,extent:[usize;2],plane_mm:[f64;2],sources:&BTreeMap<String,Source<'_>>,remaining_bytes:u64,work_budget:u64,mut cancel:impl FnMut()->bool)->Result<PhysicalReferenceFrame>{
        const FRAME_RESERVE:u64=16*1024*1024;
        if extent.iter().any(|&v|v==0||v>512)||plane_mm.iter().any(|v|!v.is_finite()||!(1.0..=10000.0).contains(v)){return Err(CompilerError::Invalid("RW_TX_PHYSICAL_ENVELOPE"));}
        if request.mode==PhysicalReferenceMode::Compare{return Err(CompilerError::Invalid("RW_TX_PHYSICAL_COMPARE_ROUTE"));}
        let range=request.range()?;let field=range.field();let channels=if field.is_rgb(){3}else{1};
        let n=plan.roots().get(root).and_then(|i|plan.nodes().get(*i)).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_ROOT"))?;
        if !matches!((field.is_rgb(),n.value()),(false,PlanValue::Constant(Constant::Float(_))|PlanValue::Typed(PortType::FieldFloat))|(true,PlanValue::Constant(Constant::Color(_))|PlanValue::Typed(PortType::FieldColor3))){return Err(CompilerError::Invalid("RW_TX_PHYSICAL_TYPE"));}
        let available=remaining_bytes.checked_sub(FRAME_RESERVE).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;
        check(&mut cancel)?;let count=extent[0]*extent[1];
        let mut pixels=Vec::new();pixels.try_reserve_exact(count).map_err(|_|CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;
        let artifact=match request.mode {
            PhysicalReferenceMode::Compare=>return Err(CompilerError::Invalid("RW_TX_PHYSICAL_COMPARE_ROUTE")),
            PhysicalReferenceMode::Fixed=>{
                let mut pins=std::collections::BTreeSet::new();let mut retained=0u64;
                for src in sources.values(){if pins.insert(src.fields as *const _ as usize){retained=retained.checked_add(src.fields.retained_bytes()).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;}}
                let storage=self.limits.artifact.max_tight.checked_add(self.limits.artifact.max_copy).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;
                let budget=available.checked_sub(storage).and_then(|b|b.checked_add(retained)).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;
                let work=work_budget.checked_sub(count as u64*4).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_WORK"))?;
                let a=self.compile_physical_fixed_property(plan,root,range,sources,budget,work,&mut cancel)?;
                let desc=a.artifact().artifact.descriptor();
                if request.mip>=desc.mips.len(){return Err(CompilerError::Invalid("RW_TX_PHYSICAL_MIP"));}
                for y in 0..extent[1]{for x in 0..extent[0]{if x%32==0{check(&mut cancel)?;}let mm=[(x as f64+0.5)*plane_mm[0]/extent[0] as f64,(y as f64+0.5)*plane_mm[1]/extent[1] as f64];pixels.push(a.sample_metric(request.mip,mm)?);}}
                Some(a.receipt())
            },
            PhysicalReferenceMode::PostSample=>{
                if available<32*1024*1024{return Err(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"));}
                if work_budget<8*1024*1024+count as u64{return Err(CompilerError::Invalid("RW_TX_PHYSICAL_WORK"));}
                let values=evaluate_metric_preview(plan,root,extent,plane_mm,sources,&mut cancel).map_err(|e|if e.code=="MAT_IR_CANCELLED"{CompilerError::Cancelled}else{CompilerError::MaterialIr(e)})?;
                for (i,v) in values.into_iter().enumerate(){if i%1024==0{check(&mut cancel)?;}
                    let p=match v{Constant::Float(v) if channels==1=>[v,0.,0.,1.],Constant::Color(v) if channels==3=>[v[0],v[1],v[2],1.],_=>return Err(CompilerError::Invalid("RW_TX_PHYSICAL_TYPE"))};
                    pixels.push(range.map_pixel(p).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_RANGE"))?);
                }None
            }
        };
        if pixels.len()!=count{return Err(CompilerError::Invalid("RW_TX_PHYSICAL_LAYOUT"));}
        let mut low=[f64::INFINITY;3];let mut high=[f64::NEG_INFINITY;3];let mut sum=[0.0f64;3];
        for (i,p) in pixels.iter().enumerate(){if i%1024==0{check(&mut cancel)?;}if !field.valid_pixel(*p){return Err(CompilerError::Invalid("RW_TX_PHYSICAL_RANGE"));}for j in 0..channels{let v=f64::from(p[j]);low[j]=low[j].min(v);high[j]=high[j].max(v);sum[j]+=v;}}
        let (start,end)=range.endpoints();let stats=(0..channels).map(|i|json!({"min":low[i],"max":high[i],"mean":sum[i]/count as f64})).collect::<Vec<_>>();
        let receipt=json!({"schema":"rw.physicalReference/1","scope":"CPU_REFERENCE_ONLY","targetAdmission":"UNQUALIFIED","semantic":field.semantic(),"unit":field.unit(),"mode":match request.mode{PhysicalReferenceMode::Fixed=>"fixed",PhysicalReferenceMode::PostSample=>"postSample",PhysicalReferenceMode::Compare=>"compare"},"mip":request.mip,"width":extent[0],"height":extent[1],"planeMm":plane_mm,"channels":channels,"range":{"start":start,"end":end},"stats":stats,"artifact":artifact,"source":plan.root_readback(root).map_err(CompilerError::MaterialIr)?});
        check(&mut cancel)?;Ok(PhysicalReferenceFrame{receipt,pixels,channels})
    }
}

impl TextureCompilerService {
    /// Both legs use the same sealed plan and borrowed, authorized source snapshot.
    /// RWP2 wraps two complete RWP1 frames: Fixed at requested mip, PostSample
    /// at its existing metric-reference footprint (no implicit mip equivalence).
    /// Reserve for both serialized frames plus assembly; no partial response.
    pub fn physical_reference_compare_wire(&self,plan:&ExecutionPlan,root:&str,request:&PhysicalReferenceRequest,extent:[usize;2],plane_mm:[f64;2],sources:&BTreeMap<String,Source<'_>>,remaining_bytes:u64,work_budget:u64,mut cancel:impl FnMut()->bool)->Result<Vec<u8>>{
        const PAIR_RESERVE:u64=16*1024*1024;
        if request.mode!=PhysicalReferenceMode::Compare || extent.iter().any(|&v|v==0||v>512){return Err(CompilerError::Invalid("RW_TX_PHYSICAL_COMPARE_ROUTE"));}
        request.range()?;check(&mut cancel)?;
        let budget=remaining_bytes.checked_sub(PAIR_RESERVE).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;
        let post_work=8*1024*1024+(extent[0]*extent[1]) as u64;
        let fixed_work=work_budget.checked_sub(post_work).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_WORK"))?;
        let mut fixed_request=request.clone();fixed_request.mode=PhysicalReferenceMode::Fixed;
        let mut post_request=request.clone();post_request.mode=PhysicalReferenceMode::PostSample;post_request.mip=0;
        let fixed=self.physical_reference(plan,root,&fixed_request,extent,plane_mm,sources,budget,fixed_work,&mut cancel)?;
        let source=fixed.receipt()["source"].clone();
        let fixed_wire=fixed.into_wire(&mut cancel)?;
        let post=self.physical_reference(plan,root,&post_request,extent,plane_mm,sources,budget,post_work,&mut cancel)?;
        if post.receipt()["source"]!=source{return Err(CompilerError::Invalid("RW_TX_PHYSICAL_COMPARE_SOURCE"));}
        let post_wire=post.into_wire(&mut cancel)?;
        if fixed_wire.len()>4*1024*1024||post_wire.len()>4*1024*1024{return Err(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"));}
        let mut out=Vec::new();out.try_reserve_exact(12+fixed_wire.len()+post_wire.len()).map_err(|_|CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;
        out.extend_from_slice(b"RWP2");out.extend_from_slice(&(fixed_wire.len() as u32).to_le_bytes());out.extend_from_slice(&(post_wire.len() as u32).to_le_bytes());
        out.extend_from_slice(&fixed_wire);check(&mut cancel)?;out.extend_from_slice(&post_wire);check(&mut cancel)?;Ok(out)
    }
}

/// Paired effective Surface EDF. The lanes are independently evaluated at the
/// same metric pixel centers. Fixed physical lanes read actual mip-0 artifacts;
/// ordinary normalized RGB uses the existing base-level metric CPU reference.
/// No light transport, layer attenuation, scene calibration or GPU claim.
const EMISSION_EXTENT:usize=64;
const EMISSION_PLANE:[f64;2]=[100.0,100.0];
const EMISSION_COUNT:usize=EMISSION_EXTENT*EMISSION_EXTENT;
use rw_material_system::{smart_bundle::{Entry,Rate,ResolvedSurface},surface_profile::UniformValue};
use rw_material_system::contracts::physical_field::{emission_edf,emission_y};
fn emission_pair<'s,'p>(surface:&'s ResolvedSurface<'p>)->Result<(&'s Entry<'p>,&'s Entry<'p>)>{
    let b=surface.effective();
    Ok((b.get("emission_luminance").ok_or(CompilerError::Invalid("RW_TX_EMISSION_LUMINANCE"))?,b.get("emission_color").ok_or(CompilerError::Invalid("RW_TX_EMISSION_COLOR"))?))
}
fn uniform_emission_lane(entry:&Entry<'_>,field:PhysicalField)->Result<Option<[f64;3]>>{
    if entry.key()!=field.semantic(){return Err(CompilerError::Invalid("RW_TX_EMISSION_ROLE"));}
    Ok(match (field,entry.uniform()){
        (PhysicalField::EmissionLuminance,Some(UniformValue::Number(v)))=>Some([v,0.0,0.0]),
        (PhysicalField::EmissionColor,Some(UniformValue::Rgb(v)))=>Some(v),
        (_,None)=>None,_=>return Err(CompilerError::Invalid("RW_TX_EMISSION_TYPE")),
    })
}
fn emission_receipt(l:&Entry<'_>,c:&Entry<'_>,lroute:Value,croute:Value,lv:&[[f64;3]],cv:&[[f64;3]],extent:usize,mut cancel:impl FnMut()->bool)->Result<Value>{
    let n=extent.checked_mul(extent).ok_or(CompilerError::Invalid("RW_TX_EMISSION_LAYOUT"))?;
    if n==0||lv.len()!=n||cv.len()!=n{return Err(CompilerError::Invalid("RW_TX_EMISSION_LAYOUT"));}
    let mut lo=[f64::INFINITY;4];let mut hi=[0.0f64;4];let mut mean=[0.0f64;4];let mut probe=Value::Null;
    for i in 0..n{if i%64==0{check(&mut cancel)?;}
        let rgb=emission_edf(lv[i][0],cv[i]).ok_or(CompilerError::Invalid("RW_TX_EMISSION_PRODUCT"))?;
        let y=emission_y(rgb).ok_or(CompilerError::Invalid("RW_TX_EMISSION_PRODUCT"))?;
        for (j,v) in [rgb[0],rgb[1],rgb[2],y].into_iter().enumerate(){lo[j]=lo[j].min(v);hi[j]=hi[j].max(v);mean[j]+=(v-mean[j])/(i+1) as f64;if !mean[j].is_finite(){return Err(CompilerError::Invalid("RW_TX_EMISSION_PRODUCT"));}}
        if i==(extent/2)*extent+extent/2{probe=json!({"pixel":[extent/2,extent/2],"luminance":lv[i][0],"color":cv[i],"edfRgb":rgb,"photopicY":y});}
    }
    check(&mut cancel)?;
    let stats=(0..4).map(|i|json!({"min":lo[i],"mean":mean[i],"max":hi[i]})).collect::<Vec<_>>();
    Ok(json!({"schema":"rw.physicalEmissionReference/1","scope":"UNLAYERED_CPU_EDF","targetAdmission":"UNQUALIFIED","sceneCalibration":"UNDEFINED","unit":"cd/m2","width":extent,"height":extent,"planeMm":if extent==1{Value::Null}else{json!(EMISSION_PLANE)},"channels":["R","G","B","Y"],"stats":stats,"probe":probe,"luminance":{"entry":l.receipt(),"reference":lroute},"color":{"entry":c.receipt(),"reference":croute}}))
}
/// Cheap exact Uniform result, also for graph-free Inspector. Spatial sources
/// require explicit paired evaluation rather than guessed statistics.
pub fn uniform_physical_emission(surface:&ResolvedSurface<'_>)->Result<Option<Value>>{
    let (l,c)=emission_pair(surface)?;
    let (Some(lv),Some(cv))=(uniform_emission_lane(l,PhysicalField::EmissionLuminance)?,uniform_emission_lane(c,PhysicalField::EmissionColor)?) else{return Ok(None);};
    Ok(Some(emission_receipt(l,c,json!({"route":"UNIFORM"}),json!({"route":"UNIFORM"}),&[lv],&[cv],1,||false)?))
}
impl TextureCompilerService{
    fn emission_lane(&self,entry:&Entry<'_>,field:PhysicalField,sources:&BTreeMap<String,Source<'_>>,remaining:u64,work:u64,mut cancel:impl FnMut()->bool)->Result<(Vec<[f64;3]>,Value)>{
        check(&mut cancel)?;
        if let Some(v)=uniform_emission_lane(entry,field)?{return Ok((vec![v;EMISSION_COUNT],json!({"route":"UNIFORM"})));}
        if let Some((plan,root,range))=entry.physical_root(){
            if range.field()!=field{return Err(CompilerError::Invalid("RW_TX_EMISSION_ROLE"));}
            let mode=match entry.rate(){Rate::F=>PhysicalReferenceMode::Fixed,Rate::D=>PhysicalReferenceMode::PostSample,_=>return Err(CompilerError::Invalid("RW_TX_EMISSION_RATE"))};
            let (start,end)=range.endpoints();let request=PhysicalReferenceRequest{semantic:field.semantic().into(),start,end,mode,mip:0};
            let frame=self.physical_reference(plan,root,&request,[EMISSION_EXTENT;2],EMISSION_PLANE,sources,remaining,work,&mut cancel)?;
            let v=frame.pixels().iter().map(|p|[f64::from(p[0]),f64::from(p[1]),f64::from(p[2])]).collect();
            return Ok((v,frame.receipt().clone()));
        }
        // Only canonical normalized color is eligible here; luminance must
        // arrive through a physical range or a typed Uniform quantity.
        if field!=PhysicalField::EmissionColor||remaining<32*1024*1024||work<8*1024*1024{return Err(CompilerError::Invalid("RW_TX_EMISSION_SOURCE"));}
        let (plan,root)=entry.ir_root().ok_or(CompilerError::Invalid("RW_TX_EMISSION_SOURCE"))?;
        let points=evaluate_metric_preview(plan,root,[EMISSION_EXTENT;2],EMISSION_PLANE,sources,&mut cancel).map_err(CompilerError::MaterialIr)?;
        let values=points.into_iter().map(|p|match p{Constant::Color(v) if v.iter().all(|v|(0.0..=1.0).contains(v))=>Ok(v.map(f64::from)),_=>Err(CompilerError::Invalid("RW_TX_EMISSION_TYPE"))}).collect::<Result<Vec<_>>>()?;
        Ok((values,json!({"route":"NORMALIZED_METRIC_REFERENCE","source":plan.root_readback(root).map_err(CompilerError::MaterialIr)?})))
    }
    /// Both selected entries borrow the same authorized source snapshot. Work
    /// is divided between the two independent executions; reserve retained
    /// arrays and receipt before either allocation. No partial EDF receipt.
    pub fn physical_emission_reference(&self,surface:&ResolvedSurface<'_>,sources:&BTreeMap<String,Source<'_>>,remaining:u64,work:u64,mut cancel:impl FnMut()->bool)->Result<Value>{
        check(&mut cancel)?;
        if let Some(r)=uniform_physical_emission(surface)?{check(&mut cancel)?;return Ok(r);}
        let (l,c)=emission_pair(surface)?;
        let budget=remaining.checked_sub(2*1024*1024).ok_or(CompilerError::Invalid("RW_TX_EMISSION_BUDGET"))?;
        let work=work.checked_sub(EMISSION_COUNT as u64).ok_or(CompilerError::Invalid("RW_TX_EMISSION_WORK"))?;
        let (lv,lr)=self.emission_lane(l,PhysicalField::EmissionLuminance,sources,budget,work/2,&mut cancel)?;
        let (cv,cr)=self.emission_lane(c,PhysicalField::EmissionColor,sources,budget,work-work/2,&mut cancel)?;
        emission_receipt(l,c,lr,cr,&lv,&cv,EMISSION_EXTENT,cancel)
    }
}
#[cfg(test)]
mod emission_tests{
    use super::*;
    #[test] fn s173_uniform_emission_and_off(){
        let mut p=rw_material_system::material_definition::empty_surface();
        p["properties"]["emission_luminance"]=json!(500.0);p["properties"]["emission_color"]=json!([4.0,2.0,0.0]);
        let s=rw_material_system::smart_bundle::resolve_authored(&p).unwrap();
        let r=uniform_physical_emission(&s).unwrap().unwrap();assert_eq!(r["probe"]["edfRgb"],json!([2000.0,1000.0,0.0]));
        p["groupModes"]["Emission"]=json!("OFF");let s=rw_material_system::smart_bundle::resolve_authored(&p).unwrap();assert_eq!(uniform_physical_emission(&s).unwrap().unwrap()["probe"]["edfRgb"],json!([0.0,0.0,0.0]));
    }
    #[test] fn s173_paired_values_not_product_of_means(){
        let s=rw_material_system::smart_bundle::resolve_authored(&rw_material_system::material_definition::empty_surface()).unwrap();let (l,c)=emission_pair(&s).unwrap();
        let r=emission_receipt(l,c,Value::Null,Value::Null,&[[0.0,0.0,0.0],[1000.0,0.0,0.0],[0.0;3],[1000.0,0.0,0.0]],&[[4.0;3],[0.0;3],[4.0;3],[0.0;3]],2,||false).unwrap();assert_eq!(r["stats"][0]["mean"],json!(0.0));
        assert!(emission_receipt(l,c,Value::Null,Value::Null,&[[0.0;3]],&[[0.0;3]],1,||true).is_err());
    }
}

/// Explicit transient comparison options; not authored scene photometry.
#[derive(Clone,Copy,Debug,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct EmissionLayerOptions{pub view_cosine:f64,pub reference_white_cd_m2:f64}
impl EmissionLayerOptions{
 pub fn validate(self)->Result<Self>{if !(0.0..=1.0).contains(&self.view_cosine)||!self.reference_white_cd_m2.is_finite()||self.reference_white_cd_m2<=0.0{return Err(CompilerError::Invalid("RW_TX_EMISSION_REFERENCE_OPTIONS"));}Ok(self)}
}
// Five inputs: the EDF pair, plus coat weight/color/IOR. Two independent
// gates forbid reporting a layered result for unsupported active Fuzz/Film.
const LAYER_KEYS:[&str;7]=["emission_luminance","emission_color","coat_weight","coat_color","coat_ior","fuzz_weight","thin_film_weight"];
fn layer_entry<'s,'p>(surface:&'s ResolvedSurface<'p>,key:&str)->Result<&'s Entry<'p>>{surface.effective().get(key).ok_or(CompilerError::Invalid("RW_TX_EMISSION_LAYER_SOURCE"))}
fn layer_uniform(entry:&Entry<'_>)->Result<Option<[f64;3]>>{
 let rgb=matches!(entry.key(),"emission_color"|"coat_color");
 Ok(match entry.uniform(){Some(UniformValue::Number(v)) if !rgb=>Some([v,0.0,0.0]),Some(UniformValue::Rgb(v)) if rgb=>Some(v),None=>None,_=>return Err(CompilerError::Invalid("RW_TX_EMISSION_LAYER_TYPE"))})
}
fn layer_receipt(options:EmissionLayerOptions,values:&[Vec<[f64;3]>],sources:Vec<Value>,extent:usize,mut cancel:impl FnMut()->bool)->Result<Value>{
 use rw_material_system::contracts::physical_field::{emission_coat_exit,emission_coat_exitance,emission_reference_white};
 let options=options.validate()?;let n=extent.checked_mul(extent).ok_or(CompilerError::Invalid("RW_TX_EMISSION_LAYER_LAYOUT"))?;
 if n==0||values.len()!=LAYER_KEYS.len()||sources.len()!=LAYER_KEYS.len()||values.iter().any(|v|v.len()!=n){return Err(CompilerError::Invalid("RW_TX_EMISSION_LAYER_LAYOUT"));}
 let mut stats=[[f64::INFINITY,0.0,0.0];4];let mut exitance_stats=[f64::INFINITY,0.0,0.0];let mut probe=Value::Null;
 for i in 0..n{if i%64==0{check(&mut cancel)?;}
  if values[5][i][0]!=0.0||values[6][i][0]!=0.0{return Err(CompilerError::Invalid("RW_TX_EMISSION_LAYER_FUZZ_FILM_UNSUPPORTED"));}
  let incident=emission_edf(values[0][i][0],values[1][i]).ok_or(CompilerError::Invalid("RW_TX_EMISSION_PRODUCT"))?;
  let outgoing=emission_coat_exit(incident,values[2][i][0],values[4][i][0],values[3][i],options.view_cosine).ok_or(CompilerError::Invalid("RW_TX_EMISSION_COAT_DOMAIN"))?;
  let relative=emission_reference_white(outgoing,options.reference_white_cd_m2).ok_or(CompilerError::Invalid("RW_TX_EMISSION_REFERENCE_SCALE"))?;
  let y=emission_y(outgoing).ok_or(CompilerError::Invalid("RW_TX_EMISSION_PRODUCT"))?;
  for (j,v) in [outgoing[0],outgoing[1],outgoing[2],y].into_iter().enumerate(){stats[j][0]=stats[j][0].min(v);stats[j][1]+=(v-stats[j][1])/(i+1) as f64;stats[j][2]=stats[j][2].max(v);}
  let exitance=emission_coat_exitance(incident,values[2][i][0],values[4][i][0],values[3][i]).and_then(emission_y).ok_or(CompilerError::Invalid("RW_TX_EMISSION_EXITANCE"))?;
  exitance_stats[0]=exitance_stats[0].min(exitance);exitance_stats[1]+=(exitance-exitance_stats[1])/(i+1) as f64;exitance_stats[2]=exitance_stats[2].max(exitance);
  if i==(extent/2)*extent+extent/2{probe=json!({"exitanceLmM2":exitance,"pixel":[extent/2,extent/2],"unlayeredRgb":incident,"outgoingRgb":outgoing,"photopicY":y,"relativeRgb":relative,"coatWeight":values[2][i][0],"coatColor":values[3][i],"coatIor":values[4][i][0]});}
 }
 check(&mut cancel)?;
 let stats=stats.iter().map(|s|json!({"min":s[0],"mean":s[1],"max":s[2]})).collect::<Vec<_>>();
 Ok(json!({"schema":"rw.emissionLayerReference/1","scope":"CPU_SINGLE_PASS_COAT","coverage":"PER_COVERED_SURFACE_AREA","targetAdmission":"UNQUALIFIED","sceneCalibration":"UNDEFINED","unit":"cd/m2","viewCosine":options.view_cosine,"referenceWhiteCdM2":options.reference_white_cd_m2,"width":extent,"height":extent,"planeMm":if extent==1{Value::Null}else{json!(EMISSION_PLANE)},"stats":stats,"probe":probe,"exitance":{"unit":"lm/m2","quadrature":"MIDPOINT_MU_32","min":exitance_stats[0],"mean":exitance_stats[1],"max":exitance_stats[2]},"referencePatch":{"planeMm":EMISSION_PLANE,"areaM2":0.01,"fluxLm":exitance_stats[1]*0.01,"scope":"REFERENCE_PATCH_ONLY"},"sources":sources}))
}
// A zero on the 64x64 reference grid is not proof of an inactive layer.
fn validate_layer_gates(surface:&ResolvedSurface<'_>)->Result<()>{
 for key in ["fuzz_weight","thin_film_weight"]{if layer_entry(surface,key)?.uniform()!=Some(UniformValue::Number(0.0)){return Err(CompilerError::Invalid("RW_TX_EMISSION_LAYER_FUZZ_FILM_UNSUPPORTED"));}}Ok(())
}
/// Strict native bridge for the candidate triangle-emitter staging. Only a
/// fully covered, proven uniform EDF and supported layer gates are eligible.
/// No sampling of the 64x64 reference patch to infer a mesh emitter.
pub fn uniform_emitter_reference(surface:&ResolvedSurface<'_>)->Result<Option<rw_kernel_gpu::photometric_emitters::UniformEmitter>>{
 validate_layer_gates(surface)?;
 if layer_entry(surface,"geometry_opacity")?.uniform()!=Some(UniformValue::Number(1.0)){return Ok(None);}
 let mut values=Vec::new();for key in &LAYER_KEYS[..5]{let Some(v)=layer_uniform(layer_entry(surface,key)?)? else{return Ok(None);};values.push(v);}
 // The same domain and outgoing model as the candidate emitter table.
 let e=rw_kernel_gpu::photometric_emitters::UniformEmitter{luminance_cd_m2:values[0][0],color:values[1],coat_weight:values[2][0],coat_color:values[3],coat_ior:values[4][0]};
 let incident=emission_edf(e.luminance_cd_m2,e.color).ok_or(CompilerError::Invalid("RW_TX_EMISSION_PRODUCT"))?;
 rw_material_system::contracts::physical_field::emission_coat_exitance(incident,e.coat_weight,e.coat_ior,e.coat_color).ok_or(CompilerError::Invalid("RW_TX_EMISSION_EXITANCE"))?;
 // A disabled coat may retain an authored IOR outside the candidate domain;
 // do not change that retained value to manufacture a qualified source.
 if !(1.0..=3.0).contains(&e.coat_ior)||!e.coat_color.iter().all(|v|(0.0..=1.0).contains(v)){return Ok(None);}
 Ok(Some(e))
}
/// Uniform-only local readout. A spatial selected lane never becomes a local
/// constant. Caller must request the authorized spatial evaluator instead.
pub fn uniform_layered_emission(surface:&ResolvedSurface<'_>,options:EmissionLayerOptions)->Result<Option<Value>>{
 options.validate()?;validate_layer_gates(surface)?;let mut values=Vec::new();let mut sources=Vec::new();
 for key in LAYER_KEYS{let e=layer_entry(surface,key)?;let Some(v)=layer_uniform(e)? else{return Ok(None);};values.push(vec![v]);sources.push(json!({"entry":e.receipt(),"reference":{"route":"UNIFORM"}}));}
 let mut receipt=layer_receipt(options,&values,sources,1,||false)?;
 receipt["uniformEmitterReference"]=match uniform_emitter_reference(surface){Ok(Some(e))=>json!({"scope":"UNIFORM_CANDIDATE_NOT_GPU","input":e}),_=>Value::Null};
 Ok(Some(receipt))
}
impl TextureCompilerService{
 /// Seven selected lanes, one authorized snapshot and common metric grid.
 /// Physical fields reuse the Fixed/PostSample reference; ordinary fields
 /// use the normalized metric CPU oracle, not the production texture bank.
 pub fn layered_emission_reference(&self,surface:&ResolvedSurface<'_>,options:EmissionLayerOptions,sources:&BTreeMap<String,Source<'_>>,remaining:u64,work:u64,mut cancel:impl FnMut()->bool)->Result<Value>{
  options.validate()?;check(&mut cancel)?;
  if let Some(v)=uniform_layered_emission(surface,options)?{check(&mut cancel)?;return Ok(v);}
  let budget=remaining.checked_sub(4*1024*1024).ok_or(CompilerError::Invalid("RW_TX_EMISSION_LAYER_BUDGET"))?;
  let work=work.checked_sub(EMISSION_COUNT as u64*(7+32*3)).ok_or(CompilerError::Invalid("RW_TX_EMISSION_LAYER_WORK"))?;
  let spatial=LAYER_KEYS.iter().map(|k|layer_entry(surface,k)).collect::<Result<Vec<_>>>()?.iter().filter(|e|e.uniform().is_none()).count() as u64;
  let lane_work=work/spatial.max(1);let mut values=Vec::new();let mut receipts=Vec::new();
  for key in LAYER_KEYS{check(&mut cancel)?;let e=layer_entry(surface,key)?;
   let (v,r)=if let Some(v)=layer_uniform(e)?{(vec![v;EMISSION_COUNT],json!({"route":"UNIFORM"}))}
   else if let Some(field)=PhysicalField::from_semantic(key){self.emission_lane(e,field,sources,budget,lane_work,&mut cancel)?}
   else{if budget<32*1024*1024||lane_work<8*1024*1024{return Err(CompilerError::Invalid("RW_TX_EMISSION_LAYER_BUDGET"));}
    let (plan,root)=e.ir_root().ok_or(CompilerError::Invalid("RW_TX_EMISSION_LAYER_SOURCE"))?;
    let rgb=key=="coat_color";let points=evaluate_metric_preview(plan,root,[EMISSION_EXTENT;2],EMISSION_PLANE,sources,&mut cancel).map_err(|e|if e.code=="MAT_IR_CANCELLED"{CompilerError::Cancelled}else{CompilerError::MaterialIr(e)})?;
    let v=points.into_iter().map(|p|match p{Constant::Float(v) if !rgb&&(0.0..=1.0).contains(&v)=>Ok([f64::from(v),0.0,0.0]),Constant::Color(v) if rgb&&v.iter().all(|v|(0.0..=1.0).contains(v))=>Ok(v.map(f64::from)),_=>Err(CompilerError::Invalid("RW_TX_EMISSION_LAYER_TYPE"))}).collect::<Result<Vec<_>>>()?;
    (v,json!({"route":"NORMALIZED_METRIC_REFERENCE","source":plan.root_readback(root).map_err(CompilerError::MaterialIr)?}))};
   receipts.push(json!({"entry":e.receipt(),"reference":r}));values.push(v);
  }
  layer_receipt(options,&values,receipts,EMISSION_EXTENT,cancel)
 }
}
#[cfg(test)]
mod layered_emission_tests{
 use super::*;
 #[test]fn s175_uniform_emitter_bridge_requires_coverage_and_layer_proof(){
  let mut p=rw_material_system::material_definition::empty_surface();p["properties"]["emission_luminance"]=json!(1000.0);p["properties"]["emission_color"]=json!([2.0,1.0,0.0]);
  let s=rw_material_system::smart_bundle::resolve_authored(&p).unwrap();let e=uniform_emitter_reference(&s).unwrap().unwrap();assert_eq!(e.luminance_cd_m2,1000.0);assert_eq!(e.color,[2.0,1.0,0.0]);
  p["properties"]["geometry_opacity"]=json!(0.5);let s=rw_material_system::smart_bundle::resolve_authored(&p).unwrap();assert!(uniform_emitter_reference(&s).unwrap().is_none());
  p["properties"]["fuzz_weight"]=json!(0.5);let s=rw_material_system::smart_bundle::resolve_authored(&p).unwrap();assert!(uniform_emitter_reference(&s).is_err());
 }
 #[test]fn s174_uniform_layered_edf_off_and_fuzz_fence(){
  let opts=EmissionLayerOptions{view_cosine:1.0,reference_white_cd_m2:500.0};
  let mut p=rw_material_system::material_definition::empty_surface();p["properties"]["emission_luminance"]=json!(1000.0);p["properties"]["emission_color"]=json!([1.0,1.0,1.0]);p["properties"]["coat_weight"]=json!(1.0);p["properties"]["coat_ior"]=json!(1.5);p["properties"]["coat_color"]=json!([0.25,0.25,0.25]);
  let s=rw_material_system::smart_bundle::resolve_authored(&p).unwrap();let r=uniform_layered_emission(&s,opts).unwrap().unwrap();assert!((r["probe"]["outgoingRgb"][0].as_f64().unwrap()-480.0).abs()<1e-10);assert!((r["probe"]["relativeRgb"][0].as_f64().unwrap()-0.96).abs()<1e-10);
  p["groupModes"]["Coat"]=json!("OFF");let s=rw_material_system::smart_bundle::resolve_authored(&p).unwrap();assert_eq!(uniform_layered_emission(&s,opts).unwrap().unwrap()["probe"]["outgoingRgb"],json!([1000.0,1000.0,1000.0]));
  p["properties"]["fuzz_weight"]=json!(0.5);let s=rw_material_system::smart_bundle::resolve_authored(&p).unwrap();assert!(uniform_layered_emission(&s,opts).is_err());
 }
}

impl TextureCompilerService{
 /// Owner-local physical EDF inputs at explicit authored UV coordinates in mm.
 /// Fixed physical fields read the real base mip; Dynamic maps after sampling.
 /// Ordinary normalized F/D uses the sealed base-level metric oracle, not the
 /// compressed GPU bank. No point-grid reprojection, texture bake or fallback.
 pub fn scene_emission_samples(&self,surface:&ResolvedSurface<'_>,points:&[[f64;2]],sources:&BTreeMap<String,Source<'_>>,remaining:u64,work:u64,mut cancel:impl FnMut()->bool)->Result<(Vec<rw_kernel_gpu::photometric_emitters::UniformEmitter>,Vec<Value>)>{
  check(&mut cancel)?;validate_layer_gates(surface)?;
  if layer_entry(surface,"geometry_opacity")?.uniform()!=Some(UniformValue::Number(1.0)){return Err(CompilerError::Invalid("RW_PHOTO_SURFACE_COVERAGE"));}
  if points.len()<2||points.len()>1024||points.iter().flatten().any(|v|!v.is_finite()){return Err(CompilerError::Invalid("RW_PHOTO_SURFACE_POINTS"));}
  let available=remaining.checked_sub(16*1024*1024).ok_or(CompilerError::Invalid("RW_TX_EMISSION_BUDGET"))?;
  let spatial=LAYER_KEYS[..5].iter().map(|k|layer_entry(surface,k)).collect::<Result<Vec<_>>>()?.iter().filter(|e|e.uniform().is_none()).count() as u64;
  let lane_work=work.checked_sub(points.len() as u64*256).ok_or(CompilerError::Invalid("RW_TX_EMISSION_WORK"))?/spatial.max(1);
  let mut values=Vec::new();let mut receipts=Vec::new();
  for key in &LAYER_KEYS[..5]{
   check(&mut cancel)?;let e=layer_entry(surface,key)?;
   let rgb=matches!(*key,"emission_color"|"coat_color");
   let (v,route)=if let Some(v)=layer_uniform(e)?{(vec![v;points.len()],json!({"route":"UNIFORM"}))}
   else if let Some((plan,root,range))=e.physical_root(){
    if range.field().semantic()!=*key||range.field().is_rgb()!=rgb{return Err(CompilerError::Invalid("RW_TX_EMISSION_ROLE"));}
    let (a,b)=range.endpoints();if *key=="coat_ior"&&[a[0],b[0]].iter().any(|v|!(1.0..=3.0).contains(v)){return Err(CompilerError::Invalid("RW_PHOTO_COAT_DOMAIN"));}
    match e.rate(){
     Rate::F=>{
      let mut pins=std::collections::BTreeSet::new();let mut retained=0u64;
      for src in sources.values(){if pins.insert(src.fields as *const _ as usize){retained=retained.checked_add(src.fields.retained_bytes()).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;}}
      let storage=self.limits.artifact.max_tight.checked_add(self.limits.artifact.max_copy).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;
      let budget=available.checked_sub(storage).and_then(|b|b.checked_add(retained)).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_BUDGET"))?;
      let artifact=self.compile_physical_fixed_property(plan,root,range,sources,budget,lane_work,&mut cancel)?;
      let mut v=Vec::with_capacity(points.len());for &mm in points{check(&mut cancel)?;let p=artifact.sample_metric(0,mm)?;v.push([f64::from(p[0]),f64::from(p[1]),f64::from(p[2])]);}
      (v,json!({"route":"PHYSICAL_FIXED_BASE_MIP","artifact":artifact.receipt()}))
     },
     Rate::D=>{
      if available<32*1024*1024||lane_work<8*1024*1024{return Err(CompilerError::Invalid("RW_TX_EMISSION_BUDGET"));}
      let samples=rw_material_system::material_ir::evaluate_metric_points(plan,root,points,sources,&mut cancel).map_err(CompilerError::MaterialIr)?;
      let mut v=Vec::with_capacity(points.len());for c in samples{let p=match c{Constant::Float(x) if !rgb=>[x,0.0,0.0,1.0],Constant::Color(x) if rgb=>[x[0],x[1],x[2],1.0],_=>return Err(CompilerError::Invalid("RW_TX_EMISSION_TYPE"))};let p=range.map_pixel(p).ok_or(CompilerError::Invalid("RW_TX_PHYSICAL_RANGE"))?;v.push([f64::from(p[0]),f64::from(p[1]),f64::from(p[2])]);}
      (v,json!({"route":"PHYSICAL_POST_SAMPLE","source":plan.root_readback(root).map_err(CompilerError::MaterialIr)?}))
     },_=>return Err(CompilerError::Invalid("RW_TX_EMISSION_RATE")),
    }
   }else{
    if !matches!(*key,"emission_color"|"coat_weight"|"coat_color")||available<32*1024*1024||lane_work<8*1024*1024{return Err(CompilerError::Invalid("RW_TX_EMISSION_SOURCE"));}
    let (plan,root)=e.ir_root().ok_or(CompilerError::Invalid("RW_TX_EMISSION_SOURCE"))?;
    let samples=rw_material_system::material_ir::evaluate_metric_points(plan,root,points,sources,&mut cancel).map_err(CompilerError::MaterialIr)?;
    let v=samples.into_iter().map(|p|match p{Constant::Float(v) if !rgb&&(0.0..=1.0).contains(&v)=>Ok([f64::from(v),0.0,0.0]),Constant::Color(v) if rgb&&v.iter().all(|v|(0.0..=1.0).contains(v))=>Ok(v.map(f64::from)),_=>Err(CompilerError::Invalid("RW_TX_EMISSION_TYPE"))}).collect::<Result<Vec<_>>>()?;
    (v,json!({"route":"NORMALIZED_METRIC_BASE_REFERENCE","source":plan.root_readback(root).map_err(CompilerError::MaterialIr)?}))
   };
   if v.len()!=points.len(){return Err(CompilerError::Invalid("RW_PHOTO_SURFACE_VALUE_COUNT"));}
   receipts.push(json!({"semantic":key,"entry":e.receipt(),"reference":route}));values.push(v);
  }
  check(&mut cancel)?;
  let emitters=(0..points.len()).map(|i|rw_kernel_gpu::photometric_emitters::UniformEmitter{luminance_cd_m2:values[0][i][0],color:values[1][i],coat_weight:values[2][i][0],coat_color:values[3][i],coat_ior:values[4][i][0]}).collect();
  Ok((emitters,receipts))
 }
}
