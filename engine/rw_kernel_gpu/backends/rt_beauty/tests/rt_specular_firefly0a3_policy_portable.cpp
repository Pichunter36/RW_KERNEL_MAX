#include "../rt_specular_firefly0a3_policy.h"
#include "../rt6_relax_spatial_probe.h"
#include "../rt6_nrd_camera_motion_probe.h"
#include "../rt6_nrd_metric_space.h"
#include "../rt_aa0e3_lane_policy.h"
#include <cassert>
#include <cstdint>
struct Relax {bool enableAntiFirefly=false;float specularPrepassBlurRadius=50.0f;
 uint32_t atrousIterationNum=5u,diffuseMaxAccumulatedFrameNum=32u,specularMaxAccumulatedFrameNum=32u;};
struct Common {float motionVectorScale[3]{};float motionVectorBias[3]{};bool isMotionVectorInWorldSpace=false;};
int main(){using namespace rw_rt_specular_firefly0a3;
 for(uint32_t qa=0;qa<157u;++qa){
  const uint32_t probe=select_probe(true,qa,0u);
  assert(probe==14u);
  assert(rw_rt6_relax_spatial_probe::valid(probe));
  assert(baseline_probe(probe)==13u);
  assert(rw_rt6_nrd_metric_space::metric_matrices(baseline_probe(probe)));
  assert(rw_rt6_nrd_metric_space::metric_depth_and_range(baseline_probe(probe)));
  Relax r{};rw_rt6_relax_spatial_probe::apply(baseline_probe(probe),r);
  r.enableAntiFirefly=enable_antifirefly(probe);
  assert(r.enableAntiFirefly);
  assert(r.atrousIterationNum==5u);
  Common c{};rw_rt6_nrd_camera_motion::apply(c,baseline_probe(probe),1920u,1080u);
  assert(c.motionVectorScale[2]==1.0f);
 }
 assert(select_probe(false,156u,9u)==9u);
 assert(!rw_rt_aa0e3::candidate(156u));
 assert(rw_rt_aa0e3::temporal_lane(156u));
}
