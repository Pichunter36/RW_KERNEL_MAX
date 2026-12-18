#include "../rw_rt_material_maps.h"
#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <iostream>
// Independent scalar reference of the bounded guide approximation. The
// reflectance-weighted alpha is the first moment of a two-point distribution,
// NOT the alpha of an equivalent physical GGX BRDF.
double guide(double nv, std::array<double,3> f0, double r, double c){
 if(c==0.)return r;
 const double g=std::pow(1.-nv,5.);
 const double fc=.04+.96*g;
 const double t=(1.-c*fc)*(1.-c*(.04+.96/21.));
 const double baseF=.2126*f0[0]+.7152*f0[1]+.0722*f0[2];
 const double base=t*(baseF+(1.-baseF)*g*(1.-.4*r*r));
 const double coat=c*fc;
 const double w=coat/std::max(1.e-8,base+coat);
 return std::sqrt((1.-w)*r*r+w*.18*.18);
}
int main(){
 using namespace rw_rt_material_maps;
 for(unsigned view=0;view<256;++view)for(bool interactive:{false,true})for(bool rr:{false,true}){
  const bool interactiveRelax=view==0||view==153||view==154||view==164||view==169;
  assert(relax_coat_view(interactive,view,rr)==(!rr&&(interactive?interactiveRelax:view==158)));
  assert(raw_coat_view(interactive,view,rr)==(!interactive&&!rr&&view==107));
 }
 for(double nv:{0.,.01,.1,.5,.9,1.})for(auto f0:{std::array<double,3>{.04,.04,.04},std::array<double,3>{0.,0.,0.},std::array<double,3>{.9,.1,.01},std::array<double,3>{1.,1.,1.}})for(double r:{.04,.1,.18,.35,.7,1.}){
  assert(guide(nv,f0,r,0.)==r);
  double prev=r;
  for(unsigned i=1;i<=100;++i){
   const double c=i/100.;const double q=guide(nv,f0,r,c);
   assert(std::isfinite(q));assert(q>=std::min(r,.18)-1e-12&&q<=std::max(r,.18)+1e-12);
   assert(std::abs(q-.18)<=std::abs(prev-.18)+1e-12);prev=q;
  }
 }
 const std::array<double,3> dielectric{.04,.04,.04};
 const auto g=guide(1.,dielectric,.7,1.);
 assert(g>.18&&g<.7);
 assert(guide(1.,{0.,0.,0.},.7,1.)==.18);
 assert(std::abs(guide(1.,dielectric,.7,1.e-8)-.7)<1.e-7);
 std::cout<<"[PASS] S167 selector isolation, zero-coat identity, bounded deterministic reflectance-weighted guide; vendor image quality OPEN\n";
}
