#pragma once
// Windows-only candidate helper. No V8 ABI change. Caller owns queue, resource
// and descriptor lifetimes; keep upload alive through completion fence.
#include <d3d12.h>
#include <dxgi.h>
#include <wrl/client.h>
#include <utility>
#include "../../../contracts/texture/rw_typed_texture_upload_layout.h"

namespace rw_typed_texture::d3d12 {
using Microsoft::WRL::ComPtr;
inline DXGI_FORMAT dxgi_format(uint32_t id) {
    switch(static_cast<TextureFormat>(id)) {
    case TextureFormat::R8Unorm: return DXGI_FORMAT_R8_UNORM;
    case TextureFormat::Rg8Unorm: return DXGI_FORMAT_R8G8_UNORM;
    case TextureFormat::Rgba8Unorm: return DXGI_FORMAT_R8G8B8A8_UNORM;
    case TextureFormat::Rgba8Srgb: return DXGI_FORMAT_R8G8B8A8_UNORM_SRGB;
    case TextureFormat::R16Unorm: return DXGI_FORMAT_R16_UNORM;
    case TextureFormat::Rg16Unorm: return DXGI_FORMAT_R16G16_UNORM;
    case TextureFormat::R16Float: return DXGI_FORMAT_R16_FLOAT;
    case TextureFormat::R32Float: return DXGI_FORMAT_R32_FLOAT;
    case TextureFormat::Rgba16Float: return DXGI_FORMAT_R16G16B16A16_FLOAT;
    case TextureFormat::Rgba32Float: return DXGI_FORMAT_R32G32B32A32_FLOAT;
    case TextureFormat::Bc4Unorm: return DXGI_FORMAT_BC4_UNORM;
    case TextureFormat::Bc5Unorm: return DXGI_FORMAT_BC5_UNORM;
    case TextureFormat::Bc7Unorm: return DXGI_FORMAT_BC7_UNORM;
    case TextureFormat::Bc7Srgb: return DXGI_FORMAT_BC7_UNORM_SRGB;
    default: return DXGI_FORMAT_UNKNOWN;
    }
}
inline HRESULT check_sample_support(ID3D12Device* device,DXGI_FORMAT format) {
    if(!device || format==DXGI_FORMAT_UNKNOWN) return E_INVALIDARG;
    D3D12_FEATURE_DATA_FORMAT_SUPPORT support{}; support.Format=format;
    const HRESULT hr=device->CheckFeatureSupport(D3D12_FEATURE_FORMAT_SUPPORT,&support,sizeof(support));
    if(FAILED(hr)) return hr;
    constexpr UINT required=D3D12_FORMAT_SUPPORT1_TEXTURE2D|D3D12_FORMAT_SUPPORT1_MIP|D3D12_FORMAT_SUPPORT1_SHADER_SAMPLE;
    return (UINT(support.Support1)&required)==required?S_OK:DXGI_ERROR_UNSUPPORTED;
}
inline D3D12_HEAP_PROPERTIES heap(D3D12_HEAP_TYPE type) {
    D3D12_HEAP_PROPERTIES h{}; h.Type=type; h.CreationNodeMask=1; h.VisibleNodeMask=1; return h;
}
inline D3D12_RESOURCE_DESC buffer_desc(UINT64 size,D3D12_RESOURCE_FLAGS flags=D3D12_RESOURCE_FLAG_NONE) {
    D3D12_RESOURCE_DESC d{}; d.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER; d.Width=size; d.Height=1; d.DepthOrArraySize=1; d.MipLevels=1; d.SampleDesc.Count=1; d.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR; d.Flags=flags; return d;
}
inline D3D12_RESOURCE_BARRIER transition(ID3D12Resource* resource,D3D12_RESOURCE_STATES before,D3D12_RESOURCE_STATES after) {
    D3D12_RESOURCE_BARRIER b{}; b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION; b.Transition.pResource=resource; b.Transition.StateBefore=before; b.Transition.StateAfter=after; b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES; return b;
}
struct UploadResult {
    ComPtr<ID3D12Resource> texture, upload;
    UINT64 tight_bytes=0, upload_bytes=0, texture_allocation_bytes=0, upload_allocation_bytes=0;
    DXGI_FORMAT format=DXGI_FORMAT_UNKNOWN;
};
// Direct command list only. Explicit budgets are allocation ceilings, not
// global residency admission. Fresh out required; no commands on failure.
// Source integrity and live spans are caller obligations, not raw-pointer ABI.
inline HRESULT record_upload(ID3D12Device* device,ID3D12GraphicsCommandList* list,const TextureHeader& hdr,const MipLayout* mips,size_t count,const uint8_t* bytes,uint64_t len,uint64_t max_tight,uint64_t max_copy,uint64_t max_texture_allocation,uint64_t max_upload_allocation,D3D12_CPU_DESCRIPTOR_HANDLE srv,UploadResult& out) {
    if(!device || !list || list->GetType()!=D3D12_COMMAND_LIST_TYPE_DIRECT || !srv.ptr || !bytes || out.texture || out.upload || !validate_carrier(hdr,mips,count,len,max_tight,max_copy)) return E_INVALIDARG;
    const auto format=dxgi_format(hdr.format);
    HRESULT hr=check_sample_support(device,format); if(FAILED(hr)) return hr;
    Layout tight{}; if(!plan_layout(hdr.format,hdr.width,hdr.height,max_tight,max_copy,tight)) return E_INVALIDARG;
    D3D12_RESOURCE_DESC desc{}; desc.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D; desc.Width=hdr.width; desc.Height=hdr.height; desc.DepthOrArraySize=1; desc.MipLevels=static_cast<UINT16>(hdr.mip_count); desc.Format=format; desc.SampleDesc.Count=1; desc.Layout=D3D12_TEXTURE_LAYOUT_UNKNOWN;
    D3D12_PLACED_SUBRESOURCE_FOOTPRINT footprints[max_mips]{}; UINT rows[max_mips]{}; UINT64 row_sizes[max_mips]{}, total=0;
    device->GetCopyableFootprints(&desc,0,hdr.mip_count,0,footprints,rows,row_sizes,&total);
    CopyLayout copies[max_mips]{};
    for(uint32_t i=0;i<hdr.mip_count;++i) {
        const auto& f=footprints[i]; const auto& m=tight.mips[i];
        const auto block=find_format(hdr.format)->block;
        const auto aligned_w=(m.width+block-1)/block*block, aligned_h=(m.height+block-1)/block*block;
        if(f.Footprint.Format!=format || (f.Footprint.Width!=m.width && f.Footprint.Width!=aligned_w) || (f.Footprint.Height!=m.height && f.Footprint.Height!=aligned_h) || f.Footprint.Depth!=1) return E_FAIL;
        copies[i]={f.Offset,f.Footprint.RowPitch,row_sizes[i],rows[i]};
    }
    if(!validate_upload_layout(tight,copies,count,total,max_copy)) return E_INVALIDARG;
    auto upload_desc=buffer_desc(total);
    const auto alloc=device->GetResourceAllocationInfo(0,1,&desc), upload_alloc=device->GetResourceAllocationInfo(0,1,&upload_desc);
    if(!alloc.SizeInBytes || alloc.SizeInBytes>max_texture_allocation || alloc.SizeInBytes==UINT64_MAX || !upload_alloc.SizeInBytes || upload_alloc.SizeInBytes>max_upload_allocation || upload_alloc.SizeInBytes==UINT64_MAX) return E_OUTOFMEMORY;
    UploadResult candidate{};
    const auto default_heap=heap(D3D12_HEAP_TYPE_DEFAULT), upload_heap=heap(D3D12_HEAP_TYPE_UPLOAD);
    hr=device->CreateCommittedResource(&default_heap,D3D12_HEAP_FLAG_NONE,&desc,D3D12_RESOURCE_STATE_COPY_DEST,nullptr,IID_PPV_ARGS(candidate.texture.GetAddressOf())); if(FAILED(hr)) return hr;
    hr=device->CreateCommittedResource(&upload_heap,D3D12_HEAP_FLAG_NONE,&upload_desc,D3D12_RESOURCE_STATE_GENERIC_READ,nullptr,IID_PPV_ARGS(candidate.upload.GetAddressOf())); if(FAILED(hr)) return hr;
    void* mapped=nullptr; const D3D12_RANGE no_read{0,0};
    hr=candidate.upload->Map(0,&no_read,&mapped); if(FAILED(hr)) return hr;
    const bool copied=copy_upload_rows(hdr,mips,count,bytes,len,copies,static_cast<uint8_t*>(mapped),total,max_tight,max_copy);
    const D3D12_RANGE written{0,copied?static_cast<SIZE_T>(total):0}; candidate.upload->Unmap(0,&written);
    if(!copied) return E_INVALIDARG;
    D3D12_SHADER_RESOURCE_VIEW_DESC view{}; view.Format=format; view.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D; view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING; view.Texture2D.MipLevels=hdr.mip_count;
    device->CreateShaderResourceView(candidate.texture.Get(),&view,srv);
    for(uint32_t i=0;i<hdr.mip_count;++i) {
        D3D12_TEXTURE_COPY_LOCATION dst{},src{}; dst.pResource=candidate.texture.Get(); dst.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX; dst.SubresourceIndex=i; src.pResource=candidate.upload.Get(); src.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT; src.PlacedFootprint=footprints[i];
        list->CopyTextureRegion(&dst,0,0,0,&src,nullptr);
    }
    auto barrier=transition(candidate.texture.Get(),D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE|D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE); list->ResourceBarrier(1,&barrier);
    candidate.tight_bytes=len; candidate.upload_bytes=total; candidate.texture_allocation_bytes=alloc.SizeInBytes; candidate.upload_allocation_bytes=upload_alloc.SizeInBytes; candidate.format=format;
    out=std::move(candidate); return S_OK;
}
} // namespace rw_typed_texture::d3d12
