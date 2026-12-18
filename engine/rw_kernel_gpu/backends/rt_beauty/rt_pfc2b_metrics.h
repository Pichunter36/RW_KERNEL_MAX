#pragma once
// S20F63 PFC-2B: portable analysis of *fenced* linear HDR ROI values.
// Statistics never modify physical GPU accumulation or reconstruction.
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <vector>
namespace rw_pfc2b {
inline float fp16_to_fp32(uint16_t bits) noexcept {
    const uint32_t sign=uint32_t(bits&0x8000u)<<16;
    const uint32_t exponent=(bits>>10)&31u;
    const uint32_t fraction=bits&1023u;
    uint32_t raw=0;
    if(exponent==31u)raw=sign|0x7f800000u|(fraction<<13);
    else if(exponent==0u){
        if(!fraction)raw=sign;
        else {
            uint32_t f=fraction;int e=-14;
            while((f&0x400u)==0){f<<=1;--e;}
            raw=sign|(uint32_t(e+127)<<23)|((f&1023u)<<13);
        }
    }else raw=sign|((exponent+112u)<<23)|(fraction<<13);
    float value=0;std::memcpy(&value,&raw,sizeof(value));return value;
}
struct Stats {
    uint64_t total=0,finite=0,nonfinite=0,negative=0,above1=0,above10=0,above100=0;
    double min=0,mean=0,max=0,p50=0,p95=0,p99=0;
};
inline Stats summarize(const std::vector<float>& samples) {
    Stats s{};s.total=samples.size();
    std::vector<float> values;values.reserve(samples.size());
    double sum=0;
    for(float v:samples){
        if(!std::isfinite(v)){++s.nonfinite;continue;}
        ++s.finite;s.negative+=(v<0);s.above1+=(v>1);s.above10+=(v>10);s.above100+=(v>100);
        values.push_back(v);sum+=double(v);
    }
    if(values.empty())return s;
    std::sort(values.begin(),values.end());
    s.min=values.front();s.max=values.back();s.mean=sum/double(values.size());
    const auto q=[&](double x){return double(values[size_t(double(values.size()-1)*x)]);};
    s.p50=q(0.50);s.p95=q(0.95);s.p99=q(0.99);return s;
}
inline float luminance(float r,float g,float b) noexcept {
    return 0.2126f*r+0.7152f*g+0.0722f*b;
}
}
