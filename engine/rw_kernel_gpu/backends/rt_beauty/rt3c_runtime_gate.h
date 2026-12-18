#pragma once
// RC83 RT3C1 renderer-private staged acceptance policy. This policy never
// marks a denoiser as executed from merely finding vendor DLLs/headers.
// No public ABI, no vendor API, no editor, no Windows headers.
#include <cstdint>
namespace rw_rt3c {
enum class Readiness : uint8_t { MissingSources, SourcesValid, VendorBinariesLinked,
    RelaxInstanceCreated, InputSignalsCalibrated, GpuDispatchConfirmed };
struct NativeAcceptance {
    bool nrd418=false;
    bool nri191=false;
    bool actualBinariesLinked=false;
    bool relaxInstanceCreated=false;
    bool materialDemodulationValidated=false;
    bool secondaryHitDistancesValidated=false;
    bool motionAndHistoryValidated=false;
    bool sameDeviceCommandList=false;
    bool gpuRelaxDispatchConfirmed=false;
};
inline Readiness classify(const NativeAcceptance& a) noexcept {
    if(!a.nrd418 || !a.nri191) return Readiness::MissingSources;
    if(!a.actualBinariesLinked) return Readiness::SourcesValid;
    if(!a.relaxInstanceCreated) return Readiness::VendorBinariesLinked;
    if(!a.materialDemodulationValidated || !a.secondaryHitDistancesValidated ||
       !a.motionAndHistoryValidated) return Readiness::RelaxInstanceCreated;
    if(!a.sameDeviceCommandList || !a.gpuRelaxDispatchConfirmed)
        return Readiness::InputSignalsCalibrated;
    return Readiness::GpuDispatchConfirmed;
}
inline bool fullNrdReady(const NativeAcceptance& a) noexcept {
    return classify(a)==Readiness::GpuDispatchConfirmed;
}
inline NativeAcceptance currentRt3c1State() noexcept {
    NativeAcceptance a{};
    // Runtime vendor instance is only proven by the Windows smoke process.
    // No GPU inputs/calibration/dispatch are claimed in RT3C1.
    return a;
}
}
