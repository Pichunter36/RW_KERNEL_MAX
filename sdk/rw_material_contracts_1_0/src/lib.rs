//! Portable authoring DTOs. No editor, GPU or resource-service dependency.
//! Alpha wire: unsupported fields are retained, not executed.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LegacyMaterial {
    pub id: String,
    pub name: String,
    pub category: String,
    pub color: String,
    pub metallic: f64,
    pub roughness: f64,
    pub clearcoat: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub emission_strength: f64,
    #[serde(default,skip_serializing_if = "Option::is_none")]
    pub emission_color: Option<String>,
}
fn is_zero(v: &f64) -> bool { *v == 0.0 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Material {
    pub contract: String,
    pub material_id: String,
    pub name: String,
    pub model: String,
    pub model_version: String,
    pub profile: String,
    pub working_color_space: String,
    #[serde(default)] pub inputs: BTreeMap<String, Value>,
    #[serde(default)] pub textures: BTreeMap<String, Value>,
    #[serde(default)] pub mappings: BTreeMap<String, Mapping>,
    #[serde(flatten)] pub extensions: BTreeMap<String, Value>,
}
/// Typed input discriminator. Raw values are retained in Material for round-trip
/// of unimplemented graph/extension kinds; compilation must validate first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum MaterialInput {
    Constant { value: Value },
    #[serde(rename_all = "camelCase")]
    Texture { texture_key: String, channels: String, mapping_slot: String,
        #[serde(default)] factor: Option<Value>, #[serde(default)] bias: Option<Value>,
        #[serde(default)] sampler: Option<Value> },
    #[serde(rename_all = "camelCase")]
    Graph { graph_ref: Value, output_port: String },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Texture {
    pub contract: String, pub kind: String, pub image_entry: String,
    pub encoding: String, pub width: u32, pub height: u32,
    pub channels: u8, pub bit_depth: u8, pub color_encoding: String,
    pub alpha_semantics: String, pub orientation: String,
    #[serde(flatten)] pub extensions: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mapping {
    pub contract: String, pub mode: String, pub space: String,
    pub uv_set: Option<u32>, pub uv_domain: Option<String>,
    pub repeat_size_m: Option<[f64; 2]>, pub offset_m: Option<[f64; 2]>,
    pub rotation_rad: Option<f64>,
    #[serde(flatten)] pub extensions: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Target {
    #[serde(rename_all = "camelCase")] HostObject { object_id: String },
    #[serde(rename_all = "camelCase")] MeshPart { mesh_node_id: String, part_id: String },
    #[serde(rename_all = "camelCase")] SurfaceGroup { mesh_node_id: String, part_id: String, surface_group_id: String },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Binding {
    pub contract: String, pub target: Target,
    pub material_ref: Option<Value>, pub surface_id: Option<String>,
    #[serde(default)] pub mapping_overrides: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic { pub code: String, pub path: String, pub message: String }
/// Initial GPU-neutral resolved legacy packet, not a native ABI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyEvaluation {
    pub material_id: String, pub base_color_linear: [f64; 3],
    pub metallic: f64, pub roughness: f64, pub clearcoat: f64,
    pub emission_strength: f64,
    #[serde(default,skip_serializing_if = "Option::is_none")]
    pub emission_color_linear: Option<[f64;3]>,
}

/// Frozen subset of RWResourceRef 0.3. Authoring may omit acceptedRevision,
/// but a material snapshot must pin it explicitly; never resolve "latest".
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ResourceScope { #[serde(rename = "SELF")] Self_, Library }
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PinnedTextureRef {
    pub scope: ResourceScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_uid: Option<String>,
    pub resource_uid: String,
    pub accepted_revision: u64,
}

pub mod prepared;

pub mod physical_field;
