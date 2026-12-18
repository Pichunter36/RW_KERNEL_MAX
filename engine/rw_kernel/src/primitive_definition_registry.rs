//! R1 — canonical primitive metadata, shared with the generated browser projection.
//! Mesh algorithms stay in primitive_solids; this module is a declaration only.
//! Source: primitive_definitions.json (embedded for deterministic native builds).
use serde::Deserialize;
use serde_json::Value;
use std::{collections::{BTreeMap,BTreeSet},sync::OnceLock};

#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct PrimitiveDirect {pub axis:u8,pub extent_factor:f64,pub dimension_axes:Vec<u8>}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct PrimitiveField {
    pub id:String,pub label:String,pub initial:f64,pub min:f64,pub max:f64,
    pub value_type:String,pub direct:Option<PrimitiveDirect>,
}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct PrimitiveExtraParameter {pub id:String,pub label:String,pub kind:String,pub default_value:Value}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct PrimitiveObjectType {
    pub type_id:String,pub label:String,pub icon:String,pub preview_kind:String,
    pub preview_dimensions:[f64;3],pub tags:Vec<String>,pub overrides:BTreeMap<String,f64>,
}
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct PrimitiveDefinition {
    pub operation_id:String,pub label:String,pub fields:Vec<PrimitiveField>,
    pub extra_parameters:Vec<PrimitiveExtraParameter>,pub object_types:Vec<PrimitiveObjectType>,
}
#[derive(Deserialize)]
struct PrimitiveManifest {schema:String,revision:u32,definitions:Vec<PrimitiveDefinition>}
static DEFINITIONS:OnceLock<Vec<PrimitiveDefinition>>=OnceLock::new();
pub fn definitions()->&'static [PrimitiveDefinition]{
    DEFINITIONS.get_or_init(||{
        let manifest:PrimitiveManifest=serde_json::from_str(include_str!("primitive_definitions.json"))
            .expect("invalid canonical primitive definitions manifest");
        assert_eq!(manifest.schema,"RW_PRIMITIVE_DEFINITION_REGISTRY_0.5");
        assert_eq!(manifest.revision,1);
        validate_definitions(&manifest.definitions).expect("invalid canonical primitive definition");
        manifest.definitions
    })
}
pub fn by_operation(id:&str)->Option<&'static PrimitiveDefinition>{
    definitions().iter().find(|def|def.operation_id==id)
}
pub fn by_object_type(type_id:&str)->Option<(&'static PrimitiveDefinition,&'static PrimitiveObjectType)>{
    definitions().iter().find_map(|def|def.object_types.iter().find(|t|t.type_id==type_id).map(|t|(def,t)))
}
fn validate_definitions(defs:&[PrimitiveDefinition])->Result<(),String>{
    let (mut operations,mut types)=(BTreeSet::new(),BTreeSet::new());
    for def in defs{
        if def.operation_id.is_empty()||!operations.insert(&def.operation_id)||def.fields.is_empty(){return Err("PRIMITIVE_DEFINITION_OPERATION".into())}
        let mut fields=BTreeSet::new();
        for field in &def.fields{
            if !fields.insert(&field.id)||!field.initial.is_finite()||!field.min.is_finite()||!field.max.is_finite()||field.min>field.initial||field.initial>field.max{return Err("PRIMITIVE_DEFINITION_FIELD".into())}
            if !["length","angle","integer"].contains(&field.value_type.as_str()){return Err("PRIMITIVE_DEFINITION_TYPE".into())}
            if field.value_type=="integer"&&field.initial.fract()!=0. {return Err("PRIMITIVE_DEFINITION_INTEGER".into())}
        }
        for object in &def.object_types{
            if object.type_id.is_empty()||!types.insert(&object.type_id)||!object.icon.starts_with("primitive-")||object.preview_dimensions.iter().any(|v|!v.is_finite()||*v<=0.){return Err("PRIMITIVE_DEFINITION_OBJECT".into())}
            if object.overrides.keys().any(|k|!fields.contains(k)){return Err("PRIMITIVE_DEFINITION_OVERRIDE".into())}
        }
    }
    if operations.is_empty()||types.is_empty(){return Err("PRIMITIVE_DEFINITION_EMPTY".into())}
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn native_graph_primitive_descriptors_and_owned_fields_match_manifest(){
        let registry=crate::operation_graph::OperationRegistry::with_builtins();
        for definition in definitions(){
            let op=registry.operation(&definition.operation_id).unwrap();
            let numeric=op.parameters.iter().filter(|p|p.kind=="number").collect::<Vec<_>>();
            assert_eq!(numeric.len(),definition.fields.len());
            let graph=crate::operation_graph::OperationGraph::primitive_default(&definition.operation_id).unwrap();
            assert_eq!(graph.interface_parameters.len(),definition.fields.len());
            let primitive=graph.node("primitive").unwrap();
            for field in &definition.fields{
                assert!(numeric.iter().any(|p|p.id==field.id));
                assert_eq!(primitive.parameters[&field.id],serde_json::json!(field.initial));
                let owner=graph.interface_parameters.iter().find(|p|p.owner.as_ref().is_some_and(|o|o.parameter_id==field.id)).unwrap();
                assert_eq!(owner.value_type,field.value_type);
                assert_eq!(owner.min,Some(field.min));
                assert_eq!(owner.max,Some(field.max));
            }
        }
    }
    #[test]fn canonical_primitive_registry_is_unique_and_complete(){
        let defs=definitions();assert_eq!(defs.len(),18);
        assert_eq!(defs.iter().map(|d|d.object_types.len()).sum::<usize>(),20);
        for d in defs{
            assert_eq!(by_operation(&d.operation_id).unwrap().label,d.label);
            for t in &d.object_types{
                let (op,obj)=by_object_type(&t.type_id).unwrap();
                assert_eq!(op.operation_id,d.operation_id);assert_eq!(obj.icon,t.icon);
            }
        }
    }
}
