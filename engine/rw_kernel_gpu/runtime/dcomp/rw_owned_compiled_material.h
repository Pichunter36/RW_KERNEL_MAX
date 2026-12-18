#pragma once
#include "../../contracts/texture/rw_compiled_material_packet_v1.h"
#include <array>
#include <cstring>
#include <memory>
#include <map>
#include <vector>
#include <stdexcept>
namespace rw_owned_compiled_material {
using namespace rw_compiled_material;
struct OwnedImage {
 rw_typed_texture::TextureHeader header{};
 std::vector<rw_typed_texture::MipLayout> mips;
 std::vector<uint8_t> payload;
 std::array<uint8_t,32> key{},hash{};
 uint64_t tight{},copy{},texture{},upload{};uint32_t semantic{};
 explicit OwnedImage(const Image& src){const auto& a=src.artifact;
  header=*a.header;mips.assign(a.mips,a.mips+a.count);payload.assign(a.payload,a.payload+a.payload_len);
  std::memcpy(key.data(),a.compile_key,32);std::memcpy(hash.data(),a.payload_sha256,32);
  tight=a.max_tight;copy=a.max_copy;texture=a.max_texture_allocation;upload=a.max_upload_allocation;semantic=src.semantic;
 }
 Image view()const {return {{sizeof(rw_artifact_ffi::Request),rw_artifact_ffi::version,&header,mips.data(),uint32_t(mips.size()),0u,payload.data(),uint64_t(payload.size()),key.data(),hash.data(),tight,copy,texture,upload},semantic,0u};}
 bool matches(const Image& src)const {const auto& a=src.artifact;
  return semantic==src.semantic&&tight==a.max_tight&&copy==a.max_copy&&texture==a.max_texture_allocation&&upload==a.max_upload_allocation&&
    std::memcmp(&header,a.header,sizeof(header))==0&&mips.size()==a.count&&std::memcmp(mips.data(),a.mips,mips.size()*sizeof(mips[0]))==0&&
    std::memcmp(key.data(),a.compile_key,32)==0&&std::memcmp(hash.data(),a.payload_sha256,32)==0&&payload.size()==a.payload_len&&std::memcmp(payload.data(),a.payload,payload.size())==0;
 }
};
// Only explicitly unbound owners retain compatibility records in a snapshot.
// A bound owner's complete Fixed/Dynamic data lives in the indexed bank.
struct LegacyOwner {
 uint32_t ordinal{};
 RwRasterMaterialInstanceV8 maps{};
 rw_material_execution::Slots slots=rw_material_execution::disabled();
};
struct Snapshot {
 std::vector<std::shared_ptr<const OwnedImage>> images;
 uint32_t owner_count{};
 std::vector<LegacyOwner> legacy_rows;
 rw_material_execution::Owned execution;
 std::shared_ptr<const std::vector<uint8_t>> indexed;
 uint64_t tight{},copy{};
 static std::shared_ptr<const Snapshot> capture(const Request& incoming,const Snapshot* previous=nullptr){
  constexpr uint64_t total=512ull*1024*1024;
  if(incoming.size!=sizeof(Request)||incoming.abi!=version||incoming.max_total_tight>total||incoming.max_total_copy>total)throw std::runtime_error("RW_TX_SCENE_PACKET_INVALID");
  const HostIngress ingress(&incoming);const auto& src=*ingress.get();
  auto out=std::make_shared<Snapshot>();out->tight=src.max_total_tight;out->copy=src.max_total_copy;
  for(uint32_t i=0;i<src.image_count;++i){const auto& a=src.images[i].artifact;
   if(a.max_tight>96ull*1024*1024||a.max_copy>100ull*1024*1024||a.max_texture_allocation>128ull*1024*1024||a.max_upload_allocation>128ull*1024*1024)throw std::runtime_error("RW_TX_SCENE_IMAGE_BUDGET");
   std::shared_ptr<const OwnedImage> hit;
   if(previous)for(const auto& old:previous->images)if(old->matches(src.images[i])){hit=old;break;}
   out->images.push_back(hit?hit:std::make_shared<const OwnedImage>(src.images[i]));
  }
  out->owner_count=src.instance_count;
  if(src.indexed_size)out->indexed=std::make_shared<const std::vector<uint8_t>>(src.indexed,src.indexed+size_t(src.indexed_size));
  // Ingress has already validated exact projection parity, including mixed packets.
  for(uint32_t owner=0;owner<src.instance_count;++owner){
   if(gpu_owner_bound(src,owner))continue;
   out->legacy_rows.push_back({owner,src.maps[owner],src.execution?src.execution->slots[owner]:rw_material_execution::disabled()});
  }
  if(const auto* e=src.execution){
   out->execution.records.assign(e->records,e->records+e->record_count);
   out->execution.spans.assign(e->spans,e->spans+e->program_count);
   if(e->source_count)out->execution.sources.assign(e->sources,e->sources+e->source_count);
  }
  return out;
 }
};
// Lifetime is tied to the immutable snapshot. Live projection preserves the
// existing route policy for coat/emission; FINAL always uses the full packet.
class View {
 std::vector<Image> images_;std::vector<RwRasterMaterialInstanceV8> maps_;rw_material_execution::Owned execution_;rw_material_execution::Request execution_view_{};Request request_{};std::shared_ptr<const std::vector<uint8_t>> indexed_;
public:
 explicit View(const Snapshot* source,bool full=true){
  if(!source)return;
  namespace pi=rw_property_index;
  maps_.assign(source->owner_count,rw_material_repeat_axes::gpu_disabled());
  std::vector<rw_material_execution::Slots> slots;
  if(!source->execution.empty())slots.assign(source->owner_count,rw_material_execution::disabled());
  for(const auto& row:source->legacy_rows){
   maps_[row.ordinal]=row.maps;
   if(!slots.empty())slots[row.ordinal]=row.slots;
  }
  std::array<uint32_t,rw_material_resources::image_limit> remap{};remap.fill(UINT32_MAX);
  std::array<uint32_t,rw_material_execution::max_programs> program_remap{};program_remap.fill(UINT32_MAX);
  const RwRasterMaterialMapV8 none{{UINT32_MAX,0.f,0u,1.f,0.f,1.f,0.f,0.f,0.f,0u},0.f};
  if(full){
   execution_=source->execution;execution_.slots=std::move(slots);
   // Full snapshot already admitted; retain exact packet-local ordering.
   for(size_t i=0;i<source->images.size();++i)images_.push_back(source->images[i]->view());
  }else{
   auto use=source->indexed?pi::select_resources(*source->indexed,pi::reduced_exclusions):pi::ResourceUse{};
   for(const auto& row:source->legacy_rows){
    const auto owner=row.ordinal;
    auto& inst=maps_[owner];
    inst.slots[3]=none;inst.slots[5]=none;
    if(!slots.empty()){slots[owner].programs[3]=pi::none;slots[owner].programs[5]=pi::none;}
    for(const auto& m:inst.slots)if(m.v7.image_index!=pi::none)use.images[m.v7.image_index]=true;
    if(!slots.empty())for(auto p:slots[owner].programs)if(p!=pi::none)use.programs[p]=true;
   }
   execution_=source->execution.project_selected(use.programs,std::move(slots),program_remap);
   for(auto index:execution_.sources)use.images[index]=true;
   // Preserve original image order and remap both carriers with the SAME map.
   for(size_t i=0;i<source->images.size();++i)if(use.images[i]){remap[i]=uint32_t(images_.size());images_.push_back(source->images[i]->view());}
   for(auto& inst:maps_)for(auto& slot:inst.slots)if(slot.v7.image_index!=pi::none){const auto j=remap[slot.v7.image_index];if(j==pi::none)throw std::runtime_error("RW_TX_INDEXED_FIXED_PROJECTION");slot.v7.image_index=j;}
   for(auto& index:execution_.sources){const auto j=remap[index];if(j==pi::none)throw std::runtime_error("RW_TX_INDEXED_VM_IMAGE_PROJECTION");index=j;}
  }
  if(images_.empty()&&!source->indexed)return;
  // Full retains exact bytes. Reduced remaps indices and disables the two
  // target-excluded channels instead of silently abandoning the table.
  if(full&&source->indexed){if(images_.size()!=source->images.size())throw std::runtime_error("RW_TX_INDEXED_FULL_PROJECTION");indexed_=source->indexed;}
  else if(source->indexed){
   indexed_=std::make_shared<const std::vector<uint8_t>>(pi::project_resources(*source->indexed,pi::reduced_exclusions,remap,uint32_t(images_.size()),program_remap,uint32_t(execution_.spans.size())));
  }
  if(indexed_){
   // Both full and reduced banks are admitted. Materialize only bound owners;
   // unbound legacy rows remain independently selected/remapped above.
   for(uint32_t owner=0;owner<maps_.size();++owner){
    OwnerProjection projection;
    const auto state=project_indexed_owner(indexed_->data(),indexed_->size(),owner,!execution_.empty(),projection);
    if(state==OwnerProjectionState::absent)continue;
    if(state!=OwnerProjectionState::active)throw std::runtime_error("RW_TX_SCENE_PROJECTION_INVALID");
    maps_[owner]=projection.maps;
    if(!execution_.empty())execution_.slots[owner]=projection.slots;
   }
  }
  execution_view_=execution_.view();
  request_={sizeof(Request),version,uint32_t(images_.size()),uint32_t(maps_.size()),images_.data(),maps_.data(),source->tight,source->copy,execution_.empty()?nullptr:&execution_view_};
  if(indexed_){request_.indexed=indexed_->data();request_.indexed_size=indexed_->size();}
  if(!admit(request_))throw std::runtime_error("RW_TX_SCENE_PROJECTION_INVALID");
 }
 View(const View&)=delete;View& operator=(const View&)=delete;
 const Request* get()const noexcept{return request_.size?&request_:nullptr;}
};
}
