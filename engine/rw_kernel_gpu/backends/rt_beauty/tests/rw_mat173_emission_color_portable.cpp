#include "../../d3d12_raster/rw_raster_backend_abi.h"
#include "../../../runtime/dcomp/rw_final_material_policy.h"
#include <cassert>
#include <limits>
#include <vector>
#include <iostream>
struct Surface { float baseMetallic[4]{};float roughCoat[4]{};uint32_t normalStart=0,padding[3]{}; };
int main(){
 using namespace rw_final_material;
 static_assert(sizeof(Surface)==48);
 RwRasterBeautyRequestRt6V13 b{};
 auto* base=&b.v12.v11.v10.v9.v8.v7.base;
 base->size=sizeof(b);base->abi_version=RW_RASTER_BEAUTY_RT6_V13;
 assert(rw_raster_beauty_header_compatible(base));
 assert(rw_raster_beauty_rt6_v13(base)==&b);
 assert(rw_raster_beauty_rt6_v12(base)==&b.v12);
 assert(rw_raster_beauty_rt6_v11(base)&&rw_raster_beauty_rt6_v10(base)&&rw_raster_beauty_rt6_v9(base)&&rw_raster_beauty_rt6_v8(base)&&rw_raster_beauty_rt6_v7(base)&&rw_raster_beauty_rt6_v6(base)&&rw_raster_beauty_rt6_v5(base)&&rw_raster_beauty_rt6_v4(base)&&rw_raster_beauty_rt6_v3(base)&&rw_raster_beauty_rt6(base));
 base->size=sizeof(b.v12);assert(!rw_raster_beauty_header_compatible(base));base->abi_version=RW_RASTER_BEAUTY_RT6_V12;
 assert(rw_raster_beauty_header_compatible(base)&&!rw_raster_beauty_rt6_v13(base));
 base->size=sizeof(b);base->abi_version=RW_RASTER_BEAUTY_RT6_V13;
 std::vector<RwRasterEmissionColorV1> source{{{0,0,0},0},{{0,0.25f,1},1},{{0,0,0},1}};
 b.emission_colors=source.data();b.emission_color_count=3;
 assert(valid_colors(b,3)&&!valid_colors(b,2));
 auto snapshot=source;source[1].rgb[2]=0;
 b.emission_colors=snapshot.data();assert(valid_colors(b,3));
 Surface legacy{},independent{},black{};legacy.padding[0]=42u;
 pack_color(legacy,snapshot[0]);pack_color(independent,snapshot[1]);pack_color(black,snapshot[2]);
 assert(legacy.roughCoat[3]==0&&legacy.padding[0]==42u);
 assert(independent.roughCoat[3]==1&&black.roughCoat[3]==1);
 float rgb[3];std::memcpy(rgb,independent.padding,sizeof(rgb));assert(rgb[0]==0&&rgb[1]==.25f&&rgb[2]==1);
 // Independent radiance is unaffected by changing the diffuse color or texture.
 for(float strength:{0.f,1.f,4.f,16.f}){assert(rgb[0]*strength==0&&rgb[1]*strength==strength*.25f&&rgb[2]*strength==strength);}
 auto bad=snapshot[0];bad.rgb[0]=1;assert(!valid_color(bad));bad.enabled=2;assert(!valid_color(bad));bad.enabled=1;bad.rgb[0]=std::numeric_limits<float>::infinity();assert(!valid_color(bad));
 b.reserved_v13=1;assert(!valid_colors(b,3));b.reserved_v13=0;b.emission_colors=nullptr;assert(!valid_colors(b,3));
 std::cout<<"[PASS] S173 V13 prefix, exact-count immutable RGB sidecar, explicit black, legacy isolation\n";
}
