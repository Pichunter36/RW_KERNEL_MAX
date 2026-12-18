#define RW_GPU_WIN32_SESSION_BUILD
#include "rw_gpu_win32_session_v1.h"
#include "../../presentation/win32_dxgi/rw_present_frame_v1.h"
#include "../../backends/d3d12_raster/rw_raster_backend_abi.h"
#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstring>
#include <deque>
#include <memory>
#include <mutex>
#include <unordered_map>
#include <vector>
#include <utility>

// All raster + presentation calls are performed on RW_GPU_SESSION's OWN WORKER.
// The host publishes COPY-OWNED immutable snapshots; it never drives a frame.
namespace {
using Clock=std::chrono::steady_clock;
struct Mesh {std::vector<float> positions;std::vector<uint32_t> indices;};
struct Geometry {
 std::vector<Mesh> meshes;
 std::vector<RwRasterInstanceV1> instances;
 std::vector<RwRasterBeautyMaterialV1> materials;
 RwRasterBeautyRequestV1 beauty{};
};
struct Snapshot {
 std::shared_ptr<const Geometry> geometry;
 uint32_t width=0,height=0,mode=RW_RASTER_MODE_SOLID;
 float vp[16]{};
 float camera_xyz[3]{};
 bool grid_enabled=false;
 RwRasterGridRequestV1 grid{};
 std::vector<RwRasterOverlayStrokeV1> strokes;
 RwRasterOverlayRequestV1 overlay{};
 RwGpuWin32EffectsV1 effects{};
 RwGpuSessionStateV1 state{};
 Snapshot(){state.size=sizeof(state);state.abi_version=RW_GPU_SESSION_ABI_V1;
  effects.size=sizeof(effects);effects.abi_version=RW_GPU_WIN32_SESSION_ABI_V1;}
};
struct Host {
 std::mutex mutex;
 uint64_t hwnd=0,raster=0,presenter=0,scheduler=0;
 RwRasterFrameLeaseV1 lease{};
 bool lease_live=false;
 std::shared_ptr<const Snapshot> snapshot;
 std::deque<std::shared_ptr<const Snapshot>> recent;
 double last_present_ms=0.;
 uint64_t last_presented_frame=0,last_presented_revision=0;
 void release_lease() noexcept {
  if(lease_live){(void)rw_gpu_raster_release_frame_v1(raster,lease.lease_id);
   lease_live=false;lease={};}
 }
 void publish(std::shared_ptr<Snapshot> next){
  snapshot=next;recent.push_back(std::move(next));
  while(recent.size()>4)recent.pop_front();
 }
};
std::mutex registry_mutex;
std::unordered_map<uint64_t,std::shared_ptr<Host>> registry;
std::atomic<uint64_t> next_id{1};
std::shared_ptr<Host> find(uint64_t id){std::lock_guard<std::mutex> lock(registry_mutex);
 auto it=registry.find(id);return it==registry.end()?nullptr:it->second;}
bool finite_array(const float* f,size_t count){if(!f)return false;
 for(size_t i=0;i<count;++i)if(!std::isfinite(f[i]))return false;
 return true;}
int32_t callback_render(void* user,const RwGpuFrameRequestV1* request,
 RwGpuFrameReceiptV1* receipt){
 auto& h=*static_cast<Host*>(user);
 std::shared_ptr<const Snapshot> s;
 {std::lock_guard<std::mutex> lock(h.mutex);
  for(auto it=h.recent.rbegin();it!=h.recent.rend();++it){
   if(std::memcmp(&(*it)->state,&request->state,sizeof(request->state))==0){s=*it;break;}}
 }
 if(!s||!s->geometry)return -10; // no stale scene substituted
 const auto& g=*s->geometry;
 std::vector<RwRasterMeshV1> meshes;meshes.reserve(g.meshes.size());
 for(const auto& mesh:g.meshes)meshes.push_back({mesh.positions.data(),
    static_cast<uint32_t>(mesh.positions.size()/3),mesh.indices.data(),
    static_cast<uint32_t>(mesh.indices.size())});
 RwRasterDrawRequestV1 draw{};
 draw.size=sizeof(draw);draw.abi_version=RW_RASTER_ABI_V1;
 draw.width=s->width;draw.height=s->height;draw.mode=s->mode;
 draw.mesh_count=static_cast<uint32_t>(meshes.size());
 draw.meshes=meshes.empty()?nullptr:meshes.data();
 draw.instance_count=static_cast<uint32_t>(g.instances.size());
 draw.instances=g.instances.empty()?nullptr:g.instances.data();
 std::memcpy(draw.view_projection_column_major,s->vp,sizeof(s->vp));
 draw.scene_revision=s->state.scene_revision;
 RwRasterBeautyRequestV1 beauty=g.beauty;
 std::memcpy(beauty.camera_position_xyz,s->camera_xyz,sizeof(s->camera_xyz));
 beauty.materials=g.materials.empty()?nullptr:g.materials.data();
 beauty.material_count=static_cast<uint32_t>(g.materials.size());
 RwRasterDrawInfoV1 drawn{};drawn.size=sizeof(drawn);
 h.release_lease();
 if(rw_gpu_raster_set_effects_v1(h.raster,draw.mode,s->effects.flags,
       s->effects.ao_strength,s->effects.ao_radius_px,
       s->effects.contact_strength)!=0)return -11;
 int32_t rc=draw.mode==RW_RASTER_MODE_BEAUTY
    ?rw_gpu_raster_draw_beauty_v1(h.raster,&draw,&beauty,&drawn)
    :rw_gpu_raster_draw_v1(h.raster,&draw,&drawn);
 if(rc!=0)return -12;
 if(s->grid_enabled){auto grid=s->grid;
  std::memcpy(grid.view_projection_column_major,s->vp,sizeof(s->vp));
  if(rw_gpu_raster_grid_v1(h.raster,&grid)!=0)return -13;}
 if(!s->strokes.empty()){
  auto overlay=s->overlay;
  overlay.stroke_count=static_cast<uint32_t>(s->strokes.size());
  overlay.strokes=s->strokes.data();
  overlay.scene_revision=draw.scene_revision;
  overlay.overlay_revision=s->state.overlay_revision;
  std::memcpy(overlay.view_projection_column_major,s->vp,sizeof(s->vp));
  if(rw_gpu_raster_overlay_v1(h.raster,&overlay)!=0)return -14;
 }
 h.lease.size=sizeof(h.lease);
 if(rw_gpu_raster_export_frame_v1(h.raster,&h.lease)!=0)return -15;
 h.lease_live=true;
 receipt->size=sizeof(*receipt);receipt->abi_version=RW_GPU_SESSION_ABI_V1;
 receipt->frame_sequence=request->frame_sequence;
 receipt->gpu_ms=-1.;receipt->present_ms=-1.; // no hardware GPU metric in this Win32 adapter
 return 0;
}
int32_t callback_present(void* user,const RwGpuFrameReceiptV1*){
 auto& h=*static_cast<Host*>(user);
 if(!h.lease_live)return -20;
 if(!h.presenter){
  if(rw_present_win32_open_v1(h.hwnd,h.lease.width,h.lease.height,
       h.lease.adapter_luid,&h.presenter)!=0){h.release_lease();return -21;}
 }
 RwPresentGpuFrameV1 frame{};
 frame.size=sizeof(frame);frame.abi_version=RW_PRESENT_FRAME_ABI_V1;
 frame.width=h.lease.width;frame.height=h.lease.height;
 frame.format=h.lease.dxgi_format;frame.texture_handle=h.lease.texture_handle;
 frame.fence_handle=h.lease.fence_handle;frame.completed_fence=h.lease.completed_fence;
 frame.frame_sequence=h.lease.frame_sequence;frame.scene_revision=h.lease.scene_revision;
 frame.adapter_luid=h.lease.adapter_luid;
 RwPresentResultV1 result{};result.size=sizeof(result);
 const auto started=Clock::now();
 const int32_t rc=rw_present_win32_frame_v1(h.presenter,&frame,&result);
 const double ms=std::chrono::duration<double,std::milli>(Clock::now()-started).count();
 // Shared GPU resources cannot be released until the synchronous presenter returns.
 h.release_lease();
 if(rc!=0||result.presented_frame!=frame.frame_sequence)return -22;
 {std::lock_guard<std::mutex> lock(h.mutex);
  h.last_present_ms=ms;h.last_presented_frame=frame.frame_sequence;
  h.last_presented_revision=frame.scene_revision;}
 return 0;
}
void callback_settle(void*,const RwGpuFrameReceiptV1*,uint32_t){}
// S2 Win32 scope is non-temporal hardware render/present. NVIDIA Streamline's
// DComp proxy and camera/velocity staging remain in the proven MAX path until S3.
// Never report a real NVIDIA receipt from a provider lacking that staging.
void update(Host& host,std::shared_ptr<Snapshot> next){
 host.publish(next);
 (void)rw_gpu_session_update_v1(host.scheduler,&next->state);
}
} // namespace
RW_GPU_WIN32_API uint32_t rw_gpu_win32_session_abi_v1() noexcept {
 return RW_GPU_WIN32_SESSION_ABI_V1;
}
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_open_v1(uint64_t window,
 const wchar_t* shader_dir,uint64_t* out) noexcept {
 if(!window||!shader_dir||!*shader_dir||!out)return -1;
 try{
  auto host=std::make_shared<Host>();host->hwnd=window;
  RwRasterSessionInfoV1 opened{};opened.size=sizeof(opened);
  if(rw_gpu_raster_open_v1(shader_dir,&opened)!=0||!opened.session)return -2;
  host->raster=opened.session;
  RwGpuSessionCallbacksV1 cb{sizeof(cb),RW_GPU_SESSION_ABI_V1,
     host.get(),callback_render,callback_present,callback_settle};
  if(rw_gpu_session_open_v1(&cb,&host->scheduler)!=0){
   rw_gpu_raster_close_v1(host->raster);return -3;}
  const auto id=next_id.fetch_add(1);
  {std::lock_guard<std::mutex> lock(registry_mutex);registry.emplace(id,host);}
  *out=id;return 0;
 }catch(...){return -4;}
}
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_set_scene_v1(uint64_t id,
 const RwGpuWin32SceneV1* scene) noexcept {
 if(!scene||scene->size!=sizeof(*scene)||scene->abi_version!=RW_GPU_WIN32_SESSION_ABI_V1||
    !scene->draw)return -1;
 const auto& d=*static_cast<const RwRasterDrawRequestV1*>(scene->draw);
 if(d.size!=sizeof(d)||d.abi_version!=RW_RASTER_ABI_V1||
    d.width<16||d.height<16||d.width>8192||d.height>8192||
    uint64_t(d.width)*d.height>16777216||d.mesh_count>4096||
    d.instance_count>100000||
    (d.mesh_count&&!d.meshes)||(d.instance_count&&!d.instances)||
    !finite_array(d.view_projection_column_major,16))return -1;
 if(d.mode<1||d.mode>RW_RASTER_MODE_BEAUTY)return -1;
 const auto* beauty=static_cast<const RwRasterBeautyRequestV1*>(scene->beauty);
 const auto* grid=static_cast<const RwRasterGridRequestV1*>(scene->grid);
 if(d.mode==RW_RASTER_MODE_BEAUTY &&
   (!beauty||beauty->size!=sizeof(RwRasterBeautyRequestV1)||
    beauty->abi_version!=RW_RASTER_BEAUTY_ABI_V1||
    beauty->material_count!=d.instance_count||
    (d.instance_count&&!beauty->materials)))return -1;
 if(grid && (grid->size!=sizeof(RwRasterGridRequestV1)||
  grid->abi_version!=RW_RASTER_GRID_ABI_V1))return -1;
 auto host=find(id);if(!host)return -3;
 try{
  auto geometry=std::make_shared<Geometry>();
  geometry->meshes.reserve(d.mesh_count);
  size_t bytes=0;
  for(uint32_t i=0;i<d.mesh_count;++i){
   const auto& m=d.meshes[i];
   if(m.vertex_count>5000000||m.index_count>15000000||
      (m.vertex_count&&!m.positions_xyz)||(m.index_count&&!m.indices)||
      m.index_count%3!=0)return -1;
   bytes+=size_t(m.vertex_count)*3*sizeof(float)+size_t(m.index_count)*sizeof(uint32_t);
   if(bytes>256*1024*1024)return -1;
   if(!finite_array(m.positions_xyz,size_t(m.vertex_count)*3))return -1;
   for(uint32_t j=0;j<m.index_count;++j)if(m.indices[j]>=m.vertex_count)return -1;
   Mesh owned;
   if(m.vertex_count)owned.positions.assign(m.positions_xyz,m.positions_xyz+size_t(m.vertex_count)*3);
   if(m.index_count)owned.indices.assign(m.indices,m.indices+m.index_count);
   geometry->meshes.push_back(std::move(owned));
  }
  if(d.instance_count){
   geometry->instances.assign(d.instances,d.instances+d.instance_count);
   for(const auto& inst:geometry->instances){
    if(inst.mesh_index>=d.mesh_count||!finite_array(inst.model_column_major,16)||
       !finite_array(inst.base_rgba,4))return -1;
   }
  }
  if(beauty){
   geometry->beauty=*beauty;
   if(beauty->material_count)geometry->materials.assign(
     beauty->materials,beauty->materials+beauty->material_count);
   geometry->beauty.materials=nullptr;
  }
  std::lock_guard<std::mutex> lock(host->mutex);
  auto next=host->snapshot?std::make_shared<Snapshot>(*host->snapshot):std::make_shared<Snapshot>();
  next->geometry=std::move(geometry);next->width=d.width;next->height=d.height;
  next->mode=d.mode;std::memcpy(next->vp,d.view_projection_column_major,sizeof(next->vp));
  if(beauty)std::memcpy(next->camera_xyz,beauty->camera_position_xyz,sizeof(next->camera_xyz));
  next->state.width=d.width;next->state.height=d.height;
  ++next->state.scene_revision;++next->state.camera_revision;
  next->grid_enabled=scene->grid!=nullptr;
  if(grid)next->grid=*grid;
  update(*host,std::move(next));return 0;
 }catch(...){return -2;}
}
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_set_camera_v1(uint64_t id,
 const float matrix[16],const float camera_xyz[3]) noexcept {
 if(!finite_array(matrix,16)||!finite_array(camera_xyz,3))return -1;
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->mutex);
 if(!host->snapshot||!host->snapshot->geometry)return -4;
 auto next=std::make_shared<Snapshot>(*host->snapshot);
 std::memcpy(next->vp,matrix,sizeof(next->vp));
 std::memcpy(next->camera_xyz,camera_xyz,sizeof(next->camera_xyz));
 ++next->state.camera_revision;
 update(*host,std::move(next));return 0;
}
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_set_effects_v1(uint64_t id,
 const RwGpuWin32EffectsV1* effects) noexcept {
 if(!effects||effects->size!=sizeof(*effects)||effects->abi_version!=RW_GPU_WIN32_SESSION_ABI_V1||
    effects->mode<1||effects->mode>RW_RASTER_MODE_BEAUTY||
    (effects->flags&(RW_RASTER_EFFECT_NVIDIA_DLAA|RW_RASTER_EFFECT_NVIDIA_DLSS_SR))||
    !std::isfinite(effects->ao_strength)||!std::isfinite(effects->ao_radius_px)||
    !std::isfinite(effects->contact_strength))return -1;
 auto host=find(id);if(!host)return -3;
 std::lock_guard<std::mutex> lock(host->mutex);
 if(!host->snapshot||!host->snapshot->geometry)return -4;
 if(effects->mode==RW_RASTER_MODE_BEAUTY &&
    host->snapshot->geometry->beauty.size!=sizeof(RwRasterBeautyRequestV1))return -1;
 auto next=std::make_shared<Snapshot>(*host->snapshot);
 next->effects=*effects;next->mode=effects->mode;++next->state.settings_revision;
 update(*host,std::move(next));return 0;
}
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_set_overlay_v1(uint64_t id,
 const void* overlay_data) noexcept {
 const auto* overlay=static_cast<const RwRasterOverlayRequestV1*>(overlay_data);
 if(overlay && (overlay->size!=sizeof(*overlay)||
   overlay->abi_version!=RW_RASTER_OVERLAY_ABI_V1||overlay->stroke_count>100000||
   (overlay->stroke_count&&!overlay->strokes)))return -1;
 auto host=find(id);if(!host)return -3;
 try{
  std::vector<RwRasterOverlayStrokeV1> strokes;
  if(overlay&&overlay->stroke_count)strokes.assign(overlay->strokes,
     overlay->strokes+overlay->stroke_count);
  std::lock_guard<std::mutex> lock(host->mutex);
  if(!host->snapshot||!host->snapshot->geometry)return -4;
  auto next=std::make_shared<Snapshot>(*host->snapshot);
  next->strokes=std::move(strokes);
  if(overlay)next->overlay=*overlay;
  next->overlay.strokes=nullptr;
  ++next->state.overlay_revision;
  update(*host,std::move(next));return 0;
 }catch(...){return -2;}
}
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_set_target_fps_v1(uint64_t id,uint32_t fps) noexcept {
 auto host=find(id);return host?rw_gpu_session_set_target_fps_v1(host->scheduler,fps):-3;
}
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_benchmark_v1(uint64_t id,uint32_t ms) noexcept {
 auto host=find(id);return host?rw_gpu_session_benchmark_v1(host->scheduler,ms):-3;
}
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_stats_v1(uint64_t id,
 RwGpuWin32StatsV1* out) noexcept {
 if(!out||out->size!=sizeof(*out)||out->abi_version!=RW_GPU_WIN32_SESSION_ABI_V1)return -1;
 auto host=find(id);if(!host)return -3;
 RwGpuSessionStatsV1 s{};s.size=sizeof(s);s.abi_version=RW_GPU_SESSION_ABI_V1;
 if(rw_gpu_session_stats_v1(host->scheduler,&s)!=0)return -4;
 std::lock_guard<std::mutex> lock(host->mutex);
 out->scheduler=s;out->last_present_cpu_ms=host->last_present_ms;
 out->last_presented_raster_frame=host->last_presented_frame;
 out->last_presented_scene_revision=host->last_presented_revision;
 out->provider_failures=s.failure_count;return 0;
}
RW_GPU_WIN32_API int32_t rw_gpu_win32_session_close_v1(uint64_t id) noexcept {
 auto host=find(id);if(!host)return -3;
 // Closing the scheduler joins the worker BEFORE disposing of its GPU handles.
 if(rw_gpu_session_close_v1(host->scheduler)!=0)return -4;
 host->release_lease();
 int32_t rc=0;
 if(host->presenter && rw_present_win32_close_v1(host->presenter)!=0)rc=-5;
 if(host->raster && rw_gpu_raster_close_v1(host->raster)!=0)rc=-6;
 {std::lock_guard<std::mutex> lock(registry_mutex);registry.erase(id);}
 return rc;
}
