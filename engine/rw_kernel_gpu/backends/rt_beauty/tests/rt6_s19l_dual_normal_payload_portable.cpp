#include "../rt6_nrd_atrous_probe.h"
#include <array>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <cstdio>
#include <algorithm>
namespace {
using N=std::array<float,3>;
N norm(N a){float d=std::sqrt(a[0]*a[0]+a[1]*a[1]+a[2]*a[2]);return {a[0]/d,a[1]/d,a[2]/d};}
uint32_t bits(float f){uint32_t b;std::memcpy(&b,&f,4);return b;}
float frombits(uint32_t b){float f;std::memcpy(&f,&b,4);return f;}
struct Packed{N smooth;float roughness;};
Packed pack(N smooth,N face,float roughness){
  face=norm(face);float denom=fabsf(face[0])+fabsf(face[1])+fabsf(face[2]);
  float x=face[0]/denom,y=face[1]/denom;
  if(face[2]<0){float oldx=x,oldy=y;
      x=(1-fabsf(oldy))*(oldx<0?-1:1);y=(1-fabsf(oldx))*(oldy<0?-1:1);}
  auto quant=[](float n){return uint32_t(std::lroundf(std::clamp(n*0.5f+0.5f,0.f,1.f)*4095.0f));};
  uint32_t v=quant(x)|(quant(y)<<12);
  for(int i=0;i<3;i++){
    float carrier=fabsf(smooth[i])<1.0e-6f?(smooth[i]<0?-1.0e-6f:1.0e-6f):smooth[i];
    smooth[i]=frombits((bits(carrier)&0xffffff00u)|((v>>(8*i))&255u));
  }
  return {smooth,roughness};
}
N unpack(const Packed& p){
  uint32_t v=0;for(int i=0;i<3;i++)v|=(bits(p.smooth[i])&255u)<<(8*i);
  float x=(float(v&4095u)*(2.0f/4095.0f)-1),y=(float((v>>12u)&4095u)*(2.0f/4095.0f)-1);
  float z=1-fabsf(x)-fabsf(y);
  if(z<0){float oldx=x,oldy=y;x=(1-fabsf(oldy))*(oldx<0?-1:1);y=(1-fabsf(oldx))*(oldy<0?-1:1);}
  return norm({x,y,z});
}
}
int main(){
  using namespace rw_rt6_atrous_probe;
  assert(!valid_view(83) && valid_view(101) && !valid_view(105));
  assert(!dual_payload(13u));
  const uint32_t tags[]={kLDualOriginalMarker,kLDualBypassMarker,kLDualFaceMarker,kLDualFaceEdgeMarker,kLDualProofMarker};
  for(uint32_t qa=97;qa<=101;qa++){
    uint32_t probe=from_view(qa);
    assert(probe==qa-83 && dual_payload(probe) && iterations(probe)==5);
    assert((frame_tag(37,probe)&0xff000000u)==tags[qa-97]);
    assert((frame_tag(37,probe)&0x00ffffffu)==37u);
  }
  assert(!dual_face_gate(from_view(98)) && dual_face_gate(from_view(99)));
  assert(!dual_face_edge(from_view(99)) && dual_face_edge(from_view(100)));
  const N smooth=norm({0.52f,0.4f,0.81f});
  double maxAngle=0,maxChange=0;
  for(int segments: {3,8,32,64,128,256}){
    for(int i=0;i<segments;++i){
      float angle=(2.0f*3.14159265358979323846f/segments)*(i+0.5f);
      for(int sign:{-1,1}){
        N face=norm({cosf(angle)*float(sign),sinf(angle)*float(sign),0});
        // Test a normal with a zero axis lane (typical cylinder), too.
        N input=(i%2==0)?smooth:norm({0.8f,0.6f,0.0f});
        auto packed=pack(input,face,0.43f);
        auto decoded=unpack(packed);
        float dot=std::clamp(face[0]*decoded[0]+face[1]*decoded[1]+face[2]*decoded[2],-1.f,1.f);
        maxAngle=std::max(maxAngle,double(acosf(dot)*180.f/3.14159265358979323846f));
        assert(packed.roughness==0.43f);
        for(int j=0;j<3;j++){
          uint32_t b0=bits(input[j]),b1=bits(packed.smooth[j]);
          if(fabsf(input[j])>=1.0e-6f)assert((b0&0xffffff00u)==(b1&0xffffff00u));
          assert(std::isnormal(packed.smooth[j]));
          maxChange=std::max(maxChange,double(fabsf(input[j]-packed.smooth[j])));
        }
      }
    }
  }
  assert(maxAngle<0.12);assert(maxChange<2.0e-5);
  std::printf("[PASS] S19L dual normal payload, max face angle=%.5f deg, smooth delta=%.9g, roughness unchanged\n",maxAngle,maxChange);
}
