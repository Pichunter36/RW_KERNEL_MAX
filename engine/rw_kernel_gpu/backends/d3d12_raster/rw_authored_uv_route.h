#pragma once
#include "rw_raster_backend_abi.h"
// S181: authored UV is a geometry carrier. Technical modes may consume the
// prepared vertex data, but do not acquire material textures or FINAL semantics.
namespace rw_authored_uv_route {
constexpr bool admits(uint32_t mode,bool beauty,bool textures,bool final_reference) noexcept {
    if(mode==RW_RASTER_MODE_BEAUTY)return beauty;
    if(mode<RW_RASTER_MODE_SOLID||mode>RW_RASTER_MODE_CLAY||textures||final_reference)return false;
    return !beauty||mode==RW_RASTER_MODE_SOLID||mode==RW_RASTER_MODE_SOLID_TRIANGLE_WIRE||mode==RW_RASTER_MODE_SOLID_CREASE_EDGES;
}
}
