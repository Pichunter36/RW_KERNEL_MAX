#include "../rw_raster_rt_dlaa_stability.h"
#include <cassert>
int main(){
 rw_raster_nvidia::CameraState c{};
 for(unsigned i=0;i<16;++i){c.current_view[i]=c.previous_view[i]=
    c.current_projection[i]=c.previous_projection[i]=i%5==0?1.f:0.f;}
 rw_raster_temporal_velocity::FrameInput frame{};
 rw_raster_temporal_velocity::InstanceInput obj{};
 obj.history_valid=true;
 for(unsigned i=0;i<16;++i)obj.current_mvp[i]=obj.previous_mvp[i]=i%5==0?1.f:0.f;
 frame.instances.push_back(obj);
 using rw_raster_rt_dlaa_stability::allow_subpixel_jitter;
 assert(allow_subpixel_jitter(&c,&frame));
 c.current_view[12]=0.25f;assert(!allow_subpixel_jitter(&c,&frame));
 c.current_view[12]=0.f;frame.instances[0].current_mvp[12]=0.2f;
 assert(!allow_subpixel_jitter(&c,&frame));
 frame.instances[0].current_mvp[12]=0.f;frame.instances[0].history_valid=false;
 assert(!allow_subpixel_jitter(&c,&frame));
 frame.instances[0].history_valid=true;c.reset=true;
 assert(!allow_subpixel_jitter(&c,&frame));
 c.reset=false;assert(!allow_subpixel_jitter(nullptr,&frame));
 assert(!allow_subpixel_jitter(&c,nullptr));
 assert(allow_subpixel_jitter(&c,&frame));
}
