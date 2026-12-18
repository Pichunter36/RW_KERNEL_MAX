#include "../../engine/rw_kernel_gpu/contracts/texture/rw_bc7_corpus_fixture.h"
#include <cassert>
#include <cstdio>
using namespace rw_bc7_corpus;
static void add(std::vector<uint8_t>& b,uint32_t v){for(unsigned k=0;k<4;++k)b.push_back(static_cast<uint8_t>(v>>(8*k)));}
int main(){
    std::vector<uint8_t> b{'R','W','B','C','7','Q','0','1'};add(b,cases);
    for(uint32_t i=0;i<cases;++i){uint32_t w=i<12?64:128;rw_typed_texture::Layout l{};assert(rw_typed_texture::plan_layout(13,w,w,max_bytes,max_bytes,l));uint32_t r=0;for(uint32_t j=0;j<l.count;++j)r+=4*l.mips[j].width*l.mips[j].height;
        for(auto v:{i,w,w,uint32_t(l.tight_bytes),r})add(b,v);
        for(uint64_t j=0;j<l.tight_bytes;++j){b.push_back(j%16==0?64:0);}
        b.insert(b.end(),r,255);
    }
    std::vector<Case> out;assert(parse(b.data(),b.size(),out));assert(out.size()==cases);
    auto bad=b;bad[8]=23;assert(!parse(bad.data(),bad.size(),out));assert(out.size()==cases);
    bad=b;bad[12]=1;assert(!parse(bad.data(),bad.size(),out));
    bad=b;bad[16]=63;assert(!parse(bad.data(),bad.size(),out));
    bad=b;bad[24]^=1;assert(!parse(bad.data(),bad.size(),out));
    bad=b;bad[out[0].block_offset]=0;assert(!parse(bad.data(),bad.size(),out));
    bad=b;bad[out[0].rgba_offset+3]=254;assert(parse(bad.data(),bad.size(),out)); // alpha error is measured, not a malformed wire
    bad=b;bad.push_back(0);assert(!parse(bad.data(),bad.size(),out));
    for(size_t n:{size_t(0),size_t(11),size_t(32),b.size()-1})assert(!parse(b.data(),n,out));
    assert(!parse(nullptr,b.size(),out));std::puts("[PASS] TX.3B.2b corpus wire: 24 cases, bounded lengths and malformed input rejection");
}
