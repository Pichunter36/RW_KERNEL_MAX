#pragma once
#include "rw_material_repeat_axes_v8.h"
#include "rw_authored_ray_corner.h"
namespace rw_beauty_reflection_maps {
// Private post table: preserve t0..t10 (including RR diagnostic t10).
constexpr uint32_t map_slot=11,corner_slot=12,image_slot=13,image_count=rw_material_resources::image_limit,dynamic_slot=image_slot+image_count,property_index_slot=dynamic_slot+9u,descriptor_count=property_index_slot+1u;
// S186: private RayQuery stream. Keep UV derivatives byte-identical to V2.
using CornerV3=rw_authored_ray_corner::CornerV3;
static_assert(sizeof(RwRasterMaterialInstanceV8)==264,"Reflection map SRV ABI");
inline CornerV3 corner(const rw_material_chart::CornerV2& uv,const float* tangent=nullptr){return rw_authored_ray_corner::corner(uv,tangent);}
template<class Record> inline bool has_maps(const Record& m) noexcept {
    for(const auto& slot:m.slots)if(slot.image_index!=RW_RASTER_BASE_COLOR_NONE)return true;
    return false;
}
}
