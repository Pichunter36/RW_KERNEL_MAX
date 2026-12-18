#pragma once
#include <cstdint>
#include <cmath>
#include <algorithm>
#include <cstring>
namespace rw_rr_capture {
constexpr uint32_t frames=16,roi_size=128;
constexpr uint64_t max_frame_bytes=48ull*1024*1024;
// A clean command-list acquisition is not an abandoned capture frame.
inline const char* abandoned_recording_capture_error(bool recording,bool in_flight) noexcept {
    return in_flight?"FAILED_SUBMISSION_UNCERTAIN":recording?"FAILED_ABANDONED_RECORDING":nullptr;
}
struct Rect {uint32_t x=0,y=0,w=0,h=0;};
inline Rect region(uint32_t w,uint32_t h,bool full,uint32_t xp,uint32_t yp) noexcept {
    if(full)return {0,0,w,h};
    const auto rw=std::min(w,roi_size),rh=std::min(h,roi_size);
    const auto x=uint32_t(uint64_t(w)*std::min(xp,100u)/100u),y=uint32_t(uint64_t(h)*std::min(yp,100u)/100u);
    return {std::min(x>rw/2?x-rw/2:0u,w-rw),std::min(y>rh/2?y-rh/2:0u,h-rh),rw,rh};
}
inline Rect mapped(Rect r,uint32_t iw,uint32_t ih,uint32_t ow,uint32_t oh) noexcept {
    if(!iw||!ih)return {};
    const auto x=uint32_t(uint64_t(r.x)*ow/iw),y=uint32_t(uint64_t(r.y)*oh/ih);
    const auto right=uint32_t((uint64_t(r.x+r.w)*ow+iw-1)/iw),bottom=uint32_t((uint64_t(r.y+r.h)*oh+ih-1)/ih);
    return {x,y,right-x,bottom-y};
}
inline float half(uint16_t h) noexcept {
    const unsigned e=(h>>10)&31,m=h&1023;
    float x=e==0?std::ldexp(float(m),-24):e==31?(m?NAN:INFINITY):std::ldexp(float(1024+m),int(e)-25);
    return h&32768?-x:x;
}
struct MotionStats {uint64_t count=0,nonfinite=0;double sum2=0,max=0;void add(float x,float y) noexcept {if(!std::isfinite(x)||!std::isfinite(y)){++nonfinite;return;}const double a=double(x)*x+double(y)*y;++count;sum2+=a;max=std::max(max,std::sqrt(a));}double rms() const noexcept{return count?std::sqrt(sum2/double(count)):0;}};
// Geometric MV uses actual current sample (center + jitter), previous unjittered projection.
inline float geometric_motion(float prev_projected,float center,float current_jitter) noexcept {return prev_projected-(center+current_jitter);}
}
