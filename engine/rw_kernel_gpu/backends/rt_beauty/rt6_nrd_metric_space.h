#pragma once
// RC88-S20E14 / NRD scale-invariance A/B -- pure, vendor-independent math.
// Column-major matrices; world points inside RELAX are converted mm -> m.
// If M_mm=P_mm*WV_mm, then P_m*WV_m*(point_mm*.001) == M_mm*point_mm.
// No changes to physical geometry, color, normal, motion or jitter.
#include <cstdint>
namespace rw_rt6_nrd_metric_space {
constexpr uint32_t kProbe=9u;
constexpr uint32_t kProductionCandidateQa=152u;
constexpr uint32_t kProductionCandidateProbe=kProbe; // same coherent metre policy as QA148
constexpr float kMillimetresToMetres=0.001f;
constexpr float kMetresToMillimetres=1000.0f;
constexpr bool enabled(uint32_t probe) noexcept {return probe==kProbe;}
constexpr uint32_t kMatrixOnlyProbe=10u;
constexpr uint32_t kDepthOnlyProbe=11u;
constexpr uint32_t kMillimetreBaselineProbe=12u;
// Private real-time 2.5D screen-space motion. All NRD world matrices/depth
// remain metric and identical to the production QA000 contract.
constexpr uint32_t kInteractive25DMotionProbe=13u;
constexpr bool metric_matrices(uint32_t probe) noexcept {return probe==kProbe||probe==kMatrixOnlyProbe||probe==kInteractive25DMotionProbe;}
constexpr bool metric_depth_and_range(uint32_t probe) noexcept {return probe==kProbe||probe==kDepthOnlyProbe||probe==kInteractive25DMotionProbe;}
constexpr bool is_forensic(uint32_t probe) noexcept {return probe>=kProbe&&probe<=kMillimetreBaselineProbe;}
// NRD expects a STANDARD camera projection, not just an equivalent NDC.
// In a perspective matrix the homogeneous W row must retain its +/-1
// Z coefficient. Multiplying the entire spatial part of projection by 1000
// makes clip.w = 1000 * viewZ and violates the NRD frustum contract, even
// though dividing clip.xy by clip.w happens to return the correct NDC.
inline bool is_perspective(const float* projection) noexcept {
    const float wFromZ=projection[11], constantW=projection[15];
    return ((wFromZ>0.999f && wFromZ<1.001f) ||
            (wFromZ< -0.999f && wFromZ> -1.001f)) &&
            constantW> -1.0e-5f && constantW<1.0e-5f;
}
inline bool is_orthographic(const float* projection) noexcept {
    return projection[11]> -1.0e-5f && projection[11]<1.0e-5f &&
           projection[15]>0.999f && projection[15]<1.001f;
}
inline bool standard_projection(const float* projection) noexcept {
    return is_perspective(projection) || is_orthographic(projection);
}
inline void convert(float* worldToView,float* viewToClip) noexcept {
    // View translation mm->m; rotation unchanged. This keeps viewZ in metres.
    for(int row=0;row<3;row++)worldToView[12+row]*=kMillimetresToMetres;
    if(is_perspective(viewToClip)){
        // P_m = 0.001 * P_mm * Scale(1000,1000,1000,1).
        // Thus projection spatial columns (including W-from-Z) are UNCHANGED
        // and the constant column (notably the near/far depth term) is /1000.
        // Clip coordinates become 0.001 * clip_mm; NDC and +/-1 W form stay valid.
        for(int row=0;row<4;row++)viewToClip[12+row]*=kMillimetresToMetres;
    }else if(is_orthographic(viewToClip)){
        // Ortho W is constant 1: convert mm-view into m-view with P_m=P_mm*S1000.
        for(int col=0;col<3;col++)for(int row=0;row<4;row++)
            viewToClip[col*4+row]*=kMetresToMillimetres;
    }
    // A nonstandard projection is rejected by the bridge before this call.
}
inline float denoising_range(uint32_t probe) noexcept {
    return metric_depth_and_range(probe)?500.0f:500000.0f;
}
} // namespace rw_rt6_nrd_metric_space
