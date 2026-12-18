#include "../rw_raster_material_records.h"
#include "../rw_material_chart.h"
#include "../../rt_beauty/rw_rt_material_maps.h"
#include <cassert>
#include <cmath>
#include <limits>
#include <iostream>
using V=std::array<double,3>;using UV=std::array<double,2>;
static V add(V a,V b){return {a[0]+b[0],a[1]+b[1],a[2]+b[2]};}
static V scale(V a,double s){return {a[0]*s,a[1]*s,a[2]*s};}
static double len(V a){return std::sqrt(a[0]*a[0]+a[1]*a[1]+a[2]*a[2]);}
static V norm(V a){return scale(a,1/len(a));}
static V transform(V a,V s){return {a[0]*s[0],a[1]*s[1],a[2]*s[2]};}
static UV rotate(UV uv,double c,double s){return {c*uv[0]-s*uv[1],s*uv[0]+c*uv[1]};}
static UV map(UV uv,double c,double s,UV o){auto v=rotate(uv,c,s);return {v[0]+o[0],v[1]+o[1]};}
static void close(V a,V b,double eps=1e-6){assert(len(add(a,scale(b,-1)))<eps);}
int main(){
 static_assert(sizeof(RwRasterMaterialInstanceV4)==100&&sizeof(RwRasterMaterialInstanceV5)==180&&sizeof(RwRasterMaterialSetV5)==32);
 std::vector<uint8_t> bytes(256);RwRasterBaseColorImageV1 image{1,1,1,0,256,bytes.data()};
 RwRasterMaterialInstanceV4 old{};for(auto& m:old.slots)m={UINT32_MAX,0.f,0u};old.slots[4]={0,200.f,0u,.5f,0.f};
 RwRasterMaterialSetV4 v4{sizeof(v4),RW_RASTER_MATERIAL_ABI_V4,1,1,&image,&old};assert(rw_base_color::valid(v4,1));
 std::vector<RwRasterMaterialInstanceV5> records5;std::vector<RwRasterMaterialInstanceV6> records;auto old5=rw_base_color::upgrade(v4,records5);assert(rw_base_color::valid(old5,1));auto v5=rw_base_color::upgrade(old5,records);assert(rw_base_color::valid(v5,1));
 auto& m=records[0].slots[4];assert(m.factor==.5f&&m.cos_rotation==1&&m.sin_rotation==0&&m.offset_u==0&&m.offset_v==0);
 rw_raster_material_records::LegacyMapKey key;key.capture(records.data(),1);
 m.cos_rotation=0;m.sin_rotation=1;m.offset_u=.25f;m.offset_v=-.5f;assert(rw_base_color::valid(v5,1)&&rw_rt_material_maps::supported(v5,1));
 assert(!key.matches(records.data(),1));key.capture(records.data(),1);assert(key.matches(records.data(),1));
 const auto rt=rw_rt_material_maps::project(records[0]);assert(rt.slots[4].sin_rotation==1&&rt.slots[4].offset_u==.25f&&rt.slots[4].offset_v==-.5f);
 assert(v5.images[0].bytes==bytes.data());m.offset_u=1.01f;assert(!rw_base_color::valid(v5,1));m.offset_u=0;
 m.sin_rotation=.5f;assert(!rw_base_color::valid(v5,1));m.sin_rotation=1;m.cos_rotation=std::numeric_limits<float>::quiet_NaN();assert(!rw_base_color::valid(v5,1));m.cos_rotation=0;
 records[0].slots[0].offset_v=.1f;assert(!rw_base_color::valid(v5,1));records[0].slots[0].offset_v=0;assert(rw_base_color::valid(v5,1));
 auto bad=v5;bad.abi_version=RW_RASTER_MATERIAL_ABI_V4;assert(!rw_base_color::valid(bad,1));
 // Independent finite differences: a metric chart on z=.8*x+.2*y, UV=(x,-y).
 // UV in metres; position in mm. Unequal derivative magnitudes, skew directions.
 const float p[]={0,0,0},q[]={1000,0,800},r[]={0,1000,200};const auto f=rw_material_chart::frame(p,q,r,2);
 V t{f.tangent[0],f.tangent[1],f.tangent[2]},b{f.bitangent[0],f.bitangent[1],f.bitangent[2]};
 assert(std::abs(len(t)/len(b)-std::sqrt(1.64/1.04))<1e-6);
 for(double angle:{0.,.23,.9,1.5707963267948966,-2.3,3.141592653589793}){
  double c=std::cos(angle),s=std::sin(angle);const UV offset{.23,-.61},uv{.4,-.2};
  auto mapped=map(uv,c,s,offset);auto sample=[&](UV dst){UV src=rotate({dst[0]-offset[0],dst[1]-offset[1]},c,-s);return V{1000*src[0],-1000*src[1],800*src[0]-200*src[1]};};
  const double h=1e-5;V x=sample({mapped[0]+h,mapped[1]}),y=sample({mapped[0],mapped[1]+h}),o=sample(mapped);
  for(V sc:{V{1,1,1},V{-2,3,.25},V{.2,-4,7}}){
   close(norm(transform(add(scale(t,c),scale(b,-s)),sc)),norm(transform(add(x,scale(o,-1)),sc)));
   close(norm(transform(add(scale(t,s),scale(b,c)),sc)),norm(transform(add(y,scale(o,-1)),sc)));
  }
  // Differentials rotate before scaling to texels; offset cancels. NPOT 512x127.
  const UV dx{.003,.001},dy{-.002,.004};for(auto d:{dx,dy}){
   auto target=map({uv[0]+d[0],uv[1]+d[1]},c,s,offset);auto gradient=rotate(d,c,s);
   assert(std::abs((target[0]-mapped[0])*512-gradient[0]*512)<1e-10);
   assert(std::abs((target[1]-mapped[1])*127-gradient[1]*127)<1e-10);
  }
 }
 auto a=rotate({.01,0},1,0),z=rotate({.01,0},0,1);assert(std::abs(std::log2(a[0]*512)-std::log2(z[1]*127))>1.9);
 std::cout<<"MAT160 V5 legacy mapping, validation, cache, immutable images, skew-frame finite differences, NPOT gradients PASS\n";
}
