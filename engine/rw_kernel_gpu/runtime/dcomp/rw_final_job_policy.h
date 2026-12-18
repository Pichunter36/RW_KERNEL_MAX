#pragma once
#include <cstdint>
#include <cmath>
#include <string_view>
#include "../../backends/d3d12_raster/rw_raster_matrix.h"
#include "../../backends/rt_beauty/rt6_quality_policy.h"
namespace rw_final_job {
enum State : uint32_t { Idle=0,Queued=1,Running=2,Completed=3,Cancelled=4,Failed=5 };
inline constexpr bool active(State s) noexcept{return s==Queued||s==Running;}
// An uncertain submission is not a recoverable per-frame error. Keep the
// original diagnostic and require a NEW native session instead of replaying it.
inline bool session_reopen_required(std::string_view detail) noexcept {
 return detail.find("SESSION_REOPEN_REQUIRED")!=std::string_view::npos||
        detail.find("RW_RASTER_DEVICE_REMOVED")!=std::string_view::npos||
        detail.find("0x887A0005")!=std::string_view::npos|| // DXGI_ERROR_DEVICE_REMOVED
        detail.find("0x887A0006")!=std::string_view::npos|| // DXGI_ERROR_DEVICE_HUNG
        detail.find("0x887A0007")!=std::string_view::npos;  // DXGI_ERROR_DEVICE_RESET
}
inline constexpr bool valid(uint32_t w,uint32_t h,uint32_t spp,uint32_t depth) noexcept{
 return w>=16&&h>=16&&w<=4096&&h<=4096&&uint64_t(w)*h<=8400000ull&&
        rw_rt6_quality::valid_final_spp(spp)&&rw_rt6_quality::valid_final_depth(depth);
}
// The regional FINAL exception is only for the already captured GAS snapshot.
// Ordinary regional V2/V3, optical scenes and unsupported targets stay fenced.
inline constexpr bool regional_admitted(bool regional,bool gas,bool raw107_hdr,bool optical,
                                        uint32_t depth,bool adaptive,bool /*guides*/) noexcept {
 return !regional?!gas:gas&&raw107_hdr&&!optical&&rw_rt6_quality::gas_final_supported(depth,adaptive);
}
// Optical FINAL uses physical HDR only. Volume events are iterative, not
// recursive DXR calls; the selected surface depth remains meaningful.
inline constexpr bool sss_admitted(bool raw107_hdr,bool eligible,uint32_t depth,bool /*adaptive*/,bool guides) noexcept{
 return raw107_hdr&&eligible&&rw_rt6_quality::valid_final_depth(depth)&&!guides;
}
// Preserve vertical lens / orthographic span, camera pose and near/far.
inline bool reframe(float* p,const float* v,float* vp,uint32_t w,uint32_t h) noexcept{
 if(!p||!v||!vp||!w||!h||!rw_raster_math::finite(p,16)||!rw_raster_math::finite(v,16)||
    !(p[5]>0.f)||!(p[0]>0.f))return false;
 p[0]=p[5]*float(h)/float(w);rw_raster_math::mul_column(p,v,vp);
 return rw_raster_math::finite(vp,16);
}
inline constexpr bool next_sample(uint32_t prior,uint32_t reported,uint32_t target,uint64_t previousFence,uint64_t fence) noexcept{
 return prior<target&&reported==prior+1&&fence>previousFence&&fence!=UINT64_MAX;
}
}
