#pragma once
// MAT-1H.23B: provider POD, borrowed only during DComp set_scene.
// The mesh ordinal binds to this exact draw, not an authoring identity.
#include <stdint.h>
#define RW_AUTHORED_UV_ABI_V1 0x00010001u
typedef struct RwAuthoredUvMeshV1 {
 uint32_t mesh_index,units; // 0 metric metres, 1 normalized
 uint64_t mesh_uid;
 uint32_t corner_count;
 float reference_mm;
 const float* corner_uv; // 2 FP32 per source index; V already canonical
} RwAuthoredUvMeshV1;
typedef struct RwAuthoredUvSetV1 {
 uint32_t size,abi_version,mesh_count,reserved;
 uint64_t scene_revision;
 const RwAuthoredUvMeshV1* meshes; // only explicitly authored meshes
} RwAuthoredUvSetV1;
