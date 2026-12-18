//! Workspace bundle output -> existing compiler lease; no Pilot Resource registration.
use rw_material_system::{contracts::{Diagnostic,PinnedTextureRef},resources::{TexturePayload,TextureResourceProvider},revision_binding::RevisionTextureBinding};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;
use crate::procedural_texture_production::read_bundle;
#[derive(Clone,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct WorkspaceTextureRef{pub bundle_key:String,pub output:String}
pub(crate) struct WorkspaceProvider(TexturePayload);
impl TextureResourceProvider for WorkspaceProvider{
 fn resolve_texture(&self,r:&PinnedTextureRef,max:usize)->Result<TexturePayload,Diagnostic>{let p=&self.0;if r!=&p.reference||p.bytes.len()>max{return Err(Diagnostic{code:"PT_WORKSPACE_LEASE_INVALID".into(),path:"workspaceTexture".into(),message:"Reference or encoded budget mismatch".into()});}Ok(TexturePayload{reference:p.reference.clone(),descriptor_content_hash:p.descriptor_content_hash.clone(),image_sha256:p.image_sha256.clone(),metadata:p.metadata.clone(),bytes:p.bytes.clone()})}
}
#[cfg(test)]
pub(crate) fn resolve(bytes:&[u8],reference:&WorkspaceTextureRef)->Result<(RevisionTextureBinding,WorkspaceProvider),String>{
 resolve_for_slot(bytes,reference,"base_color","rgb",24*1024*1024)
}
/// Exact verified bundle lease; independent of the legacy scene PNG limits.
/// The trusted caller still supplies an authenticated workspace domain read.
pub(crate) fn resolve_for_slot(bytes:&[u8],reference:&WorkspaceTextureRef,input:&str,channels:&str,max_encoded:usize)->Result<(RevisionTextureBinding,WorkspaceProvider),String>{
 let bundle=VerifiedWorkspaceBundle::new(bytes,&reference.bundle_key)?;
 bundle.resolve(reference,input,channels,max_encoded)
}
/// Exact admitted immutable bundle. Private fields prevent a caller from
/// supplying an unvalidated manifest. Retain within one native preparation.
pub(crate) struct VerifiedWorkspaceBundle<B:AsRef<[u8]>>{bytes:B,key:String,manifest:serde_json::Value,base:usize}
impl<B:AsRef<[u8]>> VerifiedWorkspaceBundle<B>{
 pub(crate) fn new(bytes:B,key:&str)->Result<Self,String>{let (manifest,base)=read_bundle(bytes.as_ref(),key)?;Ok(Self{bytes,key:key.to_owned(),manifest,base})}
 pub(crate) fn matches_key(&self,key:&str)->bool{self.key==key}
 /// Use the already verified manifest; no second full bundle verification.
 pub(crate) fn scene_receipt(&self,reference:&WorkspaceTextureRef,input:&str,channels:&str)->Result<ProjectTextureAsset,String>{
  if !self.matches_key(&reference.bundle_key){return Err("PT_WORKSPACE_LEASE_INVALID".into());}
  crate::material_texture_storage::source_receipt(&self.manifest,&self.key,&reference.output,input,channels)
 }
 pub(crate) fn resolve(&self,reference:&WorkspaceTextureRef,input:&str,channels:&str,max_encoded:usize)->Result<(RevisionTextureBinding,WorkspaceProvider),String>{
 if !self.matches_key(&reference.bundle_key){return Err("PT_WORKSPACE_LEASE_INVALID".into());}
 let (bytes,m,base)=(self.bytes.as_ref(),&self.manifest,self.base);let e=m["outputs"].as_array().ok_or("PT_BUNDLE_INVALID")?.iter().find(|e|e["id"].as_str()==Some(reference.output.as_str())).ok_or("PT_OUTPUT_MISSING")?;
 let start=base+e["offset"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;let end=start+e["length"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;let png=&bytes[start..end];if png.len()>max_encoded{return Err("PT_WORKSPACE_PREVIEW_BUDGET".into());}
 // PinnedTextureRef is an internal compiler adapter token only, never persisted or sent to Pilot.
 let b=crate::material_texture_storage::binding(m,&reference.bundle_key,&reference.output,input,channels)?;
 let descriptor=b.descriptor().map_err(|e|format!("{}: {}",e.code,e.message))?;
 Ok((b.clone(),WorkspaceProvider(TexturePayload{reference:b.reference,descriptor_content_hash:b.content_hash,image_sha256:b.png_sha256[7..].into(),metadata:descriptor,bytes:Arc::from(png)})))
 }
}

/// TA.2g: exact source receipt, no encoded image in the authoring snapshot.
use rw_material_system::project_textures::{ProjectTextureAsset,WorkspaceTextureSource,workspace_asset_from_png};
#[derive(serde::Serialize)]
#[serde(rename_all="camelCase")]
pub(crate) struct WorkspaceSceneMap{pub asset:ProjectTextureAsset,pub repeat_size_mm:[f64;2]}
fn output_entry<'a>(bytes:&'a [u8],reference:&WorkspaceTextureRef)->Result<(WorkspaceTextureSource,&'a [u8],[f64;2]),String>{
 let (m,base)=read_bundle(bytes,&reference.bundle_key)?;
 let e=m["outputs"].as_array().ok_or("PT_BUNDLE_INVALID")?.iter().find(|e|e["id"].as_str()==Some(reference.output.as_str())).ok_or("PT_OUTPUT_MISSING")?;
 let len=e["length"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;
 if len>80*1024*1024{return Err("PT_WORKSPACE_SOURCE_BUDGET".into());}
 let start=base+e["offset"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;
 let source=WorkspaceTextureSource{bundle_key:reference.bundle_key.clone(),output:reference.output.clone(),semantic:e["semantic"].as_str().ok_or("PT_BUNDLE_INVALID")?.into(),encoding:e["encoding"].as_str().ok_or("PT_BUNDLE_INVALID")?.into()};
 let repeat=[m["tileSizeMm"][0].as_f64().ok_or("PT_BUNDLE_INVALID")?,m["tileSizeMm"][1].as_f64().ok_or("PT_BUNDLE_INVALID")?];
 Ok((source,&bytes[start..start+len],repeat))
}
/// Exact source receipt for save/open, including unused shelf assets. Mapping
/// is binding-local and cannot influence the image identity.
#[cfg(test)]
pub(crate) fn verify_scene_asset(bytes:&[u8],source:&WorkspaceTextureSource)->Result<ProjectTextureAsset,String>{
 let reference=WorkspaceTextureRef{bundle_key:source.bundle_key.clone(),output:source.output.clone()};
 let (actual,png,_)=output_entry(bytes,&reference)?;
 if &actual!=source{return Err("PT_WORKSPACE_SOURCE_MISMATCH".into());}
 workspace_asset_from_png(png,&actual).map_err(|e|format!("{}: {}",e.code,e.message))
}
pub(crate) fn import_scene_map(bytes:&[u8],reference:&WorkspaceTextureRef,input:&str,channels:&str,existing_repeat:Option<[f64;2]>)->Result<WorkspaceSceneMap,String>{
 let (source,png,tile)=output_entry(bytes,reference)?;
 if !source.allows(input,channels){return Err("PT_SCENE_MAP_SEMANTIC: output or channel is not supported by this slot".into());}
 let repeat=existing_repeat.unwrap_or(tile);
 if !repeat.iter().all(|v|v.is_finite()&&(1.0..=10000.0).contains(v)){return Err("PT_SCENE_MAP_REPEAT: repeat must be 1..10000 mm".into());}
 let asset=workspace_asset_from_png(png,&source).map_err(|e|format!("{}: {}",e.code,e.message))?;
 Ok(WorkspaceSceneMap{asset,repeat_size_mm:repeat})
}
/// Main material authority only; accepts an exact local output, not arbitrary paths or PNGs.
#[tauri::command]
pub async fn rw_material_texture_import_workspace(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,reference:WorkspaceTextureRef,input:String,channels:String,existing_repeat:Option<[f64;2]>)->Result<WorkspaceSceneMap,String>{
 if window.label()!="main"{return Err("MATERIAL_TEXTURE_MAIN_REQUIRED".into());}
 if reference.output.is_empty()||reference.output.len()>128{return Err("PT_OUTPUT_MISSING".into());}
 let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{
  let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
  let manifest=crate::material_texture_storage::metadata(pilot,&reference.bundle_key)?;
  let compiler=crate::material_texture_storage::service(&app)?;
  let asset=crate::material_texture_storage::source_receipt(&manifest,&reference.bundle_key,&reference.output,&input,&channels)?;
  let b=crate::material_texture_storage::binding(&manifest,&reference.bundle_key,&reference.output,&input,&channels)?;
  let repeat=existing_repeat.unwrap_or(b.repeat_size_mm);
  if !repeat.iter().all(|v|v.is_finite()&&(1.0..=10000.0).contains(v)){return Err("PT_SCENE_MAP_REPEAT".into());}
  crate::material_texture_storage::ensure(pilot,&compiler,&manifest,&reference.bundle_key,&reference.output,&input,&channels,None,||false)?;
  Ok(WorkspaceSceneMap{asset,repeat_size_mm:repeat})
 }).await.map_err(|_|"MATERIAL_TEXTURE_WORKER_FAILED".to_owned())?
}

/// Select only explicitly typed PBR outputs; never infer a slot from an output name.
pub(crate) fn set_slots(bytes:&[u8],key:&str)->Result<(Vec<(String,String,String)>,Vec<String>),String>{
 let (m,_)=read_bundle(bytes,key)?;set_slots_manifest(&m)
}
pub(crate) fn set_slots_manifest(m:&serde_json::Value)->Result<(Vec<(String,String,String)>,Vec<String>),String>{
 if m["schema"]!="rw.pt.productionBundle/0.1"{return Err("PT_SET_PROCEDURAL_REQUIRED".into());}
 let mut slots=Vec::new();let mut skipped=Vec::new();let mut seen=std::collections::BTreeSet::new();
 for e in m["outputs"].as_array().ok_or("PT_BUNDLE_INVALID")?{
  let id=e["id"].as_str().ok_or("PT_BUNDLE_INVALID")?;
  let target=match e["semantic"].as_str(){Some("baseColor")=>Some(("base_color","rgb")),Some("metalness")=>Some(("base_metalness","r")),Some("roughness")=>Some(("specular_roughness","r")),Some("coat")=>Some(("coat_weight","r")),Some("normalTS")=>Some(("geometry_normal","rgb")),Some("emissionColor")=>Some(("emission_color","rgb")),_=>None};
  if let Some((input,channels))=target{if !seen.insert(input){return Err("PT_SET_AMBIGUOUS_SLOT".into());}slots.push((id.to_owned(),input.to_owned(),channels.to_owned()));}else{skipped.push(id.to_owned());}
 }
 if slots.is_empty(){return Err("PT_SET_NO_SUPPORTED_OUTPUTS".into());}Ok((slots,skipped))
}
#[tauri::command]
pub async fn rw_material_texture_import_set(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,key:String,existing_repeats:std::collections::BTreeMap<String,[f64;2]>)->Result<serde_json::Value,String>{
 if window.label()!="main"{return Err("MATERIAL_TEXTURE_MAIN_REQUIRED".into());}
 if existing_repeats.len()>6{return Err("PT_SET_REPEAT_INVALID".into());}
 let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{
  let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
  let (manifest,bytes)=crate::material_texture_storage::record(pilot,&key)?;
  let (slots,skipped)=set_slots(&bytes,&key)?;let mut maps=Vec::new();let compiler=crate::material_texture_storage::service(&app)?;
  for (output,input,channels) in slots{let reference=WorkspaceTextureRef{bundle_key:key.clone(),output};let map=import_scene_map(&bytes,&reference,&input,&channels,existing_repeats.get(&input).copied())?;
   crate::material_texture_storage::ensure(pilot,&compiler,&manifest,&key,&reference.output,&input,&channels,Some(&bytes),||false)?;
   maps.push(json!({"input":input,"channels":channels,"asset":map.asset,"repeatSizeMm":map.repeat_size_mm}));}
  Ok(json!({"bundleKey":key,"maps":maps,"skipped":skipped}))
 }).await.map_err(|_|"MATERIAL_TEXTURE_WORKER_FAILED".to_owned())?
}

/// Stage every followed receipt against one authenticated catalog snapshot. No
/// document write: main authority commits the returned complete set or none.
#[tauri::command]
pub async fn rw_material_texture_sync_library(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,drafts:rw_material_system::project_textures::ProjectTextureDrafts)->Result<rw_material_system::project_textures::ProjectTextureDrafts,String>{
 if window.label()!="main"{return Err("MATERIAL_TEXTURE_MAIN_REQUIRED".into());}
 if drafts.assets.len()>1024||drafts.scene_sets.len()>1024||drafts.bindings.len()>rw_material_system::generator_sources::MAX_CONNECTIONS{return Err("RW_TX_LIBRARY_FOLLOW_BUDGET".into());}
 let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{
  let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
  let (catalog,_)=crate::material_texture_library::load(pilot)?;let compiler=crate::material_texture_storage::service(&app)?;
  let mut next=drafts.clone();
  for asset in &mut next.assets{
   let Some(id)=asset.library_follow.clone() else{continue};
   let source=asset.workspace_source.clone().ok_or("RW_TX_LIBRARY_FOLLOW_SOURCE")?;
   if !catalog.owns_revision(&id,&source.bundle_key){return Err("RW_TX_LIBRARY_FOLLOW_MEMBERSHIP".into());}
   let Some(key)=catalog.active_key(&id) else{continue}; // unpublished: retain last exact receipt
   if key==source.bundle_key{continue;}
   let manifest=crate::material_texture_storage::metadata(pilot,key)?;
   let mut variants:std::collections::BTreeSet<(String,String)>=drafts.bindings.iter().filter(|b|b.asset_id==asset.id).map(|b|(b.input.clone(),b.channels.clone())).collect();
   if variants.is_empty(){for input in rw_kernel_gpu::compiled_material_packet::INPUTS{for ch in ["rgb","r","g","b","a"]{if source.allows(input,ch){variants.insert((input.into(),ch.into()));break;}}if !variants.is_empty(){break;}}}
   let mut candidate=None;
   for (input,channels) in variants{
    let mut receipt=crate::material_texture_storage::source_receipt(&manifest,key,&source.output,&input,&channels)?;
    let new_source=receipt.workspace_source.as_ref().ok_or("RW_TX_LIBRARY_FOLLOW_SOURCE")?;
    if new_source.semantic!=source.semantic||new_source.encoding!=source.encoding||receipt.descriptor.color_encoding!=asset.descriptor.color_encoding{return Err("RW_TX_LIBRARY_FOLLOW_INTERFACE".into());}
    crate::material_texture_storage::ensure(pilot,&compiler,&manifest,key,&source.output,&input,&channels,None,||false)?;
    receipt.id=asset.id.clone();receipt.library_follow=Some(id.clone());receipt.display_name=asset.display_name.clone();receipt.folder_id=asset.folder_id.clone();
    if candidate.as_ref().is_some_and(|a|a!=&receipt){return Err("RW_TX_LIBRARY_FOLLOW_RECEIPT".into());}candidate=Some(receipt);
   }
   *asset=candidate.ok_or("RW_TX_LIBRARY_FOLLOW_VARIANTS")?;
  }
  Ok(next)
 }).await.map_err(|_|"RW_TX_LIBRARY_FOLLOW_WORKER_FAILED".to_owned())?
}
