// GPU-independent NRD scale/space contract, not DXC or RTX proof.
#include "../rt6_nrd_camera_motion_probe.h"
#include "../rt6_nrd_metric_space.h"
#include "../rt6_relax_spatial_probe.h"
#include <cassert>
#include <cmath>
#include <cstdio>
struct Common {
 float motionVectorScale[3]{},motionVectorBias[3]{};
 bool isMotionVectorInWorldSpace=false;
};
int main(){
 using rw_rt6_nrd_camera_motion::apply;
 using namespace rw_rt6_nrd_metric_space;
 static_assert(kInteractive25DMotionProbe==13u);
 static_assert(rw_rt6_relax_spatial_probe::valid(13u));
 assert(metric_matrices(13u)&&metric_depth_and_range(13u));
 assert(std::abs(denoising_range(13u)-500.0f)<1.e-4f);
 Common interactive{};apply(interactive,13u,1000u,500u);
 assert(!interactive.isMotionVectorInWorldSpace);
 assert(std::abs(interactive.motionVectorScale[0]-0.001f)<1.e-6f);
 assert(std::abs(interactive.motionVectorScale[1]-0.002f)<1.e-6f);
 assert(interactive.motionVectorScale[2]==1.0f);
 // old = new + MV, xyz in metres after the scaling stage.
 const float prevMm=3140.f,currentMm=3010.f;
 const float encodedDepthDelta=(prevMm-currentMm)*0.001f;
 assert(std::abs((currentMm*0.001f+encodedDepthDelta)-prevMm*0.001f)<1.e-5f);
 Common progressive{};apply(progressive,9u,1000u,500u);
 assert(progressive.motionVectorScale[2]==0.0f);
 Common cameraOnly{};apply(cameraOnly,8u,1000u,500u);
 assert(cameraOnly.isMotionVectorInWorldSpace);
 assert(cameraOnly.motionVectorScale[0]==0.0f&&cameraOnly.motionVectorScale[1]==0.0f&&cameraOnly.motionVectorScale[2]==0.0f);
 std::puts("[PASS] RT_INTERACTIVE_0D 2.5D old-new pixel/depth, metric, progressive isolation");
}
