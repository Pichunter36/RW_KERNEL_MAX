#ifndef RW_GAS_REFLECTION_AOV_H
#define RW_GAS_REFLECTION_AOV_H
// Private capture of sample 0 per actual Reflection receiver lobe.
// Each record is eleven uint4/float4 groups, little-endian. Status 0=no launch, 3=launched/miss,
// 2=committed but not evaluated, 1=valid material/physical contribution.
#define RW_GAS_REFLECTION_AOV_WORDS 44u
#define RW_GAS_REFLECTION_AOV_STRIDE 176u
#define RW_GAS_REFLECTION_AOV_LOBES 2u
#define RW_GAS_REFLECTION_AOV_FLAG 64u
#ifdef __cplusplus
#include <cstdint>
namespace rw_gas_reflection_aov {
constexpr uint64_t max_bytes=64ull*1024u*1024u;
constexpr uint64_t byte_count(uint32_t w,uint32_t h) noexcept {
    if(!w||!h||uint64_t(w)*h>max_bytes/(RW_GAS_REFLECTION_AOV_STRIDE*RW_GAS_REFLECTION_AOV_LOBES))return 0;
    return uint64_t(w)*h*RW_GAS_REFLECTION_AOV_STRIDE*RW_GAS_REFLECTION_AOV_LOBES;
}
static_assert(RW_GAS_REFLECTION_AOV_WORDS*sizeof(uint32_t)==RW_GAS_REFLECTION_AOV_STRIDE,"AOV layout");
}
#endif
#endif
