#pragma once
// RT_MOTION_0F-4A: portable source contract for matched-seed LIGHTING gradients.
// This header is reference-only until HLSL replay + previous radiance and
// geometry-aware filtering are implemented; do not feed its output to NRD yet.
#include <algorithm>
#include <cmath>
#include <cstdint>
namespace rw_rt_motion0f4 {
inline uint32_t hash(uint32_t v) noexcept {
    v^=v>>16;v*=0x7feb352du;
    v^=v>>15;v*=0x846ca68bu;
    return v^(v>>16);
}
inline uint32_t seed(uint32_t worldXBits,uint32_t worldYBits,uint32_t worldZBits,
                     uint32_t primitive,uint32_t depth,uint32_t epoch) noexcept {
    return hash(worldXBits^hash(worldYBits)^hash(worldZBits)^hash(primitive*0x9e3779b9u)^
                hash(depth*0x85ebca6bu)^hash(epoch*0xc2b2ae35u));
}
struct Lobe {float r=0,g=0,b=0;};
struct Gradient {float value=0,confidence=1;bool valid=false;};
inline bool valid_radiance(Lobe a) noexcept {
    return std::isfinite(a.r)&&std::isfinite(a.g)&&std::isfinite(a.b)&&
        a.r>=0&&a.g>=0&&a.b>=0;
}
inline float luminance(Lobe a) noexcept {return a.r*0.2126f+a.g*0.7152f+a.b*0.0722f;}
inline Gradient paired_gradient(Lobe storedPrev,Lobe retracedPrev,
                               bool matchingSeed,bool matchingSurface,
                               float gain=1.5f) noexcept {
    // A different RNG path can *never* demonstrate a lighting change.
    if(!matchingSeed || !matchingSurface || !valid_radiance(storedPrev) ||
       !valid_radiance(retracedPrev) || !std::isfinite(gain) || gain<=0)
        return {};
    const float x=std::log1p(luminance(storedPrev));
    const float y=std::log1p(luminance(retracedPrev));
    const float gradient=std::abs(x-y);
    if(!std::isfinite(gradient))return {};
    // CANDIDATE mapping, not yet production-tuned for RELAX/NRD.
    return {gradient,std::clamp(std::exp2(-gain*gradient),0.0f,1.0f),true};
}
inline bool spatially_compatible(uint32_t aId,uint32_t bId,
                                 float normalDot,float depthA,float depthB) noexcept {
    if(aId!=bId || !std::isfinite(normalDot) || normalDot<0.9f ||
       !std::isfinite(depthA)||!std::isfinite(depthB)||depthA<=0||depthB<=0)return false;
    return std::abs(depthA-depthB)<=0.02f*std::max(depthA,depthB);
}
}
