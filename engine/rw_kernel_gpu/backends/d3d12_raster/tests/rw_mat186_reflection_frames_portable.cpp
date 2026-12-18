#include "../rw_beauty_reflection_cache.h"
#include "../rw_authored_shading_frames.h"
#include <cassert>
#include <iostream>
namespace rf=rw_beauty_reflection_maps;
namespace sf=rw_authored_shading_frames;
int main(){
 static_assert(sizeof(rf::CornerV3)==76&&sizeof(rw_material_chart::CornerV2)==60);
 const float xyz[]={0,0,0,1000,0,0,0,1000,0,1000,1000,0};
 const uint32_t ix[]={0,1,2,1,3,2};
 const float uv[]={0,0,2,0,1,3,5,5,4,6,6,6};
 float normals[18]{},tangents[24]{};
 for(size_t i=0;i<6;++i){normals[3*i+2]=1;tangents[4*i]=1;tangents[4*i+3]=i<3?1.f:-1.f;}
 normals[1]=.6f;normals[2]=.8f;tangents[4]=0;tangents[5]=1;
 const sf::Input input{{uv,6,rw_authored_material_mesh::Units::Normalized,500},normals,tangents,6};
 const auto data=sf::build(xyz,4,ix,6,input);
 for(size_t i=0;i<6;++i){
  const auto& v=data.chart.raster.vertices[i];const auto& g=data.chart.gradients[i/3];
  const auto old=rw_material_chart::corner_v2(v.uv_metric,3u,v.material_frame,g.u_per_mm,g.v_per_mm);
  const auto legacy=rf::corner(old), authored=rf::corner(old,data.frames[i].tangent);
  assert(std::memcmp(&legacy.uv,&old,60)==0&&std::memcmp(&authored.uv,&old,60)==0);
  assert(legacy.authored_sign==0.f&&authored.authored_sign==tangents[i*4+3]);
  assert(std::memcmp(authored.shading_tangent,data.frames[i].tangent,12)==0);
  const float delta[]={1,2,3};assert(rw_material_chart::chart_delta(legacy.uv,delta)==rw_material_chart::chart_delta(authored.uv,delta));
 }
 const auto frame=sf::interpolate(data.frames.data(),{.2,.3,.5});
 const auto n=sf::vector(frame.normal),t=sf::vector(frame.tangent),b=sf::bitangent(frame);
 assert(std::abs(sf::dot(n,t))<1.e-6&&std::abs(sf::dot(n,b))<1.e-6);
 assert(t[1]>.2&&n[1]>.1); // not the first corner frame
 const auto mirror=sf::interpolate(data.frames.data()+3,{.2,.3,.5});
 assert(sf::dot(sf::cross(sf::vector(mirror.normal),sf::vector(mirror.tangent)),sf::bitangent(mirror))<-.99);
 const float uv0[]={0,0};float bad[]={1,0,0,0};bool rejected=false;
 try{rf::corner(rw_material_chart::corner_v2(uv0,2u,{}),bad);}catch(const std::runtime_error&){rejected=true;}
 assert(rejected);
 const auto limit=(rw_beauty_reflection_cache::max_retained_bytes-(2u*sizeof(RwRasterMaterialInstanceV8)))/sizeof(rf::CornerV3);
 assert(rw_beauty_reflection_cache::within_budget(limit,1)&&!rw_beauty_reflection_cache::within_budget(limit+1,1));
 std::cout<<"[PASS] S186 reflection V3, derivative byte parity, barycentric and mirrored frames, budget\n";
}
