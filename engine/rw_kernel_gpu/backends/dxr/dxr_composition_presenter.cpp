// RW_KERNEL_GPU D3D12 -> DXGI flip swapchain -> DirectComposition presentation.
// There is no GPU -> CPU pixel copy, and no application/webview coupling.
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include "dxr_composition_presenter.h"
#include <dxgi1_6.h>
#include <cstdio>
#include <limits>
using Microsoft::WRL::ComPtr;

namespace {
std::string failure(const char* operation, HRESULT hr) {
    char message[180]{};
    std::snprintf(message,sizeof(message),"%s;hr=0x%08lX",operation,
                  static_cast<unsigned long>(static_cast<uint32_t>(hr)));
    return message;
}
void transition(ID3D12GraphicsCommandList* list, ID3D12Resource* resource,
                D3D12_RESOURCE_STATES before, D3D12_RESOURCE_STATES after) {
    D3D12_RESOURCE_BARRIER b{};
    b.Type=D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    b.Transition.pResource=resource;
    b.Transition.Subresource=D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
    b.Transition.StateBefore=before;
    b.Transition.StateAfter=after;
    list->ResourceBarrier(1,&b);
}
}

bool RwDxrCompositionPresenter::attach(HWND target, ID3D12Device* device,
        ID3D12CommandQueue* queue,uint32_t width,uint32_t height,std::string& error) {
    if(!target || !IsWindow(target) || !device || !queue ||
       !width || !height || width>8192 || height>8192) {
        error="RW_GPU_COMPOSITION_ATTACH_INVALID";return false;
    }
    DWORD owner=0;
    GetWindowThreadProcessId(target,&owner);
    if(owner==0 || owner!=GetCurrentProcessId()) {
        error="RW_GPU_COMPOSITION_FOREIGN_HWND";return false;
    }
    // Fail closed: never replace an active presentation target on attach error.
    if(attached()) {error="RW_GPU_COMPOSITION_ALREADY_ATTACHED";return false;}
    ComPtr<IDXGIFactory2> factory;
    HRESULT hr=CreateDXGIFactory1(IID_PPV_ARGS(&factory));
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_DXGI_FACTORY_FAILED",hr);return false;}
    DXGI_SWAP_CHAIN_DESC1 desc{};
    desc.Width=width;desc.Height=height;
    desc.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
    desc.SampleDesc.Count=1;
    desc.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;
    desc.BufferCount=2;
    desc.Scaling=DXGI_SCALING_STRETCH;
    desc.SwapEffect=DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
    desc.AlphaMode=DXGI_ALPHA_MODE_IGNORE;
    ComPtr<IDXGISwapChain1> chain;
    // D3D12 requires the rendering COMMAND QUEUE, not the D3D12 device.
    hr=factory->CreateSwapChainForComposition(queue,&desc,nullptr,&chain);
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_SWAPCHAIN_FAILED",hr);return false;}
    ComPtr<IDXGISwapChain3> chain3;
    hr=chain.As(&chain3);
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_SWAPCHAIN3_FAILED",hr);return false;}
    ComPtr<IDCompositionDevice> dcomp;
    // Device2 explicitly permits null renderingDevice for visual-only trees;
    // all pixel storage remains in the D3D12 swap chain (no DComp Surface).
    hr=DCompositionCreateDevice2(nullptr,IID_PPV_ARGS(&dcomp));
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_DEVICE_FAILED",hr);return false;}
    ComPtr<IDCompositionTarget> targetObject;
    hr=dcomp->CreateTargetForHwnd(target,TRUE,&targetObject);
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_TARGET_FAILED",hr);return false;}
    ComPtr<IDCompositionVisual> visual;
    hr=dcomp->CreateVisual(&visual);
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_VISUAL_FAILED",hr);return false;}
    hr=visual->SetContent(chain3.Get());
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_CONTENT_FAILED",hr);return false;}
    hr=targetObject->SetRoot(visual.Get());
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_ROOT_FAILED",hr);return false;}
    hr=dcomp->Commit();
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_COMMIT_FAILED",hr);return false;}
    swapChain_=chain3;dcompDevice_=dcomp;dcompTarget_=targetObject;dcompVisual_=visual;
    width_=width;height_=height;
    return true;
}

// RC12: the Windows host owns the SINGLE DirectComposition visual tree.
// Only swapchain creation and content attachment belong to RW_KERNEL_GPU.
bool RwDxrCompositionPresenter::attachVisual(IDCompositionVisual* visual,
        ID3D12Device* device,ID3D12CommandQueue* queue,
        uint32_t width,uint32_t height,std::string& error) {
    if(!visual || !device || !queue || !width || !height ||
       width>8192 || height>8192) {
        error="RW_GPU_COMPOSITION_VISUAL_ATTACH_INVALID";return false;
    }
    if(attached()){error="RW_GPU_COMPOSITION_ALREADY_ATTACHED";return false;}
    ComPtr<IDXGIFactory2> factory;
    HRESULT hr=CreateDXGIFactory1(IID_PPV_ARGS(&factory));
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_VISUAL_DXGI_FACTORY_FAILED",hr);return false;}
    DXGI_SWAP_CHAIN_DESC1 desc{};
    desc.Width=width;desc.Height=height;desc.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
    desc.SampleDesc.Count=1;desc.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;
    desc.BufferCount=2;desc.Scaling=DXGI_SCALING_STRETCH;
    desc.SwapEffect=DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
    desc.AlphaMode=DXGI_ALPHA_MODE_IGNORE;
    ComPtr<IDXGISwapChain1> chain;
    hr=factory->CreateSwapChainForComposition(queue,&desc,nullptr,&chain);
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_VISUAL_SWAPCHAIN_FAILED",hr);return false;}
    ComPtr<IDXGISwapChain3> chain3;
    hr=chain.As(&chain3);
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_VISUAL_SWAPCHAIN3_FAILED",hr);return false;}
    // The host must Commit its DirectComposition device AFTER this call.
    hr=visual->SetContent(chain3.Get());
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_VISUAL_SET_CONTENT_FAILED",hr);return false;}
    dcompVisual_=visual; // AddRef: retain safely until detach
    swapChain_=chain3;hostOwnedVisual_=true;width_=width;height_=height;
    return true;
}

bool RwDxrCompositionPresenter::resize(uint32_t width,uint32_t height,std::string& error) {
    if(!attached() || !width || !height || width>8192 || height>8192) {
        error="RW_GPU_COMPOSITION_RESIZE_INVALID";return false;
    }
    if(width==width_ && height==height_)return true;
    // Caller guarantees all backbuffer GPU accesses are fence-complete.
    const HRESULT hr=swapChain_->ResizeBuffers(0,width,height,DXGI_FORMAT_UNKNOWN,0);
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_RESIZE_FAILED",hr);return false;}
    width_=width;height_=height;
    return true;
}

bool RwDxrCompositionPresenter::recordCopy(ID3D12GraphicsCommandList* commands,
        ID3D12Resource* output,std::string& error) {
    if(!attached() || !commands || !output) {
        error="RW_GPU_COMPOSITION_RECORD_INVALID";return false;
    }
    const auto image=output->GetDesc();
    if(image.Dimension!=D3D12_RESOURCE_DIMENSION_TEXTURE2D ||
       image.Width!=width_ || image.Height!=height_ ||
       image.Format!=DXGI_FORMAT_R8G8B8A8_UNORM || image.SampleDesc.Count!=1) {
        error="RW_GPU_COMPOSITION_IMAGE_MISMATCH";return false;
    }
    ComPtr<ID3D12Resource> buffer;
    const HRESULT hr=swapChain_->GetBuffer(swapChain_->GetCurrentBackBufferIndex(),
                                           IID_PPV_ARGS(&buffer));
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_BACKBUFFER_FAILED",hr);return false;}
    transition(commands,output,D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
        D3D12_RESOURCE_STATE_COPY_SOURCE);
    transition(commands,buffer.Get(),D3D12_RESOURCE_STATE_PRESENT,
        D3D12_RESOURCE_STATE_COPY_DEST);
    commands->CopyResource(buffer.Get(),output);
    transition(commands,buffer.Get(),D3D12_RESOURCE_STATE_COPY_DEST,
        D3D12_RESOURCE_STATE_PRESENT);
    transition(commands,output,D3D12_RESOURCE_STATE_COPY_SOURCE,
        D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    return true;
}

bool RwDxrCompositionPresenter::present(std::string& error) {
    if(!attached()){error="RW_GPU_COMPOSITION_PRESENT_NOT_ATTACHED";return false;}
    const HRESULT hr=swapChain_->Present(1,0);
    if(FAILED(hr)){error=failure("RW_GPU_COMPOSITION_PRESENT_FAILED",hr);return false;}
    return true;
}

void RwDxrCompositionPresenter::detach() noexcept {
    if(hostOwnedVisual_) {
        // Release content without destroying the host's visual/root/target.
        // The host commits its own DComp device after detach returns.
        if(dcompVisual_)dcompVisual_->SetContent(nullptr);
    }else{
        if(dcompTarget_)dcompTarget_->SetRoot(nullptr);
        if(dcompDevice_)dcompDevice_->Commit();
    }
    dcompVisual_.Reset();dcompTarget_.Reset();dcompDevice_.Reset();swapChain_.Reset();
    hostOwnedVisual_=false;width_=0;height_=0;
}
