#include "../rw_beauty_reflection_cache.h"
#include "../rw_raster_mesh_snapshot.h"
#include <cassert>
#include <iostream>
using namespace rw_beauty_reflection_cache;
int main(){
    MapKey key;RwRasterMaterialInstanceV7 maps[2]{};
    for(auto& m:maps)for(auto& slot:m.slots)slot={RW_RASTER_BASE_COLOR_NONE,0.f,0u};
    maps[0].slots[0]={0u,100.f,0u};maps[1].slots[2]={1u,50.f,1u};
    assert(!key.matches(maps,2));key.capture(maps,2);assert(key.matches(maps,2));
    maps[0].slots[0].repeat_mm=200.f;assert(!key.matches(maps,2));
    maps[0].slots[0].repeat_mm=100.f;assert(key.matches(maps,2));
    maps[1].slots[2].channel=2u;assert(!key.matches(maps,2));
    maps[1].slots[2].channel=1u;assert(key.matches(maps,2));
    std::swap(maps[0],maps[1]);assert(!key.matches(maps,2));
    std::swap(maps[0],maps[1]);assert(key.matches(maps,2));
    assert(!key.matches(maps,1));key.reset();assert(!key.matches(maps,2));
    const uint64_t boundary=(max_retained_bytes-(2u*sizeof(RwRasterMaterialInstanceV8))*2u)/sizeof(rw_beauty_reflection_maps::CornerV3);
    assert(within_budget(boundary,2));assert(!within_budget(boundary+1,2));
    assert(!within_budget(UINT64_MAX,2));assert(!within_budget(3,UINT64_MAX));assert(!within_budget(0,2));
    float p[]{0,0,0,1,0,0,0,1,0};uint32_t idx[]{0,1,2};
    rw_raster_mesh_snapshot::Snapshot mesh;mesh.capture(p,3,idx,3);
    assert(reuse_corners(true,mesh.matches(p,3,idx,3),true,3,3));
    p[0]=0.25f;assert(!reuse_corners(true,mesh.matches(p,3,idx,3),true,3,3));
    p[0]=0;std::swap(idx[1],idx[2]);assert(!reuse_corners(true,mesh.matches(p,3,idx,3),true,3,3));
    assert(!reuse_corners(false,true,true,3,3));assert(!reuse_corners(true,true,false,3,3));
    assert(!reuse_corners(true,true,true,3,6));
    std::cout<<"MAT154 exact map key, geometry mutation and bounded retention PASS\n";
}
