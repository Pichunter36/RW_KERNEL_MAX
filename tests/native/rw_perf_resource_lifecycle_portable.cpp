#include "../../engine/rw_kernel_gpu/runtime/rw_gpu_telemetry_queue.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_compiled_binding_layout.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_material_repeat_axes_v8.h"
#include <cassert>
#include <cstdio>
#include <vector>
int main(){
 using rw_gpu_telemetry::Queue;
 Queue<uint32_t,3,2> q;
 assert(q.push(1,false));assert(q.push(2,true));assert(q.push(3,false));assert(q.push(4,false));
 assert(!q.push(5,false));assert(q.push(6,true));assert(!q.push(7,true));
 uint32_t v=0;for(uint32_t expected:{1u,2u,3u,4u,6u}){assert(q.pop(v)&&v==expected);}
 assert(!q.pop(v)&&q.size()==0);
 for(uint32_t i=0;i<10000;++i){assert(q.push(i,(i%3)==0));assert(q.pop(v)&&v==i);}
 using rw_compiled_binding_layout::build;
 const auto disabled=rw_material_repeat_axes::gpu_disabled();
 std::vector<RwRasterMaterialInstanceV8> records(20000,disabled);
 auto a=build(records.data(),uint32_t(records.size()));
 assert(a.representatives.size()==1&&a.representatives[0]==0&&a.owner_to_table.size()==records.size());
 for(auto i:a.owner_to_table)assert(i==0);
 // Any one-byte change in any material record forms a different table, and
 // identical records after interleaving still map to the first representative.
 records[5].slots[4].repeat_v_mm=10.f;records[15]=records[5];
 records[20].slots[0].v7.factor=.125f;records[200]=records[20];
 a=build(records.data(),uint32_t(records.size()));
 assert(a.representatives==std::vector<uint32_t>({0,5,20}));
 assert(a.owner_to_table[5]==1&&a.owner_to_table[15]==1&&a.owner_to_table[20]==2&&a.owner_to_table[200]==2);
 for(size_t i=0;i<records.size();++i)assert(std::memcmp(&records[i],&records[a.representatives[a.owner_to_table[i]]],sizeof(records[i]))==0);
 for(uint32_t i=0;i<uint32_t(records.size());++i)records[i].slots[0].v7.factor=float(i);
 a=build(records.data(),uint32_t(records.size()));assert(a.representatives.size()==records.size());
 for(uint32_t i=0;i<uint32_t(records.size());++i)assert(a.representatives[i]==i&&a.owner_to_table[i]==i);
 std::puts("[PASS] PERF-C telemetry FIFO/priority/wrap; exact V8 descriptor grouping 1/3/20000 unique tables");
}
