//! Unified Source foundation. This module declares the public Surface interface
//! and evaluates already-admitted native plans. It does NOT resolve Pilot pins,
//! accept a revision, mutate the scene, own cache IO, or create Texture Assets.
use crate::{contract::{error,valid_id,tile_ok,Result},Recipe,Instance,ResourceRef,Plan,EncodedDraft,ClippingPolicy,ResolvedRecipeRevision,ResolvedImage};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone,PartialEq,Serialize)]
#[serde(rename_all="camelCase")]
pub struct GeneratorParameter {
    pub id:String,
    #[serde(rename="type")] pub ty:String,
    pub default:Value,
    pub min:Option<Value>,
    pub max:Option<Value>,
    pub unit:Option<String>,
    pub values:Option<Vec<String>>,
    pub step:Option<f64>,
    pub label:Option<String>,
    pub group:Option<String>,
    pub tooltip:Option<String>,
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize)]
#[serde(rename_all="camelCase")]
pub struct GeneratorOutput {
    pub id:String,
    pub field_type:String,
    pub semantic:String,
    pub encoding:String,
}
#[derive(Debug,Clone,PartialEq,Serialize)]
#[serde(rename_all="camelCase")]
pub struct GeneratorInterface {
    pub recipe_id:String,
    pub default_tile_mm:[f64;2],
    pub boundary:String,
    pub parameters:Vec<GeneratorParameter>,
    pub outputs:Vec<GeneratorOutput>,
}
/// A declaration, not proof of executable graph or exact dependency ownership.
/// Range/type validation reuses the same check as the native Planner.
pub fn inspect_generator_interface(recipe:&Recipe)->Result<GeneratorInterface>{
    if !valid_id(&recipe.id)||!tile_ok(recipe.tile.default_size_mm)||!matches!(recipe.tile.boundary.as_str(),"clamp"|"wrap")||recipe.parameters.len()>128||recipe.outputs.len()>16 {
        return Err(error("PT_SOURCE_INTERFACE","/","invalid surface interface bounds"));
    }
    let mut ids=BTreeSet::new();
    let mut parameters=Vec::new();
    for p in &recipe.parameters {
        if !valid_id(&p.id)||!ids.insert(p.id.as_str()) {return Err(error("PT_SOURCE_INTERFACE","/parameters","invalid or duplicate parameter ID"));}
        crate::plan::check_parameter(p,&p.default,&format!("/parameters/{}",p.id))?;
        parameters.push(GeneratorParameter{id:p.id.clone(),ty:p.ty.clone(),default:p.default.clone(),min:p.min.clone(),max:p.max.clone(),unit:p.unit.clone(),values:p.values.clone(),step:p.step,label:p.label.clone(),group:p.group.clone(),tooltip:p.tooltip.clone()});
    }
    ids.clear();
    let mut outputs=Vec::new();
    for o in &recipe.outputs {
        if !valid_id(&o.id)||!ids.insert(o.id.as_str()){return Err(error("PT_SOURCE_INTERFACE","/outputs","invalid or duplicate output ID"));}
        let ty=crate::output_field_type(&o.semantic,&o.encoding).ok_or_else(||error("PT_SOURCE_INTERFACE",format!("/outputs/{}",o.id),"unsupported semantic/encoding"))?;
        outputs.push(GeneratorOutput{id:o.id.clone(),field_type:ty.into(),semantic:o.semantic.clone(),encoding:o.encoding.clone()});
    }
    Ok(GeneratorInterface{recipe_id:recipe.id.clone(),default_tile_mm:recipe.tile.default_size_mm,boundary:recipe.tile.boundary.clone(),parameters,outputs})
}
/// Check a single consumer's stable IDs against a candidate definition.
/// No implicit coercion, override removal, or output remapping by display name.
/// This is only an interface check; exact closure + context + Plan admission are required too.
pub fn check_generator_update(old:&Recipe,candidate:&Recipe,overrides:&BTreeMap<String,Value>,connected_outputs:&[String])->Result<()> {
    let before=inspect_generator_interface(old)?;
    let next=inspect_generator_interface(candidate)?;
    if before.recipe_id!=next.recipe_id||before.boundary!=next.boundary {
        return Err(error("PT_SOURCE_INCOMPATIBLE","/source","definition identity or boundary changed"));
    }
    for a in &before.parameters {
        if let Some(b)=next.parameters.iter().find(|p|p.id==a.id) {
            if a.ty!=b.ty||a.unit!=b.unit{return Err(error("PT_SOURCE_INCOMPATIBLE",format!("/parameters/{}",a.id),"parameter type or unit changed"));}
        }
    }
    for (id,value) in overrides {
        let path=format!("/overrides/{id}");
        let a=before.parameters.iter().find(|p|&p.id==id).ok_or_else(||error("PT_SOURCE_INCOMPATIBLE",&path,"unknown original parameter"))?;
        let b=candidate.parameters.iter().find(|p|&p.id==id).ok_or_else(||error("PT_SOURCE_INCOMPATIBLE",&path,"override parameter removed"))?;
        if a.ty!=b.ty||a.unit!=b.unit {return Err(error("PT_SOURCE_INCOMPATIBLE",&path,"parameter type or unit changed"));}
        crate::plan::check_parameter(b,value,&path)?;
    }
    for id in connected_outputs {
        let path=format!("/outputs/{id}");
        let a=before.outputs.iter().find(|p|&p.id==id).ok_or_else(||error("PT_SOURCE_INCOMPATIBLE",&path,"unknown original output"))?;
        let b=next.outputs.iter().find(|p|&p.id==id).ok_or_else(||error("PT_SOURCE_INCOMPATIBLE",&path,"connected output removed"))?;
        if a!=b {return Err(error("PT_SOURCE_INCOMPATIBLE",&path,"output field type, semantic or encoding changed"));}
    }
    Ok(())
}
/// Prepare a candidate consumer plan without changing its accepted snapshot.
/// The provider MUST have verified BOTH definitions and exact revisions/closures.
/// The caller controls acceptance transaction and budgets; this is not a commit.
pub fn prepare_generator_update(old:&Recipe,candidate:&Recipe,instance:&Instance,accepted:&ResourceRef,next:&ResourceRef,revisions:&[ResolvedRecipeRevision],images:&BTreeMap<String,ResolvedImage>)->Result<Plan>{
    if &instance.recipe_ref!=accepted{return Err(error("PT_SOURCE_INCOMPATIBLE","/recipeRef","consumer accepted pin mismatch"));}
    check_generator_update(old,candidate,&instance.overrides,&instance.bake.outputs)?;
    let mut proposed=instance.clone();
    proposed.recipe_ref=next.clone();
    crate::prepare_with_recipes_and_images(candidate,&proposed,next,revisions,images)
}
/// Common execution boundary. Existing Plan's exact identity, dimensions, limits
/// and profile are authoritative. No new cache key, hidden quality reduction or IO.
pub fn evaluate_admitted_source(plan:&Plan,mut cancelled:impl FnMut()->bool)->Result<EncodedDraft>{
    if cancelled(){return Err(error("PT_CANCELLED","/bake","source evaluation cancelled"));}
    let draft=crate::generate_encoded(plan,ClippingPolicy::Reject,&mut cancelled)?;
    crate::validate_generated_payload(plan,&draft)?;
    if cancelled(){return Err(error("PT_CANCELLED","/bake","source evaluation cancelled"));}
    Ok(draft)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn recipe(default:f64)->Value{json!({"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","tile":{"defaultSizeMm":[100,100],"boundary":"wrap"},"parameters":[{"id":"amount","type":"U.float","default":default,"min":0,"max":1,"label":"Amount"}],"dependencies":{},"nodes":[{"id":"constant","op":"field.constant.float@1","inputs":{"value":{"param":"amount"}}}],"outputs":[{"id":"rough","semantic":"roughness","encoding":"data8.r","source":{"node":"constant","port":"out"}}]})}
    fn parse(v:&Value)->Recipe{crate::parse_recipe(&v.to_string()).unwrap()}
    fn pin(c:char)->ResourceRef{serde_json::from_value(json!({"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{}",c.to_string().repeat(64)),"acceptedRevision":1})).unwrap()}
    fn instance(p:&ResourceRef,overrides:Value)->Instance{crate::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":{"scope":p.scope,"resourceUid":p.resource_uid,"acceptedRevision":p.accepted_revision},"overrides":overrides,"seed":0,"tileSizeMm":[100,100],"bake":{"width":16,"height":16,"profile":"rw.pt.cpu.production/1","outputs":["rough"]}}).to_string()).unwrap()}
    #[test]fn stable_interface_and_override_conflicts(){
        let old=parse(&recipe(0.25));let mut changed=recipe(0.5);changed["parameters"][0]["label"]=json!("Renamed");
        let mut overrides=BTreeMap::new();overrides.insert("amount".into(),json!(0.75));let used=vec!["rough".into()];
        assert!(check_generator_update(&old,&parse(&changed),&overrides,&used).is_ok());
        changed["parameters"][0]["max"]=json!(0.6);assert!(check_generator_update(&old,&parse(&changed),&overrides,&used).is_err());
        changed["parameters"][0]["max"]=json!(1);changed["parameters"][0]["unit"]=json!("mm");assert!(check_generator_update(&old,&parse(&changed),&overrides,&used).is_err());
        changed["parameters"][0].as_object_mut().unwrap().remove("unit");changed["outputs"][0]["id"]=json!("other");assert!(check_generator_update(&old,&parse(&changed),&overrides,&used).is_err());
    }
    #[test]fn inherited_and_overridden_candidates_use_real_planner(){
        let old=parse(&recipe(0.25));let next=parse(&recipe(0.5));let a=pin('a');let b=pin('b');let i=instance(&a,json!({}));let j=instance(&a,json!({"amount":0.75}));
        let prior=crate::prepare(&old,&i,&a).unwrap();
        let first=prepare_generator_update(&old,&next,&i,&a,&b,&[],&BTreeMap::new()).unwrap();
        let second=prepare_generator_update(&old,&next,&j,&a,&b,&[],&BTreeMap::new()).unwrap();
        let same=prepare_generator_update(&old,&next,&i,&a,&b,&[],&BTreeMap::new()).unwrap();
        assert_eq!(first.semantic_identity(),same.semantic_identity());
        assert_ne!(prior.semantic_identity(),first.semantic_identity());assert_ne!(first.semantic_identity(),second.semantic_identity());
        let x=evaluate_admitted_source(&first,||false).unwrap();let y=evaluate_admitted_source(&second,||false).unwrap();assert_ne!(x.outputs[0].png,y.outputs[0].png);
        assert_eq!(i.recipe_ref,a);assert!(prepare_generator_update(&old,&next,&i,&b,&a,&[],&BTreeMap::new()).is_err());
        assert_eq!(evaluate_admitted_source(&first,||true).unwrap_err().code,"PT_CANCELLED");
    }
    #[test]fn declaration_keeps_metric_height_distinct_from_normal(){
        let mut v=recipe(0.25);v["outputs"][0]["semantic"]=json!("height");v["outputs"][0]["encoding"]=json!("data16.r");
        let interface=inspect_generator_interface(&parse(&v)).unwrap();assert_eq!(interface.outputs[0].semantic,"height");assert_eq!(interface.outputs[0].field_type,"F.float");
        assert!(check_generator_update(&parse(&recipe(0.25)),&parse(&v),&BTreeMap::new(),&["rough".into()]).is_err());
    }
}
