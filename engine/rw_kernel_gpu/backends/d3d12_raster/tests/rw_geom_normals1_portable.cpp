// GEOM-NORMALS-1 portable parity and cylindrical-shading regression.
// g++ -std=c++17 -Wall -Wextra -Werror -pedantic -O2 ... && ./a.out
#include "../rw_raster_autosmooth.h"
#include "../../dxr/dxr_corner_normals.h"
#include "../../../adapters/raster_dcomp/rw08_material_preview_geometry.h"
#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <iostream>
#include <vector>

namespace {
constexpr double pi=3.14159265358979323846;
struct Fixture {std::vector<float> xyz;std::vector<uint32_t> indices;};
void push(Fixture& m,double x,double y,double z){
    m.xyz.insert(m.xyz.end(),{float(x),float(y),float(z)});
}
Fixture frustum(uint32_t sides,double radiusLow,double radiusHigh,bool flipDiagonal){
    // Same indexing and triangle winding as RW_KERNEL's CylinderZ tessellation.
    Fixture m;
    for(double z:{-1.0,1.0}){
        const double r=z<0?radiusLow:radiusHigh;
        for(uint32_t i=0;i<sides;++i){
            const double a=2*pi*double(i)/double(sides);
            push(m,r*std::cos(a),r*std::sin(a),z);
        }
    }
    const auto bottomCenter=2*sides,topCenter=bottomCenter+1;
    push(m,0,0,-1);push(m,0,0,1);
    for(uint32_t i=0;i<sides;++i){
        const uint32_t j=(i+1)%sides;
        const uint32_t a=i,b=j,c=sides+i,d=sides+j;
        if(!flipDiagonal)m.indices.insert(m.indices.end(),{a,b,d,a,d,c});
        else m.indices.insert(m.indices.end(),{a,b,c,b,d,c});
        m.indices.insert(m.indices.end(),{bottomCenter,b,a,topCenter,c,d});
    }
    return m;
}
std::array<double,3> side(const Fixture& fixture,
                         const rw_raster_autosmooth::Mesh& smooth,uint32_t original){
    std::array<double,3> n{};
    uint32_t count=0;
    for(size_t corner=0;corner<fixture.indices.size();++corner){
        if(fixture.indices[corner]!=original)continue;
        const auto& v=smooth.vertices[corner].normal;
        const double radial=double(v[0])*fixture.xyz[3u*original]+double(v[1])*fixture.xyz[3u*original+1];
        if(radial<=0.0)continue; // Skip planar cap corner normals.
        for(int k=0;k<3;++k)n[k]+=v[k];
        ++count;
    }
    assert(count>0);
    for(double& v:n)v/=double(count);
    return n;
}
void assertParity(const Fixture& m,const rw_raster_autosmooth::Mesh& smooth){
    const auto legacy=rw_dxr_normals::build(m.xyz.data(),uint32_t(m.xyz.size()/3),
                                            m.indices.data(),uint32_t(m.indices.size()));
    assert(legacy.size()==smooth.vertices.size());
    for(size_t i=0;i<legacy.size();++i){
        for(int k=0;k<3;++k)
            assert(legacy[i][k]==smooth.vertices[i].normal[k]);
        assert(legacy[i][3]==0.0f);
    }
}
void verifyFrustum(double low,double high,bool flip){
    const uint32_t sides=48;
    const auto fixture=frustum(sides,low,high,flip);
    const auto mesh=rw_raster_autosmooth::build(fixture.xyz.data(),uint32_t(fixture.xyz.size()/3),
                                               fixture.indices.data(),uint32_t(fixture.indices.size()));
    assert(mesh.closed_outward);
    assertParity(fixture,mesh);
    const double slope=(low-high)/2.0;
    for(uint32_t i=0;i<sides;++i){
        const auto b=side(fixture,mesh,i),t=side(fixture,mesh,sides+i);
        // Triangulation must not cause longitudinal normal tilt.
        for(int k=0;k<3;++k)assert(std::abs(b[k]-t[k])<1.0e-5);
        const double angle=2*pi*double(i)/double(sides);
        const double norm=std::sqrt(1+slope*slope);
        const std::array<double,3> expected{
            std::cos(angle)/norm,std::sin(angle)/norm,slope/norm};
        for(int k=0;k<3;++k)assert(std::abs(b[k]-expected[k])<1.0e-4);
    }
    bool bottomCap=false,topCap=false;
    for(size_t c=0;c<fixture.indices.size();++c){
        if(fixture.indices[c]==2*sides){
            assert(mesh.vertices[c].normal[2]<-0.99999f);
            bottomCap=true;
        }
        if(fixture.indices[c]==2*sides+1){
            assert(mesh.vertices[c].normal[2]>0.99999f);
            topCap=true;
        }
    }
    assert(bottomCap&&topCap);
}
void verifyBoxAndPlane(){
    auto fixture=rw08_preview::box();
    const auto smooth=rw_raster_autosmooth::build(fixture.xyz.data(),uint32_t(fixture.xyz.size()/3),
        fixture.indices.data(),uint32_t(fixture.indices.size()));
    for(const auto& v:smooth.vertices){
        const float n[3]{v.normal[0],v.normal[1],v.normal[2]};
        assert(std::abs(n[0]*n[0]+n[1]*n[1]+n[2]*n[2]-1.0f)<1e-4f);
        const int axes=int(std::abs(n[0])>0.9999f)+int(std::abs(n[1])>0.9999f)+int(std::abs(n[2])>0.9999f);
        assert(axes==1); // No smoothing across a cube's sharp edges.
    }
    Fixture plane;push(plane,0,0,0);push(plane,1,0,0);push(plane,1,1,0);push(plane,0,1,0);
    plane.indices={0,1,2,0,2,3};
    auto flat=rw_raster_autosmooth::build(plane.xyz.data(),4,plane.indices.data(),6);
    for(auto& v:flat.vertices)assert(v.normal[2]>0.9999f);
}
}
int main(){
    verifyFrustum(1,1,false); // cylinder
    verifyFrustum(1,1,true);  // opposite quad triangulation
    verifyFrustum(1,0.65,false); // cone/frustum
    verifyFrustum(1,0.65,true);
    verifyBoxAndPlane();
    std::cout<<"[PASS] GEOM-NORMALS-1: cylinder/cone top-bottom parity, triangulation invariance, hard caps, box, planar, Raster/DXR parity\n";
}
