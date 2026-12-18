// RC82-S2B standalone contract test: production C++ GPU temporal adapter,
// mock DComp/raster provider. No editor, Rust, WebView, Windows SDK or GPU.
#include "../../engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session_v1.h"
#include "../../engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_viewport_host_abi.h"
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <stdexcept>
#include <thread>
using namespace std::chrono_literals;
static std::atomic<int> prepares{0},published{0},settles{0},overlays{0},resets{0};
static std::atomic<int> bad{0},bound{0};
static std::atomic<uint64_t> frame{1};
static uint64_t staged_sequence=0,staged_epoch=0;
#define MOCK extern "C"
MOCK int32_t rw08_host_open_v1(const wchar_t*,Rw08ViewportHostInfoV1* o) noexcept{o->session=555;return 0;}
MOCK int32_t rw08_host_close_v1(uint64_t s) noexcept{return s==555?0:-1;}
MOCK int32_t rw08_host_prepare_temporal_v3(uint64_t,
 const RwRasterDrawRequestV1* d,const RwRasterBeautyRequestV1* b,
 const RwRasterTemporalFrameV1* t,const RwRasterDlaaCameraV1* c,
 const RwRasterGridRequestV1*,const RwRasterOverlayRequestV1*,Rw08ViewportFrameV1* out) noexcept {
 ++prepares;
 if(!d||!b||!t||!c||t->instance_count!=1||t->viewport_epoch==0||
    d->mesh_count!=1||d->meshes[0].vertex_count!=3||d->meshes[0].positions_xyz[0]!=9||
    t->instances[0].instance_uid_hash!=42||t->instances[0].mesh_uid_hash!=111||
    t->host_sequence!=c->host_sequence||t->scene_revision!=d->scene_revision||
    t->previous_projection_column_major[10]!=2.f)++bad;
 if(t->flags&RW_RASTER_TEMPORAL_FLAG_RESET)++resets;
 staged_sequence=t->host_sequence;staged_epoch=t->viewport_epoch;
 out->requires_visual_bind=bound.load()?0:1;
 out->width=d->width;out->height=d->height;out->mode=d->mode;
 out->scene_revision=d->scene_revision;out->frame_sequence=frame.fetch_add(1);
 out->completed_fence=out->frame_sequence;out->draw_calls=1;
 if(prepares.load()==2){ // Missing timestamp on camera update must not dilute average.
   std::snprintf(out->diagnostic,sizeof(out->diagnostic),"gpuBeautyMs=-1.0;");
 }else std::snprintf(out->diagnostic,sizeof(out->diagnostic),"gpuBeautyMs=0.3;");
 return 0;
}
MOCK int32_t rw08_host_prepare_overlay_only_v1(uint64_t,
 const RwRasterOverlayRequestV1*,Rw08ViewportFrameV1* out) noexcept {
 ++overlays;out->width=640;out->height=360;out->mode=RW_RASTER_MODE_BEAUTY;
 out->scene_revision=1;out->frame_sequence=frame.fetch_add(1);
 out->completed_fence=out->frame_sequence;return 0;
}
MOCK int32_t rw08_host_set_environment_asset_v1(uint64_t,const wchar_t*) noexcept{return 0;}
MOCK int32_t rw08_host_set_environment_rotation_v1(uint64_t,float) noexcept{return 0;}
MOCK int32_t rw08_host_set_effects_v1(uint64_t,uint32_t,uint32_t,float,float,float) noexcept{return 0;}
MOCK int32_t rw08_host_set_shadows_v1(uint64_t,uint32_t,uint32_t,float) noexcept{return 0;}
MOCK int32_t rw08_host_set_reflections_v1(uint64_t,uint32_t,uint32_t,float,float,float,uint32_t) noexcept{return 0;}
MOCK int32_t rw08_host_publish_v1(uint64_t,Rw08ViewportFrameV1* out) noexcept {
 if(!bound)++bad;
 ++published;
 out->frame_sequence=frame.load()-1;out->completed_fence=out->frame_sequence;
 out->mode=RW_RASTER_MODE_BEAUTY;out->width=640;out->height=360;
 out->scene_revision=1;return 0;
}
MOCK int32_t rw08_host_temporal_history_settle_v1(uint64_t,uint32_t accepted,
 uint64_t host_sequence,uint64_t viewport_epoch,uint64_t,
 uint64_t frame_sequence,uint64_t fence,uint32_t,uint32_t,uint32_t) noexcept {
 if(!accepted||host_sequence!=staged_sequence||viewport_epoch!=staged_epoch||
    !frame_sequence||fence!=frame_sequence)++bad;
 ++settles;return 0;
}
MOCK int32_t rw08_host_cancel_v1(uint64_t) noexcept{return 0;}
MOCK int32_t rw08_host_bind_v1(uint64_t,void* v) noexcept{
 if(!v)return -1;
 bound=1;return 0;}
MOCK int32_t rw08_host_unbind_v1(uint64_t,void* v) noexcept{
 if(!v)return -1;
 bound=0;return 0;}
MOCK int32_t rw08_host_nvidia_dlaa_frame_status_v1(uint64_t) noexcept{return 1;}
MOCK int32_t rw08_host_nvidia_sr_frame_status_v1(uint64_t) noexcept{return 0;}
static void ck(bool ok,const char* msg){if(!ok)throw std::runtime_error(msg);}
template<class F> static bool until(F f,int ms=3000){
 const auto deadline=std::chrono::steady_clock::now()+std::chrono::milliseconds(ms);
 while(std::chrono::steady_clock::now()<deadline){if(f())return true;std::this_thread::sleep_for(2ms);}return f();}
int main(){try{
 uint64_t s=0;ck(rw_gpu_dcomp_session_abi_v1()==RW_GPU_DCOMP_SESSION_ABI_V1,"ABI");
 ck(rw_gpu_dcomp_session_open_v1(L"shaders",&s)==0&&s,"OPEN");
 float pos[]={9,0,0,0,1,0,0,0,1};uint32_t indices[]={0,1,2};
 RwRasterMeshV1 mesh{pos,3,indices,3};RwRasterInstanceV1 inst{};inst.mesh_index=0;
 for(int k=0;k<4;k++)inst.model_column_major[k*5]=1;
 RwRasterBeautyMaterialV1 mat{};RwRasterBeautyRequestV1 beauty{};
 beauty.size=sizeof(beauty);beauty.abi_version=RW_RASTER_BEAUTY_ABI_V1;
 beauty.material_count=1;beauty.materials=&mat;
 RwRasterDrawRequestV1 draw{};draw.size=sizeof(draw);draw.abi_version=RW_RASTER_ABI_V1;
 draw.width=640;draw.height=360;draw.mode=RW_RASTER_MODE_BEAUTY;
 draw.mesh_count=1;draw.meshes=&mesh;draw.instance_count=1;draw.instances=&inst;
 uint64_t uid=42,meshuid=111;
 RwGpuDcompSceneV1 scene{sizeof(scene),RW_GPU_DCOMP_SESSION_ABI_V1,
    &draw,&beauty,nullptr,&uid,&meshuid};
 ck(rw_gpu_dcomp_session_begin_update_v1(s)==0,"ATOMIC_BEGIN");
 ck(rw_gpu_dcomp_session_set_scene_v1(s,&scene)==0,"SCENE");
 pos[0]=999; // must be copied by renderer; may be destroyed immediately
 RwGpuDcompCameraV1 camera{};camera.size=sizeof(camera);
 camera.abi_version=RW_GPU_DCOMP_SESSION_ABI_V1;
 for(int k=0;k<4;k++){camera.view[k*5]=1;camera.projection[k*5]=1;
  camera.draw_view_projection[k*5]=1;}
 ck(rw_gpu_dcomp_session_set_camera_v1(s,&camera)==0,"CAMERA");
 std::this_thread::sleep_for(30ms);
 ck(prepares==0,"S3_NO_INTERMEDIATE_FRAME_DURING_ATOMIC_UPDATE");
 ck(rw_gpu_dcomp_session_commit_update_v1(s)==0,"ATOMIC_COMMIT");
 ck(rw_gpu_dcomp_session_wait_visual_ready_v1(s,1500)==1,"READY");
 ck(rw_gpu_dcomp_session_bind_visual_v1(s,reinterpret_cast<void*>(0x1234))==0,"BIND");
 ck(rw_gpu_dcomp_session_confirm_visual_committed_v1(s)==0,"DCompCOMMIT");
 RwGpuDcompStatsV1 st{};auto get=[&]{st={};st.size=sizeof(st);
 st.abi_version=RW_GPU_DCOMP_SESSION_ABI_V1;
 return rw_gpu_dcomp_session_stats_v1(s,&st)==0;};
 ck(until([&]{return get()&&st.scheduler.accepted_frames>=1;}),"PRESENT");
 ck(prepares==1&&published==1&&settles==1&&resets==1,"INITIAL_TEMPORAL");
 const int before=prepares;std::this_thread::sleep_for(35ms);
 ck(prepares==before,"IDLE");
 // Large continuous camera translation must NOT be treated as a camera cut.
 camera.view[12]=1000;camera.draw_view_projection[12]=1000;
 ck(rw_gpu_dcomp_session_set_camera_v1(s,&camera)==0,"LARGE_CAMERA_MOVE");
 ck(until([&]{return get()&&st.scheduler.accepted_frames>=2;}),"CAMERA_FRAME");
 ck(resets==1,"FALSE_CAMERA_CUT");
 ck(std::abs(st.scheduler.average_gpu_ms-0.3)<0.001,"MISSING_GPU_TIMESTAMP_NOT_ZERO");
 ck(st.scheduler.average_present_ms>=0.,"PRESENT_CALLBACK_WALL_TIME");
 RwRasterOverlayStrokeV1 stroke{};RwRasterOverlayRequestV1 overlay{};
 overlay.size=sizeof(overlay);overlay.abi_version=RW_RASTER_OVERLAY_ABI_V1;
 overlay.stroke_count=1;overlay.strokes=&stroke;
 ck(rw_gpu_dcomp_session_set_overlay_v1(s,&overlay)==0,"OVERLAY");
 ck(until([&]{return get()&&st.scheduler.overlay_frames>=1;}),"OVERLAY_FRAME");
 ck(settles==2&&overlays>=1,"OVERLAY_TEMPORAL_ACK");
 ck(st.nvidia_dlaa_frames==2,"OVERLAY_FALSE_NVIDIA_FRAME");
 ck(rw_gpu_dcomp_session_set_environment_v1(s,nullptr,15.f)==0,"ENVIRONMENT");
 ck(until([&]{return get()&&st.scheduler.accepted_frames>=3;}),"ENVIRONMENT_FRAME");
 ck(rw_gpu_dcomp_session_benchmark_v1(s,70)==0,"BENCH");
 ck(until([&]{return get()&&st.scheduler.benchmark_done==1;}),"BENCH_FINISH");
 ck(st.scheduler.benchmark_e2e_fps>0&&st.nvidia_dlaa_frames>0,"STATS");
 ck(rw_gpu_dcomp_session_quiesce_v1(s)==0,"QUIESCE_WAIT_FOR_GPU_WORKER");
 ck(rw_gpu_dcomp_session_close_v1(s)==-5,"VISUAL_UNBIND_GUARD");
 ck(rw_gpu_dcomp_session_unbind_visual_v1(s,reinterpret_cast<void*>(0x1234))==0,"UNBIND");
 ck(rw_gpu_dcomp_session_close_v1(s)==0,"CLOSE");
 if(bad.load()!=0)std::fprintf(stderr,"bad=%d prepares=%d frames=%d settles=%d\n",bad.load(),prepares.load(),published.load(),settles.load());
 ck(bad==0,"BAD_MOCK_FRAME");
 std::puts("[PASS] RC82_S2B_CXX_DCOMP_TEMPORAL: owned scene, STA bind, native Present/ACK, camera history, overlay, benchmark");
 }catch(const std::exception& e){std::fprintf(stderr,"[FAIL] RC82_S2B_%s\n",e.what());return 1;}
 return 0;
}
