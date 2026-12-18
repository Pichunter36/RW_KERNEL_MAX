#include "../rw_raster_material_records.h"
#include "../../rt_beauty/rw_rt_material_maps.h"
#include <algorithm>
#include <cassert>
#include <cmath>
#include <limits>
#include <iostream>
int main(){
 static_assert(sizeof(RwRasterMaterialInstanceV3)==60 && sizeof(RwRasterMaterialInstanceV4)==100);
 static_assert(sizeof(RwRasterMaterialSetV4)==32 && sizeof(RwRasterMaterialSetV3)==32);
 std::vector<uint8_t> bytes(256);RwRasterBaseColorImageV1 image{1,1,1,0,256,bytes.data()};
 RwRasterMaterialInstanceV3 legacy[2]{};for(auto& row:legacy)for(auto& s:row.slots)s={UINT32_MAX,0.f,0};
 legacy[0].slots[1]={0,100.f,1};legacy[1].slots[4]={0,200.f,0};
 RwRasterMaterialSetV3 old{sizeof(old),RW_RASTER_MATERIAL_ABI_V3,1,2,&image,legacy};
 assert(rw_base_color::valid(old,2));std::vector<RwRasterMaterialInstanceV4> legacy4;std::vector<RwRasterMaterialInstanceV5> records5;std::vector<RwRasterMaterialInstanceV6> records;
 const auto v4=rw_base_color::upgrade(old,legacy4);assert(rw_base_color::valid(v4,2));const auto v5=rw_base_color::upgrade(v4,records5);assert(rw_base_color::valid(v5,2));const auto set=rw_base_color::upgrade(v5,records);assert(rw_base_color::valid(set,2));
 for(const auto& row:records)for(const auto& s:row.slots)assert(s.factor==1.f&&s.bias==0.f);
 auto& a=records[0].slots[1];auto& n=records[1].slots[4];
 rw_raster_material_records::LegacyMapKey key;key.capture(records.data(),2);
 a.factor=-.5f;a.bias=.75f;n.factor=.25f;
 assert(rw_base_color::valid(set,2)&&rw_rt_material_maps::supported(set,2));
 assert(!key.matches(records.data(),2));key.capture(records.data(),2);assert(key.matches(records.data(),2));
 auto projected=rw_rt_material_maps::project(records[0]);assert(projected.slots[1].factor==-.5f&&projected.slots[1].bias==.75f);
 assert(rw_rt_material_maps::project(records[1]).slots[4].factor==.25f);
 assert(set.image_count==1&&a.image_index==n.image_index&&set.images[0].bytes==bytes.data());
 // Compare staging-before-filter with affine-after-filter for both normal and scalar.
 for(float t:{0.f,.2f,.5f,.9f,1.f})for(float x:{0.f,.1f,.5f,1.f})for(float y:{0.f,.3f,.8f,1.f}){
  const float sample=x*(1.f-t)+y*t;
  const float baked=std::clamp(a.factor*x+a.bias,0.f,1.f)*(1.f-t)+std::clamp(a.factor*y+a.bias,0.f,1.f)*t;
  assert(std::abs(baked-std::clamp(a.factor*sample+a.bias,0.f,1.f))<2e-7f);
  const float bias=.5f*(1.f-n.factor);
  const float staged=((n.factor*x+bias)*(1.f-t)+(n.factor*y+bias)*t)*2.f-1.f;
  assert(std::abs(staged-(sample*2.f-1.f)*n.factor)<2e-7f);
 }
 a.factor=std::numeric_limits<float>::quiet_NaN();assert(!rw_base_color::valid(set,2));
 a.factor=2.f;assert(!rw_base_color::valid(set,2));a.factor=-.5f;
 a.bias=.1f;assert(!rw_base_color::valid(set,2));a.bias=.75f;
 n.bias=.1f;assert(!rw_base_color::valid(set,2));n.bias=0.f;n.factor=1.01f;assert(!rw_base_color::valid(set,2));n.factor=0.f;
 records[0].slots[0].factor=0.f;assert(!rw_base_color::valid(set,2));records[0].slots[0].factor=1.f;
 records[0].slots[3]={0,100.f,0,.5f,.2f};assert(rw_base_color::valid(set,2)&&!rw_rt_material_maps::supported(set,2));
 auto wrong=set;wrong.abi_version=RW_RASTER_MATERIAL_ABI_V3;assert(!rw_base_color::valid(wrong,2));
 std::cout<<"MAT159 V4 validation, V3 upgrade, immutable shared image, cache and filtered affine/normal oracle PASS\n";
}
