#pragma once
// S119 independent CPU numerical oracle, NOT execution of the HLSL shader.
#include <cassert>
#include <complex>
#include <cmath>
#include <algorithm>
#include <iostream>
namespace rw_advanced_optics_oracle {
constexpr double pi=3.14159265358979323846;
inline double polar_matrix(double y0,double y2,double z,double m,double C,double S){
 const double a=(y0-y2)*C,b=(z*m-y0*y2/m)*S,c=(y0+y2)*C,d=(z*m+y0*y2/m)*S;
 return (a*a+b*b)/(c*c+d*d);
}
inline double matrix(double c,double n0,double nf,double n2,double d,double wave){
 const double t=n0*n0*(1-c*c),k0=n0*c,z=nf*nf-t,k2sq=n2*n2-t;
 if(k2sq<=0)return 1;
 const double k2=std::sqrt(k2sq),phase=2*pi*d/wave;
 double C=1,S=phase;
 if(z>1e-12){const double k=std::sqrt(z);C=std::cos(phase*k);S=std::sin(phase*k)/k;}
 else if(z<-1e-12){const double k=std::sqrt(-z);S=std::tanh(phase*k)/k;}
 return .5*(polar_matrix(k0,k2,z,1,C,S)+polar_matrix(k0/(n0*n0),k2/(n2*n2),z,1/(nf*nf),C,S));
}
// Independently evaluate complex Airy interface amplitudes, not transfer matrix.
inline double airy(double c,double n0,double nf,double n2,double d,double wave){
 using Z=std::complex<double>;const double t=n0*n0*(1-c*c),k0=n0*c;
 const Z kf=std::sqrt(Z(nf*nf-t)),k2=std::sqrt(Z(n2*n2-t));
 if(n2*n2<=t)return 1;
 const Z phase=std::exp(Z(0,4*pi*d/wave)*kf);
 auto r=[&](Z a,Z b,Z z){const Z r01=(a-b)/(a+b),r12=(b-z)/(b+z);return std::norm((r01+r12*phase)/(1.+r01*r12*phase));};
 return .5*(r(k0,kf,k2)+r(k0/(n0*n0),kf/(nf*nf),k2/(n2*n2)));
}
inline double hg_cos(double g,double u){const double a=2*u-1,denom=1+g*a;return (a+.5*g*(a*a+3)+g*g*a+.5*g*g*g*(a*a-1))/(denom*denom);}
inline void check(){
 // Normal incidence quarter-wave antireflection, no layer, TIR, film equal media.
 const double nf=std::sqrt(1.5),d=.5876/(4*nf);
 assert(matrix(1,1,nf,1.5,d,.5876)<1e-15);
 assert(std::abs(matrix(1,1,2,1.5,0,.5876)-.04)<1e-12);
 assert(matrix(.5,1.5,1.4,1,.5,.5876)==1);
 for(double n0:{1.,1.5,2.})for(double n2:{1.,1.5,2.5})for(double film:{1.,1.4,2.,3.})for(double angleCos:{.1,.3,.5,.7,.9,1.})for(double thickness:{.01,.18,.5,5.}){
  if(std::abs(film*film-n0*n0*(1-angleCos*angleCos))<1e-10)continue;
  const double a=matrix(angleCos,n0,film,n2,thickness,.4861),b=airy(angleCos,n0,film,n2,thickness,.4861);
  assert(std::isfinite(a)&&a>=0&&a<=1+1e-12&&std::abs(a-b)<1e-10);
 }
 // HG first moment = g. Independent integration of sampled cosine.
 for(double g:{-.95,-.5,-.00001,0.,.00001,.5,.95}){double mean=0;for(int i=0;i<100000;++i)mean+=hg_cos(g,(i+.5)/100000.);assert(std::abs(mean/100000.-g)<1e-5);}
 // OpenPBR absorption gray shift and uncollided survival. T=[.8,.9,1], S=[.1,.2,.3], depth=10 mm.
 const double a[3]{-std::log(.8)/10-.01,-std::log(.9)/10-.02,-.03};const double shift=-std::min({a[0],a[1],a[2],0.});
 assert(std::abs(shift-.03)<1e-12);for(int c=0;c<3;++c)assert(a[c]+shift>=0);
 assert(std::abs(std::exp(-(a[0]+shift+.01)*10)-.8*std::exp(-.3))<1e-12);
 // Exact RGB discrete sampling mass: reciprocal compensates all three bins.
 assert(2796203u*2+2796202u==8388608u);for(double n:{2796203.,2796202.})assert(std::abs((n/8388608.)*(8388608./n)-1)<1e-15);
 std::cout<<"S119 advanced optics numerical oracle PASS (Airy, Cauchy carrier, HG, Beer/gray shift, RGB mass; not HLSL)\n";
}
}
