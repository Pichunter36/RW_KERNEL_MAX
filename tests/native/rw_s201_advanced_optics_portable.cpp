// Actual shared HLSL scalar functions vs independent FP64 complex Airy / HG / Beer.
#include "../../engine/rw_kernel_gpu/backends/shared/rw_advanced_optics_core.hlsli"
#include "rw_advanced_optics_oracle.h"
#include <limits>
#include <cstdlib>
#include <iomanip>
int main(){
 using namespace rw_advanced_optics_oracle;
 double maxFilm=0,maxFilmRegular=0,maxHg=0,maxMoment=0,maxFlight=0;unsigned films=0,hgs=0,flights=0;
 auto filmCase=[&](float c,float ei,float et,float ef,float d,float wave){
  const double ref=airy(c,ei,ef,et,d,wave);if(!std::isfinite(ref))return; // exact critical Airy amplitude can be 0/0
  const float actual=rwAdvFilm(c,ei,et,ef,d,wave);
  assert(std::isfinite(actual)&&actual>=0&&actual<=1);
  maxFilm=std::max(maxFilm,std::abs(double(actual)-ref));++films;
  const double substrateK2=double(et)*et-double(ei)*ei*(1.0-double(c)*c);
  const bool nearCritical=std::abs(substrateK2)<1e-4;
  if(!nearCritical)maxFilmRegular=std::max(maxFilmRegular,std::abs(double(actual)-ref));
  if(std::abs(double(actual)-ref)>=(nearCritical?0.003:0.00015)){std::cerr<<std::setprecision(12)<<c<<" "<<ei<<" "<<et<<" "<<ef<<" "<<d<<" "<<wave<<" actual="<<actual<<" ref="<<ref<<"\n";std::abort();}
 };
 for(float ei:{1.f,1.001f,1.3f,1.5f,2.f,3.f})for(float et:{1.f,1.0001f,1.5f,2.4f,3.f})for(float ef:{1.f,1.001f,1.2f,1.4f,2.f,3.f})for(float d:{0.f,.001f,.1f,.5f,2.f,5.f})for(float wave:{.4861f,.5876f,.6563f}){
  for(int j=1;j<=100;++j)filmCase(float(j)/100.f,ei,et,ef,d,wave);
  if(ei>ef){const float critical=float(std::sqrt(1.0-double(ef)*ef/(double(ei)*ei)));
   float c=critical;for(int j=0;j<12;++j)c=std::nextafter(c,0.f);
   for(int j=0;j<25;++j){filmCase(c,ei,et,ef,d,wave);c=std::nextafter(c,1.f);}
  }
 }
 assert(rwAdvFilm(1.f,1.f,1.5f,1.3f,0.f,.5876f)==rwDielInterface(1.f,1.f,1.5f).reflectance);
 assert(rwAdvFilm(1.f,1.f,1.5f,std::sqrt(1.5f),.5876f/(4.f*std::sqrt(1.5f)),.5876f)<1e-12f);
 for(float g:{-.95f,-.8f,-.5f,-.01f,-.00001f,0.f,.00001f,.01f,.5f,.8f,.95f}){
  double mean=0,second=0;float previous=-1;
  for(int i=0;i<100000;++i){const float u=(float(i)+.5f)/100000.f;
   const float actual=rwAdvHGCos(g,u);const double ref=hg_cos(g,u);
   assert(std::isfinite(actual)&&actual>=-1&&actual<=1&&actual>=previous-2e-6f);previous=actual;
   maxHg=std::max(maxHg,std::abs(double(actual)-ref));assert(std::abs(double(actual)-ref)<5e-6);++hgs;mean+=actual;second+=double(actual)*actual;
  }
  mean/=100000.;second/=100000.;maxMoment=std::max(maxMoment,std::abs(mean-g));assert(std::abs(mean-g)<2e-5);assert(std::abs(second-(1+2*double(g)*g)/3)<3e-5);
  assert(rwAdvHGCos(g,0)==-1&&rwAdvHGCos(g,1)==1);
 }
 for(float rate:{.000001f,.001f,.1f,1.f,10.f,1000.f})for(unsigned j:{0u,1u,2u,127u,32767u,4194303u,8388606u,8388607u}){
  const float u=(float(j)+.5f)/8388608.f;const double ref=-std::log(double(u))/rate;const float actual=rwAdvFreeFlight(rate,u);
  assert(std::isfinite(actual)&&actual>0);maxFlight=std::max(maxFlight,std::abs(actual-ref)/ref);assert(std::abs(actual-ref)/ref<2e-6);++flights;
 }
 assert(rwAdvFreeFlight(0,.5f)>1e30f);assert(rwAdvFreeFlight(1,.5f/8388608.f)>16.f);
 for(float a:{0.f,1e-5f,.1f,1.f,100.f})for(float l:{0.f,.001f,1.f,10.f,1000.f,1e30f}){
  const float v=rwAdvVolumeAttenuation(a,l);const double ref=std::exp(-double(a)*l);assert(std::isfinite(v)&&std::abs(v-ref)<2e-7);
  const float segment=rwAdvVolumeAttenuation(a,l*.5f);assert(std::abs(v-segment*segment)<3e-7f);
 }
 assert(rwAdvVolumeAttenuation(0,std::numeric_limits<float>::infinity())==1);
 std::cout<<std::setprecision(10)<<"S201 actual advanced scalar core PASS film="<<films<<" max_abs="<<maxFilm<<" regular_max_abs="<<maxFilmRegular<<" HG="<<hgs<<" max_abs="<<maxHg<<" mean_error="<<maxMoment<<" free_flight="<<flights<<" max_rel="<<maxFlight<<" attenuation=30\n";
}
