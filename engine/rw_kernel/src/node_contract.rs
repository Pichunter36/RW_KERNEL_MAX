//! Node module contract: types and limits belong to providers; graph stores only instances.
use serde::{Serialize,Deserialize};
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase")]
pub struct PortGroup {pub group_key:String,pub label:String,pub accepted_types:Vec<String>,pub min_count:u16,pub max_count:u16}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase")]
pub struct PortInstance {pub node_id:String,pub group_key:String,pub port_uid:String,pub label:String}
impl PortInstance {pub fn primary(node:&str)->Self{Self{node_id:node.into(),group_key:"bodies".into(),port_uid:"port_0001".into(),label:"Body 1".into()}}}
