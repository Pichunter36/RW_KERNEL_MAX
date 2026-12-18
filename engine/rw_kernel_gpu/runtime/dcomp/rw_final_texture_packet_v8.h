#pragma once
#include "rw_final_texture_packet.h"
#include "../../backends/d3d12_raster/rw_material_repeat_axes_v8.h"
// Explicit V8 snapshot routes. Keep all 264 B per instance immutable; the
// V7 prefix is used for existing route validation only, never as draw input.
namespace rw_final_texture_packet {
inline bool supported_v8(const RwRasterMaterialSetV8& s,uint32_t instances,bool full=false){
 if(!rw_material_repeat_axes::valid(s,instances))return false;
 if(!full)for(uint32_t i=0;i<instances;++i)for(uint32_t j:{3u,5u})
  if(s.maps[i].slots[j].v7.image_index!=RW_RASTER_BASE_COLOR_NONE)return false;
 return true;
}
class ViewV8 {
 std::vector<RwRasterBaseColorImageV1> images_;
 RwRasterMaterialSetV8 set_{};
public:
 template<class OwnedImage>
 ViewV8(const std::vector<OwnedImage>& images,const std::vector<RwRasterMaterialInstanceV8>& maps,uint32_t instances){
  if(maps.empty())return; // legacy V7 snapshot, no explicit V8 packet
  if(images.empty()||images.size()>rw_rt_material_maps::image_limit||maps.size()!=instances||!instances||instances>20000u)
   throw std::runtime_error("RW_MAT202_V8_SNAPSHOT_INVALID");
  images_.reserve(images.size());
  for(const auto& image:images)images_.push_back({image.width,image.height,image.mip_count,0u,uint64_t(image.bytes.size()),image.bytes.data()});
  set_={sizeof(set_),RW_RASTER_MATERIAL_ABI_V8,uint32_t(images_.size()),instances,images_.data(),maps.data()};
  if(!supported_v8(set_,instances,true))throw std::runtime_error("RW_MAT202_V8_SNAPSHOT_INVALID");
 }
 ViewV8(const ViewV8&)=delete;ViewV8& operator=(const ViewV8&)=delete;
 const RwRasterMaterialSetV8* get()const noexcept{return images_.empty()?nullptr:&set_;}
};
class LiveViewV8 {
 std::vector<RwRasterBaseColorImageV1> images_;
 std::vector<RwRasterMaterialInstanceV8> maps_;
 RwRasterMaterialSetV8 set_{};
 const RwRasterMaterialSetV8* result_=nullptr;
public:
 explicit LiveViewV8(const RwRasterMaterialSetV8& src){
  if(supported_v8(src,src.instance_count)){result_=&src;return;}
  if(!supported_v8(src,src.instance_count,true))throw std::runtime_error("RW_MAT202_V8_SNAPSHOT_INVALID");
  maps_.assign(src.maps,src.maps+src.instance_count);
  std::array<uint32_t,rw_rt_material_maps::image_limit> remap;remap.fill(UINT32_MAX);
  for(auto& instance:maps_){
   instance=rw_material_repeat_axes::gpu_rt_record(instance,false);
   for(auto& slot:instance.slots){
    auto& image=slot.v7.image_index;if(image==RW_RASTER_BASE_COLOR_NONE)continue;
    auto& index=remap[image];
    if(index==UINT32_MAX){index=uint32_t(images_.size());images_.push_back(src.images[image]);}
    image=index;
   }
  }
  if(images_.empty())return;
  set_={sizeof(set_),RW_RASTER_MATERIAL_ABI_V8,uint32_t(images_.size()),src.instance_count,images_.data(),maps_.data()};
  if(!supported_v8(set_,src.instance_count))throw std::runtime_error("RW_MAT202_V8_PROJECTION_INVALID");
  result_=&set_;
 }
 LiveViewV8(const LiveViewV8&)=delete;LiveViewV8& operator=(const LiveViewV8&)=delete;
 const RwRasterMaterialSetV8* get()const noexcept{return result_;}
};
}
