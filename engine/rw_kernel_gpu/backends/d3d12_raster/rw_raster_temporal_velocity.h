#pragma once
// VS4-AA1B/C (RC59) — portable, pre-render velocity input contract.
// Source positions are object-local, matrices are COLUMN-MAJOR, RH, Z-up.
// Current VP is D3D depth [0,1]; previous stored projection originates in
// GL clip depth [-1,1] and is explicitly converted here for consistency.
// Velocity convention: current_pixel - previous_pixel, +X right / +Y down.
// History reprojection: previous_pixel = current_pixel - velocity_pixel.
// R16G16_FLOAT is the proposed VELOCITY target (4 B/px), NOT allocated here.
// Depth must refer to the same jittered Beauty samples when AA1C is enabled.
#include "rw_raster_temporal_metadata.h"
#include "rw_raster_matrix.h"
#include <array>
#include <cmath>
#include <cstdint>
#include <stdexcept>
#include <vector>
namespace rw_raster_temporal_velocity {
constexpr uint32_t kVelocityBytesPerPixel=4u; // DXGI_FORMAT_R16G16_FLOAT
struct InstanceInput {
    uint64_t uid_hash=0;
    std::array<float,16> current_mvp{},previous_mvp{};
    bool history_valid=false;
};
struct FrameInput {
    uint32_t width=0,height=0;
    uint64_t viewport_epoch=0,host_sequence=0;
    std::vector<InstanceInput> instances;
};
struct Sample {
    std::array<float,2> velocity_px{},current_uv{},previous_uv{};
    bool valid=false;
};
inline FrameInput make(const rw_raster_temporal_metadata::Packet& packet,
                       const float current_view_projection[16],
                       uint32_t width,uint32_t height){
    if(!current_view_projection||!rw_raster_math::finite(current_view_projection,16)||
       width==0||height==0||width>8192||height>8192||
       uint64_t(width)*height>16'777'216ULL||packet.viewport_epoch==0||
       packet.instances.size()>20000)
      throw std::runtime_error("RW08_RC59_VELOCITY_FRAME_INVALID");
    float inverse[16]{};
    if(!rw_raster_math::inverse_column(current_view_projection,inverse))
      throw std::runtime_error("RW08_RC59_VELOCITY_CURRENT_VP_SINGULAR");
    std::array<float,16> previous_gl{},previous_d3d{};
    rw_raster_math::mul_column(packet.previous_projection.data(),
        packet.previous_view.data(),previous_gl.data());
    previous_d3d=previous_gl;
    for(uint32_t col=0;col<4;++col){
       const uint32_t k=col*4;
       previous_d3d[k+2]=0.5f*(previous_gl[k+2]+previous_gl[k+3]);
    }
    if(!rw_raster_math::finite(previous_d3d.data(),16)||
       !rw_raster_math::inverse_column(previous_d3d.data(),inverse))
       throw std::runtime_error("RW08_RC59_VELOCITY_PREVIOUS_VP_INVALID");
    FrameInput out{};
    out.width=width;out.height=height;
    out.viewport_epoch=packet.viewport_epoch;out.host_sequence=packet.sequence;
    out.instances.reserve(packet.instances.size());
    for(const auto& it:packet.instances){
      InstanceInput item{};item.uid_hash=it.instance_uid_hash;
      rw_raster_math::mul_column(current_view_projection,
          it.current_model_column_major,item.current_mvp.data());
      rw_raster_math::mul_column(previous_d3d.data(),
          it.previous_model_column_major,item.previous_mvp.data());
      if(!rw_raster_math::finite(item.current_mvp.data(),16)||
         !rw_raster_math::finite(item.previous_mvp.data(),16))
         throw std::runtime_error("RW08_RC59_VELOCITY_INSTANCE_OVERFLOW");
      item.history_valid=it.history_valid!=0&&
          !(packet.flags&RW_RASTER_TEMPORAL_FLAG_RESET);
      out.instances.push_back(item);
    }
    return out;
}
inline Sample sample(const FrameInput& frame,uint32_t index,
                     const std::array<float,3>& object_local) noexcept {
    Sample s{};
    if(index>=frame.instances.size()||!frame.instances[index].history_valid||
       !rw_raster_math::finite(object_local.data(),3))return s;
    float c[4]{},p[4]{};
    const auto& m=frame.instances[index];
    rw_raster_math::clip(m.current_mvp.data(),object_local.data(),c);
    rw_raster_math::clip(m.previous_mvp.data(),object_local.data(),p);
    if(!rw_raster_math::finite(c,4)||!rw_raster_math::finite(p,4)||
       c[3]<=1.0e-6f||p[3]<=1.0e-6f)return s;
    const float cu=(c[0]/c[3]+1.f)*.5f,cv=(1.f-c[1]/c[3])*.5f;
    const float pu=(p[0]/p[3]+1.f)*.5f,pv=(1.f-p[1]/p[3])*.5f;
    if(!std::isfinite(cu)||!std::isfinite(cv)||!std::isfinite(pu)||!std::isfinite(pv)||
       pu<0.f||pu>1.f||pv<0.f||pv>1.f||
       cu<0.f||cu>1.f||cv<0.f||cv>1.f)return s;
    s.current_uv={cu,cv};s.previous_uv={pu,pv};
    s.velocity_px={(cu-pu)*float(frame.width),(cv-pv)*float(frame.height)};
    s.valid=std::isfinite(s.velocity_px[0])&&std::isfinite(s.velocity_px[1]);
    return s;
}
} // namespace rw_raster_temporal_velocity
