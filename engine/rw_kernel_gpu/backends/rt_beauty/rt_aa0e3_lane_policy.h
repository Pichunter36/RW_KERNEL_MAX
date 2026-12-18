#pragma once
// S20F49 / RT_AA_0E-3: accepted S20F48 (QA153) in MAIN; new QA156 TEST
// keeps the moving-edge implementation available but DISABLED for clean
// S20F50 Anti-Firefly A/B. No public GPU ABI change.
#include <cstdint>
#include "rt_interactive_modes_policy.h"
namespace rw_rt_aa0e3 {
inline constexpr uint32_t kMainAccepted=153u;
inline constexpr uint32_t kTestMovingEdge=156u;
constexpr bool temporal_lane(uint32_t qa) noexcept {
    return qa==kMainAccepted || qa==kTestMovingEdge || rw_rt_modes::reblur_temporal(qa);
}
// S20F49 moving-edge had no visible gain on RTX; preserve source for
// rollback but do NOT confound S20F50 firefly comparison.
inline constexpr bool kEnableMovingEdgeExperiment=false;
constexpr bool candidate(uint32_t qa) noexcept {return qa==kTestMovingEdge && kEnableMovingEdgeExperiment;}
constexpr bool accepted(uint32_t qa) noexcept {return qa==kMainAccepted;}
constexpr bool any_interactive(uint32_t qa) noexcept {
    return qa==0u || (qa>=153u && qa<=156u);
}
constexpr bool static_coverage_jitter(uint32_t qa,bool fencedStatic) noexcept {
    return temporal_lane(qa) && fencedStatic;
}
static_assert(temporal_lane(165u));
static_assert(temporal_lane(153u) && temporal_lane(156u));
static_assert(!temporal_lane(0u) && !temporal_lane(154u) && !temporal_lane(155u));
static_assert(!candidate(156u) && !candidate(153u));
static_assert(static_coverage_jitter(153u,true) && static_coverage_jitter(156u,true));
static_assert(!static_coverage_jitter(153u,false) && !static_coverage_jitter(156u,false));
static_assert(any_interactive(0u) && any_interactive(156u) && !any_interactive(152u));
} // namespace rw_rt_aa0e3
