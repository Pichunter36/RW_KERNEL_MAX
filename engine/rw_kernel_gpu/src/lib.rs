//! RW_KERNEL_GPU — editor-independent GPU frontend and pluggable backend API.
//!
//! Dependency direction: rw_kernel_gpu -> rw_render_contracts (portable DTO).
//! RW_KERNEL itself imports no GPU types; RW_KERNEL_MAX is only an optional client.
//! All device-specific code is in loadable native modules (DXR, future OptiX).
//!
//! The N1 implementation provides a real D3D12 DXR capability probe via the
//! separately compiled DXR plugin. It must not claim ray dispatch readiness.
pub mod raster_input;
pub mod texture_input;
pub mod typed_texture;
pub mod compiled_texture;
pub mod compiled_texture_dds;
pub mod compiled_texture_cas;
pub mod compiled_texture_staging;
pub mod compiled_texture_ffi;
pub mod compiled_texture_preview;
pub mod compiled_material_packet;
pub mod material_execution;
pub mod property_index_table;
pub mod material_mesh;
pub mod regional_material;
pub mod gas_transport;
pub mod shading_frames;
pub mod photometric_emitters;
pub mod reconstruction;
pub mod diagnostics;
pub mod final_denoise;
mod module_abi;
mod registry;
mod scene_build;
mod frame_render;
mod progressive_session;
mod binary_frame;
mod photoreal_policy;
mod photoreal_scene;
pub use module_abi::{GpuProbeV1, GPU_ABI_VERSION, GPU_CAP_DEVICE, GPU_CAP_DXR, GPU_CAP_OPTIX,
    GPU_CAP_BLAS_TLAS, GPU_CAP_RENDER_FRAME};
pub use scene_build::GpuBuildReport;
pub use frame_render::{GpuDebugFrame,GpuCamera,GpuInstanceTransform,
    GpuIncrementalDiagnostic,GpuIncrementalUpdateReport,PersistentGpuScene,
    GpuCompositionPresentReport};
pub use binary_frame::{encode_binary_frame,decode_binary_frame,BINARY_FRAME_CONTRACT,BINARY_FRAME_MAGIC};
pub use progressive_session::{GpuProgressiveSession,GpuSessionFrame,GpuFrameTrace,GpuOrbitView,DEFAULT_SESSION_SAMPLES,MAX_SESSION_SAMPLES};
pub use photoreal_policy::{PhotorealQuality,PhotorealFramePolicy,RenderEpochs,PHOTOREAL_POLICY_CONTRACT};
pub use photoreal_scene::{PhotorealRenderSnapshot,PhotorealMesh,PhotorealInstance,
    PhotorealMaterial,PhotorealLight,PhotorealLightKind,PORTABLE_SCENE_CONTRACT};
pub use registry::{GpuBackendInfo, GpuModuleRegistry, GpuScenePlan, BlasPlan,
    TlasPlan, make_scene_plan, dxr_instance_transform};

use rw_render_contracts::legacy_gpu_scene::{NativeRenderAppearance, NativeRenderScene};

/// Backend abstraction for standalone game/editing clients. Future backends
/// implement this without modifying RW_KERNEL or RW_KERNEL_MAX.
pub trait RenderBackend: Send + Sync {
    fn id(&self) -> &str;
    fn probe(&self) -> GpuBackendInfo;
    fn prepare(&mut self, scene: &NativeRenderScene,
        appearance: &NativeRenderAppearance) -> Result<(), String>;
    fn render(&mut self, request: &RenderRequest) -> Result<RenderFrame, String>;
}

#[derive(Debug, Clone)]
pub struct RenderRequest {
    pub scene_revision: u64,
    pub width: u32,
    pub height: u32,
    pub sample_budget: u32,
    pub camera_revision: u64,
}
impl RenderRequest {
    pub fn validate(&self) -> Result<(), String> {
        if self.width == 0 || self.height == 0 || self.width > 8192 || self.height > 8192
            || self.sample_budget == 0 || self.sample_budget > 4096
            || u64::from(self.width) * u64::from(self.height) > 16_777_216 {
            return Err("RW_GPU_RENDER_BUDGET_INVALID".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct RenderFrame {
    pub scene_revision: u64,
    pub camera_revision: u64,
    pub width: u32,
    pub height: u32,
    pub samples: u32,
    /// RGBA8 output only after a real backend readback and tone mapping.
    pub rgba8: Vec<u8>,
}
impl RenderFrame {
    pub fn validate(&self) -> Result<(), String> {
        let expected = u64::from(self.width) * u64::from(self.height) * 4;
        if expected > usize::MAX as u64 || self.rgba8.len() as u64 != expected {
            return Err("RW_GPU_FRAME_SIZE_INVALID".into());
        }
        Ok(())
    }
}
