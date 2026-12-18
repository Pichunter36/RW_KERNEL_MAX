#pragma once
// R8-RC71 / AA2-S1A: production-safe NVIDIA DLAA eligibility contract.
// No D3D12 or SDK dependency. Provider does not claim an evaluated image.
#include <cstdint>
namespace rw_raster_nvidia {
enum class DlaaGate : uint32_t {
    ReadyForSdkFrame = 0,
    NotRequested, SdkUnsupported, NotBeauty, MsaaUnresolved,
    MissingColor, MissingDepth, MissingVelocity, MissingJitter,
    MissingCameraMatrices, MissingPresentLifecycle, TemporalFallbackActive,
    InvalidExtent
};
struct DlaaInputs {
    bool requested=false, sdk_supported=false, beauty=false, msaa_off=false;
    bool color=false,depth=false,velocity=false,jitter=false;
    bool camera_matrices=false,present_lifecycle=false,temporal_fallback=false;
    uint32_t render_width=0,render_height=0,output_width=0,output_height=0;
};
constexpr DlaaGate check_dlaa(const DlaaInputs& p) noexcept {
    if(!p.requested)return DlaaGate::NotRequested;
    if(!p.sdk_supported)return DlaaGate::SdkUnsupported;
    if(!p.beauty)return DlaaGate::NotBeauty;
    if(!p.msaa_off)return DlaaGate::MsaaUnresolved;
    if(!p.color)return DlaaGate::MissingColor;
    if(!p.depth)return DlaaGate::MissingDepth;
    if(!p.velocity)return DlaaGate::MissingVelocity;
    if(!p.jitter)return DlaaGate::MissingJitter;
    if(!p.camera_matrices)return DlaaGate::MissingCameraMatrices;
    if(!p.present_lifecycle)return DlaaGate::MissingPresentLifecycle;
    if(p.temporal_fallback)return DlaaGate::TemporalFallbackActive;
    if(!p.render_width||!p.render_height||p.render_width!=p.output_width||p.render_height!=p.output_height)
        return DlaaGate::InvalidExtent;
    return DlaaGate::ReadyForSdkFrame;
}
constexpr const char* dlaa_gate_name(DlaaGate g) noexcept {
    switch(g){
    case DlaaGate::ReadyForSdkFrame:return "READY_FOR_SDK_FRAME_NOT_EVALUATED";
    case DlaaGate::NotRequested:return "DISABLED";
    case DlaaGate::SdkUnsupported:return "SDK_UNSUPPORTED";
    case DlaaGate::NotBeauty:return "BEAUTY_ONLY";
    case DlaaGate::MsaaUnresolved:return "MSAA4_INPUT_NOT_NORMALIZED";
    case DlaaGate::MissingColor:return "HDR_COLOR_MISSING";
    case DlaaGate::MissingDepth:return "DEPTH_MISSING";
    case DlaaGate::MissingVelocity:return "MOTION_VECTORS_MISSING";
    case DlaaGate::MissingJitter:return "JITTER_MISSING";
    case DlaaGate::MissingCameraMatrices:return "CAMERA_MATRICES_NOT_EXPORTED";
    case DlaaGate::MissingPresentLifecycle:return "STREAMLINE_PRESENT_HOOK_NOT_VERIFIED";
    case DlaaGate::TemporalFallbackActive:return "TEMPORAL_FALLBACK_ACTIVE";
    case DlaaGate::InvalidExtent:return "DLAA_OUTPUT_EXTENT_INVALID";
    }
    return "UNKNOWN";
}
} // namespace rw_raster_nvidia
