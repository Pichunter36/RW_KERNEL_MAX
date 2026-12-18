#pragma once
// RT_STUDIO_0A-1 — RTX user-approved; promoted from TEST to Interactive MAIN.
// CAMERA_FOLLOW changes physical light positions on orbit. With a GPU-fenced
// previous NEE snapshot, 4B2 confidence controls local history without a
// FULL-VIEW NRD reset. Both Interactive lanes share the accepted policy.
// Progressive, World Locked and missing-confidence fallback are unchanged.
#include <cstdint>
namespace rw_rt_studio0a {
constexpr bool test_lane(uint32_t diagnosticView) noexcept {
    return diagnosticView==153u || diagnosticView==155u || diagnosticView==156u || diagnosticView==164u || diagnosticView==173u;
}
constexpr bool allow_camera_follow_reprojection(bool interactive,
                                                uint32_t diagnosticView,
                                                bool confidenceAvailable) noexcept {
    return interactive && (diagnosticView==0u || test_lane(diagnosticView)) && confidenceAvailable;
}
constexpr bool camera_rig_changes_static_epoch(bool studioEnabled,
                                                bool worldLocked,
                                                bool interactive,
                                                uint32_t diagnosticView,
                                                bool confidenceAvailable) noexcept {
    return studioEnabled && !worldLocked &&
        !allow_camera_follow_reprojection(interactive,diagnosticView,confidenceAvailable);
}
static_assert(!camera_rig_changes_static_epoch(true,false,true,0u,true));
static_assert(camera_rig_changes_static_epoch(true,false,true,0u,false));
static_assert(!camera_rig_changes_static_epoch(true,false,true,153u,true));
static_assert(!camera_rig_changes_static_epoch(true,false,true,155u,true));
static_assert(!camera_rig_changes_static_epoch(true,false,true,156u,true));
static_assert(!camera_rig_changes_static_epoch(true,false,true,164u,true));
static_assert(camera_rig_changes_static_epoch(true,false,true,153u,false));
static_assert(camera_rig_changes_static_epoch(true,false,false,153u,true));
static_assert(!camera_rig_changes_static_epoch(true,true,true,0u,true));
static_assert(!camera_rig_changes_static_epoch(false,false,true,0u,true));
} // namespace rw_rt_studio0a
