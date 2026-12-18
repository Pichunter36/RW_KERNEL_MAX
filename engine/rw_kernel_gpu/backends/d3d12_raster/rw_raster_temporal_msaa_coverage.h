#pragma once
// RC62 AA1C-C: pure testable equivalent of PSResolveVelocity4 / PSResolveDepth.
// Representative velocity uses nearest covered 4x depth, NEVER averaged over edges.
#include <array>
#include <cmath>
#include <cstdint>
namespace rw_raster_temporal_msaa {
struct Selection {uint8_t covered=0u,closest_sample=0u;float depth=1.0f;};
inline Selection select(const std::array<float,4>& depths) noexcept {
    Selection s{};
    for(uint8_t i=0u;i<4u;++i){
        const float d=depths[i];
        if(std::isfinite(d)&&d>=0.0f&&d<0.99999f){
            ++s.covered;
            if(d<s.depth){s.depth=d;s.closest_sample=i;}
        }
    }
    return s;
}
inline bool valid(const Selection& s) noexcept {
    return s.covered<=4u&&s.closest_sample<4u&&
        (s.covered==0u?s.depth==1.0f:s.depth>=0.0f&&s.depth<0.99999f);
}
} // namespace rw_raster_temporal_msaa
