#pragma once
// RW RELAY /1: one closed, algorithmic material test coupon (millimetres).
// Preview and hardware diagnostics consume the same triangle order and charts.
// This is an engineering sample, not a CAD object/provider or a scene UID.
#include <array>
#include <vector>
#include <cmath>
#include <cstdint>
#include <stdexcept>
#include <algorithm>
namespace rw_relay {
constexpr double pi=3.14159265358979323846;
struct Profile { double r,z,lobe; };
struct Region { const char* role; uint32_t first_triangle,triangle_count; };
struct Model { std::vector<float> xyz,corner_uv_mm; std::vector<uint32_t> indices; std::vector<Region> regions; double chart_u_mm=0,chart_v_mm=0; float radius=0; };
constexpr uint32_t shape_id=6;
constexpr const char* identity="rw.preview.relay/1";
constexpr std::array<const char*,9> roles={"bottom","base-chamfer","concave-waist","convex-crown","rim-chamfer","top","bore-entry","bore","bore-exit"};
// Closed contour in (r,z), going outward along the bottom and inward along the top.
// Lobe amplitude fades to zero at the bore, preserving a cylindrical hole.
constexpr std::array<Profile,9> points={{{30,-55,0},{64,-55,5},{72,-47,7},{72,5,7},{78,42,7},{68,52,5},{30,52,0},{24,46,0},{24,-49,0}}};
constexpr std::array<uint32_t,9> intervals={{1,2,16,16,2,1,2,2,2}};
inline Profile profile(size_t patch,double t){
 const auto a=points.at(patch),b=points.at((patch+1)%points.size());
 const auto lerp=[&](double x,double y){return x+(y-x)*t;};
 Profile p{lerp(a.r,b.r),lerp(a.z,b.z),lerp(a.lobe,b.lobe)};
 if(patch==2||patch==3){
  const double wave=std::sin(pi*t),smooth=t*t*(3-2*t);
  p.r=a.r+(b.r-a.r)*smooth+(patch==2?-18.:12.)*wave*wave;
 }
 return p;
}
inline Model build(uint32_t density=1){
 if(density<1||density>3)throw std::runtime_error("RW_RELAY_DENSITY");
 const uint32_t sectors=48u*density;
 Model m;std::vector<Profile> rings;std::vector<double> v;
 // Chart uses a fixed physical reference circumference and meridional arc length.
 // It is intentionally not an isometric unwrap of a doubly curved surface.
 m.chart_u_mm=2*pi*72.;
 double length=0.;
 uint32_t ring=0;
 for(size_t p=0;p<roles.size();++p){
  const auto steps=intervals[p]*density;
  m.regions.push_back({roles[p],ring*sectors*2u,steps*sectors*2u});
  // Fixed integration grid is divisible by every admitted patch subdivision.
  // The chart is invariant at common vertices across all three densities.
  constexpr uint32_t segments=192;std::array<double,segments+1> arc{};
  auto prev=profile(p,0.);
  for(uint32_t k=1;k<=segments;++k){const auto q=profile(p,double(k)/segments);arc[k]=arc[k-1]+std::hypot(q.r-prev.r,q.z-prev.z);prev=q;}
  for(uint32_t j=0;j<steps;++j){
   const auto q=profile(p,double(j)/steps);
   v.push_back(length+arc[j*segments/steps]);rings.push_back(q);++ring;
  }
  length+=arc.back();
 }
 m.chart_v_mm=length;
 const auto ring_count=uint32_t(rings.size());
 m.xyz.reserve(size_t(ring_count)*sectors*3);m.indices.reserve(size_t(ring_count)*sectors*6);m.corner_uv_mm.reserve(size_t(ring_count)*sectors*12);
 for(const auto& q:rings)for(uint32_t s=0;s<sectors;++s){
  const double theta=2*pi*double(s)/sectors;
  const double r=q.r+q.lobe*std::cos(3*theta);
  m.xyz.insert(m.xyz.end(),{float(r*std::cos(theta)),float(r*std::sin(theta)),float(q.z)});
  m.radius=(std::max)(m.radius,float(std::hypot(r,q.z)));
 }
 // Welded geometry around both periodic directions; only per-corner charts split.
 for(uint32_t j=0;j<ring_count;++j)for(uint32_t s=0;s<sectors;++s){
  const uint32_t next=(j+1)%ring_count,ss=(s+1)%sectors;
  const uint32_t a=j*sectors+s,b=j*sectors+ss,c=next*sectors+s,d=next*sectors+ss;
  const float u0=float(m.chart_u_mm*s/sectors),u1=float(m.chart_u_mm*(s+1)/sectors);
  const float v0=float(v[j]),v1=float(next?v[next]:m.chart_v_mm);
  m.indices.insert(m.indices.end(),{a,b,c,b,d,c});
  m.corner_uv_mm.insert(m.corner_uv_mm.end(),{u0,v0,u1,v0,u0,v1,u1,v0,u1,v1,u0,v1});
 }
 return m;
}
}
