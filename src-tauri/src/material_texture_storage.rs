//! T3 project-owned compiled artifacts. Source ownership and GPU profile are independent.
//! Project IO uses the authenticated domain client. Existing external files are read-only;
//! explicit Make External may create a new file, never overwrite or delete one.
use crate::{material_workspace_compiled::{profile_label,settings_for_profile,BUDGET},material_workspace_texture::{WorkspaceTextureRef,resolve_for_slot},procedural_texture_production::{bundle_path,hash,hex64,read_bundle,original_format,original_bytes,original_digest,valid_original_descriptor,pack_imported_image}};
use rw_kernel_gpu::{compiled_material_packet::INPUTS,compiled_texture::{CompiledTextureArtifact,QualityProfile},compiled_texture_dds::{decode_dds,encode_dds},typed_texture::TextureFormat};
use rw_material_system::{project_textures::{ProjectTextureAsset,WorkspaceTextureSource},revision_binding::RevisionTextureBinding};
use rw_texture_compiler::{CompileOutput,CacheStatus,TextureCompilerService};
use rw_pilot_client::{PilotClient,PilotClientError};
use serde_json::{json,Value};
use std::{io::{Read,Write},path::Path,sync::{Arc,Mutex,OnceLock},time::Instant};
use tauri::Manager;

// Single authenticated project per process. Immutable metadata and validated DDS
// receipts are bounded; external originals are never cached here.
static MANIFESTS:OnceLock<Mutex<std::collections::BTreeMap<String,Value>>>=OnceLock::new();
static VALIDATED:OnceLock<Mutex<std::collections::BTreeSet<(String,[u8;32])>>>=OnceLock::new();
fn manifests()->&'static Mutex<std::collections::BTreeMap<String,Value>>{MANIFESTS.get_or_init(Default::default)}
fn validated()->&'static Mutex<std::collections::BTreeSet<(String,[u8;32])>>{VALIDATED.get_or_init(Default::default)}
fn remember_manifest(key:&str,m:&Value){if let Ok(mut c)=manifests().lock(){if c.len()>=512{c.clear();}c.insert(key.into(),m.clone());}}
fn remember_dds(key:&str,id:[u8;32]){if let Ok(mut c)=validated().lock(){if c.len()>=512{c.clear();}c.insert((key.into(),id));}}
fn forget(key:&str){if let Ok(mut c)=manifests().lock(){c.remove(key);}if let Ok(mut c)=validated().lock(){c.retain(|(k,_)|k!=key);}}

const SETTINGS:&str="textures/settings.json";
const MAX_SOURCE:usize=80*1024*1024;
fn missing(e:&PilotClientError)->bool{matches!(e,PilotClientError::HostRpc{code,..} if code=="FILE_NOT_FOUND")}
pub(crate) fn service(app:&tauri::AppHandle)->Result<Arc<TextureCompilerService>,String>{
    let root=app.path().app_local_data_dir().map_err(|e|e.to_string())?.join("compiled_texture_cas").join("v1");
    crate::material_published_preview::service(&root)
}
pub(crate) fn read_verified(p:&mut PilotClient,path:&str,max:usize)->Result<Option<(String,Vec<u8>)>,String>{
    match p.get_file(path){
        Ok((m,b))=>{let h=hash(&b);if b.len()>max||m["contentHash"]!=h{return Err(format!("RW_TX_PROJECT_FILE_INVALID: {path}"));}Ok(Some((h,b)))},
        Err(e) if missing(&e)=>Ok(None),Err(e)=>Err(e.to_string())
    }
}
pub(crate) fn write_verified(p:&mut PilotClient,path:&str,bytes:&[u8],expected:Option<&str>)->Result<(),String>{
    let digest=hash(bytes);let ack=p.put_file(path,bytes,expected).map_err(|e|e.to_string())?;
    if ack["path"]!=path||ack["contentHash"]!=digest||ack["byteLength"].as_u64()!=Some(bytes.len() as u64){return Err(format!("RW_TX_PROJECT_WRITE_UNCERTAIN: {path}"));}
    let (h,b)=read_verified(p,path,bytes.len())?.ok_or("RW_TX_PROJECT_READBACK_MISSING")?;
    if h!=digest||b!=bytes{return Err("RW_TX_PROJECT_READBACK_MISMATCH".into());}Ok(())
}
fn immutable(p:&mut PilotClient,path:&str,bytes:&[u8])->Result<(),String>{
    if let Some((_,old))=read_verified(p,path,bytes.len())?{if old!=bytes{return Err("RW_TX_PROJECT_IMMUTABLE_CONFLICT".into());}return Ok(());}
    write_verified(p,path,bytes,None)
}
pub(crate) fn parse_profile(v:&str)->Result<QualityProfile,String>{match v{"HIGH"=>Ok(QualityProfile::High),"BALANCED"=>Ok(QualityProfile::Balanced),_=>Err("RW_TX_QUALITY_PROFILE_INVALID".into())}}
pub(crate) fn profile(m:&Value)->Result<QualityProfile,String>{match m.get("gpuProfile"){None=>Ok(QualityProfile::High),Some(v)=>parse_profile(v.as_str().ok_or("RW_TX_QUALITY_PROFILE_INVALID")?)}}
fn settings(p:&mut PilotClient)->Result<(QualityProfile,Option<String>),String>{
    match read_verified(p,SETTINGS,4096)?{None=>Ok((QualityProfile::High,None)),Some((h,b))=>{let v:Value=serde_json::from_slice(&b).map_err(|_|"RW_TX_SETTINGS_INVALID")?;if v["schema"]!="rw.texture.projectSettings/1"||v.as_object().map_or(0,|o|o.len())!=2{return Err("RW_TX_SETTINGS_INVALID".into());}Ok((parse_profile(v["defaultProfile"].as_str().ok_or("RW_TX_SETTINGS_INVALID")?)?,Some(h)))}}
}
pub(crate) fn choose_profile(p:&mut PilotClient,requested:Option<&str>)->Result<QualityProfile,String>{match requested{None|Some("DEFAULT")=>{let (value,_)=settings(p)?;Ok(value)},Some(s)=>parse_profile(s)}}
#[tauri::command]
pub async fn rw_texture_project_settings(window:tauri::WebviewWindow,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,default_profile:Option<String>)->Result<Value,String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;
    tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let (old,expected)=settings(p)?;let next=match default_profile{Some(v)=>parse_profile(&v)?,None=>old};
        let v=json!({"schema":"rw.texture.projectSettings/1","defaultProfile":profile_label(next)?});
        if next!=old||expected.is_none(){write_verified(p,SETTINGS,&serde_json::to_vec(&v).map_err(|_|"RW_TX_SETTINGS_INVALID")?,expected.as_deref())?;}Ok(v)
    }).await.map_err(|_|"RW_TX_SETTINGS_WORKER")?
}
fn manifest(bytes:&[u8])->Result<(Value,usize),String>{
    if bytes.len()<4{return Err("PT_BUNDLE_INVALID".into());}let n=u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
    if !(2..=1024*1024).contains(&n)||4+n>bytes.len(){return Err("PT_BUNDLE_INVALID".into());}
    Ok((serde_json::from_slice(&bytes[4..4+n]).map_err(|_|"PT_BUNDLE_INVALID")?,4+n))
}
fn header(m:&Value)->Result<Vec<u8>,String>{let b=serde_json::to_vec(m).map_err(|_|"PT_BUNDLE_INVALID")?;if b.len()>1024*1024{return Err("PT_BUNDLE_INVALID".into());}let mut out=(b.len() as u32).to_le_bytes().to_vec();out.extend_from_slice(&b);Ok(out)}
/// Profile belongs to a saved revision. LINKED stores only the immutable manifest,
/// whose hash covers absolute path, exact PNG digest and interpretation.
pub(crate) fn configure_bundle(bytes:Vec<u8>,p:QualityProfile,path:Option<&Path>,slot:Option<(&str,&str)>)->Result<(String,Vec<u8>),String>{
    let (mut m,base)=manifest(&bytes)?;m["gpuProfile"]=json!(profile_label(p)?);
    if let Some(path)=path{m["externalPath"]=json!(path.to_str().ok_or("RW_TX_LINK_PATH_INVALID")?);}
    if let Some((input,channels))=slot{m["importInput"]=json!(input);m["importChannels"]=json!(channels);}
    let mut out=header(&m)?;let header_len=out.len();out.extend_from_slice(&bytes[base..]);
    let key=hash(if path.is_some(){&out[..header_len]}else{&out})[7..].to_owned();read_bundle(&out,&key)?;Ok((key,out))
}
fn linked(m:&Value)->bool{m.get("externalPath").is_some()}
pub(crate) fn read_external(path:&Path)->Result<Vec<u8>,String>{
    if !path.is_absolute(){return Err("RW_TX_LINK_ABSOLUTE_PATH_REQUIRED".into());}
    let f=std::fs::File::open(path).map_err(|e|format!("RW_TX_LINK_SOURCE_UNAVAILABLE: {e}"))?;
    let meta=f.metadata().map_err(|e|e.to_string())?;
    if !meta.is_file()||meta.len()>MAX_SOURCE as u64||meta.len()<18{return Err("RW_TX_LINK_SOURCE_BUDGET".into());}
    let mut b=Vec::new();f.take(MAX_SOURCE as u64+1).read_to_end(&mut b).map_err(|e|e.to_string())?;
    if b.len() as u64!=meta.len()||b.len()>MAX_SOURCE{return Err("RW_TX_LINK_SOURCE_CHANGED".into());}Ok(b)
}
/// For a linked source, the persisted record has no image bytes. Rendering can
/// validate and read the compiled representation without opening the external path.
pub(crate) fn record(p:&mut PilotClient,key:&str)->Result<(Value,Vec<u8>),String>{
    let (h,b)=read_verified(p,&bundle_path(key)?,crate::procedural_texture_production::LIMIT)?.ok_or("PT_BUNDLE_MISSING")?;
    if h!=format!("sha256:{key}"){return Err("PT_BUNDLE_INVALID".into());}
    let (m,base)=manifest(&b)?;
    if linked(&m){
        if base!=b.len()||!valid_original_descriptor(&m)||m["schema"]!="rw.texture.importBundle/0.1"||m["recipeId"]!="imported"||!m["externalPath"].as_str().is_some_and(|s|Path::new(s).is_absolute())||m["outputs"].as_array().is_none_or(|a|a.len()!=1)||m["outputs"][0]["id"]!="image"||m["outputs"][0]["offset"]!=0||m["outputs"][0]["length"].as_u64().is_none_or(|n|n<33||n>MAX_SOURCE as u64)||!m["outputs"][0]["sha256"].as_str().is_some_and(hex64)||m["identity"]["generationSha256"]!=m["outputs"][0]["sha256"]{return Err("RW_TX_LINK_RECORD_INVALID".into());}
        profile(&m)?;binding(&m,key,"image",m["importInput"].as_str().ok_or("RW_TX_LINK_RECORD_INVALID")?,m["importChannels"].as_str().ok_or("RW_TX_LINK_RECORD_INVALID")?)?;
    }else{read_bundle(&b,key)?;crate::texture_composite_host::verify_managed_snapshot(p,&m)?;}
    remember_manifest(key,&m);Ok((m,b))
}
pub(crate) fn metadata(p:&mut PilotClient,key:&str)->Result<Value,String>{
    if let Some(m)=manifests().lock().map_err(|_|"RW_TX_METADATA_LOCK")?.get(key).cloned(){if m.get("compositeRevisions").is_none(){return Ok(m);}}
    let (m,_)=record(p,key)?;Ok(m)
}
pub(crate) fn materialize(m:&Value,mut record:Vec<u8>,key:&str)->Result<Vec<u8>,String>{
    if linked(m){let p=Path::new(m["externalPath"].as_str().ok_or("RW_TX_LINK_RECORD_INVALID")?);let b=read_external(p)?;if &hash(&b)[7..]!=original_digest(m)?{return Err("RW_TX_LINK_SOURCE_CHANGED: explicitly import a new revision".into());}
        if m.get("original").is_some(){let png=crate::material_image_decoder::decode(&b,original_format(m))?;record.extend_from_slice(&png);}record.extend_from_slice(&b);}
    read_bundle(&record,key)?;Ok(record)
}
pub(crate) fn fetch(p:&mut PilotClient,key:&str)->Result<Vec<u8>,String>{let (m,b)=record(p,key)?;materialize(&m,b,key)}
fn entry<'a>(m:&'a Value,output:&str)->Result<&'a Value,String>{m["outputs"].as_array().and_then(|a|a.iter().find(|e|e["id"].as_str()==Some(output))).ok_or("PT_OUTPUT_MISSING".into())}
pub(crate) fn binding(m:&Value,key:&str,output:&str,input:&str,channels:&str)->Result<RevisionTextureBinding,String>{
    if !hex64(key){return Err("PT_BUNDLE_KEY_INVALID".into());}let e=entry(m,output)?;let digest=e["sha256"].as_str().filter(|s|hex64(s)).ok_or("PT_BUNDLE_INVALID")?;
    let token=hash(format!("{key}:{output}").as_bytes());
    let b:RevisionTextureBinding=serde_json::from_value(json!({"contract":"rw.material.textureReference/0.1","reference":{"scope":"SELF","resourceUid":format!("workspace_tex_{}",&token[7..]),"acceptedRevision":1},"contentHash":format!("sha256:{key}"),"pngSha256":format!("sha256:{digest}"),"input":input,"semantic":e["semantic"],"encoding":e["encoding"],"channels":channels,"width":m["width"],"height":m["height"],"repeatSizeMm":m["tileSizeMm"]})).map_err(|e|e.to_string())?;
    b.descriptor().map_err(|e|e.message)?;Ok(b)
}
pub(crate) fn source_receipt(m:&Value,key:&str,output:&str,input:&str,channels:&str)->Result<ProjectTextureAsset,String>{
    let b=binding(m,key,output,input,channels)?;let mut descriptor=b.descriptor().map_err(|e|e.message)?;descriptor.image_entry="image.png".into();
    let source=WorkspaceTextureSource{bundle_key:key.into(),output:output.into(),semantic:b.semantic,encoding:b.encoding};
    Ok(ProjectTextureAsset{id:source.asset_id().map_err(|e|e.message)?,image_sha256:b.png_sha256[7..].into(),descriptor,data_base64:None,workspace_source:Some(source),library_follow:None,display_name:None,folder_id:None})
}
/// Enumerate native PBR roles; non-renderable outputs (Height/Mask) remain source-only.
pub(crate) fn canonical_slots(m:&Value)->Result<Vec<(String,String,String)>,String>{
    let mut out=Vec::new();for e in m["outputs"].as_array().ok_or("PT_BUNDLE_INVALID")?{
        // 16-bit generic fields remain exact source images, not implicit 8-bit PBR maps.
        if e["encoding"]=="data16.r"&&matches!(e["semantic"].as_str(),Some("data"|"height"|"mask"|"ao")){continue;}
        let target=match e["semantic"].as_str(){Some("importColor")=>Some(("base_color","rgb")),Some("importData")=>Some(("specular_roughness","r")),Some("baseColor"|"color"|"colorAlpha")=>Some(("base_color","rgb")),Some("metalness")=>Some(("base_metalness","r")),Some("roughness"|"data"|"packedData")=>Some(("specular_roughness","r")),Some("coat")=>Some(("coat_weight","r")),Some("normalTS")=>Some(("geometry_normal","rgb")),Some("emissionColor")=>Some(("emission_color","rgb")),_=>None};
        if let Some((input,channels))=target{let input=m["importInput"].as_str().unwrap_or(input);let channels=m["importChannels"].as_str().unwrap_or(channels);out.push((e["id"].as_str().ok_or("PT_BUNDLE_INVALID")?.into(),input.into(),channels.into()));}
    }Ok(out)
}
fn format_name(f:TextureFormat)->&'static str{match f{TextureFormat::Bc4Unorm=>"BC4_UNORM",TextureFormat::Bc5Unorm=>"BC5_UNORM",TextureFormat::Bc7Srgb=>"BC7_SRGB",TextureFormat::R8Unorm=>"R8_UNORM",TextureFormat::Rgba8Srgb=>"RGBA8_SRGB",TextureFormat::Rgba8Unorm=>"RGBA8_UNORM",_=>"OTHER"}}
fn paths(key:&str,compile_key:&[u8;32])->(String,String){let id=compile_key.iter().map(|b|format!("{b:02x}")).collect::<String>();let prefix=format!("textures/compiled/{key}/{id}");(format!("{prefix}.dds"),format!("{prefix}.json"))}
fn request(service:&TextureCompilerService,m:&Value,key:&str,output:&str,input:&str,channels:&str)->Result<(RevisionTextureBinding,rw_texture_compiler::CompileSettings,rw_kernel_gpu::compiled_texture::CompileRequest),String>{
    let b=binding(m,key,output,input,channels)?;let slot=INPUTS.iter().position(|&i|i==input).ok_or("RW_TX_MATERIAL_SLOT")?;let s=settings_for_profile(slot,channels,profile(m)?)?;
    if s.profile==QualityProfile::Balanced&&(b.width%4!=0||b.height%4!=0){return Err("RW_TX_BALANCED_BC_EXTENT: select HIGH or use dimensions divisible by 4".into());}
    let req=service.request_for_descriptor(&b.descriptor().map_err(|e|e.message)?,&b.png_sha256[7..],&b.content_hash,s).map_err(|e|format!("RW_TX_REQUEST: {e:?}"))?;Ok((b,s,req))
}
fn load(p:&mut PilotClient,service:&TextureCompilerService,key:&str,r:&rw_kernel_gpu::compiled_texture::CompileRequest)->Result<Option<CompiledTextureArtifact>,String>{
    let id=r.compile_key().map_err(str::to_owned)?;let (dds,meta)=paths(key,&id);let Some((_,sidecar))=read_verified(p,&meta,32*1024)? else{return Ok(None)};
    if validated().lock().map_err(|_|"RW_TX_METADATA_LOCK")?.contains(&(key.to_owned(),id)){
        if let Some(a)=service.lookup_artifact(r).map_err(|e|format!("RW_TX_CAS:{e:?}"))?{
            if encode_dds(&a).map_err(str::to_owned)?.sidecar_json==sidecar{return Ok(Some(a));}
        }
    }
    let (_,bytes)=read_verified(p,&dds,96*1024*1024+148)?.ok_or("RW_TX_PROJECT_DDS_MISSING")?;
    let a=decode_dds(r.clone(),bytes,&sidecar,BUDGET.image.carrier).map_err(str::to_owned)?;
    service.remember_artifact(&a).map_err(|e|format!("RW_TX_CAS:{e:?}"))?;remember_dds(key,id);Ok(Some(a))
}
fn persist(p:&mut PilotClient,key:&str,a:&CompiledTextureArtifact)->Result<(),String>{
    let (dds,meta)=paths(key,&a.descriptor().compile_key);let v=encode_dds(a).map_err(str::to_owned)?;
    let mut bytes=v.header.to_vec();bytes.extend_from_slice(v.payload);immutable(p,&dds,&bytes)?;drop(bytes);
    // Sidecar is the commit marker; no incomplete pair is reported as compiled.
    immutable(p,&meta,&v.sidecar_json)?;remember_dds(key,a.descriptor().compile_key);Ok(())
}
pub(crate) fn ensure(p:&mut PilotClient,service:&TextureCompilerService,m:&Value,key:&str,output:&str,input:&str,channels:&str,full:Option<&[u8]>,mut cancel:impl FnMut()->bool)->Result<CompileOutput,String>{
    let start=Instant::now();let (b,s,r)=request(service,m,key,output,input,channels)?;if cancel(){return Err("RW_TX_MATERIAL_CANCELLED".into());}
    if let Some(artifact)=load(p,service,key,&r)?{return Ok(CompileOutput{artifact,status:CacheStatus::Hit,waited:false,elapsed:start.elapsed()});}
    let owned;let bytes=if let Some(v)=full{v}else{owned=fetch(p,key)?;&owned};
    let (actual,provider)=resolve_for_slot(bytes,&WorkspaceTextureRef{bundle_key:key.into(),output:output.into()},input,channels,MAX_SOURCE)?;
    if actual!=b{return Err("RW_TX_PROJECT_SOURCE_MISMATCH".into());}
    let out=service.compile(&provider,&b.reference,s,None,&mut cancel).map_err(|e|format!("RW_TX_MATERIAL_COMPILE:{e:?}"))?;
    if out.artifact.request()!=&r{return Err("RW_TX_PROJECT_REQUEST_MISMATCH".into());}persist(p,key,&out.artifact)?;Ok(out)
}
/// Compile before making the source visible in the catalog. Failed writes may
/// leave orphan derived artifacts, never a successful source receipt.
pub(crate) fn commit_source(p:&mut PilotClient,service:&TextureCompilerService,key:&str,bytes:&[u8])->Result<(),String>{
    let (m,base)=read_bundle(bytes,key)?;
    for (output,input,channels) in canonical_slots(&m)?{ensure(p,service,&m,key,&output,&input,&channels,Some(bytes),||false)?;}
    immutable(p,&bundle_path(key)?,if linked(&m){&bytes[..base]}else{bytes})?;remember_manifest(key,&m);Ok(())
}
/// One selected-file path for either ownership. Exact original digest is required.
#[tauri::command]
pub async fn rw_texture_import_selected(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,path:String,input:String,channels:String,gpu_profile:Option<String>,expected_sha256:String,embedded:bool)->Result<Value,String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;let (lease,_)=crate::procedural_texture_preview::acquire_job("texture-link".into())?;
    tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let path=Path::new(path.trim());let png=read_external(path)?;
        if hash(&png)!=expected_sha256{return Err("RW_TX_LINK_SOURCE_CHANGED: choose the file again".into());}
        let name=path.file_name().and_then(|n|n.to_str()).ok_or("RW_TX_LINK_PATH_INVALID")?;
        let (_,bytes)=pack_imported_image(&png,crate::material_image_decoder::format_for(name)?,name,&input,&channels)?;drop(png);
        let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let profile=choose_profile(p,gpu_profile.as_deref())?;let (key,bytes)=configure_bundle(bytes,profile,if embedded{None}else{Some(path)},Some((&input,&channels)))?;
        let compiler=service(&app)?;commit_source(p,&compiler,&key,&bytes)?;Ok(json!({"bundleKey":key,"output":"image"}))
    }).await.map_err(|_|"RW_TX_LINK_WORKER_FAILED")?
}
/// Catalog metadata is based on actual persisted sidecars, not requested profile alone.
/// DDS is independently validated on load; no claim of GPU residency here.
pub(crate) fn info(p:&mut PilotClient,service:&TextureCompilerService,m:&Value,key:&str)->Result<Value,String>{
    let canonical=canonical_slots(m)?;let mut candidates=canonical.clone();
    let prefix=format!("textures/compiled/{key}");let files=p.list_files(Some(&prefix)).map_err(|e|e.to_string())?;
    let files=files.as_array().ok_or("RW_TX_PROJECT_LIST_INVALID")?;
    // Include actual additional channel/slot variants created by assignment.
    for e in m["outputs"].as_array().ok_or("PT_BUNDLE_INVALID")?{
        let output=e["id"].as_str().ok_or("PT_BUNDLE_INVALID")?;
        for input in INPUTS{for channels in ["rgb","r","g","b","a"]{
            let item=(output.to_owned(),input.to_owned(),channels.to_owned());if candidates.contains(&item){continue;}
            if let Ok((_,_,r))=request(service,m,key,output,input,channels){let (_,meta)=paths(key,&r.compile_key().map_err(str::to_owned)?);if files.iter().any(|f|f.as_str()==Some(meta.as_str())){candidates.push(item);}}
        }}
    }
    let mut maps=Vec::new();for (output,input,channels) in candidates{
        let (_,_,r)=request(service,m,key,&output,&input,&channels)?;let (dds,meta)=paths(key,&r.compile_key().map_err(str::to_owned)?);
        let value=match read_verified(p,&meta,32*1024)?{Some((_,b))=>{let s:Value=serde_json::from_slice(&b).map_err(|_|"RW_TX_PROJECT_SIDECAR_INVALID")?;let id=r.compile_key().map_err(str::to_owned)?.iter().map(|b|format!("{b:02x}")).collect::<String>();if s["compileKey"]!=id||s["format"]!=r.format as u32{return Err("RW_TX_PROJECT_SIDECAR_INVALID".into());}
            if !files.iter().any(|f|f.as_str()==Some(dds.as_str())){json!({"output":output,"input":input,"channels":channels,"status":"DDS MISSING"})}else{json!({"output":output,"input":input,"channels":channels,"status":"COMPILED","format":format_name(r.format),"compressed":r.format.block_extent()>1,"payloadBytes":s["payloadBytes"],"mipCount":s["mips"].as_array().map_or(0,|a|a.len()),"path":dds})}},None=>json!({"output":output,"input":input,"channels":channels,"status":"NOT COMPILED"})};maps.push(value);
    }
    Ok(json!({"storage":if linked(m){"LINKED"}else{"EMBEDDED"},"externalPath":m.get("externalPath"),"editRecipe":m.get("editRecipe"),"derivedRecipe":m.get("derivedRecipe"),"profile":profile_label(profile(m)?)?,"compiled":maps,"sourceFormat":original_format(m),"sourceBytes":m["original"]["length"].as_u64().unwrap_or(m["outputs"].as_array().ok_or("PT_BUNDLE_INVALID")?.iter().filter_map(|e|e["length"].as_u64()).sum::<u64>())}))
}
#[tauri::command]
pub async fn rw_texture_source_info(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,key:String)->Result<Value,String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;
    tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;let m=metadata(p,&key)?;let compiler=service(&app)?;let mut result=info(p,&compiler,&m,&key)?;let (catalog,_)=crate::material_texture_library::load(p)?;result["name"]=json!(crate::procedural_texture_production::display_name(&m));result["width"]=m["width"].clone();result["height"]=m["height"].clone();crate::procedural_texture_production::apply_catalog_meta(p,&key,&mut result)?;catalog.decorate(&key,&mut result);
        if let Some(edit)=m.get("editRecipe"){
            let parent=(||->Result<ProjectTextureAsset,String>{let k=edit["parentKey"].as_str().ok_or("RW_TX_EDIT_PARENT")?;let out=edit["parentOutput"].as_str().ok_or("RW_TX_EDIT_PARENT")?;let input=edit["input"].as_str().ok_or("RW_TX_EDIT_PARENT")?;let channels=edit["channels"].as_str().ok_or("RW_TX_EDIT_PARENT")?;let parent=metadata(p,k)?;source_receipt(&parent,k,out,input,channels)})();
            match parent{Ok(receipt)=>{result["editParent"]=serde_json::to_value(receipt).map_err(|e|e.to_string())?;},Err(e)=>{result["editParentError"]=json!(e);}}
        }Ok(result)}).await.map_err(|_|"RW_TX_INFO_WORKER_FAILED")?
}
/// Main authority must first check live scene and History. Host additionally
/// checks saved document. Only authenticated PROJECT paths are deletable.
#[tauri::command]
pub async fn rw_texture_delete_source(window:tauri::WebviewWindow,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,key:String,storage:String)->Result<(),String>{
    if window.label()!="main"{return Err("MATERIAL_TEXTURE_MAIN_REQUIRED".into());}let client=session.production_connection()?;let (lease,_)=crate::procedural_texture_preview::acquire_job("texture-delete".into())?;
    tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        crate::material_texture_library::protect_delete(p,&key)?;crate::texture_graph::protect_graph_source(p,&key)?;let (m,_)=record(p,&key)?;if storage!=(if linked(&m){"LINKED"}else{"EMBEDDED"}){return Err("RW_TX_DELETE_OWNERSHIP_MISMATCH".into());}
        if let Some((_,b))=read_verified(p,"document.json",16*1024*1024)?{let v:Value=serde_json::from_slice(&b).map_err(|_|"PILOT_DOCUMENT_INVALID_JSON")?;if v["appearance"]["textureDrafts"]["assets"].as_array().is_some_and(|a|a.iter().any(|e|e["workspaceSource"]["bundleKey"]==key))||v["appearance"]["textureDrafts"]["sceneSets"].as_array().is_some_and(|a|a.iter().any(|e|e.as_str()==Some(key.as_str()))){return Err("RW_TX_DELETE_SAVED_DOCUMENT_REFERENCE: save the scene first".into());}}
        // An edited image carries an exact parent reference, independent of the scene.
        let sources=p.list_files(Some("textures/production")).map_err(|e|e.to_string())?;
        for path in sources.as_array().ok_or("RW_TX_PROJECT_LIST_INVALID")?{if let Some(other)=path.as_str().and_then(|v|v.strip_prefix("textures/production/")).and_then(|v|v.strip_suffix(".rwptset")).filter(|v|hex64(v)&&*v!=key){let other_meta=metadata(p,other)?;if crate::texture_graph::bundle_uses_source(&other_meta,&key)?{return Err("RW_TX_DELETE_GRAPH_BAKE_REFERENCE".into());}if other_meta["editRecipe"]["parentKey"]==key||other_meta["derivedRecipe"]["recipe"]["lanes"].as_array().is_some_and(|a|a.iter().any(|l|l["key"]==key)){return Err("RW_TX_DELETE_EDIT_PARENT".into());}}}
        let prefix=format!("textures/compiled/{key}/");let rows=p.list_files(Some(prefix.trim_end_matches('/'))).map_err(|e|e.to_string())?;
        for path in rows.as_array().ok_or("RW_TX_DELETE_LIST_INVALID")?{let path=path.as_str().filter(|s|s.starts_with(&prefix)).ok_or("RW_TX_DELETE_LIST_INVALID")?;if let Some((h,_))=read_verified(p,path,96*1024*1024+148)?{p.delete_file(path,&h).map_err(|e|e.to_string())?;}}
        let cat=format!("textures/catalog/{key}.json");if let Some((h,_))=read_verified(p,&cat,4096)?{p.delete_file(&cat,&h).map_err(|e|e.to_string())?;}
        let path=bundle_path(&key)?;p.delete_file(&path,&format!("sha256:{key}")).map_err(|e|e.to_string())?;forget(&key);crate::material_texture_library::clear_deleted(p,&key)?;Ok(())
    }).await.map_err(|_|"RW_TX_DELETE_WORKER_FAILED")?
}

/// Stage a new exact source revision for the current scene. Never modifies an
/// existing external file, never changes the active scene or library head itself.
#[tauri::command]
pub async fn rw_texture_stage_source_conversion(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,key:String,operation:String,path:Option<String>)->Result<Value,String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;let (lease,_)=crate::procedural_texture_preview::acquire_job("texture-conversion".into())?;
    tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let (m,record_bytes)=record(p,&key)?;if m["recipeId"]!="imported"{return Err("RW_TX_CONVERSION_IMPORTED_ONLY".into());}
        let old_path=m["externalPath"].as_str();let digest=original_digest(&m)?;
        if operation=="MAKE_EXTERNAL"{
            if old_path.is_some(){return Err("RW_TX_SOURCE_CONVERSION_INVALID".into());}
            let target=Path::new(path.as_deref().ok_or("RW_TX_LINK_PATH_INVALID")?);
            if !target.is_absolute()||crate::material_image_decoder::format_for(target.to_str().ok_or("RW_TX_LINK_PATH_INVALID")?)?!=original_format(&m){return Err("RW_TX_EXTERNAL_ORIGINAL_FORMAT_REQUIRED".into());}
            let (_,base)=read_bundle(&record_bytes,&key)?;let png=original_bytes(&m,&record_bytes,base)?;
            // Prepare the linked record and canonical DDS before exposing the new source.
            let input=m["importInput"].as_str().ok_or("RW_TX_LINK_RECORD_INVALID")?;let channels=m["importChannels"].as_str().ok_or("RW_TX_LINK_RECORD_INVALID")?;
            let (next,bytes)=configure_bundle(record_bytes.clone(),profile(&m)?,Some(target),Some((input,channels)))?;
            let (next_manifest,_)=read_bundle(&bytes,&next)?;let compiler=service(&app)?;
            for (output,slot,lane) in canonical_slots(&next_manifest)?{ensure(p,&compiler,&next_manifest,&next,&output,&slot,&lane,Some(&bytes),||false)?;}
            // create_new is atomic against pre-existing files, including symlinks.
            // On a partial write / subsequent failure report explicitly; never remove a user path.
            let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(target).map_err(|e|format!("RW_TX_EXTERNAL_CREATE_NEW_FAILED: {e}"))?;
            file.write_all(png).and_then(|_|file.sync_all()).map_err(|e|format!("RW_TX_EXTERNAL_WRITE_FAILED: new file may remain: {e}"))?;drop(file);
            if &hash(&read_external(target)?)[7..]!=digest{return Err("RW_TX_EXTERNAL_VERIFY_FAILED: new file retained".into());}
            commit_source(p,&compiler,&next,&bytes).map_err(|e|format!("RW_TX_EXTERNAL_SOURCE_COMMIT_FAILED: new file retained: {e}"))?;
            return Ok(json!({"bundleKey":next,"output":"image"}));
        }
        let (read_path,new_path,exact)=match operation.as_str(){
            "RELINK" if old_path.is_some()=>{let target=path.as_deref().ok_or("RW_TX_LINK_PATH_INVALID")?;(target,Some(target),true)},
            "EMBED" if old_path.is_some()&&path.is_none()=>(old_path.ok_or("RW_TX_LINK_PATH_INVALID")?,None,true),
            "REFRESH" if old_path.is_some()&&path.is_none()=>{let target=old_path.ok_or("RW_TX_LINK_PATH_INVALID")?;(target,Some(target),false)},
            "LINK_IDENTICAL" if old_path.is_none()=>{let target=path.as_deref().ok_or("RW_TX_LINK_PATH_INVALID")?;(target,Some(target),true)},
            _=>return Err("RW_TX_SOURCE_CONVERSION_INVALID".into()),
        };
        let png=read_external(Path::new(read_path))?;if exact && &hash(&png)[7..]!=digest{return Err("RW_TX_RELINK_CONTENT_MISMATCH: use Replace Source for a different image".into());}
        let input=m["importInput"].as_str().ok_or("RW_TX_LINK_RECORD_INVALID")?;let channels=m["importChannels"].as_str().ok_or("RW_TX_LINK_RECORD_INVALID")?;
        let name=m["name"].as_str().unwrap_or("Imported texture");let format=crate::material_image_decoder::format_for(read_path)?;if exact&&format!=original_format(&m){return Err("RW_TX_RELINK_FORMAT_MISMATCH".into());}let (_,bytes)=pack_imported_image(&png,format,name,input,channels)?;drop(png);
        let bytes=if exact{if m.get("editRecipe").is_some()||m.get("derivedRecipe").is_some(){let (mut next,base)=manifest(&bytes)?;for field in ["editRecipe","derivedRecipe"]{if let Some(v)=m.get(field){next[field]=v.clone();}}let mut b=header(&next)?;b.extend_from_slice(&bytes[base..]);b}else{bytes}}else{bytes};
        let (next,bytes)=configure_bundle(bytes,profile(&m)?,new_path.map(Path::new),Some((input,channels)))?;
        let compiler=service(&app)?;commit_source(p,&compiler,&next,&bytes)?;Ok(json!({"bundleKey":next,"output":"image"}))
    }).await.map_err(|_|"RW_TX_CONVERSION_WORKER_FAILED")?
}

/// T4: immutable image edit, using the same source provider and compiler as import.
/// The parent bundle is retained; the edit never writes to the original path.
fn imported_edit_source(p:&mut PilotClient,key:&str,output:&str,input:&str,channels:&str)->Result<(Value,Vec<u8>,bool,bool),String>{
    let bytes=fetch(p,key)?;let (m,base)=read_bundle(&bytes,key)?;
    let b=binding(&m,key,output,input,channels)?;
    let source=WorkspaceTextureSource{bundle_key:key.into(),output:output.into(),semantic:b.semantic,encoding:b.encoding};
    if !source.allows(input,channels){return Err("RW_TX_EDIT_SOURCE_INTERPRETATION".into());}
    let e=entry(&m,output)?;
    let color=matches!(input,"base_color"|"emission_color");
    let normal=input=="geometry_normal"||m["importInput"]=="geometry_normal"||e["semantic"]=="normalTS";
    if normal&&input!="geometry_normal"{return Err("RW_TX_EDIT_NORMAL_INTERPRETATION".into());}
    let off=e["offset"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;
    let len=e["length"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;
    let png=bytes.get(base+off..base+off+len).ok_or("PT_BUNDLE_INVALID")?.to_vec();
    Ok((m,png,color,normal))
}
fn edit_image(p:&mut PilotClient,key:&str,output:&str,input:&str,channels:&str,operations:&[rw_texture_engine::ImageOperation],cancelled:impl FnMut()->bool)->Result<(Value,Vec<u8>),String>{
    let (m,png,color,normal)=imported_edit_source(p,key,output,input,channels)?;
    let result=rw_texture_engine::edit_png_stack(&png,operations,color,normal,cancelled)?;Ok((m,result))
}
#[tauri::command]
pub async fn rw_texture_preview_image_edit(window:tauri::WebviewWindow,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,key:String,output:String,input:String,channels:String,operations:Vec<rw_texture_engine::ImageOperation>,job_id:String,max_side:Option<u32>)->Result<tauri::ipc::Response,String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;
    let (lease,cancelled)=crate::procedural_texture_preview::acquire_job(job_id)?;
    let result=tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let cancel=||cancelled.load(std::sync::atomic::Ordering::Relaxed);
        let png=if let Some(limit)=max_side{let (_,source,color,normal)=imported_edit_source(p,&key,&output,&input,&channels)?;rw_texture_engine::preview_png_stack(&source,&operations,color,normal,limit,cancel)?}else{let (_,result)=edit_image(p,&key,&output,&input,&channels,&operations,cancel)?;result};Ok::<Vec<u8>,String>(png)
    }).await.map_err(|_|"RW_TX_EDIT_WORKER_FAILED".to_owned())??;
    Ok(tauri::ipc::Response::new(result))
}
#[tauri::command]
pub async fn rw_texture_commit_image_edit(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,key:String,output:String,input:String,channels:String,operations:Vec<rw_texture_engine::ImageOperation>,expected_sha256:Option<String>)->Result<Value,String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;
    let (lease,cancelled)=crate::procedural_texture_preview::acquire_job("image-edit-commit".into())?;
    tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let (old,png)=edit_image(p,&key,&output,&input,&channels,&operations,||cancelled.load(std::sync::atomic::Ordering::Relaxed))?;
        if expected_sha256.as_ref().is_some_and(|s|s!=&hash(&png)){return Err("RW_TX_EDIT_PREVIEW_CHANGED".into());}
        let name=crate::procedural_texture_production::display_name(&old);
        let (_,packed)=crate::procedural_texture_production::pack_imported_png(&png,&name,&input,&channels)?;drop(png);
        let (mut m,base)=manifest(&packed)?;
        m["editRecipe"]=json!({"schema":"rw.texture.imageEdit/2","parentKey":key,"parentOutput":output,"input":input,"channels":channels,"operations":operations});
        let mut bytes=header(&m)?;bytes.extend_from_slice(&packed[base..]);drop(packed);
        let (new_key,bytes)=configure_bundle(bytes,profile(&old)?,None,Some((&input,&channels)))?;
        let service=service(&app)?;commit_source(p,&service,&new_key,&bytes)?;
        Ok(json!({"bundleKey":new_key,"output":"image"}))
    }).await.map_err(|_|"RW_TX_EDIT_WORKER_FAILED".to_owned())?
}

/// Inspect full precision input/working stack without saving or compiling.
#[tauri::command]
pub async fn rw_texture_image_histogram(window:tauri::WebviewWindow,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,key:String,output:String,input:String,channels:String,operations:Vec<rw_texture_engine::ImageOperation>)->Result<Vec<u32>,String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;let (lease,cancelled)=crate::procedural_texture_preview::acquire_job("image-histogram".into())?;
    tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let (_,png,color,normal)=imported_edit_source(p,&key,&output,&input,&channels)?;
        rw_texture_engine::histogram_png_stack(&png,&operations,color,normal,||cancelled.load(std::sync::atomic::Ordering::Relaxed))
    }).await.map_err(|_|"RW_TX_HISTOGRAM_WORKER_FAILED".to_owned())?
}
/// Export is independent of Save/Save As: no project write, no new revision.
#[tauri::command]
pub async fn rw_texture_export_png(window:tauri::WebviewWindow,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,key:String,output:String,input:String,channels:String,operations:Vec<rw_texture_engine::ImageOperation>,path:String)->Result<(),String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;let (lease,cancelled)=crate::procedural_texture_preview::acquire_job("image-export".into())?;
    tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let target=Path::new(&path);if !target.is_absolute()||crate::material_image_decoder::format_for(&path)?!="PNG"{return Err("RW_TX_EXPORT_PNG_PATH_REQUIRED".into());}
        let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let (_,png,color,normal)=imported_edit_source(p,&key,&output,&input,&channels)?;
        let png=if operations.is_empty(){png}else{rw_texture_engine::edit_png_stack(&png,&operations,color,normal,||cancelled.load(std::sync::atomic::Ordering::Relaxed))?};drop(lock);
        if cancelled.load(std::sync::atomic::Ordering::Relaxed){return Err("PT_CANCELLED".into());}
        let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(target).map_err(|e|format!("RW_TX_EXPORT_CREATE_NEW_FAILED: {e}"))?;
        file.write_all(&png).and_then(|_|file.sync_all()).map_err(|e|format!("RW_TX_EXPORT_WRITE_FAILED: new file may remain: {e}"))?;Ok(())
    }).await.map_err(|_|"RW_TX_EXPORT_WORKER_FAILED".to_owned())?
}

/// Export the exact generated Height PNG, including physical range metadata. No binding or re-encoding.
#[tauri::command]
pub async fn rw_texture_export_height_png(window:tauri::WebviewWindow,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,key:String,output:String,path:String)->Result<(),String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;let (lease,cancelled)=crate::procedural_texture_preview::acquire_job("height-export".into())?;
    tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let target=Path::new(&path);if !target.is_absolute()||crate::material_image_decoder::format_for(&path)?!="PNG"{return Err("RW_TX_EXPORT_PNG_PATH_REQUIRED".into());}
        let bytes={let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;fetch(p,&key)?};
        let (m,base)=read_bundle(&bytes,&key)?;let e=entry(&m,&output)?;
        if m["schema"]!="rw.pt.productionBundle/0.1"||e["semantic"]!="height"||e.get("heightRange").is_none(){return Err("RW_TX_PHYSICAL_HEIGHT_REQUIRED".into());}
        let offset=e["offset"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;let length=e["length"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;
        let png=&bytes[base+offset..base+offset+length];
        if cancelled.load(std::sync::atomic::Ordering::Relaxed){return Err("PT_CANCELLED".into());}
        let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(target).map_err(|e|format!("RW_TX_EXPORT_CREATE_NEW_FAILED: {e}"))?;
        file.write_all(png).and_then(|_|file.sync_all()).map_err(|e|format!("RW_TX_EXPORT_WRITE_FAILED: new file may remain: {e}"))?;Ok(())
    }).await.map_err(|_|"RW_TX_EXPORT_WORKER_FAILED".to_owned())?
}

/// Exact source inputs for a derived image. An absent key/output denotes a constant.
#[derive(Clone,serde::Serialize,serde::Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct TechnicalLane { pub key:Option<String>,pub output:Option<String>,pub channel:u8,pub constant:f64 }
#[derive(Clone,serde::Serialize,serde::Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub(crate) struct TechnicalRecipe { pub width:u32,pub height:u32,pub operation:rw_texture_engine::DerivedImageOperation,pub lanes:Vec<TechnicalLane> }
impl TechnicalRecipe {
    pub(crate) fn validate(&self)->bool{use rw_texture_engine::DerivedImageOperation::*;
        let count=match self.operation{Pack{alpha:true}=>4,Pack{alpha:false}=>3,CombineNormals=>2,_=>1};(1..=4096).contains(&self.width)&&(1..=4096).contains(&self.height)&&self.lanes.len()==count&&self.lanes.iter().any(|l|l.key.is_some())&&self.lanes.iter().all(|l|l.channel<4&&l.constant.is_finite()&&(0.0..=1.0).contains(&l.constant)&&match (&l.key,&l.output){(Some(k),Some(o))=>hex64(k)&&o=="image",(None,None)=>matches!(self.operation,Pack{..}),_=>false})&&match self.operation{HeightNormal{strength,..}=>strength.is_finite()&&(0.0..=64.0).contains(&strength),_=>true}
    }
    pub(crate) fn target(&self)->(&'static str,&'static str){if matches!(self.operation,rw_texture_engine::DerivedImageOperation::HeightNormal{..}|rw_texture_engine::DerivedImageOperation::CombineNormals){("geometry_normal","rgb")}else{("specular_roughness","r")}}
}
fn derive_image(p:&mut PilotClient,recipe:&TechnicalRecipe,mut cancelled:impl FnMut()->bool)->Result<Vec<u8>,String>{
    use rw_texture_engine::DerivedImageOperation::*;
    if !recipe.validate(){return Err("RW_TX_DERIVE_RECIPE".into());}
    let mut images=Vec::new();
    for lane in &recipe.lanes {if cancelled(){return Err("PT_CANCELLED".into());}if let Some(key)=&lane.key{
        let bytes=fetch(p,key)?;let (m,base)=read_bundle(&bytes,key)?;
        if m["recipeId"]!="imported"||lane.output.as_deref()!=Some("image"){return Err("RW_TX_DERIVE_SOURCE_SEMANTIC".into());}
        if matches!(recipe.operation,CombineNormals){if m["outputs"][0]["semantic"]!="importData"||lane.channel!=0{return Err("RW_TX_DERIVE_NORMAL_RGB_REQUIRED".into());}binding(&m,key,"image","geometry_normal","rgb")?;}
        else if m["importInput"]=="geometry_normal"||(!matches!(recipe.operation,Extract)&&m["outputs"][0]["semantic"]!="importData"){return Err("RW_TX_DERIVE_SOURCE_SEMANTIC".into());}
        let len=m["outputs"][0]["length"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;images.push(Some(bytes[base..base+len].to_vec()));
    }else{images.push(None);}}
    let lanes=recipe.lanes.iter().zip(&images).map(|(l,b)|rw_texture_engine::DerivedLane{png:b.as_deref(),channel:l.channel,constant:l.constant}).collect::<Vec<_>>();
    rw_texture_engine::derive_image_png(recipe.width,recipe.height,recipe.operation,&lanes,cancelled)
}
#[tauri::command]
pub async fn rw_texture_preview_derived_image(window:tauri::WebviewWindow,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,recipe:TechnicalRecipe,job_id:String)->Result<tauri::ipc::Response,String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;let (lease,cancelled)=crate::procedural_texture_preview::acquire_job(job_id)?;
    let png=tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;derive_image(p,&recipe,||cancelled.load(std::sync::atomic::Ordering::Relaxed))}).await.map_err(|_|"RW_TX_DERIVE_WORKER_FAILED")??;
    Ok(tauri::ipc::Response::new(png))
}
#[tauri::command]
pub async fn rw_texture_commit_derived_image(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,recipe:TechnicalRecipe,name:String,expected_sha256:String)->Result<Value,String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;let (lease,cancelled)=crate::procedural_texture_preview::acquire_job("technical-image-commit".into())?;
    tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let png=derive_image(p,&recipe,||cancelled.load(std::sync::atomic::Ordering::Relaxed))?;if hash(&png)!=expected_sha256{return Err("RW_TX_DERIVE_PREVIEW_CHANGED".into());}
        let (input,channels)=recipe.target();let (_,packed)=crate::procedural_texture_production::pack_imported_png(&png,&name,input,channels)?;drop(png);let (mut m,base)=manifest(&packed)?;
        m["derivedRecipe"]=json!({"schema":"rw.texture.derivedImage/1","recipe":recipe});let mut bytes=header(&m)?;bytes.extend_from_slice(&packed[base..]);drop(packed);
        let (key,bytes)=configure_bundle(bytes,choose_profile(p,None)?,None,Some((input,channels)))?;let compiler=service(&app)?;commit_source(p,&compiler,&key,&bytes)?;Ok(json!({"bundleKey":key,"output":"image"}))
    }).await.map_err(|_|"RW_TX_DERIVE_WORKER_FAILED")?
}
/// Read an actual committed typed mip. Never compiles or consults the original.
fn compiled_mip_png(artifact:&CompiledTextureArtifact,level:u32)->Result<Vec<u8>,String>{
    use rw_kernel_gpu::typed_texture::{decode_bc4_block,decode_bc5_block,decode_bc7_mode6,TextureFormat::*};
    let m=artifact.descriptor().mips.get(level as usize).ok_or("RW_TX_INSPECT_MIP_RANGE")?;let bytes=artifact.payload().get(m.offset as usize..(m.offset+m.byte_count) as usize).ok_or("RW_TX_INSPECT_MIP_LAYOUT")?;let f=artifact.request().format;
    let channels=match f{R8Unorm|Bc4Unorm=>1,Rgba8Unorm|Rgba8Srgb|Bc7Srgb=>4,Bc5Unorm=>3,_=>return Err("RW_TX_INSPECT_FORMAT_UNSUPPORTED".into())};
    if f.block_extent()==1{return rw_texture_engine::encode_import_samples(m.width,m.height,channels,8,bytes);}
    let mut raw=vec![0u8;m.width as usize*m.height as usize*channels as usize];let b=f.bytes_per_block() as usize;let bw=m.width.div_ceil(4) as usize;let byte=|v:f32|(v.clamp(0.0,1.0)*255.0).round() as u8;
    for (i,block) in bytes.chunks_exact(b).enumerate(){let mut rgba=[[0u8;4];16];match f{
        Bc4Unorm=>{for (j,v) in decode_bc4_block(block.try_into().map_err(|_|"RW_TX_INSPECT_BLOCK")?).iter().enumerate(){rgba[j][0]=byte(*v);}},
        Bc5Unorm=>{for (j,v) in decode_bc5_block(block.try_into().map_err(|_|"RW_TX_INSPECT_BLOCK")?).iter().enumerate(){let x=v[0]*2.0-1.0;let y=v[1]*2.0-1.0;let z=(1.0-x*x-y*y).max(0.0).sqrt();let n=x.hypot(y).hypot(z).max(1.0e-8);rgba[j]=[byte(x/n*0.5+0.5),byte(y/n*0.5+0.5),byte(z/n*0.5+0.5),255];}},
        Bc7Srgb=>{rgba=decode_bc7_mode6(block.try_into().map_err(|_|"RW_TX_INSPECT_BLOCK")?).map_err(str::to_owned)?;},_=>return Err("RW_TX_INSPECT_FORMAT_UNSUPPORTED".into())}
        for (j,pixel) in rgba.iter().enumerate(){let x=(i%bw)*4+j%4;let y=(i/bw)*4+j/4;if x<m.width as usize&&y<m.height as usize{let pos=(y*m.width as usize+x)*channels as usize;raw[pos..pos+channels as usize].copy_from_slice(&pixel[..channels as usize]);}}
    }
    rw_texture_engine::encode_import_samples(m.width,m.height,channels,8,&raw)
}
#[tauri::command]
pub async fn rw_texture_inspect_compiled_mip(window:tauri::WebviewWindow,app:tauri::AppHandle,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,key:String,output:String,input:String,channels:String,level:u32,difference:Option<bool>)->Result<tauri::ipc::Response,String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;let (lease,cancelled)=crate::procedural_texture_preview::acquire_job("inspect-compiled-mip".into())?;
    let png=tauri::async_runtime::spawn_blocking(move||{let _lease=lease;let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;let m=metadata(p,&key)?;let service=service(&app)?;let (_,_,r)=request(&service,&m,&key,&output,&input,&channels)?;
        let artifact=load(p,&service,&key,&r)?.ok_or("RW_TX_INSPECT_NOT_COMPILED")?;let png=compiled_mip_png(&artifact,level)?;
        if difference.unwrap_or(false){if level!=0{return Err("RW_TX_DIFF_MIP0_REQUIRED".into());}drop(artifact);let full=fetch(p,&key)?;let (m,base)=read_bundle(&full,&key)?;let e=entry(&m,&output)?;let off=e["offset"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;let len=e["length"].as_u64().ok_or("PT_BUNDLE_INVALID")? as usize;let src=full.get(base+off..base+off+len).ok_or("PT_BUNDLE_INVALID")?;rw_texture_engine::image_mip0_difference(src,&png,&channels,input=="geometry_normal",||cancelled.load(std::sync::atomic::Ordering::Relaxed))}else{Ok(png)}
    }).await.map_err(|_|"RW_TX_INSPECT_WORKER_FAILED")??;Ok(tauri::ipc::Response::new(png))
}

/// Open a saved output directly from the project catalog, without importing it
/// into the scene. The caller may only create a new logical texture from it.
#[tauri::command]
pub async fn rw_texture_open_edit_source(window:tauri::WebviewWindow,session:tauri::State<'_,crate::rw_pilot_session::PilotSessionState>,key:String,output:String,input:String,channels:String)->Result<ProjectTextureAsset,String>{
    crate::procedural_texture_preview::editor(&window)?;let client=session.production_connection()?;
    tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let (m,_)=record(p,&key)?;let mut receipt=source_receipt(&m,&key,&output,&input,&channels)?;
        if !receipt.workspace_source.as_ref().is_some_and(|s|s.allows(&input,&channels)){return Err("RW_TX_EDIT_SOURCE_INTERPRETATION".into());}
        receipt.display_name=Some(crate::procedural_texture_production::display_name(&m));Ok(receipt)
    }).await.map_err(|_|"RW_TX_EDIT_WORKER_FAILED".to_owned())?
}
/// Real bounded transient image for native PBR. Evaluate in original pixel
/// coordinates, then reduce only the final image. No recipe or project write.
#[cfg(all(windows,feature="native-composition-wry"))]
pub(crate) fn transient_image_edit_bundle(p:&mut PilotClient,key:&str,output:&str,input:&str,channels:&str,operations:&[rw_texture_engine::ImageOperation],cancelled:impl FnMut()->bool)->Result<(String,Vec<u8>),String>{
    let (_,png,color,normal)=imported_edit_source(p,key,output,input,channels)?;
    let result=rw_texture_engine::preview_png_stack(&png,operations,color,normal,512,cancelled)?;
    crate::procedural_texture_production::pack_imported_png(&result,"Image Tools draft",input,channels)
}
