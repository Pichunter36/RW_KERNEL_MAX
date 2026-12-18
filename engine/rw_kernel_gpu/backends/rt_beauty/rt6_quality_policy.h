#pragma once
// RT6-2A: one stochastic path sample per pixel for each successful DispatchRays.
// RT6-2B1 adds real 1..3 indirect; S20E-LINEAR extends to 1..5 segments; RT6-2B2 adds a native
// DXR/NRD internal resolution choice with full-resolution GPU composition.
#include <cstdint>
namespace rw_rt6_quality {
enum Preset : std::uint32_t { Fast=0, Preview=1, Balanced=2, High=3, Ultra=4, Custom=5 };
constexpr std::uint32_t target(std::uint32_t preset) noexcept {
 switch(preset){case Fast:return 16;case Preview:return 32;case Balanced:return 128;
 case High:return 512;case Ultra:return 2048;default:return 0;}
}
constexpr bool valid(std::uint32_t preset,std::uint32_t target_spp) noexcept {
 return preset<=Ultra && target_spp==target(preset);
}
constexpr bool valid_custom_spp(std::uint32_t n) noexcept {return n>=16u&&n<=2048u&&n%16u==0u;}
constexpr bool valid_v10(std::uint32_t preset,std::uint32_t n) noexcept {
 return (preset==Custom&&valid_custom_spp(n))||(preset<=Ultra&&valid(preset,n));
}
constexpr bool valid_final_spp(std::uint32_t n) noexcept {return n>=16u&&n<=16384u&&n%16u==0u;}
constexpr std::uint32_t kFinalMaxDepth=12u;
constexpr bool valid_final_depth(std::uint32_t n) noexcept{return n>=1u&&n<=kFinalMaxDepth;}
// Primary + indirect segments + one terminal shadow ray. No extra recursion
// for an optional diagnostic probe: its TraceRay is sequential, not nested.
constexpr std::uint32_t final_recursion_depth(std::uint32_t n) noexcept{return valid_final_depth(n)?n+2u:0u;}
constexpr bool final_long_path(std::uint32_t n) noexcept{return valid_final_depth(n)&&n>5u;}
// Independent thinning of the existing BSDF estimator, after depth 3.
constexpr float final_continuation(std::uint32_t maximum,std::uint32_t depth) noexcept{
 return final_long_path(maximum)&&depth>=4u&&depth<maximum?0.8f:1.0f;
}
// Maximum indirect bounce/segment count after the primary ray.
// Lower presets reduce actual TraceRay recursion workload.
constexpr std::uint32_t depth(std::uint32_t preset) noexcept {
 switch(preset){case Fast:case Preview:return 1u;case Balanced:return 2u;
 case High:case Ultra:return 3u;default:return 0u;}
}
constexpr bool valid_depth(std::uint32_t value) noexcept {
 return value>=1u&&value<=5u;
}
// Captured opaque GAS uses the same canonical FINAL estimator, with a
// separately admitted long-recursion state object and matching SBT.
constexpr bool gas_final_supported(std::uint32_t depth,bool /*adaptive*/) noexcept {
 return valid_final_depth(depth);
}
constexpr bool valid_scale(std::uint32_t percent) noexcept {
 return percent==50u||percent==75u||percent==100u;
}
constexpr std::uint32_t internal_extent(std::uint32_t native,std::uint32_t percent) noexcept {
 return valid_scale(percent)?std::uint32_t((std::uint64_t(native)*percent+99u)/100u):0u;
}
constexpr bool converged(std::uint32_t accumulated,std::uint32_t target_spp) noexcept {
 return target_spp>0 && accumulated>=target_spp;
}
// WB37: one native execution policy. The qualified model is selected by
// ordinary opaque FINAL/HDRI scope, never by an authored diagnostic switch.
// The same estimator is used for uniform and adaptive accumulation.
enum class SurfaceMode { Existing, Generalized, QaEnabled, QaDisabled, Invalid };
constexpr SurfaceMode surface_mode(bool scope,bool adaptive,bool authorized,wchar_t request) noexcept {
 if(authorized&&request==L'1')return scope&&!adaptive?SurfaceMode::QaEnabled:SurfaceMode::Invalid;
 if(!scope)return SurfaceMode::Existing;
 if(authorized&&request==L'0')return SurfaceMode::QaDisabled;
 return SurfaceMode::Generalized;
}
constexpr bool surface_compensated(SurfaceMode mode) noexcept {
 return mode==SurfaceMode::Generalized||mode==SurfaceMode::QaEnabled;
}
constexpr const char* surface_mode_name(SurfaceMode mode) noexcept {
 switch(mode){case SurfaceMode::Generalized:return "production";case SurfaceMode::QaEnabled:return "qa-on";
 case SurfaceMode::QaDisabled:return "qa-off";case SurfaceMode::Existing:return "existing";default:return "invalid";}
}
static_assert(target(Fast)==16&&target(Ultra)==2048,"RT6 quality policy");
}
