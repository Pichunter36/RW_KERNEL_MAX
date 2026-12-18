#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <iostream>
using RGB=std::array<double,3>;
// Independent reference for the presentation-only diagnostic, before exposure.
RGB error(RGB physical,RGB reconstructed){
 double delta=0,reference=.01;
 for(size_t i=0;i<3;++i){delta=std::max(delta,std::abs(physical[i]-reconstructed[i]));reference=std::max(reference,physical[i]);}
 return {std::min(1.,10*delta/reference),std::min(1.,10*delta),0.};
}
int source(int p,int extent,int src){
 const int split=(extent+1)/2,q=p>=split?1:0,origin=q*split,size=q?extent-origin:split;
 return std::clamp(int((p-origin+.5)*src/std::max(1,size)),0,src-1);
}
int main(){
 assert((error({0.,.2,1.},{0.,.2,1.})==RGB{0,0,0}));
 auto d=error({.2,.4,1.},{.2,.4,.95});assert(std::abs(d[0]-.5)<1e-12&&std::abs(d[1]-.5)<1e-12);
 d=error({0.,0.,0.},{.0005,0.,0.});assert(std::abs(d[0]-.5)<1e-12&&std::abs(d[1]-.005)<1e-12);
 d=error({.1,.1,.1},{.2,.1,.1});assert(d[0]==1&&d[1]==1);
 // Same estimator: physical mean versus last-factor remodulated mean.
 const double l0=.8,l1=1.2,f0=.2,f1=.8;
 const double physical=(l0+l1)*.5, reconstructed=(l0/f0+l1/f1)*.5*f1;
 assert(physical==1.&&std::abs(reconstructed-2.2)<1e-12);assert(error({physical,0,0},{reconstructed,0,0})[0]==1);
 // identical taps in equal-size quadrants; odd sizes remain bounded.
 for(int extent:{1,2,3,16,19,1024})for(int src:{1,2,5,1023})for(int p=0;p<extent;++p){
  int q=source(p,extent,src);assert(q>=0&&q<src);
  if(extent%2==0&&p<extent/2)assert(q==source(p+extent/2,extent,src));
 }
 std::cout<<"[PASS] S166 same-frame RAW compare error scale / varying-factor counterexample / atlas coordinates\n";
}
