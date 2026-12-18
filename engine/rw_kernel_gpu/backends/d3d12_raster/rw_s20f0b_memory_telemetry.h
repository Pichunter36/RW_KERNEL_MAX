#pragma once
// S20F_0B: opt-in, read-only D3D12/DXGI memory observations after the EXISTING
// raster fence. Never allocates GPU resources, inserts barriers, or changes ABI.
// DXGI CurrentUsage and tracked GetResourceAllocationInfo sum are NOT interchangeable.
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <d3d12.h>
#include <dxgi1_6.h>
#include <wrl/client.h>
#include <filesystem>
#include <fstream>
#include <ostream>
#include <stdexcept>
#include <utility>
#include <vector>
#include <string>
#include <unordered_set>
#include <cstdint>
#include <cstdio>
#include <algorithm>
#include "rw_s20f1_lifetime_graph.h"
#include "../rt_beauty/rw_rt_aa0b_execution_receipt.h"

namespace rw_s20f0b {
using Microsoft::WRL::ComPtr;
struct Resource {
    std::string name;
    uint64_t allocationBytes=0;
    uint64_t width=0;
    uint32_t height=0;
    uint32_t format=0;
    uint32_t heapType=0;
};
struct Segment {
    bool valid=false;
    uint64_t budget=0,current=0,available=0,reservation=0;
};
struct Sample {
    uint64_t frame=0,fence=0,trackedAllocationBytes=0;
    uint32_t outputWidth=0,outputHeight=0;
    bool rayTraced=false;
    uint32_t diagnosticView=0,backend=0,passMask=0,profile=0;
    uint32_t stochasticIndex=0,nrdFrameIndex=0,nrdHistoryReset=1;
    uint32_t objectMotionValidCount=0,objectMotionMetadata=0;
    uint32_t objectMotionMovingCount=0,objectMotionFrames=0,objectMotionNrdResets=0;
    uint32_t internalWidth=0,internalHeight=0,scalePercent=100;
    uint64_t resourceGeneration=0;
    rw_rt_aa0b::Receipt edgeAa{};
    Segment local{},nonlocal{};
    std::vector<Resource> resources;
};
inline Segment query(IDXGIAdapter3* adapter,DXGI_MEMORY_SEGMENT_GROUP group)noexcept {
    Segment s{};
    if(!adapter)return s;
    DXGI_QUERY_VIDEO_MEMORY_INFO m{};
    if(SUCCEEDED(adapter->QueryVideoMemoryInfo(0,group,&m))){
        s.valid=true;s.budget=m.Budget;s.current=m.CurrentUsage;
        s.available=m.AvailableForReservation;s.reservation=m.CurrentReservation;
    }
    return s;
}
inline void write_segment(std::ostream& out,const Segment& s){
    if(!s.valid){out<<"null";return;}
    out<<"{\"budgetBytes\":"<<s.budget<<",\"currentUsageBytes\":"<<s.current
       <<",\"availableForReservationBytes\":"<<s.available
       <<",\"currentReservationBytes\":"<<s.reservation<<"}";
}
class Reporter final {
    std::filesystem::path output_;
    std::filesystem::path lifetimeOutput_;
    ComPtr<IDXGIAdapter3> adapter_;
    std::vector<Sample> samples_;
    uint32_t previousWidth_=0,previousHeight_=0;
    bool previousRt_=false;
    uint32_t previousBackend_=~0u,previousScale_=0,previousPassMask_=~0u,previousProfile_=~0u;
    uint64_t previousGeneration_=~uint64_t{0};
    bool warned_=false;
    uint64_t localSampledPeak_=0,nonlocalSampledPeak_=0;
    void write_report() {
        if(output_.empty())return;
        if(output_.has_parent_path())std::filesystem::create_directories(output_.parent_path());
        const auto temp=std::filesystem::path(output_.wstring()+L".tmp");
        {
            std::ofstream out(temp,std::ios::binary|std::ios::trunc);
            if(!out)throw std::runtime_error("S20F0B_REPORT_OPEN_FAILED");
            const bool localMeasured=std::any_of(samples_.begin(),samples_.end(),
                [](const Sample& s){return s.local.valid;});
            out<<"{\n  \"contract\":\"RW_GPU_S20F0B_D3D12_MEMORY_0.1\",\n"
               <<"  \"measurementKind\":\"D3D12_DXGI_RUNTIME_SNAPSHOT\",\n"
               <<"  \"gpuRuntimeMeasured\":"<<(localMeasured?"true":"false")<<",\n"
               <<"  \"status\":\""<<(localMeasured?"MEASURED":"DXGI_LOCAL_QUERY_FAILED")<<"\",\n"
               <<"  \"trackedAllocationIsTotalVram\":false,\n"
               <<"  \"resourceLifetimeMeasured\":false,\n"
               <<"  \"samplingPolicy\":\"FIRST_RESIZE_BACKEND_CHANGE_EVERY_64_FRAMES_POST_FENCE\",\n"
               <<"  \"localCurrentUsageSampledPeakBytes\":"<<localSampledPeak_<<",\n"
               <<"  \"nonlocalCurrentUsageSampledPeakBytes\":"<<nonlocalSampledPeak_<<",\n"
               <<"  \"scopeNotes\":[\"Tracked list is partial: excludes driver, NRD internal, AS, descriptors and external processes\","
               <<"\"GetResourceAllocationInfo estimates allocations for listed live D3D12 resources; DXGI CurrentUsage is independent\"],\n"
               <<"  \"samples\":[\n";
            for(size_t i=0;i<samples_.size();++i){
                const auto& s=samples_[i];
                out<<"    {\"frameSequence\":"<<s.frame<<",\"completedFence\":"<<s.fence
                   <<",\"renderWidth\":"<<s.outputWidth<<",\"renderHeight\":"<<s.outputHeight
                   <<",\"rayTraced\":"<<(s.rayTraced?"true":"false")
                   <<",\"trackedAllocationBytes\":"<<s.trackedAllocationBytes
                   <<",\"trackedResourceCount\":"<<s.resources.size()<<",\"local\":";
                write_segment(out,s.local);out<<",\"nonlocal\":";write_segment(out,s.nonlocal);
                out<<",\"resources\":[";
                for(size_t j=0;j<s.resources.size();++j){
                    const auto& r=s.resources[j];if(j)out<<",";
                    out<<"{\"name\":\""<<r.name<<"\",\"allocationBytes\":"<<r.allocationBytes
                       <<",\"width\":"<<r.width<<",\"height\":"<<r.height
                       <<",\"dxgiFormat\":"<<r.format<<",\"heapType\":"<<r.heapType
                       <<",\"lifetime\":\"UNVERIFIED\"}";
                }
                out<<"]}"<<(i+1<samples_.size()?",":"")<<"\n";
            }
            out<<"  ]\n}\n";
            out.flush();if(!out)throw std::runtime_error("S20F0B_REPORT_WRITE_FAILED");
        }
        if(!MoveFileExW(temp.c_str(),output_.c_str(),MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH))
            throw std::runtime_error("S20F0B_REPORT_RENAME_FAILED");
    }
    void write_lifetime_report() {
        if(lifetimeOutput_.empty())return;
        if(lifetimeOutput_.has_parent_path())std::filesystem::create_directories(lifetimeOutput_.parent_path());
        const auto temp=std::filesystem::path(lifetimeOutput_.wstring()+L".tmp");
        {
            std::ofstream out(temp,std::ios::binary|std::ios::trunc);
            if(!out)throw std::runtime_error("S20F1_REPORT_OPEN_FAILED");
            const bool localMeasured=std::any_of(samples_.begin(),samples_.end(),
                [](const Sample& sample){return sample.local.valid;});
            out<<"{\n  \"contract\":\"RW_GPU_S20F1_LIFETIME_GRAPH_0.1\",\n"
               <<"  \"measurementKind\":\"POST_FENCE_CPU_PASS_RECEIPTS_AND_SOURCE_CONTRACT\",\n"
               <<"  \"gpuRuntimeMeasured\":"<<(localMeasured?"true":"false")<<",\n"
               <<"  \"status\":\""<<(localMeasured?"MEASURED":"DXGI_LOCAL_QUERY_FAILED")<<"\",\n"
               <<"  \"resourceLifetimeMeasured\":false,\n"
               <<"  \"actualShaderAccessMeasured\":false,\n"
               <<"  \"aliasingApproved\":false,\n"
               <<"  \"scope\":\"RW_KERNEL_GPU_ONLY_NO_EDITOR_DIAGNOSTIC_UI\",\n"
               <<"  \"warnings\":[\"CPU pass receipts prove command recording, not actual shader reads/writes\","
               <<"\"Bound SRVs are not necessarily sampled by the active shader branch\","
               <<"\"NRD opaque pools, AS and external residency are not enumerated\","
               <<"\"Never infer placed-resource aliasing from this report\"],\n"
               <<"  \"samples\":[\n";
            for(size_t i=0;i<samples_.size();++i){
                const auto& s=samples_[i];
                out<<"    {\"frameSequence\":"<<s.frame<<",\"completedFence\":"<<s.fence
                   <<",\"renderWidth\":"<<s.outputWidth<<",\"renderHeight\":"<<s.outputHeight
                   <<",\"internalWidth\":"<<s.internalWidth<<",\"internalHeight\":"<<s.internalHeight
                   <<",\"renderScalePercent\":"<<s.scalePercent
                   <<",\"rayTraced\":"<<(s.rayTraced?"true":"false")
                   <<",\"renderProfile\":\""<<(s.rayTraced?(s.profile==1u?"INTERACTIVE_RT":"PROGRESSIVE_RT"):"RASTER")<<"\""
                   <<",\"reconstructionBackend\":\""<<(s.rayTraced?rw_s20f1::backend(s.backend):"NONE")<<"\""
                   <<",\"diagnosticView\":"<<s.diagnosticView
                   <<",\"stochasticSampleIndex\":"<<s.stochasticIndex
                   <<",\"nrdFrameIndex\":"<<s.nrdFrameIndex
                   <<",\"nrdHistoryReset\":"<<s.nrdHistoryReset
                   <<",\"objectMotionMetadata\":"<<s.objectMotionMetadata
                   <<",\"objectMotionValidCount\":"<<s.objectMotionValidCount
                   <<",\"objectMotionMovingCount\":"<<s.objectMotionMovingCount
                   <<",\"objectMotionFrames\":"<<s.objectMotionFrames
                   <<",\"objectMotionNrdResets\":"<<s.objectMotionNrdResets
                   <<",\"edgeAa\":{\"shaderLoaded\":"<<(s.edgeAa.shaderLoaded?"true":"false")
                   <<",\"psoCreated\":"<<(s.edgeAa.psoCreated?"true":"false")
                   <<",\"coveragePipelineReady\":"<<(s.edgeAa.coveragePipelineReady?"true":"false")
                   <<",\"coverageDispatched\":"<<(s.edgeAa.coverageDispatched?"true":"false")
                   <<",\"adaptivePrimaryAaRequested\":"<<(s.edgeAa.adaptivePrimaryAaRequested?"true":"false")
                   <<",\"aaBypassedForMotionCompare\":"<<(s.edgeAa.bypassedForMotionCompare?"true":"false")
                   <<",\"motion25dProfileRequested\":"<<(s.rayTraced&&s.profile==1u&&s.diagnosticView==0u?"true":"false")
                   <<",\"subpixelCoverageContract\":\""<<(s.edgeAa.adaptivePrimaryAaRequested?
                        "DXR_ADAPTIVE_2X2_FULL_RADIANCE_HDR_PRE_RELAX":"RTX_RAYQUERY_2X2_VISIBILITY_POST_RELAX")<<"\""
                   <<",\"eligible\":"<<(s.edgeAa.eligible?"true":"false")
                   <<",\"dispatchRecorded\":"<<(s.edgeAa.dispatchRecorded?"true":"false")
                   <<",\"outputSelected\":"<<(s.edgeAa.outputSelected?"true":"false")
                   <<",\"copyRecorded\":"<<(s.edgeAa.copyRecorded?"true":"false")
                   <<",\"fenceCompleted\":"<<(s.edgeAa.fenceCompleted?"true":"false")
                   <<",\"presentedFrames\":"<<s.edgeAa.presentedFrames
                   <<",\"status\":\""<<rw_rt_aa0b::status(s.edgeAa)<<"\"}"
                   <<",\"resourceGeneration\":"<<s.resourceGeneration
                   <<",\"recordedPassMask\":"<<s.passMask<<",\"recordedPasses\":[";
                struct PassName{uint32_t bit;const char* name;};
                const PassName names[]={ {rw_s20f1::kRayGen,"RAYGEN"},
                    {rw_s20f1::kVendorPack,"VENDOR_PACK"},
                    {rw_s20f1::kNrdBridge,"NRD_BRIDGE"},
                    {rw_s20f1::kCompose,"COMPOSE"},
                    {rw_s20f1::kPresentCopy,"PRESENT_COPY"} };
                bool first=true;
                for(const auto& name:names){if((s.passMask&name.bit)==0)continue;
                    if(!first)out<<",";first=false;out<<"\""<<name.name<<"\"";}
                out<<"],\"localCurrentUsageBytes\":"<<(s.local.valid?s.local.current:0)
                   <<",\"trackedAllocationBytes\":"<<s.trackedAllocationBytes
                   <<",\"resources\":[";
                for(size_t j=0;j<s.resources.size();++j){
                    const auto& r=s.resources[j];if(j)out<<",";
                    const std::string_view name(r.name);
                    out<<"{\"name\":\""<<r.name<<"\",\"allocationBytes\":"<<r.allocationBytes
                       <<",\"owner\":\""<<rw_s20f1::ownership(name)
                       <<"\",\"allocationLifetime\":\""<<rw_s20f1::allocation_lifetime(name)
                       <<"\",\"signalLifetime\":\""<<rw_s20f1::signal_lifetime(name)
                       <<"\",\"bindingScope\":\""<<rw_s20f1::binding_scope(name)
                       <<"\",\"accessEvidence\":\"SOURCE_CONSERVATIVE_BOUND_NOT_SAMPLED\""
                       <<",\"firstBindingCandidate\":\""<<rw_s20f1::first_binding_candidate(name)
                       <<"\",\"lastBindingCandidate\":\""<<rw_s20f1::last_binding_candidate(name)
                       <<"\",\"firstWriteVerified\":false,\"lastReadVerified\":false"
                       <<",\"aliasingApproved\":false}";
                }
                out<<"]}"<<(i+1<samples_.size()?",":"")<<"\n";
            }
            out<<"  ]\n}\n";
            out.flush();if(!out)throw std::runtime_error("S20F1_REPORT_WRITE_FAILED");
        }
        if(!MoveFileExW(temp.c_str(),lifetimeOutput_.c_str(),MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH))
            throw std::runtime_error("S20F1_REPORT_RENAME_FAILED");
    }
public:
    Reporter()noexcept {
        wchar_t value[4096]{};
        const DWORD len=GetEnvironmentVariableW(L"RW_GPU_S20F0B_MEMORY_JSON",value,4096);
        if(len>0&&len<4096)output_=std::filesystem::path(value);
        wchar_t lifetime[4096]{};
        const DWORD n=GetEnvironmentVariableW(L"RW_GPU_S20F1_LIFETIME_JSON",lifetime,4096);
        if(n>0&&n<4096)lifetimeOutput_=std::filesystem::path(lifetime);
    }
    bool enabled()const noexcept{return !output_.empty()||!lifetimeOutput_.empty();}
    template<class Enumerate>
    void sample(ID3D12Device* device,uint64_t frame,uint64_t completedFence,
                uint32_t width,uint32_t height,bool rayTraced,
                uint32_t internalWidth,uint32_t internalHeight,uint32_t scale,uint32_t diagnosticView,
                uint32_t backend,uint32_t passMask,uint64_t resourceGeneration,uint32_t profile,
                uint32_t stochasticIndex,uint32_t nrdFrameIndex,uint32_t nrdHistoryReset,
                uint32_t objectMotionMetadata,uint32_t objectMotionValidCount,
                uint32_t objectMotionMovingCount,uint32_t objectMotionFrames,
                uint32_t objectMotionNrdResets,
                const rw_rt_aa0b::Receipt& edgeAa,
                Enumerate&& enumerate)noexcept {
        if(!enabled()||!device||!completedFence)return;
        if(!samples_.empty() && frame%64u!=0u && width==previousWidth_ &&
           height==previousHeight_ && rayTraced==previousRt_ &&
           backend==previousBackend_ && scale==previousScale_ && profile==previousProfile_ &&
           passMask==previousPassMask_ && resourceGeneration==previousGeneration_)return;
        try {
            if(!adapter_){
                ComPtr<IDXGIFactory4> factory;
                if(FAILED(CreateDXGIFactory1(IID_PPV_ARGS(factory.GetAddressOf())))||
                   FAILED(factory->EnumAdapterByLuid(device->GetAdapterLuid(),
                        IID_PPV_ARGS(adapter_.GetAddressOf()))))
                    throw std::runtime_error("S20F0B_DXGI_ADAPTER_LUID_NOT_FOUND");
            }
            Sample s{};s.frame=frame;s.fence=completedFence;
            s.outputWidth=width;s.outputHeight=height;s.rayTraced=rayTraced;
            s.internalWidth=internalWidth;s.internalHeight=internalHeight;
            s.diagnosticView=diagnosticView;s.backend=backend;
            s.passMask=passMask;s.scalePercent=scale;s.profile=profile;
            s.stochasticIndex=stochasticIndex;s.nrdFrameIndex=nrdFrameIndex;
            s.nrdHistoryReset=nrdHistoryReset;
            s.objectMotionMetadata=objectMotionMetadata;
            s.objectMotionValidCount=objectMotionValidCount;
            s.objectMotionMovingCount=objectMotionMovingCount;
            s.objectMotionFrames=objectMotionFrames;
            s.objectMotionNrdResets=objectMotionNrdResets;
            s.resourceGeneration=resourceGeneration;
            s.edgeAa=edgeAa;
            s.local=query(adapter_.Get(),DXGI_MEMORY_SEGMENT_GROUP_LOCAL);
            s.nonlocal=query(adapter_.Get(),DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL);
            if(s.local.valid)localSampledPeak_=std::max(localSampledPeak_,s.local.current);
            if(s.nonlocal.valid)nonlocalSampledPeak_=std::max(nonlocalSampledPeak_,s.nonlocal.current);
            std::unordered_set<ID3D12Resource*> unique;
            auto observe=[&](const char* name,ID3D12Resource* resource){
                if(!resource||!unique.insert(resource).second)return;
                const D3D12_RESOURCE_DESC desc=resource->GetDesc();
                const D3D12_RESOURCE_ALLOCATION_INFO info=device->GetResourceAllocationInfo(0,1,&desc);
                if(info.SizeInBytes==0||info.SizeInBytes==UINT64_MAX)return;
                D3D12_HEAP_PROPERTIES heap{};D3D12_HEAP_FLAGS flags{};
                if(FAILED(resource->GetHeapProperties(&heap,&flags)))return;
                Resource r{};r.name=name;r.width=desc.Width;r.height=desc.Height;
                r.format=uint32_t(desc.Format);r.heapType=uint32_t(heap.Type);
                r.allocationBytes=info.SizeInBytes;
                s.trackedAllocationBytes+=r.allocationBytes;
                s.resources.push_back(std::move(r));
            };
            enumerate(observe);
            if(samples_.size()>=64u)samples_.erase(samples_.begin());
            samples_.push_back(std::move(s));
            write_report();
            write_lifetime_report();
            previousWidth_=width;previousHeight_=height;previousRt_=rayTraced;
            previousBackend_=backend;previousScale_=scale;previousProfile_=profile;
            previousPassMask_=passMask;previousGeneration_=resourceGeneration;
        }catch(const std::exception& e){
            if(!warned_){std::fprintf(stderr,"[WARN] S20F0B_MEMORY_TELEMETRY_UNAVAILABLE: %s\n",e.what());warned_=true;}
        }catch(...){
            if(!warned_){std::fputs("[WARN] S20F0B_MEMORY_TELEMETRY_UNAVAILABLE\n",stderr);warned_=true;}
        }
    }
};
} // namespace rw_s20f0b
