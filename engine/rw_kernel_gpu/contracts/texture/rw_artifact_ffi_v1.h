#pragma once
// Private x64, synchronous raster-provider ABI. No persistent pointers or GPU handles.
#include "rw_artifact_stage_v1.h"
#include <cstddef>
namespace rw_artifact_ffi {
inline constexpr uint32_t version=0x00010000u;
struct Request {
    uint32_t size, abi;
    const rw_typed_texture::TextureHeader* header;
    const rw_typed_texture::MipLayout* mips;
    uint32_t count, reserved;
    const uint8_t* payload;
    uint64_t payload_len;
    const uint8_t* compile_key;
    const uint8_t* payload_sha256;
    uint64_t max_tight,max_copy,max_texture_allocation,max_upload_allocation;
};
struct Receipt {
    uint32_t size,abi;
    int32_t status;
    uint32_t dxgi_format;
    uint64_t completed_fence,tight_bytes,upload_bytes,texture_allocation,upload_allocation;
    uint8_t compile_key[32],payload_sha256[32];
    char diagnostic[128];
};
static_assert(sizeof(void*)==8 && sizeof(Request)==96 && sizeof(Receipt)==248);
static_assert(offsetof(Request,payload)==32 && offsetof(Request,max_tight)==64);
static_assert(offsetof(Receipt,completed_fence)==16 && offsetof(Receipt,compile_key)==56 && offsetof(Receipt,diagnostic)==120);
inline rw_artifact_stage::View view(const Request& r) {
    return {r.header,r.mips,r.count,r.payload,r.payload_len,r.compile_key,r.payload_sha256};
}
inline bool admit(const Request& r) {
    return r.size==sizeof(Request) && r.abi==version && !r.reserved && r.max_texture_allocation && r.max_upload_allocation
        && rw_artifact_stage::validate_view(view(r),r.max_tight,r.max_copy);
}
} // namespace rw_artifact_ffi
