#pragma once
#include "../../backends/d3d12_raster/rw_raster_backend_abi.h"
#include <cmath>
#include <cstring>
#include <memory>
#include <vector>
// Internal immutable transform block. No mesh, material or texture data is
// admitted on this route. Owner order and exact native generation are mandatory.
namespace rw_scene_transform_update {
inline std::shared_ptr<const std::vector<RwRasterInstanceV1>> prepare(
 uint64_t expected,uint64_t accepted,const std::vector<RwRasterInstanceV1>& baseline,
 const std::vector<uint64_t>& owners,uint32_t count,const uint64_t* uids,const float* matrices){
 if(!expected||expected!=accepted||expected==UINT64_MAX||!count||count>20000||!uids||!matrices||
    baseline.size()!=count||owners.size()!=count)return {};
 for(uint32_t i=0;i<count;++i)if(!uids[i]||owners[i]!=uids[i])return {};
 for(size_t i=0;i<size_t(count)*16;++i)if(!std::isfinite(matrices[i]))return {};
 auto result=std::make_shared<std::vector<RwRasterInstanceV1>>(baseline);
 for(uint32_t i=0;i<count;++i)std::memcpy((*result)[i].model_column_major,matrices+size_t(i)*16,sizeof((*result)[i].model_column_major));
 return result;
}
// Material-only admission must retain exactly the accepted ordered instance rows.
// This proof is deliberately independent of the incoming material payload.
inline bool same_rows(const std::vector<RwRasterInstanceV1>& baseline,
 const std::vector<uint64_t>& owners,const std::vector<uint64_t>& meshes,
 uint32_t count,const RwRasterInstanceV1* rows,const uint64_t* uids,const uint64_t* mesh_uids) noexcept {
 if(!count||count>20000||!rows||!uids||!mesh_uids||baseline.size()!=count||owners.size()!=count||meshes.size()!=count)return false;
 for(uint32_t i=0;i<count;++i){const auto& a=baseline[i];const auto& v=rows[i];
  if(!uids[i]||!mesh_uids[i]||owners[i]!=uids[i]||meshes[i]!=mesh_uids[i]||a.mesh_index!=v.mesh_index||
    std::memcmp(a.model_column_major,v.model_column_major,sizeof(a.model_column_major))||
    std::memcmp(a.base_rgba,v.base_rgba,sizeof(a.base_rgba)))return false;
 }
 return true;
}
}
