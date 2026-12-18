#include "../rt6_analytic_cylinder_probe.h"
#include <vector>
#include <cassert>
#include <cmath>
#include <cstdio>
#include <cstdint>
static constexpr double pi=3.14159265358979323846;
int main(){
  for(unsigned n:{3u,8u,32u,64u,128u,256u}){
    std::vector<float> verts;
    std::vector<uint32_t> idx;
    constexpr float R=10.0f,cx=3.0f,cy=-5.0f;
    for(float z:{-6.f,6.f})for(unsigned i=0;i<n;++i){
      const double a=2.*pi*i/n;
      verts.push_back(cx+float(R*cos(a)));
      verts.push_back(cy+float(R*sin(a)));
      verts.push_back(z);
    }
    verts.insert(verts.end(),{cx,cy,-6.f,cx,cy,6.f});
    for(unsigned i=0;i<n;++i){
      unsigned j=(i+1)%n;
      for(unsigned k:{i,j,n+j})idx.push_back(k);
      for(unsigned k:{i,n+j,n+i})idx.push_back(k);
      for(unsigned k:{2*n,j,i})idx.push_back(k);
      for(unsigned k:{2*n+1,n+i,n+j})idx.push_back(k);
    }
    auto c=rw_rt6_analytic_cylinder::detect(verts.data(),uint32_t(verts.size()/3),idx.data(),uint32_t(idx.size()));
    assert(c.valid);
    assert(fabs(c.radius-R)<0.0001f);
    assert(fabs(c.cx-cx)<0.001f && fabs(c.cy-cy)<0.001f);
    // At the middle of one side, the true ideal cylinder lies in front
    // of the inscribed polygon by R*(1-cos(pi/N)).
    double tIdeal=20.0;
    double tPolygon=20.0+R*(1.0-cos(pi/n));
    assert(tPolygon>=tIdeal);
    assert(tPolygon-tIdeal < (n==3?5.1:1.0));
    if(n==32)assert(tPolygon-tIdeal>0.04 && tPolygon-tIdeal<0.05);
    if(n==128)assert(tPolygon-tIdeal>0.002 && tPolygon-tIdeal<0.004);
    // Mirror the shader quadratic with an off-axis primary ray aimed at the
    // midpoint of one polygonal side. Unnormalized object-space direction
    // keeps t in ray-parametric units.
    const double theta=pi/double(n),ux=cos(theta),uy=sin(theta);
    const double ox=cx+(R+20.0)*ux,oy=cy+(R+20.0)*uy;
    const double dx=-ux,dy=-uy;
    const double A=dx*dx+dy*dy;
    const double B=(ox-cx)*dx+(oy-cy)*dy;
    const double C=(ox-cx)*(ox-cx)+(oy-cy)*(oy-cy)-double(c.radius)*double(c.radius);
    const double discriminant=B*B-A*C;
    assert(discriminant>0.0);
    const double computed=(-B-sqrt(discriminant))/A;
    assert(fabs(computed-tIdeal)<0.0001);
    assert(computed<=tPolygon+0.0001);
    // Pack/unpack with the exact on-wire float bit carrier.
    const uint32_t packed=rw_rt6_analytic_cylinder::bits(c.radius);
    float decoded=0; std::memcpy(&decoded,&packed,sizeof(decoded));
    assert(fabs(decoded-R)<0.0001f);
  }
  printf("[PASS] S19F cylinder radius and analytic-depth physical invariant / 3..256 segments\n");
}
