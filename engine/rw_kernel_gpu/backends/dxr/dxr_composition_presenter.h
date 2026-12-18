#pragma once
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <d3d12.h>
#include <dxgi1_4.h>
#include <dcomp.h>
#include <wrl/client.h>
#include <cstdint>
#include <string>

// RW_KERNEL_GPU-owned compositor. No WebView2, Tauri or DOM types cross this API.
// The caller must use the SAME D3D12 command queue as the DXR renderer, and
// guarantee prior GPU work has completed before resize, detach or destruction.
class RwDxrCompositionPresenter final {
public:
    RwDxrCompositionPresenter()=default;
    RwDxrCompositionPresenter(const RwDxrCompositionPresenter&)=delete;
    RwDxrCompositionPresenter& operator=(const RwDxrCompositionPresenter&)=delete;

    bool attach(HWND target, ID3D12Device* device, ID3D12CommandQueue* queue,
                uint32_t width, uint32_t height, std::string& error);
    // Borrow the host-owned IDCompositionVisual; no new HWND target/root.
    bool attachVisual(IDCompositionVisual* visual, ID3D12Device* device,
        ID3D12CommandQueue* queue,uint32_t width,uint32_t height,std::string& error);
    bool resize(uint32_t width, uint32_t height, std::string& error);
    // The caller records this on its already-open DXR command list, then submits
    // the list and waits for the fence BEFORE calling present(). No CPU readback.
    bool recordCopy(ID3D12GraphicsCommandList* commandList, ID3D12Resource* output,
                    std::string& error);
    bool present(std::string& error);
    bool attached() const noexcept {return swapChain_.Get() != nullptr;}
    uint32_t width() const noexcept {return width_;}
    uint32_t height() const noexcept {return height_;}
    void detach() noexcept;
private:
    Microsoft::WRL::ComPtr<IDXGISwapChain3> swapChain_;
    Microsoft::WRL::ComPtr<IDCompositionDevice> dcompDevice_;
    Microsoft::WRL::ComPtr<IDCompositionTarget> dcompTarget_;
    Microsoft::WRL::ComPtr<IDCompositionVisual> dcompVisual_;
    bool hostOwnedVisual_=false;
    uint32_t width_=0;
    uint32_t height_=0;
};
