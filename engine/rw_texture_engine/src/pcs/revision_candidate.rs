//! Exact app-owned Recipe revision adapter. No Pilot registry or IO. The caller
//! must already have resolved an authorized application-domain record. Reuse
//! the existing canonical internal revision envelope, not a new resource type.
use super::*;
use crate::{Instance,ResourceRef};
use serde_json::json;

#[derive(Debug,Clone)]
pub struct ResolvedPcsRecipeRevision { key:String, name:String, recipe_id:String, recipe_json:String, record_bytes:usize }
impl ResolvedPcsRecipeRevision {
    pub fn from_record(key:&str, raw:&str)->Result<Self>{
        let path="/internalRecipeRevision";
        let record:Value=parse(raw)?;
        if !record.as_object().is_some_and(|m|m.len()==3)||record.get("schema").and_then(Value::as_str)!=Some("rw.texture.recipeRevision/1"){
            return Err(error("PCS_REVISION",path,"invalid internal revision envelope"));
        }
        let canonical=serde_json::to_vec(&record).map_err(|e|error("PCS_REVISION",path,e.to_string()))?;
        if crate::identity::sha256(&canonical)!=key{return Err(error("PCS_REVISION",path,"exact internal revision hash mismatch"));}
        if !record.get("name").and_then(Value::as_str).is_some_and(|s|!s.trim().is_empty()&&s.chars().count()<=160&&!s.chars().any(char::is_control)){
            return Err(error("PCS_REVISION",path,"invalid revision name"));
        }
        let recipe=&record["recipe"];
        if recipe.get("schema").and_then(Value::as_str)!=Some(RECIPE_CANDIDATE_SCHEMA)||recipe.get("presentation").is_some(){return Err(error("PCS_REVISION",path,"expected internal /0.4 revision without presentation"));}
        let id=recipe.get("id").and_then(Value::as_str).filter(|id|id.strip_prefix("graph_").is_some_and(|s|s.len()==32&&s.bytes().all(|b|b.is_ascii_hexdigit()))).ok_or_else(||error("PCS_REVISION",path,"invalid project graph identity"))?;
        Ok(Self{key:key.to_owned(),name:record["name"].as_str().unwrap().to_owned(),recipe_id:id.to_owned(),recipe_json:recipe.to_string(),record_bytes:canonical.len()})
    }
    pub(super) fn recipe_json(&self)->&str{&self.recipe_json}
    pub fn byte_len(&self)->usize{self.record_bytes}
    pub fn key(&self)->&str{&self.key}
    pub fn recipe_id(&self)->&str{&self.recipe_id}
    /// Existing planner's local pin spelling, NOT a registered Pilot resource.
    pub fn local_pin(&self)->Value{json!({"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{}",self.key),"acceptedRevision":1})}
    /// Interface lookup is from the exact resolved record, never a UI-supplied
    /// descriptor. Full graph admission is still required by prepare().
    pub fn public_descriptor(&self,id:&str)->Result<Descriptor>{
        public_descriptor_from_source(&self.recipe_json,id)
    }
    /// Exact authored module interface. No evaluation or lookup of a mutable HEAD.
    /// A declaration is not executable admission; the Host validates closure separately.
    pub fn composite_interface(&self)->Result<crate::composite::CompositeInterface>{
        use crate::registry::Port;
        let raw:Value=parse(&self.recipe_json)?;
        let port=|id:String,ty:&str|->Result<Port>{Ok(Port{id,ty:serde_json::from_value(json!(ty)).map_err(|_|error("PCS_REVISION","/interface","unknown port type"))?})};
        let mut inputs=vec![port("recipe".into(),"U.recipeRef")?];let mut parameters=Vec::new();let mut seen=BTreeSet::new();
        let rows=raw["parameters"].as_array().ok_or_else(||error("PCS_REVISION","/parameters","array required"))?;
        if rows.len()>128{return Err(error("PCS_BUDGET","/parameters","parameter limit"));}
        for p in rows{let (id,decl)=super::domain_projection::parameter(p.clone(),&BTreeMap::new())?;if !seen.insert(id.clone()){return Err(error("PCS_REVISION","/parameters","duplicate ID"));}if decl.public{inputs.push(port(format!("p.{id}"),p["type"].as_str().unwrap_or(""))?);parameters.push(p.clone());}}
        let rows=raw["outputs"].as_array().ok_or_else(||error("PCS_REVISION","/outputs","array required"))?;
        if rows.is_empty()||rows.len()>16{return Err(error("PCS_REVISION","/outputs","ordinary output required"));}
        let mut outputs=Vec::new();let mut seen=BTreeSet::new();
        for o in rows{let id=o["id"].as_str().filter(|s|valid_id(s)).ok_or_else(||error("PCS_REVISION","/outputs","invalid ID"))?;if !seen.insert(id.to_owned()){return Err(error("PCS_REVISION","/outputs","duplicate ID"));}let ty=crate::output_field_type(o["semantic"].as_str().unwrap_or(""),o["encoding"].as_str().unwrap_or("")).ok_or_else(||error("PCS_REVISION","/outputs","invalid output type"))?;outputs.push(port(id.to_owned(),ty)?);}
        for (key,field,prefix,target) in [("compositeInputs","target","f.",true),("compositeExports","source","",false)]{
            if let Some(rows)=raw.get(key){let rows=rows.as_array().ok_or_else(||error("PCS_REVISION","/interface","array required"))?;if rows.len()>16{return Err(error("PCS_BUDGET","/interface","port limit"));}let mut ids=BTreeSet::new();
                for p in rows{let id=p["id"].as_str().filter(|s|valid_id(s)).ok_or_else(||error("PCS_REVISION","/interface","invalid ID"))?;let ty=p["type"].as_str().unwrap_or("");if !ids.insert(id)||!(ty.starts_with("F.")||matches!(ty,"S.shape2"|"S.instances2"))||!p[field].is_object(){return Err(error("PCS_REVISION","/interface","invalid field declaration"));}let value=port(format!("{prefix}{id}"),ty)?;if target{inputs.push(value);}else{if !seen.insert(id.to_owned()){return Err(error("PCS_REVISION","/interface","duplicate output ID"));}outputs.push(value);}}
            }
        }
        for export in super::recipe_candidate::uniform_boundary::declarations(&raw)?{
            if !seen.insert(export.id.clone()){return Err(error("PCS_REVISION","/interface","duplicate Uniform export"));}
            outputs.push(port(export.id,export.metadata["type"].as_str().unwrap_or(""))?);
        }
        if outputs.len()>16{return Err(error("PCS_BUDGET","/interface","output limit"));}
        Ok(crate::composite::CompositeInterface{revision_key:self.key.clone(),name:self.name.clone(),inputs,outputs,parameters})
    }
    /// Compatibility interface for the existing Generator consumers. The field
    /// type describes the admitted execution representation, not a conversion of
    /// the persisted authoring port. No internal parameters escape the record.
    pub fn generator_interface(&self)->Result<crate::GeneratorInterface>{
        let raw:Value=parse(&self.recipe_json)?;
        if !raw["dependencies"].as_object().is_some_and(|m|m.is_empty())||raw.get("compositeInputs").is_some()||raw.get("compositeExports").is_some()||raw.get("compositeUniformExports").is_some(){
            return Err(error("PCS_EXECUTION_DEPENDENCY_PENDING","/dependencies","project Generator revision must be dependency-free"));
        }
        self.generator_interface_with_revisions(&[])
    }
    pub fn generator_interface_with_revisions(&self,revisions:&[ResolvedPcsRecipeRevision])->Result<crate::GeneratorInterface>{
        generator_interface_from_source(&self.recipe_json,revisions)
    }
    pub fn output_ids(&self)->Result<Vec<String>>{
        let recipe:Value=parse(&self.recipe_json)?;
        let outputs=recipe.get("outputs").and_then(Value::as_array).ok_or_else(||error("PCS_REVISION","/outputs","output array required"))?;
        if !(1..=16).contains(&outputs.len()){return Err(error("PCS_BUDGET","/outputs","output limit"));}
        outputs.iter().map(|o|o.get("id").and_then(Value::as_str).filter(|id|valid_id(id)).map(str::to_owned).ok_or_else(||error("PCS_REVISION","/outputs","invalid output ID"))).collect()
    }
    pub fn prepare_with_revisions(&self,instance:&Instance,revisions:&[ResolvedPcsRecipeRevision])->Result<CandidatePlan>{
        let reference:ResourceRef=serde_json::from_value(self.local_pin()).map_err(|e|error("PCS_REVISION","/recipeRef",e.to_string()))?;
        prepare_recipe_candidate_with_revisions(&self.recipe_json,instance,&reference,revisions)
    }
    pub fn prepare(&self,instance:&Instance)->Result<CandidatePlan>{
        let reference:ResourceRef=serde_json::from_value(self.local_pin()).map_err(|e|error("PCS_REVISION","/recipeRef",e.to_string()))?;
        // Native planner checks instance pin equality and the entire admitted graph.
        prepare_recipe_candidate_with_identity(&self.recipe_json,instance,&reference)
    }
}

fn public_descriptor_from_source(raw:&str,id:&str)->Result<Descriptor>{
        let recipe:Value=parse(raw)?;
        let declarations=recipe.get("parameters").and_then(Value::as_array).ok_or_else(||error("PCS_REVISION","/parameters","parameter array required"))?;
        if declarations.len()>128{return Err(error("PCS_BUDGET","/parameters","parameter limit"));}
        let mut seen=BTreeSet::new();let mut descriptor=None;
        for raw in declarations {
            let (key,p)=super::domain_projection::parameter(raw.clone(),&BTreeMap::new())?;
            if !seen.insert(key.clone()){return Err(error("PCS_REVISION","/parameters","duplicate parameter ID"));}
            if key==id&&p.public {let mut d=p.descriptor;d.default=Some(p.value);descriptor=Some(d);}
        }
        descriptor.ok_or_else(||error("PCS_OVERRIDE_PRIVATE",format!("/parameters/{id}"),"unknown or internal parameter"))
}

pub(crate) fn standalone_generator_public_descriptor(raw:&str,id:&str)->Result<Descriptor>{
    validate_standalone(raw)?;
    public_descriptor_from_source(raw,id)
}

/// Exact packaged standalone source; no project identity or mutable registry lookup.
fn validate_standalone(raw:&str)->Result<()>{
    let doc:Value=parse(raw)?;
    if doc["schema"]!=RECIPE_CANDIDATE_SCHEMA||!doc["dependencies"].as_object().is_some_and(|d|d.is_empty())||doc.get("compositeInputs").is_some()||doc.get("compositeExports").is_some()||doc.get("compositeUniformExports").is_some(){return Err(error("PCS_REVISION","/dependencies","standalone /0.4 source required"));}
    Ok(())
}
pub fn standalone_generator_interface(raw:&str)->Result<crate::GeneratorInterface>{
    validate_standalone(raw)?;
    generator_interface_from_source(raw,&[])
}
fn generator_interface_from_source(raw:&str,revisions:&[ResolvedPcsRecipeRevision])->Result<crate::GeneratorInterface>{
        let mut session=super::composite_candidate::Session::new(revisions)?;
        let (_,mut lowered,_,public,_,_)=super::recipe_candidate::project_scope(raw,&BTreeMap::new(),&mut session,0)?;
        if lowered.outputs.is_empty(){return Err(error("PCS_REVISION","/outputs","executable output required"));}
        for mut p in public {
            let map=p.as_object_mut().ok_or_else(||error("PCS_REVISION","/parameters","invalid parameter"))?;
            map.remove("visibility");map.remove("quantity");
            lowered.parameters.push(super::domain_projection::from_value(p,"/parameters")?);
        }
        crate::inspect_generator_interface(&lowered)
}
