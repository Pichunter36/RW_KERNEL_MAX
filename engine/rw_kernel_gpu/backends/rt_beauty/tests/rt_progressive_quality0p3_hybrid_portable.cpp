#include "../rt_progressive_quality0p3_hybrid_policy.h"
#include <cassert>
#include <cstdio>
int main(){
 using namespace rw_rt_progressive_quality0p3_hybrid;
 assert(paired_nrd_input(159)&&!progressive_mean_to_nrd(159));
 assert(paired_nrd_input(160)&&!progressive_mean_to_nrd(160));
 assert(studio_mean_late_composite(160,false,true));
 assert(!studio_mean_late_composite(160,false,false));
 assert(!studio_mean_late_composite(159,true,true));
 assert(!studio_mean_late_composite(159,false,false));
 assert(studio_mean_late_composite(159,false,true));
 assert(recovery_weight(.05f,8.f)==0.f);
 assert(recovery_weight(.18f,512.f)==0.f);
 assert(recovery_weight(.05f,64.f)>0.7f);
 assert(combine(10.f,10.f,.72f)==10.f);
 assert(combine(2.f,6.f,.5f)==4.f);
 std::puts("[PASS] S20F55 QA159 pairing, Studio isolation, settled-only convex composition");
}
