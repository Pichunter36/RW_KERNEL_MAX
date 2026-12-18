// S20E_19 source-level metric QA000 / QA152 policy invariants.
// No D3D12 or NVIDIA vendor runtime is used by this portable contract test.
#include "../rt6_nrd_metric_space.h"
#include "../rw_rt_reconstruction_contract.h"
#include "../rt6_mean_temporal_policy.h"
#include "../rw_rt_subpixel_contract.h"
#include <cassert>
#include <cmath>
#include <cstdio>
int main(){
    using namespace rw_rt6_nrd_metric_space;
    static_assert(rw_rt_reconstruction::from_view(0u)==rw_rt_reconstruction::Backend::Relax);
    static_assert(rw_rt_reconstruction::from_view(152u)==rw_rt_reconstruction::Backend::Relax);
    static_assert(rw_rt_reconstruction::from_view(105u)==rw_rt_reconstruction::Backend::Reblur);
    static_assert(!rw_rt_reconstruction::external(rw_rt_reconstruction::Backend::RwSpatial));
    assert(metric_matrices(kProbe) && metric_depth_and_range(kProbe));
    assert(std::fabs(denoising_range(kProbe)-500.0f)<1e-5f);
    assert(!metric_matrices(0u) && std::fabs(denoising_range(0u)-500000.0f)<1e-5f);
    for(auto qa:{0u,152u}){
        assert(rw_rt6_mean_temporal::mean_aov_view(qa));
        assert(rw_rt6_mean_temporal::must_restart_nrd(qa,0u));
        assert(!rw_rt6_mean_temporal::must_restart_nrd(qa,1u));
        assert(rw_rt_subpixel::enabled(qa));
        const auto j=rw_rt_subpixel::sample(0u,rw_rt_subpixel::enabled(qa));
        assert(std::fabs(j[0])<1e-6f && std::fabs(j[1]+1.0f/6.0f)<1e-5f);
    }
    assert(!rw_rt6_mean_temporal::mean_aov_view(107u));
    assert(rw_rt_subpixel::enabled(105u) && rw_rt_subpixel::enabled(106u));
    assert(rw_rt6_mean_temporal::mean_aov_view(105u));
    assert(1000.f>denoising_range(kProbe));
    std::puts("[PASS] S20E_19 metric QA000/QA152 NRD policy, jitter/epoch/REBLUR/Native isolation");
}
