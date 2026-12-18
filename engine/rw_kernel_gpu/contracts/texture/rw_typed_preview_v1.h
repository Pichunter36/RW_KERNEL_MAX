#pragma once
// Explicit single opaque Base Color preview lane; no legacy packet fabrication.
#include "rw_artifact_ffi_v1.h"
namespace rw_typed_preview {
inline constexpr uint32_t version=0x00010000u;
struct Request {
    uint32_t size,abi;
    const rw_artifact_ffi::Request* artifact;
    float repeat_u_mm,repeat_v_mm;
};
static_assert(sizeof(Request)==24 && offsetof(Request,artifact)==8);
inline bool admit(const Request& r) {
    if(r.size!=sizeof(r)||r.abi!=version||!r.artifact||
       !(r.repeat_u_mm>=1.f&&r.repeat_u_mm<=10000.f)||
       !(r.repeat_v_mm>=1.f&&r.repeat_v_mm<=10000.f)||
       !rw_artifact_ffi::admit(*r.artifact))return false;
    const auto& h=*r.artifact->header;
    return h.encoding==uint32_t(rw_typed_texture::SampleEncoding::SrgbColor)&&
        (h.format==uint32_t(rw_typed_texture::TextureFormat::Rgba8Srgb)||
         h.format==uint32_t(rw_typed_texture::TextureFormat::Bc7Srgb));
}
}
