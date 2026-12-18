#pragma once
#include "rw_typed_texture_carrier_v1.h"
#include <cstring>

namespace rw_artifact_stage {
using namespace rw_typed_texture;
// In-process borrowed view, NOT an exported ABI. Caller owns live spans and
// independently validated request/authorization. No semantic interpretation here.
struct View {
    const TextureHeader* header;
    const MipLayout* mips;
    size_t count;
    const uint8_t* payload;
    uint64_t payload_len;
    const uint8_t* compile_key;
    const uint8_t* payload_sha256;
};
inline bool nonzero_hash(const uint8_t* h) {
    if(!h) return false;
    for(size_t i=0;i<32;++i) if(h[i]) return true;
    return false;
}
inline bool validate_view(const View& v,uint64_t max_tight,uint64_t max_copy) {
    return v.header && v.payload && v.payload_len<=SIZE_MAX && nonzero_hash(v.compile_key)
        && nonzero_hash(v.payload_sha256) && nonzero_hash(v.header->source_identity)
        && validate_carrier(*v.header,v.mips,v.count,v.payload_len,max_tight,max_copy);
}
// QA-only transport. Parser borrows payload from input; no native struct casts.
inline constexpr size_t prefix_bytes=144, mip_bytes=40;
struct Packet {
    TextureHeader header{};
    MipLayout mips[max_mips]{};
    uint8_t compile_key[32]{}, payload_sha256[32]{};
    const uint8_t* payload=nullptr;
    uint64_t payload_len=0;
    View view() const { return {&header,mips,header.mip_count,payload,payload_len,compile_key,payload_sha256}; }
};
inline uint32_t le32(const uint8_t* p) {
    return uint32_t(p[0])|(uint32_t(p[1])<<8)|(uint32_t(p[2])<<16)|(uint32_t(p[3])<<24);
}
inline uint64_t le64(const uint8_t* p) { return uint64_t(le32(p))|(uint64_t(le32(p+4))<<32); }
inline bool parse_packet(const uint8_t* p,size_t size,uint64_t max_tight,uint64_t max_copy,Packet& out) {
    if(!p || size<prefix_bytes || std::memcmp(p,"RWSTAGE1",8)!=0) return false;
    Packet c{};
    auto& h=c.header;
    h.version=le32(p+8);h.struct_size=le32(p+12);h.format=le32(p+16);h.encoding=le32(p+20);
    h.width=le32(p+24);h.height=le32(p+28);h.mip_count=le32(p+32);h.reserved=le32(p+36);
    h.payload_bytes=le64(p+40);std::memcpy(h.source_identity,p+48,32);
    std::memcpy(c.compile_key,p+80,32);std::memcpy(c.payload_sha256,p+112,32);
    if(!h.mip_count || h.mip_count>max_mips) return false;
    const size_t start=prefix_bytes+mip_bytes*h.mip_count;
    if(start>size || h.payload_bytes!=size-start) return false;
    for(uint32_t i=0;i<h.mip_count;++i) {
        const auto* m=p+prefix_bytes+mip_bytes*i;
        c.mips[i]={le32(m),le32(m+4),le32(m+8),le32(m+12),le64(m+16),le64(m+24),le64(m+32)};
    }
    c.payload=p+start;c.payload_len=h.payload_bytes;
    if(!validate_view(c.view(),max_tight,max_copy)) return false;
    out=c;return true;
}
} // namespace rw_artifact_stage
