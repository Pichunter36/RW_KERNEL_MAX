#pragma once
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <d3d12.h>
#include <wrl/client.h>
#include <cstdint>
#include <vector>
#include <string>
#include "rw_gpu_backend_abi.h"

struct RwDxrDebugCapture {
    Microsoft::WRL::ComPtr<ID3D12Resource> readback;
    D3D12_PLACED_SUBRESOURCE_FOOTPRINT footprint{};
    uint64_t readbackBytes=0; // exact GetCopyableFootprints allocation size
    uint32_t width=0;
    uint32_t height=0;
    bool beautyPipeline=false;
    bool rt1Pipeline=false; // RC83 experimental standalone-only opt-in
    Microsoft::WRL::ComPtr<ID3D12DescriptorHeap> heap;
    Microsoft::WRL::ComPtr<ID3D12RootSignature> root;
    Microsoft::WRL::ComPtr<ID3D12StateObject> state;
    Microsoft::WRL::ComPtr<ID3D12Resource> shaderTable;
    Microsoft::WRL::ComPtr<ID3D12Resource> output;
    // Native 0.7: scene-linear floating-point average stays resident on GPU.
    Microsoft::WRL::ComPtr<ID3D12Resource> hdrAccum;
    Microsoft::WRL::ComPtr<ID3D12QueryHeap> timestampQueries;
    Microsoft::WRL::ComPtr<ID3D12Resource> timestampReadback;
};

// Optional Native Beauty descriptors. The debug entrypoints use nullptr and
// preserve the already accepted first-frame/Diagnostics behavior.
struct RwDxrBeautyBindings {
    ID3D12Resource* surfaceBuffer=nullptr;
    ID3D12Resource* normalBuffer=nullptr;
    ID3D12Resource* studioBuffer=nullptr;
    float lighting[8]{}; // mode, exposure, env, ambient; key, fill, rim, 0
};

// Records dispatch + copy on the SAME command list after TLAS construction.
// Caller executes and waits for the GPU fence before reading the image.
bool rwDxrRecordDebugFrame(ID3D12Device5* device, ID3D12GraphicsCommandList4* commands,
    ID3D12Resource* tlas, const RwGpuRenderFrameRequestV1& request,
    RwDxrDebugCapture& capture, std::string& diagnostic, uint32_t sampleIndex=0,
    const RwDxrBeautyBindings* beauty=nullptr, bool present=true, bool firstInBatch=true, bool gpuAccumulate=false,
    bool copyReadback=true);
bool rwDxrReadDebugFrame(const RwDxrDebugCapture& capture,
    uint8_t* rgba8, uint64_t capacity, std::string& diagnostic);
