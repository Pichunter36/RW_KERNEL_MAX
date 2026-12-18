#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include "../../backends/rt_beauty/rt6_quality_policy.h"
#include "../../backends/rt_beauty/rt_interactive_modes_policy.h"
#define RW_GPU_DCOMP_SESSION_BUILD
#include "rw_gpu_dcomp_session_v1.h"
#include "rw_rt5_progressive_route.h"
#include "rw_rt6_frame_telemetry.h"
#include "rw_final_job_policy.h"
#include "rw_final_material_policy.h"
#include "rw_final_texture_packet.h"
#include "rw_final_texture_packet_v8.h"
#include "rw_owned_compiled_material.h"
#include "rw_owned_regional_material.h"
#include "rw_immutable_scene_payload.h"
#include "rw_scene_transform_update.h"
#include "../rw_gpu_runtime_log.h"
#include "rw_perf_frame_window.h"
#include "../../backends/rt_beauty/rw_final_preview_policy.h"
#include <filesystem>
#include "../../adapters/raster_dcomp/rw08_viewport_host_abi.h"
#include "../../backends/d3d12_raster/rw_raster_nvidia_camera.h"
#include "../../backends/d3d12_raster/rw_raster_autosmooth.h"
#include "../../backends/d3d12_raster/rw_authored_uv_cache.h"
#include "../../backends/d3d12_raster/rw_authored_frame_cache.h"
#include "../../backends/d3d12_raster/rw_raster_matrix.h"
#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cmath>
#include <condition_variable>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <memory>
#include <cwchar>
#include <optional>
#include <mutex>
#include <stdexcept>
#include <unordered_map>
#include <unordered_set>
#include <string>
#include <vector>

// The session worker is the SOLE frame owner. STA is used only to bind/commit
// the borrowed DComp visual. Geometry and current camera are COPY-OWNED; temporal
// previous state is derived exclusively from the last physically Presented frame.
namespace {
using Clock=std::chrono::steady_clock;
static_assert(sizeof(RwGpuDcompSceneV1)==48&&sizeof(RwGpuDcompSceneV2)==56&&sizeof(RwGpuDcompSceneV3)==64&&sizeof(RwGpuDcompSceneV4)==72&&sizeof(RwGpuDcompSceneV5)==80,"DComp scene sized ABI");
using Mesh=rw_immutable_scene_payload::Mesh;
struct Geometry {
 std::shared_ptr<const uint8_t> geometry_identity=std::make_shared<const uint8_t>(uint8_t{0});
 std::shared_ptr<const rw_owned_compiled_material::Snapshot> compiled_material;
 std::shared_ptr<const rw_owned_regional_material::Snapshot> regional;
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
 std::shared_ptr<void> gas; // raster-owned immutable handle; worker pins through Geometry
#endif
 std::shared_ptr<const rw_owned_compiled_material::View> compiled_full,compiled_live;
 uint64_t compiled_full_token=0,compiled_live_token=0;
 std::vector<Mesh> meshes;
 rw_authored_frame_cache::Cache authored_frames; // S187 immutable, raster, Beauty RayQuery, typed RT and FINAL execution
 rw_authored_uv_cache::Cache authored_uv; // immutable CPU preparation for authored draw routes
 std::vector<RwRasterInstanceV1> instances;
 std::vector<RwRasterBeautyMaterialV1> materials;
 std::vector<float> final_coat; // authored weight, isolated from reconstructed RT
 std::vector<RwRasterEmissionColorV1> emission_colors; // immutable V13 sidecar
 std::vector<float> final_emission; // immutable authored strength; FINAL and explicitly admitted viewport routes
 std::vector<RwRasterStudioUserLightV1> user_lights;
 std::vector<uint64_t> uids,mesh_uids;
 RwRasterBeautyRequestRt6V12 beauty{};
};
struct Snapshot {
 std::shared_ptr<const Geometry> geometry;
 // III-PERF: transforms are a separate immutable block. Full capture owns the baseline.
 std::shared_ptr<const std::vector<RwRasterInstanceV1>> transform_instances;
 uint32_t width=0,height=0,mode=RW_RASTER_MODE_BEAUTY,rt_profile=0;
 bool has_camera=false,has_grid=false;
 RwGpuDcompCameraV1 camera{};
 std::wstring environment_asset;float environment_rotation_deg=0.f;
 uint64_t environment_revision=0;
 RwRasterGridRequestV1 grid{};
 std::vector<RwRasterOverlayStrokeV1> strokes;
 RwRasterOverlayRequestV1 overlay{};
 RwGpuDcompEffectsV1 effects{};
 RwGpuSessionStateV1 state{};
 Clock::time_point published_at{}; // native state publication, not pointer event
 Snapshot(){state.size=sizeof(state);state.abi_version=RW_GPU_SESSION_ABI_V1;
  effects.size=sizeof(effects);effects.abi_version=RW_GPU_DCOMP_SESSION_ABI_V1;
  effects.mode=RW_RASTER_MODE_BEAUTY;}
};
const std::vector<RwRasterInstanceV1>& scene_instances(const Snapshot& s){
 return s.transform_instances?*s.transform_instances:s.geometry->instances;
}
struct Accepted {
 std::shared_ptr<const Snapshot> snapshot;
 uint64_t viewport_epoch=0,scene_epoch=0,projection_epoch=0;
 uint64_t host_sequence=0;
};
struct Pending {
 std::shared_ptr<const Snapshot> snapshot;
 Rw08ViewportFrameV1 frame{};
 uint64_t viewport_epoch=0,scene_epoch=0,projection_epoch=0,host_sequence=0;
 bool temporal=false;
 Clock::time_point prepare_started{},prepare_finished{};
 rw_perf_frame_window::Kind perf_kind=rw_perf_frame_window::Kind::Steady;
 double state_to_worker_ms=-1.;
};
struct RoiRequest {
 std::wstring directory;float u=0.f,v=0.f;uint32_t size=128;
 uint64_t serial=0;bool armed=false;bool full_hdr=false;bool beauty_hdr=false;bool live_preview=false;bool final_guides=false;
};
// The existing PFC2B DXR recorder expects environment configuration at
// command-list recording time. Only this scoped, worker-owned window sets it;
// it never asks the JS renderer to drive DXR or mutate the document.
std::mutex roi_environment_mutex;
struct ScopedRoiEnvironment {
 std::unique_lock<std::mutex> lock{roi_environment_mutex};
 struct Prior {const wchar_t* key;std::optional<std::wstring> value;};
 std::vector<Prior> previous;
 static std::optional<std::wstring> read(const wchar_t* key){
  wchar_t buffer[2048]{};const DWORD n=GetEnvironmentVariableW(key,buffer,2048);
  if(n>=2048)throw std::runtime_error("RW_PFC2D_EXISTING_ENV_TOO_LONG");
  return n?std::optional<std::wstring>(buffer):std::nullopt;
 }
 ScopedRoiEnvironment(const RoiRequest& request){
  wchar_t center[96]{};
  swprintf_s(center,96,L"%.8f,%.8f,%u",double(request.u),double(request.v),request.size);
  const std::wstring token=L"RW08_"+std::to_wstring(request.serial);
  const std::array<std::pair<const wchar_t*,std::wstring>,9> vars{{
    {L"RW_GPU_PFC2B_CAPTURE_DIR",request.directory},
    {L"RW_GPU_PFC2B_CAPTURE_SPP",L"NEXT"},
    {L"RW_GPU_PFC2B_CAPTURE_ROI",L""},
    {L"RW_GPU_PFC2B_CAPTURE_CENTER",center},
    {L"RW_GPU_PFC2B_CAPTURE_TOKEN",token},
    {L"RW_GPU_PFC2B_CAPTURE_FULL_HDR",request.full_hdr?L"1":L"0"},
    {L"RW_GPU_PFC2B_CAPTURE_BEAUTY",request.beauty_hdr?L"1":L"0"},
    {L"RW_GPU_FINAL_LIVE_PREVIEW",request.live_preview?L"1":L"0"},
    {L"RW_GPU_FINAL_GUIDES",request.final_guides?L"1":L"0"},
  }};
  try{
   for(const auto& [key,value]:vars){
    previous.push_back({key,read(key)});
    if(!SetEnvironmentVariableW(key,value.c_str()))
     throw std::runtime_error("RW_PFC2D_SCOPED_ENV_SET_FAILED");
   }
  }catch(...){restore();throw;}
 }
 void restore()noexcept{
  for(auto it=previous.rbegin();it!=previous.rend();++it)
   SetEnvironmentVariableW(it->key,it->value?it->value->c_str():nullptr);
  previous.clear();
 }
 ~ScopedRoiEnvironment(){restore();}
};
struct FinalJob {
 std::shared_ptr<const Snapshot> source;
 std::wstring directory;
 uint64_t id=0,fence=0;
 uint32_t width=0,height=0,spp=0,depth=0,samples=0;
 rw_final_job::State state=rw_final_job::Idle;
 bool cancel=false,adaptive=false,guides=false;
 char diagnostic[192]{};
};
struct Host {
 std::mutex mutex;std::condition_variable visual_cv;
 uint64_t backend=0,scheduler=0;
 bool stopping=false,visual_ready=false,visual_bound=false,visual_committed=false;
 bool gpu_reopen_required=false; // sticky for this Host; a fresh session owns recovery
 bool batching=false;std::shared_ptr<const Snapshot> batch_original;
 void* borrowed_visual=nullptr;
 std::shared_ptr<const Snapshot> current;
 std::deque<std::shared_ptr<const Snapshot>> recent;
 Accepted accepted{};Pending pending{};
 uint64_t host_sequence=0,viewport_epoch=1,scene_epoch=1,projection_epoch=1;
 uint64_t applied_environment_revision=~uint64_t(0);
 uint64_t present_count=0,dlaa_count=0,sr_count=0;
 Clock::time_point last_perf_present{};
 std::array<rw_perf_frame_window::Lane,3u*static_cast<size_t>(rw_perf_frame_window::Kind::Count)> perf_lanes{};
 RoiRequest roi_request{};
 FinalJob final_job{};
 uint32_t last_dlaa=0,last_sr=0;
 // RT5-B2: frame-level evidence, distinct from "DXR/NRD initialized".
 uint32_t last_presented_mode=~uint32_t(0),last_failed_mode=~uint32_t(0);
 uint32_t last_presented_rt_profile=~uint32_t(0);
 uint64_t last_presented_rt_profile_seq=0;
 bool last_frame_failed=false;
 char last_frame_error[256]{};
 // RT-STARTUP-1: diagnostic phase for the FIRST native Progressive frame.
 // No ABI changes; the existing frame-health message transports the phase.
 // 0=queued, 1=preparing, 2=waiting for visual, 3=publishing, 4=presented.
 uint32_t first_rt_frame_phase=0u;
 Clock::time_point first_rt_prepare_begin{};
 Clock::time_point first_rt_wait_begin{};
 // The last Progressive PRESENT, never a fabricated count from UI frames.
 RwGpuRt6TelemetryV1 rt6_evidence{};
 RwGpuSessionStateV1 rt6_source_state{};
 uint64_t progress_epoch=0;
 void publish(std::shared_ptr<Snapshot> s){s->published_at=Clock::now();current=s;recent.push_back(std::move(s));
  while(recent.size()>16)recent.pop_front();}
};
std::mutex registry_lock;
std::unordered_map<uint64_t,std::shared_ptr<Host>> registry;
std::atomic<uint64_t> next_session{1},next_final_job{1};
// Process-local, never reused. Separate tokens for full and restricted slot
// projections. A token alone is not evidence of GPU residency: the provider
// must successfully validate and prepare that exact projection first.
std::atomic<uint64_t> next_material_projection{1};
uint64_t material_projection_token(){
 auto n=next_material_projection.load(std::memory_order_relaxed);
 for(;;){if(n==UINT64_MAX)throw std::runtime_error("RW_PERF_PROJECTION_TOKEN_EXHAUSTED");
  if(next_material_projection.compare_exchange_weak(n,n+1,std::memory_order_relaxed))return n;}
}
// The old OPEN API returned only -2/-3/-4 and discarded the raster diagnosis.
// An optional thread-local accessor exposes the original failure to the host
// without changing a single existing POD, return code or ownership rule.
thread_local char last_open_error[128]{};
void set_open_error(const char* message) noexcept {
 std::snprintf(last_open_error,sizeof(last_open_error),"%s",message?message:"UNKNOWN");
}

// Caller holds Host::mutex. Invalidate scheduler state/ACKs without waiting
// for the current worker (including when called FROM that worker).
void require_gpu_reopen(Host& h,uint32_t mode,const char* original) noexcept {
 if(h.gpu_reopen_required)return;
 h.gpu_reopen_required=true;h.last_frame_failed=true;h.last_failed_mode=mode;
 h.accepted={};h.rt6_evidence={};h.rt6_source_state={};
 std::snprintf(h.last_frame_error,sizeof(h.last_frame_error),"%.255s",original);
 (void)rw_gpu_session_suspend_v1(h.scheduler);
 rw_gpu_runtime_log::write("dcomp","[ERROR] RW_GPU_SESSION_TERMINAL; reopenRequired=1 detail=%.240s\n",original);
}
// Keep a bounded, copy-owned error, available even if the native worker
// disables its continuous frame loop after an unsuccessful frame.
void frame_failed(Host& h,uint32_t mode,const char* stage,int32_t rc,const char* detail="") noexcept {
 char message[256]{};
 std::snprintf(message,sizeof(message),"RW_RT5_FRAME_%s:rc=%d:%.145s",
  stage?stage:"UNKNOWN",rc,detail?detail:"");
 {std::lock_guard<std::mutex> lock(h.mutex);
  if(h.gpu_reopen_required)return; // never replace first terminal error with a later callback
  if(rw_final_job::session_reopen_required(detail?detail:""))require_gpu_reopen(h,mode,message);
  else {h.last_failed_mode=mode;h.last_frame_failed=true;
   std::snprintf(h.last_frame_error,sizeof(h.last_frame_error),"%s",message);}
 }
 std::fprintf(stderr,"[ERROR] %s\n",message);
}
std::shared_ptr<Host> find(uint64_t id){std::lock_guard<std::mutex> g(registry_lock);
 auto it=registry.find(id);return it==registry.end()?nullptr:it->second;}
bool finite(const float* p,size_t n){if(!p)return false;
 for(size_t i=0;i<n;++i){if(!std::isfinite(p[i]))return false;}
 return true;}
void d3d_to_gl(const float* d3d,float* gl){std::memcpy(gl,d3d,16*sizeof(float));
 for(int col=0;col<4;++col){const int i=col*4;gl[i+2]=2.f*d3d[i+2]-d3d[i+3];}}
// Stable correspondence: only identical nonzero object + mesh hashes can
// reproject a previous transform. Draw order is deliberately irrelevant.
std::vector<RwRasterTemporalInstanceV1> temporal_instances(const Snapshot& current,
 const Snapshot* previous_snapshot){
 const auto& now=*current.geometry;
 const auto* prev=previous_snapshot?previous_snapshot->geometry.get():nullptr;
 const auto& current_instances=scene_instances(current);
 std::unordered_map<uint64_t,size_t> previous;
 if(prev)for(size_t i=0;i<prev->uids.size();++i)previous.emplace(prev->uids[i],i);
 std::vector<RwRasterTemporalInstanceV1> out;out.reserve(current_instances.size());
 for(size_t i=0;i<current_instances.size();++i){
  RwRasterTemporalInstanceV1 it{};
  it.instance_uid_hash=now.uids[i];it.mesh_uid_hash=now.mesh_uids[i];
  std::memcpy(it.current_model_column_major,current_instances[i].model_column_major,64);
  std::memcpy(it.previous_model_column_major,it.current_model_column_major,64);
  auto hit=previous.find(it.instance_uid_hash);
  if(hit!=previous.end()&&prev->mesh_uids[hit->second]==it.mesh_uid_hash){
   std::memcpy(it.previous_model_column_major,scene_instances(*previous_snapshot)[hit->second].model_column_major,64);
   it.history_valid=1;
  }
  out.push_back(it);
 }
 return out;
}
double phase(const char* str,const char* key){if(!str)return -1.;
 const char* p=std::strstr(str,key);if(!p)return -1.;
 const char* number=p+std::strlen(key);
 char* end=nullptr;
 const double v=std::strtod(number,&end);
 return end!=number&&std::isfinite(v)&&v>=0.&&v<=30000.?v:-1.;}
void publish(Host& h,std::shared_ptr<Snapshot> s){
 h.publish(s);if(!h.gpu_reopen_required&&!h.batching&&s->has_camera)
  (void)rw_gpu_session_update_v1(h.scheduler,&s->state);
}
int32_t render(void* user,const RwGpuFrameRequestV1* request,RwGpuFrameReceiptV1* receipt){
 auto& h=*static_cast<Host*>(user);
 const auto perf_prepare_started=Clock::now();
 uint32_t in_flight_mode=0;
 bool first_rt_frame=false;
 try {
 std::shared_ptr<const Snapshot> s;
 Accepted previous;
 uint64_t sequence=0,viewport_epoch=0,scene_epoch=0,projection_epoch=0;
 {std::lock_guard<std::mutex> lock(h.mutex);
  if(h.gpu_reopen_required)return -14; // no more GPU prepare on this Host
  for(auto it=h.recent.rbegin();it!=h.recent.rend();++it){
   if(std::memcmp(&(*it)->state,&request->state,sizeof(request->state))==0){s=*it;break;}}
  previous=h.accepted;
  sequence=++h.host_sequence;
  viewport_epoch=h.viewport_epoch;scene_epoch=h.scene_epoch;projection_epoch=h.projection_epoch;
 }
 in_flight_mode=s?s->mode:0u;
 if(s && rw_rt5::progressive(s->mode)){
  std::lock_guard<std::mutex> lock(h.mutex);
  first_rt_frame=!rw_rt5::progressive(h.last_presented_mode);
  if(first_rt_frame){
   h.first_rt_frame_phase=1u;
   h.first_rt_prepare_begin=Clock::now();
  }
 }
 if(!s||!s->geometry||!s->has_camera){frame_failed(h,in_flight_mode,"SNAPSHOT",-10);return -10;}
 const auto& geo=*s->geometry;
 std::vector<RwRasterMeshV1> meshes;meshes.reserve(geo.meshes.size());
 for(const auto& m:geo.meshes)meshes.push_back({m.xyz.data(),uint32_t(m.xyz.size()/3),
  m.triangles.data(),uint32_t(m.triangles.size())});
 RwRasterDrawRequestV1 draw{};
 draw.size=sizeof(draw);draw.abi_version=RW_RASTER_ABI_V1;
 draw.width=s->width;draw.height=s->height;
 // RT5-A: semantic 11 never crosses the published Raster V1 draw POD.
 draw.mode=rw_rt5::raster_mode(s->mode);
 draw.scene_revision=s->state.scene_revision;
 draw.mesh_count=uint32_t(meshes.size());draw.meshes=meshes.empty()?nullptr:meshes.data();
 const auto& live_instances=scene_instances(*s);
 draw.instance_count=uint32_t(live_instances.size());
 draw.instances=live_instances.empty()?nullptr:live_instances.data();
 std::memcpy(draw.view_projection_column_major,s->camera.draw_view_projection,64);
 RwRasterBeautyRequestRt6V13 extended{};extended.v12=geo.beauty;auto& beauty=extended.v12;
 beauty.v11.v10.v9.v8.v7.user_lights=geo.user_lights.empty()?nullptr:geo.user_lights.data();
 beauty.v11.v10.v9.v8.v7.user_light_count=static_cast<uint32_t>(geo.user_lights.size());
 beauty.v11.v10.v9.v8.v7.base.material_count=uint32_t(geo.materials.size());
 beauty.v11.v10.v9.v8.v7.base.materials=geo.materials.empty()?nullptr:geo.materials.data();
 const bool rawCoat=rw_rt5::progressive(s->mode)&&rw_rt_material_maps::raw_coat_view(s->rt_profile!=0u,beauty.v11.diagnostic_view);
 const bool nrdCoat=rw_rt5::progressive(s->mode)&&rw_rt_material_maps::nrd_coat_view(s->rt_profile!=0u,beauty.v11.diagnostic_view);
 const bool rrCoat=rw_rt5::progressive(s->mode)&&rw_rt_material_maps::rr_coat_view(s->rt_profile!=0u,beauty.v11.diagnostic_view,rw_rt_material_maps::rr_view(beauty.v11.diagnostic_view));
 const bool spatialCoat=rw_rt5::progressive(s->mode)&&rw_rt_material_maps::spatial_coat_view(s->rt_profile!=0u,beauty.v11.diagnostic_view);
 decltype(geo.materials) rawMaterials;
 if(s->mode==RW_RASTER_MODE_BEAUTY){
  beauty.reserved_v12|=rw_final_material::emission_v1;
  if(geo.final_emission.size()!=geo.materials.size()){frame_failed(h,s->mode,"BEAUTY_EMISSION_MATERIAL_COUNT_MISMATCH",-14);return -14;}
  rawMaterials=geo.materials;
  for(size_t i=0;i<rawMaterials.size();++i)rawMaterials[i].reserved=geo.final_emission[i];
  beauty.v11.v10.v9.v8.v7.base.materials=rawMaterials.empty()?nullptr:rawMaterials.data();
  if(!geo.emission_colors.empty()){
   extended.emission_colors=geo.emission_colors.data();extended.emission_color_count=uint32_t(geo.emission_colors.size());
   beauty.v11.v10.v9.v8.v7.base.size=sizeof(extended);beauty.v11.v10.v9.v8.v7.base.abi_version=RW_RASTER_BEAUTY_RT6_V13;
  }
 }
 if(rawCoat||nrdCoat||rrCoat||spatialCoat){
  if(geo.final_coat.size()!=geo.materials.size()){frame_failed(h,s->mode,"RAW_COAT_MATERIAL_COUNT_MISMATCH",-14);return -14;}
  rawMaterials=geo.materials;
  for(size_t i=0;i<rawMaterials.size();++i)rawMaterials[i].clearcoat=geo.final_coat[i];
  // S176: all curated reconstruction routes receive authored emission.
  if(rawCoat||rrCoat||nrdCoat||spatialCoat){
   if(geo.final_emission.size()!=rawMaterials.size()){frame_failed(h,s->mode,"RT_EMISSION_MATERIAL_COUNT_MISMATCH",-14);return -14;}
   for(size_t i=0;i<rawMaterials.size();++i)rawMaterials[i].reserved=geo.final_emission[i];
   beauty.reserved_v12|=rw_final_material::emission_v1;
   if(!geo.emission_colors.empty()){
    extended.emission_colors=geo.emission_colors.data();extended.emission_color_count=uint32_t(geo.emission_colors.size());
    beauty.v11.v10.v9.v8.v7.base.size=sizeof(extended);beauty.v11.v10.v9.v8.v7.base.abi_version=RW_RASTER_BEAUTY_RT6_V13;
   }
  }
  beauty.v11.v10.v9.v8.v7.base.materials=rawMaterials.empty()?nullptr:rawMaterials.data();
 }
 std::memcpy(beauty.v11.v10.v9.v8.v7.base.camera_position_xyz,s->camera.position_xyz,12);
 auto grid=s->grid;
 std::memcpy(grid.view_projection_column_major,draw.view_projection_column_major,64);
 auto overlay=s->overlay;
 overlay.stroke_count=uint32_t(s->strokes.size());
 overlay.strokes=s->strokes.empty()?nullptr:s->strokes.data();
 overlay.scene_revision=draw.scene_revision;
 overlay.overlay_revision=s->state.overlay_revision;
 std::memcpy(overlay.view_projection_column_major,draw.view_projection_column_major,64);
 Rw08ViewportFrameV1 frame{};frame.size=sizeof(frame);
 const bool overlay_only=request->overlay_only!=0;
 int32_t rc=-1;
 std::optional<RoiRequest> roi;
 if(!overlay_only && rw_rt5::progressive(s->mode) && s->rt_profile==0u){
  std::lock_guard<std::mutex> lock(h.mutex);
  if(h.roi_request.armed && s==h.current){
   roi=h.roi_request;
   h.roi_request.armed=false;
  }
 }
 if(overlay_only){
  // Cache-based overlay path; no DLAA evaluation and no temporal promotion.
  rc=rw08_host_prepare_overlay_only_v1(h.backend,&overlay,&frame);
 }else{
  if(h.applied_environment_revision!=s->environment_revision){
   const wchar_t* path=s->environment_asset.empty()?nullptr:s->environment_asset.c_str();
   if(rw08_host_set_environment_asset_v1(h.backend,path)!=0 ||
      rw08_host_set_environment_rotation_v1(h.backend,s->environment_rotation_deg)!=0){
     frame_failed(h,s->mode,"ENVIRONMENT",-16);return -16;}
   h.applied_environment_revision=s->environment_revision;
  }
  // The RT opt-in is a capability at OPEN, not an implicit active render mode.
  // A failed Progressive selection is fatal for this frame: no Raster fallback.
  if(rw08_host_set_rt_progressive_v1(h.backend,rw_rt5::progressive(s->mode)?1u:0u)!=0){frame_failed(h,s->mode,"RT_SELECT",-17);return -17;}
  if(rw_rt5::progressive(s->mode)&&rw08_host_set_rt_render_profile_v1(h.backend,s->rt_profile)!=0){
    frame_failed(h,s->mode,"RT_PROFILE",-18);return -18;}
  if(rw08_host_set_effects_v1(h.backend,draw.mode,s->effects.flags,s->effects.ao_strength,
       s->effects.ao_radius_px,s->effects.contact_strength)!=0){frame_failed(h,s->mode,"EFFECTS",-11);return -11;}
  if(rw08_host_set_shadows_v1(h.backend,draw.mode,s->effects.shadows_enabled,
       s->effects.shadow_strength)!=0){frame_failed(h,s->mode,"SHADOWS",-12);return -12;}
  if(rw08_host_set_reflections_v1(h.backend,draw.mode,s->effects.reflections_enabled,
       s->effects.reflection_strength,s->effects.reflection_max_distance,
       s->effects.reflection_max_roughness,s->effects.reflection_steps)!=0){frame_failed(h,s->mode,"REFLECTIONS",-13);return -13;}
  // The camera and motion metadata are produced HERE from accepted history.
  // Motion discontinuity is NOT inferred from distance/angle thresholds.
  const bool reset=!previous.snapshot||!previous.snapshot->has_camera||
      previous.snapshot->width!=s->width||previous.snapshot->height!=s->height||
      previous.snapshot->mode!=s->mode||
      ((previous.snapshot->camera.projection[15]>.5f)!=(s->camera.projection[15]>.5f))||
      ((s->camera.flags&RW_GPU_DCOMP_CAMERA_CUT)!=0 &&
       (!previous.snapshot || previous.snapshot->state.camera_revision!=s->state.camera_revision));
  const auto* prev=reset?nullptr:previous.snapshot.get();
  auto inst=temporal_instances(*s,prev);
  RwRasterTemporalFrameV1 temporal{};
  temporal.size=sizeof(temporal);temporal.abi_version=RW_RASTER_TEMPORAL_ABI_V1;
  temporal.flags=reset?RW_RASTER_TEMPORAL_FLAG_RESET:0;
  temporal.instance_count=uint32_t(inst.size());temporal.instances=inst.empty()?nullptr:inst.data();
  temporal.width=s->width;temporal.height=s->height;temporal.mode=draw.mode;
  temporal.scene_revision=draw.scene_revision;temporal.viewport_epoch=viewport_epoch;
  temporal.host_sequence=sequence;temporal.camera_epoch=s->state.camera_revision;
  temporal.projection_epoch=projection_epoch;temporal.scene_epoch=scene_epoch;
  const auto& pv=prev?prev->camera:s->camera;
  std::memcpy(temporal.previous_view_column_major,pv.view,64);
  d3d_to_gl(pv.projection,temporal.previous_projection_column_major);
  RwRasterDlaaCameraV1 camera{};
  camera.size=sizeof(camera);camera.abi_version=RW_RASTER_DLAA_CAMERA_ABI_V1;
  camera.flags=reset?RW_RASTER_DLAA_CAMERA_RESET:0;
  camera.scene_revision=draw.scene_revision;camera.viewport_epoch=viewport_epoch;
  camera.host_sequence=sequence;
  std::memcpy(camera.view_column_major,s->camera.view,64);
  std::memcpy(camera.projection_column_major,s->camera.projection,64);
  std::memcpy(camera.previous_view_column_major,pv.view,64);
  std::memcpy(camera.previous_projection_column_major,pv.projection,64);
  // Scoped to the actual native GPU worker's recording pass; restored BEFORE
  // submitting/accepting the frame, including on C++ exceptions.
  const rw_authored_uv_cache::DrawView uvView(geo.authored_uv,draw.scene_revision);
  const rw_authored_frame_cache::DrawView frameView(geo.authored_frames,draw.scene_revision);
  const auto submit=[&](){
   if(frameView.get())return rw08_host_prepare_authored_frames_v1(h.backend,&draw,rw_raster_beauty_header_compatible(&beauty.v11.v10.v9.v8.v7.base)?&beauty.v11.v10.v9.v8.v7.base:nullptr,&temporal,&camera,s->has_grid?&grid:nullptr,&overlay,&frame,nullptr,uvView.get(),geo.mesh_uids.data(),frameView.get());
   if(uvView.get())return rw08_host_prepare_authored_uv_v1(h.backend,&draw,rw_raster_beauty_header_compatible(&beauty.v11.v10.v9.v8.v7.base)?&beauty.v11.v10.v9.v8.v7.base:nullptr,&temporal,&camera,s->has_grid?&grid:nullptr,&overlay,&frame,nullptr,uvView.get(),geo.mesh_uids.data());
   return rw08_host_prepare_temporal_v3(h.backend,&draw,
     rw_raster_beauty_header_compatible(&beauty.v11.v10.v9.v8.v7.base)?&beauty.v11.v10.v9.v8.v7.base:nullptr,
     &temporal,&camera,s->has_grid?&grid:nullptr,&overlay,&frame);
  };
  const auto prepare_frame=[&](){
   if(geo.regional){
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
    if(geo.gas){
     if(s->effects.flags||(s->effects.reflections_enabled&&s->mode!=RW_RASTER_MODE_BEAUTY)||(rw_rt5::progressive(s->mode)&&!rw_owned_regional_material::rt_supported(s->rt_profile,beauty.v11.diagnostic_view,beauty.v11.v10.v9.render_scale_percent)))throw std::runtime_error("RW_GAS_MANAGED_TARGET_UNSUPPORTED");
     auto regional=geo.regional->view().base;regional.size=sizeof(regional);regional.abi_version=RW_RASTER_REGIONAL_UNIFORM_ABI_V1;
     return rw08_host_prepare_gas_workbench_v1(h.backend,&draw,&beauty.v11.v10.v9.v8.v7.base,&temporal,&camera,s->has_grid?&grid:nullptr,&overlay,&frame,&regional,geo.gas.get(),uvView.get(),uvView.get()?geo.mesh_uids.data():nullptr,frameView.get());
    }
#endif
    if(!rw_owned_regional_material::effects_supported(s->mode,s->effects.flags,s->effects.reflections_enabled)||
       (rw_rt5::progressive(s->mode)&&!rw_owned_regional_material::rt_supported(s->rt_profile,beauty.v11.diagnostic_view,beauty.v11.v10.v9.render_scale_percent)))
        throw std::runtime_error("MG_MANAGED_REGIONAL_REQUIRES_OPAQUE_RASTER_OR_RAW107");
    const auto regional=geo.regional->optical_view();
    const auto* maps=geo.compiled_full?geo.compiled_full->get():nullptr;
    if(geo.regional->optical()&&(!rw_rt5::progressive(s->mode)||beauty.v11.v10.v9.v8.v7.base.lighting_mode!=0u||!rw_optical_scene::indexed_scope(&regional.v2,maps)))throw std::runtime_error("RW_PBR_SCENE_REQUIRES_RAW107_HDRI_UNIFORM");
    if(geo.compiled_material&&!maps)throw std::runtime_error("MG_MANAGED_REGIONAL_PACKET_MISSING");
    return rw08_host_prepare_regional_scene_v2(h.backend,&draw,&beauty.v11.v10.v9.v8.v7.base,&temporal,&camera,s->has_grid?&grid:nullptr,&overlay,&frame,&regional.v2,maps,uvView.get(),uvView.get()?geo.mesh_uids.data():nullptr,frameView.get(),maps?geo.compiled_full_token:0u);
   }
   if(geo.compiled_material&&(s->mode==RW_RASTER_MODE_BEAUTY||rw_rt5::progressive(s->mode))){
    const bool full=!rw_rt5::progressive(s->mode)||rawCoat||nrdCoat||rrCoat||spatialCoat;
    const auto& view=full?geo.compiled_full:geo.compiled_live;
    const auto token=full?geo.compiled_full_token:geo.compiled_live_token;
    if(!view||!token)throw std::runtime_error("RW_PERF_COMPILED_PROJECTION_MISSING");
    if(const auto* maps=view->get())return rw08_host_prepare_compiled_scene_resident_v1(h.backend,&draw,&beauty.v11.v10.v9.v8.v7.base,&temporal,&camera,s->has_grid?&grid:nullptr,&overlay,&frame,maps,uvView.get(),uvView.get()?geo.mesh_uids.data():nullptr,frameView.get(),token);
    return submit(); // explicit existing live route excludes every slot
   }
   return submit();
  };
  if(roi){ScopedRoiEnvironment env(*roi);rc=prepare_frame();}
  else rc=prepare_frame();
 }
 if(rc!=0){
  // The lower adapter already provides the concrete raster/DXR/NRD exception.
  frame_failed(h,s->mode,overlay_only?"OVERLAY_PREPARE":"GPU_PREPARE",-14,frame.diagnostic);
  (void)rw08_host_cancel_v1(h.backend);return -14;
 }
 {
  std::lock_guard<std::mutex> lock(h.mutex);
 using PerfKind=rw_perf_frame_window::Kind;
   const auto prior=previous.snapshot;
   const auto kind=overlay_only?PerfKind::Overlay:!prior?PerfKind::Scene:
       prior->geometry!=s->geometry?(prior->geometry&&prior->geometry->geometry_identity==s->geometry->geometry_identity?PerfKind::Material:PerfKind::Scene):
       prior->state.scene_revision!=s->state.scene_revision?PerfKind::Transform:
       prior->state.camera_revision!=s->state.camera_revision?PerfKind::Camera:
       prior->state.appearance_revision!=s->state.appearance_revision||prior->state.settings_revision!=s->state.settings_revision?PerfKind::Settings:PerfKind::Steady;
   const double queued_ms=kind!=PerfKind::Steady&&s->published_at!=Clock::time_point{}&&perf_prepare_started>=s->published_at?
       std::chrono::duration<double,std::milli>(perf_prepare_started-s->published_at).count():-1.;
   h.pending={s,frame,viewport_epoch,scene_epoch,projection_epoch,sequence,!overlay_only,perf_prepare_started,Clock::now(),kind,queued_ms};
   if(first_rt_frame){
    h.first_rt_frame_phase=2u;
    h.first_rt_wait_begin=Clock::now();
    std::fprintf(stderr,"[INFO] RW_RT_STARTUP_PREPARE_MS=%.2f\n",
     std::chrono::duration<double,std::milli>(h.first_rt_wait_begin-h.first_rt_prepare_begin).count());
   }
   if(frame.requires_visual_bind && !h.visual_bound){h.visual_ready=true;h.visual_cv.notify_all();}
 }
 receipt->size=sizeof(*receipt);receipt->abi_version=RW_GPU_SESSION_ABI_V1;
 receipt->frame_sequence=request->frame_sequence;
 // A missing GPU timestamp is NOT a 0ms GPU frame. The -1 sentinel is
 // ignored by native statistics and emitted as null to the UI.
 receipt->gpu_ms=overlay_only?-1.:phase(frame.diagnostic,"gpuBeautyMs=");
 receipt->present_ms=-1.;return 0;
 }catch(const std::exception& e){
  frame_failed(h,in_flight_mode,"WORKER_EXCEPTION",-30,e.what());return -30;
 }catch(...){
  frame_failed(h,in_flight_mode,"WORKER_EXCEPTION",-31,"UNKNOWN_EXCEPTION");return -31;
 }
}
int32_t present(void* user,const RwGpuFrameReceiptV1* receipt){
 auto& h=*static_cast<Host*>(user);
 bool startup_rt_publish=false;
 Clock::time_point publish_started{};
 {
  std::unique_lock<std::mutex> lock(h.mutex);
  if(!h.visual_cv.wait_for(lock,std::chrono::seconds(10),[&]{
      return h.stopping||(h.visual_bound&&h.visual_committed);})){
   lock.unlock();frame_failed(h,h.pending.snapshot?h.pending.snapshot->mode:0u,"VISUAL_TIMEOUT",-20);
   (void)rw08_host_cancel_v1(h.backend);return -20;
  }
  if(h.stopping){lock.unlock();(void)rw08_host_cancel_v1(h.backend);return -21;}
 if(h.first_rt_frame_phase==2u && h.pending.snapshot &&
    rw_rt5::progressive(h.pending.snapshot->mode)){
  startup_rt_publish=true;
  h.first_rt_frame_phase=3u;
  publish_started=Clock::now();
  std::fprintf(stderr,"[INFO] RW_RT_STARTUP_VISUAL_WAIT_MS=%.2f\n",
   std::chrono::duration<double,std::milli>(publish_started-h.first_rt_wait_begin).count());
 }
 }
 Rw08ViewportFrameV1 actual{};actual.size=sizeof(actual);
 if(rw08_host_publish_v1(h.backend,&actual)!=0){
  frame_failed(h,h.pending.snapshot?h.pending.snapshot->mode:0u,"DCOMP_PUBLISH",-22,actual.diagnostic);
  (void)rw08_host_cancel_v1(h.backend);return -22;
 }
 std::lock_guard<std::mutex> lock(h.mutex);
 if(startup_rt_publish){
  h.first_rt_frame_phase=4u;
  std::fprintf(stderr,"[INFO] RW_RT_STARTUP_PUBLISH_MS=%.2f\n",
   std::chrono::duration<double,std::milli>(Clock::now()-publish_started).count());
 }
 // SDK success is backend-reported, never inferred from requested mode.
 if(h.pending.temporal){
  h.last_dlaa=rw08_host_nvidia_dlaa_frame_status_v1(h.backend)==1?1u:0u;
  h.last_sr=rw08_host_nvidia_sr_frame_status_v1(h.backend)==1?1u:0u;
  h.dlaa_count+=h.last_dlaa;h.sr_count+=h.last_sr;
 }
 ++h.present_count;
 const auto perf_now=Clock::now();
 if(h.pending.snapshot&&h.pending.prepare_started!=Clock::time_point{}&&(h.pending.snapshot->mode==RW_RASTER_MODE_BEAUTY||rw_rt5::progressive(h.pending.snapshot->mode))){
  const auto ms=[](auto a,auto b){return std::chrono::duration<double,std::milli>(b-a).count();};
  const size_t lane_index=rw_rt5::progressive(h.pending.snapshot->mode)?(h.pending.snapshot->rt_profile==1u?1u:2u):0u;
  auto& lane=h.perf_lanes[lane_index*static_cast<size_t>(rw_perf_frame_window::Kind::Count)+static_cast<size_t>(h.pending.perf_kind)];
  const double prep=ms(h.pending.prepare_started,h.pending.prepare_finished),whole=ms(h.pending.prepare_started,perf_now);
  const double gpu=h.pending.temporal?phase(h.pending.frame.diagnostic,"gpuBeautyMs="):-1.;
  lane.queue.push(h.pending.state_to_worker_ms);lane.prepare.push(prep);lane.publish.push(whole);lane.gpu.push(gpu);++lane.total;
  if(lane.total==1u||lane.total%32u==0u){
   const auto q=lane.queue.summary(),p=lane.prepare.summary(),w=lane.publish.summary(),g=lane.gpu.summary();
   rw_gpu_runtime_log::write("dcomp","[INFO] RW_PERF_WINDOW; kind=%s mode=%u profile=%u total=%llu samples=%u queue_n=%u queue_p95_ms=%.3f prepare_p50_ms=%.3f prepare_p95_ms=%.3f prepare_p99_ms=%.3f worker_publish_p50_ms=%.3f worker_publish_p95_ms=%.3f worker_publish_p99_ms=%.3f gpu_n=%u gpu_p95_ms=%.3f\n",
    rw_perf_frame_window::name(h.pending.perf_kind),h.pending.snapshot->mode,h.pending.snapshot->rt_profile,(unsigned long long)lane.total,unsigned(w.count),unsigned(q.count),q.p95,p.p50,p.p95,p.p99,w.p50,w.p95,w.p99,unsigned(g.count),g.p95);
  }
  if(rw_gpu_runtime_log::sample_frame(h.present_count))rw_gpu_runtime_log::write("dcomp","[INFO] RW_PERF_PRESENT; seq=%llu scene=%llu mode=%u overlay=%u prepare_wall_ms=%.3f publish_tail_ms=%.3f worker_to_publish_ms=%.3f interval_ms=%.3f gpu_beauty_ms=%.3f\n",
   (unsigned long long)h.present_count,(unsigned long long)h.pending.snapshot->state.scene_revision,h.pending.snapshot->mode,unsigned(!h.pending.temporal),
   ms(h.pending.prepare_started,h.pending.prepare_finished),ms(h.pending.prepare_finished,perf_now),ms(h.pending.prepare_started,perf_now),
   h.last_perf_present==Clock::time_point{}?-1.:ms(h.last_perf_present,perf_now),h.pending.temporal?phase(h.pending.frame.diagnostic,"gpuBeautyMs="):-1.);
 }
 h.last_perf_present=perf_now;
 // Only an actual DComp publication proves this mode has produced an image.
 h.last_presented_mode=h.pending.snapshot?h.pending.snapshot->mode:~uint32_t(0);
 h.last_presented_rt_profile=rw_rt5::progressive(h.last_presented_mode)&&h.pending.snapshot?
     h.pending.snapshot->rt_profile:~uint32_t(0);
 h.last_presented_rt_profile_seq=h.last_presented_rt_profile==~uint32_t(0)?0:h.present_count;
 if(rw_rt5::progressive(h.last_presented_mode)&&h.pending.temporal){
  const auto data=rw_rt6_telemetry::parse(h.pending.frame.diagnostic);
  // Preserve the old scope long enough to derive a monotonic accumulation
  // epoch. A scene/camera/settings change or a new sample-1 invalidates the
  // prior progress even if this frame shares the previous Present sequence.
  const auto old=h.rt6_evidence;
  const auto old_source=h.rt6_source_state;
  h.rt6_evidence={};
  h.rt6_evidence.size=sizeof(h.rt6_evidence);
  h.rt6_evidence.abi_version=RW_GPU_DCOMP_SESSION_ABI_V1;
  h.rt6_evidence.mode=h.last_presented_mode;
  h.rt6_source_state=h.pending.snapshot->state;
  if(data.valid){
   const auto& now=h.rt6_source_state;
   const bool same_scope=old.valid==1u && old.mode==h.last_presented_mode &&
      old_source.scene_revision==now.scene_revision &&
      old_source.camera_revision==now.camera_revision &&
      old_source.appearance_revision==now.appearance_revision &&
      old_source.settings_revision==now.settings_revision &&
      old_source.width==now.width && old_source.height==now.height;
   if(!same_scope || data.rt_dispatch_samples<old.rt_dispatch_samples ||
      (data.rt_dispatch_samples==1u && old.rt_dispatch_samples>1u))
      ++h.progress_epoch;
   h.rt6_evidence.valid=1u;
   h.rt6_evidence.presented_frame_sequence=h.present_count;
   h.rt6_evidence.rt_dispatch_samples=data.rt_dispatch_samples;
   h.rt6_evidence.nrd_frame_index=data.nrd_frame_index;
   h.rt6_evidence.nrd_history_reset=data.nrd_history_reset;
  }
 }else if(!rw_rt5::progressive(h.last_presented_mode)){
  // Cached overlay-only RT Present reuses the last actual path-traced frame.
  // Do not fake a new sample, but preserve the last matching scene evidence.
  h.rt6_evidence={};h.rt6_source_state={};
 }
 h.last_frame_failed=false;h.last_frame_error[0]='\0';
 h.pending.frame=actual;
 (void)receipt;return 0;
}
void settle(void* user,const RwGpuFrameReceiptV1*,uint32_t accepted){
 auto& h=*static_cast<Host*>(user);
 Pending p;
 {std::lock_guard<std::mutex> lock(h.mutex);p=h.pending;}
 if(!p.temporal)return;
 const int32_t rc=rw08_host_temporal_history_settle_v1(h.backend,accepted,
  p.host_sequence,p.viewport_epoch,p.frame.scene_revision,p.frame.frame_sequence,
  p.frame.completed_fence,p.frame.width,p.frame.height,p.frame.mode);
 if(rc!=0){frame_failed(h,p.snapshot?p.snapshot->mode:0u,"TEMPORAL_SETTLE",rc);
  throw std::runtime_error("RC82_S2B_GPU_TEMPORAL_SETTLE_FAILED");}
 if(accepted){
  bool needs_another_sample=false;
  {
   std::lock_guard<std::mutex> lock(h.mutex);
   h.accepted={p.snapshot,p.viewport_epoch,p.scene_epoch,p.projection_epoch,p.host_sequence};
   // RT6-2A-HF1: the generic session is event-driven (target_fps == 0). A successful
   // Present must explicitly schedule the NEXT DXR sample. Never use a JS
   // polling timer or a permanent FPS loop as an implicit sampling clock.
   // The next frame is requested only after its temporal GPU fence/ACK settles.
   // Overlay-only edits may change Snapshot identity without changing Beauty;
   // compare the Beauty state, not the snapshot pointer or overlay revision.
   const auto current=h.current;
   const auto& source=p.snapshot->state;
   const bool same_beauty=current&&current->has_camera&&
     current->mode==p.snapshot->mode&&
     current->state.scene_revision==source.scene_revision&&
     current->state.camera_revision==source.camera_revision&&
     current->state.appearance_revision==source.appearance_revision&&
     current->state.settings_revision==source.settings_revision&&
     current->state.width==source.width&&current->state.height==source.height;
   const uint32_t target=p.snapshot->geometry?p.snapshot->geometry->beauty.v11.v10.v9.v8.v7.target_spp:0u;
   needs_another_sample=!h.gpu_reopen_required&&!h.stopping&&!h.batching&&same_beauty&&
     rw_rt5::progressive(p.snapshot->mode)&&
     current->rt_profile==p.snapshot->rt_profile&&
     h.rt6_evidence.valid==1u&&h.rt6_evidence.mode==p.snapshot->mode&&
     h.rt6_evidence.rt_dispatch_samples>0u&&
     (p.snapshot->rt_profile==1u||!rw_rt6_quality::converged(h.rt6_evidence.rt_dispatch_samples,target));
  }
  // The scheduler invokes settle with its mutex RELEASED. Re-enqueuing here
  // is therefore safe and doesn't invalidate the accepted temporal history.
  // It creates one bounded next frame, not an unbounded timer-driven render.
  if(needs_another_sample){
   const auto schedule_rc=rw_gpu_session_request_frame_v1(h.scheduler);
   if(schedule_rc!=0){
    frame_failed(h,p.snapshot->mode,"SPP_RESCHEDULE",schedule_rc);
    throw std::runtime_error("RW_RT6_QUALITY_RESCHEDULE_FAILED");
   }
  }
 }
}
// Exclusive task: no viewport frame publication, no second renderer/device.
void run_final_job_impl(void* user){
 auto& h=*static_cast<Host*>(user);
 FinalJob job;
 {std::lock_guard<std::mutex> lock(h.mutex);
  if(h.gpu_reopen_required){h.final_job.state=rw_final_job::Failed;h.final_job.source.reset();
   std::snprintf(h.final_job.diagnostic,sizeof(h.final_job.diagnostic),"%s",h.last_frame_error);return;}
  job=h.final_job;h.final_job.state=rw_final_job::Running;}
 auto cancelled=[&]{std::lock_guard<std::mutex> lock(h.mutex);return h.stopping||h.final_job.cancel;};
 auto require=[](bool ok,const char* what){if(!ok)throw std::runtime_error(what);};
 rw_final_job::State terminal=rw_final_job::Failed;
 std::string detail="FINAL_JOB_FAILED";
 bool backend_touched=false;
 // WB29: bounded job-level telemetry (not per-frame logging), preserving the
 // original draw failure even if restore also fails after device removal.
 uint32_t attemptedSample=0;
 uint64_t acceptedFence=0,sceneRevision=0;
 const char* materialRoute="unresolved";
 try{
  if(cancelled()){terminal=rw_final_job::Cancelled;detail="CANCELLED";}
  else{
   const auto& source=*job.source;const auto& geo=*source.geometry;
   sceneRevision=source.state.scene_revision;
   materialRoute=geo.regional&&geo.regional->optical()?"sss":geo.compiled_material?"compiled": "ordinary";
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
   if(geo.gas)materialRoute="gas";
#endif
   rw_gpu_runtime_log::write("dcomp","[INFO] RW_FINAL_JOB_BEGIN; job=%llu scene=%llu route=%s extent=%ux%u spp=%u depth=%u adaptive=%u guides=%u\n",
    (unsigned long long)job.id,(unsigned long long)sceneRevision,materialRoute,job.width,job.height,job.spp,job.depth,unsigned(job.adaptive),unsigned(job.guides));
   auto camera=source.camera;
   require(rw_final_job::reframe(camera.projection,camera.view,camera.draw_view_projection,job.width,job.height),"FINAL_CAMERA_INVALID");
   std::vector<RwRasterMeshV1> meshes;meshes.reserve(geo.meshes.size());
   for(const auto& m:geo.meshes)meshes.push_back({m.xyz.data(),uint32_t(m.xyz.size()/3),m.triangles.data(),uint32_t(m.triangles.size())});
   RwRasterDrawRequestV1 draw{};draw.size=sizeof(draw);draw.abi_version=RW_RASTER_ABI_V1;
   draw.width=job.width;draw.height=job.height;draw.mode=RW_RASTER_MODE_BEAUTY;
   draw.scene_revision=source.state.scene_revision;draw.mesh_count=uint32_t(meshes.size());draw.meshes=meshes.data();
   const auto& final_instances=scene_instances(source);
   draw.instance_count=uint32_t(final_instances.size());draw.instances=final_instances.data();
   std::memcpy(draw.view_projection_column_major,camera.draw_view_projection,64);
   RwRasterBeautyRequestRt6V13 extended{};extended.v12=geo.beauty;auto& beauty=extended.v12;auto& b=beauty.v11.v10.v9.v8.v7;
   if(!geo.emission_colors.empty()){
    extended.emission_colors=geo.emission_colors.data();extended.emission_color_count=uint32_t(geo.emission_colors.size());
    b.base.size=sizeof(extended);b.base.abi_version=RW_RASTER_BEAUTY_RT6_V13;
   }
   auto finalMaterials=geo.materials;
   require(geo.final_emission.size()==finalMaterials.size()&&geo.final_coat.size()==finalMaterials.size(),"FINAL_MATERIAL_COUNT_MISMATCH");
   for(size_t i=0;i<finalMaterials.size();++i)finalMaterials[i].clearcoat=geo.final_coat[i];
   for(size_t i=0;i<finalMaterials.size();++i)finalMaterials[i].reserved=geo.final_emission[i];
   b.base.materials=finalMaterials.data();b.base.material_count=uint32_t(finalMaterials.size());
   b.user_lights=geo.user_lights.empty()?nullptr:geo.user_lights.data();b.user_light_count=uint32_t(geo.user_lights.size());
   std::memcpy(b.base.camera_position_xyz,camera.position_xyz,12);
   b.quality_preset=rw_rt6_quality::Custom;b.target_spp=job.spp;
   beauty.v11.v10.custom_target_spp=job.spp;beauty.v11.v10.v9.render_scale_percent=100u;
   beauty.v11.v10.v9.v8.max_indirect_depth=job.depth;
   beauty.v11.diagnostic_view=0u; // current accepted integrator; export its physical HDR, never RELAX output
   // S147: job.source pins the original immutable texture bytes and bindings.
   // Do not read h.current or re-resolve resources while the job runs.
   const rw_authored_uv_cache::DrawView uvView(geo.authored_uv,draw.scene_revision);
   const rw_authored_frame_cache::DrawView frameView(geo.authored_frames,draw.scene_revision);
   const rw_owned_compiled_material::View finalCompiled(geo.compiled_material.get());
   const uint64_t final_token=finalCompiled.get()?material_projection_token():0;
   const auto finalSample=[&](RwRasterDrawInfoV1& info){
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
    if(geo.gas){
     require(geo.regional&&!geo.regional->optical()&&rw_rt6_quality::gas_final_supported(job.depth,job.adaptive),"FINAL_GAS_SCOPE");
     auto regional=geo.regional->view().base;regional.size=sizeof(regional);regional.abi_version=RW_RASTER_REGIONAL_UNIFORM_ABI_V1;
     return rw08_host_final_gas_workbench_v2(h.backend,&draw,&b.base,&info,&regional,geo.gas.get(),uvView.get(),uvView.get()?geo.mesh_uids.data():nullptr,frameView.get(),job.adaptive?1u:0u);
    }
#endif
    if(geo.regional&&geo.regional->optical()){
     const auto regional=geo.regional->optical_view();
     require(rw_final_job::sss_admitted(true,rw_optical_scene::final_optical_scope(&regional.v2,finalCompiled.get()),job.depth,job.adaptive,job.guides),"FINAL_SSS_SCOPE");
     return rw08_host_final_sss_scene_v2(h.backend,&draw,&b.base,&info,&regional.v2,finalCompiled.get(),uvView.get(),uvView.get()?geo.mesh_uids.data():nullptr,frameView.get(),final_token,job.adaptive?1u:0u);
    }
    require(!geo.regional,"FINAL_REGIONAL_CONTEXT_REQUIRED");
    if(const auto* maps=finalCompiled.get())return rw08_host_final_resident_scene_v1(h.backend,&draw,&b.base,&info,job.adaptive?1u:0u,maps,uvView.get(),uvView.get()?geo.mesh_uids.data():nullptr,frameView.get(),final_token);
    if(frameView.get())return rw08_host_final_authored_frames_v1(h.backend,&draw,&b.base,&info,job.adaptive?1u:0u,nullptr,uvView.get(),geo.mesh_uids.data(),frameView.get());
    if(uvView.get())return rw08_host_final_authored_uv_v1(h.backend,&draw,&b.base,&info,job.adaptive?1u:0u,nullptr,uvView.get(),geo.mesh_uids.data());
    return rw08_host_final_sample_v2(h.backend,&draw,&b.base,&info,job.adaptive?1u:0u);
   };
   backend_touched=true;
   require(rw08_host_cancel_v1(h.backend)==0,"FINAL_LEASE_RESET_FAILED");
   require(rw08_host_set_rt_progressive_v1(h.backend,0u)==0,"FINAL_RESET_FAILED");
   require(rw08_host_set_rt_progressive_v1(h.backend,1u)==0,"FINAL_DXR_UNAVAILABLE");
   require(rw08_host_set_rt_render_profile_v1(h.backend,0u)==0,"FINAL_PROFILE_FAILED");
   require(rw08_host_set_effects_v1(h.backend,draw.mode,0u,0.f,8.f,0.f)==0&&
    rw08_host_set_shadows_v1(h.backend,draw.mode,0u,0.f)==0&&
    rw08_host_set_reflections_v1(h.backend,draw.mode,0u,0.f,20.f,.5f,16u)==0,"FINAL_EFFECTS_FAILED");
   require(rw08_host_set_environment_asset_v1(h.backend,source.environment_asset.empty()?nullptr:source.environment_asset.c_str())==0&&
    rw08_host_set_environment_rotation_v1(h.backend,source.environment_rotation_deg)==0,"FINAL_ENVIRONMENT_FAILED");
   uint64_t fence=0;
   auto lastPreview=Clock::now();
   const auto previewPath=std::filesystem::path(job.directory)/"final_live.rgba32f";
   for(uint32_t n=1;n<=job.spp;++n){
    if(cancelled()){terminal=rw_final_job::Cancelled;detail="CANCELLED";break;}
    attemptedSample=n;
    RwRasterDrawInfoV1 info{};info.size=sizeof(info);
    int32_t rc=0;
    const auto elapsed=std::chrono::duration_cast<std::chrono::milliseconds>(Clock::now()-lastPreview).count();
    std::error_code previewError;
    const bool preview=rw_final_preview::due(n,job.spp,uint64_t(std::max<int64_t>(0,elapsed)),true)&&
        !std::filesystem::exists(previewPath,previewError)&&!previewError;
    if(n==job.spp||preview){
     // Same fenced physical accumulator; a bounded transient preview is never a history item.
     RoiRequest capture{job.directory,0.f,0.f,128u,0u,true,true,false,preview,job.guides&&!preview};
     if(preview)lastPreview=Clock::now();
     {std::lock_guard<std::mutex> lock(h.mutex);capture.serial=++h.host_sequence;}
     ScopedRoiEnvironment env(capture);
     rc=finalSample(info);
    }else rc=finalSample(info);
    if(rc!=0)throw std::runtime_error(std::string("FINAL_GPU_DRAW:")+info.diagnostic);
    const auto evidence=rw_rt6_telemetry::parse(info.diagnostic);
    require(evidence.valid&&rw_final_job::next_sample(n-1,evidence.rt_dispatch_samples,job.spp,fence,info.completed_fence),"FINAL_SAMPLE_OR_FENCE_MISMATCH");
    require(info.width==job.width&&info.height==job.height,"FINAL_EXTENT_MISMATCH");
    fence=info.completed_fence;acceptedFence=fence;
    {std::lock_guard<std::mutex> lock(h.mutex);h.final_job.samples=n;h.final_job.fence=fence;}
    if(n==job.spp){
     const auto stem=std::string("viewer_full_spp")+std::to_string(job.spp)+"_qa0";
     const auto dir=std::filesystem::path(job.directory);
     require(std::filesystem::is_regular_file(dir/(stem+".json"))&&
      std::filesystem::file_size(dir/(stem+"_physical_hdr.f32le"))==uint64_t(job.width)*job.height*16u,"FINAL_FENCED_OUTPUT_MISSING");
     terminal=cancelled()?rw_final_job::Cancelled:rw_final_job::Completed;
     detail=terminal==rw_final_job::Completed?"FENCED_RAW_COMPLETE":"CANCELLED";
    }
   }
  }
 }catch(const std::exception& e){terminal=rw_final_job::Failed;detail=e.what();}
 catch(...){terminal=rw_final_job::Failed;detail="FINAL_UNKNOWN_EXCEPTION";}
 // Do not reuse final-job history or a stale overlay base in the viewport.
 const bool restoreSkipped=terminal==rw_final_job::Failed&&rw_final_job::session_reopen_required(detail);
 const bool restoreFailed=backend_touched&&!restoreSkipped&&rw08_host_set_rt_progressive_v1(h.backend,0u)!=0;
 if(restoreFailed){
  if(terminal==rw_final_job::Failed)detail+=";FINAL_RESTORE_RESET_FAILED";
  else detail="FINAL_RESTORE_RESET_FAILED";
  terminal=rw_final_job::Failed;
 }
 {std::lock_guard<std::mutex> lock(h.mutex);
  if(restoreSkipped)require_gpu_reopen(h,h.current?h.current->mode:0u,detail.c_str());
  h.accepted={};h.rt6_evidence={};h.rt6_source_state={};h.last_presented_rt_profile=~uint32_t(0);
  h.applied_environment_revision=~uint64_t(0);
  if(terminal==rw_final_job::Completed&&h.final_job.cancel){terminal=rw_final_job::Cancelled;detail="CANCELLED";}
  h.final_job.state=terminal;h.final_job.source.reset();
  std::snprintf(h.final_job.diagnostic,sizeof(h.final_job.diagnostic),"%.191s",detail.c_str());
 }
 rw_gpu_runtime_log::write("dcomp",terminal==rw_final_job::Failed?
  "[ERROR] RW_FINAL_JOB_END; job=%llu scene=%llu route=%s depth=%u extent=%ux%u target=%u attempted=%u acceptedFence=%llu restoreFailed=%u restoreSkipped=%u state=%u detail=%s\n":
  "[INFO] RW_FINAL_JOB_END; job=%llu scene=%llu route=%s depth=%u extent=%ux%u target=%u attempted=%u acceptedFence=%llu restoreFailed=%u restoreSkipped=%u state=%u detail=%s\n",
  (unsigned long long)job.id,(unsigned long long)sceneRevision,materialRoute,job.depth,job.width,job.height,job.spp,attemptedSample,(unsigned long long)acceptedFence,unsigned(restoreFailed),unsigned(restoreSkipped),unsigned(terminal),detail.c_str());
}
void run_final_job(void* user) noexcept {
 try{run_final_job_impl(user);}catch(...){
  auto& h=*static_cast<Host*>(user);std::lock_guard<std::mutex> lock(h.mutex);
  h.final_job.state=rw_final_job::Failed;h.final_job.source.reset();
  std::snprintf(h.final_job.diagnostic,sizeof(h.final_job.diagnostic),"FINAL_TASK_EXCEPTION");
 }
}
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_final_start_v1(uint64_t id,const wchar_t* directory,
 uint32_t width,uint32_t height,uint32_t spp,uint32_t depth,uint64_t* job_id) noexcept{
 return rw_gpu_dcomp_session_final_start_v2(id,directory,width,height,spp,depth,0u,job_id);
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_final_start_v2(uint64_t id,const wchar_t* directory,
 uint32_t width,uint32_t height,uint32_t spp,uint32_t depth,uint32_t adaptive,uint64_t* job_id) noexcept{
 return rw_gpu_dcomp_session_final_start_v3(id,directory,width,height,spp,depth,adaptive,0u,job_id);
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_final_start_v3(uint64_t id,const wchar_t* directory,
 uint32_t width,uint32_t height,uint32_t spp,uint32_t depth,uint32_t adaptive,uint32_t guides,uint64_t* job_id) noexcept{
 auto h=find(id);if(adaptive>1u||guides>1u||!h||!directory||!directory[0]||std::wcslen(directory)>1000u||!job_id||!rw_final_job::valid(width,height,spp,depth))return -1;
 try{std::lock_guard<std::mutex> lock(h->mutex);
  if(h->gpu_reopen_required||h->stopping||h->batching||!h->visual_committed||!h->current||!h->current->has_camera||!h->current->geometry||
     h->current->geometry->instances.empty()||!rw_rt5::progressive(h->current->mode)||h->roi_request.armed||rw_final_job::active(h->final_job.state))return -4;
  const auto& scene=*h->current;const auto& geo=*scene.geometry;
  bool gas=false;
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
  gas=bool(geo.gas);
#endif
  const bool raw=rw_owned_regional_material::rt_supported(scene.rt_profile,geo.beauty.v11.diagnostic_view,geo.beauty.v11.v10.v9.render_scale_percent)&&geo.beauty.v11.v10.v9.v8.v7.base.lighting_mode==0u;
  if(geo.regional&&geo.regional->optical()){
   const auto regional=geo.regional->optical_view();
   if(gas||scene.transform_instances||!rw_final_job::sss_admitted(raw,rw_optical_scene::final_optical_scope(&regional.v2,geo.compiled_full?geo.compiled_full->get():nullptr),depth,adaptive!=0u,guides!=0u))return -4;
  }else if((gas&&scene.transform_instances)||!rw_final_job::regional_admitted(bool(geo.regional),gas,raw,false,depth,adaptive!=0u,guides!=0u))return -4;
  FinalJob job;job.source=h->current;job.directory=directory;job.id=next_final_job++;job.width=width;job.height=height;job.spp=spp;job.depth=depth;job.adaptive=adaptive!=0u;job.guides=guides!=0u;job.state=rw_final_job::Queued;
  h->final_job=std::move(job);
  if(rw_gpu_session_enqueue_task_v1(h->scheduler,run_final_job,h.get())!=0){h->final_job={};return -5;}
  *job_id=h->final_job.id;return 0;
 }catch(...){return -2;}
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_final_status_v1(uint64_t id,RwGpuFinalStatusV1* out) noexcept{
 auto h=find(id);if(!h||!out||out->size!=sizeof(*out))return -1;
 std::lock_guard<std::mutex> lock(h->mutex);const auto& j=h->final_job;
 *out={};out->size=sizeof(*out);out->abi_version=RW_GPU_DCOMP_SESSION_ABI_V1;out->state=j.state;
 out->samples=j.samples;out->target_spp=j.spp;out->width=j.width;out->height=j.height;out->depth=j.depth;out->job_id=j.id;out->fence=j.fence;
 std::memcpy(out->diagnostic,j.diagnostic,sizeof(out->diagnostic));return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_final_cancel_v1(uint64_t id,uint64_t job_id) noexcept{
 auto h=find(id);if(!h)return -1;std::lock_guard<std::mutex> lock(h->mutex);
 if(h->final_job.id!=job_id||!rw_final_job::active(h->final_job.state))return -4;
 h->final_job.cancel=true;return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_begin_update_v1(uint64_t id) noexcept {
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 if(h->gpu_reopen_required||h->batching||h->stopping)return -4;
 if(rw_gpu_session_suspend_v1(h->scheduler)!=0)return -5;
 h->batch_original=h->current;h->batching=true;return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_commit_update_v1(uint64_t id) noexcept {
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 if(!h->batching||!h->current||!h->current->has_camera)return -4;
 h->batching=false;h->batch_original.reset();
 return h->gpu_reopen_required?-4:rw_gpu_session_update_v1(h->scheduler,&h->current->state);
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_abort_update_v1(uint64_t id) noexcept {
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 if(!h->batching)return -4;
 h->current=h->batch_original;h->batch_original.reset();h->batching=false;
 if(h->gpu_reopen_required)return -4;
 if(h->current&&h->current->has_camera)return rw_gpu_session_update_v1(h->scheduler,&h->current->state);
 return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_quiesce_v1(uint64_t id) noexcept {
 auto h=find(id);if(!h)return -3;
 {std::lock_guard<std::mutex> lock(h->mutex);h->final_job.cancel=true;}
 if(rw_gpu_session_set_target_fps_v1(h->scheduler,0)!=0)return -4;
 if(rw_gpu_session_suspend_v1(h->scheduler)!=0)return -5;
 return rw_gpu_session_wait_idle_v1(h->scheduler,15000);
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_request_hdr_full_v1(
  uint64_t id,const wchar_t* directory) noexcept {
 auto h=find(id);if(!h)return -3;
 if(!directory||!directory[0]||std::wcslen(directory)>1000u)return -2;
 {
  std::lock_guard<std::mutex> lock(h->mutex);
  if(h->gpu_reopen_required||h->stopping||h->batching||rw_final_job::active(h->final_job.state)||!h->visual_committed||!h->current||
     !rw_rt5::progressive(h->current->mode)||h->current->rt_profile!=0u||
     h->last_presented_mode!=h->current->mode||h->rt6_evidence.valid!=1u)
     return -4;
  if(h->roi_request.armed)return -5;
  h->roi_request={directory,0.f,0.f,128u,h->host_sequence+1u,true,true};
 }
 const int32_t rc=rw_gpu_session_request_frame_v1(h->scheduler);
 if(rc!=0){std::lock_guard<std::mutex> lock(h->mutex);h->roi_request.armed=false;return -6;}
 return 0;
}
// VIEW-0D3: same worker, fence, and full-frame report path as HDR RAW.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_request_hdr_beauty_v1(
  uint64_t id,const wchar_t* directory) noexcept {
 auto h=find(id);if(!h)return -3;
 if(!directory||!directory[0]||std::wcslen(directory)>1000u)return -2;
 {
  std::lock_guard<std::mutex> lock(h->mutex);
  if(h->gpu_reopen_required||h->stopping||h->batching||rw_final_job::active(h->final_job.state)||!h->visual_committed||!h->current||
     !rw_rt5::progressive(h->current->mode)||h->current->rt_profile!=0u||
     h->last_presented_mode!=h->current->mode||h->rt6_evidence.valid!=1u)
     return -4;
  if(h->roi_request.armed)return -5;
  h->roi_request={directory,0.f,0.f,128u,h->host_sequence+1u,true,true,true};
 }
 const int32_t rc=rw_gpu_session_request_frame_v1(h->scheduler);
 if(rc!=0){std::lock_guard<std::mutex> lock(h->mutex);h->roi_request.armed=false;return -6;}
 return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_request_hdr_roi_v1(
  uint64_t id,const wchar_t* directory,float u,float v,uint32_t size) noexcept {
 auto h=find(id);if(!h)return -3;
 if(!directory||std::wcslen(directory)>1000u||!directory[0]||
    !std::isfinite(u)||!std::isfinite(v)||u<0.f||u>1.f||v<0.f||v>1.f||
    (size!=64u&&size!=128u&&size!=256u))return -2;
 {
  std::lock_guard<std::mutex> lock(h->mutex);
  if(h->gpu_reopen_required||h->stopping||h->batching||rw_final_job::active(h->final_job.state)||!h->visual_committed||!h->current||
     !rw_rt5::progressive(h->current->mode)||h->current->rt_profile!=0u||
     h->last_presented_mode!=h->current->mode||h->rt6_evidence.valid!=1u)
     return -4;
  if(h->roi_request.armed)return -5;
  h->roi_request={directory,u,v,size,h->host_sequence+1u,true};
 }
 const int32_t result=rw_gpu_session_request_frame_v1(h->scheduler);
 if(result!=0){std::lock_guard<std::mutex> lock(h->mutex);h->roi_request.armed=false;return -6;}
 return 0;
}
RW_GPU_DCOMP_API uint32_t rw_gpu_dcomp_session_abi_v1() noexcept{return RW_GPU_DCOMP_SESSION_ABI_V1;}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_reconstruction_status_v1(uint64_t id,char* message,uint32_t capacity) noexcept {
 if(!message||capacity<2u)return -1;
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 return rw08_host_reconstruction_status_v1(h->backend,message,capacity);
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_rt_progressive_status_v1(
 uint64_t id,char* message,uint32_t capacity) noexcept {
 if(!message||capacity<2u)return -1;
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 return rw08_host_rt_progressive_status_v1(h->backend,message,capacity);
}
// Read-only frame health. 0 = actual current-mode Progressive Present observed
// (or current mode is not Progressive); 1 = pending, 2 = failed, negative = bad query.
// A READY DXR capability alone must never masquerade as a rendered frame.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_rt_frame_health_v1(
 uint64_t id,char* message,uint32_t capacity) noexcept {
 if(!message||capacity<2u)return -1;
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 if(!h->current||!rw_rt5::progressive(h->current->mode)){
  std::snprintf(message,capacity,"RW_RT5_FRAME_NOT_SELECTED");return 0;
 }
 if(h->last_frame_failed&&rw_rt5::progressive(h->last_failed_mode)){
  std::snprintf(message,capacity,"%s",h->last_frame_error);return 2;
 }
 if(rw_rt5::progressive(h->last_presented_mode)){
  std::snprintf(message,capacity,"RW_RT5_FRAME_PROGRESSIVE_PRESENTED");return 0;
 }
 // Report the phase actually reached by the native worker. A cold DXR
 // CreateStateObject/NRD setup must not consume the visual/publish watchdog.
 const char* pending=h->first_rt_frame_phase==1u?"RW_RT5_FRAME_PENDING_PREPARING":
   h->first_rt_frame_phase==2u?"RW_RT5_FRAME_PENDING_WAIT_VISUAL":
   h->first_rt_frame_phase==3u?"RW_RT5_FRAME_PENDING_PUBLISHING":
   "RW_RT5_FRAME_PENDING_DISPATCH";
 std::snprintf(message,capacity,"%s",pending);return 1;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_rt_telemetry_v1(
 uint64_t id,RwGpuRt6TelemetryV1* out) noexcept {
 if(!out||out->size!=sizeof(*out)||out->abi_version!=RW_GPU_DCOMP_SESSION_ABI_V1)return -1;
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 const bool selected=h->current&&rw_rt5::progressive(h->current->mode);
 const bool presented=rw_rt5::progressive(h->last_presented_mode)&&!h->last_frame_failed;
 // A successful old Present does not prove the CURRENT camera/scene/effects.
 const auto& now=selected?h->current->state:RwGpuSessionStateV1{};
 const auto& source=h->rt6_source_state;
 const bool same_state=now.scene_revision==source.scene_revision&&
     now.camera_revision==source.camera_revision&&
     now.appearance_revision==source.appearance_revision&&
     now.settings_revision==source.settings_revision&&
     now.width==source.width&&now.height==source.height;
 const auto result=(selected&&presented&&same_state)?h->rt6_evidence:RwGpuRt6TelemetryV1{};
 *out=result;out->size=sizeof(*out);out->abi_version=RW_GPU_DCOMP_SESSION_ABI_V1;
 return 0;
}
// PROG-SPP-1: one lock, current snapshot and last matching DComp Present.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_rt_accumulation_progress_v1(
 uint64_t id,RwGpuRtAccumulationProgressV1* out) noexcept {
 if(!out||out->size!=sizeof(*out)||out->abi_version!=RW_GPU_DCOMP_SESSION_ABI_V1)return -1;
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 RwGpuRtAccumulationProgressV1 result{};
 result.size=sizeof(result);result.abi_version=RW_GPU_DCOMP_SESSION_ABI_V1;
 result.epoch=h->progress_epoch;
 if(!h->current || !rw_rt5::progressive(h->current->mode) ||
    h->current->rt_profile!=0u || !h->current->geometry){
  result.state=0u;*out=result;return 0;
 }
 result.target_spp=h->current->geometry->beauty.v11.v10.v9.v8.v7.target_spp;
 if(h->last_frame_failed && rw_rt5::progressive(h->last_failed_mode)){
  result.state=4u;*out=result;return 0;
 }
 const auto& n=h->current->state;
 const auto& s=h->rt6_source_state;
 const bool matching=h->rt6_evidence.valid==1u &&
   h->last_presented_mode==h->current->mode &&
   n.scene_revision==s.scene_revision && n.camera_revision==s.camera_revision &&
   n.appearance_revision==s.appearance_revision && n.settings_revision==s.settings_revision &&
   n.width==s.width && n.height==s.height;
 if(!matching || !result.target_spp){
  result.state=1u;*out=result;return 0;
 }
 result.present_sequence=h->rt6_evidence.presented_frame_sequence;
 result.presented_spp=h->rt6_evidence.rt_dispatch_samples;
 result.state=rw_rt6_quality::converged(result.presented_spp,result.target_spp)?3u:2u;
 *out=result;return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_rt_profile_receipt_v1(
 uint64_t id,uint32_t* profile,uint64_t* sequence) noexcept {
 if(!profile||!sequence)return -1;
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 *profile=~uint32_t(0);*sequence=0;
 if(!h->current||!rw_rt5::progressive(h->current->mode)||h->last_frame_failed||
    h->last_presented_mode!=h->current->mode||
    h->last_presented_rt_profile!=h->current->rt_profile||
    !h->rt6_evidence.valid||
    (h->rt6_source_state.scene_revision!=h->current->state.scene_revision||
     h->rt6_source_state.camera_revision!=h->current->state.camera_revision||
     h->rt6_source_state.appearance_revision!=h->current->state.appearance_revision||
     h->rt6_source_state.settings_revision!=h->current->state.settings_revision||
     h->rt6_source_state.width!=h->current->state.width||
     h->rt6_source_state.height!=h->current->state.height))
   return 1; // pending, never imply applied on old frame
 *profile=h->last_presented_rt_profile;*sequence=h->last_presented_rt_profile_seq;return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_last_open_error_v1(char* buffer,uint32_t capacity) noexcept {
 if(!buffer||capacity<2)return -1;
 std::snprintf(buffer,capacity,"%s",last_open_error);
 return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_open_v1(const wchar_t* shaders,uint64_t* out) noexcept {
 set_open_error("");
 if(!shaders||!*shaders||!out){set_open_error("RW_GPU_S3_OPEN_ARGUMENT_INVALID");return -1;}
 try{
  auto h=std::make_shared<Host>();Rw08ViewportHostInfoV1 opened{};opened.size=sizeof(opened);
  const auto host_rc=rw08_host_open_v1(shaders,&opened);
  if(host_rc!=0||!opened.session){
   set_open_error(opened.diagnostic[0]?opened.diagnostic:"RW08_I5_HOST_OPEN_REJECTED");
   return -2;
  }
  h->backend=opened.session;
  RwGpuSessionCallbacksV1 cb{sizeof(cb),RW_GPU_SESSION_ABI_V1,
   h.get(),render,present,settle};
  if(rw_gpu_session_open_v1(&cb,&h->scheduler)!=0){
   set_open_error("RW_GPU_S3_WORKER_OPEN_REJECTED");
   rw08_host_close_v1(h->backend);return -3;
  }
  const uint64_t id=next_session.fetch_add(1);
  {std::lock_guard<std::mutex> g(registry_lock);registry.emplace(id,h);}
  *out=id;return 0;
 }catch(const std::exception& e){set_open_error(e.what());return -4;}
  catch(...){set_open_error("RW_GPU_S3_UNKNOWN_OPEN_EXCEPTION");return -4;}
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_rt_profile_v1(uint64_t id,uint32_t profile) noexcept {
 if(profile>1u)return -1;
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 if(!h->current||!h->current->geometry)return -4;
 if(h->current->geometry->regional&&rw_rt5::progressive(h->current->mode)&&profile!=0u)return -4;
 if(h->current->rt_profile==profile)return 0;
 auto next=std::make_shared<Snapshot>(*h->current);
 next->rt_profile=profile;++next->state.settings_revision;
 // Profile changes invalidate the old receipt immediately, before GPU work.
 h->rt6_evidence={};h->rt6_source_state={};
 publish(*h,std::move(next));return 0;
}
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
struct GasIngress {const uint32_t* words;size_t count;const uint8_t* digest;const char* const* instances;const char* const* meshes;};
#endif
static int32_t set_scene_impl(uint64_t id,
 const RwGpuDcompSceneV1* input,uint64_t expected_material_base,bool retain_compiled=false
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
 ,const GasIngress* gas=nullptr
#endif
 ) noexcept {
 if(!input||(input->size!=sizeof(*input)&&input->size!=sizeof(RwGpuDcompSceneV2)&&input->size!=sizeof(RwGpuDcompSceneV3)&&input->size!=sizeof(RwGpuDcompSceneV4)&&input->size!=sizeof(RwGpuDcompSceneV5))||input->abi_version!=RW_GPU_DCOMP_SESSION_ABI_V1||
    !input->draw)return -1;
 const auto& d=*static_cast<const RwRasterDrawRequestV1*>(input->draw);
 if(d.size!=sizeof(d)||d.abi_version!=RW_RASTER_ABI_V1||d.width<16||d.height<16||
    d.width>8192||d.height>8192||uint64_t(d.width)*d.height>16777216||
    d.mesh_count>4096||d.instance_count>20000||
    (d.mesh_count&&!d.meshes&&!expected_material_base)||(d.instance_count&&(!d.instances||!input->instance_uids||!input->mesh_uids))||
    !finite(d.view_projection_column_major,16))return -1;
 const auto* b=static_cast<const RwRasterBeautyRequestV1*>(input->beauty);
 const auto* grid=static_cast<const RwRasterGridRequestV1*>(input->grid);
 const bool regional_ingress=input->size==sizeof(RwGpuDcompSceneV5);
 const auto* regional=regional_ingress?static_cast<const RwRasterRegionalV2*>(reinterpret_cast<const RwGpuDcompSceneV5*>(input)->regional):nullptr;
 if(regional_ingress&&(!regional||!rw_raster_regional_v2(&regional->base)||expected_material_base||retain_compiled||(d.mode!=RW_RASTER_MODE_BEAUTY&&!rw_rt5::progressive(d.mode))))return -1;
 if(regional_ingress&&rw_optical_scene::has_optics(regional)&&(!rw_rt5::progressive(d.mode)||!b||b->lighting_mode!=0u))return -1;
 if(regional_ingress&&rw_rt5::progressive(d.mode)){const auto* q=rw_raster_beauty_rt6_v11(b);const auto* scale=rw_raster_beauty_rt6_v9(b);if(!q||!scale||!rw_owned_regional_material::rt_supported(0u,q->diagnostic_view,scale->render_scale_percent))return -1;}

 if(!rw_rt5::valid_mode(d.mode))return -1;
 if((d.mode==RW_RASTER_MODE_BEAUTY||rw_rt5::progressive(d.mode))&&(!b||!rw_raster_beauty_header_compatible(b)||b->material_count!=d.instance_count||
    (b->material_count&&!b->materials)))return -1;
 if(grid&&(grid->size!=sizeof(*grid)||grid->abi_version!=RW_RASTER_GRID_ABI_V1))return -1;
 auto h=find(id);if(!h)return -3;
 try{
  // S196: read a single immutable prior snapshot for exact buffer reuse.
  // All original incoming header, bounds, texel, mesh and sidecar checks remain.
  std::shared_ptr<const Geometry> prior;
  std::shared_ptr<const Snapshot> material_base;
  {std::lock_guard<std::mutex> lock(h->mutex);if(h->current)prior=h->current->geometry;
   if(expected_material_base){
    if(!h->batching||h->stopping||!h->current||!prior||prior->regional||!h->current->has_camera||
       h->current->state.scene_revision!=expected_material_base||expected_material_base==UINT64_MAX||
       h->current->mode!=d.mode||h->current->width!=d.width||h->current->height!=d.height||
       h->current->has_grid!=(grid!=nullptr)||!b||
       (d.mode!=RW_RASTER_MODE_BEAUTY&&!rw_rt5::progressive(d.mode))||
       d.meshes||d.mesh_count!=prior->meshes.size()||d.instance_count!=prior->uids.size()||
       (input->size!=sizeof(RwGpuDcompSceneV1)&&input->size!=sizeof(RwGpuDcompSceneV2)))return -4;
    const auto* shading=rw_raster_beauty_rt6_v12(b);
    if(!shading||shading->smooth_angle_degrees!=prior->beauty.smooth_angle_degrees)return -4;
    if(!rw_scene_transform_update::same_rows(scene_instances(*h->current),prior->uids,prior->mesh_uids,
       d.instance_count,d.instances,input->instance_uids,input->mesh_uids))return -4;
    material_base=h->current;
   }
  }
  rw_immutable_scene_payload::Counters meshBytes,imageBytes;
  auto g=std::make_shared<Geometry>();g->meshes.reserve(d.mesh_count);
  const bool has_frames=input->size==sizeof(RwGpuDcompSceneV4)||regional_ingress;
  const auto* frames=has_frames?static_cast<const RwAuthoredFrameSetV1*>(reinterpret_cast<const RwGpuDcompSceneV4*>(input)->authored_frames):nullptr;
  if(has_frames&&!frames&&!regional_ingress)return -1;
  const bool has_uv=input->size==sizeof(RwGpuDcompSceneV3)||has_frames;
  const auto* uv=has_uv?static_cast<const RwAuthoredUvSetV1*>(reinterpret_cast<const RwGpuDcompSceneV3*>(input)->authored_uv):nullptr;
  if((has_uv&&!uv&&!regional_ingress)||(frames&&!uv))return -1;
  const void* raw=input->size==sizeof(RwGpuDcompSceneV2)||has_uv?
   reinterpret_cast<const RwGpuDcompSceneV2*>(input)->base_color_textures:nullptr;
 #ifdef RW_GPU_GAS_CANDIDATE_BUILD
  if(gas){if(!regional||rw_optical_scene::has_optics(regional)||(rw_rt5::progressive(d.mode)&&(!b||b->lighting_mode!=0u))||!raw||expected_material_base||retain_compiled||!gas->words||!gas->digest||!gas->instances||!gas->meshes)return -1;}
  else
#endif
  if(retain_compiled){
   if(!material_base||!prior->compiled_material||raw||input->size!=sizeof(RwGpuDcompSceneV1))return -4;
   g->compiled_material=prior->compiled_material;g->compiled_full=prior->compiled_full;g->compiled_live=prior->compiled_live;
   g->compiled_full_token=prior->compiled_full_token;g->compiled_live_token=prior->compiled_live_token;
  }else if(input->size==sizeof(RwGpuDcompSceneV2)||raw){
   if((d.mode!=RW_RASTER_MODE_BEAUTY&&!rw_rt5::progressive(d.mode))||!raw)return -1;
   uint32_t header[2];std::memcpy(header,raw,sizeof(header));
   // RC250: no transitional native material packet admission.
   if(header[1]!=rw_compiled_material::version)return -1;
   const auto& packet=*static_cast<const rw_compiled_material::Request*>(raw);
   if(packet.instance_count!=(regional?regional->base.owner_count:d.instance_count))return -1;
   g->compiled_material=rw_owned_compiled_material::Snapshot::capture(packet,prior?prior->compiled_material.get():nullptr);
   g->compiled_full=std::make_shared<const rw_owned_compiled_material::View>(g->compiled_material.get(),true);
   g->compiled_live=std::make_shared<const rw_owned_compiled_material::View>(g->compiled_material.get(),false);
   g->compiled_full_token=material_projection_token();g->compiled_live_token=material_projection_token();
   for(const auto& image:g->compiled_material->images){
    const bool reused=prior&&prior->compiled_material&&std::find(prior->compiled_material->images.begin(),prior->compiled_material->images.end(),image)!=prior->compiled_material->images.end();
    (reused?imageBytes.reused:imageBytes.copied)+=image->payload.size();
   }
  }
  size_t bytes=0;
  if(material_base){g->geometry_identity=prior->geometry_identity;g->meshes=prior->meshes;g->authored_uv=prior->authored_uv;g->authored_frames=prior->authored_frames;}
  else for(uint32_t i=0;i<d.mesh_count;++i){const auto& m=d.meshes[i];
   if(m.vertex_count>5000000||m.index_count>15000000||m.index_count%3!=0||
      (m.vertex_count&&!m.positions_xyz)||(m.index_count&&!m.indices)||
      !finite(m.positions_xyz,size_t(m.vertex_count)*3))return -1;
   bytes+=size_t(m.vertex_count)*12+size_t(m.index_count)*4;
   if(bytes>256u*1024u*1024u)return -1;
   for(uint32_t j=0;j<m.index_count;++j)if(m.indices[j]>=m.vertex_count)return -1;
   const auto* old=prior&&i<prior->meshes.size()?&prior->meshes[i]:nullptr;
   g->meshes.push_back(Mesh::capture(m.positions_xyz,size_t(m.vertex_count)*3,
       m.indices,m.index_count,old,meshBytes));
  }
  std::unordered_set<uint64_t> unique;
  for(uint32_t i=0;i<d.instance_count;++i){const auto& v=d.instances[i];
   if(v.mesh_index>=d.mesh_count||!finite(v.model_column_major,16)||!finite(v.base_rgba,4)||
      !input->instance_uids[i]||!input->mesh_uids[i]||!unique.insert(input->instance_uids[i]).second)
      return -1;
  }
  if(regional
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
    &&!gas
#endif
  ){g->regional=rw_owned_regional_material::Snapshot::capture(*regional,d);
   if(g->regional->optical()&&!rw_optical_scene::indexed_scope(regional,g->compiled_full?g->compiled_full->get():nullptr))return -1;
  }
  if(d.instance_count){
   g->instances.assign(d.instances,d.instances+d.instance_count);
   g->uids.assign(input->instance_uids,input->instance_uids+d.instance_count);
   g->mesh_uids.assign(input->mesh_uids,input->mesh_uids+d.instance_count);
  }
  if(b){
   g->beauty.v11.v10.v9.v8.v7.base=*b;
   if(const auto* colorExt=rw_raster_beauty_rt6_v13(b)){
     if(!rw_final_material::valid_colors(*colorExt,b->material_count)||(d.mode!=RW_RASTER_MODE_BEAUTY&&!rw_rt5::progressive(d.mode)))return -1;
     if(colorExt->emission_color_count)g->emission_colors.assign(colorExt->emission_colors,colorExt->emission_colors+colorExt->emission_color_count);
     g->beauty.v11.v10.v9.v8.v7.base.size=sizeof(RwRasterBeautyRequestRt6V12);
     g->beauty.v11.v10.v9.v8.v7.base.abi_version=RW_RASTER_BEAUTY_RT6_V12;
   }
   g->beauty.v11.v10.v9.v8.v7.user_lights=nullptr;g->beauty.v11.v10.v9.v8.v7.user_light_count=0;
   g->beauty.v11.v10.v9.v8.v7.v6_reserved=0;
   g->beauty.v11.v10.v9.v8.v7.quality_preset=2u;g->beauty.v11.v10.v9.v8.v7.target_spp=128u;
   g->beauty.v11.v10.v9.v8.max_indirect_depth=3u;g->beauty.v11.v10.v9.v8.reserved_v8=0u;
   g->beauty.v11.v10.v9.render_scale_percent=100u;g->beauty.v11.v10.v9.reserved_v9=0u;g->beauty.v11.v10.custom_target_spp=0u;g->beauty.v11.v10.reserved_v10=0u;
   g->beauty.v11.diagnostic_view=0u;g->beauty.v11.reserved_v11=0u;
   g->beauty.smooth_angle_degrees=static_cast<float>(rw_raster_autosmooth::kWorkingSmoothDegrees);
   g->beauty.reserved_v12=0u;
   g->beauty.v11.v10.v9.v8.v7.key_size=g->beauty.v11.v10.v9.v8.v7.fill_size=g->beauty.v11.v10.v9.v8.v7.rim_size=1.f;
   g->beauty.v11.v10.v9.v8.v7.studio_rig_mode=0u;g->beauty.v11.v10.v9.v8.v7.studio_rig_azimuth_deg=0.f;
   const float defaults[3][3]={{1.f,.96f,.91f},{.76f,.84f,1.f},{1.f,1.f,1.f}};
   for(unsigned i=0;i<3;++i){
     for(unsigned c=0;c<3;++c)g->beauty.v11.v10.v9.v8.v7.lights[i].color_linear[c]=defaults[i][c];
     g->beauty.v11.v10.v9.v8.v7.lights[i].width_scale=g->beauty.v11.v10.v9.v8.v7.lights[i].height_scale=1.f;
     for(float& v:g->beauty.v11.v10.v9.v8.v7.poses[i].offset_r)v=0.f;
     for(float& v:g->beauty.v11.v10.v9.v8.v7.poses[i].rotation_deg_xyz)v=0.f;
   }
   if(const auto* rt6=rw_raster_beauty_rt6(b)){
     const float sizes[3]={rt6->key_size,rt6->fill_size,rt6->rim_size};
     for(float size:sizes)
       if(!std::isfinite(size)||size<.25f||size>3.f)return -1;
     g->beauty.v11.v10.v9.v8.v7.key_size=rt6->key_size;
     g->beauty.v11.v10.v9.v8.v7.fill_size=rt6->fill_size;
     g->beauty.v11.v10.v9.v8.v7.rim_size=rt6->rim_size;
   }
   if(const auto* rt6v3=rw_raster_beauty_rt6_v3(b)){
     if(rt6v3->studio_rig_mode>1u||!std::isfinite(rt6v3->studio_rig_azimuth_deg)||
        rt6v3->studio_rig_azimuth_deg<0.f||rt6v3->studio_rig_azimuth_deg>360.f)return -1;
     g->beauty.v11.v10.v9.v8.v7.studio_rig_mode=rt6v3->studio_rig_mode;
     g->beauty.v11.v10.v9.v8.v7.studio_rig_azimuth_deg=rt6v3->studio_rig_azimuth_deg;
   }
   if(const auto* detail=rw_raster_beauty_rt6_v4(b)){
     for(unsigned i=0;i<3;++i){const auto& v=detail->lights[i];
       if(!std::isfinite(v.width_scale)||v.width_scale<.25f||v.width_scale>3.f||
          !std::isfinite(v.height_scale)||v.height_scale<.25f||v.height_scale>3.f)return -1;
       for(float c:v.color_linear)if(!std::isfinite(c)||c<0.f||c>1.f)return -1;
       g->beauty.v11.v10.v9.v8.v7.lights[i]=v;
     }
   }
   if(const auto* poses=rw_raster_beauty_rt6_v5(b)){
     for(unsigned i=0;i<3;++i){
       const auto& p=poses->poses[i];
       for(float v:p.offset_r)if(!std::isfinite(v)||v< -3.f||v>3.f)return -1;
       for(float v:p.rotation_deg_xyz)if(!std::isfinite(v)||v< -180.f||v>180.f)return -1;
       g->beauty.v11.v10.v9.v8.v7.poses[i]=p;
     }
   }
   if(const auto* lights=rw_raster_beauty_rt6_v6(b)){
     if(lights->user_light_count>253u||
        (lights->user_light_count&&!lights->user_lights)||lights->v6_reserved!=0u)return -1;
     // Fail closed before any pointer is retained. The GPU worker may access
     // this snapshot later, long after the Rust PreparedScene is released.
     for(uint32_t j=0;j<lights->user_light_count;++j){
       const auto& u=lights->user_lights[j];
       for(float v:u.offset_intensity)if(!std::isfinite(v))return -1;
       for(float v:u.color_width)if(!std::isfinite(v))return -1;
       for(float v:u.height_reserved)if(!std::isfinite(v))return -1;
       for(float v:u.rotation_enabled)if(!std::isfinite(v))return -1;
       if(u.offset_intensity[0]< -3.f||u.offset_intensity[0]>3.f||
          u.offset_intensity[1]< -3.f||u.offset_intensity[1]>3.f||
          u.offset_intensity[2]< -3.f||u.offset_intensity[2]>3.f||
          u.offset_intensity[3]<0.f||u.offset_intensity[3]>8.f||
          u.color_width[3]<.25f||u.color_width[3]>3.f||
          u.height_reserved[0]<.25f||u.height_reserved[0]>3.f||
          u.rotation_enabled[3]!=0.f&&u.rotation_enabled[3]!=1.f)return -1;
       for(unsigned c=0;c<3;++c){
         if(u.color_width[c]<0.f||u.color_width[c]>1.f||
            u.rotation_enabled[c]< -180.f||u.rotation_enabled[c]>180.f)return -1;
       }
       if(u.height_reserved[1]!=0.f||u.height_reserved[2]!=0.f||u.height_reserved[3]!=0.f)return -1;
     }
     if(lights->user_light_count)
       g->user_lights.assign(lights->user_lights,lights->user_lights+lights->user_light_count);
     g->beauty.v11.v10.v9.v8.v7.user_light_count=uint32_t(g->user_lights.size());
     g->beauty.v11.v10.v9.v8.v7.user_lights=nullptr; // patched from owned vector at frame time
   }
   if(const auto* q=rw_raster_beauty_rt6_v7(b)){
     if(!((rw_raster_beauty_rt6_v10(b)&&rw_rt6_quality::valid_v10(q->quality_preset,q->target_spp))||
          (!rw_raster_beauty_rt6_v10(b)&&rw_rt6_quality::valid(q->quality_preset,q->target_spp))))return -1;
     g->beauty.v11.v10.v9.v8.v7.quality_preset=q->quality_preset;
     g->beauty.v11.v10.v9.v8.v7.target_spp=q->target_spp;
   }
   if(const auto* q8=rw_raster_beauty_rt6_v8(b)){
     if(!rw_rt6_quality::valid_depth(q8->max_indirect_depth)||q8->reserved_v8!=0u)return -1;
     g->beauty.v11.v10.v9.v8.max_indirect_depth=q8->max_indirect_depth;
   }
   if(const auto* q9=rw_raster_beauty_rt6_v9(b)){
     if((q9->render_scale_percent!=50u&&q9->render_scale_percent!=75u&&
         q9->render_scale_percent!=100u)||q9->reserved_v9!=0u)return -1;
     g->beauty.v11.v10.v9.render_scale_percent=q9->render_scale_percent;
   }
   if(const auto* q10=rw_raster_beauty_rt6_v10(b)){
     if(q10->reserved_v10!=0u||q10->custom_target_spp!=(q10->v9.v8.v7.quality_preset==5u?
          q10->v9.v8.v7.target_spp:0u))return -1;
     g->beauty.v11.v10.custom_target_spp=q10->custom_target_spp;
   }
   if(const auto* q11=rw_raster_beauty_rt6_v11(b)){
     if(q11->diagnostic_view>rw_rt_modes::kRrLastDebug||q11->reserved_v11!=0u)return -1;
     g->beauty.v11.diagnostic_view=q11->diagnostic_view;
   }
   if(const auto* shading=rw_raster_beauty_rt6_v12(b)){
     if(!std::isfinite(shading->smooth_angle_degrees)||shading->smooth_angle_degrees<1.f||
        shading->smooth_angle_degrees>89.f||(shading->reserved_v12&~rw_final_material::known_flags)!=0u)return -1;
     g->beauty.smooth_angle_degrees=shading->smooth_angle_degrees;
   }
   g->beauty.v11.v10.v9.v8.v7.base.materials=nullptr;
   if(b->material_count)g->materials.assign(b->materials,b->materials+b->material_count);
   const auto* ext=rw_raster_beauty_rt6_v12(b);
   const bool hasEmission=ext&&(ext->reserved_v12&rw_final_material::emission_v1)!=0u;
   const bool hasFinalCoat=ext&&(ext->reserved_v12&rw_final_material::coat_v1)!=0u;
   if(hasFinalCoat&&!rw_rt5::progressive(d.mode))return -1;
   g->final_coat.reserve(g->materials.size());
   g->final_emission.reserve(g->materials.size());
   for(auto& m:g->materials){
     float coat=0.f;
     if(!rw_final_material::extract_coat(m.clearcoat,rw_rt5::progressive(d.mode),hasFinalCoat,coat))return -1;
     g->final_coat.push_back(coat);
     float emission=0.f;
     if(!rw_final_material::extract(m,hasEmission,emission))return -1;
     g->final_emission.push_back(emission); // ordinary raster and unsupported RT routes remain isolated
   }
  }
  if(uv){
   // Reuse the same immutable prior cache. Exact identity is checked
   // by prepare; failed validation never reaches publish or changes epochs.
   try{
    const double smooth=b?double(g->beauty.smooth_angle_degrees):rw_raster_autosmooth::kWorkingSmoothDegrees;
    const auto reserved=frames?rw_authored_frame_cache::reserve(*frames,*uv,d,bytes):bytes;
    g->authored_uv=rw_authored_uv_cache::prepare(*uv,d,input->mesh_uids,smooth,
        reserved,prior?prior->authored_uv:rw_authored_uv_cache::Cache{});
    if(frames)g->authored_frames=rw_authored_frame_cache::prepare(*frames,*uv,d,g->authored_uv,smooth,bytes,
        prior?prior->authored_frames:rw_authored_frame_cache::Cache{});
   }catch(const std::runtime_error& e){
    std::fprintf(stderr,"[ERROR] RW_UV179_INGRESS: %.160s\n",e.what());return -1;
   }
  }
  std::unique_lock<std::mutex> lock(h->mutex);
  if(material_base&&(!h->batching||h->stopping||h->current!=material_base))return -4;
  auto next=h->current?std::make_shared<Snapshot>(*h->current):std::make_shared<Snapshot>();
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
  if(gas){
   if(!h->batching||h->stopping||next->state.scene_revision==UINT64_MAX)return -4;
   // The bank digest pins the document; the draw pin uses the actual native
   // scheduler revision assigned by this very transaction (not document rev).
   auto pinned=d;pinned.scene_revision=next->state.scene_revision+1u;
   auto legacy=regional->base;legacy.size=sizeof(legacy);legacy.abi_version=RW_RASTER_REGIONAL_UNIFORM_ABI_V1;
   void* handle=nullptr;
   const auto rc=rw08_host_capture_gas_workbench_v1(&pinned,&legacy,static_cast<const rw_compiled_material::Request*>(raw),gas->words,gas->count,gas->digest,gas->instances,gas->meshes,&handle);
   if(rc||!handle)return -2;
   g->gas=std::shared_ptr<void>(handle,rw08_host_release_gas_workbench_v1);
   size_t attributes=0;for(uint32_t i=0;i<legacy.instance_count;++i)attributes+=legacy.instances[i].attribute_count;
   g->regional=rw_owned_regional_material::Snapshot::capture(*regional,d,attributes);
  }
#endif
  next->geometry=g;next->transform_instances.reset();next->width=d.width;next->height=d.height;
  next->mode=d.mode;next->effects.mode=d.mode;
  if(h->current&&(h->current->width!=d.width||h->current->height!=d.height))++h->viewport_epoch;
  ++h->scene_epoch;
  next->state.width=d.width;next->state.height=d.height;++next->state.scene_revision;
  next->has_grid=grid!=nullptr;if(grid)next->grid=*grid;
  // A scene update is a transaction until its exact camera arrives. Suspend
  // native scheduling (and invalidate in-flight ACKs), never render a
  // half-updated frame or guess the new projection from a combined VP.
  next->has_camera=false;
  if(rw_gpu_session_suspend_v1(h->scheduler)!=0)return -4;
  const auto sceneRevision=next->state.scene_revision;
  const bool stagedBatch=h->batching;
  const auto diagnosticHost=h->backend;
  h->publish(std::move(next));lock.unlock();
  // CPU storage receipt only, may be part of a still-open Host batch.
  rw_gpu_runtime_log::write("dcomp","[INFO] RW_MAT196_PAYLOAD_STAGED; host=%llu scene=%llu meshCopied=%llu meshReused=%llu imageCopied=%llu imageReused=%llu batch=%u\n",
      (unsigned long long)diagnosticHost,(unsigned long long)sceneRevision,(unsigned long long)meshBytes.copied,(unsigned long long)meshBytes.reused,
      (unsigned long long)imageBytes.copied,(unsigned long long)imageBytes.reused,unsigned(stagedBatch));
  if(material_base)rw_gpu_runtime_log::write("dcomp","[INFO] RW_PERF_MATERIAL_ONLY; scene=%llu owners=%u meshes=%u geometry_ingress_bytes=0 retained_packet=%u\n",(unsigned long long)sceneRevision,d.instance_count,d.mesh_count,unsigned(retain_compiled));
  return 0;
 }catch(...){return -2;}
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_scene_v1(uint64_t id,const RwGpuDcompSceneV1* input) noexcept {
 return set_scene_impl(id,input,0);
}
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_scene_gas_workbench_v1(uint64_t id,const RwGpuDcompSceneV1* input,const uint32_t* words,size_t count,const uint8_t* digest,const char* const* instances,const char* const* meshes) noexcept {
 const GasIngress gas{words,count,digest,instances,meshes};return set_scene_impl(id,input,0,false,&gas);
}
#endif
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_materials_v1(uint64_t id,uint64_t expected,const RwGpuDcompSceneV1* input,uint32_t retain_compiled) noexcept {
 if(!expected||retain_compiled>1u)return -1;
 return set_scene_impl(id,input,expected,retain_compiled!=0u);
}
// Private additive update. The caller must hold a begin/commit transaction and
// identify the exact accepted native scene generation and ordered owner rows.
// A new snapshot shares every mesh, frame, material and image with its base.
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_scene_revision_v1(uint64_t id,uint64_t* out) noexcept {
 auto h=find(id);if(!h||!out)return -1;
 std::lock_guard<std::mutex> lock(h->mutex);
 if(!h->current||!h->current->geometry)return -4;
 *out=h->current->state.scene_revision;return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_transforms_v1(uint64_t id,uint64_t expected,
 uint32_t count,const uint64_t* uids,const float* matrices,uint64_t* out) noexcept {
 if(!out)return -1;
 auto h=find(id);if(!h)return -3;
 try{
  std::lock_guard<std::mutex> lock(h->mutex);
  if(!h->batching||h->stopping||!h->current||!h->current->geometry||!h->current->has_camera||
     h->current->state.scene_revision!=expected||expected==UINT64_MAX)return -4;
  const auto& geo=*h->current->geometry;
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
  // A GAS pin binds exact transforms; only a full scene transaction may replace it.
  if(geo.gas)return -4;
#endif
  if(h->current->mode!=RW_RASTER_MODE_BEAUTY&&!rw_rt5::progressive(h->current->mode))return -1;
  auto rows=rw_scene_transform_update::prepare(expected,h->current->state.scene_revision,geo.instances,geo.uids,count,uids,matrices);
  if(!rows)return -1;
  auto next=std::make_shared<Snapshot>(*h->current);
  next->transform_instances=std::move(rows);
  ++next->state.scene_revision;++h->scene_epoch;
  *out=next->state.scene_revision;
  h->publish(std::move(next));return 0;
 }catch(...){return -2;}
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_camera_v1(uint64_t id,
 const RwGpuDcompCameraV1* c) noexcept {
 if(!c||c->size!=sizeof(*c)||c->abi_version!=RW_GPU_DCOMP_SESSION_ABI_V1||
   (c->flags&~RW_GPU_DCOMP_CAMERA_CUT)||c->reserved||
   !finite(c->view,16)||!finite(c->projection,16)||
   !finite(c->draw_view_projection,16)||!finite(c->position_xyz,3))return -1;
 float product[16]{};
 rw_raster_math::mul_column(c->projection,c->view,product);
 if(!rw_raster_nvidia::nearly_equal(product,c->draw_view_projection))return -1;
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 if(!h->current||!h->current->geometry)return -4;
 auto next=std::make_shared<Snapshot>(*h->current);
 if(next->has_camera &&
    ((next->camera.projection[15]>.5f)!=(c->projection[15]>.5f)))++h->projection_epoch;
 next->camera=*c;next->has_camera=true;++next->state.camera_revision;
 publish(*h,std::move(next));return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_effects_v1(uint64_t id,
 const RwGpuDcompEffectsV1* f) noexcept {
 if(!f||f->size!=sizeof(*f)||f->abi_version!=RW_GPU_DCOMP_SESSION_ABI_V1||
    !rw_rt5::valid_mode(f->mode)||
   !finite(&f->ao_strength,3)||!std::isfinite(f->shadow_strength)||
   !std::isfinite(f->reflection_strength)||!std::isfinite(f->reflection_max_distance)||
   !std::isfinite(f->reflection_max_roughness))return -1;
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 if(h->gpu_reopen_required||!h->current||!h->current->geometry)return -4;
#ifdef RW_GPU_GAS_CANDIDATE_BUILD
 if(h->current->geometry->gas){if(f->flags||(f->mode!=RW_RASTER_MODE_BEAUTY&&!rw_rt5::progressive(f->mode))||(f->reflections_enabled&&f->mode!=RW_RASTER_MODE_BEAUTY))return -4;}
 else
#endif
 if(h->current->geometry->regional&&!rw_owned_regional_material::effects_supported(f->mode,f->flags,f->reflections_enabled))return -4;
 // RT5-B: initialize before committing the semantic mode. During normal
 // editor updates the GPU scheduler is suspended by begin_update/commit_update.
 // If vendor initialization fails, the old Raster snapshot remains authoritative.
 if(rw_rt5::progressive(f->mode) && !rw_final_job::active(h->final_job.state) &&
    rw08_host_set_rt_progressive_v1(h->backend,1u)!=0)return -18;
 auto next=std::make_shared<Snapshot>(*h->current);
 if(rw_rt5::progressive(f->mode)&&!rw_rt5::progressive(h->current->mode)){
  h->last_frame_failed=false;h->last_frame_error[0]='\0';
  h->last_presented_mode=~uint32_t(0);h->rt6_evidence={};h->rt6_source_state={};
 }
 next->effects=*f;next->mode=f->mode;++next->state.settings_revision;
 publish(*h,std::move(next));return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_environment_v1(uint64_t id,
 const wchar_t* path,float degrees) noexcept {
 if(!std::isfinite(degrees)||degrees<0.f||degrees>360.f)return -1;
 size_t len=0;
 if(path){while(path[len]&&len<1024)++len;if(len==1024)return -1;}
 auto h=find(id);if(!h)return -3;
 try{
  std::wstring owned=path?std::wstring(path,len):std::wstring();
  std::lock_guard<std::mutex> lock(h->mutex);
  if(!h->current||!h->current->geometry)return -4;
  auto next=std::make_shared<Snapshot>(*h->current);
  if(next->environment_asset==owned&&next->environment_rotation_deg==degrees)return 0;
  next->environment_asset=std::move(owned);
  next->environment_rotation_deg=degrees;++next->environment_revision;
  ++next->state.appearance_revision;
  publish(*h,std::move(next));return 0;
 }catch(...){return -2;}
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_overlay_v1(uint64_t id,
 const void* data) noexcept {
 const auto* o=static_cast<const RwRasterOverlayRequestV1*>(data);
 if(o&&(o->size!=sizeof(*o)||o->abi_version!=RW_RASTER_OVERLAY_ABI_V1||
  o->stroke_count>100000||(o->stroke_count&&!o->strokes)))return -1;
 auto h=find(id);if(!h)return -3;
 try{
  std::vector<RwRasterOverlayStrokeV1> strokes;
  if(o&&o->stroke_count)strokes.assign(o->strokes,o->strokes+o->stroke_count);
  std::lock_guard<std::mutex> lock(h->mutex);
  if(!h->current||!h->current->geometry)return -4;
  auto next=std::make_shared<Snapshot>(*h->current);
  next->strokes=std::move(strokes);if(o)next->overlay=*o;
  next->overlay.strokes=nullptr;++next->state.overlay_revision;
  publish(*h,std::move(next));return 0;
 }catch(...){return -2;}
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_wait_visual_ready_v1(uint64_t id,
 uint32_t timeout_ms) noexcept {
 if(timeout_ms>10000)return -1;
 auto h=find(id);if(!h)return -3;
 std::unique_lock<std::mutex> lock(h->mutex);
 if(!h->visual_cv.wait_for(lock,std::chrono::milliseconds(timeout_ms),
    [&]{return h->visual_ready||h->stopping;}))return 0;
 return h->visual_ready&&!h->stopping?1:-4;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_bind_visual_v1(uint64_t id,
 void* visual) noexcept {
 if(!visual)return -1;
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 if(!h->visual_ready||h->visual_bound||h->stopping)return -4;
 if(rw08_host_bind_v1(h->backend,visual)!=0)return -5;
 h->visual_bound=true;h->borrowed_visual=visual;h->visual_committed=false;
 return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_confirm_visual_committed_v1(uint64_t id) noexcept {
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 if(!h->visual_bound||h->stopping)return -4;
 h->visual_committed=true;h->visual_cv.notify_all();return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_unbind_visual_v1(uint64_t id,
 void* visual) noexcept {
 auto h=find(id);if(!h||!visual)return -1;
 std::lock_guard<std::mutex> lock(h->mutex);
 if(!h->visual_bound||h->borrowed_visual!=visual)return -4;
 if(rw08_host_unbind_v1(h->backend,visual)!=0)return -5;
 h->visual_bound=false;h->borrowed_visual=nullptr;h->visual_committed=false;
 h->visual_cv.notify_all();return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_set_target_fps_v1(uint64_t id,uint32_t fps) noexcept{
 auto h=find(id);return h?rw_gpu_session_set_target_fps_v1(h->scheduler,fps):-3;}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_benchmark_v1(uint64_t id,uint32_t ms) noexcept{
 auto h=find(id);return h?rw_gpu_session_benchmark_v1(h->scheduler,ms):-3;}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_stats_v1(uint64_t id,RwGpuDcompStatsV1* out) noexcept{
 if(!out||out->size!=sizeof(*out)||out->abi_version!=RW_GPU_DCOMP_SESSION_ABI_V1)return -1;
 auto h=find(id);if(!h)return -3;
 RwGpuSessionStatsV1 s{};s.size=sizeof(s);s.abi_version=RW_GPU_SESSION_ABI_V1;
 if(rw_gpu_session_stats_v1(h->scheduler,&s)!=0)return -4;
 std::lock_guard<std::mutex> lock(h->mutex);
 out->scheduler=s;out->presented_frames=h->present_count;
 out->nvidia_dlaa_frames=h->dlaa_count;out->nvidia_sr_frames=h->sr_count;
 out->visual_ready=h->visual_ready;out->visual_bound=h->visual_bound;
 out->visual_committed=h->visual_committed;out->last_nvidia_dlaa=h->last_dlaa;
 out->last_nvidia_sr=h->last_sr;return 0;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_close_v1(uint64_t id) noexcept{
 auto h=find(id);if(!h)return -3;
 {std::lock_guard<std::mutex> lock(h->mutex);
  if(h->visual_bound)return -5;
  h->stopping=true;h->final_job.cancel=true;h->visual_cv.notify_all();}
 if(rw_gpu_session_close_v1(h->scheduler)!=0)return -4;
 if(rw08_host_close_v1(h->backend)!=0)return -6;
 {std::lock_guard<std::mutex> lock(registry_lock);registry.erase(id);}
 return 0;
}

RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_request_viewer_sdr_v1(uint64_t id) noexcept {
 auto h=find(id);if(!h)return -3;
 {
  std::lock_guard<std::mutex> lock(h->mutex);
  if(h->gpu_reopen_required||h->stopping||h->batching||rw_final_job::active(h->final_job.state)||!h->visual_committed||!h->current||
     h->last_presented_mode!=h->current->mode)return -4;
  if(rw08_host_viewer_capture_request_v1(h->backend)!=0)return -5;
 }
 // One explicit frame even when Progressive has already reached target SPP.
 return rw_gpu_session_request_frame_v1(h->scheduler)==0?0:-6;
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_viewer_capture_error_v1(
 uint64_t id,char* output,uint32_t capacity) noexcept {
 auto h=find(id);if(!h)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 return rw08_host_viewer_capture_error_v1(h->backend,output,capacity);
}
RW_GPU_DCOMP_API int32_t rw_gpu_dcomp_session_read_viewer_sdr_v1(uint64_t id,
 RwViewerSdrCaptureV1* info,uint8_t* rgba,uint64_t capacity) noexcept {
 auto h=find(id);if(!h||!info)return -3;
 std::lock_guard<std::mutex> lock(h->mutex);
 return rw08_host_viewer_capture_read_v1(h->backend,info,rgba,capacity);
}
