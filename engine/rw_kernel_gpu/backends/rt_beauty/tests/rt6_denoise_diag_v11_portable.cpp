#include "../../d3d12_raster/rw_raster_backend_abi.h"
#include <cassert>
#include <cstddef>
#include <cstdio>
int main(){
 static_assert(sizeof(RwRasterBeautyRequestRt6V10)==272,"v10 unchanged");
 static_assert(sizeof(RwRasterBeautyRequestRt6V11)==280,"v11 ABI");
 static_assert(offsetof(RwRasterBeautyRequestRt6V11,diagnostic_view)==272,"view offset");
 for(unsigned view=0;view<=24;view++){
  RwRasterBeautyRequestRt6V11 q{};
  q.v10.v9.v8.v7.base.size=sizeof(q);
  q.v10.v9.v8.v7.base.abi_version=RW_RASTER_BEAUTY_RT6_V11;
  q.v10.v9.v8.v7.quality_preset=2;
  q.v10.v9.v8.v7.target_spp=128;
  q.diagnostic_view=view;
  const auto* b=&q.v10.v9.v8.v7.base;
  assert(rw_raster_beauty_header_compatible(b));
  assert(rw_raster_beauty_rt6_v11(b)->diagnostic_view==view);
  assert(rw_raster_beauty_rt6_v10(b)->v9.v8.v7.target_spp==128);
  assert(rw_raster_beauty_rt6_v8(b)->max_indirect_depth==0);
 }
 RwRasterBeautyRequestRt6V10 old{};
 old.v9.v8.v7.base.size=sizeof(old);
 old.v9.v8.v7.base.abi_version=RW_RASTER_BEAUTY_RT6_V10;
 assert(rw_raster_beauty_header_compatible(&old.v9.v8.v7.base));
 assert(rw_raster_beauty_rt6_v11(&old.v9.v8.v7.base)==nullptr);
 std::puts("PASS RT6-2C2C V11 ABI, V10 prefix and debug modes 0..24");
}
