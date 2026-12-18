//! III-A1 production fixed-slot lowering. Explicit Sample(F) means composition
//! before filtering; D arithmetic is never flattened. The same point kernels
//! as constant folding/reference are evaluated over a bounded lattice.
use super::*;
use crate::material_ir::MetricSampling;
use rw_texture_engine::AdmittedFields;

/// No shader wire or authoring state. A uniform slot allocates no image.
pub enum FixedSlot<'a> { Uniform(Constant), Sampled { field:LatticeProgram<'a>, mapping:MetricSampling } }
enum Step<'a> { Constant(Constant), Leaf { pixels:&'a [[f32;4]], ty:PortType, projection:Option<FieldProjection> }, Point { op:PointOp, inputs:[usize;3], count:usize } }
pub struct LatticeProgram<'a> {
    steps:Vec<Step<'a>>, lattice:Lattice, identity:String, retained_bytes:u64, ty:PortType,
}
impl<'a> LatticeProgram<'a> {
    pub fn dimensions(&self)->[usize;2]{self.lattice.size}
    pub fn tile_mm(&self)->[f32;2]{self.lattice.tile.map(f32::from_bits)}
    pub fn wraps(&self)->bool{self.lattice.wrap}
    pub fn profile(&self)->&str{&self.lattice.profile}
    pub fn identity(&self)->&str{&self.identity}
    pub fn field_type(&self)->PortType{self.ty}
    pub fn retained_bytes(&self)->u64{self.retained_bytes}
    pub(super) fn work_visits(&self)->Option<u64>{(self.lattice.size[0] as u64).checked_mul(self.lattice.size[1] as u64)?.checked_mul(self.steps.len() as u64)}
    /// Compute a single output in the canonical linear/data RGBA carrier.
    /// No full intermediate field allocation, no sampling or quantization.
    /// Budget covers input pins, scratch and output, excluding metadata/allocator overhead.
    pub fn evaluate(&self,bytes:u64,max_visits:u64,mut cancel:impl FnMut()->bool)->Result<Vec<[f32;4]>> {
        let [w,h]=self.lattice.size;
        let count=w.checked_mul(h).filter(|&n|n>0).ok_or_else(||err("MAT_IR_BUDGET","/","lattice extent"))?;
        let visits=(count as u64).checked_mul(self.steps.len() as u64).ok_or_else(||err("MAT_IR_BUDGET","/","lattice work"))?;
        let scratch=self.steps.len() as u64*std::mem::size_of::<Constant>() as u64;
        let total=self.retained_bytes.checked_add(scratch).and_then(|n|n.checked_add(count as u64*16)).ok_or_else(||err("MAT_IR_BUDGET","/","lattice memory"))?;
        if visits>max_visits||total>bytes{return Err(err("MAT_IR_BUDGET","/","lattice budget"));}
        if cancel(){return Err(err("MAT_IR_CANCELLED","/","cancelled"));}
        let mut output=Vec::new();output.try_reserve_exact(count).map_err(|_|err("MAT_IR_BUDGET","/","lattice allocation"))?;
        if output.capacity()!=count{return Err(err("MAT_IR_BUDGET","/","lattice allocation capacity"));}
        let mut values=vec![Constant::Float(0.0);self.steps.len()];
        for y in 0..h {
            if cancel(){return Err(err("MAT_IR_CANCELLED","/","cancelled"));}
            for x in 0..w {
                if x%64==0&&cancel(){return Err(err("MAT_IR_CANCELLED","/","cancelled"));}
                let idx=y*w+x;
                for (i,step) in self.steps.iter().enumerate(){
                    let value=match step{
                        Step::Constant(c)=>*c,
                        Step::Leaf{pixels,ty,projection}=>{let p=pixels[idx];if let Some(projection)=projection{projection.point(p)}else{match ty{PortType::FieldFloat=>Constant::Float(p[0]),PortType::FieldMask=>Constant::Mask(p[0]),PortType::FieldColor3=>Constant::Color([p[0],p[1],p[2]]),PortType::FieldNormalTS=>composition::field_normal(p,"/fixed-lattice")?,_=>return Err(err("MAT_IR_TYPE","/","unsupported lattice leaf"))}}},
                        Step::Point{op,inputs,count}=>{let mut args=[Constant::Float(0.0);3];for j in 0..*count{args[j]=values[inputs[j]];}composition::check_field_result(composition::evaluate(op,&args[..*count],"/fixed-lattice")?,"/fixed-lattice")?},
                    };values[i]=value;
                }
                let v=*values.last().ok_or_else(||err("MAT_IR_EDGE","/","empty lattice"))?;
                if !v.valid(){return Err(err("MAT_IR_RANGE","/","invalid lattice result"));}
                output.push(match v{Constant::Float(v)|Constant::Mask(v)=>[v,v,v,1.0],Constant::Color(v)|Constant::Normal(v)=>[v[0],v[1],v[2],1.0]});
            }
        }
        if cancel(){return Err(err("MAT_IR_CANCELLED","/","cancelled"));}
        Ok(output)
    }
}
/// Admit a fixed V8 material slot: uniform, or one explicit metric Sample of
/// a compatible native lattice. A Bundle can be projected without evaluating
/// other slots. Sample-after-filter arithmetic, raw fields without a mapping,
/// and non-neutral uniform normals are not silently converted to images.
pub fn prepare_fixed_slot<'a>(p:&ExecutionPlan,root:&str,slot:Slot,sources:&BTreeMap<String,Source<'a>>,mut cancel:impl FnMut()->bool)->Result<FixedSlot<'a>> {
    if sources.len()>MAX_SOURCES{return Err(err("MAT_IR_BUDGET",root,"source count"));}
    if cancel(){return Err(err("MAT_IR_CANCELLED",root,"cancelled"));}
    let mut target=*p.roots.get(root).ok_or_else(||err("MAT_IR_EDGE",root,"unknown root"))?;
    if let PlanValue::Bundle(b)=&p.nodes[target].value{target=*b.get(&slot).ok_or_else(||err("MAT_IR_TYPE",root,"missing slot"))?;}
    let n=&p.nodes[target];
    if !n.value.ty().is_some_and(|ty|slot.accepts(ty)){return Err(err("MAT_IR_TYPE",root,"slot type"));}
    if let PlanValue::Constant(c)=&n.value{
        if matches!(c,Constant::Normal(v) if *v!=[0.0,0.0,1.0]){return Err(err("MAT_IR_DOMAIN",root,"uniform normal requires frame proof"));}
        return Ok(FixedSlot::Uniform(*c));
    }
    let mapping=n.sampling.ok_or_else(||err("MAT_IR_DOMAIN",root,"explicit Sample(F) required; dynamic arithmetic not supported by V8"))?;
    if n.inputs.len()!=1||(slot==Slot::Normal&&!matches!(p.nodes[n.inputs[0]].point_op.as_ref(),Some(PointOp::NormalCombine|PointOp::Blend(Slot::Normal)))){return Err(err("MAT_IR_DOMAIN",root,"normal frame or sample shape"));}
    let field=prepare_lattice_field(p,n.inputs[0],root,sources,&mut cancel)?;
    Ok(FixedSlot::Sampled{field,mapping})
}
/// Canonical semantic root, not a legacy Bundle slot. Reuse the same sealed
/// lattice evaluator and explicit mapping contract. A raw field, normal,
/// Uniform value or postfilter D expression must use its own route.
pub fn prepare_fixed_property_root<'a>(p:&ExecutionPlan,root:&str,semantic:&str,sources:&BTreeMap<String,Source<'a>>,mut cancel:impl FnMut()->bool)->Result<FixedSlot<'a>>{
    if sources.len()>MAX_SOURCES{return Err(err("MAT_IR_BUDGET",root,"source count"));}
    if cancel(){return Err(err("MAT_IR_CANCELLED",root,"cancelled"));}
    if crate::surface_profile::descriptor(semantic).is_none(){return Err(err("MAT_IR_TYPE",root,"canonical property required"));}
    crate::smart_bundle::Entry::map_ir(semantic,p,root)?;
    if root_route(p,root)?!=RootRoute::FixedLattice{return Err(err("MAT_IR_DOMAIN",root,"fixed lattice route required"));}
    let n=&p.nodes[p.roots[root]];
    if !matches!(n.value.ty(),Some(PortType::FieldFloat|PortType::FieldColor3))||n.inputs.len()!=1{return Err(err("MAT_IR_TYPE",root,"normalized scalar or RGB sample required"));}
    let mapping=n.sampling.ok_or_else(||err("MAT_IR_DOMAIN",root,"explicit Sample(F) required"))?;
    let field=prepare_lattice_field(p,n.inputs[0],root,sources,&mut cancel)?;
    Ok(FixedSlot::Sampled{field,mapping})
}
/// Explicit physical-range preparation is a distinct, prefilter operation.
/// A directly sampled normalized leaf or a common-lattice expression is
/// permitted, but a postfilter operator, raw F root, Uniform or NormalTS is not.
/// The caller maps physical values before semantic mip generation.
pub fn prepare_physical_range_root<'a>(p:&ExecutionPlan,root:&str,range:rw_material_contracts::physical_field::PhysicalRange,sources:&BTreeMap<String,Source<'a>>,mut cancel:impl FnMut()->bool)->Result<FixedSlot<'a>>{
    if sources.len()>MAX_SOURCES{return Err(err("MAT_IR_BUDGET",root,"source count"));}
    if cancel(){return Err(err("MAT_IR_CANCELLED",root,"cancelled"));}
    let input=if range.field().is_rgb(){"base_color"}else{"base_weight"};
    crate::smart_bundle::Entry::map_ir(input,p,root)?;
    let n=&p.nodes[*p.roots.get(root).ok_or_else(||err("MAT_IR_EDGE",root,"unknown root"))?];
    let expected=if range.field().is_rgb(){PortType::FieldColor3}else{PortType::FieldFloat};
    if n.value.ty()!=Some(expected)||n.inputs.len()!=1{return Err(err("MAT_IR_TYPE",root,"physical range requires explicit normalized Sample(F)"));}
    let mapping=n.sampling.ok_or_else(||err("MAT_IR_DOMAIN",root,"physical range requires prefilter Sample(F)"))?;
    let field=prepare_lattice_field(p,n.inputs[0],root,sources,&mut cancel)?;
    Ok(FixedSlot::Sampled{field,mapping})
}
/// Shared exact Field closure for production artifact lowering and transient
/// CPU reference. Only a declared Sample caller may use this helper.
pub(super) fn prepare_lattice_field<'a>(p:&ExecutionPlan,target:usize,root:&str,sources:&BTreeMap<String,Source<'a>>,mut cancel:impl FnMut()->bool)->Result<LatticeProgram<'a>> {
    let field=&p.nodes[target];
    if field.class!=ExecutionClass::Field{return Err(err("MAT_IR_DOMAIN",root,"field lattice required"));}
    let lattice=field.lattice.clone().ok_or_else(||err("MAT_IR_DOMAIN",root,"field lattice missing"))?;
    let ty=field.value.ty().ok_or_else(||err("MAT_IR_TYPE",root,"field type"))?;
    let mut reachable=BTreeSet::new();let mut stack=vec![target];
    while let Some(i)=stack.pop(){if reachable.insert(i){stack.extend(p.nodes[i].inputs.iter().copied());}}
    let mut steps=Vec::with_capacity(reachable.len());let mut remap=BTreeMap::new();
    // Account every borrowed admitted set, including unselected outputs, once.
    let mut pins=BTreeSet::new();let mut retained_bytes=0u64;
    for src in sources.values(){if pins.insert(src.fields as *const _ as usize){retained_bytes=retained_bytes.checked_add(src.fields.retained_bytes()).ok_or_else(||err("MAT_IR_BUDGET",root,"retained source bytes"))?;}}
    for i in reachable {
        if cancel(){return Err(err("MAT_IR_CANCELLED",root,"cancelled"));}
        let node=&p.nodes[i];
        if node.class==ExecutionClass::Dynamic||node.lattice.as_ref().is_some_and(|l|l!=&lattice){return Err(err("MAT_IR_DOMAIN",root,"incompatible lattice"));}
        let step=if let PlanValue::Constant(c)=&node.value {Step::Constant(*c)}
        else if let Some(dep)=&node.dependency {
            let mut matching=sources.values().filter(|s|s.requested.scope==dep.scope&&s.requested.library_uid==dep.library_uid&&s.requested.resource_uid==dep.resource_uid&&s.requested.accepted_revision==dep.revision&&s.expected_generation==dep.generation);
            let src=matching.next().ok_or_else(||err("MAT_IR_DEPENDENCY",root,"missing exact binding"))?;
            if matching.any(|other|!std::ptr::eq(other.fields,src.fields)){return Err(err("MAT_IR_DEPENDENCY",root,"ambiguous exact binding"));}
            let (actual,l,d)=checked_source(src,&dep.output,dep.projection,root)?;
            if Some(actual)!=node.value.ty()||&d!=dep||l!=lattice||!matches!(actual,PortType::FieldFloat|PortType::FieldMask|PortType::FieldColor3|PortType::FieldNormalTS){return Err(err("MAT_IR_DEPENDENCY",root,"incompatible field binding"));}
            let fields:&'a AdmittedFields=src.fields;let f=fields.fields().iter().find(|f|f.id()==dep.output).ok_or_else(||err("MAT_IR_DEPENDENCY",root,"missing output"))?;
            Step::Leaf{pixels:f.pixels(),ty:actual,projection:dep.projection}
        } else if let Some(op)=&node.point_op {
            let count=node.inputs.len();if count==0||count>3{return Err(err("MAT_IR_OPERATOR",root,"point arity"));}
            let mut inputs=[0;3];for (j,parent) in node.inputs.iter().enumerate(){inputs[j]=*remap.get(parent).ok_or_else(||err("MAT_IR_EDGE",root,"non-topological operand"))?;}
            Step::Point{op:op.clone(),inputs,count}
        } else{return Err(err("MAT_IR_OPERATOR",root,"unsupported lattice operation"));};
        remap.insert(i,steps.len());steps.push(step);
    }
    Ok(LatticeProgram{steps,lattice,identity:field.identity.clone(),retained_bytes,ty})
}
