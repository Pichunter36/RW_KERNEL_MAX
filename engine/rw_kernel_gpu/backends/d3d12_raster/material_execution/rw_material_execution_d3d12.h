#pragma once
#include "../../../contracts/texture/rw_material_execution_packet.h"
#include <d3d12.h>
#include <stdexcept>
namespace rw_material_execution {
// No allocation or queue here. Caller owns resource lifetime and has admitted
// the exact packet. Nine descriptors in the existing renderer heap.
template<class ImageAt> void bind(ID3D12Device* device,D3D12_CPU_DESCRIPTOR_HANDLE cpu,ID3D12Resource* data,const Request* e,ImageAt image_at){
    if(!data)throw std::runtime_error("RW_DYNAMIC_EXPECTED_BANK_MISSING");
    const auto step=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
    D3D12_SHADER_RESOURCE_VIEW_DESC raw{};raw.Format=DXGI_FORMAT_R32_TYPELESS;raw.ViewDimension=D3D12_SRV_DIMENSION_BUFFER;raw.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
    raw.Buffer.NumElements=data?static_cast<UINT>(data->GetDesc().Width/4u):4u;raw.Buffer.Flags=D3D12_BUFFER_SRV_FLAG_RAW;
    device->CreateShaderResourceView(data,&raw,cpu);cpu.ptr+=step;
    for(uint32_t i=0;i<max_images;++i){ID3D12Resource* image=e&&i<e->source_count?image_at(e->sources[i]):nullptr;
        D3D12_SHADER_RESOURCE_VIEW_DESC view{};view.Format=image?image->GetDesc().Format:DXGI_FORMAT_R32G32B32A32_FLOAT;
        view.ViewDimension=D3D12_SRV_DIMENSION_TEXTURE2D;view.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        view.Texture2D.MipLevels=image?image->GetDesc().MipLevels:1u;device->CreateShaderResourceView(image,&view,cpu);cpu.ptr+=step;}
}
}
