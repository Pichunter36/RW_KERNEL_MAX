#pragma once
// RC66 / VS4-AA1D-C1: CPU mirror of conservative per-pixel temporal quality gates.
// This is a deterministic source policy test, NOT a D3D12 acceptance substitute.
#include <algorithm>
#include <cmath>
#include <cstdint>
namespace rw_raster_temporal_stability {
struct Rgb {float r,g,b;};
struct Evidence {
    float depth=0,coverage=1,alpha=1;
    float history_support=0,local_support=0,motion_px=0,motion_divergence=0;
    float current_luma=0,history_luma=0,local_mean_luma=0,local_variance=0;
    float bounded_history_luma=0;
    Rgb current{},history{};
};
inline bool finite_rgb(Rgb c) noexcept {
    return std::isfinite(c.r)&&std::isfinite(c.g)&&std::isfinite(c.b)&&
           c.r>=0.f&&c.g>=0.f&&c.b>=0.f;
}
inline float max_component_relative_difference(Rgb a,Rgb b) noexcept {
    return std::max({std::fabs(a.r-b.r)/std::max({a.r,b.r,0.05f}),
                     std::fabs(a.g-b.g)/std::max({a.g,b.g,0.05f}),
                     std::fabs(a.b-b.b)/std::max({a.b,b.b,0.05f})});
}
inline float history_weight(const Evidence& e) noexcept {
    if(!finite_rgb(e.current)||!finite_rgb(e.history)||
       !std::isfinite(e.depth)||e.depth<=0.f||e.depth>=0.99999f||
       !std::isfinite(e.alpha)||e.alpha<0.995f||
       !std::isfinite(e.coverage)||e.coverage<0.995f||
       !std::isfinite(e.history_support)||e.history_support<0.5f||
       !std::isfinite(e.local_support)||e.local_support<3.f||
       !std::isfinite(e.motion_px)||e.motion_px<0.f||
       !std::isfinite(e.motion_divergence)||e.motion_divergence>std::max(2.f,0.5f*e.motion_px+1.f)||
       !std::isfinite(e.current_luma)||e.current_luma<0.f||
       !std::isfinite(e.history_luma)||e.history_luma<0.f||
       !std::isfinite(e.local_mean_luma)||e.local_mean_luma<0.f||
       !std::isfinite(e.local_variance)||e.local_variance<0.f||
       !std::isfinite(e.bounded_history_luma)||e.bounded_history_luma<0.f)
       return 0.f;
    const float baseline=std::max(0.04f,std::max(e.current_luma,e.history_luma));
    const float delta=std::fabs(e.current_luma-e.history_luma);
    if(delta>0.28f*baseline||max_component_relative_difference(e.current,e.history)>0.38f)
        return 0.f;
    if(std::fabs(e.bounded_history_luma-e.local_mean_luma)>
       std::max(0.025f,1.25f*std::sqrt(e.local_variance)))return 0.f;
    const float weight=0.72f/(1.f+0.4f*e.motion_px)*
        (1.f-std::clamp(delta/(0.28f*baseline),0.f,1.f));
    return std::clamp(weight,0.f,0.72f);
}
}
