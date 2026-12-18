#include "../rw_raster_material_records.h"
#include "../rw_beauty_reflection_cache.h"
#include "../../rt_beauty/rw_rt_material_maps.h"
#include <cassert>
#include <iostream>
using namespace rw_raster_material_records;
int main(){
    static_assert(root_constant_dwords+4u==61u);
    static_assert(map_slot==8u && descriptor_count==9u);
    static_assert(dynamic_descriptor_count==122u && property_index_offset==9u && property_image_offset==10u && property_image_count==112u);
    static_assert(heap_count(1u)==131u && heap_count(20000u)==180122u);
    static_assert(descriptor_offset(3u)+property_image_offset+property_image_count==heap_count(3u));
    static_assert(descriptor_offset(19999u)+map_slot==179999u);
    RwRasterMaterialInstanceV7 m[3]{};
    for(auto& row:m)for(auto& slot:row.slots)slot={UINT32_MAX,0.f,0u};
    m[0].slots[0]={0u,100.f,0u};m[0].slots[2]={1u,200.f,3u};
    m[1].slots[4]={2u,50.f,0u};m[1].slots[3]={1u,250.f,1u};
    // Primary descriptor FirstElement selects one record; reflected descriptor
    // spans the same bytes. Check per-slot raw layout against DXR projection.
    const auto* bytes=reinterpret_cast<const unsigned char*>(m);
    for(uint32_t i=0;i<3u;++i){
        assert(descriptor_offset(i)+map_slot<descriptor_offset(i+1u));
        RwRasterMaterialInstanceV7 primary{};
        std::memcpy(&primary,bytes+i*sizeof(primary),sizeof(primary));
        assert(std::memcmp(&primary,&m[i],sizeof(primary))==0);
        const auto dxr=rw_rt_material_maps::project(primary);
        for(uint32_t j=0;j<6u;++j){
            if(j==3u||j==5u){assert(dxr.slots[j].image_index==UINT32_MAX);continue;}
            assert(std::memcmp(&dxr.slots[j],&primary.slots[j],sizeof(primary.slots[j]))==0);
        }
    }
    MapKey key;assert(!key.matches(m,3));key.capture(m,3);assert(key.matches(m,3));
    m[0].slots[2].channel=1u;assert(!key.matches(m,3));key.capture(m,3);
    m[1].slots[4].repeat_mm=99.f;assert(!key.matches(m,3));key.capture(m,3);
    m[0].slots[0]={UINT32_MAX,0.f,0u};assert(!key.matches(m,3));key.capture(m,3);
    std::swap(m[0],m[1]);assert(!key.matches(m,3));key.capture(m,3);
    assert(!key.matches(m,2));assert(!key.matches(nullptr,3));key.reset();assert(!key.matches(m,3));
    std::cout<<"MAT158 V7 record layout, descriptor indexing, DXR projection, exact cache PASS\n";
}
