// LIGHT-3 native portable coverage: ABI, typed user emitters, list count, parity.
#include "../rt6_studio_gpu_compat.h"
#include <cassert>
#include <cstdio>
using namespace rw_rt6;
int main(){
 assert(sizeof(RwRasterBeautyRequestRt6V5)==224u);
 assert(sizeof(RwRasterBeautyRequestRt6V6)==240u);
 assert(sizeof(RwRasterStudioUserLightV1)==64u);
 RwRasterBeautyRequestRt6V6 b{};b.base.size=sizeof(b);b.base.abi_version=RW_RASTER_BEAUTY_RT6_V6;
 assert(rw_raster_beauty_header_compatible(&b.base));
 assert(rw_raster_beauty_rt6_v5(&b.base));
 assert(rw_raster_beauty_rt6_v6(&b.base));
 const Frame frame{{0,0,0},{0,0,200},{1,0,0},{0,1,0},{0,0,1},100};
 auto base=make_rig(frame);
 auto legacy=studio_to_gpu_list(base,{2.2f,.95f,1.35f});
 assert(legacy.lights.size()==3u);
 std::vector<rw_lighting_gpu::RectLight> empty=legacy.lights;
 append_user_studio_lights(empty,frame,nullptr,0);
 assert(empty.size()==legacy.lights.size()); // zero custom preserves list
 for(unsigned i=0;i<3;++i)assert(empty[i].centerHalfWidth==legacy.lights[i].centerHalfWidth);
 RwRasterStudioUserLightV1 user[5]{};
 for(auto& l:user){l.offset_intensity[3]=1.5f;l.color_width[0]=1.f;
   l.color_width[1]=.5f;l.color_width[2]=.25f;l.color_width[3]=1.f;
   l.height_reserved[0]=1.f;l.rotation_enabled[3]=1.f;}
 user[0].offset_intensity[0]=.5f;user[0].color_width[3]=2.f;
 user[1].rotation_enabled[3]=0.f;
 auto result=legacy.lights;append_user_studio_lights(result,frame,user,5);
 assert(result.size()==7u); // four active user lights + 3 protected system
 assert(result[3].centerHalfWidth[0]>legacy.lights[0].centerHalfWidth[0]);
 assert(result[3].centerHalfWidth[3]==legacy.lights[0].centerHalfWidth[3]*2.f);
 const auto packed=rw_lighting_gpu::make_list(std::move(result));
 assert(packed.metadata[0]==7u);
 try{append_user_studio_lights(empty,frame,user,254);assert(false);}catch(const std::runtime_error&){}
 std::puts("[PASS] LIGHT-3 V6: 240 B, 64 B emitters, 0/5, inactive filter, bounds, GPU list");
}
