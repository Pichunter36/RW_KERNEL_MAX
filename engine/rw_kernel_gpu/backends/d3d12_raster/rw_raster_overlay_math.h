#pragma once
// Portable C++17 I4 projection/hit-test math. No Windows, GPU, MAX or kernel.
#include "rw_raster_backend_abi.h"
#include "rw_raster_matrix.h"
#include <algorithm>
#include <cmath>
#include <cstdint>
namespace rw_raster_overlay {
struct Vec2 {float x,y;};
inline bool project(const float vp[16], const float xyz[3],
                    uint32_t width,uint32_t height,Vec2& out) noexcept {
    float h[4]{};rw_raster_math::clip(vp,xyz,h);
    if(!std::isfinite(h[3])||h[3]<=1e-6f)return false;
    const float x=h[0]/h[3],y=h[1]/h[3],z=h[2]/h[3];
    if(!std::isfinite(x)||!std::isfinite(y)||z<0.0f||z>1.0f)return false;
    out={(x*0.5f+0.5f)*width,(0.5f-y*0.5f)*height};return true;
}
inline bool endpoints(const RwRasterOverlayStrokeV1& s,const float vp[16],
                     uint32_t width,uint32_t height,Vec2& a,Vec2& b) noexcept {
    if(s.flags & RW_OVERLAY_SCREEN_ANCHORED){
        if(!project(vp,s.start_xyz,width,height,a))return false;
        b={a.x+s.end_px[0],a.y+s.end_px[1]};
        a={a.x+s.start_px[0],a.y+s.start_px[1]};
        return true;
    }
    return project(vp,s.start_xyz,width,height,a)&&
           project(vp,s.end_xyz,width,height,b);
}
inline float distance_to_stroke(Vec2 p,Vec2 a,Vec2 b) noexcept {
    const float dx=b.x-a.x,dy=b.y-a.y;
    const float len2=dx*dx+dy*dy;
    if(len2<1e-12f)return std::hypot(p.x-a.x,p.y-a.y);
    const float t=std::clamp(((p.x-a.x)*dx+(p.y-a.y)*dy)/len2,0.0f,1.0f);
    return std::hypot(p.x-a.x-t*dx,p.y-a.y-t*dy);
}
inline int priority(uint32_t kind) noexcept {
    switch(kind){case RW_OVERLAY_KIND_GIZMO:return 4;
      case RW_OVERLAY_KIND_BOUNDS:return 3;
      case RW_OVERLAY_KIND_TOPOLOGY:return 2;
      default:return 1;}
}
inline bool finite_stroke(const RwRasterOverlayStrokeV1& s) noexcept {
    return s.reserved==0&&s.kind>=RW_OVERLAY_KIND_TOPOLOGY&&
        s.kind<=RW_OVERLAY_KIND_GUIDE&&
        (s.flags & ~(RW_OVERLAY_ALWAYS_VISIBLE|RW_OVERLAY_PICKABLE|
                     RW_OVERLAY_DASHED|RW_OVERLAY_SCREEN_ANCHORED))==0&&
        s.semantic_id!=0&&s.width_px>0.0f&&s.width_px<=12.0f&&
        rw_raster_math::finite(s.start_xyz,3)&&
        rw_raster_math::finite(s.end_xyz,3)&&
        rw_raster_math::finite(s.rgba,4)&&
        rw_raster_math::finite(s.start_px,2)&&
        rw_raster_math::finite(s.end_px,2)&&
        s.rgba[0]>=0&&s.rgba[0]<=1&&s.rgba[1]>=0&&s.rgba[1]<=1&&
        s.rgba[2]>=0&&s.rgba[2]<=1&&s.rgba[3]>=0&&s.rgba[3]<=1;
}
struct Hit {uint64_t id=0;uint32_t kind=0;float distance_px=0;};
inline Hit hit(const RwRasterOverlayStrokeV1* strokes,uint32_t count,
    const float vp[16],uint32_t width,uint32_t height,
    Vec2 point,float tolerance) noexcept {
    Hit best{};int rank=-1;float dist=1e30f;
    for(uint32_t i=0;i<count;++i){
        const auto& s=strokes[i];if(!(s.flags&RW_OVERLAY_PICKABLE))continue;
        Vec2 a{},b{};if(!endpoints(s,vp,width,height,a,b))continue;
        const float d=distance_to_stroke(point,a,b);
        if(d>tolerance+s.width_px*0.5f)continue;
        const int p=priority(s.kind);
        if(p>rank||(p==rank&&d<dist)){
            rank=p;dist=d;best={s.semantic_id,s.kind,d};
        }
    }
    return best;
}
}
