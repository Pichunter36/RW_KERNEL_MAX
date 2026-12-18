#pragma once
// RC61 AA1C/B — opt-in primary Beauty projection jitter and fail-closed gating.
// Never modifies public V1 draw camera, CAD picking, technical passes, RTAS or
// accepted previous VP. Velocity is explicitly unjittered pixel delta.
#include "rw_raster_temporal_foundation.h"
#include <array>
#include <cstdint>
namespace rw_raster_temporal_jitter {
enum class Reason:uint8_t { Active, NoMetadata, UnsupportedMode, MSAA4,
    PostEffects, Diagnostics, InvalidCamera };
inline const char* reason_name(Reason r) noexcept {
    switch(r){
    case Reason::Active:return "ACTIVE";
    case Reason::NoMetadata:return "NO_TEMPORAL_METADATA";
    case Reason::UnsupportedMode:return "NON_BEAUTY";
    case Reason::MSAA4:return "MSAA4_COVERAGE_PENDING";
    case Reason::PostEffects:return "POST_EFFECTS_PENDING";
    case Reason::Diagnostics:return "HDRI_DIAGNOSTIC";
    case Reason::InvalidCamera:return "INVALID_CAMERA";
    }
    return "UNKNOWN";
}
struct Plan {
    Reason reason=Reason::NoMetadata;
    bool active=false;
    std::array<float,16> jittered_vp{};
    std::array<float,2> jitter_px{},jitter_ndc{};
};
inline Plan plan(const std::array<float,16>& unjittered,
     uint32_t width,uint32_t height,bool has_metadata,uint64_t host_sequence,
     bool temporal_reset,bool beauty,bool msaa4,bool ao,bool reflections,
     bool shadows,bool hdri_diagnostic,bool allow_msaa_coverage=false) noexcept {
    Plan p{};p.jittered_vp=unjittered;
    if(!beauty)p.reason=Reason::UnsupportedMode;
    else if(!has_metadata)p.reason=Reason::NoMetadata;
    else if(msaa4&&!allow_msaa_coverage)p.reason=Reason::MSAA4;
    else if(ao||reflections||shadows)p.reason=Reason::PostEffects;
    else if(hdri_diagnostic)p.reason=Reason::Diagnostics;
    else if(!rw_raster_temporal::valid_extent({width,height})||
            !rw_raster_temporal::valid_camera(unjittered))
        p.reason=Reason::InvalidCamera;
    else {
        p.reason=Reason::Active;p.active=true;
        // Use Host frame ID; no GPU-owned history is committed before Gateway ACK.
        const uint64_t phase=temporal_reset?0u:host_sequence;
        p.jitter_px=rw_raster_temporal::jitter_px(phase);
        p.jitter_ndc={2.f*p.jitter_px[0]/float(width),
                     -2.f*p.jitter_px[1]/float(height)};
        p.jittered_vp=rw_raster_temporal::jitter_projection(unjittered,p.jitter_ndc);
    }
    return p;
}
} // namespace rw_raster_temporal_jitter
