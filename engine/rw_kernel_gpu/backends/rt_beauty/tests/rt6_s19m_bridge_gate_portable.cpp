// Portable S19M proof: cross-facet midpoint normal and sharp-edge rejection.
#include "../rt6_nrd_atrous_probe.h"
#include <cassert>
#include <cmath>
#include <cstdio>
#include <initializer_list>
struct V {double x,y;};
static V add(V a,V b){return {a.x+b.x,a.y+b.y};}
static V sub(V a,V b){return {a.x-b.x,a.y-b.y};}
static V mul(V a,double f){return {a.x*f,a.y*f};}
static double dot(V a,V b){return a.x*b.x+a.y*b.y;}
static V unit(V a){return mul(a,1.0/std::sqrt(dot(a,a)));}
static V circ(double a){return {std::cos(a),std::sin(a)};}
int main(){
 using namespace rw_rt6_atrous_probe;
 assert(valid_view(102u)&&valid_view(103u)&&valid_view(104u));
 assert(!valid_view(105u)&&from_view(102u)==19u&&from_view(104u)==21u);
 assert(dual_payload(19u)&&bridge_face_gate(19u)&&bridge_edge_guard(20u));
 assert(!bridge_edge_guard(19u)&&!bridge_face_gate(18u));
 assert(frame_tag(123u,0u)==123u);
 assert((frame_tag(123u,19u)&0xFF000000u)==kMBridgeMarker);
 assert((frame_tag(123u,20u)&0xFF000000u)==kMGuardMarker);
 assert((frame_tag(123u,21u)&0xFF000000u)==kMProofMarker);
 // Midpoint between the adjacent chord midpoints of an inscribed polygon.
 // Face normals are radial at face centers: bridge plane bisects the fold.
 for(int segments: {8,16,32,64,128,256}){
  const double a=2.0*3.14159265358979323846/double(segments);
  const V p0=circ(-a),p1=circ(0.0),p2=circ(a);
  const V sampleA=mul(add(p0,p1),0.5),sampleB=mul(add(p1,p2),0.5);
  const V nA=circ(-0.5*a),nB=circ(+0.5*a);
  const V midN=unit(add(nA,nB));
  const V delta=sub(sampleB,sampleA);
  const double oldResidual=std::abs(dot(delta,nA));
  const double bridgeResidual=std::abs(dot(delta,midN));
  assert(bridgeResidual<1.0e-12);
  assert(oldResidual>1.0e-9);
  // A physically separate surface layer is not coplanar with the bridge.
  assert(std::abs(dot(sub(add(sampleB,mul(midN,0.2)),sampleA),midN))>0.19);
 }
 std::printf("[PASS] S19M bridge normals & QA private markers\n");
}
