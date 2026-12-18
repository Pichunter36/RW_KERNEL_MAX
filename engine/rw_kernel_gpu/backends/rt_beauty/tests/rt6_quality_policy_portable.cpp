#include "../rt6_quality_policy.h"
#include "../../d3d12_raster/rw_raster_backend_abi.h"
#include <cassert>
#include <cstring>
#include <iostream>
int main(){
 static_assert(sizeof(RwRasterBeautyRequestRt6V7)==248);
 static_assert(offsetof(RwRasterBeautyRequestRt6V7,quality_preset)==240);
 static_assert(offsetof(RwRasterBeautyRequestRt6V7,target_spp)==244);
 for(unsigned i=0;i<5;++i){
   const auto target=rw_rt6_quality::target(i);
   assert(target>=16&&target<=2048);
   assert(rw_rt6_quality::valid(i,target));
   assert(!rw_rt6_quality::valid(i,target+1));
   assert(!rw_rt6_quality::converged(target-1,target));
   assert(rw_rt6_quality::converged(target,target));
   assert(rw_rt6_quality::converged(target+1,target));
 }
 RwRasterBeautyRequestRt6V7 b{};b.base.size=sizeof(b);
 b.base.abi_version=RW_RASTER_BEAUTY_RT6_V7;
 b.quality_preset=2;b.target_spp=128;
 assert(rw_raster_beauty_header_compatible(&b.base));
 assert(rw_raster_beauty_rt6_v3(&b.base));
 assert(rw_raster_beauty_rt6_v4(&b.base));
 assert(rw_raster_beauty_rt6_v5(&b.base));
 assert(rw_raster_beauty_rt6_v6(&b.base));
 assert(rw_raster_beauty_rt6_v7(&b.base));
 assert(reinterpret_cast<const unsigned char*>(&b.quality_preset)-reinterpret_cast<const unsigned char*>(&b)==240);
 assert(!rw_rt6_quality::valid(5,2048));
 std::cout << "PASS RT6-2A V7 policy/ABI\n";
}
