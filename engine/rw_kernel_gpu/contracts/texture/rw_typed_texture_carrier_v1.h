#pragma once
#include "rw_typed_texture_formats.generated.h"
#include <cstddef>
#include <cstdint>
#include <type_traits>

// TX.1A candidate in-process metadata only. No exported ABI, no V8 casts.
namespace rw_typed_texture {
inline constexpr uint32_t carrier_version = 0x00010000u;
inline constexpr uint32_t max_extent = 16384u;
inline constexpr uint32_t max_mips = 15u;
struct TextureHeader {
    uint32_t version, struct_size, format, encoding, width, height, mip_count, reserved;
    uint64_t payload_bytes;
    uint8_t source_identity[32];
};
struct MipLayout {
    uint32_t level, width, height, row_count;
    uint64_t offset, row_bytes, byte_count;
};
struct CopyLayout {
    uint64_t offset, row_pitch, row_bytes;
    uint32_t row_count;
};
struct Layout {
    MipLayout mips[max_mips]{};
    CopyLayout copy[max_mips]{};
    uint32_t count = 0;
    uint64_t tight_bytes = 0, copy_bytes = 0;
};
static_assert(std::is_standard_layout_v<TextureHeader> && std::is_standard_layout_v<MipLayout>);
static_assert(sizeof(TextureHeader)==72 && offsetof(TextureHeader,payload_bytes)==32 && offsetof(TextureHeader,source_identity)==40);
static_assert(sizeof(MipLayout)==40 && offsetof(MipLayout,offset)==16 && offsetof(MipLayout,row_bytes)==24 && offsetof(MipLayout,byte_count)==32);
inline constexpr uint64_t align_up(uint64_t n,uint64_t a) { return (n+a-1u)&~(a-1u); }
// Dimensions are bounded before any arithmetic. All row/offset calculations
// are uint64_t; worst-case full 16384^2 x 16B chain plus padding fits uint64_t.
inline bool plan_layout(uint32_t format,uint32_t w,uint32_t h,uint64_t max_tight,uint64_t max_copy,Layout& out) {
    const auto* f=find_format(format);
    if (!f || !w || !h || w>max_extent || h>max_extent) return false;
    if(w%f->block || h%f->block) return false;
    Layout candidate{};
    for (;;) {
        const uint32_t rows=(h+f->block-1)/f->block;
        const uint64_t row=uint64_t((w+f->block-1)/f->block)*f->bytes;
        const uint64_t bytes=row*rows;
        const uint64_t pitch=align_up(row,256u), start=align_up(candidate.copy_bytes,512u);
        const uint64_t next_tight=candidate.tight_bytes+bytes, next_copy=start+pitch*rows;
        if (next_tight>max_tight || next_copy>max_copy || candidate.count>=max_mips) return false;
        const auto i=candidate.count++;
        candidate.mips[i]={i,w,h,rows,candidate.tight_bytes,row,bytes};
        candidate.copy[i]={start,pitch,row,rows};
        candidate.tight_bytes=next_tight;
        candidate.copy_bytes=next_copy;
        if(w==1u && h==1u) break;
        w=w>1u?w/2u:1u; h=h>1u?h/2u:1u;
    }
    out=candidate;
    return true;
}
// Metadata and length validation only: caller must verify payload identity and
// actual borrowed memory; actual D3D12 footprints/caps require a device gate.
inline bool validate_carrier(const TextureHeader& hdr,const MipLayout* mips,size_t count,uint64_t payload_len,uint64_t max_tight,uint64_t max_copy) {
    if (hdr.version!=carrier_version || hdr.struct_size!=sizeof(TextureHeader) || hdr.reserved || !mips || !hdr.mip_count || hdr.mip_count>max_mips || count!=hdr.mip_count) return false;
    const auto* f=find_format(hdr.format);
    if (!f || !accepts(*f,hdr.encoding)) return false;
    Layout expected{};
    if (!plan_layout(hdr.format,hdr.width,hdr.height,max_tight,max_copy,expected) || expected.count!=count || expected.tight_bytes!=hdr.payload_bytes || payload_len!=hdr.payload_bytes) return false;
    for(size_t i=0;i<count;++i) {
        const auto& a=mips[i]; const auto& b=expected.mips[i];
        if(a.level!=b.level || a.width!=b.width || a.height!=b.height || a.row_count!=b.row_count || a.offset!=b.offset || a.row_bytes!=b.row_bytes || a.byte_count!=b.byte_count) return false;
    }
    return true;
}
} // namespace rw_typed_texture
