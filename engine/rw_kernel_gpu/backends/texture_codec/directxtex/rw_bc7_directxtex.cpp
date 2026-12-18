#include "rw_bc7_codec_v1.h"
#include <DirectXTex.h>
#include <algorithm>
#include <cstring>
#include <vector>
using namespace rw::bc7_codec;
extern "C" uint32_t rw_bc7_codec_abi_v1() noexcept {return abi_version;}
extern "C" int32_t rw_bc7_encode_decode_v1(uint32_t w,uint32_t h,uint32_t profile,
    const uint8_t* rgba,size_t rgba_bytes,uint8_t* bc,size_t bc_bytes,uint8_t* decoded,size_t decoded_bytes) noexcept {
    Layout l{};
    if(!layout(w,h,profile,l)||!valid_buffers(l,rgba,rgba_bytes,bc,bc_bytes,decoded,decoded_bytes)) return invalid;
    try {
        // Pad each mip to complete blocks with edge replication. Preserve logical
        // extent in the caller's carrier. Explicit UNORM in/out avoids a second
        // sRGB transfer; caller's BC7_SRGB SRV determines hardware decoding.
        std::vector<uint8_t> padded(l.padded_rgba);
        for(size_t y=0;y<l.padded_height;++y) for(size_t x=0;x<l.padded_width;++x)
            std::memcpy(padded.data()+4*(y*l.padded_width+x),rgba+4*(std::min(y,size_t(h)-1)*w+std::min(x,size_t(w)-1)),4);
        DirectX::Image source{};
        source.width=l.padded_width; source.height=l.padded_height;
        source.format=DXGI_FORMAT_R8G8B8A8_UNORM; source.rowPitch=l.padded_width*4;
        source.slicePitch=l.padded_rgba; source.pixels=padded.data();
        DirectX::ScratchImage compressed, expanded;
        // CPU only, no QUICK or PARALLEL, include three-subset modes.
        if(FAILED(DirectX::Compress(source,DXGI_FORMAT_BC7_UNORM,DirectX::TEX_COMPRESS_BC7_USE_3SUBSETS,
                DirectX::TEX_THRESHOLD_DEFAULT,compressed))) return codec_failed;
        const auto* c=compressed.GetImage(0,0,0);
        if(!c||!c->pixels||c->width!=l.padded_width||c->height!=l.padded_height||c->format!=DXGI_FORMAT_BC7_UNORM||
           c->rowPitch!=l.padded_width*4||c->slicePitch!=l.blocks||!valid_blocks(c->pixels,l.blocks)) return codec_failed;
        // BC7 row bytes = padded_width/4 * 16. All-mode decode by DirectXTex.
        if(FAILED(DirectX::Decompress(*c,DXGI_FORMAT_R8G8B8A8_UNORM,expanded))) return codec_failed;
        const auto* d=expanded.GetImage(0,0,0);
        if(!d||!d->pixels||d->width!=l.padded_width||d->height!=l.padded_height||d->format!=DXGI_FORMAT_R8G8B8A8_UNORM||
           d->rowPitch!=l.padded_width*4||d->slicePitch!=l.padded_rgba) return codec_failed;
        // Commit only after both images validated. No partial output on failure.
        std::memcpy(bc,c->pixels,l.blocks);
        for(size_t y=0;y<h;++y) std::memcpy(decoded+y*size_t(w)*4,d->pixels+y*d->rowPitch,size_t(w)*4);
        return 0;
    } catch (...) {return rw::bc7_codec::unexpected_exception;}
}
