#include "../rw_material_image_residency.h"
#include "../rw_raster_material_records.h"
#include <cassert>
#include <iostream>
int main(){
    using rw_material_image_residency::Key;
    std::vector<uint8_t> a(256),b(256);
    RwRasterBaseColorImageV1 images[2]={{1,1,1,0,256,a.data()},{1,1,1,0,256,b.data()}};
    RwRasterMaterialInstanceV7 maps[2]{};
    for(auto& m:maps)for(auto& slot:m.slots)slot={UINT32_MAX,0.f,0u};
    maps[0].slots[0]={0u,100.f,0u};maps[0].slots[4]={1u,200.f,0u};
    maps[1]=maps[0];
    RwRasterMaterialSetV7 packet{sizeof(packet),RW_RASTER_MATERIAL_ABI_V7,2,1,images,maps};
    assert(rw_base_color::valid(packet,1));
    Key key;assert(!key.matches(packet,false));key.capture(packet,false);assert(key.matches(packet,false));
    rw_raster_material_records::MapKey mapKey;mapKey.capture(maps,1);
    maps[0].slots[0].repeat_mm=250.f;maps[0].slots[4].factor=.5f;
    maps[0].slots[4].cos_rotation=0.f;maps[0].slots[4].sin_rotation=1.f;maps[0].slots[4].offset_u=.25f;
    assert(rw_base_color::valid(packet,1));assert(key.matches(packet,false));assert(!mapKey.matches(maps,1));
    // Independent buffers with identical bytes, not pointer identity.
    auto copied=a;images[0].bytes=copied.data();assert(key.matches(packet,false));
    const float pixel=.25f;std::memcpy(copied.data(),&pixel,sizeof(pixel));assert(!key.matches(packet,false));
    images[0].bytes=a.data();assert(key.matches(packet,false));
    b.back()=1;assert(!key.matches(packet,false));b.back()=0;assert(key.matches(packet,false));
    assert(!key.matches(packet,true));packet.instance_count=2;assert(!key.matches(packet,false));packet.instance_count=1;
    images[0].width=2;assert(!key.matches(packet,false));images[0].width=1;
    // Invalid capture is atomic; cannot publish a partially populated key.
    const float invalid=2.f;std::memcpy(b.data(),&invalid,sizeof(invalid));
    bool rejected=false;try{key.capture(packet,false);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
    std::fill(b.begin(),b.end(),uint8_t(0));assert(key.matches(packet,false));
    // Ordered packet identity: swapping distinct resources must miss.
    std::memcpy(b.data(),&pixel,sizeof(pixel));key.reset();key.capture(packet,false);
    std::swap(images[0],images[1]);assert(!key.matches(packet,false));std::swap(images[0],images[1]);
    key.reset();assert(!key.matches(packet,false));key.capture(packet,true);assert(key.matches(packet,true));assert(!key.matches(packet,false));
    std::cout<<"S194 exact image residency / independent mapping records PASS\n";
}
