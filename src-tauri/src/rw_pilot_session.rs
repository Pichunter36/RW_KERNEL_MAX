//! RW_PILOT 0.5.9 managed process bridge; official SDK owns authenticated pipe.
//! Never accept workspace or folder from CLI/JS. Domain IO is Host-mediated.
use std::sync::{atomic::{AtomicBool,Ordering},Arc,Mutex};
use serde::Serialize;
use tauri::State;
use rw_pilot_client::{PilotClient,PilotClientError,SessionWelcome};

const DOCUMENT_PATH:&str="document.json";
const PROJECT_CONTRACT:&str="rw.kernel.max.project/0.1";
const APPEARANCE_CONTRACT:&str=crate::material_workspace_persistence::CONTRACT;
fn validate_graph_presentation(layout:&serde_json::Value,base:&serde_json::Value)->Result<(),String>{
    use std::collections::{HashSet,HashMap};
    let p=layout.as_object().ok_or("MG_LAYOUT_INVALID")?;
    if p.len()!=5||layout["schema"]!="rw.scene.materialGraphPresentation/3" {return Err("MG_LAYOUT_INVALID".into());}
    let positions=layout["positions"].as_array().ok_or("MG_LAYOUT_INVALID")?;
    let annotations=layout["annotations"].as_array().ok_or("MG_LAYOUT_INVALID")?;
    let routes=layout["routes"].as_array().ok_or("MG_LAYOUT_INVALID")?;
    let modes=layout["portModes"].as_array().ok_or("MG_LAYOUT_INVALID")?;
    if positions.len()>1500||annotations.len()>64||routes.len()>3840||modes.len()>172||positions.is_empty()&&annotations.is_empty()&&routes.is_empty()&&modes.is_empty(){return Err("MG_LAYOUT_BOUNDS".into());}
    let mut keys=HashSet::new();
    let builtin=rw_material_system::catalog().map_err(|_|"MG_LAYOUT_CATALOG")?;
    for m in builtin { keys.insert(format!("material/{}",m.id)); }
    for (field,kind) in [("userMaterials","material"),("textureDrafts/assets","texture"),("generatorSources/instances","generator")] {
        let ptr=format!("/{field}");
        if let Some(rows)=base.pointer(&ptr).and_then(|v|v.as_array()) {for row in rows {if let Some(id)=row["id"].as_str(){keys.insert(format!("{kind}/{id}"));}}}
    }
    if let Some(nodes)=base.pointer("/materialComposition/nodes").and_then(|v|v.as_array()){for n in nodes{keys.insert(format!("operator/{}",n["id"].as_str().ok_or("MG_LAYOUT_INVALID")?));}}
    if let Some(calls)=base.pointer("/materialComposition/moduleCalls").and_then(|v|v.as_array()){for n in calls{keys.insert(format!("module/{}",n["id"].as_str().ok_or("MG_LAYOUT_INVALID")?));}}
    if let Some(nodes)=base.pointer("/materialComposition/controls/nodes").and_then(|v|v.as_array()){for n in nodes{keys.insert(format!("operator/{}",n["id"].as_str().ok_or("MG_LAYOUT_INVALID")?));}}
    let mut mode_seen=HashSet::new();for row in modes{let obj=row.as_object().ok_or("MG_PORT_MODE_INVALID")?;let key=row["key"].as_str().ok_or("MG_PORT_MODE_INVALID")?;let input=row["input"].as_str().ok_or("MG_PORT_MODE_INVALID")?;let output=row["output"].as_str().ok_or("MG_PORT_MODE_INVALID")?;if obj.len()!=3||!key.starts_with("material/")||!keys.contains(key)||!mode_seen.insert(key)||!matches!(input,"bundle"|"split")||!matches!(output,"bundle"|"split")||key.starts_with("material/builtin:")&&input!="bundle"{return Err("MG_PORT_MODE_INVALID".into());}}
    let bounded=|v:&serde_json::Value| v.as_f64().is_some_and(|x|x.is_finite()&&x.abs()<=1_000_000.0);
    let mut seen=HashSet::new();
    for row in positions {let obj=row.as_object().ok_or("MG_POSITION_INVALID")?;let k=row["key"].as_str().ok_or("MG_POSITION_INVALID")?;let a=row["position"].as_array().ok_or("MG_POSITION_INVALID")?;
        if obj.len()!=2||!keys.contains(k)||!seen.insert(k)||a.len()!=2||!a.iter().all(bounded){return Err("MG_POSITION_INVALID".into());}}
    seen.clear();
    for row in annotations {let obj=row.as_object().ok_or("MG_ANNOTATION_INVALID")?;let id=row["id"].as_str().ok_or("MG_ANNOTATION_INVALID")?;let text=row["text"].as_str().ok_or("MG_ANNOTATION_INVALID")?;
        if obj.len()!=7||id.len()!=37||!id.starts_with("note_")||!id[5..].bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))||!seen.insert(id)||!matches!(row["kind"].as_str(),Some("frame"|"comment"))||text.trim().is_empty()||text.chars().count()>240||text.chars().any(|c|c as u32<=31||c=='\u{7f}')||!["x","y","w","h"].iter().all(|k|bounded(&row[*k]))||row["w"].as_f64().unwrap_or(0.0)<80.0||row["h"].as_f64().unwrap_or(0.0)<32.0 {return Err("MG_ANNOTATION_INVALID".into());}}
    let mut links=HashMap::new();
    for (path,kind,id_field) in [("/textureDrafts/bindings","texture","assetId"),("/generatorSources/connections","generator","instanceId")] {
        if let Some(rows)=base.pointer(path).and_then(|v|v.as_array()) {for row in rows {let m=row["materialId"].as_str().ok_or("MG_ROUTE_INVALID")?;let input=row["input"].as_str().ok_or("MG_ROUTE_INVALID")?;let source=row[id_field].as_str().ok_or("MG_ROUTE_INVALID")?;let port=if kind=="texture"{"image"}else{row["outputId"].as_str().ok_or("MG_ROUTE_INVALID")?};links.insert((format!("material/{m}"),input.to_owned()),(format!("{kind}/{source}"),port.to_owned()));}}
    }
    if let Some(edges)=base.pointer("/materialComposition/edges").and_then(|v|v.as_array()){for e in edges{let a=e["from"]["node"].as_str().ok_or("MG_ROUTE_INVALID")?;let b=e["to"]["node"].as_str().ok_or("MG_ROUTE_INVALID")?;links.insert((b.to_owned(),e["to"]["port"].as_str().ok_or("MG_ROUTE_INVALID")?.to_owned()),(a.to_owned(),e["from"]["port"].as_str().ok_or("MG_ROUTE_INVALID")?.to_owned()));}}
    // Only the same direct visible PCS wires projected by the graph adapter.
    let control_nodes=base.pointer("/materialComposition/controls/nodes").and_then(|v|v.as_array());
    let slots=base.pointer("/materialComposition/controls/slots").and_then(|v|v.as_array());
    let mut pcs_link=|node:&str,port:&str,source:&serde_json::Value|{
        let (Some(kind),Some(id),Some(output))=(source["kind"].as_str(),source["nodeId"].as_str(),source["portId"].as_str())else{return};
        let source_key=format!("operator/{id}");let target_key=if port.starts_with("parameter:"){let module=format!("module/{node}");if keys.contains(&module){module}else{format!("generator/{node}")}}else{format!("operator/{node}")};
        if source.get("component").is_some()||!keys.contains(&source_key)||!keys.contains(&target_key){return;}
        let control=control_nodes.is_some_and(|ns|ns.iter().any(|n|n["id"].as_str()==Some(id)));
        let literal=slots.is_some_and(|ss|ss.iter().any(|s|s["target"]["nodeId"].as_str()==Some(id)&&s["target"]["portId"]=="value"));
        if kind=="edge"&&control&&output=="out"||kind=="input"&&!control&&literal&&output=="value"{links.insert((target_key,port.to_owned()),(source_key,output.to_owned()));}
    };
    if let Some(ns)=control_nodes{for n in ns{if let (Some(id),Some(inputs))=(n["id"].as_str(),n["inputs"].as_object()){for (port,record) in inputs{pcs_link(id,port,&record["control"]["source"]);}}}}
    if let Some(ss)=slots{for slot in ss{if let (Some(id),Some(port))=(slot["target"]["nodeId"].as_str(),slot["target"]["portId"].as_str()){pcs_link(id,port,&slot["control"]["source"]);}}}
    drop(pcs_link);
    let mut route_seen=HashSet::new();
    for row in routes {let obj=row.as_object().ok_or("MG_ROUTE_INVALID")?;let target=row["target"].as_str().ok_or("MG_ROUTE_INVALID")?;let port=row["port"].as_str().ok_or("MG_ROUTE_INVALID")?;let source=row["source"].as_str().ok_or("MG_ROUTE_INVALID")?;let source_port=row["sourcePort"].as_str().ok_or("MG_ROUTE_INVALID")?;
        if obj.len()!=6||!bounded(&row["x"])||!bounded(&row["y"])||!route_seen.insert((target,port))||!links.get(&(target.to_owned(),port.to_owned())).is_some_and(|(s,p)|s.as_str()==source&&p.as_str()==source_port){return Err("MG_ROUTE_INVALID".into());}}
    Ok(())
}
// Bound the appearance payload separately from the canonical geometry Document.
#[cfg(test)]
pub(crate) fn validate_project_appearance(value:&serde_json::Value,document:&serde_json::Value)->Result<(),String>{validate_project_appearance_context(value,document,None)}
fn validate_project_appearance_context(value:&serde_json::Value,document:&serde_json::Value,pilot:Option<&mut rw_pilot_client::PilotClient>)->Result<(),String>{
    let hydrated=rw_material_system::material_definition::hydrate_appearance(value).map_err(|e|format!("{}:{}",e.code,e.message))?;let value=&hydrated;
    use std::collections::HashSet;
    let object=value.as_object().ok_or("PILOT_APPEARANCE_INVALID")?;
    let textured=object.contains_key("textureDrafts");let live=object.contains_key("generatorSources");let layout=object.contains_key("graphPresentation");let catalog=object.contains_key("materialCatalog");let composition=object.contains_key("materialComposition");
    if value["contract"]!=APPEARANCE_CONTRACT||object.len()!=4+(textured as usize)+(live as usize)+(layout as usize)+(catalog as usize)+(composition as usize)||!object.keys().all(|k|["contract","userMaterials","assignments","lighting","textureDrafts","generatorSources","graphPresentation","materialCatalog","materialComposition"].contains(&k.as_str())){return Err("PILOT_APPEARANCE_CONTRACT_INVALID".into());}
    {
        let details=value["lighting"]["studioLightDetails"].as_array().ok_or("PILOT_LIGHT2_DETAILS_REQUIRED")?;
        if details.len()!=3 {return Err("PILOT_LIGHT2_COUNT_INVALID".into());}
        for detail in details {
            let Some(obj)=detail.as_object() else{return Err("PILOT_LIGHT2_DETAIL_INVALID".into())};
            if obj.len()!=3||!["colorLinear","widthScale","heightScale"].iter().all(|k|obj.contains_key(*k)){
                return Err("PILOT_LIGHT2_DETAIL_INVALID".into());
            }
            let Some(c)=detail["colorLinear"].as_array() else{return Err("PILOT_LIGHT2_COLOR_INVALID".into())};
            if c.len()!=3||!c.iter().all(|x|x.as_f64().is_some_and(|v|v.is_finite()&&v>=0.&&v<=1.))||
               !["widthScale","heightScale"].iter().all(|k|detail[*k].as_f64().is_some_and(|v|v.is_finite()&&v>=0.25&&v<=3.)){
                return Err("PILOT_LIGHT2_DETAIL_INVALID".into());
            }
        }
    }
    {
        let poses=value["lighting"]["studioLightPoses"].as_array().ok_or("PILOT_LIGHT2B_POSES_REQUIRED")?;
        if poses.len()!=3{return Err("PILOT_LIGHT2B_COUNT_INVALID".into());}
        for pose in poses {
            let Some(obj)=pose.as_object() else{return Err("PILOT_LIGHT2B_POSE_INVALID".into())};
            if obj.len()!=2||!obj.contains_key("offsetR")||!obj.contains_key("rotationDegXYZ"){
                return Err("PILOT_LIGHT2B_POSE_FIELDS_INVALID".into());
            }
            for (key,lo,hi) in [("offsetR",-3.,3.),("rotationDegXYZ",-180.,180.)] {
                let values=pose[key].as_array().ok_or("PILOT_LIGHT2B_POSE_VALUES_INVALID")?;
                if values.len()!=3||!values.iter().all(|v|v.as_f64().is_some_and(|x|x.is_finite()&&x>=lo&&x<=hi)){
                    return Err("PILOT_LIGHT2B_POSE_VALUES_INVALID".into());
                }
            }
        }
    }
    {
       let lights=value["lighting"]["userStudioLights"].as_array().ok_or("PILOT_LIGHT3_ARRAY_REQUIRED")?;
       let ordinal=value["lighting"]["userStudioNextOrdinal"].as_u64().ok_or("PILOT_LIGHT3_ORDINAL_INVALID")?;
       if lights.len()>253||ordinal<1||ordinal>10000000{return Err("PILOT_LIGHT3_BOUNDS".into());}
       let mut seen=HashSet::new();
       for light in lights {
          let obj=light.as_object().ok_or("PILOT_LIGHT3_ITEM_INVALID")?;
          if obj.len()!=9||!["lightUid","name","enabled","intensity","colorLinear","widthScale",
               "heightScale","offsetR","rotationDegXYZ"].iter().all(|k|obj.contains_key(*k)){
             return Err("PILOT_LIGHT3_FIELDS_INVALID".into());
          }
          let uid=light["lightUid"].as_str().ok_or("PILOT_LIGHT3_UID_INVALID")?;
          let number=uid.strip_prefix("studio:user-").and_then(|v|{
             if v.len()<4||!v.bytes().all(|b|b.is_ascii_digit()){return None;}
             v.parse::<u64>().ok()
          }).ok_or("PILOT_LIGHT3_UID_INVALID")?;
          if number<1||number>=ordinal||!seen.insert(uid){return Err("PILOT_LIGHT3_UID_INVALID".into());}
          let name=light["name"].as_str().ok_or("PILOT_LIGHT3_NAME_INVALID")?;
          if name.trim().is_empty()||name.len()>64||name.chars().any(char::is_control)||
             light["enabled"].as_bool().is_none(){return Err("PILOT_LIGHT3_NAME_INVALID".into());}
          for (k,lo,hi) in [("intensity",0.,8.),("widthScale",0.25,3.),("heightScale",0.25,3.)]{
             if !light[k].as_f64().is_some_and(|x|x.is_finite()&&x>=lo&&x<=hi){
                 return Err("PILOT_LIGHT3_SCALAR_INVALID".into());
             }
          }
          for (k,lo,hi) in [("colorLinear",0.,1.),("offsetR",-3.,3.),("rotationDegXYZ",-180.,180.)]{
             let v=light[k].as_array().ok_or("PILOT_LIGHT3_VECTOR_INVALID")?;
             if v.len()!=3||!v.iter().all(|x|x.as_f64().is_some_and(|f|f.is_finite()&&f>=lo&&f<=hi)){
                 return Err("PILOT_LIGHT3_VECTOR_INVALID".into());
             }
          }
       }
    }
    let users=value["userMaterials"].as_array().ok_or("PILOT_MATERIALS_NOT_ARRAY")?;
    let assignments=value["assignments"].as_array().ok_or("PILOT_ASSIGNMENTS_NOT_ARRAY")?;
    if users.len()>128||assignments.len()>2048||!value["lighting"].is_object()||
       serde_json::to_vec(value).map_err(|_|"PILOT_APPEARANCE_ENCODING")?.len()>(if textured{1536*1024}else{512*1024}){
        return Err("PILOT_APPEARANCE_BOUNDS".into());
    }
    // Built-in authority belongs to the material module, not a Host-local list.
    let builtin_materials=rw_material_system::catalog().map_err(|e|format!("PILOT_MATERIAL_CATALOG_INVALID:{}",e.code))?;
    let builtin_ids:HashSet<&str>=builtin_materials.iter().map(|m|m.id.as_str()).collect();
    let mut material_ids=HashSet::new();
    for item in users {
        let o=item.as_object().ok_or("PILOT_MATERIAL_INVALID")?;
        let has_emission=o.contains_key("emissionStrength");
        let has_color=o.contains_key("emissionColor");
        if o.len()!=7+(if has_emission{1}else{0})+(if has_color{1}else{0})+usize::from(o.contains_key("opticalProfile"))+usize::from(o.contains_key("surface"))||!o.keys().all(|k|["id","name","category","color","metallic","roughness","clearcoat"].contains(&k.as_str())||k=="emissionStrength"||k=="emissionColor"||k=="opticalProfile"||k=="surface"){
            return Err("PILOT_MATERIAL_FIELDS_INVALID".into());
        }
        if has_emission&&!item["emissionStrength"].as_f64().is_some_and(|f|f.is_finite()&&(0.0..=16.0).contains(&f)){return Err("PILOT_MATERIAL_EMISSION_INVALID".into());}
        if has_color&&!item["emissionColor"].as_str().is_some_and(|c|c.len()==7&&c.starts_with('#')&&c.as_bytes()[1..].iter().all(|x|x.is_ascii_hexdigit())){return Err("PILOT_MATERIAL_EMISSION_COLOR_INVALID".into());}
        let id=item["id"].as_str().ok_or("PILOT_MATERIAL_ID_INVALID")?;
        if !id.starts_with("user:")||id.len()>96||!material_ids.insert(id){return Err("PILOT_MATERIAL_ID_INVALID".into());}
        let color=item["color"].as_str().ok_or("PILOT_MATERIAL_COLOR_INVALID")?;
        if color.len()!=7||!color.starts_with('#')||!color[1..].bytes().all(|v|v.is_ascii_hexdigit()){
            return Err("PILOT_MATERIAL_COLOR_INVALID".into());
        }
        for key in ["metallic","roughness","clearcoat"]{
            if !item[key].as_f64().is_some_and(|f|f.is_finite()&&f>=0.&&f<=1.){
                return Err("PILOT_MATERIAL_PARAMETER_INVALID".into());
            }
        }
    }
    crate::material_composition_host::validate_optical_project(value)?;
    if textured{
        let drafts:rw_material_system::project_textures::ProjectTextureDrafts=serde_json::from_value(value["textureDrafts"].clone()).map_err(|_|"PILOT_TEXTURE_DRAFT_SCHEMA")?;
        if drafts.assets.is_empty()&&drafts.scene_sets.is_empty(){return Err("PILOT_TEXTURE_DRAFT_EMPTY".into());}
        let valid_users=material_ids.iter().map(|id|(*id).to_owned()).collect();
        rw_material_system::project_textures::validate_project_texture_assets(&drafts,&valid_users,false).map_err(|e|format!("{}:{}",e.code,e.message))?;
    }
    if live{
        let d:rw_material_system::generator_sources::SceneGeneratorSources=serde_json::from_value(value["generatorSources"].clone()).map_err(|_|"USS_SOURCE_SCHEMA")?;
        if d.instances.is_empty(){return Err("USS_EMPTY_SOURCE_DOCUMENT".into());}
        let bindings:Vec<rw_material_system::project_textures::ProjectTextureBinding>=if textured{serde_json::from_value(value["textureDrafts"]["bindings"].clone()).map_err(|_|"PILOT_TEXTURE_DRAFT_SCHEMA")?}else{vec![]};
        d.validate(&material_ids.iter().copied().collect(),&bindings)?;
    }
    if catalog{rw_material_system::catalog_metadata::validate_material_catalog(&value["materialCatalog"],&material_ids)?;}
    if let Some(pilot)=pilot{crate::material_composition_host::validate_authorized(value,pilot)?;}else{crate::material_composition_host::validate(value)?;}
    if layout{validate_graph_presentation(&value["graphPresentation"],value)?;}
    let valid_objects:HashSet<&str>=document["objects"].as_array().ok_or("PILOT_DOCUMENT_OBJECTS_INVALID")?
        .iter().filter_map(|o|o["id"].as_str()).collect();
    let mut assigned=HashSet::new();
    for item in assignments {
        let o=item.as_object().ok_or("PILOT_ASSIGNMENT_INVALID")?;
        if o.len()!=2||!o.contains_key("objectId")||!o.contains_key("materialId"){
            return Err("PILOT_ASSIGNMENT_FIELDS_INVALID".into());
        }
        let id=item["objectId"].as_str().ok_or("PILOT_ASSIGNMENT_OBJECT_INVALID")?;
        let material=item["materialId"].as_str().ok_or("PILOT_ASSIGNMENT_MATERIAL_INVALID")?;
        if !valid_objects.contains(id)||!assigned.insert(id)||
           !(material_ids.contains(material)||builtin_ids.contains(material))||material.len()>96{
            return Err("PILOT_ASSIGNMENT_UNRESOLVED".into());
        }
    }
    let known=material_ids.iter().copied().chain(builtin_ids.iter().copied()).map(str::to_owned).collect();
    crate::editor_document::material_geometry::validate_document_material_refs(document,&known)?;
    Ok(())
}
static MANAGED_AUTHENTICATED:AtomicBool=AtomicBool::new(false);

pub(crate) fn authenticated()->bool{MANAGED_AUTHENTICATED.load(Ordering::Acquire)}
fn bootstrap_present()->bool {
    ["RW_PILOT_IPC_ENDPOINT","RW_PILOT_LAUNCH_TOKEN","RW_PILOT_SESSION_CONTRACT"]
        .iter().any(|k|std::env::var_os(k).is_some())
}
pub(crate) struct PilotSessionState {
    client:Arc<Mutex<Option<PilotClient>>>,
    context:Option<SessionWelcome>,
    expected_hash:Mutex<Option<String>>,
    document_loaded:bool,
    appearance:Option<serde_json::Value>,
}
impl PilotSessionState {
    // Project identity comes only from the authenticated native session. No
    // path, library selector or caller-provided project UID is accepted.
    pub(crate) fn project_library_uid(&self)->Result<String,String>{
        let c=self.context.as_ref().filter(|c|c.workspace.kind=="PROJECT"&&c.permissions.domain_write&&authenticated()).ok_or("RW_PROJECT_LIBRARY_REQUIRES_PROJECT")?;
        Ok(c.workspace.uid.clone())
    }
    pub(crate) fn production_connection(&self)->Result<Arc<Mutex<Option<PilotClient>>>,String>{
        if !authenticated()||!self.context.as_ref().is_some_and(|c|c.permissions.domain_write){return Err("PT_SAVE_REQUIRES_MANAGED_SESSION".into());}
        Ok(self.client.clone())
    }
    pub(crate) fn bootstrap(document:&mut crate::editor_document::DocumentState)->Result<Self,String>{
        if !bootstrap_present(){return Ok(Self{client:Arc::new(Mutex::new(None)),context:None,expected_hash:Mutex::new(None),document_loaded:false,appearance:None});}
        let mut client=PilotClient::connect_from_launch_env("rw_kernel_max",env!("CARGO_PKG_VERSION"))
            .map_err(|e|format!("PILOT_SESSION_HANDSHAKE_FAILED:{e}"))?;
        crate::startup_log("PILOT_HANDSHAKE_OK","authenticated");
        let welcome=client.session().clone();
        // A Pilot-launched process must never silently fall back to standalone.
        if !client.supports_domain_files() || !welcome.permissions.domain_write {
            return Err("PILOT_DOMAIN_FILE_IO_NOT_GRANTED".into());
        }
        let mut content_hash=None;
        let mut loaded=false;
        let mut appearance=None;
        crate::startup_log("PILOT_DOCUMENT_READ","document.json");
        match client.get_file(DOCUMENT_PATH) {
            Ok((metadata,bytes))=>{
                if bytes.len()>16*1024*1024 {return Err("PILOT_DOCUMENT_SIZE_LIMIT".into());}
                let raw:serde_json::Value=serde_json::from_slice(&bytes)
                    .map_err(|_|"PILOT_DOCUMENT_INVALID_JSON")?;
                // Atomic project envelope: Document remains a canonical ObjectDocument.
                // Existing domain document.json without an envelope is still readable.
                let (document_raw,project_appearance)=if raw.get("contract").is_some(){
                    let envelope=raw.as_object().ok_or("PILOT_PROJECT_ENVELOPE_INVALID")?;
                    if envelope.len()!=3||raw["contract"].as_str()!=Some(PROJECT_CONTRACT)||
                       !envelope.contains_key("document")||!envelope.contains_key("appearance"){
                        return Err("PILOT_PROJECT_CONTRACT_UNSUPPORTED".into());
                    }
                    (raw["document"].clone(),Some(raw["appearance"].clone()))
                }else{(raw,None)};
                crate::startup_log("PILOT_TEXTURE_VERIFY","verify exact workspace sources");
                if let Some(ref a)=project_appearance{validate_project_appearance_context(a,&document_raw,Some(&mut client))?;}
                else{
                    let known=rw_material_system::catalog().map_err(|e|format!("PILOT_MATERIAL_CATALOG_INVALID:{}",e.code))?.into_iter().map(|m|m.id).collect();
                    crate::editor_document::material_geometry::validate_document_material_refs(&document_raw,&known)?;
                }
                let project_appearance=project_appearance.map(|a|crate::material_workspace_persistence::verify_managed(a,&mut client)).transpose()?;
                // Only this canonical DocumentState may import geometry.
                crate::startup_log("PILOT_DOCUMENT_IMPORT","validated appearance");
                document.import_authoritative_document(document_raw)?;
                appearance=project_appearance;
                content_hash=Some(metadata.get("contentHash").and_then(|v|v.as_str())
                    .ok_or("PILOT_DOCUMENT_HASH_MISSING")?.to_string());
                loaded=true;
            },
            Err(PilotClientError::HostRpc{code,..}) if code=="FILE_NOT_FOUND"=>{},
            Err(error)=>return Err(format!("PILOT_DOCUMENT_OPEN_FAILED:{error}")),
        }
        let connection=Arc::new(Mutex::new(Some(client)));
        MANAGED_AUTHENTICATED.store(true,Ordering::Release);
        // Pilot 0.5.9 expects an authenticated PING at least every 60 seconds.
        // The Rust Core owns the heartbeat; no token or timer is exposed to JS.
        let heartbeat_connection=Arc::clone(&connection);
        std::thread::spawn(move||{
            while MANAGED_AUTHENTICATED.load(Ordering::Acquire){
                std::thread::sleep(std::time::Duration::from_secs(20));
                if !MANAGED_AUTHENTICATED.load(Ordering::Acquire){break;}
                let Ok(mut guard)=heartbeat_connection.lock() else{break};
                let Some(client)=guard.as_mut() else{break};
                if let Err(error)=client.ping("rw_kernel_max_alive"){
                    eprintln!("[WARN] RW_PILOT_SESSION_DISCONNECTED:{error}");
                    MANAGED_AUTHENTICATED.store(false,Ordering::Release);
                    break;
                }
            }
        });
        eprintln!("[PASS] RW_PILOT_SESSION_0_MANAGED; workspaceKind={}; domainDocumentLoaded={}",welcome.workspace.kind,loaded);
        Ok(Self{client:connection,context:Some(welcome),expected_hash:Mutex::new(content_hash),document_loaded:loaded,appearance})
    }
}

#[derive(Serialize)]
#[serde(rename_all="camelCase")]
struct PilotSessionStatus<'a>{
    contract:&'static str,managed:bool,workspace:Option<&'a rw_pilot_client::SessionWorkspace>,
    document_loaded:bool,document_writable:bool,connected:bool,
    appearance:Option<&'a serde_json::Value>,
}
#[tauri::command]
pub(crate) fn rw_pilot_session_status(session:State<'_,PilotSessionState>)->Result<serde_json::Value,String>{
    let reply=PilotSessionStatus{contract:"rw.kernel.max.pilot-session/0.1",
        managed:session.context.is_some(),
        workspace:session.context.as_ref().map(|c|&c.workspace),
        document_loaded:session.document_loaded,
        document_writable:session.context.as_ref().is_some_and(|c|c.permissions.domain_write)&&authenticated(),
        connected:authenticated(),appearance:session.appearance.as_ref()};
    serde_json::to_value(reply).map_err(|_|"PILOT_STATUS_SERIALIZATION".into())
}
#[tauri::command]
pub(crate) fn rw_pilot_document_save(
    session:State<'_,PilotSessionState>,
    document:State<'_,Mutex<crate::editor_document::DocumentState>>,
    appearance:serde_json::Value,
)->Result<serde_json::Value,String>{
    if session.context.is_none() || !authenticated(){return Err("PILOT_SAVE_REQUIRES_ACTIVE_MANAGED_SESSION".into());}
    // Snapshot immutable, canonical Rust Document before doing any Host IO.
    let (raw,revision)={
        let guard=document.lock().map_err(|_|"PILOT_DOCUMENT_LOCK_POISONED")?;
        (guard.export_authoritative_document(),guard.data.document.revision)
    };
    let mut client_guard=session.client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;
    let client=client_guard.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
    validate_project_appearance_context(&appearance,&raw,Some(&mut *client))?;
    let appearance=crate::material_workspace_persistence::verify_managed(appearance,client)?;
    let appearance=rw_material_system::material_definition::sparse_appearance(&appearance).map_err(|e|format!("{}:{}",e.code,e.message))?;
    let envelope=serde_json::json!({"contract":PROJECT_CONTRACT,"document":raw,"appearance":appearance});
    let bytes=serde_json::to_vec_pretty(&envelope).map_err(|_|"PILOT_DOCUMENT_SERIALIZATION")?;
    if bytes.len()>16*1024*1024{return Err("PILOT_DOCUMENT_SIZE_LIMIT".into());}
    let mut hash_guard=session.expected_hash.lock().map_err(|_|"PILOT_HASH_LOCK_POISONED")?;
    let result=client.put_file(DOCUMENT_PATH,&bytes,hash_guard.as_deref())
        .map_err(|e|format!("PILOT_DOCUMENT_SAVE_FAILED:{e}"))?;
    let new_hash=result.get("contentHash").and_then(|v|v.as_str()).ok_or("PILOT_DOCUMENT_SAVE_HASH_MISSING")?;
    *hash_guard=Some(new_hash.to_string());
    Ok(serde_json::json!({"saved":true,"revision":revision,"contentHash":new_hash}))
}

#[cfg(test)]
mod project_appearance_tests {
    use super::*;
    fn lighting()->serde_json::Value{serde_json::json!({"studioLightDetails":vec![serde_json::json!({"colorLinear":[1.0,1.0,1.0],"widthScale":1.0,"heightScale":1.0});3],"studioLightPoses":vec![serde_json::json!({"offsetR":[0.0,0.0,0.0],"rotationDegXYZ":[0.0,0.0,0.0]});3],"userStudioLights":[],"userStudioNextOrdinal":1})}

    #[test]
    fn accepts_valid_pbr_assignment_for_existing_uid(){
        let doc=serde_json::json!({"objects":[{"id":"obj_0001"}]});
        let appearance=serde_json::json!({"contract":APPEARANCE_CONTRACT,
            "userMaterials":[{"id":"user:bronze","name":"Bronze","category":"Custom",
                "color":"#b18152","metallic":0.8,"roughness":0.3,"clearcoat":0.15}],
            "assignments":[{"objectId":"obj_0001","materialId":"user:bronze"}],
            "lighting":lighting()});
        assert!(validate_project_appearance(&appearance,&doc).is_ok());
    }
    #[test]
    fn graph_presentation_preserves_authority_and_rejects_invalid_keys(){
        let doc=serde_json::json!({"objects":[{"id":"obj_0001"}]});
        let mut a=serde_json::json!({"contract":APPEARANCE_CONTRACT,"userMaterials":[],"assignments":[],"lighting":lighting(),"graphPresentation":{"schema":"rw.scene.materialGraphPresentation/3","positions":[{"key":"material/builtin:plastic-hdpe","position":[12,34]}],"annotations":[],"routes":[],"portModes":[]}});
        assert!(validate_project_appearance(&a,&doc).is_ok());
        a["graphPresentation"]["positions"][0]["key"]=serde_json::json!("material/unknown");
        assert!(validate_project_appearance(&a,&doc).is_err());
        a["baseContract"]=serde_json::json!("rw.kernel.max.appearance/0.17");
        assert!(validate_project_appearance(&a,&doc).is_err());
    }
    #[test]
    fn builtin_assignments_resolve_through_material_module() {
        let doc=serde_json::json!({"objects":[{"id":"obj_0001"}]});
        let mut a=serde_json::json!({"contract":APPEARANCE_CONTRACT,"userMaterials":[],"assignments":[{"objectId":"obj_0001","materialId":"builtin:plastic-hdpe"}],"lighting":lighting()});
        assert!(validate_project_appearance(&a,&doc).is_ok());
        a["assignments"][0]["materialId"]=serde_json::json!("builtin:missing");
        assert!(validate_project_appearance(&a,&doc).is_err());
    }
    #[test]
    fn pcs_material_geometry_pilot_rejects_missing_local_material_refs(){
        let doc=serde_json::json!({"objects":[{"id":"obj_0001","rwMaterialGeometry":{"schema":"rw.scene.materialGeometry/1","regions":{"slots":[{"slotUid":"paint","slotId":1,"materialUid":"user:paint"}],"bodyAssignments":[{"targetUid":"body","slotUid":"paint"}],"surfaceAssignments":[],"instanceOverrides":[]},"attributes":[]}}]});
        let mut a=serde_json::json!({"contract":APPEARANCE_CONTRACT,"userMaterials":[],"assignments":[],"lighting":lighting()});
        assert_eq!(validate_project_appearance(&a,&doc).unwrap_err(),"MAS_EXPLICIT_MATERIAL_MISSING");
        a["userMaterials"]=serde_json::json!([{"id":"user:paint","name":"Paint","category":"Custom","color":"#aaaaaa","metallic":0.0,"roughness":0.4,"clearcoat":0.0}]);
        assert!(validate_project_appearance(&a,&doc).is_ok());
        let mut invalid=doc.clone();invalid["objects"][0]["rwMaterialGeometry"]["regions"]["instanceOverrides"]=serde_json::json!([{"slotUid":"paint","materialUid":"builtin:missing"}]);
        assert_eq!(validate_project_appearance(&a,&invalid).unwrap_err(),"MAS_EXPLICIT_MATERIAL_MISSING");
    }
    #[test]
    fn refuses_orphan_assignment_and_duplicate_material(){
        let doc=serde_json::json!({"objects":[{"id":"obj_0001"}]});
        let mut appearance=serde_json::json!({"contract":APPEARANCE_CONTRACT,
            "userMaterials":[],
            "assignments":[{"objectId":"other","materialId":"builtin:steel-satin"}],
            "lighting":lighting()});
        assert!(validate_project_appearance(&appearance,&doc).is_err());
        appearance["assignments"]=serde_json::json!([]);
        appearance["userMaterials"]=serde_json::json!([
            {"id":"user:duplicate","name":"X","category":"Custom","color":"#aabbcc",
                "metallic":0.5,"roughness":0.5,"clearcoat":0.0},
            {"id":"user:duplicate","name":"Y","category":"Custom","color":"#aabbcc",
                "metallic":0.5,"roughness":0.5,"clearcoat":0.0}]);
        assert!(validate_project_appearance(&appearance,&doc).is_err());
    }
}
