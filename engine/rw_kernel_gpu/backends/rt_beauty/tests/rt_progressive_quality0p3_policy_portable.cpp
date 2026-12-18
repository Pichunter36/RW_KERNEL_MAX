#include "../rt_progressive_quality0p3_policy.h"
#include "../rw_rt_reconstruction_contract.h"
#include "../rt6_mean_temporal_policy.h"
#include "../rw_rt_subpixel_contract.h"
#include "../rt_specular_firefly0a3_policy.h"
#include <cassert>
#include <cstdio>
int main(){
    using namespace rw_rt_progressive_quality0p3;
    static_assert(same_pathtraced_rays(157u,158u));
    static_assert(paired_sample(158u,false));
    static_assert(!paired_sample(158u,true));
    static_assert(!paired_sample(157u,false));
    assert(uses_fp32_mean_for_nrd(157u)&&!uses_fp32_mean_for_nrd(158u));
    assert(rw_rt_reconstruction::from_view(158u)==rw_rt_reconstruction::Backend::Relax);
    assert(rw_rt_subpixel::enabled(157u)&&rw_rt_subpixel::enabled(158u));
    assert(rw_rt6_mean_temporal::mean_aov_view(157u));
    assert(!rw_rt6_mean_temporal::mean_aov_view(158u));
    assert(rw_rt_specular_firefly0a3::progressive_probe(158u,9u)==15u);
    assert(rw_rt_specular_firefly0a3::progressive_probe(152u,9u)==9u);
    std::puts("[PASS] S20F54 Progressive 0P3 paired current sample versus FP32 mean; MAIN and RAW preserved");
}
