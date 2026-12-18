#include "../../d3d12_raster/rw_raster_autosmooth.h"
#include <cassert>
#include <cmath>
#include <cstddef>
#include <cstring>
#include <iostream>
#include <limits>
using Vec=std::array<double,3>;
using rw_raster_autosmooth::dot;
using rw_raster_autosmooth::cross;
static Vec sub(Vec a,Vec b){return {a[0]-b[0],a[1]-b[1],a[2]-b[2]};}
static Vec mul(Vec a,double s){return {a[0]*s,a[1]*s,a[2]*s};}
static Vec norm(Vec a){return mul(a,1.0/std::sqrt(dot(a,a)));}
static Vec vec(const float* v){return {v[0],v[1],v[2]};}
static Vec transform(Vec a,Vec s){return {a[0]*s[0],a[1]*s[1],a[2]*s[2]};}
static void verify(const std::array<float,9>& p){
    const uint32_t ix[]={0,1,2};
    const auto mesh=rw_raster_autosmooth::build(p.data(),3,ix,3);
    const auto& v0=mesh.vertices[0];const auto& v1=mesh.vertices[1];const auto& v2=mesh.vertices[2];
    const auto f=v0.material_frame;
    const auto t=vec(f.tangent),b=vec(f.bitangent);
    const auto e1=sub(vec(v1.xyz),vec(v0.xyz)),e2=sub(vec(v2.xyz),vec(v0.xyz));
    const auto face=norm(cross(e1,e2));
    assert(std::abs(std::max(dot(t,t),dot(b,b))-1)<1.e-6&&dot(t,t)>0&&dot(b,b)>0);
    assert(std::abs(dot(face,t))<1.e-6&&std::abs(dot(face,b))<1.e-6);
    // Independent UV-coordinate oracle: the chart selects two object axes.
    // U derivative changes only U; V derivative changes only V, in +UV direction.
    const auto axis=mesh.material_chart_axes[0];
    const size_t u=axis==0u?1u:0u,w=axis==2u?1u:2u;
    assert(t[u]>0&&std::abs(t[w])<1.e-6);
    assert(b[w]<0&&std::abs(b[u])<1.e-6);
    for(const auto& v:mesh.vertices){
        const auto c=rw_material_chart::corner(v.uv_metric,axis,v.material_frame);
        assert(std::memcmp(&f,&v.material_frame,sizeof(f))==0);
        assert(std::memcmp(&f,&c.frame,sizeof(f))==0);
    }
    // Model parity and nonuniform scale. Inverse transpose N and linear T/B;
    // orientation must survive mirror and preserve +V after orthogonalization.
    for(const Vec scale:{Vec{1,1,1},Vec{-2,3,.25},Vec{.1,-5,9},Vec{-1,-2,-3}}){
        const auto n=norm(transform(face,{1/scale[0],1/scale[1],1/scale[2]}));
        const auto wt=norm(transform(t,scale)),wb=norm(transform(b,scale));
        const auto tangent=norm(sub(wt,mul(n,dot(n,wt))));
        auto bit=cross(n,tangent);const double h=dot(bit,wb);
        assert(std::abs(h)>1.e-7);bit=mul(bit,h<0?-1:1);
        assert(dot(bit,wb)>0&&std::abs(dot(bit,tangent))<1.e-9&&std::abs(dot(bit,n))<1.e-9);
    }
}
int main(){
    using rw_raster_autosmooth::Vertex;using rw_material_chart::Corner;
    static_assert(offsetof(Vertex,material_frame)==32&&sizeof(Vertex)==56);
    static_assert(offsetof(Corner,frame)==12&&sizeof(Corner)==36);
    verify({0,0,0,1000,0,0,0,1000,0});
    verify({0,0,0,0,1000,0,1000,0,0}); // reversed winding
    verify({0,0,0,0,1000,50,0,0,1000});
    verify({0,0,0,1000,0,0,0,0,1000});
    verify({0,0,0,1000,1000,0,0,0,1000});
    verify({0,0,0,1000,0,200,0,1000,400});
    const float p[]={0,0,0},q[]={1,0,0},z[]={2,0,0};
    const auto bad=rw_material_chart::frame(p,q,z,2u);
    assert(dot(vec(bad.tangent),vec(bad.tangent))==0&&dot(vec(bad.bitangent),vec(bad.bitangent))==0);
    rw_material_chart::Frame invalid{};invalid.tangent[0]=std::numeric_limits<float>::infinity();
    const float uv[]={0,0};bool rejected=false;
    try{(void)rw_material_chart::corner(uv,2u,invalid);}catch(const std::runtime_error&){rejected=true;}
    assert(rejected);
    std::cout<<"[PASS] S151 shared actual derived U/V directions, winding, signed charts, mirrored/nonuniform transform, ABI and degenerate rejection\n";
}
