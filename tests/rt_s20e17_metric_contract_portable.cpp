// S20E17 portable metric-contract A/B: no NRD, HLSL, Windows dependencies.
#include "../engine/rw_kernel_gpu/backends/rt_beauty/rt6_nrd_metric_space.h"
#include <cassert>
#include <cstdio>
using namespace rw_rt6_nrd_metric_space;
int main(){
  // 149: all-mm baseline; 150: matrix-only m; 151: depth+range-only m;
  // 148: fully coherent m. No accidental 1,000x depth clipping.
  assert(!metric_matrices(12u)&&!metric_depth_and_range(12u));
  assert(is_forensic(12u)&&!is_forensic(0u));
  assert(metric_matrices(9u)&&metric_depth_and_range(9u));
  assert(metric_matrices(10u)&&!metric_depth_and_range(10u));
  assert(!metric_matrices(11u)&&metric_depth_and_range(11u));
  assert(denoising_range(12u)==500000.0f);
  assert(denoising_range(9u)==500.0f);
  assert(denoising_range(10u)==500000.0f);
  assert(denoising_range(11u)==500.0f);
  // old error: 1,000mm incorrectly compared to 500m -> red/out-of-range.
  const float cylinderViewZmm=1000.0f;
  assert(cylinderViewZmm>denoising_range(9u));
  assert(cylinderViewZmm*kMillimetresToMetres<denoising_range(9u));
  assert(cylinderViewZmm<denoising_range(0u));
  std::puts("[PASS] S20E17 independent unit policies and old QA148 mismatch reproduced");
}
