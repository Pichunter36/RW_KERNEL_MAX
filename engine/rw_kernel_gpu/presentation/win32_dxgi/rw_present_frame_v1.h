#pragma once
// Independent GPU frame handoff. Neither RW_KERNEL, GPU backend nor MAX types.
// Win32 HANDLE values are process-local and owned by frame producer lease.
// Consumer must synchronize via GPU shared fence and finish before release.
#include <stdint.h>
#define RW_PRESENT_FRAME_ABI_V1 0x00080302u
#define RW_PRESENT_FORMAT_RGBA8_UNORM 28u // DXGI_FORMAT_R8G8B8A8_UNORM
struct RwPresentGpuFrameV1 {
    uint32_t size;
    uint32_t abi_version;
    uint32_t width;
    uint32_t height;
    uint32_t format;
    uint32_t reserved;
    uint64_t texture_handle;
    uint64_t fence_handle;
    uint64_t completed_fence;
    uint64_t frame_sequence;
    uint64_t scene_revision;
    int64_t adapter_luid;
};
struct RwPresentResultV1 {
    uint32_t size;
    uint32_t abi_version;
    int32_t status;
    uint32_t width;
    uint32_t height;
    uint32_t reserved;
    uint64_t presented_frame;
    uint64_t scene_revision;
    char diagnostic[128];
};
#if defined(__cplusplus)
static_assert(sizeof(RwPresentGpuFrameV1)==72,"public present frame ABI");
static_assert(sizeof(RwPresentResultV1)==168,"present result ABI");
#endif
#if defined(_WIN32)
#if defined(RW_PRESENT_BUILD)
#define RW_PRESENT_API extern "C" __declspec(dllexport)
#else
#define RW_PRESENT_API extern "C" __declspec(dllimport)
#endif
#else
#define RW_PRESENT_API extern "C"
#endif
// Native host window is opaque outside this provider. Independent renderers
// never accept HWND and UI never imports D3D/COM types.
RW_PRESENT_API uint32_t rw_present_win32_abi_version() noexcept;
RW_PRESENT_API int32_t rw_present_win32_open_v1(uint64_t native_window,
    uint32_t width,uint32_t height,int64_t adapter_luid,uint64_t* session) noexcept;
RW_PRESENT_API int32_t rw_present_win32_frame_v1(uint64_t session,
    const RwPresentGpuFrameV1* frame,RwPresentResultV1* result) noexcept;
RW_PRESENT_API int32_t rw_present_win32_close_v1(uint64_t session) noexcept;
