#pragma once
// S20F94: TEST-only conservative subpixel coverage policy, ported from the
// accepted RT_AA_0E3 insight: do not oscillate subpixel coverage while camera
// or authored geometry changes. NVIDIA DLAA production keeps its usual jitter.
// This is a CANDIDATE, not an NVIDIA recommendation or validated RTX fix.
#include "rw_raster_nvidia_camera.h"
#include "rw_raster_temporal_velocity.h"
namespace rw_raster_rt_dlaa_stability {
inline bool stable_geometry(const rw_raster_temporal_velocity::FrameInput* frame) noexcept {
    if(!frame)return false;
    for(const auto& instance:frame->instances){
        if(!instance.history_valid ||
           !rw_raster_nvidia::nearly_equal(instance.current_mvp.data(),
                                           instance.previous_mvp.data()))return false;
    }
    return true;
}
inline bool allow_subpixel_jitter(const rw_raster_nvidia::CameraState* camera,
                                 const rw_raster_temporal_velocity::FrameInput* velocity) noexcept {
    return camera && !camera->reset &&
           rw_raster_nvidia::nearly_equal(camera->current_view.data(),camera->previous_view.data()) &&
           rw_raster_nvidia::nearly_equal(camera->current_projection.data(),camera->previous_projection.data()) &&
           stable_geometry(velocity);
}
} // namespace rw_raster_rt_dlaa_stability
