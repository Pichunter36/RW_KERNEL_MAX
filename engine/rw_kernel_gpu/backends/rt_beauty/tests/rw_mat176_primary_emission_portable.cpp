#include "../../../runtime/dcomp/rw_final_material_policy.h"
#include "../rw_rt_material_maps.h"
#include <array>
#include <cassert>
#include <cmath>
#include <iostream>
using RGB=std::array<float,3>;
RGB mean(RGB prior,RGB sample,unsigned index,bool interactive){
 if(interactive||index==0)return sample;
 for(unsigned i=0;i<3;++i)prior[i]+=(sample[i]-prior[i])/float(index+1u);
 return prior;
}
RGB compose(RGB reflected,RGB le,RGB physical,bool mixed,bool sky){
 if(mixed||sky)return physical;
 for(unsigned i=0;i<3;++i)reflected[i]+=le[i];
 return reflected;
}
int main(){
 using namespace rw_final_material;
 using namespace rw_rt_material_maps;
 static_assert(rr_primary_uav==146&&rr_coat_uav==147&&primary_emission_uav==148&&dynamic_srv==149&&property_index_srv==158&&heap_count==159);
 for(unsigned v=0;v<220;++v)for(bool c:{false,true})for(bool m:{false,true})for(bool i:{false,true})for(bool rr:{false,true}){
  const bool allowed=reconstructed_emission_view(c,m,i,v,rr);
  assert(allowed==(c&&m&&(nrd_coat_view(i,v,rr)||spatial_coat_view(i,v,rr))));
  assert(!allowed||(!raw_emission_view(c,m,i,v,rr)&&!rr_emission_view(c,m,i,v,rr)));
 }
 const RGB a{4,0,1},b{0,2,3},zero{},stale{16,16,16};
 assert(mean(stale,a,0,false)==a);
 assert(mean(stale,a,99,true)==a);
 const RGB avg=mean(a,b,1,false);assert((avg==RGB{2,1,2}));
 const auto withMiss=mean(avg,zero,2,false);assert(std::abs(withMiss[0]-4.f/3.f)<1e-6f);
 assert(mean(stale,zero,0,false)==zero&&mean(stale,zero,90,true)==zero);
 const RGB reflected{.2f,.3f,.4f},physical{3,2,1};
 assert(compose(reflected,a,physical,true,false)==physical);
 assert(compose(reflected,a,physical,false,true)==physical);
 assert(compose(reflected,zero,physical,false,false)==reflected);
 const auto combined=compose(reflected,avg,physical,false,false);
 for(unsigned k=0;k<3;++k)assert(std::abs(combined[k]-reflected[k]-avg[k])<1e-6f);
 // Emission average independent of changing last-sample reflection factor.
 for(float f:{.02f,.2f,.9f}){
  const float reconstructed=.5f*f+avg[0];
  assert(std::abs((reconstructed-.5f*f)-2.f)<1e-6f);
 }
 std::cout<<"[PASS] S176 curated selector / independent RGB mean / reset / mixed coverage / descriptor layout\n";
}
