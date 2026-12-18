#include "../rw_authored_frame_cache.h"
#include "../../../runtime/dcomp/rw_gpu_dcomp_session_v1.h"
#include <cassert>
#include <iostream>
using namespace rw_authored_frame_cache;
template<class F> void rejects(F f){bool caught=false;try{f();}catch(const std::runtime_error&){caught=true;}assert(caught);}
static_assert(sizeof(RwGpuDcompSceneV1)==48&&sizeof(RwGpuDcompSceneV2)==56&&sizeof(RwGpuDcompSceneV3)==64&&sizeof(RwGpuDcompSceneV4)==72,"sized scene ABI");
int main(){
 float xyz[]={0,0,0,1000,0,0,0,1000,0,1000,1000,0};uint32_t ix[]={0,1,2,1,3,2};
 float uv[]={0,0,2,0,1,3,5,5,4,6,6,6};float n[18]{},t[24]{};
 for(size_t i=0;i<6;++i){n[i*3+2]=1;t[i*4]=1;t[i*4+3]=i<3?1.f:-1.f;}
 RwRasterMeshV1 meshes[]={{xyz,4,ix,6},{xyz,4,ix,6}};
 RwRasterInstanceV1 instances[3]{};instances[1].mesh_index=1;uint64_t uids[]={42,43,42};
 RwRasterDrawRequestV1 draw{};draw.mesh_count=2;draw.meshes=meshes;draw.instance_count=3;draw.instances=instances;draw.scene_revision=7;
 RwAuthoredUvMeshV1 ur[]={{0,1,42,6,500,uv},{1,1,43,6,500,uv}};
 RwAuthoredUvSetV1 us{sizeof(us),RW_AUTHORED_UV_ABI_V1,2,0,7,ur};
 RwAuthoredFrameMeshV1 fr[]={{0,6,42,n,t},{1,6,43,n,t}};
 RwAuthoredFrameSetV1 fs{sizeof(fs),RW_AUTHORED_FRAME_ABI_V1,1,0,7,fr};
 auto build=[&](const Cache& prior=Cache{},uint64_t bytes=144){auto budget=reserve(fs,us,draw,bytes);auto charts=rw_authored_uv_cache::prepare(us,draw,uids,25.,budget);return prepare(fs,us,draw,charts,25.,bytes,prior);};
 auto a=build();assert(has_authored(a)&&a[0]&&!a[1]);assert(!has_authored(Cache{}));
 assert(build(a)[0]==a[0]);assert(a[0]->data.prepared.frames[3].tangent[3]==-1);
 n[1]=.6f;n[2]=.8f;auto b=build(a);assert(b[0]!=a[0]&&a[0]->data.normals[1]==0);n[1]=0;n[2]=1;
 t[0]=0;t[1]=1;auto c=build(a);assert(c[0]!=a[0]&&a[0]->data.tangents[0]==1);t[0]=1;t[1]=0;
 uv[2]=3;assert(build(a)[0]!=a[0]);uv[2]=2;
 fs.scene_revision=8;rejects([&]{build();});fs.scene_revision=7;
 fs.reserved=1;rejects([&]{build();});fs.reserved=0;
 fs.abi_version=0;rejects([&]{build();});fs.abi_version=RW_AUTHORED_FRAME_ABI_V1;
 fs.mesh_count=0;rejects([&]{build();});fs.mesh_count=1;
 fr[0].mesh_uid=43;rejects([&]{build();});fr[0].mesh_uid=42;
 fr[0].corner_count=3;rejects([&]{build();});fr[0].corner_count=6;
 fr[0].normals=nullptr;rejects([&]{build();});fr[0].normals=n;
 t[7]=-1;rejects([&]{build();});t[7]=1;
 n[2]=0;rejects([&]{build(a);});n[2]=1;
 fs.mesh_count=2;auto both=build(a);assert(both[0]==a[0]&&both[1]);
 fr[1].mesh_index=0;rejects([&]{build();});fr[1].mesh_index=1;
 us.mesh_count=1;rejects([&]{build();});us.mesh_count=2;
 rejects([&]{build({},rw_authored_uv_cache::kBudget-cost(4,6)*2);});
 for(auto& x:n)x=0;
 for(auto& x:t)x=0;
 assert(a[0]->data.normals[2]==1&&both[1]->data.tangents[0]==1);
 std::cout<<"[PASS] S184 frame ingress, UV matching, mixed scene, exact identity, aggregate budget, lifetime\n";
}
