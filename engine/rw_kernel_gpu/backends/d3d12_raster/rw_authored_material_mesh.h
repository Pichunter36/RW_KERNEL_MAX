#pragma once
// MAT-1H.23A: renderer-private authored UV preparation. No authoring or
// topology mutation. Not a legacy DXR corner packet: S180 explicitly transports
// authored gradients through private CornerV2; legacy Corner rejects tag 3.
#include "rw_raster_autosmooth.h"
#include "rw_raster_mesh_snapshot.h"
#include <limits>
namespace rw_authored_material_mesh {
enum class Units : uint32_t { MetricMetres=0, Normalized=1 };
struct Input {
    const float* corner_uv=nullptr; // two floats per source INDEX, not vertex
    size_t corner_count=0;
    Units units=Units::MetricMetres;
    // Normalized UV is dimensionless. 1 UV unit maps to reference_mm before
    // existing repeatMM. Metric input must use exactly 1000 mm reference.
    float reference_mm=1000.f;
};
constexpr size_t kMaxPreparedBytes=256ull*1024ull*1024ull;
static_assert(sizeof(rw_raster_autosmooth::Vertex)==56,"existing raster layout");
struct Gradient {float u_per_mm[3],v_per_mm[3];};
static_assert(sizeof(Gradient)==24,"authored local affine gradient");
struct Prepared {
    rw_raster_autosmooth::Mesh raster;
    std::vector<Gradient> gradients; // one per original triangle
};
inline bool valid(const Input& in,size_t count) noexcept {
    return in.corner_uv&&count&&in.corner_count==count&&count%3==0&&count<=6'000'000u&&
        (in.units==Units::MetricMetres?in.reference_mm==1000.f:
         in.units==Units::Normalized&&std::isfinite(in.reference_mm)&&in.reference_mm>0.f);
}
inline bool within_prepared_budget(size_t count) noexcept {
    // Retained vertex/index/gradient/UV source + per-triangle group and chart.
    // Does not count temporary autosmooth topology or GPU residency.
    return count<=kMaxPreparedBytes/(sizeof(rw_raster_autosmooth::Vertex)+sizeof(uint32_t)+sizeof(Gradient)/3+8u+2u);
}
inline float narrow(double x){
    if(!std::isfinite(x)||std::abs(x)>std::numeric_limits<float>::max())
        throw std::runtime_error("RW_UV178_RANGE");
    const float f=static_cast<float>(x);
    if(x!=0.0&&f==0.f)throw std::runtime_error("RW_UV178_RANGE");
    return f;
}
using V3=std::array<double,3>;
using rw_raster_autosmooth::dot;
using rw_raster_autosmooth::cross;
inline V3 delta(const float* a,const float* b){return {double(b[0])-a[0],double(b[1])-a[1],double(b[2])-a[2]};}
// Solve gradients in the actual local triangle plane (UV metres / mm).
// Also produce the original shared derivative frame, with common scaling
// so the normal mapper can handle nonuniform transforms and mirror signs.
inline Gradient derive(const rw_raster_autosmooth::Vertex* v,rw_material_chart::Frame& frame){
    const auto p=delta(v[0].xyz,v[1].xyz),q=delta(v[0].xyz,v[2].xyz);
    const auto n=cross(p,q);const double n2=dot(n,n);
    const double u=double(v[1].uv_metric[0])-v[0].uv_metric[0],w=double(v[2].uv_metric[0])-v[0].uv_metric[0];
    const double s=double(v[1].uv_metric[1])-v[0].uv_metric[1],t=double(v[2].uv_metric[1])-v[0].uv_metric[1];
    const double det=u*t-s*w;
    const double uvscale=std::hypot(u,s)*std::hypot(w,t);
    if(!std::isfinite(n2)||n2<=0||!std::isfinite(det)||uvscale<=0||std::abs(det)<=1e-8*uvscale)
        throw std::runtime_error("RW_UV178_DEGENERATE_CHART");
    const auto a=cross(q,n),b=cross(n,p);
    V3 du{},dv{},T{},B{};
    for(int i=0;i<3;++i){
        du[i]=(u*a[i]+w*b[i])/n2;dv[i]=(s*a[i]+t*b[i])/n2;
        T[i]=(p[i]*t-q[i]*s)/det;B[i]=(q[i]*u-p[i]*w)/det;
    }
    const double scale=std::sqrt(std::max(dot(T,T),dot(B,B)));
    if(!std::isfinite(scale)||scale<=0)throw std::runtime_error("RW_UV178_FRAME");
    Gradient result{};
    for(int i=0;i<3;++i){result.u_per_mm[i]=narrow(du[i]);result.v_per_mm[i]=narrow(dv[i]);frame.tangent[i]=narrow(T[i]/scale);frame.bitangent[i]=narrow(B[i]/scale);}
    return result;
}
inline Prepared build(const float* xyz,uint32_t vertices,const uint32_t* indices,uint32_t count,const Input& in,
                      double degrees=rw_raster_autosmooth::kWorkingSmoothDegrees){
    if(!valid(in,count)||!within_prepared_budget(count))
        throw std::runtime_error("RW_UV178_INPUT_INVALID");
    for(size_t i=0;i<2ull*count;++i)if(!std::isfinite(in.corner_uv[i]))throw std::runtime_error("RW_UV178_RANGE");
    Prepared out{rw_raster_autosmooth::build(xyz,vertices,indices,count,degrees),{}};
    const double factor=in.units==Units::Normalized?double(in.reference_mm)*.001:1.0;
    out.gradients.reserve(count/3u);
    for(size_t i=0;i<count;++i){auto& v=out.raster.vertices[i];for(int j=0;j<2;++j)v.uv_metric[j]=narrow(double(in.corner_uv[2*i+j])*factor);}
    for(size_t i=0;i<count;i+=3){
        rw_material_chart::Frame frame{};
        out.gradients.push_back(derive(out.raster.vertices.data()+i,frame));
        for(int j=0;j<3;++j)out.raster.vertices[i+j].material_frame=frame;
    }
    // Explicit invalid legacy chart tag: rw_material_chart::corner rejects it.
    // Avoid accidentally using dominant-axis LOD for authored coordinates.
    std::fill(out.raster.material_chart_axes.begin(),out.raster.material_chart_axes.end(),uint8_t(3));
    return out;
}
// Exact source identity including UV-only edits, units, reference length and
// smoothing angle. Separate from legacy cache; no changes to legacy callers.
struct Snapshot {
    rw_raster_mesh_snapshot::Snapshot geometry;
    std::vector<float> uv;
    Units units=Units::MetricMetres;float reference_mm=1000.f;double degrees=25.;
    void capture(const float* xyz,size_t vertices,const uint32_t* indices,size_t count,const Input& in,double smooth){
        if(!valid(in,count)||!within_prepared_budget(count)||!xyz||!indices||!vertices||vertices>2'000'000u||!std::isfinite(smooth)||smooth<1.||smooth>89.)throw std::runtime_error("RW_UV178_INPUT_INVALID");
        for(size_t i=0;i<2*count;++i)if(!std::isfinite(in.corner_uv[i]))throw std::runtime_error("RW_UV178_RANGE");
        Snapshot next;next.geometry.capture(xyz,vertices,indices,count);next.uv.assign(in.corner_uv,in.corner_uv+2*count);
        next.units=in.units;next.reference_mm=in.reference_mm;next.degrees=smooth;*this=std::move(next);
    }
    bool matches(const float* xyz,size_t vertices,const uint32_t* indices,size_t count,const Input& in,double smooth)const noexcept{
        return valid(in,count)&&vertices<=2'000'000u&&units==in.units&&reference_mm==in.reference_mm&&degrees==smooth&&uv.size()==2*count&&
           geometry.matches(xyz,vertices,indices,count)&&std::memcmp(uv.data(),in.corner_uv,uv.size()*sizeof(float))==0;
    }
    uint64_t bytes()const noexcept{return geometry.bytes()+uint64_t(uv.size())*sizeof(float);}
};
}
