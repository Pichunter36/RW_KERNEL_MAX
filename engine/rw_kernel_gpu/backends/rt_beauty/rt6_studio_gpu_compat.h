#pragma once
// Adapter only: historical Key/Fill/Rim -> generic GPU light list.
// Future Studio/Scene resolver can provide arbitrary rectangles using the same transport.
#include "rt6_studio_area_rig.h"
#include "../d3d12_raster/rw_raster_backend_abi.h"
#include "../../lighting/rw_lighting_gpu_list.h"
namespace rw_rt6 {

// LIGHT-3: custom Studio lights are generated from a NEUTRAL Key archetype,
// then moved in rig-local, radius-normalised coordinates. No fixed [3] limit.
inline void append_user_studio_lights(std::vector<rw_lighting_gpu::RectLight>& out,
 const rw_rt6::Frame& frame,const RwRasterStudioUserLightV1* users,uint32_t count){
 if(count>253u||(count&&!users))throw std::runtime_error("RW_LIGHT3_USER_LIST_INVALID");
 if(count==0u)return;
 const auto base=make_rig(frame,{1.f,1.f,1.f});
 const V3 right=unit(frame.right),up=unit(frame.up),front=mul(unit(frame.forward),-1.f);
 const float R=std::clamp(frame.radius,10.f,1.e7f);
 for(uint32_t i=0;i<count;++i){
  const auto& u=users[i];
  if(u.rotation_enabled[3]==0.f)continue;
  if(u.rotation_enabled[3]!=1.f||!std::isfinite(u.offset_intensity[3])||
     u.offset_intensity[3]<0.f||u.offset_intensity[3]>8.f||
     !std::isfinite(u.color_width[3])||u.color_width[3]<.25f||u.color_width[3]>3.f||
     !std::isfinite(u.height_reserved[0])||u.height_reserved[0]<.25f||u.height_reserved[0]>3.f)
     throw std::runtime_error("RW_LIGHT3_USER_LIGHT_INVALID");
  rw_lighting_gpu::RectLight v;
  for(unsigned j=0;j<4;++j){
   v.centerHalfWidth[j]=base.cbv[j];
   v.tangentHalfHeight[j]=base.cbv[12u+j];
   v.normalCalibration[j]=base.cbv[24u+j];
  }
  for(unsigned axis=0;axis<3;++axis){
   if(!std::isfinite(u.offset_intensity[axis])||u.offset_intensity[axis]< -3.f||u.offset_intensity[axis]>3.f||
      !std::isfinite(u.color_width[axis])||u.color_width[axis]<0.f||u.color_width[axis]>1.f||
      !std::isfinite(u.rotation_enabled[axis])||u.rotation_enabled[axis]< -180.f||u.rotation_enabled[axis]>180.f)
    throw std::runtime_error("RW_LIGHT3_USER_LIGHT_VALUE_INVALID");
  }
  V3 center{v.centerHalfWidth[0],v.centerHalfWidth[1],v.centerHalfWidth[2]};
  center=add(center,mul(right,u.offset_intensity[0]*R));
  center=add(center,mul(up,u.offset_intensity[1]*R));
  center=add(center,mul(front,u.offset_intensity[2]*R));
  v.centerHalfWidth[0]=center.x;v.centerHalfWidth[1]=center.y;v.centerHalfWidth[2]=center.z;
  v.centerHalfWidth[3]*=u.color_width[3];
  v.tangentHalfHeight[3]*=u.height_reserved[0];
  // Preserve the generalized rotation contract even though Studio UI hides it.
  V3 tangent=unit({v.tangentHalfHeight[0],v.tangentHalfHeight[1],v.tangentHalfHeight[2]});
  V3 normal=unit({v.normalCalibration[0],v.normalCalibration[1],v.normalCalibration[2]});
  V3 bitangent=unit(cross(normal,tangent));
  bitangent=rotate_about(bitangent,tangent,u.rotation_enabled[0]);
  normal=rotate_about(normal,tangent,u.rotation_enabled[0]);
  tangent=rotate_about(tangent,bitangent,u.rotation_enabled[1]);
  normal=rotate_about(normal,bitangent,u.rotation_enabled[1]);
  tangent=rotate_about(tangent,normal,u.rotation_enabled[2]);
  tangent=unit(tangent);normal=unit(normal);
  v.tangentHalfHeight[0]=tangent.x;v.tangentHalfHeight[1]=tangent.y;v.tangentHalfHeight[2]=tangent.z;
  v.normalCalibration[0]=normal.x;v.normalCalibration[1]=normal.y;v.normalCalibration[2]=normal.z;
  v.colorIntensity={u.color_width[0],u.color_width[1],u.color_width[2],u.offset_intensity[3]};
  out.push_back(v);
 }
}
inline rw_lighting_gpu::List studio_to_gpu_list(const Rig& rig,
                                                const std::array<float,3>& intensity,
                                                const RwRasterStudioLightDetailV1* details=nullptr){
    const float colors[3][3]={{1.f,.96f,.91f},{.76f,.84f,1.f},{1.f,1.f,1.f}};
    std::vector<rw_lighting_gpu::RectLight> out;
    out.reserve(3);
    for(unsigned i=0;i<3;i++){
        rw_lighting_gpu::RectLight light;
        for(unsigned row=0;row<3;row++){
            const auto offset=(row*3u+i)*4u;
            auto* dest=row==0?light.centerHalfWidth.data():
                       row==1?light.tangentHalfHeight.data():light.normalCalibration.data();
            for(unsigned j=0;j<4;j++)dest[j]=rig.cbv[offset+j];
        }
        light.colorIntensity={details?details[i].color_linear[0]:colors[i][0],
            details?details[i].color_linear[1]:colors[i][1],
            details?details[i].color_linear[2]:colors[i][2],intensity[i]};
        out.push_back(light);
    }
    return rw_lighting_gpu::make_list(std::move(out));
}
} // namespace rw_rt6
