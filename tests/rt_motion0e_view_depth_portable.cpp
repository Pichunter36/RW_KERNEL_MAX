// Compile with standard C++17. No DirectX, driver or NRD headers.
#include "../engine/rw_kernel_gpu/backends/rt_beauty/rt_motion0e_guide_contract.h"
#include <cassert>
#include <cmath>
#include <cstdint>
using namespace rw_rt_motion0e;
struct alignas(16) Prev{float previousModel[16]{};uint32_t historyValid=0,padding[3]{};};
static_assert(sizeof(Prev)==80,"t6 structured stride");
static bool near(float a,float b){return std::fabs(a-b)<1.e-5f;}
int main(){
 const float identity[16]={1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1};
 Prev p{};publish_previous_camera(p,identity,true);assert(p.historyValid==1);
 assert(near(p.previousModel[10],1.f));
 // World units mm, positive camera forward +Z (perspective or orthographic).
 float prevWorld[4]={0,0,2500,1};float dz=0;
 assert(depth_delta_m(p.previousModel,prevWorld,2500,dz)&&near(dz,0));
 assert(depth_delta_m(p.previousModel,prevWorld,2000,dz)&&near(dz,0.5f));
 assert(depth_delta_m(p.previousModel,prevWorld,3000,dz)&&near(dz,-0.5f));
 // Old camera moved +1m along the look axis: old view origin is -1000.
 float oldView[16]={1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,-1000,1};
 publish_previous_camera(p,oldView,true);
 assert(depth_delta_m(p.previousModel,prevWorld,1500,dz)&&near(dz,0));
 assert(depth_delta_m(p.previousModel,prevWorld,1000,dz)&&near(dz,0.5f));
 assert(!depth_delta_m(p.previousModel,prevWorld,0.f,dz));
 // Invalid epoch must not leak stale view or report history.
 publish_previous_camera(p,oldView,false);
 assert(p.historyValid==0);assert(near(p.previousModel[10],0.f));
 return 0;
}
