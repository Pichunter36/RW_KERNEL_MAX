#pragma once
// RW_KERNEL_GPU public C ABI: no Rust, MAX, Tauri, Wry, HWND or D3D dependencies.
// The renderer backend and presentation adapter are supplied as callbacks.
// Calls into the callback table execute on the runtime's dedicated worker thread.
#include <stdint.h>
#define RW_GPU_SESSION_ABI_V1 0x00010000u
#define RW_GPU_DIRTY_BEAUTY 1u
#define RW_GPU_DIRTY_OVERLAY 2u
#ifdef __cplusplus
# define RW_GPU_EXTERN extern "C"
# define RW_GPU_NOEXCEPT noexcept
#else
# define RW_GPU_EXTERN extern
# define RW_GPU_NOEXCEPT
#endif
#if defined(_WIN32) && defined(RW_GPU_SESSION_BUILD)
# define RW_GPU_SESSION_API RW_GPU_EXTERN __declspec(dllexport)
#elif defined(_WIN32)
# define RW_GPU_SESSION_API RW_GPU_EXTERN __declspec(dllimport)
#else
# define RW_GPU_SESSION_API RW_GPU_EXTERN
#endif

typedef struct RwGpuSessionStateV1 {
 uint32_t size, abi_version;
 uint64_t scene_revision, camera_revision, appearance_revision, settings_revision, overlay_revision;
 uint32_t width, height;
} RwGpuSessionStateV1;
typedef struct RwGpuFrameRequestV1 {
 uint32_t size, abi_version;
 uint64_t generation, frame_sequence;
 RwGpuSessionStateV1 state;
 uint32_t overlay_only, reserved;
} RwGpuFrameRequestV1;
typedef struct RwGpuFrameReceiptV1 {
 uint32_t size, abi_version;
 uint64_t frame_sequence;
 // gpu_ms: D3D12 hardware timestamp for main Beauty pass, -1 if absent.
 // present_ms: native Present callback wall-clock duration, -1 if absent;
 // the scheduler sets this after the callback (not the compositor scanout).
 double gpu_ms, present_ms;
} RwGpuFrameReceiptV1;
// A successful render produces a receipt; present reports PHYSICAL presentation;
// settle commits/rejects that same receipt's temporal history exactly once.
// Overlay-only frames do not advance temporal history (no settle callback).
typedef struct RwGpuSessionCallbacksV1 {
 uint32_t size, abi_version;
 void* user;
 int32_t (*render)(void*,const RwGpuFrameRequestV1*,RwGpuFrameReceiptV1*);
 int32_t (*present)(void*,const RwGpuFrameReceiptV1*);
 void (*settle)(void*,const RwGpuFrameReceiptV1*,uint32_t accepted);
} RwGpuSessionCallbacksV1;
typedef struct RwGpuSessionStatsV1 {
 uint32_t size, abi_version;
 uint64_t accepted_frames, rejected_frames, overlay_frames, completed_benchmark_frames;
 uint32_t benchmark_active, benchmark_done, benchmark_cancelled, failure_count, target_fps;
 // Phase averages: -1 until a valid accepted sample is observed.
 // BENCH resets phase aggregates and excludes its warmup frames.
 double last_frame_ms, average_gpu_ms, average_present_ms, benchmark_e2e_fps;
} RwGpuSessionStatsV1;
RW_GPU_SESSION_API uint32_t rw_gpu_session_abi_v1() RW_GPU_NOEXCEPT;
RW_GPU_SESSION_API int32_t rw_gpu_session_open_v1(const RwGpuSessionCallbacksV1*,uint64_t* session) RW_GPU_NOEXCEPT;
// Submit immutable revision metadata after updating provider-owned scene snapshot.
RW_GPU_SESSION_API int32_t rw_gpu_session_update_v1(uint64_t session,const RwGpuSessionStateV1*) RW_GPU_NOEXCEPT;
// Abort a partially updated scene/camera transaction without scheduling a frame.
// In-flight frames are rejected by generation; next update resumes rendering.
RW_GPU_SESSION_API int32_t rw_gpu_session_suspend_v1(uint64_t session) RW_GPU_NOEXCEPT;
RW_GPU_SESSION_API int32_t rw_gpu_session_set_target_fps_v1(uint64_t session,uint32_t fps) RW_GPU_NOEXCEPT;
// Explicit request is for backend/host use; JS does not call this per frame.
RW_GPU_SESSION_API int32_t rw_gpu_session_request_frame_v1(uint64_t session) RW_GPU_NOEXCEPT;
RW_GPU_SESSION_API int32_t rw_gpu_session_benchmark_v1(uint64_t session,uint32_t duration_ms) RW_GPU_NOEXCEPT;
RW_GPU_SESSION_API int32_t rw_gpu_session_stats_v1(uint64_t session,RwGpuSessionStatsV1*) RW_GPU_NOEXCEPT;
// Exclusive offscreen work on the SAME GPU worker. Caller owns context until task returns.
// Tasks never publish a viewport frame; normal full rendering resumes afterwards.
typedef void (*RwGpuWorkerTaskV1)(void*);
RW_GPU_SESSION_API int32_t rw_gpu_session_enqueue_task_v1(uint64_t,RwGpuWorkerTaskV1,void*) RW_GPU_NOEXCEPT;
// Wait for an in-flight render/present/settle or offscreen task to finish after suspend.
RW_GPU_SESSION_API int32_t rw_gpu_session_wait_idle_v1(uint64_t session,uint32_t timeout_ms) RW_GPU_NOEXCEPT;
RW_GPU_SESSION_API int32_t rw_gpu_session_close_v1(uint64_t session) RW_GPU_NOEXCEPT;
