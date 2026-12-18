#include "../rt_rr_guide_binding.h"
#include "../rt_rr_validity_stats.h"
#include <cassert>
#include <cstdio>
int main(){
    using namespace rw_rr_guide_binding;
    static_assert(kTextureSrvs==6 && kMaterialSrv==6 && kPrimaryMaterialSrv==7 && kPrimaryCoatSrv==8 && kInputTextures==8 && kSrvCount==9);
    static_assert(kMaterialCountWord==27 && kConstantWords==44 && kSurfaceStride==48);
    assert(valid_material_extent(11,528));
    assert(!valid_material_extent(11,480));
    assert(!valid_material_extent(11,529));
    assert(!valid_material_extent(0,0));
    assert(!valid_material_extent(0xffffffffu,48));
    // Row pitch padding is not pixel data; flags may overlap.
    const uint32_t padded[2][8]={{3,11,4,16,32,64,0xffffffffu,0xffffffffu},
        {128,257,512,0,6,1,0xffffffffu,0xffffffffu}};
    const auto s=rw_rr_validity::count(padded,6,2,sizeof(padded[0]));
    assert(s.pixels==12 && s.primary==4 && s.motion==3 && s.sky==2 && s.spec==1 && s.missing==1);
    assert(s.badMaterialIndex==1 && s.badRadiance==1 && s.badNormal==1 && s.badDepth==1 && s.badMotion==1 && s.badMaterial==1);
    assert(rw_rr_validity::count(padded,6,2,4).pixels==0);
    std::puts("[PASS] bounded material extent and row-pitched validity counters");
}
