#include "../rw_rt_reconstruction_contract.h"
#include "../rt6_mean_temporal_policy.h"
#include <cassert>
#include <cstdio>
int main(){
    using rw_rt_reconstruction::Backend;
    using rw_rt_reconstruction::from_view;
    assert(from_view(0u)==Backend::Relax);
    assert(from_view(105u)==Backend::Reblur);
    assert(from_view(108u)==Backend::Reblur);
    assert(from_view(133u)==Backend::Reblur);
    assert(from_view(106u)==Backend::RwSpatial);
    assert(!rw_rt6_mean_temporal::mean_aov_view(133u));
    assert(rw_rt6_mean_temporal::mean_aov_view(105u));
    assert(rw_rt6_mean_temporal::mean_aov_view(108u));
    assert(rw_rt6_mean_temporal::must_restart_nrd(105u,0u));
    assert(!rw_rt6_mean_temporal::must_restart_nrd(105u,1u));
    assert(!rw_rt6_mean_temporal::must_restart_nrd(133u,0u));
    std::puts("[PASS] S20E9 REBLUR routing and progressive temporal epoch");
}
