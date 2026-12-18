#include "../rw_raster_rt_dlaa_input_contract.h"
#include "../rw_raster_temporal_foundation.h"
#include <array>
#include <cassert>
#include <cmath>
#include <cstdio>
using namespace rw_raster_rt_dlaa_input;
static void check(bool perspective,float dx,float dy){
 constexpr unsigned w=1920,h=1080;
 constexpr float px=311.f,py=197.f;
 // A RT primary hit at sample p+0.5+s: convert it into the unjittered
 // clip XY. Ortho uses W=1, perspective W=2; both share the real operation
 // clip.xy += raster_ndc * clip.w.
 const auto a=aligned(dx,dy,w,h);
 assert(valid(a));
 const float xndc=2.f*(px+0.5f+dx)/float(w)-1.f;
 const float yndc=1.f-2.f*(py+0.5f+dy)/float(h);
 const float cw=perspective?2.f:1.f;
 std::array<float,16> vp{};vp[0]=1.f;vp[5]=1.f;vp[10]=1.f;
 if(perspective)vp[11]=-1.f;else vp[15]=1.f;
 const float wx=xndc*cw,wy=yndc*cw,wz=perspective?-2.f:0.f;
 const auto jittered=rw_raster_temporal::jitter_projection(vp,a.raster_ndc);
 const float clipX=jittered[0]*wx+jittered[4]*wy+jittered[8]*wz+jittered[12];
 const float clipY=jittered[1]*wx+jittered[5]*wy+jittered[9]*wz+jittered[13];
 const float clipW=jittered[3]*wx+jittered[7]*wy+jittered[11]*wz+jittered[15];
 const float rasterPx=(clipX/clipW+1.f)*0.5f*w;
 const float rasterPy=(1.f-clipY/clipW)*0.5f*h;
 assert(std::abs(rasterPx-(px+0.5f))<0.0003f);
 assert(std::abs(rasterPy-(py+0.5f))<0.0003f);
 // Jitter compensation must give zero motion on a static world hit.
 const float currentUnjitteredX=rasterPx-a.raster_projection_px[0];
 const float currentUnjitteredY=rasterPy-a.raster_projection_px[1];
 assert(std::abs(currentUnjitteredX-(px+0.5f+dx))<0.0003f);
 assert(std::abs(currentUnjitteredY-(py+0.5f+dy))<0.0003f);
}
int main(){
 for(bool p:{false,true})for(float j:{-0.25f,0.0f,0.25f})
  for(float k:{-0.25f,0.0f,0.25f})check(p,j,k);
 assert(valid(aligned(-0.5f,0.25f,1920,1080)));
 puts("[PASS] DLAA-INPUT-1: RT/raster/velocity alignment ortho+perspective +/-jitter");
}
