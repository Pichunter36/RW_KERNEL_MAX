#include "../rt_motion0f4_gradient_contract.h"
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <limits>
using namespace rw_rt_motion0f4;
static uint32_t bits(float x){uint32_t y;std::memcpy(&y,&x,4);return y;}
int main(){
  // Exact world-space seed, independent of screen-pixel position.
  const auto seed0=seed(bits(10),bits(-2),bits(8),17,0,93);
  assert(seed0==seed(bits(10),bits(-2),bits(8),17,0,93));
  assert(seed0!=seed(bits(10),bits(-2),bits(8),17,0,94));
  assert(seed0!=seed(bits(11),bits(-2),bits(8),17,0,93));
  assert(seed0!=seed(bits(10),bits(-2),bits(8),18,0,93));
  const Lobe a{1.0f,0.5f,0.25f};
  const auto equal=paired_gradient(a,a,true,true);
  assert(equal.valid && equal.value==0.0f && equal.confidence==1.0f);
  const auto dim=paired_gradient(a,{0.3f,0.2f,0.1f},true,true);
  const auto darker=paired_gradient(a,{0.0f,0.0f,0.0f},true,true);
  assert(dim.valid && dim.confidence<1.0f && darker.confidence<dim.confidence);
  assert(!paired_gradient(a,{0,0,0},false,true).valid); // unmatched RNG
  assert(!paired_gradient(a,{0,0,0},true,false).valid); // disocclusion
  assert(!paired_gradient(a,{std::numeric_limits<float>::quiet_NaN(),0,0},true,true).valid);
  assert(!paired_gradient(a,{0,0,0},true,true,-1.0f).valid);
  assert(spatially_compatible(77,77,0.99f,2.0f,2.01f));
  assert(!spatially_compatible(77,78,0.99f,2.0f,2.01f));
  assert(!spatially_compatible(77,77,0.5f,2.0f,2.01f));
  assert(!spatially_compatible(77,77,0.99f,2.0f,3.0f));
  return 0;
}
