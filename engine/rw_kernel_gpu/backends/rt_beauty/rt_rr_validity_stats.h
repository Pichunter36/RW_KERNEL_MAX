#pragma once
#include <cstdint>
#include <cstring>
namespace rw_rr_validity {
// Counts are independent flags (not exclusive categories). Never infer SDK
// quality from these counters: they describe the producer before evaluation.
struct Stats {
    uint64_t pixels=0,primary=0,motion=0,sky=0,spec=0,missing=0;
    uint64_t badMaterialIndex=0,badRadiance=0,badNormal=0,badDepth=0,badMotion=0,badMaterial=0;
    void add(uint32_t v) noexcept {
        ++pixels;primary+=(v&1u)!=0;motion+=(v&2u)!=0;sky+=(v&4u)!=0;spec+=(v&8u)!=0;
        missing+=v==0;badMaterialIndex+=(v&16u)!=0;badRadiance+=(v&32u)!=0;
        badNormal+=(v&64u)!=0;badDepth+=(v&128u)!=0;badMotion+=(v&256u)!=0;badMaterial+=(v&512u)!=0;
    }
};
inline Stats count(const void* bytes,uint32_t width,uint32_t height,uint32_t rowPitch) noexcept {
    Stats result{};
    if(!bytes||!width||!height||uint64_t(width)*4u>rowPitch)return result;
    const auto* base=static_cast<const unsigned char*>(bytes);
    for(uint32_t y=0;y<height;++y)for(uint32_t x=0;x<width;++x){
        uint32_t v=0;std::memcpy(&v,base+uint64_t(y)*rowPitch+uint64_t(x)*4u,4u);result.add(v);
    }
    return result;
}
}
