#pragma once
#include <cstdint>
// RC318: bounded shared SRV table; t0..t125 fit within 128 SRV registers.
// This is an admission ceiling, not a memory allocation target.
namespace rw_material_resources {
inline constexpr uint32_t image_limit=112u;
inline constexpr uint32_t material_bindings=768u;
inline constexpr uint32_t rt_image_register=13u;
inline constexpr uint32_t rt_corner_register=rt_image_register+image_limit;
static_assert(rt_corner_register<128u);
}
