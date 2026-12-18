// S20E_11 portable compile-time contract test; does not require Windows/NRD.
#include "../rw_rt_reconstruction_contract.h"
#include "../rt6_mean_temporal_policy.h"
#include "../rw_rt_subpixel_contract.h"
#include "../rt6_relax_spatial_probe.h"
#include <cassert>
#include <cstdint>
struct RelaxSettingsFixture {
    float specularPrepassBlurRadius=50.0f;
    uint32_t atrousIterationNum=5u;
    uint32_t diffuseMaxAccumulatedFrameNum=30u;
    uint32_t specularMaxAccumulatedFrameNum=30u;
};
int main(){
    using rw_rt_reconstruction::Backend;
    using rw_rt_reconstruction::from_view;
    static_assert(from_view(134u)==Backend::Relax);
    static_assert(from_view(137u)==Backend::Relax);
    static_assert(from_view(138u)==Backend::Relax);
    static_assert(from_view(139u)==Backend::Relax);
    static_assert(rw_rt_reconstruction::is_relax_lab(139u));
    for(uint32_t qa : {134u,137u,138u,139u}){
        assert(rw_rt6_mean_temporal::mean_aov_view(qa));
        assert(rw_rt6_mean_temporal::must_restart_nrd(qa,0u));
        assert(!rw_rt6_mean_temporal::must_restart_nrd(qa,1u));
        assert(rw_rt_subpixel::enabled(qa));
    }
    RelaxSettingsFixture baseline,prepassOff;
    rw_rt6_relax_spatial_probe::apply(0u,baseline);
    rw_rt6_relax_spatial_probe::apply(1u,prepassOff);
    assert(baseline.specularPrepassBlurRadius==50.0f);
    assert(prepassOff.specularPrepassBlurRadius==0.0f);
    assert(baseline.atrousIterationNum==prepassOff.atrousIterationNum);
}
