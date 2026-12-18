#pragma once
// RC88-S19E: conservative recognition of a standalone closed +Z cylinder mesh.
// RT receives triangles without authored primitive kind. This is deliberately
// fail-closed: ambiguous, composite, modified or non-Z meshes use shading guide.
// No scene/public ABI change: uses existing RWBeautySurface.padding[0..2].
#include <cstdint>
#include <cmath>
#include <algorithm>
#include <cstring>
namespace rw_rt6_analytic_cylinder {
struct Candidate {bool valid=false;float cx=0.0f,cy=0.0f,radius=0.0f;};
inline uint32_t bits(float value) noexcept {
    uint32_t out=0;std::memcpy(&out,&value,sizeof(out));return out;
}
inline Candidate detect(const float* xyz,uint32_t count,const uint32_t* indices,uint32_t indexCount) noexcept {
    Candidate result{};
    // The built-in cylinder has 2N ring vertices, two cap centers and 4N triangles.
    if(!xyz||!indices||count<8u||count>514u||indexCount%3u||
       (count-2u)%2u)return result;
    const uint32_t n=(count-2u)/2u;
    if(n<3u||n>256u||indexCount!=12u*n)return result;
    double sx=0,sy=0;
    float zmin=xyz[2],zmax=xyz[2];
    for(uint32_t i=0;i<count;i++){
        const float x=xyz[3u*i],y=xyz[3u*i+1u],z=xyz[3u*i+2u];
        if(!std::isfinite(x)||!std::isfinite(y)||!std::isfinite(z))return result;
        sx+=x;sy+=y;zmin=std::min(zmin,z);zmax=std::max(zmax,z);
    }
    const float cx=float(sx/count),cy=float(sy/count);
    const float height=zmax-zmin;
    if(!(height>1.e-5f))return result;
    float maxR=0;
    for(uint32_t i=0;i<count;i++){
        const float dx=xyz[3u*i]-cx,dy=xyz[3u*i+1u]-cy;
        maxR=std::max(maxR,std::sqrt(dx*dx+dy*dy));
    }
    if(!(maxR>1.e-5f))return result;
    const float zTol=std::max(1.e-5f,height*1.e-5f);
    const float rTol=std::max(1.e-5f,maxR*2.e-4f);
    uint32_t centers=0,ringsLo=0,ringsHi=0,centerLo=0,centerHi=0;
    for(uint32_t i=0;i<count;i++){
        const float dx=xyz[3u*i]-cx,dy=xyz[3u*i+1u]-cy;
        const float r=std::sqrt(dx*dx+dy*dy),z=xyz[3u*i+2u];
        const bool lo=std::fabs(z-zmin)<=zTol;
        const bool hi=std::fabs(z-zmax)<=zTol;
        if(lo==hi)return result;
        if(r<=rTol){centers++;centerLo+=lo;centerHi+=hi;}
        else if(std::fabs(r-maxR)<=rTol){ringsLo+=lo;ringsHi+=hi;}
        else return result;
    }
    if(centers!=2u||centerLo!=1u||centerHi!=1u||ringsLo!=n||ringsHi!=n)
        return result;
    for(uint32_t j=0;j<indexCount;j++)if(indices[j]>=count)return result;
    result.valid=true;result.cx=cx;result.cy=cy;result.radius=maxR;
    return result;
}
} // namespace rw_rt6_analytic_cylinder
