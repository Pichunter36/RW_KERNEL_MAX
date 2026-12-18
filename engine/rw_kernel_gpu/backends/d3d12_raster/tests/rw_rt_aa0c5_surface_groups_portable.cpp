// Portable C++17 topology QA; no Windows SDK or D3D12 required.
#include "../rw_raster_autosmooth.h"
#include <cassert>
#include <cmath>
#include <cstdio>
#include <vector>
using rw_raster_autosmooth::build;
static void coplanar(){
 const float v[]={0,0,0, 1,0,0, 1,1,0, 0,1,0};
 const uint32_t i[]={0,1,2, 0,2,3};
 const auto a=build(v,4,i,6),b=build(v,4,i,6);
 assert(a.face_groups==b.face_groups);
 assert(a.face_groups.size()==2 && a.face_groups[0]==a.face_groups[1] && a.face_groups[0]>0);
}
static void angle_threshold(){
 constexpr double rad=3.14159265358979323846/180.0;
 const float v[]={0,0,0,1,0,0,0,1,0,0,float(-std::cos(30*rad)),float(std::sin(30*rad))};
 const uint32_t i[]={0,1,2,1,0,3};
 auto low=build(v,4,i,6,25),high=build(v,4,i,6,40);
 assert(low.face_groups[0]!=low.face_groups[1]);
 assert(high.face_groups[0]==high.face_groups[1]);
}
static void separate_and_nonmanifold(){
 const float v[]={0,0,0,1,0,0,0,1,0,10,0,0,11,0,0,10,1,0};
 const uint32_t i[]={0,1,2,3,4,5};
 const auto m=build(v,6,i,6,89);
 assert(m.face_groups[0]!=m.face_groups[1]);
 const float v2[]={0,0,0,1,0,0,0,1,0,0,-1,0,0,0,1};
 const uint32_t i2[]={0,1,2,1,0,3,0,1,4};
 const auto nm=build(v2,5,i2,9,89);
 assert(nm.face_groups[0]!=nm.face_groups[1] && nm.face_groups[1]!=nm.face_groups[2]);
}
static void cylinder_cap_and_side(){
 constexpr uint32_t N=16;
 constexpr double tau=6.28318530717958647692;
 std::vector<float> v={0,0,1};std::vector<uint32_t> idx;
 for(int z=0;z<2;++z)for(uint32_t k=0;k<N;++k){
  const double a=tau*k/N;
  v.push_back(float(std::cos(a)));v.push_back(float(std::sin(a)));v.push_back(z==0?1.f:0.f);
 }
 for(uint32_t k=0;k<N;++k){
  const uint32_t q=(k+1)%N,top=1+k,next=1+q,bot=1+N+k,botNext=1+N+q;
  idx.insert(idx.end(),{0,top,next,top,bot,botNext,top,botNext,next});
 }
 auto smooth=build(v.data(),uint32_t(v.size()/3),idx.data(),uint32_t(idx.size()),40);
 assert(smooth.face_groups.size()==N*3);
 const auto cap=smooth.face_groups[0],side=smooth.face_groups[1];
 assert(cap!=side);
 for(uint32_t k=0;k<N;++k){
  assert(smooth.face_groups[3*k]==cap);
  assert(smooth.face_groups[3*k+1]==side && smooth.face_groups[3*k+2]==side);
 }
 auto hard=build(v.data(),uint32_t(v.size()/3),idx.data(),uint32_t(idx.size()),10);
 assert(hard.face_groups[0]==hard.face_groups[3]);
 assert(hard.face_groups[1]!=hard.face_groups[4]);
}
int main(){coplanar();angle_threshold();separate_and_nonmanifold();cylinder_cap_and_side();
 std::puts("PASS RT_AA0C5 topology: coplanar, threshold, nonmanifold, disconnected, cylinder cap/side");}
