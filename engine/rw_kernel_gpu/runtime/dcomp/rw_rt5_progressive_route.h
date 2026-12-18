#pragma once
// RT5-A: DComp-private mode vocabulary. DO NOT add this number to Raster V1.
#include <stdint.h>
#define RW_GPU_DCOMP_MODE_BEAUTY_PROGRESSIVE 11u
namespace rw_rt5 {
inline constexpr bool progressive(uint32_t mode) noexcept {
 return mode==RW_GPU_DCOMP_MODE_BEAUTY_PROGRESSIVE;
}
inline constexpr bool valid_mode(uint32_t mode) noexcept {
 return mode>=1u&&mode<=RW_GPU_DCOMP_MODE_BEAUTY_PROGRESSIVE;
}
inline constexpr uint32_t raster_mode(uint32_t mode) noexcept {
 return progressive(mode)?10u:mode;
}
}
