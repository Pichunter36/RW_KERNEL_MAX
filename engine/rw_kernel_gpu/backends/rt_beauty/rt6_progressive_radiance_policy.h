#pragma once
#include <array>
#include <cmath>
#include <cstdint>
namespace rw_rt6_accum {
struct Mean3 {std::array<float,3> rgb{};};
inline Mean3 advance(Mean3 old,Mean3 sample,uint32_t acceptedSamples){
    if(acceptedSamples>=65535u)return old;
    const float weight=1.0f/float(acceptedSamples+1u);
    for(unsigned i=0;i<3u;++i){
        if(!std::isfinite(sample.rgb[i])||sample.rgb[i]<0.f)return Mean3{};
        const float prev=acceptedSamples?old.rgb[i]:0.f;
        old.rgb[i]=prev+(sample.rgb[i]-prev)*weight;
    }
    return old;
}
inline constexpr bool diagnostic(uint32_t view){return view>=25u&&view<=27u;}
}
