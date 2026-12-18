#pragma once
// S20F_1: conservative, GPU-owned lifetime *evidence* vocabulary.
// CPU pass receipts become meaningful only AFTER the raster queue fence.
// No implicit proof of shader accesses, placed-resource eligibility or aliasing.
#include <cstdint>
#include <string_view>

namespace rw_s20f1 {
constexpr bool has_prefix(std::string_view s,std::string_view p) noexcept {
    return s.size()>=p.size()&&s.substr(0,p.size())==p;
}
enum RecordedPass : uint32_t {
    kRayGen=1u<<0, kVendorPack=1u<<1, kNrdBridge=1u<<2,
    kCompose=1u<<3, kPresentCopy=1u<<4
};
constexpr uint32_t kKnownPassMask=kRayGen|kVendorPack|kNrdBridge|kCompose|kPresentCopy;
constexpr const char* backend(uint32_t id) noexcept {
    switch(id){case 0:return "NVIDIA_RELAX";case 1:return "NVIDIA_REBLUR";
    case 2:return "RW_SPATIAL";case 3:return "RAW_FP32";default:return "UNKNOWN";}
}
constexpr const char* ownership(std::string_view name) noexcept {
    if(has_prefix(name,"rt."))return "RT_SHARED_INTEGRATOR";
    if(has_prefix(name,"raster."))return "RASTER_SESSION";
    return "UNKNOWN";
}
// Allocation lifetime and signal lifetime are DIFFERENT. Nothing can alias yet.
constexpr const char* signal_lifetime(std::string_view name) noexcept {
    if(name=="rt.hdr_mean" || name=="rt.mean.diffuse" || name=="rt.mean.specular" ||
       name=="rt.coverage" || name=="rt.identity_anchor")return "CROSS_FRAME_HISTORY";
    if(name=="rt.sbt"||name=="rt.surfaces"||name=="rt.normals"||
       name=="rt.environment_alias"||name=="rt.dynamic_lights"||name=="rt.dynamic_light_metadata")
        return "SCENE_CONTENT_OR_UPLOAD";
    if(has_prefix(name,"raster."))return "RASTER_SESSION_UNKNOWN";
    if(has_prefix(name,"rt."))return "FRAME_OR_EPOCH_SIGNAL_UNVERIFIED";
    return "UNVERIFIED";
}
constexpr const char* allocation_lifetime(std::string_view name) noexcept {
    return has_prefix(name,"rt.") ? "RETAINED_BY_RT_INTEGRATOR_UNTIL_RESET_OR_RESIZE" :
           has_prefix(name,"raster.") ? "RETAINED_BY_RASTER_SESSION_UNTIL_RECREATE_OR_SHUTDOWN" :
           "UNVERIFIED";
}
// BOUND != actually read. Sources bind 22 compositor SRVs even when QA doesn't use them.
constexpr const char* binding_scope(std::string_view name) noexcept {
    if(name=="rt.reconstructed_diffuse"||name=="rt.reconstructed_specular")return "NRD_OUTPUT_BOUND_TO_COMPOSITOR";
    if(name=="rt.composed")return "COMPOSITOR_OUTPUT_COPIED_TO_RASTER";
    if(name=="rt.validation")return "NRD_QA_OUTPUT_OPTIONAL_COMPOSITOR_BOUND";
    if(name=="rt.output"||name=="rt.hdr_mean")return "RAYGEN_OUTPUT_COMPOSITOR_BOUND";
    if(has_prefix(name,"rt.canonical")||has_prefix(name,"rt.sample")||
       has_prefix(name,"rt.aov")||has_prefix(name,"rt.mean.")||
       name=="rt.coverage"||name=="rt.identity_anchor")return "RAYGEN_AOV_POSSIBLE_VENDOR_OR_COMPOSITOR_INPUT";
    if(has_prefix(name,"rt."))return "RAYGEN_SCENE_INPUT";
    if(name=="raster.color")return "RASTER_PRESENT_RT_COPY_TARGET";
    return "RASTER_SESSION_RESOURCE_ACCESS_UNVERIFIED";
}
// These are source-declared POTENTIAL binding endpoints, not GPU read/write proof.
// Actual branch-specific first/last shader access remains UNVERIFIED.
constexpr const char* first_binding_candidate(std::string_view name) noexcept {
    if(name=="rt.composed")return "COMPOSE_UAV";
    if(name=="rt.reconstructed_diffuse"||name=="rt.reconstructed_specular"||name=="rt.validation")
        return "NRD_BRIDGE_OPTIONAL_OUTPUT";
    if(name=="raster.color")return "RASTER_PASS_OR_RT_PRESENT_COPY";
    if(has_prefix(name,"rt.aov")||has_prefix(name,"rt.mean.")||
       has_prefix(name,"rt.canonical")||has_prefix(name,"rt.sample")||
       name=="rt.output"||name=="rt.hdr_mean"||name=="rt.coverage"||
       name=="rt.identity_anchor")return "RAYGEN_UAV";
    if(has_prefix(name,"rt."))return "SCENE_UPLOAD_OR_DESCRIPTOR_BINDING";
    return "UNVERIFIED";
}
constexpr const char* last_binding_candidate(std::string_view name) noexcept {
    if(name=="rt.composed"||name=="raster.color")return "RT_PRESENT_COPY";
    if(has_prefix(name,"rt."))return "COMPOSE_SRV_BOUND_OR_EARLIER";
    return "UNVERIFIED";
}
constexpr bool aliasing_approved(std::string_view) noexcept {return false;}
constexpr bool well_formed_mask(uint32_t mask,bool rt) noexcept {
    return (mask&~kKnownPassMask)==0u &&
        (!rt ? mask==0u : (mask&kPresentCopy)!=0u);
}
} // namespace rw_s20f1
