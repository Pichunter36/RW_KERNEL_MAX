#pragma once
// S121 CPU numerical oracle; no shader or hardware execution.
#include "rw_mixed_surface_oracle.h"
namespace rw_surface_layer_oracle {
constexpr double pi=3.14159265358979323846;
inline double f82(double f0,double tint,double w,double mu){const double r=1./7.;const auto f=[&](double x){return f0+(1-f0)*std::pow(1-x,5);};return w*std::clamp(f(mu)-mu*std::pow(1-mu,6)/(r*std::pow(1-r,6))*f(r)*(1-tint),0.,1.);}
inline double deficit(double c){const double s=std::sqrt(std::max(0.,1-c*c));const double G=s*(std::acos(c)-s*c)+2./3.*(s*c*(1+s+s*s)/(1+s)-s);return std::max(0.,.5-2./(3*pi)-G/pi);}
inline double eon(double color,double rough,double nv,double nl,double vl){const double c1=.5-2./(3*pi),c2=2./3.-28./(15*pi),A=1/(1+c1*rough),d=A*rough*(c1-c2);double st=vl-nv*nl;if(st>0)st/=std::max(nv,nl);return color*A*(1+rough*st)+color*color*(1-d)/(1-color*d)*A*rough*deficit(nv)*deficit(nl)/(c1-c2);}
inline void check(){using namespace rw_mixed_surface_oracle;
 for(double f0:{0.,.2,.8,1.})for(double tint:{0.,.25,.75,1.})for(double w:{0.,.4,1.}){
  assert(std::abs(f82(f0,tint,w,0)-w)<1e-12);assert(std::abs(f82(f0,tint,w,1)-w*f0)<1e-12);
  assert(std::abs(f82(f0,tint,w,1./7.)-w*tint*(f0+(1-f0)*std::pow(6./7.,5)))<1e-12);
  for(int j=0;j<=100;++j){double f=f82(f0,tint,w,j/100.);assert(f>=0&&f<=w);}
 }
 // Integrate pi*BRDF over an independent equal projected solid angle grid.
 for(double nv:{.1,.25,.6,1.})for(double rough:{0.,.25,1.})for(double color:{.2,1.}){
  double sum=0;constexpr int N=240,P=480;
  for(int i=0;i<N;++i){const double nl=std::sqrt((i+.5)/N);for(int j=0;j<P;++j){const double vl=nv*nl+std::sqrt(1-nv*nv)*std::sqrt(1-nl*nl)*std::cos(2*pi*(j+.5)/P);const double f=eon(color,rough,nv,nl,vl);assert(f>=0);assert(std::abs(f-eon(color,rough,nl,nv,vl))<1e-12);sum+=f;}}
  const double energy=sum/(N*P);assert(energy<=1.002);if(color==1)assert(std::abs(energy-1)<.002);if(rough==0)assert(std::abs(energy-color)<1e-10);
 }
 // Clear nonabsorbing layer over Lambertian base, exact internal geometric series.
 for(double eta:{1.,1.2,1.5,2.,3.}){const double out=avg16(eta,1),ind=independent_avg(eta,1),in=avg16(1,eta);assert(std::abs(out-ind)<2e-5);
  for(double rho:{0.,.2,.8,1.}){double a=rho*out/(1-rho*(1-out)),series=0,term=rho*ind;for(int j=0;j<1000;++j){series+=term;term*=rho*(1-ind);}assert(std::abs(a-series)<.0002&&a>=0&&a<=1.00001);
   for(double ci:{.2,.8,1.}){const double fi=fresnel(ci,1,eta),energy=fi+(1-fi)*a*independent_avg(1,eta)/in;assert(energy<=1.0002);if(rho==1)assert(std::abs(energy-1)<.0002);}
  }
 }
 std::cout<<"S121 F82 endpoints, EON reciprocal white furnace and bounded smooth coat series PASS (CPU oracle; not HLSL)\n";
}
}
