// RT6-1A: math/finite area invariant only. Hardware DXR/NRD is Windows gate.
#include "../rt6_studio_area_rig.h"
#include <cassert>
#include <cmath>
#include <cstdio>
int main(){
    using namespace rw_rt6;
    Bounds world;
    const float transform[16]={2,0,0,0,0,1,0,0,0,0,1,0,100,200,300,1};
    world.include(transform_point(transform,{-50,-50,-50}));
    world.include(transform_point(transform,{50,50,50}));
    assert(std::abs(world.center().x-100.f)<1.e-5f);
    assert(std::abs(world.center().y-200.f)<1.e-5f);
    assert(world.radius()>100.f);
    const Frame f{world.center(),{0,0,1000},{1,0,0},{0,0,1},{0,1,0},world.radius()};
    auto rig=make_rig(f);
    for(unsigned i=0;i<3;++i){
        const auto index=[&](unsigned row){return 4u*(row*3u+i);};
        const V3 pos{rig.cbv[index(0)],rig.cbv[index(0)+1],rig.cbv[index(0)+2]};
        const V3 right{rig.cbv[index(1)],rig.cbv[index(1)+1],rig.cbv[index(1)+2]};
        const V3 normal{rig.cbv[index(2)],rig.cbv[index(2)+1],rig.cbv[index(2)+2]};
        assert(std::abs(dot(right,normal))<1.e-4f);
        assert(dot(normal,sub(f.center,pos))>0.f); // card faces the model
        assert(rig.cbv[index(0)+3]>0.f&&rig.cbv[index(1)+3]>0.f);
        assert(rig.cbv[index(2)+3]>0.f);
    }
    assert(rig.cbv[63]==0.f); // reserved CBV padding is zero
    std::puts("[PASS] RW_RT6_1A_STUDIO_FINITE_RECTANGLES_AND_CB_LAYOUT");
}
