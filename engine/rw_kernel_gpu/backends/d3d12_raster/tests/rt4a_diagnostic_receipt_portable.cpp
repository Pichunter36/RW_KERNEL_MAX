#include "../rw_raster_rt3d_diagnostic.h"
#include <cassert>
#include <cstring>
#include <cstdint>
#include <limits>
#include <string>
#include <iostream>

static void contains(const char* text,const char* fragment){
    assert(text!=nullptr && std::strstr(text,fragment)!=nullptr);
}

int main(){
    char diagnostic[128]{};
    // Reproduce the exact RT4A symptom: 3 timings made the last field vanish.
    assert(rw_raster_rt3d_diagnostic::format(diagnostic,15.480,1,0,1,1));
    contains(diagnostic,"RW_RASTER_PRESENT_READY;");
    contains(diagnostic,"gpuBeautyMs=15.480;");
    contains(diagnostic,"rt3dSamples=1;");
    contains(diagnostic,"nrdFrameIndex=0;");
    contains(diagnostic,"nrdHistoryReset=1;");
    contains(diagnostic,"nrdGpuDispatches=1");
    assert(std::strlen(diagnostic)<sizeof(diagnostic));

    // Exercise the actual 8-frame receipt pattern accepted by RT3D.
    const unsigned frames[8]={0,1,2,3,4,0,1,0};
    const unsigned reset[8]={1,0,0,0,0,1,0,1};
    const unsigned path[8]={1,2,3,1,1,1,2,1};
    for(unsigned i=0;i<8;++i){
        assert(rw_raster_rt3d_diagnostic::format(diagnostic,15.5,path[i],frames[i],reset[i],i+1u));
        contains(diagnostic,("nrdGpuDispatches="+std::to_string(i+1u)).c_str());
        contains(diagnostic,("nrdFrameIndex="+std::to_string(frames[i])).c_str());
        contains(diagnostic,("nrdHistoryReset="+std::to_string(reset[i])).c_str());
    }
    // Overflow must fall back to the exact full mandatory receipt, not a
    // clipped last token, even when every counter has ten decimal digits.
    constexpr auto maximum=std::numeric_limits<std::uint32_t>::max();
    assert(rw_raster_rt3d_diagnostic::format(diagnostic,1e200,maximum,maximum,maximum,maximum));
    contains(diagnostic,"RW_RASTER_PRESENT_READY;");
    contains(diagnostic,"rt3dSamples=4294967295;");
    contains(diagnostic,"nrdFrameIndex=4294967295;");
    contains(diagnostic,"nrdHistoryReset=4294967295;");
    contains(diagnostic,"nrdGpuDispatches=4294967295");
    assert(std::strlen(diagnostic)<sizeof(diagnostic));
    std::cout<<"[PASS] RC83_RT4A_RT3D_RECEIPT_128_BYTE_ABI_PORTABLE\n";
}
