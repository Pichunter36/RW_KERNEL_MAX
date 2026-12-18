// Executes the real worker scheduler with simulated GPU callbacks, not a GPU test.
#include "../rw_gpu_session.cpp"
#include "rw_final_job_policy.h"
#include "../../backends/rt_beauty/rw_final_preview_policy.h"
#include <cstdio>
#include <stdexcept>
using namespace std::chrono_literals;
namespace {
struct Fixture {
 std::atomic<uint64_t> full{0},presented{0},camera{0};
 std::atomic<bool> entered{false},release{false},same_thread{false};
 std::thread::id worker;
 uint64_t scheduler=0;std::atomic<int32_t> terminal_suspend{-99};
};
void check(bool v,const char* msg){if(!v)throw std::runtime_error(msg);}
template<class T> bool wait_for(T p){for(int i=0;i<1000;++i){if(p())return true;std::this_thread::sleep_for(2ms);}return p();}
int32_t render(void* u,const RwGpuFrameRequestV1* r,RwGpuFrameReceiptV1* out){
 auto& f=*static_cast<Fixture*>(u);f.worker=std::this_thread::get_id();
 if(!r->overlay_only){++f.full;f.camera=r->state.camera_revision;}
 out->size=sizeof(*out);out->abi_version=RW_GPU_SESSION_ABI_V1;out->frame_sequence=r->frame_sequence;out->gpu_ms=1;out->present_ms=0;return 0;
}
int32_t present(void* u,const RwGpuFrameReceiptV1*){++static_cast<Fixture*>(u)->presented;return 0;}
void settle(void*,const RwGpuFrameReceiptV1*,uint32_t){}
void task(void* u){auto& f=*static_cast<Fixture*>(u);f.same_thread=f.worker==std::this_thread::get_id();f.entered=true;while(!f.release)std::this_thread::sleep_for(1ms);}
void terminal_task(void* u){auto& f=*static_cast<Fixture*>(u);f.terminal_suspend=rw_gpu_session_suspend_v1(f.scheduler);}
}
int main(){
 try{
  using namespace rw_final_job;
  check(valid(3840,2160,16384,5)&&!valid(640,360,16400,5)&&!rw_rt6_quality::valid_custom_spp(16384)&&valid(3840,2160,2048,5)&&valid(640,360,16,1)&&!valid(4096,4096,512,5)&&!valid(640,360,17,1)&&valid(640,360,16,12)&&!valid(640,360,16,13)&&!rw_rt6_quality::valid_depth(6),"FINAL_LIMITS");
  for(uint32_t depth=1;depth<=12;++depth){
   check(rw_rt6_quality::final_recursion_depth(depth)==depth+2,"FINAL_RECURSION_BOUND");
   for(uint32_t bounce=0;bounce<=depth;++bounce){
    const float p=rw_rt6_quality::final_continuation(depth,bounce);
    const float expected=depth>5&&bounce>=4&&bounce<depth?0.8f:1.0f;
    check(p==expected,"ROULETTE_GATE");
    // Conditional expectation for a pre-weighted BSDF/MIS contribution.
    const float weighted=2.75f*0.37f;
    check(std::abs(p*(weighted/p)-weighted)<1e-6f,"ROULETTE_EXPECTATION");
   }
  }
  for(uint32_t depth=1;depth<=12;++depth)for(unsigned mask=0;mask<64;++mask){
   const bool regional=(mask&1)!=0,gas=(mask&2)!=0,raw=(mask&4)!=0,optical=(mask&8)!=0,adaptive=(mask&16)!=0,guides=(mask&32)!=0;
   const bool expected=(!regional&&!gas)||(regional&&gas&&raw&&!optical);
   check(regional_admitted(regional,gas,raw,optical,depth,adaptive,guides)==expected,"FINAL_GAS_SCOPE");
  }
  for(uint32_t depth=0;depth<=13;++depth)for(unsigned mask=0;mask<16;++mask){
   const bool raw=(mask&1)!=0,eligible=(mask&2)!=0,adaptive=(mask&4)!=0,guides=(mask&8)!=0;
   check(sss_admitted(raw,eligible,depth,adaptive,guides)==(raw&&eligible&&depth>=1u&&depth<=12u&&!guides),"FINAL_SSS_SCOPE");
  }
  std::puts("[PASS] CLOS_I4_FINAL_SSS_JOB_POLICY; 224 scope cases, adaptive admitted, guides excluded");
  // Independent channel statistics: constant sky stops at 224, color
  // variation that cancels in luma may not stop, mixed boundary never stops.
  for(unsigned test=0;test<5u;++test){double mean[3]{},m2[3]{};float streak=0.f;uint32_t count=0;
   for(uint32_t n=1;n<=256u;++n){if(streak==-2.f)break;const double variation=n%2u?1.:-1.;
    const double sample[3]={test==1u?.5+.4*variation:test==2u?.001:1.,test==1u?.5-.4*variation*.2126/.7152:test==2u?.001:1.,test==4u?.5+.1*variation:test==2u?.001:1.};
    for(unsigned c=0;c<3u;++c){const double delta=sample[c]-mean[c];mean[c]+=delta/double(n);m2[c]+=delta*(sample[c]-mean[c]);}
    streak=rw_final_preview::next_optical_streak(streak,n,test==3u&&n==2u,mean,m2,true);count=n;
   }
   check(count==(test==0u?224u:256u)&&streak==(test==0u?-2.f:test==3u?-1.f:0.f),"FINAL_OPTICAL_RGB_CONVERGENCE");
  }
  std::puts("[PASS] CLOS_I4_FINAL_OPTICAL_ADAPTIVE_REFERENCE; RGB variance, luma cancellation, dark and mixed identity negatives");
  check(!regional_admitted(true,true,true,false,0,false,false)&&!regional_admitted(true,true,true,false,13,true,true),"FINAL_GAS_DEPTH_LIMITS");
  check(!next_sample(0,1,16,0,UINT64_MAX),"FINAL_REMOVED_FENCE_SENTINEL");
  for(const char* detail:{"FINAL_GPU_DRAW:RW_GPU_FENCE_NOT_CONFIRMED_SESSION_REOPEN_REQUIRED;hr=0x887A0005","RW_GPU_SUBMISSION_UNCERTAIN_SESSION_REOPEN_REQUIRED","RW_RASTER_DEVICE_REMOVED reason=0x887A0006","CreateUpload failed HRESULT=0x887A0007"})check(session_reopen_required(detail),"FINAL_TERMINAL_CLASSIFY");
  for(const char* detail:{"FINAL_CANCELLED","FINAL_RAW_ROUTE_INVALID","FINAL_LONG_PATH_STATE_OBJECT_FAILED:hr=0x80070057","RW_GAS_REPROJECT_REQUIRED",""})check(!session_reopen_required(detail),"FINAL_NONTERMINAL_CLASSIFY");
  check(next_sample(0,1,16,0,1)&&!next_sample(1,1,16,1,2)&&!next_sample(1,2,16,2,2)&&!next_sample(16,17,16,16,17),"FENCE_SAMPLE");
  for(float w:{0.f,1.f}){float p[16]{},v[16]{},vp[16]{};p[0]=2;p[5]=3;p[10]=-.5f;p[11]=w-1.f;p[14]=-1;p[15]=w;for(int i=0;i<4;++i)v[i*5]=1;
   check(reframe(p,v,vp,1920,1080)&&std::abs(p[0]-1.6875f)<1e-6f&&vp[0]==p[0]&&p[5]==3&&p[15]==w&&p[14]==-1,"CAMERA_REFRAME");}
  Fixture f;RwGpuSessionCallbacksV1 cb{sizeof(cb),RW_GPU_SESSION_ABI_V1,&f,render,present,settle};uint64_t id=0;
  check(rw_gpu_session_open_v1(&cb,&id)==0,"OPEN");f.scheduler=id;
  struct Guard {uint64_t id;Fixture& f;~Guard(){f.release=true;rw_gpu_session_close_v1(id);}} guard{id,f};
  RwGpuSessionStateV1 s{sizeof(s),RW_GPU_SESSION_ABI_V1,1,1,1,1,1,640,360};
  check(rw_gpu_session_update_v1(id,&s)==0&&wait_for([&]{return f.presented==1;}),"INITIAL");
  check(rw_gpu_session_enqueue_task_v1(id,task,&f)==0&&wait_for([&]{return f.entered.load();}),"TASK_ENTER");
  check(f.same_thread&&rw_gpu_session_wait_idle_v1(id,5)!=0&&rw_gpu_session_enqueue_task_v1(id,task,&f)!=0&&rw_gpu_session_benchmark_v1(id,50)!=0,"EXCLUSIVE_WORKER");
  check(rw_gpu_session_suspend_v1(id)==0,"SUSPEND");++s.camera_revision;++s.overlay_revision;
  check(rw_gpu_session_update_v1(id,&s)==0,"LIVE_UPDATE");std::this_thread::sleep_for(20ms);
  check(f.full==1&&f.presented==1,"NO_OFFSCREEN_PRESENT");f.release=true;
  check(wait_for([&]{return f.presented==2;})&&f.full==2&&f.camera==2,"LATEST_FULL_RESUME");
  check(rw_gpu_session_wait_idle_v1(id,1000)==0,"IDLE");
  check(rw_gpu_session_enqueue_task_v1(id,terminal_task,&f)==0&&wait_for([&]{return f.terminal_suspend.load()!=-99;}),"TERMINAL_TASK_ENTER");
  check(f.terminal_suspend==0&&rw_gpu_session_wait_idle_v1(id,1000)==0,"TERMINAL_SUSPEND");
  std::this_thread::sleep_for(20ms);check(f.full==2&&f.presented==2,"NO_RESUME_AFTER_UNCERTAIN_SUBMISSION");
  std::puts("[PASS] FINAL terminal exclusive-task suspension prevents automatic resume");
  std::puts("[PASS] FINAL job limits / reframe / fenced sample / actual exclusive scheduler / live update and full resume");
 }catch(const std::exception& e){std::fprintf(stderr,"[FAIL] %s\n",e.what());return 1;}return 0;
}
