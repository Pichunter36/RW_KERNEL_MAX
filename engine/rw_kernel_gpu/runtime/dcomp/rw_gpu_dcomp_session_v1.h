#pragma once
// RC82-S2B: independent GPU-owned temporal session over DComp presentation.
// No RW_KERNEL, editor, Tauri, Rust or JS types. The UI supplies a borrowed
// IDCompositionVisual once, on its STA; it never requests/ACKs individual frames.
#include "../rw_gpu_session_v1.h"
#include "../../presentation/wry_dcomp/rw_present_dcomp_abi_v1.h"
#include <stdint.h>
#include <stddef.h>
#define RW_GPU_DCOMP_SESSION_ABI_V1 0x00010000u
#define RW_GPU_DCOMP_CAMERA_CUT 1u
#ifdef __cplusplus
# define RW_GPU_DCOMP_EXTERN extern "C"
#else
# define RW_GPU_DCOMP_EXTERN extern
#endif
#if defined(_WIN32) && defined(RW_GPU_DCOMP_SESSION_BUILD)
# define RW_GPU_DCOMP_API RW_GPU_DCOMP_EXTERN __declspec(dllexport)
#elif defined(_WIN32)
# define RW_GPU_DCOMP_API RW_GPU_DCOMP_EXTERN __declspec(dllimport)
#else
# define RW_GPU_DCOMP_API RW_GPU_DCOMP_EXTERN
#endif
// 'draw' points to RwRasterDrawRequestV1; 'beauty' to RwRasterBeautyRequestV1,
// 'grid' to RwRasterGridRequestV1. Deep-copied during set_scene, never retained.
// Stable nonzero identity hashes come from a public scene contract, not draw order.
typedef struct RwGpuDcompSceneV1 {
 uint32_t size, abi_version;
 const void* draw;const void* beauty;const void* grid;
 const uint64_t* instance_uids;const uint64_t* mesh_uids;
} RwGpuDcompSceneV1;
// Additive sized V2 scene. V1 ABI prefix and entry point remain supported.
// The pointed provider-local V1 or V2 texture set is deep-copied before returning.
typedef struct RwGpuDcompSceneV2 {
 RwGpuDcompSceneV1 base;
 const void* base_color_textures;
} RwGpuDcompSceneV2;
// V3 keeps V1/V2 prefixes. Texture pointer may be null in V3; UV must exist.
typedef struct RwGpuDcompSceneV3 {
 RwGpuDcompSceneV2 v2;
 const void* authored_uv; // RwAuthoredUvSetV1
} RwGpuDcompSceneV3;
// V4: explicit frame sidecar, UV required; execution gated until 23D.3.
typedef struct RwGpuDcompSceneV4 {
 RwGpuDcompSceneV3 v3;
 const void* authored_frames;
} RwGpuDcompSceneV4;
// V5 is the first managed regional owner envelope. UV/frame are optional;
// regional is mandatory. This is native-private sized ingress, not scene JSON.
typedef struct RwGpuDcompSceneV5 {
 RwGpuDcompSceneV4 v4;
 const void* regional; // RwRasterRegionalV2
} RwGpuDcompSceneV5;
// Matrices are column-major, RH, D3D clip [0,1]. Draw VP MUST equal P*V.
// Only CURRENT matrices cross the boundary; GPU runtime owns PREVIOUS history.
typedef struct RwGpuDcompCameraV1 {
 uint32_t size,abi_version,flags,reserved;
 float view[16],projection[16],draw_view_projection[16],position_xyz[3];
} RwGpuDcompCameraV1;
typedef struct RwGpuDcompEffectsV1 {
 uint32_t size,abi_version,mode,flags;
 float ao_strength,ao_radius_px,contact_strength;
 uint32_t shadows_enabled,reflections_enabled,reflection_steps;
 float shadow_strength,reflection_strength,reflection_max_distance,reflection_max_roughness;
} RwGpuDcompEffectsV1;
typedef struct RwGpuDcompStatsV1 {
 uint32_t size,abi_version;
 RwGpuSessionStatsV1 scheduler;
 uint64_t presented_frames,nvidia_dlaa_frames,nvidia_sr_frames;
 uint32_t visual_ready,visual_bound,visual_committed,last_nvidia_dlaa,last_nvidia_sr;
} RwGpuDcompStatsV1;
RW_GPU_DCOMP_API uint32_t rw_gpu_dcomp_session_abi_v1() RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_open_v1(const wchar_t* shader_dir,uint64_t* out) RW_GPU_NOEXCEPT;
// Optional, additive ABI: diagnostics for the immediately preceding OPEN call
// on the calling thread. No dynamic allocation, pointer ownership or ABI change.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_last_open_error_v1(char* buffer,uint32_t capacity) RW_GPU_NOEXCEPT;
// Additive private readiness query, not a hardware-ready claim before session open.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_reconstruction_status_v1(uint64_t id,char* message,uint32_t capacity) noexcept;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_rt_progressive_status_v1(
    uint64_t session,char* message,uint32_t capacity) RW_GPU_NOEXCEPT;
// Additive RT5-B2 frame evidence: 0=presented/not selected, 1=pending,
// 2=failed; diagnostic includes exact GPU PREPARE/PUBLISH stage where possible.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_rt_frame_health_v1(
    uint64_t session,char* message,uint32_t capacity) RW_GPU_NOEXCEPT;
// RT6-0 private read-only telemetry; optional export, no changes to V1 structs.
// valid=1 only after a REAL Progressive DComp Present. Counter is NOT SPP.
typedef struct RwGpuRt6TelemetryV1 {
 uint32_t size,abi_version,valid,mode;
 uint64_t presented_frame_sequence;
 uint32_t rt_dispatch_samples,nrd_frame_index,nrd_history_reset,reserved;
} RwGpuRt6TelemetryV1;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_rt_telemetry_v1(
    uint64_t session,RwGpuRt6TelemetryV1* out) RW_GPU_NOEXCEPT;
// PROG-SPP-1: independent additive, authoritative CURRENT-state progress query.
// state 0=UNAVAILABLE,1=PENDING,2=ACCUMULATING,3=COMPLETE,4=FAILED.
// Only an actual Progressive DComp Present provides `presented_spp`.
// `epoch` increments on a new matching source or a counter restart.
// This reports stochastic contributions per internal pixel, NOT convergence of
// the post-NRD displayed signal. Existing RT6 telemetry ABI stays untouched.
typedef struct RwGpuRtAccumulationProgressV1 {
 uint32_t size,abi_version,state,reserved;
 uint64_t epoch,present_sequence;
 uint32_t presented_spp,target_spp;
} RwGpuRtAccumulationProgressV1;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_rt_accumulation_progress_v1(
    uint64_t session,RwGpuRtAccumulationProgressV1* out) RW_GPU_NOEXCEPT;
// Atomic host-side update transaction. During begin/commit no half-updated
// state can become a GPU frame. Failed submissions must explicitly abort.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_begin_update_v1(uint64_t) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_commit_update_v1(uint64_t) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_abort_update_v1(uint64_t) RW_GPU_NOEXCEPT;
// Stop the native worker and wait until its GPU/Present callbacks have settled.
// Must run OFF the Wry STA; after quiesce, unbind visual on owner STA.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_quiesce_v1(uint64_t) RW_GPU_NOEXCEPT;
// RT_UI_1: per-session GPU render profile (0 Progressive, 1 Interactive).
// No editor types or V1 POD changes; selected profile is copy-owned in the snapshot.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_rt_profile_v1(uint64_t,uint32_t) RW_GPU_NOEXCEPT;
// Applied receipt: nonzero only after actual DComp present of the selected profile.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_rt_profile_receipt_v1(uint64_t,uint32_t*,uint64_t*) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_scene_v1(uint64_t,const RwGpuDcompSceneV1*) RW_GPU_NOEXCEPT;
// Exact accepted scene, V1/V2 material packet with null draw.meshes; no geometry ingress.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_materials_v1(uint64_t,uint64_t,const RwGpuDcompSceneV1*,uint32_t) RW_GPU_NOEXCEPT;
// III-PERF private additive ABI; matrix rows in exact accepted UID order.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_scene_revision_v1(uint64_t,uint64_t*) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_transforms_v1(uint64_t,uint64_t,uint32_t,const uint64_t*,const float*,uint64_t*) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_camera_v1(uint64_t,const RwGpuDcompCameraV1*) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_effects_v1(uint64_t,const RwGpuDcompEffectsV1*) RW_GPU_NOEXCEPT;
// Copy-owned .rwib path (or null for built-in environment); rotation in degrees.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_environment_v1(uint64_t,const wchar_t* rwib_path_or_null,float rotation_deg) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_overlay_v1(uint64_t,const void* /*RwRasterOverlayRequestV1*/) RW_GPU_NOEXCEPT;
// Initial bind is a ONE-TIME adapter handshake, not a per-frame action:
// 1) set_scene + set_camera, 2) wait_visual_ready (can block, <= 10 seconds),
// 3) bind_visual on owner STA, 4) DComp device Commit on owner STA,
// 5) confirm_visual_committed. Only then the native worker can Present.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_wait_visual_ready_v1(uint64_t,uint32_t timeout_ms) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_bind_visual_v1(uint64_t,void* visual) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_confirm_visual_committed_v1(uint64_t) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_unbind_visual_v1(uint64_t,void* visual) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_target_fps_v1(uint64_t,uint32_t) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_benchmark_v1(uint64_t,uint32_t duration_ms) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_stats_v1(uint64_t,RwGpuDcompStatsV1*) RW_GPU_NOEXCEPT;
// FINAL-1: neutral job settings, additive ABI, only app-owned output directory.
typedef struct RwGpuFinalStatusV1 {
 uint32_t size,abi_version,state,samples,target_spp,width,height,depth;
 uint64_t job_id,fence;
 char diagnostic[192];
} RwGpuFinalStatusV1;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_final_start_v1(uint64_t,const wchar_t*,uint32_t,uint32_t,uint32_t,uint32_t,uint64_t*) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_final_start_v2(uint64_t,const wchar_t*,uint32_t,uint32_t,uint32_t,uint32_t,uint32_t adaptive,uint64_t*) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_final_start_v3(uint64_t,const wchar_t*,uint32_t,uint32_t,uint32_t,uint32_t,uint32_t adaptive,uint32_t guides,uint64_t*) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_final_status_v1(uint64_t,RwGpuFinalStatusV1*) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_final_cancel_v1(uint64_t,uint64_t) RW_GPU_NOEXCEPT;
// Explicit opt-in GPU-fenced HDR ROI on the CURRENT managed Progressive scene.
// Coordinates normalized to viewport; the DXR backend owns internal-pixel mapping.
// VIEW-0D2: one-shot, full internal DXR frame, physical_hdr FP32 only.
// Strict 4096-dimension / 8.4 MP capture guard inside the producer.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_request_hdr_full_v1(uint64_t session,const wchar_t* app_owned_directory) RW_GPU_NOEXCEPT;
// VIEW-0D3: post-RELAX scene-linear BEAUTY, internal DXR resolution.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_request_hdr_beauty_v1(uint64_t session,const wchar_t* app_owned_directory) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_request_hdr_roi_v1(
 uint64_t,const wchar_t* app_owned_directory,float center_u,float center_v,uint32_t size) RW_GPU_NOEXCEPT;
// Stop the worker BEFORE unbinding/destroying its borrowed Wry visual.
// close() requires the Wry owner to have called unbind_visual on its STA.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_close_v1(uint64_t) RW_GPU_NOEXCEPT;

// VIEW-0B2: same managed RW08 scene, one-shot SDR from the presenting GPU.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_request_viewer_sdr_v1(uint64_t session) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_viewer_capture_error_v1(uint64_t session,char* output,uint32_t capacity) RW_GPU_NOEXCEPT;
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_read_viewer_sdr_v1(uint64_t session,
    RwViewerSdrCaptureV1* info,uint8_t* rgba,uint64_t capacity) RW_GPU_NOEXCEPT;
