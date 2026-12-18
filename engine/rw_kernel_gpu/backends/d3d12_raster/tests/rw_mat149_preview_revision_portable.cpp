#include "../../../adapters/raster_dcomp/rw08_preview_texture_revision.h"
#include <cassert>
#include <cstdio>
static std::vector<uint8_t> pixels(uint32_t size){
    uint64_t n=0;for(uint32_t w=size;;w/=2){n=rw_base_color::align(n,512)+rw_base_color::align(uint64_t(w)*16,256)*w;if(w==1)break;}
    return std::vector<uint8_t>(size_t(n),0);
}
int main(){
    auto a=pixels(128),b=pixels(512),c=pixels(512);
    RwRasterBaseColorImageV1 i{128,128,8,0,a.size(),a.data()};
    RwRasterMaterialInstanceV6 map{};for(auto& m:map.slots)m={RW_RASTER_BASE_COLOR_NONE,0,0};map.slots[0]={0,100,0};
    RwRasterMaterialSetV6 set{sizeof(set),RW_RASTER_MATERIAL_ABI_V6,1,1,&i,&map};
    rw08_preview::TextureRevision r;
    const auto empty=r.update(nullptr),small=r.update(&set);assert(small>empty&&r.update(&set)==small);
    map.slots[0].repeat_mm=250;assert(r.update(&set)==small);
    map.slots[0].factor=.5f;map.slots[0].bias=.25f;assert(r.update(&set)==small);
    i={512,512,10,0,b.size(),b.data()};const auto large=r.update(&set);assert(large>small&&r.update(&set)==large);
    i.bytes=c.data();assert(r.update(&set)==large); // address is not identity
    c[3]=0x3f;const auto edited=r.update(&set);assert(edited>large); // equal dimensions, new texels
    i={128,128,8,0,a.size(),a.data()};assert(r.update(&set)>edited);
    const auto unbound=r.update(nullptr);assert(r.update(nullptr)==unbound&&r.update(&set)>unbound);
    auto bad=set;bad.image_count=17;bool rejected=false;try{r.update(&bad);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
    r.reset();assert(r.update(nullptr)==1&&r.update(&set)==2);
    std::puts("[PASS] MAT149 exact preview image revision 128/512/same-size/rebind/reset");
}
