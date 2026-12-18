#pragma once
// S20F_2A: GPU-only conditional ownership of NVIDIA diagnostic atlas.
// No RW_KERNEL_MAX UI/ABI; ordinary RELAX/REBLUR/Native do not allocate it.
#include <cstdint>
namespace rw_s20f2 {
constexpr bool needs_validation(uint32_t view) noexcept {
    return (view>=80u&&view<=82u)||view==145u||(view>=148u&&view<=151u);
}
constexpr bool production_view(uint32_t view) noexcept {
    return view==0u||view==105u||view==106u||view==107u;
}
}
