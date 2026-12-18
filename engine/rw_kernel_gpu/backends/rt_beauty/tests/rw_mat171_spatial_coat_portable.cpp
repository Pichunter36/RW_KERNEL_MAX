#include "../rw_rt_material_maps.h"
#include "../rw_rt_reconstruction_contract.h"
#include "../rw_rt_interactive_policy.h"
#include <cassert>
#include <iostream>
#include <vector>
int main(){
 using namespace rw_rt_material_maps;
 using namespace rw_rt_reconstruction;
 using namespace rw_rt_interactive;
 static_assert(sizeof(Instance)==240&&primary_emission_uav==148&&dynamic_srv==149&&property_index_srv==158&&heap_count==159);
 static_assert(from_view(106)==Backend::RwSpatial&&!external(from_view(106)));
 static_assert(raygen_qa_selector(Profile::Progressive,84.25f)==84.25f);
 static_assert(!eligible(Profile::Interactive,106,true,true));
 std::vector<uint8_t> bytes(256);
 RwRasterBaseColorImageV1 image{1,1,1,0,256,bytes.data()};
 RwRasterMaterialInstanceV6 m{};
 for(auto& slot:m.slots)slot={RW_RASTER_BASE_COLOR_NONE,0.f,0u};
 // Same packed source, independent scalar and Coat bindings.
 m.slots[1]={0,100.f,1u};
 m.slots[3]={0,250.f,2u,-.5f,.8f,0.f,1.f,.25f,-.5f,2u};
 RwRasterMaterialSetV6 set{sizeof(set),RW_RASTER_MATERIAL_ABI_V6,1,1,&image,&m};
 for(uint32_t v=0;v<256;++v)for(bool interactive:{false,true})for(bool rr:{false,true}){
  const bool expected=!interactive&&!rr&&v==106;
  assert(spatial_coat_view(interactive,v,rr)==expected);
  if(expected){assert(rt_view(interactive,v,rr));assert(!nrd_coat_view(interactive,v,rr));assert(!raw_coat_view(interactive,v,rr));assert(!rr_coat_view(interactive,v,rr));}
  assert(supported(set,1,expected)==expected);
  const auto p=project(m,expected);
  assert(p.slots[1].image_index==0&&p.slots[1].channel==1);
  if(expected){const auto& c=p.slots[3];assert(c.image_index==0&&c.repeat_mm==250&&c.channel==2&&c.factor==-.5f&&c.bias==.8f&&c.cos_rotation==0&&c.sin_rotation==1&&c.offset_u==.25f&&c.offset_v==-.5f&&c.address_mode==2);}
  else assert(p.slots[3].image_index==RW_RASTER_BASE_COLOR_NONE);
 }
 assert(m.slots[3].image_index==0&&m.slots[3].address_mode==2);
 std::cout<<"[PASS] S171 Spatial Coat selector isolation, no vendor backend, immutable V6 map projection\n";
}
