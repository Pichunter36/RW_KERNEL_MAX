#include "../rw_rt_material_maps.h"
#include "../rw_rt_interactive_policy.h"
#include "../rt_int2_adaptive_primary_policy.h"
#include "../rt3d_temporal_policy.h"
#include <cassert>
#include <iostream>
int main(){
 using namespace rw_rt_material_maps;
 using namespace rw_rt_interactive;
 for(unsigned view=0;view<256;++view){
  const bool admitted=view==0||view==153||view==154||view==164||view==169;
  assert(relax_coat_view(true,view)==admitted);
  assert(!relax_coat_view(true,view,true));
  if(admitted){
   assert(rt_view(true,view));
   assert(eligible(Profile::Interactive,view,true,true));
   assert(!rw_rt_modes::reblur(view)&&!rw_rt_modes::rr(view));
   assert(rw_rt_int2::vendor_pack_qa(view)==153u);
   assert(raygen_qa_selector(Profile::Interactive,84.25f)==86.f);
  }
 }
 // Existing immutable V6 projection is the actual native slot gate.
 RwRasterMaterialInstanceV6 instance{};
 for(auto& slot:instance.slots)slot.image_index=RW_RASTER_BASE_COLOR_NONE;
 instance.slots[0].image_index=0u;instance.slots[3].image_index=1u;
 instance.slots[3].repeat_mm=123.f;
 for(unsigned view:{0u,153u,154u,164u,169u,165u,168u,170u,175u}){
  const auto projected=project(instance,relax_coat_view(true,view));
  assert(projected.slots[0].image_index==0u);
  if(relax_coat_view(true,view))assert(projected.slots[3].image_index==1u&&projected.slots[3].repeat_mm==123.f);
  else assert(projected.slots[3].image_index==RW_RASTER_BASE_COLOR_NONE);
 }
 // Actual temporal policy: stable content keeps history, material epoch change
 // resets history even with valid motion; no commit before fenced completion.
 rw_rt3d::TemporalHistory history;
 const auto first=history.plan(1u,true);assert(first.resetNrd);
 history.commit(1u,first);
 const auto stable=history.plan(1u,true);assert(!stable.resetNrd&&stable.nrdFrameIndex==1u);
 const auto changed=history.plan(2u,true);assert(changed.resetNrd&&!changed.allowMotion);
 assert(!history.plan(1u,true).resetNrd); // uncommitted change does not replace history
 history.commit(2u,changed);assert(history.plan(1u,true).resetNrd);
 std::cout<<"[PASS] S168 interactive RELAX selector isolation, V6 projection, metric current-sample pack, temporal epoch policy\n";
}
