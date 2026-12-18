#pragma once
// DLAA-INPUT-1: one semantic subpixel sample, two physical conventions.
// RT: cast ray through pixel center + samplePx.
// Raster: shift projection by -samplePx so the SAME world point rasterizes
// to the same pixel center. The SDK receives samplePx, NEVER projectionPx.
// Portable; no D3D12 or NVIDIA types.
#include <array>
#include <cmath>
namespace rw_raster_rt_dlaa_input {
struct Jitter {
 std::array<float,2> rt_sample_px{},raster_projection_px{},raster_ndc{},sdk_sample_px{};
};
inline Jitter aligned(float sx,float sy,unsigned width,unsigned height) noexcept {
 Jitter v{};
 if(!width||!height||!std::isfinite(sx)||!std::isfinite(sy))return v;
 v.rt_sample_px={sx,sy};v.sdk_sample_px=v.rt_sample_px;
 v.raster_projection_px={-sx,-sy};
 v.raster_ndc={-2.f*sx/float(width),+2.f*sy/float(height)};
 return v;
}
inline bool valid(Jitter j) noexcept {
 return j.rt_sample_px[0]==j.sdk_sample_px[0] &&
  j.rt_sample_px[1]==j.sdk_sample_px[1] &&
  j.rt_sample_px[0]==-j.raster_projection_px[0] &&
  j.rt_sample_px[1]==-j.raster_projection_px[1];
}
} // namespace rw_raster_rt_dlaa_input
