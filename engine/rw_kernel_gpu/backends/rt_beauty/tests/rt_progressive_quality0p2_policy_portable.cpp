#include "../rt_progressive_quality0p2_policy.h"
#include "../rt_specular_firefly0a3_policy.h"
#include "../rt6_mean_temporal_policy.h"
#include "../rw_rt_reconstruction_contract.h"
#include "../rw_rt_subpixel_contract.h"
#include <cassert>
#include <cstdio>
int main(){
    using namespace rw_rt_progressive_quality0p2;
    static_assert(candidate(157u,false));
    static_assert(!candidate(157u,true));
    static_assert(metric_progressive_raygen(kCandidateRaygenQa));
    static_assert(rw_rt_reconstruction::from_view(157u)==rw_rt_reconstruction::Backend::Relax);
    assert(rw_rt6_mean_temporal::mean_aov_view(157u));
    assert(rw_rt6_mean_temporal::must_restart_nrd(157u,0u));
    assert(!rw_rt6_mean_temporal::must_restart_nrd(157u,1u));
    assert(rw_rt_subpixel::enabled(157u));
    assert(rw_rt_specular_firefly0a3::progressive_probe(157u,9u)==15u);
    assert(rw_rt_specular_firefly0a3::progressive_probe(152u,9u)==9u);
    assert(rw_rt_specular_firefly0a3::progressive_probe(105u,9u)==9u);
    std::puts("[PASS] S20F53 Progressive 0P2 isolated QA157, metric raygen 84.25, same NRD/FP32/jitter epoch");
}
