#pragma once
// RC83 RT3C2A — renderer-private NRD front-end acceptance gate.
// NOT a public RW ABI; NEVER equate prepared AOVs with GPU RELAX execution.
#include <cmath>
#include <cstdint>
namespace rw_rt3c2 {
struct Provenance {
    bool vendorNrd418ShaderHelpers=false;
    bool materialFactorDemodulation=false;
    bool separateDiffuseAndSpecular=false;
    bool firstSecondaryDiffuseQuery=false;
    bool firstSecondarySpecularQuery=false;
    bool primaryDistanceExcluded=false;
    bool normalEncodingMatchesVendor=false;
    bool historyAndJitterValidated=false;
    bool borrowedSharedDevice=false;
    bool gpuRelaxExecuted=false;
    bool compositorRemodulationValidated=false;
};
inline bool frontEndReady(const Provenance& p) noexcept {
    return p.vendorNrd418ShaderHelpers && p.materialFactorDemodulation &&
        p.separateDiffuseAndSpecular && p.firstSecondaryDiffuseQuery &&
        p.firstSecondarySpecularQuery && p.primaryDistanceExcluded &&
        p.normalEncodingMatchesVendor && p.borrowedSharedDevice;
}
inline bool fullDenoiseReady(const Provenance& p) noexcept {
    return frontEndReady(p) && p.historyAndJitterValidated &&
        p.gpuRelaxExecuted && p.compositorRemodulationValidated;
}
struct CalibrationScope {bool hdrEnvironment=false;bool clearcoat=false;bool motionVectorsPixels=true;};
inline bool supported(const CalibrationScope& s) noexcept {
    // Studio LIGHTS are non-photometric; clearcoat lacks a matched demod layer.
    return s.hdrEnvironment && !s.clearcoat && s.motionVectorsPixels;
}
inline bool validSecondHitDistance(float hitT,bool firstSecondarySegment) noexcept {
    // Misses are represented by zero; no negative, NaN, or primary hit T.
    return firstSecondarySegment && std::isfinite(hitT) && hitT>=0.0f && hitT<=65504.0f;
}
inline constexpr bool kRelaxGpuExecuted=false;
}
