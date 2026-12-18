#include "../rt6_mean_temporal_policy.h"
#include "../rt6_scale_sampling_probe.h"
#include <cassert>
#include <iostream>
int main(){
 for(unsigned view=0;view<=35;++view){
  const bool mean=(view>=25&&view<=27)||(view>=32&&view<=35);
  assert(rw_rt6_mean_temporal::mean_aov_view(view)==mean);
  assert(rw_rt6_mean_temporal::must_restart_nrd(view,0)==mean);
  assert(!rw_rt6_mean_temporal::must_restart_nrd(view,1));
  if(view>=28&&view<=31)assert(rw_rt6_scale_sample::valid(view));
 }
 std::cout<<"[PASS] RT6_S15_MEAN_HISTORY_ISOLATION_32_35_AND_S14_UNCHANGED\n";
}
