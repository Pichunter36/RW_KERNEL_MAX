//! MAT-1B: pinned image-entry leases. This is not a decoder, a Pilot client,
//! nor a complete GPU snapshot. Provider owns scope/permission checks and must
//! supply the accepted immutable revision, not a current-revision substitute.
use crate::{diagnostic, validate_texture_metadata};
use crate::contracts::{Diagnostic, Material, PinnedTextureRef, ResourceScope, Texture};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::Arc};

/// Trusted host adapter returns descriptor identity and entry-specific SHA-256
/// separately: RWResourceDescriptor.contentHash is producer-defined, not an
/// assumption about the checksum of a single image file.
pub struct TexturePayload {
    pub reference: PinnedTextureRef,
    pub descriptor_content_hash: String,
    pub image_sha256: String,
    pub metadata: Texture,
    pub bytes: Arc<[u8]>,
}
pub trait TextureResourceProvider {
    /// Must bound allocation by max_encoded_bytes before materialization.
    fn resolve_texture(&self, reference: &PinnedTextureRef, max_encoded_bytes: usize)
        -> Result<TexturePayload, Diagnostic>;
}
#[derive(Clone)]
pub struct TextureLease(Arc<TexturePayload>);
impl TextureLease {
    pub fn reference(&self) -> &PinnedTextureRef { &self.0.reference }
    pub fn metadata(&self) -> &Texture { &self.0.metadata }
    pub fn bytes(&self) -> &[u8] { &self.0.bytes }
    pub fn entry_sha256(&self) -> &str { &self.0.image_sha256 }
    pub fn descriptor_content_hash(&self) -> &str { &self.0.descriptor_content_hash }
}
/// Immutable dependency set, not an executable material or a decoded image.
#[derive(Clone)]
pub struct ResolvedTextureSet {
    entries: BTreeMap<String, TextureLease>,
    fingerprint: String,
    encoded_bytes: usize,
}
impl ResolvedTextureSet {
    pub fn get(&self, slot: &str) -> Option<&TextureLease> { self.entries.get(slot) }
    pub fn entries(&self) -> &BTreeMap<String, TextureLease> { &self.entries }
    pub fn fingerprint(&self) -> &str { &self.fingerprint }
    pub fn encoded_bytes(&self) -> usize { self.encoded_bytes }
}
fn safe_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
pub fn validate_pinned_texture_ref(r: &PinnedTextureRef) -> Result<(), Diagnostic> {
    let valid_scope = match &r.scope {
        ResourceScope::Self_ => r.library_uid.is_none(),
        ResourceScope::Library => r.library_uid.as_ref().map_or(false, |s| s.starts_with("lib_") && s.len() > 4 && safe_id(s)),
    };
    if !valid_scope || !safe_id(&r.resource_uid) || r.accepted_revision == 0 || r.accepted_revision > 9_007_199_254_740_991 {
        return Err(diagnostic("TEXTURE_REF_INVALID", "textureRef", "Expected scoped resource identity and explicit accepted revision"));
    }
    Ok(())
}
fn check_payload(r: &PinnedTextureRef, p: &TexturePayload, remaining: usize) -> Result<(), Diagnostic> {
    if &p.reference != r { return Err(diagnostic("TEXTURE_REVISION_MISMATCH", "textureRef", "Provider returned a different resource or revision")); }
    validate_texture_metadata(&p.metadata)?;
    if p.descriptor_content_hash.is_empty() || p.descriptor_content_hash.len() > 256 || p.descriptor_content_hash.chars().any(char::is_control) {
        return Err(diagnostic("TEXTURE_DESCRIPTOR_HASH_INVALID", "contentHash", "Missing or invalid producer content identity"));
    }
    if p.bytes.is_empty() || p.bytes.len() > remaining {
        return Err(diagnostic("TEXTURE_BUDGET_EXCEEDED", "imageEntry", "Encoded texture exceeds remaining byte budget"));
    }
    let signature_ok = match p.metadata.encoding.as_str() {
        "png" => p.bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpeg" => p.bytes.starts_with(&[0xff,0xd8,0xff]) && p.bytes.ends_with(&[0xff,0xd9]),
        _ => false,
    };
    if !signature_ok { return Err(diagnostic("TEXTURE_SIGNATURE_INVALID", "imageEntry", "Image signature does not match metadata")); }
    let actual = format!("{:x}", Sha256::digest(&p.bytes[..]));
    if actual != p.image_sha256 { return Err(diagnostic("TEXTURE_ENTRY_HASH_MISMATCH", "imageEntry", "Entry bytes do not match pinned SHA-256")); }
    Ok(())
}
/// Resolve one exact revision through the same admission boundary as material dependencies.
pub fn resolve_texture_lease(reference: &PinnedTextureRef, provider: &dyn TextureResourceProvider, max_encoded_bytes: usize) -> Result<TextureLease, Diagnostic> {
    validate_pinned_texture_ref(reference)?;
    let payload = provider.resolve_texture(reference, max_encoded_bytes)?;
    check_payload(reference, &payload, max_encoded_bytes)?;
    Ok(TextureLease(Arc::new(payload)))
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Identity<'a> {
    reference: &'a PinnedTextureRef,
    descriptor_content_hash: &'a str,
    image_sha256: &'a str,
    metadata: &'a Texture,
}
/// Resolve all declared image dependencies transactionally. Failure releases
/// acquired leases and returns no partial snapshot. Multiple slots referring
/// to the same pinned resource share bytes and count once against the budget.
pub fn resolve_texture_dependencies(material: &Material, provider: &dyn TextureResourceProvider,
    max_encoded_bytes: usize) -> Result<ResolvedTextureSet, Diagnostic> {
    if material.contract != "rw.material/1.0" || material.textures.len() > 256 {
        return Err(diagnostic("TEXTURE_SET_INVALID", "textures", "Unsupported material contract or too many declared image slots"));
    }
    let mut entries = BTreeMap::new();
    let mut acquired: BTreeMap<PinnedTextureRef, TextureLease> = BTreeMap::new();
    let mut used = 0usize;
    for (slot, value) in &material.textures {
        if !safe_id(slot) { return Err(diagnostic("TEXTURE_SLOT_INVALID", slot, "Invalid slot identifier")); }
        let reference: PinnedTextureRef = serde_json::from_value(value.clone()).map_err(|e| diagnostic("TEXTURE_REF_INVALID", slot, &e.to_string()))?;
        validate_pinned_texture_ref(&reference)?;
        let lease = if let Some(lease) = acquired.get(&reference) { lease.clone() } else {
            let remaining = max_encoded_bytes - used;
            let p = provider.resolve_texture(&reference, remaining)?;
            check_payload(&reference, &p, remaining)?;
            used += p.bytes.len();
            let lease = TextureLease(Arc::new(p));
            acquired.insert(reference, lease.clone()); lease
        };
        entries.insert(slot.clone(), lease);
    }
    let identities: BTreeMap<&str, Identity<'_>> = entries.iter().map(|(slot, lease)| (slot.as_str(), Identity {
        reference: lease.reference(), descriptor_content_hash: lease.descriptor_content_hash(), image_sha256: lease.entry_sha256(), metadata: lease.metadata(),
    })).collect();
    let bytes = serde_json::to_vec(&identities).map_err(|e| diagnostic("TEXTURE_IDENTITY_SERIALIZE", "textures", &e.to_string()))?;
    let mut hash = Sha256::new(); hash.update(b"rw.texture-dependencies/1.0\0"); hash.update(bytes);
    let fingerprint = format!("{:x}", hash.finalize());
    Ok(ResolvedTextureSet { entries, fingerprint, encoded_bytes: used })
}
