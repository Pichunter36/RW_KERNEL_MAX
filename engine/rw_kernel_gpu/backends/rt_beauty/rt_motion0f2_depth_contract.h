#pragma once
// RT_MOTION_0F-2 portable mathematical reference; matches TEST HLSL.
// This is GEOMETRIC depth correspondence, NOT NRD lighting-history confidence.
#include <cmath>
#include <algorithm>
namespace rw_rt_motion0f2 {
inline bool depth_agrees(float currentViewZM,float motionDeltaZM,float previousViewZM) noexcept {
    const float expected=currentViewZM+motionDeltaZM;
    if(!std::isfinite(expected)||!std::isfinite(previousViewZM)||
       expected<=0.f||previousViewZM<=0.f)return false;
    const float tolerance=std::max(0.025f,0.01f*expected);
    return std::fabs(previousViewZM-expected)<=tolerance;
}
inline bool accepts(float idWeight,float depthWeight,bool testDepth) noexcept {
    return std::isfinite(idWeight)&&std::isfinite(depthWeight)&&
        idWeight>=0.5f&&(!testDepth||depthWeight>=0.5f);
}
}
