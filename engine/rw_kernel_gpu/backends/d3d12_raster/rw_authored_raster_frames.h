#pragma once
// S185: private raster upload. Existing 56 B CPU mesh is unchanged.
#include "rw_authored_frame_cache.h"
namespace rw_authored_raster_frames {
struct Vertex {rw_raster_autosmooth::Vertex base; float authored_sign;};
static_assert(sizeof(Vertex)==60&&offsetof(Vertex,authored_sign)==56,"private raster V2 stride");
// S187: FINAL requires actual path tracing; RT route/profile checked in Rt1b record.
inline bool admits(bool path_trace,bool final_reference) noexcept {return !final_reference||path_trace;}
inline std::vector<Vertex> pack(const rw_raster_autosmooth::Mesh& mesh,
 const rw_authored_frame_cache::Entry* frames){
 if(frames&&frames->data.prepared.frames.size()!=mesh.vertices.size())
  throw std::runtime_error("RW_FRAME185_RASTER_COUNT");
 if(mesh.vertices.size()>rw_authored_uv_cache::kBudget/sizeof(Vertex))
  throw std::runtime_error("RW_FRAME185_RASTER_BUDGET");
 if(frames){
  const auto& f=frames->data.prepared.frames;
  if(f.size()%3u!=0u)throw std::runtime_error("RW_FRAME185_RASTER_ORDER");
  // Conservative first-slice admission: a triangle must have a common
  // normal hemisphere, so interpolating N cannot cross zero.
  using namespace rw_authored_shading_frames;
  for(size_t i=0;i<f.size();i+=3u){
   V3 sum{};
   for(size_t j=0;j<3u;++j)for(size_t k=0;k<3u;++k)sum[k]+=f[i+j].normal[k];
   for(size_t j=0;j<3u;++j)if(dot(sum,vector(f[i+j].normal))<=1.e-6)
    throw std::runtime_error("RW_FRAME185_RASTER_NORMAL_HEMISPHERE");
  }
 }
 std::vector<Vertex> out;out.reserve(mesh.vertices.size());
 for(size_t i=0;i<mesh.vertices.size();++i){
  Vertex v{mesh.vertices[i],0.f};
  if(frames){
   if(mesh.indices.size()!=mesh.vertices.size()||mesh.indices[i]!=i)
    throw std::runtime_error("RW_FRAME185_RASTER_ORDER");
   const auto& f=frames->data.prepared.frames[i];
   for(size_t k=0;k<3;++k){v.base.normal[k]=f.normal[k];v.base.material_frame.tangent[k]=f.tangent[k];}
   v.authored_sign=f.tangent[3];
   // Derivative bitangent remains unmodified; authored PS reconstructs B.
  }
  out.push_back(v);
 }return out;
}
}
