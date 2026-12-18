//! RW_RENDER_CONTRACTS/0.8 — independent Rust value types.
//! No RW_KERNEL, GPU backend or editor dependency. Typed JSON wire belongs here.
pub mod legacy_gpu_scene;
pub mod wire;
pub mod wire_interaction;
pub mod reconstruction;

pub const RENDER_CONTRACT: &str = "rw.render/0.8";
pub const ABI_MAJOR: u16 = 0;
pub const ABI_MINOR: u16 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionKind { Orthographic, Perspective }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameUnits { Millimetres }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameHandedness { RightHanded }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameUpAxis { Z }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhysicalRect { pub x: f64, pub y: f64, pub width: u32, pub height: u32 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewportState {
    pub epoch: u64,
    pub physical: PhysicalRect,
    pub dpr: f64,
    pub projection_kind: ProjectionKind,
    pub view_matrix: [f64; 16],
    pub projection_matrix: [f64; 16],
}
impl ViewportState {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.physical.width == 0 || self.physical.height == 0 ||
           self.physical.width > 32768 || self.physical.height > 32768 ||
           !self.physical.x.is_finite() || !self.physical.y.is_finite() ||
           !self.dpr.is_finite() || self.dpr <= 0.0 || self.dpr > 16.0 ||
           self.view_matrix.iter().chain(self.projection_matrix.iter()).any(|v| !v.is_finite()) {
            return Err("RW_RENDER_VIEWPORT_INVALID");
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct RenderEpochs { pub geometry: u64, pub transform: u64, pub appearance: u64 }
#[derive(Clone, Debug, PartialEq)]
pub struct MeshDto { pub id: String, pub positions_mm: Vec<[f64; 3]>, pub triangles: Vec<[u32; 3]> }
#[derive(Clone, Debug, PartialEq)]
pub struct InstanceDto { pub id: String, pub mesh_id: String, pub transform: [f64; 16], pub material_id: Option<String> }
#[derive(Clone, Debug, PartialEq)]
pub struct RenderSceneSnapshot { pub revision: u64, pub epochs: RenderEpochs, pub meshes: Vec<MeshDto>, pub instances: Vec<InstanceDto> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeltaKind { MeshUpsert, MeshRemove, InstanceUpsert, InstanceRemove, InstanceTransform, InstanceVisibility, MaterialUpsert, MaterialRemove, LightUpsert, LightRemove }
#[derive(Clone, Debug, PartialEq)]
pub struct SceneDelta { pub base_revision: u64, pub revision: u64, pub operation: DeltaKind, pub object_id: String }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlaySpace { World, Screen }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayKind { Line, Polyline, Arc, Marker, Bounds, Gizmo, Grid, LabelAnchor }
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayCommand { pub id: String, pub kind: OverlayKind, pub space: OverlaySpace, pub priority: u32 }
#[derive(Clone, Debug, PartialEq)]
pub struct PickRequest { pub viewport_id: String, pub viewport_epoch: u64, pub pointer_epoch: u64, pub xy_physical: [f64; 2] }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_4k_viewport_is_a_portable_value() {
        let v=ViewportState{ epoch:1, physical:PhysicalRect{x:0.0,y:0.0,width:3840,height:2160},
          dpr:2.0, projection_kind:ProjectionKind::Orthographic,
          view_matrix:[0.0;16],projection_matrix:[0.0;16] };
        assert!(v.validate().is_ok());
        assert_eq!(RENDER_CONTRACT,"rw.render/0.8");
    }
    #[test]
    fn rejects_zero_sized_targets() {
        let v=ViewportState{ epoch:0,physical:PhysicalRect{x:0.0,y:0.0,width:0,height:2160},
          dpr:1.0,projection_kind:ProjectionKind::Orthographic,
          view_matrix:[0.0;16],projection_matrix:[0.0;16] };
        assert_eq!(v.validate(),Err("RW_RENDER_VIEWPORT_INVALID"));
    }
}
