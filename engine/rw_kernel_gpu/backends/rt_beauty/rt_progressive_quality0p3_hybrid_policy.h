#pragma once
// S20F55 Progressive 0P3-2: late, non-additive Studio recovery.
// QA159 uses SAME DXR VNDF+Studio rays and current RGB/hitT vendor input as QA158.
// Accumulated FP32 specular mean is used solely by the guide-clipped compositor.
#include <cstdint>
namespace rw_rt_progressive_quality0p3_hybrid {
inline constexpr uint32_t kHybridQa=159u;
constexpr bool paired_nrd_input(uint32_t qa) noexcept {return qa==158u||qa==kHybridQa||qa==160u||qa==161u;}
constexpr bool progressive_mean_to_nrd(uint32_t qa) noexcept {return qa==157u;}
constexpr bool studio_mean_late_composite(uint32_t qa,bool interactive,bool studio) noexcept {
 return !interactive&&studio&&(qa==kHybridQa||qa==160u);
}
constexpr float recovery_weight(float roughness,float spp) noexcept {
 if(roughness>=0.16f||spp<=8.f)return 0.f;
 const float p=roughness<=0.06f?1.f:(0.16f-roughness)/0.10f;
 const float t=spp>=64.f?1.f:(spp-8.f)/56.f;
 return 0.72f*p*t*t*(3.f-2.f*t);
}
constexpr float combine(float current,float mean,float weight) noexcept {
 return current*(1.f-weight)+mean*weight; // no additive energy doubling
}
static_assert(paired_nrd_input(159u)&&paired_nrd_input(158u)&&paired_nrd_input(161u));
static_assert(!progressive_mean_to_nrd(159u)&&progressive_mean_to_nrd(157u));
static_assert(studio_mean_late_composite(159u,false,true));
static_assert(!studio_mean_late_composite(159u,true,true));
static_assert(!studio_mean_late_composite(159u,false,false));
static_assert(recovery_weight(.05f,64.f)>0.70f && recovery_weight(.18f,128.f)==0.f);
static_assert(combine(3.f,3.f,.72f)==3.f);
} // namespace rw_rt_progressive_quality0p3_hybrid
