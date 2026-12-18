#pragma once
// AA-2 / S20F99: QA164 RELAX + QA168 REBLUR are the production-facing
// physical adaptive primary-ray AA implementation previously isolated as INT-2.
// Production QA0 (legacy), QA153/154, QA169/170 DLAA remain untouched.
// No user-visible MAIN selector and no new public renderer ABI.
#include <cstdint>
#include "rt_interactive_modes_policy.h"
namespace rw_rt_int2 {
inline constexpr uint32_t kAdaptivePrimaryRelax=rw_rt_modes::kRelaxPrimary;
inline constexpr uint32_t kAdaptivePrimaryReblur=rw_rt_modes::kReblurPrimary;
inline constexpr uint32_t kTestAdaptivePrimary=kAdaptivePrimaryRelax; // historical INT-2 alias
constexpr bool candidate(uint32_t qa) noexcept {return rw_rt_modes::primary(qa);}
// Diagnostic QA -> existing physical-raygen branch QA86 + 0.875.
// No accepted HDR temporal pass is stacked after physical subpixel coverage.
constexpr float raygen_fraction(uint32_t qa) noexcept {
    // 0.9375 flags TEST-only freeze of stochastic edge radiance.
    // 0.875 keeps production bit-identical, physical 2x2 AA.
    return rw_rt_modes::edge_test(qa)?0.9375f:(candidate(qa)?0.875f:0.0f);
}
constexpr uint32_t compose_qa(uint32_t qa) noexcept {
    return qa==kAdaptivePrimaryRelax || qa==rw_rt_modes::kRelaxEdgeTest?0u:qa;
}
constexpr uint32_t vendor_pack_qa(uint32_t qa) noexcept {
    // All INTERACTIVE RELAX lanes (including legacy Adaptive QA0 and AA OFF
    // QA154/155) need the SAME paired CURRENT sample + metric hitT packet.
    // QA0 in Progressive is an accumulated-mean source and must not be reused
    // for a 1-SPP Interactive frame. The host calls this only in Interactive.
    return qa==0u || qa==153u || qa==154u || qa==155u ||
           qa==156u || qa==kAdaptivePrimaryRelax || qa==rw_rt_modes::kRelaxEdgeTest ||
           (qa==rw_rt_modes::kRelaxDlaa || qa==rw_rt_modes::kRelaxDlaaTest) ? 153u : qa;
}
static_assert(candidate(168u) && compose_qa(168u)==168u && vendor_pack_qa(168u)==168u);
static_assert(candidate(164u) && !candidate(0u) && !candidate(153u) && !candidate(156u));
static_assert(raygen_fraction(164u)>0.25f && raygen_fraction(153u)==0.0f);
static_assert(compose_qa(164u)==0u && vendor_pack_qa(164u)==153u);
static_assert(vendor_pack_qa(0u)==153u && vendor_pack_qa(154u)==153u &&
              vendor_pack_qa(155u)==153u && vendor_pack_qa(156u)==153u);
static_assert(vendor_pack_qa(165u)==165u && vendor_pack_qa(168u)==168u);
static_assert(vendor_pack_qa(169u)==153u && vendor_pack_qa(170u)==170u &&
              vendor_pack_qa(171u)==153u && vendor_pack_qa(172u)==172u);
} // namespace rw_rt_int2

static_assert(rw_rt_int2::raygen_fraction(173u)==0.9375f &&
              rw_rt_int2::raygen_fraction(174u)==0.9375f &&
              rw_rt_int2::raygen_fraction(164u)==0.875f &&
              rw_rt_int2::compose_qa(173u)==0u &&
              rw_rt_int2::vendor_pack_qa(173u)==153u &&
              rw_rt_int2::vendor_pack_qa(174u)==174u);
