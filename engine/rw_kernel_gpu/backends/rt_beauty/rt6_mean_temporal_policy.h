#pragma once
// S20E_19B: production QA000 now uses coherent metric QA152 mean epochs.
// RT6-2C2F / RC88-S12: keep the progressive-mean AOV history
// synchronized with the vendor NRD temporal history. Production FINAL and
// single-frame diagnostics deliberately retain RT3D motion reprojection.
#include <cstdint>
namespace rw_rt6_mean_temporal {
inline bool mean_aov_view(uint32_t diagnostic_view) noexcept {
    return diagnostic_view==0u || (diagnostic_view>=25u && diagnostic_view<=27u) || (diagnostic_view>=32u && diagnostic_view<=45u) || (diagnostic_view>=47u && diagnostic_view<=51u) || diagnostic_view==105u || diagnostic_view==108u ||
        (diagnostic_view>=134u && diagnostic_view<=145u) || diagnostic_view==147u || (diagnostic_view>=148u && diagnostic_view<=152u) || diagnostic_view==157u;
}
inline bool must_restart_nrd(uint32_t diagnostic_view,uint32_t spp_before_dispatch) noexcept {
    // A new progressive mean begins with only 1 SPP. Reusing an earlier NRD
    // history from another camera pose would combine two incompatible signals.
    return mean_aov_view(diagnostic_view) && spp_before_dispatch==0u;
}
}
