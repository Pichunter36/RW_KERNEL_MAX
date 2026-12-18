#include "../../d3d12_raster/rw_raster_autosmooth.h"
#include "../rw_rt_material_maps.h"
#include <cassert>
#include <cmath>
#include <iostream>
#include <limits>
using rw_material_chart::Corner;
static void verify_triangle(const std::array<float,9>& xyz,uint32_t expected){
    const uint32_t indices[]={0,1,2};
    const auto mesh=rw_raster_autosmooth::build(xyz.data(),3,indices,3);
    assert(mesh.material_chart_axes.size()==1&&mesh.material_chart_axes[0]==expected);
    const float bary[]={.2f,.3f,.5f};
    float u=0,v=0;std::array<double,3> p{};
    for(uint32_t i=0;i<3;++i){
        const auto& vertex=mesh.vertices[i];
        const auto c=rw_material_chart::corner(vertex.uv_metric,mesh.material_chart_axes[i/3]);
        assert(c.axis==expected&&c.u==vertex.uv_metric[0]&&c.v==vertex.uv_metric[1]);
        u+=c.u*bary[i];v+=c.v*bary[i];
        for(unsigned j=0;j<3;++j)p[j]+=double(xyz[i*3+j])*bary[i];
    }
    // Independent affine-chart oracle, same result in metres before repeat.
    const double eu=(expected==0?p[1]:p[0])*.001;
    const double ev=-(expected==2?p[1]:p[2])*.001;
    assert(std::abs(u-eu)<1.e-6&&std::abs(v-ev)<1.e-6);
    for(float repeat:{1.f,100.f,250.f,10000.f}){
        assert(std::abs(u*(1000.f/repeat)-eu*(1000.0/repeat))<.001);
        assert(std::abs(v*(1000.f/repeat)-ev*(1000.0/repeat))<.001);
    }
}
int main(){
    using rw_material_chart::dominant_axis;
    assert(dominant_axis({1,1,1})==0&&dominant_axis({0,1,1})==1);
    assert(dominant_axis({-1,1,-1})==0);
    // A near tie that collapses in f32: recomputing the chart in DXR can
    // select X even though the exact source provider selected Y.
    const std::array<double,3> n{1.0,1.0+1.e-9,.1};
    assert(dominant_axis(n)==1);
    assert(dominant_axis({float(n[0]),float(n[1]),float(n[2])})==0);
    verify_triangle({0,20,10,0,500,20,0,10,800},0);
    verify_triangle({0,0,10,500,0,20,10,0,800},1);
    verify_triangle({0,20,0,500,20,0,10,800,0},2);
    verify_triangle({0,0,0,500,500,0,0,0,500},0); // tie, opposite winding
    verify_triangle({0,0,0,0,0,500,500,500,0},0);
    // Two distinct charts sharing corners, hard seam not averaged by UV transport.
    const float xyz[]={0,0,0,1000,0,0,0,1000,0,0,0,1000};
    const uint32_t ix[]={0,1,2,0,3,1};
    const auto mesh=rw_raster_autosmooth::build(xyz,4,ix,6);
    assert(mesh.material_chart_axes[0]==2&&mesh.material_chart_axes[1]==1);
    assert(mesh.vertices[4].uv_metric[1]==-1.f);
    float bad[]={std::numeric_limits<float>::infinity(),0.f};
    bool rejected=false;try{(void)rw_material_chart::corner(bad,0);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
    float good[]={0,0};rejected=false;try{(void)rw_material_chart::corner(good,3);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
    static_assert(rw_rt_material_maps::first_register+rw_rt_material_maps::descriptor_count-1u==125u);
    std::cout<<"[PASS] S150 actual raster UV0/axis corner transport, seams, barycentric repeat, f32 near ties, descriptor register and rejection\n";
}
