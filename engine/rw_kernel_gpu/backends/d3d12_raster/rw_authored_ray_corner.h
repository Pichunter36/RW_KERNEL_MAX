#pragma once
#include "rw_material_chart.h"
#include <stdexcept>
#include <cmath>
namespace rw_authored_ray_corner {
// S210: mesh ranges must partition the exact source corner stream. Called
// before any native root-SRV upload/reuse; no public layout changes.
template<class Mesh> inline bool exact_mesh_ranges(const Mesh* meshes,size_t mesh_count,const uint32_t* offsets,size_t offset_count,uint64_t corner_count) noexcept {
    if(!meshes||!offsets||mesh_count==0||offset_count!=mesh_count||corner_count==0||corner_count>UINT32_MAX)return false;
    uint64_t expected=0;
    for(size_t i=0;i<mesh_count;++i){
        const uint64_t n=meshes[i].index_count;
        if(offsets[i]!=expected||n%3u||n>corner_count-expected)return false;
        expected+=n;
    }
    return expected==corner_count;
}
struct CornerV3 {rw_material_chart::CornerV2 uv;float shading_tangent[3];float authored_sign;};
static_assert(sizeof(rw_material_chart::CornerV2)==60&&sizeof(CornerV3)==76,"Ray corner SRV ABI");
static_assert(offsetof(CornerV3,shading_tangent)==60&&offsetof(CornerV3,authored_sign)==72,"Ray frame offsets");
inline CornerV3 corner(const rw_material_chart::CornerV2& uv,const float* tangent=nullptr){
    CornerV3 out{uv,{},0.f};
    if(tangent){
        if(uv.axis!=3u||(tangent[3]!=1.f&&tangent[3]!=-1.f))throw std::runtime_error("RW_FRAME187_RAY_SIGN");
        for(int k=0;k<3;++k){if(!std::isfinite(tangent[k]))throw std::runtime_error("RW_FRAME187_RAY_TANGENT");out.shading_tangent[k]=tangent[k];}
        out.authored_sign=tangent[3];
    }
    return out;
}
}
