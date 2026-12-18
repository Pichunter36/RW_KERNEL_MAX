#pragma once
// RC88-S19D: fail-closed NRD 4.18 matched encoding 4 / RGBA32F guide.
// S19C views 62..68 remain selectable for historical comparisons but they
// must use the SAME physically compatible typed guide in this binary.
// True encoding-2 comparison: launch the separately installed S19C build.
#include <cstdint>
namespace rw_rt6_normal_guide_format {
enum class Encoding : uint8_t { RGBA32F=4 };
inline constexpr uint32_t kVendorNormalEncoding=4u;
inline constexpr uint32_t kVendorRoughnessEncoding=1u;
inline constexpr bool diagnostic(uint32_t view) noexcept { return view>=62u&&view<=68u; }
inline constexpr bool derivative(uint32_t view) noexcept { return view>=66u&&view<=68u; }
inline constexpr Encoding selected(uint32_t) noexcept { return Encoding::RGBA32F; }
inline constexpr const char* name(Encoding) noexcept { return "R32G32B32A32_FLOAT"; }
}
