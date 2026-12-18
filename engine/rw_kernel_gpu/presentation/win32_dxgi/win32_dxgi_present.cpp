// RW08 I3: independent Win32 DXGI presentation provider.
// GPU->GPU shared texture/fence, never CPU readback, no RW_KERNEL/MAX/Wry/WebGL.
#define RW_PRESENT_BUILD
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include "rw_present_frame_v1.h"
#include <windows.h>
#include <wrl/client.h>
#include <dxgi1_6.h>
#include <d3d12.h>
#include <atomic>
#include <cstring>
#include <cstdio>
#include <cstdint>
#include <memory>
#include <mutex>
#include <stdexcept>
#include <unordered_map>
#include <string>
#include <utility>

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
struct PresentSession {
    std::mutex mutex;
    HWND hwnd=nullptr;
    int64_t adapter_luid=0;
    uint32_t width=0,height=0;
    uint64_t last_frame=0,last_revision=0,next_fence=1;
    ComPtr<ID3D12Device> device;
    ComPtr<ID3D12CommandQueue> queue;
    ComPtr<ID3D12CommandAllocator> allocator;
    ComPtr<ID3D12GraphicsCommandList> commands;
    ComPtr<ID3D12Fence> fence;
    ComPtr<IDXGISwapChain3> swapchain;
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
    void initialize(HWND window,uint32_t w,uint32_t h,int64_t luid){
        hwnd=window;adapter_luid=luid;width=w;height=h;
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
        ComPtr<IDXGISwapChain1> temp;
        check(factory->CreateSwapChainForHwnd(queue.Get(),hwnd,&sd,nullptr,nullptr,
              temp.GetAddressOf()),"CreateSwapChainForHwnd");
        check(temp.As(&swapchain),"SwapChain3Query");
        check(factory->MakeWindowAssociation(hwnd,DXGI_MWA_NO_ALT_ENTER),"MakeWindowAssociation");
    }
    void resize(uint32_t w,uint32_t h){
        if(w==width&&h==height)return;
        wait_idle(); // no outstanding back buffer before ResizeBuffers
        check(swapchain->ResizeBuffers(2,w,h,DXGI_FORMAT_R8G8B8A8_UNORM,0),"ResizeBuffers");
        width=w;height=h;
    }
    void present(const RwPresentGpuFrameV1& frame,RwPresentResultV1& result){
        if(frame.format!=RW_PRESENT_FORMAT_RGBA8_UNORM||frame.reserved!=0||
           frame.adapter_luid!=adapter_luid||!frame.texture_handle||!frame.fence_handle||
           !frame.completed_fence||!frame.width||!frame.height||
           frame.width>8192||frame.height>8192||
           uint64_t(frame.width)*frame.height>16777216||
           frame.frame_sequence<=last_frame||frame.scene_revision<last_revision)
            throw std::runtime_error("RW_PRESENT_FRAME_INVALID_OR_STALE");
        if(!IsWindow(hwnd))throw std::runtime_error("RW_PRESENT_WINDOW_CLOSED");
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
        check(swapchain->GetBuffer(swapchain->GetCurrentBackBufferIndex(),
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
        for(auto& b:barriers)
            std::swap(b.Transition.StateBefore,b.Transition.StateAfter);
        commands->ResourceBarrier(2,barriers);
        check(commands->Close(),"ClosePresenterList");
        // Cross-queue fence: producer snapshot must finish before consumer copy.
        check(queue->Wait(source_fence.Get(),frame.completed_fence),"WaitSharedProducerFence");
        ID3D12CommandList* lists[]={commands.Get()};queue->ExecuteCommandLists(1,lists);
        // Wait for GPU copy completion before producer lease release.
        wait_idle();
        check(swapchain->Present(1,0),"PresentDXGI");
        last_frame=frame.frame_sequence;last_revision=frame.scene_revision;
        result.width=width;result.height=height;
        result.presented_frame=last_frame;result.scene_revision=last_revision;
        diag(result.diagnostic,"RW08_I3_SHARED_GPU_PRESENT_OK_ZERO_READBACK");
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
RW_PRESENT_API uint32_t rw_present_win32_abi_version()noexcept{return RW_PRESENT_FRAME_ABI_V1;}
RW_PRESENT_API int32_t rw_present_win32_open_v1(uint64_t native_window,uint32_t w,uint32_t h,
    int64_t luid,uint64_t* out)noexcept{
    if(!native_window||!out||!w||!h||w>8192||h>8192||uint64_t(w)*h>16777216)return -1;
    *out=0;
    try{
        auto ps=std::make_shared<PresentSession>();
        if(!IsWindow(reinterpret_cast<HWND>(uintptr_t(native_window))))return -1;
        ps->initialize(reinterpret_cast<HWND>(uintptr_t(native_window)),w,h,luid);
        std::lock_guard<std::mutex> lock(registry_mutex);
        if(sessions.size()>=2)return -4;
        auto id=next_session++;sessions.emplace(id,std::move(ps));*out=id;return 0;
    }catch(...){return -2;}
}
RW_PRESENT_API int32_t rw_present_win32_frame_v1(uint64_t id,
    const RwPresentGpuFrameV1* frame,RwPresentResultV1* out)noexcept{
    if(!frame||frame->size!=sizeof(*frame)||frame->abi_version!=RW_PRESENT_FRAME_ABI_V1||
       !out||out->size!=sizeof(*out))return -1;
    std::memset(out,0,sizeof(*out));out->size=sizeof(*out);out->abi_version=RW_PRESENT_FRAME_ABI_V1;
    auto session=find(id);if(!session){out->status=-3;return -3;}
    try{std::lock_guard<std::mutex> lock(session->mutex);session->present(*frame,*out);return 0;}
    catch(const std::exception& e){out->status=-2;diag(out->diagnostic,e.what());return -2;}
}
RW_PRESENT_API int32_t rw_present_win32_close_v1(uint64_t id)noexcept{
    std::shared_ptr<PresentSession> closed;
    {
        std::lock_guard<std::mutex> lock(registry_mutex);
        auto it=sessions.find(id);if(it==sessions.end())return -3;
        closed=std::move(it->second);sessions.erase(it);
    }
    std::lock_guard<std::mutex> lock(closed->mutex);
    try{closed->wait_idle();return 0;}catch(...){return -2;}
}
