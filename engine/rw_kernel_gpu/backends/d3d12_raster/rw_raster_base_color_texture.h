#pragma once
#include <stdint.h>
#include <stddef.h>
#include <cstring>
#include <array>
#include <algorithm>
#include "../../contracts/texture/rw_material_resource_limits.h"
// MAT-1H.1: provider-local, borrowed only during synchronous calls.
// Linear RGBA32F complete mip chain, 256-byte row / 512-byte offset alignment.
struct RwRasterBaseColorImageV1 {
    uint32_t width,height,mip_count,reserved;
    uint64_t byte_count;
    const uint8_t* bytes;
};
struct RwRasterBaseColorMapV1 { uint32_t image_index; float repeat_mm; };
struct RwRasterBaseColorSetV1 {
    uint32_t size,abi_version,image_count,instance_count;
    const RwRasterBaseColorImageV1* images;
    const RwRasterBaseColorMapV1* maps;
};
#define RW_RASTER_BASE_COLOR_ABI_V1 0x00013901u
#define RW_RASTER_BASE_COLOR_NONE UINT32_MAX
namespace rw_base_color {
constexpr uint64_t max_bytes=96ull*1024*1024;
inline uint64_t align(uint64_t n,uint64_t a){return (n+a-1)&~(a-1);}
inline bool layout(const RwRasterBaseColorImageV1& i){
    if(!i.width||!i.height||i.width>1024||i.height>1024||!i.mip_count||i.mip_count>11||i.reserved||!i.bytes)return false;
    uint32_t w=i.width,h=i.height;uint64_t size=0;
    for(uint32_t m=0;m<i.mip_count;++m){
        size=align(size,512)+align(uint64_t(w)*16,256)*h;
        if((w==1&&h==1)!=(m+1==i.mip_count))return false;
        w=w>1?w/2:1;h=h>1?h/2:1;
    }
    return size==i.byte_count&&size<=max_bytes;
}
// Validate only live texels (padding is not image data). Called once at
// immutable snapshot/copy boundary, not on every frame.
inline bool texels_valid(const RwRasterBaseColorImageV1& i){
    if(!layout(i))return false;
    uint32_t w=i.width,h=i.height;uint64_t size=0;
    for(uint32_t m=0;m<i.mip_count;++m){
        size=align(size,512);const uint64_t pitch=align(uint64_t(w)*16,256);
        for(uint32_t y=0;y<h;++y)for(uint32_t x=0;x<w*4u;++x){
            float v;std::memcpy(&v,i.bytes+size+y*pitch+x*4u,sizeof(v));
            if(!(v>=0.f&&v<=1.f))return false;
        }
        size+=pitch*h;w=w>1?w/2:1;h=h>1?h/2:1;
    }
    return true;
}
inline bool valid(const RwRasterBaseColorSetV1& s,uint32_t instances){
    if(s.size!=sizeof(s)||s.abi_version!=RW_RASTER_BASE_COLOR_ABI_V1||!s.image_count||s.image_count>16||s.instance_count!=instances||!instances||instances>20000||!s.images||!s.maps)return false;
    uint64_t total=0;uint32_t used=0;
    for(uint32_t i=0;i<s.image_count;++i){if(!layout(s.images[i]))return false;total+=s.images[i].byte_count;if(total>max_bytes)return false;}
    for(uint32_t i=0;i<instances;++i){const auto& m=s.maps[i];if(m.image_index==RW_RASTER_BASE_COLOR_NONE){if(m.repeat_mm!=0)return false;continue;}if(m.image_index>=s.image_count||!(m.repeat_mm>=1.f&&m.repeat_mm<=10000.f))return false;used|=1u<<m.image_index;}
    return used==((1u<<s.image_count)-1u);
}
}

// MAT-1H.2: versioned, additive native map set. V1 remains valid.
// Fixed semantic order: base RGB, metalness, roughness, coat weight.
#include <vector>
struct RwRasterMaterialMapV2 { uint32_t image_index; float repeat_mm; uint32_t channel; };
struct RwRasterMaterialInstanceV2 { RwRasterMaterialMapV2 slots[4]; };
struct RwRasterMaterialSetV2 {
    uint32_t size,abi_version,image_count,instance_count;
    const RwRasterBaseColorImageV1* images;
    const RwRasterMaterialInstanceV2* maps;
};
#define RW_RASTER_MATERIAL_ABI_V2 0x00014002u
namespace rw_base_color {
inline bool valid(const RwRasterMaterialSetV2& s,uint32_t instances){
    if(s.size!=sizeof(s)||s.abi_version!=RW_RASTER_MATERIAL_ABI_V2||!s.image_count||s.image_count>16||s.instance_count!=instances||!instances||instances>20000||!s.images||!s.maps)return false;
    uint64_t total=0;uint32_t used=0;
    for(uint32_t i=0;i<s.image_count;++i){if(!layout(s.images[i]))return false;total+=s.images[i].byte_count;if(total>max_bytes)return false;}
    for(uint32_t i=0;i<instances;++i)for(uint32_t j=0;j<4;++j){
        const auto& m=s.maps[i].slots[j];
        if(m.image_index==RW_RASTER_BASE_COLOR_NONE){if(m.repeat_mm!=0||m.channel!=0)return false;continue;}
        if(m.image_index>=s.image_count||!(m.repeat_mm>=1.f&&m.repeat_mm<=10000.f)||m.channel>3||(j==0&&m.channel!=0))return false;
        used|=1u<<m.image_index;
    }
    return used==((1u<<s.image_count)-1u);
}
inline RwRasterMaterialSetV2 upgrade(const RwRasterBaseColorSetV1& old,std::vector<RwRasterMaterialInstanceV2>& storage){
    storage.resize(old.instance_count);
    for(uint32_t i=0;i<old.instance_count;++i){
        for(auto& m:storage[i].slots)m={RW_RASTER_BASE_COLOR_NONE,0.f,0u};
        storage[i].slots[0]={old.maps[i].image_index,old.maps[i].repeat_mm,0u};
    }
    return {sizeof(RwRasterMaterialSetV2),RW_RASTER_MATERIAL_ABI_V2,old.image_count,old.instance_count,old.images,storage.data()};
}
}

// MAT-1H.3: append tangent-space normal RGB slot; no V2 stride mutation.
struct RwRasterMaterialInstanceV3 { RwRasterMaterialMapV2 slots[5]; };
struct RwRasterMaterialSetV3 {
    uint32_t size,abi_version,image_count,instance_count;
    const RwRasterBaseColorImageV1* images;
    const RwRasterMaterialInstanceV3* maps;
};
#define RW_RASTER_MATERIAL_ABI_V3 0x00014103u
namespace rw_base_color {
inline bool valid(const RwRasterMaterialSetV3& s,uint32_t instances){
    if(s.size!=sizeof(s)||s.abi_version!=RW_RASTER_MATERIAL_ABI_V3||!s.image_count||s.image_count>16||s.instance_count!=instances||!instances||instances>20000||!s.images||!s.maps)return false;
    uint64_t total=0;uint32_t used=0;
    for(uint32_t i=0;i<s.image_count;++i){if(!layout(s.images[i]))return false;total+=s.images[i].byte_count;if(total>max_bytes)return false;}
    for(uint32_t i=0;i<instances;++i)for(uint32_t j=0;j<5;++j){
        const auto& m=s.maps[i].slots[j];
        if(m.image_index==RW_RASTER_BASE_COLOR_NONE){if(m.repeat_mm!=0||m.channel!=0)return false;continue;}
        if(m.image_index>=s.image_count||!(m.repeat_mm>=1.f&&m.repeat_mm<=10000.f)||m.channel>3||((j==0||j==4)&&m.channel!=0))return false;
        used|=1u<<m.image_index;
    }
    return used==((1u<<s.image_count)-1u);
}
inline RwRasterMaterialSetV3 upgrade(const RwRasterMaterialSetV2& old,std::vector<RwRasterMaterialInstanceV3>& storage){
    storage.resize(old.instance_count);
    for(uint32_t i=0;i<old.instance_count;++i){
        for(uint32_t j=0;j<4;++j)storage[i].slots[j]=old.maps[i].slots[j];
        storage[i].slots[4]={RW_RASTER_BASE_COLOR_NONE,0.f,0u};
    }
    return {sizeof(RwRasterMaterialSetV3),RW_RASTER_MATERIAL_ABI_V3,old.image_count,old.instance_count,old.images,storage.data()};
}
}

// S159 additive V4: coefficients applied after sampling. V3 bytes are immutable.
struct RwRasterMaterialMapV4 {uint32_t image_index;float repeat_mm;uint32_t channel;float factor=1.f,bias=0.f;};
struct RwRasterMaterialInstanceV4 {RwRasterMaterialMapV4 slots[5];};
struct RwRasterMaterialSetV4 {
 uint32_t size,abi_version,image_count,instance_count;
 const RwRasterBaseColorImageV1* images;
 const RwRasterMaterialInstanceV4* maps;
};
#define RW_RASTER_MATERIAL_ABI_V4 0x00015904u
namespace rw_base_color {
inline bool valid(const RwRasterMaterialSetV4& s,uint32_t instances){
 if(s.size!=sizeof(s)||s.abi_version!=RW_RASTER_MATERIAL_ABI_V4||!s.image_count||s.image_count>16||s.instance_count!=instances||!instances||instances>20000||!s.images||!s.maps)return false;
 uint64_t total=0;uint32_t used=0;
 for(uint32_t i=0;i<s.image_count;++i){if(!layout(s.images[i]))return false;total+=s.images[i].byte_count;if(total>max_bytes)return false;}
 for(uint32_t i=0;i<instances;++i)for(uint32_t j=0;j<5;++j){
  const auto& m=s.maps[i].slots[j];
  if(m.image_index==RW_RASTER_BASE_COLOR_NONE){if(m.repeat_mm!=0||m.channel!=0||m.factor!=1.f||m.bias!=0.f)return false;continue;}
  if(m.image_index>=s.image_count||!(m.repeat_mm>=1.f&&m.repeat_mm<=10000.f)||m.channel>3||((j==0||j==4)&&m.channel!=0))return false;
  if(!(m.bias>=0.f&&m.bias<=1.f&&m.factor+m.bias>=-1e-7f&&m.factor+m.bias<=1.0000001f))return false;
  if(j==4&&(!(m.factor>=0.f&&m.factor<=1.f)||m.bias!=0.f))return false;
  used|=1u<<m.image_index;
 }
 return used==((1u<<s.image_count)-1u);
}
inline RwRasterMaterialSetV4 upgrade(const RwRasterMaterialSetV3& old,std::vector<RwRasterMaterialInstanceV4>& storage){
 storage.resize(old.instance_count);
 for(uint32_t i=0;i<old.instance_count;++i)for(uint32_t j=0;j<5;++j){const auto& m=old.maps[i].slots[j];storage[i].slots[j]={m.image_index,m.repeat_mm,m.channel,1.f,0.f};}
 return {sizeof(RwRasterMaterialSetV4),RW_RASTER_MATERIAL_ABI_V4,old.image_count,old.instance_count,old.images,storage.data()};
}
}

#include <cmath>
// S160 additive V5. Rotation is a unit complex pair; offsets are normalized texture cycles.
struct RwRasterMaterialMapV5 {uint32_t image_index;float repeat_mm;uint32_t channel;float factor=1.f,bias=0.f;float cos_rotation=1.f,sin_rotation=0.f,offset_u=0.f,offset_v=0.f;};
struct RwRasterMaterialInstanceV5 {RwRasterMaterialMapV5 slots[5];};
struct RwRasterMaterialSetV5 {
 uint32_t size,abi_version,image_count,instance_count;
 const RwRasterBaseColorImageV1* images;
 const RwRasterMaterialInstanceV5* maps;
};
#define RW_RASTER_MATERIAL_ABI_V5 0x00016005u
namespace rw_base_color {
inline bool valid(const RwRasterMaterialSetV5& s,uint32_t instances){
 if(s.size!=sizeof(s)||s.abi_version!=RW_RASTER_MATERIAL_ABI_V5||!s.image_count||s.image_count>16||s.instance_count!=instances||!instances||instances>20000||!s.images||!s.maps)return false;
 uint64_t total=0;uint32_t used=0;
 for(uint32_t i=0;i<s.image_count;++i){if(!layout(s.images[i]))return false;total+=s.images[i].byte_count;if(total>max_bytes)return false;}
 for(uint32_t i=0;i<instances;++i)for(uint32_t j=0;j<5;++j){
  const auto& m=s.maps[i].slots[j];
  if(m.image_index==RW_RASTER_BASE_COLOR_NONE){if(m.repeat_mm!=0||m.channel!=0||m.factor!=1.f||m.bias!=0.f||m.cos_rotation!=1.f||m.sin_rotation!=0.f||m.offset_u!=0.f||m.offset_v!=0.f)return false;continue;}
  if(m.image_index>=s.image_count||!(m.repeat_mm>=1.f&&m.repeat_mm<=10000.f)||m.channel>3||((j==0||j==4)&&m.channel!=0))return false;
  if(!(m.bias>=0.f&&m.bias<=1.f&&m.factor+m.bias>=-1e-7f&&m.factor+m.bias<=1.0000001f))return false;
  if(j==4&&(!(m.factor>=0.f&&m.factor<=1.f)||m.bias!=0.f))return false;
  if(!std::isfinite(m.cos_rotation)||!std::isfinite(m.sin_rotation)||std::abs(m.cos_rotation*m.cos_rotation+m.sin_rotation*m.sin_rotation-1.f)>1.e-5f||!(m.offset_u>=-1.f&&m.offset_u<=1.f&&m.offset_v>=-1.f&&m.offset_v<=1.f))return false;
  used|=1u<<m.image_index;
 }
 return used==((1u<<s.image_count)-1u);
}
inline RwRasterMaterialSetV5 upgrade(const RwRasterMaterialSetV4& old,std::vector<RwRasterMaterialInstanceV5>& storage){
 storage.resize(old.instance_count);
 for(uint32_t i=0;i<old.instance_count;++i)for(uint32_t j=0;j<5;++j){const auto& m=old.maps[i].slots[j];storage[i].slots[j]={m.image_index,m.repeat_mm,m.channel,m.factor,m.bias};}
 return {sizeof(RwRasterMaterialSetV5),RW_RASTER_MATERIAL_ABI_V5,old.image_count,old.instance_count,old.images,storage.data()};
}
}

// S162 additive V6. Address mode: 0 repeat, 1 clamp, 2 mirror.
struct RwRasterMaterialMapV6 {uint32_t image_index;float repeat_mm;uint32_t channel;float factor=1.f,bias=0.f;float cos_rotation=1.f,sin_rotation=0.f,offset_u=0.f,offset_v=0.f;uint32_t address_mode=0u;};
struct RwRasterMaterialInstanceV6 {RwRasterMaterialMapV6 slots[5];};
struct RwRasterMaterialSetV6 {
 uint32_t size,abi_version,image_count,instance_count;
 const RwRasterBaseColorImageV1* images;
 const RwRasterMaterialInstanceV6* maps;
};
#define RW_RASTER_MATERIAL_ABI_V6 0x00016206u
namespace rw_base_color {
inline bool valid(const RwRasterMaterialSetV6& s,uint32_t instances){
 if(s.size!=sizeof(s)||s.abi_version!=RW_RASTER_MATERIAL_ABI_V6||!s.image_count||s.image_count>16||s.instance_count!=instances||!instances||instances>20000||!s.images||!s.maps)return false;
 uint64_t total=0;uint32_t used=0;
 for(uint32_t i=0;i<s.image_count;++i){if(!layout(s.images[i]))return false;total+=s.images[i].byte_count;if(total>max_bytes)return false;}
 for(uint32_t i=0;i<instances;++i)for(uint32_t j=0;j<5;++j){
  const auto& m=s.maps[i].slots[j];
  if(m.image_index==RW_RASTER_BASE_COLOR_NONE){if(m.repeat_mm!=0||m.channel!=0||m.factor!=1.f||m.bias!=0.f||m.cos_rotation!=1.f||m.sin_rotation!=0.f||m.offset_u!=0.f||m.offset_v!=0.f||m.address_mode!=0u)return false;continue;}
  if(m.image_index>=s.image_count||!(m.repeat_mm>=1.f&&m.repeat_mm<=10000.f)||m.channel>3||((j==0||j==4)&&m.channel!=0))return false;
  if(!(m.bias>=0.f&&m.bias<=1.f&&m.factor+m.bias>=-1e-7f&&m.factor+m.bias<=1.0000001f))return false;
  if(j==4&&(!(m.factor>=0.f&&m.factor<=1.f)||m.bias!=0.f))return false;
  if(!std::isfinite(m.cos_rotation)||!std::isfinite(m.sin_rotation)||std::abs(m.cos_rotation*m.cos_rotation+m.sin_rotation*m.sin_rotation-1.f)>1.e-5f||!(m.offset_u>=-1.f&&m.offset_u<=1.f&&m.offset_v>=-1.f&&m.offset_v<=1.f))return false;
  if(m.address_mode>2u)return false;
  used|=1u<<m.image_index;
 }
 return used==((1u<<s.image_count)-1u);
}
inline RwRasterMaterialSetV6 upgrade(const RwRasterMaterialSetV5& old,std::vector<RwRasterMaterialInstanceV6>& storage){
 storage.resize(old.instance_count);
 for(uint32_t i=0;i<old.instance_count;++i)for(uint32_t j=0;j<5;++j){const auto& m=old.maps[i].slots[j];storage[i].slots[j]={m.image_index,m.repeat_mm,m.channel,m.factor,m.bias,m.cos_rotation,m.sin_rotation,m.offset_u,m.offset_v,0u};}
 return {sizeof(RwRasterMaterialSetV6),RW_RASTER_MATERIAL_ABI_V6,old.image_count,old.instance_count,old.images,storage.data()};
}
}

// S177: append emission RGB. Never reinterpret legacy V6 stride.
struct RwRasterMaterialInstanceV7 {RwRasterMaterialMapV6 slots[6];};
struct RwRasterMaterialSetV7 {
 uint32_t size,abi_version,image_count,instance_count;
 const RwRasterBaseColorImageV1* images;
 const RwRasterMaterialInstanceV7* maps;
};
#define RW_RASTER_MATERIAL_ABI_V7 0x00017707u
namespace rw_base_color {
// Shared V7-prefix validation for both transport strides. Caller validates the
// sized header, counts and non-null arrays before invoking this helper.
template<class MapAt> inline bool valid_v7_prefix(uint32_t image_count,uint32_t instances,const RwRasterBaseColorImageV1* images,MapAt map_at){
 if(!image_count||image_count>rw_material_resources::image_limit)return false;
 uint64_t total=0;std::array<bool,rw_material_resources::image_limit> used{};
 for(uint32_t i=0;i<image_count;++i){if(!layout(images[i]))return false;total+=images[i].byte_count;if(total>max_bytes)return false;}
 for(uint32_t i=0;i<instances;++i)for(uint32_t j=0;j<6;++j){
  const auto& m=map_at(i,j);
  if(m.image_index==RW_RASTER_BASE_COLOR_NONE){if(m.repeat_mm!=0||m.channel!=0||m.factor!=1.f||m.bias!=0.f||m.cos_rotation!=1.f||m.sin_rotation!=0.f||m.offset_u!=0.f||m.offset_v!=0.f||m.address_mode!=0u)return false;continue;}
  if(m.image_index>=image_count||!(m.repeat_mm>=1.f&&m.repeat_mm<=10000.f)||m.channel>3||((j==0||j==4||j==5)&&m.channel!=0))return false;
  if(!(m.bias>=0.f&&m.bias<=1.f&&m.factor+m.bias>=-1e-7f&&m.factor+m.bias<=1.0000001f))return false;
  if(j==4&&(!(m.factor>=0.f&&m.factor<=1.f)||m.bias!=0.f))return false;
  if(!std::isfinite(m.cos_rotation)||!std::isfinite(m.sin_rotation)||std::abs(m.cos_rotation*m.cos_rotation+m.sin_rotation*m.sin_rotation-1.f)>1.e-5f||!(m.offset_u>=-1.f&&m.offset_u<=1.f&&m.offset_v>=-1.f&&m.offset_v<=1.f))return false;
  if(m.address_mode>2u)return false;
  used[m.image_index]=true;
 }
 return std::all_of(used.begin(),used.begin()+image_count,[](bool v){return v;});
}
inline bool valid(const RwRasterMaterialSetV7& s,uint32_t instances){
 if(s.size!=sizeof(s)||s.abi_version!=RW_RASTER_MATERIAL_ABI_V7||!s.image_count||s.image_count>rw_material_resources::image_limit||s.instance_count!=instances||!instances||instances>20000||!s.images||!s.maps)return false;
 return valid_v7_prefix(s.image_count,instances,s.images,[&](uint32_t i,uint32_t j)->const RwRasterMaterialMapV6&{return s.maps[i].slots[j];});
}
inline RwRasterMaterialSetV7 upgrade(const RwRasterMaterialSetV6& old,std::vector<RwRasterMaterialInstanceV7>& storage){
 storage.resize(old.instance_count);
 for(uint32_t i=0;i<old.instance_count;++i){for(uint32_t j=0;j<5;++j)storage[i].slots[j]=old.maps[i].slots[j];storage[i].slots[5]={UINT32_MAX,0.f,0u};}
 return {sizeof(RwRasterMaterialSetV7),RW_RASTER_MATERIAL_ABI_V7,old.image_count,old.instance_count,old.images,storage.data()};
}
}
static_assert(sizeof(RwRasterMaterialMapV6)==40&&sizeof(RwRasterMaterialInstanceV6)==200&&sizeof(RwRasterMaterialInstanceV7)==240&&sizeof(RwRasterMaterialSetV7)==32);
