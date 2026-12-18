#pragma once
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
// Count = number of vertices / triangle corners, not number of scalar floats.
// Caller owns non-overlapping arrays of the documented lengths. No partial output.
int32_t rw_mikk_generate_v1(const float* positions, uint32_t vertex_count,
 const uint32_t* indices, uint32_t corner_count, const float* uv,
 const float* normals, float* tangents, uint32_t tangent_capacity);
#ifdef __cplusplus
}
#endif
