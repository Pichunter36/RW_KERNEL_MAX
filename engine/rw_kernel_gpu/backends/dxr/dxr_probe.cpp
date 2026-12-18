// RW_KERNEL_GPU DirectX 12 DXR N1 capability plugin. No RW_KERNEL_MAX dependency.
// Build independently using build_dxr_plugin.bat in an x64 MSVC + Windows SDK shell.
// This is real Windows D3D12 device/feature interrogation, NOT a tracer.
#include "rw_gpu_backend_abi.h"
// Windows headers define min/max macros unless NOMINMAX is set.
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <d3d12.h>
#include <dxgi1_6.h>
#include <wrl/client.h>
#include <algorithm>
#include <cstring>
using Microsoft::WRL::ComPtr;

namespace {
void diagnostic(RwGpuProbeV1* out, const char* message) noexcept {
    std::memset(out->diagnostic_ascii, 0, sizeof(out->diagnostic_ascii));
    if (!message) return;
    const auto len = (std::min)(std::strlen(message), sizeof(out->diagnostic_ascii)-1);
    std::memcpy(out->diagnostic_ascii, message, len);
}
void name(RwGpuProbeV1* out, const wchar_t* source) noexcept {
    std::memset(out->adapter_name_utf16, 0, sizeof(out->adapter_name_utf16));
    if (!source) return;
    for (size_t i=0; i<127 && source[i]; ++i) {
        out->adapter_name_utf16[i] = static_cast<uint16_t>(source[i]);
    }
}
}
RW_GPU_EXPORT uint32_t rw_gpu_backend_abi_version() noexcept {
    return RW_GPU_BACKEND_ABI_VERSION;
}
RW_GPU_EXPORT int32_t rw_gpu_backend_probe_v1(RwGpuProbeV1* out) noexcept {
    if (!out || out->size != sizeof(RwGpuProbeV1)
        || out->abi_version != RW_GPU_BACKEND_ABI_VERSION) return -1;
    RwGpuProbeV1 result{};
    result.size = sizeof(result);
    result.abi_version = RW_GPU_BACKEND_ABI_VERSION;
    diagnostic(&result, "RW_GPU_DXR_DEVICE_UNAVAILABLE");

    ComPtr<IDXGIFactory1> factory;
    HRESULT hr = CreateDXGIFactory1(IID_PPV_ARGS(&factory));
    if (FAILED(hr)) {
        diagnostic(&result, "RW_GPU_DXGI_FACTORY_FAILED");
        *out = result;
        return 0;
    }
    // Pick a hardware DXR-capable adapter by dedicated VRAM. This is a
    // capability query; creation of BLAS/TLAS and DispatchRays is not claimed.
    bool found = false;
    for (UINT i=0;;++i) {
        ComPtr<IDXGIAdapter1> adapter;
        if (factory->EnumAdapters1(i, &adapter)==DXGI_ERROR_NOT_FOUND) break;
        if (!adapter) break;
        DXGI_ADAPTER_DESC1 desc{};
        if (FAILED(adapter->GetDesc1(&desc))) continue;
        if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE) continue;
        ComPtr<ID3D12Device> device;
        if (FAILED(D3D12CreateDevice(adapter.Get(), D3D_FEATURE_LEVEL_12_0,
                                     IID_PPV_ARGS(&device)))) continue;
        D3D12_FEATURE_DATA_D3D12_OPTIONS5 features{};
        if (FAILED(device->CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS5,
                                                &features, sizeof(features)))) continue;
        if (features.RaytracingTier < D3D12_RAYTRACING_TIER_1_0) continue;
        if (found && desc.DedicatedVideoMemory <= result.dedicated_video_memory) continue;
        result.capability_flags = RW_GPU_CAP_DEVICE | RW_GPU_CAP_DXR;
        result.dxr_tier = static_cast<uint32_t>(features.RaytracingTier);
        result.dedicated_video_memory = static_cast<uint64_t>(desc.DedicatedVideoMemory);
        result.adapter_luid_low = static_cast<uint32_t>(desc.AdapterLuid.LowPart);
        result.adapter_luid_high = desc.AdapterLuid.HighPart;
        name(&result, desc.Description);
        diagnostic(&result, "RW_GPU_DXR_CAPABLE_PIPELINE_NOT_YET_IMPLEMENTED");
        found = true;
    }
    if (!found) diagnostic(&result, "RW_GPU_NO_HARDWARE_DXR_ADAPTER");
    *out = result;
    return 0;
}
