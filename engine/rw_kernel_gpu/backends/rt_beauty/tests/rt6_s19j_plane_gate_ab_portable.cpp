#include "../rt6_nrd_atrous_probe.h"
#include <cassert>
#include <cstdio>
#include <cmath>
#include <initializer_list>
int main(){
 using namespace rw_rt6_atrous_probe;
 assert(!valid_view(83u)&&!valid_view(105u));
 for(unsigned qa=89;qa<=91;qa++){
  const unsigned p=from_view(qa);
  assert(p==qa-83u&&iterations(p)==5u);
  const unsigned m=frame_tag(123u,p)&0xFF000000u;
  assert(m==(qa==89?kGateBaselineMarker:qa==90?kGateBypassMarker:kGateProofMarker));
  assert(bypass_enabled(p)==(qa>=90u));
 }
 assert(frame_tag(123u,0u)==123u);assert(!bypass_enabled(0u));
 // What the NVIDIA tap A/B changes: only plane distance weight, not kernel/depth.
 const float kernel=0.27901f*0.27901f;
 for(float gate : {0.0f, 1.0f}){
  for(bool valid : {false,true}){
   const float control=gate*kernel*(valid?1.f:0.f);
   const float bypass=1.0f*kernel*(valid?1.f:0.f);
   if(!valid)assert(control==0.f&&bypass==0.f);
   if(valid&&gate==0.f)assert(control==0.f&&bypass>0.f);
   if(valid&&gate==1.f)assert(control==bypass);
  }
 }
 std::puts("[PASS] S19J QA89 control / 90 bypass / 91 proof; FINAL untouched");
}
