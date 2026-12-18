#pragma once
// RC72 / AA2-S1B-CAMERA: portable, exact DLAA camera validation and row-major
// Streamline math. The caller's current projection*view MUST reproduce V1 VP.
// No SDK calls, GPU allocations, or fabricated camera matrices.
#include "rw_raster_backend_abi.h"
#include "rw_raster_matrix.h"
#include <array>
#include <algorithm>
#include <cmath>
#include <cstring>
#include <stdexcept>
namespace rw_raster_nvidia {
struct CameraState {
    uint64_t scene_revision=0,viewport_epoch=0,host_sequence=0;
    bool reset=false;
    std::array<float,16> current_view{},current_projection{};
    std::array<float,16> previous_view{},previous_projection{};
    // NVIDIA row-major cameraViewToClip, clipToCameraView, clipToPrevClip.
    std::array<float,16> view_to_clip_row{},clip_to_view_row{},clip_to_prev_clip_row{};
    std::array<float,16> prev_clip_to_clip_row{},inverse_view_column{};
    // Both views are camera ABI V1: perspective from the retained near/far
    // projection policy, orthographic from its exact positive clip interval.
    // The host's projection*view must still match the actual D3D12 Draw VP.
    bool sdk_perspective=false,sdk_orthographic=false;
    bool sdk_supported_projection() const noexcept { return sdk_perspective||sdk_orthographic; }
    float near_mm=0.f,far_mm=0.f,fov_rad=0.f,aspect=0.f;
};
inline bool nearly_equal(const float* a,const float* b) noexcept {
    for(unsigned i=0;i<16;++i){
        const float scale=std::max({1.f,std::abs(a[i]),std::abs(b[i])});
        if(!std::isfinite(a[i])||!std::isfinite(b[i])||
           std::abs(a[i]-b[i])>2.e-4f*scale)return false;
    }
    return true;
}
inline CameraState validated_camera(const RwRasterDrawRequestV1& draw,
                                    const RwRasterDlaaCameraV1& c){
    if(c.size!=sizeof(c)||c.abi_version!=RW_RASTER_DLAA_CAMERA_ABI_V1||
       (c.flags&~RW_RASTER_DLAA_CAMERA_RESET)!=0||c.reserved||
       !c.viewport_epoch||c.scene_revision!=draw.scene_revision||
       !draw.width||!draw.height||
       !rw_raster_math::finite(c.view_column_major,16)||
       !rw_raster_math::finite(c.projection_column_major,16)||
       !rw_raster_math::finite(c.previous_view_column_major,16)||
       !rw_raster_math::finite(c.previous_projection_column_major,16)||
       !rw_raster_math::finite(draw.view_projection_column_major,16))
        throw std::runtime_error("RW08_RC72_DLAA_CAMERA_PACKET_INVALID");
    float current_vp[16]{},prev_vp[16]{},inv_current_vp[16]{};
    float inv_projection[16]{},clip_to_previous[16]{},inverse_view[16]{},inverse_clip_to_previous[16]{};
    rw_raster_math::mul_column(c.projection_column_major,c.view_column_major,current_vp);
    if(!nearly_equal(current_vp,draw.view_projection_column_major))
        throw std::runtime_error("RW08_RC72_DLAA_CAMERA_VP_MISMATCH");
    if(!rw_raster_math::inverse_column(c.projection_column_major,inv_projection)||
       !rw_raster_math::inverse_column(current_vp,inv_current_vp)||
       !rw_raster_math::inverse_column(c.view_column_major,inverse_view))
        throw std::runtime_error("RW08_RC72_DLAA_CAMERA_SINGULAR");
    rw_raster_math::mul_column(c.previous_projection_column_major,c.previous_view_column_major,prev_vp);
    rw_raster_math::mul_column(prev_vp,inv_current_vp,clip_to_previous);
    if(!rw_raster_math::inverse_column(clip_to_previous,inverse_clip_to_previous))
        throw std::runtime_error("RW08_RC75_DLAA_PREVIOUS_CLIP_SINGULAR");
    CameraState r{};
    r.scene_revision=c.scene_revision;r.viewport_epoch=c.viewport_epoch;
    r.host_sequence=c.host_sequence;r.reset=(c.flags&RW_RASTER_DLAA_CAMERA_RESET)!=0;
    std::copy_n(c.view_column_major,16,r.current_view.begin());
    std::copy_n(c.projection_column_major,16,r.current_projection.begin());
    std::copy_n(c.previous_view_column_major,16,r.previous_view.begin());
    std::copy_n(c.previous_projection_column_major,16,r.previous_projection.begin());
    rw_raster_math::column_to_row(c.projection_column_major,r.view_to_clip_row.data());
    rw_raster_math::column_to_row(inv_projection,r.clip_to_view_row.data());
    rw_raster_math::column_to_row(clip_to_previous,r.clip_to_prev_clip_row.data());
    rw_raster_math::column_to_row(inverse_clip_to_previous,r.prev_clip_to_clip_row.data());
    std::copy_n(inverse_view,16,r.inverse_view_column.begin());
    // S20F122: S20F38 viewport projection uses adaptive near (0.01..1000mm)
    // and fixed far=100000mm. Recover near from the actual D3D depth
    // coefficients: P22=far/(far-near), P32=-near*P22.
    // Do not recover far by subtracting 1 from FP32 P22 (ill-conditioned
    // at the minimum near); validate against the retained far policy.
    constexpr double kNearMin=0.01,kNearMax=1000.0,kFar=100000.0;
    const float* p=c.projection_column_major;
    if(std::abs(p[11]-1.f)<1.e-6f && std::abs(p[15])<1.e-6f &&
       p[10]>=1.f && p[14]<0.f && p[0]>1.e-6f && p[5]>1.e-6f){
        const double near_plane=-double(p[14])/double(p[10]);
        if(near_plane>=kNearMin*(1.0-1.e-6) && near_plane<=kNearMax*(1.0+1.e-6) &&
           std::abs(double(p[10])-kFar/(kFar-near_plane))<=2.e-7){
            r.sdk_perspective=true;
            r.near_mm=static_cast<float>(near_plane);r.far_mm=static_cast<float>(kFar);
            r.fov_rad=2.f*std::atan(1.f/p[5]);r.aspect=p[5]/p[0];
        }
    }else if(std::abs(p[11])<1.e-7f && std::abs(p[15]-1.f)<1.e-6f &&
       p[10]>1.e-9f && p[0]>1.e-7f && p[5]>1.e-7f &&
       std::abs(p[12])<1.e-6f && std::abs(p[13])<1.e-6f){
        const float near_plane=-p[14]/p[10];
        const float far_plane=near_plane+1.f/p[10];
        // Ortho camera is shifted behind the entire clipping volume so that
        // the viewport uses positive near/far rather than crossing the eye.
        if(std::isfinite(near_plane)&&std::isfinite(far_plane)&&
           near_plane>0.f&&far_plane>near_plane&&far_plane<1.e9f){
            r.sdk_orthographic=true;
            r.near_mm=near_plane;r.far_mm=far_plane;
            r.fov_rad=0.f;r.aspect=p[5]/p[0];
        }
    }
    return r;
}
} // namespace rw_raster_nvidia
