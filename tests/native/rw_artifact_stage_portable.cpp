#include "../../engine/rw_kernel_gpu/contracts/texture/rw_artifact_stage_v1.h"
#include <cassert>
#include <cstdio>
#include <vector>
using namespace rw_artifact_stage;
static void put32(std::vector<uint8_t>& b,uint32_t v) {for(unsigned i=0;i<4;++i)b.push_back(static_cast<uint8_t>(v>>(8*i)));}
static void put64(std::vector<uint8_t>& b,uint64_t v) {for(unsigned i=0;i<8;++i)b.push_back(static_cast<uint8_t>(v>>(8*i)));}
static std::vector<uint8_t> fixture(uint32_t f,uint32_t w,uint32_t h) {
    constexpr uint64_t budget=8ull<<20;Layout l{};assert(plan_layout(f,w,h,budget,budget,l));
    const uint32_t encoding=f==4||f==14?2u:f==1||f==5||f==7||f==8||f==11?3u:f==2||f==6||f==12?4u:1u;
    std::vector<uint8_t> b{'R','W','S','T','A','G','E','1'};
    for(uint32_t v:{carrier_version,72u,f,encoding,w,h,l.count,0u})put32(b,v);
    put64(b,l.tight_bytes);b.insert(b.end(),32,0xab);b.insert(b.end(),32,0x71);b.insert(b.end(),32,0x95);
    for(uint32_t i=0;i<l.count;++i){const auto& m=l.mips[i];for(uint32_t v:{m.level,m.width,m.height,m.row_count})put32(b,v);for(uint64_t v:{m.offset,m.row_bytes,m.byte_count})put64(b,v);}
    b.resize(b.size()+static_cast<size_t>(l.tight_bytes),0x40);return b;
}
int main(){
    constexpr uint64_t budget=8ull<<20;unsigned cases=0,negatives=0;
    for(uint32_t f=1;f<=14;++f){
        const uint32_t widths[]={7,1,257},heights[]={5,9,3},bw[]={4,12,260},bh[]={4,8,4};
        for(unsigned i=0;i<3;++i){
            auto b=fixture(f,f<11?widths[i]:bw[i],f<11?heights[i]:bh[i]);Packet p{};
            assert(parse_packet(b.data(),b.size(),budget,budget,p));assert(p.header.format==f);
            assert(p.payload==b.data()+prefix_bytes+mip_bytes*p.header.mip_count);
            assert(validate_view(p.view(),budget,budget));++cases;
            const auto prior=p.payload;auto reject=[&](const std::vector<uint8_t>& x){assert(!parse_packet(x.data(),x.size(),budget,budget,p));assert(p.payload==prior);++negatives;};
            for(size_t offset:{size_t(0),size_t(8),size_t(12),size_t(36),size_t(40),size_t(144),size_t(148),size_t(152),size_t(156),size_t(160),size_t(168),size_t(176)}){auto x=b;x[offset]^=0x80;reject(x);}
            for(size_t offset:{size_t(48),size_t(80),size_t(112)}){auto x=b;std::memset(x.data()+offset,0,32);reject(x);}
            for(size_t n:{size_t(0),prefix_bytes-1,prefix_bytes,b.size()-1}){auto x=b;x.resize(n);reject(x);}
            auto x=b;x.push_back(0);reject(x);
            assert(!parse_packet(b.data(),b.size(),p.payload_len-1,budget,p));++negatives;
            assert(!parse_packet(b.data(),b.size(),budget,1,p));++negatives;
            auto view=p.view();view.count=0;assert(!validate_view(view,budget,budget));++negatives;
            view=p.view();view.payload=nullptr;assert(!validate_view(view,budget,budget));++negatives;
        }
    }
    std::printf("[PASS] TX.5A stage packet structural admission: %u cases, %u rejection checks (not SHA/GPU)\n",cases,negatives);
}
