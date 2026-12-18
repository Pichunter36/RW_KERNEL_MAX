#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/typed_texture/rw_bc45_probe_tolerance.h"
#include <cassert>
#include <cstdio>
#include <limits>
using namespace rw_bc45_probe;
int main() {
    const float observed=0.00915542f;
    const float wide=point_tolerance(210,0,4);
    assert(wide>0.0247f && wide<0.0248f);
    assert(within(observed,wide));
    assert(!within(0.03f,wide));
    assert(!within(observed,point_tolerance(210,200,4)));
    assert(!within(observed,point_tolerance(210,0,0)));
    assert(!within(observed,point_tolerance(0,200,7)));
    assert(!within(observed,point_tolerance(100,100,4)));
    assert(!within(observed,midpoint_tolerance(wide,wide,false,0,0)));
    assert(!within(observed,midpoint_tolerance(wide,wide,true,1,1)));
    const float narrow=point_tolerance(100,90,4);
    const float mid=midpoint_tolerance(wide,narrow,true,.4f,.5f);
    assert(mid>wide*.5f && mid<wide);
    assert(!within(std::numeric_limits<float>::quiet_NaN(),wide));
    assert(!within(std::numeric_limits<float>::infinity(),wide));
    // Check all endpoint pairs and both palette modes: exact entries remain strict.
    unsigned cases=0;
    for(unsigned a=0;a<256;++a)for(unsigned b=0;b<256;++b)for(unsigned i=0;i<8;++i) {
        const float t=point_tolerance(static_cast<uint8_t>(a),static_cast<uint8_t>(b),i);
        if(i<2 || a==b || (a<=b && i>=6)) assert(t==float_slack);
        else { assert(t>float_slack && t<.0301f); }
        ++cases;
    }
    std::printf("[PASS] BC45 probe bounds: %u palette entries; reported failure accepted, strict negative cases rejected\n",cases);
}
