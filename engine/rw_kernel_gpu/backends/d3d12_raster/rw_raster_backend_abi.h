#pragma once
// RW_KERNEL_GPU 0.8 / I2: portable POD transport to the D3D12 raster provider.
// This ABI is provider-specific; RW_RENDER_CONTRACTS is the public cross-product wire.
// No RW_KERNEL, RW_KERNEL_MAX, COM, HWND, Tauri or WebGL types are used here.
#include <stdint.h>
#include <stddef.h>
#include "rw_raster_base_color_texture.h"
#include "../shared/rw_regional_material_plan.h"
#include "../../contracts/texture/rw_artifact_ffi_v1.h"
#include "../../contracts/texture/rw_typed_preview_v1.h"
#include "../../contracts/texture/rw_compiled_material_packet_v1.h"

#define RW_RASTER_ABI_V1 0x00080001u
#define RW_RASTER_MODE_SOLID 1u
#define RW_RASTER_MODE_TRIANGLE_WIRE 2u
#define RW_RASTER_MODE_DEPTH 3u
// II3-A: two native raster passes, opaque solid depth then visible triangle wire.
#define RW_RASTER_MODE_SOLID_TRIANGLE_WIRE 4u
// II3-B1: feature strokes are submitted in the EXISTING GPU overlay pass.
#define RW_RASTER_MODE_SOLID_CREASE_EDGES 5u
#define RW_RASTER_MODE_HIDDEN_LINE 6u
// II3-B2C: independent native working modes. Beauty belongs to II4.
#define RW_RASTER_MODE_XRAY 7u
#define RW_RASTER_MODE_GHOST 8u
#define RW_RASTER_MODE_CLAY 9u
// II4-M1: separate native Beauty draw path; legacy V1 draw remains unchanged.
// II4-VS1: additive material-aware Solid family (1/4/5) reuses Beauty PBR data.
// Technical modes never receive these inputs; no GPU work for disabled effects.
#define RW_RASTER_MODE_BEAUTY 10u
// RT5-A does not add a public Raster mode. DComp semantic mode 11 is
// normalized to this mode 10 before calling Raster V1.
#define RW_RASTER_CAP_SOLID 1u
#define RW_RASTER_CAP_TRIANGLE_WIRE 2u
#define RW_RASTER_CAP_DEPTH 4u
#define RW_RASTER_CAP_NATIVE_STROKE_OVERLAY 8u
#define RW_RASTER_CAP_NATIVE_GIZMO 16u
#define RW_RASTER_CAP_SOLID_TRIANGLE_WIRE 32u
#define RW_RASTER_CAP_CREASE_EDGES 64u
#define RW_RASTER_CAP_HIDDEN_LINE 128u
#define RW_RASTER_CAP_TRANSPARENT 256u
#define RW_RASTER_CAP_CLAY 512u
#define RW_RASTER_CAP_BEAUTY_STUDIO 1024u
// VS3-A: additive per-session, per-mode settings. Bitmask: AA=1, SSAO=2,
// directional screen-space CONTACT shadow=4. Not cast shadow mapping.
#define RW_RASTER_EFFECT_FXAA 1u // ABI V1 flag name kept; implementation is hardware MSAA 4x
#define RW_RASTER_EFFECT_SSAO 2u
#define RW_RASTER_EFFECT_CONTACT_SHADOW 4u
#define RW_RASTER_EFFECT_NVIDIA_DLAA 8u // Beauty native 1x
#define RW_RASTER_EFFECT_NVIDIA_DLSS_SR 16u // RC81: Beauty Quality; low-res HDR -> native HDR
#define RW_RASTER_BEAUTY_ABI_V1 0x00080410u
#define RW_RASTER_BEAUTY_RT6_V2 0x00080611u
#define RW_RASTER_BEAUTY_RT6_V3 0x00080612u
#define RW_RASTER_BEAUTY_RT6_V4 0x00080613u
#define RW_RASTER_BEAUTY_RT6_V5 0x00080614u
#define RW_RASTER_BEAUTY_RT6_V6 0x00080615u
#define RW_RASTER_BEAUTY_RT6_V7 0x00080616u
#define RW_RASTER_BEAUTY_RT6_V8 0x00080617u
#define RW_RASTER_BEAUTY_RT6_V10 0x00080619u
#define RW_RASTER_BEAUTY_RT6_V11 0x0008061Au
#define RW_RASTER_BEAUTY_RT6_V12 0x0008061Bu
#define RW_RASTER_BEAUTY_RT6_V13 0x0008061Cu
#define RW_RASTER_BEAUTY_RT6_V9 0x00080618u

struct RwRasterMeshV1 {
    const float* positions_xyz;
    uint32_t vertex_count;
    const uint32_t* indices;
    uint32_t index_count;
};
struct RwRasterInstanceV1 {
    uint32_t mesh_index;
    float model_column_major[16];
    float base_rgba[4];
};
// Viewer-only, per-instance material values in LINEAR RGB; no RW_SURFACE identity.
struct RwRasterBeautyMaterialV1 {
    float base_color_linear[3];
    float metallic;
    float roughness;
    float clearcoat;
    float opacity;
    float reserved; // zero for ordinary raster; FINAL / marked RAW107 emission scale, validated and isolated by managed snapshot
};
// D25: explicit isolated regional raster diagnostic. Uniform entry rejects maps;
// compiled entry reuses this owner table. GAS, RT and FINAL remain excluded.
// Existing production material packet and scene ABI unchanged.
#define RW_RASTER_REGIONAL_UNIFORM_ABI_V1 0x00080901u
struct RwRasterRegionalUniformV1 {
    uint32_t size,abi_version,instance_count,span_count,owner_count,reserved;
    const rw_regional_material_plan::InstanceRow* instances;
    const rw_regional_material_plan::Span* spans;
    const RwRasterBeautyMaterialV1* owners;
};
static_assert(sizeof(RwRasterRegionalUniformV1)==48,"regional diagnostic x64 ABI");
// The array exactly matches draw.instances order for one synchronous call.
// environment approximates diffuse ambient light; this M1 slice does NOT promise
// HDRI maps, cast shadows, indirect GI, transmission or a physical light ABI.
struct RwRasterBeautyRequestV1 {
    uint32_t size;
    uint32_t abi_version;
    uint32_t material_count;
    uint32_t lighting_mode; // 0=world HDRI, 1=camera-locked Studio, 2=Studio + HDRI
    const RwRasterBeautyMaterialV1* materials;
    float camera_position_xyz[3]; // world millimetres, independent of projection
    float exposure;
    float ambient;
    float environment;
    float key;
    float fill;
    float rim;
};
// RT6-1B: additive extension, V1's exact 64-byte prefix is unchanged.
// Scales are dimensionless; one scale multiplies BOTH half-width and half-height
// of a particular finite area emitter. 1.0 reproduces the accepted RT6-1A rig.
// Valid only for Beauty Progressive; all older callers continue using V1.
struct RwRasterBeautyRequestRt6V2 {
    RwRasterBeautyRequestV1 base;
    float key_size,fill_size,rim_size,reserved;
};
// RT6-1B2: additive provider-local orientation extension, still V1/V2 prefix compatible.
struct RwRasterBeautyRequestRt6V3 {
    RwRasterBeautyRequestV1 base;
    float key_size,fill_size,rim_size,reserved;
    float studio_rig_azimuth_deg;
    uint32_t studio_rig_mode; // 0 CAMERA_FOLLOW, 1 WORLD_LOCKED
};
// LIGHT-2A: additive RT-only studio light shape + color, never mutate V1–V3.
struct RwRasterStudioLightDetailV1 {
    float color_linear[3]; // RGB linear, already converted from picker sRGB
    float width_scale,height_scale; // per-emitter independent multipliers
};
struct RwRasterBeautyRequestRt6V4 {
    RwRasterBeautyRequestV1 base;
    float key_size,fill_size,rim_size,reserved;
    float studio_rig_azimuth_deg;
    uint32_t studio_rig_mode;
    RwRasterStudioLightDetailV1 lights[3];
};
// LIGHT-2B: offset is in multiples of scene bounds radius in the local rig
// (X=rig right, Y=rig up, Z=toward camera/front). Euler XYZ in local
// emitter coordinates. These are temporary Studio, NOT Scene Light transforms.
struct RwRasterStudioLightPoseV1 {
    float offset_r[3];
    float rotation_deg_xyz[3];
};
// V4 has four trailing alignment bytes; keep its exact 152-byte prefix.
struct RwRasterBeautyRequestRt6V5 {
    RwRasterBeautyRequestV1 base;
    float key_size,fill_size,rim_size,reserved;
    float studio_rig_azimuth_deg;
    uint32_t studio_rig_mode;
    RwRasterStudioLightDetailV1 lights[3];
    uint32_t v4_padding;
    RwRasterStudioLightPoseV1 poses[3];
};
// LIGHT-3: each studio user emitter is a typed, validated 64-byte POD.
// 0..253 additional rectangles; session owns the array after set_scene.
// UUID/name remain in Lighting Document, never sent as GPU metadata.
struct RwRasterStudioUserLightV1 {
    float offset_intensity[4]; // rig-local offsetR XYZ, intensity
    float color_width[4]; // linear RGB, independent width multiplier
    float height_reserved[4]; // height multiplier, reserved zeros
    float rotation_enabled[4]; // reserved XYZ degrees, enabled (0 or 1)
};
struct RwRasterBeautyRequestRt6V6 {
    RwRasterBeautyRequestV1 base;
    float key_size,fill_size,rim_size,reserved;
    float studio_rig_azimuth_deg;
    uint32_t studio_rig_mode;
    RwRasterStudioLightDetailV1 lights[3];
    uint32_t v4_padding;
    RwRasterStudioLightPoseV1 poses[3];
    const RwRasterStudioUserLightV1* user_lights;
    uint32_t user_light_count;
    uint32_t v6_reserved;
};
// RT6-2A: render-session quality policy, independent of project Appearance.
// V6's complete 240-byte prefix (including owned user-light array pointer) is retained.
struct RwRasterBeautyRequestRt6V7 {
    RwRasterBeautyRequestV1 base;
    float key_size,fill_size,rim_size,reserved;
    float studio_rig_azimuth_deg;
    uint32_t studio_rig_mode;
    RwRasterStudioLightDetailV1 lights[3];
    uint32_t v4_padding;
    RwRasterStudioLightPoseV1 poses[3];
    const RwRasterStudioUserLightV1* user_lights;
    uint32_t user_light_count;
    uint32_t v6_reserved;
    uint32_t quality_preset; // 0 FAST, 1 PREVIEW, 2 BALANCED, 3 HIGH, 4 ULTRA
    uint32_t target_spp;    // 16, 32, 128, 512, 2048 respectively
};
// RT6-2B1: real secondary path-segment depth. V7 248-byte prefix is preserved.
// 1..3 permitted; the compiled DXR state object is configured for >=4 levels.
struct RwRasterBeautyRequestRt6V8 {
    RwRasterBeautyRequestRt6V7 v7;
    uint32_t max_indirect_depth; // 1..5 recursive indirect segments; primary is depth 0 (S20E-LINEAR)
    uint32_t reserved_v8; // always zero
};
// RT6-2B2: 264-byte additive V9, exact V8 prefix, no shader/public scene ABI changes.
struct RwRasterBeautyRequestRt6V9 {
    RwRasterBeautyRequestRt6V8 v8;
    uint32_t render_scale_percent; // 50, 75, 100; applies only to DXR/NRD
    uint32_t reserved_v9; // zero
};
// RT6-2C1: additive session-only Custom SPP; V9 prefix and earlier ABIs intact.
struct RwRasterBeautyRequestRt6V10 {
    RwRasterBeautyRequestRt6V9 v9;
    uint32_t custom_target_spp; // zero for standard, 16..2048 step 16 for CUSTOM
    uint32_t reserved_v10; // must be zero
};
// RT6-2C2A diagnostic output selector, strictly viewport-only. V10 is unchanged.
// 0 FINAL; 1 RAW FINAL; 2 RAW SPEC; 3 NRD SPEC; 4 NORMAL; 5 SPEC HIT DIST;
// 6 NRD SPEC without specHitT; 7 without temporal history; 8 no spec prepass; 9 tight spatial RELAX.
struct RwRasterBeautyRequestRt6V11 {
    RwRasterBeautyRequestRt6V10 v10;
    uint32_t diagnostic_view; // 0..101 (S19K; viewport-only diagnostic enum; V11 ABI unchanged at 280 bytes)
    uint32_t reserved_v11; // zero
};
// GEOM-SMOOTH-1: independent viewport-only shading angle; keeps V11
// prefix bit-for-bit and does not modify authored mesh topology/materials.
struct RwRasterBeautyRequestRt6V12 {
    RwRasterBeautyRequestRt6V11 v11;
    float smooth_angle_degrees; // 1..89; default 25
    uint32_t reserved_v12; // managed scene transport flags: 1 authored emission in material.reserved (FINAL / RAW107); 2 authored coat for FINAL (progressive snapshot only)
};
// S173: separate scene-linear emission color. enabled=0 inherits evaluated Base Color.
struct RwRasterEmissionColorV1 { float rgb[3]; uint32_t enabled; };
// Managed opaque regional lane. Owner-indexed emission extends the V1
// diagnostic prefix, never reinterprets instance-indexed Beauty sidecars.
#define RW_RASTER_REGIONAL_ABI_V2 0x00080902u
struct RwRasterRegionalV2 {
    RwRasterRegionalUniformV1 base;
    const RwRasterEmissionColorV1* emission_colors; // exactly base.owner_count
};
static_assert(sizeof(RwRasterRegionalV2)==56,"regional scene x64 ABI");
// S117: optional exact S116 Uniform rows, one per owner. The V2 prefix is
// retained; this V3 extension is accepted only by the explicit RAW optical route.
#define RW_RASTER_REGIONAL_ABI_V3 0x00080903u
struct RwPbrUniformRowV1 { uint32_t header[4]; float values[41][4]; };
static_assert(sizeof(RwPbrUniformRowV1)==672,"RW_PBR Uniform ABI");
struct RwRasterRegionalV3 { RwRasterRegionalV2 v2; const RwPbrUniformRowV1* optics; };
static_assert(sizeof(RwRasterRegionalV3)==64,"regional optical x64 ABI");
inline const RwPbrUniformRowV1* rw_raster_regional_optics(const RwRasterRegionalV2* r) noexcept {
    return r&&r->base.size==sizeof(RwRasterRegionalV3)&&r->base.abi_version==RW_RASTER_REGIONAL_ABI_V3?reinterpret_cast<const RwRasterRegionalV3*>(r)->optics:nullptr;
}
inline const RwRasterRegionalV2* rw_raster_regional_v2(const RwRasterRegionalUniformV1* r) noexcept {
    return r&&((r->size==sizeof(RwRasterRegionalV2)&&r->abi_version==RW_RASTER_REGIONAL_ABI_V2)||
        (r->size==sizeof(RwRasterRegionalV3)&&r->abi_version==RW_RASTER_REGIONAL_ABI_V3))?reinterpret_cast<const RwRasterRegionalV2*>(r):nullptr;
}

struct RwRasterBeautyRequestRt6V13 {
    RwRasterBeautyRequestRt6V12 v12;
    const RwRasterEmissionColorV1* emission_colors;
    uint32_t emission_color_count;
    uint32_t reserved_v13;
};
#ifdef __cplusplus
inline const RwRasterBeautyRequestRt6V13* rw_raster_beauty_rt6_v13(const RwRasterBeautyRequestV1* b){
 return b&&b->abi_version==RW_RASTER_BEAUTY_RT6_V13&&b->size==sizeof(RwRasterBeautyRequestRt6V13)?
    reinterpret_cast<const RwRasterBeautyRequestRt6V13*>(b):nullptr;
}
inline bool rw_raster_beauty_header_compatible(const RwRasterBeautyRequestV1* b) {
    return b&&((b->abi_version==RW_RASTER_BEAUTY_ABI_V1&&b->size==sizeof(RwRasterBeautyRequestV1))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V2&&b->size==sizeof(RwRasterBeautyRequestRt6V2))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V3&&b->size==sizeof(RwRasterBeautyRequestRt6V3))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V4&&b->size==sizeof(RwRasterBeautyRequestRt6V4))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V5&&b->size==sizeof(RwRasterBeautyRequestRt6V5))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V6&&b->size==sizeof(RwRasterBeautyRequestRt6V6))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V7&&b->size==sizeof(RwRasterBeautyRequestRt6V7))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V8&&b->size==sizeof(RwRasterBeautyRequestRt6V8))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V9&&b->size==sizeof(RwRasterBeautyRequestRt6V9))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V10&&b->size==sizeof(RwRasterBeautyRequestRt6V10))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V11&&b->size==sizeof(RwRasterBeautyRequestRt6V11))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V12&&b->size==sizeof(RwRasterBeautyRequestRt6V12))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V13&&b->size==sizeof(RwRasterBeautyRequestRt6V13)));
}
inline const RwRasterBeautyRequestRt6V2* rw_raster_beauty_rt6(const RwRasterBeautyRequestV1* b) {
    return b&&((b->abi_version==RW_RASTER_BEAUTY_RT6_V2&&
        b->size==sizeof(RwRasterBeautyRequestRt6V2))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V3&&b->size==sizeof(RwRasterBeautyRequestRt6V3))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V4&&b->size==sizeof(RwRasterBeautyRequestRt6V4))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V5&&b->size==sizeof(RwRasterBeautyRequestRt6V5))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V6&&b->size==sizeof(RwRasterBeautyRequestRt6V6))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V7&&b->size==sizeof(RwRasterBeautyRequestRt6V7))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V8&&b->size==sizeof(RwRasterBeautyRequestRt6V8))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V9&&b->size==sizeof(RwRasterBeautyRequestRt6V9))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V10&&b->size==sizeof(RwRasterBeautyRequestRt6V10))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V11&&b->size==sizeof(RwRasterBeautyRequestRt6V11))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V12&&b->size==sizeof(RwRasterBeautyRequestRt6V12))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V13&&b->size==sizeof(RwRasterBeautyRequestRt6V13)))?
        reinterpret_cast<const RwRasterBeautyRequestRt6V2*>(b):nullptr;
}
inline const RwRasterBeautyRequestRt6V3* rw_raster_beauty_rt6_v3(const RwRasterBeautyRequestV1* b){
    return b&&((b->abi_version==RW_RASTER_BEAUTY_RT6_V3&&b->size==sizeof(RwRasterBeautyRequestRt6V3))||
       (b->abi_version==RW_RASTER_BEAUTY_RT6_V4&&b->size==sizeof(RwRasterBeautyRequestRt6V4))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V5&&b->size==sizeof(RwRasterBeautyRequestRt6V5))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V6&&b->size==sizeof(RwRasterBeautyRequestRt6V6))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V7&&b->size==sizeof(RwRasterBeautyRequestRt6V7))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V8&&b->size==sizeof(RwRasterBeautyRequestRt6V8))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V9&&b->size==sizeof(RwRasterBeautyRequestRt6V9))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V10&&b->size==sizeof(RwRasterBeautyRequestRt6V10))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V11&&b->size==sizeof(RwRasterBeautyRequestRt6V11))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V12&&b->size==sizeof(RwRasterBeautyRequestRt6V12))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V13&&b->size==sizeof(RwRasterBeautyRequestRt6V13)))?
        reinterpret_cast<const RwRasterBeautyRequestRt6V3*>(b):nullptr;
}
inline const RwRasterBeautyRequestRt6V4* rw_raster_beauty_rt6_v4(const RwRasterBeautyRequestV1* b){
 return b&&((b->abi_version==RW_RASTER_BEAUTY_RT6_V4&&b->size==sizeof(RwRasterBeautyRequestRt6V4))||
  (b->abi_version==RW_RASTER_BEAUTY_RT6_V5&&b->size==sizeof(RwRasterBeautyRequestRt6V5))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V6&&b->size==sizeof(RwRasterBeautyRequestRt6V6))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V7&&b->size==sizeof(RwRasterBeautyRequestRt6V7))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V8&&b->size==sizeof(RwRasterBeautyRequestRt6V8))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V9&&b->size==sizeof(RwRasterBeautyRequestRt6V9))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V10&&b->size==sizeof(RwRasterBeautyRequestRt6V10))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V11&&b->size==sizeof(RwRasterBeautyRequestRt6V11))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V12&&b->size==sizeof(RwRasterBeautyRequestRt6V12))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V13&&b->size==sizeof(RwRasterBeautyRequestRt6V13)))?
    reinterpret_cast<const RwRasterBeautyRequestRt6V4*>(b):nullptr;
}
inline const RwRasterBeautyRequestRt6V5* rw_raster_beauty_rt6_v5(const RwRasterBeautyRequestV1* b){
 return b&&((b->abi_version==RW_RASTER_BEAUTY_RT6_V5&&b->size==sizeof(RwRasterBeautyRequestRt6V5))||
    (b->abi_version==RW_RASTER_BEAUTY_RT6_V6&&b->size==sizeof(RwRasterBeautyRequestRt6V6))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V7&&b->size==sizeof(RwRasterBeautyRequestRt6V7))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V8&&b->size==sizeof(RwRasterBeautyRequestRt6V8))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V9&&b->size==sizeof(RwRasterBeautyRequestRt6V9))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V10&&b->size==sizeof(RwRasterBeautyRequestRt6V10))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V11&&b->size==sizeof(RwRasterBeautyRequestRt6V11))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V12&&b->size==sizeof(RwRasterBeautyRequestRt6V12))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V13&&b->size==sizeof(RwRasterBeautyRequestRt6V13)))?
    reinterpret_cast<const RwRasterBeautyRequestRt6V5*>(b):nullptr;
}
inline const RwRasterBeautyRequestRt6V6* rw_raster_beauty_rt6_v6(const RwRasterBeautyRequestV1* b){
 return b&&((b->abi_version==RW_RASTER_BEAUTY_RT6_V6&&b->size==sizeof(RwRasterBeautyRequestRt6V6))||
             (b->abi_version==RW_RASTER_BEAUTY_RT6_V7&&b->size==sizeof(RwRasterBeautyRequestRt6V7))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V8&&b->size==sizeof(RwRasterBeautyRequestRt6V8))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V9&&b->size==sizeof(RwRasterBeautyRequestRt6V9))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V10&&b->size==sizeof(RwRasterBeautyRequestRt6V10))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V11&&b->size==sizeof(RwRasterBeautyRequestRt6V11))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V12&&b->size==sizeof(RwRasterBeautyRequestRt6V12))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V13&&b->size==sizeof(RwRasterBeautyRequestRt6V13)))?
    reinterpret_cast<const RwRasterBeautyRequestRt6V6*>(b):nullptr;
}
inline const RwRasterBeautyRequestRt6V8* rw_raster_beauty_rt6_v8(const RwRasterBeautyRequestV1* b){
 return b&&((b->abi_version==RW_RASTER_BEAUTY_RT6_V8&&b->size==sizeof(RwRasterBeautyRequestRt6V8))||
   (b->abi_version==RW_RASTER_BEAUTY_RT6_V9&&b->size==sizeof(RwRasterBeautyRequestRt6V9))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V10&&b->size==sizeof(RwRasterBeautyRequestRt6V10))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V11&&b->size==sizeof(RwRasterBeautyRequestRt6V11))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V12&&b->size==sizeof(RwRasterBeautyRequestRt6V12))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V13&&b->size==sizeof(RwRasterBeautyRequestRt6V13)))?
    reinterpret_cast<const RwRasterBeautyRequestRt6V8*>(b):nullptr;
}
inline const RwRasterBeautyRequestRt6V9* rw_raster_beauty_rt6_v9(const RwRasterBeautyRequestV1* b){
 return b&&((b->abi_version==RW_RASTER_BEAUTY_RT6_V9&&b->size==sizeof(RwRasterBeautyRequestRt6V9))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V10&&b->size==sizeof(RwRasterBeautyRequestRt6V10))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V11&&b->size==sizeof(RwRasterBeautyRequestRt6V11))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V12&&b->size==sizeof(RwRasterBeautyRequestRt6V12))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V13&&b->size==sizeof(RwRasterBeautyRequestRt6V13)))?
  reinterpret_cast<const RwRasterBeautyRequestRt6V9*>(b):nullptr;
}
inline const RwRasterBeautyRequestRt6V12* rw_raster_beauty_rt6_v12(const RwRasterBeautyRequestV1* b){
 return b&&((b->abi_version==RW_RASTER_BEAUTY_RT6_V12&&b->size==sizeof(RwRasterBeautyRequestRt6V12))||rw_raster_beauty_rt6_v13(b))?
    reinterpret_cast<const RwRasterBeautyRequestRt6V12*>(b):nullptr;
}
inline const RwRasterBeautyRequestRt6V11* rw_raster_beauty_rt6_v11(const RwRasterBeautyRequestV1* b){
 return b&&((b->abi_version==RW_RASTER_BEAUTY_RT6_V11&&b->size==sizeof(RwRasterBeautyRequestRt6V11))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V12&&b->size==sizeof(RwRasterBeautyRequestRt6V12))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V13&&b->size==sizeof(RwRasterBeautyRequestRt6V13)))?
  reinterpret_cast<const RwRasterBeautyRequestRt6V11*>(b):nullptr;
}
inline const RwRasterBeautyRequestRt6V10* rw_raster_beauty_rt6_v10(const RwRasterBeautyRequestV1* b){
 return b&&((b->abi_version==RW_RASTER_BEAUTY_RT6_V10&&b->size==sizeof(RwRasterBeautyRequestRt6V10))||
     (b->abi_version==RW_RASTER_BEAUTY_RT6_V11&&b->size==sizeof(RwRasterBeautyRequestRt6V11))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V12&&b->size==sizeof(RwRasterBeautyRequestRt6V12))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V13&&b->size==sizeof(RwRasterBeautyRequestRt6V13)))?
  reinterpret_cast<const RwRasterBeautyRequestRt6V10*>(b):nullptr;
}
inline const RwRasterBeautyRequestRt6V7* rw_raster_beauty_rt6_v7(const RwRasterBeautyRequestV1* b){
 return b&&((b->abi_version==RW_RASTER_BEAUTY_RT6_V7&&b->size==sizeof(RwRasterBeautyRequestRt6V7))||
    (b->abi_version==RW_RASTER_BEAUTY_RT6_V8&&b->size==sizeof(RwRasterBeautyRequestRt6V8))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V9&&b->size==sizeof(RwRasterBeautyRequestRt6V9))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V10&&b->size==sizeof(RwRasterBeautyRequestRt6V10))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V11&&b->size==sizeof(RwRasterBeautyRequestRt6V11))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V12&&b->size==sizeof(RwRasterBeautyRequestRt6V12))||
        (b->abi_version==RW_RASTER_BEAUTY_RT6_V13&&b->size==sizeof(RwRasterBeautyRequestRt6V13)))?
    reinterpret_cast<const RwRasterBeautyRequestRt6V7*>(b):nullptr;
}
#endif
struct RwRasterDrawRequestV1 {
    uint32_t size;
    uint32_t abi_version;
    uint32_t width;
    uint32_t height;
    uint32_t mode;
    uint32_t mesh_count;
    uint32_t instance_count;
    const RwRasterMeshV1* meshes;
    const RwRasterInstanceV1* instances;
    float view_projection_column_major[16];
    uint64_t scene_revision;
};
// VS4-AA1B/B: additive, renderer-provider-local temporal metadata. Values are
// validated and copied synchronously; neither object strings nor source Document
// objects cross this boundary. V1 draw ABI and existing shader bytecode unchanged.
// Pixel velocity, jitter and GPU history are not enabled by this transport.
#define RW_RASTER_TEMPORAL_ABI_V1 0x00080570u
#define RW_RASTER_TEMPORAL_FLAG_RESET 1u
struct RwRasterTemporalInstanceV1 {
    uint64_t instance_uid_hash;
    uint64_t mesh_uid_hash;
    float current_model_column_major[16];
    float previous_model_column_major[16];
    uint32_t history_valid;
    uint32_t reserved;
};
struct RwRasterTemporalFrameV1 {
    uint32_t size,abi_version,flags,instance_count;
    uint32_t width,height,mode,reserved;
    uint64_t scene_revision,viewport_epoch,host_sequence;
    uint64_t camera_epoch,projection_epoch,scene_epoch;
    float previous_view_column_major[16];
    float previous_projection_column_major[16];
    const RwRasterTemporalInstanceV1* instances;
};
#if defined(__cplusplus)
static_assert(sizeof(RwRasterTemporalInstanceV1)==152,"VS4 temporal instance ABI");
static_assert(sizeof(RwRasterTemporalFrameV1)==216,"VS4 temporal frame ABI");
#endif
// R8-RC72 / AA2-S1B-CAMERA: additive exact host camera snapshot.
// Column-major, RH/Z-up, D3D [0,1] clip, all matrices UNJITTERED.
// The GPU records its own actual jitter; the host must not guess it.
// This transport is tied to exactly one draw (scene, extent, VP) and never
// changes V1 draw, temporal, presentation or published resource contracts.
#define RW_RASTER_DLAA_CAMERA_ABI_V1 0x00080672u
#define RW_RASTER_DLAA_CAMERA_RESET 1u
struct RwRasterDlaaCameraV1 {
    uint32_t size,abi_version,flags,reserved;
    uint64_t scene_revision,viewport_epoch,host_sequence;
    float view_column_major[16],projection_column_major[16];
    float previous_view_column_major[16],previous_projection_column_major[16];
};
#if defined(__cplusplus)
static_assert(sizeof(RwRasterDlaaCameraV1)==296,"DLAA camera ABI");
#endif
// AA2-S0 additive SDK handshake ABI; does not change V1 raster/draw PODs.
#define RW_RASTER_NVIDIA_STATUS_ABI_V1 0x00080670u
struct RwRasterNvidiaStatusV1 {
    uint32_t size,abi_version;
    uint32_t sdk_compiled,requested,dll_loaded,initialized;
    uint32_t device_bound,dlss_supported,dlss_evaluated;
    int32_t sdk_result;
    char diagnostic[128];
};
struct RwRasterProbeV1 {
    uint32_t size;
    uint32_t abi_version;
    uint32_t capabilities;
    uint32_t hardware_available;
    char diagnostic[128];
};
struct RwRasterSessionInfoV1 {
    uint32_t size;
    uint32_t abi_version;
    uint64_t session;
    int32_t status;
    uint32_t capabilities;
    char diagnostic[128];
};
struct RwRasterDrawInfoV1 {
    uint32_t size;
    uint32_t abi_version;
    int32_t status;
    uint32_t width;
    uint32_t height;
    uint32_t mode;
    uint32_t draw_calls;
    uint32_t triangles;
    uint64_t completed_fence;
    char diagnostic[128];
};
// VS3-C2B0 / Unified Native D3D12: RTAS is an opt-in module owned by
// the existing raster session. No standalone DXR device, queue, frame or DComp.
// This separate ABI does not alter any V1 POD or activate ray reflections yet.
#define RW_RASTER_UNIFIED_RT_ABI_V1 0x00080480u
struct RwRasterUnifiedRtInfoV1 {
    uint32_t size;
    uint32_t abi_version;
    int32_t status;       // 0=DXR capable or prepared; 1=unsupported; negative=error
    uint32_t dxr_tier;   // native D3D12_RAYTRACING_TIER_* value, 0 if unavailable
    uint32_t same_device_queue;
    uint32_t prepared_blas_count;
    uint32_t prepared_instance_count;
    uint32_t reserved;
    int64_t adapter_luid;
    uint64_t completed_fence;
    uint64_t scene_revision;
    uint64_t allocated_bytes;
    char diagnostic[128];
};
// VS3-C2B1B: additive telemetry, unchanged V1 scene and RayQuery layouts.
#define RW_RASTER_UNIFIED_RT_CACHE_ABI_V1 0x00080500u
struct RwRasterUnifiedRtCacheStatsV1 {
    uint32_t size;
    uint32_t abi_version;
    int32_t status;
    uint32_t blas_built;
    uint32_t blas_reused;
    uint32_t tlas_action; // 0=no-op, 1=full build, 2=transform-only refit
    uint64_t scene_revision;
    uint64_t completed_fence;
    uint64_t resident_gpu_bytes;
    char diagnostic[128];
};
// VS3-C2B1: explicit hardware RayQuery proof. Ray input is WORLD space.
// Readback is limited to this 16-byte diagnostic; no main viewport readback.
// A hit is geometry anywhere in the TLAS, including fully offscreen objects.
#define RW_RASTER_UNIFIED_RAY_ABI_V1 0x00080490u
struct RwRasterUnifiedRayRequestV1 {
    uint32_t size;
    uint32_t abi_version;
    float origin_xyz[3];
    float t_min;
    float direction_xyz[3];
    float t_max;
    uint64_t scene_revision;
    uint64_t reserved;
};
struct RwRasterUnifiedRayResultV1 {
    uint32_t size;
    uint32_t abi_version;
    int32_t status;  // 0=ran; 1=unsupported tier; negative=failure
    uint32_t hit;   // 1=triangle hit; 0=miss
    uint32_t instance_id; // zero-based, UINT32_MAX on miss
    uint32_t primitive_id;
    float distance;
    uint32_t reserved;
    uint64_t scene_revision;
    uint64_t completed_fence;
    char diagnostic[128];
};
// I3: a frame lease pins an immutable, shared D3D12 texture until release.
// Handles are valid only inside the exporting process and are OWNED by the lease;
// consumers must OpenSharedHandle, never CloseHandle the producer's handles.
// Scene/viewport epochs disambiguate cancelled and stale frames.
#define RW_RASTER_GRID_ABI_V1 0x00080301u
struct RwRasterGridRequestV1 {
    uint32_t size;
    uint32_t abi_version;
    float plane_z;
    float minor_step;
    uint32_t major_every;
    float opacity;
    float line_width_px;
    uint32_t reserved;
    float view_projection_column_major[16];
};
struct RwRasterFrameLeaseV1 {
    uint32_t size;
    uint32_t abi_version;
    int32_t status;
    uint32_t width;
    uint32_t height;
    uint32_t dxgi_format;
    uint32_t reserved;
    uint64_t lease_id;
    uint64_t texture_handle; // Win32 HANDLE as fixed-width integral, same process
    uint64_t fence_handle;   // Win32 HANDLE as fixed-width integral, same process
    uint64_t completed_fence;
    uint64_t frame_sequence;
    uint64_t scene_revision;
    int64_t adapter_luid;
    char diagnostic[128];
};
// I4: native GPU-stroke ABI. These IDs are opaque semantic identifiers supplied
// by any client. Triangulation indices MUST NOT be used as stable edge IDs.
// World and screen-anchored strokes share one physical viewport and camera.
#define RW_RASTER_OVERLAY_ABI_V1 0x00080401u
#define RW_OVERLAY_KIND_TOPOLOGY 1u
#define RW_OVERLAY_KIND_BOUNDS   2u
#define RW_OVERLAY_KIND_GIZMO    3u
#define RW_OVERLAY_KIND_GUIDE    4u
#define RW_OVERLAY_ALWAYS_VISIBLE 1u
#define RW_OVERLAY_PICKABLE       2u
#define RW_OVERLAY_DASHED         4u
#define RW_OVERLAY_SCREEN_ANCHORED 8u
struct RwRasterOverlayStrokeV1 {
    uint64_t semantic_id;
    float start_xyz[3]; // world endpoint, or projected anchor in SCREEN_ANCHORED
    float end_xyz[3];   // world endpoint, or ignored in SCREEN_ANCHORED
    float rgba[4];
    float width_px; // physical pixels, not CSS pixels
    uint32_t kind;
    uint32_t flags;
    float start_px[2]; // physical-pixel offset from anchor for SCREEN_ANCHORED
    float end_px[2];   // physical-pixel offset from anchor for SCREEN_ANCHORED
    uint32_t reserved;
};
struct RwRasterOverlayRequestV1 {
    uint32_t size;
    uint32_t abi_version;
    uint32_t stroke_count;
    uint32_t reserved;
    const RwRasterOverlayStrokeV1* strokes;
    float view_projection_column_major[16];
    uint64_t scene_revision;
    uint64_t overlay_revision;
};
struct RwRasterOverlayHitRequestV1 {
    uint32_t size;
    uint32_t abi_version;
    float x_px;
    float y_px;
    float tolerance_px;
    uint32_t reserved;
    uint64_t overlay_revision;
};
struct RwRasterOverlayHitResultV1 {
    uint32_t size;
    uint32_t abi_version;
    int32_t status; // 0=hit, 1=no hit, negative=error/stale
    uint32_t kind;
    uint64_t semantic_id;
    float distance_px;
    uint32_t reserved;
    uint64_t overlay_revision;
};
#if defined(__cplusplus)
static_assert(sizeof(RwRasterOverlayStrokeV1)==80,"overlay stroke ABI");
static_assert(sizeof(RwRasterOverlayRequestV1)==104,"overlay request ABI");
static_assert(sizeof(RwRasterOverlayHitRequestV1)==32,"overlay hit request ABI");
static_assert(sizeof(RwRasterOverlayHitResultV1)==40,"overlay hit result ABI");
static_assert(sizeof(RwRasterUnifiedRtInfoV1)==192,"unified rt info ABI");
static_assert(sizeof(RwRasterUnifiedRtCacheStatsV1)==176,"unified rt cache statistics ABI");
static_assert(sizeof(RwRasterUnifiedRayRequestV1)==56,"unified ray request ABI");
static_assert(sizeof(RwRasterUnifiedRayResultV1)==176,"unified ray result ABI");
static_assert(sizeof(RwRasterBeautyMaterialV1)==32,"beauty material ABI");
static_assert(sizeof(RwRasterBeautyRequestV1)==64,"beauty request ABI");
static_assert(sizeof(RwRasterBeautyRequestRt6V2)==80,"RT6 beauty request ABI");
static_assert(sizeof(RwRasterBeautyRequestRt6V3)==88,"RT6 rig orientation V3 ABI");
static_assert(sizeof(RwRasterStudioLightDetailV1)==20,"LIGHT2 studio detail ABI");
static_assert(sizeof(RwRasterBeautyRequestRt6V4)==152,"LIGHT2 studio color/shape V4 ABI");
static_assert(sizeof(RwRasterStudioLightPoseV1)==24,"LIGHT2B per-light pose ABI");
static_assert(sizeof(RwRasterBeautyRequestRt6V5)==224,"LIGHT2B pose V5 ABI");
static_assert(sizeof(RwRasterStudioUserLightV1)==64,"LIGHT3 user light stride");
static_assert(sizeof(RwRasterBeautyRequestRt6V6)==240,"LIGHT3 Beauty V6 ABI");
static_assert(sizeof(RwRasterBeautyRequestRt6V7)==248,"RT6-2A Beauty V7 ABI");
static_assert(sizeof(RwRasterBeautyRequestRt6V8)==256,"RT6-2B1 Beauty V8 ABI");
static_assert(sizeof(RwRasterBeautyRequestRt6V9)==264,"RT6-2B2 Beauty V9 ABI");
static_assert(sizeof(RwRasterBeautyRequestRt6V10)==272,"RT6-2C1 Beauty V10 ABI");
static_assert(sizeof(RwRasterBeautyRequestRt6V11)==280,"RT6-2C2A Beauty V11 ABI");
static_assert(sizeof(RwRasterEmissionColorV1)==16,"Emission color ABI");
static_assert(sizeof(RwRasterBeautyRequestRt6V13)==304,"Beauty V13 ABI");
static_assert(sizeof(RwRasterBeautyRequestRt6V12)==288,"GEOM-SMOOTH-1 Beauty V12 ABI");
static_assert(offsetof(RwRasterBeautyRequestRt6V12,smooth_angle_degrees)==280,"GEOM-SMOOTH-1 angle offset");
static_assert(offsetof(RwRasterBeautyRequestRt6V11,diagnostic_view)==272,"RT6-2C2A debug offset");
static_assert(offsetof(RwRasterBeautyRequestRt6V10,custom_target_spp)==264,"RT6-2C1 SPP offset");
static_assert(offsetof(RwRasterBeautyRequestRt6V9,render_scale_percent)==256,"RT6-2B2 scale offset");
static_assert(offsetof(RwRasterBeautyRequestRt6V9,reserved_v9)==260,"RT6-2B2 reserved offset");
static_assert(offsetof(RwRasterBeautyRequestRt6V8,max_indirect_depth)==248,"RT6-2B1 depth offset");
static_assert(offsetof(RwRasterBeautyRequestRt6V8,reserved_v8)==252,"RT6-2B1 tail offset");
static_assert(offsetof(RwRasterBeautyRequestRt6V7,quality_preset)==240,"RT6-2A V7 preset offset");
static_assert(offsetof(RwRasterBeautyRequestRt6V7,target_spp)==244,"RT6-2A V7 SPP offset");
static_assert(offsetof(RwRasterBeautyRequestRt6V6,user_lights)==224,"LIGHT3 V6 pointer offset");
static_assert(offsetof(RwRasterBeautyRequestRt6V6,user_light_count)==232,"LIGHT3 V6 count offset");
static_assert(offsetof(RwRasterBeautyRequestRt6V5,poses)==152,"LIGHT2B pose offset ABI");
static_assert(sizeof(RwRasterMeshV1)==32,"raster mesh ABI");
static_assert(sizeof(RwRasterInstanceV1)==84,"raster instance ABI");
static_assert(sizeof(RwRasterDrawRequestV1)==120,"raster draw ABI");
static_assert(sizeof(RwRasterGridRequestV1)==96,"grid ABI");
static_assert(sizeof(RwRasterFrameLeaseV1)==216,"frame lease ABI");
static_assert(sizeof(RwRasterProbeV1)==144,"raster probe ABI");
static_assert(sizeof(RwRasterSessionInfoV1)==152,"raster session ABI");
static_assert(sizeof(RwRasterDrawInfoV1)==168,"raster result ABI");
#endif

#if defined(_WIN32)
# if defined(RW_RASTER_BUILD)
#  define RW_RASTER_API extern "C" __declspec(dllexport)
# else
#  define RW_RASTER_API extern "C" __declspec(dllimport)
# endif
#else
# define RW_RASTER_API extern "C"
#endif
// Shader directory is a provider-local configuration, not a cross-product contract.
// On Windows it is UTF-16. Calls are synchronous; sessions remain GPU-resident.
RW_RASTER_API uint32_t rw_gpu_raster_abi_version() noexcept;
// TX.5B.1 explicit fenced upload proof; no frame/material publication.
RW_RASTER_API int32_t rw_gpu_raster_artifact_upload_v1(uint64_t session,
    const rw_artifact_ffi::Request* request,rw_artifact_ffi::Receipt* out) noexcept;
// Same-session RTAS proof: capability + geometry acceleration preparation.
// Caller cannot obtain native GPU pointers or override the producer's GPU owner.
// A successful prepare means the SAME raster queue fence completed.
RW_RASTER_API int32_t rw_gpu_raster_unified_rt_probe_v1(
    uint64_t session,RwRasterUnifiedRtInfoV1* out) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_unified_rt_prepare_v1(
    uint64_t session,const RwRasterDrawRequestV1* scene,
    RwRasterUnifiedRtInfoV1* out) noexcept;

// Read-only per-session AS cache metrics. Never submits a command list.
RW_RASTER_API int32_t rw_gpu_raster_unified_rt_cache_stats_v1(
    uint64_t session,RwRasterUnifiedRtCacheStatsV1* out) noexcept;

// Call only after unified_rt_prepare_v1; same SceneRevision and queue fence.
// Explicit diagnostic, not part of interactive or progressive frame.
RW_RASTER_API int32_t rw_gpu_raster_unified_rt_trace_v1(
    uint64_t session,const RwRasterUnifiedRayRequestV1* ray,
    RwRasterUnifiedRayResultV1* out) noexcept;

RW_RASTER_API int32_t rw_gpu_raster_probe_v1(RwRasterProbeV1* out) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_open_v1(const wchar_t* shader_directory,
                                           RwRasterSessionInfoV1* out) noexcept;
// Private host entry: raster preview must not inherit viewport RT opt-ins.
RW_RASTER_API int32_t rw_gpu_raster_open_material_preview_v1(const wchar_t* shader_directory,
                                           RwRasterSessionInfoV1* out) noexcept;
// AA1B/B private temporal packet. Stage validates against the exact following
// draw; discard on cancel or failed prepare. No history promotion at GPU prepare.
RW_RASTER_API int32_t rw_gpu_raster_temporal_stage_v1(uint64_t session,
    const RwRasterDrawRequestV1* draw,const RwRasterTemporalFrameV1* frame) noexcept;
// Opt-in DLAA metadata staging. Copy synchronously; validate camera
// factorization against the exact V1 draw. No GPU evaluation at this stage.
RW_RASTER_API int32_t rw_gpu_raster_dlaa_camera_stage_v1(uint64_t session,
    const RwRasterDrawRequestV1* draw,const RwRasterDlaaCameraV1* camera) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_temporal_discard_v1(uint64_t session) noexcept;
// RC63: exact post-Gateway ACK for an opt-in GPU-owned history copy.
// Receipt frame/fence are the final presented values (may exceed render-stage
// values because grid/overlay/export add submissions). No V1 POD changes.
RW_RASTER_API int32_t rw_gpu_raster_temporal_history_settle_v1(uint64_t session,
    uint32_t accepted,uint64_t host_sequence,uint64_t viewport_epoch,
    uint64_t scene_revision,uint64_t frame_sequence,uint64_t completed_fence,
    uint32_t width,uint32_t height,uint32_t mode) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_temporal_history_reset_v1(uint64_t session,
    uint64_t accepted_host_sequence) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_v1(uint64_t session,
                                          const RwRasterDrawRequestV1* request,
                                          RwRasterDrawInfoV1* out) noexcept;
// Additional capability; V1 draw intentionally refuses mode=BEAUTY. A legacy host
// continues to render the original nine modes with byte-identical POD requests.
RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_v1(uint64_t session,
    const RwRasterDrawRequestV1* request,
    const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_regional_uniform_v1(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v1(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,const RwRasterBaseColorSetV1* textures) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v2(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,const RwRasterMaterialSetV2* textures) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v3(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,const RwRasterMaterialSetV3* textures) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v4(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,const RwRasterMaterialSetV4* textures) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v5(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,const RwRasterMaterialSetV5* textures) noexcept;
// FINAL: offscreen RAW sample; no SDK/NRD presentation.
RW_RASTER_API int32_t rw_gpu_raster_draw_final_sample_v1(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_final_sample_v2(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,uint32_t adaptive) noexcept;
// S147: additive FINAL texture transport. All buffers borrowed only for the synchronous fenced draw.
RW_RASTER_API int32_t rw_gpu_raster_draw_final_textured_v3(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,uint32_t adaptive,const RwRasterMaterialSetV3* textures) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_final_textured_v4(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,uint32_t adaptive,const RwRasterMaterialSetV4* textures) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_final_textured_v5(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,uint32_t adaptive,const RwRasterMaterialSetV5* textures) noexcept;
// RW_VISUAL_SYSTEM_0.1: same material/lighting POD, distinct working-mode
// route restricted to SOLID / SOLID_TRIANGLE_WIRE / SOLID_CREASE_EDGES.
// Legacy raster draw V1 remains valid and intentionally material-unaware.
RW_RASTER_API int32_t rw_gpu_raster_draw_material_v1(uint64_t session,
    const RwRasterDrawRequestV1* request,
    const RwRasterBeautyRequestV1* appearance,
    RwRasterDrawInfoV1* out) noexcept;
// VS2-L2A: independent environment orientation (degrees, 0..360) for a
// material-aware raster SESSION. Does not change any V1 request struct/layout.
// May be called before draw; technical passes never sample environment.
RW_RASTER_API int32_t rw_gpu_raster_set_environment_rotation_v1(uint64_t session,
    float rotation_deg) noexcept;
// VS2-L2B2: additive per-session validated RWIB path. nullptr/empty restores
// built-in IBL. No caller-owned memory survives this call and no file is
// touched in the render loop when the asset identity is unchanged.
RW_RASTER_API int32_t rw_gpu_raster_set_environment_asset_v1(uint64_t session,
    const wchar_t* rwib_path) noexcept;
// QA/thumbnail ONLY. Production present never calls this function.
// Returns -1 for no frame or insufficient capacity. RGBA8 tightly packed on success.
RW_RASTER_API int32_t rw_gpu_raster_debug_readback_v1(uint64_t session,
                                                     uint8_t* rgba8,
                                                     uint64_t capacity) noexcept;
// RC39-HF1: additive variant exposing the real D3D12/readback diagnostic.
// diagnostic must point to writable storage of at least 128 bytes.
// Existing readback V1 and all POD request sizes stay unchanged.
RW_RASTER_API int32_t rw_gpu_raster_debug_readback_diagnostic_v1(
    uint64_t session,uint8_t* rgba8,uint64_t capacity,
    char diagnostic[128]) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_close_v1(uint64_t session) noexcept;

// Grid runs on the producer device after scene draw, using the existing scene
// depth buffer. It is a GPU procedural fullscreen pass, not a CPU line mesh.
RW_RASTER_API int32_t rw_gpu_raster_grid_v1(uint64_t session,
    const RwRasterGridRequestV1* request) noexcept;
// Exports an immutable copy of the last completed frame, with GPU fence.
// Return values are process-local. The consumer may use its own D3D12 device
// on the SAME adapter LUID and must wait the shared fence before copying.
RW_RASTER_API int32_t rw_gpu_raster_export_frame_v1(uint64_t session,
    RwRasterFrameLeaseV1* out) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_release_frame_v1(uint64_t session,
    uint64_t lease_id) noexcept;

// Native overlay is drawn on the producer D3D12 device after base/grid and
// before frame lease export. It does not mutate scene geometry or document.
RW_RASTER_API int32_t rw_gpu_raster_overlay_v1(uint64_t session,
    const RwRasterOverlayRequestV1* request) noexcept;
// Deterministic CPU analytical picking of declared PICKABLE overlay strokes.
// This is not mesh/object-ID picking, and does not use CPU framebuffer readback.
// Returns -4 for a stale overlay revision. Hidden geometry occlusion is not
// evaluated by this first analytical helper; gizmo handles are always-on-top.
RW_RASTER_API int32_t rw_gpu_raster_overlay_hit_v1(uint64_t session,
    const RwRasterOverlayHitRequestV1* request,
    RwRasterOverlayHitResultV1* out) noexcept;

// Viewer-only session policy; no changes to any V1 structs or geometry.
RW_RASTER_API int32_t rw_gpu_raster_nvidia_proxy_present_observed_v1(uint64_t session,uint32_t observed) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_nvidia_dlaa_frame_status_v1(uint64_t session) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_nvidia_sr_frame_status_v1(uint64_t session) noexcept;
// RT5-A additive *backend-private* command; no V1 POD, mode or ABI changes.
// Must be called on the same serialized session before a Beauty draw.
// RT_UI_1: additive per-session profile, no changes to Beauty V11/V12 POD or mode 11.
RW_RASTER_API int32_t rw_gpu_raster_set_rt_render_profile_v1(uint64_t session,uint32_t profile) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_set_rt_progressive_v1(uint64_t session,uint32_t enabled) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_rr_frame_status_v1(uint64_t id) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_reconstruction_status_v1(uint64_t id,char* message,uint32_t capacity) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_rt_progressive_status_v1(
    uint64_t session,char* message,uint32_t capacity) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_set_effects_v1(uint64_t session,uint32_t mode,
    uint32_t flags,float ao_strength,float ao_radius_px,float contact_strength) noexcept;
// VS3-B: separate geometric cast-shadow policy, no legacy contact-bit reuse.
RW_RASTER_API int32_t rw_gpu_raster_set_shadows_v1(uint64_t session,uint32_t mode,
    uint32_t enabled,float strength) noexcept;
// VS3-C1: additive per-session SSR. Existing POD request structs are unchanged.
RW_RASTER_API int32_t rw_gpu_raster_set_reflections_v1(uint64_t session,uint32_t mode,
    uint32_t enabled,float strength,float max_distance,float max_roughness,uint32_t steps) noexcept;

RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v6(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,const RwRasterMaterialSetV6* textures) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_final_textured_v6(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,uint32_t adaptive,const RwRasterMaterialSetV6* textures) noexcept;

RW_RASTER_API int32_t rw_gpu_raster_draw_beauty_textured_v7(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,const RwRasterMaterialSetV7* textures) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_final_textured_v7(uint64_t session,
    const RwRasterDrawRequestV1* request,const RwRasterBeautyRequestV1* beauty,
    RwRasterDrawInfoV1* out,uint32_t adaptive,const RwRasterMaterialSetV7* textures) noexcept;

// S180 additive synchronous draw; existing V1/V7 exports and PODs unchanged.
#include "rw_authored_uv_sidecar_v1.h"
RW_RASTER_API int32_t rw_gpu_raster_draw_authored_uv_v1(uint64_t session,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,
 const RwRasterMaterialSetV7* textures,const RwAuthoredUvSetV1* uv,const uint64_t* mesh_uids,
 uint32_t final_reference,uint32_t adaptive) noexcept;

// S185 additive raster-only authored shading frame entrypoint.
struct RwAuthoredFrameSetV1;
RW_RASTER_API int32_t rw_gpu_raster_draw_authored_frames_v1(uint64_t session,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,
 const RwRasterMaterialSetV7* textures,const RwAuthoredUvSetV1* uv,const uint64_t* mesh_uids,
 const RwAuthoredFrameSetV1* frames) noexcept;

RW_RASTER_API int32_t rw_gpu_raster_draw_final_authored_frames_v1(uint64_t id,
 const RwRasterDrawRequestV1* r,const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,
 uint32_t adaptive,const RwRasterMaterialSetV7* textures,const RwAuthoredUvSetV1* uv,const uint64_t* uids,
 const RwAuthoredFrameSetV1* frames) noexcept;

// S202: explicit V8 packet, never a V7 reinterpret cast.
struct RwRasterMaterialSetV8;
RW_RASTER_API int32_t rw_gpu_raster_draw_textured_v8(uint64_t session,const RwRasterDrawRequestV1* draw,
 const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,const RwRasterMaterialSetV8* textures,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint32_t final_reference,uint32_t adaptive) noexcept;

RW_RASTER_API int32_t rw_gpu_raster_draw_typed_preview_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const rw_typed_preview::Request* typed) noexcept;

RW_RASTER_API int32_t rw_gpu_raster_try_close_typed_preview_v1(uint64_t id) noexcept;

// II.4: isolated opaque regional compiled material draw. Same private packet
// layout; instance_count denotes material-owner rows ONLY on this entry point.
// The scene/RT/FINAL ingress remains instance-indexed and unchanged.
RW_RASTER_API int32_t rw_gpu_raster_draw_regional_compiled_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,
 const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept;

// Worker-owned opaque regional lane; token is required exactly when compiled
// packet is supplied. Borrowed rows point to an immutable DComp snapshot.
RW_RASTER_API int32_t rw_gpu_raster_draw_regional_scene_v2(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterRegionalV2* regional,
 const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept;

// WB44 private matched-runtime FINAL SSS ingress; immutable regional rows.
RW_RASTER_API int32_t rw_gpu_raster_final_sss_scene_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterRegionalV2* regional,
 const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_final_sss_scene_v2(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const RwRasterRegionalV2* regional,
 const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token,uint32_t adaptive) noexcept;

// TA.2d: compiled six-slot packet through the existing Beauty preview renderer.
RW_RASTER_API int32_t rw_gpu_raster_draw_compiled_scene_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const rw_compiled_material::Request* compiled,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint32_t finalReference,uint32_t adaptive) noexcept;
// Private Main Viewport path: immutable DComp projection token, non-preview
// session only. Cold admission and verification remain mandatory.
RW_RASTER_API int32_t rw_gpu_raster_draw_resident_scene_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const rw_compiled_material::Request* compiled,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept;
// Private immutable FINAL job path. Never a live projection or preview session.
RW_RASTER_API int32_t rw_gpu_raster_draw_resident_final_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const rw_compiled_material::Request* compiled,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token,uint32_t adaptive) noexcept;
// Private preview-session-only path. Zero retains full independent verification.
RW_RASTER_API int32_t rw_gpu_raster_draw_resident_preview_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const rw_compiled_material::Request* compiled,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids,uint64_t token) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_compiled_material_v1(uint64_t id,const RwRasterDrawRequestV1* r,
 const RwRasterBeautyRequestV1* b,RwRasterDrawInfoV1* out,const rw_compiled_material::Request* compiled) noexcept;

#ifdef RW_GPU_GAS_CANDIDATE_BUILD
RW_RASTER_API int32_t rw_gpu_raster_capture_gas_workbench_v1(const RwRasterDrawRequestV1* draw,const RwRasterRegionalUniformV1* regional,const rw_compiled_material::Request* packet,const uint32_t* words,size_t word_count,const uint8_t* digest,const char* const* instance_uids,const char* const* mesh_uids,void** out) noexcept;
RW_RASTER_API void rw_gpu_raster_release_gas_workbench_v1(void* handle) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_draw_captured_gas_workbench_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,const void* handle,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_final_captured_gas_workbench_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,const void* handle,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept;
RW_RASTER_API int32_t rw_gpu_raster_final_captured_gas_workbench_v2(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,const void* handle,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint32_t adaptive) noexcept;
#endif
