#include "../../engine/rw_kernel_gpu/runtime/dcomp/rw_scene_transform_update.h"
#include <cassert>
#include <cstdio>
#include <limits>
using rw_scene_transform_update::prepare;
int main(){
 for(uint32_t n:{1u,100u,20000u}){
  std::vector<RwRasterInstanceV1> base(n);std::vector<uint64_t> ids(n);std::vector<float> m(size_t(n)*16,0.f);
  for(uint32_t i=0;i<n;++i){ids[i]=uint64_t(i)+1;base[i].mesh_index=i;base[i].base_rgba[0]=.5f;
    base[i].model_column_major[0]=1.f;m[size_t(i)*16]=1.f;m[size_t(i)*16+12]=static_cast<float>(i)+2.f;}
  auto first=prepare(1,1,base,ids,n,ids.data(),m.data());assert(first&&first->size()==n);
  m[12]=9.f;auto next=prepare(2,2,base,ids,n,ids.data(),m.data());assert(next&&(*next)[0].model_column_major[12]==9.f);
  assert((*first)[0].model_column_major[12]==2.f&&base[0].model_column_major[12]==0.f);
  using rw_scene_transform_update::same_rows;
  assert(same_rows(*next,ids,ids,n,next->data(),ids.data(),ids.data()));
  assert(!same_rows(*next,ids,ids,n,first->data(),ids.data(),ids.data()));
  auto changed=*next;changed[0].mesh_index++;assert(!same_rows(*next,ids,ids,n,changed.data(),ids.data(),ids.data()));
  changed=*next;changed[0].base_rgba[0]=.8f;assert(!same_rows(*next,ids,ids,n,changed.data(),ids.data(),ids.data()));
  auto mesh_ids=ids;mesh_ids[0]+=n;assert(!same_rows(*next,ids,ids,n,next->data(),ids.data(),mesh_ids.data()));
  assert(!same_rows(*next,ids,ids,n,next->data(),mesh_ids.data(),ids.data()));
  assert(!same_rows(*next,ids,ids,n,nullptr,ids.data(),ids.data()));
  assert(!same_rows(*next,ids,ids,n+1,next->data(),ids.data(),ids.data()));
  for(uint32_t i=0;i<n;++i){assert((*next)[i].mesh_index==i&&(*next)[i].base_rgba[0]==.5f);}
  assert(!prepare(1,2,base,ids,n,ids.data(),m.data()));
  assert(!prepare(0,0,base,ids,n,ids.data(),m.data()));
  assert(!prepare(UINT64_MAX,UINT64_MAX,base,ids,n,ids.data(),m.data()));
  assert(!prepare(2,2,base,ids,0,ids.data(),m.data()));
  assert(!prepare(2,2,base,ids,n,nullptr,m.data()));
  assert(!prepare(2,2,base,ids,n,ids.data(),nullptr));
  auto wrong=ids;wrong[0]=0;assert(!prepare(2,2,base,ids,n,wrong.data(),m.data()));
  wrong[0]=uint64_t(n)+1;assert(!prepare(2,2,base,ids,n,wrong.data(),m.data()));
  m[12]=std::numeric_limits<float>::quiet_NaN();assert(!prepare(2,2,base,ids,n,ids.data(),m.data()));
  m[12]=std::numeric_limits<float>::infinity();assert(!prepare(2,2,base,ids,n,ids.data(),m.data()));
  assert(!prepare(2,2,base,ids,20001u,ids.data(),m.data()));
 }
 std::puts("[PASS] III-PERF ordered immutable transform blocks 1/100/20000, stale/invalid rejection and pinned snapshot");
}
