//! Explicit read-only project dependency audit; no deletion authorization.
use crate::{procedural_texture_preview::editor,procedural_texture_production::{hex64,display_name},rw_pilot_session::PilotSessionState};
use serde_json::{json,Value};
#[tauri::command]
pub async fn rw_generator_usage_snapshot(window:tauri::WebviewWindow,session:tauri::State<'_,PilotSessionState>)->Result<Value,String>{
 editor(&window)?;let client=session.production_connection()?;
 tauri::async_runtime::spawn_blocking(move||{let mut lock=client.lock().map_err(|_|"PILOT_SESSION_LOCK_POISONED")?;let p=lock.as_mut().ok_or("PILOT_SESSION_NOT_CONNECTED")?;
 let all=crate::texture_recipe_catalog::catalog_records(p)?;let mut records=serde_json::Map::new();for(k,r)in all{records.insert(k,json!({"name":r["name"],"recipe":{"id":r["recipe"]["id"],"dependencies":r["recipe"]["dependencies"]}}));}let list=p.list_files(Some("textures/production")).map_err(|e|e.to_string())?;let mut sets=Vec::new();let mut errors=Vec::new();let mut output_bytes=0usize;
 for (i,row) in list.as_array().ok_or("PT_BUNDLE_LIST_INVALID")?.iter().enumerate(){if i>=512{errors.push(json!({"error":"Audit file budget reached (512); remaining sets not audited"}));break;}let Some(key)=row.as_str().and_then(|s|s.strip_prefix("textures/production/")).and_then(|s|s.strip_suffix(".rwptset")).filter(|s|hex64(s))else{continue};
  match crate::material_texture_storage::record(p,key){Ok((m,_))=>{if m["schema"]!="rw.pt.productionBundle/0.1"{continue;}match m["recipeSource"].as_str().and_then(|s|serde_json::from_str::<Value>(s).ok()){Some(recipe)=>{let item=json!({"key":key,"name":display_name(&m),"recipe":{"id":recipe["id"],"dependencies":recipe["dependencies"]},"revisionKey":m["recipeRevisionKey"],"compositeKeys":m["compositeRevisions"].as_object().map(|v|v.keys().cloned().collect::<Vec<_>>()).unwrap_or_default()});output_bytes=output_bytes.saturating_add(item.to_string().len());if output_bytes>4*1024*1024{errors.push(json!({"error":"Audit response budget reached; remaining sets not audited"}));break;}sets.push(item);},None=>errors.push(json!({"key":key,"error":"PT_RECIPE_SOURCE_INVALID"}))}},Err(e)=>errors.push(json!({"key":key,"error":e}))}
 }
 Ok(json!({"schema":"rw.generator.usageSnapshot/1","records":records,"sets":sets,"errors":errors}))
 }).await.map_err(|_|"RW_TG_WORKER_FAILED")?
}
