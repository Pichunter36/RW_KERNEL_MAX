#pragma once
#include "dxr_first_frame.h"
#include <array>
#include <map>
#include <string>
#include <vector>

struct RwDxrSurfaceGPU {
    float baseMetal[4];
    float roughCoat[4];
    uint32_t normalStart;
    uint32_t padding[3];
};
static_assert(sizeof(RwDxrSurfaceGPU)==48,"HLSL StructuredBuffer Surface layout mismatch");

// Only the independent DXR module owns these graphics resources. The base
// persistent geometry and BLAS/TLAS lifetime is still handled by scene_build.
struct RwDxrBeautyResources {
    std::vector<std::array<float,4>> triangleNormals;
    std::vector<RwDxrSurfaceGPU> surfaces;
    std::map<uint32_t,size_t> idSlots;
    Microsoft::WRL::ComPtr<ID3D12Resource> normalsGPU;
    Microsoft::WRL::ComPtr<ID3D12Resource> surfacesGPU;
    Microsoft::WRL::ComPtr<ID3D12Resource> studioGPU;
    float lights[8]{};
    uint64_t appearanceRevision=0;
    bool ready=false;
    std::string preparationError;

    bool prepare(const RwGpuSceneBuildRequestV1& scene,std::string& reason);
    bool apply(ID3D12Device5* device,const RwGpuAppearanceRequestV1& request,
               std::string& reason);
    RwDxrBeautyBindings bindings() const;
};
