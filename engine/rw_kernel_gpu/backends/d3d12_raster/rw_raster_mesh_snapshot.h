#pragma once
// RC81-HF5: byte-exact geometry key for immutable GPU vertex/index reuse.
// Renderer-private, no Windows dependency. Source bytes are copied only when
// a cache entry is (re)built. Material/camera/projection changes do not alter
// this key; edits to ANY vertex or index invalidate it, even at same revision.
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <vector>

namespace rw_raster_mesh_snapshot {
constexpr std::uint64_t kMaxSourceBytes=64ull*1024ull*1024ull;
constexpr std::uint64_t kMaxResidentBytes=256ull*1024ull*1024ull;
constexpr std::size_t kMaxMeshes=512u;
struct Snapshot {
    std::vector<float> xyz;
    std::vector<std::uint32_t> triangles;
    void capture(const float* positions,std::size_t vertex_count,
                 const std::uint32_t* indices,std::size_t index_count){
        xyz.assign(positions,positions+vertex_count*3u);
        triangles.assign(indices,indices+index_count);
    }
    bool matches(const float* positions,std::size_t vertex_count,
                 const std::uint32_t* indices,std::size_t index_count) const noexcept {
        const std::size_t vertex_floats=vertex_count*3u;
        return positions&&indices&&xyz.size()==vertex_floats&&triangles.size()==index_count&&
          std::memcmp(xyz.data(),positions,vertex_floats*sizeof(float))==0&&
          std::memcmp(triangles.data(),indices,index_count*sizeof(std::uint32_t))==0;
    }
    std::uint64_t bytes() const noexcept {
        return std::uint64_t(xyz.size())*sizeof(float)+
               std::uint64_t(triangles.size())*sizeof(std::uint32_t);
    }
};
}
