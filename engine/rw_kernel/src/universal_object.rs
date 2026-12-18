//! Canonical runtime object schema for RW_KERNEL_MAX 0.3.0.
//! No legacy SceneNode, polymorphic enum of fixed object types, or migration code.
//! Unknown provider payload remains JSON with no normalization or attempted evaluation.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use crate::operation_graph::OperationGraph;

fn default_schema_version() -> u32 { 1 }
fn default_document_schema() -> String { "rw.kernel.max.document/0.3".into() }
fn default_color() -> [f32; 3] { [0.58, 0.60, 0.63] }
fn default_scale() -> [f64; 3] { [1.0; 3] }
fn default_visible() -> bool { true }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ObjectRecord {
    pub id: String,
    pub name: String,
    pub type_id: String,
    pub provider_id: String,
    #[serde(default = "default_schema_version")] pub schema_version: u32,
    #[serde(default)] pub payload: Value,
    #[serde(default)] pub metadata: Value,
    #[serde(default, skip_serializing_if="Option::is_none")] pub construction: Option<OperationGraph>,
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")] pub graph_parameter_values:BTreeMap<String,Value>,
    pub parent: Option<String>,
    #[serde(default = "default_visible")] pub visible: bool,
    #[serde(default)] pub position: [f64; 3],
    #[serde(default)] pub rotation: [f64; 3],
    #[serde(default = "default_scale")] pub scale: [f64; 3],
    #[serde(default)] pub pivot: [f64; 3],
    #[serde(default = "default_color")] pub display_color: [f32; 3],
    #[serde(flatten, default)] pub extensions: std::collections::BTreeMap<String, Value>,
}

impl ObjectRecord {
    /// Type and provider identities are data supplied by a registry or document loader.
    /// ObjectRecord does not link to any concrete runtime or geometry representation.
    pub fn create(id:String,name:String,type_id:String,provider_id:String,payload:Value)->Self{
        Self{id,name,type_id,provider_id,payload,schema_version:1,metadata:serde_json::json!({}),
            construction:None,graph_parameter_values:BTreeMap::new(),parent:None,visible:true,position:[0.;3],rotation:[0.;3],scale:[1.;3],pivot:[0.;3],
            display_color:default_color(),extensions:std::collections::BTreeMap::new()}
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectDocument {
    #[serde(default = "default_document_schema")] pub schema: String,
    pub objects: Vec<ObjectRecord>,
    pub next_id: u64,
    pub revision: u64,
}
impl Default for ObjectDocument {
    fn default() -> Self { Self {schema: default_document_schema(),objects:Vec::new(),next_id:0,revision:0} }
}
impl ObjectDocument {
    pub fn insert(&mut self,name:&str,type_id:&str,provider_id:&str,payload:Value)->String{
        self.next_id+=1;
        let id=format!("obj_{:04}",self.next_id);
        self.objects.push(ObjectRecord::create(id.clone(),name.into(),type_id.into(),provider_id.into(),payload));
        self.revision+=1;id
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn document_starts_empty(){assert!(ObjectDocument::default().objects.is_empty());}
    #[test] fn object_identity_is_provider_agnostic(){
        let mut d=ObjectDocument::default();d.insert("Cube","sample.box","sample.provider",serde_json::json!({"parameters":[3,4]}));
        assert_eq!(d.objects[0].type_id,"sample.box");assert_eq!(d.objects[0].payload["parameters"][0],3);
    }
    #[test] fn unknown_payload_roundtrip_untouched(){
        let raw=serde_json::json!({"nested":{"future":[true,{"density":1.5}]},"binaryRef":"assets/vdb"});
        let mut doc=ObjectDocument::default();let id=doc.insert("Volume","future.vdb","mod.vdb",raw.clone());
        let entry=doc.objects.iter_mut().find(|o|o.id==id).unwrap();entry.position=[4.,5.,6.];
        let loaded:ObjectDocument=serde_json::from_str(&serde_json::to_string(&doc).unwrap()).unwrap();
        assert_eq!(loaded.schema,"rw.kernel.max.document/0.3");assert_eq!(loaded.objects[0].payload,raw);
        assert_eq!(loaded.objects[0].provider_id,"mod.vdb");assert_eq!(loaded.objects[0].position,[4.,5.,6.]);
    }
    #[test] fn unknown_object_extension_keys_are_preserved(){
        let source=serde_json::json!({"id":"third_party_01","name":"Rig","typeId":"future.rig","providerId":"external.rig",
            "schemaVersion":7,"payload":{"joints":["a","b"]},"metadata":{"note":"opaque"},"parent":null,"visible":true,
            "position":[0.,0.,0.],"rotation":[0.,0.,0.],"scale":[1.,1.,1.],"pivot":[0.,0.,0.],"displayColor":[0.5,0.25,0.75],
            "futureSetting":{"tune":[2,5]}});
        let entry:ObjectRecord=serde_json::from_value(source.clone()).unwrap();
        assert_eq!(serde_json::to_value(entry).unwrap(),source);
    }
    #[test] fn missing_provider_cannot_break_transform(){
        let mut d=ObjectDocument::default();d.insert("Missing","fictional.skeleton","mod.skeleton",serde_json::json!({"bones":[1,2]}));
        d.objects[0].position[0]+=10.;assert_eq!(d.objects[0].position[0],10.);
    }
}
