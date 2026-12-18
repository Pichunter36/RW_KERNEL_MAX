#pragma once
// RW_KERNEL_GPU D3D12 raster ONLY. Shared HLSL/C++ numeric contract.
// Camera-local X=screen RIGHT, Y=screen UP, Z=TOWARD CAMERA.
// These are light *directions from the surface*, not world-space positions.
// The +Z direction is cross(viewRight,viewUp) in RH/Z-up world space.
// No WebGL view vectors, authored light nodes, or legacy Lighting positions.
// Three-point product-lighting reference for surface form evaluation:
//  KEY: upper-right FRONT, dominant detailed/specular source;
//  FILL: lower-left FRONT, broad low-energy source, no clearcoat hotspot;
//  RIM: upper-left REAR, silhouette separation only.
#ifndef RW_RASTER_STUDIO_RIG_H
#define RW_RASTER_STUDIO_RIG_H
#define RW_STUDIO_KEY_X  0.78
#define RW_STUDIO_KEY_Y  0.64
#define RW_STUDIO_KEY_Z  1.10
#define RW_STUDIO_FILL_X -0.95
#define RW_STUDIO_FILL_Y -0.45
#define RW_STUDIO_FILL_Z  0.65
#define RW_STUDIO_RIM_X -0.72
#define RW_STUDIO_RIM_Y  0.82
#define RW_STUDIO_RIM_Z -0.95
// RC54-HF1: Studio Key is a finite-area softbox, not an ideal delta light.
// A delta-like GGX peak at artist roughness 0.04 creates single-sample
// almost-white fireflies at metallic silhouette/grazing angles. This lower
// bound is ONLY for the Key's direct light evaluation: material roughness,
// reflective ray directions and the HDRI prefilter stay unchanged.
#define RW_STUDIO_KEY_MIN_ROUGHNESS 0.34
// Fill card: softer than Key, with less direct radiance; still subject to the
// actual artist-controlled Fill slider. Avoid a second small, sharp key spot.
#define RW_STUDIO_FILL_MIN_ROUGHNESS 0.72
#define RW_STUDIO_FILL_ENERGY 0.62
// Rear rim is a moderately broad edge wash rather than a sharp white point.
#define RW_STUDIO_RIM_MIN_ROUGHNESS 0.45
#endif
