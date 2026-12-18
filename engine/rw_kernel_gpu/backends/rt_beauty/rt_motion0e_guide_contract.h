#pragma once
// RT_MOTION_0E private wire: append one previous-camera view record to t6.
// No public ABI, extra GPU resource, D3D root parameter or extra GPU queue.
#include <cmath>
#include <cstdint>
#include <cstring>
#include <type_traits>
namespace rw_rt_motion0e {
constexpr float kMmToMetres=0.001f;
template<class Record>
inline void publish_previous_camera(Record& record,const float* previousView,bool valid) noexcept {
    static_assert(sizeof(record.previousModel)==sizeof(float)*16u,
        "RT_MOTION_0E_CAMERA_RECORD_MATRIX_16_FLOATS");
    // Invalid epochs publish zero history, never an invented previous view.
    record=Record{};
    if(valid && previousView){
        std::memcpy(record.previousModel,previousView,sizeof(record.previousModel));
        record.historyValid=1u;
    }
}
inline float view_z_mm(const float* worldToView,const float* world) noexcept {
    // worldToView is column-major and oriented with positive camera-forward Z.
    return worldToView[2]*world[0]+worldToView[6]*world[1]+worldToView[10]*world[2]
        +worldToView[14]*world[3];
}
inline bool depth_delta_m(const float* previousView,const float* previousWorld,
                          float currentViewZmm,float& outDeltaMetres) noexcept {
    outDeltaMetres=0.0f;
    const float oldZ=view_z_mm(previousView,previousWorld);
    if(!std::isfinite(oldZ)||!std::isfinite(currentViewZmm)||
       oldZ<=0.0f||currentViewZmm<=0.0f)return false;
    outDeltaMetres=(oldZ-currentViewZmm)*kMmToMetres;
    return std::isfinite(outDeltaMetres);
}
} // namespace rw_rt_motion0e
