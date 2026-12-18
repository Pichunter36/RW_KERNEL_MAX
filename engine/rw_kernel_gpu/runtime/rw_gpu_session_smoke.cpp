// Standalone native host exercising the real scheduler and ABI WITHOUT MAX,
// Tauri, JS, Rust or a presentation window. Callbacks simulate GPU/present;
// this is NOT a Windows GPU hardware acceptance test.
#include "rw_gpu_session_v1.h"
#include <atomic>
#include <chrono>
#include <cstdio>
#include <stdexcept>
#include <thread>
using namespace std::chrono_literals;
struct Host {
 std::atomic<uint64_t> full{0},overlay{0},accepted{0},rejected{0};
 std::atomic<bool> block{false},entered{false},release{false},missing_gpu{false},fail_next_full{false};
 std::atomic<uint64_t> failed_full{0},last_scene{0};
 std::atomic<int> autopump_remaining{0};
 std::atomic<uint64_t> autopump_session{0};
};
static int32_t render(void* data,const RwGpuFrameRequestV1* req,RwGpuFrameReceiptV1* out){
 auto& h=*static_cast<Host*>(data);
 if(req->overlay_only)++h.overlay;else {h.last_scene=req->state.scene_revision;++h.full;}
 if(h.block.load()){
   h.entered=true;
   while(!h.release.load())std::this_thread::sleep_for(1ms);
 }
 if(!req->overlay_only&&h.fail_next_full.exchange(false)){++h.failed_full;return -14;}
 out->size=sizeof(*out);out->abi_version=RW_GPU_SESSION_ABI_V1;
 out->frame_sequence=req->frame_sequence;out->gpu_ms=h.missing_gpu?-1.:0.3;out->present_ms=-1.;
 std::this_thread::sleep_for(2ms);return 0;
}
static int32_t present(void*,const RwGpuFrameReceiptV1*){return 0;}
static void settle(void* data,const RwGpuFrameReceiptV1*,uint32_t ok){
 auto& h=*static_cast<Host*>(data);
 if(ok)++h.accepted;else ++h.rejected;
 // Simulate RT6-2A-HF1: a full Present settles first; the consumer requests one
 // additional sample only while its SPP target has not been reached.
 if(ok){int remaining=h.autopump_remaining.load();
  while(remaining>0&&!h.autopump_remaining.compare_exchange_weak(remaining,remaining-1)){}
  if(remaining>0 && rw_gpu_session_request_frame_v1(h.autopump_session.load())!=0)
   throw std::runtime_error("SPP_ENQUEUE_FAILED");
 }
}
static void require(bool value,const char* reason){if(!value)throw std::runtime_error(reason);}
template<class P> static bool until(P&& predicate,int timeout_ms=1000){
 auto end=std::chrono::steady_clock::now()+std::chrono::milliseconds(timeout_ms);
 while(std::chrono::steady_clock::now()<end){if(predicate())return true;std::this_thread::sleep_for(2ms);}
 return predicate();
}
int main(){
 try{
  Host host{};
  RwGpuSessionCallbacksV1 cb{sizeof(cb),RW_GPU_SESSION_ABI_V1,&host,&render,&present,&settle};
  uint64_t id=0;
  require(rw_gpu_session_open_v1(&cb,&id)==0&&id!=0,"OPEN");
  RwGpuSessionStateV1 s{sizeof(s),RW_GPU_SESSION_ABI_V1,1,1,1,1,1,800,600};
  require(rw_gpu_session_update_v1(id,&s)==0,"UPDATE");
  require(until([&]{return host.full.load()==1;}),"INITIAL_BEAUTY");
  std::this_thread::sleep_for(20ms);
  require(host.full.load()==1,"IDLE_MUST_NOT_RENDER");
  s.overlay_revision=2;
  require(rw_gpu_session_update_v1(id,&s)==0,"OVERLAY_UPDATE");
  require(until([&]{return host.overlay.load()==1;}),"OVERLAY_ONLY");
  require(host.full.load()==1,"OVERLAY_MUST_NOT_RENDER_BEAUTY");
  s.camera_revision=2;
  require(rw_gpu_session_update_v1(id,&s)==0,"CAMERA_UPDATE");
  require(until([&]{return host.full.load()==2;}),"CAMERA_RENDER");
  // New geometry during an in-flight render must reject its temporal receipt.
  host.block=true;s.scene_revision=2;
  require(rw_gpu_session_update_v1(id,&s)==0,"INFLIGHT_SCENE");
  require(until([&]{return host.entered.load();}),"INFLIGHT_ENTERED");
  s.scene_revision=3;
  require(rw_gpu_session_update_v1(id,&s)==0,"SUPERSEDED_SCENE");
  host.release=true;host.block=false;
  require(until([&]{return host.full.load()>=4&&host.rejected.load()>=1;}),"SUPERSEDED_FRAME_REJECTED");
  // A failed camera/projection frame invalidates the underlying cached base.
  // The next overlay-only edit must request a full frame, not stale recompose.
  require(rw_gpu_session_wait_idle_v1(id,1000)==0,"BEFORE_FAILURE_IDLE");
  const auto before_failure=host.full.load(),before_overlay=host.overlay.load();
  host.fail_next_full=true;++s.camera_revision;
  require(rw_gpu_session_update_v1(id,&s)==0,"PROJECTION_UPDATE");
  require(until([&]{return host.failed_full.load()==1;}),"PROJECTION_FAILURE");
  require(rw_gpu_session_wait_idle_v1(id,1000)==0,"FAILURE_IDLE");
  ++s.overlay_revision;
  require(rw_gpu_session_update_v1(id,&s)==0,"OVERLAY_AFTER_FAILED_FULL");
  require(until([&]{return host.full.load()==before_failure+2;}),"FAILED_BASE_REQUIRES_FULL");
  require(rw_gpu_session_wait_idle_v1(id,1000)==0,"RECOVERED_IDLE");
  require(host.overlay.load()==before_overlay,"NO_STALE_OVERLAY_AFTER_FAILURE");
  ++s.overlay_revision;
  require(rw_gpu_session_update_v1(id,&s)==0,"OVERLAY_AFTER_RECOVERY");
  require(until([&]{return host.overlay.load()==before_overlay+1;}),"RECOVERED_BASE_REUSABLE");
  require(rw_gpu_session_wait_idle_v1(id,1000)==0,"OVERLAY_RECOVERY_IDLE");
  host.missing_gpu=true;
  require(rw_gpu_session_benchmark_v1(id,80)==0,"BENCH_START");
  RwGpuSessionStatsV1 stats{};
  auto benchmark_complete=[&]{
   stats={};stats.size=sizeof(stats);stats.abi_version=RW_GPU_SESSION_ABI_V1;
   return rw_gpu_session_stats_v1(id,&stats)==0&&stats.benchmark_done==1;
  };
  require(until(benchmark_complete),"BENCH_COMPLETE");
  require(stats.benchmark_e2e_fps>0&&stats.completed_benchmark_frames>0,"BENCH_STATS");
  require(stats.average_gpu_ms==-1.,"BENCH_MISSING_GPU_NOT_ZERO");
  require(stats.average_present_ms>=0.,"BENCH_PRESENT_CPU_TIMING");
  auto count=host.full.load();std::this_thread::sleep_for(20ms);
  require(host.full.load()==count,"BENCH_MUST_STOP");
  // Genuine accepted-Present-driven accumulation: event-driven idle must not
  // stall at 1/N and must not keep scheduling after reaching the target.
  host.autopump_session=id;host.autopump_remaining=3;
  ++s.camera_revision;
  require(rw_gpu_session_update_v1(id,&s)==0,"SPP_INITIAL_UPDATE");
  require(until([&]{return host.full.load()==count+4&&host.autopump_remaining.load()==0;}),
          "SPP_REQUIRES_FOLLOWUP_PRESENTS");
  std::this_thread::sleep_for(30ms);
  require(host.full.load()==count+4,"SPP_MUST_STOP_AT_TARGET");
  // A paced frame must choose the latest snapshot AFTER its deadline wait.
  // Updates arriving during the fixed interval are coalesced, not starved.
  require(rw_gpu_session_wait_idle_v1(id,1000)==0,"PACE_IDLE");
  const auto paced_start=host.full.load();
  require(rw_gpu_session_set_target_fps_v1(id,4)==0,"PACE_START");
  require(until([&]{return host.full.load()==paced_start+1;}),"PACE_FIRST");
  std::this_thread::sleep_for(35ms);
  for(int i=0;i<5;++i){++s.scene_revision;require(rw_gpu_session_update_v1(id,&s)==0,"PACE_UPDATE");std::this_thread::sleep_for(10ms);}
  require(until([&]{return host.full.load()>=paced_start+2;}),"PACE_SECOND");
  require(host.last_scene.load()==s.scene_revision,"PACE_LATEST_STATE");
  require(rw_gpu_session_set_target_fps_v1(id,0)==0,"PACE_STOP");
  require(rw_gpu_session_close_v1(id)==0,"CLOSE");
  require(host.accepted.load()+host.rejected.load()+host.failed_full.load()==host.full.load(),"TEMPORAL_SETTLE_COUNT");
  std::printf("[PASS] RW_KERNEL_GPU independent runtime: event/overlay/idle/native BENCH/ACK, %.1f FPS\n",stats.benchmark_e2e_fps);
 }catch(const std::exception& e){std::fprintf(stderr,"[FAIL] RW_GPU_RUNTIME_%s\n",e.what());return 1;}
 return 0;
}
