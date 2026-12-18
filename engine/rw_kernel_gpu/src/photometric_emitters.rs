//! Candidate CPU light-source staging on the existing admitted MAS plan.
//! No renderer admission, visibility query, persisted light or legacy radiance
//! conversion. Explicit reference inputs are NOT resolved material bindings.
use crate::regional_material::RegionalScenePlan;
use rw_material_contracts::physical_field::{emission_edf,emission_y,emission_coat_exit,emission_coat_exitance,emission_reference_white};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};
use std::sync::Arc;
use rw_render_contracts::wire::WireSceneSnapshot;

// Count expanded instance triangles, not unique meshes. Bound both geometry
// traversal and the candidate CDF allocation independently of the wire budget.
pub const MAX_VISITED_TRIANGLES:usize=2_000_000;
pub const MAX_EMITTER_TRIANGLES:usize=262_144;
#[derive(Clone,Copy,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct UniformEmitter {
 pub luminance_cd_m2:f64,pub color:[f64;3],pub coat_weight:f64,pub coat_ior:f64,pub coat_color:[f64;3],
}
impl UniformEmitter {
 fn edf(self)->Result<[f64;3],String>{
  if !(0.0..=1.0).contains(&self.coat_weight)||!(1.0..=3.0).contains(&self.coat_ior)||!self.coat_color.iter().all(|v|(0.0..=1.0).contains(v)){return Err("RW_PHOTO_COAT_DOMAIN".into());}
  emission_edf(self.luminance_cd_m2,self.color).ok_or("RW_PHOTO_EDF_DOMAIN".into())
 }
 fn exitance(self)->Result<f64,String>{emission_coat_exitance(self.edf()?,self.coat_weight,self.coat_ior,self.coat_color).and_then(emission_y).ok_or("RW_PHOTO_EXITANCE".into())}
 fn directional(self,mu:f64)->Result<[f64;3],String>{emission_coat_exit(self.edf()?,self.coat_weight,self.coat_ior,self.coat_color,mu).ok_or("RW_PHOTO_DIRECTIONAL".into())}
}
/// Explicit comparison scale. Does not calibrate legacy lights or HDRI, nor
/// modify exposure. All PDFs and flux remain in SI regardless of this scale.
#[derive(Clone,Copy,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ReferenceScale{pub white_cd_m2:f64}
impl ReferenceScale{fn validate(self)->Result<(),String>{if self.white_cd_m2.is_finite()&&self.white_cd_m2>0.0{Ok(())}else{Err("RW_PHOTO_SCALE".into())}}}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct OwnerArea{pub owner_index:u32,pub material_uid:Option<String>,pub area_m2:f64,pub triangle_count:usize,pub degenerate_count:usize,pub explicit_reference:bool,pub reference_exitance_lm_m2:Option<f64>,pub reference_flux_lm:Option<f64>}
#[derive(Clone,Copy,Debug)]
struct Triangle{instance:usize,triangle:u32,owner:u32,origin_mm:[f64;3],linear_origin_mm:[f64;3],edge_a_mm:[f64;3],edge_b_mm:[f64;3],normal:[f64;3],area_m2:f64,cumulative_lm:f64,flux_lm:f64}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct EmitterSample{pub instance_uid:String,pub triangle:u32,pub owner_index:u32,pub material_uid:String,pub barycentric:[f64;3],pub position_mm:[f64;3],pub geometric_normal:[f64;3],pub triangle_probability:f64,pub area_pdf_m2:f64,pub distance_m:f64,pub exit_cosine:f64,pub solid_angle_pdf:Option<f64>,pub outgoing_rgb_cd_m2:[f64;3],pub relative_rgb:[f64;3],#[serde(skip_serializing)] receiver_to_emitter:[f64;3]}
#[derive(Clone,Copy,Debug,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct SampleRequest{pub random:[f64;3],pub receiver_mm:[f64;3]}
#[derive(Debug)]
pub struct EmitterPlan{scene:Arc<WireSceneSnapshot>,owners:Vec<OwnerArea>,emitters:BTreeMap<u32,UniformEmitter>,triangles:Vec<Triangle>,total_flux_lm:f64,scale:ReferenceScale}
fn finite(v:[f64;3])->bool{v.iter().all(|x|x.is_finite())}
fn sub(a:[f64;3],b:[f64;3])->[f64;3]{std::array::from_fn(|i|a[i]-b[i])}
fn cross(a:[f64;3],b:[f64;3])->[f64;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn dot(a:[f64;3],b:[f64;3])->f64{(0..3).map(|i|a[i]*b[i]).sum()}
fn length(a:[f64;3])->f64{a[0].hypot(a[1]).hypot(a[2])}
fn linear(m:&[f64;16],v:[f64;3])->[f64;3]{std::array::from_fn(|i|m[i]*v[0]+m[4+i]*v[1]+m[8+i]*v[2])}
fn transform_valid(m:&[f64;16])->bool{
 if m.iter().any(|v|!v.is_finite())||m[3]!=0.0||m[7]!=0.0||m[11]!=0.0||m[15]!=1.0{return false;}
 let scale=[0,1,2,4,5,6,8,9,10].iter().map(|&i|m[i].abs()).fold(0.0_f64,f64::max);
 if scale==0.0{return false;}
 let a=[m[0]/scale,m[1]/scale,m[2]/scale];let b=[m[4]/scale,m[5]/scale,m[6]/scale];let c=[m[8]/scale,m[9]/scale,m[10]/scale];
 dot(a,cross(b,c)).abs()>1e-12
}
fn add(a:f64,b:f64)->Result<f64,String>{let x=a+b;if x.is_finite()&&(b==0.0||x>a){Ok(x)}else{Err("RW_PHOTO_ACCUMULATION_RANGE".into())}}
impl EmitterPlan {
 /// Exact owner lookup; no implicit neutral or first-owner fallback. Unlisted
 /// owners are measured geometrically but have unknown reference flux, not 0.
 pub fn prepare(plan:&RegionalScenePlan,references:&BTreeMap<String,UniformEmitter>,scale:ReferenceScale,mut cancel:impl FnMut()->bool)->Result<Self,String>{
  scale.validate()?;if references.len()>256{return Err("RW_PHOTO_OWNER_BUDGET".into());}
  let visited=plan.instances().iter().try_fold(0usize,|n,r|n.checked_add(r.primitive_count as usize)).ok_or("RW_PHOTO_TRIANGLE_BUDGET")?;
  if visited>MAX_VISITED_TRIANGLES{return Err("RW_PHOTO_TRIANGLE_BUDGET".into());}
  let mut owners=Vec::with_capacity(plan.owners().len());let mut emitters=BTreeMap::new();
  for (i,id) in plan.owners().iter().enumerate(){
   let reference=id.as_ref().and_then(|id|references.get(id)).copied();let exitance=reference.map(UniformEmitter::exitance).transpose()?;
   if let Some(e)=reference{emitters.insert(i as u32,e);}
   owners.push(OwnerArea{owner_index:i as u32,material_uid:id.clone(),area_m2:0.0,triangle_count:0,degenerate_count:0,explicit_reference:reference.is_some(),reference_exitance_lm_m2:exitance,reference_flux_lm:exitance.map(|_|0.0)});
  }
  if emitters.len()!=references.len(){return Err("RW_PHOTO_REFERENCE_OWNER_MISSING".into());}
  let scene=plan.scene_arc();let mut triangles=Vec::new();let mut total=0.0;
  for (instance,row) in plan.instances().iter().enumerate(){
   if cancel(){return Err("RW_PHOTO_CANCELLED".into());}
   let m=&scene.instances[instance].transform;if !transform_valid(m){return Err("RW_PHOTO_TRANSFORM".into());}
   let mesh=&scene.meshes[row.mesh_index as usize];
   let point=|i:u32|{let i=i as usize*3;[mesh.positions[i],mesh.positions[i+1],mesh.positions[i+2]]};
   for span in &plan.spans()[row.first_span as usize..(row.first_span+row.span_count) as usize]{
    let owner=&mut owners[span.owner_index as usize];
    for tri in span.first_triangle..span.first_triangle+span.triangle_count{
     if tri%1024==0&&cancel(){return Err("RW_PHOTO_CANCELLED".into());}
     owner.triangle_count+=1;let i=tri as usize*3;
     let a=point(mesh.indices[i]);let b=point(mesh.indices[i+1]);let c=point(mesh.indices[i+2]);
     // Transform differences before translation, avoiding large-position
     // cancellation. Area follows the actual transformed triangle winding.
     let ea=linear(m,sub(b,a));let eb=linear(m,sub(c,a));let n=cross(ea.map(|v|v*0.001),eb.map(|v|v*0.001));let len=length(n);
     if !finite(ea)||!finite(eb)||!len.is_finite(){return Err("RW_PHOTO_AREA_RANGE".into());}
     if len==0.0{owner.degenerate_count+=1;continue;}
     let area=len*0.5;if area==0.0{return Err("RW_PHOTO_AREA_RANGE".into());}owner.area_m2=add(owner.area_m2,area)?;
     if let Some(exitance)=owner.reference_exitance_lm_m2{
      let flux=area*exitance;if !flux.is_finite()||(exitance>0.0&&flux==0.0){return Err("RW_PHOTO_FLUX_RANGE".into());}
      owner.reference_flux_lm=Some(add(owner.reference_flux_lm.unwrap_or(0.0),flux)?);
      if flux==0.0{continue;}
      if triangles.len()>=MAX_EMITTER_TRIANGLES{return Err("RW_PHOTO_EMITTER_BUDGET".into());}
      let linear_origin=linear(m,a);let origin=std::array::from_fn(|j|linear_origin[j]+m[12+j]);if !finite(origin){return Err("RW_PHOTO_POSITION_RANGE".into());}
      let previous=total;total=add(total,flux)?;
      triangles.push(Triangle{instance,triangle:tri,owner:span.owner_index,origin_mm:origin,linear_origin_mm:linear_origin,edge_a_mm:ea,edge_b_mm:eb,normal:n.map(|v|v/len),area_m2:area,cumulative_lm:total,flux_lm:total-previous});
     }
    }
   }
  }
  if cancel(){return Err("RW_PHOTO_CANCELLED".into());}
  Ok(Self{scene,owners,emitters,triangles,total_flux_lm:total,scale})
 }
 pub fn owners(&self)->&[OwnerArea]{&self.owners}
 pub fn emitter_triangle_count(&self)->usize{self.triangles.len()}
 pub fn total_reference_flux_lm(&self)->f64{self.total_flux_lm}
 /// Power-proportional triangle selection + uniform area sample. A back-facing
 /// draw has zero EDF and no solid-angle PDF; do not silently resample it.
 /// No visibility, MIS, BSDF, or actual light contribution is evaluated here.
 pub fn sample(&self,request:SampleRequest)->Result<Option<EmitterSample>,String>{
  if !request.random.iter().all(|v|(0.0..1.0).contains(v))||!finite(request.receiver_mm){return Err("RW_PHOTO_SAMPLE_DOMAIN".into());}
  if self.triangles.is_empty(){return Ok(None);}
  let target=request.random[0]*self.total_flux_lm;
  let idx=self.triangles.partition_point(|t|t.cumulative_lm<=target).min(self.triangles.len()-1);let t=self.triangles[idx];
  let r=request.random[1].sqrt();let b=[1.0-r,r*(1.0-request.random[2]),r*request.random[2]];
  let position=std::array::from_fn(|i|t.origin_mm[i]+b[1]*t.edge_a_mm[i]+b[2]*t.edge_b_mm[i]);
  // S202: subtract instance translation before adding local offsets.
  // The world-position receipt can round at large coordinates; PDF and visibility
  // must still use the identical receiver-relative point.
  let m=&self.scene.instances[t.instance].transform;
  let delta:[f64;3]=std::array::from_fn(|i|((m[12+i]-request.receiver_mm[i])+t.linear_origin_mm[i]+b[1]*t.edge_a_mm[i]+b[2]*t.edge_b_mm[i])*0.001);let distance=length(delta);
  if !finite(position)||!distance.is_finite()||distance<=0.0{return Err("RW_PHOTO_SAMPLE_DISTANCE".into());}
  let receiver_to_emitter=delta.map(|v|v/distance);let mu=(-dot(t.normal,receiver_to_emitter)).clamp(-1.0,1.0);
  let probability=t.flux_lm/self.total_flux_lm;let pdf=probability/t.area_m2;
  if !probability.is_finite()||probability<=0.0||!pdf.is_finite()||pdf<=0.0{return Err("RW_PHOTO_PDF_RANGE".into());}
  let (solid,edf)=if mu>0.0{let p=pdf*distance*distance/mu;if !p.is_finite()||p<=0.0{return Err("RW_PHOTO_PDF_RANGE".into());}(Some(p),self.emitters[&t.owner].directional(mu)?)}else{(None,[0.0;3])};
  let relative=emission_reference_white(edf,self.scale.white_cd_m2).ok_or("RW_PHOTO_SCALE_RANGE")?;
  Ok(Some(EmitterSample{instance_uid:self.scene.instances[t.instance].id.clone(),triangle:t.triangle,owner_index:t.owner,material_uid:self.owners[t.owner as usize].material_uid.clone().ok_or("RW_PHOTO_OWNER")?,barycentric:b,position_mm:position,geometric_normal:t.normal,triangle_probability:probability,area_pdf_m2:pdf,distance_m:distance,exit_cosine:mu,solid_angle_pdf:solid,outgoing_rgb_cd_m2:edf,relative_rgb:relative,receiver_to_emitter}))
 }
}

/// Bounded, deterministic direct-light oracle. The geometry-only occlusion
/// policy is explicit: all nondegenerate triangles block from either side,
/// regardless of material opacity. Optional cosine-proposal MIS; no material BSDF, GI or production admission.
pub const MAX_DIRECT_SAMPLES:u32=1024;
pub const MAX_DIRECT_TRIANGLE_TESTS:usize=8_000_000;
pub const DIRECT_ENDPOINT_EPSILON_MM:f64=0.00001;
#[derive(Clone,Copy,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct DirectRequest{pub receiver_mm:[f64;3],pub receiver_normal:[f64;3],pub sample_count:u32,pub seed:u32,#[serde(default)] pub compare_mis:bool}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct DirectStatistics{pub mean_rgb_lux:[f64;3],pub standard_error_rgb_lux:[f64;3],pub mean_y_lux:f64,pub standard_error_y_lux:f64}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct DirectEstimate{
 pub scope:&'static str,pub visibility_policy:&'static str,pub request:DirectRequest,pub unit_receiver_normal:[f64;3],pub endpoint_epsilon_mm:f64,
 pub emitter_backface:u32,pub receiver_backface:u32,pub blocked:u32,pub visible:u32,pub no_emitter:u32,pub occluder_triangles:usize,pub triangle_tests:usize,
 pub unoccluded:DirectStatistics,pub geometric_visible:DirectStatistics,pub mis:Option<MisEstimate>,
}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct MisEstimate{pub policy:&'static str,pub emitter_hits:u32,pub other_hits:u32,pub misses:u32,pub no_emitter:u32,pub statistics:DirectStatistics}
#[derive(Clone,Copy)]
struct Blocker{instance:usize,triangle:u32,origin:[f64;3],edge_a:[f64;3],edge_b:[f64;3]}
// All positions here are relative to the receiver in mm. Scale by edge
// magnitude, not absolute world position. Open segment and two-sided test.
fn intersection(b:Blocker,direction:[f64;3])->Result<Option<f64>,String>{
 let scale=b.edge_a.iter().chain(b.edge_b.iter()).map(|x|x.abs()).fold(0.0_f64,f64::max);
 if scale==0.0{return Ok(None);}
 let a=b.edge_a.map(|x|x/scale);let c=b.edge_b.map(|x|x/scale);let offset=b.origin.map(|x|-x/scale);
 let p=cross(direction,c);let det=dot(a,p);
 if det==0.0{return Ok(None);}
 let u=dot(offset,p)/det;if !u.is_finite(){return Err("RW_PHOTO_VISIBILITY_RANGE".into());}if !(0.0..=1.0).contains(&u){return Ok(None);}
 let q=cross(offset,a);let v=dot(direction,q)/det;if !v.is_finite(){return Err("RW_PHOTO_VISIBILITY_RANGE".into());}if v<0.0||u+v>1.0{return Ok(None);}
 let t=dot(c,q)/det*scale;if !t.is_finite(){return Err("RW_PHOTO_VISIBILITY_RANGE".into());}
 Ok(Some(t))
}
fn blocks(b:Blocker,direction:[f64;3],distance_mm:f64)->Result<bool,String>{
 Ok(intersection(b,direction)?.is_some_and(|t|t>DIRECT_ENDPOINT_EPSILON_MM&&t<distance_mm-DIRECT_ENDPOINT_EPSILON_MM))
}
fn power_weight(a:f64,b:f64)->f64{let m=a.max(b);let x=a/m;let y=b/m;x*x/(x*x+y*y)}
fn cosine_direction(n:[f64;3],u:f64,v:f64)->[f64;3]{
 let axis=if n[2].abs()<0.9{[0.0,0.0,1.0]}else{[1.0,0.0,0.0]};let t=cross(axis,n);let t=t.map(|x|x/length(t));let b=cross(n,t);
 let phi=std::f64::consts::TAU*v;let r=u.sqrt();let z=(1.0-u).sqrt();let d=std::array::from_fn(|i|r*phi.cos()*t[i]+r*phi.sin()*b[i]+z*n[i]);let len=length(d);d.map(|x|x/len)
}
#[derive(Default)]
struct Moments{n:u32,mean:[f64;4],m2:[f64;4]}
impl Moments{
 fn finish_empty(self)->DirectStatistics{DirectStatistics{mean_rgb_lux:[0.0;3],standard_error_rgb_lux:[0.0;3],mean_y_lux:0.0,standard_error_y_lux:0.0}}
 fn push(&mut self,rgb:[f64;3])->Result<(),String>{
  let y=emission_y(rgb).ok_or("RW_PHOTO_DIRECT_RANGE")?;let v=[rgb[0],rgb[1],rgb[2],y];self.n+=1;
  for i in 0..4{let d=v[i]-self.mean[i];self.mean[i]+=d/f64::from(self.n);self.m2[i]+=d*(v[i]-self.mean[i]);if !self.mean[i].is_finite()||!self.m2[i].is_finite(){return Err("RW_PHOTO_DIRECT_RANGE".into());}}
  Ok(())
 }
 fn finish(self)->DirectStatistics{
  let stderr=self.m2.map(|x|(x.max(0.0)/(f64::from(self.n)*f64::from(self.n-1))).sqrt());
  DirectStatistics{mean_rgb_lux:[self.mean[0],self.mean[1],self.mean[2]],standard_error_rgb_lux:[stderr[0],stderr[1],stderr[2]],mean_y_lux:self.mean[3],standard_error_y_lux:stderr[3]}
 }
}
// SplitMix64: fixed integer arithmetic; [0,1) from the high 53 bits.
fn next_uniform(state:&mut u64)->f64{
 *state=state.wrapping_add(0x9e3779b97f4a7c15);let mut z=*state;z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);z^=z>>31;
 (z>>11) as f64*(1.0/9007199254740992.0)
}
impl EmitterPlan{
 /// For the staged emitter subset only. E = mean(L * cos(receiver) / p_omega).
 /// Backfaces and blocked draws contribute zero and stay in the denominator.
 /// Standard error is an empirical Monte Carlo estimate, not an error bound.
 pub fn estimate_direct(&self,request:DirectRequest,mut cancel:impl FnMut()->bool)->Result<DirectEstimate,String>{
  let n=length(request.receiver_normal);if !finite(request.receiver_mm)||!n.is_finite()||n<=0.0||!(2..=MAX_DIRECT_SAMPLES).contains(&request.sample_count){return Err("RW_PHOTO_DIRECT_DOMAIN".into());}
  let normal=request.receiver_normal.map(|x|x/n);if (length(normal)-1.0).abs()>1e-12{return Err("RW_PHOTO_DIRECT_NORMAL_RANGE".into());}
  let mut result=DirectEstimate{scope:"STAGED_SUBSET_DIRECT_ILLUMINANCE_REFERENCE",visibility_policy:"ALL_TRIANGLES_TWO_SIDED_OPAQUE_GEOMETRY_ONLY",request,unit_receiver_normal:normal,endpoint_epsilon_mm:DIRECT_ENDPOINT_EPSILON_MM,emitter_backface:0,receiver_backface:0,blocked:0,visible:0,no_emitter:0,occluder_triangles:0,triangle_tests:0,unoccluded:Moments::default().finish_empty(),geometric_visible:Moments::default().finish_empty(),mis:None};
  let mut clear=Moments::default();let mut visible=Moments::default();let mut mis_stats=Moments::default();let mut emitter_hits=0;let mut other_hits=0;let mut misses=0;
  let mut blockers=Vec::new();let meshes=self.scene.meshes.iter().map(|m|(m.id.as_str(),m)).collect::<BTreeMap<_,_>>();let instances=self.scene.instances.iter().enumerate().map(|(i,r)|(r.id.as_str(),i)).collect::<BTreeMap<_,_>>();
  if !self.triangles.is_empty(){
   let visited=self.owners.iter().map(|o|o.triangle_count).sum::<usize>();if visited.checked_mul(request.sample_count as usize).and_then(|n|n.checked_mul(if request.compare_mis{2}else{1})).filter(|n|*n<=MAX_DIRECT_TRIANGLE_TESTS).is_none(){return Err("RW_PHOTO_DIRECT_WORK_BUDGET".into());}
   for (instance,row) in self.scene.instances.iter().enumerate(){
    if cancel(){return Err("RW_PHOTO_CANCELLED".into());}let mesh=meshes.get(row.mesh_id.as_str()).ok_or("RW_PHOTO_MESH")?;let m=&row.transform;
    let point=|i:u32|{let i=i as usize*3;[mesh.positions[i],mesh.positions[i+1],mesh.positions[i+2]]};
    for (tri,f) in mesh.indices.chunks_exact(3).enumerate(){
     if tri%1024==0&&cancel(){return Err("RW_PHOTO_CANCELLED".into());}
     let a=point(f[0]);let ea=linear(m,sub(point(f[1]),a));let eb=linear(m,sub(point(f[2]),a));let area=length(cross(ea.map(|x|x*0.001),eb.map(|x|x*0.001)));
     if !finite(ea)||!finite(eb)||!area.is_finite(){return Err("RW_PHOTO_VISIBILITY_RANGE".into());}if area==0.0{continue;}
     let origin=linear(m,a);let origin=std::array::from_fn(|i|origin[i]+(m[12+i]-request.receiver_mm[i]));if !finite(origin){return Err("RW_PHOTO_VISIBILITY_RANGE".into());}
     blockers.push(Blocker{instance,triangle:tri as u32,origin,edge_a:ea,edge_b:eb});
    }
   }
  }
  result.occluder_triangles=blockers.len();let mut state=u64::from(request.seed);let mut cosine_state=state^0xd1b54a32d192ed03;
  for _ in 0..request.sample_count{
   if cancel(){return Err("RW_PHOTO_CANCELLED".into());}
   let random=std::array::from_fn(|_|next_uniform(&mut state));let draw=self.sample(SampleRequest{random,receiver_mm:request.receiver_mm})?;
   let mut a=[0.0;3];let mut b=[0.0;3];let mut mixed=[0.0;3];
   if let Some(draw)=draw{
    let distance=draw.distance_m*1000.0;if !distance.is_finite()||distance<=2.0*DIRECT_ENDPOINT_EPSILON_MM{return Err("RW_PHOTO_DIRECT_DISTANCE".into());}
    let dir=draw.receiver_to_emitter;let cosine=dot(normal,dir).clamp(-1.0,1.0);
    if let Some(pdf)=draw.solid_angle_pdf{
     if cosine<=0.0{result.receiver_backface+=1;}else{
      a=draw.outgoing_rgb_cd_m2.map(|x|x*(cosine/pdf));if !finite(a){return Err("RW_PHOTO_DIRECT_RANGE".into());}
      let instance=*instances.get(draw.instance_uid.as_str()).ok_or("RW_PHOTO_INSTANCE")?;let mut occluded=false;
      for blocker in &blockers{
       if blocker.instance==instance&&blocker.triangle==draw.triangle{continue;}
       if result.triangle_tests%1024==0&&cancel(){return Err("RW_PHOTO_CANCELLED".into());}result.triangle_tests+=1;
       if blocks(*blocker,dir,distance)?{occluded=true;break;}
      }
      if occluded{result.blocked+=1;}else{result.visible+=1;b=a;if request.compare_mis{let w=power_weight(pdf,cosine/std::f64::consts::PI);mixed=b.map(|x|x*w);}}
     }
    }else{result.emitter_backface+=1;}
   }else{result.no_emitter+=1;}
   if request.compare_mis{
    // Independent cosine-hemisphere proposal. One draw from each technique;
    // nearest geometric hit is authoritative for this explicit opaque oracle.
    let u=next_uniform(&mut cosine_state);let v=next_uniform(&mut cosine_state);let dir=cosine_direction(normal,u,v);let cosine=dot(normal,dir).clamp(0.0,1.0);let pdf_bsdf=cosine/std::f64::consts::PI;
    if pdf_bsdf<=0.0||!pdf_bsdf.is_finite(){return Err("RW_PHOTO_MIS_PDF".into());}
    let mut hit:Option<(Blocker,f64)>=None;
    for blocker in &blockers{
     if result.triangle_tests%1024==0&&cancel(){return Err("RW_PHOTO_CANCELLED".into());}result.triangle_tests+=1;
     if let Some(t)=intersection(*blocker,dir)?{if t>DIRECT_ENDPOINT_EPSILON_MM&&hit.as_ref().map_or(true,|(_,best)|t<*best){hit=Some((*blocker,t));}}
    }
    if let Some((hit,distance))=hit{
     // Exact reciprocal light PDF, not an owner-level average. The table is
     // ordered by instance and original triangle because admitted spans cover
     // each mesh in ascending contiguous order.
     if let Ok(index)=self.triangles.binary_search_by_key(&(hit.instance,hit.triangle),|t|(t.instance,t.triangle)){
      let t=self.triangles[index];let mu=(-dot(t.normal,dir)).clamp(-1.0,1.0);
      if mu>0.0{
       let p_area=(t.flux_lm/self.total_flux_lm)/t.area_m2;let d=distance*0.001;let p_light=p_area*d*d/mu;
       if !p_light.is_finite()||p_light<=0.0{return Err("RW_PHOTO_MIS_PDF".into());}
       let edf=self.emitters[&t.owner].directional(mu.clamp(0.0,1.0))?;let w=power_weight(pdf_bsdf,p_light);
       for i in 0..3{mixed[i]+=edf[i]*(cosine/pdf_bsdf)*w;}emitter_hits+=1;
      }else{other_hits+=1;}
     }else{other_hits+=1;}
    }else{misses+=1;}
    mis_stats.push(mixed)?;
   }
   clear.push(a)?;visible.push(b)?;
  }
  if cancel(){return Err("RW_PHOTO_CANCELLED".into());}result.unoccluded=clear.finish();result.geometric_visible=visible.finish();if request.compare_mis{result.mis=Some(MisEstimate{policy:"ONE_LIGHT_ONE_COSINE_POWER_HEURISTIC_BETA2",emitter_hits,other_hits,misses:if self.triangles.is_empty(){0}else{misses},no_emitter:if self.triangles.is_empty(){misses}else{0},statistics:mis_stats.finish()});}Ok(result)
 }
}

/// Spatial emission reference on authored per-corner UVs. The proposal is
/// area-only, independent of unknown spatial flux, not S175's flux CDF.
/// All nondegenerate triangles of the selected owner must carry explicit UV.
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct SurfacePoint {
 pub instance_uid:String,pub triangle:u32,pub barycentric:[f64;3],pub position_mm:[f64;3],pub metric_mm:[f64;2],pub geometric_normal:[f64;3],pub triangle_probability:f64,pub triangle_area_m2:f64,pub area_pdf_m2:f64,pub solid_angle_pdf:Option<f64>,pub exit_cosine:f64,pub receiver_cosine:f64,pub visible:bool,
}
#[derive(Debug)]
pub struct SurfaceSampleBatch{material_uid:String,batch:SceneSurfaceSampleBatch}
/// Native candidate for a selected subset of multiple material owners. Each
/// sample is tagged with the exact owner and ordered index. No inferred zero
/// for unqualified owners, no persisted schema or production light admission.
#[derive(Debug)]
pub struct SceneSurfaceSampleBatch{material_uids:BTreeSet<String>,area_m2:f64,request:DirectRequest,points:Vec<SurfacePoint>,point_owners:Vec<String>,triangle_tests:usize}
#[derive(Clone,Debug)]
pub struct SceneSurfaceDemand{pub sample_index:usize,pub material_uid:String,pub metric_mm:[f64;2]}
#[derive(Clone,Debug)]
pub struct SceneSurfaceValue{pub sample_index:usize,pub material_uid:String,pub emitter:UniformEmitter}
#[derive(Debug)]
pub struct SceneSurfaceEstimate{pub material_uids:BTreeSet<String>,pub area_m2:f64,pub request:DirectRequest,pub sample_count:usize,pub triangle_tests:usize,pub flux_lm:f64,pub flux_standard_error_lm:f64,pub unoccluded:DirectStatistics,pub geometric_visible:DirectStatistics,pub visible_count:usize,pub probe_material_uid:String,pub probe:SurfacePoint,pub probe_emitter:UniformEmitter,pub probe_exitance_lm_m2:f64,pub probe_outgoing_rgb_cd_m2:[f64;3]}
#[derive(Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct SurfaceEstimate {
 pub material_uid:String,pub area_m2:f64,pub request:DirectRequest,pub sample_count:usize,pub triangle_tests:usize,pub flux_lm:f64,pub flux_standard_error_lm:f64,pub unoccluded:DirectStatistics,pub geometric_visible:DirectStatistics,pub visible_count:usize,pub probe:SurfacePoint,pub probe_emitter:UniformEmitter,pub probe_exitance_lm_m2:f64,pub probe_outgoing_rgb_cd_m2:[f64;3],
}
impl SceneSurfaceSampleBatch{
 pub fn prepare(plan:&RegionalScenePlan,material_uids:&BTreeSet<String>,request:DirectRequest,mut cancel:impl FnMut()->bool)->Result<Self,String>{
  if material_uids.is_empty()||material_uids.len()>256{return Err("RW_PHOTO_OWNER_BUDGET".into());}
  let n=length(request.receiver_normal);
  if !finite(request.receiver_mm)||!n.is_finite()||n<=0.0||!(2..=MAX_DIRECT_SAMPLES).contains(&request.sample_count)||request.compare_mis{return Err("RW_PHOTO_SURFACE_REQUEST".into());}
  let normal=request.receiver_normal.map(|x|x/n);
  if !finite(normal)||(length(normal)-1.0).abs()>1e-12{return Err("RW_PHOTO_DIRECT_NORMAL_RANGE".into());}
  // Reuse the exact S175 world-space geometry and weighted triangle CDF.
  // A constant unit exitance is ONLY a proposal measure, never material EDF.
  let proposal=UniformEmitter{luminance_cd_m2:1.0/std::f64::consts::PI,color:[1.0;3],coat_weight:0.0,coat_ior:1.0,coat_color:[1.0;3]};
  let refs=material_uids.iter().map(|uid|(uid.clone(),proposal)).collect::<BTreeMap<_,_>>();
  let geometry=EmitterPlan::prepare(plan,&refs,ReferenceScale{white_cd_m2:1.0},&mut cancel)?;
  let mut area_m2=0.0;
  for owner in geometry.owners.iter().filter(|o|o.explicit_reference){
   if owner.area_m2<=0.0{return Err("RW_PHOTO_SURFACE_EMPTY".into());}
   area_m2=add(area_m2,owner.area_m2)?;
  }
  if geometry.triangles.is_empty()||area_m2<=0.0{return Err("RW_PHOTO_SURFACE_EMPTY".into());}
  let scene=plan.scene();
  let visited=geometry.owners.iter().map(|o|o.triangle_count).sum::<usize>();
  if visited.checked_mul(request.sample_count as usize).is_none_or(|v|v>MAX_DIRECT_TRIANGLE_TESTS){return Err("RW_PHOTO_DIRECT_WORK_BUDGET".into());}
  // Require complete authored UV coverage before drawing; a lucky draw cannot
  // make an incomplete owner admissible. Never infer planar or world-space UV.
  let mut contexts=BTreeMap::new();
  for (i,t) in geometry.triangles.iter().enumerate(){if i%1024==0&&cancel(){return Err("RW_PHOTO_CANCELLED".into());}
   let mesh=&scene.meshes[plan.instances()[t.instance].mesh_index as usize];
   if mesh.authored_uv.is_none(){return Err("RW_PHOTO_AUTHORED_UV_REQUIRED".into())}
   if let std::collections::btree_map::Entry::Vacant(e)=contexts.entry(t.instance){e.insert(plan.prepare_context(t.instance,true,false,&[])?);}
   let context=&contexts[&t.instance];let mesh_index=plan.instances()[t.instance].mesh_index;
   for b in [[1.0,0.0,0.0],[0.0,1.0,0.0],[0.0,0.0,1.0]]{context.sample(mesh_index,t.triangle,1,0,b)?;}
  }
  let mut blockers=Vec::new();
  for (instance,row) in plan.instances().iter().enumerate(){
   if cancel(){return Err("RW_PHOTO_CANCELLED".into());}
   let mesh=&scene.meshes[row.mesh_index as usize];let m=&scene.instances[instance].transform;
   let point=|i:u32|{let i=i as usize*3;[mesh.positions[i],mesh.positions[i+1],mesh.positions[i+2]]};
   for (tri,f) in mesh.indices.chunks_exact(3).enumerate(){
    if tri%1024==0&&cancel(){return Err("RW_PHOTO_CANCELLED".into());}
    let a=point(f[0]);let ea=linear(m,sub(point(f[1]),a));let eb=linear(m,sub(point(f[2]),a));let area=length(cross(ea.map(|x|x*0.001),eb.map(|x|x*0.001)));
    if !finite(ea)||!finite(eb)||!area.is_finite(){return Err("RW_PHOTO_VISIBILITY_RANGE".into());}if area==0.0{continue;}
    let origin=linear(m,a);let origin=std::array::from_fn(|i|origin[i]+(m[12+i]-request.receiver_mm[i]));if !finite(origin){return Err("RW_PHOTO_VISIBILITY_RANGE".into());}
    blockers.push(Blocker{instance,triangle:tri as u32,origin,edge_a:ea,edge_b:eb});
   }
  }
  let instances=scene.instances.iter().enumerate().map(|(i,r)|(r.id.as_str(),i)).collect::<BTreeMap<_,_>>();
  let mut points=Vec::with_capacity(request.sample_count as usize);let mut point_owners=Vec::with_capacity(request.sample_count as usize);let mut state=u64::from(request.seed);let mut tests=0;
  for _ in 0..request.sample_count{
   if cancel(){return Err("RW_PHOTO_CANCELLED".into());}
   let random=std::array::from_fn(|_|next_uniform(&mut state));let draw=geometry.sample(SampleRequest{random,receiver_mm:request.receiver_mm})?.ok_or("RW_PHOTO_SURFACE_EMPTY")?;
   let instance=*instances.get(draw.instance_uid.as_str()).ok_or("RW_PHOTO_INSTANCE")?;
   let context=contexts.get(&instance).ok_or("RW_PHOTO_INSTANCE")?;
   let point=context.sample(plan.instances()[instance].mesh_index,draw.triangle,1,0,draw.barycentric)?;
   if point.owner_index!=draw.owner_index{return Err("RW_PHOTO_SURFACE_OWNER_MISMATCH".into())}
   let metric_mm=point.uv_metric_mm.ok_or("RW_PHOTO_AUTHORED_UV_REQUIRED")?;
   let index=geometry.triangles.binary_search_by_key(&(instance,draw.triangle),|t|(t.instance,t.triangle)).map_err(|_|"RW_PHOTO_SURFACE_TRIANGLE")?;
   let triangle_area_m2=geometry.triangles[index].area_m2;
   let distance=draw.distance_m*1000.0;if !distance.is_finite()||distance<=2.0*DIRECT_ENDPOINT_EPSILON_MM{return Err("RW_PHOTO_DIRECT_DISTANCE".into());}
   let dir=draw.receiver_to_emitter;let cosine=dot(normal,dir).clamp(-1.0,1.0);
   let mut visible=draw.solid_angle_pdf.is_some()&&cosine>0.0;
   if visible{for blocker in &blockers{
    if blocker.instance==instance&&blocker.triangle==draw.triangle{continue;}
    if tests%1024==0&&cancel(){return Err("RW_PHOTO_CANCELLED".into());}tests+=1;
    if blocks(*blocker,dir,distance)?{visible=false;break;}
   }}
   point_owners.push(draw.material_uid);
   points.push(SurfacePoint{instance_uid:draw.instance_uid,triangle:draw.triangle,barycentric:draw.barycentric,position_mm:draw.position_mm,metric_mm,geometric_normal:draw.geometric_normal,triangle_probability:draw.triangle_probability,triangle_area_m2,area_pdf_m2:draw.area_pdf_m2,solid_angle_pdf:draw.solid_angle_pdf,exit_cosine:draw.exit_cosine,receiver_cosine:cosine,visible});
  }
  if cancel(){return Err("RW_PHOTO_CANCELLED".into());}
  Ok(Self{material_uids:material_uids.clone(),area_m2,request,points,point_owners,triangle_tests:tests})
 }
 pub fn demands(&self)->Vec<SceneSurfaceDemand>{self.points.iter().zip(&self.point_owners).enumerate().map(|(sample_index,(p,uid))|SceneSurfaceDemand{sample_index,material_uid:uid.clone(),metric_mm:p.metric_mm}).collect()}
 pub fn evaluate(&self,values:&[SceneSurfaceValue],cancel:impl FnMut()->bool)->Result<SceneSurfaceEstimate,String>{
  if values.len()!=self.points.len()||values.iter().zip(&self.point_owners).enumerate().any(|(i,(v,uid))|v.sample_index!=i||&v.material_uid!=uid){return Err("RW_PHOTO_SURFACE_VALUE_IDENTITY".into());}
  self.evaluate_values(&values.iter().map(|v|v.emitter).collect::<Vec<_>>(),cancel)
 }
 /// The material compiler supplies one exact typed EDF input per sampled
 /// location. A sample is not a Uniform material or a baked emitter asset.
 fn evaluate_values(&self,emitters:&[UniformEmitter],mut cancel:impl FnMut()->bool)->Result<SceneSurfaceEstimate,String>{
  if emitters.len()!=self.points.len(){return Err("RW_PHOTO_SURFACE_VALUE_COUNT".into());}
  let mut flux_mean=0.0;let mut flux_m2=0.0;let mut clear=Moments::default();let mut visible=Moments::default();let mut visible_count=0;let mut probe_exitance=0.0;let mut probe_outgoing=[0.0;3];
  for (i,(p,e)) in self.points.iter().zip(emitters).enumerate(){
   if cancel(){return Err("RW_PHOTO_CANCELLED".into());}
   let exitance=e.exitance()?;let flux=exitance/p.area_pdf_m2;
   let delta=flux-flux_mean;flux_mean+=delta/(i+1) as f64;flux_m2+=delta*(flux-flux_mean);
   if !flux.is_finite()||(exitance>0.0&&flux==0.0)||!flux_mean.is_finite()||!flux_m2.is_finite(){return Err("RW_PHOTO_FLUX_RANGE".into());}
   let outgoing=if p.exit_cosine>0.0{e.directional(p.exit_cosine)?}else{[0.0;3]};
   let a=if let Some(pdf)=p.solid_angle_pdf{outgoing.map(|v|v*p.receiver_cosine.max(0.0)/pdf)}else{[0.0;3]};
   clear.push(a)?;visible.push(if p.visible{visible_count+=1;a}else{[0.0;3]})?;
   if i==0{probe_exitance=exitance;probe_outgoing=outgoing;}
  }
  if cancel(){return Err("RW_PHOTO_CANCELLED".into());}
  let count=self.points.len();let se=(flux_m2.max(0.0)/(count as f64*(count-1) as f64)).sqrt();
  Ok(SceneSurfaceEstimate{material_uids:self.material_uids.clone(),probe_material_uid:self.point_owners[0].clone(),area_m2:self.area_m2,request:self.request,sample_count:count,triangle_tests:self.triangle_tests,flux_lm:flux_mean,flux_standard_error_lm:se,unoccluded:clear.finish(),geometric_visible:visible.finish(),visible_count,probe:self.points[0].clone(),probe_emitter:emitters[0],probe_exitance_lm_m2:probe_exitance,probe_outgoing_rgb_cd_m2:probe_outgoing})
 }
}


impl SurfaceSampleBatch{
 pub fn prepare(plan:&RegionalScenePlan,material_uid:&str,request:DirectRequest,cancel:impl FnMut()->bool)->Result<Self,String>{
  let batch=SceneSurfaceSampleBatch::prepare(plan,&BTreeSet::from([material_uid.to_owned()]),request,cancel)?;
  Ok(Self{material_uid:material_uid.into(),batch})
 }
 pub fn metric_points(&self)->Vec<[f64;2]>{self.batch.points.iter().map(|p|p.metric_mm).collect()}
 pub fn evaluate(&self,emitters:&[UniformEmitter],cancel:impl FnMut()->bool)->Result<SurfaceEstimate,String>{
  let e=self.batch.evaluate_values(emitters,cancel)?;
  Ok(SurfaceEstimate{material_uid:self.material_uid.clone(),area_m2:e.area_m2,request:e.request,sample_count:e.sample_count,triangle_tests:e.triangle_tests,flux_lm:e.flux_lm,flux_standard_error_lm:e.flux_standard_error_lm,unoccluded:e.unoccluded,geometric_visible:e.geometric_visible,visible_count:e.visible_count,probe:e.probe,probe_emitter:e.probe_emitter,probe_exitance_lm_m2:e.probe_exitance_lm_m2,probe_outgoing_rgb_cd_m2:e.probe_outgoing_rgb_cd_m2})
 }
}

#[cfg(test)]
mod tests{
 use super::*;
 use crate::regional_material::{InstanceSource,SectionSource,wire_geometry_hash};
 use rw_render_contracts::wire::{RenderEpochs,WireInstance,WireMesh,CONTRACT};
 fn source(l:f64)->UniformEmitter{UniformEmitter{luminance_cd_m2:l,color:[1.0;3],coat_weight:0.0,coat_ior:1.5,coat_color:[1.0;3]}}
 fn scale()->ReferenceScale{ReferenceScale{white_cd_m2:500.0}}
 fn plan()->RegionalScenePlan{
  let mesh=WireMesh{id:"mesh".into(),positions:vec![0.0,0.0,0.0,100.0,0.0,0.0,100.0,100.0,0.0,0.0,100.0,0.0],indices:vec![0,1,2,0,2,3,0,0,0],authored_uv:None,authored_frames:None};
  let sha=wire_geometry_hash(&mesh).unwrap();
  let make=|id:&str,transform|WireInstance{id:id.into(),mesh_id:"mesh".into(),material_id:None,transform};
  let instances=vec![make("a",[1.0,0.0,0.0,0.0,0.0,1.0,0.0,0.0,0.0,0.0,1.0,0.0,0.0,0.0,0.0,1.0]),make("b",[-2.0,0.0,0.0,0.0,0.0,3.0,0.0,0.0,0.0,0.0,1.0,0.0,1000.0,0.0,0.0,1.0])];
  let mut sources=Vec::new();for i in &instances{sources.push(InstanceSource{object_uid:i.id.clone(),mesh_uid:"mesh".into(),wire_geometry_sha256:sha.clone(),sections:vec![SectionSource{first_triangle:0,triangle_count:1,slot_uid:Some("emitter".into()),material_uid:Some("user:emit".into())},SectionSource{first_triangle:1,triangle_count:2,slot_uid:None,material_uid:Some("user:other".into())}],attributes:vec![]});}
  let scene=WireSceneSnapshot{contract:CONTRACT.into(),scene_id:"photo".into(),revision:1,epochs:RenderEpochs{geometry:1,transform:1,appearance:1},units:"mm".into(),up:"Z".into(),handedness:"RH".into(),meshes:vec![mesh],materials:vec![],lights:vec![],instances};
  let known=BTreeSet::from(["user:emit".into(),"user:other".into()]);RegionalScenePlan::admit(Arc::new(scene),sources,&known).unwrap()
 }
 fn authored_plan()->RegionalScenePlan{
  use rw_render_contracts::wire::{WireAuthoredUv,AUTHORED_UV_CONTRACT,AUTHORED_UV_SCENE};
  let original=plan();let mut scene=(*original.scene_arc()).clone();scene.contract=AUTHORED_UV_SCENE.into();
  scene.meshes[0].authored_uv=Some(WireAuthoredUv{contract:AUTHORED_UV_CONTRACT.into(),units:"NORMALIZED".into(),reference_mm:200.0,corner_uv:vec![-1.0,0.0,1.0,0.0,1.0,1.0,10.0,20.0,11.0,21.0,10.0,21.0,0.0,0.0,0.0,0.0,0.0,0.0]});
  let sha=wire_geometry_hash(&scene.meshes[0]).unwrap();let sources=scene.instances.iter().map(|i|InstanceSource{object_uid:i.id.clone(),mesh_uid:"mesh".into(),wire_geometry_sha256:sha.clone(),sections:vec![SectionSource{first_triangle:0,triangle_count:1,slot_uid:Some("emitter".into()),material_uid:Some("user:emit".into())},SectionSource{first_triangle:1,triangle_count:2,slot_uid:None,material_uid:Some("user:other".into())}],attributes:vec![]}).collect();
  RegionalScenePlan::admit(Arc::new(scene),sources,&BTreeSet::from(["user:emit".into(),"user:other".into()])).unwrap()
 }
 #[test]fn s235_gas_prepared_context_and_scene_samples(){
  use crate::regional_material::{AttributeDemand,AttributeSample,AttributeSource,Domain,Semantic,attribute_payload_hash};
  use rw_render_contracts::wire::{WireAuthoredFrames,AUTHORED_FRAME_CONTRACT,AUTHORED_FRAME_SCENE};
  let original=authored_plan();
  let make=|selected:f32,unused:f32,metric:bool|{
   let mut scene=(*original.scene_arc()).clone();scene.contract=AUTHORED_FRAME_SCENE.into();
   let mesh=&mut scene.meshes[0];let count=mesh.indices.len();
   mesh.authored_frames=Some(WireAuthoredFrames{contract:AUTHORED_FRAME_CONTRACT.into(),corner_normals:[0.,0.,1.].repeat(count),corner_tangents:[1.,0.,0.,1.].repeat(count)});
   if metric{let uv=mesh.authored_uv.as_mut().unwrap();uv.units="METRIC_METRES".into();uv.reference_mm=1000.;}
   let sha=wire_geometry_hash(mesh).unwrap();
   let attr=|uid:&str,domain:Domain,semantic:Semantic,values:Vec<f32>|AttributeSource{uid:uid.into(),revision:3,domain,semantic,payload_sha256:attribute_payload_hash(&values),values};
   let sources=scene.instances.iter().enumerate().map(|(i,w)|{
    let mut mask=vec![0.;count];mask[..6].copy_from_slice(&[selected,1.,1.,1.,0.,0.]);if i==1{mask[..3].fill(0.25);}
    InstanceSource{object_uid:w.id.clone(),mesh_uid:w.mesh_id.clone(),wire_geometry_sha256:sha.clone(),sections:vec![SectionSource{first_triangle:0,triangle_count:1,slot_uid:Some("emitter".into()),material_uid:Some("user:emit".into())},SectionSource{first_triangle:1,triangle_count:2,slot_uid:None,material_uid:Some("user:other".into())}],attributes:vec![attr("mask",Domain::Corner,Semantic::Mask,mask),attr("color",Domain::Point,Semantic::LinearRgba,vec![1.,0.,0.,1.,0.,1.,0.,1.,0.,0.,1.,1.,1.,1.,1.,1.]),attr("unused",Domain::Corner,Semantic::Mask,vec![unused;count])]}
   }).collect();
   RegionalScenePlan::admit(Arc::new(scene),sources,&BTreeSet::from(["user:emit".into(),"user:other".into()])).unwrap()
  };
  let p=make(0.,0.,false);let unused=make(0.,1.,false);let changed=make(0.5,0.,false);let metres=make(0.,0.,true);
  // Private selected-stream GPU transport: actual instance-specific values,
  // no duplicate POINT index stream and no unselected payload identity.
  use crate::gas_transport::{GasBank,GasSelector,ABI};
  let (owner,_)=p.resolve(0,0,0,1,0).unwrap();
  let ds=BTreeMap::from([(owner,vec![GasSelector{uid:"color".into(),domain:Domain::Point,semantic:Semantic::LinearRgba},GasSelector{uid:"mask".into(),domain:Domain::Corner,semantic:Semantic::Mask}])]);
  let bank=GasBank::prepare(&p,&ds).unwrap().unwrap();let words=bank.words();assert_eq!(&words[..8],&[ABI,2,1,4,9,50,0,0]);
  assert_eq!(bank.identity(),GasBank::prepare(&unused,&ds).unwrap().unwrap().identity());assert_ne!(bank.identity(),GasBank::prepare(&changed,&ds).unwrap().unwrap().identity());
  assert_ne!(bank.identity_bytes(),GasBank::prepare(&metres,&ds).unwrap().unwrap().identity_bytes());
  assert!(GasBank::prepare(&original,&ds).is_err());assert!(GasBank::prepare(&p,&BTreeMap::new()).unwrap().is_none());
  let mask=AttributeDemand{uid:"mask",revision:3,domain:Domain::Corner,semantic:Semantic::Mask};let color=AttributeDemand{uid:"color",revision:3,domain:Domain::Point,semantic:Semantic::LinearRgba};
  let demands=[mask.clone(),color.clone()];let a=p.prepare_context(0,true,true,&demands).unwrap();let b=p.prepare_context(1,true,true,&demands).unwrap();
  assert_eq!(p.instances()[0].mesh_index,p.instances()[1].mesh_index);assert_ne!(a.binding_sha256(),b.binding_sha256());
  assert_eq!(a.binding_sha256(),unused.prepare_context(0,true,true,&demands).unwrap().binding_sha256());assert_ne!(a.binding_sha256(),changed.prepare_context(0,true,true,&demands).unwrap().binding_sha256());
  let bary=[0.5,0.25,0.25];let x=a.sample(0,0,2,0,bary).unwrap();let y=b.sample(0,0,2,0,bary).unwrap();
  assert_eq!(x.owner_index,y.owner_index);assert_eq!(x.slot_uid,Some("emitter"));assert_eq!(x.position_mm,[50.,25.,0.]);assert_eq!(x.uv_metric_mm,Some([0.,50.]));
  assert_eq!(x.attributes,vec![AttributeSample::Mask(0.5),AttributeSample::LinearRgba([0.5,0.25,0.25,1.])]);assert_eq!(y.attributes[0],AttributeSample::Mask(0.25));
  let frame=x.authored_frame.unwrap();assert_eq!(frame.normal,[0.,0.,1.]);assert_eq!(frame.tangent,[1.,0.,0.]);assert!((frame.uv_metric_metres[1]-0.05).abs()<1e-7);
  let seam=a.sample(0,1,1,0,[1.,0.,0.]).unwrap();assert_ne!(seam.owner_index,x.owner_index);assert_eq!(seam.attributes,vec![AttributeSample::Mask(1.),AttributeSample::LinearRgba([1.,0.,0.,1.])]);assert_eq!(seam.uv_metric_mm,Some([2000.,4000.]));
  assert_eq!(metres.prepare_context(0,true,false,&[]).unwrap().sample(0,0,1,0,[0.,0.,1.]).unwrap().uv_metric_mm,Some([1000.,1000.]));
  assert!(a.sample(1,0,2,0,bary).is_err());assert!(a.sample(0,0,1,1,bary).is_err());assert!(a.sample(0,0,1,0,[1.,1.,0.]).is_err());assert!(a.sample(0,2,1,0,bary).is_err());
  assert!(p.prepare_context(0,false,false,&[AttributeDemand{revision:2,..mask.clone()}]).is_err());assert!(p.prepare_context(0,false,false,&[mask.clone(),mask]).is_err());assert!(original.prepare_context(0,true,true,&[]).is_err());assert!(plan().prepare_context(0,true,false,&[]).is_err());
  let empty=p.prepare_context(0,false,false,&[]).unwrap().sample(0,0,1,0,bary).unwrap();assert!(empty.attributes.is_empty());assert!(empty.uv_metric_mm.is_none());assert!(empty.authored_frame.is_none());
  let q=DirectRequest{receiver_mm:[50.,25.,1000.],receiver_normal:[0.,0.,-1.],sample_count:64,seed:42,compare_mis:false};
  let batch=SceneSurfaceSampleBatch::prepare(&p,&BTreeSet::from(["user:emit".into(),"user:other".into()]),q,||false).unwrap();
  for point in &batch.points{let i=if point.instance_uid=="a"{0}else{1};let sampled=p.prepare_context(i,true,false,&[]).unwrap().sample(0,point.triangle,1,0,point.barycentric).unwrap();assert_eq!(sampled.uv_metric_mm,Some(point.metric_mm));}
 }
 #[test]fn s177_authored_corner_uv_and_area_proposal(){
  let p=authored_plan();let context=p.prepare_context(0,true,false,&[]).unwrap();assert_eq!(context.sample(0,0,1,0,[0.5,0.25,0.25]).unwrap().uv_metric_mm,Some([0.0,50.0]));assert_eq!(context.sample(0,1,1,0,[1.0,0.0,0.0]).unwrap().uv_metric_mm,Some([2000.0,4000.0]));
  let q=DirectRequest{receiver_mm:[50.0,25.0,1000.0],receiver_normal:[0.0,0.0,-1.0],sample_count:128,seed:42,compare_mis:false};
  assert!(SurfaceSampleBatch::prepare(&plan(),"user:emit",q,||false).is_err());assert!(SurfaceSampleBatch::prepare(&p,"user:emit",DirectRequest{compare_mis:true,..q},||false).is_err());assert!(SurfaceSampleBatch::prepare(&p,"user:emit",q,||true).is_err());
  let a=SurfaceSampleBatch::prepare(&p,"user:emit",q,||false).unwrap();let b=SurfaceSampleBatch::prepare(&p,"user:emit",q,||false).unwrap();assert_eq!(a.metric_points(),b.metric_points());near(a.batch.area_m2,0.035);
  assert!(a.batch.points.iter().any(|p|p.instance_uid=="a"));assert!(a.batch.points.iter().any(|p|p.instance_uid=="b"));for point in &a.batch.points{near(point.area_pdf_m2,1.0/0.035);let b=point.barycentric;near(point.metric_mm[0],200.0*(-b[0]+b[1]+b[2]));near(point.metric_mm[1],200.0*b[2]);}
  let result=a.evaluate(&vec![source(1000.0);128],||false).unwrap();near(result.flux_lm,35.0*std::f64::consts::PI);near(result.flux_standard_error_lm,0.0);assert!(result.geometric_visible.mean_y_lux>0.0);assert!(result.geometric_visible.mean_y_lux<=result.unoccluded.mean_y_lux);
  let varied=a.metric_points().iter().map(|p|source(1000.0+p[0])).collect::<Vec<_>>();let result=a.evaluate(&varied,||false).unwrap();assert!(result.flux_standard_error_lm>0.0);assert!(a.evaluate(&[],||false).is_err());assert!(a.evaluate(&varied,||true).is_err());
 }
 #[test]fn s202_multi_owner_area_proposal_exact_identity_and_zero(){
  let p=authored_plan();let ids=BTreeSet::from(["user:emit".into(),"user:other".into()]);
  let q=DirectRequest{receiver_mm:[50.0,25.0,1000.0],receiver_normal:[0.0,0.0,-1.0],sample_count:1024,seed:42,compare_mis:false};
  let a=SceneSurfaceSampleBatch::prepare(&p,&ids,q,||false).unwrap();near(a.area_m2,0.07);
  let d=a.demands();assert_eq!(d.len(),1024);assert!(d.iter().any(|v|v.material_uid=="user:emit"));assert!(d.iter().any(|v|v.material_uid=="user:other"));
  for (p,v) in a.points.iter().zip(&d){near(p.area_pdf_m2,1.0/0.07);if v.material_uid=="user:other"{assert!(v.metric_mm[0]>=2000.0);}}
  let mut values=d.iter().map(|v|SceneSurfaceValue{sample_index:v.sample_index,material_uid:v.material_uid.clone(),emitter:source(1000.0)}).collect::<Vec<_>>();
  let r=a.evaluate(&values,||false).unwrap();near(r.flux_lm,70.0*std::f64::consts::PI);near(r.flux_standard_error_lm,0.0);
  for v in &mut values{if v.material_uid=="user:other"{v.emitter=source(0.0);}}
  let r=a.evaluate(&values,||false).unwrap();let target=35.0*std::f64::consts::PI;assert!((r.flux_lm-target).abs()<6.0*r.flux_standard_error_lm);assert!(r.flux_standard_error_lm>0.0);
  assert!(a.evaluate(&values[..1023],||false).is_err());values.swap(0,1);assert!(a.evaluate(&values,||false).is_err());values.swap(0,1);values[0].material_uid="user:unknown".into();assert!(a.evaluate(&values,||false).is_err());
  assert!(SceneSurfaceSampleBatch::prepare(&plan(),&ids,q,||false).is_err());assert!(SceneSurfaceSampleBatch::prepare(&p,&ids,q,||true).is_err());
 }
 #[test]fn s202_receiver_relative_pdf_survives_large_translation(){
  let original=plan();let mut scene=(*original.scene_arc()).clone();let offset=1152921504606846976.0;
  for instance in &mut scene.instances{instance.transform[12]+=offset;}
  let sha=wire_geometry_hash(&scene.meshes[0]).unwrap();let sources=scene.instances.iter().map(|i|InstanceSource{object_uid:i.id.clone(),mesh_uid:"mesh".into(),wire_geometry_sha256:sha.clone(),sections:vec![SectionSource{first_triangle:0,triangle_count:1,slot_uid:None,material_uid:Some("user:emit".into())},SectionSource{first_triangle:1,triangle_count:2,slot_uid:None,material_uid:Some("user:other".into())}],attributes:vec![]}).collect();
  let p=RegionalScenePlan::admit(Arc::new(scene),sources,&BTreeSet::from(["user:emit".into(),"user:other".into()])).unwrap();
  let refs=BTreeMap::from([("user:emit".into(),source(1000.0))]);let e=EmitterPlan::prepare(&p,&refs,scale(),||false).unwrap();
  let a=e.sample(SampleRequest{random:[0.0,0.25,0.5],receiver_mm:[offset,0.0,1000.0]}).unwrap().unwrap();
  let d=(1.0_f64+0.05*0.05+0.025*0.025).sqrt();near(a.distance_m,d);near(a.receiver_to_emitter[0],0.05/d);near(a.exit_cosine,1.0/d);near(a.solid_angle_pdf.unwrap(),a.area_pdf_m2*d*d*d);
 }
 fn blocker(origin:[f64;3])->Blocker{Blocker{instance:0,triangle:0,origin,edge_a:[100.0,0.0,0.0],edge_b:[0.0,100.0,0.0]}}
 #[test]fn s176_cosine_and_power_heuristic_domains(){
  for n in [[0.0,0.0,1.0],[0.0,0.0,-1.0],[1.0,0.0,0.0]]{for u in [0.0,0.25,0.999]{let d=cosine_direction(n,u,0.25);near(length(d),1.0);near(dot(n,d),(1.0-u).sqrt());}}
  near(power_weight(2.0,1.0),0.8);near(power_weight(1.0,2.0),0.2);near(power_weight(1e300,1e300),0.5);
 }
 #[test]fn s176_open_segment_two_sided_visibility(){
  let b=blocker([-25.0,-25.0,500.0]);assert!(blocks(b,[0.0,0.0,1.0],1000.0).unwrap());
  let reversed=Blocker{edge_a:b.edge_b,edge_b:b.edge_a,..b};assert!(blocks(reversed,[0.0,0.0,1.0],1000.0).unwrap());
  for z in [0.0,1000.0,1200.0,-100.0]{assert!(!blocks(blocker([-25.0,-25.0,z]),[0.0,0.0,1.0],1000.0).unwrap());}
  assert!(!blocks(blocker([100.0,100.0,500.0]),[0.0,0.0,1.0],1000.0).unwrap());
 }
 #[test]fn s176_direct_estimator_deterministic_backfaces_empty_and_cancel(){
  let p=plan();let refs=BTreeMap::from([("user:emit".into(),source(1000.0))]);let e=EmitterPlan::prepare(&p,&refs,scale(),||false).unwrap();
  let q=DirectRequest{receiver_mm:[50.0,25.0,1000.0],receiver_normal:[0.0,0.0,-2.0],sample_count:1024,seed:42,compare_mis:true};
  let a=e.estimate_direct(q,||false).unwrap();let b=e.estimate_direct(q,||false).unwrap();
  assert_eq!(serde_json::to_value(&a).unwrap(),serde_json::to_value(&b).unwrap());assert_eq!(a.visible+a.emitter_backface,1024);assert_eq!(a.blocked,0);let mis=a.mis.as_ref().unwrap();assert_eq!(mis.emitter_hits+mis.other_hits+mis.misses+mis.no_emitter,1024);assert!(mis.statistics.mean_y_lux>0.0);assert!(a.visible>0&&a.emitter_backface>0);assert_eq!(a.unit_receiver_normal,[0.0,0.0,-1.0]);near(a.unoccluded.mean_y_lux,a.geometric_visible.mean_y_lux);assert!(a.geometric_visible.mean_y_lux>0.0&&a.geometric_visible.standard_error_y_lux>0.0);
  let back=e.estimate_direct(DirectRequest{receiver_normal:[0.0,0.0,1.0],..q},||false).unwrap();assert_eq!(back.visible,0);assert_eq!(back.receiver_backface,a.visible);near(back.unoccluded.mean_y_lux,0.0);
  let empty=EmitterPlan::prepare(&p,&BTreeMap::new(),scale(),||false).unwrap().estimate_direct(q,||false).unwrap();assert_eq!(empty.no_emitter,1024);assert_eq!(empty.mis.as_ref().unwrap().no_emitter,1024);assert_eq!(empty.geometric_visible.mean_y_lux,0.0);
  assert!(e.estimate_direct(DirectRequest{receiver_normal:[0.0;3],..q},||false).is_err());assert!(e.estimate_direct(DirectRequest{sample_count:1,..q},||false).is_err());assert!(e.estimate_direct(q,||true).is_err());
 }
 #[test]fn s176_near_emitter_cosine_hits_and_nee_stream_invariance(){
  let p=plan();let e=EmitterPlan::prepare(&p,&BTreeMap::from([("user:emit".into(),source(1000.0))]),scale(),||false).unwrap();let q=DirectRequest{receiver_mm:[60.0,30.0,10.0],receiver_normal:[0.0,0.0,-1.0],sample_count:512,seed:123,compare_mis:true};
  let a=e.estimate_direct(q,||false).unwrap();let b=e.estimate_direct(DirectRequest{compare_mis:false,..q},||false).unwrap();assert!(a.mis.as_ref().unwrap().emitter_hits>0);assert!(a.mis.as_ref().unwrap().statistics.mean_y_lux>0.0);assert_eq!(serde_json::to_value(&a.geometric_visible).unwrap(),serde_json::to_value(&b.geometric_visible).unwrap());assert!(b.mis.is_none());
 }
 #[test]fn s176_scene_blocker_keeps_unoccluded_energy_and_zeroes_visible(){
  // Single emitting triangle, an independent large opaque geometric blocker,
  // with an unqualified material: the geometry policy does not infer opacity.
  let base=plan();let mut scene=(*base.scene_arc()).clone();scene.instances.truncate(1);
  let mesh=WireMesh{id:"block".into(),positions:vec![-1000.0,-1000.0,500.0,2000.0,-1000.0,500.0,0.0,2000.0,500.0],indices:vec![0,1,2],authored_uv:None,authored_frames:None};
  let sha=wire_geometry_hash(&mesh).unwrap();scene.meshes.push(mesh);scene.instances.push(WireInstance{id:"blocker".into(),mesh_id:"block".into(),material_id:None,transform:scene.instances[0].transform});
  let sources=vec![InstanceSource{object_uid:"a".into(),mesh_uid:"mesh".into(),wire_geometry_sha256:wire_geometry_hash(&scene.meshes[0]).unwrap(),sections:vec![SectionSource{first_triangle:0,triangle_count:1,slot_uid:None,material_uid:Some("user:emit".into())},SectionSource{first_triangle:1,triangle_count:2,slot_uid:None,material_uid:Some("user:other".into())}],attributes:vec![]},InstanceSource{object_uid:"blocker".into(),mesh_uid:"block".into(),wire_geometry_sha256:sha,sections:vec![SectionSource{first_triangle:0,triangle_count:1,slot_uid:None,material_uid:Some("user:other".into())}],attributes:vec![]}];
  let p=RegionalScenePlan::admit(Arc::new(scene),sources,&BTreeSet::from(["user:emit".into(),"user:other".into()])).unwrap();let e=EmitterPlan::prepare(&p,&BTreeMap::from([("user:emit".into(),source(1000.0))]),scale(),||false).unwrap();
  let a=e.estimate_direct(DirectRequest{receiver_mm:[50.0,25.0,1000.0],receiver_normal:[0.0,0.0,-1.0],sample_count:128,seed:0,compare_mis:true},||false).unwrap();assert_eq!(a.blocked,128);assert_eq!(a.visible,0);assert!(a.unoccluded.mean_y_lux>4.9&&a.unoccluded.mean_y_lux<=5.0);assert_eq!(a.geometric_visible.mean_y_lux,0.0);assert_eq!(a.geometric_visible.standard_error_y_lux,0.0);assert_eq!(a.occluder_triangles,3);assert_eq!(a.mis.as_ref().unwrap().statistics.mean_y_lux,0.0);
 }
 fn near(a:f64,b:f64){assert!((a-b).abs()<=1e-10*b.abs().max(1.0),"{a} != {b}");}
 #[test]fn s175_world_area_shared_mesh_mirror_and_pdf(){
  let p=plan();let references=BTreeMap::from([("user:emit".into(),source(1000.0))]);let e=EmitterPlan::prepare(&p,&references,scale(),||false).unwrap();
  assert_eq!(e.emitter_triangle_count(),2);near(e.owners()[0].area_m2,0.035);near(e.owners()[1].area_m2,0.035);assert_eq!(e.owners()[1].degenerate_count,2);assert_eq!(e.owners()[1].reference_flux_lm,None);near(e.total_reference_flux_lm(),35.0*std::f64::consts::PI);
  let a=e.sample(SampleRequest{random:[0.0,0.25,0.5],receiver_mm:[50.0,25.0,1000.0]}).unwrap().unwrap();assert_eq!(a.instance_uid,"a");assert_eq!(a.position_mm,[50.0,25.0,0.0]);assert_eq!(a.geometric_normal,[0.0,0.0,1.0]);near(a.triangle_probability,1.0/7.0);near(a.area_pdf_m2,1.0/0.035);near(a.solid_angle_pdf.unwrap(),a.area_pdf_m2);assert_eq!(a.relative_rgb,[2.0;3]);
  let b=e.sample(SampleRequest{random:[0.9,0.25,0.5],receiver_mm:[900.0,75.0,1000.0]}).unwrap().unwrap();assert_eq!(b.instance_uid,"b");assert_eq!(b.position_mm,[900.0,75.0,0.0]);assert_eq!(b.geometric_normal,[0.0,0.0,-1.0]);near(b.triangle_probability,6.0/7.0);assert_eq!(b.solid_angle_pdf,None);assert_eq!(b.outgoing_rgb_cd_m2,[0.0;3]);
  let front=e.sample(SampleRequest{random:[0.9,0.25,0.5],receiver_mm:[900.0,75.0,-1000.0]}).unwrap().unwrap();near(front.solid_angle_pdf.unwrap(),front.area_pdf_m2);
 }
 #[test]fn s175_flux_distribution_and_unqualified_inputs(){
  let p=plan();let refs=BTreeMap::from([("user:emit".into(),source(1000.0)),("user:other".into(),source(2000.0))]);let e=EmitterPlan::prepare(&p,&refs,scale(),||false).unwrap();assert_eq!(e.emitter_triangle_count(),4);near(e.total_reference_flux_lm(),105.0*std::f64::consts::PI);
  let zero=EmitterPlan::prepare(&p,&BTreeMap::from([("user:emit".into(),source(0.0))]),scale(),||false).unwrap();assert_eq!(zero.emitter_triangle_count(),0);assert_eq!(zero.owners()[0].reference_flux_lm,Some(0.0));assert!(zero.sample(SampleRequest{random:[0.0;3],receiver_mm:[0.0;3]}).unwrap().is_none());
  assert!(EmitterPlan::prepare(&p,&BTreeMap::from([("user:absent".into(),source(1000.0))]),scale(),||false).is_err());assert!(EmitterPlan::prepare(&p,&refs,ReferenceScale{white_cd_m2:0.0},||false).is_err());assert!(EmitterPlan::prepare(&p,&refs,scale(),||true).is_err());assert!(EmitterPlan::prepare(&p,&BTreeMap::from([("user:emit".into(),source(-1.0))]),scale(),||false).is_err());
  assert!(e.sample(SampleRequest{random:[1.0,0.0,0.0],receiver_mm:[0.0;3]}).is_err());assert!(e.sample(SampleRequest{random:[0.0;3],receiver_mm:[0.0;3]}).is_err());
 }
 #[test]fn s175_affine_domain(){
  let mut m=[1.0,0.0,0.0,0.0,0.0,1.0,0.0,0.0,0.0,0.0,1.0,0.0,1e15,0.0,0.0,1.0];assert!(transform_valid(&m));m[3]=0.5;assert!(!transform_valid(&m));m[3]=0.0;m[0]=0.0;assert!(!transform_valid(&m));
 }
}
