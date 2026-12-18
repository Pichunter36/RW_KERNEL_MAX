#pragma once
// RC83 RT2-B: RWIB mip0 luminance*solid-angle importance sampling.
// Private GPU backend module; no Pilot, editor, scene ABI or remote dependencies.
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <limits>
#include <stdexcept>
#include <vector>
namespace rw_rt2b {
static constexpr uint32_t kWidth=256u,kHeight=128u,kCount=kWidth*kHeight;
static constexpr float kPi=3.14159265358979323846f;
struct alignas(16) AliasEntry {
    float threshold=0.0f;
    uint32_t alias=0;
    float probability=0.0f;
    float solidAngle=0.0f;
};
static_assert(sizeof(AliasEntry)==16,"DXR StructuredBuffer alias stride");
inline float half_to_float(uint16_t value){
    const uint32_t sign=uint32_t(value&0x8000u)<<16u;
    uint32_t exponent=(value>>10u)&31u, mantissa=value&1023u;
    uint32_t bits;
    if(exponent==0u){
        if(mantissa==0u)bits=sign;
        else {
            int exp=-14;
            while((mantissa&1024u)==0u){mantissa<<=1u;--exp;}
            mantissa&=1023u;
            bits=sign|(uint32_t(exp+127)<<23u)|(mantissa<<13u);
        }
    }else if(exponent==31u)bits=sign|0x7f800000u|(mantissa<<13u);
    else bits=sign|((exponent+112u)<<23u)|(mantissa<<13u);
    float result=0.0f;std::memcpy(&result,&bits,sizeof(result));return result;
}
inline uint16_t read_half(const uint8_t* data){return uint16_t(uint32_t(data[0])|(uint32_t(data[1])<<8u));}
inline float texel_luminance(const uint8_t* pixel){
    const float r=half_to_float(read_half(pixel));
    const float g=half_to_float(read_half(pixel+2));
    const float b=half_to_float(read_half(pixel+4));
    if(!std::isfinite(r)||!std::isfinite(g)||!std::isfinite(b))
        throw std::runtime_error("RC83_RT2B_RWIB_NONFINITE_HDR");
    return std::max(0.0f,0.2126f*r+0.7152f*g+0.0722f*b);
}
inline std::vector<AliasEntry> build(const std::vector<uint8_t>& rwib){
    constexpr size_t kBytes=size_t(kCount)*8u;
    if(rwib.size()<kBytes)throw std::runtime_error("RC83_RT2B_RWIB_MIP0_MISSING");
    std::vector<double> weights(kCount);
    std::vector<AliasEntry> out(kCount);
    double sum=0.0;
    for(uint32_t y=0;y<kHeight;++y){
        const double a=double(kPi)*double(y)/double(kHeight);
        const double b=double(kPi)*double(y+1u)/double(kHeight);
        const double sa=2.0*double(kPi)/double(kWidth)*(std::cos(a)-std::cos(b));
        for(uint32_t x=0;x<kWidth;++x){
            const uint32_t i=y*kWidth+x;
            out[i].solidAngle=float(sa);
            weights[i]=double(texel_luminance(rwib.data()+size_t(i)*8u))*sa;
            sum+=weights[i];
        }
    }
    // Deterministic fallback when source HDR is fully black. Still a valid
    // full-sphere PDF; never make zero-weight cells unsampleable.
    if(!(sum>0.0)||!std::isfinite(sum)){
        sum=0.0;
        for(uint32_t i=0;i<kCount;++i){weights[i]=double(out[i].solidAngle);sum+=weights[i];}
    }
    // 1e-6 mixture with uniform solid-angle sampling gives full support.
    // MIS needs a strictly positive p_light for *any* BSDF miss direction.
    constexpr double floorMixture=1.0e-6;
    std::vector<double> scaled(kCount);
    // Do not name these `small`: Windows RPC headers define `small` as `char`,
    // and the macro is active in the production D3D12 translation unit.
    std::vector<uint32_t> underfullIndices,overfullIndices;
    underfullIndices.reserve(kCount);overfullIndices.reserve(kCount);
    for(uint32_t i=0;i<kCount;++i){
        const double p=(1.0-floorMixture)*(weights[i]/sum)+
             floorMixture*double(out[i].solidAngle)/(4.0*double(kPi));
        out[i].probability=float(p);
        scaled[i]=p*double(kCount);
        (scaled[i]<1.0?underfullIndices:overfullIndices).push_back(i);
    }
    while(!underfullIndices.empty()&&!overfullIndices.empty()){
        const uint32_t s=underfullIndices.back();underfullIndices.pop_back();
        const uint32_t l=overfullIndices.back();overfullIndices.pop_back();
        out[s].threshold=float(std::clamp(scaled[s],0.0,1.0));
        out[s].alias=l;
        scaled[l]=scaled[l]+scaled[s]-1.0;
        (scaled[l]<1.0?underfullIndices:overfullIndices).push_back(l);
    }
    for(uint32_t i:underfullIndices){out[i].threshold=1.0f;out[i].alias=i;}
    for(uint32_t i:overfullIndices){out[i].threshold=1.0f;out[i].alias=i;}
    return out;
}
inline double pdf_solid_angle(const std::vector<AliasEntry>& table,uint32_t index){
    return double(table.at(index).probability)/double(table.at(index).solidAngle);
}
} // namespace rw_rt2b
