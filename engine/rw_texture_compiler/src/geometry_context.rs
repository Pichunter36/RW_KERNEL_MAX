//! Native effective Material IR -> exact regional demand -> private GAS bank.
//! Production shader binding is deliberately not admitted yet.
use std::collections::BTreeMap;
use rw_kernel_gpu::{gas_transport::{GasBank,GasSelector},regional_material::{RegionalScenePlan,Domain,Semantic,AttributeDemand,AttributeSample}};
use rw_material_system::{contracts::Diagnostic,material_ir::{self,GeometrySelector,GeometryDomain,GeometryProjection,ExecutionPlan,Constant,Source},property_pipeline::{PreparedSurface,PreparedSource}};
fn selector(s:&GeometrySelector)->GasSelector{GasSelector{uid:s.uid.clone(),domain:match s.domain{GeometryDomain::Point=>Domain::Point,GeometryDomain::Corner=>Domain::Corner},semantic:if s.projection==GeometryProjection::Mask{Semantic::Mask}else{Semantic::LinearRgba}}}
fn diagnostic(e:String)->Diagnostic{Diagnostic{code:"MAT_GAS_CONTEXT".into(),path:"/geometry".into(),message:e}}
/// The exact admitted scene and sealed plans are borrowed for the whole view.
pub struct PreparedGeometryContext<'a>{scene:&'a RegionalScenePlan,materials:BTreeMap<u32,(&'a PreparedSurface,&'a ExecutionPlan)>,demands:BTreeMap<u32,Vec<GasSelector>>,bank:Option<GasBank>}
impl<'a> PreparedGeometryContext<'a>{
 pub fn prepare(scene:&'a RegionalScenePlan,materials:BTreeMap<u32,(&'a PreparedSurface,&'a ExecutionPlan)>)->Result<Self,String>{
  let mut demands=BTreeMap::new();
  for (&owner,(surface,plan)) in &materials{if owner as usize>=scene.owners().len(){return Err("MAT_GAS_OWNER".into())}let mut unique=BTreeMap::<String,GasSelector>::new();
   for s in surface.geometry_demands(plan).map_err(|e|e.message)?.into_values().flatten(){let d=selector(&s);if let Some(old)=unique.get(&d.uid){if old!=&d{return Err("MAT_GAS_SELECTOR_CONFLICT".into())}}else{unique.insert(d.uid.clone(),d);}}
   if !unique.is_empty(){demands.insert(owner,unique.into_values().collect());}
  }
  let bank=GasBank::prepare(scene,&demands)?;Ok(Self{scene,materials,demands,bank})
 }
 pub fn bank(&self)->Option<&GasBank>{self.bank.as_ref()}
 /// Build a complete private program bank from the same exact selector order
 /// as the GAS bank. Keep the CPU reference independent of GPU admission.
 pub fn prepare_execution(&self,mut cancel:impl FnMut()->bool)->Result<Option<material_ir::renderer_poc::GeometryProgramBank>,String>{
  let mut programs=BTreeMap::new();
  for (&owner,(surface,plan)) in &self.materials{
   if cancel(){return Err("MAT_GAS_CANCELLED".into())}
   let Some(ds)=self.demands.get(&owner)else{continue};
   let bindings=ds.iter().map(|d|GeometrySelector{uid:d.uid.clone(),domain:match d.domain{Domain::Point=>GeometryDomain::Point,Domain::Corner=>GeometryDomain::Corner},projection:if d.semantic==Semantic::Mask{GeometryProjection::Mask}else{GeometryProjection::Rgb}}).collect::<Vec<_>>();
   for (id,_) in surface.geometry_demands(plan).map_err(|e|e.message)?{
    let p=&surface.properties()[id as usize];
    if !rw_kernel_gpu::property_index_table::target_spatial(id as usize){return Err("MAT_GAS_PROPERTY_TARGET_UNSUPPORTED".into())}
    let expected=rw_kernel_gpu::property_index_table::program_kind(id as usize).ok_or("MAT_GAS_PROPERTY_TARGET_UNSUPPORTED")?;
    let program=match &p.source{
     PreparedSource::Dynamic{root,..}=>material_ir::renderer_poc::lower_geometry_root(plan,root,&bindings,&mut cancel),
     PreparedSource::PhysicalDynamic{root,range,..} if id==range.field() as u32=>material_ir::renderer_poc::lower_geometry_physical(plan,root,*range,&bindings,&mut cancel),
     _=>return Err("MAT_GAS_PROPERTY_ROUTE".into()),
    }.map_err(|e|e.message)?;
    if program.instructions().last().map(|r|r.meta()[1])!=Some(expected){return Err("MAT_GAS_PROPERTY_PROGRAM_KIND".into())}
    programs.insert((owner,id),program);
   }
  }
  material_ir::renderer_poc::pack_geometry_programs(&programs).map_err(|e|e.message)
 }
 pub fn selectors(&self,owner:u32)->Option<&[GasSelector]>{self.demands.get(&owner).map(Vec::as_slice)}
 /// Evaluate an effective normalized Dynamic property at an actual hit. A
 /// physical terminal needs its separate physical range conversion, not this API.
 pub fn sample_property(&self,instance:usize,mesh:u32,first:u32,count:u32,primitive:u32,bary:[f64;3],property:u32,sources:&BTreeMap<String,Source<'_>>)->Result<Constant,String>{
  let (owner,_)=self.scene.resolve(instance,mesh,first,count,primitive)?;
  let (surface,plan)=self.materials.get(&owner).ok_or("MAT_GAS_MATERIAL_MISSING")?;
  let p=surface.properties().get(property as usize).filter(|p|p.id==property).ok_or("MAT_GAS_PROPERTY")?;
  let PreparedSource::Dynamic{root,identity}=&p.source else{return Err("MAT_GAS_PROPERTY_ROUTE".into())};
  if plan.roots().get(root).and_then(|i|plan.nodes().get(*i)).map(|n|n.identity())!=Some(identity.as_str()){return Err("MAT_GAS_ROOT_IDENTITY".into())}
  let selectors=self.selectors(owner).ok_or("MAT_GAS_DEMAND_MISSING")?;
  let row=&self.scene.instances()[instance];let begin=row.first_attribute as usize;let attrs=&self.scene.attributes()[begin..begin+row.attribute_count as usize];
  let mut demands=Vec::new();for s in selectors{let a=attrs.iter().find(|a|a.uid==s.uid).ok_or("MAT_GAS_REQUIRED_ATTRIBUTE")?;demands.push(AttributeDemand{uid:&a.uid,revision:a.revision,domain:s.domain,semantic:s.semantic});}
  let needs_uv=plan.requires_metric_coordinates(root).map_err(|e|e.message)?;
  let context=self.scene.prepare_context(instance,needs_uv,false,&demands)?;let point=context.sample(mesh,first,count,primitive,bary)?;
  if point.owner_index!=owner{return Err("MAT_GAS_OWNER_MISMATCH".into())}
  let mm=if needs_uv{point.uv_metric_mm.ok_or("MAT_GAS_UV_REQUIRED")?}else{[0.,0.]};
  let values=material_ir::evaluate_context_points(plan,root,&[mm],sources,|_,s|{
   let i=selectors.iter().position(|v|v==&selector(s)).ok_or_else(||diagnostic("MAT_GAS_UNBOUND_SELECTOR".into()))?;
   Ok(match point.attributes[i]{AttributeSample::LinearRgba(v)=>v,AttributeSample::Mask(v)=>[v,0.,0.,0.]})
  },||false).map_err(|e|e.message)?;values.into_iter().next().ok_or_else(||"MAT_GAS_NO_SAMPLE".into())
 }
}
