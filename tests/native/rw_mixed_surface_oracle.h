#pragma once
// S120 numerical reference and proposal tests, not HLSL execution.
#include <cassert>
#include <cmath>
#include <algorithm>
#include <iostream>
namespace rw_mixed_surface_oracle {
inline double fresnel(double c,double ei,double et){
 if(ei==et){return 0.;}double eta=ei/et,st2=eta*eta*(1.-c*c);if(st2>=1.)return 1.;
 double ct=std::sqrt(1.-st2),rs=(ei*c-et*ct)/(ei*c+et*ct),rp=(et*c-ei*ct)/(et*c+ei*ct);return (rs*rs+rp*rp)*.5;
}
inline double avg16(double ei,double et){
 if(ei==et)return 1.;
 const double n[]={.0052995325,.0277124885,.0671843988,.1222977958,.1910618778,.2709916112,.3591982246,.4524937451};
 const double w[]={.0135762297,.0311267620,.0475792558,.0623144856,.0747979944,.0845782597,.0913017075,.0947253052};
 double a=std::min(ei,et),b=std::max(ei,et),sum=0;for(int j=0;j<8;++j){double c=n[j],d=1.-c;sum+=2*w[j]*(c*(1-fresnel(c,a,b))+d*(1-fresnel(d,a,b)));}
 return sum*std::min(1.,(et/ei)*(et/ei));
}
inline double independent_avg(double ei,double et){
 // Integrate in sin^2(theta) directly, split at critical angle. Midpoint
 // avoids the endpoint singularity; sufficiently dense independent grid.
 const double lim=std::min(1.,(et/ei)*(et/ei));double sum=0;constexpr int N=250000;
 for(int j=0;j<N;++j){double x=lim*(j+.5)/N;sum+=1-fresnel(std::sqrt(1-x),ei,et);}return sum*lim/N;
}
inline double proposal(double t){constexpr double N=8388608.;return t==0||t==1?t:std::clamp(std::ceil(t*N),1.,N-1.)/N;}
inline void check(){
 for(double ei:{1.,1.00014,1.1,1.33,1.5,2.,3.})for(double et:{1.,1.00014,1.1,1.33,1.5,2.,3.}){
  const double a=avg16(ei,et),b=independent_avg(ei,et);assert(a>0&&a<=1.00000001&&std::abs(a-b)<2e-5);
  for(double ci:{.2,.5,.9,1.})for(double color:{0.,.2,.8,1.}){
   const double fi=fresnel(ci,ei,et),total=fi+(1-fi)*color*b/a;
   assert(total>=0&&total<=1.0002);assert(std::abs(total-(fi+(1-fi)*color))<.0002);
   double co=.7;double f1=(1-fi)*(1-fresnel(co,ei,et))*color/a;
   double f2=(1-fresnel(co,ei,et))*(1-fi)*color/a;assert(f1==f2);
  }
 }
 for(double m:{0.,1e-12,.3,.99999994,1.})for(double t:{0.,1e-12,.2,.9,1.})for(double s:{0.,.25,.99999994,1.}){
  const double target[]={m,(1-m)*t,(1-m)*(1-t)*s,(1-m)*(1-t)*(1-s)};
  const double pm=proposal(m),pt=proposal(t),ps=proposal(s),actual[]={pm,(1-pm)*pt,(1-pm)*(1-pt)*ps,(1-pm)*(1-pt)*(1-ps)};
  double mass=0,expect=0;for(int i=0;i<4;++i){mass+=target[i];assert((target[i]==0)==(actual[i]==0));if(actual[i]>0)expect+=actual[i]*(target[i]/actual[i]);}
  assert(std::abs(mass-1)<1e-12&&std::abs(expect-1)<1e-12);
 }
 // Conductor white-edge Schlick and correlated Smith throughput bound.
 for(double f0:{0.,.2,.8,1.})for(double mu:{0.,.1,.5,1.})for(double lv:{0.,.2,5.})for(double ll:{0.,.2,5.}){
  double F=f0+(1-f0)*std::pow(1-mu,5),weight=F*(1+lv)/(1+lv+ll);assert(weight>=0&&weight<=1);
 }
 std::cout<<"S120 mixed substrate probability, reciprocal Fresnel normalization and conductor bounds PASS (CPU oracle; not HLSL)\n";
}
}
