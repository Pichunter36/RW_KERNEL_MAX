#pragma once
// Immutable CPU preparation cache owned separately by DComp Geometry and raster Session.
// S180: only the additive authored draw accepts chart tag 3; V1 corner remains fail-closed.
#include "rw_authored_uv_sidecar_v1.h"
#include "rw_authored_material_mesh.h"
#include "rw_raster_backend_abi.h"
#include <memory>
#include <unordered_set>
namespace rw_authored_uv_cache {
static_assert(sizeof(RwAuthoredUvMeshV1)==32&&sizeof(RwAuthoredUvSetV1)==32,"x64 UV sidecar ABI");
static_assert(offsetof(RwAuthoredUvMeshV1,corner_uv)==24&&offsetof(RwAuthoredUvSetV1,meshes)==24,"UV pointers");
constexpr uint64_t kBudget=256ull*1024*1024;
struct Entry {
 uint64_t uid,revision;
 rw_authored_material_mesh::Snapshot source;
 rw_authored_material_mesh::Prepared prepared;
};
using Cache=std::vector<std::shared_ptr<const Entry>>;
inline bool has_authored(const Cache& cache) noexcept {return !cache.empty();}
inline uint64_t cost(uint32_t vertices,uint32_t corners) noexcept {
 // Extra retained copy of source geometry, UV, expanded raster, index,
 // gradients, groups and chart axes. Conservative 88 B/corner.
 return uint64_t(vertices)*12+uint64_t(corners)*88;
}
inline Cache prepare(const RwAuthoredUvSetV1& set,const RwRasterDrawRequestV1& draw,
                     const uint64_t* instance_mesh_uids,double smooth,uint64_t geometry_bytes,
                     const Cache& prior={}) {
 using namespace rw_authored_material_mesh;
 if(set.size!=sizeof(set)||set.abi_version!=RW_AUTHORED_UV_ABI_V1||set.reserved||
    set.scene_revision!=draw.scene_revision||!set.mesh_count||set.mesh_count>draw.mesh_count||
    draw.mesh_count>4096||!set.meshes||!draw.meshes||!draw.instances||!instance_mesh_uids||
    !draw.instance_count||draw.instance_count>20000||geometry_bytes>kBudget||
    !std::isfinite(smooth)||smooth<1.||smooth>89.)throw std::runtime_error("RW_UV179_HEADER_INVALID");
 Cache next(draw.mesh_count);
 std::unordered_set<uint64_t> unique;
 std::vector<uint8_t> seen(draw.mesh_count,0);
 uint64_t bytes=geometry_bytes;
 // Preflight aggregate allocation before expensive smoothing. No partial cache publication.
 for(uint32_t j=0;j<set.mesh_count;++j){
  const auto& r=set.meshes[j];
  if(r.mesh_index>=draw.mesh_count||seen[r.mesh_index]||!r.mesh_uid||!unique.insert(r.mesh_uid).second)
   throw std::runtime_error("RW_UV179_MESH_ID_INVALID");
  seen[r.mesh_index]=1;
  const auto& m=draw.meshes[r.mesh_index];
  Input in{r.corner_uv,r.corner_count,static_cast<Units>(r.units),r.reference_mm};
  if(!m.positions_xyz||!m.indices||!m.vertex_count||m.vertex_count>2'000'000u||
     !valid(in,m.index_count)||!within_prepared_budget(m.index_count))throw std::runtime_error("RW_UV179_INPUT_INVALID");
  bool used=false;
  for(uint32_t i=0;i<draw.instance_count;++i){
   if(draw.instances[i].mesh_index==r.mesh_index){
    if(instance_mesh_uids[i]!=r.mesh_uid)throw std::runtime_error("RW_UV179_MESH_ID_INVALID");
    used=true;
   }else if(instance_mesh_uids[i]==r.mesh_uid)throw std::runtime_error("RW_UV179_MESH_ID_INVALID");
  }
  if(!used)throw std::runtime_error("RW_UV179_UNUSED_MESH");
  const auto extra=cost(m.vertex_count,m.index_count);
  if(extra>kBudget-bytes)throw std::runtime_error("RW_UV179_BUDGET");
  bytes+=extra;
 }
 for(uint32_t j=0;j<set.mesh_count;++j){
  const auto& r=set.meshes[j];const auto& m=draw.meshes[r.mesh_index];
  Input in{r.corner_uv,r.corner_count,static_cast<Units>(r.units),r.reference_mm};
  if(r.mesh_index<prior.size()){
   const auto& old=prior[r.mesh_index];
   if(old&&old->uid==r.mesh_uid&&old->revision==set.scene_revision&&old->source.matches(
      m.positions_xyz,m.vertex_count,m.indices,m.index_count,in,smooth)){
    next[r.mesh_index]=old;continue;
   }
  }
  auto entry=std::make_shared<Entry>();entry->uid=r.mesh_uid;entry->revision=set.scene_revision;
  entry->prepared=build(m.positions_xyz,m.vertex_count,m.indices,m.index_count,in,smooth);
  entry->source.capture(m.positions_xyz,m.vertex_count,m.indices,m.index_count,in,smooth);
  next[r.mesh_index]=std::move(entry);
 }
 return next;
}
// Bind to current renderer draw revision (DComp assigns its own epoch).
// All payload pointers refer to immutable owned source arrays, synchronous only.
struct DrawView {
 std::vector<RwAuthoredUvMeshV1> records;
 RwAuthoredUvSetV1 set{};
 DrawView(const Cache& cache,uint64_t revision){
  for(size_t i=0;i<cache.size();++i)if(const auto& e=cache[i]){
   const auto& s=e->source;
   records.push_back({uint32_t(i),uint32_t(s.units),e->uid,uint32_t(s.uv.size()/2),s.reference_mm,s.uv.data()});
  }
  set={sizeof(set),RW_AUTHORED_UV_ABI_V1,uint32_t(records.size()),0,revision,records.data()};
 }
 DrawView(const DrawView&)=delete;DrawView& operator=(const DrawView&)=delete;
 const RwAuthoredUvSetV1* get() const noexcept{return records.empty()?nullptr:&set;}
};
}
