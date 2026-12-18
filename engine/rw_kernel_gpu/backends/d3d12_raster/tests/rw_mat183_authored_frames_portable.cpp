#include "../rw_authored_shading_frames.h"
#include <cassert>
#include <iostream>
using namespace rw_authored_shading_frames;
static bool close(double a,double b){return std::abs(a-b)<1e-6;}
template<class F> void rejects(F f){bool caught=false;try{f();}catch(const std::runtime_error&){caught=true;}assert(caught);}
int main(){
    const float xyz[]={0,0,0,1000,0,0,0,1000,0,1000,1000,0};
    const uint32_t ix[]={0,1,2,1,3,2};
    float uv[]={0,0,2,0,1,3,5,5,4,6,6,6};
    // Same position at corners 1 and 3, different normal and tangent/sign.
    float n[]={0,0,1, 0,0,1, 0,0,1, 0,.6f,.8f, 0,.6f,.8f, 0,.6f,.8f};
    float t[]={1,0,0,1, .6f,.8f,0,1, 1,0,0,1, 1,0,0,-1, 1,0,0,-1, 1,0,0,-1};
    Input in{{uv,6,rw_authored_material_mesh::Units::Normalized,500.f},n,t,6};
    const auto e=Entry::capture(xyz,4,ix,6,in);
    const auto legacy=rw_authored_material_mesh::build(xyz,4,ix,6,in.uv);
    const auto& p=e.prepared;
    assert(p.frames.size()==6&&p.chart.raster.indices==legacy.raster.indices);
    assert(p.chart.raster.face_groups==legacy.raster.face_groups&&p.chart.raster.material_chart_axes==legacy.raster.material_chart_axes);
    assert(p.chart.raster.closed_outward==legacy.raster.closed_outward);
    assert(std::memcmp(p.chart.raster.vertices.data(),legacy.raster.vertices.data(),6*sizeof(rw_raster_autosmooth::Vertex))==0);
    assert(std::memcmp(p.chart.gradients.data(),legacy.gradients.data(),2*sizeof(rw_authored_material_mesh::Gradient))==0);
    assert(p.frames[1].tangent[3]==1.f&&p.frames[3].tangent[3]==-1.f);
    assert(close(p.frames[1].normal[1],0)&&close(p.frames[3].normal[1],.6));
    const auto b=bitangent(p.frames[3]);assert(close(b[1],-.8)&&close(b[2],.6));
    const auto f=interpolate(p.frames.data(),{.25,.5,.25});
    const double l=std::hypot(.8,.4);assert(close(f.tangent[0],.8/l)&&close(f.tangent[1],.4/l));
    assert(close(dot(vector(f.normal),vector(f.tangent)),0));
    const auto fm=interpolate(p.frames.data()+3,{.2,.3,.5});assert(fm.tangent[3]==-1.f);
    assert(close(dot(cross(vector(fm.normal),vector(fm.tangent)),bitangent(fm)),-1.));
    rejects([&]{interpolate(p.frames.data(),{.5,.5,.5});});
    rejects([&]{interpolate(p.frames.data(),{-.1,.6,.5});});
    Frame opposing[]={{{0,0,1},{1,0,0,1}},{{0,0,1},{-1,0,0,1}},{{0,0,1},{1,0,0,1}}};
    rejects([&]{interpolate(opposing,{.5,.5,0});});
    assert(e.matches(xyz,4,ix,6,in));
    t[0]=0;t[1]=1;assert(!e.matches(xyz,4,ix,6,in));assert(close(e.prepared.frames[0].tangent[0],1));t[0]=1;t[1]=0;
    n[1]=.6f;n[2]=.8f;assert(!e.matches(xyz,4,ix,6,in));assert(close(e.normals[2],1));n[1]=0;n[2]=1;
    uv[0]=.1f;assert(!e.matches(xyz,4,ix,6,in));uv[0]=0;
    assert(!e.matches(xyz,4,ix,6,in,30.));
    const uint32_t different[]={0,2,1,1,3,2};assert(!e.matches(xyz,4,different,6,in));
    in.corner_count=5;rejects([&]{build(xyz,4,ix,6,in);});in.corner_count=6;
    in.tangents=nullptr;rejects([&]{build(xyz,4,ix,6,in);});in.tangents=t;
    t[3]=0;rejects([&]{build(xyz,4,ix,6,in);});t[3]=-1;rejects([&]{build(xyz,4,ix,6,in);});t[3]=1;
    t[0]=0;t[2]=1;rejects([&]{build(xyz,4,ix,6,in);});t[0]=1;t[2]=0;
    n[2]=2;rejects([&]{build(xyz,4,ix,6,in);});n[2]=1;
    n[2]=std::numeric_limits<float>::quiet_NaN();rejects([&]{build(xyz,4,ix,6,in);});n[2]=1;
    // Slight input quantization is normalized, not silently repaired if invalid.
    n[2]=.9999f;auto quantized=build(xyz,4,ix,6,in);assert(close(quantized.frames[0].normal[2],1));n[2]=1;
    assert(!within_budget(2'000'000,6'000'000)&&within_budget(4,6));
    assert(e.matches(xyz,4,ix,6,in));
    std::cout<<"[PASS] S183 explicit per-corner N/T/sign, interpolation, mirror, exact identity and chart isolation\n";
}
