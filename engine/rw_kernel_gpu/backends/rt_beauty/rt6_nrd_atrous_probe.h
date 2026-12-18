#pragma once
// S19K: private QA frame tags for NVIDIA v4.18 A-trous causal tests.
// FINAL (probe 0) never receives a tag; public V11 ABI is unchanged.
#include <cstdint>
namespace rw_rt6_atrous_probe {
constexpr uint32_t kMinView=84u,kMaxView=104u,kMaxProbe=22u;
constexpr uint32_t kFrameMarker=0xD6000000u; // S19I executed weights
constexpr uint32_t kGateBaselineMarker=0xD7000000u;
constexpr uint32_t kGateBypassMarker=0xD8000000u;
constexpr uint32_t kGateProofMarker=0xD9000000u;
constexpr uint32_t kKOriginalMarker=0xDA000000u;
constexpr uint32_t kKBypassMarker=0xDB000000u;
constexpr uint32_t kKAdaptiveMarker=0xDC000000u;
constexpr uint32_t kKEdgeMarker=0xDD000000u;
constexpr uint32_t kKEdgeProofMarker=0xDE000000u;
constexpr uint32_t kLDualOriginalMarker=0xDF000000u;
constexpr uint32_t kLDualBypassMarker=0xE0000000u;
constexpr uint32_t kLDualFaceMarker=0xE1000000u;
constexpr uint32_t kLDualFaceEdgeMarker=0xE2000000u;
constexpr uint32_t kLDualProofMarker=0xE3000000u;
constexpr uint32_t kMBridgeMarker=0xE4000000u;
constexpr uint32_t kMGuardMarker=0xE5000000u;
constexpr uint32_t kMProofMarker=0xE6000000u;
constexpr uint32_t kS20E10GateOffMarker=0xE7000000u;
constexpr bool valid_view(uint32_t view) noexcept {return view>=kMinView&&view<=kMaxView;}
constexpr uint32_t from_view(uint32_t view) noexcept {
    return (view==135u||view==136u)?22u:(valid_view(view)?view-83u:0u);
}
constexpr bool valid_probe(uint32_t p) noexcept {return p<=kMaxProbe;}
constexpr uint32_t iterations(uint32_t p) noexcept {return (p>=1u&&p<=5u)?1u+p:5u;}
constexpr uint32_t frame_tag(uint32_t frame,uint32_t p) noexcept {
    if(!p)return frame;
    constexpr uint32_t kMarkers[16]={kGateBaselineMarker,kGateBypassMarker,kGateProofMarker,
        kKOriginalMarker,kKBypassMarker,kKAdaptiveMarker,kKEdgeMarker,kKEdgeProofMarker,
        kLDualOriginalMarker,kLDualBypassMarker,kLDualFaceMarker,kLDualFaceEdgeMarker,kLDualProofMarker,
        kMBridgeMarker,kMGuardMarker,kMProofMarker};
    const uint32_t marker=(p==22u)?kS20E10GateOffMarker:
        ((p<=5u)?kFrameMarker:kMarkers[p-6u]);
    return (frame&0x00FFFFFFu)|marker;
}
constexpr bool bypass_enabled(uint32_t p) noexcept {return p==7u||p==8u||p==10u;}
constexpr bool adaptive_enabled(uint32_t p) noexcept {return p>=11u&&p<=13u;}
constexpr bool edge_protected(uint32_t p) noexcept {return p==12u||p==13u;}
constexpr bool dual_payload(uint32_t p) noexcept {return p>=14u && p<=21u;}
constexpr bool dual_face_gate(uint32_t p) noexcept {return p>=16u && p<=18u;}
constexpr bool dual_face_edge(uint32_t p) noexcept {return p==17u || p==18u;}
constexpr bool bridge_face_gate(uint32_t p) noexcept {return p>=19u && p<=21u;}
constexpr bool bridge_edge_guard(uint32_t p) noexcept {return p==20u || p==21u;}
constexpr bool weights_debug(uint32_t p) noexcept {return p>=1u&&p<=5u;}
} // namespace rw_rt6_atrous_probe
