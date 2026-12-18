#include "rw_mikk_ffi.h"
#include "rw_mikk_corner_adapter.h"
#include <algorithm>
extern "C" int32_t rw_mikk_generate_v1(const float* positions, uint32_t vertex_count,
 const uint32_t* indices, uint32_t corner_count, const float* uv,
 const float* normals, float* tangents, uint32_t tangent_capacity){
 using namespace rw_mikk_corner;
 if(!positions||!indices||!uv||!normals||!tangents||!vertex_count||vertex_count>kMaxCorners||
    !corner_count||corner_count>kMaxCorners||corner_count%3||tangent_capacity!=4u*corner_count)return 1;
 try{
  Input in;
  in.positions_mm.assign(positions,positions+3u*vertex_count);
  in.indices.assign(indices,indices+corner_count);
  in.uv.assign(uv,uv+2u*corner_count);
  in.normals.assign(normals,normals+3u*corner_count);
  const auto result=generate(in);
  if(result.size()!=tangent_capacity)return 2;
  std::copy(result.begin(),result.end(),tangents);
  return 0;
 }catch(...){return 2;}
}
