#pragma once
// HF2-I: renderer-local Beauty visibility decision (not a CAD/geometry ABI).
// The existing GPU capture proved that the authoritatively outward Cylinder
// is screen-back-facing in the current D3D12 projection convention. Cull FRONT
// for positively oriented closed shells, reverse for mirrored instances.
// Unknown topology, non-affine/degenerate transforms: never infer one-sidedness.
#include <cmath>
namespace rw_raster_facing {
enum class Cull { None, Front, Back };
inline Cull select(bool closed_outward,const float model_column_major[16]) noexcept {
    if(!closed_outward||!model_column_major)return Cull::None;
    const auto& m=model_column_major;
    // Reject projective matrices; this input represents affine instances only.
    for(unsigned i=0;i<16;++i)if(!std::isfinite(m[i]))return Cull::None;
    if(std::abs(m[3])>1.0e-7f||std::abs(m[7])>1.0e-7f||
       std::abs(m[11])>1.0e-7f||std::abs(m[15]-1.0f)>1.0e-7f)
        return Cull::None;
    const double a0=m[0],a1=m[1],a2=m[2];
    const double b0=m[4],b1=m[5],b2=m[6];
    const double c0=m[8],c1=m[9],c2=m[10];
    const double determinant=a0*(b1*c2-b2*c1)-a1*(b0*c2-b2*c0)+a2*(b0*c1-b1*c0);
    const double na=std::sqrt(a0*a0+a1*a1+a2*a2);
    const double nb=std::sqrt(b0*b0+b1*b1+b2*b2);
    const double nc=std::sqrt(c0*c0+c1*c1+c2*c2);
    const double scale=na*nb*nc;
    if(!std::isfinite(determinant)||!std::isfinite(scale)||
       scale<=0.0||std::abs(determinant)<=1.0e-10*scale)return Cull::None;
    return determinant>0.0?Cull::Front:Cull::Back;
}
} // namespace rw_raster_facing
