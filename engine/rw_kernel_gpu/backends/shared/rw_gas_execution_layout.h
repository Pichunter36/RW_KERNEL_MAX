#pragma once
// S236 private descriptor projection. Preserve ordinary root layout; candidate
// GAS is one additional SRV, not a second VM/image bank. No wire changes.
#include "../d3d12_raster/rw_raster_material_records.h"
#include "../rt_beauty/rw_rt_material_maps.h"
#include "../d3d12_raster/rw_beauty_reflection_maps.h"
#include <stdexcept>
namespace rw_gas_execution::layout {
struct Range {uint32_t first,count;};
struct Table {uint32_t count;Range vm_index,fixed,gas;};
constexpr bool inside(Range a,uint32_t count) noexcept{return a.first<=count&&a.count<=count-a.first;}
constexpr bool disjoint(Range a,Range b) noexcept{return a.first+a.count<=b.first||b.first+b.count<=a.first;}
constexpr bool valid(Table t) noexcept{return t.vm_index.count==10u&&t.fixed.count==rw_material_resources::image_limit&&t.gas.count==1u&&inside(t.vm_index,t.count)&&inside(t.fixed,t.count)&&inside(t.gas,t.count)&&disjoint(t.vm_index,t.fixed)&&disjoint(t.vm_index,t.gas)&&disjoint(t.fixed,t.gas);}
constexpr uint32_t raster_root_dwords=rw_raster_material_records::root_constant_dwords+1u+2u+1u;
// b2 root CBV (2 DWORD), never four root constants (would exceed 64).
constexpr uint32_t raster_context_root_dwords=raster_root_dwords+2u;
constexpr uint32_t raster_dynamic_count(bool context) noexcept{return rw_raster_material_records::dynamic_descriptor_count+(context?1u:0u);}
constexpr uint32_t dxr_dynamic_count(bool context) noexcept{return 10u+(context?1u:0u);}
constexpr Table raster(uint32_t tables) noexcept{
 const uint32_t start=rw_raster_material_records::descriptor_count*tables;
 return {start+raster_dynamic_count(true),{start,10u},{start+10u,rw_material_resources::image_limit},{start+raster_dynamic_count(false),1u}};
}
constexpr Table dxr() noexcept{return {rw_rt_material_maps::heap_count+1u,{rw_rt_material_maps::dynamic_srv,10u},{rw_rt_material_maps::descriptor_start+1u,rw_material_resources::image_limit},{rw_rt_material_maps::heap_count,1u}};}
constexpr bool same(Range a,Range b)noexcept{return a.first==b.first&&a.count==b.count;}
constexpr bool same(Table a,Table b)noexcept{return a.count==b.count&&same(a.vm_index,b.vm_index)&&same(a.fixed,b.fixed)&&same(a.gas,b.gas);}
// Reflection reuses t13..t134; t135 is the existing regional surface projection, t136 GAS.
constexpr Table reflection() noexcept{return {137u,{rw_beauty_reflection_maps::dynamic_slot,10u},{rw_beauty_reflection_maps::image_slot,rw_material_resources::image_limit},{136u,1u}};}
// Render-target guides are not material-bank descriptors. Only the private
// Reflection post root/heap extends the existing staging table by two SRVs.
constexpr uint32_t reflection_frames_slot=137u,reflection_weights_slot=138u,reflection_post_count=139u;
static_assert(reflection().count==reflection_frames_slot&&reflection_weights_slot+1u==reflection_post_count);
constexpr bool target_table(Table t)noexcept{
 if(!valid(t))return false;
 if(same(t,dxr())||same(t,reflection()))return true;
 const auto first=t.vm_index.first;const auto stride=rw_raster_material_records::descriptor_count;
 return first%stride==0u&&first/stride>=1u&&first/stride<=20000u&&same(t,raster(first/stride));
}
static_assert(raster_root_dwords==61u&&raster_context_root_dwords==63u);
static_assert(valid(raster(1))&&valid(raster(20000))&&valid(dxr())&&valid(reflection()));
static_assert(rw_beauty_reflection_maps::descriptor_count==135u&&reflection().vm_index.first+reflection().vm_index.count==135u);
static_assert(raster(1).gas.first==131u&&dxr().gas.first==rw_rt_material_maps::property_index_srv+1u);
static_assert(rw_rt_material_maps::first_register+rw_rt_material_maps::descriptor_count-1u==125u&&126u+dxr_dynamic_count(true)-1u==136u);
inline Table checked_raster(uint32_t tables){if(!tables||tables>20000u)throw std::runtime_error("RW_GAS_DESCRIPTOR_TABLE_LIMIT");return raster(tables);}
}
