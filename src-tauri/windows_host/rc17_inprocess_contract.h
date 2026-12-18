#pragma once
// RW_KERNEL_MAX RC17: fixed-width, process-local C ABI, no COM ref leaves the host.
// Rust owns the authoring state; host invokes callback on a SERIAL command worker.
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
#define RW_RC17_HOST_ABI_VERSION 1u
typedef int32_t (__cdecl *RwRc17Dispatch)(void* context, const uint8_t* request,
    uint32_t request_len, uint8_t* response, uint32_t response_capacity,
    uint32_t* response_len);
typedef struct RwRc17HostCallbacks {
    uint32_t struct_size;
    uint32_t abi_version;
    void* context;
    RwRc17Dispatch dispatch;
} RwRc17HostCallbacks;
#if defined(_WIN32) && defined(RW_RC17_BUILD_DLL)
#define RW_RC17_HOST_EXPORT __declspec(dllexport)
#else
#define RW_RC17_HOST_EXPORT
#endif
RW_RC17_HOST_EXPORT int32_t __cdecl rw_rc17_composition_run(const RwRc17HostCallbacks* callbacks);
#ifdef __cplusplus
}
#endif
