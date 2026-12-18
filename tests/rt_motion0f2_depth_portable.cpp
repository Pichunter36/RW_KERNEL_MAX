#include "../engine/rw_kernel_gpu/backends/rt_beauty/rt_motion0f2_depth_contract.h"
#include <cassert>
#include <cstdio>
#include <limits>
int main(){
 using namespace rw_rt_motion0f2;
 assert(depth_agrees(3.5f,0.2f,3.7f)); // moving surface, previous view depth
 assert(depth_agrees(2.0f,0.f,2.02f)); // minimum 25mm tolerance
 assert(!depth_agrees(3.5f,0.2f,2.0f)); // nearer occluder in history
 assert(!depth_agrees(3.5f,0.2f,4.1f)); // unrelated surface behind
 assert(!depth_agrees(3.5f,0.2f,std::numeric_limits<float>::quiet_NaN()));
 assert(!depth_agrees(-1.f,0.2f,1.0f));
 assert(!depth_agrees(3.0f,-4.0f,2.0f));
 assert(accepts(.50f,.50f,true));
 assert(!accepts(.50f,.49f,true));
 assert(accepts(.51f,0.f,false));
 assert(!accepts(.49f,1.f,false));
 std::puts("PASS RT_MOTION_0F-2 depth correspondence 11/11");
}
