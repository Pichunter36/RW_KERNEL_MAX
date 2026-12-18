#pragma once
// RC83-RT4A-HF1: RT3D telemetry must fit the immutable V1 128-byte diagnostic.
// The temporal receipt is mandatory; optional GPU timing must never truncate it.
// This helper is portable and intentionally independent of D3D12, MAX and NRD.
#include <cstddef>
#include <cstdint>
#include <cstdio>

namespace rw_raster_rt3d_diagnostic {

inline bool format(char (&destination)[128],double gpuBeautyMs,
                   std::uint32_t pathSamples,std::uint32_t nrdFrameIndex,
                   std::uint32_t nrdHistoryReset,std::uint32_t nrdGpuDispatches) noexcept {
    // Keep the complete *GPU* timing needed by the native scheduler whenever
    // it fits; do not put recordMs/fenceWaitMs in this small V1 receipt.
    const int withGpu=std::snprintf(destination,sizeof(destination),
        "RW_RASTER_PRESENT_READY;gpuBeautyMs=%.3f;rt3dSamples=%u;nrdFrameIndex=%u;nrdHistoryReset=%u;nrdGpuDispatches=%u",
        gpuBeautyMs,pathSamples,nrdFrameIndex,nrdHistoryReset,nrdGpuDispatches);
    if(withGpu>=0 && static_cast<std::size_t>(withGpu)<sizeof(destination))return true;

    // Corner case: unusually large GPU time / 32-bit counter values. Keep
    // the complete RT3D temporal/fence receipt, not a silently truncated line.
    const int receipt=std::snprintf(destination,sizeof(destination),
        "RW_RASTER_PRESENT_READY;rt3dSamples=%u;nrdFrameIndex=%u;nrdHistoryReset=%u;nrdGpuDispatches=%u",
        pathSamples,nrdFrameIndex,nrdHistoryReset,nrdGpuDispatches);
    return receipt>=0 && static_cast<std::size_t>(receipt)<sizeof(destination);
}

} // namespace rw_raster_rt3d_diagnostic
