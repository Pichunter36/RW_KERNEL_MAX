#pragma once
// RT6-0: portable read-only evidence derived from the raster RT3D diagnostic.
// A dispatch sample counter is NOT an independently verified per-pixel SPP.
// No DXR/NRD/Windows dependency and no change to existing V1 PODs.
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cerrno>
#include <cstdlib>

namespace rw_rt6_telemetry {
struct Evidence {
 bool valid=false;
 std::uint32_t rt_dispatch_samples=0;
 std::uint32_t nrd_frame_index=0;
 std::uint32_t nrd_history_reset=0;
};
inline bool read_unsigned(const char* text,const char* key,std::uint32_t& result) noexcept {
 if(!text||!key||!*key)return false;
 const std::size_t length=std::strlen(key);
 for(const char* p=text;(p=std::strstr(p,key))!=nullptr;++p){
  if(p!=text && p[-1]!=';')continue;
  if(p[length]!='=')continue;
  const char* number=p+length+1;
  if(*number<'0'||*number>'9')return false;
  errno=0;
  char* end=nullptr;
  const auto value=std::strtoull(number,&end,10);
  if(errno==ERANGE||end==number||(*end!=';'&&*end!='\0')||
     value>0xFFFFFFFFull)return false;
  result=static_cast<std::uint32_t>(value);
  return true;
 }
 return false;
}
inline Evidence parse(const char* text) noexcept {
 Evidence result{};
 result.valid=read_unsigned(text,"rt3dSamples",result.rt_dispatch_samples)&&
  read_unsigned(text,"nrdFrameIndex",result.nrd_frame_index)&&
  read_unsigned(text,"nrdHistoryReset",result.nrd_history_reset)&&
  result.nrd_history_reset<=1u;
 return result;
}
inline bool append_to_prepare(char* dest,std::size_t size,double gpu,double record,double fence,
                             const Evidence& evidence) noexcept {
 if(!dest||size==0||!evidence.valid)return false;
 const auto n=std::snprintf(dest,size,
  "gpuBeautyMs=%.3f;recordMs=%.3f;fenceWaitMs=%.3f;rt3dSamples=%u;nrdFrameIndex=%u;nrdHistoryReset=%u",
  gpu,record,fence,evidence.rt_dispatch_samples,evidence.nrd_frame_index,evidence.nrd_history_reset);
 return n>=0&&static_cast<std::size_t>(n)<size;
}
} // namespace rw_rt6_telemetry
