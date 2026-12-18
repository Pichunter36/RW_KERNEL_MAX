#pragma once
// RC53/VS3-C2B4: viewport-budgeted spatial AA for DXR secondary reflections.
// Pure, portable policy; no GPU allocations or extra public raster parameters.
#include <cstdint>

namespace rw_raster_reflection_budget {
constexpr uint64_t kRayBudget1080p4x=uint64_t(1920u)*1080u*4u;
// 16/32/48/64 are existing viewer quality levels, also SSR fallback steps.
constexpr uint32_t requested_samples(uint32_t quality_steps) noexcept {
    return quality_steps<=16u?1u:quality_steps<=32u?2u:quality_steps<=48u?3u:4u;
}
constexpr uint32_t dxr_samples(uint32_t width,uint32_t height,uint32_t quality_steps) noexcept {
    if(!width||!height)return 1u;
    const uint64_t pixels=uint64_t(width)*uint64_t(height);
    const uint64_t affordable=kRayBudget1080p4x/pixels;
    const uint32_t limit=affordable>=4u?4u:affordable>=3u?3u:affordable>=2u?2u:1u;
    const uint32_t wanted=requested_samples(quality_steps);
    return wanted<limit?wanted:limit;
}
static_assert(dxr_samples(1920,1080,64)==4u,"1080p 4x spatial AA");
static_assert(dxr_samples(2560,1440,64)==2u,"1440p budget");
static_assert(dxr_samples(3840,2160,64)==1u,"4K budget");
} // namespace rw_raster_reflection_budget
