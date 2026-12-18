#include "../rt6_quality_policy.h"
#include "../../d3d12_raster/rw_raster_backend_abi.h"
#include <cassert>
#include <cstddef>
#include <cstdio>
#include <initializer_list>
int main(){
 static_assert(sizeof(RwRasterBeautyRequestRt6V9)==264,"V9 unchanged");
 static_assert(sizeof(RwRasterBeautyRequestRt6V10)==272,"V10 adds eight bytes");
 static_assert(offsetof(RwRasterBeautyRequestRt6V10,custom_target_spp)==264,"V10 custom offset");
 for(unsigned target:{16u,48u,96u,128u,512u,2048u}){
  assert(rw_rt6_quality::valid_custom_spp(target));
  assert(rw_rt6_quality::valid_v10(rw_rt6_quality::Custom,target));
  assert(!rw_rt6_quality::valid(rw_rt6_quality::Custom,target));
  RwRasterBeautyRequestRt6V10 q{};
  q.v9.v8.v7.base.size=sizeof(q);
  q.v9.v8.v7.base.abi_version=RW_RASTER_BEAUTY_RT6_V10;
  q.v9.v8.v7.quality_preset=rw_rt6_quality::Custom;
  q.v9.v8.v7.target_spp=target;
  q.custom_target_spp=target;
  auto* base=&q.v9.v8.v7.base;
  assert(rw_raster_beauty_header_compatible(base));
  assert(rw_raster_beauty_rt6_v7(base)->target_spp==target);
  assert(rw_raster_beauty_rt6_v9(base)->render_scale_percent==0u);
  assert(rw_raster_beauty_rt6_v10(base)->custom_target_spp==target);
 }
 assert(!rw_rt6_quality::valid_custom_spp(0));
 assert(!rw_rt6_quality::valid_custom_spp(17));
 assert(!rw_rt6_quality::valid_custom_spp(2064));
 assert(rw_rt6_quality::valid_v10(rw_rt6_quality::Balanced,128));
 assert(!rw_rt6_quality::valid_v10(rw_rt6_quality::Balanced,96));
 RwRasterBeautyRequestRt6V9 old{};old.v8.v7.base.size=sizeof(old);
 old.v8.v7.base.abi_version=RW_RASTER_BEAUTY_RT6_V9;
 assert(rw_raster_beauty_header_compatible(&old.v8.v7.base));
 assert(rw_raster_beauty_rt6_v10(&old.v8.v7.base)==nullptr);
 std::puts("PASS RT6-2C1 V10 ABI and strict Custom SPP");
}
