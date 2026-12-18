//! TX.5A: immutable borrowed staging boundary. No FFI, GPU allocation or IO.
use crate::compiled_texture::{validate_artifact, ArtifactBudget, CompiledTextureArtifact, Hash256};
use crate::typed_texture::{MipLayout, TextureHeader, TextureResult};

/// The validated source remains borrowed for the entire staging operation.
/// Keep request/semantic metadata on the Rust side; this is physical upload only.
#[derive(Debug)]
pub struct NativeArtifactStage<'a> {
    artifact: &'a CompiledTextureArtifact,
}
impl<'a> NativeArtifactStage<'a> {
    pub fn new(artifact: &'a CompiledTextureArtifact, budget: ArtifactBudget) -> TextureResult<Self> {
        if matches!(artifact.request().mip,crate::compiled_texture::MipRecipe::Physical(_)){return Err("RW_TX_PHYSICAL_TARGET_UNQUALIFIED");}
        validate_artifact(artifact.request(), artifact.descriptor(), artifact.payload(), budget)?;
        Ok(Self { artifact })
    }
    // A CompiledTextureArtifact is sealed or verified at construction and has
    // no mutable payload access. Recheck carrier budget in the packet builder,
    // not the identical payload hash on every resident preview frame.
    pub(crate) fn from_immutable(artifact: &'a CompiledTextureArtifact) -> Self { Self { artifact } }
    pub fn header(&self) -> &TextureHeader { &self.artifact.descriptor().header }
    pub fn mips(&self) -> &[MipLayout] { &self.artifact.descriptor().mips }
    pub fn payload(&self) -> &[u8] { self.artifact.payload() }
    pub fn compile_key(&self) -> &Hash256 { &self.artifact.descriptor().compile_key }
    pub fn payload_sha256(&self) -> &Hash256 { &self.artifact.descriptor().payload_sha256 }
    /// QA transport prefix only: fixed LE fields, no raw struct/pointer bytes.
    /// Append the borrowed payload verbatim. Not a public persistent format.
    pub fn probe_prefix(&self) -> Vec<u8> {
        let h = self.header();
        let mut b = Vec::with_capacity(144 + 40 * self.mips().len());
        b.extend_from_slice(b"RWSTAGE1");
        for v in [h.version,h.struct_size,h.format,h.encoding,h.width,h.height,h.mip_count,h.reserved] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&h.payload_bytes.to_le_bytes());
        b.extend_from_slice(&h.source_identity);
        b.extend_from_slice(self.compile_key());
        b.extend_from_slice(self.payload_sha256());
        for m in self.mips() {
            for v in [m.level,m.width,m.height,m.row_count] { b.extend_from_slice(&v.to_le_bytes()); }
            for v in [m.offset,m.row_bytes,m.byte_count] { b.extend_from_slice(&v.to_le_bytes()); }
        }
        b
    }
}
