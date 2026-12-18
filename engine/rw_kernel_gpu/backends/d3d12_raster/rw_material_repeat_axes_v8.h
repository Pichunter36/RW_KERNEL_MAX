#pragma once
// S200 transport and numerical reference; S201 private GPU records.
// S202: explicit V8 native ingress; legacy V7 entrypoints remain unchanged.
#include <cmath>
#include <cstddef>
#include <type_traits>
#include <stdexcept>
#include "rw_raster_base_color_texture.h"

struct RwRasterMaterialMapV8 {
    RwRasterMaterialMapV6 v7; // repeat_mm is U; preserve exact 40-byte slot prefix
    float repeat_v_mm;
};
struct RwRasterMaterialInstanceV8 { RwRasterMaterialMapV8 slots[6]; };
struct RwRasterMaterialSetV8 {
    uint32_t size,abi_version,image_count,instance_count;
    const RwRasterBaseColorImageV1* images;
    const RwRasterMaterialInstanceV8* maps;
};
#define RW_RASTER_MATERIAL_ABI_V8 0x00020008u
static_assert(std::is_standard_layout<RwRasterMaterialMapV8>::value);
static_assert(sizeof(RwRasterMaterialMapV8)==44 && offsetof(RwRasterMaterialMapV8,v7)==0 && offsetof(RwRasterMaterialMapV8,repeat_v_mm)==40);
static_assert(sizeof(RwRasterMaterialInstanceV8)==264 && sizeof(RwRasterMaterialSetV8)==32);

namespace rw_material_repeat_axes {
inline bool valid_axes(const RwRasterMaterialMapV8& m) noexcept {
    if(m.v7.image_index==RW_RASTER_BASE_COLOR_NONE) return m.repeat_v_mm==0.f;
    return m.repeat_v_mm>=1.f && m.repeat_v_mm<=10000.f;
}
// Use the exact same V7-prefix validator without allocating a projection.
inline bool valid(const RwRasterMaterialSetV8& s,uint32_t instances) {
    if(s.size!=sizeof(s)||s.abi_version!=RW_RASTER_MATERIAL_ABI_V8||
       !instances||instances>20000||s.instance_count!=instances||
       !s.maps||!s.images||!s.image_count||s.image_count>rw_material_resources::image_limit) return false;
    for(uint32_t i=0;i<instances;++i)for(uint32_t j=0;j<6;++j)
        if(!valid_axes(s.maps[i].slots[j]))return false;
    return rw_base_color::valid_v7_prefix(s.image_count,instances,s.images,[&](uint32_t i,uint32_t j)->const RwRasterMaterialMapV6&{return s.maps[i].slots[j].v7;});
}
// Transactional conversion: the caller owns storage and image descriptors.
// Do not cast V7 arrays to V8; instance and slot strides differ.
inline bool upgrade(const RwRasterMaterialSetV7& old,std::vector<RwRasterMaterialInstanceV8>& storage,RwRasterMaterialSetV8& out){
    if(!rw_base_color::valid(old,old.instance_count))return false;
    std::vector<RwRasterMaterialInstanceV8> next(old.instance_count);
    for(uint32_t i=0;i<old.instance_count;++i)for(uint32_t j=0;j<6;++j){
        const auto& m=old.maps[i].slots[j];next[i].slots[j]={m,m.repeat_mm};
    }
    storage.swap(next);
    out={sizeof(out),RW_RASTER_MATERIAL_ABI_V8,old.image_count,old.instance_count,old.images,storage.data()};
    return true;
}
// Only equal-axis packets can enter the old execution contract. Never discard V.
inline bool downgrade_uniform(const RwRasterMaterialSetV8& s,std::vector<RwRasterMaterialInstanceV7>& storage,RwRasterMaterialSetV7& out){
    if(!valid(s,s.instance_count))return false;
    std::vector<RwRasterMaterialInstanceV7> next(s.instance_count);
    for(uint32_t i=0;i<s.instance_count;++i)for(uint32_t j=0;j<6;++j){
        const auto& m=s.maps[i].slots[j];if(m.v7.repeat_mm!=m.repeat_v_mm)return false;
        next[i].slots[j]=m.v7;
    }
    storage.swap(next);
    out={sizeof(out),RW_RASTER_MATERIAL_ABI_V7,s.image_count,s.instance_count,s.images,storage.data()};
    return true;
}
// Private GPU projection, including disabled slots and route masks. All
// callers must validate the source packet before using these functions.
inline RwRasterMaterialInstanceV8 gpu_record(const RwRasterMaterialInstanceV7& src) noexcept {
    RwRasterMaterialInstanceV8 out{};
    for(uint32_t j=0;j<6;++j)out.slots[j]={src.slots[j],src.slots[j].repeat_mm};
    return out;
}
inline RwRasterMaterialInstanceV8 gpu_record(const RwRasterMaterialInstanceV8& src) noexcept {return src;}
inline RwRasterMaterialInstanceV8 gpu_disabled() noexcept {
    RwRasterMaterialInstanceV8 out{};
    for(auto& m:out.slots)m.v7.image_index=RW_RASTER_BASE_COLOR_NONE;
    return out;
}
inline RwRasterMaterialInstanceV8 gpu_rt_record(RwRasterMaterialInstanceV8 src,bool allowCoat) noexcept {
    if(!allowCoat){const auto disabled=gpu_disabled();src.slots[3]=disabled.slots[3];src.slots[5]=disabled.slots[5];}
    return src;
}
// Validated V7 prefix projection for legacy metadata consumers only. Not a
// downgrade: a draw using this view MUST carry the original V8 packet.
class PrefixView {
    std::vector<RwRasterMaterialInstanceV7> records_;
    RwRasterMaterialSetV7 view_{};
public:
    explicit PrefixView(const RwRasterMaterialSetV8& src,uint32_t instances) {
        if(!valid(src,instances))throw std::invalid_argument("RW_MAT202_V8_INVALID");
        records_.resize(instances);
        for(uint32_t i=0;i<instances;++i)for(uint32_t j=0;j<6;++j)records_[i].slots[j]=src.maps[i].slots[j].v7;
        view_={sizeof(view_),RW_RASTER_MATERIAL_ABI_V7,src.image_count,instances,src.images,records_.data()};
    }
    PrefixView(const PrefixView&)=delete;PrefixView& operator=(const PrefixView&)=delete;
    const RwRasterMaterialSetV7* get() const noexcept{return &view_;}
};
// Cache owns exactly the uploaded V8 records; legacy hits need no allocation.
class ExecutionKey {
    std::vector<RwRasterMaterialInstanceV8> records_;
public:
    bool matches(const RwRasterMaterialInstanceV7* maps,size_t count,const RwRasterMaterialSetV8* axes=nullptr) const noexcept {
        if(!maps||!count||records_.size()!=count)return false;
        if(axes)return axes->maps&&axes->instance_count==count&&std::memcmp(records_.data(),axes->maps,count*sizeof(records_[0]))==0;
        for(size_t i=0;i<count;++i){const auto next=gpu_record(maps[i]);if(std::memcmp(&next,&records_[i],sizeof(next))!=0)return false;}
        return true;
    }
    const std::vector<RwRasterMaterialInstanceV8>& records() const noexcept {return records_;}
    bool matches_compiled(const RwRasterMaterialInstanceV8* maps,size_t count) const noexcept {return maps&&count&&records_.size()==count&&std::memcmp(records_.data(),maps,count*sizeof(records_[0]))==0;}
    void capture(const RwRasterMaterialInstanceV8* maps,size_t count){records_.assign(maps,maps+count);}
    void reset(){std::vector<RwRasterMaterialInstanceV8>().swap(records_);}
};
struct Vec2 { float x,y; };
inline Vec2 rotate(Vec2 p,float c,float s) noexcept {
    if(c==1.f&&s==0.f)return p;
    return {c*p.x-s*p.y,s*p.x+c*p.y};
}
// Preconditions: validated, active slot. UV in metres; offsets in cycles.
// Canonical rw.mapping/1.0: q = D^-1 R p + o (D in metres).
// Uniform branch keeps the old GPU operation order for numerical parity.
inline Vec2 uv_cycles(const RwRasterMaterialMapV8& m,Vec2 uv_m) noexcept {
    const auto& p=m.v7;Vec2 q;
    if(p.repeat_mm==m.repeat_v_mm){const float k=1000.f/p.repeat_mm;q=rotate({uv_m.x*k,uv_m.y*k},p.cos_rotation,p.sin_rotation);}
    else {const auto r=rotate(uv_m,p.cos_rotation,p.sin_rotation);q={r.x*(1000.f/p.repeat_mm),r.y*(1000.f/m.repeat_v_mm)};}
    return {q.x+p.offset_u,q.y+p.offset_v};
}
// Ray footprint inputs are chart deltas in mm. Rotation before per-axis
// texel scale, no translation. Equal-axis branch exactly follows V7.
inline Vec2 texel_delta(const RwRasterMaterialMapV8& m,Vec2 delta_mm,uint32_t width,uint32_t height) noexcept {
    const auto& p=m.v7;const auto r=rotate(delta_mm,p.cos_rotation,p.sin_rotation);
    return {r.x*(float(width)/p.repeat_mm),r.y*(float(height)/m.repeat_v_mm)};
}
}
