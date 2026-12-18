#pragma once
// RC83 RT1A HF2 - stand-alone DXR probe handshake; no D3D/Windows dependency.
// The vendor-neutral public DXR ABI requires BOTH size and abi_version.
#include "../dxr/rw_gpu_backend_abi.h"

namespace rw_rt_beauty {
inline RwGpuProbeV1 make_probe_request() noexcept {
    RwGpuProbeV1 p{};
    p.size=sizeof(RwGpuProbeV1);
    p.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    return p;
}
inline bool probe_response_valid(const RwGpuProbeV1& p,int32_t rc) noexcept {
    return rc==0 && p.size==sizeof(RwGpuProbeV1) &&
        p.abi_version==RW_GPU_BACKEND_ABI_VERSION;
}
inline bool probe_supports_dxr(const RwGpuProbeV1& p,int32_t rc) noexcept {
    return probe_response_valid(p,rc) &&
        (p.capability_flags & (RW_GPU_CAP_DEVICE|RW_GPU_CAP_DXR))==
        (RW_GPU_CAP_DEVICE|RW_GPU_CAP_DXR);
}
} // namespace rw_rt_beauty
