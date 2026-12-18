#pragma once
#include "../../backends/rt_beauty/rw_rt_material_maps.h"
#include <stdexcept>
#include <vector>
// S147: synchronous FINAL draws borrow bytes/maps from the immutable job
// snapshot. Only the small descriptor array is constructed once per job.
// The caller must retain the snapshot until all samples/fences settle.
namespace rw_final_texture_packet {
class View {
 std::vector<RwRasterBaseColorImageV1> images_;
 RwRasterMaterialSetV7 set_{};
public:
 template<class OwnedImage>
 View(const std::vector<OwnedImage>& images,const std::vector<RwRasterMaterialInstanceV7>& maps,uint32_t instances){
  if(images.empty()&&maps.empty())return;
  if(images.empty()||images.size()>rw_rt_material_maps::image_limit||maps.size()!=instances||!instances||instances>20000u)
   throw std::runtime_error("FINAL_TEXTURE_SNAPSHOT_INVALID");
  images_.reserve(images.size());
  for(const auto& image:images)images_.push_back({image.width,image.height,image.mip_count,0u,uint64_t(image.bytes.size()),image.bytes.data()});
  set_={sizeof(RwRasterMaterialSetV7),RW_RASTER_MATERIAL_ABI_V7,uint32_t(images_.size()),instances,images_.data(),maps.data()};
  if(!rw_rt_material_maps::supported(set_,instances,true))throw std::runtime_error("FINAL_TEXTURE_SNAPSHOT_INVALID");
 }
 View(const View&)=delete;View& operator=(const View&)=delete;
 View(View&&)=delete;View& operator=(View&&)=delete;
 const RwRasterMaterialSetV7* get()const noexcept{return images_.empty()?nullptr:&set_;}
};
// Strip Coat and Emission slots for legacy RT and drop unreferenced image descriptors. Never
// mutate the pinned job snapshot. All texture bytes remain borrowed.
class LiveView {
 std::vector<RwRasterBaseColorImageV1> images_;
 std::vector<RwRasterMaterialInstanceV7> maps_;
 RwRasterMaterialSetV7 set_{};
 const RwRasterMaterialSetV7* result_=nullptr;
public:
 explicit LiveView(const RwRasterMaterialSetV7& source){
  if(rw_rt_material_maps::supported(source,source.instance_count)){result_=&source;return;}
  if(!rw_rt_material_maps::supported(source,source.instance_count,true))throw std::runtime_error("FINAL_TEXTURE_SNAPSHOT_INVALID");
  maps_.assign(source.maps,source.maps+source.instance_count);
  std::array<uint32_t,rw_rt_material_maps::image_limit> remap;remap.fill(UINT32_MAX);
  for(auto& instance:maps_){
   instance.slots[3]={UINT32_MAX,0.f,0u};
   instance.slots[5]={UINT32_MAX,0.f,0u};
   for(auto& slot:instance.slots){
    if(slot.image_index==RW_RASTER_BASE_COLOR_NONE)continue;
    auto& index=remap[slot.image_index];
    if(index==UINT32_MAX){index=uint32_t(images_.size());images_.push_back(source.images[slot.image_index]);}
    slot.image_index=index;
   }
  }
  if(images_.empty())return;
  set_={sizeof(set_),RW_RASTER_MATERIAL_ABI_V7,uint32_t(images_.size()),source.instance_count,images_.data(),maps_.data()};
  if(!rw_rt_material_maps::supported(set_,source.instance_count))throw std::runtime_error("FINAL_LIVE_TEXTURE_PROJECTION_INVALID");
  result_=&set_;
 }
 LiveView(const LiveView&)=delete;LiveView& operator=(const LiveView&)=delete;
 LiveView(LiveView&&)=delete;LiveView& operator=(LiveView&&)=delete;
 const RwRasterMaterialSetV7* get()const noexcept{return result_;}
};
}
