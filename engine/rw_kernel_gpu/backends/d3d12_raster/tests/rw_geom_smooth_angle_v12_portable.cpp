// GEOM-SMOOTH-1. Real crease threshold reaches derived Raster/DXR corner normals.
// g++ -std=c++17 -O2 -Wall -Wextra -Werror -pedantic ...
#include "../rw_raster_autosmooth.h"
#include "../rw_raster_backend_abi.h"
#include "../../dxr/dxr_corner_normals.h"
#include <array>
#include <cassert>
#include <cmath>
#include <cstdio>
#include <vector>
int main(){
 static_assert(sizeof(RwRasterBeautyRequestV1)==64,"V1 stable");
 static_assert(sizeof(RwRasterBeautyRequestRt6V11)==280,"V11 stable");
 static_assert(sizeof(RwRasterBeautyRequestRt6V12)==288,"V12 additive");
 RwRasterBeautyRequestRt6V12 rq{};
 rq.v11.v10.v9.v8.v7.base.size=sizeof(rq);
 rq.v11.v10.v9.v8.v7.base.abi_version=RW_RASTER_BEAUTY_RT6_V12;
 rq.smooth_angle_degrees=60.f;
 const auto* base=&rq.v11.v10.v9.v8.v7.base;
 assert(rw_raster_beauty_header_compatible(base));
 assert(rw_raster_beauty_rt6_v12(base)==&rq);
 assert(rw_raster_beauty_rt6_v11(base)==&rq.v11);
 assert(rw_raster_beauty_rt6_v10(base)==&rq.v11.v10);
 assert(rw_raster_beauty_rt6_v7(base)==&rq.v11.v10.v9.v8.v7);
 assert(!rw_raster_beauty_rt6_v12(nullptr));
 constexpr int N=8;
 std::vector<float> xyz;xyz.reserve((N+2)*3);
 const auto push=[&](float x,float y,float z){xyz.insert(xyz.end(),{x,y,z});};
 for(int i=0;i<N;++i){float a=2.f*3.14159265f*i/N;push(std::cos(a),std::sin(a),-1.f);}
 push(0.f,0.f,2.f);push(0.f,0.f,-1.f);
 std::vector<uint32_t> tris;
 for(int i=0;i<N;++i){uint32_t a=i,b=(i+1)%N;
  tris.insert(tris.end(),{a,b,uint32_t(N),uint32_t(N+1),b,a});}
 auto flat=rw_raster_autosmooth::build(xyz.data(),uint32_t(xyz.size()/3),tris.data(),uint32_t(tris.size()),1.);
 auto smooth=rw_raster_autosmooth::build(xyz.data(),uint32_t(xyz.size()/3),tris.data(),uint32_t(tris.size()),75.);
 assert(flat.vertices.size()==smooth.vertices.size());
 // Low/high settings must give different vertex-side normals on a low-sided cone.
 bool changed=false;
 for(size_t k=0;k<flat.vertices.size();++k){
   const auto& a=flat.vertices[k];const auto& b=smooth.vertices[k];
   if(std::abs(a.normal[0]-b.normal[0])+std::abs(a.normal[1]-b.normal[1])+std::abs(a.normal[2]-b.normal[2])>0.05)changed=true;
 }
 assert(changed);
 const auto dxr=rw_dxr_normals::build(xyz.data(),uint32_t(xyz.size()/3),tris.data(),uint32_t(tris.size()),75.);
 for(size_t i=0;i<dxr.size();++i)for(int k=0;k<3;++k)assert(dxr[i][k]==smooth.vertices[i].normal[k]);
 // Default remains the accepted 25-degree behavior.
 auto default_mesh=rw_raster_autosmooth::build(xyz.data(),uint32_t(xyz.size()/3),tris.data(),uint32_t(tris.size()));
 auto explicit25=rw_raster_autosmooth::build(xyz.data(),uint32_t(xyz.size()/3),tris.data(),uint32_t(tris.size()),25.);
 for(size_t i=0;i<default_mesh.vertices.size();++i)for(int k=0;k<3;++k)
    assert(default_mesh.vertices[i].normal[k]==explicit25.vertices[i].normal[k]);
 std::puts("PASS GEOM-SMOOTH-1 V12 ABI, adjustable crease, shared Raster/DXR normals, 25-degree default");
}
