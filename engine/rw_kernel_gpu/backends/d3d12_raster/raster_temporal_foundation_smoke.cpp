// Portable VS4-AA1/A test; no D3D12 headers, executable on Linux and MSVC.
#include "rw_raster_temporal_foundation.h"
#include <cassert>
#include <cmath>
#include <cstdio>
using namespace rw_raster_temporal;
static FrameInput base(){
 FrameInput f{}; f.render={1920,1080};f.output={1920,1080};
 f.scene_revision=7;f.geometry_signature=123;f.appearance_signature=567;f.view_mode=10;
 for(int i=0;i<4;++i)f.view_projection[4*i+i]=1.0f;
 return f;
}
int main(){
 Tracker t;FrameInput f=base();
 auto a=t.plan(f);
 assert(!a.previous_camera_valid && a.reset==Reset::FirstFrame);
 assert(std::abs(a.jitter_px[0])<1e-6f);
 assert(std::abs(a.jitter_px[1]+1.f/6.f)<1e-6f);
 assert(std::abs(a.jitter_ndc[1]-1.0f/3240.0f)<1e-7f);
 assert(std::abs(a.jittered_vp[12]-a.jitter_ndc[0])<1e-7f);
 assert(std::abs(a.jittered_vp[13]-a.jitter_ndc[1])<1e-7f);
 // Planning twice without a successful commit MUST NOT change frame sequence.
 assert(t.plan(f).sequence==0);
 t.commit(f,a);assert(t.committed_frames()==1);
 auto b=t.plan(f);assert(b.previous_camera_valid&&b.reset==Reset::None);
 assert(b.previous_vp==f.view_projection);assert(b.sequence==1);
 // Small camera orbit preserves previous UNJITTERED camera.
 auto moved=f;moved.view_projection[12]=0.1f;
 auto c=t.plan(moved);assert(c.previous_camera_valid&&c.reset==Reset::None);
 assert(c.previous_vp[12]==0.f && c.current_vp[12]==0.1f);
 t.commit(moved,c);
 auto cut=moved;cut.view_projection[12]=3.f;
 auto cut_plan=t.plan(cut);
 assert(cut_plan.reset==Reset::CameraDiscontinuity && cut_plan.sequence==0);
 assert(std::abs(cut_plan.jitter_px[0])<1e-6f);
 auto resized=moved;resized.render.width=1280;
 assert(t.plan(resized).reset==Reset::Resize);
 auto outres=moved;outres.output.width=2048;
 assert(t.plan(outres).reset==Reset::Resize);
 auto geom=moved;geom.geometry_signature++;
 assert(t.plan(geom).reset==Reset::GeometryOrInstances);
 auto light=moved;light.appearance_signature++;
 assert(t.plan(light).reset==Reset::Appearance);
 auto revision=moved;revision.scene_revision++;
 assert(t.plan(revision).reset==Reset::SceneRevision);
 auto technical=moved;technical.view_mode=1;
 assert(t.plan(technical).reset==Reset::ViewMode);
 auto invalid=moved;invalid.view_projection.fill(0.f);
 assert(t.plan(invalid).reset==Reset::InvalidCamera);
 // Do not advance history after an invalid frame/explicit cancel.
 t.reset();assert(t.plan(moved).reset==Reset::Explicit);
 auto d=t.plan(moved);t.commit(moved,d);
 assert(t.plan(moved).reset==Reset::None);
 // Perspective: offset is multiplied by clip.w, not simply added to translation.
 auto persp=base();persp.view_projection[3]=0.003f;
 auto j=jitter_projection(persp.view_projection,{0.2f,-0.15f});
 assert(std::abs(j[0]-(persp.view_projection[0]+.2f*persp.view_projection[3]))<1e-7f);
 assert(std::abs(j[1]-(persp.view_projection[1]-.15f*persp.view_projection[3]))<1e-7f);
 // Halton is always bounded by half a render pixel.
 for(uint32_t i=0;i<1024;++i){auto p=jitter_px(i);assert(std::abs(p[0])<=.5f&&std::abs(p[1])<=.5f);}
 std::puts("[PASS] RW08_RC56_VS4_AA1A_TEMPORAL_FOUNDATION_PORTABLE");
}
