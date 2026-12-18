#pragma once
// S20F54 PROGRESSIVE_QUALITY_0P3: A/B of NRD input ownership, not a production change.
// QA157 and QA158 run EXACTLY the same VNDF+Studio DXR rays and sampler epoch.
// QA157 packs accumulated diffuse/specular FP32 means with current hitT.
// QA158 packs CURRENT RGB with its OWN hitT. NRD alone owns temporal smoothing.
// Progressive RAW FP32 still accumulates physical means and is never clamped.
#include <cstdint>
namespace rw_rt_progressive_quality0p3 {
inline constexpr uint32_t kMeanCandidate=157u;
inline constexpr uint32_t kPairedSampleCandidate=158u;
constexpr bool paired_sample(uint32_t qa,bool interactive) noexcept {
    return !interactive && qa==kPairedSampleCandidate;
}
constexpr bool same_pathtraced_rays(uint32_t a,uint32_t b) noexcept {
    return (a==kMeanCandidate && b==kPairedSampleCandidate) ||
           (b==kMeanCandidate && a==kPairedSampleCandidate);
}
constexpr bool uses_fp32_mean_for_nrd(uint32_t qa) noexcept {
    return qa==kMeanCandidate; // QA158: pack current sample, retain means for RAW only
}
static_assert(paired_sample(158u,false) && !paired_sample(158u,true));
static_assert(same_pathtraced_rays(157u,158u));
static_assert(!uses_fp32_mean_for_nrd(158u) && uses_fp32_mean_for_nrd(157u));
} // namespace rw_rt_progressive_quality0p3
