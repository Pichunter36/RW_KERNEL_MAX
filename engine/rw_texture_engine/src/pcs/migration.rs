//! Explicit, non-mutating migration of complete dependency-free Recipes and Modules. The source
//! is admitted first. A new document is returned only when both real native
//! plans have identical execution closure. No persistence or UI authority.
use super::*;
use crate::{authoring, contract::{Input,Instance,ResourceRef},registry};
use serde_json::json;

pub struct MigratedRecipe {
    pub recipe: Value,
    pub editor_view: Value,
    pub effective_sha256: String,
}
fn pending(path:&str,message:&str)->crate::Diagnostic {error("PCS_MIGRATION_PENDING",path,message)}

pub fn migrate_recipe_candidate(raw:&str,instance:&Instance,reference:&ResourceRef)->Result<MigratedRecipe>{
    let legacy=crate::parse_recipe(raw)?;
    if legacy.schema!=authoring::AUTHORING_SCHEMA||!legacy.dependencies.is_empty()||legacy.outputs.is_empty()||legacy.outputs.len()>16{
        return Err(pending("/","migration requires 1–16 complete dependency-free /0.3 outputs"));
    }
    let mut doc:Value=parse(raw)?;
    let mut context=instance.clone();
    context.bake.outputs=legacy.outputs.iter().map(|o|o.id.clone()).collect();
    let old=if legacy.composite_inputs.is_empty()&&legacy.composite_exports.is_empty(){crate::prepare(&legacy,&context,reference)?}else{crate::prepare_with_recipes(&legacy,&context,reference,&[])?};
    let parameters=legacy.parameters.iter().map(|p|(p.id.as_str(),p)).collect::<BTreeMap<_,_>>();
    let mut quantities=BTreeMap::new();
    for (n,wire) in legacy.nodes.iter().zip(doc["nodes"].as_array_mut().expect("parsed nodes")){
        let signature=registry::signature(&n.op).ok_or_else(||pending(&n.id,"unresolved operator"))?;
        for port in &signature.inputs {
            let ty=port.ty.as_str();let path=format!("/nodes/{}/inputs/{}",n.id,port.id);
            let input=n.inputs.get(&port.id);
            if !ty.starts_with("U.") {
                if matches!(input,Some(Input::Param{..}|Input::Dependency{..}|Input::Edge{local:Some(authoring::Local::Param{..}),..})){
                    return Err(pending(&path,"Field parameter or resource relation not migrated"));
                }
                continue;
            }
            let control=if ty=="U.ramp" {
                match input {Some(Input::Literal{value})=>json!({"local":{"kind":"literal","value":value}}),_=>return Err(pending(&path,"ramp binding or missing ramp literal")),}
            }else if ty=="U.enum" {
                match input {
                    Some(Input::Literal{value})=>json!({"local":{"kind":"literal","value":value}}),
                    None if authoring::default_boundary(&n.op,&port.id)=>json!({"local":{"kind":"default"}}),
                    _=>return Err(pending(&path,"enum binding or missing enum literal")),
                }
            }else{
                let d=generator_adapter::descriptor(&n.op,&port.id)?;
                match input {
                    Some(Input::Literal{value})=>json!({"local":{"kind":"literal","value":d.from_native_literal(value,&path)?}}),
                    Some(Input::Param{param})=>{
                        let p=parameters.get(param.as_str()).ok_or_else(||pending(&path,"missing parameter declaration"))?;
                        let unit=domain_projection::canonical_unit(d.canonical.quantity,d.canonical.storage);
                        // Preserve public interface values and bounds verbatim. A radian
                        // parameter or conflicting quantity needs an explicit interface change.
                        if d.uses_radians()||p.ty!=generator_adapter::storage_type(d.canonical.storage)||p.unit.as_deref()!=unit{
                            return Err(pending(&path,"parameter type or unit is not an exact canonical match"));
                        }
                        let q=format!("{:?}",d.canonical.quantity);let q=q[..1].to_ascii_lowercase()+&q[1..];
                        if quantities.insert(param.clone(),q.clone()).is_some_and(|previous|previous!=q){return Err(pending(&path,"shared parameter has conflicting quantities"));}
                        // Legacy direct parameter has no retained local. Preserve its
                        // declared default as the new explicit fallback, not an override.
                        json!({"local":{"kind":"literal","value":p.default},"source":{"kind":"param","paramId":param}})
                    },
                    _=>return Err(pending(&path,"Uniform source not migrated")),
                }
            };
            wire["inputs"][&port.id]=json!({"control":control});
        }
    }
    for p in doc["parameters"].as_array_mut().expect("parsed parameters"){
        let id=p["id"].as_str().expect("parsed parameter ID");
        let q=quantities.get(id).ok_or_else(||pending("/parameters","unreferenced or unsupported parameter quantity"))?;
        p["quantity"]=json!(q);p["visibility"]=json!("public");
    }
    doc["schema"]=json!(RECIPE_CANDIDATE_SCHEMA);
    let after=prepare_recipe_candidate_with_identity(&doc.to_string(),&context,reference)?;
    let before=effective_identity::candidate_plan(old,&json!({}),vec![],Value::Null)?;
    if before.identity.output_sha256!=after.identity.output_sha256 || before.plan.distance_quality()!=after.plan.distance_quality(){
        return Err(error("PCS_MIGRATION_PARITY","/outputs","native output closure or distance quality changed"));
    }
    Ok(MigratedRecipe{recipe:doc,editor_view:after.editor_view,effective_sha256:after.identity.effective_sha256})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn context()->(Instance,ResourceRef){
        let pin=json!({"scope":"SELF","resourceUid":"migration_test","acceptedRevision":1});
        (crate::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":7,"tileSizeMm":[100,100],"bake":{"width":64,"height":64,"profile":"rw.pt.cpu.preview/1","outputs":["mask"]}}).to_string()).unwrap(),serde_json::from_value(pin).unwrap())
    }
    fn stripe()->Value{serde_json::from_str(include_str!("../../resources/artist_examples/E01.json")).unwrap()}
    #[test]fn ordinary_stripe_migrates_without_changing_pixels_or_presentation(){
        let (i,r)=context();let d=stripe();let raw=d.to_string();let a=migrate_recipe_candidate(&raw,&i,&r).unwrap();
        assert_eq!(a.recipe["presentation"],d["presentation"]);assert_eq!(a.recipe["outputs"],d["outputs"]);
        assert_eq!(a.recipe["nodes"][0]["inputs"]["axis"]["control"]["local"]["value"],"u");
        let old=crate::prepare(&crate::parse_recipe(&raw).unwrap(),&i,&r).unwrap();let new=prepare_recipe_candidate(&a.recipe.to_string(),&i,&r).unwrap();
        assert_eq!(crate::generate(&old,||false).unwrap().outputs[0].pixels.as_ref(),crate::generate(&new,||false).unwrap().outputs[0].pixels.as_ref());
    }
    #[test]fn public_parameter_binding_and_overrides_are_preserved(){
        let (mut i,r)=context();let mut d=stripe();d["parameters"]=json!([{"id":"count","type":"U.int","default":8,"min":1,"max":16}]);d["nodes"][0]["inputs"]["count"]=json!({"param":"count"});
        let a=migrate_recipe_candidate(&d.to_string(),&i,&r).unwrap();assert_eq!(a.recipe["parameters"][0]["quantity"],"count");assert_eq!(a.recipe["nodes"][0]["inputs"]["count"]["control"]["local"]["value"],8);
        for n in [3,12]{i.overrides.insert("count".into(),json!(n));let old=crate::prepare(&crate::parse_recipe(&d.to_string()).unwrap(),&i,&r).unwrap();let new=prepare_recipe_candidate(&a.recipe.to_string(),&i,&r).unwrap();assert_eq!(crate::generate(&old,||false).unwrap().outputs[0].pixels.as_ref(),crate::generate(&new,||false).unwrap().outputs[0].pixels.as_ref());}
        d["parameters"][0]["unit"]=json!("mm");assert!(migrate_recipe_candidate(&d.to_string(),&i,&r).is_err());
    }
    #[test]fn foundation_examples_use_same_existing_native_plans(){
        let (i,r)=context();
        for raw in [include_str!("../../resources/artist_examples/E01.json"),include_str!("../../resources/artist_examples/E02.json"),include_str!("../../resources/artist_examples/E03.json"),include_str!("../../resources/artist_examples/E04.json"),include_str!("../../resources/artist_examples/E05.json"),include_str!("../../resources/artist_examples/E06.json"),include_str!("../../resources/artist_examples/E07.json"),include_str!("../../resources/artist_examples/E08.json"),include_str!("../../resources/artist_examples/E09.json"),include_str!("../../resources/artist_examples/E10.json"),include_str!("../../resources/artist_examples/E11.json")]{
            let migrated=migrate_recipe_candidate(raw,&i,&r).unwrap();
            assert_eq!(migrated.recipe["schema"],RECIPE_CANDIDATE_SCHEMA);
            let id=migrated.recipe["id"].as_str().unwrap();
            let active=crate::authoring_builtin_recipe_source(id).unwrap();
            let active_value:Value=parse(active).unwrap();
            assert_eq!(migrated.recipe,active_value,"{id}: static authored fixture differs from native canonical migration oracle");
            let mut context=i.clone();context.bake.outputs=active_value["outputs"].as_array().unwrap().iter().map(|o|o["id"].as_str().unwrap().to_owned()).collect();
            let reference=prepare_recipe_candidate(&active_value.to_string(),&context,&r).unwrap();
            let old=crate::prepare(&crate::parse_recipe(raw).unwrap(),&context,&r).unwrap();
            let a=crate::generate(&old,||false).unwrap();let b=crate::generate(&reference,||false).unwrap();
            assert_eq!(a.outputs.len(),b.outputs.len());
            for (a,b) in a.outputs.iter().zip(&b.outputs){assert_eq!(a.id,b.id);assert_eq!(a.pixels,b.pixels,"{id}: output {}",a.id);}
        }
    }
    #[test]fn complete_module_migrates_with_exact_field_interface(){
        let (i,r)=context();let source=json!({"schema":"rw.texture.recipe/0.3","domain":"texture2d","id":"module_source","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":[{"id":"constant","op":"field.constant.float@1","inputs":{"value":{"value":0.25}}},{"id":"abs","op":"math.abs@1","inputs":{"x":{"node":"constant","port":"out"}}}],"outputs":[{"id":"data","semantic":"data","encoding":"data8.r","source":{"node":"abs","port":"out"}}],"compositeInputs":[{"id":"signal","type":"F.float","target":{"node":"abs","port":"x"}}],"compositeExports":[{"id":"raw","type":"F.float","source":{"node":"abs","port":"out"}}]});
        let mut i=i;i.bake.outputs=vec!["data".into()];let raw=source.to_string();
        let migrated=migrate_recipe_candidate(&raw,&i,&r).unwrap();assert_eq!(migrated.recipe["compositeInputs"],source["compositeInputs"]);assert_eq!(migrated.recipe["compositeExports"],source["compositeExports"]);
        let old=crate::prepare_with_recipes(&crate::parse_recipe(&raw).unwrap(),&i,&r,&[]).unwrap();let new=prepare_recipe_candidate(&migrated.recipe.to_string(),&i,&r).unwrap();assert_eq!(crate::generate(&old,||false).unwrap().outputs[0].pixels,crate::generate(&new,||false).unwrap().outputs[0].pixels);
    }
    #[test]fn incomplete_and_unused_parameter_are_not_silently_repaired(){
        let (i,r)=context();let mut d=stripe();d["parameters"]=json!([{"id":"unused","type":"U.float","default":2}]);assert!(migrate_recipe_candidate(&d.to_string(),&i,&r).is_err());
        d["parameters"]=json!([]);d["outputs"]=json!([]);assert!(migrate_recipe_candidate(&d.to_string(),&i,&r).is_err());
    }
}
