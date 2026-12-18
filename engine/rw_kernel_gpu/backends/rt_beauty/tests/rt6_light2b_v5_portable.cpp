// LIGHT-2B strict V1–V5 ABI and rig pose math, independent of DirectX SDK.
#include "../../d3d12_raster/rw_raster_backend_abi.h"
#include "../rt6_studio_gpu_compat.h"
#include <cassert>
#include <cmath>
#include <cstring>
#include <cstdio>
static bool eq(float a,float b){return std::fabs(a-b)<1.e-3f;}
int main(){
    RwRasterBeautyRequestRt6V5 b{};
    b.base.size=sizeof(b);b.base.abi_version=RW_RASTER_BEAUTY_RT6_V5;
    assert(sizeof(b)==224&&sizeof(RwRasterBeautyRequestRt6V4)==152);
    assert(offsetof(RwRasterBeautyRequestRt6V5,poses)==152);
    assert(rw_raster_beauty_header_compatible(&b.base));
    assert(rw_raster_beauty_rt6(&b.base)&&rw_raster_beauty_rt6_v3(&b.base));
    assert(rw_raster_beauty_rt6_v4(&b.base)&&rw_raster_beauty_rt6_v5(&b.base)==&b);
    RwRasterBeautyRequestRt6V4 old{};
    old.base.size=sizeof(old);old.base.abi_version=RW_RASTER_BEAUTY_RT6_V4;
    assert(rw_raster_beauty_header_compatible(&old.base)&&!rw_raster_beauty_rt6_v5(&old.base));
    const rw_rt6::Frame f{{0,0,0},{0,0,200},{1,0,0},{0,1,0},{0,0,1},100};
    const auto original=rw_rt6::make_rig(f);
    auto empty=original;
    rw_rt6::apply_light_poses(empty,f,{});
    assert(empty.cbv==original.cbv); // Zero poses preserve old GPU geometry exactly.
    auto moved=original;
    std::array<rw_rt6::LightPose,3> p{};
    p[0].offsetR={1.0f,0.5f,-0.25f};
    rw_rt6::apply_light_poses(moved,f,p);
    // offset = +R along rig right, +0.5R rig up, -0.25R front.
    assert(eq(moved.cbv[0]-original.cbv[0],100.f));
    assert(eq(moved.cbv[1]-original.cbv[1],50.f));
    assert(eq(moved.cbv[2]-original.cbv[2],25.f));
    for(unsigned i=1;i<3;i++)for(unsigned row=0;row<3;row++)
        for(unsigned component=0;component<4;component++){
            const auto index=(row*3+i)*4+component;
            assert(eq(moved.cbv[index],original.cbv[index]));
        }
    auto rotated=original;
    p={};p[2].rotationDegXYZ={0,0,90};
    rw_rt6::apply_light_poses(rotated,f,p);
    const unsigned tan=(3u+2)*4u, normal=(6u+2)*4u;
    assert(eq(rotated.cbv[normal],original.cbv[normal]));
    assert(eq(rotated.cbv[normal+1],original.cbv[normal+1]));
    assert(eq(rotated.cbv[normal+2],original.cbv[normal+2]));
    assert(std::fabs(rotated.cbv[tan]-original.cbv[tan])>0.1f ||
        std::fabs(rotated.cbv[tan+1]-original.cbv[tan+1])>0.1f ||
        std::fabs(rotated.cbv[tan+2]-original.cbv[tan+2])>0.1f);
    const auto gpu=rw_rt6::studio_to_gpu_list(rotated,{1.f,1.f,1.f});
    assert(gpu.metadata[0]==3);
    assert(eq(gpu.lights[0].centerHalfWidth[0],original.cbv[0]));
    bool rejected=false;
    try{p[0].offsetR[0]=3.1f;rw_rt6::apply_light_poses(rotated,f,p);}
    catch(const std::runtime_error&){rejected=true;}
    assert(rejected);
    std::puts("[PASS] LIGHT-2B V5: 224-byte ABI, V4 compatibility, zero-pose parity, rig position, rotation, per-light isolation, bounds");
}
