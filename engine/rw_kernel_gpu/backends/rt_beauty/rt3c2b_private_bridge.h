#pragma once
// RW_KERNEL_GPU RC83-RT3C2B: private NVIDIA NRD D3D12 bridge contract.
// Plugin borrowing only. NEVER include in RW_KERNEL, public raster ABI or editor.
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <d3d12.h>
#include <cstddef>
#include <cstdint>
#include "rw_rt_reconstruction_contract.h"
namespace rw_rt3c2b {
constexpr uint32_t kAbi=0x83c2b00cu; // S20F35 private TEST confidence extension; reject stale bridge DLL
struct ContextDesc {
    uint32_t abi=kAbi,width=0,height=0;
    ID3D12Device* device=nullptr;
    ID3D12CommandQueue* queue=nullptr;
};
struct FrameDesc {
    uint32_t abi=kAbi,width=0,height=0,frameIndex=0,resetHistory=1;
    ID3D12GraphicsCommandList* list=nullptr;
    ID3D12Resource* inputs[5]{}; // diffuse, specular, normal+roughness, viewZ, motion
    // TEST only: separate diffuse/specular confidence. Neutral 1.0 is
    // deliberately NOT a lighting-gradient signal; the next stage supplies it.
    ID3D12Resource* confidenceInputs[2]{};
    uint32_t enableHistoryConfidence=0;
    ID3D12Resource* outputs[2]{}; // denoised diffuse and specular
    ID3D12Resource* validationOutput=nullptr; // S19H private: NRD OUT_VALIDATION when enabled
    uint32_t enableNrdValidation=0; // 0 for FINAL and old QA; 1 for QA80-82
    uint32_t reconstructionBackend=0; // RW GPU only: 0 RELAX, 1 REBLUR; 2 RwSpatial MUST BYPASS DLL
    uint32_t vendorAtrousProbe=0; // S19K PRIVATE: 0 regular; 1..5 weights; 6..8 S19J; 9..13 S19K; 14..18 S19L face-plane A/B; 19..21 S19M bridge A/B
    float worldToView[16]{};
    float viewToClip[16]{};
    float worldToViewPrev[16]{};
    float viewToClipPrev[16]{};
    uint32_t relaxSpatialProbe=0; // 0 SDK defaults; 1..7 RELAX spatial/history probes; 8 camera-only NRD world-zero MV (QA147)
    float cameraJitter[2]{}; // source pixels [-0.5,0.5], current ACCEPTED frame
    float cameraJitterPrev[2]{}; // previous ACCEPTED frame (or current on restart)
};
using Create = int (__cdecl*)(const ContextDesc*,void**,char*,size_t);
using Record = int (__cdecl*)(void*,const FrameDesc*,char*,size_t);
using Destroy = void (__cdecl*)(void*);
}
