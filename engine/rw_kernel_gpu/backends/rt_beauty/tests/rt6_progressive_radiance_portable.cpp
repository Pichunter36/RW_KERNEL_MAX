#include "../rt6_progressive_radiance_policy.h"
#include "../../d3d12_raster/rw_raster_backend_abi.h"
#include <cassert>
#include <cmath>
#include <cstdio>
int main(){
  using namespace rw_rt6_accum;
  Mean3 mean{};
  for(uint32_t s=0;s<128;++s){
    Mean3 source{{s%2?3.f:1.f,s%2?6.f:2.f,4.f}};
    mean=advance(mean,source,s);
  }
  assert(std::fabs(mean.rgb[0]-2.f)<1e-4f);
  assert(std::fabs(mean.rgb[1]-4.f)<1e-4f);
  assert(std::fabs(mean.rgb[2]-4.f)<1e-4f);
  assert(advance(mean,Mean3{{7,8,9}},0).rgb[0]==7.f); // no stale data after reset
  assert(!diagnostic(0)&&!diagnostic(24)&&diagnostic(25)&&diagnostic(27)&&!diagnostic(28));
  static_assert(sizeof(RwRasterBeautyRequestRt6V11)==280,"V11 retained");
  std::puts("PASS RT6-2C2E radiance mean, reset, QA isolation, V11 ABI");
}
