#pragma once
// RW_KERNEL_GPU / VS3-C2B0: opt-in DXR acceleration structures ON THE EXISTING
// raster D3D12 device, direct queue and command-list/fence submission path.
// No D3D12CreateDevice, CreateCommandQueue, HWND, DComp, second renderer or readback.
// The earlier standalone DXR backend is a migration/reference source, not called here.
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include "rw_raster_backend_abi.h"
#include "rw_material_hit_provenance.h"
#include <d3d12.h>
#include <wrl/client.h>
#include <algorithm>
#include <cmath>
#include <memory>
#include <limits>
#include <cstdint>
#include <cstring>
#include <stdexcept>
#include <utility>
#include <vector>

namespace rw_raster_unified_rt {
using Microsoft::WRL::ComPtr;

inline void verify(HRESULT hr,const char* message){
    if(FAILED(hr))throw std::runtime_error(message);
}
inline D3D12_RESOURCE_DESC buffer_desc(uint64_t bytes,D3D12_RESOURCE_FLAGS flags){
    D3D12_RESOURCE_DESC d{};
    d.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;
    d.Width=bytes;d.Height=1;d.DepthOrArraySize=1;d.MipLevels=1;
    d.Format=DXGI_FORMAT_UNKNOWN;d.SampleDesc.Count=1;
    d.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;d.Flags=flags;
    return d;
}
inline D3D12_HEAP_PROPERTIES heap(D3D12_HEAP_TYPE type){
    D3D12_HEAP_PROPERTIES h{};
    h.Type=type;h.CPUPageProperty=D3D12_CPU_PAGE_PROPERTY_UNKNOWN;
    h.MemoryPoolPreference=D3D12_MEMORY_POOL_UNKNOWN;
    h.CreationNodeMask=1;h.VisibleNodeMask=1;
    return h;
}
inline bool finite16(const float* a){
    for(int k=0;k<16;++k)if(!std::isfinite(a[k]))return false;
    return true;
}
// Owned mesh cache: retains immutable CPU geometry to verify exact equality,
// not just a hash (which could collide). GPU buffers/BLAS live as long as the
// committed scene references them. This is independent of JS/document UIDs.
struct CachedMesh {
    ComPtr<ID3D12Resource> vertices,indices,blas;
    std::vector<float> cpu_positions;
    std::vector<uint32_t> cpu_indices;
    uint64_t gpu_bytes=0;
    bool identical(const RwRasterMeshV1& mesh)const noexcept{
        return mesh.vertex_count*3ULL==cpu_positions.size() &&
               mesh.index_count==cpu_indices.size() &&
               std::memcmp(cpu_positions.data(),mesh.positions_xyz,
                   cpu_positions.size()*sizeof(float))==0 &&
               std::memcmp(cpu_indices.data(),mesh.indices,
                   cpu_indices.size()*sizeof(uint32_t))==0;
    }
};
// Kept alive until the common queue fence completes; never published early.
struct PreparedScene {
    std::vector<std::shared_ptr<CachedMesh>> meshes;
    std::vector<D3D12_RAYTRACING_INSTANCE_DESC> descriptors;
    ComPtr<ID3D12Resource> tlas;
    uint64_t tlas_bytes=0;
    uint64_t source_revision=0;
    uint64_t committed_bytes=0; // persistent resources only, not temporary uploads
    uint32_t mesh_count=0;
    uint32_t instance_count=0;
    uint32_t built_blas=0;
    uint32_t reused_blas=0;
    uint32_t tlas_action=0; // 0=unchanged, 1=rebuild, 2=transform-only update
    // Scratch may enter the retired pool only after the caller confirms its
    // fence. A failed stage consumes (never republishes) a borrowed resource.
    ComPtr<ID3D12Resource> completed_scratch,completed_instances;
    uint32_t allocations=0,scratch_reused=0,target_reused=0,instance_upload_reused=0,mesh_proof_hit=0;
    uint64_t mesh_generation=0;
};
struct StagedScene {
    PreparedScene scene;
    std::vector<ComPtr<ID3D12Resource>> in_flight; // uploads/scratch held until fence
    uint64_t peak_bytes=0; // includes temporary buffers and reused persistent assets
    bool gpu_work=false;
};

class RtScene final {
    // QueryInterface of the raster device: NOT a second device/adapter.
    ComPtr<ID3D12Device5> rt_device_;
    bool device_matches_queue_=false;
    uint32_t raytracing_tier_=0;
    int64_t adapter_luid_=0;
    PreparedScene committed_;
    ComPtr<ID3D12Resource> retired_scratch_,retired_tlas_,retired_instances_;
    static constexpr uint64_t kRetiredPoolLimit=64ULL*1024ULL*1024ULL;
    static constexpr uint64_t kGeometryLimit=192ULL*1024ULL*1024ULL;
    static constexpr uint64_t kGpuBudget=1024ULL*1024ULL*1024ULL;

    static ComPtr<ID3D12Resource> allocate(ID3D12Device5* device,uint64_t bytes,
            D3D12_HEAP_TYPE type,D3D12_RESOURCE_FLAGS flags,D3D12_RESOURCE_STATES state,
            StagedScene& stage,bool persistent=false){
        if(!bytes||bytes>kGpuBudget||stage.peak_bytes>kGpuBudget-bytes)
            throw std::runtime_error("RW_RT_SCENE_GPU_MEMORY_BUDGET");
        ComPtr<ID3D12Resource> resource;
        auto desc=buffer_desc(bytes,flags);auto hp=heap(type);
        verify(device->CreateCommittedResource(&hp,D3D12_HEAP_FLAG_NONE,&desc,state,
            nullptr,IID_PPV_ARGS(resource.GetAddressOf())),"RW_RT_RESOURCE_ALLOCATION_FAILED");
        stage.peak_bytes+=bytes;++stage.scene.allocations;
        if(persistent)stage.scene.committed_bytes+=bytes;
        return resource;
    }
    // A retired resource has no pending users: it came from a successful
    // commit after submit's fence. Consume its sole pool entry before recording.
    // Only exact capacities are reused; a larger idle allocation must not
    // prevent later admission. Insufficient budget/size uses the cold route.
    static ComPtr<ID3D12Resource> take_retired(ComPtr<ID3D12Resource>& slot,
            uint64_t required,StagedScene& stage,bool persistent,uint32_t& hit){
        auto resource=std::move(slot);
        if(!resource)return {};
        const uint64_t bytes=resource->GetDesc().Width;
        if(bytes!=required||bytes>kRetiredPoolLimit||stage.peak_bytes>kGpuBudget-bytes)return {};
        stage.peak_bytes+=bytes;
        if(persistent)stage.scene.committed_bytes+=bytes;
        hit=1;return resource;
    }
    void trim_retired()noexcept{
        const auto bytes=[](const auto& p)->uint64_t{return p?p->GetDesc().Width:0;};
        const uint64_t remaining=committed_.committed_bytes<=kGpuBudget?kGpuBudget-committed_.committed_bytes:0;
        const uint64_t cap=(std::min)(remaining,kRetiredPoolLimit);
        if(bytes(retired_scratch_)>cap)retired_scratch_.Reset();
        if(bytes(retired_tlas_)>cap-bytes(retired_scratch_))retired_tlas_.Reset();
        if(bytes(retired_instances_)>cap-bytes(retired_scratch_)-bytes(retired_tlas_))retired_instances_.Reset();
    }
    static ComPtr<ID3D12Resource> upload(ID3D12Device5* device,const void* data,
            uint64_t bytes,StagedScene& stage){
        if(!data||bytes==0)throw std::runtime_error("RW_RT_UPLOAD_INVALID");
        auto result=allocate(device,bytes,D3D12_HEAP_TYPE_UPLOAD,D3D12_RESOURCE_FLAG_NONE,
            D3D12_RESOURCE_STATE_GENERIC_READ,stage);
        void* mapped=nullptr;
        const D3D12_RANGE no_read{0,0};
        verify(result->Map(0,&no_read,&mapped),"RW_RT_UPLOAD_MAP_FAILED");
        std::memcpy(mapped,data,static_cast<size_t>(bytes));
        result->Unmap(0,nullptr);
        return result;
    }
    // Mirror the proven standalone DXR staging sequence: an upload resource
    // feeds a DEFAULT heap buffer, which stays resident for RTAS and hit data.
    static ComPtr<ID3D12Resource> stage_gpu_buffer(
            ID3D12Device5* device,ID3D12GraphicsCommandList4* list,
            const void* data,uint64_t bytes,StagedScene& stage){
        auto upload_buffer=upload(device,data,bytes,stage);
        auto device_buffer=allocate(device,bytes,D3D12_HEAP_TYPE_DEFAULT,
            D3D12_RESOURCE_FLAG_NONE,D3D12_RESOURCE_STATE_COPY_DEST,stage,true);
        list->CopyBufferRegion(device_buffer.Get(),0,upload_buffer.Get(),0,bytes);
        D3D12_RESOURCE_BARRIER barrier{};
        barrier.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        barrier.Transition.pResource=device_buffer.Get();
        barrier.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
        barrier.Transition.StateBefore=D3D12_RESOURCE_STATE_COPY_DEST;
        barrier.Transition.StateAfter=D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
        list->ResourceBarrier(1,&barrier);
        stage.in_flight.push_back(std::move(upload_buffer));
        return device_buffer;
    }
    static void uav_barrier(ID3D12GraphicsCommandList4* command_list){
        D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;
        b.UAV.pResource=nullptr;command_list->ResourceBarrier(1,&b);
    }
public:
    void initialize(ID3D12Device* raster_device,ID3D12CommandQueue* raster_queue){
        if(!raster_device||!raster_queue)throw std::runtime_error("RW_RT_RUNTIME_MISSING");
        ComPtr<ID3D12Device> queue_device;
        verify(raster_queue->GetDevice(IID_PPV_ARGS(queue_device.GetAddressOf())),
            "RW_RT_QUEUE_DEVICE_QUERY_FAILED");
        // COM identity is checked before accessing the optional DXR interface.
        ComPtr<IUnknown> raster_identity,queue_identity;
        verify(raster_device->QueryInterface(IID_PPV_ARGS(raster_identity.GetAddressOf())),
            "RW_RT_RASTER_IDENTITY_FAILED");
        verify(queue_device->QueryInterface(IID_PPV_ARGS(queue_identity.GetAddressOf())),
            "RW_RT_QUEUE_IDENTITY_FAILED");
        device_matches_queue_=(raster_identity.Get()==queue_identity.Get());
        if(!device_matches_queue_)throw std::runtime_error("RW_RT_SEPARATE_GPU_QUEUE_FORBIDDEN");
        const LUID luid=raster_device->GetAdapterLuid();
        const uint64_t luid_bits=(uint64_t(uint32_t(luid.HighPart))<<32)|uint32_t(luid.LowPart);
        adapter_luid_=static_cast<int64_t>(luid_bits);
        ComPtr<ID3D12Device5> queried;
        if(FAILED(raster_device->QueryInterface(IID_PPV_ARGS(queried.GetAddressOf()))))return;
        D3D12_FEATURE_DATA_D3D12_OPTIONS5 options{};
        if(FAILED(raster_device->CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS5,
            &options,sizeof(options))))return;
        if(options.RaytracingTier<D3D12_RAYTRACING_TIER_1_0)return;
        rt_device_=std::move(queried);
        raytracing_tier_=static_cast<uint32_t>(options.RaytracingTier);
    }
    bool supported()const noexcept{return rt_device_&&device_matches_queue_;}
    uint32_t tier()const noexcept{return raytracing_tier_;}
    int64_t luid()const noexcept{return adapter_luid_;}
    const PreparedScene& current()const noexcept{return committed_;}
    // Caller has confirmed the common queue fence (or no GPU work). Never
    // retire the current TLAS while a refit still reads it as SourceAS.
    void commit(PreparedScene&& scene)noexcept{
        if(scene.tlas_action!=0){
            // Pool at most one scratch and one previous target. A topology
            // change does not retain an obsolete TLAS for a future refit.
            if(scene.tlas_action==2&&committed_.tlas&&committed_.tlas.Get()!=scene.tlas.Get())
                retired_tlas_=std::move(committed_.tlas);
            else retired_tlas_.Reset();
            retired_scratch_=std::move(scene.completed_scratch);
            retired_instances_=std::move(scene.completed_instances);
        }
        committed_=std::move(scene);trim_retired();
    }
    uint64_t retired_bytes()const noexcept{return (retired_scratch_?retired_scratch_->GetDesc().Width:0)+(retired_tlas_?retired_tlas_->GetDesc().Width:0)+(retired_instances_?retired_instances_->GetDesc().Width:0);}

    // Cross-check the staged TLAS descriptors that the shading streams will
    // address. Mesh-generation proof is issued by the same byte-exact Raster
    // cache; this is not a second BLAS build or GPU AOV readback.
    void validate_hit_bindings(const PreparedScene& scene,const RwRasterDrawRequestV1& request)const {
        if(!scene.tlas||scene.source_revision!=request.scene_revision||!request.meshes||!request.instances||
           scene.meshes.size()!=request.mesh_count||scene.descriptors.size()!=request.instance_count||
           scene.mesh_count!=request.mesh_count||scene.instance_count!=request.instance_count)
            throw std::runtime_error("RW_HIT221_AS_SCENE_IDENTITY");
        for(size_t m=0;m<scene.meshes.size();++m){const auto& mesh=scene.meshes[m];const auto& src=request.meshes[m];
            if(!mesh||!mesh->blas||!mesh->vertices||!mesh->indices||mesh->cpu_positions.size()!=uint64_t(src.vertex_count)*3u||
               mesh->cpu_indices.size()!=src.index_count||mesh->vertices->GetDesc().Width!=uint64_t(src.vertex_count)*12u||
               mesh->indices->GetDesc().Width!=uint64_t(src.index_count)*4u)
                throw std::runtime_error("RW_HIT221_AS_MESH_IDENTITY");
        }
        for(uint32_t i=0;i<request.instance_count;++i){const auto& src=request.instances[i];
            if(src.mesh_index>=scene.meshes.size()||!rw_material_hit_provenance::instance_binding(src,scene.descriptors[i],i,scene.meshes[src.mesh_index]->blas->GetGPUVirtualAddress()))
                throw std::runtime_error("RW_HIT221_AS_INSTANCE_IDENTITY");
        }
    }
    // All validation and staging are atomic. A failed record preserves the
    // previous scene and its BLAS; the caller commits only AFTER the GPU fence.
    StagedScene record(ID3D12GraphicsCommandList* raster_list,
                       const RwRasterDrawRequestV1& request,uint64_t mesh_generation=0){
        if(!supported())throw std::runtime_error("RW_RT_UNSUPPORTED_ON_RASTER_ADAPTER");
        if(!raster_list)throw std::runtime_error("RW_RT_COMMAND_LIST_MISSING");
        if(request.mesh_count==0||request.instance_count==0||
           request.mesh_count>1024||request.instance_count>8192||
           !request.meshes||!request.instances||request.scene_revision==0)
            throw std::runtime_error("RW_RT_SCENE_HEADER_INVALID");
        if(committed_.source_revision && request.scene_revision<committed_.source_revision)
            throw std::runtime_error("RW_RT_STALE_SCENE_REVISION");
        ComPtr<ID3D12GraphicsCommandList4> list4;
        verify(raster_list->QueryInterface(IID_PPV_ARGS(list4.GetAddressOf())),
            "RW_RT_COMMAND_LIST_DXR_UNSUPPORTED");
        StagedScene stage;
        auto& next=stage.scene;
        next.source_revision=request.scene_revision;
        next.mesh_generation=mesh_generation;
        // Private proof from the same Raster session's byte-exact cache. The
        // unscoped public RT prepare never supplies a generation. Reuse only
        // after successful prior RTAS admission on that exact mesh generation.
        const bool mesh_proven=mesh_generation&&mesh_generation==committed_.mesh_generation&&
            committed_.meshes.size()==request.mesh_count;
        next.mesh_proof_hit=unsigned(mesh_proven);
        next.mesh_count=request.mesh_count;
        next.instance_count=request.instance_count;
        next.meshes.reserve(request.mesh_count);
        next.descriptors.resize(request.instance_count);
        std::vector<D3D12_RAYTRACING_GEOMETRY_DESC> geometry(request.mesh_count);
        std::vector<bool> needs_blas_build(request.mesh_count,false);
        uint64_t geometry_bytes=0;
        uint64_t scratch_bytes=0;
        // Cache uses exact CPU geometry identity, independent of pointer address,
        // material/exposure changes and instance/world transform updates.
        for(uint32_t m=0;m<request.mesh_count;++m){
            const auto& mesh=request.meshes[m];
            if(!mesh.positions_xyz||!mesh.indices||mesh.vertex_count<3||
               mesh.index_count<3||mesh.index_count%3||mesh.vertex_count>2'000'000||
               mesh.index_count>6'000'000)
                throw std::runtime_error("RW_RT_MESH_INVALID");
            const uint64_t vb=uint64_t(mesh.vertex_count)*3*sizeof(float);
            const uint64_t ib=uint64_t(mesh.index_count)*sizeof(uint32_t);
            if(vb+ib>kGeometryLimit||geometry_bytes>kGeometryLimit-vb-ib)
                throw std::runtime_error("RW_RT_GEOMETRY_MEMORY_BUDGET");
            geometry_bytes+=vb+ib;
            std::shared_ptr<CachedMesh> reused;
            if(mesh_proven)reused=committed_.meshes[m];
            else {
                for(uint64_t i=0;i<uint64_t(mesh.vertex_count)*3;++i)
                    if(!std::isfinite(mesh.positions_xyz[i]))throw std::runtime_error("RW_RT_VERTEX_NONFINITE");
                for(uint32_t i=0;i<mesh.index_count;++i)
                    if(mesh.indices[i]>=mesh.vertex_count)throw std::runtime_error("RW_RT_INDEX_INVALID");
                for(const auto& prior:committed_.meshes){
                    if(prior&&prior->identical(mesh)){reused=prior;break;}
                }
                // Reuse already staged new meshes too (multiple instanced references).
                if(!reused)for(const auto& added:next.meshes){
                    if(added&&added->identical(mesh)){reused=added;break;}
                }
            }
            if(reused){
                if(reused->gpu_bytes>kGpuBudget||stage.peak_bytes>kGpuBudget-reused->gpu_bytes)
                    throw std::runtime_error("RW_RT_SCENE_GPU_MEMORY_BUDGET");
                // Cached duplicates have shared GPU allocations, account only once.
                const bool already=std::any_of(next.meshes.begin(),next.meshes.end(),
                    [&](const auto& p){return p.get()==reused.get();});
                if(!already){
                    stage.peak_bytes+=reused->gpu_bytes;
                    next.committed_bytes+=reused->gpu_bytes;
                }
                next.meshes.push_back(reused);
                ++next.reused_blas;
                continue;
            }
            // New topology: discard idle auxiliary allocations before cold
            // BLAS staging. No committed scene allocation is touched here.
            retired_scratch_.Reset();retired_tlas_.Reset();
            // Build only genuinely new/modified meshes.
            auto fresh=std::make_shared<CachedMesh>();
            fresh->cpu_positions.assign(mesh.positions_xyz,mesh.positions_xyz+mesh.vertex_count*3ULL);
            fresh->cpu_indices.assign(mesh.indices,mesh.indices+mesh.index_count);
            fresh->vertices=stage_gpu_buffer(rt_device_.Get(),list4.Get(),mesh.positions_xyz,vb,stage);
            fresh->indices=stage_gpu_buffer(rt_device_.Get(),list4.Get(),mesh.indices,ib,stage);
            auto& tri=geometry[m];tri.Type=D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES;
            tri.Flags=D3D12_RAYTRACING_GEOMETRY_FLAG_OPAQUE;
            tri.Triangles.VertexFormat=DXGI_FORMAT_R32G32B32_FLOAT;
            tri.Triangles.VertexCount=mesh.vertex_count;
            tri.Triangles.VertexBuffer.StartAddress=fresh->vertices->GetGPUVirtualAddress();
            tri.Triangles.VertexBuffer.StrideInBytes=12;
            tri.Triangles.IndexFormat=DXGI_FORMAT_R32_UINT;
            tri.Triangles.IndexCount=mesh.index_count;
            tri.Triangles.IndexBuffer=fresh->indices->GetGPUVirtualAddress();
            D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS input{};
            input.Type=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL;
            input.Flags=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_TRACE;
            input.NumDescs=1;input.DescsLayout=D3D12_ELEMENTS_LAYOUT_ARRAY;
            input.pGeometryDescs=&tri;
            D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO prebuild{};
            rt_device_->GetRaytracingAccelerationStructurePrebuildInfo(&input,&prebuild);
            if(!prebuild.ResultDataMaxSizeInBytes||!prebuild.ScratchDataSizeInBytes)
                throw std::runtime_error("RW_RT_BLAS_PREBUILD_FAILED");
            scratch_bytes=(std::max)(scratch_bytes,prebuild.ScratchDataSizeInBytes);
            fresh->blas=allocate(rt_device_.Get(),prebuild.ResultDataMaxSizeInBytes,
                D3D12_HEAP_TYPE_DEFAULT,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_RAYTRACING_ACCELERATION_STRUCTURE,stage,true);
            fresh->gpu_bytes=vb+ib+prebuild.ResultDataMaxSizeInBytes;
            next.meshes.push_back(std::move(fresh));
            needs_blas_build[m]=true;
            ++next.built_blas;
            stage.gpu_work=true;
        }
        for(uint32_t i=0;i<request.instance_count;++i){
            const auto& source=request.instances[i];
            if(source.mesh_index>=request.mesh_count||!finite16(source.model_column_major)||
               source.model_column_major[3]!=0.f||source.model_column_major[7]!=0.f||
               source.model_column_major[11]!=0.f||source.model_column_major[15]!=1.f)
                throw std::runtime_error("RW_RT_INSTANCE_INVALID");
            auto& dest=next.descriptors[i];
            for(int row=0;row<3;++row)for(int col=0;col<4;++col)
                dest.Transform[row][col]=source.model_column_major[col*4+row];
            dest.InstanceID=i;dest.InstanceMask=0xff;
            dest.InstanceContributionToHitGroupIndex=0;
            dest.Flags=D3D12_RAYTRACING_INSTANCE_FLAG_NONE;
            dest.AccelerationStructure=next.meshes[source.mesh_index]->blas->GetGPUVirtualAddress();
        }
        const bool same_meshes=next.meshes.size()==committed_.meshes.size()&&
            std::equal(next.meshes.begin(),next.meshes.end(),committed_.meshes.begin(),
                [](const auto& a,const auto& b){return a.get()==b.get();});
        const bool same_instances=next.descriptors.size()==committed_.descriptors.size()&&
            std::memcmp(next.descriptors.data(),committed_.descriptors.data(),
                next.descriptors.size()*sizeof(D3D12_RAYTRACING_INSTANCE_DESC))==0;
        // Same geometry AND transforms => no command-list submission, no TLAS build.
        if(same_meshes&&same_instances&&committed_.tlas){
            next.tlas=committed_.tlas;
            next.tlas_bytes=committed_.tlas_bytes;
            next.committed_bytes+=next.tlas_bytes;
            next.tlas_action=0;
            if(request.scene_revision==committed_.source_revision){
                // An identical replay is harmless and keeps the previous fence.
            }
            return stage;
        }
        if(committed_.source_revision&&request.scene_revision==committed_.source_revision)
            throw std::runtime_error("RW_RT_REVISION_CHANGED_WITHOUT_INCREMENT");
        // Refit is legal ONLY for transform-only changes with identical BLAS
        // assignments and instance count. All other changes require TLAS rebuild.
        bool can_refit=same_meshes&&committed_.tlas&&
            next.descriptors.size()==committed_.descriptors.size();
        if(can_refit)for(size_t i=0;i<next.descriptors.size();++i){
            if(next.descriptors[i].AccelerationStructure!=committed_.descriptors[i].AccelerationStructure){
                can_refit=false;break;
            }
        }
        D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS tlas_input{};
        tlas_input.Type=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_TOP_LEVEL;
        tlas_input.Flags=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_TRACE|
                         D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_ALLOW_UPDATE;
        tlas_input.NumDescs=request.instance_count;
        tlas_input.DescsLayout=D3D12_ELEMENTS_LAYOUT_ARRAY;
        const auto instance_bytes=uint64_t(next.descriptors.size())*sizeof(D3D12_RAYTRACING_INSTANCE_DESC);
        auto instances=take_retired(retired_instances_,instance_bytes,stage,false,next.instance_upload_reused);
        if(instances){
            void* mapped=nullptr;const D3D12_RANGE no_read{0,0};
            verify(instances->Map(0,&no_read,&mapped),"RW_RT_UPLOAD_MAP_FAILED");
            std::memcpy(mapped,next.descriptors.data(),static_cast<size_t>(instance_bytes));
            instances->Unmap(0,nullptr);
        }else instances=upload(rt_device_.Get(),next.descriptors.data(),instance_bytes,stage);
        next.completed_instances=instances;
        tlas_input.InstanceDescs=instances->GetGPUVirtualAddress();
        // Prebuild query uses ALLOW_UPDATE; PERFORM_UPDATE belongs to the
        // actual BuildRaytracingAccelerationStructure command only.
        D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO tlas_info{};
        rt_device_->GetRaytracingAccelerationStructurePrebuildInfo(&tlas_input,&tlas_info);
        if(!tlas_info.ResultDataMaxSizeInBytes||
           !(can_refit?tlas_info.UpdateScratchDataSizeInBytes:tlas_info.ScratchDataSizeInBytes))
            throw std::runtime_error("RW_RT_TLAS_PREBUILD_FAILED");
        scratch_bytes=(std::max)(scratch_bytes,
            can_refit?tlas_info.UpdateScratchDataSizeInBytes:tlas_info.ScratchDataSizeInBytes);
        auto scratch=take_retired(retired_scratch_,scratch_bytes,stage,false,next.scratch_reused);
        if(!scratch)scratch=allocate(rt_device_.Get(),scratch_bytes,D3D12_HEAP_TYPE_DEFAULT,
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,stage);
        const uint64_t target_bytes=can_refit?(std::max)(committed_.tlas_bytes,
            tlas_info.ResultDataMaxSizeInBytes):tlas_info.ResultDataMaxSizeInBytes;
        if(can_refit)next.tlas=take_retired(retired_tlas_,target_bytes,stage,true,next.target_reused);
        else retired_tlas_.Reset();
        if(!next.tlas)next.tlas=allocate(rt_device_.Get(),target_bytes,
            D3D12_HEAP_TYPE_DEFAULT,D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_RAYTRACING_ACCELERATION_STRUCTURE,stage,true);
        next.tlas_bytes=next.tlas->GetDesc().Width;
        next.completed_scratch=scratch;
        stage.in_flight.push_back(std::move(instances));
        stage.in_flight.push_back(std::move(scratch));
        const auto scratch_address=stage.in_flight.back()->GetGPUVirtualAddress();
        for(uint32_t m=0;m<request.mesh_count;++m){
            if(!needs_blas_build[m])continue;
            const auto& current=next.meshes[m];
            D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC desc{};
            desc.Inputs.Type=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL;
            desc.Inputs.Flags=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_TRACE;
            desc.Inputs.NumDescs=1;desc.Inputs.DescsLayout=D3D12_ELEMENTS_LAYOUT_ARRAY;
            desc.Inputs.pGeometryDescs=&geometry[m];
            desc.DestAccelerationStructureData=current->blas->GetGPUVirtualAddress();
            desc.ScratchAccelerationStructureData=scratch_address;
            list4->BuildRaytracingAccelerationStructure(&desc,0,nullptr);
            uav_barrier(list4.Get());
        }
        D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC top{};
        top.Inputs=tlas_input;
        if(can_refit){
            top.Inputs.Flags|=D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PERFORM_UPDATE;
            top.SourceAccelerationStructureData=committed_.tlas->GetGPUVirtualAddress();
        }
        top.DestAccelerationStructureData=next.tlas->GetGPUVirtualAddress();
        top.ScratchAccelerationStructureData=scratch_address;
        list4->BuildRaytracingAccelerationStructure(&top,0,nullptr);
        uav_barrier(list4.Get());
        next.tlas_action=can_refit?2:1;
        stage.gpu_work=true;
        return stage;
    }
};
} // namespace rw_raster_unified_rt
