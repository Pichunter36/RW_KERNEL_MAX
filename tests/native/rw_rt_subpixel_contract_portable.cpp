#include "../../engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_subpixel_contract.h"
#include <cassert>
#include <cmath>
#include <cstdio>
int main(){
 using namespace rw_rt_subpixel;
 assert(!enabled(0u) && !enabled(104u));
 assert(enabled(105u)&&enabled(106u)&&enabled(107u));
 for(unsigned i=0;i<4096;++i){
  auto p=sample(i,true); auto zero=sample(i,false);
  assert(p[0]>=-0.5f && p[0]<0.5f && p[1]>=-0.5f && p[1]<0.5f);
  assert(zero[0]==0.0f&&zero[1]==0.0f);
  assert(sample(i,true)==p);
 }
 auto s0=sample(0,true),s1=sample(1,true),s2=sample(2,true);
 assert(std::abs(s0[0]-0.0f)<1e-6f);
 assert(std::abs(s0[1]+1.0f/6.0f)<1e-6f);
 assert(s1!=s0&&s2!=s1);
 assert(!mixed(0.0f,1.0f) && !mixed(1.0f,1.0f));
 assert(mixed(0.25f,1.0f) && mixed(1.0f,0.5f));
 std::puts("[PASS] RW_RT_SUBPIXEL_PORTABLE S20D");
}
