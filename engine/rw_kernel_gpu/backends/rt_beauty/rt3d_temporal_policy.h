#pragma once
// RC83 RT3D: GPU-private, portable NRD temporal policy.
// Progressive path-tracing accumulation resets on ANY camera change; NRD's
// reprojected radiance history resets only for an incompatible scene/content
// epoch, missing object correspondence, or a new image allocation.
// No Rust, Win32, renderer, NVIDIA SDK or public C ABI dependency.
#include <cstdint>
#include <limits>
namespace rw_rt3d {
struct FramePlan final {
    uint32_t nrdFrameIndex=0;
    bool resetNrd=true;
    bool allowMotion=false;
};
class TemporalHistory final {
    uint64_t previousContentKey_=0;
    uint32_t nextFrame_=0;
    bool valid_=false;
public:
    void invalidate() noexcept { previousContentKey_=0;nextFrame_=0;valid_=false; }
    FramePlan plan(uint64_t contentKey,bool previousMotionValid) const noexcept {
        const bool reset=!valid_ || !previousMotionValid ||
            previousContentKey_!=contentKey;
        return { reset?0u:nextFrame_,reset,!reset };
    }
    void commit(uint64_t contentKey,FramePlan planned) noexcept {
        previousContentKey_=contentKey;
        // Do not publish history before a successfully recorded NRD command.
        // The parent raster session still owns submission and GPU fence.
        valid_=true;
        nextFrame_=planned.nrdFrameIndex==std::numeric_limits<uint32_t>::max()?1u:
            planned.nrdFrameIndex+1u;
    }
    bool valid() const noexcept {return valid_;}
};
} // namespace rw_rt3d
