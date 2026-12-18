#pragma once
#include <cstdint>

// RW_KERNEL_GPU plugin ABI v1. Fixed-width POD; no editor types, no COM pointers.
// Keep strictly compatible with src/module_abi.rs.
static constexpr uint32_t RW_GPU_BACKEND_ABI_VERSION = 1;
static constexpr uint32_t RW_GPU_CAP_DEVICE = 1u;
static constexpr uint32_t RW_GPU_CAP_DXR = 2u;
static constexpr uint32_t RW_GPU_CAP_BLAS_TLAS = 4u;
static constexpr uint32_t RW_GPU_CAP_RENDER_FRAME = 8u;
static constexpr uint32_t RW_GPU_CAP_OPTIX = 16u;

struct RwGpuProbeV1 {
    uint32_t size;
    uint32_t abi_version;
    uint32_t capability_flags;
    uint32_t dxr_tier;
    uint64_t dedicated_video_memory;
    uint32_t adapter_luid_low;
    int32_t adapter_luid_high;
    uint16_t adapter_name_utf16[128];
    uint8_t diagnostic_ascii[256];
};
static_assert(sizeof(RwGpuProbeV1) == 544, "GPU ABI layout mismatch");

// Native DLL implementation exports; consumers doing GetProcAddress may
// predefine RW_GPU_EXPORT as extern "C" to avoid EXE-side auto-export.
#ifndef RW_GPU_EXPORT
#ifdef _WIN32
#define RW_GPU_EXPORT extern "C" __declspec(dllexport)
#else
#define RW_GPU_EXPORT extern "C"
#endif
#endif
RW_GPU_EXPORT uint32_t rw_gpu_backend_abi_version() noexcept;
RW_GPU_EXPORT int32_t rw_gpu_backend_probe_v1(RwGpuProbeV1* out) noexcept;

// N1.1: additive ABI v1 hardware acceleration-structure build entry point.
// Caller owns all pointers until the synchronous call returns. The plugin
// copies geometry into GPU buffers before releasing the borrow. No COM/SDK
// or editor-specific representation crosses this C boundary.
struct RwGpuMeshV1 {
    uint64_t geometry_key;
    const float* positions_xyz; // packed xyz, local RW millimetres
    uint32_t vertex_count;
    const uint32_t* indices;
    uint32_t index_count;
};
struct RwGpuInstanceV1 {
    uint64_t geometry_key;
    float transform_3x4[12]; // row-major, instance -> world
    uint32_t instance_id;
    uint32_t flags; // must be zero in N1.1
};
struct RwGpuSceneBuildRequestV1 {
    uint32_t size;
    uint32_t abi_version;
    uint64_t scene_revision;
    uint32_t mesh_count;
    uint32_t instance_count;
    const RwGpuMeshV1* meshes;
    const RwGpuInstanceV1* instances;
    uint64_t max_gpu_bytes;
};
struct RwGpuSceneBuildResultV1 {
    uint32_t size;
    uint32_t abi_version;
    int32_t status; // 0=hardware completed, <0=failed; never fabricate success
    uint32_t blas_built;
    uint32_t tlas_instances;
    uint32_t reserved;
    uint64_t allocated_gpu_bytes;
    uint64_t uploaded_geometry_bytes;
    uint64_t fence_completed_value;
    uint8_t diagnostic_ascii[256];
};
static_assert(sizeof(RwGpuMeshV1) == 40, "GPU mesh ABI mismatch");
static_assert(sizeof(RwGpuInstanceV1) == 64, "GPU instance ABI mismatch");
static_assert(sizeof(RwGpuSceneBuildRequestV1) == 48, "GPU request ABI mismatch");
static_assert(sizeof(RwGpuSceneBuildResultV1) == 304, "GPU result ABI mismatch");
RW_GPU_EXPORT int32_t rw_gpu_backend_build_scene_v1(
    const RwGpuSceneBuildRequestV1* request,
    RwGpuSceneBuildResultV1* result) noexcept;

// N1.2a additive ABI v1. A single synchronous hardware debug frame is rendered
// from the same canonical mesh/instance snapshot as N1.1. The caller owns
// pixel storage and request pointers for the full call; no allocations cross DLL.
struct RwGpuRenderFrameRequestV1 {
    uint32_t size;
    uint32_t abi_version;
    const RwGpuSceneBuildRequestV1* scene;
    uint32_t width;
    uint32_t height;
    float camera_origin[3];
    float camera_target[3];
    float camera_up[3];
    uint32_t reserved;
};
struct RwGpuRenderFrameResultV1 {
    uint32_t size;
    uint32_t abi_version;
    int32_t status;
    uint32_t width;
    uint32_t height;
    uint32_t bytes_written;
    uint64_t fence_completed_value;
    uint8_t diagnostic_ascii[256];
};
static_assert(sizeof(RwGpuRenderFrameRequestV1) == 64, "GPU first-frame request ABI mismatch");
static_assert(sizeof(RwGpuRenderFrameResultV1) == 288, "GPU first-frame result ABI mismatch");
RW_GPU_EXPORT int32_t rw_gpu_backend_render_frame_v1(
    const RwGpuRenderFrameRequestV1* request,
    RwGpuRenderFrameResultV1* result,
    uint8_t* rgba8,
    uint64_t capacity) noexcept;

// N1.2b additive ABI, no breaking change to the accepted N1.2a call.
// sample_index=0 is the original center ray; >=1 uses deterministic jitter.
struct RwGpuRenderSampleRequestV1 {
    RwGpuRenderFrameRequestV1 frame;
    uint32_t sample_index;
    uint32_t reserved;
};
static_assert(sizeof(RwGpuRenderSampleRequestV1)==72, "GPU render sample ABI mismatch");
RW_GPU_EXPORT int32_t rw_gpu_backend_render_sample_v1(
    const RwGpuRenderSampleRequestV1* request,
    RwGpuRenderFrameResultV1* result,
    uint8_t* rgba8,uint64_t capacity) noexcept;

// N1.2c additive v1 persistent GPU-scene ownership. Opaque numeric tokens
// remain process-local and meaningful only while the DLL stays loaded.
// 'Open' uploads each unique mesh once, builds BLAS/TLAS and waits for a fence.
// Subsequent sample calls may change ONLY the camera, not the scene geometry.
struct RwGpuPersistentSceneResultV1 {
    uint32_t size;
    uint32_t abi_version;
    int32_t status;
    uint32_t blas_built;
    uint32_t tlas_instances;
    uint32_t scene_builds; // successful initial AS build invocations, N1.2c = 1
    uint64_t session_id;
    uint64_t scene_revision;
    uint64_t allocated_gpu_bytes;
    uint64_t uploaded_geometry_bytes;
    uint64_t fence_completed_value;
    uint8_t diagnostic_ascii[256];
};
struct RwGpuPersistentSampleRequestV1 {
    uint32_t size;
    uint32_t abi_version;
    uint64_t session_id;
    uint32_t sample_index;
    uint32_t reserved;
    float camera_origin[3];
    float camera_target[3];
    float camera_up[3];
    uint32_t reserved2;
};
static_assert(sizeof(RwGpuPersistentSceneResultV1)==320, "Persistent scene ABI layout mismatch");
static_assert(sizeof(RwGpuPersistentSampleRequestV1)==64, "Persistent sample ABI layout mismatch");
RW_GPU_EXPORT int32_t rw_gpu_backend_open_persistent_scene_v1(
    const RwGpuRenderFrameRequestV1* request,
    RwGpuPersistentSceneResultV1* result) noexcept;
RW_GPU_EXPORT int32_t rw_gpu_backend_render_persistent_sample_v1(
    const RwGpuPersistentSampleRequestV1* request,
    RwGpuRenderFrameResultV1* result,
    uint8_t* rgba8, uint64_t capacity) noexcept;
RW_GPU_EXPORT int32_t rw_gpu_backend_close_persistent_scene_v1(uint64_t session_id) noexcept;

// N1.3a additive ABI v1: stable geometry/instance topology, transform-only
// TLAS rebuild. The plugin retains all BLAS; it never receives mesh bytes here.
// transform_revision is monotonically increasing PER persistent scene token.
struct RwGpuUpdateInstancesRequestV1 {
    uint32_t size;
    uint32_t abi_version;
    uint64_t session_id;
    uint64_t transform_revision;
    uint32_t instance_count;
    uint32_t reserved;
    const RwGpuInstanceV1* instances;
};
struct RwGpuUpdateInstancesResultV1 {
    uint32_t size;
    uint32_t abi_version;
    int32_t status;
    uint32_t blas_rebuilt; // zero on success: all original BLAS retained
    uint32_t tlas_builds;  // cumulative, including original initial build
    uint32_t tlas_instances;
    uint64_t transform_revision;
    uint64_t fence_completed_value;
    uint8_t diagnostic_ascii[256];
};
static_assert(sizeof(RwGpuUpdateInstancesRequestV1)==40,"Incremental request ABI mismatch");
static_assert(sizeof(RwGpuUpdateInstancesResultV1)==296,"Incremental result ABI mismatch");
RW_GPU_EXPORT int32_t rw_gpu_backend_update_persistent_instances_v1(
    const RwGpuUpdateInstancesRequestV1* request,
    RwGpuUpdateInstancesResultV1* result) noexcept;

// R6-RC19 additive ABI v1. Material/lighting data are renderer-neutral
// preview appearance; meshes and camera remain owned by RW_KERNEL_GPU.
// Per-instance IDs match the existing TLAS InstanceID, no editor UID is sent.
struct RwGpuSurfaceV1 {
    float base_color_linear[3];
    float metallic;
    float roughness;
    float clearcoat;
    uint32_t instance_id;
    uint32_t reserved;
};
struct RwGpuAppearanceRequestV1 {
    uint32_t size;
    uint32_t abi_version;
    uint64_t session_id;
    uint64_t appearance_revision;
    uint32_t instance_count;
    uint32_t lighting_mode; // 0=world-locked Studio HDR, 1=camera-locked lights
    float exposure;
    float environment;
    float key;
    float fill;
    float rim;
    float ambient;
    const RwGpuSurfaceV1* surfaces;
};
struct RwGpuAppearanceResultV1 {
    uint32_t size;
    uint32_t abi_version;
    int32_t status;
    uint32_t applied_instances;
    uint64_t appearance_revision;
    uint8_t diagnostic_ascii[256];
};
static_assert(sizeof(RwGpuSurfaceV1)==32,"PBR surface ABI mismatch");
static_assert(sizeof(RwGpuAppearanceRequestV1)==64,"PBR appearance ABI mismatch");
static_assert(sizeof(RwGpuAppearanceResultV1)==280,"PBR result ABI mismatch");
RW_GPU_EXPORT int32_t rw_gpu_backend_set_persistent_appearance_v1(
    const RwGpuAppearanceRequestV1* request,
    RwGpuAppearanceResultV1* result) noexcept;

// 0.7 R7-RC6: additive native GPU pipeline. Legacy ABI v1 stays unchanged.
// One submission contains 1-4 hardware DXR samples, updates the GPU-resident
// scene-linear HDR accumulation, presents one final RGBA8 frame and reports
// actual hardware timestamp duration in diagnostic_ascii. No editor types.
struct RwGpuPersistentBatchRequestV2 {
    uint32_t size;
    uint32_t abi_version;
    uint64_t session_id;
    uint32_t first_sample_index;
    uint32_t sample_count;
    float camera_origin[3];
    float camera_target[3];
    float camera_up[3];
    uint32_t projection; // 0 PERSP, 1 ORTHO
    uint32_t flags; // 0; reserved for future versioned semantics
};
static_assert(sizeof(RwGpuPersistentBatchRequestV2)==72,"GPU batch v2 ABI layout mismatch");
RW_GPU_EXPORT int32_t rw_gpu_backend_render_persistent_batch_v2(
    const RwGpuPersistentBatchRequestV2* request,
    RwGpuRenderFrameResultV1* result,
    uint8_t* rgba8,uint64_t capacity) noexcept;

struct RwGpuPersistentOutputResizeV2 {
    uint32_t size;
    uint32_t abi_version;
    uint64_t session_id;
    uint32_t width;
    uint32_t height;
};
static_assert(sizeof(RwGpuPersistentOutputResizeV2)==24,"GPU output resize v2 ABI mismatch");
RW_GPU_EXPORT int32_t rw_gpu_backend_resize_persistent_output_v2(
    const RwGpuPersistentOutputResizeV2* request,RwGpuRenderFrameResultV1* result) noexcept;

// R7-RC10: additive zero-CPU-readback D3D12/DirectComposition presenter.
// HWND is passed as an opaque PROCESS-LOCAL integral token; only portable POD
// data enters the renderer public API (no framework objects).
// The host must provide a dedicated composition-capable HWND and handle its
// lifetime and UI overlay. ABI v1 and binary HDR batch v2 stay compatible.
struct RwGpuCompositionAttachV3 {
    uint32_t size;
    uint32_t abi_version;
    uint64_t session_id;
    uint64_t hwnd_value;
    uint32_t width;
    uint32_t height;
    uint32_t flags; // must be zero
    uint32_t reserved; // must be zero
};
static_assert(sizeof(RwGpuCompositionAttachV3)==40,"GPU composition attach ABI mismatch");
RW_GPU_EXPORT int32_t rw_gpu_backend_attach_composition_v3(
    const RwGpuCompositionAttachV3* request,
    RwGpuRenderFrameResultV1* result) noexcept;
RW_GPU_EXPORT int32_t rw_gpu_backend_render_persistent_composition_v3(
    const RwGpuPersistentBatchRequestV2* request,
    RwGpuRenderFrameResultV1* result) noexcept;
RW_GPU_EXPORT int32_t rw_gpu_backend_detach_composition_v3(
    uint64_t session_id) noexcept;

// R7-RC12: additive process-local visual attachment. The host owns the
// DirectComposition device, target and visual-tree order; the renderer only
// sets the content of the borrowed visual to its D3D12 composition swapchain.
// visual_value is an in-process IDCompositionVisual* pointer represented as
// an integer. The renderer AddRefs the visual until detach. It MUST NOT
// create another DComp HWND target. Never send this through cross-process IPC.
struct RwGpuCompositionVisualAttachV4 {
    uint32_t size;
    uint32_t abi_version;
    uint64_t session_id;
    uint64_t visual_value;
    uint32_t width;
    uint32_t height;
    uint32_t flags; // must be zero
    uint32_t reserved; // must be zero
};
static_assert(sizeof(RwGpuCompositionVisualAttachV4)==40,"GPU visual attach v4 ABI mismatch");
RW_GPU_EXPORT int32_t rw_gpu_backend_attach_composition_visual_v4(
    const RwGpuCompositionVisualAttachV4* request,
    RwGpuRenderFrameResultV1* result) noexcept;
// v4 attachment intentionally reuses the v3 GPU-only Present/Detach functions.
