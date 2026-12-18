#pragma once

// R8-RC79-HF3: DLAA must receive the SAME opaque viewport background as
// the final Beauty image. A zero HDR clear plus an after-DLAA depth cutout
// replaces NVIDIA's reconstructed object/background silhouette with a hard
// 1x raster mask. These linear values are the inverse of raster_post.hlsl's
// ACES-style curve + sRGB transfer for the display background
// (0.085, 0.105, 0.130). Used only by 1x DLAA input; Spatial MSAA retains
// its zero/mask clear and its independent coverage composite.
namespace rw_raster_nvidia_background {
inline constexpr float kZeroHdr[4] = {0.f, 0.f, 0.f, 0.f};
inline constexpr float kDlaaHdr[4] = {
    0.0165218522f, 0.0203908451f, 0.0255216426f, 0.f
};
inline constexpr const float* clear_hdr(bool dlaa_input) noexcept {
    return dlaa_input ? kDlaaHdr : kZeroHdr;
}
}
