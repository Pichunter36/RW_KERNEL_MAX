#include "../rt6_nrd_atrous_probe.h"
#include <cassert>
#include <cstdio>
int main() {
 using namespace rw_rt6_atrous_probe;
 for(uint32_t i=0;i<84u;i++){assert(!valid_view(i));assert(from_view(i)==0u);}
 for(uint32_t i=84u;i<=88u;i++){
  assert(valid_view(i));assert(from_view(i)==i-83u);
  assert(iterations(from_view(i))==i-82u);
  assert((frame_tag(123u,from_view(i))&0xFF000000u)==kFrameMarker);
 }
 assert(valid_view(89u));assert(valid_probe(6u));assert(valid_probe(0u));
 assert(frame_tag(42u,0u)==42u);assert(iterations(0u)==5u);
 std::puts("[PASS] S19I QA84..88 markers, iteration map, FINAL untagged");
}
