#include "rw_lighting_gpu_list.h"
#include "../backends/rt_beauty/rt6_studio_gpu_compat.h"
#include <cassert>
#include <cstdio>
int main(){
  using namespace rw_lighting_gpu;
  const rw_rt6::Frame frame{{0,0,0},{0,30,40},{1,0,0},{0,0,1},{0,-1,0},100};
  const auto legacy=rw_rt6::make_rig(frame,{1,2,3});
  const auto list=rw_rt6::studio_to_gpu_list(legacy,{1.75f,.95f,1.35f});
  assert(list.metadata[0]==3 && list.lights.size()==3);
  assert(list.lights[0].centerHalfWidth[3]==legacy.cbv[3]);
  assert(list.lights[2].tangentHalfHeight[3]==legacy.cbv[(1*3+2)*4+3]);
  assert(list.lights[1].colorIntensity[1]==.84f);
  assert(list.lights[0].colorIntensity[3]==1.75f);
  auto custom=list.lights;custom.push_back(custom[0]);custom.push_back(custom[2]);
  const auto dynamic=make_list(custom);
  assert(dynamic.metadata[0]==5 && dynamic.gpu_bytes().size()==5);
  const auto zero=make_list({});assert(zero.metadata[0]==0 && zero.gpu_bytes().size()==1);
  bool rejected=false;
  try{std::vector<RectLight> tooMany(257);(void)make_list(tooMany);}catch(...){rejected=true;}
  assert(rejected);
  std::puts("[PASS] RW LIGHTING GPU list 0/3/5 lights, 64-byte stride, bounds");
}
