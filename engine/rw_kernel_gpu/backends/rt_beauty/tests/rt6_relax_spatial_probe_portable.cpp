#include "../rt6_relax_spatial_probe.h"
#include <cassert>
#include <cstdio>
#include <cstdint>
struct VendorLikeRelaxSettings {
    float specularPrepassBlurRadius=50.0f;
    uint32_t atrousIterationNum=5u;
    uint32_t diffuseMaxAccumulatedFrameNum=30u;
    uint32_t specularMaxAccumulatedFrameNum=30u;
};
int main(){
    using namespace rw_rt6_relax_spatial_probe;
    static_assert(valid(0u)&&valid(1u)&&valid(2u)&&valid(3u)&&!valid(4u));
    for(uint32_t mode=0u;mode<3u;++mode){
        VendorLikeRelaxSettings config{};
        apply(mode,config);
        assert(config.specularPrepassBlurRadius==(mode?0.0f:50.0f));
        assert(config.atrousIterationNum==(mode==2u?2u:5u));
    }
    std::puts("[PASS] RT6-2C2C RELAX spatial isolation policy 0/1/2");
}
