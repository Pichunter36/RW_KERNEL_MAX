// S217: same ordinary dielectric material on both legacy and indexed routes.
// This is a fixture-input proof, not a GPU radiance/parity result.
#include <algorithm>
#include <array>
#include <iostream>
#include <cstdlib>
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_optical_scene_qa.h"
namespace fix=rw_optical_qa;
namespace pi=rw_property_index;
int main(){
 RwRasterBeautyMaterialV1 legacy[2]{};
 for(auto& m:legacy){m.base_color_linear[0]=.6f;m.roughness=.5f;m.opacity=1.f;}
 RwPbrUniformRowV1 rows[2]{};rows[0].header[0]=0x10001u;rows[1]=fix::coverage(0.f);
 const fix::IndexedFixture f(rows,legacy,2u);
 unsigned checks=0;
 const auto equal=[&](uint32_t owner,uint32_t id,std::array<float,4> expected){
  std::array<float,4> actual{}; ++checks;
  if(!pi::uniform_value(f.bytes.data(),f.bytes.size(),owner,id,actual)||actual!=expected){std::cerr<<"S217 fixture mismatch owner="<<owner<<" semantic="<<id<<'\n';std::exit(1);}
 };
 equal(0,0,{1,0,0,0});equal(0,1,{.6f,0,0,0});equal(0,2,{0,0,0,0});equal(0,3,{0,0,0,0});
 equal(0,4,{1,0,0,0});equal(0,5,{1,1,1,0});equal(0,6,{.5f,0,0,0});equal(0,7,{0,0,0,0});equal(0,8,{1.5f,0,0,0});
 equal(0,21,{0,0,0,0});equal(0,35,{1,0,0,0});equal(0,41,{0,0,1,0});equal(0,42,{0,0,0,0});equal(1,35,{0,0,0,0});
 // The ordinary neutral Schlick Fresnel must be the same as legacy .04.
 const double ior=1.5,eta=(ior-1)/(ior+1);if(std::abs(eta*eta-.04)>1e-12)return 1;
 std::cout<<"[PASS] S217 matched optical fixture inputs: "<<checks<<" exact values; neutral dielectric F0=.04; actual GPU parity separate\n";
}
