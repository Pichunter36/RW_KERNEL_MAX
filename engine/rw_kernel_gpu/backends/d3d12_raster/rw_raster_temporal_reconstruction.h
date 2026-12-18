#pragma once
// R8-RC65 / VS4-AA1D-B2: pure C++17 policy mirror for GPU HDR temporal reconstruction.
// No D3D12 dependency, no mutation of Document or Viewport Gateway ACK.
#include <algorithm>
#include <cmath>
#include <cstdint>
namespace rw_raster_temporal_reconstruction {
struct Rgb {float r,g,b;};
inline bool finite(Rgb c) noexcept {
    return std::isfinite(c.r)&&std::isfinite(c.g)&&std::isfinite(c.b)&&
           c.r>=0.f&&c.g>=0.f&&c.b>=0.f;
}
inline float luma(Rgb c) noexcept {return 0.2126f*c.r+0.7152f*c.g+0.0722f*c.b;}
inline float history_weight(float speed_px,float new_luma,float old_luma) noexcept {
    if(!std::isfinite(speed_px)||speed_px<0||!std::isfinite(new_luma)||
       !std::isfinite(old_luma)||new_luma<0||old_luma<0)return 0.f;
    const float delta=std::fabs(new_luma-old_luma);
    const float baseline=std::max(0.04f,std::max(new_luma,old_luma));
    if(delta>0.35f*baseline)return 0.f;
    const float motion=1.f/(1.f+0.25f*speed_px);
    const float reactive=1.f-std::clamp(delta/(0.35f*baseline),0.f,1.f);
    return std::clamp(0.82f*motion*reactive,0.f,0.82f);
}
inline Rgb clamp_local(Rgb color,Rgb lo,Rgb hi) noexcept {
    return {std::clamp(color.r,lo.r,hi.r),std::clamp(color.g,lo.g,hi.g),
            std::clamp(color.b,lo.b,hi.b)};
}
inline Rgb reconstruct(Rgb current,Rgb old,Rgb lo,Rgb hi,float motion_px) noexcept {
    if(!finite(current)||!finite(old)||!finite(lo)||!finite(hi))return current;
    const float weight=history_weight(motion_px,luma(current),luma(old));
    const Rgb b=clamp_local(old,lo,hi);
    return {current.r+(b.r-current.r)*weight,current.g+(b.g-current.g)*weight,
            current.b+(b.b-current.b)*weight};
}
struct BilinearSample {float weight;bool valid_depth;};
inline bool reliable_support(const BilinearSample samples[4]) noexcept {
    float sum=0;
    for(int i=0;i<4;++i){
        const auto& s=samples[i];
        if(!std::isfinite(s.weight)||s.weight<0||s.weight>1)return false;
        if(s.valid_depth)sum+=s.weight;
    }
    return sum>=0.5f;
}
}
