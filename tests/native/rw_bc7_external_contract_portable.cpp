// MSVC eh.h declares this global name; avoid another unqualified identifier.
void unexpected();
#include "../../engine/rw_kernel_gpu/backends/texture_codec/directxtex/rw_bc7_codec_v1.h"
#include <cassert>
#include <array>
#include <cstdio>
using namespace rw::bc7_codec;
static_assert(rw::bc7_codec::unexpected_exception == -3, "ABI error code unchanged");
int main(){
    size_t cases=0;
    for(uint32_t w=1;w<=129;++w)for(uint32_t h=1;h<=129;++h){
        Layout l{};assert(layout(w,h,full_modes,l));
        assert(l.rgba==size_t(w)*h*4);assert(l.blocks==size_t((w+3)/4)*((h+3)/4)*16);
        assert(l.padded_rgba==l.blocks*4);++cases;
    }
    Layout l{};assert(!layout(0,1,1,l));assert(!layout(4097,1,1,l));assert(!layout(4,4,0,l));
    assert(layout(4096,4096,1,l));assert(l.rgba==67108864&&l.blocks==16777216);
    assert(layout(3,2,1,l));std::array<uint8_t,128> a{};
    auto* in=a.data();auto* bc=in+24;auto* d=bc+16;
    assert(valid_buffers(l,in,24,bc,16,d,24));
    assert(!valid_buffers(l,in,23,bc,16,d,24));assert(!valid_buffers(l,in,24,bc,15,d,24));
    assert(!valid_buffers(l,in,24,bc,16,d,25));assert(!valid_buffers(l,in,24,in+23,16,d,24));
    assert(!valid_buffers(l,in,24,bc,16,in+15,24));assert(!valid_buffers(l,in,24,bc,16,bc+15,24));
    assert(!valid_buffers(l,nullptr,24,bc,16,d,24));
    for(uint32_t mode=0;mode<8;++mode){bc[0]=uint8_t(1u<<mode);assert(valid_blocks(bc,16));}
    bc[0]=0;assert(!valid_blocks(bc,16));assert(!valid_blocks(bc,15));
    std::printf("[PASS] BC7 external ABI layouts: %zu; bounds, aliasing and mode-prefix checks PASS\n",cases);
}
