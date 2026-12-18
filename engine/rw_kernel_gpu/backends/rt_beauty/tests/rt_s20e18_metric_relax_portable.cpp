// S20E_18: pure C++ metric RELAX QA152/QA148 contract fixture.
// GPU/NRD vendor dependencies are deliberately absent.
#include "../rt6_nrd_metric_space.h"
#include "../rw_rt_reconstruction_contract.h"
#include "../rw_rt_subpixel_contract.h"
#include "../rt6_mean_temporal_policy.h"
#include <array>
#include <cmath>
#include <cassert>
#include <cstdio>
namespace unit=rw_rt6_nrd_metric_space;
static bool eq(float a,float b,float eps=1.0e-5f){return std::fabs(a-b)<eps;}
struct Vec4{float x,y,z,w;};
static Vec4 transform(const float*m,Vec4 v){
 return {m[0]*v.x+m[4]*v.y+m[8]*v.z+m[12]*v.w,
         m[1]*v.x+m[5]*v.y+m[9]*v.z+m[13]*v.w,
         m[2]*v.x+m[6]*v.y+m[10]*v.z+m[14]*v.w,
         m[3]*v.x+m[7]*v.y+m[11]*v.z+m[15]*v.w};
}
int main(){
 static_assert(unit::kProductionCandidateQa==152);
 static_assert(unit::kProductionCandidateProbe==unit::kProbe);
 static_assert(rw_rt_reconstruction::from_view(152)==rw_rt_reconstruction::Backend::Relax);
 assert(unit::metric_matrices(9)&&unit::metric_depth_and_range(9));
 assert(!unit::is_forensic(0)&&unit::is_forensic(9));
 assert(eq(unit::denoising_range(9),500.f));
 assert(eq(unit::denoising_range(0),500000.f));
 // x/z perspective projection, standard clip.w = +viewZ.
 float view[16]{1,0,0,0, 0,1,0,0, 0,0,1,0, 13,27,250,1};
 float proj[16]{1.3f,0,0,0, 0,1.7f,0,0, 0,0,1.001f,1, 0,0,-10,0};
 const auto a=transform(proj,transform(view,{18.f,50.f,500.f,1.f}));
 assert(unit::standard_projection(proj));
 unit::convert(view,proj);
 assert(unit::standard_projection(proj));
 assert(eq(proj[11],1.f)&&eq(proj[15],0.f));
 const auto b=transform(proj,transform(view,{.018f,.050f,.500f,1.f}));
 assert(eq(a.x/a.w,b.x/b.w)&&eq(a.y/a.w,b.y/b.w)&&eq(a.z/a.w,b.z/b.w));
 // Orthographic unit conversion maintains NDC and W=1.
 float ov[16]{1,0,0,0, 0,1,0,0, 0,0,1,0, 30,1,20,1};
 float op[16]{.01f,0,0,0, 0,.015f,0,0, 0,0,.003f,0, 0,0,-.2f,1};
 const auto c=transform(op,transform(ov,{2.f,3.f,300.f,1.f}));
 assert(unit::standard_projection(op));
 unit::convert(ov,op);
 assert(unit::standard_projection(op));
 const auto d=transform(op,transform(ov,{.002f,.003f,.300f,1.f}));
 assert(eq(c.x/c.w,d.x/d.w)&&eq(c.y/c.w,d.y/d.w)&&eq(c.z/c.w,d.z/d.w));
 assert(eq(op[15],1.f));
 // Missing geometry must remain farther than both vendors' configured range.
 assert(1000.f>unit::denoising_range(9)); // metric sky sentinel
 assert(1000000.f>unit::denoising_range(0)); // millimetre sky sentinel
 assert(rw_rt6_mean_temporal::mean_aov_view(152));
 assert(rw_rt6_mean_temporal::must_restart_nrd(152,0));
 assert(!rw_rt6_mean_temporal::must_restart_nrd(152,3));
 assert(rw_rt_subpixel::enabled(152));
 std::puts("[PASS] S20E18 QA148/QA152 coherent metric matrix/depth/hit-distance policy; W and NDC invariant, history epoch and sky sentinel");
}
