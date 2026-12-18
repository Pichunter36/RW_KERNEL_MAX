#pragma once
// S20F39: portable, private NRD projection W-row round-off repair.
// Source cameras are ordinary orthographic or perspective projection*view;
// the CPU float32 extraction P=VP*inverse(rebuiltView) can leave clip.w's
// constant at 1+ ulp of the world-space camera translation. This is not
// an off-axis/oblique camera. Canonicalize only after independent W-row and
// IEEE-754 cancellation-budget checks; reject a truly nonstandard matrix.
#include "rt6_nrd_metric_space.h"
#include <cmath>
#include <cfloat>
#include <algorithm>
namespace rw_rt_nrd_projection_repair {
inline bool try_repair_perspective(float* p,const float* sourceVP,
                                   const float* worldToView,const float* eye) noexcept {
    if(!p||!sourceVP||!worldToView||!eye)return false;
    for(int i=0;i<16;i++)if(!std::isfinite(p[i])||!std::isfinite(sourceVP[i])||
                             !std::isfinite(worldToView[i]))return false;
    for(int i=0;i<3;i++)if(!std::isfinite(eye[i]))return false;
    // Do not transform an orthographic or genuinely oblique perspective lens.
    const float w=p[11];
    const float sign=w>=0.f?1.f:-1.f;
    if(std::fabs(w-sign)>0.001f||std::fabs(p[3])>0.0001f||
       std::fabs(p[7])>0.0001f)return false;
    // The residual is due to products of *float32 world-space* VP and inverse
    // view. The tolerance is proportional to the cancellation operands, not
    // a fixed acceptance of arbitrary W translation. Bound conservatively.
    const double cancellation=1.0+
        std::fabs(double(sourceVP[3])*eye[0])+
        std::fabs(double(sourceVP[7])*eye[1])+
        std::fabs(double(sourceVP[11])*eye[2])+
        std::fabs(double(sourceVP[15]));
    const double bound=24.0*double(FLT_EPSILON)*cancellation;
    if(std::fabs(double(p[15]))>bound)return false;
    // Independent source VP W-row parity: no silent change of projection.
    // View[2] is the forward axis, View[14] its camera translation.
    for(int c=0;c<4;c++){
        const double expected=double(sourceVP[4*c+3]);
        const double reconstructed=double(sign)*worldToView[4*c+2];
        const double tolerance=24.0*double(FLT_EPSILON)*
            (1.0+std::fabs(expected)+std::fabs(reconstructed));
        if(std::fabs(expected-reconstructed)>tolerance)return false;
    }
    // Preserve P's physical XY/ZW scales, near/far, depth and camera jitter.
    p[3]=0.f;p[7]=0.f;p[11]=sign;p[15]=0.f;
    return rw_rt6_nrd_metric_space::is_perspective(p);
}
} // namespace rw_rt_nrd_projection_repair
