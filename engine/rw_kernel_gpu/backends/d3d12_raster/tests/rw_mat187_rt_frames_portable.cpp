#include "../rw_authored_ray_corner.h"
#include "../rw_beauty_reflection_maps.h"
#include "../rw_authored_shading_frames.h"
#include "../rw_authored_raster_frames.h"
#include <cassert>
#include <cstring>
#include <iostream>
#include <limits>
namespace ray=rw_authored_ray_corner;
namespace sf=rw_authored_shading_frames;
int main(){
 static_assert(sizeof(ray::CornerV3)==76&&sizeof(rw_material_chart::CornerV2)==60);
 const float xyz[]={0,0,0,1000,0,0,0,1000,0,1000,1000,0};
 const uint32_t ix[]={0,1,2,1,3,2};const float uv[]={0,0,2,0,1,3,5,5,4,6,6,6};
 float n[18]{},t[24]{};
 for(size_t i=0;i<6;++i){n[i*3+2]=1;t[i*4]=1;t[i*4+3]=i<3?1.f:-1.f;}
 n[1]=.6f;n[2]=.8f;t[4]=0;t[5]=1;
 const sf::Input in{{uv,6,rw_authored_material_mesh::Units::Normalized,500},n,t,6};
 const auto data=sf::build(xyz,4,ix,6,in);
 for(size_t i=0;i<6;++i){
  const auto& v=data.chart.raster.vertices[i];const auto& g=data.chart.gradients[i/3];
  const auto old=rw_material_chart::corner_v2(v.uv_metric,3u,v.material_frame,g.u_per_mm,g.v_per_mm);
  const auto a=ray::corner(old,data.frames[i].tangent),b=rw_beauty_reflection_maps::corner(old,data.frames[i].tangent),legacy=ray::corner(old);
  assert(std::memcmp(&a,&b,sizeof(a))==0&&std::memcmp(&a.uv,&legacy.uv,sizeof(old))==0);
  assert(a.authored_sign==t[4*i+3]&&legacy.authored_sign==0.f);
  const float delta[]={1,2,3};assert(rw_material_chart::chart_delta(a.uv,delta)==rw_material_chart::chart_delta(legacy.uv,delta));
  const float replacement[]={0,1,0,t[4*i+3]};const auto changed=ray::corner(old,replacement);
  if(i!=1)assert(std::memcmp(&a,&changed,sizeof(a))!=0);
 }
 const auto f=sf::interpolate(data.frames.data(),{.2,.3,.5});assert(sf::vector(f.tangent)[1]>.2&&sf::vector(f.normal)[1]>.1);
 const auto mirror=sf::interpolate(data.frames.data()+3,{.2,.3,.5});assert(sf::dot(sf::cross(sf::vector(mirror.normal),sf::vector(mirror.tangent)),sf::bitangent(mirror))<-.99);
 const auto dummy=ray::corner(rw_material_chart::CornerV2{0.f,0.f,2u,{},{},{}});assert(dummy.authored_sign==0.f);
 bool rejected=false;float bad[]={1,0,0,1};try{ray::corner(dummy.uv,bad);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
 assert(rw_authored_raster_frames::admits(true,true)&&!rw_authored_raster_frames::admits(false,true));
 std::cout<<"[PASS] S187 shared ray carrier / byte identity / signed frame / FINAL admission\n";
}
