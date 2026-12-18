#include "../rt6_normal_guide_format_probe.h"
#include <cassert>
#include <cstdint>
using namespace rw_rt6_normal_guide_format;
int main(){
    static_assert(kVendorNormalEncoding==4u,"required vendor encoding 4");
    static_assert(kVendorRoughnessEncoding==1u,"required roughness 1");
    static_assert(!diagnostic(0u) && diagnostic(62u) && diagnostic(68u),"QA range");
    static_assert(!diagnostic(69u),"unknown QA rejected");
    for(uint32_t i=0;i<69u;++i){
        assert(selected(i)==Encoding::RGBA32F);
        assert(derivative(i)==(i>=66u && i<=68u));
    }
    assert(name(Encoding::RGBA32F)[0]=='R');
    return 0;
}
