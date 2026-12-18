#include "../rt3d_quality_metrics.h"
#include <cassert>
#include <cmath>
#include <cstdio>
#include <stdexcept>
int main(){
    const uint8_t rgba[]={0,0,0,255,255,255,255,255};
    const uint8_t changed[]={0,0,0,255,128,128,128,255};
    const auto metric=rw_rt3d::measure(rgba,sizeof(rgba),changed,sizeof(changed));
    assert(std::abs(metric.luminanceMean-0.5)<1e-9);
    assert(std::abs(metric.luminanceVariance-0.25)<1e-9);
    assert(std::abs(metric.saturatedFraction-0.5)<1e-9);
    assert(metric.temporalMeanAbsoluteError>0.2&&metric.temporalMeanAbsoluteError<0.3);
    try { (void)rw_rt3d::measure(nullptr,sizeof(rgba));assert(false); }
    catch(const std::invalid_argument&){ }
    std::puts("[PASS] RC83_RT3D_QA_METRICS_PORTABLE");
}
