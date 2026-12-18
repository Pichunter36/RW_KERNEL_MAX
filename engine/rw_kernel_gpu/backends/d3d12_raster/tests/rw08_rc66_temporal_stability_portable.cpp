// RC66: compile with GCC/Clang/MSVC. Mirrors HLSL quality acceptance gates.
#include "../rw_raster_temporal_stability.h"
#include <cassert>
#include <cmath>
#include <limits>
using namespace rw_raster_temporal_stability;
int main(){
 Evidence e{};
 e.depth=0.5f;e.coverage=1.f;e.alpha=1.f;e.history_support=1.f;
 e.local_support=9.f;e.current_luma=e.history_luma=e.local_mean_luma=
     e.bounded_history_luma=0.2f;e.local_variance=0.001f;
 e.current={0.2f,0.2f,0.2f};e.history=e.current;
 assert(std::fabs(history_weight(e)-0.72f)<0.00001f);
 e.motion_px=10.f;assert(history_weight(e)<0.15f);
 e.motion_px=0.f;e.motion_divergence=3.f;assert(history_weight(e)==0.f);
 e.motion_divergence=0.f;e.alpha=0.9f;assert(history_weight(e)==0.f);
 e.alpha=1.f;e.coverage=0.5f;assert(history_weight(e)==0.f);
 e.coverage=1.f;e.history_support=0.49f;assert(history_weight(e)==0.f);
 e.history_support=1.f;e.local_support=2.f;assert(history_weight(e)==0.f);
 e.local_support=9.f;e.history={0.2f,0.33f,0.12f};assert(history_weight(e)==0.f); // chroma
 e.history=e.current;e.history_luma=0.4f;assert(history_weight(e)==0.f); // reactive
 e.history_luma=0.2f;e.bounded_history_luma=0.5f;assert(history_weight(e)==0.f); // variance
 e.bounded_history_luma=0.2f;e.depth=1.f;assert(history_weight(e)==0.f);
 e.depth=0.5f;e.motion_divergence=std::numeric_limits<float>::quiet_NaN();
 assert(history_weight(e)==0.f);
 return 0;
}
