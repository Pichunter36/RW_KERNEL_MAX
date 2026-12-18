// RW_KERNEL_GPU DXR N1.2a — independent hardware RayGen/Miss/ClosestHit debug frame.
// No Tauri, JS, RW_KERNEL_MAX headers, or D3D resource ownership crosses the ABI.
#include "dxr_first_frame.h"
#include "dxr_readback_layout.h"
#include "../rt_beauty/rt1_proof_policy.h"
#include <cstdio>
#include <algorithm>
#include <cmath>
#include <cstring>
#include <cwchar>
#include <limits>
using Microsoft::WRL::ComPtr;
namespace {
struct V3 { float x,y,z; };
V3 sub(V3 a,V3 b){return {a.x-b.x,a.y-b.y,a.z-b.z};}
V3 cross(V3 a,V3 b){return {a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x};}
float length(V3 a){return std::sqrt(a.x*a.x+a.y*a.y+a.z*a.z);}
V3 normal(V3 a){const float n=length(a);return n>1.e-6f?V3{a.x/n,a.y/n,a.z/n}:V3{0,0,0};}

bool rt1ProofRequested(const bool beauty) {
    wchar_t flag[4]{};
    const DWORD len=GetEnvironmentVariableW(L"RW_GPU_RT1_EXPERIMENTAL",flag,4);
    // Fail closed: a missing, truncated or non-literal value means legacy.
    return len>0 && len<4 && rw_rt_beauty::enabled(beauty,flag);
}
bool shaderLibrary(std::vector<uint8_t>& code, std::string& error,bool rt1) {
    HMODULE self=nullptr;
    if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
        GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        reinterpret_cast<LPCWSTR>(&rw_gpu_backend_abi_version),&self)) {
        error="RW_GPU_DXR_MODULE_PATH_UNAVAILABLE";return false;
    }
    wchar_t path[MAX_PATH]{};
    const DWORD count=GetModuleFileNameW(self,path,MAX_PATH);
    if (!count || count>=MAX_PATH-40) {error="RW_GPU_DXR_MODULE_PATH_TOO_LONG";return false;}
    wchar_t* slash=std::wcsrchr(path,L'\\');
    if (!slash) {error="RW_GPU_DXR_MODULE_DIRECTORY_INVALID";return false;}
    *(slash+1)=L'\0';
    if (wcscat_s(path,rw_rt_beauty::library(rt1))!=0) {
        error="RW_GPU_DXR_SHADER_PATH_INVALID";return false;
    }
    HANDLE file=CreateFileW(path,GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,
        FILE_ATTRIBUTE_NORMAL,nullptr);
    if (file==INVALID_HANDLE_VALUE) {error="RW_GPU_DXR_SHADER_LIBRARY_MISSING";return false;}
    LARGE_INTEGER size{};
    if (!GetFileSizeEx(file,&size) || size.QuadPart<=0 || size.QuadPart>4*1024*1024) {
        CloseHandle(file);error="RW_GPU_DXR_SHADER_LIBRARY_SIZE_INVALID";return false;
    }
    code.resize(static_cast<size_t>(size.QuadPart));
    DWORD got=0;
    const bool ok=ReadFile(file,code.data(),static_cast<DWORD>(code.size()),&got,nullptr)!=FALSE;
    CloseHandle(file);
    if (!ok || got!=code.size()) {error="RW_GPU_DXR_SHADER_LIBRARY_READ_FAILED";return false;}
    return true;
}
D3D12_HEAP_PROPERTIES heap(D3D12_HEAP_TYPE type){
    D3D12_HEAP_PROPERTIES h{};h.Type=type;h.CreationNodeMask=1;h.VisibleNodeMask=1;return h;
}
D3D12_RESOURCE_DESC bufferDesc(uint64_t bytes){
    D3D12_RESOURCE_DESC d{};d.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;
    d.Width=bytes;d.Height=1;d.DepthOrArraySize=1;d.MipLevels=1;
    d.Format=DXGI_FORMAT_UNKNOWN;d.SampleDesc.Count=1;
    d.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;return d;
}
bool allocate(ID3D12Device5* dev,D3D12_HEAP_TYPE type,const D3D12_RESOURCE_DESC& desc,
    D3D12_RESOURCE_STATES state,ComPtr<ID3D12Resource>& result){
    auto prop=heap(type);
    return SUCCEEDED(dev->CreateCommittedResource(&prop,D3D12_HEAP_FLAG_NONE,&desc,
        state,nullptr,IID_PPV_ARGS(&result)));
}
void transition(ID3D12GraphicsCommandList4* commands,ID3D12Resource* res,
    D3D12_RESOURCE_STATES from,D3D12_RESOURCE_STATES to){
    D3D12_RESOURCE_BARRIER barrier{};barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    barrier.Transition.pResource=res;barrier.Transition.StateBefore=from;
    barrier.Transition.StateAfter=to;
    barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
    commands->ResourceBarrier(1,&barrier);
}
}
bool rwDxrRecordDebugFrame(ID3D12Device5* device,ID3D12GraphicsCommandList4* commands,
    ID3D12Resource* tlas,const RwGpuRenderFrameRequestV1& request,
    RwDxrDebugCapture& capture,std::string& error,uint32_t sampleIndex,
    const RwDxrBeautyBindings* beauty,bool present, bool firstInBatch, bool gpuAccumulate, bool copyReadback){
    if (!device || !commands || !tlas || request.width<1 || request.height<1 ||
        request.width>2048 || request.height>2048 ||
        uint64_t(request.width)*request.height>2073600) {
        error="RW_GPU_DXR_DEBUG_FRAME_INVALID";return false;
    }
    const V3 origin{request.camera_origin[0],request.camera_origin[1],request.camera_origin[2]};
    const V3 target{request.camera_target[0],request.camera_target[1],request.camera_target[2]};
    const V3 rawUp{request.camera_up[0],request.camera_up[1],request.camera_up[2]};
    V3 forward=normal(sub(target,origin));
    // RW 0.7: `forward` points INTO the scene. Screen-right = forward x up.
    // The old camera origin was on the opposite side of the target; merely
    // reversing cross() masked a handedness error without fixing the view.
    V3 right=normal(cross(forward,rawUp));
    V3 up=normal(cross(right,forward));
    if(length(forward)<.5f||length(right)<.5f||length(up)<.5f){
        error="RW_GPU_DXR_CAMERA_INVALID";return false;
    }
    if (beauty && (!beauty->surfaceBuffer || !beauty->normalBuffer ||
        !beauty->studioBuffer)) {
        error="RW_GPU_DXR_BEAUTY_BINDINGS_INVALID";return false;
    }
    // Pipeline lifetime is independent from target dimensions. A resize
    // recreates output/HDR/readback only, never RTPSO/root/SBT or BLAS/TLAS.
    const bool rt1=rt1ProofRequested(beauty!=nullptr);
    const bool pipelineCached=capture.state && capture.root && capture.shaderTable &&
        capture.beautyPipeline==(beauty!=nullptr) && capture.rt1Pipeline==rt1;
    constexpr uint64_t recordStride=D3D12_RAYTRACING_SHADER_TABLE_BYTE_ALIGNMENT;
    if(!pipelineCached){
        capture=RwDxrDebugCapture{};
        capture.beautyPipeline=beauty!=nullptr;
        capture.rt1Pipeline=rt1;
    std::vector<uint8_t> dxil;
    if(!shaderLibrary(dxil,error,rt1))return false;

    D3D12_DESCRIPTOR_RANGE range{};
    range.RangeType=D3D12_DESCRIPTOR_RANGE_TYPE_UAV;
    range.NumDescriptors=beauty?2:1;range.BaseShaderRegister=0;
    D3D12_ROOT_PARAMETER params[7]{};
    params[0].ParameterType=D3D12_ROOT_PARAMETER_TYPE_SRV;
    params[0].Descriptor.ShaderRegister=0;
    params[0].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
    params[1].ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
    params[1].DescriptorTable.NumDescriptorRanges=1;
    params[1].DescriptorTable.pDescriptorRanges=&range;
    params[1].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
    params[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
    params[2].Constants.ShaderRegister=0;
    params[2].Constants.Num32BitValues=16;
    params[2].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
    if(beauty) {
        for(UINT i=3;i<=5;++i) {
            params[i].ParameterType=D3D12_ROOT_PARAMETER_TYPE_SRV;
            params[i].Descriptor.ShaderRegister=i-2;
            params[i].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
        }
        params[6].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        params[6].Constants.ShaderRegister=1;
        params[6].Constants.Num32BitValues=8;
        params[6].ShaderVisibility=D3D12_SHADER_VISIBILITY_ALL;
    }
    D3D12_ROOT_SIGNATURE_DESC rootDesc{};
    rootDesc.NumParameters=beauty?7:3;rootDesc.pParameters=params;
    ComPtr<ID3DBlob> rootBytes,errorBytes;
    if(FAILED(D3D12SerializeRootSignature(&rootDesc,D3D_ROOT_SIGNATURE_VERSION_1,
        &rootBytes,&errorBytes)) ||
        FAILED(device->CreateRootSignature(0,rootBytes->GetBufferPointer(),
            rootBytes->GetBufferSize(),IID_PPV_ARGS(&capture.root)))){
        error="RW_GPU_DXR_ROOT_SIGNATURE_FAILED";return false;
    }
    D3D12_EXPORT_DESC exports[3]{};
    exports[0].Name=rt1?L"RW_RT_RayGen":(beauty?L"RW_DXR_RayGen_Beauty":L"RW_DXR_RayGen");
    exports[1].Name=rt1?L"RW_RT_Miss":(beauty?L"RW_DXR_Miss_Beauty":L"RW_DXR_Miss");
    exports[2].Name=rt1?L"RW_RT_ClosestHit":(beauty?L"RW_DXR_ClosestHit_Beauty":L"RW_DXR_ClosestHit");
    D3D12_DXIL_LIBRARY_DESC library{};
    library.DXILLibrary={dxil.data(),dxil.size()};
    library.NumExports=3;library.pExports=exports;
    D3D12_HIT_GROUP_DESC group{};
    group.HitGroupExport=L"RW_DXR_HitGroup";
    group.Type=D3D12_HIT_GROUP_TYPE_TRIANGLES;
    group.ClosestHitShaderImport=exports[2].Name;
    D3D12_RAYTRACING_SHADER_CONFIG shaderConfig{};
    shaderConfig.MaxPayloadSizeInBytes=sizeof(float)*4; // float3 radiance + uint depth
    shaderConfig.MaxAttributeSizeInBytes=sizeof(float)*2;
    D3D12_GLOBAL_ROOT_SIGNATURE globalRoot{capture.root.Get()};
    D3D12_RAYTRACING_PIPELINE_CONFIG pipeline{};
    pipeline.MaxTraceRecursionDepth=rw_rt_beauty::recursion_depth(beauty!=nullptr,rt1);
    D3D12_STATE_SUBOBJECT subobjects[5]{};
    subobjects[0]={D3D12_STATE_SUBOBJECT_TYPE_DXIL_LIBRARY,&library};
    subobjects[1]={D3D12_STATE_SUBOBJECT_TYPE_HIT_GROUP,&group};
    subobjects[2]={D3D12_STATE_SUBOBJECT_TYPE_RAYTRACING_SHADER_CONFIG,&shaderConfig};
    subobjects[3]={D3D12_STATE_SUBOBJECT_TYPE_GLOBAL_ROOT_SIGNATURE,&globalRoot};
    subobjects[4]={D3D12_STATE_SUBOBJECT_TYPE_RAYTRACING_PIPELINE_CONFIG,&pipeline};
    D3D12_STATE_OBJECT_DESC stateDesc{};
    stateDesc.Type=D3D12_STATE_OBJECT_TYPE_RAYTRACING_PIPELINE;
    stateDesc.NumSubobjects=5;stateDesc.pSubobjects=subobjects;
    if(FAILED(device->CreateStateObject(&stateDesc,IID_PPV_ARGS(&capture.state)))){
        error="RW_GPU_DXR_STATE_OBJECT_FAILED";return false;
    }
    ComPtr<ID3D12StateObjectProperties> properties;
    if(FAILED(capture.state.As(&properties))){error="RW_GPU_DXR_STATE_PROPERTIES_FAILED";return false;}
    const void* ids[3]={properties->GetShaderIdentifier(exports[0].Name),
        properties->GetShaderIdentifier(exports[1].Name),
        properties->GetShaderIdentifier(L"RW_DXR_HitGroup")};
    for(const auto* id:ids)if(!id){error="RW_GPU_DXR_SHADER_IDENTIFIER_MISSING";return false;}
    auto tableDesc=bufferDesc(recordStride*3);
    if(!allocate(device,D3D12_HEAP_TYPE_UPLOAD,tableDesc,
        D3D12_RESOURCE_STATE_GENERIC_READ,capture.shaderTable)){
        error="RW_GPU_DXR_SHADER_TABLE_ALLOCATION_FAILED";return false;
    }
    uint8_t* sbt=nullptr;D3D12_RANGE empty{0,0};
    if(FAILED(capture.shaderTable->Map(0,&empty,reinterpret_cast<void**>(&sbt)))||!sbt){
        error="RW_GPU_DXR_SHADER_TABLE_MAP_FAILED";return false;
    }
    std::memset(sbt,0,static_cast<size_t>(tableDesc.Width));
    for(int i=0;i<3;i++)std::memcpy(sbt+recordStride*i,ids[i],D3D12_SHADER_IDENTIFIER_SIZE_IN_BYTES);
    D3D12_RANGE written{0,static_cast<SIZE_T>(tableDesc.Width)};
    capture.shaderTable->Unmap(0,&written);

    } // Cached pipeline is independent of image resources.
    const bool imageCached=capture.output && capture.readback && capture.readbackBytes && capture.heap &&
        capture.timestampQueries && capture.timestampReadback &&
        (!beauty || capture.hdrAccum) &&
        capture.width==request.width && capture.height==request.height;
    if(!imageCached){
        capture.output.Reset();capture.readback.Reset();capture.hdrAccum.Reset();
        capture.heap.Reset();capture.timestampQueries.Reset();capture.timestampReadback.Reset();
        capture.readbackBytes=0;
    
    D3D12_RESOURCE_DESC image{};
    image.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;
    image.Width=request.width;image.Height=request.height;
    image.DepthOrArraySize=1;image.MipLevels=1;
    image.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
    image.SampleDesc.Count=1;image.Layout=D3D12_TEXTURE_LAYOUT_UNKNOWN;
    image.Flags=D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
    if(!allocate(device,D3D12_HEAP_TYPE_DEFAULT,image,
        D3D12_RESOURCE_STATE_UNORDERED_ACCESS,capture.output)){
        error="RW_GPU_DXR_OUTPUT_ALLOCATION_FAILED";return false;
    }
    D3D12_DESCRIPTOR_HEAP_DESC heapDesc{};
    heapDesc.Type=D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
    heapDesc.NumDescriptors=beauty?2:1;
    heapDesc.Flags=D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
    if(FAILED(device->CreateDescriptorHeap(&heapDesc,IID_PPV_ARGS(&capture.heap)))){
        error="RW_GPU_DXR_DESCRIPTOR_HEAP_FAILED";return false;
    }
    D3D12_UNORDERED_ACCESS_VIEW_DESC uav{};
    uav.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
    uav.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
    device->CreateUnorderedAccessView(capture.output.Get(),nullptr,&uav,
        capture.heap->GetCPUDescriptorHandleForHeapStart());
    if (beauty) {
        auto hdrDesc=image;
        hdrDesc.Format=DXGI_FORMAT_R32G32B32A32_FLOAT;
        if(!allocate(device,D3D12_HEAP_TYPE_DEFAULT,hdrDesc,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,capture.hdrAccum)){
            error="RW_GPU_DXR_HDR_ACCUM_ALLOCATION_FAILED";return false;
        }
        D3D12_UNORDERED_ACCESS_VIEW_DESC hdrUav{};
        hdrUav.ViewDimension=D3D12_UAV_DIMENSION_TEXTURE2D;
        hdrUav.Format=hdrDesc.Format;
        auto second=capture.heap->GetCPUDescriptorHandleForHeapStart();
        second.ptr+=device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        device->CreateUnorderedAccessView(capture.hdrAccum.Get(),nullptr,&hdrUav,second);
    }
    D3D12_QUERY_HEAP_DESC queryDesc{};
    queryDesc.Type=D3D12_QUERY_HEAP_TYPE_TIMESTAMP;
    queryDesc.Count=2;
    if(FAILED(device->CreateQueryHeap(&queryDesc,IID_PPV_ARGS(&capture.timestampQueries)))){
        error="RW_GPU_DXR_TIMESTAMP_HEAP_FAILED";return false;
    }
    if(!allocate(device,D3D12_HEAP_TYPE_READBACK,bufferDesc(sizeof(uint64_t)*2),
        D3D12_RESOURCE_STATE_COPY_DEST,capture.timestampReadback)){
        error="RW_GPU_DXR_TIMESTAMP_READBACK_FAILED";return false;
    }

    uint32_t rows=0;uint64_t rowBytes=0,total=0;
    device->GetCopyableFootprints(&image,0,1,0,&capture.footprint,&rows,&rowBytes,&total);
    const RwDxrReadbackLayout layout{capture.footprint.Offset,
        capture.footprint.Footprint.RowPitch,rowBytes,rows,total};
    RwDxrReadRange range{};
    if(total==0 || rows!=request.height || rowBytes!=uint64_t(request.width)*4 ||
       capture.footprint.Footprint.Height!=request.height ||
       !rwDxrReadbackRange(layout,range)){
        error="RW_GPU_DXR_READBACK_FOOTPRINT_INVALID";return false;
    }
    auto readbackDesc=bufferDesc(total);
    if(!allocate(device,D3D12_HEAP_TYPE_READBACK,readbackDesc,
        D3D12_RESOURCE_STATE_COPY_DEST,capture.readback)){
        error="RW_GPU_DXR_READBACK_ALLOCATION_FAILED";return false;
    }
    capture.readbackBytes=total;
    capture.beautyPipeline=beauty!=nullptr;
    capture.rt1Pipeline=rt1;
    capture.width=request.width;capture.height=request.height;
    } // End output resources setup (or resize).
    // A 0.6 tangent-half-angle matches the perspective preview in WebGL.
    // Orthographic rays reuse the same GPU pipeline with flag in frame.reserved.
    const float verticalHalf=(request.reserved==1u) ? length(rawUp) : 0.6f;
    const float horizontalHalf=verticalHalf*float(request.width)/float(request.height);
    float camera[16]={origin.x,origin.y,origin.z,static_cast<float>(sampleIndex),
        forward.x,forward.y,forward.z,static_cast<float>(request.reserved),
        right.x*horizontalHalf,right.y*horizontalHalf,right.z*horizontalHalf,present?1.0f:0.0f,
        up.x*verticalHalf,up.y*verticalHalf,up.z*verticalHalf,gpuAccumulate?1.0f:0.0f};
    ID3D12DescriptorHeap* heaps[]={capture.heap.Get()};
    commands->SetDescriptorHeaps(1,heaps);
    commands->SetComputeRootSignature(capture.root.Get());
    commands->SetComputeRootShaderResourceView(0,tlas->GetGPUVirtualAddress());
    commands->SetComputeRootDescriptorTable(1,capture.heap->GetGPUDescriptorHandleForHeapStart());
    commands->SetComputeRoot32BitConstants(2,16,camera,0);
    if(beauty) {
        commands->SetComputeRootShaderResourceView(3,
            beauty->surfaceBuffer->GetGPUVirtualAddress());
        commands->SetComputeRootShaderResourceView(4,
            beauty->normalBuffer->GetGPUVirtualAddress());
        commands->SetComputeRootShaderResourceView(5,
            beauty->studioBuffer->GetGPUVirtualAddress());
        commands->SetComputeRoot32BitConstants(6,8,beauty->lighting,0);
    }
    commands->SetPipelineState1(capture.state.Get());
    const D3D12_GPU_VIRTUAL_ADDRESS start=capture.shaderTable->GetGPUVirtualAddress();
    D3D12_DISPATCH_RAYS_DESC dispatch{};
    dispatch.RayGenerationShaderRecord={start,recordStride};
    dispatch.MissShaderTable={start+recordStride,recordStride,recordStride};
    dispatch.HitGroupTable={start+recordStride*2,recordStride,recordStride};
    dispatch.Width=request.width;dispatch.Height=request.height;dispatch.Depth=1;
    if (firstInBatch)
        commands->EndQuery(capture.timestampQueries.Get(),D3D12_QUERY_TYPE_TIMESTAMP,0);
    commands->DispatchRays(&dispatch);
    D3D12_RESOURCE_BARRIER barrier{};
    barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
    barrier.UAV.pResource=capture.output.Get();
    commands->ResourceBarrier(1,&barrier);
    if (beauty) {
        barrier.UAV.pResource=capture.hdrAccum.Get();
        commands->ResourceBarrier(1,&barrier);
    }
    // An intermediate sample never crosses the PCIe readback/IPC path.
    // UAV barriers above serialize HDR writes before the following DispatchRays.
    if(!present)return true;
    commands->EndQuery(capture.timestampQueries.Get(),D3D12_QUERY_TYPE_TIMESTAMP,1);
    commands->ResolveQueryData(capture.timestampQueries.Get(),D3D12_QUERY_TYPE_TIMESTAMP,
        0,2,capture.timestampReadback.Get(),0);
    // Composition presentation uses the same D3D12 texture, without ever
    // recording a GPU -> CPU readback copy. The presentation backend records
    // the output -> swapchain backbuffer copy on this command list instead.
    if (!copyReadback) return true;
    transition(commands,capture.output.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
        D3D12_RESOURCE_STATE_COPY_SOURCE);
    D3D12_TEXTURE_COPY_LOCATION src{};
    src.pResource=capture.output.Get();src.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
    D3D12_TEXTURE_COPY_LOCATION dst{};
    dst.pResource=capture.readback.Get();dst.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
    dst.PlacedFootprint=capture.footprint;
    commands->CopyTextureRegion(&dst,0,0,0,&src,nullptr);
    // Readback and UAV are reused after the fence has completed. Restore the
    // image state in the same command list for the next DispatchRays call.
    transition(commands,capture.output.Get(),D3D12_RESOURCE_STATE_COPY_SOURCE,
        D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    capture.width=request.width;capture.height=request.height;
    return true;
}
bool rwDxrReadDebugFrame(const RwDxrDebugCapture& capture,uint8_t* rgba8,
    uint64_t capacity,std::string& error){
    const uint64_t expected=uint64_t(capture.width)*capture.height*4;
    if(!capture.readback||!rgba8||!expected||expected>capacity){
        error="RW_GPU_DXR_FRAME_CAPACITY_INVALID";return false;
    }
    // The old End=Offset+RowPitch*Height can exceed GetCopyableFootprints'
    // allocation by up to 255 bytes if the final row contains padding.
    // This happens at many real viewport widths after the 1080p switch.
    const RwDxrReadbackLayout layout{capture.footprint.Offset,
        capture.footprint.Footprint.RowPitch,uint64_t(capture.width)*4,
        capture.height,capture.readbackBytes};
    RwDxrReadRange range{};
    if(!rwDxrReadbackRange(layout,range) ||
       range.end>std::numeric_limits<SIZE_T>::max()){
        error="RW_GPU_DXR_READBACK_LAYOUT_INVALID";return false;
    }
    void* raw=nullptr;
    const D3D12_RANGE read{static_cast<SIZE_T>(range.begin),
        static_cast<SIZE_T>(range.end)};
    const HRESULT mapped=capture.readback->Map(0,&read,&raw);
    if(FAILED(mapped)||!raw){
        ComPtr<ID3D12Device> owningDevice;
        HRESULT removed=S_OK;
        if(SUCCEEDED(capture.readback->GetDevice(IID_PPV_ARGS(&owningDevice))))
            removed=owningDevice->GetDeviceRemovedReason();
        char detail[180]{};
        std::snprintf(detail,sizeof(detail),
            "RW_GPU_DXR_READBACK_MAP_FAILED;hr=0x%08lX;device=0x%08lX;end=%llu;alloc=%llu",
            static_cast<unsigned long>(static_cast<uint32_t>(mapped)),
            static_cast<unsigned long>(static_cast<uint32_t>(removed)),
            static_cast<unsigned long long>(range.end),
            static_cast<unsigned long long>(capture.readbackBytes));
        error=detail;return false;
    }
    auto* pixels=static_cast<const uint8_t*>(raw)+capture.footprint.Offset;
    const size_t rowBytes=size_t(capture.width)*4;
    for(uint32_t y=0;y<capture.height;++y)
        std::memcpy(rgba8+size_t(y)*rowBytes,
            pixels+size_t(y)*capture.footprint.Footprint.RowPitch,rowBytes);
    D3D12_RANGE noWrite{0,0};capture.readback->Unmap(0,&noWrite);
    return true;
}
