#include "../rt6_mean_temporal_policy.h"
#include "../rt6_relax_spatial_probe.h"
#include <cassert>
#include <iostream>
struct Relax {float specularPrepassBlurRadius=50.0f;unsigned atrousIterationNum=5;unsigned diffuseMaxAccumulatedFrameNum=30;unsigned specularMaxAccumulatedFrameNum=30;};
int main(){
 for(unsigned v=0;v<=45;++v){
  const bool expected=(v>=25&&v<=27)||(v>=32&&v<=45);
  assert(rw_rt6_mean_temporal::mean_aov_view(v)==expected);
  assert(rw_rt6_mean_temporal::must_restart_nrd(v,0)==expected);
  assert(!rw_rt6_mean_temporal::must_restart_nrd(v,1));
 }
 Relax x{};rw_rt6_relax_spatial_probe::apply(2,x);
 assert(x.specularPrepassBlurRadius==0.0f&&x.atrousIterationNum==2u);
 std::cout<<"[PASS] RT6_S17_RELAX_RECONSTRUCTION_POLICY\n";
}
