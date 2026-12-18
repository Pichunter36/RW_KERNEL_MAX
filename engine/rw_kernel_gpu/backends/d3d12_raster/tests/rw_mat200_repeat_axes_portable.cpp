#include "../rw_material_repeat_axes_v8.h"
#include <algorithm>
#include <cassert>
#include <cstdio>
#include <limits>
using namespace rw_material_repeat_axes;
static bool close(float x,float y,float eps=1.e-4f){return std::abs(x-y)<=eps*std::max(1.f,std::abs(y));}
static void eq(Vec2 a,Vec2 b){assert(close(a.x,b.x)&&close(a.y,b.y));}
int main(){
    uint8_t bytes[256]{};
    RwRasterBaseColorImageV1 image{1,1,1,0,sizeof(bytes),bytes};
    RwRasterMaterialInstanceV7 old[2]{};
    for(auto& i:old)for(auto& m:i.slots)m={0,100.f,0,1.f,0.f,1.f,0.f,0.f,0.f,0};
    old[1].slots[5]={RW_RASTER_BASE_COLOR_NONE,0.f,0};
    old[0].slots[2].channel=2;old[0].slots[3].factor=-.5f;old[0].slots[3].bias=.75f;
    old[0].slots[4].factor=.6f;old[0].slots[4].address_mode=2;
    RwRasterMaterialSetV7 v7{sizeof(v7),RW_RASTER_MATERIAL_ABI_V7,1,2,&image,old};
    std::vector<RwRasterMaterialInstanceV8> wide;RwRasterMaterialSetV8 v8{};
    assert(upgrade(v7,wide,v8)&&valid(v8,2));
    for(size_t i=0;i<2;++i)for(size_t j=0;j<6;++j){assert(std::memcmp(&old[i].slots[j],&wide[i].slots[j].v7,40)==0);assert(wide[i].slots[j].repeat_v_mm==old[i].slots[j].repeat_mm);}
    std::vector<RwRasterMaterialInstanceV7> narrow;RwRasterMaterialSetV7 restored{};
    assert(downgrade_uniform(v8,narrow,restored)&&std::memcmp(old,narrow.data(),sizeof(old))==0);
    const auto* saved=restored.maps;
    for(size_t slot=0;slot<6;++slot){wide[0].slots[slot].repeat_v_mm=200.f;assert(valid(v8,2));assert(!downgrade_uniform(v8,narrow,restored));assert(restored.maps==saved&&std::memcmp(old,narrow.data(),sizeof(old))==0);wide[0].slots[slot].repeat_v_mm=100.f;}
    auto& m=wide[0].slots[0];
    m.repeat_v_mm=200.f;m.v7.repeat_mm=50.f;m.v7.cos_rotation=0.f;m.v7.sin_rotation=1.f;m.v7.offset_u=.25f;m.v7.offset_v=-.5f;
    eq(uv_cycles(m,{.1f,.2f}),{-3.75f,0.f});
    eq(texel_delta(m,{10.f,20.f},1024,256),{-409.6f,12.8f});
    // Compare analytical affine and finite-difference gradients for general rotation.
    m.v7.cos_rotation=.8f;m.v7.sin_rotation=.6f;
    for(const Vec2 p: {Vec2{.2f,.7f},Vec2{-.4f,.03f},Vec2{0.f,0.f}}){
        eq(uv_cycles(m,p),{(.8f*p.x-.6f*p.y)/.05f+.25f,(.6f*p.x+.8f*p.y)/.2f-.5f});
        const Vec2 d{.01f,-.02f};const auto a=uv_cycles(m,p),b=uv_cycles(m,{p.x+d.x,p.y+d.y});
        eq(texel_delta(m,{d.x*1000.f,d.y*1000.f},1024,256),{(b.x-a.x)*1024.f,(b.y-a.y)*256.f});
    }
    // Offset affects values only; it must not affect footprints.
    auto d=texel_delta(m,{3.f,7.f},512,1024);m.v7.offset_u=-.8f;m.v7.offset_v=.9f;eq(d,texel_delta(m,{3.f,7.f},512,1024));
    // Equal axes preserve legacy arithmetic order exactly.
    m.repeat_v_mm=m.v7.repeat_mm;
    for(const Vec2 p:{Vec2{.234567f,-.987654f},Vec2{0.f,0.f}}){
        const auto r=rotate({p.x*(1000.f/m.v7.repeat_mm),p.y*(1000.f/m.v7.repeat_mm)},m.v7.cos_rotation,m.v7.sin_rotation);
        const Vec2 olduv{r.x+m.v7.offset_u,r.y+m.v7.offset_v};auto newuv=uv_cycles(m,p);assert(std::memcmp(&olduv,&newuv,sizeof(Vec2))==0);
    }
    assert(valid(v8,2));
    for(float bad:{0.f,-1.f,10001.f,std::numeric_limits<float>::infinity(),std::numeric_limits<float>::quiet_NaN()}){m.repeat_v_mm=bad;assert(!valid(v8,2));}
    m.repeat_v_mm=50.f;wide[1].slots[5].repeat_v_mm=1.f;assert(!valid(v8,2));wide[1].slots[5].repeat_v_mm=0.f;
    m.v7.channel=1;assert(!valid(v8,2));m.v7.channel=0;
    auto wrong=v8;wrong.abi_version=RW_RASTER_MATERIAL_ABI_V7;assert(!valid(wrong,2));wrong=v8;wrong.instance_count=20001;assert(!valid(wrong,20001));
    assert(valid(v8,2));
    auto* owned=wide.data();auto bad=v7;bad.size=0;assert(!upgrade(bad,wide,v8)&&wide.data()==owned&&v8.maps==owned);
    std::puts("S200 V8 candidate: byte parity, six-slot validation, anisotropic affine/footprint and atomic legacy rejection PASS");
}
