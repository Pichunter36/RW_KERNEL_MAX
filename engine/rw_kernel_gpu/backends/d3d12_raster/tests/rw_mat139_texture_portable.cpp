#include "../rw_raster_base_color_texture.h"
#include "../rw_raster_autosmooth.h"
#include <cassert>
#include <cstdio>
#include <limits>
int main(){
    static_assert(sizeof(RwRasterBaseColorImageV1)==32);
    static_assert(sizeof(RwRasterBaseColorMapV1)==8);
    static_assert(sizeof(RwRasterBaseColorSetV1)==32);
    // NPOT 3x5 -> 1x2 -> 1x1, exact compiler footprints incl final row padding.
    std::vector<uint8_t> bytes(2304u,0u);
    RwRasterBaseColorImageV1 image{3,5,3,0,uint64_t(bytes.size()),bytes.data()};
    assert(rw_base_color::layout(image));assert(rw_base_color::texels_valid(image));
    RwRasterBaseColorMapV1 maps[]={{0,100.f},{RW_RASTER_BASE_COLOR_NONE,0.f},{0,250.f}};
    RwRasterBaseColorSetV1 set{sizeof(set),RW_RASTER_BASE_COLOR_ABI_V1,1,3,&image,maps};
    assert(rw_base_color::valid(set,3));assert(!rw_base_color::valid(set,2));
    maps[1].repeat_mm=1;assert(!rw_base_color::valid(set,3));maps[1].repeat_mm=0;
    maps[0].image_index=1;assert(!rw_base_color::valid(set,3));maps[0].image_index=0;
    maps[2].repeat_mm=0;assert(!rw_base_color::valid(set,3));maps[2].repeat_mm=250;
    image.byte_count--;assert(!rw_base_color::valid(set,3));image.byte_count++;
    image.mip_count=2;assert(!rw_base_color::valid(set,3));image.mip_count=3;
    float nan=std::numeric_limits<float>::quiet_NaN();std::memcpy(bytes.data()+2048,&nan,4);
    assert(!rw_base_color::texels_valid(image));std::memset(bytes.data()+2048,0,4);
    // V2 accepts independent repeat/channel slots and keeps V1 compatibility.
    static_assert(sizeof(RwRasterMaterialMapV2)==12);
    static_assert(sizeof(RwRasterMaterialInstanceV2)==48);
    static_assert(sizeof(RwRasterMaterialSetV2)==32);
    std::vector<RwRasterMaterialInstanceV2> upgraded;
    auto multi=rw_base_color::upgrade(set,upgraded);
    assert(rw_base_color::valid(multi,3));
    assert(upgraded[0].slots[0].image_index==0&&upgraded[0].slots[1].image_index==RW_RASTER_BASE_COLOR_NONE);
    upgraded[1].slots[1]={0,50.f,1};upgraded[1].slots[2]={0,125.f,3};upgraded[1].slots[3]={0,500.f,2};
    assert(rw_base_color::valid(multi,3));
    upgraded[1].slots[2].channel=4;assert(!rw_base_color::valid(multi,3));upgraded[1].slots[2].channel=3;
    upgraded[0].slots[0].channel=1;assert(!rw_base_color::valid(multi,3));upgraded[0].slots[0].channel=0;
    upgraded[2].slots[3].channel=1;assert(!rw_base_color::valid(multi,3));upgraded[2].slots[3].channel=0;
    upgraded[1].slots[1].repeat_mm=0;assert(!rw_base_color::valid(multi,3));upgraded[1].slots[1].repeat_mm=50;
    multi.abi_version=RW_RASTER_BASE_COLOR_ABI_V1;assert(!rw_base_color::valid(multi,3));multi.abi_version=RW_RASTER_MATERIAL_ABI_V2;
    assert(rw_base_color::valid(multi,3));
    // V3 adds normal RGB without changing the V1/V2 layouts.
    static_assert(sizeof(RwRasterMaterialInstanceV3)==60);
    static_assert(sizeof(RwRasterMaterialSetV3)==32);
    std::vector<RwRasterMaterialInstanceV3> normalStorage;
    auto normalSet=rw_base_color::upgrade(multi,normalStorage);
    assert(rw_base_color::valid(normalSet,3));
    assert(normalStorage[1].slots[2].channel==3&&normalStorage[1].slots[4].image_index==RW_RASTER_BASE_COLOR_NONE);
    normalStorage[2].slots[4]={0,125.f,0};assert(rw_base_color::valid(normalSet,3));
    normalStorage[2].slots[4].channel=1;assert(!rw_base_color::valid(normalSet,3));normalStorage[2].slots[4].channel=0;
    normalStorage[2].slots[4].repeat_mm=0;assert(!rw_base_color::valid(normalSet,3));normalStorage[2].slots[4].repeat_mm=125;
    normalSet.abi_version=RW_RASTER_MATERIAL_ABI_V2;assert(!rw_base_color::valid(normalSet,3));normalSet.abi_version=RW_RASTER_MATERIAL_ABI_V3;
    assert(rw_base_color::valid(normalSet,3));
    // Render-only per-corner UV0: 1000 mm = one UV unit, shared face diagonal
    // receives identical chart; hard normal and triangle order preserved.
    float xyz[]={0,0,0,1000,0,0,1000,1000,0,0,1000,0};uint32_t idx[]={0,1,2,0,2,3};
    auto m=rw_raster_autosmooth::build(xyz,4,idx,6);
    assert(m.vertices.size()==6&&m.indices[5]==5);
    assert(m.vertices[1].uv_metric[0]==1.f&&m.vertices[2].uv_metric[1]==-1.f);
    assert(m.vertices[0].uv_metric[0]==m.vertices[3].uv_metric[0]);
    assert(m.vertices[2].uv_metric[0]==m.vertices[4].uv_metric[0]&&m.vertices[2].uv_metric[1]==m.vertices[4].uv_metric[1]);
    auto v=rw_raster_autosmooth::metric_uv0(xyz+6,{1.,0.,0.});assert(v[0]==1.f&&v[1]==0.f);
    std::puts("[PASS] MAT139/140/141 native packet bounds, mip layout, normalized texels, metric UV0");
}
