#include "../rw_material_repeat_axes_v8.h"
#include "../../rt_beauty/rw_rt_material_maps.h"
#include <cassert>
#include <cstdio>
using namespace rw_material_repeat_axes;
int main(){
    RwRasterMaterialInstanceV7 v7{};
    for(uint32_t j=0;j<6;++j)v7.slots[j]={j,100.f+10.f*float(j),0u,1.f,0.f,1.f,0.f,0.f,0.f,0u};
    v7.slots[2]={RW_RASTER_BASE_COLOR_NONE,0.f,0u,1.f,0.f,1.f,0.f,0.f,0.f,0u};
    const auto packed=gpu_record(v7);
    for(uint32_t j=0;j<6;++j){
        assert(std::memcmp(&packed.slots[j].v7,&v7.slots[j],40)==0);
        assert(packed.slots[j].repeat_v_mm==v7.slots[j].repeat_mm);
    }
    const auto disabled=gpu_disabled();
    for(const auto& m:disabled.slots)assert(m.v7.image_index==RW_RASTER_BASE_COLOR_NONE&&m.v7.repeat_mm==0.f&&m.repeat_v_mm==0.f);
    for(bool allow:{false,true}){
        const auto prior=rw_rt_material_maps::project(v7,allow);
        const auto current=gpu_rt_record(packed,allow);
        for(uint32_t j=0;j<6;++j){
            assert(std::memcmp(&current.slots[j].v7,&prior.slots[j],40)==0);
            assert(current.slots[j].repeat_v_mm==prior.slots[j].repeat_mm);
        }
    }
    auto independent=packed;
    for(auto& m:independent.slots)if(m.v7.image_index!=RW_RASTER_BASE_COLOR_NONE)m.repeat_v_mm=345.f;
    const auto direct=gpu_record(independent);
    assert(std::memcmp(&direct,&independent,sizeof(direct))==0);
    for(bool allow:{false,true}){
        const auto current=gpu_rt_record(direct,allow);
        for(uint32_t j=0;j<6;++j){
            const auto& expected=(!allow&&(j==3||j==5))?disabled.slots[j]:direct.slots[j];
            assert(std::memcmp(&current.slots[j],&expected,44)==0);
        }
    }
    // Inverse Jacobian R^-1 D: positive per-axis sizes scale each
    // transformed derivative independently, preserving normalized directions.
    const float c=.8f,s=.6f;const Vec2 t{2.f,1.f},b{.25f,3.f};
    const Vec2 tr{c*t.x-s*b.x,c*t.y-s*b.y},br{s*t.x+c*b.x,s*t.y+c*b.y};
    auto norm=[](Vec2 x){const float l=std::sqrt(x.x*x.x+x.y*x.y);return Vec2{x.x/l,x.y/l};};
    for(float k:{.001f,.035f,10.f})for(Vec2 d:{tr,br}){
        auto x=norm(d),y=norm({d.x*k,d.y*k});assert(std::abs(x.x-y.x)<1e-6f&&std::abs(x.y-y.y)<1e-6f);
    }
    std::puts("S201 GPU V8 record packing, disabled routes, independent axis retention and derivative direction PASS");
}
