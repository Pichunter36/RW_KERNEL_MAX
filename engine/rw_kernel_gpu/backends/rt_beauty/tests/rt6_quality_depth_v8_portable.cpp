#include "../rt6_quality_policy.h"
#include "../../d3d12_raster/rw_raster_backend_abi.h"
#include <cassert>
#include <cstddef>
#include <cstdio>
int main(){
 static_assert(sizeof(RwRasterBeautyRequestRt6V7)==248);
 static_assert(sizeof(RwRasterBeautyRequestRt6V8)==256);
 static_assert(offsetof(RwRasterBeautyRequestRt6V8,max_indirect_depth)==248);
 for(unsigned i=0;i<5u;i++){
  assert(rw_rt6_quality::valid(i,rw_rt6_quality::target(i)));
  assert(rw_rt6_quality::valid_depth(rw_rt6_quality::depth(i)));
 }
 assert(rw_rt6_quality::depth(0)==1u&&rw_rt6_quality::depth(2)==2u&&rw_rt6_quality::depth(4)==3u);
 assert(rw_rt6_quality::valid_depth(4)&&rw_rt6_quality::valid_depth(5));
 assert(!rw_rt6_quality::valid_depth(0)&&!rw_rt6_quality::valid_depth(6));
 RwRasterBeautyRequestRt6V8 b{};
 b.v7.base.size=sizeof(b);b.v7.base.abi_version=RW_RASTER_BEAUTY_RT6_V8;
 b.v7.quality_preset=2;b.v7.target_spp=128;b.max_indirect_depth=2;
 assert(rw_raster_beauty_header_compatible(&b.v7.base));
 assert(rw_raster_beauty_rt6(&b.v7.base));
 assert(rw_raster_beauty_rt6_v3(&b.v7.base));
 assert(rw_raster_beauty_rt6_v6(&b.v7.base));
 assert(rw_raster_beauty_rt6_v7(&b.v7.base));
 assert(rw_raster_beauty_rt6_v8(&b.v7.base));
 RwRasterBeautyRequestRt6V7 prev{};prev.base.size=sizeof(prev);prev.base.abi_version=RW_RASTER_BEAUTY_RT6_V7;
 assert(rw_raster_beauty_header_compatible(&prev.base));
 assert(!rw_raster_beauty_rt6_v8(&prev.base));
 b.v7.base.size=sizeof(prev);assert(!rw_raster_beauty_header_compatible(&b.v7.base));
 std::puts("PASS RT6-2B1 V8 + depth mapping");
}
