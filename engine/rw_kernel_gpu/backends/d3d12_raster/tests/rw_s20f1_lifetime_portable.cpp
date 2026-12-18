// S20F_1 portable C++17 tests for risk classification and recording masks.
#include "../rw_s20f1_lifetime_graph.h"
#include <cassert>
#include <string_view>
using namespace rw_s20f1;
int main(){
    static_assert(has_prefix("rt.aov7","rt."));
    static_assert(!has_prefix("raster.color","rt."));
    static_assert(std::string_view(backend(0))=="NVIDIA_RELAX");
    static_assert(std::string_view(backend(1))=="NVIDIA_REBLUR");
    static_assert(std::string_view(backend(2))=="RW_SPATIAL");
    static_assert(std::string_view(backend(3))=="RAW_FP32");
    static_assert(std::string_view(signal_lifetime("rt.hdr_mean"))=="CROSS_FRAME_HISTORY");
    static_assert(std::string_view(signal_lifetime("rt.mean.diffuse"))=="CROSS_FRAME_HISTORY");
    static_assert(std::string_view(signal_lifetime("rt.identity_anchor"))=="CROSS_FRAME_HISTORY");
    static_assert(std::string_view(signal_lifetime("rt.reconstructed_diffuse"))=="FRAME_OR_EPOCH_SIGNAL_UNVERIFIED");
    static_assert(std::string_view(ownership("raster.color"))=="RASTER_SESSION");
    static_assert(!aliasing_approved("rt.validation"));
    static_assert(!aliasing_approved("rt.aov7"));
    static_assert(well_formed_mask(0,false));
    static_assert(!well_formed_mask(kRayGen,false));
    static_assert(well_formed_mask(kPresentCopy,true)); // converged frame reuse
    static_assert(!well_formed_mask(kNrdBridge,true));
    static_assert(well_formed_mask(kRayGen|kCompose|kPresentCopy,true));
    static_assert(well_formed_mask(kCompose|kPresentCopy,true));
    static_assert(!well_formed_mask(1u<<19,true));
    static_assert(std::string_view(first_binding_candidate("rt.composed"))=="COMPOSE_UAV");
    static_assert(std::string_view(last_binding_candidate("rt.composed"))=="RT_PRESENT_COPY");
    static_assert(std::string_view(first_binding_candidate("rt.hdr_mean"))=="RAYGEN_UAV");
    assert(std::string_view(allocation_lifetime("rt.sample0"))=="RETAINED_BY_RT_INTEGRATOR_UNTIL_RESET_OR_RESIZE");
}
