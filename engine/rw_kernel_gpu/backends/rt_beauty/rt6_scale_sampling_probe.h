#pragma once
// RT6-S14: viewport-only diagnostic policy. No effect on FINAL or authored scene.
// QA codes 14..17 are consumed only by RT3C2B shader. The original 0..13
// branches retain their legacy semantics. Measurements use RW world millimetres.
#include <algorithm>
#include <cmath>
#include <cstdint>
namespace rw_rt6_scale_sample {
inline constexpr bool valid(uint32_t diagnosticView){return diagnosticView>=28u&&diagnosticView<=31u;}
inline constexpr uint32_t qa(uint32_t diagnosticView){return diagnosticView-14u;}
inline constexpr bool scene_bias(uint32_t diagnosticView){return diagnosticView==29u||diagnosticView==31u;}
inline constexpr bool pixel_seed(uint32_t diagnosticView){return diagnosticView==30u||diagnosticView==31u;}
// Diagnostic alternative independent of camera hit distance. The hard floor
// and ceiling are experiment safeguards, not a recommended production policy.
inline float scene_epsilon(float radiusMm){
 return std::clamp(radiusMm*1.0e-4f,0.005f,1.0f);
}
inline float legacy_epsilon(float hitDistanceMm){
 return std::max(0.05f,hitDistanceMm*1.0e-4f);
}
}
