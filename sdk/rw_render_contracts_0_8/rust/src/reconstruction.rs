//! Additive neutral Interactive request/status transport, v0.1. Backend IDs are opaque to clients.
use serde::{Deserialize,Serialize};
pub const RECONSTRUCTION_CONTRACT:&str="rw.render.reconstruction/0.1";
#[derive(Clone,Debug,Deserialize,Serialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ReconstructionRequest {pub reconstruction:String,pub aa:String,#[serde(default,skip_serializing_if="Option::is_none")] pub debug_view:Option<String>}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct ReconstructionDebugView {pub id:&'static str,pub label:&'static str}
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct ReconstructionAvailability {pub id:&'static str,pub label:&'static str,pub state:&'static str,pub selectable:bool,pub diagnostic:String,pub aa_locked:bool,pub native_scale:bool,pub debug_views:Vec<ReconstructionDebugView>}
