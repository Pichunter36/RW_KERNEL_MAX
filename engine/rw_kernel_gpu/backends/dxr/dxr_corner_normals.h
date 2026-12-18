#pragma once
// RW_KERNEL_GPU / GEOM-NORMALS-1. Legacy DXR shading-corner adapter.
// The active shared-device RT Beauty path already consumes the Raster
// autosmooth output. Reuse the SAME provider here: one crease rule,
// identical corner angles, UV-seam welding and hard cap preservation.
// This header stays pure C++17; no D3D, Windows or host dependencies.
#include "../d3d12_raster/rw_raster_autosmooth.h"
#include <array>
#include <cstdint>
#include <vector>

namespace rw_dxr_normals {
using Corner=std::array<float,4>;
inline std::vector<Corner> build(const float* xyz,uint32_t vertexCount,
    const uint32_t* indices,uint32_t indexCount,
    double smoothingDegrees=rw_raster_autosmooth::kWorkingSmoothDegrees){
    const auto mesh=rw_raster_autosmooth::build(
        xyz,vertexCount,indices,indexCount,smoothingDegrees);
    std::vector<Corner> result;
    result.reserve(mesh.vertices.size());
    for(const auto& v:mesh.vertices)
        result.push_back({v.normal[0],v.normal[1],v.normal[2],0.0f});
    return result;
}
}
