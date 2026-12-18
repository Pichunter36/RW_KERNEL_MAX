#include "../rw_material_repeat_axes_v8.h"
#include "../../../runtime/dcomp/rw_final_texture_packet_v8.h"
#include "../../../runtime/dcomp/rw_immutable_scene_payload.h"
#include <cassert>
#include <cstdio>
#include <limits>
using namespace rw_material_repeat_axes;
namespace packet=rw_final_texture_packet;
using rw_immutable_scene_payload::Image;
using rw_immutable_scene_payload::Counters;
struct Snapshot {
 std::vector<Image> images;
 std::vector<RwRasterMaterialInstanceV8> maps;
};
int main(){
 uint8_t bytes[2][256]{}; RwRasterBaseColorImageV1 imgs[2]={{1,1,1,0,256,bytes[0]},{1,1,1,0,256,bytes[1]}};
 RwRasterMaterialInstanceV7 legacy{};
 for(auto& m:legacy.slots)m={0,100.f,0u,1.f,0.f,1.f,0.f,0.f,0.f,0u};
 legacy.slots[3].image_index=1;legacy.slots[5].image_index=1;
 auto wide=gpu_record(legacy);
 RwRasterMaterialSetV8 src{sizeof(src),RW_RASTER_MATERIAL_ABI_V8,2,1,imgs,&wide};
 assert(packet::supported_v8(src,1,true)&&!packet::supported_v8(src,1));
 ExecutionKey key;key.capture(&wide,1);assert(key.matches(&legacy,1)&&key.matches(&legacy,1,&src));
 for(auto& m:wide.slots)m.repeat_v_mm=350.f;
 assert(!key.matches(&legacy,1,&src));
 {const PrefixView prefix(src,1);assert(std::memcmp(prefix.get()->maps,&legacy,sizeof(legacy))==0);}
 key.capture(&wide,1);assert(key.matches(&legacy,1,&src)&&!key.matches(&legacy,1));
 for(uint32_t j=0;j<6;++j){wide.slots[j].repeat_v_mm=351.f;assert(!key.matches(&legacy,1,&src));wide.slots[j].repeat_v_mm=350.f;}
 key.reset();assert(!key.matches(&legacy,1,&src));
 // Copy-owned snapshot and live projection with coat/emission-only image removed.
 Counters counters;Snapshot first;for(const auto& img:imgs)first.images.push_back(Image::capture(img.width,img.height,img.mip_count,img.bytes,size_t(img.byte_count),nullptr,counters));
 first.maps.assign(src.maps,src.maps+src.instance_count);
 const packet::ViewV8 final(first.images,first.maps,1);
 const packet::LiveViewV8 live(*final.get());assert(live.get()&&live.get()->image_count==1&&packet::supported_v8(*live.get(),1));
 for(uint32_t j=0;j<6;++j){const auto& m=live.get()->maps[0].slots[j];if(j==3||j==5){assert(m.v7.image_index==RW_RASTER_BASE_COLOR_NONE&&m.repeat_v_mm==0.f);}else{assert(m.repeat_v_mm==350.f);}}
 wide.slots[0].repeat_v_mm=125.f;bytes[0][0]=1;
 Snapshot next;next.maps.assign(src.maps,src.maps+src.instance_count);for(size_t i=0;i<2;++i)next.images.push_back(Image::capture(1,1,1,bytes[i],256,&first.images[i],counters));
 const packet::ViewV8 current(next.images,next.maps,1);
 assert(final.get()->maps[0].slots[0].repeat_v_mm==350.f&&current.get()->maps[0].slots[0].repeat_v_mm==125.f);
 assert(final.get()->images[0].bytes[0]==0&&current.get()->images[0].bytes[0]==1);
 assert(final.get()->images[1].bytes==current.get()->images[1].bytes);
 for(float bad:{0.f,10001.f,std::numeric_limits<float>::quiet_NaN()}){wide.slots[0].repeat_v_mm=bad;assert(!packet::supported_v8(src,1,true));bool threw=false;try{const PrefixView p(src,1);(void)p;}catch(const std::invalid_argument&){threw=true;}assert(threw);}
 auto onlyCoat=gpu_disabled();onlyCoat.slots[3]=first.maps[0].slots[3];onlyCoat.slots[3].v7.image_index=0;
 RwRasterMaterialSetV8 coat{sizeof(coat),RW_RASTER_MATERIAL_ABI_V8,1,1,imgs,&onlyCoat};
 const packet::LiveViewV8 empty(coat);assert(!empty.get());
 std::puts("S202 explicit V8 metadata, six-slot execution identity, RT projection and pinned snapshot PASS");
}
