// RW08 I5: independent DirectComposition presentation provider.
// GPU->GPU shared texture/fence, never CPU readback, no RW_KERNEL/MAX/Wry/WebGL.
#define RW_PRESENT_DCOMP_BUILD
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include "rw_present_dcomp_abi_v1.h"
#include <dcomp.h>
#include <windows.h>
#include <wrl/client.h>
#include <dxgi1_6.h>
#include <d3d12.h>
#include <atomic>
#include <chrono>
#include <cstring>
#include <cstdio>
#include <cstdint>
#include <memory>
#include <mutex>
#include <stdexcept>
#include <unordered_map>
#include <string>
#include <utility>
#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
#include <sl.h> // NVIDIA official SDK 2.14.16; never approximate its ABI
#endif

namespace {
using Microsoft::WRL::ComPtr;
void check(HRESULT hr,const char* op) {
    if(FAILED(hr)){
        char m[160]{};std::snprintf(m,sizeof(m),"%s HRESULT=0x%08X",op,unsigned(hr));
        throw std::runtime_error(m);
    }
}
void diag(char out[128],const char* msg)noexcept{
    std::snprintf(out,128,"%.127s",msg?msg:"UNKNOWN");
}
// RC74: The DComp presenter owns the actual DXGI Present, NOT the raster DLL.
// With Streamline manual hooking this interface must use the SL proxy for
// Present/ResizeBuffers/GetBuffer.  Upgrading the swapchain does NOT prove
// that common::presentCommon executed: Windows NVIDIA debug acceptance is
// mandatory before DLAA can leave the disabled UI state.
struct NvPresentProxy {
    bool requested=false;
    bool upgraded=false;
    uint64_t proxy_presents=0;
    uint64_t proxy_resizes=0;
    char diagnostic[128]="RW08_RC74_NV_PRESENT_NOT_REQUESTED";
    ComPtr<IDXGISwapChain3> proxy;
    static bool enabled() noexcept {
        return GetModuleHandleW(L"sl.interposer.dll")!=nullptr;
    }
    void upgrade(IDXGISwapChain3* native){
        requested=enabled();
        if(!requested)return;
#if defined(RW_ENABLE_NVIDIA_STREAMLINE)
        // Raster has already performed the one process-global slInit. Never
        // call slInit/slShutdown in the presenter: no second SDK owner.
        HMODULE sdk=GetModuleHandleW(L"sl.interposer.dll");
        if(!sdk){diag(diagnostic,"RW08_RC74_NV_INTERPOSER_NOT_INITIALIZED");return;}
        auto* upgrade_fn=reinterpret_cast<PFun_slUpgradeInterface*>(
            GetProcAddress(sdk,"slUpgradeInterface"));
        if(!upgrade_fn){diag(diagnostic,"RW08_RC74_NV_UPGRADE_EXPORT_MISSING");return;}
        // Never hand the borrowed native pointer directly to the SDK: it may
        // replace the pointer with a reference-counted COM proxy.
        IDXGISwapChain3* upgraded_interface=native;
        const auto result=upgrade_fn(reinterpret_cast<void**>(&upgraded_interface));
        if(result!=sl::Result::eOk || !upgraded_interface || upgraded_interface==native){
            diag(diagnostic,"RW08_RC74_NV_SWAPCHAIN_UPGRADE_FAILED");return;
        }
        proxy.Attach(upgraded_interface);
        upgraded=true;
        diag(diagnostic,"RW08_RC74_NV_PROXY_PRESENT_PATH_READY_NOT_GPU_ACCEPTED");
#else
        (void)native;
        diag(diagnostic,"RW08_RC74_NV_PRESENTER_NOT_COMPILED_WITH_OFFICIAL_SDK");
#endif
    }
    IDXGISwapChain3* for_intercepted_calls(IDXGISwapChain3* native) const noexcept {
        return upgraded ? proxy.Get() : native;
    }
};
struct PresentSession {
    std::mutex mutex;
    std::atomic<bool> bound{false};
    int64_t adapter_luid=0;
    uint32_t width=0,height=0;
    uint64_t last_frame=0,last_revision=0,next_fence=1;
    ComPtr<ID3D12Device> device;
    ComPtr<ID3D12CommandQueue> queue;
    ComPtr<ID3D12CommandAllocator> allocator;
    ComPtr<ID3D12GraphicsCommandList> commands;
    ComPtr<ID3D12Fence> fence;
    ComPtr<IDXGISwapChain3> swapchain;
    NvPresentProxy nvidia_present;
    // VIEW-0B2: one-shot, GPU-fenced RGBA8 staging. Never read every frame.
    bool capture_armed=false,capture_ready=false,capture_failed=false;
    ComPtr<ID3D12Resource> capture_staging;
    D3D12_PLACED_SUBRESOURCE_FOOTPRINT capture_footprint{};
    uint64_t capture_frame=0,capture_bytes=0,capture_allocation=0;
    char capture_error[160]{};
    uint32_t capture_width=0,capture_height=0;
    HANDLE done=nullptr;
    ~PresentSession(){if(done)CloseHandle(done);}
    void wait_idle(){
        const auto value=next_fence++;
        check(queue->Signal(fence.Get(),value),"PresenterQueueSignal");
        if(fence->GetCompletedValue()<value){
            check(fence->SetEventOnCompletion(value,done),"PresenterFenceEvent");
            if(WaitForSingleObject(done,30000)!=WAIT_OBJECT_0)
                throw std::runtime_error("RW_PRESENT_FENCE_TIMEOUT");
        }
    }
    void initialize(uint32_t w,uint32_t h,int64_t luid){
        adapter_luid=luid;width=w;height=h;
        ComPtr<IDXGIFactory4> factory;
        check(CreateDXGIFactory1(IID_PPV_ARGS(factory.GetAddressOf())),"CreateDXGIFactory1");
        ComPtr<IDXGIAdapter1> matching;
        for(UINT i=0;;++i){
            ComPtr<IDXGIAdapter1> a;
            const auto hr=factory->EnumAdapters1(i,a.GetAddressOf());
            if(hr==DXGI_ERROR_NOT_FOUND)break;
            check(hr,"EnumAdapters1");
            DXGI_ADAPTER_DESC1 desc{};check(a->GetDesc1(&desc),"GetDesc1");
            const uint64_t id=(uint64_t(uint32_t(desc.AdapterLuid.HighPart))<<32)|
                               uint64_t(desc.AdapterLuid.LowPart);
            if(id==uint64_t(luid)){matching=a;break;}
        }
        if(!matching)throw std::runtime_error("RW_PRESENT_ADAPTER_LUID_MISMATCH");
        check(D3D12CreateDevice(matching.Get(),D3D_FEATURE_LEVEL_11_0,
               IID_PPV_ARGS(device.GetAddressOf())),"CreateD3D12Device");
        D3D12_COMMAND_QUEUE_DESC q{};q.Type=D3D12_COMMAND_LIST_TYPE_DIRECT;
        check(device->CreateCommandQueue(&q,IID_PPV_ARGS(queue.GetAddressOf())),"CreateQueue");
        check(device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT,
              IID_PPV_ARGS(allocator.GetAddressOf())),"CreateAllocator");
        check(device->CreateCommandList(0,D3D12_COMMAND_LIST_TYPE_DIRECT,allocator.Get(),
              nullptr,IID_PPV_ARGS(commands.GetAddressOf())),"CreateList");
        check(commands->Close(),"CloseInitialList");
        check(device->CreateFence(0,D3D12_FENCE_FLAG_NONE,IID_PPV_ARGS(fence.GetAddressOf())),
              "CreatePresenterFence");
        done=CreateEventW(nullptr,FALSE,FALSE,nullptr);
        if(!done)throw std::runtime_error("RW_PRESENT_EVENT_FAILED");
        DXGI_SWAP_CHAIN_DESC1 sd{};
        sd.Width=w;sd.Height=h;sd.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
        sd.Stereo=FALSE;sd.SampleDesc.Count=1;
        sd.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;
        sd.BufferCount=2;sd.Scaling=DXGI_SCALING_STRETCH;
        sd.SwapEffect=DXGI_SWAP_EFFECT_FLIP_DISCARD;
        sd.AlphaMode=DXGI_ALPHA_MODE_IGNORE;
        ComPtr<IDXGISwapChain1> temp;
        check(factory->CreateSwapChainForComposition(queue.Get(),&sd,nullptr,
              temp.GetAddressOf()),"CreateSwapChainForComposition");
        check(temp.As(&swapchain),"SwapChain3Query");
        // The native swapchain is retained for DComp::SetContent. Hooked DXGI
        // methods are dispatched exclusively through the upgraded interface.
        nvidia_present.upgrade(swapchain.Get());
        if(nvidia_present.requested)
            std::fprintf(stderr,"[INFO] RW08_RC74_NV_DCOMP_SWAPCHAIN; status=%s; presentCommonVerified=0\n",
                         nvidia_present.diagnostic);

    }
    void resize(uint32_t w,uint32_t h){
        if(w==width&&h==height)return;
        wait_idle(); // no outstanding back buffer before ResizeBuffers
        check(nvidia_present.for_intercepted_calls(swapchain.Get())->ResizeBuffers(
              2,w,h,DXGI_FORMAT_R8G8B8A8_UNORM,0),"ResizeBuffers");
        if(nvidia_present.upgraded)++nvidia_present.proxy_resizes;
        width=w;height=h;
    }
    void arm_capture(){
        if(!bound.load(std::memory_order_acquire)||last_frame==0)
            throw std::runtime_error("VIEW0B2_NO_PRESENTED_FRAME");
        if(capture_armed)throw std::runtime_error("VIEW0B2_ALREADY_PENDING");
        capture_ready=false;capture_failed=false;capture_staging.Reset();
        capture_bytes=0;capture_allocation=0;capture_error[0]='\0';capture_armed=true;
    }
    int32_t read_capture(RwViewerSdrCaptureV1& info,uint8_t* pixels,uint64_t capacity){
        info.width=capture_width;info.height=capture_height;
        info.byte_count=capture_bytes;info.frame_sequence=capture_frame;
        if(capture_failed)return -4;
        if(capture_armed){info.state=1;return 1;}
        if(!capture_ready||!capture_staging){info.state=2;return 2;}
        info.state=0;
        if(!pixels)return 0;
        if(capacity<capture_bytes)return -5;
        // GetCopyableFootprints allocates only the *actual* final row bytes.
        // RowPitch*height can exceed the buffer and cause Map(E_INVALIDARG) (-4).
        const uint64_t end=capture_footprint.Offset+
            uint64_t(capture_footprint.Footprint.RowPitch)*(capture_height-1u)+
            uint64_t(capture_width)*4ull;
        if(!capture_height||!capture_width||end>capture_allocation)
            throw std::runtime_error("VIEW0B2_READBACK_RANGE_OUT_OF_BOUNDS");
        D3D12_RANGE read_range={0,SIZE_T(end)};
        void* mapped=nullptr;
        check(capture_staging->Map(0,&read_range,&mapped),"ViewerCaptureMap");
        const auto* src=static_cast<const uint8_t*>(mapped)+capture_footprint.Offset;
        const uint32_t pitch=capture_footprint.Footprint.RowPitch;
        const size_t stride=size_t(capture_width)*4u;
        for(uint32_t row=0;row<capture_height;++row)
            std::memcpy(pixels+size_t(row)*stride,src+size_t(row)*pitch,stride);
        const D3D12_RANGE written={0,0};capture_staging->Unmap(0,&written);
        capture_ready=false;capture_staging.Reset();capture_bytes=0;capture_allocation=0;
        return 0;
    }
    void present(const RwPresentGpuFrameV1& frame,RwPresentResultV1& result){
        if(frame.format!=RW_PRESENT_FORMAT_RGBA8_UNORM||frame.reserved!=0||
           frame.adapter_luid!=adapter_luid||!frame.texture_handle||!frame.fence_handle||
           !frame.completed_fence||!frame.width||!frame.height||
           frame.width>8192||frame.height>8192||
           uint64_t(frame.width)*frame.height>16777216||
           frame.frame_sequence<=last_frame||frame.scene_revision<last_revision)
            throw std::runtime_error("RW_PRESENT_FRAME_INVALID_OR_STALE");
        if(!bound.load(std::memory_order_acquire))throw std::runtime_error("RW_PRESENT_DCOMP_VISUAL_NOT_BOUND");
        // Hardware preview is pixel-for-pixel; quality upscaling belongs to a
        // future configurable GPU scaler, never CPU stretch/readback.
        resize(frame.width,frame.height);
        ComPtr<ID3D12Resource> source;
        check(device->OpenSharedHandle(reinterpret_cast<HANDLE>(uintptr_t(frame.texture_handle)),
              IID_PPV_ARGS(source.GetAddressOf())),"OpenSharedFrameTexture");
        ComPtr<ID3D12Fence> source_fence;
        check(device->OpenSharedHandle(reinterpret_cast<HANDLE>(uintptr_t(frame.fence_handle)),
              IID_PPV_ARGS(source_fence.GetAddressOf())),"OpenSharedFrameFence");
        const auto desc=source->GetDesc();
        if(desc.Width!=frame.width||desc.Height!=frame.height||
           desc.Format!=DXGI_FORMAT_R8G8B8A8_UNORM||desc.MipLevels!=1||
           desc.DepthOrArraySize!=1)throw std::runtime_error("RW_PRESENT_SHARED_RESOURCE_MISMATCH");
        check(allocator->Reset(),"ResetPresenterAllocator");
        check(commands->Reset(allocator.Get(),nullptr),"ResetPresenterList");
        ComPtr<ID3D12Resource> backbuffer;
        IDXGISwapChain3* intercept=nvidia_present.for_intercepted_calls(swapchain.Get());
        check(intercept->GetBuffer(intercept->GetCurrentBackBufferIndex(),
              IID_PPV_ARGS(backbuffer.GetAddressOf())),"GetSwapchainBuffer");
        D3D12_RESOURCE_BARRIER barriers[2]{};
        for(auto& b:barriers){
            b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
            b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
        }
        // Both devices agree: exported shared frame is in COMMON at handoff.
        barriers[0].Transition.pResource=source.Get();
        barriers[0].Transition.StateBefore=D3D12_RESOURCE_STATE_COMMON;
        barriers[0].Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_SOURCE;
        barriers[1].Transition.pResource=backbuffer.Get();
        barriers[1].Transition.StateBefore=D3D12_RESOURCE_STATE_PRESENT;
        barriers[1].Transition.StateAfter=D3D12_RESOURCE_STATE_COPY_DEST;
        commands->ResourceBarrier(2,barriers);
        commands->CopyResource(backbuffer.Get(),source.Get());
        // VIEW-0B2: copy exactly the native GPU presentation source. The copy
        // shares the existing producer wait and presenter's completion fence.
        // A failed optional screenshot must never fail a production Present.
        bool captured_on_this_frame=false;
        if(capture_armed){
            capture_armed=false;
            try{
                if(frame.width>4096||frame.height>4096||
                   uint64_t(frame.width)*frame.height>8400000ull)
                    throw std::runtime_error("VIEW0B2_MAX_CAPTURE_EXTENT");
                uint64_t required=0;
                device->GetCopyableFootprints(&desc,0,1,0,&capture_footprint,nullptr,nullptr,&required);
                D3D12_HEAP_PROPERTIES props{};props.Type=D3D12_HEAP_TYPE_READBACK;
                D3D12_RESOURCE_DESC rd{};rd.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;
                rd.Width=required;rd.Height=1;rd.DepthOrArraySize=1;rd.MipLevels=1;
                rd.SampleDesc.Count=1;rd.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
                check(device->CreateCommittedResource(&props,D3D12_HEAP_FLAG_NONE,&rd,
                    D3D12_RESOURCE_STATE_COPY_DEST,nullptr,
                    IID_PPV_ARGS(capture_staging.ReleaseAndGetAddressOf())),"ViewerCaptureStaging");
                D3D12_TEXTURE_COPY_LOCATION dst{};
                dst.pResource=capture_staging.Get();dst.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
                dst.PlacedFootprint=capture_footprint;
                D3D12_TEXTURE_COPY_LOCATION src{};
                src.pResource=source.Get();src.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
                src.SubresourceIndex=0;
                commands->CopyTextureRegion(&dst,0,0,0,&src,nullptr);
                capture_allocation=required;
                capture_width=frame.width;capture_height=frame.height;
                capture_bytes=uint64_t(frame.width)*frame.height*4;
                capture_frame=frame.frame_sequence;captured_on_this_frame=true;
            }catch(const std::exception& e){
                std::snprintf(capture_error,sizeof(capture_error),"%.159s",e.what());
                capture_staging.Reset();capture_failed=true;capture_ready=false;
            }catch(...){
                std::snprintf(capture_error,sizeof(capture_error),"VIEW0B2_STAGING_UNKNOWN");
                capture_staging.Reset();capture_failed=true;capture_ready=false;
            }
        }
        for(auto& b:barriers)
            std::swap(b.Transition.StateBefore,b.Transition.StateAfter);
        commands->ResourceBarrier(2,barriers);
        check(commands->Close(),"ClosePresenterList");
        // CPU phase timers: wait and DXGI Present must NOT be labeled GPU shader ms.
        // They include GPU queue synchronization and possible compositor/VSync stalls.
        using Clock=std::chrono::steady_clock;
        const auto copy_wait_started=Clock::now();
        // Cross-queue fence: producer snapshot must finish before consumer copy.
        check(queue->Wait(source_fence.Get(),frame.completed_fence),"WaitSharedProducerFence");
        ID3D12CommandList* lists[]={commands.Get()};queue->ExecuteCommandLists(1,lists);
        // Wait for GPU copy completion before producer lease release.
        wait_idle();
        const auto copy_wait_done=Clock::now();
        check(intercept->Present(1,0),"PresentDXGI");
        if(captured_on_this_frame)capture_ready=true;
        const auto present_done=Clock::now();
        if(nvidia_present.upgraded){
            ++nvidia_present.proxy_presents;
            if(nvidia_present.proxy_presents==1)
                std::fprintf(stderr,"[INFO] RW08_RC74_NV_PROXY_PRESENT; count=1; presentCommonVerified=0; evaluated=0\n");
        }
        last_frame=frame.frame_sequence;last_revision=frame.scene_revision;
        result.width=width;result.height=height;
        result.presented_frame=last_frame;result.scene_revision=last_revision;
        const auto ms=[](Clock::time_point a,Clock::time_point b){
            return std::chrono::duration<double,std::milli>(b-a).count();};
        std::snprintf(result.diagnostic,sizeof(result.diagnostic),
            "RW08_I5_PRESENT_OK;copyWaitMs=%.3f;dxgiPresentMs=%.3f",
            ms(copy_wait_started,copy_wait_done),ms(copy_wait_done,present_done));
    }
};
std::mutex registry_mutex;
std::unordered_map<uint64_t,std::shared_ptr<PresentSession>> sessions;
std::atomic<uint64_t> next_session{1};
std::shared_ptr<PresentSession> find(uint64_t id){
    std::lock_guard<std::mutex> l(registry_mutex);
    auto i=sessions.find(id);return i==sessions.end()?nullptr:i->second;
}
}
RW_PRESENT_DCOMP_API uint32_t rw_present_dcomp_abi_version()noexcept{return RW_PRESENT_DCOMP_ABI_V1;}
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_open_v1(uint32_t w,uint32_t h,
    int64_t luid,uint64_t* out)noexcept{
    if(!out||!w||!h||w>8192||h>8192||uint64_t(w)*h>16777216)return -1;
    *out=0;
    try{
        auto ps=std::make_shared<PresentSession>();
        ps->initialize(w,h,luid);
        std::lock_guard<std::mutex> lock(registry_mutex);
        if(sessions.size()>=2)return -4;
        auto id=next_session++;sessions.emplace(id,std::move(ps));*out=id;return 0;
    }catch(...){return -2;}
}
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_bind_visual_v1(uint64_t id,void* visual)noexcept{
    if(!visual)return -1;
    auto session=find(id);if(!session)return -3;
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        auto* v=reinterpret_cast<IDCompositionVisual*>(visual);
        check(v->SetContent(session->swapchain.Get()),"DCompSetContent");
        session->bound.store(true,std::memory_order_release);
        // Wry's IDCompositionDevice.Commit() is invoked by the STA caller.
        return 0;
    }catch(...){return -2;}
}
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_unbind_visual_v1(uint64_t id,void* visual)noexcept{
    if(!visual)return -1;
    auto session=find(id);if(!session)return -3;
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        auto* v=reinterpret_cast<IDCompositionVisual*>(visual);
        check(v->SetContent(nullptr),"DCompClearContent");
        session->bound.store(false,std::memory_order_release);
        // Do NOT release borrowed visual or commit Wry's composition device.
        return 0;
    }catch(...){return -2;}
}
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_frame_v1(uint64_t id,
    const RwPresentGpuFrameV1* frame,RwPresentResultV1* out)noexcept{
    if(!frame||frame->size!=sizeof(*frame)||frame->abi_version!=RW_PRESENT_FRAME_ABI_V1||
       !out||out->size!=sizeof(*out))return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);out->abi_version=RW_PRESENT_FRAME_ABI_V1;
    auto session=find(id);if(!session){out->status=-3;return -3;}
    try{std::lock_guard<std::mutex> lock(session->mutex);session->present(*frame,*out);return 0;}
    catch(const std::exception& e){out->status=-2;diag(out->diagnostic,e.what());return -2;}
}
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_capture_request_v1(uint64_t id)noexcept{
    auto session=find(id);if(!session)return -3;
    try{std::lock_guard<std::mutex> lock(session->mutex);session->arm_capture();return 0;}
    catch(...){return -4;}
}
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_capture_read_v1(uint64_t id,
    RwViewerSdrCaptureV1* out,uint8_t* rgba,uint64_t capacity)noexcept{
    if(!out||out->size!=sizeof(*out)||out->abi_version!=RW_VIEWER_SDR_CAPTURE_ABI_V1)
        return -1;
    auto session=find(id);if(!session)return -3;
    try{
        std::lock_guard<std::mutex> lock(session->mutex);
        *out={};return session->read_capture(*out,rgba,capacity);
    }catch(const std::exception& e){
        std::lock_guard<std::mutex> lock(session->mutex);
        std::snprintf(session->capture_error,sizeof(session->capture_error),"%.159s",e.what());return -4;
    }catch(...){return -4;}
}
// Additive read-only diagnostic: preserves the capture ABI and gives the actual HRESULT.
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_capture_error_v1(uint64_t id,char* output,uint32_t capacity)noexcept{
    if(!output||capacity<2u)return -1;
    auto session=find(id);if(!session)return -3;
    std::lock_guard<std::mutex> lock(session->mutex);
    std::snprintf(output,capacity,"%s",session->capture_error);
    return 0;
}
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_nvidia_status_v1(
    uint64_t id,RwPresentNvidiaStatusV1* out)noexcept{
    if(!out||out->size!=sizeof(*out))return -1;
    *out={};out->size=sizeof(*out);
    out->abi_version=RW_PRESENT_NVIDIA_STATUS_ABI_V1;
    auto session=find(id);if(!session)return -3;
    std::lock_guard<std::mutex> lock(session->mutex);
    const auto& nv=session->nvidia_present;
    out->requested=nv.requested?1u:0u;
    out->proxy_active=nv.upgraded?1u:0u;
    out->proxy_present_calls=nv.proxy_presents;
    out->proxy_resize_calls=nv.proxy_resizes;
    // No false acceptance: this requires NVIDIA plugin-side breakpoint/
    // GPU trace in Windows, not merely an application-side proxy call.
    out->present_common_gpu_verified=0;
    out->dlaa_sdk_evaluated=0;
    diag(out->diagnostic,nv.diagnostic);
    return 0;
}
RW_PRESENT_DCOMP_API int32_t rw_present_dcomp_close_v1(uint64_t id)noexcept{
    std::shared_ptr<PresentSession> closed;
    {
        std::lock_guard<std::mutex> lock(registry_mutex);
        auto it=sessions.find(id);if(it==sessions.end())return -3;
        if(it->second->bound.load(std::memory_order_acquire))return -5;
        closed=std::move(it->second);sessions.erase(it);
    }
    std::lock_guard<std::mutex> lock(closed->mutex);
    try{closed->wait_idle();return 0;}catch(...){return -2;}
}
