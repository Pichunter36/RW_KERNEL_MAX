// RT6-1B: pure C++ geometry and exact V1/V2 header compatibility.
#include "../../d3d12_raster/rw_raster_backend_abi.h"
#include "../rt6_studio_area_rig.h"
#include <cassert>
#include <cstdio>
#include <cmath>
int main(){
    RwRasterBeautyRequestV1 old{};
    old.size=sizeof(old);old.abi_version=RW_RASTER_BEAUTY_ABI_V1;
    assert(rw_raster_beauty_header_compatible(&old));
    assert(!rw_raster_beauty_rt6(&old));
    RwRasterBeautyRequestRt6V2 extended{};
    extended.base.size=sizeof(extended);
    extended.base.abi_version=RW_RASTER_BEAUTY_RT6_V2;
    extended.key_size=1.5f;extended.fill_size=.25f;extended.rim_size=3.f;
    assert(rw_raster_beauty_header_compatible(&extended.base));
    assert(rw_raster_beauty_rt6(&extended.base)==&extended);
    RwRasterBeautyRequestRt6V3 rig{};
    rig.base.size=sizeof(rig);rig.base.abi_version=RW_RASTER_BEAUTY_RT6_V3;
    rig.key_size=1.f;rig.fill_size=1.f;rig.rim_size=1.f;
    rig.studio_rig_mode=1;rig.studio_rig_azimuth_deg=30.f;
    assert(rw_raster_beauty_header_compatible(&rig.base));
    assert(rw_raster_beauty_rt6_v3(&rig.base)==&rig);
    assert(rw_raster_beauty_rt6(&rig.base)!=nullptr);
    assert(!rw_raster_beauty_rt6_v3(&extended.base));
    extended.base.size=sizeof(old);assert(!rw_raster_beauty_header_compatible(&extended.base));
    extended.base.size=sizeof(extended);
    using namespace rw_rt6;
    Frame frame{{0,0,0},{0,0,200},{1,0,0},{0,1,0},{0,0,1},100};
    const auto baseline=make_rig(frame);
    const auto scaled=make_rig(frame,{1.5f,.25f,3.f});
    for(unsigned i=0;i<3;++i){
        const float factors[3]={1.5f,.25f,3.f};
        const auto pos=4*i, edge=4*(3+i),normal=4*(6+i);
        assert(std::abs(scaled.cbv[pos+3]-baseline.cbv[pos+3]*factors[i])<1.e-4f);
        assert(std::abs(scaled.cbv[edge+3]-baseline.cbv[edge+3]*factors[i])<1.e-4f);
        assert(scaled.cbv[normal+3]==baseline.cbv[normal+3]);
        for(unsigned j=0;j<3;++j){
            assert(scaled.cbv[pos+j]==baseline.cbv[pos+j]);
            assert(scaled.cbv[edge+j]==baseline.cbv[edge+j]);
            assert(scaled.cbv[normal+j]==baseline.cbv[normal+j]);
        }
    }
    // World orientation must stay identical when the camera orbits.
    Frame orbit=frame;
    orbit.eye={400,50,200};orbit.right={0,1,0};orbit.up={0,0,1};orbit.forward={1,0,0};
    const auto fixedA=make_rig(world_locked_frame(frame,45.f));
    const auto fixedB=make_rig(world_locked_frame(orbit,45.f));
    assert(fixedA.cbv==fixedB.cbv);
    const auto yawRig=make_rig(world_locked_frame(frame,135.f));
    assert(yawRig.cbv!=fixedA.cbv);
    // Camera Follow must still track camera orientation.
    assert(make_rig(frame).cbv!=make_rig(orbit).cbv);
    bool rejectedYaw=false;
    try{(void)world_locked_frame(frame,400.f);}catch(const std::exception&){rejectedYaw=true;}
    assert(rejectedYaw);
    bool rejected=false;
    try{(void)make_rig(frame,{1.0f,0.0f,1.0f});}catch(const std::exception&){rejected=true;}
    assert(rejected);
    std::puts("[PASS] RW_RT6_1B2_STUDIO_RIG_V1_V2_V3_COMPAT");
}
