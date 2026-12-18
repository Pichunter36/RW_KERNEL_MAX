//! Shared semantic authoring policy and transient lowering into the existing strict planner.
//! No resource IO, graph session, renderer or new persistence authority.
use crate::{contract::*, registry::{self, Operator, Port, PortType}};
use serde::{Deserialize, Serialize};
use serde_json::{Value,json};
use std::collections::{BTreeMap,BTreeSet};
pub const AUTHORING_SCHEMA:&str="rw.texture.recipe/0.3";
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conversion { pub policy:String, #[serde(default,skip_serializing_if="Option::is_none")] pub channel:Option<String> }
#[derive(Debug,Clone,Deserialize)]
#[serde(untagged,deny_unknown_fields)]
pub(crate) enum Local { Literal{value:Value}, Param{param:String} }
impl Local { fn input(&self)->Input { match self {Self::Literal{value}=>Input::Literal{value:value.clone()},Self::Param{param}=>Input::Param{param:param.clone()}} } }
const UV_OPS:&[&str]=&["coord.transform@1","coord.wrap@1","coord.split@1","field.resample.float@1","field.resample.color3@1","field.resample.color4@1","pattern.checker@2","pattern.stripe@2","pattern.grid@2","pattern.gradient@1","pattern.brick@2","pattern.dot@2","noise.value@1","noise.fbm@1","noise.worley@1","noise.gradient@1","warp.displace@1"];
const SHAPES:&[&str]=&["shape2.circle@1","shape2.rectangle@1","shape2.roundedRect@1","shape2.polygon@1","shape2.slot@1","shape2.ring@1","shape2.chamferedRect@1","shape2.ellipse@1","shape2.line@1","shape2.arc@1","shape2.sector@1"];
const RULES:&[(&str,&str,&str,bool)]=&[("F.mask","F.float","maskValue@1",false),("F.float","F.mask","valueMask@1",false),("F.color3","F.float","colorValue@1",true),("F.color3","F.mask","colorMask@1",true),("F.float","F.color3","valueColor@1",false),("F.mask","F.color3","maskColor@1",false),("S.shape2","F.mask","shapeMask@1",false)];
pub(crate) fn dual_shape_operator(op:&str)->bool {SHAPES.contains(&op)}
pub fn default_uv(op:&str,port:&str)->bool {port=="uv"&&UV_OPS.contains(&op)}
/// Replaced authoring cards are not executable in new authoring recipes. Their
/// original native kernels remain available to the strict mathematical planner.
pub fn retired_authoring_operator(op:&str)->bool {op.starts_with("maskShape.")}
/// Opt-in only: a missing boundary uniform inherits the recipe's exact domain.
/// The metadata resource is authoritative; explicit values/parameters win.
pub fn default_boundary(op:&str,port:&str)->bool {
    port=="boundary"&&metadata_table().get("operators").and_then(|x|x.get(op)).and_then(|x|x.get(port)).and_then(|x|x.get("defaultFrom")).and_then(Value::as_str)==Some("tile.boundary")
}
pub fn conversion_policy(from:&str,to:&str)->Option<Conversion>{RULES.iter().find(|(a,b,_,_)|*a==from&&*b==to).map(|(_,_,p,c)|Conversion{policy:(*p).into(),channel:if *c{Some("y".into())}else{None}})}
pub fn connection_valid(from:&str,to:&str,conversion:Option<&Conversion>)->bool {
    if from==to { return conversion.is_none()&&(from.starts_with("F.")||matches!(from,"S.shape2"|"S.instances2")); }
    let Some(expected)=conversion_policy(from,to)else{return false;};
    let Some(actual)=conversion else{return false;};
    actual.policy==expected.policy&&if expected.channel.is_some(){matches!(actual.channel.as_deref(),Some("y"|"r"|"g"|"b"))}else{actual.channel.is_none()}
}
/// Shared signature, also used by the Material compiler (no duplicate rule table).
pub fn conversion_signature(policy:&str)->Option<(&'static str,&'static str)> {
    RULES.iter().find(|(_,_,p,_)|*p==policy).map(|(a,b,_,_)|(*a,*b))
}
/// Uniform scalar/color/mask point evaluation. Field execution still uses the
/// existing planner kernels; no domain/shape conversion is claimed here.
pub fn convert_uniform_point(from:&str,to:&str,policy:&Conversion,value:[f32;3])->Option<[f32;3]> {
    if from==to||!connection_valid(from,to,Some(policy))||value.iter().any(|v|!v.is_finite())||!matches!(from,"F.float"|"F.mask"|"F.color3")||!matches!(to,"F.float"|"F.mask"|"F.color3"){return None;}
    if from=="F.mask"&&!(0.0..=1.0).contains(&value[0]){return None;}
    let scalar=if from=="F.color3" { match policy.channel.as_deref()? { "y"=>crate::ops::linear_luminance(value),"r"=>value[0],"g"=>value[1],"b"=>value[2],_=>return None } }else{value[0]};
    if !scalar.is_finite(){return None;}
    Some(match to {"F.color3"=>[scalar;3],"F.mask"=>[scalar.clamp(0.,1.),0.,0.],_=>[scalar,0.,0.]})
}
/// Type of a local scalar/color broadcast. Other fields are not fabricated.
pub fn local_uniform(ty:&str)->Option<&'static str>{match ty{"F.float"|"F.mask"=>Some("U.float"),"F.color3"=>Some("U.color3"),_=>None}}
pub fn local_default(op:&str,port:&str,ty:&str)->Option<Value>{
    local_uniform(ty)?;
    let value=metadata_table().get("operators")?.get(op)?.get(port)?.get("localDefault")?;
    local_value_valid(ty,value).then(||value.clone())
}
/// Only metadata that changes execution enters the engine identity. UI labels,
/// display units and presentation ranges must not invalidate compiled pixels.
pub(crate) fn semantic_metadata_identity()->Value {
    let mut active=BTreeMap::new();
    for op in registry::describe_registry(){for port in &op.inputs{
        let key=format!("{}:{}",op.id,port.id);
        if let Some(v)=local_default(&op.id,&port.id,port.ty.as_str()){active.insert(key.clone(),json!({"localDefault":v}));}
        if default_boundary(&op.id,&port.id){active.insert(key,json!({"defaultFrom":"tile.boundary"}));}
    }}
    json!(active)
}
/// Exact per-operator authoring metadata, keyed by native signature (not by port-name heuristics).
/// Native validators remain authoritative for coupled constraints and actual execution.
fn metadata_table()->&'static Value {
    static META:std::sync::OnceLock<Value>=std::sync::OnceLock::new();
    META.get_or_init(||serde_json::from_str(include_str!("../resources/RW_ARTIST_PORT_METADATA_1.json")).expect("shipped artist port metadata"))
}
pub fn parameter_metadata(op:&str,port:&str)->Option<Value>{metadata_table().get("operators")?.get(op)?.get(port).cloned()}
/// Validate a public parameter record even in an unfinished draft. No graph
/// execution or requirement for a connected output at this boundary.
pub fn validate_authoring_parameter(record:&Value)->Result<()> {
    let p:Parameter=serde_json::from_value(record.clone()).map_err(|_|error("PT_SCHEMA","/parameters","invalid parameter record"))?;
    if !valid_id(&p.id){return Err(error("PT_SCHEMA","/parameters","invalid parameter ID"));}
    crate::plan::check_parameter(&p,&p.default,&format!("/parameters/{}",p.id))
}
/// Authoring family is presentation only; every member retains its exact native signature and operator ID.
pub fn authoring_family(op:&str)->Option<Value>{metadata_table().get("families")?.get(op).cloned()}
/// Projection of existing native signatures: one analytic primitive with a demand-only mask output.
pub fn authoring_registry()->Vec<Operator>{registry::describe_registry().into_iter().map(|mut o|{if SHAPES.contains(&o.id.as_str()){o.outputs.push(Port{id:"mask".into(),ty:PortType::FieldMask});}o}).collect()}
pub fn policy_projection()->Value {
    let ops=authoring_registry();
    json!({"schema":"rw.artist.semanticPolicy/1","rules":RULES.iter().map(|(from,to,policy,channel)|json!({"from":from,"to":to,"policy":policy,"channels":if *channel{vec!["y","r","g","b"]}else{vec![]}})).collect::<Vec<_>>(),"defaultUV":UV_OPS,"dualShapes":SHAPES,"localDefaults":ops.iter().flat_map(|o|o.inputs.iter().filter_map(move |p|local_default(&o.id,&p.id,p.ty.as_str()).map(|v|(format!("{}:{}",o.id,p.id),v)))).collect::<BTreeMap<_,_>>()})
}
fn err(path:&str,msg:&str)->Diagnostic{error("PT_AUTHORING",path,msg)}
pub fn local_value_valid(ty:&str,value:&Value)->bool{
    let u=local_uniform(ty).unwrap_or(ty);
    uniform(u,value)&&!(ty=="F.mask"&&!value.as_f64().is_some_and(|v|(0.0..=1.0).contains(&v)))
}
fn validate_local(x:&Input,ty:&str,params:&BTreeMap<&str,&Parameter>,path:&str)->Result<()> {
    let u=local_uniform(ty).unwrap_or(ty);
    match x{
        Input::Literal{value} if local_value_valid(ty,value)=>Ok(()),
        Input::Param{param} if params.get(param.as_str()).is_some_and(|p|p.ty==u&&local_value_valid(ty,&p.default))=>Ok(()),
        _=>Err(err(path,"invalid local literal or parameter")),
    }
}
fn plain_link(node:String,port:&str)->Link{Link{node,port:port.into(),conversion:None}}
fn edge(l:&Link)->Input{Input::Edge{node:l.node.clone(),port:l.port.clone(),local:None,conversion:None}}
struct Expansion { ids:BTreeSet<String>, generated:Vec<Node>, coverage:BTreeMap<(String,String),Link> }
impl Expansion {
    fn emit(&mut self,key:&str,op:&str,inputs:BTreeMap<String,Input>,port:&str)->Result<Link>{
        let id=format!("a_{}",&crate::identity::sha256(key.as_bytes())[..62]);
        if !self.ids.insert(id.clone()){return Err(err(key,"generated ID collision"));}
        if self.ids.len()>256{return Err(error("PT_BUDGET",key,"expanded native node limit"));}
        self.generated.push(Node{id:id.clone(),op:op.into(),inputs});Ok(plain_link(id,port))
    }
    fn unary(&mut self,key:&str,op:&str,input:&str,source:&Link,out:&str)->Result<Link>{self.emit(key,op,BTreeMap::from([(input.into(),edge(source))]),out)}
    // A Shape is a single analytic producer. All implicit/explicit authoring
    // Shape->Mask links to that same endpoint share one coverage operation.
    // Explicit user-authored coverage nodes remain independent graph nodes.
    fn shape_coverage(&mut self,source:&Link)->Result<Link>{
        let key=(source.node.clone(),source.port.clone());
        if let Some(link)=self.coverage.get(&key){return Ok(link.clone());}
        // Preserve the established generated ID for the ordinary Shape port.
        let identity=if source.port=="shape"{format!("shape/{}/mask",source.node)}else{format!("shape/{}/{}/coverage",source.node,source.port)};
        let link=self.unary(&identity,"shape2.coverage@1","shape",source,"mask")?;
        self.coverage.insert(key,link.clone());Ok(link)
    }
    fn convert(&mut self,key:&str,source:Link,from:&str,to:&str,policy:Option<&Conversion>)->Result<Link>{
        if !connection_valid(from,to,policy){return Err(err(key,"incompatible edge or conversion policy"));}
        if from==to{return Ok(source);}
        let mut l=source;let policy=policy.expect("validated");
        if from=="S.shape2"{return self.shape_coverage(&l);}
        if from=="F.color3" {
            let channel=policy.channel.as_deref().expect("validated");
            l=if channel=="y"{self.unary(&format!("{key}/color"),"color.luminance@1","color",&l,"out")?}else{self.unary(&format!("{key}/color"),"channel.splitRGB@1","color",&l,channel)?};
        }else if from=="F.mask" {l=self.unary(&format!("{key}/scalar"),"mask.toScalar@1","mask",&l,"out")?;}
        match to{"F.float"=>Ok(l),"F.mask"=>self.unary(key,"mask.fromScalar@1","source",&l,"out"),"F.color3"=>self.emit(key,"channel.combineRGB@1",["r","g","b"].into_iter().map(|p|(p.into(),edge(&l))).collect(),"out"),_=>Err(err(key,"unsupported conversion"))}
    }
}
/// Expand only the active input expression. Exact authoring records remain raw in the catalog.
/// Dynamic call signatures must come from the already-resolved exact revision closure.
pub(crate) fn expand(r:&Recipe, calls:&BTreeMap<String,Operator>)->Result<Recipe>{
    expand_impl(r,calls,false)
}
/// PCS draft-only lowering. Missing spatial inputs are kept absent; exact calls remain strict.
pub(crate) fn expand_pcs_composite_draft(r:&Recipe,calls:&BTreeMap<String,Operator>)->Result<Recipe>{expand_impl(r,calls,true)}
fn expand_impl(r:&Recipe,calls:&BTreeMap<String,Operator>,spatial_draft:bool)->Result<Recipe>{
    if r.schema!=AUTHORING_SCHEMA{return Ok(r.clone());}
    if r.nodes.len()>256||r.parameters.len()>128{return Err(error("PT_BUDGET","/nodes","authoring count limit"));}
    let mut ex=Expansion{ids:BTreeSet::new(),generated:vec![],coverage:BTreeMap::new()};
    let signatures=authoring_registry().into_iter().map(|o|(o.id.clone(),o)).collect::<BTreeMap<_,_>>();
    let mut ops=BTreeMap::new();let mut types=BTreeMap::new();
    for n in &r.nodes{
        if !valid_id(&n.id)||!ex.ids.insert(n.id.clone()){return Err(err("/nodes","duplicate or invalid ID"));}
        if retired_authoring_operator(&n.op){return Err(err(&n.id,"retired Mask Shape card; use corresponding analytic Shape with Mask output"));}
        let op=if n.op==crate::COMPOSITE_CALL{calls.get(&n.id)}else{signatures.get(&n.op)}.ok_or_else(||err(&n.id,"unknown operator or unresolved exact call"))?;
        ops.insert(n.id.clone(),op);for p in &op.outputs{types.insert((n.id.clone(),p.id.clone()),p.ty.as_str());}
    }
    let params=r.parameters.iter().map(|p|(p.id.as_str(),p)).collect::<BTreeMap<_,_>>();
    let mut mask_demand=BTreeSet::new();
    for n in &r.nodes{for x in n.inputs.values(){if let Input::Edge{node,port,..}=x{if port=="mask"{mask_demand.insert(node.clone());}}}}
    for l in r.outputs.iter().map(|o|&o.source).chain(r.composite_exports.iter().map(|o|&o.source)){if l.port=="mask"{mask_demand.insert(l.node.clone());}}
    let mut aliases=BTreeMap::new();
    for n in &r.nodes{if SHAPES.contains(&n.op.as_str())&&mask_demand.contains(&n.id){let l=ex.shape_coverage(&plain_link(n.id.clone(),"shape"))?;aliases.insert((n.id.clone(),"mask".to_owned()),l);}}
    let source_link=|node:&str,port:&str|aliases.get(&(node.to_owned(),port.to_owned())).cloned().unwrap_or_else(||plain_link(node.into(),port));
    let mut expanded=r.clone();expanded.schema=RECIPE_SCHEMA.into();let mut uv=None;
    for n in &mut expanded.nodes {
        let op=ops[&n.id];
        if n.inputs.keys().any(|k|!op.inputs.iter().any(|p|p.id==*k)){return Err(err(&n.id,"unknown input"));}
        for p in &op.inputs{
            let ty=p.ty.as_str();let path=format!("{}/{}",n.id,p.id);
            let x=match n.inputs.get(&p.id).cloned(){Some(x)=>x,None if default_boundary(&n.op,&p.id)=>Input::Literal{value:json!(&r.tile.boundary)},None if default_uv(&n.op,&p.id)=>{if uv.is_none(){uv=Some(ex.emit("defaultUV@1","coord.uv@1",BTreeMap::new(),"out")?);}n.inputs.insert(p.id.clone(),edge(uv.as_ref().unwrap()));continue;},None if n.op==crate::COMPOSITE_CALL&&(p.id.starts_with("f.")||p.id.starts_with("p."))=>continue,None=>match local_default(&n.op,&p.id,ty){Some(value)=>Input::Literal{value},None if spatial_draft&&(ty.starts_with("F.")||matches!(ty,"S.shape2"|"S.instances2"))=>continue,None=>return Err(err(&path,"missing required input"))}};
            let active=match x{
                Input::Edge{node,port,local,conversion}=>{
                    if let Some(l)=local{if local_default(&n.op,&p.id,ty).is_none(){return Err(err(&path,"retained value not supported on this port"));}validate_local(&l.input(),ty,&params,&path)?;}
                    let from=types.get(&(node.clone(),port.clone())).copied().ok_or_else(||err(&path,"missing source port"))?;
                    let l=ex.convert(&path,source_link(&node,&port),from,ty,conversion.as_ref())?;edge(&l)
                },
                x@ (Input::Literal{..}|Input::Param{..}) if local_uniform(ty).is_some()=>{
                    if local_default(&n.op,&p.id,ty).is_none(){return Err(err(&path,"local field value not supported on this port"));}
                    validate_local(&x,ty,&params,&path)?;
                    let op=match ty{"F.float"=>"field.constant.float@1","F.mask"=>"mask.constant@1","F.color3"=>"field.constant.color3@1",_=>unreachable!()};
                    let l=ex.emit(&format!("{path}/local"),op,BTreeMap::from([("value".into(),x)]),"out")?;edge(&l)
                },
                x=>x,
            };n.inputs.insert(p.id.clone(),active);
        }
    }
    for o in &mut expanded.outputs {let l=&o.source;let from=types.get(&(l.node.clone(),l.port.clone())).copied().ok_or_else(||err(&o.id,"missing output source"))?;let to=crate::plan::output_field_type(&o.semantic,&o.encoding).ok_or_else(||err(&o.id,"invalid output semantic"))?;o.source=ex.convert(&format!("output/{}",o.id),source_link(&l.node,&l.port),from,to,l.conversion.as_ref())?;}
    for o in &mut expanded.composite_exports {let l=&o.source;let from=types.get(&(l.node.clone(),l.port.clone())).copied().ok_or_else(||err(&o.id,"missing export source"))?;o.source=ex.convert(&format!("export/{}",o.id),source_link(&l.node,&l.port),from,&o.ty,l.conversion.as_ref())?;}
    expanded.nodes.extend(ex.generated);Ok(expanded)
}

#[cfg(test)]
mod tests {
 use super::*;
 fn recipe(nodes:Value,source:Value,semantic:&str)->Value{json!({"schema":AUTHORING_SCHEMA,"domain":"texture2d","id":"smart_test","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":nodes,"outputs":[{"id":"result","semantic":semantic,"encoding":if semantic=="color"{"srgb8.rgb"}else{"data16.r"},"source":source}]})}
 fn prepare(v:&Value)->Result<crate::Plan>{let r=parse_recipe(&v.to_string())?;let pin=json!({"scope":"SELF","resourceUid":"smart_test","acceptedRevision":1});let reference:ResourceRef=serde_json::from_value(pin.clone()).unwrap();let i=parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":1,"tileSizeMm":[100,100],"bake":{"width":16,"height":16,"outputs":["result"],"profile":"rw.pt.cpu.preview/1"}}).to_string())?;crate::prepare(&r,&i,&reference)}
 #[test]fn smart_uv_and_retained_local_are_effective_only_when_needed(){
  let mut v=recipe(json!([{"id":"stripe","op":"pattern.stripe@2","inputs":{"count":{"value":8},"duty":{"value":0.5},"axis":{"value":"u"}}},{"id":"mul","op":"math.multiply@1","inputs":{"a":{"node":"stripe","port":"mask","local":{"value":0.25},"conversion":{"policy":"maskValue@1"}},"b":{"value":0.5}}}]),json!({"node":"mul","port":"out"}),"data");
  let first=prepare(&v).unwrap();let pixels=crate::generate(&first,||false).unwrap();assert!(pixels.outputs[0].pixels.iter().all(|p|p[0]>=0.&&p[0]<=0.5));
  v["nodes"][1]["inputs"]["a"]["local"]["value"]=json!(0.75);let inactive=prepare(&v).unwrap();assert_eq!(first.selected_output_execution_key("result"),inactive.selected_output_execution_key("result"));
  v["nodes"][1]["inputs"]["a"]=json!({"value":0.75});let detached=prepare(&v).unwrap();assert_ne!(first.selected_output_execution_key("result"),detached.selected_output_execution_key("result"));assert!(crate::generate(&detached,||false).unwrap().outputs[0].pixels.iter().all(|p|(p[0]-0.375).abs()<1e-6));
 }
 #[test]fn luminance_and_channel_are_not_the_same_conversion(){
  let mut v=recipe(json!([{"id":"c","op":"field.constant.color3@1","inputs":{"value":{"value":[0.2,0.4,0.8]}}}]),json!({"node":"c","port":"out","conversion":{"policy":"colorValue@1","channel":"y"}}),"data");
  let a=crate::generate(&prepare(&v).unwrap(),||false).unwrap().outputs[0].pixels[0][0];assert!((a-(0.2*0.2126+0.4*0.7152+0.8*0.0722)).abs()<1e-5);
  v["outputs"][0]["source"]["conversion"]["channel"]=json!("g");assert!((crate::generate(&prepare(&v).unwrap(),||false).unwrap().outputs[0].pixels[0][0]-0.4).abs()<1e-6);
  v["outputs"][0]["source"]["conversion"]["channel"]=json!("a");assert!(prepare(&v).is_err());
 }
 #[test]fn retired_mask_cards_are_not_authoring_and_dual_outputs_preserve_math(){
  for op in SHAPES {
   let old=op.replace("shape2.","maskShape.");let sig=registry::signature(op).unwrap();
   let inputs=sig.inputs.iter().map(|p|(p.id.clone(),json!({"value":parameter_metadata(op,&p.id).unwrap()["default"].clone()}))).collect::<BTreeMap<_,_>>();
   let mut v=recipe(json!([{"id":"shape","op":op,"inputs":inputs}]),json!({"node":"shape","port":"mask"}),"mask");
   let a=crate::generate(&prepare(&v).unwrap_or_else(|e|panic!("{}: {:?}",op,e)),||false).unwrap();
   v["nodes"][0]["op"]=json!(old);assert!(parse_recipe(&v.to_string()).is_err());
   v["schema"]=json!(RECIPE_SCHEMA);let b=crate::generate(&prepare(&v).unwrap(),||false).unwrap();
   assert_eq!(a.outputs[0].pixels,b.outputs[0].pixels,"{}",op);
  }
 }
 #[test]fn neighborhood_boundary_uses_domain_unless_explicitly_overridden(){
  let mut v=recipe(json!([{"id":"gradient","op":"pattern.gradient@1","inputs":{"mode":{"value":"linear"},"axis":{"value":"u"}}},{"id":"blur","op":"filter.blur@1","inputs":{"source":{"node":"gradient","port":"out"},"sigmaPx":{"value":2}}}]),json!({"node":"blur","port":"out"}),"data");
  v["tile"]["boundary"]=json!("wrap");let auto=prepare(&v).unwrap();let a=crate::generate(&auto,||false).unwrap();
  v["nodes"][1]["inputs"]["boundary"]=json!({"value":"wrap"});let explicit=prepare(&v).unwrap();assert_eq!(auto.selected_output_execution_key("result"),explicit.selected_output_execution_key("result"));assert_eq!(a.outputs[0].pixels,crate::generate(&explicit,||false).unwrap().outputs[0].pixels);
  v["nodes"][1]["inputs"]["boundary"]=json!({"value":"clamp"});assert!(prepare(&v).is_err(),"Clamp violates a Wrap graph domain");
  v["tile"]["boundary"]=json!("clamp");let clamp=prepare(&v).unwrap();let a=crate::generate(&clamp,||false).unwrap();
  v["nodes"][1]["inputs"]["boundary"]=json!({"value":"wrap"});let override_plan=prepare(&v).unwrap();assert_ne!(clamp.selected_output_execution_key("result"),override_plan.selected_output_execution_key("result"));assert_ne!(a.outputs[0].pixels,crate::generate(&override_plan,||false).unwrap().outputs[0].pixels);
  assert!(default_boundary("filter.blur@1","boundary"));assert!(!default_boundary("image.sampleColor@1","boundary"));
 }
 #[test]fn smart_field_metadata_lowers_real_constants_and_flat_height(){
  let v=recipe(json!([{"id":"levels","op":"filter.levels@1","inputs":{"source":{"value":0.25},"black":{"value":0},"white":{"value":1},"gamma":{"value":1},"outLow":{"value":0},"outHigh":{"value":1}}}]),json!({"node":"levels","port":"out"}),"data");
  let pixels=crate::generate(&prepare(&v).unwrap(),||false).unwrap();assert!(pixels.outputs[0].pixels.iter().all(|p|(p[0]-0.25).abs()<1e-6));
  let mut v=recipe(json!([{"id":"normal","op":"normal.fromHeight@1","inputs":{"amplitudeMm":{"value":0.3}}}]),json!({"node":"normal","port":"out"}),"normalTS");v["outputs"][0]["encoding"]=json!("normal8.rgb");
  let pixels=crate::generate(&prepare(&v).unwrap(),||false).unwrap();assert!(pixels.outputs[0].pixels.iter().all(|p|p[0].abs()<1e-6&&p[1].abs()<1e-6&&(p[2]-1.).abs()<1e-6));
  assert!(local_default("height.blend@1","a","F.height").is_none());assert!(local_default("filter.blur@1","source","F.float").is_none());
 }
 #[test]fn dual_shape_coverage_and_unqualified_local_rejection(){
  let mut v=recipe(json!([{"id":"circle","op":"shape2.circle@1","inputs":{"centerMm":{"value":[0,0]},"radiusMm":{"value":20}}}]),json!({"node":"circle","port":"mask"}),"mask");
  let a=prepare(&v).unwrap();assert_eq!(a.step_count(),1);let data=crate::generate(&a,||false).unwrap();assert!(data.outputs[0].pixels.iter().any(|p|p[0]>0.9));
  v["nodes"]=json!([{"id":"resample","op":"field.resample.float@1","inputs":{"source":{"value":0.5},"interpolation":{"value":"bilinear"}}}]);v["outputs"][0]["source"]=json!({"node":"resample","port":"out","conversion":{"policy":"valueMask@1"}});assert!(prepare(&v).is_err());
 }
}

#[cfg(test)]
#[test]
fn artist_metadata_covers_native_active_signatures_and_typed_defaults(){
    let ops=authoring_registry();assert_eq!(ops.len(),177);let mut total=0;let mut uniform_count=0;
    for op in ops {for p in op.inputs {total+=1;let meta=parameter_metadata(&op.id,&p.id).unwrap_or_else(||panic!("{}:{}",op.id,p.id));assert_eq!(meta["metadataVersion"],1);assert!(meta["label"].as_str().is_some_and(|s|!s.is_empty()));let ty=p.ty.as_str();if ty.starts_with("U."){uniform_count+=1;if ty=="U.imageRef"||ty=="U.recipeRef"{assert!(meta.get("default").is_none());continue;}let v=meta.get("default").expect("typed default");assert!(uniform(ty,v),"{}:{}",op.id,p.id);if ty=="U.enum"{assert!(meta["values"].as_array().unwrap().contains(v));}}}}
    assert_eq!((total,uniform_count),(522,327));
    let mut locals=0;for op in authoring_registry(){for p in op.inputs{let meta=parameter_metadata(&op.id,&p.id).unwrap();if let Some(v)=meta.get("localDefault"){locals+=1;assert!(local_value_valid(p.ty.as_str(),v));assert_eq!(local_default(&op.id,&p.id,p.ty.as_str()).as_ref(),Some(v));}}}assert_eq!(locals,82);
}


#[cfg(test)]
#[test]
fn artist_defaults_pass_existing_uniform_and_metric_validators(){
    use crate::{plan::Arg,registry::Op};
    let mut tested=0;let mut excluded=std::collections::BTreeSet::new();
    for sig in registry::describe_registry(){
        // Images require exact resolved resources; not fabricated for this test.
        if sig.inputs.iter().any(|p|matches!(p.ty.as_str(),"U.imageRef"|"U.recipeRef")){excluded.insert(sig.id.clone());continue;}
        let mut args=BTreeMap::new();
        for p in &sig.inputs {
            let ty=p.ty.as_str();
            let a=if ty.starts_with("U."){
                let m=parameter_metadata(&sig.id,&p.id).expect("metadata");
                let v=m.get("default").expect("uniform default");
                let mut record=json!({"id":"example","type":ty,"default":v});
                for k in ["unit","step","min","max","values"]{if let Some(x)=m.get(k){record[k]=x.clone();}}
                if let Some(values)=v.as_array(){if matches!(ty,"U.vec2"|"U.vec3"|"U.ivec2"|"U.color3"|"U.color4"){
                    for (bound,generic) in [("min","componentMin"),("max","componentMax")]{
                        let b=values.iter().enumerate().map(|(i,_)|m.get("componentBounds").and_then(|a|a.get(i)).and_then(|a|a.get(bound)).or_else(||m.get(generic)).cloned().unwrap_or(Value::Null)).collect::<Vec<_>>();
                        if b.iter().any(|x|!x.is_null()){record[bound]=json!(b);}
                    }
                }}
                validate_authoring_parameter(&record).unwrap_or_else(|e|panic!("{}:{}: {:?}",sig.id,p.id,e));
                Arg::Uniform(parse_uniform(ty,v).expect("typed uniform"))
            }else{Arg::Field(0)};
            args.insert(p.id.clone(),a);
        }
        let op=Op::from_id(&sig.id).expect("active signature");
        crate::ops::validate(op,&args,false,&sig.id).unwrap_or_else(|e|panic!("{}: {:?}",sig.id,e));
        crate::ops::validate_metric(op,&args,[100.,100.],false,&sig.id).unwrap_or_else(|e|panic!("{}: {:?}",sig.id,e));
        tested+=1;
    }
    // Current 177 static executable signatures, not the historical 172 math capabilities.
    assert_eq!(excluded,["image.sampleColor@1","image.sampleData@1","image.sampleScalar@1","image.sampleNormal@1"].into_iter().map(str::to_owned).collect::<BTreeSet<_>>());
    assert_eq!(tested,173);
}

#[cfg(test)]
#[test]
fn exposed_vector_bounds_and_unbounded_linear_color_are_exact(){
    let p=json!({"id":"cells","type":"U.ivec2","default":[8,8],"min":[2,2],"max":[4096,4096]});
    validate_authoring_parameter(&p).unwrap();
    let parsed:Parameter=serde_json::from_value(p.clone()).unwrap();
    for bad in [json!([1,8]),json!([8,4097]),json!([8.5,8]),json!([8])]{assert!(crate::plan::check_parameter(&parsed,&bad,"/test").is_err());}
    assert!(crate::plan::check_parameter(&parsed,&json!([2,4096]),"/test").is_ok());
    for bad in [json!([2]),json!([null,null]),json!([2.5,2]),json!(2)]{let mut v=p.clone();v["min"]=bad;assert!(validate_authoring_parameter(&v).is_err());}
    let rgba=json!({"id":"color","type":"U.color4","default":[-0.25,2.0,0.5,0.8],"min":[null,null,null,0],"max":[null,null,null,1],"unit":"linear RGBA"});
    validate_authoring_parameter(&rgba).unwrap();
    let parsed:Parameter=serde_json::from_value(rgba.clone()).unwrap();
    assert!(crate::plan::check_parameter(&parsed,&json!([3.0,-1.0,0.0,1.0]),"/test").is_ok());
    assert!(crate::plan::check_parameter(&parsed,&json!([3.0,-1.0,0.0,1.1]),"/test").is_err());
    let mut bad=rgba;bad["min"][3]=json!(0.9);assert!(validate_authoring_parameter(&bad).is_err());
}
