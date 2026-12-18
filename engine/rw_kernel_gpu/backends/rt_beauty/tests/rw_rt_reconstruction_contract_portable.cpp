#include "../rw_rt_reconstruction_contract.h"
#include <cassert>
int main(){
    using namespace rw_rt_reconstruction;
    assert(from_view(0)==Backend::Relax);
    assert(from_view(105)==Backend::Reblur);
    assert(from_view(106)==Backend::RwSpatial);
    assert(from_view(107)==Backend::RawFp32);
    assert(external(Backend::Relax) && external(Backend::Reblur));
    assert(!external(Backend::RwSpatial) && !external(Backend::RawFp32));
    assert(kReblurHitA==3000.0f && kReblurHitB==0.1f && kReblurHitC==20.0f);
    return 0;
}
