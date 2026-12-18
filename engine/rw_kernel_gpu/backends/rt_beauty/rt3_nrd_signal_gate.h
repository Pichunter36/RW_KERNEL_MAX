#pragma once
// RC83-RT3A: renderer-private fail-closed NRD signal readiness gate.
// This is NOT the NRD SDK, not a public RW wire ABI, and NOT a denoiser.
// The accepted RT2B combined HDR output alone must never pass this gate.
#include <cstdint>
#include <string>
#include <vector>

namespace rw_rt3 {

// Stable private meaning. Actual DXGI formats, encoding and NRD binding are
// verified against the installed vendor library in the RT3B integration.
struct InputSignals {
    uint32_t width=0;
    uint32_t height=0;
    bool borrowedD3D12Device=false;
    bool borrowedCommandList=false;
    bool combinedHdrAvailable=false;
    bool diffuseRadianceHitT=false;
    bool specularRadianceHitT=false;
    bool normalRoughness=false;
    bool linearViewZ=false;
    bool motionVectors=false;
    bool currentWorldToClip=false;
    bool previousWorldToClip=false;
    bool cameraJitterKnown=false;
    bool correctRadianceDemodulation=false;
    bool resourceStatesKnown=false;
};

enum class TemporalDecision : uint8_t { CLEAR_AND_RESTART, CONTINUE };

struct HistoryIdentity {
    uint64_t sceneRevision=0;
    uint64_t materialRevision=0;
    uint64_t lightingRevision=0;
    uint64_t environmentRevision=0;
    uint64_t topologyHash=0;
    uint32_t width=0;
    uint32_t height=0;
};

struct HistoryTracker {
    bool hasPrevious=false;
    HistoryIdentity previous{};
    // Camera motion is NOT itself a reason to reset NRD temporal history, if
    // valid reprojection + jitter are available. RT2B path-trace accumulation
    // currently has its own stricter reset policy; do not conflate them.
    TemporalDecision advance(const HistoryIdentity& now,bool validReprojection){
        bool compatible=hasPrevious && validReprojection &&
            previous.sceneRevision==now.sceneRevision &&
            previous.materialRevision==now.materialRevision &&
            previous.lightingRevision==now.lightingRevision &&
            previous.environmentRevision==now.environmentRevision &&
            previous.topologyHash==now.topologyHash &&
            previous.width==now.width && previous.height==now.height;
        previous=now;
        hasPrevious=true;
        return compatible?TemporalDecision::CONTINUE:TemporalDecision::CLEAR_AND_RESTART;
    }
    void invalidate(){hasPrevious=false;}
};

inline std::vector<std::string> missingRequiredSignals(const InputSignals& s){
    std::vector<std::string> missing;
    if(!s.width || !s.height || uint64_t(s.width)*s.height>16'777'216ull)missing.emplace_back("EXTENT_INVALID");
    if(!s.borrowedD3D12Device)missing.emplace_back("BORROWED_D3D12_DEVICE");
    if(!s.borrowedCommandList)missing.emplace_back("BORROWED_COMMAND_LIST");
    if(!s.diffuseRadianceHitT)missing.emplace_back("IN_DIFF_RADIANCE_HITDIST");
    if(!s.specularRadianceHitT)missing.emplace_back("IN_SPEC_RADIANCE_HITDIST");
    if(!s.normalRoughness)missing.emplace_back("IN_NORMAL_ROUGHNESS");
    if(!s.linearViewZ)missing.emplace_back("IN_VIEWZ_LINEAR");
    if(!s.motionVectors)missing.emplace_back("IN_MV_CORRECT_UNITS");
    if(!s.currentWorldToClip)missing.emplace_back("CURRENT_WORLD_TO_CLIP");
    if(!s.previousWorldToClip)missing.emplace_back("PREVIOUS_WORLD_TO_CLIP");
    if(!s.cameraJitterKnown)missing.emplace_back("CAMERA_JITTER_CONVENTION");
    if(!s.correctRadianceDemodulation)missing.emplace_back("RADIANCE_MATERIAL_DEMODULATION");
    if(!s.resourceStatesKnown)missing.emplace_back("RESOURCE_STATE_TRACKING");
    return missing;
}
inline bool readyForNrd(const InputSignals& s){return missingRequiredSignals(s).empty();}

// RC83-RT3B signals are physically generated GPU buffers, but not vendor-
// calibrated demodulated radiance. This is intentionally NOT NRD-ready.
inline InputSignals currentRt3bInputs(uint32_t w,uint32_t h){
    InputSignals s{};
    s.width=w;s.height=h;s.borrowedD3D12Device=true;
    s.borrowedCommandList=true;s.combinedHdrAvailable=true;
    s.diffuseRadianceHitT=true;s.specularRadianceHitT=true;
    s.normalRoughness=true;s.linearViewZ=true;
    s.motionVectors=true;s.currentWorldToClip=true;s.previousWorldToClip=true;
    s.cameraJitterKnown=true;s.resourceStatesKnown=true;
    s.correctRadianceDemodulation=false; // must be validated with RELAX
    return s;
}

// Current accepted RT2B condition: full-screen combined radiance is available,
// but it is *not* equivalent to separate NRD radiance+hitT inputs.
inline InputSignals currentRt2bInputs(uint32_t w,uint32_t h){
    InputSignals s{};
    s.width=w;s.height=h;s.borrowedD3D12Device=true;
    s.borrowedCommandList=true;s.combinedHdrAvailable=true;
    return s;
}
}
