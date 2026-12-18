#include "../rw_rt_material_maps.h"
#include "../../d3d12_raster/rw_raster_autosmooth.h"
#include <cassert>
#include <vector>
int main(){
 using namespace rw_rt_material_maps;
 static_assert(raw_coat_view(false,107));
 for(uint32_t view=0;view<200;++view){assert(raw_coat_view(false,view)==(view==107));assert(!raw_coat_view(true,view));assert(!raw_coat_view(false,view,true));}
 static_assert(progressive_view(0)&&progressive_view(105)&&progressive_view(106)&&progressive_view(107)&&progressive_view(158));
 static_assert(!progressive_view(3)&&!progressive_view(164)&&!progressive_view(175));
 static_assert(interactive_view(0)&&interactive_view(153)&&interactive_view(154)&&interactive_view(164)&&interactive_view(165)&&interactive_view(166)&&interactive_view(167)&&interactive_view(168)&&interactive_view(169)&&interactive_view(170));
 static_assert(!interactive_view(105)&&!interactive_view(155)&&!interactive_view(156)&&!interactive_view(171)&&!interactive_view(173)&&!interactive_view(175)&&!interactive_view(185));
 static_assert(rt_view(true,169)&&!rt_view(false,169)&&rt_view(false,158)&&!rt_view(true,158));
 static_assert(descriptor_start+descriptor_count==rr_primary_uav&&rr_primary_uav+1==rr_coat_uav&&rr_coat_uav+1==primary_emission_uav&&primary_emission_uav+1==dynamic_srv&&dynamic_srv+9==property_index_srv&&property_index_srv+1==heap_count&&descriptor_count==image_limit+2&&corner_srv==descriptor_start+image_limit+1);
 static_assert(rt_view(true,175,true)&&rt_view(true,185,true)&&!rt_view(true,175)&&!rt_view(false,175,true)&&!rt_view(true,154,true));
 auto disabledMaps=disabled();for(const auto& s:disabledMaps.slots)assert(s.image_index==UINT32_MAX&&s.repeat_mm==0&&s.channel==0);
 std::vector<uint8_t> bytes(256);RwRasterBaseColorImageV1 image{1,1,1,0,256,bytes.data()};
 RwRasterMaterialInstanceV6 maps{};for(auto& s:maps.slots)s={UINT32_MAX,0,0};
 maps.slots[0]={0,100,0};maps.slots[1]={0,250,2};maps.slots[2]={0,500,3};
 RwRasterMaterialSetV6 set{sizeof(set),RW_RASTER_MATERIAL_ABI_V6,1,1,&image,&maps};
 assert(supported(set,1));auto got=project(maps);assert(got.slots[1].repeat_mm==250&&got.slots[1].channel==2&&got.slots[2].channel==3);
 maps.slots[3]={0,100,0};assert(!supported(set,1));assert(supported(set,1,raw_coat_view(false,107)));assert(project(maps,true).slots[3].image_index==0);assert(project(maps,false).slots[3].image_index==UINT32_MAX);maps.slots[3]={UINT32_MAX,0,0};
 maps.slots[4]={0,125,0};assert(supported(set,1));got=project(maps);assert(got.slots[4].image_index==0&&got.slots[4].repeat_mm==125&&got.slots[3].image_index==UINT32_MAX);assert(!supported(set,2));
 const std::array<float,3> p{300,-200,125};
 for(auto n: {std::array<float,3>{1,0,0},std::array<float,3>{0,-1,0},std::array<float,3>{0,0,1},std::array<float,3>{1,1,1}}){
  auto a=uv(p,n,250);auto b=rw_raster_autosmooth::metric_uv0(p.data(),{n[0],n[1],n[2]});
  assert(std::abs(a[0]-b[0]*4.f)<1e-6f&&std::abs(a[1]-b[1]*4.f)<1e-6f);
 }
}
