#include "../../runtime/dcomp/rw_final_material_policy.h"
#include "../../runtime/dcomp/rw_optical_scene_policy.h"
// RW08 I5: renderer-provider bridge from independent D3D12 raster lease to
// independent DirectComposition presenter. No Wry, RW_KERNEL or MAX headers.
#define RW08_VIEWPORT_HOST_BUILD
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include "rw08_viewport_host_abi.h"
#include "rw08_preview_material_mapping.h"
#include "../../backends/d3d12_raster/rw_authored_uv_route.h"
#include "../../backends/d3d12_raster/rw_authored_frame_cache.h"
#include "../../runtime/dcomp/rw_rt6_frame_telemetry.h"
#include "../../runtime/rw_gpu_runtime_log.h"
#include "../../backends/rt_beauty/rt_interactive_modes_policy.h"
#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <mutex>
#include <optional>
#include <unordered_map>
#include <stdexcept>
#include <vector>
#include <array>
#include <cmath>
#include "rw08_material_preview_geometry.h"
#include "../../backends/d3d12_raster/rw_material_repeat_axes_v8.h"

namespace {
struct Host {
  std::mutex lock;
  uint64_t raster=0,presenter=0;
  bool bound=false,has_lease=false;
  bool dlaa_last_frame=false,sr_last_frame=false,rr_last_frame=false;
  uint64_t rr_draw_fence=0,rr_log_presents=0;
  uint32_t rr_debug_view=0;
  RwRasterFrameLeaseV1 lease{};
  uint32_t draw_calls=0,mode=0;
  double last_prepare_cpu_ms=0.;
  uint64_t diagnostic_last_scene=UINT64_MAX;
  // Render diagnostics copied BEFORE grid/overlay submit overwrites the fence.
  double last_beauty_gpu_ms=-1.,last_record_ms=-1.,last_fence_wait_ms=-1.;
  explicit Host(uint64_t id):raster(id){}
  void cancel(){
    // Never retain a rejected or superseded temporal staging packet.
    if(raster && rw_gpu_raster_temporal_discard_v1(raster)!=0)
      throw std::runtime_error("RW08_AA1BB_TEMPORAL_DISCARD_FAILED");
    if(has_lease){const auto lease_id=lease.lease_id;has_lease=false;
      lease={};if(rw_gpu_raster_release_frame_v1(raster,lease_id)!=0)
        throw std::runtime_error("RW08_I5_GPU_LEASE_RELEASE_FAILED");}
  }
  void close(){cancel();
    if(bound)throw std::runtime_error("RW08_I5_UNBIND_REQUIRED");
    if(presenter){if(rw_present_dcomp_close_v1(presenter)!=0)
      throw std::runtime_error("RW08_I5_PRESENTER_CLOSE_FAILED");presenter=0;}
    if(raster){if(rw_gpu_raster_close_v1(raster)!=0)
      throw std::runtime_error("RW08_I5_RASTER_CLOSE_FAILED");raster=0;}
  }
};
std::mutex registry_lock;
std::unordered_map<uint64_t,std::shared_ptr<Host>> hosts;
std::atomic<uint64_t> next_id{1};
std::shared_ptr<Host> find(uint64_t id){
  std::lock_guard<std::mutex> guard(registry_lock);
  const auto it=hosts.find(id);return it==hosts.end()?nullptr:it->second;
}
void diag(char* out,const char* msg){std::snprintf(out,128,"%.127s",msg);}
void fail(int32_t* status,char* diagnostic,const char* reason){
  rw_gpu_runtime_log::write("viewport","[ERROR] RW_GPU_HOST_FAILED; %s\n",reason?reason:"UNKNOWN");
  *status=-2;diag(diagnostic,reason);
}
void copy_info(const Host& h,Rw08ViewportFrameV1& out){
  out.width=h.lease.width;out.height=h.lease.height;
  out.scene_revision=h.lease.scene_revision;
  out.completed_fence=h.lease.completed_fence;
  out.frame_sequence=h.lease.frame_sequence;
  out.mode=h.mode;out.draw_calls=h.draw_calls;
  out.requires_visual_bind=h.bound?0u:1u;
}
}
RW08_HOST_API uint32_t rw08_host_abi_version() noexcept{return RW08_VIEWPORT_HOST_ABI_V1;}
RW08_HOST_API int32_t rw08_host_open_v1(const wchar_t* shaders,
  Rw08ViewportHostInfoV1* out) noexcept {
  if(!out||out->size!=sizeof(*out)||!shaders)return -1;
  *out={};out->size=sizeof(*out);out->abi_version=RW08_VIEWPORT_HOST_ABI_V1;
  try{
    RwRasterSessionInfoV1 opened{};opened.size=sizeof(opened);
    if(rw_gpu_raster_open_v1(shaders,&opened)!=0)throw std::runtime_error(opened.diagnostic);
    auto host=std::make_shared<Host>(opened.session);
    std::lock_guard<std::mutex> lock(registry_lock);
    if(hosts.size()>=1){rw_gpu_raster_close_v1(opened.session);
      throw std::runtime_error("RW08_I5_SINGLE_NATIVE_VIEWPORT_ONLY");}
    const auto id=next_id++;hosts.emplace(id,std::move(host));
    out->session=id;out->raster_caps=opened.capabilities;
    rw_gpu_runtime_log::write("viewport","[INFO] RW_MAT206_SESSION; host=%llu rasterSession=%llu\n",(unsigned long long)id,(unsigned long long)opened.session);
    diag(out->diagnostic,"RW08_I5_RASTER_HOST_OPEN");return 0;
  }catch(const std::exception& e){fail(&out->status,out->diagnostic,e.what());return -2;}
}
static int32_t rw08_host_prepare_impl(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterGridRequestV1* grid,
 const RwRasterOverlayRequestV1* overlay,Rw08ViewportFrameV1* out,
 const RwRasterTemporalFrameV1* temporal=nullptr,
 const RwRasterDlaaCameraV1* dlaa_camera=nullptr,
 const RwAuthoredUvSetV1* uv=nullptr,const uint64_t* uids=nullptr,const RwAuthoredFrameSetV1* frames=nullptr,const rw_compiled_material::Request* compiled=nullptr,uint64_t resident_scene_token=0,const RwRasterRegionalV2* regional=nullptr
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
 ,const void* gas=nullptr,const RwRasterRegionalUniformV1* gas_regional=nullptr
#endif
 ) noexcept {
 if(!draw||(draw->mode==RW_RASTER_MODE_BEAUTY&&!beauty)||
    (beauty&&draw->mode!=RW_RASTER_MODE_BEAUTY&&
      draw->mode!=RW_RASTER_MODE_SOLID&&
      draw->mode!=RW_RASTER_MODE_SOLID_TRIANGLE_WIRE&&
      draw->mode!=RW_RASTER_MODE_SOLID_CREASE_EDGES))return -1;
 if(!draw||!out||out->size!=sizeof(*out)||
    draw->size!=sizeof(*draw)||draw->abi_version!=RW_RASTER_ABI_V1)return -1;
 *out={};out->size=sizeof(*out);out->abi_version=RW08_VIEWPORT_HOST_ABI_V1;
 auto host=find(id);if(!host)return -3;
 try{
   std::lock_guard<std::mutex> lock(host->lock);
   host->cancel(); // never pin more than one lease through another frame
   const auto prepare_started=std::chrono::steady_clock::now();
   // Camera stage is optional and NVIDIA-only. A rejected camera cannot
   // block the normal Beauty fallback; the raster input gate stays closed.
   RwPresentNvidiaStatusV1 nv{};nv.size=sizeof(nv);
   const bool proxy_ready=host->presenter &&
       rw_present_dcomp_nvidia_status_v1(host->presenter,&nv)==0 &&
       nv.proxy_active==1u && nv.proxy_present_calls>0;
   if(rw_gpu_raster_nvidia_proxy_present_observed_v1(host->raster,proxy_ready?1u:0u)!=0)
     throw std::runtime_error("RW08_DLAA_PRESENT_PROXY_STATUS_FAILED");
   if(dlaa_camera && draw->mode==RW_RASTER_MODE_BEAUTY)
     (void)rw_gpu_raster_dlaa_camera_stage_v1(host->raster,draw,dlaa_camera);
   if(temporal && rw_gpu_raster_temporal_stage_v1(host->raster,draw,temporal)!=0)
     throw std::runtime_error("RW08_AA1BB_GPU_METADATA_STAGE_FAILED");
   RwRasterDrawInfoV1 drawn{};drawn.size=sizeof(drawn);
   const int32_t render=
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
      gas?rw_gpu_raster_draw_captured_gas_workbench_v1(host->raster,draw,beauty,&drawn,gas_regional,gas,uv,uids,frames):
#endif
      regional?rw_gpu_raster_draw_regional_scene_v2(host->raster,draw,beauty,&drawn,regional,compiled,uv,uids,frames,resident_scene_token):compiled&&resident_scene_token?rw_gpu_raster_draw_resident_scene_v1(host->raster,draw,beauty,&drawn,compiled,uv,uids,frames,resident_scene_token):compiled?rw_gpu_raster_draw_compiled_scene_v1(host->raster,draw,beauty,&drawn,compiled,uv,uids,frames,0u,0u):frames?rw_gpu_raster_draw_authored_frames_v1(host->raster,draw,beauty,&drawn,nullptr,uv,uids,frames):uv?rw_gpu_raster_draw_authored_uv_v1(host->raster,draw,beauty,&drawn,nullptr,uv,uids,0u,0u):beauty
      ?(draw->mode==RW_RASTER_MODE_BEAUTY
          ?rw_gpu_raster_draw_beauty_v1(host->raster,draw,beauty,&drawn)
          :rw_gpu_raster_draw_material_v1(host->raster,draw,beauty,&drawn))
      :rw_gpu_raster_draw_v1(host->raster,draw,&drawn);
   if(render!=0)throw std::runtime_error(drawn.diagnostic);
   const auto phase=[&](const char* key)->double {
     const char* start=std::strstr(drawn.diagnostic,key);
     if(!start)return -1.;
     double value=-1.;
     const char* number=start+std::strlen(key);
     char* end=nullptr;
     value=std::strtod(number,&end);
     if(end==number||!std::isfinite(value)||value<0.||value>30000.)return -1.;
     return value;
   };
   host->last_beauty_gpu_ms=phase("gpuBeautyMs=");
   host->last_record_ms=phase("recordMs=");
   host->last_fence_wait_ms=phase("fenceWaitMs=");
   host->dlaa_last_frame=rw_gpu_raster_nvidia_dlaa_frame_status_v1(host->raster)==1;
   host->sr_last_frame=rw_gpu_raster_nvidia_sr_frame_status_v1(host->raster)==1;
   host->rr_last_frame=rw_gpu_raster_rr_frame_status_v1(host->raster)==1;
   host->rr_draw_fence=host->rr_last_frame?drawn.completed_fence:0;
   const auto* rrDiagnostic=beauty?rw_raster_beauty_rt6_v11(beauty):nullptr;
   host->rr_debug_view=host->rr_last_frame&&rrDiagnostic?rw_rt_modes::rr_debug_view(rrDiagnostic->diagnostic_view):0u;
   if(grid && rw_gpu_raster_grid_v1(host->raster,grid)!=0)
     throw std::runtime_error("RW08_I5_GRID_FAILED");
   if(overlay && rw_gpu_raster_overlay_v1(host->raster,overlay)!=0)
     throw std::runtime_error("RW08_I5_OVERLAY_FAILED");
   host->lease.size=sizeof(host->lease);
   if(rw_gpu_raster_export_frame_v1(host->raster,&host->lease)!=0)
     throw std::runtime_error("RW08_I5_FRAME_LEASE_FAILED");
   host->has_lease=true;
   if(!host->presenter){
     if(rw_present_dcomp_open_v1(host->lease.width,host->lease.height,
         host->lease.adapter_luid,&host->presenter)!=0)
       throw std::runtime_error("RW08_I5_DCOMP_PRESENTER_OPEN_FAILED");
   }
   host->mode=draw->mode;host->draw_calls=drawn.draw_calls;
   host->last_prepare_cpu_ms=std::chrono::duration<double,std::milli>(
       std::chrono::steady_clock::now()-prepare_started).count();
   copy_info(*host,*out);
   if(host->diagnostic_last_scene!=out->scene_revision){
     host->diagnostic_last_scene=out->scene_revision;
     rw_gpu_runtime_log::write("viewport","[INFO] RW_MAT206_PREPARED; host=%llu rasterSession=%llu scene=%llu fence=%llu mode=%u prepareMs=%.3f gpuMs=%.3f\n",
       (unsigned long long)id,(unsigned long long)host->raster,(unsigned long long)out->scene_revision,(unsigned long long)out->completed_fence,out->mode,host->last_prepare_cpu_ms,host->last_beauty_gpu_ms);
   }
   // RC82-S4A: the native scheduler reads timing from the PREPARE receipt.
   // Previously only PUBLISH wrote gpuBeautyMs, so valid GPU timings were
   // silently replaced with 0.0ms in the managed viewport benchmark.
   // -1.0 explicitly means hardware timestamp unavailable (never zero).
   std::snprintf(out->diagnostic,sizeof(out->diagnostic),
       "gpuBeautyMs=%.3f;recordMs=%.3f;fenceWaitMs=%.3f",
       host->last_beauty_gpu_ms,host->last_record_ms,host->last_fence_wait_ms);
   // RT6-0: preserve the existing timing receipt, add source telemetry only
   // when it fits completely into the unchanged 128-byte V1 diagnostic.
   const auto rt6=rw_rt6_telemetry::parse(drawn.diagnostic);
   if(rt6.valid){
     char expanded[sizeof(out->diagnostic)]{};
     if(rw_rt6_telemetry::append_to_prepare(expanded,sizeof(expanded),
         host->last_beauty_gpu_ms,host->last_record_ms,host->last_fence_wait_ms,rt6))
       std::memcpy(out->diagnostic,expanded,sizeof(expanded));
   }
   return 0;
 }catch(const std::exception& e){
    try{host->cancel();}catch(...){}
    fail(&out->status,out->diagnostic,e.what());return -2;
 }
}
RW08_HOST_API int32_t rw08_host_prepare_v1(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterGridRequestV1* grid,
 const RwRasterOverlayRequestV1* overlay,Rw08ViewportFrameV1* out) noexcept {
 return rw08_host_prepare_impl(id,draw,nullptr,grid,overlay,out);
}
RW08_HOST_API int32_t rw08_host_prepare_beauty_v1(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterGridRequestV1* grid,
 const RwRasterOverlayRequestV1* overlay,Rw08ViewportFrameV1* out) noexcept {
 if(!beauty||!rw_raster_beauty_header_compatible(beauty))
   return -1;
 return rw08_host_prepare_impl(id,draw,beauty,grid,overlay,out);
}
RW08_HOST_API int32_t rw08_host_prepare_temporal_v2(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterTemporalFrameV1* temporal,const RwRasterGridRequestV1* grid,
 const RwRasterOverlayRequestV1* overlay,Rw08ViewportFrameV1* out) noexcept {
 if(!temporal||!draw||(draw->mode==RW_RASTER_MODE_BEAUTY&&!beauty)||
    (beauty&&(!rw_raster_beauty_header_compatible(beauty))))
   return -1;
 return rw08_host_prepare_impl(id,draw,beauty,grid,overlay,out,temporal);
}
// RC72: additional camera packet without changing any existing Host V1/V2 POD.
RW08_HOST_API int32_t rw08_host_prepare_temporal_v3(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,
 const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
 Rw08ViewportFrameV1* out) noexcept {
 if(!temporal||!camera||!draw||(draw->mode==RW_RASTER_MODE_BEAUTY&&!beauty)||
    (beauty&&(!rw_raster_beauty_header_compatible(beauty))))
   return -1;
 return rw08_host_prepare_impl(id,draw,beauty,grid,overlay,out,temporal,camera);
}

// RC79-HF1: reuse the exact accepted Beauty/Spatial/DLAA SDR base. No draw,
// grid, NVIDIA evaluation, camera staging or temporal-history mutation.
RW08_HOST_API int32_t rw08_host_prepare_overlay_only_v1(uint64_t id,
 const RwRasterOverlayRequestV1* overlay,Rw08ViewportFrameV1* out) noexcept {
 if(!overlay||!out||out->size!=sizeof(*out))return -1;
 *out={};out->size=sizeof(*out);out->abi_version=RW08_VIEWPORT_HOST_ABI_V1;
 auto host=find(id);if(!host)return -3;
 try {
   std::lock_guard<std::mutex> lock(host->lock);
   if(!host->bound||!host->presenter||!host->draw_calls)
     throw std::runtime_error("RW08_OVERLAY_ONLY_NO_ACCEPTED_BASE");
   host->cancel();
   if(rw_gpu_raster_overlay_v1(host->raster,overlay)!=0)
     throw std::runtime_error("RW08_OVERLAY_ONLY_RASTER_RECOMPOSE_FAILED");
   host->lease.size=sizeof(host->lease);
   if(rw_gpu_raster_export_frame_v1(host->raster,&host->lease)!=0)
     throw std::runtime_error("RW08_OVERLAY_ONLY_FRAME_EXPORT_FAILED");
   host->has_lease=true;
   copy_info(*host,*out);
   host->last_prepare_cpu_ms=0.;
   diag(out->diagnostic,"RW08_OVERLAY_ONLY_CACHED_BEAUTY_RECOMPOSED");
   return 0;
 }catch(const std::exception& e){
   try{host->cancel();}catch(...){}
   fail(&out->status,out->diagnostic,e.what());return -2;
 }
}
RW08_HOST_API int32_t rw08_host_set_environment_rotation_v1(
    uint64_t id,float degrees) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return rw_gpu_raster_set_environment_rotation_v1(host->raster,degrees);
}
RW08_HOST_API int32_t rw08_host_set_environment_asset_v1(
    uint64_t id,const wchar_t* path) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return rw_gpu_raster_set_environment_asset_v1(host->raster,path);
}
RW08_HOST_API int32_t rw08_host_nvidia_dlaa_frame_status_v1(uint64_t id) noexcept {
 auto host=find(id);if(!host)return -1;
 std::lock_guard<std::mutex> lock(host->lock);
 return host->dlaa_last_frame?1:0;
}
RW08_HOST_API int32_t rw08_host_nvidia_sr_frame_status_v1(uint64_t id) noexcept {
 auto host=find(id);if(!host)return -1;
 std::lock_guard<std::mutex> lock(host->lock);
 return host->sr_last_frame?1:0;
}
RW08_HOST_API int32_t rw08_host_reconstruction_status_v1(uint64_t id,char* message,uint32_t capacity) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return rw_gpu_raster_reconstruction_status_v1(host->raster,message,capacity);
}
RW08_HOST_API int32_t rw08_host_rt_progressive_status_v1(
    uint64_t id,char* message,uint32_t capacity) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return rw_gpu_raster_rt_progressive_status_v1(host->raster,message,capacity);
}
RW08_HOST_API int32_t rw08_host_final_sample_v1(uint64_t id,const RwRasterDrawRequestV1* draw,
 const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out) noexcept {
 return rw08_host_final_sample_v2(id,draw,beauty,out,0u);
}
RW08_HOST_API int32_t rw08_host_final_sample_v2(uint64_t id,const RwRasterDrawRequestV1* draw,
 const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,uint32_t adaptive) noexcept {
 auto host=find(id);if(adaptive>1u||!host||!draw||!beauty||!out||out->size!=sizeof(*out)||draw->mode!=RW_RASTER_MODE_BEAUTY)return -1;
 try{std::lock_guard<std::mutex> lock(host->lock);
  if(host->has_lease)return -4;
  return rw_gpu_raster_draw_final_sample_v2(host->raster,draw,beauty,out,adaptive);
 }catch(...){return -2;}
}


RW08_HOST_API int32_t rw08_host_set_rt_render_profile_v1(uint64_t id,uint32_t profile) noexcept {
 auto host=find(id);if(!host||profile>1u)return -1;
 std::lock_guard<std::mutex> lock(host->lock);
 return rw_gpu_raster_set_rt_render_profile_v1(host->raster,profile);
}
RW08_HOST_API int32_t rw08_host_set_rt_progressive_v1(uint64_t id,uint32_t enabled) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return rw_gpu_raster_set_rt_progressive_v1(host->raster,enabled);
}
RW08_HOST_API int32_t rw08_host_set_effects_v1(uint64_t id,uint32_t mode,
    uint32_t flags,float ao_strength,float ao_radius_px,float contact_strength) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return rw_gpu_raster_set_effects_v1(host->raster,mode,flags,ao_strength,ao_radius_px,contact_strength);
}
RW08_HOST_API int32_t rw08_host_set_shadows_v1(uint64_t id,uint32_t mode,
    uint32_t enabled,float strength) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return rw_gpu_raster_set_shadows_v1(host->raster,mode,enabled,strength);
}
RW08_HOST_API int32_t rw08_host_set_reflections_v1(uint64_t id,uint32_t mode,
    uint32_t enabled,float strength,float max_distance,float max_roughness,uint32_t steps) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return rw_gpu_raster_set_reflections_v1(host->raster,mode,enabled,strength,max_distance,max_roughness,steps);
}
RW08_HOST_API int32_t rw08_host_bind_v1(uint64_t id,void* visual) noexcept {
 auto host=find(id);if(!host||!visual)return -1;
 std::lock_guard<std::mutex> lock(host->lock);
 if(!host->presenter)return -3;
 if(rw_present_dcomp_bind_visual_v1(host->presenter,visual)!=0)return -2;
 host->bound=true;return 0;
}
RW08_HOST_API int32_t rw08_host_unbind_v1(uint64_t id,void* visual) noexcept {
 auto host=find(id);if(!host||!visual)return -1;
 std::lock_guard<std::mutex> lock(host->lock);
 if(!host->bound)return 0;
 if(rw_present_dcomp_unbind_visual_v1(host->presenter,visual)!=0)return -2;
 host->bound=false;return 0;
}
RW08_HOST_API int32_t rw08_host_publish_v1(uint64_t id,Rw08ViewportFrameV1* out) noexcept {
 if(!out||out->size!=sizeof(*out))return -1;
 *out={};out->size=sizeof(*out);out->abi_version=RW08_VIEWPORT_HOST_ABI_V1;
 auto host=find(id);if(!host)return -3;
 try{
  std::lock_guard<std::mutex> lock(host->lock);
  if(!host->bound||!host->has_lease)throw std::runtime_error("RW08_I5_NO_BOUND_PREPARED_FRAME");
  RwPresentGpuFrameV1 frame{};frame.size=sizeof(frame);frame.abi_version=RW_PRESENT_FRAME_ABI_V1;
  frame.width=host->lease.width;frame.height=host->lease.height;
  frame.format=host->lease.dxgi_format;frame.texture_handle=host->lease.texture_handle;
  frame.fence_handle=host->lease.fence_handle;
  frame.completed_fence=host->lease.completed_fence;frame.frame_sequence=host->lease.frame_sequence;
  frame.scene_revision=host->lease.scene_revision;frame.adapter_luid=host->lease.adapter_luid;
  RwPresentResultV1 presented{};presented.size=sizeof(presented);
  if(rw_present_dcomp_frame_v1(host->presenter,&frame,&presented)!=0)
    throw std::runtime_error(presented.diagnostic);
  if(host->rr_last_frame&&host->rr_draw_fence){
    ++host->rr_log_presents;
    if(rw_gpu_runtime_log::sample_frame(host->rr_log_presents)||rw_gpu_runtime_log::sample_frame(frame.frame_sequence))
      rw_gpu_runtime_log::write("viewport",host->rr_debug_view?"[INFO] RW_GPU_DEBUG_PRESENTED; frame=%llu drawFence=%llu presentFence=%llu output=%ux%u debugView=%u\n":"[INFO] RW_RR2B_PRESENTED; frame=%llu drawFence=%llu presentFence=%llu output=%ux%u debugView=%u\n",
        (unsigned long long)frame.frame_sequence,(unsigned long long)host->rr_draw_fence,(unsigned long long)frame.completed_fence,frame.width,frame.height,host->rr_debug_view);
  }else host->rr_log_presents=0;
  copy_info(*host,*out);host->cancel();
  out->requires_visual_bind=0;
  // Reuse existing diagnostic bytes; preserve the published V1 struct size.
  // Keep all six numbers in the 128-byte V1 diagnostic. The presenter's
  // human-readable prefix is deliberately not copied: success is status==0.
  const auto presenter_phase=[&](const char* key)->double {
      const char* hit=std::strstr(presented.diagnostic,key);
      if(!hit)return -1.;
      double value=-1.;
      const char* number=hit+std::strlen(key);
      char* end=nullptr;
      value=std::strtod(number,&end);
      return end!=number&&std::isfinite(value)&&value>=0.&&value<30000.?value:-1.;
  };
  std::snprintf(out->diagnostic,sizeof(out->diagnostic),
      "prepareMs=%.2f;gpuBeautyMs=%.2f;recordMs=%.2f;fenceWaitMs=%.2f;copyWaitMs=%.2f;dxgiPresentMs=%.2f",
      host->last_prepare_cpu_ms,host->last_beauty_gpu_ms,
      host->last_record_ms,host->last_fence_wait_ms,
      presenter_phase("copyWaitMs="),presenter_phase("dxgiPresentMs="));return 0;
 }catch(const std::exception& e){
  try{host->cancel();}catch(...){}
  fail(&out->status,out->diagnostic,e.what());return -2;
 }
}
RW08_HOST_API int32_t rw08_host_nvidia_present_status_v1(
    uint64_t id,RwPresentNvidiaStatusV1* result) noexcept {
  if(!result||result->size!=sizeof(*result))return -1;
  auto host=find(id);if(!host)return -3;
  std::lock_guard<std::mutex> lock(host->lock);
  if(!host->presenter)return -4;
  return rw_present_dcomp_nvidia_status_v1(host->presenter,result);
}
RW08_HOST_API int32_t rw08_host_temporal_history_settle_v1(uint64_t id,
    uint32_t accepted,uint64_t host_sequence,uint64_t viewport_epoch,
    uint64_t scene_revision,uint64_t frame_sequence,uint64_t completed_fence,
    uint32_t w,uint32_t h,uint32_t mode) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return rw_gpu_raster_temporal_history_settle_v1(host->raster,accepted,
     host_sequence,viewport_epoch,scene_revision,frame_sequence,completed_fence,w,h,mode);
}
RW08_HOST_API int32_t rw08_host_temporal_history_reset_v1(uint64_t id,
    uint64_t host_sequence) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return rw_gpu_raster_temporal_history_reset_v1(host->raster,host_sequence);
}
RW08_HOST_API int32_t rw08_host_cancel_v1(uint64_t id) noexcept {
 auto host=find(id);if(!host)return -3;
 try{std::lock_guard<std::mutex> lock(host->lock);host->cancel();return 0;}catch(...){return -2;}
}
RW08_HOST_API int32_t rw08_host_close_v1(uint64_t id) noexcept {
 std::shared_ptr<Host> host;
 {std::lock_guard<std::mutex> guard(registry_lock);
  auto it=hosts.find(id);if(it==hosts.end())return -3;
  host=it->second;}
 try{
  std::lock_guard<std::mutex> lock(host->lock);
  host->close();
  std::lock_guard<std::mutex> guard(registry_lock);hosts.erase(id);
  return 0;
 }catch(...){return -2;}
}

// Secondary native material preview. This is the ONLY intentional RGBA readback
// in RW08: max 768x768, off-STA, view-only, never the main viewport image.
namespace {
std::mutex preview_lock;
uint64_t preview_raster=0;
std::wstring preview_asset_path;
bool preview_typed_seen=false,preview_close_deferred=false,preview_optical=false;
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
bool preview_context=false;uint64_t preview_context_revision=1;
#endif
uint64_t preview_optical_revision=1;
std::unique_ptr<rw08_preview::Sample> preview_sample;
uint32_t preview_sample_shape=0,preview_sample_mapping=0;
float preview_sample_u=0,preview_sample_v=0,preview_sample_extent=0;
uint64_t preview_sample_revision=1;
bool preview_close_unlocked(){
  if(preview_raster){
    const auto rc=preview_typed_seen?rw_gpu_raster_try_close_typed_preview_v1(preview_raster):rw_gpu_raster_close_v1(preview_raster);
    if(rc!=0&&rc!=-3){preview_close_deferred=true;return false;}
    preview_raster=0;
  }
  preview_typed_seen=false;preview_close_deferred=false;preview_optical=false;preview_sample.reset();
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
  preview_context=false;
#endif
  return true;
}
}
RW08_HOST_API int32_t rw08_host_material_preview_asset_v1(
    const wchar_t* path) noexcept {
 std::lock_guard<std::mutex> lock(preview_lock);
 if(preview_close_deferred)return -2;
 const std::wstring wanted=(path&&path[0])?std::wstring(path):std::wstring();
 if(wanted==preview_asset_path)return 0;
 if(preview_raster && rw_gpu_raster_set_environment_asset_v1(
       preview_raster,wanted.empty()?nullptr:wanted.c_str())!=0)return -2;
 preview_asset_path=wanted;
 return 0;
}
static int32_t material_preview_impl(
  const wchar_t* shader_directory,const Rw08MaterialPreviewRequestV2* extended,
  float rotation_deg,uint8_t* rgba,uint64_t capacity,
  Rw08MaterialPreviewResultV1* out,const rw_compiled_material::Request* compiled,uint64_t token=0,uint32_t mapping=0,float sample_extent=0.f,const RwPbrUniformRowV1* optical=nullptr) noexcept {
 if(!extended||!out||out->size!=sizeof(*out)||extended->v1.size!=sizeof(*extended)||
    extended->v1.abi_version!=RW08_MATERIAL_PREVIEW_ABI_V2||!shader_directory||!rgba)return -1;
 const auto* req=&extended->v1;
 *out={};out->size=sizeof(*out);out->abi_version=RW08_MATERIAL_PREVIEW_ABI_V1;
 const char* stage="validate";
 // A rejected transport must not close or mutate an existing preview session.
 std::optional<rw_compiled_material::HostIngress> ingress;
 try{ingress.emplace(compiled);compiled=ingress->get();
     if(compiled&&compiled->instance_count!=1)throw std::runtime_error("RW_TX_CANONICAL_INGRESS_OWNER_COUNT");
 }catch(const std::exception& e){fail(&out->status,out->diagnostic,e.what());return -1;}
 try{
   if(!rw_final_material::valid(extended->emission_strength,true)||!rw_final_material::valid_color(extended->emission_color))throw std::runtime_error("RW08_MP_EMISSION_INVALID");
   const uint64_t bytes=uint64_t(req->width)*req->height*4;
   if(req->width<32||req->height<32||req->width>768||req->height>768||
      bytes>768ull*768*4||capacity<bytes||req->shape<1||req->shape>rw_relay::shape_id||mapping>2u||((mapping||token)&&!compiled)||
      req->lighting_mode>2||!std::isfinite(sample_extent)||(sample_extent!=0.f&&(sample_extent<1.f||sample_extent>10000.f))||!std::isfinite(rotation_deg)||
      rotation_deg<0.0f||rotation_deg>360.0f)
       throw std::runtime_error("RW08_MP_REQUEST_INVALID");
   const float f[]={req->angle,req->pitch,req->zoom,req->metallic,req->roughness,
     req->clearcoat,req->exposure,req->ambient,req->environment,req->key,
     req->fill,req->rim,req->base_color_linear[0],req->base_color_linear[1],req->base_color_linear[2]};
   for(float v:f)if(!std::isfinite(v))throw std::runtime_error("RW08_MP_NONFINITE_INPUT");
   if(std::abs(req->angle)>1000.f||std::abs(req->pitch)>1.41f||
      req->zoom<0.35f||req->zoom>2.8f||
      req->metallic<0||req->metallic>1||req->roughness<0.04f||req->roughness>1||
      req->clearcoat<0||req->clearcoat>1||req->exposure<0.25f||req->exposure>4||
      req->ambient<0||req->ambient>2||req->environment<0||req->environment>3||
      req->key<0||req->key>8||req->fill<0||req->fill>8||req->rim<0||req->rim>8)
      throw std::runtime_error("RW08_MP_MATERIAL_LIGHTING_INVALID");
   for(float c:req->base_color_linear)if(c<0||c>1)
      throw std::runtime_error("RW08_MP_COLOR_INVALID");
   std::lock_guard<std::mutex> lock(preview_lock);
   if(preview_close_deferred){fail(&out->status,out->diagnostic,"RW_TX_PREVIEW_CLOSE_DEFERRED");return -2;}
   if(optical&&(req->shape!=1||req->lighting_mode!=0||req->width>256||req->height>256||token||mapping||sample_extent!=0.f||(compiled&&(compiled->image_count||compiled->execution||!compiled->indexed_size||compiled->instance_count!=1||!rw_compiled_material::admit(*compiled)))))throw std::runtime_error("RW_PBR_OPTICAL_PREVIEW_REQUIRES_SPHERE_HDRI_UNIFORM");
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
   if(preview_context&&!preview_close_unlocked())throw std::runtime_error("RW_TX_PREVIEW_CLOSE_DEFERRED");
#endif
   if(preview_raster&&preview_optical!=bool(optical)&&!preview_close_unlocked())throw std::runtime_error("RW_TX_PREVIEW_CLOSE_DEFERRED");
   stage="open";
   if(!preview_raster){
      RwRasterSessionInfoV1 init{};init.size=sizeof(init);
      if(rw_gpu_raster_open_material_preview_v1(shader_directory,&init)!=0)
        throw std::runtime_error(init.diagnostic);
      preview_raster=init.session;preview_optical=bool(optical);
      rw_gpu_runtime_log::write("preview","[INFO] RW_MATERIAL_PREVIEW_RASTER_SCOPE; inheritedRt=0\n");
      if(optical&& (rw_gpu_raster_set_rt_progressive_v1(preview_raster,1u)||rw_gpu_raster_set_rt_render_profile_v1(preview_raster,0u)))throw std::runtime_error("RW_PBR_OPTICAL_PREVIEW_DXR_INIT");
   }
   if(compiled)preview_typed_seen=true;
   stage="prepare";
   if(!preview_asset_path.empty() &&
      rw_gpu_raster_set_environment_asset_v1(preview_raster,preview_asset_path.c_str())!=0)
      throw std::runtime_error("RW08_MP_HDRI_ASSET_FAILED");
   if(rw_gpu_raster_set_environment_rotation_v1(preview_raster,rotation_deg)!=0)
      throw std::runtime_error("RW08_MP_ENVIRONMENT_ROTATION_FAILED");
   static const std::array<rw08_preview::Mesh,6> legacy={rw08_preview::sphere(),rw08_preview::box(),rw08_preview::cylinder(),rw08_preview::plane(),rw08_preview::slab(),rw08_preview::relay()};
   float fit_radius=105.f;uint32_t count=1;
   RwAuthoredUvMeshV1 uv_mesh{};RwAuthoredUvSetV1 uv_set{};uint64_t uids[2]={1,2};
   std::optional<rw08_preview_mapping::MappedPacket> mapped;
   const auto* draw_packet=compiled;
   if(compiled&&!compiled->image_count&&(mapping||sample_extent!=0.f))throw std::runtime_error("RW08_MP_INDEXED_UNIFORM_SAMPLE_REQUIRES_EXPLICIT_DOMAIN_POLICY");
   if(compiled&&compiled->execution&&(mapping||sample_extent!=0.f))throw std::runtime_error("RW08_MP_DYNAMIC_SAMPLE_REQUIRES_EXPLICIT_DOMAIN_POLICY");
   const bool custom_sample=mapping!=0u||sample_extent!=0.f;
   if(custom_sample){
       float u=0,v=0;
       if(mapping){const auto tile=rw08_preview_mapping::tile(*compiled);u=tile.first;v=tile.second;}
       if(!preview_sample||preview_sample_shape!=req->shape||preview_sample_mapping!=mapping||preview_sample_u!=u||preview_sample_v!=v||preview_sample_extent!=sample_extent){
           preview_sample=std::make_unique<rw08_preview::Sample>(sample_extent!=0.f?rw08_preview::sized_sample(req->shape,mapping,u,v,sample_extent):rw08_preview::sample(req->shape,mapping,u,v));
           preview_sample_shape=req->shape;preview_sample_mapping=mapping;preview_sample_u=u;preview_sample_v=v;preview_sample_extent=sample_extent;++preview_sample_revision;
           rw_gpu_runtime_log::write("preview","[INFO] RW_MP_SAMPLE_BUILD; shape=%u mapping=%u tile=%.3f x %.3f\n",req->shape,mapping,u,v);
       }
       fit_radius=preview_sample->radius;
       count=preview_sample->backing.indices.empty()?1u:2u;
   }
   if(mapping){
       mapped.emplace(*compiled,mapping,count);draw_packet=mapped->get();
       uv_mesh={0,0,uids[0],uint32_t(preview_sample->face.indices.size()),1000.f,preview_sample->corner_uv.data()};
       uv_set={sizeof(uv_set),RW_AUTHORED_UV_ABI_V1,1,0,preview_sample_revision,&uv_mesh};
   }
   const auto& mesh_data=custom_sample?preview_sample->face:legacy[req->shape-1];
   const auto mesh_record=[](const rw08_preview::Mesh& m){return RwRasterMeshV1{m.xyz.data(),uint32_t(m.xyz.size()/3),m.indices.data(),uint32_t(m.indices.size())};};
   RwRasterMeshV1 meshes[2]={mesh_record(mesh_data),{}};
   if(count==2)meshes[1]=mesh_record(preview_sample->backing);
   RwRasterInstanceV1 instances[2]{};auto& instance=instances[0];instance.mesh_index=0;
   // The projection matrix is explicitly separate, not tied to the app camera.
   float vp[16]{};
   rw08_preview::matrices(req->angle,req->pitch,req->zoom,req->width,req->height,
                          instance.model_column_major,vp,fit_radius);
   instance.base_rgba[0]=instance.base_rgba[1]=instance.base_rgba[2]=instance.base_rgba[3]=1.f;
   instances[1]=instance;instances[1].mesh_index=1;
   RwRasterBeautyMaterialV1 materials[2]{};auto& material=materials[0];
   std::copy(req->base_color_linear,req->base_color_linear+3,material.base_color_linear);
   material.metallic=req->metallic;material.roughness=req->roughness;
   material.clearcoat=req->clearcoat;material.opacity=1.f;material.reserved=extended->emission_strength;
   materials[1].base_color_linear[0]=materials[1].base_color_linear[1]=materials[1].base_color_linear[2]=.18f;
   materials[1].roughness=.65f;materials[1].opacity=1.f;
   RwRasterDrawRequestV1 draw{};draw.size=sizeof(draw);draw.abi_version=RW_RASTER_ABI_V1;
   draw.width=req->width;draw.height=req->height;draw.mode=RW_RASTER_MODE_BEAUTY;
   draw.mesh_count=draw.instance_count=count;draw.meshes=meshes;draw.instances=instances;
   std::copy(vp,vp+16,draw.view_projection_column_major);draw.scene_revision=custom_sample?preview_sample_revision:1;
   RwRasterBeautyRequestRt6V13 emissionBeauty{};
   auto& beauty=emissionBeauty.v12.v11.v10.v9.v8.v7.base;
   beauty.size=sizeof(RwRasterBeautyRequestV1);beauty.abi_version=RW_RASTER_BEAUTY_ABI_V1;beauty.material_count=count;
   RwRasterEmissionColorV1 emission_colors[2]={extended->emission_color,{}};
   if(extended->emission_strength>0.f){
      // Populate valid extension defaults: preview uses ordinary raster, not RT.
      auto& v7=emissionBeauty.v12.v11.v10.v9.v8.v7;
      v7.key_size=v7.fill_size=v7.rim_size=1.f;
      for(auto& light:v7.lights){light.color_linear[0]=light.color_linear[1]=light.color_linear[2]=1.f;light.width_scale=light.height_scale=1.f;}
      v7.quality_preset=2u;v7.target_spp=128u;
      emissionBeauty.v12.v11.v10.v9.v8.max_indirect_depth=3u;
      emissionBeauty.v12.v11.v10.v9.render_scale_percent=100u;
      emissionBeauty.v12.smooth_angle_degrees=25.f;emissionBeauty.v12.reserved_v12=rw_final_material::emission_v1;
      emissionBeauty.emission_colors=emission_colors;emissionBeauty.emission_color_count=count;
      beauty.size=sizeof(emissionBeauty);beauty.abi_version=RW_RASTER_BEAUTY_RT6_V13;
   }
   beauty.lighting_mode=req->lighting_mode;beauty.materials=materials;
   beauty.camera_position_xyz[2]=std::max(600.f,4.f*fit_radius);
   beauty.exposure=req->exposure;beauty.ambient=req->ambient;
   beauty.environment=req->environment;beauty.key=req->key;
   beauty.fill=req->fill;beauty.rim=req->rim;
   RwRasterDrawInfoV1 drawn{};drawn.size=sizeof(drawn);
   stage="draw";
   const auto draw_start=std::chrono::steady_clock::now();
   int32_t result=0;
   if(optical){
       // Existing native regional RAW107, one owner, one closed sphere; no new renderer.
       auto& raw=emissionBeauty.v12;auto& q=raw.v11.v10.v9.v8.v7;
       beauty.size=sizeof(raw);beauty.abi_version=RW_RASTER_BEAUTY_RT6_V12;
       q.key_size=q.fill_size=q.rim_size=1.f;for(auto& l:q.lights){for(auto& c:l.color_linear)c=1.f;l.width_scale=l.height_scale=1.f;}
       const auto previewProfile=rw_optical_scene::decode(*optical);
       const uint32_t opticalSamples=(previewProfile.advanced||previewProfile.mixed)?48u:16u;
       q.quality_preset=opticalSamples==16u?0u:5u;q.target_spp=opticalSamples;raw.v11.v10.custom_target_spp=opticalSamples==16u?0u:opticalSamples;raw.v11.v10.v9.v8.max_indirect_depth=3;
       raw.v11.v10.v9.render_scale_percent=100;raw.v11.diagnostic_view=107;raw.smooth_angle_degrees=25.f;raw.reserved_v12=1u;
       const uint32_t triangles=meshes[0].index_count/3;
       rw_regional_material_plan::InstanceRow rows[]={{0,triangles,0,1,0,0}};
       rw_regional_material_plan::Span spans[]={{0,triangles,0}};
       RwRasterRegionalV3 region={{{sizeof(region),RW_RASTER_REGIONAL_ABI_V3,1,1,1,0,rows,spans,materials},emission_colors},optical};
       draw.scene_revision=++preview_optical_revision;
       if(!rw_optical_scene::indexed_scope(&region.v2,compiled))throw std::runtime_error("RW_PBR_OPTICAL_INDEXED_PARITY");
       if(rw_gpu_raster_set_effects_v1(preview_raster,draw.mode,0u,0.f,12.f,0.f)||rw_gpu_raster_set_reflections_v1(preview_raster,draw.mode,0u,0.f,25.f,.72f,64u)||rw_gpu_raster_set_shadows_v1(preview_raster,draw.mode,0,.85f))throw std::runtime_error("RW_PBR_OPTICAL_PREVIEW_EFFECTS");
       for(uint32_t i=0;i<opticalSamples;++i){drawn={};drawn.size=sizeof(drawn);result=rw_gpu_raster_draw_regional_scene_v2(preview_raster,&draw,&beauty,&drawn,&region.v2,compiled,nullptr,nullptr,nullptr,compiled?draw.scene_revision:0u);if(result!=0)break;}
   }else result=(mapping||token)?rw_gpu_raster_draw_resident_preview_v1(preview_raster,&draw,&beauty,&drawn,draw_packet,mapping?&uv_set:nullptr,mapping?uids:nullptr,token):
       (compiled?rw_gpu_raster_draw_compiled_material_v1(preview_raster,&draw,&beauty,&drawn,compiled):rw_gpu_raster_draw_beauty_v1(preview_raster,&draw,&beauty,&drawn));
   if(result!=0)
     throw std::runtime_error(drawn.diagnostic);
   const auto read_start=std::chrono::steady_clock::now();
   stage="readback";
   char readback_diagnostic[128]{};
   if(rw_gpu_raster_debug_readback_diagnostic_v1(
        preview_raster,rgba,capacity,readback_diagnostic)!=0)
     throw std::runtime_error(std::string("RW08_MP_READBACK:")+readback_diagnostic);
   if((mapping||token)&&rw_gpu_runtime_log::preview_profile())rw_gpu_runtime_log::write("preview","[INFO] RW_MP_FRAME; token=%llu draw_ms=%.3f readback_ms=%.3f width=%u height=%u\n",(unsigned long long)token,std::chrono::duration<double,std::milli>(read_start-draw_start).count(),std::chrono::duration<double,std::milli>(std::chrono::steady_clock::now()-read_start).count(),req->width,req->height);
   out->width=req->width;out->height=req->height;
   out->byte_count=static_cast<uint32_t>(bytes);
   diag(out->diagnostic,optical?"RW08_MP_OPTICAL_RAW107_RGBA8":compiled?"RW08_MP_COMPILED_MATERIAL_RGBA8":"RW08_MP_NATIVE_STUDIO_IBL_RGBA8");return 0;
 }catch(const std::exception& e){
   rw_gpu_runtime_log::write("preview","[ERROR] RW_MAT149_PREVIEW_FAILED; stage=%s detail=%s\n",stage,e.what());
   // An invalid/lost D3D12 session is not reused after a failed preview.
   {std::lock_guard<std::mutex> lock(preview_lock);if(!preview_close_unlocked())rw_gpu_runtime_log::write("preview","[ERROR] RW_TX_PREVIEW_CLOSE_DEFERRED; unresolved GPU submission; retain session and module\n");}
   fail(&out->status,out->diagnostic,e.what());return -2;
 }
}

RW08_HOST_API int32_t rw08_host_material_preview_close_v1() noexcept {
 std::lock_guard<std::mutex> lock(preview_lock);return preview_close_unlocked()?0:-2;
}

RW08_HOST_API int32_t rw08_host_viewer_capture_request_v1(uint64_t id) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return host->presenter?rw_present_dcomp_capture_request_v1(host->presenter):-4;
}
RW08_HOST_API int32_t rw08_host_viewer_capture_error_v1(uint64_t id,char* out,uint32_t capacity) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return host->presenter?rw_present_dcomp_capture_error_v1(host->presenter,out,capacity):-4;
}
RW08_HOST_API int32_t rw08_host_viewer_capture_read_v1(uint64_t id,
 RwViewerSdrCaptureV1* info,uint8_t* rgba,uint64_t capacity) noexcept {
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->lock);
 return host->presenter?rw_present_dcomp_capture_read_v1(host->presenter,info,rgba,capacity):-4;
}

RW08_HOST_API int32_t rw08_host_prepare_authored_uv_v1(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,
 const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
 Rw08ViewportFrameV1* out,const RwRasterMaterialSetV7* textures,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids) noexcept {
 if(!uv||!uids||!temporal||!camera||!draw||
    !rw_authored_uv_route::admits(draw->mode,beauty!=nullptr,textures!=nullptr,false)||
    (beauty&&!rw_raster_beauty_header_compatible(beauty))||
    textures)return -1;
 return rw08_host_prepare_impl(id,draw,beauty,grid,overlay,out,temporal,camera,uv,uids);
}
RW08_HOST_API int32_t rw08_host_final_authored_uv_v1(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,
 uint32_t adaptive,const RwRasterMaterialSetV7* textures,const RwAuthoredUvSetV1* uv,const uint64_t* uids) noexcept {
 auto host=find(id);if(textures||!uv||!uids||adaptive>1u||!host||!draw||!beauty||!out||out->size!=sizeof(*out)||draw->mode!=RW_RASTER_MODE_BEAUTY)return -1;
 try{std::lock_guard<std::mutex> lock(host->lock);if(host->has_lease)return -4;
  return rw_gpu_raster_draw_authored_uv_v1(host->raster,draw,beauty,out,nullptr,uv,uids,1u,adaptive);
 }catch(...){return -2;}
}

RW08_HOST_API int32_t rw08_host_prepare_authored_frames_v1(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,
 const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
 Rw08ViewportFrameV1* out,const RwRasterMaterialSetV7* textures,
 const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept {
 if(!frames||!uv||!uids||!temporal||!camera||!draw||
    !rw_authored_uv_route::admits(draw->mode,beauty!=nullptr,textures!=nullptr,false)||
    (beauty&&!rw_raster_beauty_header_compatible(beauty))||
    textures)return -1;
 return rw08_host_prepare_impl(id,draw,beauty,grid,overlay,out,temporal,camera,uv,uids,frames);
}

RW08_HOST_API int32_t rw08_host_final_authored_frames_v1(uint64_t id,
 const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,RwRasterDrawInfoV1* out,
 uint32_t adaptive,const RwRasterMaterialSetV7* textures,const RwAuthoredUvSetV1* uv,const uint64_t* uids,
 const RwAuthoredFrameSetV1* frames) noexcept {
 auto host=find(id);if(textures||!frames||!uv||!uids||adaptive>1u||!host||!draw||!beauty||!out||out->size!=sizeof(*out)||draw->mode!=RW_RASTER_MODE_BEAUTY)return -1;
 try{std::lock_guard<std::mutex> lock(host->lock);if(host->has_lease)return -4;
  return rw_gpu_raster_draw_final_authored_frames_v1(host->raster,draw,beauty,out,adaptive,nullptr,uv,uids,frames);
 }catch(...){return -2;}
}

RW08_HOST_API int32_t rw08_host_prepare_compiled_scene_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
 Rw08ViewportFrameV1* out,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept {
 if(!temporal||!camera||!draw||!beauty||!compiled||!rw_compiled_material::admit(*compiled)||compiled->instance_count!=draw->instance_count)return -1;
 return rw08_host_prepare_impl(id,draw,beauty,grid,overlay,out,temporal,camera,uv,uids,frames,compiled);
}
// Private worker-owned token, never supplied by editor/JS. Structural admission
// remains mandatory on both paths; cold GPU validation remains in Raster.
RW08_HOST_API int32_t rw08_host_prepare_regional_scene_v2(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
 Rw08ViewportFrameV1* out,const RwRasterRegionalV2* regional,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept {
 if(!temporal||!camera||!draw||!beauty||!regional||!rw_raster_regional_v2(&regional->base)||bool(compiled)!=bool(token)||
    (compiled&&(!rw_compiled_material::admit(*compiled)||compiled->instance_count!=regional->base.owner_count)))return -1;
 return rw08_host_prepare_impl(id,draw,beauty,grid,overlay,out,temporal,camera,uv,uids,frames,compiled,token,regional);
}
RW08_HOST_API int32_t rw08_host_prepare_compiled_scene_resident_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,
 Rw08ViewportFrameV1* out,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept {
 if(!token||!temporal||!camera||!draw||!beauty||!compiled||!rw_compiled_material::admit(*compiled)||compiled->instance_count!=draw->instance_count)return -1;
 return rw08_host_prepare_impl(id,draw,beauty,grid,overlay,out,temporal,camera,uv,uids,frames,compiled,token);
}
RW08_HOST_API int32_t rw08_host_final_compiled_scene_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 RwRasterDrawInfoV1* out,uint32_t adaptive,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept {
 auto host=find(id);if(!host||!draw||!beauty||!out||out->size!=sizeof(*out)||adaptive>1u||!compiled)return -1;
 try{std::lock_guard<std::mutex> lock(host->lock);if(host->has_lease)return -4;
  return rw_gpu_raster_draw_compiled_scene_v1(host->raster,draw,beauty,out,compiled,uv,uids,frames,1u,adaptive);
 }catch(...){return -2;}
}

RW08_HOST_API int32_t rw08_host_final_resident_scene_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 RwRasterDrawInfoV1* out,uint32_t adaptive,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept {
 auto host=find(id);if(!host||!draw||!beauty||!out||out->size!=sizeof(*out)||adaptive>1u||!compiled||!token)return -1;
 try{std::lock_guard<std::mutex> lock(host->lock);if(host->has_lease)return -4;
  return rw_gpu_raster_draw_resident_final_v1(host->raster,draw,beauty,out,compiled,uv,uids,frames,token,adaptive);
 }catch(...){return -2;}
}
RW08_HOST_API int32_t rw08_host_final_sss_scene_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 RwRasterDrawInfoV1* out,const RwRasterRegionalV2* regional,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token) noexcept {
 return rw08_host_final_sss_scene_v2(id,draw,beauty,out,regional,compiled,uv,uids,frames,token,0u);
}
RW08_HOST_API int32_t rw08_host_final_sss_scene_v2(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 RwRasterDrawInfoV1* out,const RwRasterRegionalV2* regional,const rw_compiled_material::Request* compiled,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint64_t token,uint32_t adaptive) noexcept {
 auto host=find(id);if(adaptive>1u||!host||!draw||!beauty||!out||out->size!=sizeof(*out)||!regional||bool(compiled)!=bool(token))return -1;
 try{std::lock_guard<std::mutex> lock(host->lock);if(host->has_lease)return -4;
  return rw_gpu_raster_final_sss_scene_v2(host->raster,draw,beauty,out,regional,compiled,uv,uids,frames,token,adaptive);
 }catch(...){return -2;}
}
RW08_HOST_API int32_t rw08_host_material_preview_compiled_v1(const wchar_t* dir,const Rw08MaterialPreviewRequestV2* req,
 float rotation,uint8_t* rgba,uint64_t capacity,Rw08MaterialPreviewResultV1* out,const rw_compiled_material::Request* compiled) noexcept {
    if(compiled&&compiled->instance_count!=1)return -1;
    return material_preview_impl(dir,req,rotation,rgba,capacity,out,compiled);
}

RW08_HOST_API int32_t rw08_host_material_preview_resident_v1(const wchar_t* dir,const Rw08MaterialPreviewRequestV2* req,
 float rotation,uint8_t* rgba,uint64_t capacity,Rw08MaterialPreviewResultV1* out,const rw_compiled_material::Request* compiled,uint64_t token,uint32_t mapping) noexcept {
    if(!compiled||compiled->instance_count!=1||mapping>2u)return -1;
    return material_preview_impl(dir,req,rotation,rgba,capacity,out,compiled,token,mapping);
}

RW08_HOST_API int32_t rw08_host_material_preview_sized_v1(const wchar_t* dir,const Rw08MaterialPreviewRequestV2* req,
 float rotation,uint8_t* rgba,uint64_t capacity,Rw08MaterialPreviewResultV1* out,const rw_compiled_material::Request* compiled,uint64_t token,uint32_t mapping,float extent_mm) noexcept {
    if((compiled&&compiled->instance_count!=1)||((token||mapping)&&!compiled)||mapping>2u||!std::isfinite(extent_mm)||extent_mm<1.f||extent_mm>10000.f)return -1;
    return material_preview_impl(dir,req,rotation,rgba,capacity,out,compiled,token,mapping,extent_mm);
}

// Additive provider-local optical preview entry; no legacy ABI reinterpretation.
RW08_HOST_API int32_t rw08_host_material_preview_optical_v1(const wchar_t* dir,const Rw08MaterialPreviewRequestV2* req,float rotation,uint8_t* rgba,uint64_t capacity,Rw08MaterialPreviewResultV1* out,const RwPbrUniformRowV1* optical) noexcept {
 if(!optical)return -1;return material_preview_impl(dir,req,rotation,rgba,capacity,out,nullptr,0,0,0.f,optical);
}
RW08_HOST_API int32_t rw08_host_material_preview_optical_indexed_v1(const wchar_t* dir,const Rw08MaterialPreviewRequestV2* req,float rotation,uint8_t* rgba,uint64_t capacity,Rw08MaterialPreviewResultV1* out,const RwPbrUniformRowV1* optical,const rw_compiled_material::Request* compiled) noexcept {
 if(!optical||!compiled)return -1;return material_preview_impl(dir,req,rotation,rgba,capacity,out,compiled,0,0,0.f,optical);
}

#ifdef RW_GPU_GAS_CANDIDATE_BUILD
// Same foreground preview admission/session/readback. Private matched DLL
// export accepts only the native pinned UMP request, never WebView GAS bytes.
RW08_HOST_API int32_t rw08_host_material_preview_gas_workbench_v1(const wchar_t* dir,
 const RwRasterDrawRequestV1* source,const RwRasterBeautyRequestV1* appearance,
 const RwRasterRegionalUniformV1* regional,const rw_compiled_material::Request* packet,
 const uint32_t* words,size_t word_count,const uint8_t* digest,const char* const* instance_uids,const char* const* mesh_uids,
 const RwAuthoredUvSetV1* source_uv,const uint64_t* uv_uids,const RwAuthoredFrameSetV1* source_frames,
 uint32_t owner,float angle,float pitch,float zoom,float rotation,uint8_t* rgba,uint64_t capacity,Rw08MaterialPreviewResultV1* out) noexcept {
 if(!out||out->size!=sizeof(*out))return -1;*out={};out->size=sizeof(*out);out->abi_version=RW08_MATERIAL_PREVIEW_ABI_V1;
 if(!dir||!source||!appearance||!regional||!rgba||source->mode!=RW_RASTER_MODE_BEAUTY||
    source->width<32||source->height<32||source->width>768||source->height>768||capacity<uint64_t(source->width)*source->height*4||
    !std::isfinite(rotation)||rotation<0.f||rotation>360.f){fail(&out->status,out->diagnostic,"RW08_MP_GAS_SCOPE");return -1;}
 bool mutated=false;
 try{
   std::lock_guard<std::mutex> lock(preview_lock);
   if(preview_close_deferred)throw std::runtime_error("RW_TX_PREVIEW_CLOSE_DEFERRED");
   RwRasterDrawRequestV1 draw=*source;draw.scene_revision=++preview_context_revision;
   RwAuthoredUvSetV1 uv{};RwAuthoredFrameSetV1 frames{};
   if(source_uv){if(source_uv->scene_revision!=source->scene_revision)throw std::runtime_error("RW08_MP_GAS_UV_REVISION");uv=*source_uv;uv.scene_revision=draw.scene_revision;}
   if(source_frames){if(source_frames->scene_revision!=source->scene_revision)throw std::runtime_error("RW08_MP_GAS_FRAME_REVISION");frames=*source_frames;frames.scene_revision=draw.scene_revision;}
   void* raw=nullptr;
   if(rw_gpu_raster_capture_gas_workbench_v1(&draw,regional,packet,words,word_count,digest,instance_uids,mesh_uids,&raw)||!raw)throw std::runtime_error("RW08_MP_GAS_CAPTURE");
   std::unique_ptr<void,decltype(&rw_gpu_raster_release_gas_workbench_v1)> captured(raw,&rw_gpu_raster_release_gas_workbench_v1);
   RwRasterBeautyRequestV1 beauty=*appearance;beauty.size=sizeof(beauty);beauty.abi_version=RW_RASTER_BEAUTY_ABI_V1;
   rw08_preview::assigned_camera(draw,*regional,owner,angle,pitch,zoom,draw.view_projection_column_major,beauty.camera_position_xyz);
   mutated=true;
   if(preview_raster&&!preview_context&&!preview_close_unlocked())throw std::runtime_error("RW_TX_PREVIEW_CLOSE_DEFERRED");
   if(!preview_raster){RwRasterSessionInfoV1 init{};init.size=sizeof(init);if(rw_gpu_raster_open_material_preview_v1(dir,&init)!=0)throw std::runtime_error(init.diagnostic);preview_raster=init.session;}
   preview_context=true;preview_typed_seen=true;
   if((!preview_asset_path.empty()&&rw_gpu_raster_set_environment_asset_v1(preview_raster,preview_asset_path.c_str())!=0)||
      rw_gpu_raster_set_environment_rotation_v1(preview_raster,rotation)!=0||
      rw_gpu_raster_set_effects_v1(preview_raster,draw.mode,0u,0.f,12.f,0.f)||
      rw_gpu_raster_set_reflections_v1(preview_raster,draw.mode,0u,0.f,25.f,.72f,64u)||
      rw_gpu_raster_set_shadows_v1(preview_raster,draw.mode,0,.85f))throw std::runtime_error("RW08_MP_GAS_PREVIEW_SETUP");
   RwRasterDrawInfoV1 drawn{};drawn.size=sizeof(drawn);
   if(rw_gpu_raster_draw_captured_gas_workbench_v1(preview_raster,&draw,&beauty,&drawn,regional,captured.get(),source_uv?&uv:nullptr,source_uv?uv_uids:nullptr,source_frames?&frames:nullptr)!=0)throw std::runtime_error(drawn.diagnostic);
   char readback[128]{};if(rw_gpu_raster_debug_readback_diagnostic_v1(preview_raster,rgba,capacity,readback)!=0)throw std::runtime_error(readback);
   out->width=draw.width;out->height=draw.height;out->byte_count=draw.width*draw.height*4u;
   diag(out->diagnostic,"RW08_MP_GAS_ASSIGNED_GEOMETRY_RGBA8");return 0;
 }catch(const std::exception& e){if(mutated){std::lock_guard<std::mutex> lock(preview_lock);if(!preview_close_unlocked())rw_gpu_runtime_log::write("preview","[ERROR] RW_TX_PREVIEW_CLOSE_DEFERRED; GAS session retained\n");}fail(&out->status,out->diagnostic,e.what());return -2;}
 catch(...){if(mutated){std::lock_guard<std::mutex> lock(preview_lock);preview_close_unlocked();}fail(&out->status,out->diagnostic,"RW08_MP_GAS_PREVIEW_FAILED");return -2;}
}
RW08_HOST_API int32_t rw08_host_capture_gas_workbench_v1(const RwRasterDrawRequestV1* draw,const RwRasterRegionalUniformV1* regional,const rw_compiled_material::Request* packet,const uint32_t* words,size_t word_count,const uint8_t* digest,const char* const* instance_uids,const char* const* mesh_uids,void** out) noexcept {
 return rw_gpu_raster_capture_gas_workbench_v1(draw,regional,packet,words,word_count,digest,instance_uids,mesh_uids,out);
}
RW08_HOST_API void rw08_host_release_gas_workbench_v1(void* handle) noexcept {rw_gpu_raster_release_gas_workbench_v1(handle);}
RW08_HOST_API int32_t rw08_host_final_gas_workbench_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,const void* handle,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept {
 auto host=find(id);if(!host||!draw||!beauty||!out||out->size!=sizeof(*out)||!regional||!handle)return -1;
 try{std::lock_guard<std::mutex> lock(host->lock);if(host->has_lease)return -4;
  return rw_gpu_raster_final_captured_gas_workbench_v1(host->raster,draw,beauty,out,regional,handle,uv,uids,frames);
 }catch(...){return -2;}
}
RW08_HOST_API int32_t rw08_host_final_gas_workbench_v2(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,
 RwRasterDrawInfoV1* out,const RwRasterRegionalUniformV1* regional,const void* handle,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames,uint32_t adaptive) noexcept {
 auto host=find(id);if(!host||!draw||!beauty||!out||out->size!=sizeof(*out)||!regional||!handle||adaptive>1u)return -1;
 try{std::lock_guard<std::mutex> lock(host->lock);if(host->has_lease)return -4;
  return rw_gpu_raster_final_captured_gas_workbench_v2(host->raster,draw,beauty,out,regional,handle,uv,uids,frames,adaptive);
 }catch(...){return -2;}
}
RW08_HOST_API int32_t rw08_host_prepare_gas_workbench_v1(uint64_t id,const RwRasterDrawRequestV1* draw,const RwRasterBeautyRequestV1* beauty,const RwRasterTemporalFrameV1* temporal,const RwRasterDlaaCameraV1* camera,const RwRasterGridRequestV1* grid,const RwRasterOverlayRequestV1* overlay,Rw08ViewportFrameV1* out,const RwRasterRegionalUniformV1* regional,const void* handle,const RwAuthoredUvSetV1* uv,const uint64_t* uids,const RwAuthoredFrameSetV1* frames) noexcept {
 if(!handle||!regional||regional->size!=sizeof(*regional)||regional->abi_version!=RW_RASTER_REGIONAL_UNIFORM_ABI_V1)return -1;
 return rw08_host_prepare_impl(id,draw,beauty,grid,overlay,out,temporal,camera,uv,uids,frames,nullptr,0,nullptr,handle,regional);
}
#endif
