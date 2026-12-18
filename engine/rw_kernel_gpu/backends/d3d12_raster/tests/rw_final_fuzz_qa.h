#pragma once
#include <array>
#include <algorithm>
#include <cmath>
namespace rw_final_fuzz_qa {
constexpr double pi=3.14159265358979323846;
inline double node_scale(double r){const double k=1./r;const double g=(k+2.)/(2.*std::sqrt(pi))*std::exp(std::lgamma((k+3.)*.5)-std::lgamma((k+4.)*.5));return std::min(1.,1./(1.005*g));}
inline double scale(double r){const double x=24.*std::clamp(std::log(std::max(.005,r)/.005)/std::log(200.),0.,1.);const unsigned a=std::min(23u,unsigned(x));const double t=x-a;return (1.-t)*node_scale(.005*std::pow(200.,a/24.))+t*node_scale(.005*std::pow(200.,(a+1.)/24.));}
inline double brdf(double r,double s,double nv,double nl,double nh){r=std::clamp(r,.005,1.);return s*(2.+1./r)*std::pow(std::max(0.,1.-nh*nh),.5/r)/(8.*pi*(nv+nl-nv*nl));}
inline double moment(double r,double s,double nv,unsigned n=192u){double sum=0.;const double vx=std::sqrt(std::max(0.,1.-nv*nv));for(unsigned i=0;i<n;++i){const double nl=(i+.5)/n,lx=std::sqrt(1.-nl*nl);for(unsigned j=0;j<2u*n;++j){const double phi=pi*(j+.5)/n;const double nh=(nv+nl)/std::sqrt(std::max(1.e-20,2.*(1.+nv*nl+vx*lx*std::cos(phi))));sum+=brdf(r,s,nv,nl,nh)*nl;}}return sum*pi/(n*n);}
struct Grid{
 static constexpr unsigned n=96u;double r,s;std::array<double,n+1u> e{};
 explicit Grid(double rough,bool active=true):r(rough),s(scale(rough)){if(active)for(unsigned i=0;i<=n;++i){const double u=double(i)/n;e[i]=moment(r,s,u*u,128u);}}
 double upper(double mu)const{const double x=n*std::sqrt(std::clamp(mu,0.,1.));const unsigned i=std::min(n-1u,unsigned(x));return std::clamp(e[i]+(e[i+1u]-e[i])*(x-i)+.009,0.,1.);}
};
}
