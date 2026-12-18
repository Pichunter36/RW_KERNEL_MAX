#pragma once
// RC83 RT3D: bounded CPU QA metrics over a FENCED readback in the standalone
// native proof only. NEVER used in the production GPU presenter/renderer.
#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <stdexcept>
namespace rw_rt3d {
struct FrameMetrics final {
    double luminanceMean=0.0;
    double luminanceVariance=0.0;
    double temporalMeanAbsoluteError=0.0;
    double saturatedFraction=0.0;
};
inline FrameMetrics measure(const uint8_t* rgba,size_t bytes,
                            const uint8_t* previous=nullptr,size_t previousBytes=0){
    if(!rgba||bytes<8||bytes%4u!=0u||(previous&&(previousBytes!=bytes)))
        throw std::invalid_argument("RC83_RT3D_BAD_QA_FRAME");
    const size_t count=bytes/4u;
    double mean=0.,square=0.,delta=0.,saturated=0.;
    for(size_t pixel=0;pixel<count;++pixel){
        const size_t i=pixel*4u;
        const double y=(0.2126*double(rgba[i])+0.7152*double(rgba[i+1])+
                        0.0722*double(rgba[i+2]))/255.0;
        mean+=y;square+=y*y;
        if(rgba[i]==255||rgba[i+1]==255||rgba[i+2]==255)saturated+=1.0;
        if(previous){
            delta+=(std::abs(int(rgba[i])-int(previous[i]))+
                    std::abs(int(rgba[i+1])-int(previous[i+1]))+
                    std::abs(int(rgba[i+2])-int(previous[i+2])))/(3.0*255.0);
        }
    }
    const double n=double(count);mean/=n;
    return {mean,std::max(0.0,square/n-mean*mean),delta/n,saturated/n};
}
} // namespace rw_rt3d
