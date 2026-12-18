#include "../rt1b_policy.h"
#include "../rw_rt_subpixel_contract.h"
#include "../rw_rt_reconstruction_contract.h"
#include <cassert>
#include <iostream>
int main(){
 for(bool ortho:{false,true}){
  const float n=10.f,f=10000.f;
  float vp[16]={};vp[0]=1.3f;vp[5]=1.7f;
  if(ortho){vp[10]=-1.f/(f-n);vp[14]=-n/(f-n);vp[15]=1.f;}
  else {vp[10]=f/(n-f);vp[11]=-1.f;vp[14]=n*f/(n-f);}
  const float eye[3]={};rw_rt1b::Camera camera{};
  assert(rw_rt1b::camera(vp,eye,camera)&&camera.ortho==ortho);
  for(uint32_t i=0;i<64;++i){
   const auto j=rw_rt_subpixel::sample(i,true);
   const float w=445,h=407,px=73.5f+j[0],py=281.5f+j[1];
   const float x=2*px/w-1,y=1-2*py/h;float hit[3];
   const auto& c=camera.constants;
   for(int k=0;k<3;++k)hit[k]=ortho?c[k]+x*c[8+k]+y*c[12+k]+100*c[4+k]:c[k]+100*(c[4+k]+x*c[8+k]+y*c[12+k]);
   float clip[4];rw_raster_math::clip(vp,hit,clip);
   assert(std::abs((clip[0]/clip[3]*.5f+.5f)*w-px)<.001f);
   assert(std::abs((.5f-clip[1]/clip[3]*.5f)*h-py)<.001f);
  }
 }
 for(uint32_t i=175;i<=185;++i){assert(rw_rt_modes::canonical_view(i)==175);assert(rw_rt_modes::rr_debug_view(i)==i-175);assert(rw_rt_reconstruction::from_view(i)==rw_rt_reconstruction::Backend::DlssRr);}
 assert(!rw_rt_modes::rr(186));std::cout<<"[PASS] RR camera/jitter projection and debug selector isolation\n";
}
