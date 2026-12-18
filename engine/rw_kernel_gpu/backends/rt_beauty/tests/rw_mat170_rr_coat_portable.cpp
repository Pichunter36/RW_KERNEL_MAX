#include "../rw_rt_material_maps.h"
#include "../rt_rr_guide_binding.h"
#include "../rt_interactive_modes_policy.h"
#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <iostream>
// Independent scalar check of the guide blend (not NVIDIA neural reconstruction).
struct Guide {double diffuse,spec,rough;};
static Guide blend(double diffuse,double baseSpec,double coatSpec,double rough,double coat,double nv,double coatRough=.18,double f0=.04){
 if(coat==0.||f0==0.)return {diffuse,baseSpec,rough};
 const double fv=f0+(1.-f0)*std::pow(1.-nv,5.);
 const double a=(1.-coat*fv)*(1.-coat*(f0+(1.-f0)/21.));
 const double b=a*baseSpec,c=coat*coatSpec;
 return {std::clamp(a*diffuse,0.,1.),std::clamp(b+c,0.,1.),
 std::sqrt(rough*rough+(coatRough*coatRough-rough*rough)*std::clamp(c/std::max(1.e-8,b+c),0.,1.))};
}
int main(){
 using namespace rw_rt_material_maps;
 using namespace rw_rr_guide_binding;
 static_assert(rr_coat_uav==147&&primary_emission_uav==148&&dynamic_srv==149&&property_index_srv==158&&heap_count==159&&kPrimaryCoatSrv==8&&kInputTextures==8&&kSrvCount==9);
 for(unsigned v=0;v<256;++v)for(bool i:{false,true})for(bool rr:{false,true}){
  const bool expected=i&&rr&&v>=175&&v<=185;
  assert(rr_coat_view(i,v,rr)==expected);
  if(expected)assert(rt_view(i,v,rr)&&!nrd_coat_view(i,v,rr)&&rw_rt_modes::canonical_view(v)==175);
 }
 RwRasterMaterialInstanceV6 m{};for(auto& s:m.slots)s.image_index=RW_RASTER_BASE_COLOR_NONE;
 m.slots[0].image_index=0;m.slots[3].image_index=0;m.slots[3].repeat_mm=125.f;
 assert(project(m,rr_coat_view(true,175,true)).slots[3].image_index==0);
 assert(project(m,rr_coat_view(true,175,false)).slots[3].image_index==RW_RASTER_BASE_COLOR_NONE);
 // Independent cosine-weighted hemisphere quadrature of Schlick attenuation.
 double integral=0.;constexpr int steps=10000;
 for(int i=0;i<steps;++i){const double mu=(i+.5)/steps;integral+=2.*mu*(.04+.96*std::pow(1.-mu,5.))/steps;}
 assert(std::abs(integral-(.04+.96/21.))<1.e-8);
 for(double d:{0.,.5,1.})for(double b:{0.,.04,.5,1.})for(double rough:{.04,.18,.7,1.})for(double nv:{0.,.1,.5,1.}){
  const auto zero=blend(d,b,.04,rough,0.,nv);
  assert(zero.diffuse==d&&zero.spec==b&&zero.rough==rough);
  for(double c:{.1,.5,1.}){
   const auto g=blend(d,b,.04,rough,c,nv);
   assert(std::isfinite(g.rough)&&g.rough>=std::min(.18,rough)-1.e-9&&g.rough<=std::max(.18,rough)+1.e-9);
   assert(g.diffuse>=0.&&g.diffuse<=d&&g.spec>=0.&&g.spec<=1.);
   if(b==0.)assert(std::abs(g.rough-.18)<1.e-9);
  }
 }
 for(double eta:{1.,1.3,1.6,2.,3.})for(double rough:{.04,.18,.55,1.}){
  const double f0=std::pow((eta-1.)/(eta+1.),2.);
  const auto g=blend(.7,.3,f0,.4,.8,.5,rough,f0);
  assert(std::isfinite(g.rough)&&g.rough>=std::min(.4,rough)-1.e-9&&g.rough<=std::max(.4,rough)+1.e-9);
  if(eta==1.)assert(g.diffuse==.7&&g.spec==.3&&g.rough==.4);
  else assert(g.diffuse<.7);
 }
 // Independent scalar oracle for the S150 opaque approximation (not shader execution).
 const auto schlick=[](double f,double mu){return f+(1.-f)*std::pow(1.-mu,5.);};
 const auto edge_tint=[&](double base,double tint,double weight,double mu){const double edge=1./7.;const double k=mu*std::pow(1.-mu,6.)/(edge*std::pow(1.-edge,6.));return weight*std::clamp(schlick(base,mu)-k*(1.-tint)*schlick(base,edge),0.,1.);};
 for(double base:{0.,.04,.5,1.})for(double tint:{0.,.2,1.})for(double weight:{0.,.5,1.}){
  assert(std::abs(edge_tint(base,tint,weight,1.)-weight*base)<1.e-12);
  assert(std::abs(edge_tint(base,tint,weight,1./7.)-weight*tint*schlick(base,1./7.))<1.e-12);
  for(int j=0;j<=100;++j){const double v=edge_tint(base,tint,weight,j/100.);assert(std::isfinite(v)&&v>=0.&&v<=weight);if(tint==1.)assert(std::abs(v-weight*schlick(base,j/100.))<1.e-12);}
 }
 const auto oren=[](double sigma,double nv,double nl,double az){const double s=sigma*sigma;return 1.-.5*s/(s+.33)+.45*s/(s+.09)*std::max(0.,az)/std::max(1.e-5,std::max(nv,nl));};
 for(double sigma:{0.,.5,1.})for(double nv:{0.,.01,.5,1.})for(double nl:{0.,.01,.5,1.}){
  const double az=std::sqrt((1.-nv*nv)*(1.-nl*nl));assert(std::isfinite(oren(sigma,nv,nl,az)));assert(oren(sigma,nv,nl,az)==oren(sigma,nl,nv,az));if(sigma==0.)assert(oren(sigma,nv,nl,az)==1.);
 }
 std::cout<<"[PASS] S150 independent F82 endpoints / weight bounds / reciprocal diffuse oracle\n";
 std::cout<<"[PASS] S170 RR coat selectors / descriptors / immutable projection / bounded layered guide blend\n";
}
