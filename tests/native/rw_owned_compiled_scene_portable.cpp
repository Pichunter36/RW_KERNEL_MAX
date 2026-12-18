#include "../../engine/rw_kernel_gpu/runtime/dcomp/rw_owned_compiled_material.h"
#include <cassert>
#include <cstdio>
using namespace rw_compiled_material;
using namespace rw_typed_texture;
int main(){
 constexpr uint32_t test_formats[]={14,11,11,11,12,14},encodings[]={2,3,3,3,7,2},semantics[]={1,5,4,15,9,3};
 TextureHeader headers[6]{};Layout layouts[6]{};uint8_t keys[6][32]{},hash[32]={9};
 std::vector<uint8_t> bytes[6];Image images[6]{};RwRasterMaterialInstanceV8 maps[3]{};uint64_t tight=0,copy=0;
 const RwRasterMaterialMapV8 none{{UINT32_MAX,0.f,0u,1.f,0.f,1.f,0.f,0.f,0.f,0u},0.f};
 for(uint32_t i=0;i<6;++i){
  assert(plan_layout(test_formats[i],12,8,1ull<<20,1ull<<20,layouts[i]));auto& l=layouts[i];
  headers[i]={carrier_version,sizeof(TextureHeader),test_formats[i],encodings[i],12,8,l.count,0,l.tight_bytes,{1}};
  bytes[i].resize(size_t(l.tight_bytes),uint8_t(i+1u));keys[i][0]=uint8_t(i+1);
  images[i]={{sizeof(rw_artifact_ffi::Request),rw_artifact_ffi::version,&headers[i],l.mips,l.count,0,bytes[i].data(),l.tight_bytes,keys[i],hash,1ull<<20,1ull<<20,1ull<<20,1ull<<20},semantics[i],0};
  maps[0].slots[i]={{i,100.f,i==4?1u:0u,0.5f,0.f,1.f,0.f,0.f,0.f,0u},50.f};maps[1].slots[i]=maps[0].slots[i];maps[2].slots[i]=none;
  tight+=l.tight_bytes;copy+=l.copy_bytes;
 }
 Request req{sizeof(Request),version,6,3,images,maps,tight,copy};assert(admit(req));
 using rw_owned_compiled_material::Snapshot;using rw_owned_compiled_material::View;
 const auto first=Snapshot::capture(req);assert(first->images.size()==6);assert(first->owner_count==3&&first->legacy_rows.size()==3);
 maps[1].slots[0].repeat_v_mm=250.f;auto next=Snapshot::capture(req,first.get());
 for(size_t i=0;i<6;++i)assert(first->images[i]==next->images[i]);
 assert(first->legacy_rows[1].maps.slots[0].repeat_v_mm==50.f);assert(next->legacy_rows[1].maps.slots[0].repeat_v_mm==250.f);
 bytes[0][0]=99;const auto changed=Snapshot::capture(req,next.get());assert(changed->images[0]!=next->images[0]);
 assert(first->images[0]->payload[0]==1);assert(changed->images[0]->payload[0]==99);
 // No borrowed Rust pointers survive capture, including key, mips and mapping.
 for(uint32_t i=0;i<6;++i){bytes[i].clear();keys[i][0]=0;headers[i].width=0;maps[0].slots[i]=none;}
 const View final(first.get());assert(final.get()&&admit(*final.get()));assert(final.get()->image_count==6);assert(final.get()->instance_count==3);
 assert(final.get()->maps[0].slots[3].v7.image_index==3);assert(final.get()->images[0].artifact.payload[0]==1);
 const View live(first.get(),false);assert(live.get()&&admit(*live.get()));assert(live.get()->image_count==4);assert(live.get()->maps[0].slots[3].v7.image_index==UINT32_MAX);
 assert(live.get()->maps[0].slots[5].v7.image_index==UINT32_MAX);assert(live.get()->maps[0].slots[4].v7.image_index==3);
 assert(live.get()->images[3].semantic==9);assert(live.get()->maps[0].slots[4].v7.channel==1u);assert(final.get()->maps[0].slots[4].v7.channel==1u);assert(final.get()->maps[0].slots[4].v7.image_index==4);
 bool rejected=false;try{(void)Snapshot::capture(req);}catch(const std::runtime_error&){rejected=true;}assert(rejected);
 const View empty(nullptr);assert(!empty.get());
 // Exact record equality: mapping-only change must update GPU records.
 const View next_view(next.get());rw_material_repeat_axes::ExecutionKey k;k.capture(final.get()->maps,3);assert(k.matches_compiled(final.get()->maps,3));assert(!k.matches_compiled(next_view.get()->maps,3));
 std::puts("[PASS] TA.2e immutable compiled snapshot, exact sharing, independent FINAL pin, RT slot projection, invalid ingress and record reuse");
}
