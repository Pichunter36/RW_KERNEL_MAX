#pragma once
// RC83 RT1-A: GPU module internal policy. No editor, RW_KERNEL or public ABI types.
#include <cstdint>
#include <cwchar>
namespace rw_rt_beauty {
inline constexpr wchar_t kRt1Dxil[] = L"rw_kernel_gpu_rt_beauty_rt1.dxil";
inline constexpr wchar_t kLegacyDxil[] = L"rw_kernel_gpu_dxr_first_frame.dxil";
inline constexpr uint32_t kRt1MaxRecursionDepth=4u;
inline constexpr uint32_t kLegacyBeautyMaxRecursionDepth=2u;
inline constexpr uint32_t kDebugMaxRecursionDepth=1u;
inline bool enabled(const bool beauty,const wchar_t* opt_in) noexcept {
    // Only a literal 1 enables the experimental pipeline; no implicit fallback.
    return beauty && opt_in && opt_in[0]==L'1' && opt_in[1]==L'\0';
}
inline const wchar_t* library(const bool rt1) noexcept {
    return rt1 ? kRt1Dxil : kLegacyDxil;
}
inline uint32_t recursion_depth(const bool beauty,const bool rt1) noexcept {
    return rt1 ? kRt1MaxRecursionDepth :
        (beauty ? kLegacyBeautyMaxRecursionDepth : kDebugMaxRecursionDepth);
}
}
