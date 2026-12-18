#pragma once
#include "rw_typed_texture_carrier_v1.h"
#include <cstring>
#include <limits>

namespace rw_typed_texture {
// Actual device footprints can omit trailing padding. Validate every touched
// byte, and do not require equality with the conservative TX.1A copy layout.
inline bool validate_upload_layout(const Layout& tight,const CopyLayout* copies,size_t count,uint64_t total,uint64_t budget) {
    if (!copies || !count || count!=tight.count || count>max_mips || !total || total>budget || total>SIZE_MAX) return false;
    uint64_t previous_end=0;
    for(size_t i=0;i<count;++i) {
        const auto& c=copies[i]; const auto& m=tight.mips[i];
        if (!m.row_count || !m.row_bytes || c.row_count!=m.row_count || c.row_bytes!=m.row_bytes || c.row_pitch<c.row_bytes || c.row_pitch%256 || c.offset%512 || c.offset<previous_end || c.offset>total) return false;
        const uint64_t remaining=total-c.offset;
        if(c.row_bytes>remaining || uint64_t(c.row_count-1)>(remaining-c.row_bytes)/c.row_pitch) return false;
        previous_end=c.offset+uint64_t(c.row_count-1)*c.row_pitch+c.row_bytes;
    }
    return true;
}
// Caller supplies separate, nonoverlapping mapped upload and verified source
// leases. No writes until ALL metadata and spans have been checked.
inline bool copy_upload_rows(const TextureHeader& hdr,const MipLayout* mips,size_t count,const uint8_t* payload,uint64_t payload_len,const CopyLayout* copies,uint8_t* upload,uint64_t total,uint64_t max_tight,uint64_t max_copy) {
    if(!payload || !upload || payload_len>SIZE_MAX || !validate_carrier(hdr,mips,count,payload_len,max_tight,max_copy)) return false;
    Layout tight{};
    if(!plan_layout(hdr.format,hdr.width,hdr.height,max_tight,max_copy,tight) || !validate_upload_layout(tight,copies,count,total,max_copy)) return false;
    std::memset(upload,0,static_cast<size_t>(total));
    for(size_t i=0;i<count;++i) {
        const auto& m=mips[i]; const auto& c=copies[i];
        for(uint32_t y=0;y<m.row_count;++y) std::memcpy(upload+c.offset+uint64_t(y)*c.row_pitch,payload+m.offset+uint64_t(y)*m.row_bytes,static_cast<size_t>(m.row_bytes));
    }
    return true;
}
} // namespace rw_typed_texture
