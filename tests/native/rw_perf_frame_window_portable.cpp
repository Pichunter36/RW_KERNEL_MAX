#include "../../engine/rw_kernel_gpu/runtime/dcomp/rw_perf_frame_window.h"
#include <cassert>
#include <cstdio>
#include <limits>
#include <cstring>
int main(){
 using namespace rw_perf_frame_window;
 Window<100> w;
 assert(w.summary().count==0u&&w.summary().p95==-1.);
 for(unsigned i=1;i<=100u;++i)w.push(static_cast<double>(i));
 auto s=w.summary();assert(s.count==100u&&s.p50==50.&&s.p95==95.&&s.p99==99.&&s.max==100.);
 for(unsigned i=101u;i<=200u;++i)w.push(static_cast<double>(i));
 w.push(-1.);w.push(std::numeric_limits<double>::quiet_NaN());w.push(std::numeric_limits<double>::infinity());
 s=w.summary();assert(s.count==100u&&s.p50==150.&&s.p95==195.&&s.p99==199.&&s.max==200.);
 Window<1> one;one.push(0.);assert(one.summary().count==1u&&one.summary().p99==0.);
 one.push(12.5);assert(one.summary().p50==12.5);
 assert(std::strcmp(name(Kind::Transform),"TRANSFORM")==0&&std::strcmp(name(Kind::Camera),"CAMERA")==0);
 std::puts("[PASS] III-PERF rolling quantiles, bounded eviction, missing GPU timings, singleton and category names");
}
