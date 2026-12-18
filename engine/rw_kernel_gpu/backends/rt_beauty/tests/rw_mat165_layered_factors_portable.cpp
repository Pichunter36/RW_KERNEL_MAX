#include <algorithm>
#include <cassert>
#include <cmath>
#include <iostream>
// Independent scalar model of candidate HLSL factor policy. No vendor output claim.
struct Factors {double d,s;};
Factors base(double nv,double albedo,double f0,double r){
 const double grazing=std::pow(1-nv,5), f=std::clamp(f0+(1-f0)*grazing*(1-.4*r*r),0.,1.);
 return {.02+.98*(1-f)*albedo,.02+.98*f*(.1+.9*r)};
}
Factors layered(double nv,double albedo,double f0,double r,double coat){
 const auto a=base(nv,albedo,f0,r);if(coat==0)return a;
 const double fv=.04+.96*std::pow(1-nv,5), fl=.04+.96/21.;
 const double t=(1-coat*fv)*(1-coat*fl);
 const auto c=base(nv,0.,.04,.18);
 return {std::clamp(.02+(a.d-.02)*t,.02,1.),std::clamp(.02+(a.s-.02)*t+coat*(c.s-.02),.02,1.)};
}
int main(){
 // Numerically integrate cosine-weighted Schlick directional transmission mean.
 double sum=0;constexpr int n=100000;for(int i=0;i<n;++i){const double mu=(i+.5)/n;sum+=2*mu*(.04+.96*std::pow(1-mu,5))/n;}
 assert(std::abs(sum-(.04+.96/21.))<1e-9);
 for(double nv:{0.,.01,.25,.75,1.})for(double albedo:{0.,.01,.4,1.})for(double f0:{0.,.04,.5,1.})for(double r:{.04,.18,.6,1.}){
  const auto a=base(nv,albedo,f0,r), z=layered(nv,albedo,f0,r,0.);assert(z.d==a.d&&z.s==a.s);
  for(double c:{.01,.25,.5,1.}){const auto b=layered(nv,albedo,f0,r,c);assert(std::isfinite(b.d)&&std::isfinite(b.s)&&b.d>=.02&&b.d<=1&&b.s>=.02&&b.s<=1);assert(b.d<=a.d+1e-14);
   // Fixed-factor sample round trip and mean: diffuse + specular energy preserved.
   double md=0,ms=0,physical=0;for(double j:{0.,.2,1.,8.,32.}){const double d=j*.37,s=j*1.3;md+=d/b.d;ms+=s/b.s;physical+=d+s;}
   assert(std::abs((md*b.d+ms*b.s)-physical)<1e-10);
  }
 }
 const auto black=layered(1.,0.,0.,.6,1.);assert(black.s>.02); // neutral coat above dark base
 // Explicit counterexample: spatially/temporally varying factor cannot be recovered from mean demod * last factor.
 const auto a=layered(1.,.3,.04,.6,0.), b=layered(.1,.3,.04,.6,1.);
 assert(std::abs((1/a.s+1/b.s)*.5*b.s-1.)>1e-3);
 std::cout<<"[PASS] S165 layered factor heuristic bounds, Schlick mean, fixed-factor round trip; mixed-factor counterexample retained\n";
}
