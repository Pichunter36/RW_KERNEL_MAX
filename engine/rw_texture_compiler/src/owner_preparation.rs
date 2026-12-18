//! S222: one UMP owner-table completion authority for scene and preview.
//! Host retains packet lifetime and validation. No target admission or wire changes.
use std::sync::Arc;
use rw_kernel_gpu::{compiled_material_packet::{MaterialMap,MaterialInstance,INPUTS,MAX_INSTANCES},material_execution::Execution,property_index_table as ix};
use rw_material_system::material_ir::Constant;

/// Request-local insertion authority for already sealed artifacts. No source
/// authorization is inferred from a compile key. Callers must acquire an exact
/// lease before compilation; this only interns the admitted immutable output.
/// Both counters and bank remain unchanged on every failed insertion.
pub fn intern_prepared_artifact(
    images:&mut Vec<rw_kernel_gpu::compiled_texture::CompiledTextureArtifact>,
    artifact:rw_kernel_gpu::compiled_texture::CompiledTextureArtifact,
    budget:rw_kernel_gpu::compiled_material_packet::PacketBudget,
    tight:&mut u64,copy:&mut u64,
)->Result<u32,&'static str>{
    use rw_kernel_gpu::{compiled_material_packet::MAX_IMAGES,typed_texture::plan_layout};
    if *tight>budget.max_total_tight||*copy>budget.max_total_copy{return Err("RW_TX_SCENE_TOTAL_BUDGET");}
    if images.len()>MAX_IMAGES{return Err("RW_TX_SCENE_IMAGE_COUNT");}
    let req=artifact.request();
    let layout=plan_layout(req.format,req.width,req.height,budget.image.carrier.max_tight,budget.image.carrier.max_copy)?;
    let key=artifact.descriptor().compile_key;
    if let Some(i)=images.iter().position(|old|old.descriptor().compile_key==key){
        let old=&images[i];
        if old.descriptor()!=artifact.descriptor()||old.payload()!=artifact.payload(){return Err("RW_TX_SCENE_ARTIFACT_CONFLICT");}
        return Ok(i as u32);
    }
    if images.len()>=MAX_IMAGES{return Err("RW_TX_SCENE_IMAGE_COUNT");}
    let next_tight=tight.checked_add(layout.tight_bytes).filter(|v|*v<=budget.max_total_tight).ok_or("RW_TX_SCENE_TOTAL_BUDGET")?;
    let next_copy=copy.checked_add(layout.copy_bytes).filter(|v|*v<=budget.max_total_copy).ok_or("RW_TX_SCENE_TOTAL_BUDGET")?;
    let index=images.len() as u32;
    images.push(artifact);*tight=next_tight;*copy=next_copy;Ok(index)
}

/// Canonical source authority precedes preparation of ordinary compatibility
/// lanes. The two auxiliary roles are independent of physical directions and EDF.
pub fn ordinary_lane_off(profile:Option<&serde_json::Value>,port:&str)->bool{
    use rw_material_system::smart_bundle as sb;
    profile.is_some_and(|p|match port{
        "base_color"|"base_metalness"|"specular_roughness"|"coat_weight"=>sb::descriptor(port).is_some_and(|d|p["groupModes"][sb::surface_group(d)]=="OFF"||p["groupModes"][sb::property_mode_key(port).as_str()]=="OFF"),
        "emission_color"=>p["groupModes"]["Emission"]=="OFF",
        _=>false,
    })
}

pub fn indexed_uniform(value:Constant)->Result<rw_kernel_gpu::property_index_table::Source,String>{
    let v=match value{Constant::Float(n)=>[n,0.,0.,0.],Constant::Color(c)|Constant::Normal(c)=>[c[0],c[1],c[2],0.],Constant::Mask(_)=>return Err("RW_TX_PROPERTY_BINDING_PARITY".into())};
    Ok(rw_kernel_gpu::property_index_table::Source::Uniform(v.map(|x|if x==0.{0.}else{x})))
}
/// Seal missing owners against exact, already rebased resources and immutable
/// owner order. Existing rows are not re-resolved; NONE is not a default.
/// Validation of actual artifact/program semantics remains at packet admission.
pub fn complete_owner_table(
    indexed:Option<Arc<ix::IndexedPropertyTable>>,
    records:&[MaterialInstance], uniforms:&[[Option<Constant>;6]],
    execution:Option<&Execution>, image_count:usize,
    profiles:&[Option<&serde_json::Value>],
)->Result<Option<Arc<ix::IndexedPropertyTable>>,String>{
    if profiles.is_empty(){return Ok(indexed);}
    if profiles.len()>MAX_INSTANCES{return Err("RW_TX_PROPERTY_OWNER_COUNT".into());}
    if records.len()!=profiles.len()||uniforms.len()!=profiles.len()||
       indexed.as_ref().is_some_and(|t|t.owner_count()!=profiles.len())||
       execution.is_some_and(|e|e.slots().len()!=profiles.len()){
        return Err("RW_TX_PROPERTY_OWNER_PARITY".into());
    }
    if indexed.as_ref().is_some_and(|t|t.all_owners_bound()){return Ok(indexed);}
    let programs=execution.map_or(0,|e|e.spans().len());
    let mut rows=Vec::with_capacity(profiles.len());
    let mut templates=std::collections::BTreeMap::<usize,Vec<ix::Binding>>::new();
    for (owner,profile) in profiles.iter().enumerate(){
        if let Some(table)=indexed.as_ref().filter(|t|t.binding(owner,0).is_some()){
            rows.push(Some((0..ix::PROPERTY_COUNT).map(|id|table.binding(owner,id).ok_or("RW_TX_PROPERTY_BINDING_MISSING")).collect::<Result<Vec<_>,_>>()?));continue;
        }
        let Some(profile)=profile else{rows.push(None);continue;};
        let key=*profile as *const serde_json::Value as usize;
        if !templates.contains_key(&key){
        let surface=rw_material_system::smart_bundle::resolve_authored(profile).map_err(|e|e.message)?;
        // Optical Surface /2 also owns a complete indexed row. The existing
        // RAW107 optical admission still decides whether it can execute.
        if rw_material_system::material_definition::project_simple(&surface).map_err(|e|e.message)?.is_none(){
            rw_material_system::property_transport::authored_bundle(profile).map_err(|e|e.message)?;
        }
        let row=crate::uniform_property_bindings(&surface).map_err(|e|format!("RW_TX_PROPERTY_PREPARE: {e:?}"))?;
        templates.insert(key,row);
        }
        let mut row=templates[&key].clone();
        for (slot,semantic) in ix::LEGACY_LANES.into_iter().enumerate(){
            let map=records[owner].slots[slot];let program=execution.map_or(ix::NONE,|e|e.slots()[owner].programs[slot]);
            if ordinary_lane_off(Some(profile),INPUTS[slot])&&(map!=MaterialMap::NONE||program!=ix::NONE||uniforms[owner][slot].is_some()){return Err("RW_TX_PROPERTY_MASKED_SOURCE".into());}
            // No priority-based substitution among already admitted legacy
            // rates. A competing Uniform/Fixed/Dynamic source is invalid.
            if u8::from(map!=MaterialMap::NONE)+u8::from(program!=ix::NONE)+u8::from(uniforms[owner][slot].is_some())>1{return Err("RW_TX_PROPERTY_BINDING_PARITY".into());}
            let source=if map!=MaterialMap::NONE{ix::Source::Fixed(map)}else if program!=ix::NONE{ix::Source::Dynamic(program)}else if let Some(v)=uniforms[owner][slot]{
                indexed_uniform(v)?
            }else{continue;};row[semantic].source=source;
        }
        rows.push(Some(row));
    }
    if rows.iter().any(Option::is_some){
        Ok(Some(Arc::new(ix::IndexedPropertyTable::new(&rows,image_count,programs).map_err(str::to_owned)?)))
    }else{Ok(indexed)}
}

#[cfg(test)]
mod tests{
    use super::*;
    fn maps(n:usize)->Vec<MaterialInstance>{vec![MaterialInstance{slots:[MaterialMap::NONE;6]};n]}
    #[test]
    fn s222_owner_preparation_exact_mixed_and_reuse(){
        let a=rw_material_system::material_definition::empty_surface();
        let mut b=a.clone();b["properties"]["base_color"]=serde_json::json!([0.25,0.5,0.75]);
        let base=complete_owner_table(None,&maps(4),&[[None;6];4],None,0,&[Some(&a),None,Some(&a),None]).unwrap().unwrap();
        let mut u=[[None;6];4];u[1][2]=Some(Constant::Float(0.625));u[3]=u[1];
        let result=complete_owner_table(Some(base.clone()),&maps(4),&u,None,0,&[Some(&b),Some(&b),Some(&b),Some(&b)]).unwrap().unwrap();
        let preview=complete_owner_table(None,&maps(1),&[u[1]],None,0,&[Some(&b)]).unwrap().unwrap();
        assert!(result.all_owners_bound());assert_eq!(result.unique_count(),2);
        for id in 0..ix::PROPERTY_COUNT{
            assert_eq!(result.binding(0,id),base.binding(0,id));assert_eq!(result.binding(2,id),base.binding(2,id));
            assert_eq!(result.binding(1,id),preview.binding(0,id));assert_eq!(result.binding(3,id),preview.binding(0,id));
        }
        assert_eq!(result.binding(1,6).unwrap().source,ix::Source::Uniform([0.625,0.,0.,0.]));
        let again=complete_owner_table(Some(result.clone()),&maps(4),&u,None,0,&[Some(&a);4]).unwrap().unwrap();
        assert!(Arc::ptr_eq(&again,&result));
        assert!(complete_owner_table(Some(result),&maps(1),&[[None;6];1],None,0,&[Some(&a)]).is_err());
    }
    #[test]
    fn s222_owner_preparation_fixed_dynamic_exact_references(){
        use rw_kernel_gpu::material_execution::{Instruction,Span,Slots};
        let a=rw_material_system::material_definition::empty_surface();
        let mut records=maps(3);
        let fixed=MaterialMap{image_index:0,repeat_mm:25.,repeat_v_mm:50.,..MaterialMap::NONE};
        records[0].slots[2]=fixed;
        let mut slots=vec![Slots::NONE;3];slots[1].programs[2]=0;
        let program=Execution::new(vec![Instruction{meta:[1,1,ix::NONE,ix::NONE,ix::NONE,0,0,0],bits:[25.0f32,50.,1.,0.,0.,0.,0.,0.].map(f32::to_bits)}],vec![Span{first:0,count:1}],slots,vec![1]).unwrap();
        let row=complete_owner_table(None,&records,&[[None;6];3],Some(&program),2,&[Some(&a),Some(&a),None]).unwrap().unwrap();
        assert_eq!(row.binding(0,6).unwrap().source,ix::Source::Fixed(fixed));
        assert_eq!(row.binding(1,6).unwrap().source,ix::Source::Dynamic(0));
        assert!(row.binding(2,0).is_none());
        assert!(complete_owner_table(None,&records[..2],&[[None;6];2],Some(&program),2,&[Some(&a);2]).is_err());
        assert!(complete_owner_table(None,&records,&[[None;6];3],Some(&program),0,&[Some(&a),Some(&a),None]).is_err());
        // A second source cannot be silently discarded when completing an
        // unbound canonical owner. Previously the first rate won by priority.
        let mut uniforms=[[None;6];3];uniforms[0][2]=Some(Constant::Float(0.5));
        assert_eq!(complete_owner_table(None,&records,&uniforms,Some(&program),2,&[Some(&a),Some(&a),None]).unwrap_err(),"RW_TX_PROPERTY_BINDING_PARITY");
        uniforms[0][2]=None;uniforms[1][2]=Some(Constant::Float(0.5));
        assert_eq!(complete_owner_table(None,&records,&uniforms,Some(&program),2,&[Some(&a),Some(&a),None]).unwrap_err(),"RW_TX_PROPERTY_BINDING_PARITY");
        let mut conflicting=records.clone();conflicting[1].slots[2]=fixed;
        assert_eq!(complete_owner_table(None,&conflicting,&[[None;6];3],Some(&program),2,&[Some(&a),Some(&a),None]).unwrap_err(),"RW_TX_PROPERTY_BINDING_PARITY");
        // Actual image role and VM terminal admission are still checked by TypedMaterialPacket.
    }
    #[test]
    fn s222_owner_preparation_generalized_surface_rates(){
        use rw_kernel_gpu::material_execution::{Instruction,Span,Slots};
        use serde_json::json;
        let mut a=rw_material_system::material_definition::empty_surface();
        a["properties"]=json!({"base_color":[0.2,0.6,0.9],"base_metalness":0.5,"specular_roughness":1.0,"specular_ior":1.5,"specular_weight":1.0,"base_diffuse_roughness":0.0,"specular_color":[1.0,1.0,1.0],"coat_weight":0.65,"coat_color":[0.25,0.6,0.9],"coat_roughness":0.8,"coat_ior":1.5,"coat_darkening":0.0});
        let mut records=maps(3);
        let fixed=MaterialMap{image_index:0,repeat_mm:72.,repeat_v_mm:50.,..MaterialMap::NONE};
        records[1].slots[2]=fixed;
        let mut slots=vec![Slots::NONE;3];slots[2].programs[2]=0;
        let program=Execution::new(vec![Instruction{meta:[1,1,ix::NONE,ix::NONE,ix::NONE,0,0,0],bits:[72.0f32,50.,1.,0.,0.,0.,0.,0.].map(f32::to_bits)}],vec![Span{first:0,count:1}],slots,vec![0]).unwrap();
        let seal=|profile:&serde_json::Value|complete_owner_table(None,&records,&[[None;6];3],Some(&program),1,&[Some(profile);3]).unwrap().unwrap();
        let row=seal(&a);
        for owner in 0..3{
            assert_eq!(row.admit_ordinary_owner(owner),Ok(true));
            for (id,value) in [(2,[0.5,0.,0.,0.]),(8,[1.5,0.,0.,0.]),(21,[0.65,0.,0.,0.]),(22,[0.25,0.6,0.9,0.]),(23,[0.8,0.,0.,0.]),(25,[1.5,0.,0.,0.]),(26,[0.,0.,0.,0.])]{assert_eq!(row.binding(owner,id).unwrap().source,ix::Source::Uniform(value));}
            assert_eq!(row.legacy_sources(owner).unwrap().unwrap()[2],row.binding(owner,6).unwrap().source);
        }
        assert_eq!(row.binding(0,6).unwrap().source,ix::Source::Uniform([1.,0.,0.,0.]));
        assert_eq!(row.binding(1,6).unwrap().source,ix::Source::Fixed(fixed));
        assert_eq!(row.binding(2,6).unwrap().source,ix::Source::Dynamic(0));
        let mut edited=a.clone();edited["properties"]["specular_roughness"]=json!(0.6);
        edited["properties"]["specular_weight"]=json!(0.35);
        edited["properties"]["specular_color"]=json!([0.3,0.6,0.9]);
        edited["properties"]["base_diffuse_roughness"]=json!(0.6);
        let next=seal(&edited);assert_eq!(next.binding(0,6).unwrap().source,ix::Source::Uniform([0.6,0.,0.,0.]));
        assert_eq!(row.binding(0,6).unwrap().source,ix::Source::Uniform([1.,0.,0.,0.]));
        for owner in 0..3{
            assert_eq!(next.admit_ordinary_owner(owner),Ok(true));
            for (id,value,prior) in [(3,[0.6,0.,0.,0.],[0.,0.,0.,0.]),(4,[0.35,0.,0.,0.],[1.,0.,0.,0.]),(5,[0.3,0.6,0.9,0.],[1.,1.,1.,0.])]{
                assert_eq!(next.binding(owner,id).unwrap().source,ix::Source::Uniform(value));
                assert_eq!(row.binding(owner,id).unwrap().source,ix::Source::Uniform(prior));
            }
        }
        let again=complete_owner_table(Some(row.clone()),&records,&[[None;6];3],Some(&program),1,&[Some(&edited);3]).unwrap().unwrap();assert!(Arc::ptr_eq(&row,&again));
        let mut width=edited.clone();width["properties"]["specular_roughness"]=json!(0.3);
        width["properties"]["specular_roughness_anisotropy"]=json!(0.6);
        width["properties"]["coat_roughness_anisotropy"]=json!(0.4);
        let wide=seal(&width);
        assert_eq!(wide.binding(0,6).unwrap().source,ix::Source::Uniform([0.3,0.,0.,0.]));
        assert_eq!(wide.binding(1,6).unwrap().source,ix::Source::Fixed(fixed));
        assert_eq!(wide.binding(2,6).unwrap().source,ix::Source::Dynamic(0));
        for owner in 0..3{
            assert_eq!(wide.admit_ordinary_owner(owner),Ok(true));
            assert_eq!(wide.binding(owner,7).unwrap().source,ix::Source::Uniform([0.6,0.,0.,0.]));
            assert_eq!(wide.binding(owner,24).unwrap().source,ix::Source::Uniform([0.4,0.,0.,0.]));
            assert_eq!(next.binding(owner,7).unwrap().source,ix::Source::Uniform([0.,0.,0.,0.]));
            assert_eq!(next.binding(owner,24).unwrap().source,ix::Source::Uniform([0.,0.,0.,0.]));
        }
    }
    #[test]
    fn s222_owner_preparation_absence_mask_and_optical(){
        let neutral=rw_material_system::material_definition::empty_surface();
        let mut glass=neutral.clone();glass["properties"]["transmission_weight"]=serde_json::json!(1.0);glass["properties"]["specular_roughness"]=serde_json::json!(0.0);
        let result=complete_owner_table(None,&maps(3),&[[None;6];3],None,0,&[Some(&neutral),None,Some(&glass)]).unwrap().unwrap();
        assert!(result.binding(1,0).is_none());assert_eq!(result.binding(2,9).unwrap().source,ix::Source::Uniform([1.,0.,0.,0.]));
        assert!(complete_owner_table(None,&maps(1),&[[None;6];1],None,0,&[None]).unwrap().is_none());
        let mut off=neutral.clone();off["groupModes"]["Coat"]=serde_json::json!("OFF");
        let mut u=[[None;6];1];u[0][3]=Some(Constant::Float(0.4));
        assert_eq!(complete_owner_table(None,&maps(1),&u,None,0,&[Some(&off)]).unwrap_err(),"RW_TX_PROPERTY_MASKED_SOURCE");
        assert!(complete_owner_table(None,&maps(2),&u,None,0,&[Some(&off)]).is_err());
    }
}
