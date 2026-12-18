#include "../rt_aa0e3_lane_policy.h"
#include <cassert>
int main(){
  for(unsigned qa=0;qa<157;qa++){
    const bool temporal=(qa==153u || qa==156u);
    assert(rw_rt_aa0e3::temporal_lane(qa)==temporal);
    assert(rw_rt_aa0e3::static_coverage_jitter(qa,true)==temporal);
    assert(!rw_rt_aa0e3::static_coverage_jitter(qa,false));
  }
  assert(!rw_rt_aa0e3::candidate(156u)); // moving-edge disabled for S20F50 A/B
  assert(!rw_rt_aa0e3::candidate(153u));
  assert(!rw_rt_aa0e3::any_interactive(157u));
}
