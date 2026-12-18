#pragma once
#include "rw_raster_base_color_texture.h"
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <vector>
namespace rw_raster_material_records {
// S158: one immutable V7 record array, consumed by primary and reflected
// Beauty. Per-draw SRV selects one element; reflection SRV spans the array.
constexpr uint32_t first_texture_slot=2u, texture_slots=6u;
constexpr uint32_t map_slot=first_texture_slot+texture_slots, descriptor_count=map_slot+1u;
constexpr uint32_t root_constant_dwords=57u, map_enable_dword=51u, emission_dword=52u, dynamic_owner_dword=56u;
static_assert(sizeof(RwRasterMaterialMapV6)==40u &&
    offsetof(RwRasterMaterialMapV6,image_index)==0u &&
    offsetof(RwRasterMaterialMapV6,repeat_mm)==4u &&
    offsetof(RwRasterMaterialMapV6,channel)==8u &&
    offsetof(RwRasterMaterialMapV6,factor)==12u && offsetof(RwRasterMaterialMapV6,bias)==16u &&
    offsetof(RwRasterMaterialMapV6,cos_rotation)==20u && offsetof(RwRasterMaterialMapV6,sin_rotation)==24u &&
    offsetof(RwRasterMaterialMapV6,offset_u)==28u && offsetof(RwRasterMaterialMapV6,offset_v)==32u && offsetof(RwRasterMaterialMapV6,address_mode)==36u &&
    sizeof(RwRasterMaterialInstanceV7)==240u &&
    offsetof(RwRasterMaterialInstanceV7,slots)==0u,
    "V7 material record layout must match structured HLSL");
static_assert(map_enable_dword+1u==emission_dword && emission_dword+4u==dynamic_owner_dword && dynamic_owner_dword+1u==root_constant_dwords && descriptor_count==9u);
// t9..t17 VM, t18 indexed property table, t19..t130 shared indexed image bank.
// The bank is a single heap suffix, not one bank per material owner.
constexpr uint32_t property_index_offset=9u, property_image_offset=10u;
constexpr uint32_t property_image_count=rw_material_resources::image_limit;
constexpr uint32_t dynamic_descriptor_count=property_image_offset+property_image_count;
constexpr uint32_t heap_count(uint32_t tables) noexcept {return descriptor_count*tables+dynamic_descriptor_count;}
constexpr uint64_t descriptor_offset(uint32_t instance) noexcept {
    return uint64_t(instance)*descriptor_count;
}
template<class Record> struct MapKeyT {
    std::vector<Record> records;
    bool matches(const Record* maps,size_t count) const noexcept {
        return maps&&count&&records.size()==count&&
            std::memcmp(records.data(),maps,count*sizeof(*maps))==0;
    }
    void capture(const Record* maps,size_t count){records.assign(maps,maps+count);}
    void reset(){std::vector<Record>().swap(records);}
};
using MapKey=MapKeyT<RwRasterMaterialInstanceV7>;
using LegacyMapKey=MapKeyT<RwRasterMaterialInstanceV6>;
}
