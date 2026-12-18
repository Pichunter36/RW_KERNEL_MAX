//! PT.3B.2b: explicit publication of one complete bundle as one Pilot Resource.
//! RPKG subset: two deterministic STORED entries, no arbitrary ZIP ingestion.
use crate::{procedural_texture_preview::{editor,acquire_job},procedural_texture_production::{hash,hex64,bundle_path,read_bundle,saved_image,output_format,LIMIT},rw_pilot_session::PilotSessionState};
use rw_pilot_client::PilotClient;
use serde_json::{json,Value};
use std::sync::atomic::Ordering;
const KIND:&str="PROCEDURAL_TEXTURE_SET";
const PRODUCER:&str="rw_kernel_max";
const ENTRY:&str="build/production.rwptset";
const MANIFEST:&str="rw-package.json";
const PACKAGE_LIMIT:usize=LIMIT+1024*1024;
fn invalid()->String{"PT_RESOURCE_INVALID".into()}
fn valid_uid(v:&str)->bool{v.strip_prefix("res_pt_").is_some_and(hex64)}
fn clean_name(s:&str)->Result<&str,String>{let n=s.trim();if n.is_empty()||n.len()>160||n.chars().any(char::is_control){return Err("PT_RESOURCE_NAME_INVALID".into());}Ok(n)}
fn new_uid(name:&str,key:&str)->String{format!("res_pt_{}",&hash(format!("rw.pt.resource/1\0{name}\0{key}").as_bytes())[7..])}
fn reference(uid:&str,rev:Option<u64>)->Value{let mut r=json!({"scope":"SELF","resourceUid":uid});if let Some(v)=rev{r["acceptedRevision"]=json!(v);}r}
fn descriptor(d:&Value,uid:&str)->Result<u64,String>{
    if !valid_uid(uid)||d["resourceUid"]!=uid||d["producerAppId"]!=PRODUCER||d["resourceKind"]!=KIND||!d["contentHash"].as_str().and_then(|s|s.strip_prefix("sha256:")).is_some_and(hex64)||!d["dependencies"].as_array().is_some_and(|a|a.is_empty()){return Err(invalid());}
    clean_name(d["name"].as_str().ok_or_else(invalid)?)?;
    d["currentRevision"].as_u64().filter(|v|*v>0&&*v<=u32::MAX as u64).ok_or_else(invalid)
}
fn crc32(bytes:&[u8])->u32{
    let mut table=[0u32;256];for (i,t) in table.iter_mut().enumerate(){let mut n=i as u32;for _ in 0..8{n=if n&1==1{(n>>1)^0xedb88320}else{n>>1};}*t=n;}
    let mut crc=u32::MAX;for b in bytes{crc=(crc>>8)^table[((crc^u32::from(*b))&255) as usize];} !crc
}
fn u16le(out:&mut Vec<u8>,v:u16){out.extend_from_slice(&v.to_le_bytes());}
fn u32le(out:&mut Vec<u8>,v:u32){out.extend_from_slice(&v.to_le_bytes());}
fn manifest(uid:&str,bundle:&[u8])->Result<Vec<u8>,String>{
    serde_json::to_vec(&json!({"documentType":"RW_PORTABLE_RESOURCE_PACKAGE","schemaVersion":"0.1","resourceUid":uid,"resourceKind":KIND,"producerAppId":PRODUCER,"entries":[{"id":"production","role":"BUILD_PAYLOAD","path":ENTRY,"mediaType":"application/octet-stream","contract":"rw.pt.productionBundle/0.1","hash":hash(bundle)}]})).map_err(|_|invalid())
}
pub(crate) fn package(uid:&str,bundle:&[u8])->Result<Vec<u8>,String>{
    if !valid_uid(uid)||bundle.len()>LIMIT{return Err(invalid());}
    let m=manifest(uid,bundle)?;
    stored_package(&[(MANIFEST,m.as_slice()),(ENTRY,bundle)])
}
fn stored_package(entries:&[(&str,&[u8])])->Result<Vec<u8>,String>{
    let total=entries.iter().try_fold(0usize,|sum,(_,data)|sum.checked_add(data.len())).ok_or("PT_BUDGET")?;
    if total>PACKAGE_LIMIT||entries.len()>16{return Err("PT_BUDGET".into());}
    let mut out=Vec::new();out.try_reserve_exact(total+4096).map_err(|_|"PT_BUDGET")?;
    let mut central=Vec::new();
    for &(name,data) in entries{
        let offset=out.len() as u32;let crc=crc32(data);let n=name.len() as u16;let size=data.len() as u32;
        u32le(&mut out,0x04034b50);for v in [20,0,0,0,33]{u16le(&mut out,v);}for v in [crc,size,size]{u32le(&mut out,v);}u16le(&mut out,n);u16le(&mut out,0);out.extend_from_slice(name.as_bytes());out.extend_from_slice(data);
        u32le(&mut central,0x02014b50);for v in [20,20,0,0,0,33]{u16le(&mut central,v);}for v in [crc,size,size]{u32le(&mut central,v);}for v in [n,0,0,0,0]{u16le(&mut central,v);}u32le(&mut central,0);u32le(&mut central,offset);central.extend_from_slice(name.as_bytes());
    }
    let offset=out.len() as u32;out.extend_from_slice(&central);u32le(&mut out,0x06054b50);for v in [0,0,entries.len() as u16,entries.len() as u16]{u16le(&mut out,v);}u32le(&mut out,central.len() as u32);u32le(&mut out,offset);u16le(&mut out,0);if out.len()>PACKAGE_LIMIT{return Err("PT_BUDGET".into());}Ok(out)
}
fn stored<'a>(bytes:&'a [u8],at:usize,name:&str)->Result<(&'a [u8],usize),String>{
    let h=bytes.get(at..at.checked_add(30).ok_or_else(invalid)?).ok_or_else(invalid)?;
    if h[..4]!=[80,75,3,4]||h[6..10]!=[0,0,0,0]||h[18..22]!=h[22..26]||h[28..30]!=[0,0]{return Err(invalid());}
    let len=u32::from_le_bytes(h[18..22].try_into().map_err(|_|invalid())?) as usize;
    let n=u16::from_le_bytes(h[26..28].try_into().map_err(|_|invalid())?) as usize;
    let start=at.checked_add(30+n).ok_or_else(invalid)?;let end=start.checked_add(len).ok_or_else(invalid)?;
    if bytes.get(at+30..start)!=Some(name.as_bytes()){return Err(invalid());}Ok((bytes.get(start..end).ok_or_else(invalid)?,end))
}
pub(crate) fn unpack<'a>(bytes:&'a [u8],uid:&str)->Result<(&'a [u8],String),String>{
    if bytes.len()>PACKAGE_LIMIT{return Err(invalid());}let (m,next)=stored(bytes,0,MANIFEST)?;if m.len()>1024*1024{return Err(invalid());}
    let (bundle,_)=stored(bytes,next,ENTRY)?;let key=hash(bundle)[7..].to_owned();read_bundle(bundle,&key)?;
    // Strict canonical subset: also checks central directory, CRCs, manifest identity, no extra members/trailing bytes.
    if package(uid,bundle)?.as_slice()!=bytes{return Err(invalid());}Ok((bundle,key))
}
fn pinned(pilot:&mut PilotClient,uid:&str,rev:u64,expected_hash:Option<&str>)->Result<Vec<u8>,String>{
    if !valid_uid(uid)||rev==0||rev>u32::MAX as u64{return Err(invalid());}
    let (meta,bytes)=pilot.materialize_resource(reference(uid,Some(rev))).map_err(|e|e.to_string())?;
    let d=&meta["descriptor"];let h=hash(&bytes);
    if descriptor(d,uid)?!=rev||meta["resolvedRevision"].as_u64()!=Some(rev)||meta["reference"]!=reference(uid,Some(rev))||meta["contentHash"]!=h||d["contentHash"]!=h||expected_hash.is_some_and(|x|x!=h){return Err(invalid());}Ok(bytes)
}
fn catalog_row(d:&Value)->Result<Value,String>{let uid=d["resourceUid"].as_str().ok_or_else(invalid)?;let rev=descriptor(d,uid)?;Ok(json!({"uid":uid,"revision":rev,"name":d["name"],"contentHash":d["contentHash"],"catalog":d["catalog"]}))}
#[tauri::command]
pub async fn rw_pt_registry_list(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>)->Result<Vec<Value>,String>{
    editor(&window)?;let client=session.production_connection()?;
    tauri::async_runtime::spawn_blocking(move||{
        let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let data=pilot.list_resources(Some(json!({"producerAppId":PRODUCER,"resourceKind":KIND}))).map_err(|e|e.to_string())?;
        let rows=data.as_array().ok_or_else(invalid)?;if rows.len()>10000{return Err("PT_REGISTRY_LIMIT".into());}let mut result=Vec::new();for row in rows{if row["scope"]=="SELF"{result.push(catalog_row(&row["descriptor"])?);}}
        Ok(result)
    }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())?
}
#[cfg(test)]
pub async fn rw_pt_registry_publish(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,key:String,name:String,target:Option<String>,expected_revision:u64)->Result<Value,String>{
    editor(&window)?;let path=bundle_path(&key)?;let name=clean_name(&name)?.to_owned();let client=session.production_connection()?;
    let uid=match target{Some(uid) if valid_uid(&uid)&&expected_revision>0&&expected_revision<u32::MAX as u64=>uid,None if expected_revision==0=>new_uid(&name,&key),_=>return Err(invalid())};
    let (lease,_)=acquire_job(format!("publish-{uid}"))?;
    tauri::async_runtime::spawn_blocking(move||{
        let _lease=lease;let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        if !pilot.session().permissions.resource_write{return Err("PT_RESOURCE_PROVIDER_NOT_GRANTED".into());}
        let (meta,bundle)=pilot.get_file(&path).map_err(|e|e.to_string())?;if meta["contentHash"]!=format!("sha256:{key}"){return Err(invalid());}
        let (m,_)=read_bundle(&bundle,&key)?;let bytes=package(&uid,&bundle)?;let h=hash(&bytes);drop(bundle);
        let current=pilot.resolve_resource(reference(&uid,None)).map_err(|e|e.to_string())?;
        let existing=&current["descriptor"];
        if !existing.is_null(){
            let actual=descriptor(existing,&uid)?;
            if existing["name"]!=name{return Err("PT_RESOURCE_NAME_CONFLICT".into());}
            if existing["contentHash"]==h&&(actual==expected_revision||actual==expected_revision+1){let verified=pinned(pilot,&uid,actual,Some(&h)).map_err(|e|format!("PT_PUBLISH_UNCERTAIN: {e}"))?;if verified!=bytes{return Err(invalid());}return catalog_row(existing);}
            if actual!=expected_revision{return Err("PT_REVISION_CONFLICT: refresh Registry before updating".into());}
        }else if expected_revision!=0||current["status"]!="MISSING"{return Err("PT_REVISION_CONFLICT".into());}
        let revision=expected_revision+1;
        let d=json!({"resourceUid":uid,"producerAppId":PRODUCER,"resourceKind":KIND,"name":name,"currentRevision":revision,"contentHash":h,"dependencies":[],"payload":{"entryPoint":"pending.rwpkg"},"catalog":{"carrier":"rw.pt.productionBundle/0.1","bundleKey":key,"recipeId":m["recipeId"],"width":m["width"],"height":m["height"]}});
        let ack=pilot.publish_resource(d,expected_revision,"RPKG",&bytes).map_err(|e|format!("PT_PUBLISH_UNCERTAIN: {e}"))?;
        let a=&ack["descriptor"];if descriptor(a,&uid).ok()!=Some(revision)||a["contentHash"]!=h||a["name"]!=name{return Err("PT_PUBLISH_UNCERTAIN: ACK mismatch".into());}
        let verified=pinned(pilot,&uid,revision,Some(&h)).map_err(|e|format!("PT_PUBLISH_UNCERTAIN: {e}"))?;if verified!=bytes{return Err("PT_PUBLISH_UNCERTAIN: readback mismatch".into());}catalog_row(a)
    }).await.map_err(|_|"PT_PUBLISH_UNCERTAIN: worker failed".to_owned())?
}
#[tauri::command]
pub async fn rw_pt_registry_open(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,job_id:String,uid:String,revision:u64,output:Option<String>)->Result<tauri::ipc::Response,String>{
    editor(&window)?;let client=session.production_connection()?;let (lease,cancelled)=acquire_job(job_id)?;
    let result=tauri::async_runtime::spawn_blocking(move|| -> Result<Vec<u8>,String>{
        let _lease=lease;let bytes={let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;pinned(pilot,&uid,revision,None)?};
        if cancelled.load(Ordering::Relaxed){return Err("PT_CANCELLED".into());}let (bundle,key)=unpack(&bytes,&uid)?;let result=saved_image(bundle,&key,output)?;
        if cancelled.load(Ordering::Relaxed){return Err("PT_CANCELLED".into());}Ok(result)
    }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())??;Ok(tauri::ipc::Response::new(result))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn pt_registry_package_crc_and_identity(){let uid=new_uid("Fabric","abc");assert!(valid_uid(&uid));assert_eq!(crc32(b"123456789"),0xcbf43926);let a=package(&uid,b"fixture").unwrap();let (m,next)=stored(&a,0,MANIFEST).unwrap();let (b,_)=stored(&a,next,ENTRY).unwrap();assert_eq!(b,b"fixture");assert_eq!(m,manifest(&uid,b).unwrap().as_slice());assert_eq!(a,package(&uid,b).unwrap());assert_ne!(a,package(&new_uid("Other","abc"),b).unwrap());assert!(unpack(&a,&uid).is_err());}
}

// PT.3B.2b.2a: one self-contained image snapshot, not a batch transaction.
const IMAGE_KIND:&str="TEXTURE_IMAGE";
const IMAGE_META:&str="build/image.json";
const IMAGE_PNG:&str="build/image.png";
fn valid_image_uid(v:&str)->bool{v.strip_prefix("res_ptimg_").is_some_and(hex64)}
fn image_uid(source_uid:&str,revision:u64,output:&str)->String{
    format!("res_ptimg_{}",&hash(format!("rw.pt.image/1\0{source_uid}\0{revision}\0{output}").as_bytes())[7..])
}
fn image_metadata(uid:&str,m:&Value,png:&[u8])->Result<(),String>{
    let source=&m["source"];let source_uid=source["resourceUid"].as_str().filter(|v|valid_uid(v)).ok_or_else(invalid)?;
    let revision=source["acceptedRevision"].as_u64().filter(|v|*v>0&&*v<=u32::MAX as u64).ok_or_else(invalid)?;
    let output=m["output"].as_str().filter(|s|!s.is_empty()&&s.len()<=128).ok_or_else(invalid)?;
    let width=m["width"].as_u64().filter(|v|(1..=4096).contains(v)).ok_or_else(invalid)?;
    let height=m["height"].as_u64().filter(|v|(1..=4096).contains(v)).ok_or_else(invalid)?;
    let tile=m["tileSizeMm"].as_array().filter(|a|a.len()==2).ok_or_else(invalid)?;
    let (depth,color,_)=output_format(m["semantic"].as_str(),m["encoding"].as_str()).ok_or_else(invalid)?;
    if !valid_image_uid(uid)||m["schema"]!="rw.pt.imageResource/0.1"||uid!=image_uid(source_uid,revision,output)||source["scope"]!="SELF"||!m["sourceContentHash"].as_str().and_then(|x|x.strip_prefix("sha256:")).is_some_and(hex64)||!tile.iter().all(|x|x.as_f64().is_some_and(|v|(0.1..=100000.).contains(&v)))||png.len()<33||png.len()>80*1024*1024||m["pngSha256"]!=hash(png)||png[..8]!=[137,80,78,71,13,10,26,10]||png[8..16]!=[0,0,0,13,73,72,68,82]||png[16..20]!=(width as u32).to_be_bytes()||png[20..24]!=(height as u32).to_be_bytes()||png[24]!=depth||png[25]!=color{return Err(invalid());}
    Ok(())
}
fn image_package(uid:&str,m:&Value,png:&[u8])->Result<Vec<u8>,String>{
    image_metadata(uid,m,png)?;
    let metadata=serde_json::to_vec(m).map_err(|_|invalid())?;
    let manifest=serde_json::to_vec(&json!({"documentType":"RW_PORTABLE_RESOURCE_PACKAGE","schemaVersion":"0.1","resourceUid":uid,"resourceKind":IMAGE_KIND,"producerAppId":PRODUCER,"entries":[{"id":"image-metadata","role":"BUILD","path":IMAGE_META,"mediaType":"application/json","contract":"rw.pt.imageResource/0.1","hash":hash(&metadata)},{"id":"image","role":"BUILD_PAYLOAD","path":IMAGE_PNG,"mediaType":"image/png","hash":hash(png)}]})).map_err(|_|invalid())?;
    stored_package(&[(MANIFEST,manifest.as_slice()),(IMAGE_META,metadata.as_slice()),(IMAGE_PNG,png)])
}
fn image_unpack<'a>(bytes:&'a [u8],uid:&str)->Result<(Value,&'a [u8]),String>{
    if bytes.len()>81*1024*1024{return Err(invalid());}
    let (manifest,next)=stored(bytes,0,MANIFEST)?;if manifest.len()>32768{return Err(invalid());}
    let (metadata,next)=stored(bytes,next,IMAGE_META)?;if metadata.len()>32768{return Err(invalid());}
    let (png,_)=stored(bytes,next,IMAGE_PNG)?;let m:Value=serde_json::from_slice(metadata).map_err(|_|invalid())?;
    if image_package(uid,&m,png)?.as_slice()!=bytes{return Err(invalid());}Ok((m,png))
}
fn image_from_set<'a>(bytes:&'a [u8],source_uid:&str,revision:u64,output:&str)->Result<(String,Value,&'a [u8]),String>{
    let (bundle,key)=unpack(bytes,source_uid)?;let (m,base)=read_bundle(bundle,&key)?;
    let e=m["outputs"].as_array().ok_or_else(invalid)?.iter().find(|e|e["id"].as_str()==Some(output)).ok_or("PT_OUTPUT_MISSING")?;
    let start=base+e["offset"].as_u64().ok_or_else(invalid)? as usize;let end=start+e["length"].as_u64().ok_or_else(invalid)? as usize;
    let png=bundle.get(start..end).ok_or_else(invalid)?;let uid=image_uid(source_uid,revision,output);
    let meta=json!({"schema":"rw.pt.imageResource/0.1","source":reference(source_uid,Some(revision)),"sourceContentHash":hash(bytes),"output":output,"semantic":e["semantic"],"encoding":e["encoding"],"width":m["width"],"height":m["height"],"tileSizeMm":m["tileSizeMm"],"pngSha256":hash(png)});
    image_metadata(&uid,&meta,png)?;Ok((uid,meta,png))
}
fn image_row(d:&Value,uid:&str)->Result<Value,String>{
    if !valid_image_uid(uid)||d["resourceUid"]!=uid||d["producerAppId"]!=PRODUCER||d["resourceKind"]!=IMAGE_KIND||d["currentRevision"].as_u64()!=Some(1)||!d["contentHash"].as_str().and_then(|x|x.strip_prefix("sha256:")).is_some_and(hex64)||!d["dependencies"].as_array().is_some_and(|a|a.is_empty()){return Err(invalid());}
    clean_name(d["name"].as_str().ok_or_else(invalid)?)?;
    let c=&d["catalog"];if c["schema"]!="rw.pt.imageResource/0.1"||output_format(c["semantic"].as_str(),c["encoding"].as_str()).is_none(){return Err(invalid());}
    Ok(json!({"uid":uid,"revision":1,"name":d["name"],"contentHash":d["contentHash"],"catalog":c}))
}
// A Library resource uses the same immutable package; scope belongs to the consumer reference, not package provenance.
fn image_reference(uid:&str,library_uid:Option<&str>)->Result<Value,String>{
    if !valid_image_uid(uid){return Err(invalid());}
    match library_uid {
        None=>Ok(reference(uid,Some(1))),
        Some(lib) if lib.starts_with("lib_")&&lib.len()>4&&lib.len()<=128&&lib.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-')=>Ok(json!({"scope":"LIBRARY","libraryUid":lib,"resourceUid":uid,"acceptedRevision":1})),
        _=>Err(invalid()),
    }
}
fn image_pinned_ref(pilot:&mut PilotClient,uid:&str,library_uid:Option<&str>,expected_hash:&str)->Result<(Value,Vec<u8>),String>{
    let requested=image_reference(uid,library_uid)?;
    let (meta,bytes)=pilot.materialize_resource(requested.clone()).map_err(|e|e.to_string())?;
    let mut row=image_row(&meta["descriptor"],uid)?;let h=hash(&bytes);
    if meta["resolvedRevision"].as_u64()!=Some(1)||meta["reference"]!=requested||meta["contentHash"]!=h||row["contentHash"]!=h||h!=expected_hash{return Err(invalid());}
    if let Some(lib)=library_uid{row["libraryUid"]=json!(lib);}
    Ok((row,bytes))
}
fn image_pinned(pilot:&mut PilotClient,uid:&str,expected_hash:&str)->Result<(Value,Vec<u8>),String>{
    image_pinned_ref(pilot,uid,None,expected_hash)
}
#[tauri::command]
pub async fn rw_pt_image_list(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>)->Result<Vec<Value>,String>{
    editor(&window)?;let client=session.production_connection()?;
    tauri::async_runtime::spawn_blocking(move||{
        let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        let data=pilot.list_resources(Some(json!({"producerAppId":PRODUCER,"resourceKind":IMAGE_KIND}))).map_err(|e|e.to_string())?;
        let rows=data.as_array().ok_or_else(invalid)?;if rows.len()>10000{return Err("PT_REGISTRY_LIMIT".into());}
        let mut result=Vec::new();for row in rows{
            let d=&row["descriptor"];if let Some(uid)=d["resourceUid"].as_str().filter(|v|valid_image_uid(v)){
                let mut item=image_row(d,uid)?;
                match row["scope"].as_str(){
                    Some("SELF") if row["libraryUid"].is_null()=>{},
                    Some("LIBRARY")=>{let lib=row["libraryUid"].as_str().ok_or_else(invalid)?;image_reference(uid,Some(lib))?;item["libraryUid"]=json!(lib);},
                    _=>return Err(invalid()),
                }
                result.push(item);
            }
        }Ok(result)
    }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())?
}
#[cfg(test)]
pub async fn rw_pt_image_publish(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,uid:String,revision:u64,output:String,name:String)->Result<Value,String>{
    editor(&window)?;if !valid_uid(&uid)||revision==0||revision>u32::MAX as u64||output.is_empty()||output.len()>128{return Err(invalid());}
    let name=clean_name(&name)?.to_owned();let client=session.production_connection()?;let (lease,_)=acquire_job(format!("image-publish-{}",image_uid(&uid,revision,&output)))?;
    tauri::async_runtime::spawn_blocking(move||{
        let _lease=lease;let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
        if !pilot.session().permissions.resource_write{return Err("PT_RESOURCE_PROVIDER_NOT_GRANTED".into());}
        let set=pinned(pilot,&uid,revision,None)?;let (image_uid,m,png)=image_from_set(&set,&uid,revision,&output)?;
        let bytes=image_package(&image_uid,&m,png)?;let h=hash(&bytes);drop(set);
        let current=pilot.resolve_resource(reference(&image_uid,None)).map_err(|e|e.to_string())?;
        let row=if !current["descriptor"].is_null(){
            let row=image_row(&current["descriptor"],&image_uid)?;
            if row["contentHash"]!=h||row["name"]!=name{return Err("PT_IMAGE_RESOURCE_CONFLICT: existing immutable image has different name or content".into());}row
        }else{
            if current["status"]!="MISSING"{return Err(invalid());}
            // Source reference is provenance only: package is standalone and does not need source set at runtime.
            let d=json!({"resourceUid":image_uid,"producerAppId":PRODUCER,"resourceKind":IMAGE_KIND,"name":name,"currentRevision":1,"contentHash":h,"dependencies":[],"payload":{"entryPoint":"pending.rwpkg"},"catalog":m});
            let ack=pilot.publish_resource(d,0,"RPKG",&bytes).map_err(|e|format!("PT_PUBLISH_UNCERTAIN: {e}"))?;
            image_row(&ack["descriptor"],&image_uid).map_err(|e|format!("PT_PUBLISH_UNCERTAIN: {e}"))?
        };
        if row["contentHash"]!=h||row["name"]!=name||row["catalog"]!=m{return Err("PT_PUBLISH_UNCERTAIN: image ACK mismatch".into());}
        let (verified,readback)=image_pinned(pilot,&image_uid,&h).map_err(|e|format!("PT_PUBLISH_UNCERTAIN: {e}"))?;
        if readback!=bytes||verified!=row{return Err("PT_PUBLISH_UNCERTAIN: image readback mismatch".into());}Ok(row)
    }).await.map_err(|_|"PT_PUBLISH_UNCERTAIN: worker failed".to_owned())?
}
#[tauri::command]
pub async fn rw_pt_image_open(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,job_id:String,uid:String,content_hash:String,library_uid:Option<String>)->Result<tauri::ipc::Response,String>{
    editor(&window)?;image_reference(&uid,library_uid.as_deref())?;if !content_hash.strip_prefix("sha256:").is_some_and(hex64){return Err(invalid());}
    let client=session.production_connection()?;let (lease,cancelled)=acquire_job(job_id)?;
    let result=tauri::async_runtime::spawn_blocking(move|| -> Result<Vec<u8>,String>{
        let _lease=lease;let (row,bytes)={let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;image_pinned_ref(pilot,&uid,library_uid.as_deref(),&content_hash)?};
        if cancelled.load(Ordering::Relaxed){return Err("PT_CANCELLED".into());}
        let (m,png)=image_unpack(&bytes,&uid)?;if row["catalog"]!=m{return Err(invalid());}
        let header=serde_json::to_vec(&json!({"schema":"rw.pt.imageView/0.1","resource":row})).map_err(|_|invalid())?;
        if header.len()>32768{return Err(invalid());}let mut result=Vec::new();result.try_reserve_exact(4+header.len()+png.len()).map_err(|_|"PT_BUDGET")?;result.extend_from_slice(&(header.len() as u32).to_le_bytes());result.extend_from_slice(&header);result.extend_from_slice(png);
        if cancelled.load(Ordering::Relaxed){return Err("PT_CANCELLED".into());}Ok(result)
    }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())??;Ok(tauri::ipc::Response::new(result))
}

// PT.3C.1 — adapt a verified RPKG entry to the existing renderer-neutral lease.
// No material mutation or persistent binding admission in this stage.
use rw_material_system::{contracts::{Diagnostic,PinnedTextureRef},resources::{TexturePayload,TextureResourceProvider},revision_binding::RevisionTextureBinding};
pub(crate) struct VerifiedImageProvider(TexturePayload);
impl TextureResourceProvider for VerifiedImageProvider{
    fn resolve_texture(&self,r:&PinnedTextureRef,max:usize)->Result<TexturePayload,Diagnostic>{
        let p=&self.0;
        if &p.reference!=r||p.bytes.len()>max{return Err(Diagnostic{code:"PT_IMAGE_LEASE_INVALID".into(),path:"textureReference".into(),message:"Unexpected reference or encoded byte budget".into()});}
        Ok(TexturePayload{reference:p.reference.clone(),descriptor_content_hash:p.descriptor_content_hash.clone(),image_sha256:p.image_sha256.clone(),metadata:p.metadata.clone(),bytes:p.bytes.clone()})
    }
}
fn binding_error(e:Diagnostic)->String{format!("{}: {}",e.code,e.message)}
fn verified_binding_provider(binding:&RevisionTextureBinding,row:&Value,m:&Value,png:&[u8])->Result<VerifiedImageProvider,String>{
    let r=&binding.reference;
    let reference=image_reference(&r.resource_uid,r.library_uid.as_deref())?;
    if serde_json::to_value(r).map_err(|_|invalid())?!=reference||row["uid"]!=r.resource_uid||row["revision"].as_u64()!=Some(r.accepted_revision)||row.get("libraryUid").and_then(Value::as_str)!=r.library_uid.as_deref()||row["contentHash"]!=binding.content_hash||row["catalog"]!=*m||m["semantic"]!=binding.semantic||m["encoding"]!=binding.encoding||m["pngSha256"]!=binding.png_sha256||m["width"].as_u64()!=Some(u64::from(binding.width))||m["height"].as_u64()!=Some(u64::from(binding.height))||m["tileSizeMm"][0].as_f64()!=Some(binding.repeat_size_mm[0])||m["tileSizeMm"][1].as_f64()!=Some(binding.repeat_size_mm[1])||hash(png)!=binding.png_sha256{return Err("PT_BINDING_SOURCE_MISMATCH".into());}
    let descriptor=binding.descriptor().map_err(binding_error)?;
    Ok(VerifiedImageProvider(TexturePayload{reference:r.clone(),descriptor_content_hash:binding.content_hash.clone(),image_sha256:binding.png_sha256[7..].into(),metadata:descriptor,bytes:std::sync::Arc::from(png)}))
}
// Same exact-revision resource admission for CPU checks and the typed preview.
// The Pilot lock is held only by the caller during materialization, not compile/draw.
pub(crate) fn resolve_verified_image(pilot:&mut PilotClient,binding:&RevisionTextureBinding)->Result<VerifiedImageProvider,String>{
    binding.descriptor().map_err(binding_error)?;
    let r=&binding.reference;
    let (row,bytes)=image_pinned_ref(pilot,&r.resource_uid,r.library_uid.as_deref(),&binding.content_hash)?;
    let (m,png)=image_unpack(&bytes,&r.resource_uid)?;
    verified_binding_provider(binding,&row,&m,png)
}
fn prepare_binding_receipt(binding:&RevisionTextureBinding,provider:&VerifiedImageProvider)->Result<Value,String>{
    let prepared=binding.prepare(provider).map_err(binding_error)?;
    let image=prepared.images.first().ok_or_else(invalid)?;
    if prepared.images.len()!=1||prepared.inputs.len()!=1{return Err(invalid());}
    let mip_bytes=image.levels.iter().map(|level|level.pixels.len() as u64*16).sum::<u64>();
    Ok(json!({"schema":"rw.pt.materialInputCheck/0.1","binding":binding,"fingerprint":prepared.fingerprint,"mipCount":image.levels.len(),"retainedMipBytes":mip_bytes}))
}
#[tauri::command]
pub async fn rw_pt_image_check_binding(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>,job_id:String,binding:Value)->Result<Value,String>{
    editor(&window)?;
    let binding:RevisionTextureBinding=serde_json::from_value(binding).map_err(|_|"PT_BINDING_SCHEMA_INVALID")?;
    binding.descriptor().map_err(binding_error)?;
    let r=&binding.reference;
    let requested=image_reference(&r.resource_uid,r.library_uid.as_deref())?;
    if serde_json::to_value(r).map_err(|_|invalid())?!=requested{return Err(invalid());}
    let client=session.production_connection()?;let (lease,cancelled)=acquire_job(job_id)?;
    tauri::async_runtime::spawn_blocking(move|| -> Result<Value,String>{
        let _lease=lease;let r=&binding.reference;
        let (row,bytes)={let mut guard=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let pilot=guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;image_pinned_ref(pilot,&r.resource_uid,r.library_uid.as_deref(),&binding.content_hash)?};
        if cancelled.load(Ordering::Relaxed){return Err("PT_CANCELLED".into());}
        let provider={let (m,png)=image_unpack(&bytes,&r.resource_uid)?;verified_binding_provider(&binding,&row,&m,png)?};
        drop(bytes);
        if cancelled.load(Ordering::Relaxed){return Err("PT_CANCELLED".into());}
        let receipt=prepare_binding_receipt(&binding,&provider)?;
        if cancelled.load(Ordering::Relaxed){return Err("PT_CANCELLED".into());}Ok(receipt)
    }).await.map_err(|_|"PT_WORKER_FAILED".to_owned())?
}

#[cfg(test)]
mod image_tests{
    use super::*;
    #[test]
    fn pt_image_reference_scope(){
        let uid=format!("res_ptimg_{}","a".repeat(64));
        assert_eq!(image_reference(&uid,None).unwrap(),reference(&uid,Some(1)));
        assert_eq!(image_reference(&uid,Some("lib_fixture")).unwrap(),json!({"scope":"LIBRARY","libraryUid":"lib_fixture","resourceUid":uid,"acceptedRevision":1}));
        for lib in ["", "lib_", "prj_fixture", "lib_../x"]{assert!(image_reference(&uid,Some(lib)).is_err());}
    }
    #[test]
    fn tx5b2b_preview_verified_package_compile_hit(){
        use crate::material_published_preview::{self as preview,PublishedPreviewProfile as P};
        use rw_texture_compiler::CacheStatus;
        let request=rw_texture_engine::parse_builtin_preview(r#"{"recipeId":"checker","overrides":{},"seed":0,"tileSizeMm":[100,50],"width":64,"height":32,"output":"baseColor"}"#).unwrap();
        let set=rw_texture_engine::stage_builtin_production(&request,||false).unwrap();
        let o=set.draft().outputs.iter().find(|o|o.id=="baseColor").unwrap();
        let source_uid=new_uid("Checker","fixture");let uid=image_uid(&source_uid,2,&o.id);
        let m=json!({"schema":"rw.pt.imageResource/0.1","source":reference(&source_uid,Some(2)),"sourceContentHash":hash(b"source package fixture"),"output":o.id,"semantic":o.semantic,"encoding":o.encoding,"width":64,"height":32,"tileSizeMm":[100,50],"pngSha256":hash(&o.png)});
        let bytes=image_package(&uid,&m,&o.png).unwrap();let (meta,png)=image_unpack(&bytes,&uid).unwrap();
        let row=json!({"uid":uid,"revision":1,"name":"Checker","contentHash":hash(&bytes),"catalog":m,"libraryUid":"lib_fixture"});
        let binding:RevisionTextureBinding=serde_json::from_value(json!({"contract":"rw.material.textureReference/0.1","reference":image_reference(&uid,Some("lib_fixture")).unwrap(),"contentHash":hash(&bytes),"pngSha256":meta["pngSha256"],"input":"base_color","semantic":"baseColor","encoding":"srgb8.rgb","channels":"rgb","width":64,"height":32,"repeatSizeMm":[100.0,50.0]})).unwrap();
        let provider=verified_binding_provider(&binding,&row,&meta,png).unwrap();
        let root=std::env::temp_dir().join(format!("rw-tx5b2b-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let c=preview::open(&root).unwrap();
        let h=preview::compile(&c,&provider,&binding,P::High).unwrap();let b=preview::compile(&c,&provider,&binding,P::Balanced).unwrap();
        assert_eq!(h.status,CacheStatus::CompiledPublished);assert_eq!(b.status,CacheStatus::CompiledPublished);assert_ne!(h.artifact.descriptor().compile_key,b.artifact.descriptor().compile_key);drop(c);
        let c=preview::open(&root).unwrap();let hit=preview::compile(&c,&provider,&binding,P::Balanced).unwrap();assert_eq!(hit.status,CacheStatus::Hit);assert_eq!(c.stats().attempts,0);assert_eq!(hit.artifact.payload(),b.artifact.payload());
        let mut bad=binding.clone();bad.repeat_size_mm=[50.,100.];assert!(verified_binding_provider(&bad,&row,&meta,png).is_err());
        bad=binding.clone();bad.reference.library_uid=Some("lib_wrong".into());assert!(verified_binding_provider(&bad,&row,&meta,png).is_err());
        drop(c);std::fs::remove_dir_all(&root).unwrap();
    }
    #[test]
    fn pt_image_package_roundtrip(){
        let request=rw_texture_engine::parse_builtin_preview(r#"{"recipeId":"checker","overrides":{},"seed":0,"tileSizeMm":[100,50],"width":64,"height":32,"output":"baseColor"}"#).unwrap();
        let set=rw_texture_engine::stage_builtin_production(&request,||false).unwrap();
        let o=set.draft().outputs.iter().find(|o|o.id=="baseColor").unwrap();
        let source_uid=new_uid("Checker","fixture");let uid=image_uid(&source_uid,2,&o.id);
        let m=json!({"schema":"rw.pt.imageResource/0.1","source":reference(&source_uid,Some(2)),"sourceContentHash":hash(b"source package fixture"),"output":o.id,"semantic":o.semantic,"encoding":o.encoding,"width":64,"height":32,"tileSizeMm":[100,50],"pngSha256":hash(&o.png)});
        let bytes=image_package(&uid,&m,&o.png).unwrap();let (meta,png)=image_unpack(&bytes,&uid).unwrap();
        assert_eq!(meta,m);assert_eq!(png,o.png.as_slice());assert_ne!(uid,image_uid(&source_uid,1,&o.id));
        assert!(image_unpack(&bytes,&image_uid(&source_uid,3,&o.id)).is_err());
        let mut bad=bytes.clone();bad.push(0);assert!(image_unpack(&bad,&uid).is_err());
        let mut wrong=m.clone();wrong["semantic"]=json!("normalTS");assert!(image_package(&uid,&wrong,&o.png).is_err());
        wrong=m.clone();wrong["width"]=json!(128);assert!(image_package(&uid,&wrong,&o.png).is_err());
        let mut row=json!({"uid":uid,"revision":1,"name":"Checker","contentHash":hash(&bytes),"catalog":m,"libraryUid":"lib_fixture"});
        let binding:RevisionTextureBinding=serde_json::from_value(json!({"contract":"rw.material.textureReference/0.1","reference":image_reference(&uid,Some("lib_fixture")).unwrap(),"contentHash":hash(&bytes),"pngSha256":m["pngSha256"],"input":"base_color","semantic":"baseColor","encoding":"srgb8.rgb","channels":"rgb","width":64,"height":32,"repeatSizeMm":[100.0,50.0]})).unwrap();
        let provider=verified_binding_provider(&binding,&row,&meta,png).unwrap();
        let receipt=prepare_binding_receipt(&binding,&provider).unwrap();assert_eq!(receipt["mipCount"],7);assert_eq!(receipt["binding"],serde_json::to_value(&binding).unwrap());
        row["libraryUid"]=json!("lib_wrong");assert!(verified_binding_provider(&binding,&row,&meta,png).is_err());
        row["libraryUid"]=json!("lib_fixture");let mut wrong=binding.clone();wrong.repeat_size_mm=[50.0,100.0];assert!(verified_binding_provider(&wrong,&row,&meta,png).is_err());

    }
}
