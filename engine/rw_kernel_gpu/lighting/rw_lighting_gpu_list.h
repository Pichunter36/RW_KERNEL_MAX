#pragma once
// RW LIGHTING GPU LIST 0.1 — private D3D12/DXR transport, not a Project/Pilot wire.
// Host supplies an ordered, validated list. No D3D12 device ownership here.
#include <array>
#include <cmath>
#include <cstdint>
#include <stdexcept>
#include <utility>
#include <vector>
namespace rw_lighting_gpu {
static constexpr uint32_t kMaxLights=256u;
// Four float4 rows; HLSL RWLightingRectGpu matches exactly (64-byte stride).
struct alignas(16) RectLight {
    std::array<float,4> centerHalfWidth{};
    std::array<float,4> tangentHalfHeight{};
    std::array<float,4> normalCalibration{};
    std::array<float,4> colorIntensity{};
};
static_assert(sizeof(RectLight)==64,"RW_LIGHTING_RECT_GPU_0.1_STRIDE");
struct List {
    std::vector<RectLight> lights;
    std::array<uint32_t,64> metadata{}; // root CBV must be 256 bytes
    // Empty lists still bind one valid zero-valued SRV element; shader uses count=0.
    std::vector<RectLight> gpu_bytes()const {
        return lights.empty()?std::vector<RectLight>(1):lights;
    }
};
inline List make_list(std::vector<RectLight> lights){
    if(lights.size()>kMaxLights)throw std::runtime_error("RW_LIGHTING_GPU_COUNT_EXCEEDED");
    for(const RectLight& l:lights){
        for(const auto& row:{l.centerHalfWidth,l.tangentHalfHeight,
                             l.normalCalibration,l.colorIntensity})
            for(float v:row)if(!std::isfinite(v))
                throw std::runtime_error("RW_LIGHTING_GPU_LIGHT_NONFINITE");
        if(l.centerHalfWidth[3]<=0.f||l.tangentHalfHeight[3]<=0.f||
           l.normalCalibration[3]<0.f||l.colorIntensity[3]<0.f)
            throw std::runtime_error("RW_LIGHTING_GPU_LIGHT_INVALID");
        for(unsigned c=0;c<3;c++)if(l.colorIntensity[c]<0.f)
            throw std::runtime_error("RW_LIGHTING_GPU_LIGHT_COLOR_INVALID");
    }
    List result;
    result.metadata[0]=static_cast<uint32_t>(lights.size());
    result.lights=std::move(lights);
    return result;
}
} // namespace rw_lighting_gpu
