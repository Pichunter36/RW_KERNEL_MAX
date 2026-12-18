#include "rw_final_texture_packet.h"
#include <cassert>
#include <memory>
struct Owned {uint32_t width=1,height=1,mip_count=1;std::vector<uint8_t> bytes=std::vector<uint8_t>(256);};
struct Snapshot {std::vector<Owned> images;std::vector<RwRasterMaterialInstanceV7> maps;};
int main(){
 using rw_final_texture_packet::View;
 const Snapshot empty{};const View noMaps(empty.images,empty.maps,2);assert(noMaps.get()==nullptr);
 auto current=std::make_shared<Snapshot>();current->images.resize(2);current->maps.resize(2);
 for(auto& m:current->maps)for(auto& s:m.slots)s={UINT32_MAX,0,0};
 current->maps[0].slots[0]={0,100,0};current->maps[0].slots[1]={1,200,1};
 current->maps[0].slots[2]={1,300,2};current->maps[1].slots[4]={1,400,0,.25f,0.f,0.f,1.f,.25f,-.5f,2u};
 // Separate coat-only asset, plus a packed asset also referenced by live normal/roughness.
 current->images.resize(3);
 current->maps[0].slots[3]={2,600,2,-.5f,.75f,0.f,1.f,.25f,-.5f,2u};
 current->maps[1].slots[3]={1,120,1};
 current->images[0].bytes[0]=23;
 std::shared_ptr<const Snapshot> source=current;
 const View job(source->images,source->maps,2);
 auto* set=job.get();assert(set&&set->image_count==3&&set->instance_count==2);
 assert(set->maps==source->maps.data()&&set->images[0].bytes==source->images[0].bytes.data());
 current=std::make_shared<Snapshot>(); // replaced live scene; source still pins exact bytes
 assert(job.get()==set&&set->images[0].bytes[0]==23&&set->maps[1].slots[4].repeat_mm==400&&set->maps[1].slots[4].factor==.25f&&set->maps[1].slots[4].sin_rotation==1.f&&set->maps[1].slots[4].offset_v==-.5f&&set->maps[1].slots[4].address_mode==2u);
 // Live packet drops only coat and its now-unreferenced image. Original
 // texture resource and map record stay unchanged for queued FINAL jobs.
 assert(!rw_rt_material_maps::supported(*set,2));assert(rw_rt_material_maps::supported(*set,2,true));
 const rw_final_texture_packet::LiveView live(*set);const auto* liveSet=live.get();
 assert(liveSet&&liveSet->image_count==2&&rw_rt_material_maps::supported(*liveSet,2));
 assert(liveSet->images[0].bytes==set->images[0].bytes&&liveSet->images[1].bytes==set->images[1].bytes);
 assert(liveSet->maps[0].slots[3].image_index==UINT32_MAX&&liveSet->maps[1].slots[3].image_index==UINT32_MAX);
 assert(liveSet->maps[0].slots[2].image_index==1&&liveSet->maps[1].slots[4].address_mode==2u);
 const auto projected=rw_rt_material_maps::project(set->maps[0],true);
 assert(projected.slots[3].image_index==2&&projected.slots[3].factor==-.5f&&projected.slots[3].bias==.75f&&projected.slots[3].address_mode==2u);
 assert(rw_rt_material_maps::project(set->maps[0]).slots[3].image_index==UINT32_MAX);
 assert(set->maps[0].slots[3].image_index==2&&set->maps[0].slots[3].repeat_mm==600);
 const rw_final_texture_packet::LiveView noChanges(*liveSet);assert(noChanges.get()==liveSet);
 Snapshot coatOnly;coatOnly.images.resize(1);coatOnly.maps.resize(1);
 for(auto& s:coatOnly.maps[0].slots)s={UINT32_MAX,0,0};
 coatOnly.maps[0].slots[3]={0,100,1};
 const View coatJob(coatOnly.images,coatOnly.maps,1);
 const rw_final_texture_packet::LiveView coatLive(*coatJob.get());assert(coatLive.get()==nullptr);
 assert(coatJob.get()->maps[0].slots[3].image_index==0);
 // Nontrivial remapping: the coat-only asset is before the live image.
 Snapshot mixed; mixed.images.resize(2);mixed.maps.resize(1);
 for(auto& s:mixed.maps[0].slots)s={UINT32_MAX,0,0};
 mixed.maps[0].slots[3]={0,100,1};mixed.maps[0].slots[4]={1,200,0};
 const View mixedJob(mixed.images,mixed.maps,1);
 const rw_final_texture_packet::LiveView mixedLive(*mixedJob.get());
 assert(mixedLive.get()->image_count==1&&mixedLive.get()->maps[0].slots[4].image_index==0&&mixedLive.get()->images[0].bytes==mixed.images[1].bytes.data());
 auto bad=source->maps;bad[0].slots[3]={3,100,0};
 bool rejected=false;try{const View invalid(source->images,bad,2);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
 rejected=false;try{const View invalid(source->images,source->maps,1);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
 rejected=false;try{const View invalid(empty.images,source->maps,2);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
}
