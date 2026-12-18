#pragma once
// RC82-S2: GPU-owned standalone Win32 provider. No editor, Tauri, JS or Rust.
// This is a PLATFORM ADAPTER to the renderer-neutral rw_gpu_session_v1.h.
// No HWND/COM objects enter the independent scheduler: hwnd is opaque here.
#include "../rw_gpu_session_v1.h"
#include <stdint.h>
#include <stddef.h>
#define RW_GPU_WIN32_SESSION_ABI_V1 0x00010000u
#ifdef __cplusplus
# define RW_GPU_WIN32_EXTERN extern "C"
# define RW_GPU_WIN32_NOEXCEPT noexcept
#else
# define RW_GPU_WIN32_EXTERN extern
# define RW_GPU_WIN32_NOEXCEPT
#endif
#if defined(_WIN32) && defined(RW_GPU_WIN32_SESSION_BUILD)
# define RW_GPU_WIN32_API RW_GPU_WIN32_EXTERN __declspec(dllexport)
#elif defined(_WIN32)
# define RW_GPU_WIN32_API RW_GPU_WIN32_EXTERN __declspec(dllimport)
#else
# define RW_GPU_WIN32_API RW_GPU_WIN32_EXTERN
#endif
// All pointer fields are borrowed only for the synchronous set_scene() call.
// Deep copies are created BEFORE publication to the autonomous render worker.
typedef struct RwGpuWin32SceneV1 {
 uint32_t size,abi_version;
 const void* draw;     // RwRasterDrawRequestV1, provider-specific POD
 const void* beauty;   // RwRasterBeautyRequestV1, required for BEAUTY
 const void* grid;     // RwRasterGridRequestV1, optional
} RwGpuWin32SceneV1;
typedef struct RwGpuWin32EffectsV1 {
 uint32_t size,abi_version,mode,flags;
 float ao_strength,ao_radius_px,contact_strength;
} RwGpuWin32EffectsV1;
typedef struct RwGpuWin32StatsV1 {
 uint32_t size,abi_version;
 RwGpuSessionStatsV1 scheduler;
 double last_present_cpu_ms;
 uint64_t last_presented_raster_frame, last_presented_scene_revision;
 uint32_t provider_failures,reserved;
} RwGpuWin32StatsV1;
RW_GPU_WIN32_API uint32_t rw_gpu_win32_session_abi_v1() RW_GPU_WIN32_NOEXCEPT;
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_open_v1(uint64_t native_window,
 const wchar_t* shader_directory,uint64_t* session) RW_GPU_WIN32_NOEXCEPT;
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_set_scene_v1(uint64_t session,
 const RwGpuWin32SceneV1*) RW_GPU_WIN32_NOEXCEPT;
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_set_camera_v1(uint64_t session,
 const float view_projection_column_major[16],
 const float camera_position_xyz[3]) RW_GPU_WIN32_NOEXCEPT;
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_set_effects_v1(uint64_t session,
 const RwGpuWin32EffectsV1*) RW_GPU_WIN32_NOEXCEPT;
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_set_overlay_v1(uint64_t session,
 const void* /* RwRasterOverlayRequestV1 */) RW_GPU_WIN32_NOEXCEPT;
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_set_target_fps_v1(uint64_t session,
 uint32_t fps) RW_GPU_WIN32_NOEXCEPT;
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_benchmark_v1(uint64_t session,
 uint32_t duration_ms) RW_GPU_WIN32_NOEXCEPT;
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_stats_v1(uint64_t session,
 RwGpuWin32StatsV1*) RW_GPU_WIN32_NOEXCEPT;
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_close_v1(uint64_t session) RW_GPU_WIN32_NOEXCEPT;
