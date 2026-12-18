// Independent finite-difference oracle for the S148 shader math. No DXIL/RTX claim.
#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <iostream>
using V=std::array<double,3>;
using U=std::array<double,2>;
static V add(V a,V b){return {a[0]+b[0],a[1]+b[1],a[2]+b[2]};}
static V mul(V a,double s){return {a[0]*s,a[1]*s,a[2]*s};}
static double dot(V a,V b){return a[0]*b[0]+a[1]*b[1]+a[2]*b[2];}
static V unit(V a){return mul(a,1.0/std::sqrt(dot(a,a)));}
// A non-uniform, mirrored, rotated object-to-world inverse linear transform.
// No translation in differentials. Local hit-plane origin chosen separately.
static V transform(V a,V scale){return {a[1]*scale[0],-a[0]*scale[1],a[2]*scale[2]};}
static U chart(V p,V n){const double x=std::abs(n[0]),y=std::abs(n[1]),z=std::abs(n[2]);return x>=y&&x>=z?U{p[1],-p[2]}:y>=z?U{p[0],-p[2]}:U{p[0],-p[1]};}
struct Footprint{U dx{},dy{};bool coarse=false;};
static Footprint footprint(V f,V r,V u,V ray,V n,V scale,double t,double w,double h,bool ortho,unsigned depth){
 if(depth!=0)return {};
 const V d=transform(ray,scale);const double denom=dot(n,d);
 if(std::abs(denom)<=1e-5*std::sqrt(dot(d,d)))return {{},{},true};
 const double k=ortho?1.0:t*dot(ray,f)/dot(f,f);
 const auto project=[&](V step){const V a=transform(step,scale);return chart(add(a,mul(d,-dot(n,a)/denom)),n);};
 return {project(mul(r,2*k/w)),project(mul(u,-2*k/h)),false};
}
static double lod(Footprint f,double w,double h,double repeat,unsigned levels){
 const double last=static_cast<double>(std::max(1u,levels)-1u);
 if(f.coarse)return last;
 const auto norm=[&](U a){return std::hypot(a[0]*w/repeat,a[1]*h/repeat);};
 return std::clamp(std::log2(std::max(1.0,std::max(norm(f.dx),norm(f.dy)))),0.0,last);
}
static void checkOracle(bool ortho,V scale,V n,double px,double py){
 const V f{0,0,1},r{0.8,0,0},u{0,0.6,0};const double w=803,h=607,t=1234;
 const auto direction=[&](double x,double y){return ortho?f:unit(add(f,add(mul(r,x),mul(u,y))));};
 const auto origin=[&](double x,double y){return ortho?add(mul(r,x),mul(u,y)):V{};};
 const V ray=direction(px,py);
 const V planePoint=transform(add(origin(px,py),mul(ray,t)),scale);
 // Intersect actual neighboring camera rays with the same local triangle plane.
 const auto hit=[&](double x,double y){const V o=transform(origin(x,y),scale),d=transform(direction(x,y),scale);const double s=dot(n,add(planePoint,mul(o,-1)))/dot(n,d);return chart(add(o,mul(d,s)),n);};
 const double e=0.001;
 const U xp=hit(px+2*e/w,py),xm=hit(px-2*e/w,py),yp=hit(px,py-2*e/h),ym=hit(px,py+2*e/h);
 const auto a=footprint(f,r,u,ray,n,scale,t,w,h,ortho,0);assert(!a.coarse);
 for(unsigned i=0;i<2;++i){assert(std::abs(a.dx[i]-(xp[i]-xm[i])/(2*e))<1e-6);assert(std::abs(a.dy[i]-(yp[i]-ym[i])/(2*e))<1e-6);}
}
int main(){
 for(bool ortho:{false,true})for(V scale:{V{1,1,1},V{-0.5,2,3}})for(V n:{V{0,0,1},unit(V{0.9,0.3,0.7}),unit(V{0.2,0.9,0.7}),unit(V{1,1,1})})checkOracle(ortho,scale,n,0.21,-0.37);
 const V f{0,0,1},r{1,0,0},u{0,1,0},s{1,1,1},n{0,0,1};
 const auto near=footprint(f,r,u,f,n,s,500,1000,1000,false,0),far=footprint(f,r,u,f,n,s,1000,1000,1000,false,0);
 assert(std::abs(lod(near,512,512,128,10)-2)<1e-12);
 assert(std::abs(lod(far,512,512,128,10)-3)<1e-12);
 assert(std::abs(lod(far,512,512,256,10)-2)<1e-12);
 const auto high=footprint(f,r,u,f,n,s,1000,2000,2000,false,0);assert(std::abs(lod(high,512,512,128,10)-2)<1e-12);
 const auto orthoNear=footprint(f,mul(r,500),mul(u,500),f,n,s,1,1000,1000,true,0),orthoFar=footprint(f,mul(r,500),mul(u,500),f,n,s,9999,1000,1000,true,0);assert(orthoNear.dx==orthoFar.dx&&orthoNear.dy==orthoFar.dy);
 assert(lod(far,301,113,1,3)==2);assert(lod(far,301,113,1,1)==0);assert(lod(near,301,113,10000,9)==0);
 const auto grazing=footprint(f,r,u,f,V{1,0,0},s,1000,1000,1000,false,0);assert(grazing.coarse&&lod(grazing,512,512,128,10)==9);
 const auto secondary=footprint(f,r,u,f,n,s,1000,1000,1000,false,1);assert(!secondary.coarse&&lod(secondary,512,512,128,10)==0);
 std::cout<<"[PASS] S148 primary camera differentials vs independent ray/plane oracle; mip distance/extent/repeat/NPOT/clamp/grazing/secondary\n";
}
