#include "../rw_authored_uv_cache.h"
#include <cassert>
#include <iostream>
using namespace rw_authored_uv_cache;
template<class F> void rejects(F f){bool caught=false;try{f();}catch(const std::runtime_error&){caught=true;}assert(caught);}
int main(){
 float xyz[]={0,0,0,1000,0,0,0,1000,0,1000,1000,0};
 uint32_t ix[]={0,1,2,1,3,2};
 float uv[]={0,0,2,0,1,3,5,5,4,6,6,6};
 RwRasterMeshV1 meshes[]={{xyz,4,ix,6},{xyz,4,ix,6}};
 RwRasterInstanceV1 instances[3]{};instances[0].mesh_index=0;instances[1].mesh_index=1;instances[2].mesh_index=0;
 uint64_t uids[]={42,43,42};
 RwRasterDrawRequestV1 draw{};draw.mesh_count=2;draw.meshes=meshes;draw.instance_count=3;draw.instances=instances;draw.scene_revision=7;
 RwAuthoredUvMeshV1 records[]={{0,1,42,6,500,uv},{1,0,43,6,1000,uv}};
 RwAuthoredUvSetV1 set{sizeof(set),RW_AUTHORED_UV_ABI_V1,1,0,7,records};
 auto cache=prepare(set,draw,uids,25.,144);
 assert(has_authored(cache)&&cache.size()==2&&cache[0]&&!cache[1]);
 assert(!has_authored(Cache{}));
 auto same=prepare(set,draw,uids,25.,144,cache);assert(same[0]==cache[0]);
 assert(cache[0]->prepared.raster.vertices[1].uv_metric[0]==1.f);
 assert(cache[0]->prepared.raster.material_chart_axes[0]==3);
 uv[2]=3;auto changed=prepare(set,draw,uids,25.,144,cache);assert(changed[0]!=cache[0]);
 assert(cache[0]->source.uv[2]==2&&cache[0]->prepared.raster.vertices[1].uv_metric[0]==1.f);
 assert(changed[0]->prepared.raster.vertices[1].uv_metric[0]==1.5f);
 uv[2]=2;
 xyz[3]=1200;assert(prepare(set,draw,uids,25.,144,cache)[0]!=cache[0]);xyz[3]=1000;
 assert(prepare(set,draw,uids,30.,144,cache)[0]!=cache[0]);
 records[0].reference_mm=1000;assert(prepare(set,draw,uids,25.,144,cache)[0]!=cache[0]);records[0].reference_mm=500;
 set.scene_revision=8;rejects([&]{prepare(set,draw,uids,25.,144,cache);});draw.scene_revision=8;
 assert(prepare(set,draw,uids,25.,144,cache)[0]!=cache[0]);draw.scene_revision=set.scene_revision=7;
 set.abi_version=0;rejects([&]{prepare(set,draw,uids,25.,144);});set.abi_version=RW_AUTHORED_UV_ABI_V1;
 set.reserved=1;rejects([&]{prepare(set,draw,uids,25.,144);});set.reserved=0;
 set.mesh_count=0;rejects([&]{prepare(set,draw,uids,25.,144);});set.mesh_count=1;
 records[0].mesh_uid=43;rejects([&]{prepare(set,draw,uids,25.,144);});records[0].mesh_uid=42;
 uids[2]=43;rejects([&]{prepare(set,draw,uids,25.,144);});uids[2]=42;
 records[0].corner_count=3;rejects([&]{prepare(set,draw,uids,25.,144);});records[0].corner_count=6;
 records[0].units=2;rejects([&]{prepare(set,draw,uids,25.,144);});records[0].units=1;
 records[0].corner_uv=nullptr;rejects([&]{prepare(set,draw,uids,25.,144);});records[0].corner_uv=uv;
 uv[0]=std::numeric_limits<float>::quiet_NaN();rejects([&]{prepare(set,draw,uids,25.,144,cache);});uv[0]=0;
 set.mesh_count=2;auto both=prepare(set,draw,uids,25.,144,cache);assert(both[0]==cache[0]&&both[1]);
 records[1].mesh_index=0;rejects([&]{prepare(set,draw,uids,25.,144);});records[1].mesh_index=1;
 rejects([&]{prepare(set,draw,uids,25.,kBudget-cost(4,6));});
 // Source buffers gone/mutated after synchronous return: snapshot owns bytes.
 for(auto& v:uv)v=0;
 rejects([&]{prepare(set,draw,uids,25.,144,cache);});
 assert(cache[0]->source.uv[2]==2&&both[1]->source.uv[2]==2);
 assert(cache[0]->prepared.gradients.size()==2&&cache[0]->source.geometry.xyz[3]==1000);
 std::cout<<"[PASS] S179 exact UV sidecar, lifetime, revision, identity, budget and fail-closed preparation\n";
}
