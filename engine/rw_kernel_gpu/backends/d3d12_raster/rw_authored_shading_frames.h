#pragma once
// MAT-1H.23D.1 — CPU-only explicit shading-frame preparation candidate.
// Keep orthonormal authored TBN separate from chart derivatives (dP/dU,dP/dV).
// No active draw, ABI, or MikkTSpace generator is introduced by this header.
#include "rw_authored_material_mesh.h"
namespace rw_authored_shading_frames {
using rw_authored_material_mesh::V3;
using rw_authored_material_mesh::dot;
using rw_authored_material_mesh::cross;
struct Input {
    rw_authored_material_mesh::Input uv;
    const float* normals=nullptr; // 3 floats / source index
    const float* tangents=nullptr; // 4 floats / source index: xyz, sign
    size_t corner_count=0;
};
struct Frame {float normal[3], tangent[4];};
static_assert(sizeof(Frame)==28,"private explicit frame record");
constexpr double kUnitTolerance=1e-3;
constexpr double kOrthogonalTolerance=1e-3;
constexpr uint64_t kBudget=256ull*1024ull*1024ull;
inline bool valid(const Input& in,size_t count) noexcept {
    return in.normals&&in.tangents&&in.corner_count==count&&rw_authored_material_mesh::valid(in.uv,count);
}
inline bool within_budget(size_t vertices,size_t corners) noexcept {
    // Retained payload: source xyz/indices/UV/N/T, expanded raster/indices,
    // gradient, face group/chart, prepared explicit N/T. No temporary or GPU bytes.
    // Use conservative per-corner allowance, bounded arithmetic.
    return vertices>0&&vertices<=2'000'000u&&corners<=6'000'000u&&
        uint64_t(vertices)*12+uint64_t(corners)*144<=kBudget&&
        rw_authored_material_mesh::within_prepared_budget(corners);
}
inline V3 vector(const float* p){return {p[0],p[1],p[2]};}
inline V3 unit(V3 a){
    const double len=std::sqrt(dot(a,a));
    if(!std::isfinite(len)||len<1e-8)throw std::runtime_error("RW_FRAME183_DEGENERATE");
    for(auto& x:a)x/=len;
    return a;
}
inline Frame orthogonalize(V3 n,V3 t,float sign){
    if(sign!=1.f&&sign!=-1.f)throw std::runtime_error("RW_FRAME183_SIGN");
    n=unit(n);const double projection=dot(n,t);
    for(size_t k=0;k<3;++k)t[k]-=projection*n[k];
    t=unit(t);Frame out{};
    for(size_t k=0;k<3;++k){out.normal[k]=static_cast<float>(n[k]);out.tangent[k]=static_cast<float>(t[k]);}
    out.tangent[3]=sign;return out;
}
inline Frame prepare_corner(const float* n,const float* t){
    const auto N=vector(n),T=vector(t);
    const double nl=std::sqrt(dot(N,N)),tl=std::sqrt(dot(T,T)),nt=dot(N,T);
    if(!std::isfinite(nl)||!std::isfinite(tl)||!std::isfinite(nt)||
       std::abs(nl-1.)>kUnitTolerance||std::abs(tl-1.)>kUnitTolerance||std::abs(nt)>kOrthogonalTolerance)
        throw std::runtime_error("RW_FRAME183_NON_ORTHONORMAL");
    return orthogonalize(N,T,t[3]);
}
inline V3 bitangent(const Frame& frame){
    auto b=cross(vector(frame.normal),vector(frame.tangent));
    for(auto& x:b)x*=frame.tangent[3];
    return b;
}
// Local-space interpolation oracle only. Transform and mapping semantics must
// be defined at GPU cutover; never reuse this as a chart derivative.
inline Frame interpolate(const Frame* corners,const V3& weights){
    double sum=0.; V3 n{},t{};
    for(size_t i=0;i<3;++i){
        if(!std::isfinite(weights[i])||weights[i]<0.||weights[i]>1.||corners[i].tangent[3]!=corners[0].tangent[3])
            throw std::runtime_error("RW_FRAME183_INTERPOLATION");
        sum+=weights[i];
        for(size_t k=0;k<3;++k){n[k]+=weights[i]*corners[i].normal[k];t[k]+=weights[i]*corners[i].tangent[k];}
    }
    if(std::abs(sum-1.)>1e-6)throw std::runtime_error("RW_FRAME183_INTERPOLATION");
    return orthogonalize(n,t,corners[0].tangent[3]);
}
struct Prepared {
    rw_authored_material_mesh::Prepared chart; // unchanged legacy/UV derivative carrier
    std::vector<Frame> frames; // separate per-corner authored basis
};
inline Prepared build(const float* xyz,uint32_t vertices,const uint32_t* indices,uint32_t count,
                      const Input& in,double smooth=rw_raster_autosmooth::kWorkingSmoothDegrees){
    if(!xyz||!indices||!valid(in,count)||!within_budget(vertices,count))
        throw std::runtime_error("RW_FRAME183_INPUT_INVALID");
    // Preflight all source frames before preparation. Sign can change across a
    // seam but must be constant within each triangle for this narrow candidate.
    for(size_t i=0;i<count;++i){
        const auto f=prepare_corner(in.normals+3*i,in.tangents+4*i);
        if(f.tangent[3]!=in.tangents[4*(i-i%3)+3])throw std::runtime_error("RW_FRAME183_TRIANGLE_SIGN");
    }
    Prepared out{rw_authored_material_mesh::build(xyz,vertices,indices,count,in.uv,smooth),{}};
    out.frames.reserve(count);
    for(size_t i=0;i<count;++i)out.frames.push_back(prepare_corner(in.normals+3*i,in.tangents+4*i));
    return out;
}
// Construct only from a validated source. Own both raw bytes (exact identity)
// and prepared values; no pointer to producer memory survives capture.
struct Entry {
    rw_authored_material_mesh::Snapshot source;
    std::vector<float> normals,tangents;
    Prepared prepared;
    static Entry capture(const float* xyz,uint32_t vertices,const uint32_t* indices,uint32_t count,
                         const Input& in,double smooth=rw_raster_autosmooth::kWorkingSmoothDegrees){
        Entry e;
        e.prepared=build(xyz,vertices,indices,count,in,smooth);
        e.source.capture(xyz,vertices,indices,count,in.uv,smooth);
        e.normals.assign(in.normals,in.normals+3ull*count);
        e.tangents.assign(in.tangents,in.tangents+4ull*count);
        return e;
    }
    bool matches(const float* xyz,uint32_t vertices,const uint32_t* indices,uint32_t count,
                 const Input& in,double smooth=rw_raster_autosmooth::kWorkingSmoothDegrees)const noexcept {
        return valid(in,count)&&within_budget(vertices,count)&&source.matches(xyz,vertices,indices,count,in.uv,smooth)&&
            normals.size()==3ull*count&&tangents.size()==4ull*count&&
            std::memcmp(normals.data(),in.normals,normals.size()*sizeof(float))==0&&
            std::memcmp(tangents.data(),in.tangents,tangents.size()*sizeof(float))==0;
    }
};
}
