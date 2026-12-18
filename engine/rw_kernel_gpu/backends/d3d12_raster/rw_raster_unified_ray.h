#pragma once
// VS3-C2B1: inline DXR RayQuery on the SAME raster Session device/list/queue.
// This probe is an explicit hardware acceptance path. No production CPU readback
// and no second renderer, graphics queue, device or DirectComposition present.
#include <d3d12.h>
#include <d3dcompiler.h>
#include <wrl/client.h>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <stdexcept>
#include "rw_raster_backend_abi.h"

namespace rw_raster_unified_ray {
using Microsoft::WRL::ComPtr;
inline void must(HRESULT hr,const char* text){if(FAILED(hr))throw std::runtime_error(text);}
inline D3D12_HEAP_PROPERTIES heap(D3D12_HEAP_TYPE type){
    D3D12_HEAP_PROPERTIES h{};h.Type=type;h.CreationNodeMask=1;h.VisibleNodeMask=1;return h;
}
inline D3D12_RESOURCE_DESC buffer(uint64_t bytes,D3D12_RESOURCE_FLAGS flags){
    D3D12_RESOURCE_DESC d{};d.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;
    d.Width=bytes;d.Height=1;d.DepthOrArraySize=1;d.MipLevels=1;
    d.SampleDesc.Count=1;d.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;d.Flags=flags;return d;
}
inline ComPtr<ID3D12Resource> allocate(ID3D12Device* device,uint64_t bytes,
    D3D12_HEAP_TYPE type,D3D12_RESOURCE_FLAGS flags,D3D12_RESOURCE_STATES state){
    ComPtr<ID3D12Resource> result;auto h=heap(type);auto d=buffer(bytes,flags);
    must(device->CreateCommittedResource(&h,D3D12_HEAP_FLAG_NONE,&d,state,nullptr,
         IID_PPV_ARGS(result.GetAddressOf())),"RW_RAY_RESOURCE_ALLOCATION_FAILED");
    return result;
}
struct PendingResult {
    ComPtr<ID3D12Resource> output; // must live until parent raster submit fence
    ComPtr<ID3D12Resource> readback; // explicit diagnostics only
};
class RayQuery final {
    ComPtr<ID3D12RootSignature> root_;
    ComPtr<ID3D12PipelineState> pso_;
    ComPtr<ID3D12DescriptorHeap> heap_;
public:
    bool available()const noexcept{return root_&&pso_&&heap_;}
    void initialize(ID3D12Device* device,const void* bytecode,size_t size){
        if(!device||!bytecode||!size)throw std::runtime_error("RW_RAY_PIPELINE_INPUT_INVALID");
        // Inline RayQuery requires DXR Tier 1.1 and Shader Model 6.5.
        D3D12_FEATURE_DATA_D3D12_OPTIONS5 options{};
        if(FAILED(device->CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS5,&options,sizeof(options)))||
            options.RaytracingTier<D3D12_RAYTRACING_TIER_1_1)return;
        D3D12_FEATURE_DATA_SHADER_MODEL sm{};sm.HighestShaderModel=D3D_SHADER_MODEL_6_5;
        if(FAILED(device->CheckFeatureSupport(D3D12_FEATURE_SHADER_MODEL,&sm,sizeof(sm)))||
            sm.HighestShaderModel<D3D_SHADER_MODEL_6_5)return;
        D3D12_DESCRIPTOR_RANGE range{};
        range.RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        range.NumDescriptors=1;range.BaseShaderRegister=0;
        range.OffsetInDescriptorsFromTableStart=D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND;
        D3D12_ROOT_PARAMETER params[3]{};
        params[0].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        params[0].Constants.ShaderRegister=0;params[0].Constants.Num32BitValues=8;
        params[1].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
        params[1].DescriptorTable.NumDescriptorRanges=1;
        params[1].DescriptorTable.pDescriptorRanges=&range;
        params[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_UAV;
        params[2].Descriptor.ShaderRegister=0;
        D3D12_ROOT_SIGNATURE_DESC desc{};desc.NumParameters=3;desc.pParameters=params;
        ComPtr<ID3DBlob> signature,errors;
        must(D3D12SerializeRootSignature(&desc,D3D_ROOT_SIGNATURE_VERSION_1,
            signature.GetAddressOf(),errors.GetAddressOf()),"RW_RAY_ROOT_SERIALIZE_FAILED");
        must(device->CreateRootSignature(0,signature->GetBufferPointer(),signature->GetBufferSize(),
            IID_PPV_ARGS(root_.GetAddressOf())),"RW_RAY_ROOT_CREATE_FAILED");
        D3D12_COMPUTE_PIPELINE_STATE_DESC compute{};
        compute.pRootSignature=root_.Get();compute.CS={bytecode,size};
        must(device->CreateComputePipelineState(&compute,IID_PPV_ARGS(pso_.GetAddressOf())),
            "RW_RAY_COMPUTE_PSO_FAILED");
        D3D12_DESCRIPTOR_HEAP_DESC hd{};
        hd.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        hd.NumDescriptors=1;hd.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        must(device->CreateDescriptorHeap(&hd,IID_PPV_ARGS(heap_.GetAddressOf())),
            "RW_RAY_DESCRIPTOR_HEAP_FAILED");
    }
    PendingResult record(ID3D12Device* device,ID3D12GraphicsCommandList* list,
         ID3D12Resource* tlas,const RwRasterUnifiedRayRequestV1& input){
        if(!available()||!device||!list||!tlas)
            throw std::runtime_error("RW_RAY_NOT_PREPARED");
        PendingResult pending;
        pending.output=allocate(device,16,D3D12_HEAP_TYPE_DEFAULT,
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        pending.readback=allocate(device,16,D3D12_HEAP_TYPE_READBACK,
            D3D12_RESOURCE_FLAG_NONE,D3D12_RESOURCE_STATE_COPY_DEST);
        D3D12_SHADER_RESOURCE_VIEW_DESC srv{};
        srv.ViewDimension=D3D12_SRV_DIMENSION_RAYTRACING_ACCELERATION_STRUCTURE;
        srv.Shader4ComponentMapping=D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
        srv.RaytracingAccelerationStructure.Location=tlas->GetGPUVirtualAddress();
        device->CreateShaderResourceView(nullptr,&srv,heap_->GetCPUDescriptorHandleForHeapStart());
        ID3D12DescriptorHeap* heaps[]={heap_.Get()};
        list->SetDescriptorHeaps(1,heaps);
        list->SetComputeRootSignature(root_.Get());list->SetPipelineState(pso_.Get());
        float values[8]={input.origin_xyz[0],input.origin_xyz[1],input.origin_xyz[2],input.t_min,
            input.direction_xyz[0],input.direction_xyz[1],input.direction_xyz[2],input.t_max};
        list->SetComputeRoot32BitConstants(0,8,values,0);
        list->SetComputeRootDescriptorTable(1,heap_->GetGPUDescriptorHandleForHeapStart());
        list->SetComputeRootUnorderedAccessView(2,pending.output->GetGPUVirtualAddress());
        list->Dispatch(1,1,1);
        D3D12_RESOURCE_BARRIER barrier{};
        barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
        barrier.UAV.pResource=pending.output.Get();list->ResourceBarrier(1,&barrier);
        barrier={};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        barrier.Transition.pResource=pending.output.Get();
        barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
        barrier.Transition.StateBefore=D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;
        list->ResourceBarrier(1,&barrier);
        list->CopyBufferRegion(pending.readback.Get(),0,pending.output.Get(),0,16);
        return pending;
    }
    static void read(const PendingResult& pending,RwRasterUnifiedRayResultV1& result){
        const D3D12_RANGE read_range{0,16};
        void* bytes=nullptr;
        must(pending.readback->Map(0,&read_range,&bytes),"RW_RAY_MAP_FAILED");
        uint32_t bits[4]{};std::memcpy(bits,bytes,sizeof(bits));
        const D3D12_RANGE write_range{0,0};pending.readback->Unmap(0,&write_range);
        result.hit=bits[3];
        result.instance_id=bits[3]?bits[0]-1:0xffffffffu;
        result.primitive_id=bits[3]?bits[1]:0xffffffffu;
        std::memcpy(&result.distance,&bits[2],sizeof(float));
    }
};
} // namespace rw_raster_unified_ray
