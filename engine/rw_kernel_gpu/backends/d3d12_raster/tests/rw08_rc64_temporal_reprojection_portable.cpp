#include "../rw_raster_temporal_reprojection.h"
#include <cassert>
#include <cmath>
using namespace rw_raster_temporal_reprojection;
int main(){
 const auto p=previous_pixel({55.5f,60.5f},{2.f,-3.f},{0.25f,-0.25f},{-0.25f,0.25f});
 assert(std::fabs(p.x-53.f)<0.0001f && std::fabs(p.y-64.f)<0.0001f);
 assert(accepts(.5f,.501f,{0,0},{50,50},946,550,false,1));
 assert(!accepts(.5f,.60f,{0,0},{50,50},946,550,false,1));
 assert(!accepts(.5f,.5f,{65504,0},{50,50},946,550,false,1));
 assert(!accepts(.5f,.5f,{0,0},{-1,50},946,550,false,1));
 assert(!accepts(.5f,.5f,{0,0},{50,50},946,550,true,.75f));
 assert(accepts(.5f,.5f,{0,0},{50,50},946,550,true,1.f));
 return 0;
}
