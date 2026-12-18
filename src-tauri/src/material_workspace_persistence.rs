//! Canonical Appearance/1.0, exact managed sources, no previous format readers.
//! The managed workspace is the only source authority.
//! No registry, arbitrary file paths, silent repair or re-bake.
use rw_material_system::project_textures::ProjectTextureAsset;
#[cfg(test)]
use rw_material_system::project_textures::WorkspaceTextureSource;
use serde_json::Value;

pub(crate) const CONTRACT:&str="rw.kernel.max.appearance/1.0";
fn mismatch(s:&str)->String{format!("PT_WORKSPACE_SOURCE_MISMATCH: {s}")}
fn assets(value:&mut Value)->Result<&mut Vec<Value>,String>{
    let rows=value.get_mut("textureDrafts").and_then(|d|d.get_mut("assets")).and_then(Value::as_array_mut).ok_or("PT_WORKSPACE_APPEARANCE_SCHEMA")?;
    if rows.len()>1024{return Err("PT_WORKSPACE_APPEARANCE_BUDGET".into());}
    Ok(rows)
}
/// Fetch exact bundle through the existing authenticated domain channel. Retain
/// only the current bundle across adjacent entries, not a second asset store.
#[cfg(test)]
fn resolve(source:&WorkspaceTextureSource,fetch:&mut impl FnMut(&str)->Result<Vec<u8>,String>,last:&mut Option<(String,Vec<u8>)>)->Result<ProjectTextureAsset,String>{
    source.asset_id().map_err(|e|format!("{}: {}",e.code,e.message))?;
    if !last.as_ref().is_some_and(|(key,_)|key==&source.bundle_key){
        *last=None;
        let bytes=fetch(&source.bundle_key).map_err(|e|format!("PT_WORKSPACE_SOURCE_READ: {} / {}: {e}",source.bundle_key,source.output))?;
        *last=Some((source.bundle_key.clone(),bytes));
    }
    let (_,bytes)=last.as_ref().ok_or("PT_WORKSPACE_SOURCE_READ")?;
    crate::material_workspace_texture::verify_scene_asset(bytes,source).map_err(|e|format!("PT_WORKSPACE_SOURCE_INVALID: {} / {}: {e}",source.bundle_key,source.output))
}
/// Validate exact workspace receipts on both Save and Open. The document is
/// unchanged; no projection, Base64 hydration or migration is permitted.
#[cfg(test)]
pub(crate) fn verify(mut value:Value,mut fetch:impl FnMut(&str)->Result<Vec<u8>,String>)->Result<Value,String>{
    if value["contract"]!=CONTRACT{return Err("PILOT_APPEARANCE_CONTRACT_INVALID".into());}
    if value.get("generatorSources").is_some(){return Err("USS_MANAGED_SOURCE_REQUIRED".into());}
    if value.get("textureDrafts").is_none(){return Ok(value);}
    let sets=value["textureDrafts"]["sceneSets"].as_array().cloned().unwrap_or_default();
    let mut last=None;let mut found=!sets.is_empty();
    for key in sets{let key=key.as_str().ok_or("PT_WORKSPACE_SOURCE_SCHEMA")?;let bytes=fetch(key)?;let (m,_)=crate::procedural_texture_production::read_bundle(&bytes,key)?;if m["recipeId"]=="imported"{return Err("RW_TX_SCENE_SET_INVALID".into());}}
    for row in assets(&mut value)? {
        if row.get("workspaceSource").is_none(){return Err("RW_TEXTURE_SOURCE_ONLY_REQUIRED".into());}
        if row.get("dataBase64").is_some(){return Err("PT_WORKSPACE_SOURCE_DUAL".into());}
        let receipt:ProjectTextureAsset=serde_json::from_value(row.clone()).map_err(|_|"PT_WORKSPACE_SOURCE_SCHEMA")?;
        let source=receipt.workspace_source.as_ref().ok_or("PT_WORKSPACE_SOURCE_SCHEMA")?;
        let mut actual=resolve(source,&mut fetch,&mut last)?;
        if !source.accepts_logical_id(&receipt.id){return Err(mismatch(&receipt.id));}actual.id=receipt.id.clone();actual.library_follow=receipt.library_follow.clone();actual.display_name=receipt.display_name.clone();actual.folder_id=receipt.folder_id.clone();
        if actual!=receipt{return Err(mismatch(&receipt.id));}
        found=true;
    }
    if !found{return Err("PT_WORKSPACE_APPEARANCE_EMPTY".into());}
    Ok(value)
}
/// The only production fetch adapter, using the existing Pilot domain API.
pub(crate) fn fetch_bundle(client:&mut rw_pilot_client::PilotClient,key:&str)->Result<Vec<u8>,String>{
    crate::material_texture_storage::fetch(client,key)
}
/// Managed source records are immutable. An unavailable linked original does not
/// close the application: the compiled representation is checked at render admission.
pub(crate) fn verify_managed(mut value:Value,client:&mut rw_pilot_client::PilotClient)->Result<Value,String>{
    if value["contract"]!=CONTRACT{return Err("PILOT_APPEARANCE_CONTRACT_INVALID".into());}
    let hydrated=rw_material_system::material_definition::hydrate_appearance(&value).map_err(|e|format!("{}:{}",e.code,e.message))?;
    crate::material_composition_host::verify(&hydrated,client)?;
    if let Some(source)=value.get("generatorSources"){
        let d:rw_material_system::generator_sources::SceneGeneratorSources=serde_json::from_value(source.clone()).map_err(|_|"USS_SOURCE_SCHEMA")?;
        let users=value["userMaterials"].as_array().ok_or("USS_SOURCE_SCHEMA")?.iter().filter_map(|m|m["id"].as_str()).collect();
        let bindings:Vec<rw_material_system::project_textures::ProjectTextureBinding>=if value.get("textureDrafts").is_some(){serde_json::from_value(value["textureDrafts"]["bindings"].clone()).map_err(|_|"USS_SOURCE_SCHEMA")?}else{vec![]};
        d.validate(&users,&bindings)?;if d.instances.is_empty(){return Err("USS_EMPTY_SOURCE_DOCUMENT".into());}
    }
    if value.get("textureDrafts").is_none(){return Ok(value);}
    let sets=value["textureDrafts"]["sceneSets"].as_array().cloned().unwrap_or_default();
    for key in sets{let key=key.as_str().ok_or("PT_WORKSPACE_SOURCE_SCHEMA")?;let (m,_)=crate::material_texture_storage::record(client,key)?;if m["recipeId"]=="imported"{return Err("RW_TX_SCENE_SET_INVALID".into());}}
    let mut last:Option<(String,Value)>=None;
    for row in assets(&mut value)?{
        if row.get("workspaceSource").is_none(){return Err("RW_TEXTURE_SOURCE_ONLY_REQUIRED".into());}
        if row.get("dataBase64").is_some(){return Err("PT_WORKSPACE_SOURCE_DUAL".into());}
        let receipt:ProjectTextureAsset=serde_json::from_value(row.clone()).map_err(|_|"PT_WORKSPACE_SOURCE_SCHEMA")?;
        let source=receipt.workspace_source.as_ref().ok_or("PT_WORKSPACE_SOURCE_SCHEMA")?;
        if !last.as_ref().is_some_and(|(key,_)|key==&source.bundle_key){let (m,_)=crate::material_texture_storage::record(client,&source.bundle_key)?;last=Some((source.bundle_key.clone(),m));}
        let (_,m)=last.as_ref().ok_or("PT_WORKSPACE_SOURCE_READ")?;
        let mut actual=None;
        for input in rw_kernel_gpu::compiled_material_packet::INPUTS{for ch in ["rgb","r","g","b","a"]{if source.allows(input,ch){actual=Some(crate::material_texture_storage::source_receipt(m,&source.bundle_key,&source.output,input,ch)?);break;}}if actual.is_some(){break;}}
        if !source.accepts_logical_id(&receipt.id){return Err(mismatch(&receipt.id));}
        // A missing library head/catalog must not prevent opening a valid exact receipt.
        // Membership is authenticated at follow resolution, before changing any source.
        if let Some(a)=actual.as_mut(){a.id=receipt.id.clone();a.library_follow=receipt.library_follow.clone();a.display_name=receipt.display_name.clone();a.folder_id=receipt.folder_id.clone();}
        if actual.as_ref()!=Some(&receipt){return Err(mismatch(&receipt.id));}
    }Ok(value)
}

#[cfg(test)]
mod live_source_authority_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn raw_fetch_adapter_cannot_admit_live_sources() {
        let live=json!({"contract":CONTRACT,"generatorSources":{"schema":"rw.scene.generatorSources/1","instances":[],"connections":[]}});
        assert_eq!(verify(live, |_| panic!("raw adapter must not fetch live sources")).unwrap_err(),"USS_MANAGED_SOURCE_REQUIRED");
    }
}
