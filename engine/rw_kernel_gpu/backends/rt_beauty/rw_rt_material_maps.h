#pragma once
#include "../d3d12_raster/rw_raster_base_color_texture.h"
#include "../d3d12_raster/rw_material_chart.h"
#include <array>
#include <cmath>
namespace rw_rt_material_maps {
constexpr uint32_t image_limit=rw_material_resources::image_limit,descriptor_start=32u,descriptor_count=image_limit+2u,corner_srv=descriptor_start+1u+image_limit,rr_primary_uav=corner_srv+1u,rr_coat_uav=rr_primary_uav+1u,primary_emission_uav=rr_coat_uav+1u,dynamic_srv=primary_emission_uav+1u,property_index_srv=dynamic_srv+9u,heap_count=property_index_srv+1u;
static_assert(corner_srv==descriptor_start+1u+image_limit&&rr_primary_uav==corner_srv+1u&&rr_coat_uav==rr_primary_uav+1u&&primary_emission_uav==rr_coat_uav+1u&&dynamic_srv==primary_emission_uav+1u&&property_index_srv==dynamic_srv+9u&&heap_count==property_index_srv+1u);
constexpr uint32_t first_register=12u;
constexpr bool progressive_view(uint32_t view) noexcept {return view==0u||view==105u||view==106u||view==107u||view==158u;}
constexpr bool interactive_view(uint32_t view) noexcept {return view==0u||view==153u||view==154u||(view>=164u&&view<=170u);}
constexpr bool rr_view(uint32_t view) noexcept {return view>=175u&&view<=185u;}
constexpr bool rt_view(bool interactive,uint32_t view,bool rr=false) noexcept {
 return rr?interactive&&rr_view(view):interactive?interactive_view(view):progressive_view(view);
}
using Map=RwRasterMaterialMapV6;
// S165: only Progressive RAW FP32 (107), not any other raw/debug alias.
constexpr bool raw_coat_view(bool interactive,uint32_t view,bool rr=false) noexcept {
 return !interactive&&!rr&&view==107u;
}
// S168: production Interactive RELAX x AA only; archived tests and REBLUR/RR remain isolated.
constexpr bool relax_coat_view(bool interactive,uint32_t view,bool rr=false) noexcept {
 return !rr&&(interactive?(view==0u||view==153u||view==154u||view==164u||view==169u):view==158u);
}
// S169: production REBLUR selectors only. No RR, Spatial or archived A/B.
constexpr bool reblur_coat_view(bool interactive,uint32_t view,bool rr=false) noexcept {
 return !rr&&(interactive?(view>=165u&&view<=168u)||view==170u:view==105u);
}
constexpr bool nrd_coat_view(bool interactive,uint32_t view,bool rr=false) noexcept {
 return relax_coat_view(interactive,view,rr)||reblur_coat_view(interactive,view,rr);
}
// S170: only the actual RR route may consume Coat, including its debug views.
constexpr bool rr_coat_view(bool interactive,uint32_t view,bool rr) noexcept {
 return interactive&&rr&&rr_view(view);
}
// S171: standalone progressive spatial reconstruction, not a vendor/debug alias.
constexpr bool spatial_coat_view(bool interactive,uint32_t view,bool rr=false) noexcept {
 return !interactive&&!rr&&view==106u;
}
// Slots 3 and 5 admitted only for explicit FINAL, Progressive RAW/Spatial, curated NRD or RR.
struct Instance {Map slots[6];};
static_assert(sizeof(Map)==40&&sizeof(Instance)==240,"DXR material map structured stride");
inline Instance disabled(){Instance out{};for(auto& slot:out.slots)slot={UINT32_MAX,0.f,0u};return out;}
template<class Set> inline bool supported(const Set& s,uint32_t instances,bool finalReference=false){
 if(!rw_base_color::valid(s,instances))return false;
 if(!finalReference)for(uint32_t i=0;i<instances;++i){
  if(s.maps[i].slots[3].image_index!=RW_RASTER_BASE_COLOR_NONE)return false;
  if constexpr(sizeof(s.maps[i].slots)/sizeof(Map)==6)if(s.maps[i].slots[5].image_index!=RW_RASTER_BASE_COLOR_NONE)return false;
 }
 return true;
}
template<class Record> inline Instance project(const Record& src,bool finalReference=false){
 Instance out=disabled();for(uint32_t j=0;j<sizeof(src.slots)/sizeof(Map);++j){if((j==3||j==5)&&!finalReference)continue;const auto& m=src.slots[j];out.slots[j]=m;}return out;
}
// Object-space millimetres to normalized repeat coordinates. Same dominant
// geometric-face chart as raster; exact tie parity on curved charts is open.
inline std::array<float,2> uv(const std::array<float,3>& p,const std::array<float,3>& n,float repeat){
 const float x=std::abs(n[0]),y=std::abs(n[1]),z=std::abs(n[2]);
 return x>=y&&x>=z?std::array<float,2>{p[1]/repeat,-p[2]/repeat}:y>=z?std::array<float,2>{p[0]/repeat,-p[2]/repeat}:std::array<float,2>{p[0]/repeat,-p[1]/repeat};
}
}
