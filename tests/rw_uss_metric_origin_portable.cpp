#include "../engine/rw_kernel_gpu/backends/d3d12_raster/rw_material_chart.h"
#include "../engine/rw_kernel_gpu/backends/d3d12_raster/rw_material_repeat_axes_v8.h"
#include "../engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_material_preview_geometry.h"
#include <cassert>
#include <cstdio>
using namespace rw_material_repeat_axes;
static void eq(float a,float b){assert(std::abs(a-b)<1.e-5f);}
int main(){
 RwRasterMaterialMapV8 m{};m.v7.repeat_mm=100.f;m.repeat_v_mm=60.f;m.v7.cos_rotation=1.f;m.v7.offset_u=m.v7.offset_v=.5f;
 for(uint32_t axis=0;axis<3;++axis){
  auto eval=[&](float u,float v){float p[3]{};if(axis==0){p[1]=u;p[2]=-v;}else if(axis==1){p[0]=u;p[2]=-v;}else{p[0]=u;p[1]=-v;}auto uv=rw_material_chart::metric_uv0(p,axis);return uv_cycles(m,{uv[0],uv[1]});};
  auto center=eval(0,0);eq(center.x,.5f);eq(center.y,.5f);
  auto low=eval(-50,-30),high=eval(50,30);eq(low.x,0.f);eq(low.y,0.f);eq(high.x,1.f);eq(high.y,1.f);
  auto cube_min=eval(-50,-50),cube_max=eval(50,50);eq(cube_min.x,0.f);eq(cube_max.x,1.f);eq(cube_min.y,-1.f/3.f);eq(cube_max.y,4.f/3.f);
  // Legacy UV corner origin remains explicit; no physical scale change.
  m.v7.offset_u=m.v7.offset_v=0.f;auto legacy=eval(0,0);eq(legacy.x,0.f);eq(legacy.y,0.f);m.v7.offset_u=m.v7.offset_v=.5f;
 }
 auto box=rw08_preview::box();float min_u=100.f,max_u=-100.f;for(size_t i=0;i<box.xyz.size();i+=3){auto uv=rw_material_chart::metric_uv0(&box.xyz[i],2);auto q=uv_cycles(m,{uv[0],uv[1]});min_u=std::min(min_u,q.x);max_u=std::max(max_u,q.x);}eq(min_u,-.25f);eq(max_u,1.25f);
 std::puts("USS HF3 metric mapping 100x60 on 100mm cube; centered origin, UV origin, legacy 150mm preview: PASS");
}
