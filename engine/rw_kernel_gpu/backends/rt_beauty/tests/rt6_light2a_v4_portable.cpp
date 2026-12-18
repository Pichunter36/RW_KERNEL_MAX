// LIGHT-2A narrow ABI+GPU adapter test. No Windows SDK or device required.
#include "../../d3d12_raster/rw_raster_backend_abi.h"
#include "../rt6_studio_gpu_compat.h"
#include <cassert>
#include <cmath>
#include <cstdio>
int main(){
    RwRasterBeautyRequestRt6V4 b{};
    b.base.size=sizeof(b);b.base.abi_version=RW_RASTER_BEAUTY_RT6_V4;
    b.key_size=b.fill_size=b.rim_size=1.0f;
    b.studio_rig_mode=1;b.studio_rig_azimuth_deg=120.f;
    const float initial[3][3]={{1.f,.96f,.91f},{.76f,.84f,1.f},{1.f,1.f,1.f}};
    for(unsigned i=0;i<3;++i){
        for(unsigned c=0;c<3;++c)b.lights[i].color_linear[c]=initial[i][c];
        b.lights[i].width_scale=b.lights[i].height_scale=1.f;
    }
    assert(rw_raster_beauty_header_compatible(&b.base));
    assert(rw_raster_beauty_rt6(&b.base));
    assert(rw_raster_beauty_rt6_v3(&b.base));
    assert(rw_raster_beauty_rt6_v4(&b.base)==&b);
    assert(sizeof(b)==152 && sizeof(b.lights)==60);
    const rw_rt6::Frame frame{{0,0,0},{0,0,200},{1,0,0},{0,1,0},{0,0,1},100};
    auto rig=rw_rt6::make_rig(frame,{b.key_size,b.fill_size,b.rim_size});
    const auto legacy=rw_rt6::studio_to_gpu_list(rig,{1.75f,.95f,1.35f});
    const auto defaultV4=rw_rt6::studio_to_gpu_list(rig,{1.75f,.95f,1.35f},b.lights);
    assert(defaultV4.lights[0].centerHalfWidth==legacy.lights[0].centerHalfWidth);
    assert(defaultV4.lights[0].colorIntensity==legacy.lights[0].colorIntensity);
    b.lights[0].color_linear[0]=0.25f;b.lights[0].color_linear[1]=0.50f;
    b.lights[0].color_linear[2]=0.75f;b.lights[0].width_scale=2.5f;b.lights[0].height_scale=0.5f;
    rig.cbv[3]*=b.lights[0].width_scale;rig.cbv[15]*=b.lights[0].height_scale;
    const auto applied=rw_rt6::studio_to_gpu_list(rig,{1.75f,.95f,1.35f},b.lights);
    assert(std::abs(applied.lights[0].centerHalfWidth[3]-legacy.lights[0].centerHalfWidth[3]*2.5f)<1e-4f);
    assert(std::abs(applied.lights[0].tangentHalfHeight[3]-legacy.lights[0].tangentHalfHeight[3]*0.5f)<1e-4f);
    assert(applied.lights[0].colorIntensity[0]==0.25f);
    assert(applied.lights[0].colorIntensity[2]==0.75f);
    assert(applied.lights[1].colorIntensity==legacy.lights[1].colorIntensity);
    assert(applied.metadata[0]==3);
    std::puts("[PASS] LIGHT2A V4 ABI 152 B, default legacy parity, independent rectangular size and color");
}
