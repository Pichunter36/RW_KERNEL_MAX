#pragma once
// Renderer-private metric chart transport. UV is in metres, chart axis is
// chosen exactly once from the double-precision source face normal.
#include <array>
#include <cmath>
#include <cstdint>
#include <vector>
#include <stdexcept>
namespace rw_material_chart {
inline uint32_t dominant_axis(const std::array<double,3>& n) noexcept {
    const double x=std::abs(n[0]),y=std::abs(n[1]),z=std::abs(n[2]);
    return x>=y&&x>=z?0u:y>=z?1u:2u;
}
inline std::array<float,2> metric_uv0(const float* p,uint32_t axis) noexcept {
    return axis==0u?std::array<float,2>{p[1]*.001f,-p[2]*.001f}:
        axis==1u?std::array<float,2>{p[0]*.001f,-p[2]*.001f}:
                 std::array<float,2>{p[0]*.001f,-p[1]*.001f};
}
// Local derivatives of position w.r.t. UV0, scaled by one common positive length.
// Directions are intentionally not orthogonalized: world transforms and the
// interpolated shading normal must be applied before Gram-Schmidt.
struct Frame {float tangent[3]{},bitangent[3]{};};
inline Frame frame(const float* a,const float* b,const float* c,uint32_t axis) noexcept {
    const auto ua=metric_uv0(a,axis),ub=metric_uv0(b,axis),uc=metric_uv0(c,axis);
    const double du1=double(ub[0])-ua[0],dv1=double(ub[1])-ua[1];
    const double du2=double(uc[0])-ua[0],dv2=double(uc[1])-ua[1];
    const double det=du1*dv2-dv1*du2;
    if(!std::isfinite(det)||det==0.0)return {};
    const double sign=det<0.0?-1.0:1.0;
    std::array<double,3> t{},v{};
    double t2=0.0,v2=0.0;
    for(int i=0;i<3;++i){
        const double p=double(b[i])-a[i],q=double(c[i])-a[i];
        t[i]=(p*dv2-q*dv1)*sign;
        v[i]=(q*du1-p*du2)*sign;
        t2+=t[i]*t[i];v2+=v[i]*v[i];
    }
    if(!std::isfinite(t2)||!std::isfinite(v2)||t2<=0.0||v2<=0.0)return {};
    Frame out{};const double tl=std::sqrt(t2>v2?t2:v2),vl=tl;
    for(int i=0;i<3;++i){out.tangent[i]=float(t[i]/tl);out.bitangent[i]=float(v[i]/vl);}
    return out;
}
struct Corner {float u,v;uint32_t axis;Frame frame;};
static_assert(sizeof(Frame)==24&&sizeof(Corner)==36,"DXR UV0 and material frame stride");
inline Corner corner(const float* uv,uint32_t axis,const Frame& frame={}){
    if(axis>2u||!std::isfinite(uv[0])||!std::isfinite(uv[1]))
        throw std::runtime_error("RW_MAT150_CORNER_CHART_INVALID");
    for(int i=0;i<3;++i)if(!std::isfinite(frame.tangent[i])||!std::isfinite(frame.bitangent[i]))
        throw std::runtime_error("RW_MAT151_CORNER_FRAME_INVALID");
    return {uv[0],uv[1],axis,frame};
}
// Private GPU carrier V2. Gradients in UV millimetres per local millimetre;
// legacy axis 0..2 retains exact projection and zero gradient payload.
struct CornerV2 {float u,v;uint32_t axis;Frame frame;float du[3],dv[3];};
static_assert(sizeof(CornerV2)==60,"DXR affine corner stride");
inline CornerV2 corner_v2(const float* uv,uint32_t axis,const Frame& frame,
                          const float* du=nullptr,const float* dv=nullptr){
    if(axis!=3u){const auto old=corner(uv,axis,frame);return {old.u,old.v,old.axis,old.frame,{},{}};}
    if(!du||!dv)throw std::runtime_error("RW_UV180_GRADIENT_MISSING");
    const auto old=corner(uv,2u,frame);
    CornerV2 out{old.u,old.v,3u,old.frame,{},{}};
    for(int i=0;i<3;++i){out.du[i]=du[i]*1000.f;out.dv[i]=dv[i]*1000.f;
      if(!std::isfinite(out.du[i])||!std::isfinite(out.dv[i]))throw std::runtime_error("RW_UV180_GRADIENT_RANGE");}
    return out;
}
inline std::array<float,2> chart_delta(const CornerV2& c,const float* p) noexcept {
    if(c.axis!=3u)return c.axis==0u?std::array<float,2>{p[1],-p[2]}:
        c.axis==1u?std::array<float,2>{p[0],-p[2]}:std::array<float,2>{p[0],-p[1]};
    return {c.du[0]*p[0]+c.du[1]*p[1]+c.du[2]*p[2],c.dv[0]*p[0]+c.dv[1]*p[1]+c.dv[2]*p[2]};
}
}
