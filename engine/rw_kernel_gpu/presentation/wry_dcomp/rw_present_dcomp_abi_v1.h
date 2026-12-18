#pragma once
// RW_KERNEL_GPU 0.8 I5: independent DirectComposition presentation provider.
// Wry supplies a borrowed IDCompositionVisual for the duration of attach/detach.
// No WebView, Tauri, RW_KERNEL, RW_KERNEL_MAX or scene type in this interface.
#include "../win32_dxgi/rw_present_frame_v1.h"
#define RW_PRESENT_DCOMP_ABI_V1 0x00080501u
#if defined(_WIN32)
# if defined(RW_PRESENT_DCOMP_BUILD)
#  define RW_PRESENT_DCOMP_API extern "C" __declspec(dllexport)
# else
#  define RW_PRESENT_DCOMP_API extern "C" __declspec(dllimport)
# endif
#else
# define RW_PRESENT_DCOMP_API extern "C"
#endif
RW_PRESENT_DCOMP_API uint32_t rw_present_dcomp_abi_version() noexcept;
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_open_v1(uint32_t width,uint32_t height,
  int64_t adapter_luid,uint64_t* session) noexcept;
// MUST be invoked on the controller STA while `visual` remains borrowed.
// The Wry owner commits its DComp device afterwards. No COM reference escapes.
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_bind_visual_v1(uint64_t session,void* visual) noexcept;
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_unbind_visual_v1(uint64_t session,void* visual) noexcept;
// GPU-copy, wait and Present are off the Wry STA. No CPU pixel readback.
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_frame_v1(uint64_t session,
  const RwPresentGpuFrameV1* frame,RwPresentResultV1* result) noexcept;
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_close_v1(uint64_t session) noexcept;

// RC74 additive diagnostics; does not alter the accepted v1 frame/present ABI.
// `proxyPresentCalls > 0` proves the application invoked the proxy, NOT that
// NVIDIA common::presentCommon executed or DLAA pixels were evaluated.
#define RW_PRESENT_NVIDIA_STATUS_ABI_V1 0x00087401u
struct RwPresentNvidiaStatusV1 {
  uint32_t size=sizeof(RwPresentNvidiaStatusV1);
  uint32_t abi_version=RW_PRESENT_NVIDIA_STATUS_ABI_V1;
  uint32_t requested=0;
  uint32_t proxy_active=0;
  uint64_t proxy_present_calls=0;
  uint64_t proxy_resize_calls=0;
  uint32_t present_common_gpu_verified=0;
  uint32_t dlaa_sdk_evaluated=0;
  char diagnostic[128]{};
};
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_nvidia_status_v1(
    uint64_t session,RwPresentNvidiaStatusV1* out) noexcept;

// VIEW-0B2 additive, opt-in SDR frame capture from the SAME DComp source.
// This is display-referred RGBA8 before Windows desktop composition, NOT HDR
// or GDI, and may contain CAD strokes painted into the native GPU viewport.
#define RW_VIEWER_SDR_CAPTURE_ABI_V1 0x00080502u
struct RwViewerSdrCaptureV1 {
    uint32_t size=sizeof(RwViewerSdrCaptureV1),abi_version=RW_VIEWER_SDR_CAPTURE_ABI_V1;
    uint32_t width=0,height=0;
    uint64_t frame_sequence=0,byte_count=0;
    uint32_t state=2,reserved=0; // 0 ready, 1 pending, 2 empty
};
#if defined(__cplusplus)
static_assert(sizeof(RwViewerSdrCaptureV1)==40,"VIEW-0B2 SDR capture ABI");
#endif
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_capture_error_v1(uint64_t session,char* error,uint32_t capacity) noexcept;
// request: next accepted frame. read: 1=pending, 2=empty, 0=ready.
// A null output buffer queries dimensions; actual read consumes the capture.
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_capture_request_v1(uint64_t session) noexcept;
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_capture_read_v1(uint64_t session,
    RwViewerSdrCaptureV1* info,uint8_t* rgba,uint64_t capacity) noexcept;
