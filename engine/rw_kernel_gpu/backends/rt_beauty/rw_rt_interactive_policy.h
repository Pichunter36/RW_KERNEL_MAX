#pragma once
// RT_INTERACTIVE_0A: private RW_KERNEL_GPU sampling/reconstruction profile.
// No editor mode or public host ABI. Pixel parity requires Windows/RTX proof.
#include <cstdint>
#include "rt_interactive_modes_policy.h"
#include <string_view>
namespace rw_rt_interactive {
enum class Profile : uint32_t { Progressive=0, Interactive=1, Invalid=2 };
inline constexpr uint32_t kInteractiveRaygenQa=86u;
inline constexpr uint32_t kInteractiveVendorPackQa=153u; // QA156 shares this packed-1SPP shader policy
constexpr Profile parse(std::wstring_view text) noexcept {
    return text.empty()||text==L"PROGRESSIVE_RT"?Profile::Progressive:
           text==L"INTERACTIVE_RT"?Profile::Interactive:Profile::Invalid;
}
constexpr bool eligible(Profile p,uint32_t diagnosticView,bool nrdEnabled,bool temporalEnabled) noexcept {
    return p!=Profile::Interactive || ((diagnosticView==0u||(diagnosticView>=153u&&diagnosticView<=156u)||rw_rt_modes::primary(diagnosticView)||rw_rt_modes::dlaa(diagnosticView)||rw_rt_modes::reblur(diagnosticView)||rw_rt_modes::rr(diagnosticView))&&nrdEnabled&&temporalEnabled);
}
// RT_INTERACTIVE_0C: first RTX proof uses stable primary pixel centres.
// Independent stochastic RNG still advances every completed frame.
// Subpixel jitter may return when a matched temporal AA/upscale path exists.
constexpr bool subpixel_jitter_enabled(Profile p) noexcept { return p!=Profile::Interactive; }
constexpr bool accumulates_hdr(Profile p) noexcept { return p==Profile::Progressive; }
constexpr bool bypasses_target_spp(Profile p) noexcept { return p==Profile::Interactive; }
constexpr uint32_t sample_index(Profile p,uint32_t progressiveSpp,uint32_t interactiveFrame) noexcept {
    return p==Profile::Interactive?interactiveFrame:progressiveSpp;
}
constexpr uint32_t vendor_qa(Profile p,uint32_t view) noexcept {
    return p==Profile::Interactive?kInteractiveVendorPackQa:view;
}
constexpr uint32_t raygen_qa(Profile p,uint32_t standardQa) noexcept {
    return p==Profile::Interactive?kInteractiveRaygenQa:standardQa;
}
// S20F60: DXR shader selectors use fractional lanes for Progressive QA157-161.
// Never truncate to uint before the HLSL root constant is submitted.
// Interactive continues to force integer QA86; its existing AA/motion
// fractional flags are composed by the caller AFTER this remapping.
constexpr float raygen_qa_selector(Profile p,float selectedQa) noexcept {
    return p==Profile::Interactive?float(kInteractiveRaygenQa):selectedQa;
}
static_assert(raygen_qa_selector(Profile::Progressive,84.25f)==84.25f);
static_assert(raygen_qa_selector(Profile::Progressive,84.375f)==84.375f);
static_assert(raygen_qa_selector(Profile::Interactive,84.375f)==86.0f);
static_assert(parse(L"")==Profile::Progressive);
static_assert(parse(L"INTERACTIVE_RT")==Profile::Interactive);
static_assert(parse(L"INVALID")==Profile::Invalid);
static_assert(!eligible(Profile::Interactive,105u,true,true));
static_assert(!eligible(Profile::Interactive,0u,true,false));
static_assert(eligible(Profile::Interactive,0u,true,true));
static_assert(eligible(Profile::Interactive,153u,true,true));
static_assert(eligible(Profile::Interactive,154u,true,true));
static_assert(eligible(Profile::Interactive,155u,true,true));
static_assert(eligible(Profile::Interactive,156u,true,true));
static_assert(!eligible(Profile::Interactive,157u,true,true));
static_assert(eligible(Profile::Interactive,165u,true,true) && eligible(Profile::Interactive,168u,true,true));
static_assert(eligible(Profile::Interactive,164u,true,true));
static_assert(eligible(Profile::Interactive,169u,true,true) && eligible(Profile::Interactive,170u,true,true));
static_assert(!eligible(Profile::Interactive,164u,true,false));
} // namespace rw_rt_interactive
