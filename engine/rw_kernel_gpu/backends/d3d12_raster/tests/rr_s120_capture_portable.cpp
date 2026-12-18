#include "../rw_rr_capture_math.h"
#include "../rw_raster_nvidia_frame_policy.h"
#include <cassert>
#include <string_view>
#include "../rw_gpu_recording_transaction.h"
int main(){using namespace rw_rr_capture;
 // Simulate the exact clean acquisition used by draw and Grid/Overlay.
 rw_gpu_recording::Transaction tx;
 assert(!abandoned_recording_capture_error(false,tx.in_flight()));
 unsigned captured=0;uint64_t fence=0;
 for(unsigned n=0;n<frames;++n){
   assert(!abandoned_recording_capture_error(false,tx.in_flight()));
   tx.begin();tx.close();tx.submitted();tx.fenced(++fence);++captured;
   for(int overlay=0;overlay<2;++overlay){
     assert(!abandoned_recording_capture_error(false,tx.in_flight()));
     tx.begin();tx.close();tx.submitted();tx.fenced(++fence);
   }
 }
 assert(captured==frames);
 tx.begin();assert(std::string_view(abandoned_recording_capture_error(true,tx.in_flight()))=="FAILED_ABANDONED_RECORDING");tx.discard();
 tx.begin();tx.close();tx.submitted();assert(std::string_view(abandoned_recording_capture_error(false,tx.in_flight()))=="FAILED_SUBMISSION_UNCERTAIN");
 auto r=region(593,543,false,50,50);assert(r.w==128&&r.h==128&&r.x==232&&r.y==207);
 auto e=region(80,90,false,100,100);assert(e.x==0&&e.y==0&&e.w==80&&e.h==90);
 auto out=mapped(r,593,543,890,814);assert(out.x+out.w<=890&&out.y+out.h<=814);
 auto f=mapped(region(593,543,true,0,0),593,543,890,814);assert(f.w==890&&f.h==814);
 assert(half(0x3c00)==1&&half(0xbc00)==-1&&half(0)==0&&half(1)>0&&std::isinf(half(0x7c00)));
 MotionStats s;s.add(3,4);s.add(0,0);assert(s.count==2&&s.max==5&&std::abs(s.rms()-std::sqrt(12.5))<1e-8);s.add(NAN,0);assert(s.nonfinite==1);
 for(float j:{-.375f,.25f}){assert(geometric_motion(20.5f+j,20.5f,j)==0);assert(geometric_motion(20.5f+j+3,20.5f,j)==3);assert(geometric_motion(20.5f+j-2,20.5f,j)==-2);}
 for(float j:{-.49f,-.125f,0.f,.25f,.49f}){
   const auto sdk=rw_raster_nvidia::rr_sdk_jitter(j,-j);
   assert(sdk.x==-j&&sdk.y==j);
   // Projected raw shift = -J; compensation subtracts the SDK displacement.
   assert(std::abs((-j-sdk.x)*1.5f)<1e-6f);
 }
 const auto scale=rw_raster_nvidia::sdk_motion_scale(100,50);assert(std::abs((-3.f)*scale.x-.03f)<1e-6&&std::abs(2.f*scale.y+.04f)<1e-6);
}
