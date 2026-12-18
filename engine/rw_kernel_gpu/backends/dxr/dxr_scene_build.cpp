// RW_KERNEL_GPU DXR N1.1: GPU geometry upload + hardware BLAS/TLAS build.
// Independent native backend. No RW_KERNEL_MAX/Tauri/scene editor dependencies.
// The v1 build entry is synchronous for the initial diagnostic acceptance gate:
// a successful result means a D3D12 queue fence completed, not just CPU planning.
// GPU buffers are released after the fence. Persistent scene lifetime is N1.2.
#include "rw_gpu_backend_abi.h"
#include "dxr_first_frame.h"
#include "dxr_beauty_resources.h"
#include "dxr_composition_presenter.h"
// Windows headers define min/max macros unless NOMINMAX is set.
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <d3d12.h>
#include <dxgi1_6.h>
#include <wrl/client.h>
#include <algorithm>
#include <chrono>
#include <cstdio>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <limits>
#include <memory>
#include <mutex>
#include <map>
#include <set>
#include <vector>
using Microsoft::WRL::ComPtr;

namespace {
constexpr uint32_t kMaxMeshes = 1024;
constexpr uint32_t kMaxInstances = 8192;
constexpr uint64_t kMaxGeometryBytes = 192ull * 1024 * 1024;
constexpr uint64_t kAbsoluteGpuLimit = 2ull * 1024 * 1024 * 1024;
constexpr DWORD kFenceTimeoutMs = 20000;

struct BuildContext {
    ComPtr<ID3D12Device5> device;
    ComPtr<ID3D12CommandQueue> queue;
    ComPtr<ID3D12CommandAllocator> allocator;
    ComPtr<ID3D12GraphicsCommandList4> commandList;
    // Reused across DispatchRays calls; monotonically increasing fence values.
    ComPtr<ID3D12Fence> completionFence;
    uint64_t nextFenceValue = 0;
    std::vector<ComPtr<ID3D12Resource>> resources; // all held through GPU fence
    ComPtr<ID3D12Resource> persistentTlas; // retained only after successful open
    std::map<uint64_t,ComPtr<ID3D12Resource>> persistentBlas;
    uint64_t gpuBytes = 0;
    uint64_t uploadBytes = 0;
    uint64_t budget = 0;
    bool reserve(uint64_t size) noexcept {
        if (size == 0 || size > budget || gpuBytes > budget - size) return false;
        gpuBytes += size;
        return true;
    }
};

void diagnostic(RwGpuSceneBuildResultV1* result, const char* text, int32_t status) noexcept {
    result->status = status;
    std::memset(result->diagnostic_ascii, 0, sizeof(result->diagnostic_ascii));
    if (text) {
        const size_t length = (std::min)(std::strlen(text), sizeof(result->diagnostic_ascii)-1);
        std::memcpy(result->diagnostic_ascii, text, length);
    }
}

bool meshValid(const RwGpuMeshV1& mesh) noexcept {
    if (!mesh.geometry_key || !mesh.positions_xyz || !mesh.indices ||
        mesh.vertex_count < 3 || !mesh.index_count || mesh.index_count % 3 != 0 ||
        mesh.vertex_count > 3'000'000 || mesh.index_count > 6'000'000) return false;
    for (size_t i = 0; i < static_cast<size_t>(mesh.vertex_count)*3; ++i)
        if (!std::isfinite(mesh.positions_xyz[i])) return false;
    for (size_t i = 0; i < mesh.index_count; ++i)
        if (mesh.indices[i] >= mesh.vertex_count) return false;
    return true;
}

bool requestValid(const RwGpuSceneBuildRequestV1& request) {
    if (request.size != sizeof(request) || request.abi_version != RW_GPU_BACKEND_ABI_VERSION ||
        request.mesh_count == 0 || request.mesh_count > kMaxMeshes ||
        request.instance_count == 0 || request.instance_count > kMaxInstances ||
        !request.meshes || !request.instances ||
        request.max_gpu_bytes == 0 || request.max_gpu_bytes > kAbsoluteGpuLimit) return false;
    std::set<uint64_t> keys;
    uint64_t bytes = 0;
    for (uint32_t i=0; i<request.mesh_count; ++i) {
        const auto& mesh = request.meshes[i];
        if (!meshValid(mesh) || !keys.insert(mesh.geometry_key).second) return false;
        const uint64_t next = uint64_t(mesh.vertex_count)*12 + uint64_t(mesh.index_count)*4;
        if (next > kMaxGeometryBytes || bytes > kMaxGeometryBytes-next) return false;
        bytes += next;
    }
    std::set<uint32_t> ids;
    for (uint32_t i=0; i<request.instance_count; ++i) {
        const auto& item = request.instances[i];
        if (!keys.count(item.geometry_key) || item.flags != 0 || item.instance_id >= 0x01000000u ||
            !ids.insert(item.instance_id).second) return false;
        for (float x : item.transform_3x4) if (!std::isfinite(x)) return false;
    }
    return true;
}

bool chooseDevice(BuildContext& ctx) noexcept {
    ComPtr<IDXGIFactory1> factory;
    if (FAILED(CreateDXGIFactory1(IID_PPV_ARGS(&factory)))) return false;
    size_t bestMemory = 0;
    for (UINT index=0;;++index) {
        ComPtr<IDXGIAdapter1> adapter;
        if (factory->EnumAdapters1(index,&adapter) == DXGI_ERROR_NOT_FOUND) break;
        if (!adapter) break;
        DXGI_ADAPTER_DESC1 desc{};
        if (FAILED(adapter->GetDesc1(&desc)) || (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE)) continue;
        ComPtr<ID3D12Device5> candidate;
        if (FAILED(D3D12CreateDevice(adapter.Get(),D3D_FEATURE_LEVEL_12_0,IID_PPV_ARGS(&candidate)))) continue;
        D3D12_FEATURE_DATA_D3D12_OPTIONS5 features{};
        if (FAILED(candidate->CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS5,&features,sizeof(features))) ||
            features.RaytracingTier < D3D12_RAYTRACING_TIER_1_0) continue;
        if (!ctx.device || desc.DedicatedVideoMemory > bestMemory) {
            ctx.device=candidate;
            bestMemory=desc.DedicatedVideoMemory;
        }
    }
    return ctx.device.Get() != nullptr;
}

D3D12_RESOURCE_DESC bufferDesc(uint64_t size, D3D12_RESOURCE_FLAGS flags) noexcept {
    D3D12_RESOURCE_DESC desc{};
    desc.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;
    desc.Width=size;
    desc.Height=1;
    desc.DepthOrArraySize=1;
    desc.MipLevels=1;
    desc.Format=DXGI_FORMAT_UNKNOWN;
    desc.SampleDesc.Count=1;
    desc.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
    desc.Flags=flags;
    return desc;
}

ComPtr<ID3D12Resource> allocate(BuildContext& ctx, uint64_t size,
                                D3D12_HEAP_TYPE heap, D3D12_RESOURCE_FLAGS flags,
                                D3D12_RESOURCE_STATES state) {
    ComPtr<ID3D12Resource> res;
    if (!ctx.reserve(size)) return res;
    D3D12_HEAP_PROPERTIES heapDesc{};
    heapDesc.Type=heap;
    heapDesc.CPUPageProperty=D3D12_CPU_PAGE_PROPERTY_UNKNOWN;
    heapDesc.MemoryPoolPreference=D3D12_MEMORY_POOL_UNKNOWN;
    heapDesc.CreationNodeMask=1;
    heapDesc.VisibleNodeMask=1;
    const D3D12_RESOURCE_DESC desc=bufferDesc(size,flags);
    if (FAILED(ctx.device->CreateCommittedResource(&heapDesc,D3D12_HEAP_FLAG_NONE,
            &desc,state,nullptr,IID_PPV_ARGS(&res)))) return {};
    ctx.resources.push_back(res);
    return res;
}

ComPtr<ID3D12Resource> uploadData(BuildContext& ctx,const void* data,uint64_t size) {
    if (size == 0 || !data) return {};
    auto upload=allocate(ctx,size,D3D12_HEAP_TYPE_UPLOAD,D3D12_RESOURCE_FLAG_NONE,
                         D3D12_RESOURCE_STATE_GENERIC_READ);
    if (!upload) return {};
    void* mapped=nullptr;
    D3D12_RANGE emptyRead{0,0};
    if (FAILED(upload->Map(0,&emptyRead,&mapped)) || !mapped) return {};
    std::memcpy(mapped,data,static_cast<size_t>(size));
    D3D12_RANGE written{0,static_cast<SIZE_T>(size)};
    upload->Unmap(0,&written);
    return upload;
}

void transition(ID3D12GraphicsCommandList4* list,ID3D12Resource* resource,
                D3D12_RESOURCE_STATES before,D3D12_RESOURCE_STATES after) noexcept {
    D3D12_RESOURCE_BARRIER barrier{};
    barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    barrier.Transition.pResource=resource;
    barrier.Transition.StateBefore=before;
    barrier.Transition.StateAfter=after;
    barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
    list->ResourceBarrier(1,&barrier);
}
void barrierAS(ID3D12GraphicsCommandList4* list) noexcept {
    D3D12_RESOURCE_BARRIER barrier{};
    barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
    barrier.UAV.pResource=nullptr;
    list->ResourceBarrier(1,&barrier);
}

ComPtr<ID3D12Resource> stageGPUBuffer(BuildContext& ctx,const void* data,uint64_t bytes) {
    auto staging=uploadData(ctx,data,bytes);
    if (!staging) return {};
    auto deviceLocal=allocate(ctx,bytes,D3D12_HEAP_TYPE_DEFAULT,D3D12_RESOURCE_FLAG_NONE,
                              D3D12_RESOURCE_STATE_COPY_DEST);
    if (!deviceLocal) return {};
    ctx.commandList->CopyBufferRegion(deviceLocal.Get(),0,staging.Get(),0,bytes);
    transition(ctx.commandList.Get(),deviceLocal.Get(),D3D12_RESOURCE_STATE_COPY_DEST,
               D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
    ctx.uploadBytes += bytes;
    return deviceLocal;
}

bool initializeCommands(BuildContext& ctx) noexcept {
    D3D12_COMMAND_QUEUE_DESC queueDesc{};
    queueDesc.Type=D3D12_COMMAND_LIST_TYPE_DIRECT;
    if (FAILED(ctx.device->CreateCommandQueue(&queueDesc,IID_PPV_ARGS(&ctx.queue)))) return false;
    if (FAILED(ctx.device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT,
                                                  IID_PPV_ARGS(&ctx.allocator)))) return false;
    return SUCCEEDED(ctx.device->CreateCommandList(0,D3D12_COMMAND_LIST_TYPE_DIRECT,
        ctx.allocator.Get(),nullptr,IID_PPV_ARGS(&ctx.commandList)));
}

bool waitForGPU(BuildContext& ctx, RwGpuSceneBuildResultV1* result) noexcept {
    if (FAILED(ctx.commandList->Close())) return false;
    ID3D12CommandList* lists[]={ctx.commandList.Get()};
    ctx.queue->ExecuteCommandLists(1,lists);
    if (!ctx.completionFence && FAILED(ctx.device->CreateFence(
            0,D3D12_FENCE_FLAG_NONE,IID_PPV_ARGS(&ctx.completionFence)))) return false;
    if (ctx.nextFenceValue==UINT64_MAX) return false;
    const uint64_t target=++ctx.nextFenceValue;
    if (FAILED(ctx.queue->Signal(ctx.completionFence.Get(),target))) return false;
    bool completed=ctx.completionFence->GetCompletedValue()>=target;
    if (!completed) {
        HANDLE done=CreateEventW(nullptr,FALSE,FALSE,nullptr);
        if (!done) return false;
        if (SUCCEEDED(ctx.completionFence->SetEventOnCompletion(target,done)))
            completed=WaitForSingleObject(done,kFenceTimeoutMs)==WAIT_OBJECT_0;
        CloseHandle(done);
    }
    if (FAILED(ctx.device->GetDeviceRemovedReason())) return false;
    if (completed) result->fence_completed_value=ctx.completionFence->GetCompletedValue();
    return completed && result->fence_completed_value >= target;
}

int32_t buildScene(const RwGpuSceneBuildRequestV1& request,RwGpuSceneBuildResultV1* result,
    const RwGpuRenderFrameRequestV1* frame=nullptr,uint8_t* rgba8=nullptr,uint64_t capacity=0,
    uint32_t sampleIndex=0, BuildContext* persistentContext=nullptr) {
    if (!requestValid(request)) {
        diagnostic(result,"RW_GPU_DXR_SCENE_REQUEST_INVALID",-2);return -2;
    }
    BuildContext ctx;
    ctx.budget=request.max_gpu_bytes;
    if (!chooseDevice(ctx)) {
        diagnostic(result,"RW_GPU_DXR_NO_COMPATIBLE_DEVICE",-3);return -3;
    }
    if (!initializeCommands(ctx)) {
        diagnostic(result,"RW_GPU_DXR_COMMAND_SETUP_FAILED",-4);return -4;
    }
    std::map<uint64_t,ComPtr<ID3D12Resource>> blasBuffers;
    std::vector<ComPtr<ID3D12Resource>> permanentResources;
    if (persistentContext) permanentResources.reserve(static_cast<size_t>(request.mesh_count)*3+1);
    ComPtr<ID3D12Resource> scratch;
    uint64_t scratchSize=0;
    struct PreparedMesh {
        uint64_t key;
        D3D12_RAYTRACING_GEOMETRY_DESC geometry{};
        D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO info{};
        ComPtr<ID3D12Resource> output;
    };
    std::vector<PreparedMesh> prepared;
    prepared.reserve(request.mesh_count);

    // Stage each unique mesh once, preserving local-space mesh sharing.
    for (uint32_t i=0;i<request.mesh_count;++i) {
        const RwGpuMeshV1& mesh=request.meshes[i];
        const uint64_t vertices=uint64_t(mesh.vertex_count)*3*sizeof(float);
        const uint64_t indices=uint64_t(mesh.index_count)*sizeof(uint32_t);
        auto positions=stageGPUBuffer(ctx,mesh.positions_xyz,vertices);
        auto elements=stageGPUBuffer(ctx,mesh.indices,indices);
        if (!positions || !elements) {
            diagnostic(result,"RW_GPU_DXR_GEOMETRY_UPLOAD_FAILED",-5);return -5;
        }
        if (persistentContext) {
            permanentResources.push_back(positions);
            permanentResources.push_back(elements);
        }
        PreparedMesh item{};
        item.key=mesh.geometry_key;
        item.geometry.Type=D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES;
        item.geometry.Flags=D3D12_RAYTRACING_GEOMETRY_FLAG_OPAQUE;
        auto& t=item.geometry.Triangles;
        t.VertexFormat=DXGI_FORMAT_R32G32B32_FLOAT;
        t.VertexCount=mesh.vertex_count;
        t.VertexBuffer.StartAddress=positions->GetGPUVirtualAddress();
        t.VertexBuffer.StrideInBytes=3*sizeof(float);
        t.IndexFormat=DXGI_FORMAT_R32_UINT;
        t.IndexCount=mesh.index_count;
        t.IndexBuffer=elements->GetGPUVirtualAddress();
        t.Transform3x4=0;
        D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS input{};
        input.Type=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL;
        input.Flags=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_TRACE;
        input.NumDescs=1;
        input.DescsLayout=D3D12_ELEMENTS_LAYOUT_ARRAY;
        input.pGeometryDescs=&item.geometry;
        ctx.device->GetRaytracingAccelerationStructurePrebuildInfo(&input,&item.info);
        if (!item.info.ResultDataMaxSizeInBytes || !item.info.ScratchDataSizeInBytes) {
            diagnostic(result,"RW_GPU_DXR_BLAS_PREBUILD_FAILED",-6);return -6;
        }
        scratchSize=(std::max)(scratchSize,item.info.ScratchDataSizeInBytes);
        item.output=allocate(ctx,item.info.ResultDataMaxSizeInBytes,D3D12_HEAP_TYPE_DEFAULT,
                             D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                             D3D12_RESOURCE_STATE_RAYTRACING_ACCELERATION_STRUCTURE);
        if (!item.output) {
            diagnostic(result,"RW_GPU_DXR_BLAS_ALLOCATION_FAILED",-7);return -7;
        }
        blasBuffers.emplace(item.key,item.output);
        if (persistentContext) permanentResources.push_back(item.output);
        prepared.push_back(std::move(item));
    }
    // TLAS instance buffer is kept alive through fence completion.
    std::vector<D3D12_RAYTRACING_INSTANCE_DESC> instanceData;
    instanceData.reserve(request.instance_count);
    for (uint32_t i=0;i<request.instance_count;++i) {
        const auto& source=request.instances[i];
        D3D12_RAYTRACING_INSTANCE_DESC instance{};
        std::memcpy(instance.Transform,source.transform_3x4,sizeof(instance.Transform));
        instance.InstanceID=source.instance_id;
        instance.InstanceMask=0xff;
        instance.InstanceContributionToHitGroupIndex=0;
        instance.Flags=D3D12_RAYTRACING_INSTANCE_FLAG_NONE;
        instance.AccelerationStructure=blasBuffers[source.geometry_key]->GetGPUVirtualAddress();
        instanceData.push_back(instance);
    }
    auto instanceUpload=uploadData(ctx,instanceData.data(),
        instanceData.size()*sizeof(D3D12_RAYTRACING_INSTANCE_DESC));
    if (!instanceUpload) {
        diagnostic(result,"RW_GPU_DXR_INSTANCE_UPLOAD_FAILED",-8);return -8;
    }
    D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS tlasInput{};
    tlasInput.Type=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_TOP_LEVEL;
    tlasInput.Flags=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_TRACE;
    tlasInput.NumDescs=request.instance_count;
    tlasInput.DescsLayout=D3D12_ELEMENTS_LAYOUT_ARRAY;
    tlasInput.InstanceDescs=instanceUpload->GetGPUVirtualAddress();
    D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO tlasInfo{};
    ctx.device->GetRaytracingAccelerationStructurePrebuildInfo(&tlasInput,&tlasInfo);
    if (!tlasInfo.ResultDataMaxSizeInBytes || !tlasInfo.ScratchDataSizeInBytes) {
        diagnostic(result,"RW_GPU_DXR_TLAS_PREBUILD_FAILED",-9);return -9;
    }
    scratchSize=(std::max)(scratchSize,tlasInfo.ScratchDataSizeInBytes);
    scratch=allocate(ctx,scratchSize,D3D12_HEAP_TYPE_DEFAULT,
                     D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                     D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    auto tlas=allocate(ctx,tlasInfo.ResultDataMaxSizeInBytes,D3D12_HEAP_TYPE_DEFAULT,
                       D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                       D3D12_RESOURCE_STATE_RAYTRACING_ACCELERATION_STRUCTURE);
    if (!scratch || !tlas) {
        diagnostic(result,"RW_GPU_DXR_AS_SCRATCH_OR_TLAS_ALLOCATION_FAILED",-10);return -10;
    }
    if (persistentContext) permanentResources.push_back(tlas);
    for (const auto& mesh: prepared) {
        D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC desc{};
        desc.Inputs.Type=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL;
        desc.Inputs.Flags=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_TRACE;
        desc.Inputs.NumDescs=1;
        desc.Inputs.DescsLayout=D3D12_ELEMENTS_LAYOUT_ARRAY;
        desc.Inputs.pGeometryDescs=&mesh.geometry;
        desc.DestAccelerationStructureData=mesh.output->GetGPUVirtualAddress();
        desc.ScratchAccelerationStructureData=scratch->GetGPUVirtualAddress();
        ctx.commandList->BuildRaytracingAccelerationStructure(&desc,0,nullptr);
        barrierAS(ctx.commandList.Get()); // shared scratch + TLAS visibility
    }
    D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC tlasDesc{};
    tlasDesc.Inputs=tlasInput;
    tlasDesc.DestAccelerationStructureData=tlas->GetGPUVirtualAddress();
    tlasDesc.ScratchAccelerationStructureData=scratch->GetGPUVirtualAddress();
    ctx.commandList->BuildRaytracingAccelerationStructure(&tlasDesc,0,nullptr);
    barrierAS(ctx.commandList.Get());
    RwDxrDebugCapture capture{};
    if (frame) {
        std::string error;
        if (!rwDxrRecordDebugFrame(ctx.device.Get(),ctx.commandList.Get(),tlas.Get(),
                                  *frame,capture,error,sampleIndex)) {
            diagnostic(result,error.c_str(),-13);return -13;
        }
    }
    if (!waitForGPU(ctx,result)) {
        diagnostic(result,"RW_GPU_DXR_FENCE_OR_DEVICE_FAILED",-11);return -11;
    }
    if (frame) {
        std::string error;
        if (!rwDxrReadDebugFrame(capture,rgba8,capacity,error)) {
            diagnostic(result,error.c_str(),-14);return -14;
        }
    }
    result->blas_built=request.mesh_count;
    result->tlas_instances=request.instance_count;
    result->uploaded_geometry_bytes=ctx.uploadBytes;
    result->allocated_gpu_bytes=ctx.gpuBytes;
    diagnostic(result,"RW_GPU_DXR_BLAS_TLAS_GPU_FENCE_COMPLETED",0);
    if (persistentContext) {
        // Only GPU-resident Mesh + BLAS + TLAS survive; scratch/upload staging
        // are released AFTER the initial build fence has completed.
        ctx.persistentTlas=tlas;
        ctx.persistentBlas=std::move(blasBuffers);
        ctx.resources=std::move(permanentResources);
        *persistentContext=std::move(ctx);
    }
    return 0;
}
} // namespace

RW_GPU_EXPORT int32_t rw_gpu_backend_build_scene_v1(
    const RwGpuSceneBuildRequestV1* request,
    RwGpuSceneBuildResultV1* result) noexcept {
    if (!result || result->size != sizeof(RwGpuSceneBuildResultV1) ||
        result->abi_version != RW_GPU_BACKEND_ABI_VERSION) return -1;
    RwGpuSceneBuildResultV1 output{};
    output.size=sizeof(output);
    output.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    if (!request) {
        diagnostic(&output,"RW_GPU_DXR_SCENE_REQUEST_MISSING",-1);
        *result=output;
        return -1;
    }
    // Never propagate an exception across the Rust/C ABI boundary.
    try {
        const int32_t code=buildScene(*request,&output);
        *result=output;
        return code;
    } catch (...) {
        diagnostic(&output,"RW_GPU_DXR_BUILD_EXCEPTION",-12);
        *result=output;
        return -12;
    }
}

// N1.2a: real DispatchRays + completed fence + RGBA8 readback, independent
// of RW_KERNEL_MAX; no render success is reported before the readback succeeds.
RW_GPU_EXPORT int32_t rw_gpu_backend_render_frame_v1(
    const RwGpuRenderFrameRequestV1* request,
    RwGpuRenderFrameResultV1* result,
    uint8_t* rgba8,uint64_t capacity) noexcept {
    if (!result || result->size != sizeof(RwGpuRenderFrameResultV1) ||
        result->abi_version != RW_GPU_BACKEND_ABI_VERSION) return -1;
    RwGpuRenderFrameResultV1 output{};
    output.size=sizeof(output);
    output.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    auto fail=[&](int32_t status,const char* diagnostic)->int32_t {
        output.status=status;
        const size_t count=(std::min)(std::strlen(diagnostic),sizeof(output.diagnostic_ascii)-1);
        std::memcpy(output.diagnostic_ascii,diagnostic,count);
        *result=output;
        return status;
    };
    if (!request || request->size!=sizeof(RwGpuRenderFrameRequestV1) ||
        request->abi_version!=RW_GPU_BACKEND_ABI_VERSION || request->reserved ||
        !request->scene || !rgba8 || request->width<1 || request->height<1 ||
        request->width>2048 || request->height>2048 ||
        uint64_t(request->width)*request->height>2073600 ||
        uint64_t(request->width)*request->height*4>capacity) {
        return fail(-1,"RW_GPU_DXR_FRAME_REQUEST_INVALID");
    }
    for (float value:request->camera_origin) if (!std::isfinite(value))
        return fail(-1,"RW_GPU_DXR_CAMERA_NONFINITE");
    for (float value:request->camera_target) if (!std::isfinite(value))
        return fail(-1,"RW_GPU_DXR_CAMERA_NONFINITE");
    for (float value:request->camera_up) if (!std::isfinite(value))
        return fail(-1,"RW_GPU_DXR_CAMERA_NONFINITE");
    try {
        RwGpuSceneBuildResultV1 build{};
        build.size=sizeof(build);build.abi_version=RW_GPU_BACKEND_ABI_VERSION;
        const int32_t status=buildScene(*request->scene,&build,request,rgba8,capacity);
        if(status!=0 || build.status!=0) {
            return fail(status!=0?status:build.status,
                reinterpret_cast<const char*>(build.diagnostic_ascii));
        }
        if(build.fence_completed_value<1)return fail(-15,"RW_GPU_DXR_FRAME_FENCE_INCOMPLETE");
        output.status=0;
        output.width=request->width;
        output.height=request->height;
        output.bytes_written=request->width*request->height*4;
        output.fence_completed_value=build.fence_completed_value;
        const char* done="RW_GPU_DXR_DISPATCH_READBACK_COMPLETED";
        std::memcpy(output.diagnostic_ascii,done,std::strlen(done));
        *result=output;
        return 0;
    } catch (...) {
        return fail(-16,"RW_GPU_DXR_FRAME_EXCEPTION");
    }
}

// Additive N1.2b entrypoint. The caller controls session lifetime and
// accumulation through RW_KERNEL_GPU. No renderer/editor state is retained.
RW_GPU_EXPORT int32_t rw_gpu_backend_render_sample_v1(
    const RwGpuRenderSampleRequestV1* request,
    RwGpuRenderFrameResultV1* result,
    uint8_t* rgba8,uint64_t capacity) noexcept {
    if (!result || result->size!=sizeof(RwGpuRenderFrameResultV1) ||
        result->abi_version!=RW_GPU_BACKEND_ABI_VERSION) return -1;
    RwGpuRenderFrameResultV1 output{};
    output.size=sizeof(output);output.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    auto fail=[&](int32_t code,const char* detail)->int32_t {
        output.status=code;
        const size_t n=(std::min)(std::strlen(detail),sizeof(output.diagnostic_ascii)-1);
        std::memcpy(output.diagnostic_ascii,detail,n);
        *result=output;return code;
    };
    if (!request || request->reserved || request->sample_index>=256 ||
        request->frame.size!=sizeof(RwGpuRenderFrameRequestV1) ||
        request->frame.abi_version!=RW_GPU_BACKEND_ABI_VERSION ||
        request->frame.reserved || !request->frame.scene || !rgba8 ||
        request->frame.width==0 || request->frame.height==0 ||
        request->frame.width>1024 || request->frame.height>1024 ||
        uint64_t(request->frame.width)*request->frame.height*4>capacity)
        return fail(-1,"RW_GPU_DXR_SAMPLE_REQUEST_INVALID");
    for (float value:request->frame.camera_origin) if (!std::isfinite(value))
        return fail(-1,"RW_GPU_DXR_CAMERA_NONFINITE");
    for (float value:request->frame.camera_target) if (!std::isfinite(value))
        return fail(-1,"RW_GPU_DXR_CAMERA_NONFINITE");
    for (float value:request->frame.camera_up) if (!std::isfinite(value))
        return fail(-1,"RW_GPU_DXR_CAMERA_NONFINITE");
    try {
        RwGpuSceneBuildResultV1 build{};
        build.size=sizeof(build);build.abi_version=RW_GPU_BACKEND_ABI_VERSION;
        const int32_t code=buildScene(*request->frame.scene,&build,&request->frame,
            rgba8,capacity,request->sample_index);
        if(code!=0 || build.status!=0) return fail(code!=0?code:build.status,
            reinterpret_cast<const char*>(build.diagnostic_ascii));
        if(build.fence_completed_value<1) return fail(-15,"RW_GPU_DXR_SAMPLE_FENCE_INCOMPLETE");
        output.status=0;output.width=request->frame.width;
        output.height=request->frame.height;
        output.bytes_written=request->frame.width*request->frame.height*4;
        output.fence_completed_value=build.fence_completed_value;
        const char* done="RW_GPU_DXR_SAMPLE_READBACK_COMPLETED";
        std::memcpy(output.diagnostic_ascii,done,std::strlen(done));
        *result=output;return 0;
    } catch (...) {return fail(-16,"RW_GPU_DXR_SAMPLE_EXCEPTION");}
}


// N1.2c: native-only persistent GPU scene. The three accepted stateless
// diagnostics remain available and unmodified for regression/rollback.
// The process-local mutex serializes Open/Dispatch/Close on one command list.
namespace {
struct PersistentDxrScene {
    BuildContext gpu;
    uint32_t width=0,height=0;
    uint64_t revision=0;
    uint32_t blasCount=0,instanceCount=0;
    uint32_t tlasBuilds=1;
    uint64_t transformRevision=0;
    bool poisoned=false; // fail closed if a GPU update fails after command reset
    std::map<uint32_t,uint64_t> topology; // stable InstanceID -> GeometryKey
    RwDxrBeautyResources beauty; // independent preview materials + HDR, optional
    RwDxrDebugCapture frameCapture; // persistent DXR pipeline and GPU output
    std::unique_ptr<RwDxrCompositionPresenter> composition; // opt-in native HWND target
};
std::mutex gPersistentMutex;
std::map<uint64_t,std::unique_ptr<PersistentDxrScene>> gPersistentScenes;
uint64_t gNextPersistentToken=0;
constexpr size_t kMaxPersistentScenes=2;

void persistentError(RwGpuPersistentSceneResultV1& out,int32_t status,const char* description) noexcept {
    out.status=status;
    const size_t length=(std::min)(std::strlen(description),sizeof(out.diagnostic_ascii)-1);
    std::memcpy(out.diagnostic_ascii,description,length);
}
void frameError(RwGpuRenderFrameResultV1& out,int32_t status,const char* description) noexcept {
    out.status=status;
    const size_t length=(std::min)(std::strlen(description),sizeof(out.diagnostic_ascii)-1);
    std::memcpy(out.diagnostic_ascii,description,length);
}
bool cameraValid(const float (&v)[3]) noexcept {
    for (float item:v) if (!std::isfinite(item)) return false;
    return true;
}
}
RW_GPU_EXPORT int32_t rw_gpu_backend_open_persistent_scene_v1(
    const RwGpuRenderFrameRequestV1* request,RwGpuPersistentSceneResultV1* result) noexcept {
    if (!result || result->size!=sizeof(RwGpuPersistentSceneResultV1) ||
        result->abi_version!=RW_GPU_BACKEND_ABI_VERSION) return -1;
    RwGpuPersistentSceneResultV1 out{};
    out.size=sizeof(out);out.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    auto fail=[&](int32_t status,const char* msg)->int32_t {
        persistentError(out,status,msg);*result=out;return status;
    };
    if (!request || request->size!=sizeof(RwGpuRenderFrameRequestV1) ||
        request->abi_version!=RW_GPU_BACKEND_ABI_VERSION || request->reserved ||
        !request->scene || request->width==0 || request->height==0 ||
        request->width>2048 || request->height>2048 ||
        uint64_t(request->width)*request->height>2073600 ||
        !cameraValid(request->camera_origin)||!cameraValid(request->camera_target)||
        !cameraValid(request->camera_up))
        return fail(-1,"RW_GPU_DXR_PERSISTENT_OPEN_INVALID");
    try {
        std::lock_guard<std::mutex> lock(gPersistentMutex);
        if (gPersistentScenes.size()>=kMaxPersistentScenes)
            return fail(-2,"RW_GPU_DXR_PERSISTENT_SESSION_LIMIT");
        auto session=std::make_unique<PersistentDxrScene>();
        RwGpuSceneBuildResultV1 built{};
        built.size=sizeof(built);built.abi_version=RW_GPU_BACKEND_ABI_VERSION;
        const int32_t status=buildScene(*request->scene,&built,nullptr,nullptr,0,0,&session->gpu);
        if(status!=0||built.status!=0)
            return fail(status?status:built.status,
                reinterpret_cast<const char*>(built.diagnostic_ascii));
        if(built.fence_completed_value<1 || !session->gpu.persistentTlas)
            return fail(-3,"RW_GPU_DXR_PERSISTENT_BUILD_INCOMPLETE");
        if (gNextPersistentToken==(std::numeric_limits<uint64_t>::max)())
            return fail(-4,"RW_GPU_DXR_PERSISTENT_TOKEN_EXHAUSTED");
        const uint64_t token=++gNextPersistentToken;
        session->width=request->width;session->height=request->height;
        session->revision=request->scene->scene_revision;
        session->blasCount=built.blas_built;session->instanceCount=built.tlas_instances;
        for(uint32_t i=0;i<request->scene->instance_count;++i){
            const auto& instance=request->scene->instances[i];
            session->topology.emplace(instance.instance_id,instance.geometry_key);
        }
        // Copy interpolated normals while caller-owned Mesh bytes still exist.
        // A PBR-specific failure must not disable accepted debug sessions.
        session->beauty.prepare(*request->scene,session->beauty.preparationError);
        out.session_id=token;out.scene_revision=session->revision;
        out.blas_built=built.blas_built;out.tlas_instances=built.tlas_instances;
        out.scene_builds=1; // measured at the one successful buildScene() call above
        out.allocated_gpu_bytes=built.allocated_gpu_bytes;
        out.uploaded_geometry_bytes=built.uploaded_geometry_bytes;
        out.fence_completed_value=built.fence_completed_value;
        gPersistentScenes.emplace(token,std::move(session));
        persistentError(out,0,"RW_GPU_DXR_PERSISTENT_SCENE_READY");
        *result=out;return 0;
    } catch (...) {return fail(-5,"RW_GPU_DXR_PERSISTENT_OPEN_EXCEPTION");}
}
RW_GPU_EXPORT int32_t rw_gpu_backend_render_persistent_sample_v1(
    const RwGpuPersistentSampleRequestV1* request,RwGpuRenderFrameResultV1* result,
    uint8_t* rgba8,uint64_t capacity) noexcept {
    if (!result || result->size!=sizeof(RwGpuRenderFrameResultV1) ||
        result->abi_version!=RW_GPU_BACKEND_ABI_VERSION) return -1;
    RwGpuRenderFrameResultV1 out{};
    out.size=sizeof(out);out.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    auto fail=[&](int32_t status,const char* msg)->int32_t {
        frameError(out,status,msg);*result=out;return status;
    };
    if (!request || request->size!=sizeof(RwGpuPersistentSampleRequestV1) ||
        request->abi_version!=RW_GPU_BACKEND_ABI_VERSION || !request->session_id ||
        request->reserved || request->reserved2>1 || request->sample_index>=256 ||
        !cameraValid(request->camera_origin)||!cameraValid(request->camera_target)||
        !cameraValid(request->camera_up) || !rgba8)
        return fail(-1,"RW_GPU_DXR_PERSISTENT_SAMPLE_INVALID");
    try {
        std::lock_guard<std::mutex> lock(gPersistentMutex);
        const auto entry=gPersistentScenes.find(request->session_id);
        if(entry==gPersistentScenes.end())return fail(-2,"RW_GPU_DXR_PERSISTENT_TOKEN_UNKNOWN");
        auto& session=*entry->second;
        if(session.poisoned)return fail(-9,"RW_GPU_DXR_PERSISTENT_SCENE_POISONED");
        if(uint64_t(session.width)*session.height*4>capacity)
            return fail(-3,"RW_GPU_DXR_PERSISTENT_SAMPLE_CAPACITY_INVALID");
        auto& gpu=session.gpu;
        // Previous sample is fence-complete before resetting allocator/list.
        if(FAILED(gpu.allocator->Reset()) ||
            FAILED(gpu.commandList->Reset(gpu.allocator.Get(),nullptr))){
            session.poisoned=true;
            return fail(-4,"RW_GPU_DXR_PERSISTENT_COMMAND_RESET_FAILED");
        }
        RwGpuRenderFrameRequestV1 frame{};
        frame.size=sizeof(frame);frame.abi_version=RW_GPU_BACKEND_ABI_VERSION;
        frame.width=session.width;frame.height=session.height;
        std::memcpy(frame.camera_origin,request->camera_origin,sizeof(frame.camera_origin));
        std::memcpy(frame.camera_target,request->camera_target,sizeof(frame.camera_target));
        std::memcpy(frame.camera_up,request->camera_up,sizeof(frame.camera_up));
        auto& capture=session.frameCapture;std::string detail;
        frame.reserved=request->reserved2; // 0 perspective, 1 orthographic
        const RwDxrBeautyBindings bindings=session.beauty.bindings();
        const RwDxrBeautyBindings* beauty=session.beauty.ready?&bindings:nullptr;
        using TraceClock=std::chrono::steady_clock;
        const auto recordStart=TraceClock::now();
        if(!rwDxrRecordDebugFrame(gpu.device.Get(),gpu.commandList.Get(),
            gpu.persistentTlas.Get(),frame,capture,detail,request->sample_index,beauty)){
            session.poisoned=true;
            return fail(-5,detail.c_str());
        }
        const auto recordEnd=TraceClock::now();
        RwGpuSceneBuildResultV1 fence{};
        fence.size=sizeof(fence);fence.abi_version=RW_GPU_BACKEND_ABI_VERSION;
        if(!waitForGPU(gpu,&fence)){
            session.poisoned=true;
            return fail(-6,"RW_GPU_DXR_PERSISTENT_DISPATCH_FENCE_FAILED");
        }
        const auto fenceEnd=TraceClock::now();
        if(!rwDxrReadDebugFrame(capture,rgba8,capacity,detail))
            return fail(-7,detail.c_str());
        const auto readbackEnd=TraceClock::now();
        const auto milliseconds=[](TraceClock::time_point a,TraceClock::time_point b){
            return std::chrono::duration<double,std::milli>(b-a).count();};
        char timings[220]{};
        std::snprintf(timings,sizeof(timings),
            "RW_GPU_DXR_PERSISTENT_SAMPLE_READBACK_COMPLETED;recordCpuMs=%.3f;fenceWaitCpuMs=%.3f;readbackCpuMs=%.3f",
            milliseconds(recordStart,recordEnd),milliseconds(recordEnd,fenceEnd),
            milliseconds(fenceEnd,readbackEnd));
        out.width=session.width;out.height=session.height;
        out.bytes_written=session.width*session.height*4;
        out.fence_completed_value=fence.fence_completed_value;
        frameError(out,0,timings);
        *result=out;return 0;
    } catch (...) {return fail(-8,"RW_GPU_DXR_PERSISTENT_SAMPLE_EXCEPTION");}
}
// R7-RC6 native output resizing; retains device, BLAS, TLAS, RTPSO, SBT.
// The command gate ensures the preceding render/readback fence completed.
RW_GPU_EXPORT int32_t rw_gpu_backend_resize_persistent_output_v2(
    const RwGpuPersistentOutputResizeV2* request,RwGpuRenderFrameResultV1* result) noexcept {
    if(!result||result->size!=sizeof(RwGpuRenderFrameResultV1)||
       result->abi_version!=RW_GPU_BACKEND_ABI_VERSION)return -1;
    RwGpuRenderFrameResultV1 out{};
    out.size=sizeof(out);out.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    auto fail=[&](int32_t code,const char* reason)->int32_t {
        frameError(out,code,reason);*result=out;return code;
    };
    if(!request || request->size!=sizeof(RwGpuPersistentOutputResizeV2) ||
        request->abi_version!=RW_GPU_BACKEND_ABI_VERSION || !request->session_id ||
        request->width==0||request->height==0||request->width>2048||request->height>2048||
        uint64_t(request->width)*request->height>2073600)
        return fail(-1,"RW_GPU_DXR_OUTPUT_RESIZE_INVALID");
    try{
        std::lock_guard<std::mutex> lock(gPersistentMutex);
        const auto found=gPersistentScenes.find(request->session_id);
        if(found==gPersistentScenes.end())return fail(-2,"RW_GPU_DXR_OUTPUT_RESIZE_UNKNOWN_SESSION");
        auto& session=*found->second;
        if(session.poisoned)return fail(-3,"RW_GPU_DXR_PERSISTENT_SCENE_POISONED");
        if(session.composition && session.composition->attached()){
            std::string resizeError;
            if(!session.composition->resize(request->width,request->height,resizeError))
                return fail(-5,resizeError.c_str());
        }
        session.width=request->width;
        session.height=request->height;
        // Release only output-dependent resources; rwDxrRecordDebugFrame will
        // allocate new UAV/HDR/readback and preserve cached RTPSO on next use.
        auto& frame=session.frameCapture;
        frame.output.Reset();frame.hdrAccum.Reset();frame.readback.Reset();
        frame.heap.Reset();frame.timestampQueries.Reset();frame.timestampReadback.Reset();
        frame.width=0;frame.height=0;frame.readbackBytes=0;
        out.width=session.width;out.height=session.height;
        frameError(out,0,"RW_GPU_DXR_OUTPUT_RESIZED_NO_AS_REBUILD");
        *result=out;return 0;
    }catch(...){return fail(-4,"RW_GPU_DXR_OUTPUT_RESIZE_EXCEPTION");}
}
// R7-RC6: multiple samples in one D3D12 submission. HDR averaging and
// display transform run on the GPU. Only the last output is read back.
// This is an independent GPU-backend C ABI, not a WebView-specific path.
RW_GPU_EXPORT int32_t rw_gpu_backend_render_persistent_batch_v2(
    const RwGpuPersistentBatchRequestV2* request,RwGpuRenderFrameResultV1* result,
    uint8_t* rgba8,uint64_t capacity) noexcept {
    if(!result || result->size!=sizeof(RwGpuRenderFrameResultV1) ||
        result->abi_version!=RW_GPU_BACKEND_ABI_VERSION)return -1;
    RwGpuRenderFrameResultV1 out{};
    out.size=sizeof(out);out.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    auto fail=[&](int32_t code,const char* reason)->int32_t {
        frameError(out,code,reason);*result=out;return code;
    };
    if(!request || request->size!=sizeof(RwGpuPersistentBatchRequestV2) ||
        request->abi_version!=RW_GPU_BACKEND_ABI_VERSION || !request->session_id ||
        request->flags || request->projection>1 || request->sample_count==0 ||
        request->sample_count>4 || request->first_sample_index>=256 ||
        request->sample_count>256-request->first_sample_index ||
        !cameraValid(request->camera_origin)||!cameraValid(request->camera_target)||
        !cameraValid(request->camera_up)||!rgba8)
        return fail(-1,"RW_GPU_DXR_BATCH_V2_REQUEST_INVALID");
    try {
        std::lock_guard<std::mutex> lock(gPersistentMutex);
        const auto found=gPersistentScenes.find(request->session_id);
        if(found==gPersistentScenes.end())return fail(-2,"RW_GPU_DXR_BATCH_V2_TOKEN_UNKNOWN");
        auto& session=*found->second;
        if(session.poisoned)return fail(-9,"RW_GPU_DXR_PERSISTENT_SCENE_POISONED");
        if(uint64_t(session.width)*session.height*4>capacity)
            return fail(-3,"RW_GPU_DXR_BATCH_V2_FRAME_CAPACITY");
        auto& gpu=session.gpu;
        if(FAILED(gpu.allocator->Reset())||
            FAILED(gpu.commandList->Reset(gpu.allocator.Get(),nullptr))){
            session.poisoned=true;
            return fail(-4,"RW_GPU_DXR_BATCH_V2_COMMAND_RESET_FAILED");
        }
        RwGpuRenderFrameRequestV1 frame{};
        frame.size=sizeof(frame);frame.abi_version=RW_GPU_BACKEND_ABI_VERSION;
        frame.width=session.width;frame.height=session.height;
        frame.reserved=request->projection;
        std::memcpy(frame.camera_origin,request->camera_origin,sizeof(frame.camera_origin));
        std::memcpy(frame.camera_target,request->camera_target,sizeof(frame.camera_target));
        std::memcpy(frame.camera_up,request->camera_up,sizeof(frame.camera_up));
        auto& capture=session.frameCapture;std::string detail;
        const RwDxrBeautyBindings bindings=session.beauty.bindings();
        const RwDxrBeautyBindings* beauty=session.beauty.ready?&bindings:nullptr;
        using Clock=std::chrono::steady_clock;
        const auto begin=Clock::now();
        for(uint32_t i=0;i<request->sample_count;++i){
            const bool last=i==request->sample_count-1;
            if(!rwDxrRecordDebugFrame(gpu.device.Get(),gpu.commandList.Get(),
                gpu.persistentTlas.Get(),frame,capture,detail,
                request->first_sample_index+i,beauty,last,i==0,true)){
                session.poisoned=true;
                return fail(-5,detail.c_str());
            }
        }
        const auto recorded=Clock::now();
        RwGpuSceneBuildResultV1 fence{};
        fence.size=sizeof(fence);fence.abi_version=RW_GPU_BACKEND_ABI_VERSION;
        if(!waitForGPU(gpu,&fence)){
            session.poisoned=true;
            return fail(-6,"RW_GPU_DXR_BATCH_V2_FENCE_FAILED");
        }
        const auto waited=Clock::now();
        if(!rwDxrReadDebugFrame(capture,rgba8,capacity,detail))
            return fail(-7,detail.c_str());
        const auto read=Clock::now();
        // Query timestamps after the SAME fence as the pixel readback.
        // This is GPU elapsed time, not the CPU fenceWait wall interval.
        double hardwareMs=-1.0;
        uint64_t frequency=0;
        if(capture.timestampReadback && SUCCEEDED(gpu.queue->GetTimestampFrequency(&frequency)) && frequency){
            void* ptr=nullptr;
            D3D12_RANGE range{0,sizeof(uint64_t)*2};
            if(SUCCEEDED(capture.timestampReadback->Map(0,&range,&ptr))&&ptr){
                const auto* ticks=static_cast<const uint64_t*>(ptr);
                if(ticks[1]>=ticks[0])
                    hardwareMs=1000.0*double(ticks[1]-ticks[0])/double(frequency);
                const D3D12_RANGE written{0,0};
                capture.timestampReadback->Unmap(0,&written);
            }
        }
        auto ms=[](Clock::time_point a,Clock::time_point b){
            return std::chrono::duration<double,std::milli>(b-a).count();};
        char timings[220]{};
        std::snprintf(timings,sizeof(timings),
            "RW_GPU_DXR_GPU_HDR_BATCH_V2;gpuDispatchMs=%.3f;recordCpuMs=%.3f;fenceWaitCpuMs=%.3f;readbackCpuMs=%.3f;samples=%u;integrator=%s",
            hardwareMs,ms(begin,recorded),ms(recorded,waited),ms(waited,read),
            request->sample_count,capture.rt1Pipeline?"RT1A":"LEGACY");
        out.width=session.width;out.height=session.height;
        out.bytes_written=session.width*session.height*4;
        out.fence_completed_value=fence.fence_completed_value;
        frameError(out,0,timings);
        *result=out;return 0;
    }catch(...){return fail(-8,"RW_GPU_DXR_BATCH_V2_EXCEPTION");}
}
// R7-RC10 opt-in D3D12 composition: attach to a dedicated native HWND.
// This API does not turn Tauri's existing *windowed* WebView2 controller into
// a composition controller. That host integration must be validated separately.
RW_GPU_EXPORT int32_t rw_gpu_backend_attach_composition_v3(
    const RwGpuCompositionAttachV3* request,RwGpuRenderFrameResultV1* result) noexcept {
    if(!result || result->size!=sizeof(RwGpuRenderFrameResultV1) ||
       result->abi_version!=RW_GPU_BACKEND_ABI_VERSION)return -1;
    RwGpuRenderFrameResultV1 out{};
    out.size=sizeof(out);out.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    auto fail=[&](int32_t code,const char* message)->int32_t{
        frameError(out,code,message);*result=out;return code;
    };
    if(!request || request->size!=sizeof(RwGpuCompositionAttachV3) ||
       request->abi_version!=RW_GPU_BACKEND_ABI_VERSION || !request->session_id ||
       !request->hwnd_value || request->flags || request->reserved)
        return fail(-1,"RW_GPU_COMPOSITION_ATTACH_REQUEST_INVALID");
    try {
        std::lock_guard<std::mutex> lock(gPersistentMutex);
        const auto found=gPersistentScenes.find(request->session_id);
        if(found==gPersistentScenes.end())return fail(-2,"RW_GPU_COMPOSITION_SESSION_UNKNOWN");
        auto& session=*found->second;
        if(session.poisoned)return fail(-9,"RW_GPU_DXR_PERSISTENT_SCENE_POISONED");
        if(request->width!=session.width || request->height!=session.height)
            return fail(-3,"RW_GPU_COMPOSITION_DIMENSIONS_MISMATCH");
        if(session.composition && session.composition->attached())
            return fail(-4,"RW_GPU_COMPOSITION_ALREADY_ATTACHED");
        auto presenter=std::make_unique<RwDxrCompositionPresenter>();
        std::string error;
        const HWND target=reinterpret_cast<HWND>(
            static_cast<uintptr_t>(request->hwnd_value));
        if(!presenter->attach(target,session.gpu.device.Get(),session.gpu.queue.Get(),
                              session.width,session.height,error))
            return fail(-5,error.c_str());
        session.composition=std::move(presenter);
        out.width=session.width;out.height=session.height;
        return fail(0,"RW_GPU_COMPOSITION_D3D12_TARGET_ATTACHED");
    }catch(...){return fail(-6,"RW_GPU_COMPOSITION_ATTACH_EXCEPTION");}
}

// RC12: same persistent DXR resources, but attach to a host-owned DComp visual.
// Host gives a trusted COM pointer in this same process; no DOM/Tauri types.
RW_GPU_EXPORT int32_t rw_gpu_backend_attach_composition_visual_v4(
    const RwGpuCompositionVisualAttachV4* request,
    RwGpuRenderFrameResultV1* result) noexcept {
    if(!result || result->size!=sizeof(RwGpuRenderFrameResultV1) ||
       result->abi_version!=RW_GPU_BACKEND_ABI_VERSION)return -1;
    RwGpuRenderFrameResultV1 out{};
    out.size=sizeof(out);out.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    auto fail=[&](int32_t code,const char* message)->int32_t{
        frameError(out,code,message);*result=out;return code;
    };
    if(!request || request->size!=sizeof(RwGpuCompositionVisualAttachV4) ||
       request->abi_version!=RW_GPU_BACKEND_ABI_VERSION || !request->session_id ||
       !request->visual_value || request->flags || request->reserved ||
       request->width==0 || request->height==0)
        return fail(-1,"RW_GPU_COMPOSITION_VISUAL_REQUEST_INVALID");
    try{
        std::lock_guard<std::mutex> lock(gPersistentMutex);
        const auto found=gPersistentScenes.find(request->session_id);
        if(found==gPersistentScenes.end())return fail(-2,"RW_GPU_COMPOSITION_SESSION_UNKNOWN");
        auto& session=*found->second;
        if(session.poisoned)return fail(-9,"RW_GPU_DXR_PERSISTENT_SCENE_POISONED");
        if(request->width!=session.width || request->height!=session.height)
            return fail(-3,"RW_GPU_COMPOSITION_DIMENSIONS_MISMATCH");
        if(session.composition && session.composition->attached())
            return fail(-4,"RW_GPU_COMPOSITION_ALREADY_ATTACHED");
        auto presenter=std::make_unique<RwDxrCompositionPresenter>();
        std::string error;
        auto* visual=reinterpret_cast<IDCompositionVisual*>(
            static_cast<uintptr_t>(request->visual_value));
        if(!presenter->attachVisual(visual,session.gpu.device.Get(),
               session.gpu.queue.Get(),session.width,session.height,error))
            return fail(-5,error.c_str());
        session.composition=std::move(presenter);
        out.width=session.width;out.height=session.height;
        return fail(0,"RW_GPU_COMPOSITION_HOST_VISUAL_ATTACHED_V4");
    }catch(...){return fail(-6,"RW_GPU_COMPOSITION_VISUAL_ATTACH_EXCEPTION");}
}

// One GPU submission: TraceRay -> HDR accumulate -> SDR resolve -> D3D12
// CopyResource(swapchain) -> fence -> DXGI Present. No readback, no pixels in IPC.
RW_GPU_EXPORT int32_t rw_gpu_backend_render_persistent_composition_v3(
    const RwGpuPersistentBatchRequestV2* request,RwGpuRenderFrameResultV1* result) noexcept {
    if(!result || result->size!=sizeof(RwGpuRenderFrameResultV1) ||
       result->abi_version!=RW_GPU_BACKEND_ABI_VERSION)return -1;
    RwGpuRenderFrameResultV1 out{};
    out.size=sizeof(out);out.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    auto fail=[&](int32_t code,const char* message)->int32_t{
        frameError(out,code,message);*result=out;return code;
    };
    if(!request || request->size!=sizeof(RwGpuPersistentBatchRequestV2) ||
       request->abi_version!=RW_GPU_BACKEND_ABI_VERSION || !request->session_id ||
       request->flags || request->projection>1 || !request->sample_count ||
       request->sample_count>4 || request->first_sample_index>=256 ||
       request->sample_count>256-request->first_sample_index ||
       !cameraValid(request->camera_origin)||!cameraValid(request->camera_target)||
       !cameraValid(request->camera_up))
        return fail(-1,"RW_GPU_COMPOSITION_BATCH_REQUEST_INVALID");
    try {
        std::lock_guard<std::mutex> lock(gPersistentMutex);
        const auto found=gPersistentScenes.find(request->session_id);
        if(found==gPersistentScenes.end())return fail(-2,"RW_GPU_COMPOSITION_SESSION_UNKNOWN");
        auto& session=*found->second;
        if(session.poisoned)return fail(-9,"RW_GPU_DXR_PERSISTENT_SCENE_POISONED");
        if(!session.composition || !session.composition->attached())
            return fail(-3,"RW_GPU_COMPOSITION_TARGET_NOT_ATTACHED");
        auto& gpu=session.gpu;
        if(FAILED(gpu.allocator->Reset()) ||
           FAILED(gpu.commandList->Reset(gpu.allocator.Get(),nullptr))){
            session.poisoned=true;
            return fail(-4,"RW_GPU_COMPOSITION_COMMAND_RESET_FAILED");
        }
        RwGpuRenderFrameRequestV1 frame{};
        frame.size=sizeof(frame);frame.abi_version=RW_GPU_BACKEND_ABI_VERSION;
        frame.width=session.width;frame.height=session.height;
        frame.reserved=request->projection;
        std::memcpy(frame.camera_origin,request->camera_origin,sizeof(frame.camera_origin));
        std::memcpy(frame.camera_target,request->camera_target,sizeof(frame.camera_target));
        std::memcpy(frame.camera_up,request->camera_up,sizeof(frame.camera_up));
        auto& capture=session.frameCapture;
        std::string detail;
        const RwDxrBeautyBindings bindings=session.beauty.bindings();
        const RwDxrBeautyBindings* beauty=session.beauty.ready?&bindings:nullptr;
        using Clock=std::chrono::steady_clock;
        const auto start=Clock::now();
        for(uint32_t i=0;i<request->sample_count;++i){
            const bool last=i==request->sample_count-1;
            if(!rwDxrRecordDebugFrame(gpu.device.Get(),gpu.commandList.Get(),
                gpu.persistentTlas.Get(),frame,capture,detail,
                request->first_sample_index+i,beauty,last,i==0,true,false)){
                session.poisoned=true;
                return fail(-5,detail.c_str());
            }
        }
        if(!session.composition->recordCopy(gpu.commandList.Get(),capture.output.Get(),detail)){
            session.poisoned=true;
            return fail(-6,detail.c_str());
        }
        RwGpuSceneBuildResultV1 fence{};
        fence.size=sizeof(fence);fence.abi_version=RW_GPU_BACKEND_ABI_VERSION;
        if(!waitForGPU(gpu,&fence)){
            session.poisoned=true;
            return fail(-7,"RW_GPU_COMPOSITION_FENCE_FAILED");
        }
        const auto dispatched=Clock::now();
        // Only the 16-byte D3D12 timestamp telemetry is CPU-mapped;
        // the HDR/SDR PIXELS remain in GPU resources throughout presentation.
        double hardwareMs=-1.0;
        uint64_t frequency=0;
        if(capture.timestampReadback &&
           SUCCEEDED(gpu.queue->GetTimestampFrequency(&frequency)) && frequency){
            void* ptr=nullptr;
            D3D12_RANGE read{0,sizeof(uint64_t)*2};
            if(SUCCEEDED(capture.timestampReadback->Map(0,&read,&ptr)) && ptr){
                const auto* ticks=static_cast<const uint64_t*>(ptr);
                if(ticks[1]>=ticks[0])
                    hardwareMs=1000.0*double(ticks[1]-ticks[0])/double(frequency);
                const D3D12_RANGE noWrite{0,0};
                capture.timestampReadback->Unmap(0,&noWrite);
            }
        }
        if(!session.composition->present(detail))
            return fail(-8,detail.c_str());
        const auto done=Clock::now();
        auto ms=[](Clock::time_point a,Clock::time_point b){
            return std::chrono::duration<double,std::milli>(b-a).count();};
        char timing[210]{};
        std::snprintf(timing,sizeof(timing),
            "RW_GPU_D3D12_COMPOSITION_PRESENT;gpuDispatchMs=%.3f;submitFenceMs=%.3f;presentCpuMs=%.3f;samples=%u;pixelReadbackBytes=0",
            hardwareMs,ms(start,dispatched),ms(dispatched,done),request->sample_count);
        out.width=session.width;out.height=session.height;
        out.bytes_written=0; // NO PIXEL PAYLOAD for the WebView/Tauri client.
        out.fence_completed_value=fence.fence_completed_value;
        return fail(0,timing);
    }catch(...){return fail(-10,"RW_GPU_COMPOSITION_BATCH_EXCEPTION");}
}

RW_GPU_EXPORT int32_t rw_gpu_backend_detach_composition_v3(uint64_t session_id) noexcept {
    if(!session_id)return -1;
    try {
        std::lock_guard<std::mutex> lock(gPersistentMutex);
        const auto found=gPersistentScenes.find(session_id);
        if(found==gPersistentScenes.end())return -2;
        if(found->second->composition){
            found->second->composition->detach();
            found->second->composition.reset();
        }
        return 0;
    }catch(...){return -3;}
}

// R6-RC19: appearance-only update on the existing GPU scene, no BLAS/TLAS work.
// All calls run under the same process-local mutex as DispatchRays/Close.
RW_GPU_EXPORT int32_t rw_gpu_backend_set_persistent_appearance_v1(
    const RwGpuAppearanceRequestV1* request,
    RwGpuAppearanceResultV1* result) noexcept {
    if(!result||result->size!=sizeof(RwGpuAppearanceResultV1)||
       result->abi_version!=RW_GPU_BACKEND_ABI_VERSION)return -1;
    RwGpuAppearanceResultV1 out{};
    out.size=sizeof(out);out.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    auto fail=[&](int32_t status,const char* reason)->int32_t {
        out.status=status;
        const size_t count=(std::min)(std::strlen(reason),sizeof(out.diagnostic_ascii)-1);
        std::memcpy(out.diagnostic_ascii,reason,count);
        *result=out;return status;
    };
    if(!request||request->size!=sizeof(RwGpuAppearanceRequestV1)||
        request->abi_version!=RW_GPU_BACKEND_ABI_VERSION||!request->session_id||
        !request->appearance_revision||!request->surfaces||request->instance_count==0)
        return fail(-1,"RW_GPU_BEAUTY_APPEARANCE_ABI_INVALID");
    try {
        std::lock_guard<std::mutex> lock(gPersistentMutex);
        const auto entry=gPersistentScenes.find(request->session_id);
        if(entry==gPersistentScenes.end())return fail(-2,"RW_GPU_BEAUTY_TOKEN_UNKNOWN");
        auto& session=*entry->second;
        if(session.poisoned)return fail(-3,"RW_GPU_DXR_PERSISTENT_SCENE_POISONED");
        if(!session.beauty.preparationError.empty())
            return fail(-4,session.beauty.preparationError.c_str());
        std::string message;
        if(!session.beauty.apply(session.gpu.device.Get(),*request,message))
            return fail(-5,message.c_str());
        out.applied_instances=request->instance_count;
        out.appearance_revision=request->appearance_revision;
        return fail(0,"RW_GPU_DXR_PBR_APPEARANCE_READY");
    }catch(...){return fail(-6,"RW_GPU_DXR_PBR_APPEARANCE_EXCEPTION");}
}

RW_GPU_EXPORT int32_t rw_gpu_backend_close_persistent_scene_v1(uint64_t session_id) noexcept {
    if(!session_id)return -1;
    try {
        std::lock_guard<std::mutex> lock(gPersistentMutex);
        return gPersistentScenes.erase(session_id)==1?0:-2;
    } catch (...) {return -3;}
}

// N1.3a - transform-only update: validate stable topology BEFORE any command
// recording, re-upload INSTANCE_DESC and rebuild only TLAS using retained BLAS.
// This is a TLAS REBUILD, not yet D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PERFORM_UPDATE.
RW_GPU_EXPORT int32_t rw_gpu_backend_update_persistent_instances_v1(
    const RwGpuUpdateInstancesRequestV1* request,
    RwGpuUpdateInstancesResultV1* result) noexcept {
    if(!result || result->size!=sizeof(RwGpuUpdateInstancesResultV1) ||
       result->abi_version!=RW_GPU_BACKEND_ABI_VERSION)return -1;
    RwGpuUpdateInstancesResultV1 out{};
    out.size=sizeof(out);out.abi_version=RW_GPU_BACKEND_ABI_VERSION;
    auto fail=[&](int32_t code,const char* reason)->int32_t {
        out.status=code;
        if(reason){const size_t n=(std::min)(std::strlen(reason),sizeof(out.diagnostic_ascii)-1);
            std::memcpy(out.diagnostic_ascii,reason,n);}
        *result=out;return code;
    };
    if(!request||request->size!=sizeof(RwGpuUpdateInstancesRequestV1)||
       request->abi_version!=RW_GPU_BACKEND_ABI_VERSION||!request->session_id||
       !request->transform_revision||request->reserved||!request->instances||
       !request->instance_count||request->instance_count>kMaxInstances)
       return fail(-1,"RW_GPU_DXR_INCREMENTAL_REQUEST_INVALID");
    try {
        std::lock_guard<std::mutex> lock(gPersistentMutex);
        const auto entry=gPersistentScenes.find(request->session_id);
        if(entry==gPersistentScenes.end())return fail(-2,"RW_GPU_DXR_INCREMENTAL_TOKEN_UNKNOWN");
        auto& session=*entry->second;
        if(session.poisoned)return fail(-3,"RW_GPU_DXR_PERSISTENT_SCENE_POISONED");
        if(request->transform_revision<=session.transformRevision)
            return fail(-4,"RW_GPU_DXR_TRANSFORM_REVISION_NOT_MONOTONIC");
        if(request->instance_count!=session.instanceCount)
            return fail(-5,"RW_GPU_DXR_INCREMENTAL_TOPOLOGY_CHANGED");
        auto& gpu=session.gpu;
        // Authoritative topology was copied at Open, before borrow expired.
        std::set<uint32_t> seen;
        std::vector<D3D12_RAYTRACING_INSTANCE_DESC> descriptors;
        descriptors.reserve(request->instance_count);
        for(uint32_t i=0;i<request->instance_count;++i){
            const auto& input=request->instances[i];
            const auto topology=session.topology.find(input.instance_id);
            const auto blas=gpu.persistentBlas.find(input.geometry_key);
            if(input.flags||topology==session.topology.end()||
               topology->second!=input.geometry_key||blas==gpu.persistentBlas.end()||
               !seen.insert(input.instance_id).second)
                return fail(-5,"RW_GPU_DXR_INCREMENTAL_TOPOLOGY_CHANGED");
            for(float value:input.transform_3x4)if(!std::isfinite(value))
                return fail(-6,"RW_GPU_DXR_INCREMENTAL_TRANSFORM_NONFINITE");
            D3D12_RAYTRACING_INSTANCE_DESC desc{};
            std::memcpy(desc.Transform,input.transform_3x4,sizeof(desc.Transform));
            desc.InstanceID=input.instance_id;
            desc.InstanceMask=0xff;
            desc.InstanceContributionToHitGroupIndex=0;
            desc.Flags=D3D12_RAYTRACING_INSTANCE_FLAG_NONE;
            desc.AccelerationStructure=blas->second->GetGPUVirtualAddress();
            descriptors.push_back(desc);
        }
        // After the prior fence, command allocator/list and TLAS may be reused.
        if(FAILED(gpu.allocator->Reset())||
           FAILED(gpu.commandList->Reset(gpu.allocator.Get(),nullptr))){
            session.poisoned=true;return fail(-7,"RW_GPU_DXR_INCREMENTAL_COMMAND_RESET_FAILED");
        }
        BuildContext temporary{};
        temporary.device=gpu.device;
        temporary.commandList=gpu.commandList;
        temporary.budget=(gpu.budget>gpu.gpuBytes)?gpu.budget-gpu.gpuBytes:0;
        auto instanceUpload=uploadData(temporary,descriptors.data(),
            uint64_t(descriptors.size())*sizeof(D3D12_RAYTRACING_INSTANCE_DESC));
        if(!instanceUpload){session.poisoned=true;
            return fail(-8,"RW_GPU_DXR_INCREMENTAL_INSTANCE_UPLOAD_FAILED");}
        D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS input{};
        input.Type=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_TOP_LEVEL;
        input.Flags=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_TRACE;
        input.NumDescs=request->instance_count;
        input.DescsLayout=D3D12_ELEMENTS_LAYOUT_ARRAY;
        input.InstanceDescs=instanceUpload->GetGPUVirtualAddress();
        D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO info{};
        gpu.device->GetRaytracingAccelerationStructurePrebuildInfo(&input,&info);
        if(!info.ScratchDataSizeInBytes||!info.ResultDataMaxSizeInBytes||
           info.ResultDataMaxSizeInBytes>gpu.persistentTlas->GetDesc().Width){
            session.poisoned=true;return fail(-9,"RW_GPU_DXR_INCREMENTAL_TLAS_CAPACITY_INVALID");
        }
        auto scratch=allocate(temporary,info.ScratchDataSizeInBytes,
            D3D12_HEAP_TYPE_DEFAULT,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        if(!scratch){session.poisoned=true;
            return fail(-10,"RW_GPU_DXR_INCREMENTAL_SCRATCH_ALLOCATION_FAILED");}
        D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC build{};
        build.Inputs=input;
        build.DestAccelerationStructureData=gpu.persistentTlas->GetGPUVirtualAddress();
        build.ScratchAccelerationStructureData=scratch->GetGPUVirtualAddress();
        gpu.commandList->BuildRaytracingAccelerationStructure(&build,0,nullptr);
        barrierAS(gpu.commandList.Get());
        RwGpuSceneBuildResultV1 fence{};
        fence.size=sizeof(fence);fence.abi_version=RW_GPU_BACKEND_ABI_VERSION;
        if(!waitForGPU(gpu,&fence)){
            session.poisoned=true;return fail(-11,"RW_GPU_DXR_INCREMENTAL_TLAS_FENCE_FAILED");
        }
        // Temporary scratch and instance upload are released AFTER fence completion.
        session.transformRevision=request->transform_revision;
        session.tlasBuilds+=1;
        out.blas_rebuilt=0;
        out.tlas_builds=session.tlasBuilds;
        out.tlas_instances=session.instanceCount;
        out.transform_revision=session.transformRevision;
        out.fence_completed_value=fence.fence_completed_value;
        return fail(0,"RW_GPU_DXR_INCREMENTAL_TLAS_FENCE_COMPLETED");
    } catch (...) {return fail(-12,"RW_GPU_DXR_INCREMENTAL_EXCEPTION");}
}
