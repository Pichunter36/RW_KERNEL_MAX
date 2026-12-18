#include "../rw_raster_material_records.h"
#include "../../../runtime/dcomp/rw_final_texture_packet.h"
#include "../../../adapters/raster_dcomp/rw08_preview_texture_revision.h"
#include <cassert>
#include <limits>
#include <algorithm>
struct Owned {uint32_t width=1,height=1,mip_count=1;std::vector<uint8_t> bytes=std::vector<uint8_t>(256);};
int main(){
 using namespace rw_raster_material_records;
 static_assert(sizeof(RwRasterMaterialInstanceV6)==200&&sizeof(RwRasterMaterialInstanceV7)==240);
 static_assert(texture_slots==6&&map_slot==8&&descriptor_count==9&&root_constant_dwords+4==61);
 std::vector<Owned> images(2); RwRasterBaseColorImageV1 oldImage{1,1,1,0,256,images[0].bytes.data()};
 RwRasterMaterialInstanceV6 old{};for(auto& m:old.slots)m={UINT32_MAX,0,0};old.slots[0]={0,100,0};
 RwRasterMaterialSetV6 oldSet{sizeof(oldSet),RW_RASTER_MATERIAL_ABI_V6,1,1,&oldImage,&old};
 std::vector<RwRasterMaterialInstanceV7> records;auto upgraded=rw_base_color::upgrade(oldSet,records);
 assert(rw_base_color::valid(oldSet,1)&&rw_base_color::valid(upgraded,1));
 assert(std::memcmp(records[0].slots,old.slots,sizeof(old))==0&&records[0].slots[5].image_index==UINT32_MAX);
 // Emission-only and shared color asset, with independent affine and UV state.
 records[0].slots[5]={1,250,0,-.5f,.75f,0.f,1.f,.25f,-.5f,2u};
 const rw_final_texture_packet::View job(images,records,1);const auto& full=*job.get();
 assert(rw_base_color::valid(full,1)&&!rw_rt_material_maps::supported(full,1)&&rw_rt_material_maps::supported(full,1,true));
 auto mapped=rw_rt_material_maps::project(records[0],true);assert(std::memcmp(&mapped.slots[5],&records[0].slots[5],40)==0);
 const rw_final_texture_packet::LiveView live(full);assert(live.get()->image_count==1&&live.get()->maps[0].slots[5].image_index==UINT32_MAX&&full.maps[0].slots[5].image_index==1);
 MapKey key;key.capture(records.data(),1);assert(key.matches(records.data(),1));
 records[0].slots[5].offset_u=.5f;assert(!key.matches(records.data(),1));records[0].slots[5].offset_u=.25f;
 rw08_preview::TextureRevision rev;const auto before=rev.update(&full);records[0].slots[5].factor=-.25f;assert(rev.update(&full)==before);
 records[0].slots[5].channel=1;assert(!rw_base_color::valid(full,1));records[0].slots[5].channel=0;
 records[0].slots[5].address_mode=3;assert(!rw_base_color::valid(full,1));records[0].slots[5].address_mode=2;
 records[0].slots[5].factor=std::numeric_limits<float>::quiet_NaN();assert(!rw_base_color::valid(full,1));records[0].slots[5].factor=-.5f;
 // Separate emission strength never modulates reflective albedo; RGB affine is per channel.
 const auto& m=records[0].slots[5];auto emit=[&](float sampled,float strength){return std::clamp(sampled*m.factor+m.bias,0.f,1.f)*strength;};
 assert(emit(0.f,4.f)==3.f&&emit(.5f,4.f)==2.f&&emit(1.f,4.f)==1.f&&emit(1.f,0.f)==0.f);
 records[0].slots[0]={UINT32_MAX,0,0};records[0].slots[5].image_index=0;images.resize(1);
 const rw_final_texture_packet::View emissionOnly(images,records,1);const rw_final_texture_packet::LiveView noLive(*emissionOnly.get());assert(noLive.get()==nullptr);
}
