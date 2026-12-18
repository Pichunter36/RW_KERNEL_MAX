#pragma once
// S20E_13: QA147 camera-only motion A/B. Private NRD CommonSettings adapter.
// 8 is an EXISTING private relaxSpatialProbe lane, not a new Beauty V11 or bridge ABI.
// For STATIC objects only: world motion = 0 and NRD derives camera reprojection
// from current/previous matrices. Do not use for deforming/moving instances.
#include <cstdint>
namespace rw_rt6_nrd_camera_motion {
constexpr uint32_t kCameraOnlyWorldMode=8u;
constexpr bool enabled(uint32_t probe) noexcept {return probe==kCameraOnlyWorldMode;}
template<class CommonSettings>
void apply(CommonSettings& s,uint32_t probe,uint32_t width,uint32_t height) noexcept {
    const bool cameraOnly=enabled(probe);
    // Only Interactive uses 2.5D. IN_MV.z is already in metric metres,
    // matching the metric ViewZ and camera matrices. No UI/bridge ABI change.
    const bool interactive25D=probe==13u;
    s.motionVectorScale[0]=cameraOnly?0.0f:1.0f/float(width);
    s.motionVectorScale[1]=cameraOnly?0.0f:1.0f/float(height);
    s.motionVectorScale[2]=interactive25D?1.0f:0.0f;
    // NRD CommonSettings defaults are zero; explicitly pin the bias for QA147.
    if(cameraOnly){
        s.motionVectorBias[0]=0.0f;
        s.motionVectorBias[1]=0.0f;
        s.motionVectorBias[2]=0.0f;
    }
    s.isMotionVectorInWorldSpace=cameraOnly;
}
} // namespace rw_rt6_nrd_camera_motion
