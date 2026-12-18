//! PT.3B.1: native-only production staging and one immutable managed-domain bundle.
//! Not a Pilot Resource registry entry, individual Image Resource or material binding.
use std::sync::{Mutex,atomic::Ordering};
use rw_texture_engine::{parse_builtin_preview,stage_builtin_production,StagedBuiltinSet};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use crate::{procedural_texture_preview::{editor,acquire_job},rw_pilot_session::PilotSessionState};

pub(crate) const LIMIT:usize=240*1024*1024;
struct ProductionStage {id:String,bytes:Vec<u8>,receipt:Value}
static STAGED:Mutex<Option<ProductionStage>>=Mutex::new(None);
pub(crate) fn hash(bytes:&[u8])->String{format!("sha256:{:x}",Sha256::digest(bytes))}

// u32 LE manifest length + manifest UTF-8 + contiguous encoded images.
// Exact recipe source and all generation inputs travel with the binary payload.
#[cfg(test)]
fn pack(set:StagedBuiltinSet,id:String)->Result<ProductionStage,String>{pack_named(set,id,None)}
fn valid_name(s:&str)->bool{!s.trim().is_empty()&&s.trim()==s&&s.chars().count()<=160&&!s.chars().any(char::is_control)}
fn pack_named(set:StagedBuiltinSet,id:String,name:Option<String>)->Result<ProductionStage,String>{
    if name.as_deref().is_some_and(|s|!valid_name(s)){return Err("PT_NAME_INVALID".into());}
    let r=set.request();
    let source=set.recipe_source().map_err(|e|e.to_string())?.to_owned();
    let raw=rw_texture_engine::pcs::parse_candidate_json(&source).map_err(|e|e.to_string())?;
    let closure=if raw["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA{if !raw["dependencies"].as_object().is_some_and(|d|d.is_empty()){return Err("PT_BUNDLE_INVALID".into());}Default::default()}else{let typed=rw_texture_engine::parse_recipe(&source).map_err(|e|e.to_string())?;rw_texture_engine::system_closure(&typed).map_err(|e|e.to_string())?};
    let mut inputs=json!({"recipeId":r.recipe_id,"recipeSource":source,"overrides":r.overrides,"seed":r.seed,"tileSizeMm":r.tile_size_mm});
    if !closure.is_empty(){inputs["compositeRevisions"]=json!(closure);}
    if let Some(meta)=rw_texture_engine::system_preset_meta(&r.recipe_id){inputs["systemPreset"]=meta;}
    pack_generated(set.into_draft(),inputs,id,name)
}
fn pack_generated(d:rw_texture_engine::EncodedDraft,inputs:Value,id:String,name:Option<String>)->Result<ProductionStage,String>{
    if name.as_deref().is_some_and(|s|!valid_name(s)){return Err("PT_NAME_INVALID".into());}
    let mut offset=0usize;let mut entries=Vec::new();
    for o in &d.outputs{
        entries.push(json!({"id":o.id,"semantic":o.semantic,"encoding":o.encoding,"sha256":o.sha256,"offset":offset,"length":o.png.len(),"channels":o.channels.iter().map(|c|json!({"min":c.min,"max":c.max,"clipped":c.clipped})).collect::<Vec<_>>() }));
        if let Some(range)=o.height_range{entries.last_mut().expect("entry")["heightRange"]=json!(range);}
        offset=offset.checked_add(o.png.len()).ok_or("PT_BUDGET")?;
    }
    let mut manifest=json!({"schema":"rw.pt.productionBundle/0.1","recipeId":inputs["recipeId"],"recipeSource":inputs["recipeSource"],"overrides":inputs["overrides"],"seed":inputs["seed"],"tileSizeMm":inputs["tileSizeMm"],"width":d.width,"height":d.height,"profile":d.profile,"identity":{"scheme":d.identity.scheme,"recipeSha256":d.identity.recipe_sha256,"generationSha256":d.identity.generation_sha256},"outputs":entries});
    if let Some(name)=name{manifest["name"]=json!(name);}
    for field in ["recipeRevisionKey","recipeRevisionName","instanceId","compositeRevisions","systemPreset"]{if let Some(value)=inputs.get(field){manifest[field]=value.clone();}}
    let meta=serde_json::to_vec(&manifest).map_err(|_|"PT_ENCODE")?;
    if meta.len()>1024*1024||offset+meta.len()+4>LIMIT{return Err("PT_BUDGET: production bundle exceeds 240 MiB".into());}
    let mut bytes=Vec::new();bytes.try_reserve_exact(offset+meta.len()+4).map_err(|_|"PT_BUDGET")?;
    bytes.extend_from_slice(&(meta.len() as u32).to_le_bytes());bytes.extend_from_slice(&meta);
    let width=d.width;let height=d.height;let count=d.outputs.len();let generation=d.identity.generation_sha256.clone();let recipe_id=inputs["recipeId"].as_str().ok_or("PT_SCHEMA")?.to_owned();
    for o in d.outputs{bytes.extend_from_slice(&o.png);}
    let content_hash=hash(&bytes);
    let path=format!("textures/production/{}.rwptset",&content_hash[7..]);
    let mut receipt=json!({"schema":"rw.pt.productionReceipt/0.1","stageId":id,"recipeId":recipe_id,"width":width,"height":height,"count":count,"generationSha256":generation,"contentHash":content_hash,"byteLength":bytes.len(),"path":path});
    for field in ["recipeRevisionKey","instanceId"]{if let Some(value)=inputs.get(field){receipt[field]=value.clone();}}
    Ok(ProductionStage{id,bytes,receipt})
}
/// Temporary full set for native preview; no production staging, Pilot write or material mutation.
pub(crate) fn pack_transient_graph(d:rw_texture_engine::EncodedDraft,inputs:Value)->Result<Vec<u8>,String>{
 let stage=pack_generated(d,inputs,"transient-graph-preview".into(),None)?;
 let key=hash(&stage.bytes)[7..].to_owned();read_bundle(&stage.bytes,&key)?;Ok(stage.bytes)
}
/// Admit an already native-generated graph set into the existing single staging slot.
pub(crate) fn stage_graph(d:rw_texture_engine::EncodedDraft,inputs:Value,id:String,name:String,profile_name:&str,cancelled:impl Fn()->bool)->Result<Value,String>{
    let profile=crate::material_texture_storage::parse_profile(profile_name)?;
    let mut stage=pack_generated(d,inputs,id,Some(name))?;
    let (key,bytes)=crate::material_texture_storage::configure_bundle(stage.bytes,profile,None,None)?;
    stage.bytes=bytes;stage.receipt["contentHash"]=json!(format!("sha256:{key}"));stage.receipt["path"]=json!(bundle_path(&key)?);stage.receipt["byteLength"]=json!(stage.bytes.len());stage.receipt["gpuProfile"]=json!(crate::material_workspace_compiled::profile_label(profile)?);
    read_bundle(&stage.bytes,&key)?;
    let mut slot=STAGED.lock().map_err(|_|"PT_WORKER_FAILED")?;
    if cancelled(){return Err("PT_CANCELLED".into());}
    if slot.is_some(){return Err("PT_STAGE_OCCUPIED".into());}let receipt=stage.receipt.clone();*slot=Some(stage);Ok(receipt)
}
pub(crate) fn ensure_stage_empty()->Result<(),String>{if STAGED.lock().map_err(|_|"PT_WORKER_FAILED")?.is_some(){return Err("PT_STAGE_OCCUPIED".into());}Ok(())}
#[tauri::command]
pub async fn rw_pt_production_bake(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,job_id:String,request_json:String,name:Option<String>,gpu_profile:Option<String>)->Result<Value,String>{
    editor(&window)?;
    if request_json.len()>32768{return Err("PT_BUDGET".into());}
    let request=parse_builtin_preview(&request_json).map_err(|e|e.to_string())?;
    rw_texture_engine::authoring_builtin_recipe_source(&request.recipe_id).map_err(|e|e.to_string())?;
    let (lease,cancelled)=acquire_job(job_id.clone())?;let client=if crate::rw_pilot_session::authenticated(){Some(session.production_connection()?)}else{None};
    tauri::async_runtime::spawn_blocking(move||{
        let _lease=lease;
        // Exactly one retained stage. Never replace an uncommitted set implicitly.
        ensure_stage_empty()?;
        let set=stage_builtin_production(&request,||cancelled.load(Ordering::Relaxed)).map_err(|e|e.to_string())?;
        let mut stage=pack_named(set,job_id,name)?;
        let profile=if let Some(client)=client{let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;crate::material_texture_storage::choose_profile(guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?,gpu_profile.as_deref())?}else{crate::material_texture_storage::parse_profile(gpu_profile.as_deref().filter(|v|*v!="DEFAULT").unwrap_or("HIGH"))?};
        let (key,bytes)=crate::material_texture_storage::configure_bundle(stage.bytes,profile,None,None)?;
        stage.bytes=bytes;stage.receipt["contentHash"]=json!(format!("sha256:{key}"));stage.receipt["path"]=json!(bundle_path(&key)?);stage.receipt["byteLength"]=json!(stage.bytes.len());stage.receipt["gpuProfile"]=json!(crate::material_workspace_compiled::profile_label(profile)?);
        let mut slot=STAGED.lock().map_err(|_|"PT_WORKER_FAILED")?;
        if cancelled.load(Ordering::Relaxed){return Err("PT_CANCELLED".into());}
        if slot.is_some(){return Err("PT_STAGE_OCCUPIED".into());}let receipt=stage.receipt.clone();*slot=Some(stage);Ok(receipt)
    }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())?
}
/// Recovery after a WebView reload. No bytes or mutable path are exposed.
#[tauri::command]
pub fn rw_pt_production_pending(window:tauri::WebviewWindow)->Result<Option<Value>,String>{
 editor(&window)?;Ok(STAGED.lock().map_err(|_|"PT_WORKER_FAILED")?.as_ref().map(|s|s.receipt.clone()))
}
#[tauri::command]
pub async fn rw_pt_production_discard(window:tauri::WebviewWindow,stage_id:String)->Result<(),String>{
    editor(&window)?;tauri::async_runtime::spawn_blocking(move||{let mut slot=STAGED.lock().map_err(|_|"PT_WORKER_FAILED")?;
    if slot.as_ref().is_some_and(|s|s.id==stage_id){*slot=None;}Ok(())}).await.map_err(|_|"PT_WORKER_FAILED".to_owned())?
}
#[tauri::command]
pub async fn rw_pt_production_save(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,PilotSessionState>,stage_id:String)->Result<Value,String>{
    editor(&window)?;let client=session.production_connection()?;
    let (lease,_)=acquire_job(format!("save-{stage_id}"))?;
    // Save is explicit and not cancellable once admitted. No JS bytes or path accepted.
    tauri::async_runtime::spawn_blocking(move||{
        let _lease=lease;
        let stage={let mut slot=STAGED.lock().map_err(|_|"PT_WORKER_FAILED")?;
            if !slot.as_ref().is_some_and(|s|s.id==stage_id){return Err("PT_STAGE_MISSING".into());}
            slot.take().ok_or("PT_STAGE_MISSING")?};
        let expected=stage.receipt["contentHash"].as_str().ok_or("PT_STAGE_INVALID")?;
        let key=expected.strip_prefix("sha256:").ok_or("PT_STAGE_INVALID")?;
        let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;
        let pilot=guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        // A source may disappear between Bake and Save. Check exact graph pins again
        // while holding the same Pilot connection as the commit.
        let (manifest,_)=read_bundle(&stage.bytes,key)?;
        crate::texture_graph::verify_bundle_dependencies(pilot,&manifest)?;
        let compiler=crate::material_texture_storage::service(&app)?;
        crate::material_texture_storage::commit_source(pilot,&compiler,key,&stage.bytes)?;
        let mut receipt=stage.receipt.clone();receipt["saved"]=json!(true);Ok(receipt)
    }).await.map_err(|_|"PT_SAVE_UNCERTAIN: worker failed".to_owned())?
}

/// Source import. Manifest describes original bytes, not a fake generated recipe.
pub(crate) fn pack_imported_png(png:&[u8],name:&str,input:&str,channels:&str)->Result<(String,Vec<u8>),String>{
    if !valid_name(name)||!(33..=80*1024*1024).contains(&png.len()){return Err("RW_TEXTURE_IMPORT_BUDGET_OR_NAME".into());}
    let width=u32::from_be_bytes(png[16..20].try_into().unwrap());let height=u32::from_be_bytes(png[20..24].try_into().unwrap());
    if !(1..=4096).contains(&width)||!(1..=4096).contains(&height){return Err("RW_TEXTURE_IMPORT_EXTENT".into());}
    let color=if matches!(input,"base_color"|"emission_color"){"srgb"}else{"data"};
    let t=rw_material_system::prepare::inspect_png(png,"image.png",color,512*1024*1024).map_err(|e|format!("{}: {}",e.code,e.message))?;
    let semantic=if color=="srgb"{"importColor"}else{"importData"};let encoding=format!("png{}.c{}",t.bit_depth,t.channels);
    if !rw_material_system::project_textures::imported_png_allows(semantic,&encoding,input,channels){return Err("RW_TEXTURE_IMPORT_CHANNEL".into());}
    let digest=hash(png);let m=json!({"schema":"rw.texture.importBundle/0.1","recipeId":"imported","name":name,"width":width,"height":height,"seed":0,"tileSizeMm":[100.0,100.0],"identity":{"generationSha256":&digest[7..]},"outputs":[{"id":"image","semantic":semantic,"encoding":encoding,"sha256":&digest[7..],"offset":0,"length":png.len()}]});
    let meta=serde_json::to_vec(&m).map_err(|_|"RW_TEXTURE_IMPORT_MANIFEST")?;
    let mut bytes=Vec::new();bytes.try_reserve_exact(4+meta.len()+png.len()).map_err(|_|"RW_TEXTURE_IMPORT_BUDGET")?;
    bytes.extend_from_slice(&(meta.len() as u32).to_le_bytes());bytes.extend_from_slice(&meta);bytes.extend_from_slice(png);
    let key=hash(&bytes)[7..].to_owned();read_bundle(&bytes,&key)?;Ok((key,bytes))
}
/// Imported image: normalized PNG is the existing compiler output; for non-PNG
/// formats preserve exact original bytes and independent original digest.
pub(crate) fn pack_imported_image(original:&[u8],format:&str,name:&str,input:&str,channels:&str)->Result<(String,Vec<u8>),String>{
    if format=="PNG"{return pack_imported_png(original,name,input,channels);}
    let png=crate::material_image_decoder::decode(original,format)?;
    let (key,packed)=pack_imported_png(&png,name,input,channels)?;let (mut m,base)=read_bundle(&packed,&key)?;
    m["original"]=json!({"format":format,"length":original.len(),"sha256":&hash(original)[7..],"offset":png.len()});
    let meta=serde_json::to_vec(&m).map_err(|_|"RW_TEXTURE_IMPORT_MANIFEST")?;
    let mut bytes=Vec::new();bytes.try_reserve_exact(4+meta.len()+png.len()+original.len()).map_err(|_|"RW_TEXTURE_IMPORT_BUDGET")?;
    bytes.extend_from_slice(&(meta.len() as u32).to_le_bytes());bytes.extend_from_slice(&meta);bytes.extend_from_slice(&packed[base..]);bytes.extend_from_slice(original);
    let key=hash(&bytes)[7..].to_owned();read_bundle(&bytes,&key)?;Ok((key,bytes))
}
pub(crate) fn original_format(m:&Value)->&str{m["original"]["format"].as_str().unwrap_or("PNG")}
pub(crate) fn valid_original_descriptor(m:&Value)->bool{
    m.get("original").is_none_or(|v|matches!(v["format"].as_str(),Some("JPEG"|"TGA"|"TIFF"))&&v["length"].as_u64().is_some_and(|n|(18..=80*1024*1024).contains(&n))&&v["sha256"].as_str().is_some_and(hex64)&&v["offset"]==m["outputs"][0]["length"])
}
pub(crate) fn original_digest(m:&Value)->Result<&str,String>{m["original"]["sha256"].as_str().or_else(||m["outputs"][0]["sha256"].as_str()).filter(|s|hex64(s)).ok_or("RW_TX_ORIGINAL_DIGEST".into())}
pub(crate) fn original_bytes<'a>(m:&Value,bytes:&'a [u8],base:usize)->Result<&'a [u8],String>{
    let len=m["outputs"][0]["length"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;
    let src=if m.get("original").is_some(){bytes.get(base+len..).ok_or("PT_BUNDLE_INVALID")?}else{bytes.get(base..base+len).ok_or("PT_BUNDLE_INVALID")?};
    if m.get("original").is_some()&&m["original"]["length"].as_u64()!=Some(src.len() as u64){return Err("RW_TX_ORIGINAL_LENGTH".into());}
    if &hash(src)[7..]!=original_digest(m)?{return Err("RW_TX_ORIGINAL_HASH".into());}Ok(src)
}
// PT.3B.2a: discover and reopen existing immutable bundles. This is an
// application-owned managed-domain reader, NOT a Pilot Resource Registry.
pub(crate) fn hex64(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn bundle_key(path:&str)->Option<&str>{let key=path.strip_prefix("textures/production/")?.strip_suffix(".rwptset")?;hex64(key).then_some(key)}
pub(crate) fn bundle_path(key:&str)->Result<String,String>{if !hex64(key){return Err("PT_BUNDLE_KEY_INVALID".into());}Ok(format!("textures/production/{key}.rwptset"))}
pub(crate) fn output_format(semantic:Option<&str>,encoding:Option<&str>)->Option<(u8,u8,usize)>{
    if let Some((_,channels,depth))=rw_material_system::project_textures::imported_png_format(semantic?,encoding?){
        return Some((depth,match channels{1=>0,2=>4,3=>2,4=>6,_=>return None},channels as usize));
    }
    Some(match (semantic,encoding){
            (Some("baseColor"|"emissionColor"|"color"),Some("srgb8.rgb"))=>(8,2,3),
            (Some("colorAlpha"),Some("srgb8.rgba"))=>(8,6,4),
            (Some("roughness"|"metalness"|"coat"|"mask"|"ao"|"height"|"data"),Some("data8.r"))=>(8,0,1),
            (Some("roughness"|"metalness"|"coat"|"mask"|"ao"|"height"|"data"),Some("data16.r"))=>(16,0,1),
            (Some("packedData"),Some("data8.rgb"))|(Some("normalTS"),Some("normal8.rgb"))=>(8,2,3),_=>return None})
}
pub(crate) fn read_bundle(bytes:&[u8],key:&str)->Result<(Value,usize),String>{
    let invalid=||"PT_BUNDLE_INVALID".to_owned();
    if !hex64(key)||bytes.len()<5||bytes.len()>LIMIT{return Err(invalid());}
    let n=u32::from_le_bytes(bytes[..4].try_into().map_err(|_|invalid())?) as usize;
    if n<2||n>1024*1024||4+n>=bytes.len(){return Err(invalid());}
    let base=4+n;
    let m:Value=serde_json::from_slice(&bytes[4..base]).map_err(|_|invalid())?;
    if m.get("compositeRevisions").is_some()&&m["schema"]!="rw.pt.productionBundle/0.1"{return Err(invalid());}
    let linked=m.get("externalPath").is_some();
    if linked&&(m["schema"]!="rw.texture.importBundle/0.1"||m["externalPath"].as_str().is_none_or(|p|!std::path::Path::new(p).is_absolute())){return Err(invalid());}
    if hash(if linked{&bytes[..base]}else{bytes})!=format!("sha256:{key}"){return Err(invalid());}
    crate::material_texture_storage::profile(&m)?;
    if m.get("name").is_some_and(|v|!v.as_str().is_some_and(valid_name)){return Err(invalid());}
    let width=m["width"].as_u64().filter(|v|(1..=4096).contains(v)).ok_or_else(invalid)?;
    let height=m["height"].as_u64().filter(|v|(1..=4096).contains(v)).ok_or_else(invalid)?;
    if m["schema"]=="rw.texture.importBundle/0.1" {
        // Single immutable original image, not a synthetic procedural recipe.
        let entries=m["outputs"].as_array().filter(|v|v.len()==1).ok_or_else(invalid)?;
        let e=&entries[0];let len=e["length"].as_u64().filter(|n|(33..=80*1024*1024).contains(n)).ok_or_else(invalid)? as usize;
        let png=bytes.get(base..base+len).ok_or_else(invalid)?;
        if !valid_original_descriptor(&m)|| (m.get("original").is_none()&&base+len!=bytes.len()){return Err(invalid());}
        if m.get("original").is_some(){original_bytes(&m,bytes,base)?;}
        let (depth,color,_)=output_format(e["semantic"].as_str(),e["encoding"].as_str()).ok_or_else(invalid)?;
        if m["recipeId"]!="imported"||!m["name"].as_str().is_some_and(valid_name)||m["tileSizeMm"]!=json!([100.0,100.0])||e["id"]!="image"||e["offset"]!=0||e["length"].as_u64()!=Some(png.len() as u64)||!(33..=80*1024*1024).contains(&png.len())||rw_material_system::project_textures::imported_png_format(e["semantic"].as_str().ok_or_else(invalid)?,e["encoding"].as_str().ok_or_else(invalid)?).is_none()||png[..8]!=[137,80,78,71,13,10,26,10]||png[8..16]!=[0,0,0,13,73,72,68,82]||png[16..20]!=(width as u32).to_be_bytes()||png[20..24]!=(height as u32).to_be_bytes()||png[24]!=depth||png[25]!=color||e["sha256"].as_str()!=Some(&hash(png)[7..])||m["identity"]["generationSha256"]!=e["sha256"]{return Err(invalid());}
        if let Some(edit)=m.get("editRecipe"){
            let valid_operations=match edit["schema"].as_str(){
                Some("rw.texture.imageEdit/1")=>serde_json::from_value::<rw_texture_engine::ImageOperation>(edit["operation"].clone()).is_ok(),
                Some("rw.texture.imageEdit/2")=>edit["operations"].as_array().is_some_and(|a|!a.is_empty()&&a.len()<=rw_texture_engine::MAX_IMAGE_OPERATIONS&&a.iter().all(|v|serde_json::from_value::<rw_texture_engine::ImageOperation>(v.clone()).is_ok())),
                _=>false,
            };
            if !valid_operations||!edit["parentKey"].as_str().is_some_and(hex64)||!edit["parentOutput"].as_str().is_some_and(|s|!s.is_empty()&&s.len()<=128)||edit["input"]!=m["importInput"]||edit["channels"]!=m["importChannels"]{return Err(invalid());}
        }
        if let Some(derived)=m.get("derivedRecipe"){
            let recipe:crate::material_texture_storage::TechnicalRecipe=serde_json::from_value(derived["recipe"].clone()).map_err(|_|invalid())?;
            let (input,channels)=recipe.target();if derived["schema"]!="rw.texture.derivedImage/1"||!recipe.validate()||recipe.width as u64!=width||recipe.height as u64!=height||m["importInput"]!=input||m["importChannels"]!=channels{return Err(invalid());}
        }
        return Ok((m,base));
    }
    if m["schema"]!="rw.pt.productionBundle/0.1"||m["profile"]!="rw.pt.cpu.production/1"||m["identity"]["scheme"]!="rw.pt.semantic.local/1"||!m["identity"]["recipeSha256"].as_str().is_some_and(hex64)||!m["identity"]["generationSha256"].as_str().is_some_and(hex64)||!m["overrides"].is_object()||!m["seed"].as_u64().is_some_and(|v|v<=u32::MAX as u64){return Err(invalid());}
    let tile=m["tileSizeMm"].as_array().filter(|a|a.len()==2).ok_or_else(invalid)?;
    if !tile.iter().all(|v|v.as_f64().is_some_and(|x|(0.1..=100000.).contains(&x))){return Err(invalid());}
    let recipe:Value=serde_json::from_str(m["recipeSource"].as_str().ok_or_else(invalid)?).map_err(|_|invalid())?;
    let pcs=recipe["schema"]==rw_texture_engine::pcs::RECIPE_CANDIDATE_SCHEMA;
    if (!pcs&&!matches!(recipe["schema"].as_str(),Some("rw.texture.recipe/0.2"|rw_texture_engine::AUTHORING_SCHEMA)))||recipe["id"]!=m["recipeId"]||!m["recipeId"].is_string(){return Err(invalid());}
    // PCS uses the existing record and instance envelope; exact embedded PCS closure is validated below. System pins remain separate.
    if pcs&&m.get("systemPreset").is_some(){return Err(invalid());}
    if ["recipeRevisionKey","recipeRevisionName","instanceId"].iter().any(|k|m.get(*k).is_some()){
        let revision=m["recipeRevisionKey"].as_str().ok_or_else(invalid)?;
        let record=json!({"schema":"rw.texture.recipeRevision/1","name":m["recipeRevisionName"],"recipe":recipe});
        crate::texture_recipe_catalog::validate_record(revision,&record)?;
        if !m["instanceId"].as_str().is_some_and(crate::texture_recipe_catalog::valid_instance_id){return Err(invalid());}
    }
    let id=m["recipeId"].as_str().ok_or_else(invalid)?;
    if id.starts_with("psl_")||m.get("systemPreset").is_some(){let meta=rw_texture_engine::system_preset_meta(id).ok_or_else(invalid)?;if m.get("systemPreset")!=Some(&meta)||m["recipeSource"].as_str()!=Some(rw_texture_engine::builtin_recipe_source(id).map_err(|e|e.to_string())?){return Err(invalid());}}
    let source=m["recipeSource"].as_str().ok_or_else(invalid)?;
    let overrides:std::collections::BTreeMap<String,Value>=serde_json::from_value(m["overrides"].clone()).map_err(|_|invalid())?;
    let expected=recipe["outputs"].as_array().ok_or_else(invalid)?;
    let typed_recipe=if pcs{None}else{Some(rw_texture_engine::parse_recipe(source).map_err(|_|invalid())?)};
    let pcs_plan=if pcs&&!crate::texture_graph::is_graph_id(id){
        if m.get("compositeRevisions").is_some()||m.get("recipeRevisionKey").is_some()||source!=rw_texture_engine::authoring_builtin_recipe_source(id).map_err(|e|e.to_string())?{return Err(invalid());}
        let output=expected.first().and_then(|o|o["id"].as_str()).ok_or_else(invalid)?;
        let request=parse_builtin_preview(&json!({"recipeId":id,"overrides":m["overrides"],"seed":m["seed"],"tileSizeMm":m["tileSizeMm"],"width":width,"height":height,"output":output}).to_string()).map_err(|e|e.to_string())?;
        Some(rw_texture_engine::prepare_builtin_production(&request).map_err(|e|e.to_string())?)
    }else if pcs{
        if width>1024||height>1024||!(1..=16).contains(&expected.len()){return Err(invalid());}
        let digest=hash(source.as_bytes());let uid=if let Some(key)=m["recipeRevisionKey"].as_str(){format!("workspace_recipe_revision_{key}")}else{format!("workspace_recipe_{}",&digest[7..])};let pin=json!({"scope":"SELF","resourceUid":uid,"acceptedRevision":1});
        let reference=serde_json::from_value(pin.clone()).map_err(|_|invalid())?;
        let instance=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":m["overrides"],"seed":m["seed"],"tileSizeMm":m["tileSizeMm"],"bake":{"width":width,"height":height,"profile":m["profile"],"outputs":expected.iter().map(|o|o["id"].clone()).collect::<Vec<_>>()}}).to_string()).map_err(|_|invalid())?;
        let revisions=crate::texture_composite_host::pcs_bundle_revisions(&m,&recipe)?;
        Some(crate::texture_graph::prepare_pcs_execution_with_revisions(source,&instance,&reference,&revisions)?)
    }else{None};
    let composite_ranges=match &typed_recipe{Some(r)=>crate::texture_composite_host::bundle_ranges(&m,&recipe,r)?,None=>None};
    let entries=m["outputs"].as_array().filter(|a|!a.is_empty()&&a.len()<=16&&a.len()==expected.len()).ok_or_else(invalid)?;
    let mut offset=0usize;let mut ids=std::collections::HashSet::new();
    for (e,decl) in entries.iter().zip(expected){
        let id=e["id"].as_str().filter(|s|!s.is_empty()&&s.len()<=128).ok_or_else(invalid)?;
        if !ids.insert(id)||e["id"]!=decl["id"]||e["semantic"]!=decl["semantic"]||e["encoding"]!=decl["encoding"]||e["offset"].as_u64()!=Some(offset as u64){return Err(invalid());}
        let len=e["length"].as_u64().filter(|v|(33..=80*1024*1024).contains(v)).ok_or_else(invalid)? as usize;
        let end=offset.checked_add(len).filter(|v|*v<=bytes.len()-base).ok_or_else(invalid)?;
        let png=&bytes[base+offset..base+end];
        let (depth,color,channels)=output_format(e["semantic"].as_str(),e["encoding"].as_str()).ok_or_else(invalid)?;
        if png[..8]!=[137,80,78,71,13,10,26,10]||png[8..16]!=[0,0,0,13,73,72,68,82]||png[16..20]!=(width as u32).to_be_bytes()||png[20..24]!=(height as u32).to_be_bytes()||png[24]!=depth||png[25]!=color||e["sha256"].as_str()!=Some(&hash(png)[7..]){return Err(invalid());}
        let expected_range=if let Some(plan)=&pcs_plan{plan.output_height_range(id)}else if let Some(ranges)=&composite_ranges{*ranges.get(id).ok_or_else(invalid)?}else{rw_texture_engine::recipe_height_range(typed_recipe.as_ref().ok_or_else(invalid)?,&overrides,id).map_err(|_|invalid())?};
        let declared_range:Option<rw_texture_engine::HeightRange>=match e.get("heightRange"){Some(v)=>Some(serde_json::from_value(v.clone()).map_err(|_|invalid())?),None=>None};
        if declared_range!=expected_range||rw_texture_engine::png_height_range(png).map_err(|_|invalid())?!=expected_range{return Err(invalid());}
        let ranges=e["channels"].as_array().filter(|a|a.len()==channels).ok_or_else(invalid)?;
        for c in ranges{let lo=c["min"].as_f64().ok_or_else(invalid)?;let hi=c["max"].as_f64().ok_or_else(invalid)?;if lo<0.||hi>1.||lo>hi||c["clipped"].as_u64()!=Some(0){return Err(invalid());}}
        offset=end;
    }
    if base+offset!=bytes.len(){return Err(invalid());}Ok((m,base))
}
#[tauri::command]
pub async fn rw_pt_production_list(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>)->Result<Vec<String>,String>{
    editor(&window)?;let client=session.production_connection()?;
    tauri::async_runtime::spawn_blocking(move||{
        let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;
        let pilot=guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let rows=pilot.list_files(Some("textures/production")).map_err(|e|e.to_string())?;
        let files=rows.as_array().ok_or("PT_BUNDLE_LIST_INVALID")?;
        let mut keys=Vec::new();for path in files{let path=path.as_str().ok_or("PT_BUNDLE_LIST_INVALID")?;if let Some(key)=bundle_key(path){keys.push(key.to_owned());}}
        keys.sort();keys.dedup();Ok(keys)
    }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())?
}
#[tauri::command]
pub async fn rw_pt_production_open(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,job_id:String,key:String,output:Option<String>)->Result<tauri::ipc::Response,String>{
    editor(&window)?;bundle_path(&key)?;let client=session.production_connection()?;let (lease,cancelled)=acquire_job(job_id)?;
    let result=tauri::async_runtime::spawn_blocking(move|| -> Result<Vec<u8>,String>{
        let _lease=lease;
        let bytes={let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;crate::material_texture_storage::fetch(pilot,&key)?};
        if cancelled.load(Ordering::Relaxed){return Err("PT_CANCELLED".to_owned());}
        let result=saved_image(&bytes,&key,output)?;
        if cancelled.load(Ordering::Relaxed){return Err("PT_CANCELLED".into());}Ok(result)
    }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())??;
    Ok(tauri::ipc::Response::new(result))
}

pub(crate) fn saved_image(bytes:&[u8],key:&str,output:Option<String>)->Result<Vec<u8>,String>{
        let (m,base)=read_bundle(bytes,key)?;let entries=m["outputs"].as_array().ok_or("PT_BUNDLE_INVALID")?;
        let entry=match output{Some(id)=>entries.iter().find(|e|e["id"].as_str()==Some(id.as_str())).ok_or("PT_OUTPUT_MISSING")?,None=>&entries[0]};
        let start=base+entry["offset"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;let end=start+entry["length"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;
        let receipt=json!({"schema":"rw.pt.savedImage/0.1","key":key,"recipeId":m["recipeId"],"name":display_name(&m),"width":m["width"],"height":m["height"],"seed":m["seed"],"tileSizeMm":m["tileSizeMm"],"identity":m["identity"],"outputs":entries,"selected":entry["id"],"byteLength":bytes.len()});
        let header=serde_json::to_vec(&receipt).map_err(|_|"PT_ENCODE")?;if header.len()>32768{return Err("PT_BUDGET".into());}
        let mut result=Vec::new();result.try_reserve_exact(4+header.len()+end-start).map_err(|_|"PT_BUDGET")?;result.extend_from_slice(&(header.len() as u32).to_le_bytes());result.extend_from_slice(&header);result.extend_from_slice(&bytes[start..end]);
        Ok(result)
}


pub(crate) fn display_name(m:&Value)->String{m["name"].as_str().unwrap_or_else(||m["recipeId"].as_str().unwrap_or("Texture set")).to_owned()}
#[cfg(test)]
fn catalog_row(bytes:&[u8],key:&str)->Result<Value,String>{
    let (m,_)=read_bundle(bytes,key)?;
    Ok(json!({"key":key,"name":display_name(&m),"recipeId":m["recipeId"],"width":m["width"],"height":m["height"],"tileSizeMm":m["tileSizeMm"],"outputs":m["outputs"]}))
}
/// Verify an explicit scene set before committing the authoring membership.
#[tauri::command]
pub async fn rw_material_texture_verify_set(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,key:String)->Result<(),String>{
 if window.label()!="main"{return Err("MATERIAL_TEXTURE_MAIN_REQUIRED".into());}let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;let (m,_)=crate::material_texture_storage::record(p,&key)?;if m["recipeId"]=="imported"{return Err("RW_TX_SCENE_SET_INVALID".into());}Ok(())}).await.map_err(|_|"PT_WORKER_FAILED".to_owned())?
}
/// Page of verified workspace bundles and internal Library membership. No Pilot Resource Registry.
#[tauri::command]
pub async fn rw_pt_workspace_catalog(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,PilotSessionState>,offset:usize,scope:Option<String>,folder:Option<String>,scene_keys:Option<Vec<String>>,search:Option<String>,filter_kind:Option<String>,show_archived:Option<bool>,unused_only:Option<bool>,used_keys:Option<Vec<String>>,sort_descending:Option<bool>)->Result<Value,String>{
    editor(&window)?;let client=session.production_connection()?;
    tauri::async_runtime::spawn_blocking(move||{
        let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;
        let pilot=guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let files=pilot.list_files(Some("textures/production")).map_err(|e|e.to_string())?;
        let mut keys:Vec<String>=files.as_array().ok_or("PT_BUNDLE_LIST_INVALID")?.iter().filter_map(|v|v.as_str().and_then(bundle_key).map(str::to_owned)).collect();keys.sort();keys.dedup();
        let (catalog,catalog_hash)=crate::material_texture_library::load(pilot)?;
        match scope.as_deref(){None|Some("ALL")=>{},Some("RECOVERY")=>keys.retain(|k|!catalog.published(k)),Some("SCENE")=>{let wanted=scene_keys.unwrap_or_default();if wanted.len()>1024||wanted.iter().any(|k|!hex64(k)){return Err("RW_TX_SCENE_SET_INVALID".into());}let wanted:std::collections::BTreeSet<_>=wanted.into_iter().collect();keys.retain(|k|wanted.contains(k));},Some("LIBRARY")=>keys.retain(|k|catalog.published(k)),_=>return Err("RW_TX_LIBRARY_SCOPE_INVALID".into())}
        if let Some(f)=folder.as_ref(){if !catalog.folders.contains_key(f){return Err("RW_TX_FOLDER_MISSING".into());}keys.retain(|k|catalog.entries.get(k).and_then(|e|e.folder.as_ref())==Some(f));}
        let query=search.unwrap_or_default().to_lowercase();let used:std::collections::BTreeSet<_>=used_keys.unwrap_or_default().into_iter().collect();let kind=filter_kind.as_deref().unwrap_or("ALL");if !matches!(kind,"ALL"|"COLOR"|"DATA"|"NORMAL"|"SET")||used.len()>1024||query.len()>1024{return Err("PT_CATALOG_QUERY_INVALID".into());}
        // Bounded metadata index; only the selected page reads compiled status / DDS metadata.
        let mut index=Vec::new();
        for key in &keys{let result=(||{let m=crate::material_texture_storage::metadata(pilot,key)?;let mut row=json!({"key":key,"name":display_name(&m),"recipeId":m["recipeId"],"width":m["width"],"height":m["height"],"tileSizeMm":m["tileSizeMm"],"outputs":m["outputs"],"importInput":m["importInput"]});apply_catalog_meta(pilot,key,&mut row)?;catalog.decorate(key,&mut row);Ok::<Value,String>(row)})();
            let name=result.as_ref().ok().and_then(|r|r["name"].as_str()).unwrap_or(key).to_lowercase();
            if unused_only.unwrap_or(false)&&used.contains(key){continue;}
            if let Ok(row)=&result{
                if !show_archived.unwrap_or(false)&&row["archived"]==true{continue;}
                let outputs=row["outputs"].as_array().ok_or("PT_BUNDLE_INVALID")?;
                let matches=match kind{"SET"=>outputs.len()>1,"COLOR"=>outputs.iter().any(|o|matches!(o["semantic"].as_str(),Some("baseColor"|"color"|"colorAlpha"|"importColor"|"emissionColor"))),"DATA"=>outputs.iter().any(|o|o["encoding"].as_str().is_some_and(|v|v.starts_with("data")||v.starts_with("normal"))||o["semantic"]=="importData"),"NORMAL"=>outputs.iter().any(|o|o["semantic"]=="normalTS"||o["semantic"]=="importData"),_=>true};if !matches{continue;}
            }
            if query.is_empty()||name.contains(&query)||key.contains(&query)||result.as_ref().ok().is_some_and(|r|format!("{} {}x{} {}",r["recipeId"],r["width"],r["height"],r["outputs"]).to_lowercase().contains(&query)){index.push((name,key.clone(),result));}}
        index.sort_by(|a,b|{let order=a.0.cmp(&b.0);let order=if sort_descending.unwrap_or(false){order.reverse()}else{order};order.then_with(||a.1.cmp(&b.1))});
        if offset>index.len(){return Err("PT_CATALOG_PAGE_INVALID".into());}
        let total=index.len();let end=offset.saturating_add(12).min(total);let mut rows=Vec::new();let mut errors=Vec::new();
        let compiler=crate::material_texture_storage::service(&app)?;
        for (_,key,result) in index.into_iter().skip(offset).take(12){let result=result.and_then(|mut row|{let m=crate::material_texture_storage::metadata(pilot,&key)?;let info=crate::material_texture_storage::info(pilot,&compiler,&m,&key)?;for (k,v) in info.as_object().ok_or("RW_TX_INFO_INVALID")?{row[k]=v.clone();}Ok(row)});match result{Ok(row)=>rows.push(row),Err(e)=>errors.push(json!({"key":key,"error":e}))}}
        Ok(json!({"rows":rows,"errors":errors,"offset":offset,"total":total,"next":if end<total{Some(end)}else{None},"catalog":catalog,"catalogHash":catalog_hash}))
    }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())?
}
/// Inspect full-resolution stage before Save, without publishing or writing.
#[tauri::command]
pub async fn rw_pt_production_inspect(window:tauri::WebviewWindow,stage_id:String,output:Option<String>)->Result<tauri::ipc::Response,String>{
    editor(&window)?;let (lease,_)=acquire_job(format!("inspect-{stage_id}"))?;
    let bytes=tauri::async_runtime::spawn_blocking(move||{
        let _lease=lease;let slot=STAGED.lock().map_err(|_|"PT_WORKER_FAILED")?;
        let stage=slot.as_ref().filter(|s|s.id==stage_id).ok_or("PT_STAGE_MISSING")?;
        let key=stage.receipt["contentHash"].as_str().and_then(|v|v.strip_prefix("sha256:")).ok_or("PT_STAGE_INVALID")?;
        saved_image(&stage.bytes,key,output)
    }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())??;
    Ok(tauri::ipc::Response::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tx_authoring_named_bundle_and_legacy_catalog(){
        let request=parse_builtin_preview(r#"{"recipeId":"checker","overrides":{},"seed":0,"tileSizeMm":[100,100],"width":16,"height":16,"output":"baseColor"}"#).unwrap();
        let named=pack_named(stage_builtin_production(&request,||false).unwrap(),"named".into(),Some("Checker A".into())).unwrap();
        let old=pack(stage_builtin_production(&request,||false).unwrap(),"old".into()).unwrap();
        let h=hash(&named.bytes);let row=catalog_row(&named.bytes,&h[7..]).unwrap();assert_eq!(row["name"],"Checker A");assert_eq!(row["outputs"].as_array().unwrap().len(),2);
        let reference=crate::material_workspace_texture::WorkspaceTextureRef{bundle_key:h[7..].to_owned(),output:"baseColor".into()};
        let (binding,provider)=crate::material_workspace_texture::resolve(&named.bytes,&reference).unwrap();
        let lease=rw_material_system::resources::resolve_texture_lease(&binding.reference,&provider,24*1024*1024).unwrap();assert_eq!(lease.metadata().width,16);assert_eq!(lease.entry_sha256(),&binding.png_sha256[7..]);
        assert!(crate::material_workspace_texture::resolve(&old.bytes,&reference).is_err());
        let wrong=crate::material_workspace_texture::WorkspaceTextureRef{output:"mask".into(),..reference};assert!(crate::material_workspace_texture::resolve(&named.bytes,&wrong).is_err());
        let h=hash(&old.bytes);assert_eq!(catalog_row(&old.bytes,&h[7..]).unwrap()["name"],"checker");assert!(!valid_name(" "));assert!(!valid_name("bad\nname"));
    }
    #[test]
    fn pcs_generator_editor_system_foundation_bundle_roundtrip(){
        let request=parse_builtin_preview(r#"{"recipeId":"lesson_e01","overrides":{},"seed":0,"tileSizeMm":[100,80],"width":64,"height":64,"output":"mask"}"#).unwrap();
        let stage=pack_named(stage_builtin_production(&request,||false).unwrap(),"fixture-pcs".into(),Some("Stripe".into())).unwrap();
        let (mut manifest,base)=read_bundle(&stage.bytes,&hash(&stage.bytes)[7..]).unwrap();
        let source=rw_texture_engine::authoring_builtin_recipe_source("lesson_e01").unwrap();
        assert_eq!(manifest["recipeSource"],source);
        assert!(manifest.get("compositeRevisions").is_none());
        manifest["recipeSource"]=json!(format!("{source} "));
        let meta=serde_json::to_vec(&manifest).unwrap();let mut bad=(meta.len() as u32).to_le_bytes().to_vec();bad.extend_from_slice(&meta);bad.extend_from_slice(&stage.bytes[base..]);
        assert!(read_bundle(&bad,&hash(&bad)[7..]).is_err());
    }
    #[test]
    fn physical_height_manifest_roundtrip_and_tamper(){
        let req=parse_builtin_preview(r#"{"recipeId":"custom_signed_rim","overrides":{},"seed":0,"tileSizeMm":[100,60],"width":32,"height":32,"output":"height"}"#).unwrap();
        let stage=pack(stage_builtin_production(&req,||false).unwrap(),"fixture-height".into()).unwrap();
        let key=&hash(&stage.bytes)[7..];let (mut m,base)=read_bundle(&stage.bytes,key).unwrap();
        let e=m["outputs"].as_array().unwrap().iter().find(|e|e["id"]=="height").unwrap();assert_eq!(e["heightRange"],json!({"minMm":-4.0,"maxMm":4.0}));
        let e=m["outputs"].as_array_mut().unwrap().iter_mut().find(|e|e["id"]=="height").unwrap();e["heightRange"]["maxMm"]=json!(5);
        let meta=serde_json::to_vec(&m).unwrap();let mut bad=(meta.len() as u32).to_le_bytes().to_vec();bad.extend_from_slice(&meta);bad.extend_from_slice(&stage.bytes[base..]);assert!(read_bundle(&bad,&hash(&bad)[7..]).is_err());
    }
    #[test]
    fn tx_authoring_workspace_scene_assignment_exact_png_and_mapping(){
        let request=parse_builtin_preview(r#"{"recipeId":"checker","overrides":{},"seed":0,"tileSizeMm":[100,50],"width":16,"height":16,"output":"baseColor"}"#).unwrap();
        let stage=pack_named(stage_builtin_production(&request,||false).unwrap(),"assign".into(),Some("Scene checker".into())).unwrap();
        let h=hash(&stage.bytes);let key=&h[7..];let reference=crate::material_workspace_texture::WorkspaceTextureRef{bundle_key:key.into(),output:"baseColor".into()};
        let (m,_)=read_bundle(&stage.bytes,key).unwrap();let e=m["outputs"].as_array().unwrap().iter().find(|e|e["id"]=="baseColor").unwrap();
        let a=crate::material_workspace_texture::import_scene_map(&stage.bytes,&reference,"base_color","rgb",None).unwrap();
        assert_eq!(a.asset.image_sha256,e["sha256"].as_str().unwrap());assert_eq!(a.asset.descriptor.width,16);assert_eq!(a.repeat_size_mm,[100.,50.]);
        let b=crate::material_workspace_texture::import_scene_map(&stage.bytes,&reference,"base_color","rgb",Some([55.,75.])).unwrap();assert_eq!(a.asset,b.asset);assert_eq!(b.repeat_size_mm,[55.,75.]);
        for (input,ch) in [("geometry_normal","rgb"),("base_color","r"),("specular_roughness","r")]{assert!(crate::material_workspace_texture::import_scene_map(&stage.bytes,&reference,input,ch,None).is_err());}
        assert!(crate::material_workspace_texture::import_scene_map(&stage.bytes,&reference,"base_color","rgb",Some([0.,75.])).is_err());
        let wrong=crate::material_workspace_texture::WorkspaceTextureRef{output:"mask".into(),..reference.clone()};assert!(crate::material_workspace_texture::import_scene_map(&stage.bytes,&wrong,"base_color","rgb",None).is_err());
        let mut corrupt=stage.bytes.clone();let last=corrupt.len()-1;corrupt[last]^=1;assert!(crate::material_workspace_texture::import_scene_map(&corrupt,&reference,"base_color","rgb",None).is_err());
    }
    #[test]
    fn package_is_complete_and_independent_of_viewed_output(){
        let mut request=parse_builtin_preview(r#"{"recipeId":"checker","overrides":{},"seed":0,"tileSizeMm":[100,100],"width":16,"height":16,"output":"mask"}"#).unwrap();
        let a=pack(stage_builtin_production(&request,||false).unwrap(),"first".into()).unwrap();
        request.output="baseColor".into();
        let b=pack(stage_builtin_production(&request,||false).unwrap(),"second".into()).unwrap();
        assert_eq!(a.bytes,b.bytes);assert_eq!(a.receipt["contentHash"],b.receipt["contentHash"]);
        let n=u32::from_le_bytes(a.bytes[..4].try_into().unwrap()) as usize;
        let m:Value=serde_json::from_slice(&a.bytes[4..4+n]).unwrap();
        assert_eq!(m["schema"],"rw.pt.productionBundle/0.1");assert_eq!(m["outputs"].as_array().unwrap().len(),2);
        let mut total=0usize;
        for entry in m["outputs"].as_array().unwrap(){let len=entry["length"].as_u64().unwrap() as usize;assert_eq!(entry["offset"].as_u64().unwrap(),total as u64);assert_eq!(hash(&a.bytes[4+n+total..4+n+total+len]),format!("sha256:{}",entry["sha256"].as_str().unwrap()));total+=len;}
        assert_eq!(4+n+total,a.bytes.len());
        let key=a.receipt["contentHash"].as_str().unwrap().strip_prefix("sha256:").unwrap();
        assert!(read_bundle(&a.bytes,key).is_ok());let uid=format!("res_pt_{}",key);let rp=crate::procedural_texture_registry::package(&uid,&a.bytes).unwrap();let (reopened,reopened_key)=crate::procedural_texture_registry::unpack(&rp,&uid).unwrap();assert_eq!(reopened,a.bytes.as_slice());assert_eq!(reopened_key,key);let mut malformed=rp.clone();malformed.push(0);assert!(crate::procedural_texture_registry::unpack(&malformed,&uid).is_err());assert!(bundle_path("../escape").is_err());assert_eq!(bundle_key(a.receipt["path"].as_str().unwrap()),Some(key));
        let mut broken=a.bytes.clone();let last=broken.len()-1;broken[last]^=1;assert!(read_bundle(&broken,key).is_err());let bad_hash=hash(&broken);assert!(read_bundle(&broken,&bad_hash[7..]).is_err());
    }
}

#[cfg(test)]
mod graph_production_tests {
 use super::*;
 #[test]
 fn full_graph_bundle_preserves_multiple_output_ids_and_exact_recipe(){
  let raw=json!({"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","tile":{"defaultSizeMm":[100,100],"boundary":"wrap"},"parameters":[],"dependencies":{},"nodes":[{"id":"constant","op":"field.constant.float@1","inputs":{"value":{"value":0.5}}}],"outputs":[{"id":"rough","semantic":"roughness","encoding":"data8.r","source":{"node":"constant","port":"out"}},{"id":"height","semantic":"height","encoding":"data16.r","source":{"node":"constant","port":"out"}}]});
  let source=raw.to_string();let recipe=rw_texture_engine::parse_recipe(&source).unwrap();
  let pin=json!({"scope":"SELF","resourceUid":"workspace_recipe_fixture","acceptedRevision":1});let reference=serde_json::from_value(pin.clone()).unwrap();
  let instance=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":0,"tileSizeMm":[100,100],"bake":{"width":16,"height":16,"profile":"rw.pt.cpu.production/1","outputs":["rough","height"]}}).to_string()).unwrap();
  let plan=rw_texture_engine::prepare(&recipe,&instance,&reference).unwrap();let generated=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::Reject,||false).unwrap();rw_texture_engine::validate_generated_payload(&plan,&generated).unwrap();
  let inputs=json!({"recipeId":raw["id"],"recipeSource":source,"overrides":{},"seed":0,"tileSizeMm":[100,100]});
  let staged=pack_generated(generated,inputs,"fixture".into(),Some("Graph fixture".into())).unwrap();let key=staged.receipt["contentHash"].as_str().unwrap().strip_prefix("sha256:").unwrap();let (m,_)=read_bundle(&staged.bytes,key).unwrap();assert_eq!(m["recipeSource"],source);assert_eq!(m["outputs"][0]["id"],"rough");assert_eq!(m["outputs"][1]["id"],"height");
  let (slots,skipped)=crate::material_workspace_texture::set_slots(&staged.bytes,key).unwrap();assert_eq!(slots.len(),1);assert_eq!(slots[0].0,"rough");assert_eq!(skipped,vec!["height".to_owned()]);
 }
 #[test]
 fn composite_bundle_roundtrip_preserves_physical_range_and_exact_closure(){
  let mut child:Value=serde_json::from_str(include_str!("../../engine/rw_texture_engine/resources/recipes/raised_beveled_panel.json")).unwrap();child["id"]=json!("graph_bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");child.as_object_mut().unwrap().remove("presentation");
  let record=json!({"schema":"rw.texture.recipeRevision/1","name":"Raised panel","recipe":child});let child_key=crate::texture_recipe_catalog::record_key(&record).unwrap();let revision=rw_texture_engine::ResolvedRecipeRevision::from_record(&child_key,&record.to_string()).unwrap();
  let raw=json!({"schema":"rw.texture.recipe/0.2","domain":"texture2d","id":"graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","tile":{"defaultSizeMm":[100,60],"boundary":"clamp"},"parameters":[],"dependencies":{"child":{"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{child_key}"),"acceptedRevision":1}}},"nodes":[{"id":"panel","op":"recipe.call@1","inputs":{"recipe":{"dependency":"child"},"p.depth":{"value":2},"p.bevel":{"value":3}}}],"outputs":[{"id":"height","semantic":"height","encoding":"data16.r","source":{"node":"panel","port":"height"}},{"id":"normal","semantic":"normalTS","encoding":"normal8.rgb","source":{"node":"panel","port":"normalTS"}}]});
  let recipe=rw_texture_engine::parse_recipe(&raw.to_string()).unwrap();let pin=json!({"scope":"SELF","resourceUid":"workspace_recipe_fixture","acceptedRevision":1});let reference=serde_json::from_value(pin.clone()).unwrap();let instance=rw_texture_engine::parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":0,"tileSizeMm":[100,60],"bake":{"width":32,"height":32,"profile":"rw.pt.cpu.production/1","outputs":["height","normal"]}}).to_string()).unwrap();
  let plan=rw_texture_engine::prepare_with_recipes(&recipe,&instance,&reference,&[revision]).unwrap();let generated=rw_texture_engine::generate_encoded(&plan,rw_texture_engine::ClippingPolicy::Reject,||false).unwrap();let records=serde_json::Map::from_iter([(child_key.clone(),record)]);let stage=pack_generated(generated,json!({"recipeId":raw["id"],"recipeSource":raw.to_string(),"overrides":{},"seed":0,"tileSizeMm":[100,60],"compositeRevisions":records}),"fixture".into(),None).unwrap();let key=hash(&stage.bytes);let(m,base)=read_bundle(&stage.bytes,&key[7..]).unwrap();assert_eq!(m["outputs"][0]["heightRange"],json!({"minMm":0.0,"maxMm":4.0}));assert!(m["compositeRevisions"].get(&child_key).is_some());
  let reject=|m:Value|{let meta=serde_json::to_vec(&m).unwrap();let mut bytes=(meta.len() as u32).to_le_bytes().to_vec();bytes.extend_from_slice(&meta);bytes.extend_from_slice(&stage.bytes[base..]);assert!(read_bundle(&bytes,&hash(&bytes)[7..]).is_err());};
  let mut bad=m.clone();bad.as_object_mut().unwrap().remove("compositeRevisions");reject(bad);let mut bad=m.clone();bad["compositeRevisions"][&child_key]["name"]=json!("Tampered");reject(bad);let mut bad=m.clone();bad["outputs"][0]["heightRange"]["maxMm"]=json!(8);reject(bad);let mut bad=m;bad["identity"]["recipeSha256"]=json!("0".repeat(64));reject(bad);
 }
 #[test]
 fn baked_recipe_pins_are_detected_without_a_graph_catalog(){
  let key="a".repeat(64);let source=json!({"id":"graph_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","dependencies":{"source":{"kind":"IMAGE","ref":{"scope":"SELF","resourceUid":format!("workspace_image_{key}_image"),"acceptedRevision":1}}}});
  let m=json!({"recipeId":source["id"],"recipeSource":source.to_string()});assert!(crate::texture_graph::bundle_uses_source(&m,&key).unwrap());assert!(!crate::texture_graph::bundle_uses_source(&m,&"b".repeat(64)).unwrap());
  assert!(crate::texture_graph::bundle_uses_source(&json!({"recipeId":source["id"],"recipeSource":"malformed"}),&key).is_err());
 }
}

#[cfg(test)]
#[path="procedural_texture_production/reference_tests.rs"]
mod reference_tests;

/// Reopen an exact saved procedural recipe, without rewriting the bundle.
#[tauri::command]
pub async fn rw_pt_edit_generator(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,key:String)->Result<Value,String>{
 editor(&window)?;let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{
  let bytes={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;crate::material_workspace_persistence::fetch_bundle(pilot,&key)?};
  let (m,_)=read_bundle(&bytes,&key)?;
  if m["schema"]!="rw.pt.productionBundle/0.1"{return Err("PT_SET_PROCEDURAL_REQUIRED".into());}
  let id=m["recipeId"].as_str().ok_or("PT_BUNDLE_INVALID")?;
  if crate::texture_graph::is_graph_id(id){
   let mut recipe:Value=serde_json::from_str(m["recipeSource"].as_str().ok_or("PT_BUNDLE_INVALID")?).map_err(|_|"PT_BUNDLE_INVALID")?;
   crate::texture_graph::require_pcs_authoring_recipe(&recipe)?; // read_bundle has already admitted the exact plan
   // Reopen the effective baked instance as an independent graph copy.
   let overrides=m["overrides"].as_object().ok_or("PT_BUNDLE_INVALID")?;
   for param in recipe["parameters"].as_array_mut().ok_or("PT_BUNDLE_INVALID")? {if let Some(v)=param["id"].as_str().and_then(|id|overrides.get(id)){param["default"]=v.clone();}}
   if recipe["dependencies"].as_object().is_some_and(|d|d.values().any(|v|v["ref"]["resourceUid"].as_str().is_some_and(|s|s.starts_with("workspace_recipe_revision_"))))&&!crate::texture_composite_host::same_tile(&recipe["tile"],&json!({"defaultSizeMm":m["tileSizeMm"],"boundary":recipe["tile"]["boundary"]})){return Err("RW_TG_COMPOSITE_REOPEN_TILE_MISMATCH: use exact recipe instance".into());}
   recipe["tile"]["defaultSizeMm"]=m["tileSizeMm"].clone();
   return Ok(json!({"kind":"textureGraph","recipe":recipe,"name":display_name(&m),"settings":{"width":m["width"],"height":m["height"],"seed":m["seed"]}}));
  }
  if m["recipeSource"].as_str()!=Some(rw_texture_engine::authoring_builtin_recipe_source(id).map_err(|e|e.to_string())?){return Err("PT_RECIPE_REVISION_UNAVAILABLE".into());}
  let request=json!({"recipeId":id,"overrides":m["overrides"],"seed":m["seed"],"tileSizeMm":m["tileSizeMm"],"width":m["width"],"height":m["height"],"output":m["outputs"][0]["id"]});
  let parsed=parse_builtin_preview(&request.to_string()).map_err(|e|e.to_string())?;
  rw_texture_engine::prepare_builtin_production(&parsed).map_err(|e|e.to_string())?;
  Ok(json!({"key":key,"name":display_name(&m),"request":request,"gpuProfile":crate::material_workspace_compiled::profile_label(crate::material_texture_storage::profile(&m)?)?}))
 }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())?
}
/// Temporary generator preview bundle; never written to workspace or scene.
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn transient_preview_bundle(request_json:&str,cache_dir:Option<&std::path::Path>)->Result<Vec<u8>,String>{
 if request_json.len()>32768{return Err("PT_BUDGET".into());}
 let request=parse_builtin_preview(request_json).map_err(|e|e.to_string())?;
 let source=rw_texture_engine::authoring_builtin_recipe_source(&request.recipe_id).map_err(|e|e.to_string())?;
 if request.width.max(request.height)>1024{return Err("PT_PREVIEW_BUDGET".into());}
 let (_lease,cancelled)=acquire_job("pbr-generator-preview".into()).map_err(|e|if e=="PT_BUSY"{"RW08_MP_SCHEDULER_DEFERRED".into()}else{e})?;
 let cancel=||cancelled.load(Ordering::Relaxed);
 rw_texture_engine::prepare_builtin_preview_set(&request).map_err(|e|e.to_string())?;
 let plan=rw_texture_engine::prepare_builtin_production(&request).map_err(|e|e.to_string())?;
 crate::preview_disk_cache::get_or_build(cache_dir,crate::preview_disk_cache::Kind::Pbr,"builtin",&hash(source.as_bytes()),&plan,&cancel,|b|crate::preview_disk_cache::valid_bundle(b,&request,&plan,source),||{
  let set=stage_builtin_production(&request,&cancel).map_err(|e|e.to_string())?;Ok(pack_named(set,"transient-preview".into(),None)?.bytes)
 })
}

fn catalog_meta_path(key:&str)->Result<String,String>{bundle_path(key)?;Ok(format!("textures/catalog/{key}.json"))}
fn read_catalog_meta(pilot:&mut rw_pilot_client::PilotClient,key:&str)->Result<Option<(Value,String)>,String>{
 let path=catalog_meta_path(key)?;
 match pilot.get_file(&path){
  Ok((meta,bytes))=>{if bytes.len()>4096{return Err("PT_CATALOG_META_INVALID".into());}let digest=hash(&bytes);if meta["contentHash"]!=digest{return Err("PT_CATALOG_META_INVALID".into());}let v:Value=serde_json::from_slice(&bytes).map_err(|_|"PT_CATALOG_META_INVALID")?;if v.as_object().map_or(0,|o|o.len())!=4||v["schema"]!="rw.texture.catalogPresentation/0.1"||v["key"]!=key||!v["name"].as_str().is_some_and(valid_name)||!v["archived"].is_boolean(){return Err("PT_CATALOG_META_INVALID".into());}Ok(Some((v,digest)))},
  Err(rw_pilot_client::PilotClientError::HostRpc{code,..}) if code=="FILE_NOT_FOUND"=>Ok(None),
  Err(e)=>Err(e.to_string())
 }
}
pub(crate) fn apply_catalog_meta(pilot:&mut rw_pilot_client::PilotClient,key:&str,row:&mut Value)->Result<(),String>{
 row["archived"]=json!(false);row["presentationHash"]=Value::Null;
 if let Some((m,digest))=read_catalog_meta(pilot,key)?{row["name"]=m["name"].clone();row["archived"]=m["archived"].clone();row["presentationHash"]=json!(digest);}
 Ok(())
}
/// Display-only rename/archive, exact metadata CAS; never changes source identity.
#[tauri::command]
pub async fn rw_pt_catalog_presentation(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,key:String,name:String,archived:bool,expected_hash:Option<String>)->Result<Value,String>{
 editor(&window)?;if !valid_name(&name){return Err("PT_NAME_INVALID".into());}let path=catalog_meta_path(&key)?;let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{
  let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
  let (m,_)=crate::material_texture_storage::record(pilot,&key)?;
  let current=read_catalog_meta(pilot,&key)?;if current.as_ref().map(|(_,h)|h.as_str())!=expected_hash.as_deref(){return Err("PT_CATALOG_META_CONFLICT".into());}
  let value=json!({"schema":"rw.texture.catalogPresentation/0.1","key":key,"name":name,"archived":archived});
  let payload=serde_json::to_vec(&value).map_err(|_|"PT_ENCODE")?;let digest=hash(&payload);
  if current.as_ref().is_none_or(|(_,h)|h!=&digest){let ack=pilot.put_file(&path,&payload,expected_hash.as_deref()).map_err(|e|format!("PT_CATALOG_META_SAVE_UNCERTAIN: {e}"))?;if ack["contentHash"]!=digest||ack["path"]!=path||ack["byteLength"].as_u64()!=Some(payload.len() as u64){return Err("PT_CATALOG_META_SAVE_UNCERTAIN".into());}}
  let (actual,actual_hash)=read_catalog_meta(pilot,&key)?.ok_or("PT_CATALOG_META_SAVE_UNCERTAIN")?;if actual!=value||actual_hash!=digest{return Err("PT_CATALOG_META_SAVE_UNCERTAIN".into());}
  Ok(json!({"key":key,"name":actual["name"],"archived":archived,"presentationHash":digest,"recipeId":m["recipeId"]}))
 }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())?
}
