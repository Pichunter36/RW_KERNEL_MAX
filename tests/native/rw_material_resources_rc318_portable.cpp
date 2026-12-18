#include "../../engine/rw_kernel_gpu/runtime/dcomp/rw_owned_compiled_material.h"
#include "../../engine/rw_kernel_gpu/contracts/texture/rw_material_residency_plan.h"
#include "../../engine/rw_kernel_gpu/adapters/raster_dcomp/rw08_material_preview_geometry.h"
#include <cassert>
#include <cstdio>
using namespace rw_compiled_material;
using namespace rw_typed_texture;
int main(){
 constexpr uint32_t N=rw_material_resources::image_limit;
 static_assert(N==112&&rw_material_resources::rt_corner_register==125);
 constexpr uint32_t slots[]={0,1,2,4},test_formats[]={4,1,1,3},encodings[]={2,3,3,6},semantics[]={1,5,4,9};
 TextureHeader headers[N]{};Layout layouts[N]{};uint8_t keys[N][32]{},hash[32]={9};
 std::vector<uint8_t> bytes[N];Image images[N]{};std::vector<RwRasterMaterialInstanceV8> maps(100);
 const RwRasterMaterialMapV8 none{{UINT32_MAX,0.f,0u,1.f,0.f,1.f,0.f,0.f,0.f,0u},0.f};
 for(uint32_t i=0;i<N;++i){auto j=i%4;auto& l=layouts[i];assert(plan_layout(test_formats[j],12,8,1ull<<20,1ull<<20,l));
  headers[i]={carrier_version,sizeof(TextureHeader),test_formats[j],encodings[j],12,8,l.count,0,l.tight_bytes,{1}};bytes[i].resize(size_t(l.tight_bytes),uint8_t(i+1));keys[i][0]=uint8_t(i+1);
  images[i]={{sizeof(rw_artifact_ffi::Request),rw_artifact_ffi::version,&headers[i],l.mips,l.count,0,bytes[i].data(),l.tight_bytes,keys[i],hash,1ull<<20,1ull<<20,1ull<<20,1ull<<20},semantics[j],0};}
 auto make=[&](uint32_t count,uint32_t sets){for(uint32_t i=0;i<count;++i){for(auto& m:maps[i].slots)m=none;for(uint32_t j=0;j<4;++j)maps[i].slots[slots[j]]={{(i%sets)*4+j,100.f,0u,1.f,0.f,1.f,0.f,0.f,0.f,0u},60.f};}
 uint64_t tight=0,copy=0;for(uint32_t i=0;i<sets*4;++i){tight+=layouts[i].tight_bytes;copy+=layouts[i].copy_bytes;}return Request{sizeof(Request),version,sets*4,count,images,maps.data(),tight,copy};};
 for(uint32_t count:{10u,50u,100u}){auto r=make(count,1);assert(admit(r));assert(r.image_count==4);}
 for(uint32_t sets:{4u,5u,8u,9u,16u,17u,28u}){auto r=make(sets,sets);assert(admit(r));}
 auto r=make(100,28);assert(admit(r));using rw_owned_compiled_material::Snapshot;using rw_owned_compiled_material::View;
 auto first=Snapshot::capture(r);assert(first->images.size()==112);assert(first->owner_count==100&&first->legacy_rows.size()==100);maps[0].slots[0].v7.offset_u=.5f;auto changed=Snapshot::capture(r,first.get());for(uint32_t i=0;i<N;++i)assert(first->images[i]==changed->images[i]);assert(first->legacy_rows[0].maps.slots[0].v7.offset_u==0.f);assert(changed->legacy_rows[0].maps.slots[0].v7.offset_u==.5f);
 View full(first.get()),live(first.get(),false);assert(admit(*full.get())&&admit(*live.get()));assert(live.get()->image_count==112);assert(live.get()->maps[27].slots[4].v7.image_index==111);
 auto bad=r;bad.image_count=113;assert(!admit(bad));bad.image_count=400;assert(!admit(bad));bad=r;--bad.max_total_tight;assert(!admit(bad));maps[27].slots[4].v7.image_index=112;assert(!admit(r));
 auto p=rw_material_residency_plan::match(std::vector<int>{1,2,3,4},std::vector<int>{4,2,5,1},[](int a,int b){return a==b;});assert((p==std::vector<uint32_t>{3,1,UINT32_MAX,0}));
 for(uint32_t shape=1;shape<=5;++shape)for(uint32_t mapping=0;mapping<=2;++mapping){auto s=rw08_preview::sized_sample(shape,mapping,100,60,250);float lo[3]={1e20f,1e20f,1e20f},hi[3]={-1e20f,-1e20f,-1e20f};for(const auto* mesh:{&s.face,&s.backing})for(size_t i=0;i<mesh->xyz.size();++i){lo[i%3]=std::min(lo[i%3],mesh->xyz[i]);hi[i%3]=std::max(hi[i%3],mesh->xyz[i]);}assert(std::abs(std::max({hi[0]-lo[0],hi[1]-lo[1],hi[2]-lo[2]})-250.f)<.001f);if(mapping){auto original=rw08_preview::sample(shape,mapping,100,60);assert(original.corner_uv.size()==s.corner_uv.size());if(mapping==1)assert(original.corner_uv==s.corner_uv);}}
 std::puts("[PASS] RC318 shared 10/50/100 owners, independent 4..28 sources, 112-image boundary, snapshots, partial match, 15 sized sample modes");
}
