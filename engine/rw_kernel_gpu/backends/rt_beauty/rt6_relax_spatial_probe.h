#pragma once
// RC88-S8 / RT6-2C2C: diagnostic-only RELAX spatial isolation policy.
// No NVIDIA headers or public RW ABI. Mode 0 must preserve SDK defaults.
#include <cstdint>
namespace rw_rt6_relax_spatial_probe {
// RT_INTERACTIVE_0D: private 13 = production metric RELAX plus 2.5D motion.
constexpr uint32_t kInteractive25DMotion=13u;
constexpr bool valid(uint32_t mode) noexcept {
    // Private 14 = Interactive Anti-Firefly on base 13;
    // private 15 = Progressive Anti-Firefly on base 9.
    return mode<=12u || mode==kInteractive25DMotion || mode==14u || mode==15u;
}
template<class RelaxSettings>
void apply(uint32_t mode,RelaxSettings& settings) noexcept {
    // Caller fails closed on invalid mode before applying settings.
    if(mode==1u||mode==2u) settings.specularPrepassBlurRadius=0.0f;
    if(mode==2u) settings.atrousIterationNum=2u; // NVIDIA RELAX 4.18 documented minimum
    // 3: S18 RELAX temporal cap; spatial behavior stays at SDK defaults.
    if(mode==3u) {
        settings.diffuseMaxAccumulatedFrameNum=8u;
        settings.specularMaxAccumulatedFrameNum=8u;
    }
    // S20E_12 A/B: keep spatial stages, hitT and sample sequence unchanged.
    // Do not confuse a maximum history LENGTH with a per-frame NRD reset.
    if(mode==4u || mode==5u || mode==6u){
        const uint32_t cap=mode==4u?4u:(mode==5u?8u:16u);
        settings.diffuseMaxAccumulatedFrameNum=cap;
        settings.specularMaxAccumulatedFrameNum=cap;
    }
    // Mode 8 is reserved for camera-only WORLD motion; spatial NRD defaults remain intact.
    if(mode==7u){
        // Isolate SPECULAR temporal tracking while leaving diffuse at default.
        settings.specularMaxAccumulatedFrameNum=4u;
    }
}
} // namespace rw_rt6_relax_spatial_probe
