#include "../rt_pfc2b_metrics.h"
#include <cassert>
#include <cmath>
#include <limits>
#include <vector>
int main(){
    using namespace rw_pfc2b;
    assert(fp16_to_fp32(0x3c00u)==1.0f);
    assert(fp16_to_fp32(0xbc00u)==-1.0f);
    assert(fp16_to_fp32(0x0001u)>0.0f);
    assert(std::isinf(fp16_to_fp32(0x7c00u)));
    assert(std::isnan(fp16_to_fp32(0x7e00u)));
    assert(std::fabs(luminance(1,1,1)-1.0f)<1.e-6f);
    const auto s=summarize({0.0f,1.0f,2.0f,10.0f,100.0f,101.0f,
       -1.0f,std::numeric_limits<float>::quiet_NaN()});
    assert(s.total==8&&s.finite==7&&s.nonfinite==1&&s.negative==1);
    assert(s.above1==4&&s.above10==2&&s.above100==1);
    assert(s.min==-1.0&&s.max==101.0&&s.mean>30.0&&s.p99==100.0);
    const auto empty=summarize({std::numeric_limits<float>::infinity()});
    assert(empty.finite==0&&empty.nonfinite==1&&empty.mean==0.0);
}
