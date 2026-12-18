#pragma once
// VS4-AA1/A: portable, renderer-private temporal camera foundation.
// This is a *state/validation* slice, NOT active temporal AA/DLAA or GPU velocity.
// D3D12 main viewport, depth, picking and overlays remain unjittered in AA1/A.
// Input and output matrices are column-major, RH Z-up, D3D clip Z=[0,1].
#include "rw_raster_matrix.h"
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstddef>
#include <cstring>

namespace rw_raster_temporal {

enum class Reset : uint32_t {
    FirstFrame, None, Resize, SceneRevision, ViewMode, Appearance,
    GeometryOrInstances, CameraDiscontinuity, InvalidCamera, Explicit
};
inline const char* reset_name(Reset reason) noexcept {
    switch(reason){
        case Reset::FirstFrame:return "FIRST_FRAME";
        case Reset::None:return "NONE";
        case Reset::Resize:return "RESIZE";
        case Reset::SceneRevision:return "SCENE_REVISION";
        case Reset::ViewMode:return "VIEW_MODE";
        case Reset::Appearance:return "APPEARANCE";
        case Reset::GeometryOrInstances:return "GEOMETRY_OR_INSTANCES";
        case Reset::CameraDiscontinuity:return "CAMERA_DISCONTINUITY";
        case Reset::InvalidCamera:return "INVALID_CAMERA";
        case Reset::Explicit:return "EXPLICIT";
    }
    return "UNKNOWN";
}
struct Extent {uint32_t width=0,height=0;};
struct FrameInput {
    Extent render{}, output{};
    uint64_t scene_revision=0, geometry_signature=0, appearance_signature=0;
    uint32_t view_mode=0;
    std::array<float,16> view_projection{}; // always UNJITTERED
};
struct FramePlan {
    std::array<float,16> current_vp{},previous_vp{},jittered_vp{};
    std::array<float,2> jitter_px{},jitter_ndc{};
    Extent render{},output{};
    uint64_t sequence=0;
    bool previous_camera_valid=false;
    Reset reset=Reset::FirstFrame;
};
inline float halton(uint32_t index,uint32_t base) noexcept {
    float f=1.0f,r=0.0f;
    while(index){f/=float(base);r+=f*float(index%base);index/=base;}
    return r;
}
inline std::array<float,2> jitter_px(uint64_t sequence) noexcept {
    // 16-frame deterministic Halton(2,3); no random state and no clock coupling.
    const uint32_t phase=static_cast<uint32_t>(sequence%16u)+1u;
    return {halton(phase,2u)-0.5f,halton(phase,3u)-0.5f};
}
inline bool valid_extent(Extent e) noexcept {
    return e.width>0 && e.height>0 && e.width<=8192 && e.height<=8192 &&
        uint64_t(e.width)*e.height<=16'777'216ULL;
}
inline bool valid_camera(const std::array<float,16>& m) noexcept {
    float inverse[16]{};
    return rw_raster_math::finite(m.data(),16) &&
        rw_raster_math::inverse_column(m.data(),inverse);
}
inline std::array<float,16> jitter_projection(const std::array<float,16>& unjittered,
                                              std::array<float,2> jitter_ndc) noexcept {
    std::array<float,16> result=unjittered;
    // clip.xy += jitterNDC.xy * clip.w, for all perspective/orthographic matrices.
    // Column-major rows 0,1,3: do NOT modify the camera used for CAD/picking.
    for(uint32_t col=0;col<4;++col){
        result[col*4u]+=jitter_ndc[0]*unjittered[col*4u+3u];
        result[col*4u+1u]+=jitter_ndc[1]*unjittered[col*4u+3u];
    }
    return result;
}
// FNV-1a is only a change detector; it is NOT Resource identity or a cryptographic hash.
struct Signature {
    uint64_t value=14695981039346656037ULL;
    void bytes(const void* ptr,size_t n) noexcept {
        const auto* p=static_cast<const unsigned char*>(ptr);
        for(size_t i=0;i<n;++i){value^=p[i];value*=1099511628211ULL;}
    }
    void u32(uint32_t v) noexcept {bytes(&v,sizeof(v));}
    void u64(uint64_t v) noexcept {bytes(&v,sizeof(v));}
    void floats(const float* p,size_t n) noexcept {bytes(p,n*sizeof(float));}
};
class Tracker {
    bool has_previous_=false,explicit_reset_=false;
    FrameInput committed_{};
    uint64_t sequence_=0;
public:
    void reset() noexcept {has_previous_=false;explicit_reset_=true;sequence_=0;}
    bool has_previous() const noexcept {return has_previous_;}
    uint64_t committed_frames() const noexcept {return sequence_;}
    // The input is immutable. `plan` does NOT advance history (failed GPU draws
    // or stale host frames must not become a temporal reference).
    FramePlan plan(const FrameInput& current) const noexcept {
        FramePlan p{};
        p.render=current.render;p.output=current.output;
        p.current_vp=current.view_projection;p.previous_vp=current.view_projection;
        p.sequence=sequence_;
        if(!valid_extent(current.render)||!valid_extent(current.output)||
           !valid_camera(current.view_projection))p.reset=Reset::InvalidCamera;
        else if(explicit_reset_)p.reset=Reset::Explicit;
        else if(!has_previous_)p.reset=Reset::FirstFrame;
        else if(current.render.width!=committed_.render.width||current.render.height!=committed_.render.height||
                current.output.width!=committed_.output.width||current.output.height!=committed_.output.height)
            p.reset=Reset::Resize;
        else if(current.view_mode!=committed_.view_mode)p.reset=Reset::ViewMode;
        else if(current.scene_revision!=committed_.scene_revision)p.reset=Reset::SceneRevision;
        else if(current.geometry_signature!=committed_.geometry_signature)p.reset=Reset::GeometryOrInstances;
        else if(current.appearance_signature!=committed_.appearance_signature)p.reset=Reset::Appearance;
        else {
            // Diagnostic tracker only: the unjittered VP changes continuously
            // during navigation. Its matrix magnitude cannot identify a camera
            // cut, so preserve the previous frame for reprojection. Real cuts
            // are signalled by the authoritative Rust temporal packet.
            p.reset=Reset::None;
        }
        if(p.reset==Reset::None){
            p.previous_camera_valid=true;
            p.previous_vp=committed_.view_projection;
        }
        // The first rendered frame after every rejection starts phase 0.
        p.sequence=p.reset==Reset::None?sequence_:0u;
        p.jitter_px=jitter_px(p.sequence);
        p.jitter_ndc={2.0f*p.jitter_px[0]/float(std::max(1u,current.render.width)),
                     -2.0f*p.jitter_px[1]/float(std::max(1u,current.render.height))};
        p.jittered_vp=jitter_projection(current.view_projection,p.jitter_ndc);
        return p;
    }
    void commit(const FrameInput& rendered,const FramePlan& plan) noexcept {
        // Caller must call only after successful same-queue D3D12 submit/fence.
        if(plan.reset==Reset::InvalidCamera){reset();return;}
        committed_=rendered;has_previous_=true;explicit_reset_=false;
        // A history reset also starts a fresh jitter sequence.
        sequence_=plan.reset==Reset::None?sequence_+1u:1u;
    }
};
}
