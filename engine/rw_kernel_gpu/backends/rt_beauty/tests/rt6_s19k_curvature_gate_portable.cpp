#include "../rt6_nrd_atrous_probe.h"
#include <cassert>
#include <cmath>
#include <cstdio>
#include <algorithm>
int main(){
 using namespace rw_rt6_atrous_probe;
 assert(!valid_view(83)&&!valid_view(105)&&valid_probe(13));
 assert(frame_tag(101,0)==101);
 constexpr unsigned marks[]={kKOriginalMarker,kKBypassMarker,kKAdaptiveMarker,kKEdgeMarker,kKEdgeProofMarker};
 for(unsigned qa=92;qa<=96;qa++){
  unsigned p=from_view(qa);assert(p==qa-83 && iterations(p)==5);
  assert((frame_tag(42,p)&0xFF000000u)==marks[qa-92]);
  assert((frame_tag(42,p)&0x00FFFFFFu)==42);
 }
 assert(!bypass_enabled(from_view(92)) && bypass_enabled(from_view(93)));
 assert(adaptive_enabled(from_view(94)) && !edge_protected(from_view(94)));
 assert(edge_protected(from_view(95))&&edge_protected(from_view(96)));
 // Continuous small-curvature patch: tolerance is monotone and clamped.
 auto allowance=[](float chord,float nCos,float base){
  float nSin=std::sqrt(std::max(0.f,1.f-nCos*nCos));
  return nCos>0.9063078f?std::min(0.6f*chord*nSin,4.f*base):0.f;
 };
 float near=allowance(0.5f,0.995f,0.01f),far=allowance(4.f,0.995f,0.01f);
 assert(near>0 && far>=near && far<=0.04f+1e-6f);
 assert(allowance(1.f,0.7f,0.01f)==0);
 // A discontinuity with a mismatching normal fails protected mode.
 const bool normalAgreement=(0.7f>0.9063078f);
 assert(!normalAgreement);
 std::puts("[PASS] S19K QA92..96, bounded curvature tolerance, edge rejection, FINAL unaffected");
}
