#pragma once
// S184: versioned, synchronous borrowed input; immutable retained CPU cache.
#include "rw_authored_uv_cache.h"
#include "rw_authored_shading_frames.h"
#define RW_AUTHORED_FRAME_ABI_V1 0x00010001u
struct RwAuthoredFrameMeshV1 {
 uint32_t mesh_index,corner_count; uint64_t mesh_uid;
 const float* normals; const float* tangents;
};
struct RwAuthoredFrameSetV1 {
 uint32_t size,abi_version,mesh_count,reserved; uint64_t scene_revision;
 const RwAuthoredFrameMeshV1* meshes;
};
namespace rw_authored_frame_cache {
static_assert(sizeof(RwAuthoredFrameMeshV1)==32&&sizeof(RwAuthoredFrameSetV1)==32,"frame ABI x64");
static_assert(offsetof(RwAuthoredFrameMeshV1,normals)==16&&offsetof(RwAuthoredFrameMeshV1,tangents)==24&&offsetof(RwAuthoredFrameSetV1,meshes)==24,"frame offsets");
struct Entry {uint64_t uid,revision;rw_authored_shading_frames::Entry data;};
using Cache=std::vector<std::shared_ptr<const Entry>>;
inline bool has_authored(const Cache& c) noexcept {return !c.empty();}
inline uint64_t cost(uint32_t vertices,uint32_t corners) noexcept {return uint64_t(vertices)*12+uint64_t(corners)*144;}
// Reserve the full additional frame cache before UV cache allocation. Existing
// UV cache owns its own chart; count both retained copies conservatively.
inline uint64_t reserve(const RwAuthoredFrameSetV1& set,const RwAuthoredUvSetV1& uv,
 const RwRasterDrawRequestV1& draw,uint64_t geometry_bytes){
 if(set.size!=sizeof(set)||set.abi_version!=RW_AUTHORED_FRAME_ABI_V1||set.reserved||
    set.scene_revision!=draw.scene_revision||uv.scene_revision!=draw.scene_revision||
    !set.mesh_count||set.mesh_count>uv.mesh_count||uv.mesh_count>draw.mesh_count||draw.mesh_count>4096||
    !set.meshes||!uv.meshes||!draw.meshes||geometry_bytes>rw_authored_uv_cache::kBudget)
  throw std::runtime_error("RW_FRAME184_HEADER_INVALID");
 std::vector<bool> seen(draw.mesh_count,false);uint64_t bytes=geometry_bytes;
 for(uint32_t i=0;i<set.mesh_count;++i){const auto& f=set.meshes[i];
  if(f.mesh_index>=draw.mesh_count||seen[f.mesh_index]||!f.mesh_uid||!f.normals||!f.tangents)
   throw std::runtime_error("RW_FRAME184_MESH_INVALID");
  seen[f.mesh_index]=true;const auto& m=draw.meshes[f.mesh_index];
  bool found=false;for(uint32_t j=0;j<uv.mesh_count;++j){const auto& u=uv.meshes[j];
   if(u.mesh_index==f.mesh_index&&u.mesh_uid==f.mesh_uid&&u.corner_count==f.corner_count)found=true;
  }
  if(!found||f.corner_count!=m.index_count||!rw_authored_shading_frames::within_budget(m.vertex_count,m.index_count))
   throw std::runtime_error("RW_FRAME184_INPUT_INVALID");
  auto extra=cost(m.vertex_count,m.index_count);
  if(extra>rw_authored_uv_cache::kBudget-bytes)throw std::runtime_error("RW_FRAME184_BUDGET");
  bytes+=extra;
 }return bytes;
}
inline Cache prepare(const RwAuthoredFrameSetV1& set,const RwAuthoredUvSetV1& uv,
 const RwRasterDrawRequestV1& draw,const rw_authored_uv_cache::Cache& charts,
 double smooth,uint64_t geometry_bytes,const Cache& prior={}){
 auto bytes=reserve(set,uv,draw,geometry_bytes);
 if(charts.size()!=draw.mesh_count)throw std::runtime_error("RW_FRAME184_CHART_CACHE");
 for(size_t i=0;i<charts.size();++i)if(charts[i]){
  const auto& m=draw.meshes[i];auto extra=rw_authored_uv_cache::cost(m.vertex_count,m.index_count);
  if(extra>rw_authored_uv_cache::kBudget-bytes)throw std::runtime_error("RW_FRAME184_BUDGET");
  bytes+=extra;
 }
 Cache next(draw.mesh_count);
 for(uint32_t j=0;j<set.mesh_count;++j){const auto& f=set.meshes[j];const auto& m=draw.meshes[f.mesh_index];
  const auto& chart=charts[f.mesh_index];
  if(!chart||chart->uid!=f.mesh_uid||chart->revision!=set.scene_revision)throw std::runtime_error("RW_FRAME184_CHART_ID");
  const auto& s=chart->source;
  rw_authored_shading_frames::Input in{{s.uv.data(),f.corner_count,s.units,s.reference_mm},f.normals,f.tangents,f.corner_count};
  if(!s.matches(m.positions_xyz,m.vertex_count,m.indices,m.index_count,in.uv,smooth))throw std::runtime_error("RW_FRAME184_CHART_ID");
  if(f.mesh_index<prior.size()){const auto& e=prior[f.mesh_index];
   if(e&&e->uid==f.mesh_uid&&e->revision==set.scene_revision&&e->data.matches(m.positions_xyz,m.vertex_count,m.indices,m.index_count,in,smooth)){next[f.mesh_index]=e;continue;}
  }
  auto e=std::make_shared<Entry>();e->uid=f.mesh_uid;e->revision=set.scene_revision;
  e->data=rw_authored_shading_frames::Entry::capture(m.positions_xyz,m.vertex_count,m.indices,m.index_count,in,smooth);
  next[f.mesh_index]=std::move(e);
 }return next;
}
// Rebind immutable source records to the current draw epoch, synchronous only.
struct DrawView {
 std::vector<RwAuthoredFrameMeshV1> records;
 RwAuthoredFrameSetV1 set{};
 DrawView(const Cache& cache,uint64_t revision){
  for(size_t i=0;i<cache.size();++i)if(const auto& e=cache[i]){
   records.push_back({uint32_t(i),uint32_t(e->data.normals.size()/3),e->uid,e->data.normals.data(),e->data.tangents.data()});
  }
  set={sizeof(set),RW_AUTHORED_FRAME_ABI_V1,uint32_t(records.size()),0,revision,records.data()};
 }
 DrawView(const DrawView&)=delete;DrawView& operator=(const DrawView&)=delete;
 const RwAuthoredFrameSetV1* get()const noexcept{return records.empty()?nullptr:&set;}
};
}
