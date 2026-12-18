#pragma once
#include "rw_d3d12_typed_texture.h"
#include "../../../contracts/texture/rw_artifact_stage_v1.h"
#include <bcrypt.h>
#include <climits>

namespace rw_artifact_stage::d3d12 {
// System CNG, no new vendor dependency. Verify bytes before recording any GPU
// work. Compile key provenance is established by Rust, not by this hash.
inline bool verify_payload_sha256(const View& v) {
    if(!v.payload || !v.payload_sha256 || v.payload_len>ULONG_MAX) return false;
    BCRYPT_ALG_HANDLE alg=nullptr;
    if(BCryptOpenAlgorithmProvider(&alg,BCRYPT_SHA256_ALGORITHM,nullptr,0)<0) return false;
    uint8_t digest[32]{};
    const auto status=BCryptHash(alg,nullptr,0,const_cast<PUCHAR>(v.payload),static_cast<ULONG>(v.payload_len),digest,static_cast<ULONG>(sizeof(digest)));
    BCryptCloseAlgorithmProvider(alg,0);
    return status>=0 && std::memcmp(digest,v.payload_sha256,sizeof(digest))==0;
}
inline HRESULT record_artifact_upload(ID3D12Device* device,ID3D12GraphicsCommandList* list,const View& view,
    uint64_t max_tight,uint64_t max_copy,uint64_t max_texture_allocation,uint64_t max_upload_allocation,
    D3D12_CPU_DESCRIPTOR_HANDLE srv,rw_typed_texture::d3d12::UploadResult& out) {
    if(!validate_view(view,max_tight,max_copy) || !verify_payload_sha256(view)) return E_INVALIDARG;
    return rw_typed_texture::d3d12::record_upload(device,list,*view.header,view.mips,view.count,view.payload,view.payload_len,
        max_tight,max_copy,max_texture_allocation,max_upload_allocation,srv,out);
}
} // namespace rw_artifact_stage::d3d12
