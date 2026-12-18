#include "rw_rt6_frame_telemetry.h"
#include <cassert>
#include <cstring>
#include <limits>
int main(){
 using namespace rw_rt6_telemetry;
 auto e=parse("RW_RASTER_PRESENT_READY;gpuBeautyMs=14.0;rt3dSamples=7;nrdFrameIndex=4;nrdHistoryReset=1;nrdGpuDispatches=22");
 assert(e.valid && e.rt_dispatch_samples==7 && e.nrd_frame_index==4 && e.nrd_history_reset==1);
 char buf[128]{};
 assert(append_to_prepare(buf,sizeof(buf),14.2,1.1,0.3,e));
 auto after=parse(buf);
 assert(after.valid && after.rt_dispatch_samples==7 && after.nrd_history_reset==1);
 assert(!parse("gpuBeautyMs=14.2;nrdFrameIndex=2;nrdHistoryReset=0").valid);
 assert(!parse("rt3dSamples=4294967296;nrdFrameIndex=2;nrdHistoryReset=0").valid);
 assert(!parse("rt3dSamples=1;nrdFrameIndex=2;nrdHistoryReset=2").valid);
 assert(!parse("fake_rt3dSamples=1;nrdFrameIndex=2;nrdHistoryReset=0").valid);
 assert(!parse("rt3dSamples=4x;nrdFrameIndex=2;nrdHistoryReset=0").valid);
 char tiny[10]{};assert(!append_to_prepare(tiny,sizeof(tiny),12,1,1,e));
 return 0;
}
