#pragma once
// RW_KERNEL_GPU RT reconstruction contract 0.2 (RC88-S20B).
// Private GPU-only; independent of kernel semantic modeling and editor.
#include <cstdint>
#include "rt_interactive_modes_policy.h"
namespace rw_rt_reconstruction {
enum class Backend : uint32_t { Relax=0, Reblur=1, RwSpatial=2, RawFp32=3, DlssRr=4 };
constexpr uint32_t kReblurView=105, kRwSpatialView=106, kRawFp32View=107;
constexpr uint32_t kReblurMeanView=108,kReblurDeltaView=109;
constexpr uint32_t kContactDirectView=110,kContactIndirectView=111;
constexpr uint32_t kContactNoShadowView=112,kContactGeomBiasView=113;
constexpr uint32_t kContactSecondaryNoShadowView=114,kContactAllBounceGeomBiasView=115;
constexpr uint32_t kTerminalNeeView=116,kTerminalNeeOnlyView=117,kSecondaryBlockerView=118;
constexpr uint32_t kMatchedStudioNeeView=119,kMatchedHdriNeeView=120;
// S20E-2E-A: non-production geometry-side light transport A/B.
constexpr uint32_t kBsdfGeomHemiView=121,kNeeGeomHemiView=122;
constexpr uint32_t kBothGeomHemiView=123,kGeomHemiEventMapView=124;
constexpr uint32_t kPhysicalFp32MeanView=125;
// S20E-PATH-1: RAW vendor-neutral path correctness candidates/telemetry.
constexpr uint32_t kCorrectedTerminalNeeView=126,kPathFrontBackView=127;
constexpr uint32_t kPathVisibilityView=128,kPathRadiancePrimaryView=129;
constexpr uint32_t kPathRadianceDepth1View=130,kPathRadianceDepth2PlusView=131;
constexpr uint32_t kScaleAwareBiasView=132;
// S20E_9: QA133 is the original per-dispatch REBLUR input retained as A/B.
constexpr uint32_t kReblurSingleSampleReferenceView=133;
// S20E_10: RELAX input/gate A/B and hybrid RW canonical edge guard.
constexpr uint32_t kRelaxMeanOriginalView=134;
constexpr uint32_t kRelaxMeanGateOffView=135;
constexpr uint32_t kRelaxMeanEdgeGuardView=136;
// S20E_11: three causal, mutually exclusive RELAX internal-stage probes.
constexpr uint32_t kRelaxNoSpecularPrepassView=137;
constexpr uint32_t kRelaxResetEveryDispatchView=138;
constexpr uint32_t kRelaxProgressiveHitTView=139;
// S20E_12: causal temporal A/B, lobe-specific guide probe, and NVIDIA validation.
constexpr uint32_t kRelaxHistory4View=140,kRelaxHistory8View=141;
constexpr uint32_t kRelaxHistory16View=142,kRelaxSpecHistory4View=143;
constexpr uint32_t kRelaxLobeHitTView=144,kRelaxNrdValidationView=145;
constexpr uint32_t kRelaxSingleSampleHistory8View=146;
constexpr uint32_t kRelaxCameraOnlyReprojectionView=147;
constexpr uint32_t kRelaxMetricSpaceProbeView=148;
// S20E_18: normal full-screen coherent metre RELAX. QA148 is kept as a
// four-panel forensic A/B; all other reconstructions remain in world mm.
constexpr uint32_t kRelaxMetricProductionCandidateView=152;
// S20F53: Progressive 0P2 isolated specular VNDF / Studio rectangle A/B.
constexpr uint32_t kProgressiveSpecularParityTestView=157;
// S20F54 0P3: same QA157 specular rays, but CURRENT RGB/paired hitT to RELAX.
constexpr uint32_t kProgressivePairedCurrentSampleView=158;
// S20F55 0P3-2 hybrid: same paired NRD input, guide-clipped FP32 mean after NRD.
constexpr uint32_t kProgressiveStudioSampleHybridView=159;
constexpr uint32_t kProgressiveStudioFireflyDiagnosticView=160;
constexpr uint32_t kProgressiveStudioSignalSeparationView=161;
constexpr bool is_relax_lab(uint32_t view) noexcept {return view>=134u && view<=152u;}
constexpr bool is_reblur(uint32_t view) noexcept {return view==105u||view==108u||view==109u||view==133u||rw_rt_modes::reblur(view);}
constexpr bool is_raw_contact(uint32_t view) noexcept {return view>=110u&&view<=132u;}
constexpr Backend from_view(uint32_t view) noexcept {
    return rw_rt_modes::rr(view)?Backend::DlssRr:
           is_reblur(view)?Backend::Reblur:
           is_raw_contact(view)?Backend::RawFp32:
           view==kRwSpatialView?Backend::RwSpatial:
           view==kRawFp32View?Backend::RawFp32:Backend::Relax;
}
// Infrastructure stage: no SDK evaluation until the integration gate is accepted.
constexpr bool rr_activation_available() noexcept {return true;}
constexpr bool external(Backend backend) noexcept {return backend==Backend::Relax||backend==Backend::Reblur;}
// RW geometry units are millimeters. NRD's default hit-distance A=3m => 3000mm.
// The HLSL frontend and nrd::ReblurSettings must use the same A/B/C.
constexpr float kReblurHitA=3000.0f;
constexpr float kReblurHitB=0.1f;
constexpr float kReblurHitC=20.0f;
// S20B physical GPU-owned guide/identity sidecars (u12..u15):
//  u12 RGBA32F: world shading normal xyz, roughness w (NO NVIDIA packing)
//  u13 RGBA32F: world geometric normal xyz, primary polygon ViewZ w (mm)
//  u14 R32_UINT: primary InstanceID, UINT32_MAX for sky
//  u15 RG32F: raw first-secondary diffuse/spec hit distance (mm)
//  linear demodulated radiance already stored in GPU-owned FP32 mean u10/u11;
//  this is not yet a complete *per-dispatch* vendor-neutral radiance source.
// Canonical logical RT sample, before any vendor packing: two independent
// DEMODULATED linear radiances, roughness, world-space shading normal,
// primary linear +Z ViewZ (millimeters), pixel-space previous-current MV,
// and first-secondary hit distances in scene units.
// The AOVs can be stored in typed GPU textures; no CPU readback is required.
struct SampleDesc {
    uint32_t width=0,height=0,sampleIndex=0,resetEpoch=0;
    Backend backend=Backend::Relax;
};
static_assert(from_view(0)==Backend::Relax);
static_assert(from_view(kProgressiveSpecularParityTestView)==Backend::Relax);
static_assert(from_view(kProgressivePairedCurrentSampleView)==Backend::Relax);
static_assert(from_view(kRawFp32View)==Backend::RawFp32);
static_assert(from_view(kReblurSingleSampleReferenceView)==Backend::Reblur);
static_assert(from_view(kRelaxMeanOriginalView)==Backend::Relax &&
    from_view(kRelaxMeanGateOffView)==Backend::Relax &&
    from_view(kRelaxMeanEdgeGuardView)==Backend::Relax &&
    from_view(kRelaxNoSpecularPrepassView)==Backend::Relax &&
    from_view(kRelaxResetEveryDispatchView)==Backend::Relax &&
    from_view(kRelaxProgressiveHitTView)==Backend::Relax &&
    from_view(kRelaxHistory4View)==Backend::Relax &&
    from_view(kRelaxHistory8View)==Backend::Relax &&
    from_view(kRelaxHistory16View)==Backend::Relax &&
    from_view(kRelaxSpecHistory4View)==Backend::Relax &&
    from_view(kRelaxLobeHitTView)==Backend::Relax &&
    from_view(kRelaxNrdValidationView)==Backend::Relax &&
    from_view(kRelaxSingleSampleHistory8View)==Backend::Relax &&
    from_view(kRelaxMetricProductionCandidateView)==Backend::Relax);
static_assert(from_view(kMatchedStudioNeeView)==Backend::RawFp32 && from_view(kMatchedHdriNeeView)==Backend::RawFp32);
static_assert(from_view(kBsdfGeomHemiView)==Backend::RawFp32 &&
    from_view(kNeeGeomHemiView)==Backend::RawFp32 &&
    from_view(kBothGeomHemiView)==Backend::RawFp32 &&
    from_view(kGeomHemiEventMapView)==Backend::RawFp32);
static_assert(from_view(kPhysicalFp32MeanView)==Backend::RawFp32);
static_assert(from_view(kCorrectedTerminalNeeView)==Backend::RawFp32 &&
    from_view(kPathFrontBackView)==Backend::RawFp32 &&
    from_view(kPathVisibilityView)==Backend::RawFp32 &&
    from_view(kPathRadiancePrimaryView)==Backend::RawFp32 &&
    from_view(kPathRadianceDepth1View)==Backend::RawFp32 &&
    from_view(kPathRadianceDepth2PlusView)==Backend::RawFp32 &&
    from_view(kScaleAwareBiasView)==Backend::RawFp32);
static_assert(!external(Backend::RwSpatial) && !external(Backend::RawFp32));
} // namespace rw_rt_reconstruction

static_assert(rw_rt_reconstruction::from_view(165u)==rw_rt_reconstruction::Backend::Reblur &&
              rw_rt_reconstruction::from_view(168u)==rw_rt_reconstruction::Backend::Reblur);
