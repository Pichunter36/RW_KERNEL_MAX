// Portable contract regression: real S2 adapter + scheduler; fake GPU/presenter.
// It tests independent state flow and ownership, NOT Windows D3D12 execution.
#include "../../engine/rw_kernel_gpu/runtime/win32/rw_gpu_win32_session_v1.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_raster_backend_abi.h"
#include "../../engine/rw_kernel_gpu/presentation/win32_dxgi/rw_present_frame_v1.h"
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <stdexcept>
#include <thread>
using namespace std::chrono_literals;
static std::atomic<int> draws{0},presented{0},released{0},closed{0},bad_geometry{0};
static std::atomic<uint64_t> seq{1};
#define MOCK_EXPORT extern "C"
MOCK_EXPORT int32_t rw_gpu_raster_open_v1(const wchar_t*,RwRasterSessionInfoV1* o) noexcept{
 o->session=10;return 0;}
MOCK_EXPORT int32_t rw_gpu_raster_close_v1(uint64_t) noexcept{++closed;return 0;}
MOCK_EXPORT int32_t rw_gpu_raster_set_effects_v1(uint64_t,uint32_t,uint32_t,float,float,float) noexcept{return 0;}
MOCK_EXPORT int32_t rw_gpu_raster_draw_v1(uint64_t,const RwRasterDrawRequestV1* d,RwRasterDrawInfoV1* info) noexcept{
 ++draws;
 if(d->mesh_count!=1||d->meshes[0].vertex_count!=3||
    d->meshes[0].positions_xyz[0]!=9.f||d->instances[0].mesh_index!=0)++bad_geometry;
 info->completed_fence=seq.fetch_add(1);return 0;
}
MOCK_EXPORT int32_t rw_gpu_raster_draw_beauty_v1(uint64_t,const RwRasterDrawRequestV1* d,
 const RwRasterBeautyRequestV1*,RwRasterDrawInfoV1* info) noexcept{
 return rw_gpu_raster_draw_v1(10,d,info);
}
MOCK_EXPORT int32_t rw_gpu_raster_grid_v1(uint64_t,const RwRasterGridRequestV1*) noexcept{return 0;}
MOCK_EXPORT int32_t rw_gpu_raster_overlay_v1(uint64_t,const RwRasterOverlayRequestV1*) noexcept{return 0;}
MOCK_EXPORT int32_t rw_gpu_raster_export_frame_v1(uint64_t,RwRasterFrameLeaseV1* l) noexcept{
 l->width=640;l->height=360;l->dxgi_format=28;l->lease_id=seq.fetch_add(1);
 l->frame_sequence=l->lease_id;l->completed_fence=l->lease_id;
 l->texture_handle=1;l->fence_handle=2;l->adapter_luid=42;l->scene_revision=1;return 0;
}
MOCK_EXPORT int32_t rw_gpu_raster_release_frame_v1(uint64_t,uint64_t) noexcept{++released;return 0;}
MOCK_EXPORT int32_t rw_present_win32_open_v1(uint64_t,uint32_t,uint32_t,int64_t,uint64_t* id) noexcept{
 *id=20;return 0;}
MOCK_EXPORT int32_t rw_present_win32_frame_v1(uint64_t,const RwPresentGpuFrameV1* f,
 RwPresentResultV1* r) noexcept{
 ++presented;r->presented_frame=f->frame_sequence;std::this_thread::sleep_for(1ms);return 0;
}
MOCK_EXPORT int32_t rw_present_win32_close_v1(uint64_t) noexcept{++closed;return 0;}
static void check(bool ok,const char* msg){if(!ok)throw std::runtime_error(msg);}
template<class Fn>static bool until(Fn fn,int timeout=2500){
 auto end=std::chrono::steady_clock::now()+std::chrono::milliseconds(timeout);
 while(std::chrono::steady_clock::now()<end){if(fn())return true;std::this_thread::sleep_for(2ms);}
 return fn();
}
int main(){try{
 uint64_t id=0;check(rw_gpu_win32_session_abi_v1()==RW_GPU_WIN32_SESSION_ABI_V1,"ABI");
 check(rw_gpu_win32_session_open_v1(1234,L"mock-shaders",&id)==0&&id,"OPEN");
 float v[]={9,0,0,1,0,0,0,1,0};const uint32_t indices[]={0,1,2};
 RwRasterMeshV1 mesh{v,3,indices,3};
 RwRasterInstanceV1 inst{};inst.mesh_index=0;
 for(int n=0;n<4;++n)inst.model_column_major[n*5]=1;
 RwRasterDrawRequestV1 draw{};draw.size=sizeof(draw);draw.abi_version=RW_RASTER_ABI_V1;
 draw.width=640;draw.height=360;draw.mesh_count=1;draw.meshes=&mesh;
 draw.instance_count=1;draw.instances=&inst;draw.mode=RW_RASTER_MODE_SOLID;
 for(int n=0;n<4;++n)draw.view_projection_column_major[n*5]=1;
 RwGpuWin32SceneV1 scene{sizeof(scene),RW_GPU_WIN32_SESSION_ABI_V1,&draw,nullptr,nullptr};
 check(rw_gpu_win32_session_set_scene_v1(id,&scene)==0,"SET_SCENE");
 v[0]=999; // caller buffer is borrowed; independent runtime must have its own copy
 RwGpuWin32StatsV1 stats{};
 auto get=[&]{stats={};stats.size=sizeof(stats);stats.abi_version=RW_GPU_WIN32_SESSION_ABI_V1;
 return rw_gpu_win32_session_stats_v1(id,&stats)==0;};
 check(until([&]{return get()&&stats.scheduler.accepted_frames>=1;}),"FIRST_FRAME");
 check(bad_geometry==0,"SCENE_NOT_DEEP_COPIED");
 const auto old=draws.load();std::this_thread::sleep_for(20ms);
 check(draws==old,"IDLE_RENDER_LOOP");
 float moved[16]{};for(int n=0;n<4;++n)moved[n*5]=1;moved[12]=0.1f;
 const float eye[]={0,0,6};
 check(rw_gpu_win32_session_set_camera_v1(id,moved,eye)==0,"SET_CAMERA");
 check(until([&]{return get()&&stats.scheduler.accepted_frames>=2;}),"CAMERA_FRAME");
 RwRasterOverlayStrokeV1 stroke{};stroke.kind=RW_OVERLAY_KIND_GUIDE;
 RwRasterOverlayRequestV1 overlay{};overlay.size=sizeof(overlay);
 overlay.abi_version=RW_RASTER_OVERLAY_ABI_V1;
 overlay.stroke_count=1;overlay.strokes=&stroke;
 check(rw_gpu_win32_session_set_overlay_v1(id,&overlay)==0,"SET_OVERLAY");
 check(until([&]{return get()&&stats.scheduler.overlay_frames>=1;}),"OVERLAY_EVENT");
 RwGpuWin32EffectsV1 fx{};fx.size=sizeof(fx);fx.abi_version=RW_GPU_WIN32_SESSION_ABI_V1;
 fx.mode=RW_RASTER_MODE_SOLID;fx.flags=RW_RASTER_EFFECT_NVIDIA_DLSS_SR;
 check(rw_gpu_win32_session_set_effects_v1(id,&fx)!=0,"NVIDIA_FALSE_RECEIPT");
 check(rw_gpu_win32_session_benchmark_v1(id,80)==0,"BENCH_START");
 check(until([&]{return get()&&stats.scheduler.benchmark_done==1;}),"BENCH_DONE");
 check(stats.scheduler.benchmark_e2e_fps>0&&stats.scheduler.completed_benchmark_frames>0,"BENCH_BAD");
 check(stats.scheduler.average_gpu_ms==-1.,"WIN32_UNAVAILABLE_GPU_METRIC");
 check(stats.scheduler.average_present_ms>=0.,"WIN32_PRESENT_CALLBACK_METRIC");
 check(rw_gpu_win32_session_close_v1(id)==0,"CLOSE");
 check(bad_geometry==0&&draws==presented&&presented==released&&closed==2,"LEASE_OR_LIFETIME");
 std::printf("[PASS] RC82_S2_CXX_ADAPTER: copy-owned scene, GPU frame lease, physical present, native benchmark, no JS\n");
 }catch(const std::exception& e){std::fprintf(stderr,"[FAIL] RC82_S2_%s\n",e.what());return 1;}
 return 0;
}
