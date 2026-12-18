#include "../rw_rt_reconstruction_contract.h"
#include <cassert>
#include <cstdint>
#include <limits>
int main(){
    using namespace rw_rt_reconstruction;
    static_assert(kRawFp32View==107);
    static_assert(from_view(0)==Backend::Relax);
    static_assert(from_view(105)==Backend::Reblur);
    static_assert(from_view(106)==Backend::RwSpatial);
    static_assert(from_view(107)==Backend::RawFp32);
    static_assert(external(Backend::Relax) && external(Backend::Reblur));
    static_assert(!external(Backend::RwSpatial) && !external(Backend::RawFp32));
    constexpr std::uint32_t sky=0xFFFFFFFFu;
    constexpr std::uint32_t idCylinder=13,idBlock=24;
    assert(idCylinder!=idBlock && sky!=idCylinder && sky!=idBlock);
    return 0;
}
