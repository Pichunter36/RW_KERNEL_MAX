#include "../rt6_scale_sampling_probe.h"
#include "../../../lighting/rw_lighting_gpu_list.h"
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <iostream>
int main(){
 using namespace rw_rt6_scale_sample;
 for(uint32_t i=0;i<=27;i++)assert(!valid(i));
 for(uint32_t i=28;i<=31;i++)assert(valid(i)&&qa(i)==i-14);
 assert(!scene_bias(28)&&scene_bias(29)&&!scene_bias(30)&&scene_bias(31));
 assert(!pixel_seed(28)&&!pixel_seed(29)&&pixel_seed(30)&&pixel_seed(31));
 assert(std::abs(legacy_epsilon(1000.f)-.1f)<.0001f);
 assert(std::abs(scene_epsilon(100.f)-.01f)<.0001f);
 assert(scene_epsilon(10.f)==.005f);
 assert(scene_epsilon(1.e9f)==1.f);
 rw_lighting_gpu::List lights=rw_lighting_gpu::make_list({});
 float r=150.f;static_assert(sizeof(r)==sizeof(lights.metadata[2]));
 std::memcpy(&lights.metadata[2],&r,sizeof(r));
 float recovered=0;std::memcpy(&recovered,&lights.metadata[2],sizeof(recovered));
 assert(recovered==r);
 assert(lights.metadata[0]==0u && lights.metadata[1]==0u);
 std::cout<<"[PASS] RT6_S14_4MODES_SCENE_BIAS_PIXEL_SEED_B3_META"<<std::endl;
}
