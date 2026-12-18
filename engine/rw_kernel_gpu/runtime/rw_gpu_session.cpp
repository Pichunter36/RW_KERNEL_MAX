#define RW_GPU_SESSION_BUILD
#include "rw_gpu_session_v1.h"
#include <chrono>
#include <condition_variable>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <mutex>
#include <thread>
#include <unordered_map>
#include <atomic>
#include <algorithm>
#include <cmath>
#ifdef _WIN32
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <objbase.h>
#include "rw_gpu_runtime_log.h"
#pragma comment(lib,"ole32.lib")
#endif

namespace {
using Clock=std::chrono::steady_clock;
using Ms=std::chrono::duration<double,std::milli>;
// The GPU worker is a separate native thread. Any COM-dependent DXGI/DComp
// provider must have an apartment here, not inherited from the Tauri STA.
struct WorkerComApartment {
#ifdef _WIN32
 HRESULT status=CoInitializeEx(nullptr,COINIT_MULTITHREADED);
 ~WorkerComApartment(){if(SUCCEEDED(status))CoUninitialize();}
#endif
};
struct Session {
 explicit Session(const RwGpuSessionCallbacksV1& cb,uint64_t id):callbacks(cb),telemetry_id(id){
   state.size=sizeof(state);state.abi_version=RW_GPU_SESSION_ABI_V1;
   stats.size=sizeof(stats);stats.abi_version=RW_GPU_SESSION_ABI_V1;
   stats.average_gpu_ms=-1.;stats.average_present_ms=-1.;
   worker=std::thread([this]{run();});
 }
 ~Session(){ {std::lock_guard<std::mutex> g(mutex);stop=true;cv.notify_all();}
   if(worker.joinable())worker.join(); }
 Session(const Session&)=delete;Session& operator=(const Session&)=delete;
 std::mutex mutex;std::condition_variable cv;std::thread worker;
 RwGpuSessionCallbacksV1 callbacks{};RwGpuSessionStateV1 state{};RwGpuSessionStatsV1 stats{};
 uint64_t telemetry_id=0,beauty_updates=0,overlay_updates=0,coalesced_beauty=0,coalesced_overlay=0;
 uint64_t superseded_frames=0,published_stale=0,suspended_updates=0;
 bool pending_beauty_update=false,pending_overlay_update=false;
 bool stop=false,has_state=false,dirty_beauty=false,dirty_overlay=false,busy=false;
 uint64_t generation=0,sequence=0;
 // Cache is reusable only after a full frame is accepted for this generation.
 RwGpuWorkerTaskV1 queued_task=nullptr;void* task_context=nullptr;bool task_active=false;
 bool accepted_base=false;
 uint64_t accepted_base_generation=0;
 uint32_t benchmark_duration_ms=0,benchmark_warmup=0;
 Clock::time_point bench_start{};
 uint64_t bench_samples=0;double benchmark_accum_ms=0;
 uint64_t gpu_samples=0,present_samples=0;
 void run(){
   [[maybe_unused]] WorkerComApartment com;
   auto next_frame=Clock::now();
   std::unique_lock<std::mutex> lock(mutex);
   for(;;){
     cv.wait(lock,[this]{return stop || queued_task || (has_state && (dirty_beauty||dirty_overlay||
        benchmark_duration_ms!=0||stats.target_fps!=0));});
     if(stop)return;
     if(queued_task){
       auto task=queued_task;auto context=task_context;queued_task=nullptr;task_context=nullptr;
       busy=true;task_active=true;accepted_base=false;lock.unlock();
       try{task(context);}catch(...){} // task owns its terminal receipt
       lock.lock();task_active=false;busy=false;accepted_base=false;
       // Offscreen work may overwrite raster buffers even on cancel/failure.
       if(has_state)dirty_beauty=true;
       cv.notify_all();continue;
     }
     // Wait BEFORE taking a frame snapshot. New requests during pacing are
     // merged into the latest state at the fixed deadline, not used to restart
     // the deadline. Offscreen tasks, suspension and FPS changes wake early.
     if(const auto paced_fps=stats.target_fps; paced_fps&&!benchmark_duration_ms&&Clock::now()<next_frame){
       cv.wait_until(lock,next_frame,[&]{return stop||queued_task||!has_state||benchmark_duration_ms||stats.target_fps!=paced_fps;});
       if(stop||queued_task||!has_state||benchmark_duration_ms||stats.target_fps!=paced_fps)continue;
     }
     const bool bench=benchmark_duration_ms!=0;
     const bool overlay_only=!dirty_beauty && dirty_overlay && !bench && stats.target_fps==0 &&
       accepted_base && accepted_base_generation==generation;
     // Full preparation may overwrite or invalidate the cached raster base even
     // when rendering, Present or temporal settle subsequently fails.
     if(!overlay_only)accepted_base=false;
     auto snapshot=state;
     auto request_generation=generation;
     auto frame_sequence=++sequence;
     dirty_beauty=false;dirty_overlay=false;
     pending_beauty_update=false;pending_overlay_update=false;
     auto fps=stats.target_fps;
     busy=true;lock.unlock();
     const auto started=Clock::now();
     RwGpuFrameRequestV1 request{sizeof(RwGpuFrameRequestV1),RW_GPU_SESSION_ABI_V1,
       request_generation,frame_sequence,snapshot,overlay_only?1u:0u,0u};
     RwGpuFrameReceiptV1 receipt{};
     receipt.size=sizeof(receipt);receipt.abi_version=RW_GPU_SESSION_ABI_V1;
     int32_t rendered=-1,presented=-1;
     try {rendered=callbacks.render(callbacks.user,&request,&receipt);
       if(rendered==0 && receipt.size==sizeof(receipt) && receipt.abi_version==RW_GPU_SESSION_ABI_V1 &&
          receipt.frame_sequence==frame_sequence){
         const auto present_started=Clock::now();
         presented=callbacks.present(callbacks.user,&receipt);
         // Native CPU Present callback wall time, not display scanout time.
         // The callback ABI remains const; worker owns and fills its receipt.
         receipt.present_ms=presented==0?Ms(Clock::now()-present_started).count():-1.;
       }
     }catch(...){rendered=-1;}
     lock.lock();
     bool accepted=rendered==0 && presented==0 && !stop && generation==request_generation;
     if(!overlay_only && rendered==0 && receipt.size==sizeof(receipt) &&
        receipt.abi_version==RW_GPU_SESSION_ABI_V1 && receipt.frame_sequence==frame_sequence){
       // No mutex held while GPU callback settles history; avoids lock inversion.
       lock.unlock();
       bool settle_ok=true;
       try { callbacks.settle(callbacks.user,&receipt,accepted?1u:0u); }
       catch(...) { settle_ok=false; }
       lock.lock();
       if(!settle_ok){accepted=false;++stats.failure_count;
         benchmark_duration_ms=0;stats.benchmark_active=0;stats.target_fps=0;
       }
     }
     if(!overlay_only)accepted_base=accepted && generation==request_generation && !stop;
     if(accepted_base&&!overlay_only)accepted_base_generation=request_generation;
     if(overlay_only&&!accepted)accepted_base=false;
     if(accepted){
       if(overlay_only)++stats.overlay_frames;
       else{
         ++stats.accepted_frames;
         // During BENCH, discard its two warmup frames from phase averages.
         // Unavailable GPU timings must never dilute valid D3D12 samples.
         if(!bench||benchmark_warmup==0){
           if(std::isfinite(receipt.gpu_ms)&&receipt.gpu_ms>=0.){
             const double n=static_cast<double>(++gpu_samples);
             if(n==1.)stats.average_gpu_ms=receipt.gpu_ms;
             else stats.average_gpu_ms+=(receipt.gpu_ms-stats.average_gpu_ms)/n;
           }
           if(std::isfinite(receipt.present_ms)&&receipt.present_ms>=0.){
             const double n=static_cast<double>(++present_samples);
             if(n==1.)stats.average_present_ms=receipt.present_ms;
             else stats.average_present_ms+=(receipt.present_ms-stats.average_present_ms)/n;
           }
         }
       }
     }else{
       ++stats.rejected_frames;
       if(rendered!=0||presented!=0){++stats.failure_count;
         benchmark_duration_ms=0;stats.benchmark_active=0;stats.target_fps=0;
       }
     }
     if(generation!=request_generation){++superseded_frames;if(presented==0)++published_stale;}
     const auto finished=Clock::now();
     stats.last_frame_ms=Ms(finished-started).count();
     if(bench && accepted && !overlay_only && benchmark_duration_ms){
       if(benchmark_warmup>0){--benchmark_warmup;}
       else{
         if(bench_samples==0)bench_start=started;
         ++bench_samples;
         benchmark_accum_ms=Ms(finished-bench_start).count();
         if(benchmark_accum_ms>=benchmark_duration_ms||bench_samples>=500){
           stats.benchmark_e2e_fps=static_cast<double>(bench_samples)*1000.0/(std::max)(benchmark_accum_ms,0.001);
           stats.completed_benchmark_frames=bench_samples;
           stats.benchmark_active=0;stats.benchmark_done=1;benchmark_duration_ms=0;
         }
       }
     }
#ifdef _WIN32
     if(rw_gpu_runtime_log::sample_frame(frame_sequence))rw_gpu_runtime_log::write("scheduler",
       "[INFO] RW_PERF_SCHEDULER; session=%llu seq=%llu beauty_updates=%llu overlay_updates=%llu coalesced_beauty=%llu coalesced_overlay=%llu superseded_frames=%llu published_stale=%llu suspended_updates=%llu accepted=%llu rejected=%llu overlay_frames=%llu failures=%u worker_total_ms=%.3f\n",
       (unsigned long long)telemetry_id,(unsigned long long)frame_sequence,(unsigned long long)beauty_updates,(unsigned long long)overlay_updates,
       (unsigned long long)coalesced_beauty,(unsigned long long)coalesced_overlay,(unsigned long long)superseded_frames,(unsigned long long)published_stale,
       (unsigned long long)suspended_updates,(unsigned long long)stats.accepted_frames,(unsigned long long)stats.rejected_frames,(unsigned long long)stats.overlay_frames,stats.failure_count,stats.last_frame_ms);
#endif
     if(fps && !bench)next_frame=finished+std::chrono::microseconds(1000000/fps);
     busy=false;cv.notify_all();
   }
 }
};
std::mutex sessions_mutex;
std::unordered_map<uint64_t,std::shared_ptr<Session>> sessions;
std::atomic<uint64_t> next_id{1};
std::shared_ptr<Session> find(uint64_t id){
 std::lock_guard<std::mutex> g(sessions_mutex);
 auto it=sessions.find(id);return it==sessions.end()?nullptr:it->second;
}
}
RW_GPU_SESSION_API uint32_t rw_gpu_session_abi_v1() noexcept{return RW_GPU_SESSION_ABI_V1;}
RW_GPU_SESSION_API int32_t rw_gpu_session_open_v1(const RwGpuSessionCallbacksV1* cb,uint64_t* id) noexcept{
 if(!cb||!id||cb->size!=sizeof(*cb)||cb->abi_version!=RW_GPU_SESSION_ABI_V1||
    !cb->render||!cb->present||!cb->settle)return -1;
 try {auto next=next_id.fetch_add(1);
   auto p=std::make_shared<Session>(*cb,next);
   {std::lock_guard<std::mutex> g(sessions_mutex);sessions.emplace(next,std::move(p));}
   *id=next;return 0;
 }catch(...){return -2;}
}
RW_GPU_SESSION_API int32_t rw_gpu_session_update_v1(uint64_t id,const RwGpuSessionStateV1* s) noexcept{
 if(!s||s->size!=sizeof(*s)||s->abi_version!=RW_GPU_SESSION_ABI_V1||
    s->width==0||s->height==0)return -1;
 auto p=find(id);if(!p)return -3;
 std::lock_guard<std::mutex> g(p->mutex);
 auto& old=p->state;
 const bool beauty=!p->has_state || old.width!=s->width||old.height!=s->height||
    old.scene_revision!=s->scene_revision||old.camera_revision!=s->camera_revision||
    old.appearance_revision!=s->appearance_revision||old.settings_revision!=s->settings_revision;
 const bool overlay=!p->has_state||old.overlay_revision!=s->overlay_revision;
 p->state=*s;p->has_state=true;
 if(beauty||overlay){
   if(beauty){++p->beauty_updates;if(p->pending_beauty_update)++p->coalesced_beauty;p->pending_beauty_update=true;}
   if(overlay){++p->overlay_updates;if(p->pending_overlay_update)++p->coalesced_overlay;p->pending_overlay_update=true;}
   // An overlay change must NOT revoke a concurrently rendering Beauty frame.
   if(beauty){
     // Benchmark evidence only belongs to the exact immutable scene/camera.
     p->stats.benchmark_done=0;p->stats.benchmark_e2e_fps=0;
     p->stats.completed_benchmark_frames=0;
     ++p->generation;
     // A benchmark is valid only for one immutable Beauty configuration.
     if(p->benchmark_duration_ms){p->benchmark_duration_ms=0;
       p->stats.benchmark_active=0;p->stats.benchmark_cancelled=1;}
   }
   p->dirty_beauty|=beauty;p->dirty_overlay|=overlay;p->cv.notify_all();
 }
 return 0;
}
RW_GPU_SESSION_API int32_t rw_gpu_session_suspend_v1(uint64_t id) noexcept{
 auto p=find(id);if(!p)return -3;
 std::lock_guard<std::mutex> g(p->mutex);
 ++p->generation;p->has_state=false;p->accepted_base=false;
 p->dirty_beauty=false;p->dirty_overlay=false;
 p->suspended_updates+=unsigned(p->pending_beauty_update)+unsigned(p->pending_overlay_update);
 p->pending_beauty_update=false;p->pending_overlay_update=false;
 if(p->benchmark_duration_ms){p->benchmark_duration_ms=0;
  p->stats.benchmark_active=0;p->stats.benchmark_cancelled=1;}
 p->cv.notify_all();return 0;
}
RW_GPU_SESSION_API int32_t rw_gpu_session_set_target_fps_v1(uint64_t id,uint32_t fps) noexcept{
 if(fps>1000)return -1;
 auto p=find(id);if(!p)return -3;
 {std::lock_guard<std::mutex> g(p->mutex);
   if(p->benchmark_duration_ms)return -4;
   p->stats.target_fps=fps;p->cv.notify_all();}return 0;
}
RW_GPU_SESSION_API int32_t rw_gpu_session_request_frame_v1(uint64_t id) noexcept{
 auto p=find(id);if(!p)return -3;
 {std::lock_guard<std::mutex> g(p->mutex);p->dirty_beauty=true;p->cv.notify_all();}return 0;
}
RW_GPU_SESSION_API int32_t rw_gpu_session_enqueue_task_v1(uint64_t id,RwGpuWorkerTaskV1 task,void* context) noexcept{
 if(!task||!context)return -1;
 auto p=find(id);if(!p)return -3;
 std::lock_guard<std::mutex> g(p->mutex);
 if(p->stop||!p->has_state||p->queued_task||p->task_active||p->benchmark_duration_ms)return -4;
 p->queued_task=task;p->task_context=context;p->cv.notify_all();return 0;
}
RW_GPU_SESSION_API int32_t rw_gpu_session_benchmark_v1(uint64_t id,uint32_t milliseconds) noexcept{
 if(milliseconds<50||milliseconds>10000)return -1;
 auto p=find(id);if(!p)return -3;
 std::lock_guard<std::mutex> g(p->mutex);
 if(!p->has_state||p->benchmark_duration_ms||p->queued_task||p->task_active)return -4;
 // An in-flight pre-BENCH frame cannot contaminate this window's GPU mean.
 // Its temporal receipt is rejected by generation; the next loop owns BENCH.
 ++p->generation;
 p->benchmark_duration_ms=milliseconds;p->benchmark_warmup=2;
 p->bench_samples=0;p->benchmark_accum_ms=0;
 p->gpu_samples=0;p->present_samples=0;
 p->stats.average_gpu_ms=-1.;p->stats.average_present_ms=-1.;
 p->stats.benchmark_active=1;
 p->stats.benchmark_done=0;p->stats.benchmark_cancelled=0;p->stats.benchmark_e2e_fps=0;
 p->stats.completed_benchmark_frames=0;p->cv.notify_all();return 0;
}
RW_GPU_SESSION_API int32_t rw_gpu_session_stats_v1(uint64_t id,RwGpuSessionStatsV1* out) noexcept{
 if(!out||out->size!=sizeof(*out)||out->abi_version!=RW_GPU_SESSION_ABI_V1)return -1;
 auto p=find(id);if(!p)return -3;
 std::lock_guard<std::mutex> g(p->mutex);*out=p->stats;return 0;
}
RW_GPU_SESSION_API int32_t rw_gpu_session_wait_idle_v1(uint64_t id,uint32_t timeout_ms) noexcept{
 if(timeout_ms>30000)return -1;
 auto p=find(id);if(!p)return -3;
 std::unique_lock<std::mutex> lock(p->mutex);
 return p->cv.wait_for(lock,std::chrono::milliseconds(timeout_ms),[&]{return !p->busy&&!p->queued_task&&!p->task_active;})?0:-4;
}
RW_GPU_SESSION_API int32_t rw_gpu_session_close_v1(uint64_t id) noexcept{
 std::shared_ptr<Session> old;
 {std::lock_guard<std::mutex> g(sessions_mutex);
  auto it=sessions.find(id);if(it==sessions.end())return -3;
  old=std::move(it->second);sessions.erase(it);}
 // Do not allow close from worker callback: would self-join.
 if(old->worker.get_id()==std::this_thread::get_id()){
   std::lock_guard<std::mutex> g(sessions_mutex);sessions.emplace(id,std::move(old));return -5;
 }
 old.reset();return 0;
}
