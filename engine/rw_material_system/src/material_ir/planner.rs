//! Deterministic bounded DAG lowering, structural CSE and logical liveness.
use super::{GeometrySelector, FieldProjection, Constant, Definition, ExecutionClass, Expr, Slot, Source, MAX_NODES, MAX_EXECUTION_RECORDS, MAX_ROOTS, MAX_PARAMETERS, MAX_SOURCES, diagnostic, valid_id};
use crate::contracts::Diagnostic;
use super::composition::{self, OverlayMode, PointOp, PointValue};
use rw_texture_engine::PortType;
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};
type Result<T> = std::result::Result<T,Diagnostic>;

#[derive(Clone, Debug, PartialEq)]
struct Lattice {size:[usize;2],tile:[u32;2],wrap:bool,profile:String}
impl Lattice {fn key(&self)->Value {json!(["texel-center/top-left/1",self.size,self.tile,self.wrap,self.profile])}}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Dependency {pub scope:String,pub library_uid:Option<String>,pub resource_uid:String,pub revision:u64,pub generation:String,pub output:String,pub projection:Option<FieldProjection>}
impl Dependency {fn key(&self)->Value {if let Some(p)=self.projection{json!([self.scope,self.library_uid,self.resource_uid,self.revision,self.generation,self.output,p])}else{json!([self.scope,self.library_uid,self.resource_uid,self.revision,self.generation,self.output])}}}
#[derive(Clone, Debug, PartialEq)]
pub enum PlanValue {Constant(Constant), Typed(PortType), Bundle(BTreeMap<Slot,usize>)}
impl PlanValue {fn ty(&self)->Option<PortType>{match self {Self::Constant(c)=>Some(c.ty()),Self::Typed(t)=>Some(*t),Self::Bundle(_)=>None}}}
#[derive(Clone, Debug)]
pub struct PlannedNode {
    value:PlanValue, class:ExecutionClass, lattice:Option<Lattice>,
    inputs:Vec<usize>, identity:String, operation:&'static str, detail:Value,
    dependency:Option<Dependency>, geometry_selector:Option<GeometrySelector>, point_op:Option<PointOp>, sampling:Option<super::MetricSampling>, normal_strength:Option<f32>, uses:usize,last_use:usize,
}
impl PlannedNode {
    pub fn value(&self)->&PlanValue{&self.value} pub fn class(&self)->ExecutionClass{self.class}
    pub fn inputs(&self)->&[usize]{&self.inputs} pub fn identity(&self)->&str{&self.identity}
    pub fn operation(&self)->&str{self.operation} pub fn detail(&self)->&Value{&self.detail}
    pub(super) fn dependency(&self)->Option<&Dependency>{self.dependency.as_ref()}
    pub(super) fn point_op(&self)->Option<&PointOp>{self.point_op.as_ref()}
    pub(crate) fn sampling(&self)->Option<super::MetricSampling>{self.sampling}
    pub fn geometry_selector(&self)->Option<&GeometrySelector>{self.geometry_selector.as_ref()}
    pub fn normal_strength(&self)->f32{self.normal_strength.unwrap_or(1.)}
    pub fn uses(&self)->usize{self.uses} pub fn last_use(&self)->usize{self.last_use}
}
#[derive(Debug)]
pub struct ExecutionPlan {nodes:Vec<PlannedNode>,roots:BTreeMap<String,usize>,authored:BTreeMap<String,String>,dependencies:BTreeSet<Dependency>,identity:String,peak_live:usize}
impl ExecutionPlan {
    pub fn nodes(&self)->&[PlannedNode]{&self.nodes} pub fn roots(&self)->&BTreeMap<String,usize>{&self.roots}
    pub fn authored_identities(&self)->&BTreeMap<String,String>{&self.authored}
    pub fn dependencies(&self)->&BTreeSet<Dependency>{&self.dependencies} pub fn identity(&self)->&str{&self.identity}
    /// Only the effective sealed root closure contributes geometry demand.
    pub fn geometry_demands(&self,root:&str)->Result<Vec<GeometrySelector>>{
        let mut todo=vec![*self.roots.get(root).ok_or_else(||err("MAT_IR_EDGE",root,"unknown plan root"))?];
        let mut seen=BTreeSet::new();let mut result=BTreeSet::new();
        while let Some(i)=todo.pop(){if seen.insert(i){let n=&self.nodes[i];if let Some(s)=n.geometry_selector(){result.insert(s.clone());}todo.extend(n.inputs.iter().copied());}}
        Ok(result.into_iter().collect())
    }
    pub fn requires_metric_coordinates(&self,root:&str)->Result<bool>{
        let mut todo=vec![*self.roots.get(root).ok_or_else(||err("MAT_IR_EDGE",root,"unknown plan root"))?];let mut seen=BTreeSet::new();
        while let Some(i)=todo.pop(){if seen.insert(i){let n=&self.nodes[i];if n.sampling.is_some(){return Ok(true);}todo.extend(n.inputs.iter().copied());}}Ok(false)
    }
    /// Transient exact root provenance. Traverse only the reachable sealed
    /// closure: no dependency inherited from a sibling property. Constant
    /// folding can remove sampled leaves; this is not an authoring demand list.
    pub fn root_readback(&self,root:&str)->Result<Value>{
        let &index=self.roots.get(root).ok_or_else(||err("MAT_IR_EDGE",root,"unknown plan root"))?;
        let mut seen=BTreeSet::new();let mut deps=BTreeSet::new();let mut todo=vec![index];
        while let Some(i)=todo.pop(){if seen.insert(i){let n=&self.nodes[i];todo.extend(n.inputs.iter().copied());if let Some(d)=n.dependency(){deps.insert(d.clone());}}}
        let sources=deps.iter().map(|d|json!({"scope":d.scope,"libraryUid":d.library_uid,"resourceUid":d.resource_uid,"revision":d.revision,"generation":d.generation,"output":d.output,"projection":d.projection})).collect::<Vec<_>>();
        Ok(json!({"rootIdentity":self.nodes[index].identity(),"operation":self.nodes[index].operation(),"reachableRecords":seen.len(),"sources":sources,"scope":"SEALED_EXECUTION_CLOSURE"}))
    }
    /// Full structural witness for a request-local reuse hit. Sealed root
    /// digests are lookup keys; matching immutable operations, typed values,
    /// lattice, dependencies and ordered operands prove exact equivalence.
    pub fn same_root_as(&self,root:&str,other:&Self,other_root:&str)->bool{
        let (Some(&a),Some(&b))=(self.roots.get(root),other.roots.get(other_root)) else{return false;};
        let mut todo=vec![(a,b)];let mut seen=BTreeSet::new();
        while let Some((a,b))=todo.pop(){if !seen.insert((a,b)){continue;}
            let x=&self.nodes[a];let y=&other.nodes[b];
            if x.identity!=y.identity||x.operation!=y.operation||x.detail!=y.detail||x.value!=y.value||x.class!=y.class||x.lattice!=y.lattice||x.dependency!=y.dependency||x.geometry_selector!=y.geometry_selector||x.point_op!=y.point_op||x.sampling!=y.sampling||x.normal_strength!=y.normal_strength||x.inputs.len()!=y.inputs.len(){return false;}
            todo.extend(x.inputs.iter().copied().zip(y.inputs.iter().copied()));
        }true
    }
    /// Revalidate only selected sealed roots against the current admitted
    /// leases before a batch allocates/compiles any carriers. Inactive sibling
    /// roots are not demanded. Aliases of the same lease are legal; two distinct
    /// leases for the same exact dependency are ambiguous. No pixel evaluation.
    pub fn verify_selected_sources(&self,roots:&[&str],sources:&BTreeMap<String,Source<'_>>,mut cancel:impl FnMut()->bool)->Result<()> {
        if sources.len()>MAX_SOURCES{return Err(err("MAT_IR_BUDGET","/","source count"));}
        let mut todo=Vec::new();let mut seen=BTreeSet::new();
        for root in roots{todo.push(*self.roots.get(*root).ok_or_else(||err("MAT_IR_EDGE",root,"unknown plan root"))?);}
        while let Some(i)=todo.pop(){
            if cancel(){return Err(err("MAT_IR_CANCELLED","/","source preflight cancelled"));}
            if !seen.insert(i){continue;}
            let n=&self.nodes[i];todo.extend(n.inputs.iter().copied());
            if let Some(dep)=n.dependency(){
                let mut matched:Option<&rw_texture_engine::AdmittedFields>=None;
                for src in sources.values().filter(|s|s.requested.scope==dep.scope&&s.requested.library_uid==dep.library_uid&&s.requested.resource_uid==dep.resource_uid&&s.requested.accepted_revision==dep.revision&&s.expected_generation==dep.generation){
                    let (ty,lattice,actual)=checked_source(src,&dep.output,dep.projection,"source preflight")?;
                    if n.value.ty()!=Some(ty)||n.lattice.as_ref()!=Some(&lattice)||&actual!=dep{return Err(err("MAT_IR_DEPENDENCY","/","source differs from sealed root"));}
                    if matched.is_some_and(|prior|!std::ptr::eq(prior,src.fields)){return Err(err("MAT_IR_DEPENDENCY","/","ambiguous exact source lease"));}
                    matched=Some(src.fields);
                }
                if matched.is_none(){return Err(err("MAT_IR_DEPENDENCY","/","selected exact source unavailable"));}
            }
        }
        if cancel(){return Err(err("MAT_IR_CANCELLED","/","source preflight cancelled"));}Ok(())
    }
    /// Logical plan records, NOT pixel bytes or GPU memory reservation.
    pub fn peak_live_records(&self)->usize{self.peak_live}
}
/// Exact, sealed routing for ordinary material preparation. A directly sampled
/// tangent normal uses the existing normal-map carrier, never the scalar VM.
/// A composed lattice is evaluated before filtering; no error-driven fallback.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum RootRoute { Uniform, DirectNormal, FixedLattice, Dynamic }
pub fn root_route(p:&ExecutionPlan,root:&str)->Result<RootRoute>{
    let n=&p.nodes[*p.roots.get(root).ok_or_else(||err("MAT_IR_EDGE",root,"unknown plan root"))?];
    match (&n.value,n.class){
        (PlanValue::Constant(_),ExecutionClass::Uniform)=>Ok(RootRoute::Uniform),
        (PlanValue::Typed(ty),ExecutionClass::Dynamic)=>{
            if n.sampling.is_some(){
                let leaf=&p.nodes[n.inputs[0]];
                if *ty==PortType::FieldNormalTS&&leaf.dependency.is_some(){return Ok(RootRoute::DirectNormal);}
                if leaf.dependency.is_none()&&leaf.class==ExecutionClass::Field{return Ok(RootRoute::FixedLattice);}
            }
            if *ty==PortType::FieldNormalTS{return Err(err("MAT_IR_DOMAIN",root,"normal composition needs tangent frame proof"));}
            Ok(RootRoute::Dynamic)
        },
        _=>Err(err("MAT_IR_DOMAIN",root,"material root requires explicit sampling or uniform value")),
    }
}
pub fn direct_normal_sample<'a>(p:&ExecutionPlan,root:&str,sources:&BTreeMap<String,Source<'a>>)->Result<(&'a rw_texture_engine::AdmittedFields,Dependency,super::MetricSampling)>{
    if root_route(p,root)?!=RootRoute::DirectNormal{return Err(err("MAT_IR_DOMAIN",root,"not a direct tangent normal sample"));}
    let n=&p.nodes[p.roots[root]];let leaf=&p.nodes[n.inputs[0]];
    let dep=leaf.dependency.as_ref().ok_or_else(||err("MAT_IR_DEPENDENCY",root,"normal source missing"))?;
    let mut matched:Option<&rw_texture_engine::AdmittedFields>=None;
    for src in sources.values().filter(|s|s.requested.scope==dep.scope&&s.requested.library_uid==dep.library_uid&&s.requested.resource_uid==dep.resource_uid&&s.requested.accepted_revision==dep.revision&&s.expected_generation==dep.generation){
        let (ty,lattice,actual)=checked_source(src,&dep.output,dep.projection,root)?;
        if ty!=PortType::FieldNormalTS||&actual!=dep||Some(&lattice)!=leaf.lattice.as_ref(){return Err(err("MAT_IR_DEPENDENCY",root,"normal binding differs from plan"));}
        if matched.is_some_and(|prior|!std::ptr::eq(prior,src.fields)){return Err(err("MAT_IR_DEPENDENCY",root,"ambiguous normal source"));}
        matched=Some(src.fields);
    }
    Ok((matched.ok_or_else(||err("MAT_IR_DEPENDENCY",root,"exact normal source unavailable"))?,dep.clone(),n.sampling.ok_or_else(||err("MAT_IR_DOMAIN",root,"normal mapping missing"))?))
}
/// Authored nodes whose resolved expression changed, including additions/removals.
/// No hash alone is used to CSE mutable entities. No publication or dirty cache side effects.
pub fn changed_nodes(a:&ExecutionPlan,b:&ExecutionPlan)->BTreeSet<String>{a.authored.keys().chain(b.authored.keys()).filter(|k|a.authored.get(*k)!=b.authored.get(*k)).cloned().collect()}
fn hash(value:&Value)->String {let mut h=Sha256::new();h.update(b"rw.material.ir.poc/1\0");h.update(value.to_string().as_bytes());format!("{:x}",h.finalize())}
fn err(code:&str,id:&str,msg:&str)->Diagnostic{diagnostic(code,id,msg)}
fn sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn checked_source(src:&Source<'_>,output:&str,projection:Option<FieldProjection>,id:&str)->Result<(PortType,Lattice,Dependency)> {
    if &src.requested!=src.fields.resolved_recipe_ref()||!sha(&src.expected_generation)||src.expected_generation!=src.fields.identity().generation_sha256 {return Err(err("MAT_IR_DEPENDENCY",id,"exact source revision or generation mismatch"));}
    let f=src.fields.fields().iter().find(|f|f.id()==output).ok_or_else(||err("MAT_IR_DEPENDENCY",id,"output missing from admitted set"))?;
    // Physical height and packed vectors are not dimensionless scalar/color.
    let ty=if let Some(p)=projection{if !p.admits(f.semantic(),f.declared_encoding(),f.field_type()){return Err(err("MAT_IR_TYPE",id,"invalid explicit field projection"));}p.result_type()}else{match (f.field_type(),f.semantic()) {("F.float","roughness"|"metalness"|"coat"|"ao"|"data")=>PortType::FieldFloat,("F.mask","mask")=>PortType::FieldMask,("F.color3","baseColor"|"color"|"emissionColor")=>PortType::FieldColor3,("F.normalTS","normalTS")=>PortType::FieldNormalTS,_=>return Err(err("MAT_IR_TYPE",id,"unsupported field semantic"))}};
    let r=src.fields.resolved_recipe_ref();
    Ok((ty,Lattice{size:src.fields.dimensions(),tile:src.fields.tile_mm().map(f32::to_bits),wrap:src.fields.wraps(),profile:src.fields.profile().into()},Dependency{scope:r.scope.clone(),library_uid:r.library_uid.clone(),resource_uid:r.resource_uid.clone(),revision:r.accepted_revision,generation:src.expected_generation.clone(),output:output.into(),projection}))
}
struct Lower {nodes:Vec<PlannedNode>,intern:BTreeMap<String,usize>}
impl Lower {
    fn add(&mut self,operation:&'static str,detail:Value,value:PlanValue,class:ExecutionClass,lattice:Option<Lattice>,inputs:Vec<usize>,dependency:Option<Dependency>)->usize {
        let local=json!([operation,detail,inputs]);let key=local.to_string();
        // Full structural equality with interned operand identities, not hash equality.
        if let Some(&i)=self.intern.get(&key){return i;}
        let identity=hash(&json!([operation,detail,inputs.iter().map(|&i|&self.nodes[i].identity).collect::<Vec<_>>() ]));
        let i=self.nodes.len();self.nodes.push(PlannedNode{value,class,lattice,inputs,identity,operation,detail,dependency,geometry_selector:None,point_op:None,sampling:None,normal_strength:None,uses:0,last_use:i});self.intern.insert(key,i);i
    }
    fn constant(&mut self,c:Constant)->usize{self.add("constant/1",c.key(),PlanValue::Constant(c),ExecutionClass::Uniform,None,vec![],None)}
    fn bundle(&mut self,b:BTreeMap<Slot,usize>)->usize {
        let class=b.values().map(|&i|self.nodes[i].class).max().unwrap_or(ExecutionClass::Uniform);
        let inputs=b.values().copied().collect();
        let detail=json!(b.keys().map(|s|s.id()).collect::<Vec<_>>());
        self.add("bundle/1",detail,PlanValue::Bundle(b),class,None,inputs,None)
    }
    fn bundle_slots(&self,i:usize,id:&str)->Result<BTreeMap<Slot,usize>> {
        match &self.nodes[i].value {PlanValue::Bundle(b)=>Ok(b.clone()),_=>Err(err("MAT_IR_TYPE",id,"composition requires a bundle"))}
    }
    fn point(&mut self,op:PointOp,args:Vec<usize>,id:&str)->Result<usize> {
        self.point_impl(op,args,id,false)
    }
    fn point_impl(&mut self,op:PointOp,args:Vec<usize>,id:&str,explicit_normal_field:bool)->Result<usize> {
        let mut class=ExecutionClass::Uniform;let mut lattice=None;let mut constants=vec![];
        for &p in &args {
            let n=&self.nodes[p];
            if n.class!=ExecutionClass::Uniform {
                if class!=ExecutionClass::Uniform&&class!=n.class {return Err(err("MAT_IR_DOMAIN",id,"mixed field and sampled operands"));}
                class=n.class;
                if let Some(l)=&n.lattice {
                    if lattice.as_ref().is_some_and(|x|x!=l) {return Err(err("MAT_IR_DOMAIN",id,"different generation lattices require explicit resample or sample"));}
                    lattice=Some(l.clone());
                }
            }
            if let PlanValue::Constant(c)=&n.value {constants.push(*c);}
        }
        if explicit_normal_field {
            // Every operand is a raw field, with the same exact lattice
            // (extent, physical tile, boundary, profile and coordinate convention).
            // The authored Field operator declares a common tangent-plane frame.
            if class!=ExecutionClass::Field||lattice.is_none()||args.iter().any(|&i|self.nodes[i].class!=ExecutionClass::Field){return Err(err("MAT_IR_DOMAIN",id,"normal field composition requires a common raw lattice"));}
        }else if matches!(&op,PointOp::Blend(Slot::Normal)|PointOp::NormalCombine)&&class!=ExecutionClass::Uniform {
            return Err(err("MAT_IR_DOMAIN",id,"nonuniform sampled normal composition needs tangent frame proof"));
        }
        if class==ExecutionClass::Uniform {return Ok(self.constant(composition::evaluate(&op,&constants,id)?));}
        let mut detail=json!([op.key(),if class==ExecutionClass::Field{"lattice-before-filter"}else{"sample-after-filter"}]);
        if let Some((f,b))=op.affine(){detail.as_array_mut().expect("array").extend([json!(f),json!(b)]);}
        if let PointOp::RgbRebase(a,b)=&op{detail.as_array_mut().expect("array").extend([json!(a),json!(b)]); }
        let i=self.add(op.id(),detail,PlanValue::Typed(op.result_type(class)),class,lattice,args,None);
        self.nodes[i].point_op=Some(op);Ok(i)
    }
    // Shared exact lane kernels: direct projection and full bundle lowering
    // must fold endpoints/identity in precisely the same way. Keep slot
    // identity in PointOp (not the generic scalar/colour operator's slot).
    fn slot_blend(&mut self,slot:Slot,x:usize,y:usize,mask:usize,id:&str)->Result<usize> {
        if [x,y].iter().any(|&i|!self.nodes[i].value.ty().is_some_and(|t|slot.accepts(t)))||self.nodes[mask].value.ty()!=Some(PortType::FieldMask){return Err(err("MAT_IR_TYPE",id,"blend slot or mask type mismatch"));}
        if x==y||self.nodes[mask].value==PlanValue::Constant(Constant::Mask(0.0)){return Ok(x);}
        if self.nodes[mask].value==PlanValue::Constant(Constant::Mask(1.0)){return Ok(y);}
        self.point(PointOp::Blend(slot),vec![x,y,mask],id)
    }
    fn slot_multiply(&mut self,slot:Slot,x:usize,y:usize,id:&str)->Result<usize> {
        if slot==Slot::Normal{return Err(err("MAT_IR_TYPE",id,"normal modulation requires NormalCombine"));}
        if [x,y].iter().any(|&i|!self.nodes[i].value.ty().is_some_and(|t|slot.accepts(t))){return Err(err("MAT_IR_TYPE",id,"multiply slot type mismatch"));}
        if matches!(&self.nodes[y].value,PlanValue::Constant(Constant::Float(v)) if *v==1.0)||matches!(&self.nodes[y].value,PlanValue::Constant(Constant::Color(v)) if *v==[1.0;3]) {return Ok(x);}
        self.point(PointOp::Multiply(slot),vec![x,y],id)
    }
    fn blend(&mut self,base:usize,top:usize,mask:usize,id:&str)->Result<usize> {
        let a=self.bundle_slots(base,id)?;let b=self.bundle_slots(top,id)?;
        if self.nodes[mask].value.ty()!=Some(PortType::FieldMask){return Err(err("MAT_IR_TYPE",id,"blend mask required; no scalar cast"));}
        // D27 sparse union: a one-sided property survives even at mask endpoints.
        if a.keys().eq(b.keys()) {
            if let PlanValue::Constant(Constant::Mask(m))=&self.nodes[mask].value {
                if *m==0.0{return Ok(base);} if *m==1.0{return Ok(top);}
            }
        }
        let mut slots=BTreeMap::new();
        for slot in Slot::ALL {
            let i=match (a.get(&slot),b.get(&slot)) {
                (Some(&x),Some(&y))=>self.slot_blend(slot,x,y,mask,id)?,
                (Some(&x),None)|(None,Some(&x))=>x,
                (None,None)=>continue,
            };
            slots.insert(slot,i);
        }
        Ok(self.bundle(slots))
    }
    fn overlay(&mut self,base:usize,detail:usize,modes:&BTreeMap<Slot,OverlayMode>,id:&str)->Result<usize> {
        let mut a=self.bundle_slots(base,id)?;let b=self.bundle_slots(detail,id)?;
        if modes.is_empty()||b.len()!=modes.len()||modes.iter().any(|(s,m)|!b.contains_key(s)||matches!(m,OverlayMode::Multiply)&&!a.contains_key(s)) {
            return Err(err("MAT_IR_TYPE",id,"overlay needs exactly the selected present slots"));
        }
        for (&slot,&mode) in modes {
            let y=b[&slot];
            let i=match mode {
                OverlayMode::Replace=>y,
                OverlayMode::Multiply=>self.slot_multiply(slot,a[&slot],y,id)?,
            };a.insert(slot,i);
        }
        Ok(self.bundle(a))
    }

}
fn topology(d:&Definition)->Result<Vec<String>> {
    if d.nodes.is_empty()||d.nodes.len()>MAX_NODES||d.roots.is_empty()||d.roots.len()>MAX_ROOTS||d.parameters.len()>MAX_PARAMETERS{return Err(err("MAT_IR_BUDGET","/","graph count limit"));}
    let mut incoming=BTreeMap::new();let mut children:BTreeMap<&str,Vec<&str>>=BTreeMap::new();
    for (id,e) in &d.nodes {
        if !valid_id(id)||matches!(e,Expr::Mask{operator,inputs} if operator.len()>128||inputs.len()>2){return Err(err("MAT_IR_BUDGET",id,"invalid node id or arity"));}
        let parents=e.parents();incoming.insert(id.as_str(),parents.len());
        for p in parents {if !valid_id(p)||!d.nodes.contains_key(p){return Err(err("MAT_IR_EDGE",id,"missing input node"));}children.entry(p).or_default().push(id);}
    }
    for (id,root) in &d.roots {if !valid_id(id)||!d.nodes.contains_key(root){return Err(err("MAT_IR_EDGE",id,"invalid root"));}}
    let mut ready:BTreeSet<&str>=incoming.iter().filter_map(|(&k,&n)|(n==0).then_some(k)).collect();let mut order=vec![];
    while let Some(id)=ready.pop_first(){order.push(id.to_owned());if let Some(c)=children.get(id){for &child in c{let n=incoming.get_mut(child).expect("known child");*n-=1;if *n==0{ready.insert(child);}}}}
    if order.len()!=d.nodes.len(){return Err(err("MAT_IR_CYCLE","/nodes","cycle (including disconnected nodes)"));}Ok(order)
}
/// Validate the entire candidate (including disconnected nodes), lower requested
/// roots, fold typed constants and slot projections, CSE, prune and count uses.
/// The result is a planning proof; D and production composed F execution are OPEN.
pub fn plan(d:&Definition,overrides:&BTreeMap<String,Constant>,sources:&BTreeMap<String,Source<'_>>,mut cancel:impl FnMut()->bool)->Result<ExecutionPlan>{
    if cancel(){return Err(err("MAT_IR_CANCELLED","/","cancelled"));}
    if sources.len()>MAX_SOURCES||overrides.len()>MAX_PARAMETERS{return Err(err("MAT_IR_BUDGET","/","source or parameter count"));}
    let order=topology(d)?;
    for (id,c) in &d.parameters {if !valid_id(id)||!c.valid(){return Err(err("MAT_IR_PARAMETER",id,"invalid declared parameter"));}}
    for (id,c) in overrides {if !c.valid()||d.parameters.get(id).map(|p|p.ty())!=Some(c.ty()){return Err(err("MAT_IR_PARAMETER",id,"unknown or incompatible override"));}}
    let registry=rw_texture_engine::describe_registry();
    let mut lower=Lower{nodes:vec![],intern:BTreeMap::new()};let mut aliases:BTreeMap<String,usize>=BTreeMap::new();
    for id in order {
        if cancel(){return Err(err("MAT_IR_CANCELLED",&id,"cancelled"));}
        let idx=match &d.nodes[&id] {
            Expr::GeometryAttribute(s)=>{if !s.valid(){return Err(err("MAT_IR_GEOMETRY_SELECTOR",&id,"invalid attribute UID"));}let i=lower.add("geometry-attribute/1",json!(s),PlanValue::Typed(s.result_type()),ExecutionClass::Dynamic,None,vec![],None);lower.nodes[i].geometry_selector=Some(s.clone());i},
            Expr::Literal(c)=>{if !c.valid(){return Err(err("MAT_IR_RANGE",&id,"invalid constant"));}lower.constant(*c)},
            Expr::Parameter(p)=>{let c=overrides.get(p).or_else(||d.parameters.get(p)).ok_or_else(||err("MAT_IR_PARAMETER",&id,"parameter missing"))?;lower.constant(*c)},
            Expr::Field{source,output}|Expr::ProjectedField{source,output,..}=>{let projection=match &d.nodes[&id]{Expr::ProjectedField{projection,..}=>Some(*projection),_=>None};if !valid_id(source)||!valid_id(output){return Err(err("MAT_IR_DEPENDENCY",&id,"invalid source or output id"));}let src=sources.get(source).ok_or_else(||err("MAT_IR_DEPENDENCY",&id,"source missing"))?;let (ty,lattice,dependency)=checked_source(src,output,projection,&id)?;let detail=json!([dependency.key(),ty.as_str(),lattice.key()]);lower.add("field-source/1",detail,PlanValue::Typed(ty),ExecutionClass::Field,Some(lattice),vec![],Some(dependency))},
            Expr::Sample{field,mapping}|Expr::BindingSample{field,mapping,..}=>{
                let p=aliases[field];let n=&lower.nodes[p];let ty=n.value.ty().ok_or_else(||err("MAT_IR_TYPE",&id,"bundle is not a field"))?;
                if ty==PortType::FieldNormalTS&&n.dependency.is_none()&&!matches!(n.point_op.as_ref(),Some(PointOp::NormalCombine|PointOp::Blend(Slot::Normal))){return Err(err("MAT_IR_DOMAIN",&id,"normal sampling requires a direct field or explicit common-lattice normal composition"));}
                if n.class!=ExecutionClass::Field||n.lattice.is_none()||!mapping.valid(){return Err(err("MAT_IR_DOMAIN",&id,"expected valid metric sampling of a lattice field"));}
                let modifier=match &d.nodes[&id]{Expr::BindingSample{factor,bias,..}=>Some((*factor,*bias)),_=>None};
                // Binding modifiers apply after filtering and only to exact leaf fields.
                if modifier.is_some()&&n.dependency.is_none(){return Err(err("MAT_IR_DOMAIN",&id,"binding modifier requires a direct field"));}
                let strength=if let Some((f,b))=modifier{match ty{
                    PortType::FieldNormalTS if (0.0..=1.0).contains(&f)&&b==0.=>Some(f),
                    PortType::FieldFloat|PortType::FieldColor3 if super::valid_binding_affine(f,b)=>None,
                    _=>return Err(err("MAT_IR_RANGE",&id,"invalid binding modifier or field kind")),
                }}else{None};
                let i=if let Some(s)=strength{lower.add("normal-strength-sample/1",json!([mapping.key(),s.to_bits()]),PlanValue::Typed(ty),ExecutionClass::Dynamic,None,vec![p],None)}else{lower.add("sample/1",mapping.key(),PlanValue::Typed(ty),ExecutionClass::Dynamic,None,vec![p],None)};
                lower.nodes[i].sampling=Some(*mapping);lower.nodes[i].normal_strength=strength;
                if let Some((f,b))=modifier.filter(|_|strength.is_none()){
                    let slot=if ty==PortType::FieldColor3{Slot::BaseColor}else{Slot::Roughness};
                    lower.point(PointOp::Affine(slot,f.to_bits(),b.to_bits()),vec![i],&id)?
                }else{i}
            },
            Expr::ConvertUniform{source,conversion}=>{
                let (from,to)=rw_texture_engine::conversion_signature(&conversion.policy).ok_or_else(||err("MAT_IR_TYPE",&id,"unknown conversion policy"))?;
                let c=match &lower.nodes[aliases[source]].value {PlanValue::Constant(c)=>*c,_=>return Err(err("MAT_IR_CONVERSION_DYNAMIC_PENDING",&id,"conversion requires uniform value; sampled conversion is not admitted"))};
                let (actual,v)=match c {Constant::Float(x)=>("F.float",[x,0.,0.]),Constant::Mask(x)=>("F.mask",[x,0.,0.]),Constant::Color(x)=>("F.color3",x),_=>return Err(err("MAT_IR_TYPE",&id,"unsupported conversion operand"))};
                if actual!=from{return Err(err("MAT_IR_TYPE",&id,"conversion source type mismatch"));}
                let v=rw_texture_engine::convert_uniform_point(from,to,conversion,v).ok_or_else(||err("MAT_IR_TYPE",&id,"invalid uniform conversion"))?;
                let value=match to {"F.float"=>Constant::Float(v[0]),"F.mask"=>Constant::Mask(v[0]),"F.color3"=>Constant::Color(v),_=>return Err(err("MAT_IR_TYPE",&id,"unsupported conversion result"))};
                if !value.valid(){return Err(err("MAT_IR_RANGE",&id,"conversion result exceeds normalized Material range"));}
                lower.constant(value)
            },
            Expr::Mask{operator,inputs}=>{
                let arity=rw_texture_engine::mask_point_arity(operator)
                    .ok_or_else(||err("MAT_IR_OPERATOR",&id,"operator not in initial mask planning subset"))?;
                let op=registry.iter().find(|o|o.id==*operator)
                    .ok_or_else(||err("MAT_IR_OPERATOR",&id,"operator missing from executable registry"))?;
                if inputs.len()!=arity||inputs.len()!=op.inputs.len()||op.inputs.iter().any(|p|p.ty!=PortType::FieldMask)||op.outputs.len()!=1||op.outputs[0].ty!=PortType::FieldMask{return Err(err("MAT_IR_TYPE",&id,"mask signature mismatch"));}
                let args:Vec<_>=inputs.iter().map(|p|aliases[p]).collect();
                if args.iter().any(|&p|lower.nodes[p].value.ty()!=Some(PortType::FieldMask)) {return Err(err("MAT_IR_TYPE",&id,"expected mask; no implicit scalar cast"));}
                lower.point(PointOp::Mask(operator.clone()),args,&id)?
            },
            Expr::ValueMultiply{color,a,b}=>{
                let slot=if *color{Slot::BaseColor}else{Slot::Roughness};
                let args=vec![aliases[a],aliases[b]];
                if args.iter().any(|&i|!lower.nodes[i].value.ty().is_some_and(|t|slot.accepts(t))){return Err(err("MAT_IR_TYPE",&id,"exact scalar or linear RGB operands required"));}
                lower.point(PointOp::Multiply(slot),args,&id)?
            },
            Expr::ValueMix{color,a,b,mask}=>{
                let slot=if *color{Slot::BaseColor}else{Slot::Roughness};
                let args=vec![aliases[a],aliases[b],aliases[mask]];
                if args[..2].iter().any(|&i|!lower.nodes[i].value.ty().is_some_and(|t|slot.accepts(t)))||lower.nodes[args[2]].value.ty()!=Some(PortType::FieldMask){return Err(err("MAT_IR_TYPE",&id,"exact scalar or linear RGB operands and coverage mask required"));}
                lower.point(PointOp::Blend(slot),args,&id)?
            },
            Expr::SlotBlend{slot,base,top,mask}=>lower.slot_blend(*slot,aliases[base],aliases[top],aliases[mask],&id)?,
            Expr::SlotMultiply{slot,base,detail}=>lower.slot_multiply(*slot,aliases[base],aliases[detail],&id)?,
            Expr::SlotAffine{slot,source,factor,bias}=>{
                let i=aliases[source];
                if *slot==Slot::Normal||!super::valid_binding_affine(*factor,*bias)||!lower.nodes[i].value.ty().is_some_and(|t|slot.accepts(t))||lower.nodes[i].class==ExecutionClass::Field{return Err(err("MAT_IR_TYPE",&id,"normalized affine requires a scalar/RGB uniform or explicitly sampled value"));}
                if *factor==1.0&&*bias==0.0{i}else{lower.point(PointOp::Affine(*slot,factor.to_bits(),bias.to_bits()),vec![i],&id)?}
            },
            Expr::RgbRebase{source,start,end}=>{
                let i=aliases[source];
                if !super::valid_rgb_rebase(*start,*end)||!matches!(lower.nodes[i].value.ty(),Some(PortType::Color3|PortType::FieldColor3))||lower.nodes[i].class==ExecutionClass::Field{return Err(err("MAT_IR_TYPE",&id,"RGB rebase requires normalized uniform or explicitly sampled RGB"));}
                if *start==[0.;3]&&*end==[1.;3]{i}else{lower.point(PointOp::RgbRebase(start.map(f32::to_bits),end.map(f32::to_bits)),vec![i],&id)?}
            },
            Expr::Bundle(slots)=>{
                let mut b=BTreeMap::new();
                for (&slot,p) in slots {let i=aliases[p];if !lower.nodes[i].value.ty().is_some_and(|t|slot.accepts(t)){return Err(err("MAT_IR_TYPE",&id,"incompatible material slot"));}b.insert(slot,i);}
                lower.bundle(b)
            },
            Expr::Blend{base,top,mask}=>lower.blend(aliases[base],aliases[top],aliases[mask],&id)?,
            Expr::Overlay{base,detail,modes}=>lower.overlay(aliases[base],aliases[detail],modes,&id)?,
            Expr::NormalFieldBlend{base,top,mask}=>{
                let args=vec![aliases[base],aliases[top],aliases[mask]];
                if args[..2].iter().any(|&i|lower.nodes[i].value.ty()!=Some(PortType::FieldNormalTS))||lower.nodes[args[2]].value.ty()!=Some(PortType::FieldMask){return Err(err("MAT_IR_TYPE",&id,"expected raw tangent normals and mask"));}
                lower.point_impl(PointOp::Blend(Slot::Normal),args,&id,true)?
            },
            Expr::NormalFieldCombine{base,detail}=>{
                let args=vec![aliases[base],aliases[detail]];
                if args.iter().any(|&i|lower.nodes[i].value.ty()!=Some(PortType::FieldNormalTS)){return Err(err("MAT_IR_TYPE",&id,"expected raw tangent normals"));}
                lower.point_impl(PointOp::NormalCombine,args,&id,true)?
            },
            Expr::NormalBlend{base,top,mask}=>{
                let args=vec![aliases[base],aliases[top],aliases[mask]];
                if args[..2].iter().any(|&i|lower.nodes[i].value.ty()!=Some(PortType::FieldNormalTS))||lower.nodes[args[2]].value.ty()!=Some(PortType::FieldMask) {return Err(err("MAT_IR_TYPE",&id,"expected signed normals and mask"));}
                lower.point(PointOp::Blend(Slot::Normal),args,&id)?
            },
            Expr::NormalCombine{base,detail}=>{
                let args=vec![aliases[base],aliases[detail]];
                if args.iter().any(|&i|lower.nodes[i].value.ty()!=Some(PortType::FieldNormalTS)) {return Err(err("MAT_IR_TYPE",&id,"expected signed normal operands"));}
                lower.point(PointOp::NormalCombine,args,&id)?
            },
            Expr::Slot{bundle,slot}=>match &lower.nodes[aliases[bundle]].value{PlanValue::Bundle(b)=>*b.get(slot).ok_or_else(||err("MAT_IR_TYPE",&id,"absent bundle slot"))?,_=>return Err(err("MAT_IR_TYPE",&id,"slot projection requires a bundle"))},
        };
        if lower.nodes.len()>MAX_EXECUTION_RECORDS{return Err(err("MAT_IR_BUDGET",&id,"lowered record count"));}
        aliases.insert(id,idx);
    }
    let authored=aliases.iter().map(|(id,&i)|(id.clone(),lower.nodes[i].identity.clone())).collect();
    let roots:BTreeMap<_,_>=d.roots.iter().map(|(k,v)|(k.clone(),aliases[v])).collect();
    let identity=hash(&json!(roots.iter().map(|(k,&i)|(k,&lower.nodes[i].identity)).collect::<Vec<_>>()));
    let mut reachable=BTreeSet::new();let mut stack:Vec<_>=roots.values().copied().collect();while let Some(i)=stack.pop(){if reachable.insert(i){stack.extend(lower.nodes[i].inputs.iter().copied());}}
    let remap:BTreeMap<_,_>=reachable.iter().enumerate().map(|(new,&old)|(old,new)).collect();
    let mut dependencies=BTreeSet::new();let mut nodes=vec![];
    for (old,mut n) in lower.nodes.into_iter().enumerate(){if !reachable.contains(&old){continue;}n.inputs.iter_mut().for_each(|i|*i=remap[&*i]);if let PlanValue::Bundle(b)=&mut n.value {b.values_mut().for_each(|i|*i=remap[&*i]);}if let Some(d)=&n.dependency{dependencies.insert(d.clone());}n.last_use=nodes.len();nodes.push(n);}
    let roots:BTreeMap<_,_>=roots.into_iter().map(|(k,i)|(k,remap[&i])).collect();
    for i in 0..nodes.len(){for p in nodes[i].inputs.clone(){nodes[p].uses+=1;nodes[p].last_use=i;}}
    let end=nodes.len();for &i in roots.values(){nodes[i].uses+=1;nodes[i].last_use=end;}
    let peak_live=(0..=end).map(|i|nodes.iter().enumerate().filter(|(j,n)|*j<=i&&i<=n.last_use).count()).max().unwrap_or(0);
    if cancel(){return Err(err("MAT_IR_CANCELLED","/","cancelled"));}
    Ok(ExecutionPlan{nodes,roots,authored,dependencies,identity,peak_live})
}

/// Bounded CPU reference for one declared lattice coordinate and one root.
/// No sampling, output FieldLease construction, renderer program or pixel cache.
/// All reachable field dependencies are revalidated against sealed sources.
/// A root with independent raw lattices or any D expression is not executable here.
pub fn evaluate_lattice_point(p:&ExecutionPlan,root:&str,xy:[usize;2],sources:&BTreeMap<String,Source<'_>>,mut cancel:impl FnMut()->bool)->Result<PointValue> {
    if sources.len()>MAX_SOURCES{return Err(err("MAT_IR_BUDGET",root,"source count"));}
    let &target=p.roots.get(root).ok_or_else(||err("MAT_IR_EDGE",root,"unknown plan root"))?;
    let mut reachable=BTreeSet::new();let mut stack=vec![target];
    while let Some(i)=stack.pop(){if reachable.insert(i){stack.extend(p.nodes[i].inputs.iter().copied());}}
    let mut lattice:Option<&Lattice>=None;
    let mut values:BTreeMap<usize,PointValue>=BTreeMap::new();
    let as_value=|v:&PointValue| match v {PointValue::Value(c)=>Ok(*c),_=>Err(err("MAT_IR_TYPE",root,"expected point value"))};
    for i in reachable {
        if cancel(){return Err(err("MAT_IR_CANCELLED",root,"point proof cancelled"));}
        let n=&p.nodes[i];
        if n.class==ExecutionClass::Dynamic{return Err(err("MAT_IR_DOMAIN",root,"dynamic sampling not qualified"));}
        if let Some(l)=&n.lattice {
            if lattice.is_some_and(|prior|prior!=l)||xy[0]>=l.size[0]||xy[1]>=l.size[1] {return Err(err("MAT_IR_DOMAIN",root,"point proof requires one compatible lattice and in-bounds coordinate"));}
            lattice=Some(l);
        }
        let value=match &n.value {
            PlanValue::Constant(c)=>PointValue::Value(*c),
            PlanValue::Bundle(b)=>PointValue::Bundle(b.iter().map(|(&slot,&j)|Ok((slot,as_value(&values[&j])?))).collect::<Result<BTreeMap<_,_>>>()?),
            PlanValue::Typed(ty)=>{
                let c=if let Some(dep)=&n.dependency {
                    let src=sources.values().find(|s|s.requested.scope==dep.scope&&s.requested.library_uid==dep.library_uid&&s.requested.resource_uid==dep.resource_uid&&s.requested.accepted_revision==dep.revision&&s.expected_generation==dep.generation)
                        .ok_or_else(||err("MAT_IR_DEPENDENCY",root,"missing exact field binding"))?;
                    let (actual,l,d)=checked_source(src,&dep.output,dep.projection,root)?;
                    if actual!=*ty||&d!=dep||Some(&l)!=n.lattice.as_ref(){return Err(err("MAT_IR_DEPENDENCY",root,"field binding differs from plan"));}
                    let f=src.fields.fields().iter().find(|f|f.id()==dep.output).ok_or_else(||err("MAT_IR_DEPENDENCY",root,"missing admitted output"))?;
                    let q=f.pixels()[xy[1]*l.size[0]+xy[0]];
                    if let Some(p)=dep.projection{p.point(q)}else{match ty {
                        PortType::FieldFloat=>Constant::Float(q[0]),PortType::FieldMask=>Constant::Mask(q[0]),PortType::FieldColor3=>Constant::Color([q[0],q[1],q[2]]),
                        PortType::FieldNormalTS=>composition::field_normal(q,root)?,
                        _=>return Err(err("MAT_IR_DOMAIN",root,"unsupported lattice field")),
                    }}
                } else if let Some(op)=&n.point_op {
                    let args=n.inputs.iter().map(|j|as_value(&values[j])).collect::<Result<Vec<_>>>()?;
                    composition::check_field_result(composition::evaluate(op,&args,root)?,root)?
                } else {return Err(err("MAT_IR_OPERATOR",root,"unsupported reference operation"));};
                if !c.valid(){return Err(err("MAT_IR_RANGE",root,"invalid point result"));}
                PointValue::Value(c)
            }
        };values.insert(i,value);
    }
    if cancel(){return Err(err("MAT_IR_CANCELLED",root,"point proof cancelled"));}
    values.remove(&target).ok_or_else(||err("MAT_IR_EDGE",root,"missing point result"))
}

/// Transient metric-plane CPU reference, base-level bilinear sampling only.
/// Reuses the sealed plan, exact admitted fields, common point kernels and
/// shared CPU sampler. No GPU LOD/compression parity or authored bake implied.
/// The result is a typed sample array, not a resource or material assignment.
pub fn evaluate_metric_preview(p:&ExecutionPlan,root:&str,extent:[usize;2],plane_mm:[f64;2],sources:&BTreeMap<String,Source<'_>>,mut cancel:impl FnMut()->bool)->Result<Vec<Constant>> {
    if extent.iter().any(|&v|v==0||v>512)||plane_mm.iter().any(|v|!v.is_finite()||!(1.0..=10000.0).contains(v)){return Err(err("MAT_IR_BUDGET",root,"preview envelope"));}
    let points=(0..extent[1]).flat_map(|y|(0..extent[0]).map(move |x|[(x as f64+0.5)*plane_mm[0]/extent[0] as f64,(y as f64+0.5)*plane_mm[1]/extent[1] as f64]));
    evaluate_metric_coordinates(p,root,extent[0]*extent[1],points,sources,None,&mut cancel)
}
/// Exact caller-supplied metric coordinates (mm), no preview-plane projection.
/// Same sealed base-level bilinear sampler and post-sample point kernels.
pub fn evaluate_metric_points(p:&ExecutionPlan,root:&str,points:&[[f64;2]],sources:&BTreeMap<String,Source<'_>>,mut cancel:impl FnMut()->bool)->Result<Vec<Constant>> {
    if points.is_empty()||points.len()>1024||points.iter().flatten().any(|v|!v.is_finite()){return Err(err("MAT_IR_BUDGET",root,"metric point envelope"));}
    evaluate_metric_coordinates(p,root,points.len(),points.iter().copied(),sources,None,&mut cancel)
}
/// Native point evaluation with an explicit caller-provided geometry context.
/// The same sealed point kernels and texture sampler are used. No fallback.
pub fn evaluate_context_points(p:&ExecutionPlan,root:&str,points:&[[f64;2]],sources:&BTreeMap<String,Source<'_>>,mut context:impl FnMut(usize,&GeometrySelector)->Result<[f32;4]>,mut cancel:impl FnMut()->bool)->Result<Vec<Constant>> {
    if points.is_empty()||points.len()>1024||points.iter().flatten().any(|v|!v.is_finite()){return Err(err("MAT_IR_BUDGET",root,"context point envelope"));}
    evaluate_metric_coordinates(p,root,points.len(),points.iter().copied(),sources,Some(&mut context),&mut cancel)
}
fn evaluate_metric_coordinates(p:&ExecutionPlan,root:&str,count:usize,points:impl Iterator<Item=[f64;2]>,sources:&BTreeMap<String,Source<'_>>,mut context:Option<&mut dyn FnMut(usize,&GeometrySelector)->Result<[f32;4]>>,mut cancel:impl FnMut()->bool)->Result<Vec<Constant>> {
    use crate::texture::{sample_rgba,sample_rgba_mapped,AddressMode};
    use crate::generator_sources::GeneratorAddressMode;
    use std::borrow::Cow;
    if sources.len()>MAX_SOURCES{return Err(err("MAT_IR_BUDGET",root,"preview envelope"));}
    if cancel(){return Err(err("MAT_IR_CANCELLED",root,"preview cancelled"));}
    let target=*p.roots.get(root).ok_or_else(||err("MAT_IR_EDGE",root,"unknown preview root"))?;
    if !matches!(p.nodes[target].value,PlanValue::Constant(_)|PlanValue::Typed(PortType::FieldFloat|PortType::FieldMask|PortType::FieldColor3|PortType::FieldNormalTS)){return Err(err("MAT_IR_DOMAIN",root,"preview requires uniform value or explicitly sampled field"));}
    enum Step<'a>{Literal(Constant), Geometry(&'a GeometrySelector), Sample{pixels:Cow<'a,[[f32;4]]>,size:[u32;2],ty:PortType,projection:Option<FieldProjection>,mode:AddressMode,repeat:[f64;2],rotation:[f64;2],offset:[f64;2],normal_strength:Option<f32>},Point{op:&'a PointOp,inputs:Vec<usize>}}
    let mut reachable=BTreeSet::new();let mut stack=vec![target];
    while let Some(i)=stack.pop(){if reachable.insert(i)&&p.nodes[i].sampling.is_none(){stack.extend(p.nodes[i].inputs.iter().copied());}}
    const MAX_VISITS:u64=8*1024*1024;
    // Host reserves 32 MiB after exact source leases. Count preview output,
    // bounded metadata/scratch and all transient composed lattices together.
    let mut bytes=32u64*1024*1024-count as u64*std::mem::size_of::<Constant>() as u64-64*1024;
    let visits=(count as u64).checked_mul(reachable.len() as u64).filter(|n|*n<=MAX_VISITS).ok_or_else(||err("MAT_IR_BUDGET",root,"preview point visits"))?;
    if reachable.len()>super::renderer_poc::MAX_RECORDS{return Err(err("MAT_IR_BUDGET",root,"preview record limit"));}
    let mut remaining_visits=MAX_VISITS-visits;
    let mut steps=Vec::new();let mut remap=BTreeMap::new();
    for i in reachable {
        if cancel(){return Err(err("MAT_IR_CANCELLED",root,"preview cancelled"));}
        let n=&p.nodes[i];
        let step=if let PlanValue::Constant(c)=&n.value {Step::Literal(*c)}
        else if let Some(s)=n.geometry_selector(){if context.is_none(){return Err(err("MAT_IR_CONTEXT_REQUIRED",root,"geometry attribute requires actual surface context"));}Step::Geometry(s)}
        else if let Some(mapping)=n.sampling {
            let field_index=*n.inputs.first().ok_or_else(||err("MAT_IR_EDGE",root,"preview sample input"))?;
            let leaf=&p.nodes[field_index];
            let (ty,size,pixels,projection)=if let Some(dep)=leaf.dependency.as_ref(){
                let mut matching=sources.values().filter(|s|s.requested.scope==dep.scope&&s.requested.library_uid==dep.library_uid&&s.requested.resource_uid==dep.resource_uid&&s.requested.accepted_revision==dep.revision&&s.expected_generation==dep.generation);
                let src=matching.next().ok_or_else(||err("MAT_IR_DEPENDENCY",root,"missing exact preview source"))?;
                if matching.any(|other|!std::ptr::eq(other.fields,src.fields)){return Err(err("MAT_IR_DEPENDENCY",root,"ambiguous preview source"));}
                let (ty,lattice,actual)=checked_source(src,&dep.output,dep.projection,root)?;
                if &actual!=dep||Some(&lattice)!=leaf.lattice.as_ref()||Some(ty)!=leaf.value.ty()||!matches!(ty,PortType::FieldFloat|PortType::FieldMask|PortType::FieldColor3|PortType::FieldNormalTS){return Err(err("MAT_IR_DEPENDENCY",root,"preview source differs from plan"));}
                let f=src.fields.fields().iter().find(|f|f.id()==dep.output).ok_or_else(||err("MAT_IR_DEPENDENCY",root,"missing preview output"))?;
                (ty,lattice.size,Cow::Borrowed(f.pixels()),dep.projection)
            }else{
                // Evaluate the admitted Field before filtering, never move its
                // point operations across Sample into Dynamic space.
                let field=fixed_lattice::prepare_lattice_field(p,field_index,root,sources,&mut cancel)?;
                let visits=field.work_visits().ok_or_else(||err("MAT_IR_BUDGET",root,"preview lattice work"))?;
                let budget=field.retained_bytes().checked_add(bytes).ok_or_else(||err("MAT_IR_BUDGET",root,"preview lattice memory"))?;
                let pixels=field.evaluate(budget,remaining_visits,&mut cancel)?;
                remaining_visits=remaining_visits.checked_sub(visits).ok_or_else(||err("MAT_IR_BUDGET",root,"preview lattice visits"))?;
                bytes=bytes.checked_sub(pixels.len() as u64*16).ok_or_else(||err("MAT_IR_BUDGET",root,"preview lattice bytes"))?;
                (field.field_type(),field.dimensions(),Cow::Owned(pixels),None)
            };
            let (sin,cos)=mapping.transform.rotation_deg.to_radians().sin_cos();
            Step::Sample{pixels,size:[size[0] as u32,size[1] as u32],ty,projection,mode:match mapping.address{GeneratorAddressMode::Wrap=>AddressMode::Repeat,GeneratorAddressMode::Clamp=>AddressMode::Clamp,GeneratorAddressMode::Mirror=>AddressMode::Mirror},repeat:mapping.repeat_mm,rotation:[cos,sin],offset:[mapping.transform.offset_u,mapping.transform.offset_v],normal_strength:n.normal_strength}
        }else if n.class==ExecutionClass::Dynamic {
            let op=n.point_op.as_ref().ok_or_else(||err("MAT_IR_OPERATOR",root,"unsupported preview operation"))?;
            let inputs=n.inputs.iter().map(|j|remap.get(j).copied().ok_or_else(||err("MAT_IR_EDGE",root,"preview operand order"))).collect::<Result<Vec<usize>>>()?;
            Step::Point{op,inputs}
        }else{return Err(err("MAT_IR_DOMAIN",root,"raw field requires explicit metric sample"));};
        remap.insert(i,steps.len());steps.push(step);
    }
    let mut values=vec![Constant::Float(0.0);steps.len()];let mut output=Vec::new();
    output.try_reserve_exact(count).map_err(|_|err("MAT_IR_BUDGET",root,"preview allocation"))?;
    for (index,mm) in points.enumerate(){
        if index%32==0&&cancel(){return Err(err("MAT_IR_CANCELLED",root,"preview cancelled"));}
        if index>=count||mm.iter().any(|v|!v.is_finite()){return Err(err("MAT_IR_RANGE",root,"invalid metric coordinate"));}
        for (i,step) in steps.iter().enumerate(){let v=match step{
            Step::Literal(c)=>*c,
            Step::Geometry(s)=>{let f=context.as_deref_mut().ok_or_else(||err("MAT_IR_CONTEXT_REQUIRED",root,"missing geometry context"))?;s.project(f(index,s)?)?},
            Step::Sample{pixels,size,ty,projection,mode,repeat,rotation,offset,normal_strength}=>{
                let [c,s]=*rotation;let uv=[(c*mm[0]-s*mm[1])/repeat[0]+offset[0],(s*mm[0]+c*mm[1])/repeat[1]+offset[1]];
                if *ty==PortType::FieldNormalTS{
                    // Ideal orthonormal metric-plane frame, signed source texels
                    // normalized before filtering just as HIGH preparation does.
                    // No GPU quantization, mip, derivative or scene-frame claim.
                    let q=sample_rgba_mapped(pixels,size[0],size[1],uv,*mode,*mode,|p|{let v=p.map(f64::from);let len=v[0].hypot(v[1]).hypot(v[2]);[(v[0]/len) as f32,(v[1]/len) as f32,(v[2]/len) as f32,1.]})?;
                    let sign=|u:f64|if matches!(mode,AddressMode::Mirror)&&u.rem_euclid(2.0)>=1.0{-1.0}else{1.0};
                    let strength=f64::from(normal_strength.unwrap_or(1.));
                    let x=f64::from(q[0])*sign(uv[0])*strength;let y=f64::from(q[1])*sign(uv[1])*strength;let z=f64::from(q[2]);let len=x.hypot(y).hypot(z);
                    if normal_strength.is_some()&&(strength==0.||z<0.||len<1e-6){Constant::Normal([0.,0.,1.])}else{
                        if !len.is_finite()||len<1e-6||z<0.0{return Err(err("MAT_IR_DOMAIN",root,"unqualified normal preview sample"));}
                        Constant::Normal([((c*x+s*y)/len) as f32,((-s*x+c*y)/len) as f32,(z/len) as f32])
                    }
                }else{let q=sample_rgba(pixels,size[0],size[1],uv,*mode,*mode)?;
                    if let Some(p)=projection{p.point(q)}else{match ty{PortType::FieldFloat=>Constant::Float(q[0]),PortType::FieldMask=>Constant::Mask(q[0]),PortType::FieldColor3=>Constant::Color([q[0],q[1],q[2]]),_=>return Err(err("MAT_IR_TYPE",root,"preview sample type"))}}
                }
            },
            Step::Point{op,inputs}=>{let mut args=[Constant::Float(0.0);3];if inputs.len()>args.len(){return Err(err("MAT_IR_OPERATOR",root,"preview point arity"));}for (j,&k) in inputs.iter().enumerate(){args[j]=values[k];}composition::evaluate(op,&args[..inputs.len()],root)?},
        };if !v.valid(){return Err(err("MAT_IR_RANGE",root,"invalid preview point"));}values[i]=v;}
        output.push(*values.last().ok_or_else(||err("MAT_IR_EDGE",root,"empty preview"))?);
    }
    if output.len()!=count{return Err(err("MAT_IR_EDGE",root,"metric point count"));}
    if cancel(){return Err(err("MAT_IR_CANCELLED",root,"preview cancelled"));}Ok(output)
}

#[path="fixed_lattice.rs"]
mod fixed_lattice;
pub use fixed_lattice::{prepare_fixed_slot,prepare_fixed_property_root, prepare_physical_range_root,FixedSlot,LatticeProgram};

#[cfg(test)]mod geometry_context_tests{use super::*;use crate::material_ir::{GeometryDomain,GeometryProjection};
 #[test]fn s236_sealed_geometry_demand_and_point_evaluation(){
  let s=GeometrySelector{uid:"paint".into(),domain:GeometryDomain::Corner,projection:GeometryProjection::Red};
  let unused=GeometrySelector{uid:"unused".into(),domain:GeometryDomain::Point,projection:GeometryProjection::Rgb};
  let d=Definition{nodes:BTreeMap::from([("a".into(),Expr::GeometryAttribute(s.clone())),("unused".into(),Expr::GeometryAttribute(unused)),("half".into(),Expr::Literal(Constant::Float(0.5))),("mul".into(),Expr::ValueMultiply{color:false,a:"a".into(),b:"half".into()})]),roots:BTreeMap::from([("rough".into(),"mul".into()),("other".into(),"unused".into())]),..Definition::default()};
  let p=plan(&d,&BTreeMap::new(),&BTreeMap::new(),||false).unwrap();assert_eq!(p.geometry_demands("rough").unwrap(),vec![s.clone()]);assert!(!p.requires_metric_coordinates("rough").unwrap());
  let result=evaluate_context_points(&p,"rough",&[[0.,0.],[0.,0.]],&BTreeMap::new(),|i,q|{assert_eq!(q,&s);Ok([if i==0{0.25}else{0.75},0.,0.,1.])},||false).unwrap();assert_eq!(result,vec![Constant::Float(0.125),Constant::Float(0.375)]);
  assert!(evaluate_metric_points(&p,"rough",&[[0.,0.]],&BTreeMap::new(),||false).is_err());assert!(super::super::renderer_poc::lower_root(&p,"rough",||false).is_err());
  assert!(evaluate_context_points(&p,"rough",&[[0.,0.]],&BTreeMap::new(),|_,_|Ok([2.,0.,0.,1.]),||false).is_err());
 }
}
