#pragma once
#include <cstdint>
#include <cstddef>
#include <limits>
// Explicit bounded synchronous per-mip ABI. All buffers are borrowed and
// non-overlapping. Return 0 only after both outputs are fully populated.
// Code values (not linearized sRGB). No mip generation or file IO.
namespace rw::bc7_codec {
constexpr uint32_t abi_version=0x00010001;
constexpr uint32_t max_extent=4096;
constexpr uint32_t full_modes=1;
constexpr int32_t invalid=-1, codec_failed=-2, unexpected_exception=-3;
struct Layout { size_t rgba,blocks,padded_width,padded_height,padded_rgba; };
inline bool layout(uint32_t w,uint32_t h,uint32_t profile,Layout& o) noexcept {
    if (!w||!h||w>max_extent||h>max_extent||profile!=full_modes) return false;
    const size_t pw=(size_t(w)+3)/4*4, ph=(size_t(h)+3)/4*4;
    o={size_t(w)*h*4,pw*ph,pw,ph,pw*ph*4}; return true;
}
inline bool valid_buffers(const Layout& l,const uint8_t* in,size_t n,uint8_t* bc,size_t b,uint8_t* decoded,size_t d) noexcept {
    if (!in||!bc||!decoded||n!=l.rgba||b!=l.blocks||d!=l.rgba) return false;
    const auto a=reinterpret_cast<uintptr_t>(in),c=reinterpret_cast<uintptr_t>(bc),e=reinterpret_cast<uintptr_t>(decoded);
    const auto max=std::numeric_limits<uintptr_t>::max();
    if(n>max-a||b>max-c||d>max-e) return false;
    return (a+n<=c||c+b<=a)&&(a+n<=e||e+d<=a)&&(c+b<=e||e+d<=c);
}
inline bool valid_blocks(const uint8_t* p,size_t n) noexcept {
    if(!p||!n||n%16) return false;
    // BC7 unary mode prefix must contain a set bit in the first byte.
    for(size_t i=0;i<n;i+=16) if(!p[i]) return false;
    return true;
}
}
#if defined(_WIN32)
#if defined(RW_BC7_CODEC_BUILD)
#define RW_BC7_API __declspec(dllexport)
#else
#define RW_BC7_API __declspec(dllimport)
#endif
extern "C" RW_BC7_API uint32_t rw_bc7_codec_abi_v1() noexcept;
extern "C" RW_BC7_API int32_t rw_bc7_encode_decode_v1(uint32_t w,uint32_t h,uint32_t profile,
    const uint8_t* rgba,size_t rgba_bytes,uint8_t* bc,size_t bc_bytes,uint8_t* decoded,size_t decoded_bytes) noexcept;
#endif
