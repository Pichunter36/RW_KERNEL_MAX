#pragma once
// RC75 / AA2-S1C. Pure acceptance policy, never a claim about runtime GPU output.
#include <cstdint>
namespace rw_raster_nvidia {
// RW internal RC59/RC60 velocity is currentPx - previousPx (+X right, +Y down).
// DLSS/DLAA expects current-to-previous displacement (previousPx - currentPx).
// Apply the sign conversion ONLY in the NVIDIA adapter: RC65/66 internal TAA
// consumes the original texture and must keep its existing convention.
struct SdkMotionScale { float x=0.f, y=0.f; };
constexpr SdkMotionScale sdk_motion_scale(uint32_t width,uint32_t height) noexcept {
    return {width ? -1.f / float(width) : 0.f,
            height ? -1.f / float(height) : 0.f};
}
// S121: DXR samples at pixel center + J, whereas RR expects projected
// image displacement (-J). Keep ray and geometric motion conventions intact.
struct RrSdkJitter { float x,y; };
constexpr RrSdkJitter rr_sdk_jitter(float ray_x,float ray_y) noexcept {
    return {-ray_x,-ray_y};
}
enum class FrameDecision : uint8_t {
    Disabled, PresentNotAttested, MissingCamera, InvalidInputs, ReadyForSdkCall
};
struct FramePolicy {
    bool evaluate_opt_in=false, present_common_manual_attested=false;
    bool gate_ready=false, camera_projection_supported=false;
    bool velocity_rendered=false, viewport_exact=true;
    uint32_t width=0,height=0;
};
constexpr FrameDecision frame_decision(FramePolicy f) noexcept {
    if(!f.evaluate_opt_in)return FrameDecision::Disabled;
    if(!f.present_common_manual_attested)return FrameDecision::PresentNotAttested;
    if(!f.gate_ready||!f.viewport_exact)return FrameDecision::InvalidInputs;
    if(!f.camera_projection_supported)return FrameDecision::MissingCamera;
    if(!f.velocity_rendered||!f.width||!f.height||f.width>8192||f.height>8192||
       uint64_t(f.width)*f.height>16777216ULL)return FrameDecision::InvalidInputs;
    return FrameDecision::ReadyForSdkCall;
}
constexpr const char* frame_decision_name(FrameDecision v) noexcept {
    switch(v){
    case FrameDecision::Disabled:return "GPU_EVALUATION_NOT_OPTED_IN";
    case FrameDecision::PresentNotAttested:return "PRESENT_COMMON_MANUAL_ATTESTATION_REQUIRED";
    case FrameDecision::MissingCamera:return "NVIDIA_CAMERA_PROJECTION_UNSUPPORTED";
    case FrameDecision::InvalidInputs:return "NVIDIA_GPU_INPUT_CONTRACT_INVALID";
    case FrameDecision::ReadyForSdkCall:return "READY_FOR_SL_EVALUATE_NOT_GPU_ACCEPTED";
    }
    return "INVALID_FRAME_DECISION";
}
} // namespace rw_raster_nvidia
