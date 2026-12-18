#pragma once
// RW_KERNEL_GPU S20D: immutable subpixel sampling policy.
// Samples are in SOURCE-resolution pixels. Camera matrices remain unjittered.
// Keep previous jitter only after the existing accepted GPU fence.
#include <array>
#include <cstdint>
#include <cmath>
namespace rw_rt_subpixel {
inline float radical_inverse(uint32_t i,uint32_t base) noexcept {
    float result=0.0f,inv=1.0f/float(base);
    while(i){result+=float(i%base)*inv;i/=base;inv/=float(base);}
    return result;
}
inline std::array<float,2> sample(uint32_t sampleIndex,bool enabled) noexcept {
    if(!enabled)return {0.0f,0.0f};
    // Index 1 first: Halton(2,3) gives (0,-1/6) px.
    const uint32_t i=sampleIndex+1u;
    return {radical_inverse(i,2u)-0.5f,radical_inverse(i,3u)-0.5f};
}
inline bool mixed(float hitCoverage,float identityConsistency) noexcept {
    return (hitCoverage>0.000001f && hitCoverage<0.999999f) ||
           identityConsistency<0.999999f;
}
inline bool enabled(uint32_t qa) noexcept {return qa==0u || qa==157u || qa==158u || qa==159u || qa==160u || qa==161u || (qa>=105u&&qa<=152u) || qa==162u || qa==163u;}
}
