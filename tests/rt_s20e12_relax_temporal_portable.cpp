// Cross-platform contract check; Windows NRD SDK and RTX validation are separate.
#include <cassert>
#include <cstdint>
#include "../engine/rw_kernel_gpu/backends/rt_beauty/rt6_relax_spatial_probe.h"
#include "../engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_reconstruction_contract.h"
struct MockRelaxSettings {
    float specularPrepassBlurRadius=50.0f;
    uint32_t atrousIterationNum=5u;
    uint32_t diffuseMaxAccumulatedFrameNum=30u;
    uint32_t specularMaxAccumulatedFrameNum=30u;
};
int main(){
    namespace p=rw_rt6_relax_spatial_probe;
    assert(p::valid(0u) && p::valid(7u) && p::valid(8u) && !p::valid(9u));
    for(uint32_t mode=0u;mode<=8u;mode++){
        MockRelaxSettings x{};
        p::apply(mode,x);
        const uint32_t both=mode==4u?4u:(mode==5u?8u:(mode==6u?16u:30u));
        assert(x.diffuseMaxAccumulatedFrameNum==(mode==3u?8u:both));
        assert(x.specularMaxAccumulatedFrameNum==(mode==3u?8u:(mode==7u?4u:both)));
        if(mode==3u)assert(x.diffuseMaxAccumulatedFrameNum==8u && x.specularMaxAccumulatedFrameNum==8u);
        if(mode==1u || mode==2u)assert(x.specularPrepassBlurRadius==0.0f);
        if(mode==2u)assert(x.atrousIterationNum==2u);
    }
    for(uint32_t view=140u;view<=147u;view++)
        assert(rw_rt_reconstruction::from_view(view)==rw_rt_reconstruction::Backend::Relax);
    assert(rw_rt_reconstruction::from_view(105u)==rw_rt_reconstruction::Backend::Reblur);
    assert(rw_rt_reconstruction::from_view(106u)==rw_rt_reconstruction::Backend::RwSpatial);
}
