#include "../rt_studio0a_temporal_policy.h"
#include "../rt3d_temporal_policy.h"
#include <cassert>
#include <cstdint>
int main(){
 using namespace rw_rt_studio0a;
 for(unsigned i=0;i<4u;++i){
  const bool interactive=(i&1u)!=0;
  const bool confidence=(i&2u)!=0;
  // All combinations except Interactive+confidence must keep baseline reset.
  assert(camera_rig_changes_static_epoch(true,false,interactive,153u,confidence)==!(interactive&&confidence));
 }
 assert(camera_rig_changes_static_epoch(true,false,true,0u,true));
 assert(camera_rig_changes_static_epoch(true,false,true,154u,true));
 assert(!camera_rig_changes_static_epoch(true,true,true,153u,true));
 assert(!camera_rig_changes_static_epoch(false,false,true,153u,true));
 rw_rt3d::TemporalHistory mainHistory, testHistory;
 auto a=mainHistory.plan(0x112u,true);assert(a.resetNrd);mainHistory.commit(0x112u,a);
 auto b=mainHistory.plan(0x224u,true);assert(b.resetNrd); // legacy follow: changed camera hash
 auto c=testHistory.plan(0x112u,true);assert(c.resetNrd);testHistory.commit(0x112u,c);
 auto d=testHistory.plan(0x112u,true);assert(!d.resetNrd); // TEST: same physical hash, reproject
 auto e=testHistory.plan(0x113u,true);assert(e.resetNrd); // authored rig edit
 auto f=testHistory.plan(0x112u,false);assert(f.resetNrd); // invalid motion
 return 0;
}
