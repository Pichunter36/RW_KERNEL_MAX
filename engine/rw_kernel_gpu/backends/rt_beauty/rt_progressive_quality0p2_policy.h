#pragma once
// S20F53 / PROGRESSIVE_QUALITY_0P2: isolated candidate routing only.
// View 157 remains a diagnostic selector in the existing Beauty V11 wire.
// 84.25 is exact in float32: integer 84 retains all coherent metric
// Progressive behavior while fractional 0.25 selects only the specular path.
#include <cstdint>
namespace rw_rt_progressive_quality0p2 {
inline constexpr std::uint32_t kCandidateView = 157u;
inline constexpr std::uint32_t kMetricRaygenQa = 84u;
inline constexpr float kCandidateFraction = 0.25f;
inline constexpr float kCandidateRaygenQa = 84.25f;
constexpr bool candidate(std::uint32_t qa, bool interactive) noexcept {
    return qa == kCandidateView && !interactive;
}
constexpr bool metric_progressive_raygen(float qa) noexcept {
    return qa >= 84.0f && qa < 85.0f && static_cast<std::uint32_t>(qa)==kMetricRaygenQa;
}
static_assert(kCandidateRaygenQa==84.0f+kCandidateFraction);
static_assert(metric_progressive_raygen(kCandidateRaygenQa));
static_assert(candidate(157u,false) && !candidate(157u,true));
static_assert(!candidate(0u,false) && !candidate(152u,false));
} // namespace rw_rt_progressive_quality0p2
