#include "../rw_authored_material_mesh.h"
#include <cassert>
#include <iostream>
using namespace rw_authored_material_mesh;
static bool close(float a,float b){return std::abs(a-b)<1e-6f;}
template<class F> void rejects(F f){bool caught=false;try{f();}catch(const std::runtime_error&){caught=true;}assert(caught);}
int main(){
    const float xyz[]={0,0,0,1000,0,0,0,1000,0,1000,1000,0};
    const uint32_t ix[]={0,1,2,1,3,2};
    // Different charts share vertices, second is mirrored.
    float uv[]={0,0,2,0,1,3, 5,5,4,6,6,6};
    // Second triangle det negative: (-1,1),(1,1).
    Input in{uv,6,Units::Normalized,500.f};
    auto prepared=build(xyz,4,ix,6,in);auto& m=prepared.raster;
    auto legacy=rw_raster_autosmooth::build(xyz,4,ix,6);
    assert(m.indices==legacy.indices&&m.face_groups==legacy.face_groups&&m.closed_outward==legacy.closed_outward);
    for(size_t i=0;i<6;++i){assert(std::memcmp(m.vertices[i].xyz,legacy.vertices[i].xyz,12)==0);assert(std::memcmp(m.vertices[i].normal,legacy.vertices[i].normal,12)==0);assert(close(m.vertices[i].uv_metric[0],uv[2*i]*.5f));assert(close(m.vertices[i].uv_metric[1],uv[2*i+1]*.5f));}
    assert(m.vertices[1].uv_metric[0]!=m.vertices[3].uv_metric[0]);
    for(size_t i=0;i<2;++i){
        auto& g=prepared.gradients[i];const auto* v=m.vertices.data()+3*i;
        for(int j=1;j<3;++j){const auto d=delta(v[0].xyz,v[j].xyz);double u=0,w=0;for(int k=0;k<3;++k){u+=d[k]*g.u_per_mm[k];w+=d[k]*g.v_per_mm[k];}assert(close(float(u),v[j].uv_metric[0]-v[0].uv_metric[0]));assert(close(float(w),v[j].uv_metric[1]-v[0].uv_metric[1]));}
        const auto& f=v[0].material_frame;const auto hand=cross({f.tangent[0],f.tangent[1],f.tangent[2]},{f.bitangent[0],f.bitangent[1],f.bitangent[2]});assert(i==0?hand[2]>0:hand[2]<0);
        assert(m.material_chart_axes[i]==3);rejects([&]{rw_material_chart::corner(v[0].uv_metric,m.material_chart_axes[i],f);});
    }
    // Independent differential oracle: first triangle U = X/1000 + Y/2000, V = 1.5Y/1000.
    const auto& g=prepared.gradients[0];assert(close(g.u_per_mm[0]*1000,1));assert(close(g.u_per_mm[1]*1000,.5));assert(close(g.v_per_mm[1]*1000,1.5));
    Snapshot s;s.capture(xyz,4,ix,6,in,25.);assert(s.matches(xyz,4,ix,6,in,25.));assert(s.bytes()==sizeof(xyz)+sizeof(ix)+sizeof(uv));
    uv[0]=.1f;assert(!s.matches(xyz,4,ix,6,in,25.));uv[0]=0;assert(!s.matches(xyz,4,ix,6,in,30.));in.reference_mm=1000;assert(!s.matches(xyz,4,ix,6,in,25.));
    in.units=Units::MetricMetres;auto metric=build(xyz,4,ix,6,in);assert(metric.raster.vertices[1].uv_metric[0]==2.f);assert(!s.matches(xyz,4,ix,6,in,25.));
    in.corner_count=5;rejects([&]{build(xyz,4,ix,6,in);});in.corner_count=6;
    uv[0]=std::numeric_limits<float>::infinity();rejects([&]{build(xyz,4,ix,6,in);});uv[0]=0;
    for(int i=0;i<6;++i){uv[i]=0;}
    rejects([&]{build(xyz,4,ix,6,in);});
    // General oblique triangle: no dominant-axis projection can recover this UV.
    const float oblique[]={10,20,30, 110,220,330, -190,320,130};
    const uint32_t tri[]={0,1,2};const float skew[]={.25f,.5f, 1.75f,-.5f, -.25f,3.5f};
    Input authored{skew,3,Units::MetricMetres,1000.f};
    auto o=build(oblique,3,tri,3,authored);const auto& grad=o.gradients[0];
    const auto p=delta(oblique,oblique+3),q=delta(oblique,oblique+6),n=cross(p,q);
    const V3 du{grad.u_per_mm[0],grad.u_per_mm[1],grad.u_per_mm[2]},dv{grad.v_per_mm[0],grad.v_per_mm[1],grad.v_per_mm[2]};
    assert(close(float(dot(du,p)),1.5f)&&close(float(dot(du,q)),-.5f));
    assert(close(float(dot(dv,p)),-1.f)&&close(float(dot(dv,q)),3.f));
    assert(std::abs(dot(du,n))/std::sqrt(dot(n,n))<1e-7&&std::abs(dot(dv,n))/std::sqrt(dot(n,n))<1e-7);
    // A displacement of 20% along P plus 30% along Q has known affine differential.
    V3 displacement{};for(int i=0;i<3;++i)displacement[i]=.2*p[i]+.3*q[i];
    assert(close(float(dot(du,displacement)),.15f)&&close(float(dot(dv,displacement)),.7f));
    authored.reference_mm=500;rejects([&]{build(oblique,3,tri,3,authored);});
    authored.units=Units::Normalized;authored.reference_mm=0;rejects([&]{build(oblique,3,tri,3,authored);});
    const float near[]={0,0,1,1,2,2.00000001f};authored={near,3,Units::MetricMetres,1000.f};rejects([&]{build(oblique,3,tri,3,authored);});
    assert(!within_prepared_budget(6'000'000)&&within_prepared_budget(3));
    std::cout<<"[PASS] S178 authored per-corner UV, mirror, gradient, unit and cache identity; legacy isolation\n";
}
