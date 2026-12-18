#pragma once
#include "rw_typed_texture_carrier_v1.h"
#include <cstring>
#include <vector>
// Test-only bounded wire. No raw struct casts, offsets or path names in the wire.
namespace rw_bc7_corpus {
constexpr size_t max_bytes=16u*1024u*1024u;
constexpr uint32_t cases=24;
struct Case {uint32_t index,width,height;size_t block_offset,block_bytes,rgba_offset,rgba_bytes;};
inline bool parse(const uint8_t* data,size_t len,std::vector<Case>& out){
    if(!data||len<12||len>max_bytes||std::memcmp(data,"RWBC7Q01",8)!=0)return false;
    size_t pos=8;
    const auto take=[&](uint32_t& x){if(len-pos<4)return false;x=0;for(unsigned i=0;i<4;++i)x|=uint32_t(data[pos++])<<(8*i);return true;};
    uint32_t count=0;if(!take(count)||count!=cases)return false;
    std::vector<Case> result;result.reserve(cases);
    for(uint32_t i=0;i<count;++i){
        uint32_t index=0,w=0,h=0,b=0,r=0;
        if(!take(index)||!take(w)||!take(h)||!take(b)||!take(r)||index!=i||w!=(i<12?64u:128u)||h!=w)return false;
        rw_typed_texture::Layout layout{};
        if(!rw_typed_texture::plan_layout(13,w,h,max_bytes,max_bytes,layout)||layout.tight_bytes!=b)return false;
        uint64_t texels=0;for(uint32_t j=0;j<layout.count;++j)texels+=uint64_t(layout.mips[j].width)*layout.mips[j].height;
        if(r!=texels*4||b>len-pos)return false;
        const size_t bo=pos;pos+=b;if(r>len-pos)return false;
        const size_t ro=pos;pos+=r;
        for(size_t j=bo;j<ro;j+=16)if(data[j]==0)return false;
        result.push_back({index,w,h,bo,b,ro,r});
    }
    if(pos!=len)return false;
    out.swap(result);return true;
}
}
