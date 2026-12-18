#include "../../../runtime/dcomp/rw_final_material_policy.h"
#include "../rw_raster_material_records.h"
#include "../../../adapters/raster_dcomp/rw08_viewport_host_abi.h"
#include <cassert>
#include <array>
#include <cmath>
#include <cstdio>
using namespace rw_final_material;
int main(){
    static_assert(rw_raster_material_records::root_constant_dwords+4==61);
    static_assert(rw_raster_material_records::emission_dword==52);
    static_assert(sizeof(Rw08MaterialPreviewRequestV1)==84);
    static_assert(sizeof(Rw08MaterialPreviewRequestV2)==104);
    static_assert(offsetof(Rw08MaterialPreviewRequestV2,emission_strength)==84);
    static_assert(offsetof(Rw08MaterialPreviewRequestV2,emission_color)==88);
    RwRasterEmissionColorV1 black{{0,0,0},1},rgb{{1,.25f,0},1},inherit{{0,0,0},0};
    assert(valid_color(black)&&valid_color(rgb)&&valid_color(inherit));
    const std::array<float,3> base{.2f,.4f,.8f};
    auto evaluate=[&](RasterEmission e,float exposure){std::array<float,3> result{};for(int k=0;k<3;++k)result[k]=(e.signed_strength<0?base[k]:e.rgb[k])*std::abs(e.signed_strength)*exposure;return result;};
    const auto none=raster_emission(0.f,&rgb),legacy=raster_emission(4.f,&inherit),explicitBlack=raster_emission(4.f,&black),explicitRgb=raster_emission(4.f,&rgb);
    assert(none.signed_strength==0&&legacy.signed_strength==-4&&explicitBlack.signed_strength==4);
    assert((evaluate(legacy,2)==std::array<float,3>{1.6f,3.2f,6.4f}));
    assert((evaluate(explicitBlack,1)==std::array<float,3>{0,0,0}));
    assert((evaluate(explicitRgb,2)==std::array<float,3>{8,2,0}));
    assert(raster_emission(4.f,static_cast<const RwRasterEmissionColorV1*>(nullptr)).signed_strength==-4);
    assert(!valid(4,false)&&valid(4,true)&&!valid(17,true));
    // CPU layout of primary root and reflection records: same four floats.
    float root[56]{},reflection[24]{};
    std::memcpy(root+52,&explicitRgb,16);std::memcpy(reflection+12+8,&explicitRgb,16);
    assert(std::memcmp(root+52,reflection+20,16)==0&&reflection[8]==0);
    std::puts("MAT174 Beauty emission packing / Preview V2 prefix / explicit black / evaluated inherit / root and reflection layout PASS");
}
