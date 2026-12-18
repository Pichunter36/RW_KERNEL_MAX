use crate::{contract::*, registry::{self,Op}, ops};
use serde_json::Value;
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone)]
pub(crate) enum Arg {Uniform(Uniform),Field(usize),Image(crate::ResolvedImage),Shape(std::sync::Arc<crate::surface_shape::Shape>)}
#[derive(Debug,Clone)]
pub(crate) struct Step {pub id:String,pub op:Op,pub args:BTreeMap<String,Arg>,pub slots:Vec<usize>,pub cache_key:String}
#[derive(Debug,Clone)]
pub(crate) struct Selected {pub id:String,pub semantic:String,pub encoding:String,pub field:usize,pub ty:String,pub height_range:Option<crate::HeightRange>,pub execution_key:String}
/// Quality describes representation and guarantees, not a measured error bound.
#[derive(Debug,Clone,Copy,PartialEq,Eq,serde::Serialize)]
#[serde(rename_all="snake_case")]
pub enum DistanceQuality { AnalyticExact, AnalyticImplicit, SampledExact, SampledImplicit, ReinitializedTexelCenters, SampledLevelSet }
#[derive(Debug)]
pub struct Plan {pub(crate) steps:Vec<Step>,pub(crate) outputs:Vec<Selected>,pub(crate) uses:Vec<usize>,pub(crate) width:usize,pub(crate) height:usize,pub(crate) tile:[f32;2],pub(crate) wrap:bool,pub(crate) seed:u32,pub(crate) profile:String,pub(crate) bytes:u64,pub(crate) work:u64,pub(crate) identity:crate::identity::SemanticIdentity,pub(crate) resolved_recipe_ref:ResourceRef,distance_quality:BTreeMap<String,DistanceQuality>}
impl Plan {pub fn output_height_range(&self,id:&str)->Option<crate::HeightRange>{self.outputs.iter().find(|o|o.id==id).and_then(|o|o.height_range)} pub fn distance_quality(&self)->&BTreeMap<String,DistanceQuality>{&self.distance_quality} pub fn dimensions(&self)->[usize;2]{[self.width,self.height]} pub fn memory_upper_bound(&self)->u64{self.bytes} pub fn work_upper_bound(&self)->u64{self.work} pub fn step_count(&self)->usize{self.steps.len()} pub fn semantic_identity(&self)->&crate::identity::SemanticIdentity{&self.identity}}
impl Plan {
    /// Borrow exact admitted root and selected output descriptors without evaluating pixels.
    pub fn resolved_recipe_ref(&self) -> &ResourceRef { &self.resolved_recipe_ref }
    /// Exact selected output's executable dependency closure, independent of
    /// unrelated parameter values and the set/order of requested outputs.
    /// Not an authoring generation identity or provider authorization.
    pub fn selected_output_execution_key(&self,id:&str)->Option<&str>{self.outputs.iter().find(|o|o.id==id).map(|o|o.execution_key.as_str())}
    pub fn selected_output_ids(&self)->impl Iterator<Item=&str>+'_ {self.outputs.iter().map(|o|o.id.as_str())}
    pub fn selected_output(&self, id: &str) -> Option<(&str, &str, &str)> {
        self.outputs.iter().find(|o| o.id == id).map(|o| (o.semantic.as_str(), o.encoding.as_str(), o.ty.as_str()))
    }
}
// Internal projection of an already admitted Plan. No source resolution or PCS
// re-evaluation. Output-local executable keys and step-cache keys remain exact.
// Keep the original conservative memory/work ceiling (never relax admission).
// This transient generation identity must not be used as the full recipe receipt.
impl Plan {
    pub(crate) fn select_output_subset(&self,ids:&[String])->Result<Self>{
        let requested=ids.iter().map(String::as_str).collect::<BTreeSet<_>>();
        ensure(!requested.is_empty()&&requested.len()==ids.len()&&requested.iter().all(|id|self.selected_output(id).is_some()),"PT_SCHEMA","/bake/outputs","invalid admitted output subset")?;
        let outputs=self.outputs.iter().filter(|o|requested.contains(o.id.as_str())).cloned().collect::<Vec<_>>();
        let mut uses=vec![0usize;self.uses.len()];
        for o in &outputs{uses[o.field]+=1;}
        let mut needed=vec![false;self.steps.len()];
        for (index,step) in self.steps.iter().enumerate().rev(){
            if step.slots.iter().any(|&slot|uses[slot]>0){
                needed[index]=true;
                for arg in step.args.values(){if let Arg::Field(slot)=arg{uses[*slot]+=1;}}
            }
        }
        let steps=self.steps.iter().zip(needed).filter_map(|(s,keep)|keep.then(||s.clone())).collect::<Vec<_>>();
        let mut identity=self.identity.clone();
        if outputs.len()!=self.outputs.len(){
            identity.generation_sha256=crate::identity::hash_value(b"rw.pt.generation.admittedSubset/1",&serde_json::json!([self.identity.scheme,self.identity.generation_sha256,requested]));
            identity.scheme="rw.pt.semantic.admittedSubset/1";
        }
        Ok(Self{steps,outputs,uses,width:self.width,height:self.height,tile:self.tile,wrap:self.wrap,seed:self.seed,profile:self.profile.clone(),bytes:self.bytes,work:self.work,identity,resolved_recipe_ref:self.resolved_recipe_ref.clone(),distance_quality:self.distance_quality.clone()})
    }
}
pub(crate) fn memory_limit(profile:&str)->u64{if profile=="rw.pt.cpu.production/1"{4*1024*1024*1024}else{512*1024*1024}}
fn ensure(ok:bool,code:&'static str,path:&str,msg:&str)->Result<()>{if ok{Ok(())}else{Err(error(code,path,msg))}}
pub(crate) fn check_parameter(p:&Parameter,v:&Value,path:&str)->Result<()> {
    ensure(uniform(&p.ty,v),"PT_TYPE",path,"uniform type mismatch")?;
    if p.ty=="U.enum" { let values=p.values.as_ref().ok_or_else(||error("PT_TYPE",path,"enum values required"))?;ensure(!values.is_empty()&&values.iter().all(|s|!s.is_empty())&&values.iter().collect::<BTreeSet<_>>().len()==values.len()&&values.iter().any(|s|Some(s.as_str())==v.as_str()),"PT_RANGE",path,"invalid enum value or choices")?; }
    else {ensure(p.values.is_none(),"PT_TYPE",path,"enum values on non-enum")?;}
    // Existing min/max fields also carry exact per-component bounds for exposed
    // vector parameters. A null component is explicitly unbounded; do not invent
    // RGB gamut bounds or a constraint on an unrelated component.
    for (is_min,bound) in [(true,&p.min),(false,&p.max)] {
        let Some(b)=bound else {continue;};
        if matches!(p.ty.as_str(),"U.int"|"U.float") {
            ensure(uniform(&p.ty,b),"PT_TYPE",path,"bound type mismatch")?;
            let a=v.as_f64().unwrap();let b=b.as_f64().unwrap();
            ensure(if is_min{a>=b}else{a<=b},"PT_RANGE",path,"parameter outside bounds")?;
        } else if matches!(p.ty.as_str(),"U.vec2"|"U.vec3"|"U.ivec2"|"U.color3"|"U.color4") {
            let values=v.as_array().expect("typed vector");
            let limits=b.as_array().ok_or_else(||error("PT_TYPE",path,"vector bound must be an array"))?;
            ensure(limits.len()==values.len()&&limits.iter().any(|x|!x.is_null()),"PT_TYPE",path,"invalid vector bound shape")?;
            let ty=if p.ty=="U.ivec2"{"U.int"}else{"U.float"};
            for (a,b) in values.iter().zip(limits){
                if b.is_null(){continue;}
                ensure(uniform(ty,b),"PT_TYPE",path,"component bound type mismatch")?;
                let a=a.as_f64().unwrap();let b=b.as_f64().unwrap();
                ensure(if is_min{a>=b}else{a<=b},"PT_RANGE",path,"parameter component outside bounds")?;
            }
        } else {return Err(error("PT_TYPE",path,"bounds require numeric parameter"));}
    }
    for text in [&p.unit,&p.label,&p.group,&p.tooltip].into_iter().flatten(){ensure(text.len()<=4096,"PT_BUDGET",path,"parameter metadata too long")?;}
    if let Some(s)=p.step {ensure(s.is_finite()&&s>0.,"PT_RANGE",path,"invalid UI step")?;}
    Ok(())
}
/// Shared native admission for an output semantic/encoding pair.
pub fn output_field_type(semantic:&str,encoding:&str)->Option<&'static str>{Some(match (semantic,encoding){
    ("baseColor"|"emissionColor"|"color","srgb8.rgb")=>"F.color3",("colorAlpha","srgb8.rgba")=>"F.color4",
    ("roughness"|"metalness"|"coat"|"ao"|"height"|"data","data8.r"|"data16.r")=>"F.float",("mask","data8.r"|"data16.r")=>"F.mask",("packedData","data8.rgb")=>"F.vec3",("normalTS","normal8.rgb")=>"F.normalTS",_=>return None})}
fn visit(i:usize,parents:&[Vec<usize>],marks:&mut[u8],order:&mut Vec<usize>)->Result<()> {if marks[i]==1{return Err(error("PT_CYCLE",format!("/nodes/{i}"),"cycle"));}if marks[i]==2{return Ok(());}marks[i]=1;for &p in &parents[i]{visit(p,parents,marks,order)?;}marks[i]=2;order.push(i);Ok(())}
/// `resolved_recipe_ref` is provided by the caller that resolved the exact Recipe revision.
/// This library does not resolve Pilot resources, or verify provider ownership.
pub fn prepare(recipe:&Recipe,instance:&Instance,resolved_recipe_ref:&ResourceRef)->Result<Plan>{prepare_with_images(recipe,instance,resolved_recipe_ref,&BTreeMap::new())}
pub fn prepare_with_images(recipe:&Recipe,instance:&Instance,resolved_recipe_ref:&ResourceRef,images:&BTreeMap<String,crate::ResolvedImage>)->Result<Plan>{
    prepare_impl(recipe,instance,resolved_recipe_ref,images,false)
}
/// Internal PCS authoring admission only. Incomplete branches never enter
/// the execution schedule. The Plan is used for receipt identity, not returned
/// to any executable/preview/revision entry point.
pub(crate) fn validate_spatial_draft(recipe:&Recipe,instance:&Instance,reference:&ResourceRef)->Result<Plan>{
    ensure(recipe.schema==RECIPE_SCHEMA&&recipe.dependencies.is_empty()&&recipe.composite_inputs.is_empty()&&recipe.composite_exports.is_empty(),"PT_SCHEMA","/dependencies","expected lowered dependency-free authoring draft")?;
    prepare_impl(recipe,instance,reference,&BTreeMap::new(),true)
}
fn prepare_impl(recipe:&Recipe,instance:&Instance,resolved_recipe_ref:&ResourceRef,images:&BTreeMap<String,crate::ResolvedImage>,spatial_draft:bool)->Result<Plan>{
    let expanded;
    let recipe=if recipe.schema==crate::AUTHORING_SCHEMA {expanded=crate::authoring::expand(recipe,&BTreeMap::new())?;&expanded}else{recipe};
    ensure(recipe.schema==RECIPE_SCHEMA&&recipe.domain=="texture2d"&&instance.schema=="rw.texture.instance/0.1","PT_SCHEMA","/","unsupported schema/domain")?;
    ensure(valid_id(&recipe.id)&&tile_ok(recipe.tile.default_size_mm)&&tile_ok(instance.tile_size_mm)&&matches!(recipe.tile.boundary.as_str(),"wrap"|"clamp"),"PT_RANGE","/tile","invalid recipe ID/tile")?;
    let wrap=recipe.tile.boundary=="wrap";
    instance.recipe_ref.validate("/recipeRef")?;resolved_recipe_ref.validate("/resolvedRecipeRef")?;
    ensure(&instance.recipe_ref==resolved_recipe_ref,"PT_DEPENDENCY","/recipeRef","resolved recipe revision mismatch")?;
    ensure(recipe.nodes.len()<=256&&recipe.parameters.len()<=128&&(recipe.outputs.len()<=16&&(spatial_draft||!recipe.outputs.is_empty()))&&recipe.dependencies.len()<=64,"PT_BUDGET","/","graph count limit")?;
    for (k,d) in &recipe.dependencies {ensure(valid_id(k)&&matches!(d.kind.as_str(),"IMAGE"|"RECIPE"),"PT_DEPENDENCY","/dependencies","invalid dependency")?;d.r#ref.validate("/dependencies")?;}
    // Ordinary image-only entry point. Exact Recipe calls require prepare_with_recipes.
    ensure(recipe.dependencies.len()==images.len()&&recipe.dependencies.iter().all(|(k,d)|d.kind=="IMAGE"&&images.get(k).is_some_and(|im|im.reference==d.r#ref&&crate::image_sample::preparation_identity(&d.image_operations).is_ok_and(|h|h==im.preparation_sha256))),"PT_DEPENDENCY","/dependencies","exact image dependencies required; composite recipes unsupported")?;
    let image_bytes=images.values().map(|im|im.memory_bytes()).sum::<u64>();
    ensure(image_bytes<=256*1024*1024,"PT_BUDGET","/dependencies","decoded image budget exceeded")?;
    let b=&instance.bake;let max=match b.profile.as_str(){"rw.pt.cpu.ref/1"|"rw.pt.cpu.production/1"=>4096,"rw.pt.cpu.preview/1"=>1024,_=>return Err(error("PT_UNSUPPORTED","/bake/profile","unsupported CPU profile"))};
    ensure((1..=max).contains(&b.width)&&(1..=max).contains(&b.height)&&(b.outputs.len()<=16&&(spatial_draft||!b.outputs.is_empty())),"PT_BUDGET","/bake","invalid dimensions or output count")?;
    let mut params=BTreeMap::new();
    for p in &recipe.parameters {let path=format!("/parameters/{}",p.id);ensure(valid_id(&p.id)&&!params.contains_key(&p.id),"PT_SCHEMA",&path,"duplicate/invalid parameter ID")?;check_parameter(p,&p.default,&path)?;let v=instance.overrides.get(&p.id).unwrap_or(&p.default);check_parameter(p,v,&path)?;params.insert(p.id.clone(),(p.ty.as_str(),v.clone()));}
    ensure(instance.overrides.keys().all(|k|params.contains_key(k)),"PT_SCHEMA","/overrides","unknown parameter")?;
    let mut nodes=BTreeMap::new();let mut signatures=Vec::new();let mut opids=Vec::new();let mut fields=BTreeMap::new();let mut slot_count=0usize;
    for (i,n) in recipe.nodes.iter().enumerate(){let path=format!("/nodes/{i}");ensure(valid_id(&n.id)&&nodes.insert(n.id.clone(),i).is_none(),"PT_SCHEMA",&path,"duplicate/invalid node ID")?;let sig=registry::signature(&n.op).ok_or_else(||error("PT_UNSUPPORTED",&path,"unknown op"))?;let op=Op::from_id(&n.op).ok_or_else(||error("PT_UNSUPPORTED",&path,"op not executable in this profile"))?;for p in &sig.outputs {fields.insert((n.id.clone(),p.id.clone()),(slot_count,p.ty.as_str()));slot_count+=1;}signatures.push(sig);opids.push(op);}
    crate::composite::check_interface(recipe,|n,p|nodes.get(n).and_then(|i|signatures[*i].inputs.iter().find(|x|x.id==p)).map(|x|x.ty.as_str()),|n,p|fields.get(&(n.to_owned(),p.to_owned())).map(|(_,ty)|*ty))?;
    let mut steps=Vec::new();let mut parents=vec![Vec::new();recipe.nodes.len()];let mut blocked=vec![false;recipe.nodes.len()];let mut edges=0;
    for (i,n) in recipe.nodes.iter().enumerate(){let path=format!("/nodes/{i}");let sig=signatures[i];ensure(if spatial_draft{n.inputs.keys().all(|k|sig.inputs.iter().any(|p|p.id==*k))}else{n.inputs.len()==sig.inputs.len()},"PT_SCHEMA",&path,"input port count mismatch")?;let mut args=BTreeMap::new();
        for p in &sig.inputs {let path=format!("/nodes/{i}/inputs/{}",p.id);let x=match n.inputs.get(&p.id){Some(x)=>x,None if spatial_draft&&(p.ty.as_str().starts_with("F.")||matches!(p.ty.as_str(),"S.shape2"|"S.instances2"))=>{blocked[i]=true;continue;},None=>return Err(error("PT_SCHEMA",&path,"missing required input"))};let a=match x {
            Input::Literal{value}=>{Arg::Uniform(parse_uniform(p.ty.as_str(),value).ok_or_else(||error("PT_TYPE",&path,"literal does not match port type"))?)},
            Input::Param{param}=>{let (t,v)=params.get(param).ok_or_else(||error("PT_SCHEMA",&path,"missing parameter"))?;ensure(*t==p.ty.as_str(),"PT_TYPE",&path,"parameter type mismatch")?;Arg::Uniform(parse_uniform(p.ty.as_str(),v).ok_or_else(||error("PT_TYPE",&path,"parameter type mismatch"))?)},
            Input::Edge{node,port,..}=>{let (slot,t)=fields.get(&(node.clone(),port.clone())).ok_or_else(||error("PT_SCHEMA",&path,"missing source port"))?;ensure(*t==p.ty.as_str()&&(t.starts_with("F.")||matches!(*t,"S.shape2"|"S.instances2")),"PT_TYPE",&path,"edge type mismatch")?;parents[i].push(nodes[node]);edges+=1;Arg::Field(*slot)},
            Input::Dependency{dependency}=>{ensure(p.ty.as_str()=="U.imageRef","PT_TYPE",&path,"image dependency requires image port")?;Arg::Image(images.get(dependency).ok_or_else(||error("PT_DEPENDENCY",&path,"unresolved image"))?.clone())},
        };args.insert(p.id.clone(),a);}
        ops::validate(opids[i],&args,wrap,&path)?;
        ops::validate_metric(opids[i],&args,instance.tile_size_mm,wrap,&path)?;
        let slots=sig.outputs.iter().map(|p|fields[&(n.id.clone(),p.id.clone())].0).collect();steps.push(Some(Step{id:n.id.clone(),op:opids[i],args,slots,cache_key:String::new()}));
    }
    ensure(edges<=1024,"PT_BUDGET","/nodes","too many edges")?;
    let mut order=Vec::new();let mut marks=vec![0;steps.len()];for i in 0..steps.len(){visit(i,&parents,&mut marks,&mut order)?;}
    // All existing edges are type-checked and all cycles rejected above.
    // Propagate absence through the DAG before selecting or lowering shapes.
    if spatial_draft{for &i in &order{if parents[i].iter().any(|&p|blocked[p]){blocked[i]=true;}}}
    let mut outputs=BTreeMap::new();for s in &recipe.outputs {ensure(valid_id(&s.id)&&!outputs.contains_key(&s.id),"PT_SCHEMA","/outputs","invalid/duplicate output ID")?;let (field,t)=fields.get(&(s.source.node.clone(),s.source.port.clone())).ok_or_else(||error("PT_SCHEMA","/outputs","missing output source"))?;ensure(output_field_type(&s.semantic,&s.encoding)==Some(*t),"PT_TYPE","/outputs","output semantic/encoding/type mismatch")?;outputs.insert(s.id.clone(),(s,*field,*t));}
    let mut selected=Vec::new();let mut selected_ids=BTreeSet::new();let mut needed=vec![0;steps.len()];let mut unused=Vec::new();let mut uses=vec![0;slot_count];
    for id in &b.outputs {ensure(selected_ids.insert(id),"PT_SCHEMA","/bake/outputs","duplicate requested output")?;let (s,field,ty)=outputs.get(id).ok_or_else(||error("PT_SCHEMA","/bake/outputs","unknown output"))?;if blocked[nodes[&s.source.node]]{continue;}visit(nodes[&s.source.node],&parents,&mut needed,&mut unused)?;uses[*field]+=1;selected.push(Selected{id:id.clone(),semantic:s.semantic.clone(),encoding:s.encoding.clone(),field:*field,ty:(*ty).into(),height_range:crate::recipe_height_range(recipe,&instance.overrides,id)?,execution_key:String::new()});}
    let pixels=u64::from(b.width)*u64::from(b.height);let mut bytes=16*1024*1024u64;let mut work=0u64;let mut exec=Vec::new();
    let mut shapes=BTreeMap::new();let mut distance_quality=BTreeMap::new();let mut sdf_quality=BTreeMap::new();
    for i in order {if blocked[i]{continue;}let mut s=steps[i].take().unwrap();if crate::surface_shape::lower(&mut s,&mut shapes,wrap)?{
        if needed[i]!=0 {let quality=match shapes[&s.slots[0]].quality {crate::surface_shape::DistanceQuality::Exact=>DistanceQuality::AnalyticExact,crate::surface_shape::DistanceQuality::Implicit=>DistanceQuality::AnalyticImplicit};distance_quality.insert(s.id.clone(),quality);}
        continue;
    }if needed[i]==0{continue;}
    let quality=match s.op {
        Op::AnalyticDistance=>match &s.args["shape"] {Arg::Shape(shape)=>Some(match shape.quality {crate::surface_shape::DistanceQuality::Exact=>DistanceQuality::SampledExact,crate::surface_shape::DistanceQuality::Implicit=>DistanceQuality::SampledImplicit}),_=>unreachable!("lowered shape")},
        Op::PeriodicDistance=>Some(DistanceQuality::SampledImplicit),
        Op::MaskDistance|Op::SdfRedistance=>Some(DistanceQuality::ReinitializedTexelCenters),
        Op::SdfOffset|Op::SdfOutline=>Some(DistanceQuality::SampledLevelSet),_=>None,
    };if let Some(q)=quality{distance_quality.insert(s.id.clone(),q);sdf_quality.insert(s.slots[0],q);}
    if matches!(s.op,Op::ProfileRaised|Op::ProfileRecess|Op::ProfileVGroove|Op::ProfileUGroove|Op::ProfileRim|Op::ProfileCountersink|Op::ProfileStepped|Op::ProfileCustom){
        let Arg::Field(slot)=&s.args["sdf"] else{unreachable!("typed sdf")};
        let q=*sdf_quality.get(slot).ok_or_else(||error("PT_TYPE",format!("/nodes/{}",s.id),"missing SDF quality"))?;
        let approximate=matches!(&s.args["allowApproximate"],Arg::Uniform(Uniform::Bool(true)));
        ensure(q==DistanceQuality::SampledExact||approximate,"PT_RANGE",&format!("/nodes/{}",s.id),"profile requires sampled exact distance or explicit Allow Approximate")?;
        distance_quality.insert(s.id.clone(),q);
    }
    bytes+=pixels*16*(s.slots.len() as u64+ops::scratch_fields(s.op));work+=pixels*ops::cost(s.op,&s.args);for a in s.args.values(){if let Arg::Field(f)=a{uses[*f]+=1;}}exec.push(s);}
    // Cache keys are local to this executable, include node ID (noise seed identity),
    // effective typed uniforms, exact image content/preparation and upstream port keys.
    let mut keys=vec![String::new();slot_count];
    for step in &mut exec {
        let inputs=step.args.iter().map(|(k,a)|(k.clone(),match a {
            Arg::Uniform(v)=>serde_json::json!(["uniform",format!("{v:?}")]),
            Arg::Field(slot)=>serde_json::json!(["field",keys[*slot]]),
            Arg::Shape(shape)=>serde_json::json!(["shape",format!("{shape:?}")]),
            Arg::Image(im)=>serde_json::json!(["image",im.reference.scope,im.reference.library_uid,im.reference.resource_uid,im.reference.accepted_revision,im.sha256,im.semantic,im.preparation_sha256]),
        })).collect::<serde_json::Map<String,Value>>();
        let value=serde_json::json!(["rw.tg.field.local/1",step.id,format!("{:?}",step.op),inputs,b.width,b.height,instance.tile_size_mm,wrap,instance.seed,b.profile]);
        step.cache_key=crate::identity::sha256(&serde_json::to_vec(&value).expect("validated typed key"));
        for (port,&slot) in step.slots.iter().enumerate(){keys[slot]=format!("{}:{port}",step.cache_key);}
    }
    // Production uses a conservative peak of the actual evaluator liveness schedule.
    // Reference and Preview retain their historical sum-of-fields admission policy.
    if b.profile=="rw.pt.cpu.production/1" {
        let mut remaining=uses.clone();let mut live=0u64;let mut peak=0u64;
        for s in &exec {
            peak=peak.max(live+s.slots.len() as u64+ops::scratch_fields(s.op));
            for &slot in &s.slots {if remaining[slot]>0{live+=1;}}
            for arg in s.args.values(){if let Arg::Field(slot)=arg{remaining[*slot]-=1;if remaining[*slot]==0{live-=1;}}}
        }
        bytes=16*1024*1024+pixels*16*peak;
    }
    let work_limit=match b.profile.as_str(){"rw.pt.cpu.production/1"=>128_000_000_000,"rw.pt.cpu.preview/1"=>8_000_000_000,_=>2_000_000_000};
    bytes+=image_bytes;
    ensure(bytes<=memory_limit(&b.profile)&&work<=work_limit,"PT_BUDGET","/bake","conservative total field/work budget exceeded")?;
    // Presentation never participates in evaluation; references are validated for known targets.
    if let Some(p)=&recipe.presentation {for text in [&p.name,&p.description,&p.category].into_iter().flatten(){ensure(text.len()<=65536,"PT_BUDGET","/presentation","presentation metadata too long")?;}if let Some(o)=&p.parameter_order{ensure(o.iter().all(|k|params.contains_key(k))&&o.iter().collect::<BTreeSet<_>>().len()==o.len(),"PT_SCHEMA","/presentation/parameterOrder","invalid parameter order")?;}if let Some(o)=&p.node_positions{ensure(o.keys().all(|k|nodes.contains_key(k)),"PT_SCHEMA","/presentation/nodePositions","unknown node")?;}if let Some(o)=&p.node_labels{ensure(o.keys().all(|k|nodes.contains_key(k)),"PT_SCHEMA","/presentation/nodeLabels","unknown node")?;}}
    let identity=crate::identity::identify(recipe,instance,images);
    for o in &mut selected {
        let value=serde_json::json!(["rw.pt.outputExecution.local/1",identity.recipe_sha256,
            crate::identity::engine_source_sha256(),std::env::consts::ARCH,std::env::consts::OS,
            resolved_recipe_ref.scope,resolved_recipe_ref.library_uid,resolved_recipe_ref.resource_uid,resolved_recipe_ref.accepted_revision,
            o.id,o.semantic,o.encoding,o.ty,keys[o.field],o.height_range.map(|r|[r.min_mm.to_bits(),r.max_mm.to_bits()])]);
        o.execution_key=crate::identity::sha256(&serde_json::to_vec(&value).expect("validated output key"));
    }
    Ok(Plan{steps:exec,outputs:selected,uses,width:b.width as usize,height:b.height as usize,tile:instance.tile_size_mm.map(|v|v as f32),wrap,seed:instance.seed,profile:b.profile.clone(),bytes,work,identity,resolved_recipe_ref:resolved_recipe_ref.clone(),distance_quality})
}
