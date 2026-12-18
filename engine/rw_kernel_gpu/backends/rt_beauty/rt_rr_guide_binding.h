#pragma once
#include <cstdint>
// Private RR guide layout. A root SRV supplies only an address, not a bound.
// t0..t5: same-frame textures; t6: bounded structured material SRV.
namespace rw_rr_guide_binding {
constexpr uint32_t kTextureSrvs=6u;
constexpr uint32_t kMaterialSrv=kTextureSrvs;
constexpr uint32_t kPrimaryMaterialSrv=kMaterialSrv+1u; // t7; t6 remains bounded
constexpr uint32_t kPrimaryCoatSrv=kPrimaryMaterialSrv+1u; // t8
constexpr uint32_t kSrvCount=kPrimaryCoatSrv+1u;
constexpr uint32_t kInputTextures=kTextureSrvs+2u;
constexpr uint32_t kSurfaceStride=48u;
constexpr uint32_t kMaterialCountWord=27u;
constexpr uint32_t kConstantWords=44u;
constexpr bool valid_material_extent(uint32_t count,uint64_t bytes) noexcept {
    return count>0u && uint64_t(count)*kSurfaceStride==bytes;
}
}
