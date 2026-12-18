#include "../rt6_mean_temporal_policy.h"
#include <cassert>
#include <cmath>
#include <iostream>
static float hybridWeight(float completedSpp){
 const float t=std::fmax(0.0f,std::fmin(1.0f,(completedSpp-32.0f)/96.0f));
 return t*t*(3.0f-2.0f*t);
}
int main(){
 assert(!rw_rt6_mean_temporal::mean_aov_view(0));
 assert(rw_rt6_mean_temporal::mean_aov_view(51));
 assert(rw_rt6_mean_temporal::must_restart_nrd(51,0));
 assert(!rw_rt6_mean_temporal::must_restart_nrd(51,128));
 assert(hybridWeight(1)==0.0f && hybridWeight(32)==0.0f);
 assert(hybridWeight(64)>0.0f && hybridWeight(64)<1.0f);
 assert(hybridWeight(128)==1.0f && hybridWeight(512)==1.0f);
 for(float n=1.0f;n<=512.0f;n+=1.0f){
   assert(hybridWeight(n)>=0.0f && hybridWeight(n)<=1.0f);
   if(n>1.0f)assert(hybridWeight(n)>=hybridWeight(n-1.0f));
 }
 std::cout<<"[PASS] RC88-S19 hybrid policy and monotonic blend\n";
}
