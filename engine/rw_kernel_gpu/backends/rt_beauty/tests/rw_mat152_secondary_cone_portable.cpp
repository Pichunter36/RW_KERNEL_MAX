// S152 portable reference: isotropic transported cone vs displaced-ray oracle.
// Does not compile or execute HLSL.
#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <iostream>
using V=std::array<double,3>; using U=std::array<double,2>;
static V add(V a,V b){return {a[0]+b[0],a[1]+b[1],a[2]+b[2]};}
static V mul(V a,double s){return {a[0]*s,a[1]*s,a[2]*s};}
static double dot(V a,V b){return a[0]*b[0]+a[1]*b[1]+a[2]*b[2];}
static V unit(V a){return mul(a,1/std::sqrt(dot(a,a)));}
static V cross(V a,V b){return {a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]};}
static V transform(V v,V scale){return {v[1]*scale[0],-v[0]*scale[1],v[2]*scale[2]};}
static U chart(V p,unsigned axis){return axis==0?U{p[1],-p[2]}:axis==1?U{p[0],-p[2]}:U{p[0],-p[1]};}
static U growCone(U c,double t){return {std::min(1e9,c[0]+std::max(0.0,t)*c[1]),c[1]};}
static U project(V step,V ray,V n,V scale,unsigned axis){auto x=transform(step,scale);auto d=transform(ray,scale);return chart(add(x,mul(d,-dot(n,x)/dot(n,d))),axis);}
static double sigma(U x,U y){double s=std::max({std::abs(x[0]),std::abs(x[1]),std::abs(y[0]),std::abs(y[1])});if(s==0)return 0;for(auto& v:x)v/=s;for(auto& v:y)v/=s;double a=x[0]*x[0]+x[1]*x[1],b=y[0]*y[0]+y[1]*y[1],c=x[0]*y[0]+x[1]*y[1];return s*std::sqrt(.5*(a+b+std::sqrt((a-b)*(a-b)+4*c*c)));}
static void check(V ray,V n,V scale,unsigned axis,U texels,double width){
 auto u=unit(cross(std::abs(ray[2])<.9?V{0,0,1}:V{0,1,0},ray));auto w=unit(cross(ray,u));
 auto x=project(mul(u,width),ray,n,scale,axis),y=project(mul(w,width),ray,n,scale,axis);
 for(int i=0;i<2;++i){x[i]*=texels[i];y[i]*=texels[i];}
 const double predicted=sigma(x,y);double oracle=0;
 // Independent ray/plane intersections on a displaced circular cross section.
 auto center=transform(mul(ray,7),scale),d=transform(ray,scale);
 for(int i=0;i<16384;++i){double a=i*6.283185307179586/16384;auto o=transform(mul(add(mul(u,std::cos(a)),mul(w,std::sin(a))),width),scale);auto p=add(o,mul(d,dot(n,add(center,mul(o,-1)))/dot(n,d)));auto q=chart(add(p,mul(center,-1)),axis);oracle=std::max(oracle,std::hypot(q[0]*texels[0],q[1]*texels[1]));}
 assert(std::abs(predicted-oracle)<=1e-6*std::max(1.0,predicted));
 double a=.43;U xx{},yy{};for(int i=0;i<2;++i){xx[i]=x[i]*std::cos(a)+y[i]*std::sin(a);yy[i]=-x[i]*std::sin(a)+y[i]*std::cos(a);}assert(std::abs(predicted-sigma(xx,yy))<1e-10*std::max(1.0,predicted));
}
int main(){
 auto perspective=growCone({0,.002},2);assert(std::abs(perspective[0]-.004)<1e-12);auto next=growCone(perspective,3);assert(std::abs(next[0]-.010)<1e-12);assert(std::abs(growCone(next,5)[0]-.020)<1e-12);
 U ortho{.005,0};assert(growCone(ortho,9999)==ortho);assert(growCone({1e9,2},99)[0]==1e9);
 for(auto ray:{V{0,0,1},unit(V{.1,.3,.8}),unit(V{.5,.3,.1})})for(auto scale:{V{1,1,1},V{-2,.5,3}})for(unsigned axis=0;axis<3;++axis){auto n=unit(V{.4,.5,.7});if(std::abs(dot(n,transform(ray,scale)))>1e-5)check(ray,n,scale,axis,{301/0.25,113/0.25},next[0]);}
 const double near=std::log2(std::max(1.0,perspective[0]*512/.128)),far=std::log2(std::max(1.0,next[0]*512/.128));assert(far>near);assert(std::abs(std::log2(next[0]*512/.256)-(far-1))<1e-12);
 std::cout<<"[PASS] S152 secondary cone propagation, independent circle-plane oracle, NPOT/mirror/rotation invariance, repeat/ortho/cap\n";
}
