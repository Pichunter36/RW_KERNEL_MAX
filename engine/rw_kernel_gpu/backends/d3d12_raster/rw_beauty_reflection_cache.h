#pragma once
#include "rw_beauty_reflection_maps.h"
#include "rw_raster_material_records.h"
#include <vector>
#include <cstring>
#include <cstdint>
namespace rw_beauty_reflection_cache {
// Incremental retained logical payload, including CPU map key. Actual D3D12
// committed allocation overhead is device-dependent. Larger scenes retain the
// original transient route; this is not a new scene admission limit.
constexpr uint64_t max_retained_bytes=32ull*1024u*1024u;
inline bool within_budget(uint64_t corners,uint64_t instances) noexcept {
    constexpr uint64_t map_bytes=2u*sizeof(RwRasterMaterialInstanceV8);
    constexpr uint64_t corner_bytes=sizeof(rw_beauty_reflection_maps::CornerV3);
    if(!corners||!instances||instances>max_retained_bytes/map_bytes)return false;
    return corners<=(max_retained_bytes-instances*map_bytes)/corner_bytes;
}
using MapKey=rw_raster_material_records::MapKey;
// The caller uses the existing byte-exact mesh snapshot (positions, indices,
// mesh order, smooth angle), never scene_revision or a hash alone.
inline bool reuse_corners(bool retain,bool exact_mesh_hit,bool has_buffer,
                          uint64_t cached_count,uint64_t current_count) noexcept {
    return retain&&exact_mesh_hit&&has_buffer&&current_count&&cached_count==current_count;
}
}
