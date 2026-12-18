//! Host-independent material core, MAT-1A. No claim of OpenPBR execution.
pub use rw_material_contracts as contracts;
pub mod resources;
pub mod catalog_metadata;
pub mod project_library;
pub mod revision_binding;
pub mod project_textures;
pub mod source_system;
pub mod texture;
pub mod semantic_mips;
/// Private Stage III POC API; not a persisted or renderer contract.
pub mod material_ir;
use contracts::{Diagnostic, LegacyEvaluation, LegacyMaterial, Material, MaterialInput, Mapping, Binding, Texture};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const CATALOG_JSON: &str = include_str!("../resources/builtin_surface_v2.json");
pub mod material_definition;
fn diagnostic(code: &str, path: &str, message: &str) -> Diagnostic {
    Diagnostic { code: code.into(), path: path.into(), message: message.into() }
}
fn valid_id(id: &str) -> bool {
    id.split_once(':').map_or(false, |(prefix, body)| {
        (prefix == "builtin" || prefix == "user") && !body.is_empty() && body.len() <= 128 &&
        body.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    })
}
fn bounded(v: f64, min: f64, max: f64) -> bool { v.is_finite() && v >= min && v <= max }
pub fn validate_legacy(m: &LegacyMaterial) -> Result<(), Diagnostic> {
    if !valid_id(&m.id) || m.name.trim().is_empty() || m.name.chars().count() > 64 || m.category.chars().count() > 32 {
        return Err(diagnostic("MATERIAL_IDENTITY_INVALID", "id", "Invalid legacy identity"));
    }
    if m.color.len() != 7 || !m.color.starts_with('#') || !m.color.as_bytes()[1..].iter().all(|c| c.is_ascii_hexdigit()) {
        return Err(diagnostic("MATERIAL_COLOR_INVALID", "color", "Expected sRGB hex"));
    }
    if m.emission_color.as_ref().is_some_and(|c|c.len()!=7||!c.starts_with('#')||!c.as_bytes()[1..].iter().all(|x|x.is_ascii_hexdigit())) {return Err(diagnostic("MATERIAL_COLOR_INVALID", "emissionColor", "Expected sRGB hex"));}
    for (path, value, min, max) in [("metallic", m.metallic, 0.0, 1.0), ("roughness", m.roughness, 0.04, 1.0), ("clearcoat", m.clearcoat, 0.0, 1.0), ("emissionStrength", m.emission_strength, 0.0, 16.0)] {
        if !bounded(value, min, max) { return Err(diagnostic("MATERIAL_INPUT_INVALID", path, "Out of legacy range")); }
    }
    Ok(())
}
pub fn catalog() -> Result<Vec<LegacyMaterial>, Diagnostic> { material_definition::catalog_carriers() }
pub fn migrate_legacy(m: &LegacyMaterial) -> Result<Material, Diagnostic> {
    validate_legacy(m)?;
    // Preserve exact authoring parameters and legacy semantics; never reinterpret as cd/m².
    let mut extensions = BTreeMap::new();
    extensions.insert("legacyAppearance".into(), serde_json::to_value(m).map_err(|e| diagnostic("MATERIAL_SERIALIZE", "legacyAppearance", &e.to_string()))?);
    Ok(Material { contract: "rw.material/1.0".into(), material_id: m.id.clone(), name: m.name.clone(),
        model: "rw_legacy_surface".into(), model_version: "0.5".into(), profile: "rw.legacy.surface/0.5".into(),
        working_color_space: "linear-srgb".into(), inputs: BTreeMap::new(), textures: BTreeMap::new(), mappings: BTreeMap::new(), extensions })
}
pub fn evaluate_legacy(m: &Material) -> Result<LegacyEvaluation, Diagnostic> {
    if m.contract != "rw.material/1.0" || m.model != "rw_legacy_surface" || m.profile != "rw.legacy.surface/0.5" || m.model_version != "0.5" || m.working_color_space != "linear-srgb" || !m.inputs.is_empty() || !m.textures.is_empty() || !m.mappings.is_empty() || m.extensions.len() != 1 {
        return Err(diagnostic("MATERIAL_PROFILE_UNSUPPORTED", "profile", "Only exact legacy constants are executable"));
    }
    let original: LegacyMaterial = serde_json::from_value(m.extensions.get("legacyAppearance").cloned().unwrap_or(Value::Null)).map_err(|e| diagnostic("MATERIAL_LEGACY_INVALID", "legacyAppearance", &e.to_string()))?;
    validate_legacy(&original)?;
    if m.material_id != original.id || m.name != original.name { return Err(diagnostic("MATERIAL_IDENTITY_MISMATCH", "materialId", "Legacy identity differs")); }
    let decode = |color:&str| [1, 3, 5].map(|i| {
        let x = u8::from_str_radix(&color[i..i+2], 16).unwrap() as f64 / 255.0;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    });
    Ok(LegacyEvaluation { material_id: original.id, base_color_linear: decode(&original.color), metallic: original.metallic, roughness: original.roughness, clearcoat: original.clearcoat, emission_strength: original.emission_strength, emission_color_linear: original.emission_color.as_deref().map(decode) })
}
/// Authoring inspection, not OpenPBR NodeDef validation. Fail closed until upstream pin.
pub fn validate_material(m: &Material) -> Vec<Diagnostic> {
    if m.model == "rw_legacy_surface" { return evaluate_legacy(m).err().into_iter().collect(); }
    let mut out = vec![diagnostic("MATERIAL_PROFILE_UNSUPPORTED", "profile", "OpenPBR execution not enabled in MAT-1A")];
    if m.contract != "rw.material/1.0" { out.push(diagnostic("MATERIAL_CONTRACT_UNSUPPORTED", "contract", "Unknown wire")); }
    for (name, input) in &m.inputs {
        match serde_json::from_value::<MaterialInput>(input.clone()) {
            Ok(MaterialInput::Texture { texture_key, mapping_slot, .. }) => {
                if !m.textures.contains_key(&texture_key) { out.push(diagnostic("TEXTURE_MISSING", name, "Texture key not declared")); }
                if !m.mappings.contains_key(&mapping_slot) { out.push(diagnostic("MAPPING_MISSING", name, "Mapping slot not declared")); }
            }
            Ok(_) => (),
            Err(_) => out.push(diagnostic("MATERIAL_INPUT_UNSUPPORTED", name, "Input retained, not executable")),
        }
    }
    out
}
/// Metric UV transform; no GPU texture evaluation yet. Unsupported mappings fail closed.
pub fn metric_uv(mapping: &Mapping, uv: [f64;2]) -> Result<[f64;2], Diagnostic> {
    let error = || diagnostic("MAPPING_UNSUPPORTED", "mapping", "Expected finite metric UV mapping");
    if mapping.contract != "rw.mapping/1.0" || mapping.mode != "uv" || mapping.space != "uv" || mapping.uv_domain.as_deref() != Some("metric-m") || mapping.uv_set.is_none() || !mapping.extensions.is_empty() { return Err(error()); }
    let s = mapping.repeat_size_m.ok_or_else(error)?;
    let offset = mapping.offset_m.unwrap_or([0.0, 0.0]);
    let angle = mapping.rotation_rad.unwrap_or(0.0);
    if !s.iter().all(|v| v.is_finite() && *v > 0.0) || !uv.iter().chain(offset.iter()).all(|v| v.is_finite()) || !angle.is_finite() { return Err(error()); }
    let (sin, cos) = angle.sin_cos();
    let x = uv[0] + offset[0]; let y = uv[1] + offset[1];
    let result = [(cos*x-sin*y)/s[0], (sin*x+cos*y)/s[1]];
    if !result.iter().all(|v| v.is_finite()) { return Err(error()); }
    Ok(result)
}
pub fn validate_binding(b: &Binding) -> Result<(), Diagnostic> {
    if b.contract != "rw.material.binding/1.0" || b.material_ref.is_some() == b.surface_id.is_some() || b.surface_id.as_ref().map_or(false, |s| s.trim().is_empty()) || b.material_ref.as_ref().map_or(false, |v| !v.is_object()) {
        return Err(diagnostic("BINDING_INVALID", "binding", "Exactly one material reference or surface ID required"));
    }
    let target = serde_json::to_value(&b.target).map_err(|e| diagnostic("BINDING_INVALID", "target", &e.to_string()))?;
    if target.as_object().map_or(true, |obj| obj.values().any(|v| v.as_str().map_or(true, |s| s.trim().is_empty() || s.len()>256))) { return Err(diagnostic("BINDING_TARGET_INVALID", "target", "Empty or oversized semantic ID")); }
    Ok(())
}
/// Deterministic hash for a single validated legacy material, not a full resource snapshot.
pub fn legacy_fingerprint(m: &Material) -> Result<String, Diagnostic> {
    evaluate_legacy(m)?;
    let original: LegacyMaterial = serde_json::from_value(m.extensions["legacyAppearance"].clone()).map_err(|e| diagnostic("MATERIAL_SERIALIZE", "material", &e.to_string()))?;
    let bytes = serde_json::to_vec(&original).map_err(|e| diagnostic("MATERIAL_SERIALIZE", "material", &e.to_string()))?;
    let mut hash = Sha256::new();
    hash.update(b"rw.legacy.surface/0.5\0");
    hash.update(bytes);
    Ok(format!("{:x}", hash.finalize()))
}

/// Validate metadata shape only; decoder, resource lease and actual image bytes
/// must be checked at the later resolve/import boundary.
pub fn validate_texture_metadata(t: &Texture) -> Result<(), Diagnostic> {
    let fail = || diagnostic("TEXTURE_METADATA_INVALID", "texture", "Unsupported or invalid texture descriptor");
    if t.contract != "rw.texture/1.0" || t.kind != "image2d" || !matches!(t.encoding.as_str(), "png" | "jpeg") || !matches!(t.color_encoding.as_str(), "srgb" | "linear-srgb" | "data") || !matches!(t.alpha_semantics.as_str(), "straight" | "none") || t.orientation != "top-left" || !t.extensions.is_empty() { return Err(fail()); }
    if t.width == 0 || t.height == 0 || t.width > 16384 || t.height > 16384 || !(1..=4).contains(&t.channels) || !matches!(t.bit_depth, 8 | 16) || (t.encoding == "jpeg" && (t.bit_depth != 8 || !matches!(t.channels, 1 | 3))) || (t.alpha_semantics == "straight" && !matches!(t.channels, 2 | 4)) || u64::from(t.width)*u64::from(t.height)*u64::from(t.channels)*u64::from(t.bit_depth/8) > 512*1024*1024 { return Err(fail()); }
    if t.image_entry.len()>512 || t.image_entry.split('/').any(|part| part.is_empty() || part == "." || part == ".." || !part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))) { return Err(fail()); }
    Ok(())
}

pub mod prepare;

pub mod generator_sources;
pub mod material_graph;

pub mod surface_profile;
pub mod smart_bundle;
pub mod property_pipeline;
pub mod property_transport;
pub mod optical_reference;
pub mod optical_path;
