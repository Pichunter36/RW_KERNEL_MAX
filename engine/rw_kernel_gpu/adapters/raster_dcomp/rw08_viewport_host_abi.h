#pragma once
// RW_KERNEL_GPU I5 provider-local transport. No editor/kernel classes.
#include "../../backends/d3d12_raster/rw_raster_backend_abi.h"
#include "../../presentation/wry_dcomp/rw_present_dcomp_abi_v1.h"
#define RW08_VIEWPORT_HOST_ABI_V1 0x00080501u
struct Rw08ViewportHostInfoV1 {
    uint32_t size;uint32_t abi_version;int32_t status;uint32_t raster_caps;
    uint64_t session;char diagnostic[128];
};
struct Rw08ViewportFrameV1 {
    uint32_t size;uint32_t abi_version;int32_t status;uint32_t requires_visual_bind;
    uint32_t width;uint32_t height;uint32_t mode;uint32_t draw_calls;
    uint64_t scene_revision;uint64_t completed_fence;uint64_t frame_sequence;
    char diagnostic[128];
};
#if defined(__cplusplus)
static_assert(sizeof(Rw08ViewportHostInfoV1)==152,"host info ABI");
static_assert(sizeof(Rw08ViewportFrameV1)==184,"host frame ABI");
#endif
#if defined(_WIN32)
# if defined(RW08_VIEWPORT_HOST_BUILD)
# define RW08_HOST_API extern "C" __declspec(dllexport)
# else
# define RW08_HOST_API extern "C" __declspec(dllimport)
# endif
#else
# define RW08_HOST_API extern "C"
#endif
RW08_HOST_API uint32_t rw08_host_abi_version() noexcept;
RW08_HOST_API int32_t rw08_host_open_v1(const wchar_t* shader_directory,
    Rw08ViewportHostInfoV1* output) noexcept;
// PREPARE is a bounded off-STA GPU operation. Scene data is caller-owned for
// the duration of the call; no Rust/kernel objects cross this interface.
RW08_HOST_API int32_t rw08_host_prepare_v1(uint64_t session,
    const RwRasterDrawRequestV1* draw,
    const RwRasterGridRequestV1* grid,
    const RwRasterOverlayRequestV1* overlay,
    Rw08ViewportFrameV1* output) noexcept;
// II4-M1 independent additive entry point. The V1 entry point and its POD layout
// remain unchanged. Beauty materials are borrowed for this synchronous PREPARE.
RW08_HOST_API int32_t rw08_host_prepare_beauty_v1(uint64_t session,
    const RwRasterDrawRequestV1* draw,
    const RwRasterBeautyRequestV1* beauty,
    const RwRasterGridRequestV1* grid,
    const RwRasterOverlayRequestV1* overlay,
    Rw08ViewportFrameV1* output) noexcept;
// RC79-HF1: additive fast path, repaints CAD over the cached post-DLAA SDR
// base. Caller must prove immutable scene/camera/effects and accepted frame.
RW08_HOST_API int32_t rw08_host_prepare_overlay_only_v1(uint64_t session,
    const RwRasterOverlayRequestV1* overlay,Rw08ViewportFrameV1* output) noexcept;
// VS2-L2A: per-native-session environment orientation, no document authority.
// AA1B/B additive entry point. Null Beauty is valid for technical modes;
// packet must match draw instances by draw order and current world matrices.
// RC72 additive exact DLAA camera metadata, old prepare V2 unchanged.
RW08_HOST_API int32_t rw08_host_prepare_temporal_v3(uint64_t session,
    const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
    const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,
    const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
    Rw08ViewportFrameV1* out) noexcept;
RW08_HOST_API int32_t rw08_host_prepare_temporal_v2(uint64_t session,
    const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
    const RwRasterTemporalFrameV1* temporal,
    const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
    Rw08ViewportFrameV1* output) noexcept;
RW08_HOST_API int32_t rw08_host_set_environment_rotation_v1(uint64_t session,
    float degrees) noexcept;
// VS2-L2B2: additive source path (validated by Rust catalog + D3D12).
RW08_HOST_API int32_t rw08_host_set_environment_asset_v1(uint64_t session,
    const wchar_t* rwib_path) noexcept;
// VS3-A: viewer-only per-mode GPU effect policy, additive scalar transport.
RW08_HOST_API int32_t rw08_host_nvidia_dlaa_frame_status_v1(uint64_t session) noexcept;
RW08_HOST_API int32_t rw08_host_nvidia_sr_frame_status_v1(uint64_t session) noexcept;
// RT5-A: host-private forwarding; Raster mode 10 and POD layouts are unchanged.
RW08_HOST_API int32_t rw08_host_set_rt_render_profile_v1(uint64_t session,uint32_t profile) noexcept;
// FINAL-1: fenced draw on the same raster/device, without export lease or DComp Present.
RW08_HOST_API int32_t rw08_host_final_sample_v1(uint64_t,const RwRasterDrawRequestV1*,const RwRasterBeautyRequestV1*,RwRasterDrawInfoV1*) noexcept;
RW08_HOST_API int32_t rw08_host_final_sample_v2(uint64_t,const RwRasterDrawRequestV1*,const RwRasterBeautyRequestV1*,RwRasterDrawInfoV1*,uint32_t adaptive) noexcept;
RW08_HOST_API int32_t rw08_host_set_rt_progressive_v1(uint64_t session,uint32_t enabled) noexcept;
RW08_HOST_API int32_t rw08_host_reconstruction_status_v1(uint64_t id,char* message,uint32_t capacity) noexcept;
RW08_HOST_API int32_t rw08_host_rt_progressive_status_v1(
    uint64_t session,char* message,uint32_t capacity) noexcept;
RW08_HOST_API int32_t rw08_host_set_effects_v1(uint64_t session,uint32_t mode,
    uint32_t flags,float ao_strength,float ao_radius_px,float contact_strength) noexcept;
RW08_HOST_API int32_t rw08_host_set_shadows_v1(uint64_t session,uint32_t mode,
    uint32_t enabled,float strength) noexcept;
// VS3-C1: standalone viewer-only SSR policy; no host V1 POD changes.
RW08_HOST_API int32_t rw08_host_set_reflections_v1(uint64_t session,uint32_t mode,
    uint32_t enabled,float strength,float max_distance,float max_roughness,uint32_t steps) noexcept;
// Bind/unbind on the Wry UI STA. Borrowed DComp visual pointer is NOT retained.
RW08_HOST_API int32_t rw08_host_bind_v1(uint64_t session,void* visual) noexcept;
RW08_HOST_API int32_t rw08_host_unbind_v1(uint64_t session,void* visual) noexcept;
// Publish after successful STA bind/commit, off STA. No CPU readback.
RW08_HOST_API int32_t rw08_host_publish_v1(uint64_t session,
    Rw08ViewportFrameV1* output) noexcept;
// RC74 QA-only bridge; does not enable DLAA or change the frame receipt.
RW08_HOST_API int32_t rw08_host_nvidia_present_status_v1(
    uint64_t session,RwPresentNvidiaStatusV1* result) noexcept;
RW08_HOST_API int32_t rw08_host_cancel_v1(uint64_t session) noexcept;
// RC63: ACK for private raster HDR/depth history; never called at GPU Prepare.
RW08_HOST_API int32_t rw08_host_temporal_history_settle_v1(uint64_t session,
    uint32_t accepted,uint64_t host_sequence,uint64_t viewport_epoch,
    uint64_t scene_revision,uint64_t frame_sequence,uint64_t completed_fence,
    uint32_t width,uint32_t height,uint32_t mode) noexcept;
RW08_HOST_API int32_t rw08_host_temporal_history_reset_v1(uint64_t session,
    uint64_t accepted_host_sequence) noexcept;
// Must unbind on STA before close. No Wry UI object is owned here.
RW08_HOST_API int32_t rw08_host_close_v1(uint64_t session) noexcept;

// VS2-MP 0.1: bounded secondary material preview. Separate small raster session;
// never presents through Wry, never touches authored scene or primary frame lease.
// Explicitly bounded 32..768px preview in RGBA8 (thumbnails stay <=128px).
#define RW08_MATERIAL_PREVIEW_ABI_V1 0x00080510u
struct Rw08MaterialPreviewRequestV1 {
    uint32_t size,abi_version,shape,width,height,lighting_mode;
    float angle,pitch,zoom,base_color_linear[3];
    float metallic,roughness,clearcoat,exposure,ambient,environment,key,fill,rim;
};
#define RW08_MATERIAL_PREVIEW_ABI_V2 0x00080511u
struct Rw08MaterialPreviewRequestV2 {
    Rw08MaterialPreviewRequestV1 v1;
    float emission_strength;
    RwRasterEmissionColorV1 emission_color;
};
static_assert(sizeof(Rw08MaterialPreviewRequestV2)==104,"preview emission request ABI");
struct Rw08MaterialPreviewResultV1 {
    uint32_t size,abi_version;
    int32_t status;
    uint32_t width,height,byte_count;
    char diagnostic[128];
};
#if defined(__cplusplus)
static_assert(sizeof(Rw08MaterialPreviewRequestV1)==84,"preview request ABI");
static_assert(sizeof(Rw08MaterialPreviewResultV1)==152,"preview result ABI");
#endif
// Additive preview entry point; original V1 remains at rotation=0.
// VS2-L2B2: set preview environment independently of main viewport.
RW08_HOST_API int32_t rw08_host_material_preview_asset_v1(
    const wchar_t* rwib_path) noexcept;
RW08_HOST_API int32_t rw08_host_material_preview_close_v1() noexcept;

// VIEW-0B2: additive forwarded GPU-source SDR screenshot, no second renderer.
RW08_HOST_API int32_t rw08_host_viewer_capture_request_v1(uint64_t session) noexcept;
RW08_HOST_API int32_t rw08_host_viewer_capture_error_v1(uint64_t session,char* error,uint32_t capacity) noexcept;
RW08_HOST_API int32_t rw08_host_viewer_capture_read_v1(uint64_t session,
    RwViewerSdrCaptureV1* info,uint8_t* rgba,uint64_t capacity) noexcept;




RW08_HOST_API int32_t rw08_host_prepare_authored_uv_v1(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,
 const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
 Rw08ViewportFrameV1* out,const RwRasterMaterialSetV7* textures,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids) noexcept;
RW08_HOST_API int32_t rw08_host_final_authored_uv_v1(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 RwRasterDrawInfoV1* out,uint32_t adaptive,const RwRasterMaterialSetV7* textures,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids) noexcept;

RW08_HOST_API int32_t rw08_host_prepare_authored_frames_v1(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,
 const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
 Rw08ViewportFrameV1* out,const RwRasterMaterialSetV7* textures,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept;

RW08_HOST_API int32_t rw08_host_final_authored_frames_v1(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,
 uint32_t adaptive,const RwRasterMaterialSetV7* textures,const RwAuthoredUvSetV1* uv,const uint64_t* uids,
 const RwAuthoredFrameSetV1* frames) noexcept;



RW08_HOST_API int32_t rw08_host_prepare_compiled_scene_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
 Rw08ViewportFrameV1* out,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept;
// Native DComp regional snapshot, opaque Beauty only. Same worker/presenter.
RW08_HOST_API int32_t rw08_host_prepare_regional_scene_v2(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
 Rw08ViewportFrameV1* out,const RwRasterRegionalV2* regional,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept;
// Additive native worker-only route. Token identifies exact owned projection.
RW08_HOST_API int32_t rw08_host_prepare_compiled_scene_resident_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
 Rw08ViewportFrameV1* out,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept;
RW08_HOST_API int32_t rw08_host_final_compiled_scene_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 RwRasterDrawInfoV1* out,uint32_t adaptive,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept;
RW08_HOST_API int32_t rw08_host_final_resident_scene_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 RwRasterDrawInfoV1* out,uint32_t adaptive,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept;
// WB44 private matched-runtime FINAL SSS ingress.
RW08_HOST_API int32_t rw08_host_final_sss_scene_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 RwRasterDrawInfoV1* out,const RwRasterRegionalV2* regional,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept;
RW08_HOST_API int32_t rw08_host_final_sss_scene_v2(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 RwRasterDrawInfoV1* out,const RwRasterRegionalV2* regional,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token,uint32_t adaptive) noexcept;
RW08_HOST_API int32_t rw08_host_material_preview_compiled_v1(const wchar_t* dir,const Rw08MaterialPreviewRequestV2* req,
 float rotation,uint8_t* rgba,uint64_t capacity,Rw08MaterialPreviewResultV1* out,const rw_compiled_material::Request* compiled) noexcept;

// RC305 private preview-only additive ingress; old V2 request layout unchanged.
RW08_HOST_API int32_t rw08_host_material_preview_resident_v1(const wchar_t* dir,const Rw08MaterialPreviewRequestV2* req,
 float rotation,uint8_t* rgba,uint64_t capacity,Rw08MaterialPreviewResultV1* out,const rw_compiled_material::Request* compiled,uint64_t token,uint32_t mapping) noexcept;

// RC318: explicit physical sample extent, not source tile or camera zoom.
RW08_HOST_API int32_t rw08_host_material_preview_sized_v1(const wchar_t* dir,const Rw08MaterialPreviewRequestV2* req,
 float rotation,uint8_t* rgba,uint64_t capacity,Rw08MaterialPreviewResultV1* out,const rw_compiled_material::Request* compiled,uint64_t token,uint32_t mapping,float extent_mm) noexcept;

RW08_HOST_API int32_t rw08_host_material_preview_optical_v1(const wchar_t* dir,const Rw08MaterialPreviewRequestV2* req,float rotation,uint8_t* rgba,uint64_t capacity,Rw08MaterialPreviewResultV1* out,const RwPbrUniformRowV1* optical) noexcept;
RW08_HOST_API int32_t rw08_host_material_preview_optical_indexed_v1(const wchar_t* dir,const Rw08MaterialPreviewRequestV2* req,float rotation,uint8_t* rgba,uint64_t capacity,Rw08MaterialPreviewResultV1* out,const RwPbrUniformRowV1* optical,const rw_compiled_material::Request* compiled) noexcept;

#ifdef RW_GPU_GAS_CANDIDATE_BUILD
RW08_HOST_API int32_t rw08_host_capture_gas_workbench_v1(const RwRasterDrawRequestV1* draw,const RwRasterRegionalUniformV1* regional,const rw_compiled_material::Request* packet,const uint32_t* words,size_t word_count,const uint8_t* digest,const char* const* instance_uids,const char* const* mesh_uids,void** out) noexcept;
RW08_HOST_API void rw08_host_release_gas_workbench_v1(void* handle) noexcept;
RW08_HOST_API int32_t rw08_host_final_gas_workbench_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,const void* handle,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept;
RW08_HOST_API int32_t rw08_host_final_gas_workbench_v2(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,const void* handle,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint32_t adaptive) noexcept;
RW08_HOST_API int32_t rw08_host_prepare_gas_workbench_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,Rw08ViewportFrameV1* out,const RwRasterRegionalUniformV1* regional,const void* handle,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept;
#endif
