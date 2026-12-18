#pragma once
// S20F119: Streamline RR uses row-vector algebra, not merely row-major storage.
// Keep the accepted DLAA packet untouched. RW wire is column-vector / column-major.
#include "rw_raster_nvidia_camera.h"
namespace rw_raster_nvidia {
struct RrCameraPacket {
    std::array<float,16> view_to_clip{},clip_to_view{},clip_to_prev_clip{},prev_clip_to_clip{};
    std::array<float,16> world_to_view{},view_to_world{};
};
inline bool rr_camera_packet(const CameraState& camera,RrCameraPacket& result) noexcept {
    // A row-vector transform is the transpose of the column-vector transform.
    // Row-major storage of that transpose has the SAME byte order as the
    // original column-major source (translation at indices 12..14).
    result.view_to_clip=camera.current_projection;
    result.world_to_view=camera.current_view;
    result.view_to_world=camera.inverse_view_column;
    if(!rw_raster_math::inverse_column(camera.current_projection.data(),result.clip_to_view.data()))return false;
    if(camera.current_view==camera.previous_view&&camera.current_projection==camera.previous_projection){
        // Exact static identity: no cancellation of large world translations or
        // ill-conditioned perspective VP inverses (near=0.01mm / far=100000mm).
        result.clip_to_prev_clip={1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1};
        result.prev_clip_to_clip=result.clip_to_prev_clip;
        return true;
    }
    // Column-vector form: Pprev * Vprev * inverse(Vcur) * inverse(Pcur).
    // Build relative view first, before multiplying in the projection.
    std::array<float,16> relative{},tmp{};
    if(camera.current_view==camera.previous_view){relative={1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1};}
    else rw_raster_math::mul_column(camera.previous_view.data(),camera.inverse_view_column.data(),relative.data());
    rw_raster_math::mul_column(relative.data(),result.clip_to_view.data(),tmp.data());
    rw_raster_math::mul_column(camera.previous_projection.data(),tmp.data(),result.clip_to_prev_clip.data());
    return rw_raster_math::finite(result.clip_to_prev_clip.data(),16)&&
        rw_raster_math::inverse_column(result.clip_to_prev_clip.data(),result.prev_clip_to_clip.data());
}
}
