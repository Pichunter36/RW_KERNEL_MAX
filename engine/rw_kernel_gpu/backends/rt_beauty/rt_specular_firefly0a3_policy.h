#pragma once
// S20F52 accepted RELAX Anti-Firefly in BOTH Interactive lanes.
// Private bridge probe 14 preserves the production metric/2.5D motion
// and is normalized to probe 13 before NRD camera/scale/temporal settings.
// No public V11 ABI change, new resource, shader or ray path.
#include <cstdint>
namespace rw_rt_specular_firefly0a3 {
inline constexpr uint32_t kProductionMotionProbe=13u;
inline constexpr uint32_t kTestAntiFireflyProbe=14u;
// S20F51: Progressive QA000 A/B with historical QA152, preserving
// original metric RELAX (=9) and cumulative FP32 mean inputs.
inline constexpr uint32_t kProgressiveAntiFireflyProbe=15u;
inline constexpr uint32_t kProgressiveReferenceQa=152u;
constexpr uint32_t progressive_probe(uint32_t qa,uint32_t baselineProbe) noexcept {
    if(qa==162u && baselineProbe==9u)return kProgressiveAntiFireflyProbe;
    return (qa==0u || qa==157u || qa==158u || qa==159u || qa==160u || qa==161u || qa==163u) && baselineProbe==9u?kProgressiveAntiFireflyProbe:baselineProbe;
}
constexpr bool is_test_qa(uint32_t qa) noexcept {return qa==155u||qa==156u;}
constexpr uint32_t select_probe(bool interactive,uint32_t qa,uint32_t normalProbe) noexcept {
    // Both Interactive MAIN and TEST are now RTX-accepted with Anti-Firefly.
    // QA 153/154 and 155/156 retain their separate AA/OFF semantics.
    (void)qa;
    return interactive ? kTestAntiFireflyProbe : normalProbe;
}
constexpr bool enable_antifirefly(uint32_t probe) noexcept {
    return probe==kTestAntiFireflyProbe || probe==kProgressiveAntiFireflyProbe;
}
constexpr uint32_t baseline_probe(uint32_t probe) noexcept {
    return probe==kTestAntiFireflyProbe?kProductionMotionProbe:
           (probe==kProgressiveAntiFireflyProbe?9u:probe);
}
static_assert(!is_test_qa(153u) && !is_test_qa(154u) && !is_test_qa(0u));
static_assert(is_test_qa(155u) && is_test_qa(156u));
static_assert(select_probe(true,0u,0u)==14u && select_probe(true,153u,0u)==14u);
static_assert(select_probe(true,154u,0u)==14u && select_probe(true,155u,0u)==14u && select_probe(true,156u,0u)==14u);
static_assert(select_probe(false,156u,9u)==9u);
static_assert(baseline_probe(14u)==13u && baseline_probe(13u)==13u);
static_assert(!enable_antifirefly(13u) && enable_antifirefly(14u));
static_assert(progressive_probe(0u,9u)==15u && progressive_probe(152u,9u)==9u);
static_assert(progressive_probe(157u,9u)==15u && progressive_probe(157u,0u)==0u);
static_assert(progressive_probe(161u,9u)==15u && progressive_probe(161u,0u)==0u);
static_assert(progressive_probe(163u,9u)==15u && progressive_probe(163u,0u)==0u);
static_assert(progressive_probe(105u,9u)==9u && progressive_probe(0u,0u)==0u);
static_assert(baseline_probe(15u)==9u && enable_antifirefly(15u));
} // namespace rw_rt_specular_firefly0a3
