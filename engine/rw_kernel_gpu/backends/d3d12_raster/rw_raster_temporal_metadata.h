#pragma once
// VS4-AA1B/B: portable validation and owned-copy for native temporal metadata.
// No Windows, D3D12, GPU surface, shader or document dependency.
#include "rw_raster_backend_abi.h"
#include <array>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <stdexcept>
#include <unordered_set>
#include <vector>
namespace rw_raster_temporal_metadata {
struct Packet {
  uint64_t viewport_epoch=0,sequence=0,scene_revision=0;
  uint64_t camera_epoch=0,projection_epoch=0,scene_epoch=0;
  uint32_t flags=0;
  std::array<float,16> previous_view{},previous_projection{};
  std::vector<RwRasterTemporalInstanceV1> instances;
};
inline bool finite16(const float* m) noexcept {
    for(unsigned i=0;i<16;i++)if(!std::isfinite(m[i]))return false;
    return true;
}
inline Packet validate_and_copy(const RwRasterDrawRequestV1& draw,
                               const RwRasterTemporalFrameV1& meta){
    if(meta.size!=sizeof(meta)||meta.abi_version!=RW_RASTER_TEMPORAL_ABI_V1||
       meta.reserved!=0||meta.flags&~RW_RASTER_TEMPORAL_FLAG_RESET||
       meta.viewport_epoch==0||meta.camera_epoch==0||meta.projection_epoch==0||
       meta.scene_epoch==0||meta.width!=draw.width||meta.height!=draw.height||
       meta.mode!=draw.mode||meta.scene_revision!=draw.scene_revision||
       meta.instance_count!=draw.instance_count||meta.instance_count>20000||
       (meta.instance_count>0&&(!meta.instances||!draw.instances))||
       !finite16(meta.previous_view_column_major)||
       !finite16(meta.previous_projection_column_major))
        throw std::runtime_error("RW08_AA1BB_PACKET_HEADER_INVALID");
    Packet result{};
    result.viewport_epoch=meta.viewport_epoch;result.sequence=meta.host_sequence;
    result.scene_revision=meta.scene_revision;
    result.camera_epoch=meta.camera_epoch;result.projection_epoch=meta.projection_epoch;
    result.scene_epoch=meta.scene_epoch;result.flags=meta.flags;
    std::memcpy(result.previous_view.data(),meta.previous_view_column_major,16*sizeof(float));
    std::memcpy(result.previous_projection.data(),meta.previous_projection_column_major,16*sizeof(float));
    std::unordered_set<uint64_t> unique;unique.reserve(meta.instance_count);
    result.instances.reserve(meta.instance_count);
    for(uint32_t i=0;i<meta.instance_count;++i){
       const auto& item=meta.instances[i];
       if(item.instance_uid_hash==0||item.mesh_uid_hash==0||item.reserved!=0||
          item.history_valid>1||
          ((meta.flags&RW_RASTER_TEMPORAL_FLAG_RESET)!=0&&item.history_valid!=0)||
          !unique.insert(item.instance_uid_hash).second||
          !finite16(item.current_model_column_major)||
          !finite16(item.previous_model_column_major)||
          std::memcmp(item.current_model_column_major,draw.instances[i].model_column_major,
                      16*sizeof(float))!=0)
          throw std::runtime_error("RW08_AA1BB_INSTANCE_ORDER_OR_DATA_INVALID");
       result.instances.push_back(item);
    }
    return result;
}
} // namespace rw_raster_temporal_metadata
