#pragma once
// RT_AA_0B: CPU evidence of GPU commands, published only after the host fence.
// It is NOT proof of image quality, edge coverage or per-pixel shader writes.
#include <cstdint>
namespace rw_rt_aa0b {
struct Receipt final {
    bool shaderLoaded=false, psoCreated=false;
    bool interactive=false, eligible=false;
    bool dispatchRecorded=false, outputSelected=false, copyRecorded=false;
    bool fenceCompleted=false;
    bool coveragePipelineReady=false; // SM6.5 RayQuery PSO created
    bool coverageDispatched=false;    // CPU command was recorded, not sampled pixel QA
    bool bypassedForMotionCompare=false; // QA-only; RELAX 2.5D remains active
    bool adaptivePrimaryAaRequested=false; // RT_AA_0D: DXR raygen path, not post-AA dispatch
    uint64_t presentedFrames=0;
};
constexpr bool coherent(const Receipt& r) noexcept {
    return (!r.psoCreated||r.shaderLoaded) &&
        (!r.dispatchRecorded||(r.eligible&&r.psoCreated)) &&
        (!r.coverageDispatched||(r.coveragePipelineReady&&r.dispatchRecorded)) &&
        (!r.bypassedForMotionCompare||(!r.dispatchRecorded&&!r.outputSelected)) &&
        (!r.outputSelected||r.dispatchRecorded) &&
        (!r.copyRecorded||r.outputSelected) &&
        (!r.fenceCompleted||r.copyRecorded) &&
        (!r.fenceCompleted||r.presentedFrames>0);
}
constexpr const char* status(const Receipt& r) noexcept {
    if(!coherent(r))return "INVALID_RECEIPT";
    if(!r.interactive)return "NOT_INTERACTIVE";
    if(!r.eligible)return "NOT_ELIGIBLE";
    if(r.bypassedForMotionCompare)return "AA_BYPASSED_FOR_MOTION_COMPARISON";
    if(r.adaptivePrimaryAaRequested)return "PRIMARY_DXR_AA_REQUESTED_NOT_PIXEL_PROVEN";
    if(!r.shaderLoaded)return "DXIL_MISSING_FALLBACK";
    if(!r.psoCreated)return "PSO_NOT_CREATED";
    if(!r.dispatchRecorded)return "DISPATCH_NOT_RECORDED";
    if(!r.outputSelected)return "OUTPUT_NOT_SELECTED";
    if(!r.copyRecorded)return "PRESENT_COPY_NOT_RECORDED";
    if(!r.fenceCompleted)return "AWAITING_GPU_FENCE";
    return "PRESENT_COPY_FENCE_COMPLETED";
}
}
