#pragma once
// RC83 RT1B / GPU internal: portable camera and accumulation identity.
// Source unit: mm; matrices are RH/Z-up column-major, clip Z [0,1].
// No D3D12, Windows, editor, or RW_KERNEL dependencies.
#include "../d3d12_raster/rw_raster_matrix.h"
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <limits>
namespace rw_rt1b {
inline uint64_t mix(uint64_t state,const void* bytes,size_t count) noexcept {
    auto p=static_cast<const uint8_t*>(bytes);
    for(size_t i=0;i<count;++i){state^=p[i];state*=1099511628211ull;}
    return state;
}
inline constexpr uint64_t kHashOffset=14695981039346656037ull;
inline bool flag(const wchar_t* text) noexcept {
    return text && text[0]==L'1' && text[1]==L'\0';
}
struct Camera {std::array<float,16> constants{};bool ortho=false;};
inline bool camera(const float* vp,const float* authoredPosition,Camera& result) noexcept {
    if(!vp||!authoredPosition)return false;
    for(int i=0;i<16;++i)if(!std::isfinite(vp[i]))return false;
    for(int i=0;i<3;++i)if(!std::isfinite(authoredPosition[i]))return false;
    float inv[16]{};
    if(!rw_raster_math::inverse_column(vp,inv))return false;
    auto unproject=[&](float x,float y,float z,std::array<double,3>& out)->bool{
        const double q[4]={double(x),double(y),double(z),1.0};
        double v[4]{};
        for(int r=0;r<4;++r)for(int c=0;c<4;++c)v[r]+=inv[c*4+r]*q[c];
        if(!std::isfinite(v[3])||std::abs(v[3])<1e-12)return false;
        for(int k=0;k<3;++k){out[k]=v[k]/v[3];if(!std::isfinite(out[k]))return false;}
        return true;
    };
    std::array<double,3> center{},right{},up{},nearCenter{};
    if(!unproject(0,0,0.5f,center)||!unproject(1,0,0.5f,right)||
       !unproject(0,1,0.5f,up)||!unproject(0,0,0.0f,nearCenter))return false;
    const bool orthographic=std::abs(vp[3])+std::abs(vp[7])+std::abs(vp[11])<1e-5f &&
        std::abs(vp[15]-1.0f)<1e-4f;
    const std::array<double,3> origin=orthographic?nearCenter:
        std::array<double,3>{authoredPosition[0],authoredPosition[1],authoredPosition[2]};
    double forward[3]{},dx[3]{},dy[3]{};
    double dist2=0.0;
    for(int i=0;i<3;++i){forward[i]=center[i]-origin[i];dx[i]=right[i]-center[i];
        dy[i]=up[i]-center[i];dist2+=forward[i]*forward[i];}
    const double distance=std::sqrt(dist2);
    if(!std::isfinite(distance)||distance<1e-7)return false;
    const double scale=orthographic?1.0:1.0/distance;
    auto& c=result.constants;
    for(int i=0;i<3;++i){
        c[i]=float(origin[i]);c[4+i]=float(forward[i]/distance);
        c[8+i]=float(dx[i]*scale);c[12+i]=float(dy[i]*scale);
    }
    c[3]=0.0f;c[7]=orthographic?1.0f:0.0f;
    c[11]=1.0f;c[15]=1.0f;
    for(float f:c)if(!std::isfinite(f))return false;
    result.ortho=orthographic;
    return true;
}
}
