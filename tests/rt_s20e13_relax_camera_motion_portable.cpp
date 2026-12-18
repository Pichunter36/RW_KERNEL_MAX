// S20E13 / portable mock: NVIDIA CommonSettings camera-only world-motion A/B.
#include <cassert>
#include <cmath>
#include <cstdint>
#include "../engine/rw_kernel_gpu/backends/rt_beauty/rt6_nrd_camera_motion_probe.h"
#include "../engine/rw_kernel_gpu/backends/rt_beauty/rt6_relax_spatial_probe.h"
#include "../engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_reconstruction_contract.h"
struct MockCommonSettings {
    float motionVectorScale[3]={-1.f,-1.f,-1.f};
    float motionVectorBias[3]={5.f,5.f,5.f};
    bool isMotionVectorInWorldSpace=false;
};
struct MockRelaxSettings {
    float specularPrepassBlurRadius=50.f;
    uint32_t atrousIterationNum=5u;
    uint32_t diffuseMaxAccumulatedFrameNum=30u;
    uint32_t specularMaxAccumulatedFrameNum=30u;
};
int main(){
 namespace m=rw_rt6_nrd_camera_motion;
 namespace s=rw_rt6_relax_spatial_probe;
 assert(s::valid(8u) && !s::valid(9u));
 assert(m::enabled(8u) && !m::enabled(0u) && !m::enabled(5u));
 MockCommonSettings normal{};
 m::apply(normal,0u,800u,600u);
 assert(std::abs(normal.motionVectorScale[0]-1.f/800.f)<1.e-9f);
 assert(std::abs(normal.motionVectorScale[1]-1.f/600.f)<1.e-9f);
 assert(normal.motionVectorScale[2]==0.f);
 assert(!normal.isMotionVectorInWorldSpace);
 assert(normal.motionVectorBias[0]==5.f); // ordinary SDK defaults untouched
 MockCommonSettings camera{};
 m::apply(camera,8u,800u,600u);
 assert(camera.isMotionVectorInWorldSpace);
 for(int i=0;i<3;i++)assert(camera.motionVectorScale[i]==0.f && camera.motionVectorBias[i]==0.f);
 MockRelaxSettings r{};
 s::apply(8u,r);
 assert(r.atrousIterationNum==5u && r.diffuseMaxAccumulatedFrameNum==30u && r.specularMaxAccumulatedFrameNum==30u);
 assert(rw_rt_reconstruction::from_view(147u)==rw_rt_reconstruction::Backend::Relax);
 assert(rw_rt_reconstruction::from_view(105u)==rw_rt_reconstruction::Backend::Reblur);
 assert(rw_rt_reconstruction::from_view(106u)==rw_rt_reconstruction::Backend::RwSpatial);
}
