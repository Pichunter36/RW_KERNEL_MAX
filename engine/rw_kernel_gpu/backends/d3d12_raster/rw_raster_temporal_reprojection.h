#pragma once
// RC64: portable acceptance guard and pixel-coordinate projection convention.
#include <array>
#include <cmath>
#include <cstdint>
namespace rw_raster_temporal_reprojection {
struct Pixel {float x=0,y=0;};
inline bool finite(Pixel p) noexcept {return std::isfinite(p.x)&&std::isfinite(p.y);}
inline Pixel previous_pixel(Pixel current_center,Pixel unjittered_velocity,
                            Pixel current_jitter,Pixel accepted_jitter) noexcept {
 return {current_center.x-unjittered_velocity.x-current_jitter.x+accepted_jitter.x,
         current_center.y-unjittered_velocity.y-current_jitter.y+accepted_jitter.y};
}
inline bool accepts(float current_depth,float previous_depth,Pixel velocity,
                    Pixel prev_position,uint32_t width,uint32_t height,
                    bool msaa4,float coverage) noexcept {
 if(!width||!height||!finite(velocity)||!finite(prev_position)||
    std::fabs(velocity.x)>=32752.f||std::fabs(velocity.y)>=32752.f||
    !std::isfinite(current_depth)||!std::isfinite(previous_depth)||
    current_depth<=0.f||current_depth>=0.99999f||
    previous_depth<=0.f||previous_depth>=0.99999f||
    prev_position.x<0||prev_position.y<0||
    prev_position.x>=float(width)||prev_position.y>=float(height)||
    (msaa4&&(!std::isfinite(coverage)||coverage<0.995f)))return false;
 return std::fabs(current_depth-previous_depth)<=
    std::fmax(0.004f,0.015f*std::fmax(current_depth,previous_depth));
}
}
