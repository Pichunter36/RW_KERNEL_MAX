#include "../rt6_quality_policy.h"
#include "../../d3d12_raster/rw_raster_backend_abi.h"
#include <cassert>
#include <cstddef>
#include <cstdio>
#include <initializer_list>
int main(){
 static_assert(sizeof(RwRasterBeautyRequestRt6V8)==256,"Legacy V8 unchanged");
 static_assert(sizeof(RwRasterBeautyRequestRt6V9)==264,"Additive V9");
 static_assert(offsetof(RwRasterBeautyRequestRt6V9,render_scale_percent)==256,"V9 scale offset");
 static_assert(rw_rt6_quality::internal_extent(1920,50)==960,"half width");
 static_assert(rw_rt6_quality::internal_extent(1081,75)==811,"ceil odd dimensions");
 static_assert(rw_rt6_quality::internal_extent(1920,100)==1920,"native unchanged");
 static_assert(!rw_rt6_quality::valid_scale(99),"bounded options");
 for(auto scale:{50u,75u,100u}){
  RwRasterBeautyRequestRt6V9 next{};
  next.v8.v7.base.size=sizeof(next);
  next.v8.v7.base.abi_version=RW_RASTER_BEAUTY_RT6_V9;
  next.v8.max_indirect_depth=2;
  next.render_scale_percent=scale;
  const auto* base=&next.v8.v7.base;
  assert(rw_raster_beauty_header_compatible(base));
  assert(rw_raster_beauty_rt6(base)!=nullptr);
  assert(rw_raster_beauty_rt6_v7(base));
  assert(rw_raster_beauty_rt6_v8(base));
  assert(rw_raster_beauty_rt6_v9(base));
  assert(rw_raster_beauty_rt6_v9(base)->render_scale_percent==scale);
  RwRasterBeautyRequestRt6V8 old{}; old.v7.base.size=sizeof(old);
  old.v7.base.abi_version=RW_RASTER_BEAUTY_RT6_V8;
  assert(rw_raster_beauty_header_compatible(&old.v7.base));
  assert(!rw_raster_beauty_rt6_v9(&old.v7.base));
 }
 std::puts("PASS RT6-2B2 V9 + 50/75/100 real internal scale");
}
