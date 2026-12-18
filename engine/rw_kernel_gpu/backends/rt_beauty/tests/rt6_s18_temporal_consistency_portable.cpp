#include "../rt6_mean_temporal_policy.h"
#include "../rt6_relax_spatial_probe.h"
#include <cassert>
#include <iostream>
struct Relax {float specularPrepassBlurRadius=50.0f;unsigned atrousIterationNum=5;unsigned diffuseMaxAccumulatedFrameNum=30;unsigned specularMaxAccumulatedFrameNum=30;unsigned diffuseMaxFastAccumulatedFrameNum=6;unsigned specularMaxFastAccumulatedFrameNum=6;};
int main(){
 for(unsigned v=46;v<=50;++v){
  assert(rw_rt6_mean_temporal::mean_aov_view(v)==(v!=46));
  assert(rw_rt6_mean_temporal::must_restart_nrd(v,0)==(v!=46));
  assert(!rw_rt6_mean_temporal::must_restart_nrd(v,128));
 }
 Relax r{};rw_rt6_relax_spatial_probe::apply(3,r);
 assert(r.diffuseMaxAccumulatedFrameNum==8 && r.specularMaxAccumulatedFrameNum==8 && r.diffuseMaxFastAccumulatedFrameNum==6 && r.specularMaxFastAccumulatedFrameNum==6 && r.specularPrepassBlurRadius==50.0f && r.atrousIterationNum==5);
 assert(rw_rt6_relax_spatial_probe::valid(3));assert(!rw_rt6_relax_spatial_probe::valid(4));
 std::cout<<"[PASS] S18 temporal consistency policy\n";
}
