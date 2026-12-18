#pragma once
// II3-GRID: physical-pixel / millimetre grid LOD for native D3D12.
// Stateless, renderer-local, no Document authority and no public ABI change.
#include "rw_raster_matrix.h"
#include <cmath>
#include <algorithm>
#include <limits>
#include <cstdint>

namespace rw_raster_grid_policy {
inline bool intersect_plane(const float inverse[16],double x,double y,double z_plane,double out[3]) noexcept {
    // D3D clip depth 0..1. A point is eligible only in front of the camera.
    const double ndc[2]={x,y};
    double v[2][3]{};
    for(int k=0;k<2;++k){
        const double z=double(k);
        const double w=double(inverse[3])*ndc[0]+double(inverse[7])*ndc[1]+
                      double(inverse[11])*z+double(inverse[15]);
        if(!std::isfinite(w)||std::abs(w)<1e-9)return false;
        for(int i=0;i<3;++i){
            const double h=double(inverse[i])*ndc[0]+double(inverse[4+i])*ndc[1]+
                           double(inverse[8+i])*z+double(inverse[12+i]);
            v[k][i]=h/w;
            if(!std::isfinite(v[k][i]))return false;
        }
    }
    const double denom=v[1][2]-v[0][2];
    if(std::abs(denom)<1e-10)return false;
    const double t=(z_plane-v[0][2])/denom;
    if(!std::isfinite(t)||t<0.0||t>1.0)return false;
    for(int i=0;i<3;++i)out[i]=v[0][i]+t*(v[1][i]-v[0][i]);
    return std::isfinite(out[0])&&std::isfinite(out[1]);
}
inline float nice_step(double wanted_mm) noexcept {
    if(!(wanted_mm>0.)||!std::isfinite(wanted_mm))return 50.f;
    const double decade=std::pow(10.0,std::floor(std::log10(wanted_mm)));
    if(!(decade>0.)||!std::isfinite(decade))return 50.f;
    // Quantise floating-point projection noise before discrete 1/2/5 switching.
    // A ~1e-7 orbit matrix difference must not toggle 10mm <-> 20mm.
    const double mantissa=std::round((wanted_mm/decade)*10000.0)/10000.0;
    const double chosen=(mantissa<=1.?1.:mantissa<=2.?2.:mantissa<=5.?5.:10.)*decade;
    return static_cast<float>(std::clamp(chosen,0.01,1000000.));
}
// Grid spacing is selected from camera magnification, NEVER a ray/plane
// intersection at a screen row. The latter varies wildly with orbit pitch and
// hops between sample rows near the horizon even when zoom is unchanged.
// VP row norms are rotation invariant. For perspective the homogeneous W at
// the world grid anchor estimates distance without introducing a JS/Rust ABI.
inline float adaptive_step(const float view_projection[16],std::uint32_t width,std::uint32_t height,
                           float plane_z,float fallback_mm=50.f) noexcept {
    if(!width||!height||width>8192||height>8192||
       !std::isfinite(plane_z)||!rw_raster_math::finite(view_projection,16))return fallback_mm;
    const auto row_norm=[&](int r){
        return std::hypot(double(view_projection[r]),double(view_projection[r+4]),
                          double(view_projection[r+8]));
    };
    const double screen_x=row_norm(0)*double(width)*.5;
    const double screen_y=row_norm(1)*double(height)*.5;
    const double projection_w=row_norm(3);
    // Orthographic matrices have constant w=1 and a zero homogeneous W row.
    // In perspective a unit W row carries camera depth (in millimetres).
    const double w=(projection_w<1e-8)?1.0:
       double(view_projection[11])*double(plane_z)+double(view_projection[15]);
    if(!std::isfinite(w)||w<=1e-8)return fallback_mm;
    const double pixels_per_mm=std::max(screen_x,screen_y)/w;
    if(!(pixels_per_mm>1e-10)||!std::isfinite(pixels_per_mm))return fallback_mm;
    // Zoom determines the major/minor cell spacing; orbit only changes the
    // appearance of the projected grid, not the actual cell size.
    return nice_step(44.0/pixels_per_mm);
}

}
