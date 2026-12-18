//! Renderer-neutral, in-process preparation DTOs. Not persisted authoring JSON,
//! not native shader layout. Images are already linear RGB or unmodified data.
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressMode { Repeat, Clamp, Mirror }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSemantic { Scalar, Color, TangentNormal }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureInterpretation { LinearColor, Data }
#[derive(Clone, Debug)]
pub struct PreparedMip { pub width: u32, pub height: u32, pub pixels: Arc<Vec<[f32;4]>> }
#[derive(Clone, Debug)]
pub struct PreparedImage {
    /// Hash of the verified entry plus interpretation, mip policy and descriptor.
    pub identity: String,
    pub interpretation: TextureInterpretation,
    pub levels: Vec<PreparedMip>,
}
#[derive(Clone, Debug)]
pub struct PreparedMap {
    pub image_index: usize,
    pub uv_set: u32,
    /// Texture UV = matrix * metric UV + translation (top-left orientation).
    pub matrix: [[f64;2];2],
    pub translation: [f64;2],
    pub wrap: [AddressMode;2],
    pub channels: [u8;3],
    pub factor: [f32;3],
    pub bias: [f32;3],
}
#[derive(Clone, Debug)]
pub enum PreparedValue { Constant([f32;3]), Map(PreparedMap) }
#[derive(Clone, Debug)]
pub struct PreparedInput { pub name: String, pub semantic: InputSemantic, pub value: PreparedValue }
/// Partial input preparation only. No NodeDef defaults, binding resolution or BSDF.
#[derive(Clone, Debug)]
pub struct PreparedInputs {
    pub material_id: String,
    pub fingerprint: String,
    pub images: Vec<PreparedImage>,
    pub inputs: Vec<PreparedInput>,
}
