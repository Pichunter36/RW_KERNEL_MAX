#include "../rw_authored_raster_frames.h"
#include <cassert>
#include <iostream>
using namespace rw_authored_frame_cache;
namespace rf=rw_authored_raster_frames;
template<class F> void rejects(F f){bool caught=false;try{f();}catch(const std::runtime_error&){caught=true;}assert(caught);}
int main(){
 static_assert(sizeof(rw_raster_autosmooth::Vertex)==56&&sizeof(rf::Vertex)==60);
 float xyz[]={0,0,0,1000,0,0,0,1000,0,1000,1000,0};uint32_t ix[]={0,1,2,1,3,2};
 float uv[]={0,0,2,0,1,3,5,5,4,6,6,6};float n[18]{},t[24]{};
 for(size_t i=0;i<6;++i){n[i*3+2]=1;t[i*4]=1;t[i*4+3]=i<3?1.f:-1.f;}
 n[1]=.6f;n[2]=.8f;t[4]=0;t[5]=1;
 RwRasterMeshV1 mesh{xyz,4,ix,6};RwRasterInstanceV1 instance{};uint64_t uid=42;
 RwRasterDrawRequestV1 draw{};draw.mesh_count=1;draw.meshes=&mesh;draw.instance_count=1;draw.instances=&instance;draw.scene_revision=7;
 RwAuthoredUvMeshV1 ur{0,1,42,6,500,uv};RwAuthoredUvSetV1 us{sizeof(us),RW_AUTHORED_UV_ABI_V1,1,0,7,&ur};
 RwAuthoredFrameMeshV1 fr{0,6,42,n,t};RwAuthoredFrameSetV1 fs{sizeof(fs),RW_AUTHORED_FRAME_ABI_V1,1,0,7,&fr};
 auto budget=reserve(fs,us,draw,72);auto charts=rw_authored_uv_cache::prepare(us,draw,&uid,25.,budget);
 auto cache=prepare(fs,us,draw,charts,25.,72);const auto& chart=charts[0]->prepared.raster;
 auto legacy=rf::pack(chart,nullptr);auto authored=rf::pack(chart,cache[0].get());
 assert(legacy.size()==6&&authored.size()==6);
 for(size_t i=0;i<6;++i){
  assert(legacy[i].authored_sign==0.f&&std::memcmp(&legacy[i].base,&chart.vertices[i],56)==0);
  assert(authored[i].authored_sign==t[i*4+3]);
  assert(std::memcmp(authored[i].base.xyz,chart.vertices[i].xyz,12)==0);
  assert(std::memcmp(authored[i].base.uv_metric,chart.vertices[i].uv_metric,8)==0);
  assert(std::memcmp(authored[i].base.material_frame.bitangent,chart.vertices[i].material_frame.bitangent,12)==0);
 }
 assert(authored[0].base.normal[1]==.6f&&authored[1].base.material_frame.tangent[1]==1.f);
 assert(chart.vertices[0].normal[1]!=.6f); // authored upload does not mutate derivative source
 assert(prepare(fs,us,draw,charts,25.,72,cache)==cache);
 n[1]=0;n[2]=1;auto next=prepare(fs,us,draw,charts,25.,72,cache);assert(next!=cache);
 assert(rf::pack(chart,next[0].get())[0].base.normal[1]==0.f);
 t[4]=1;t[5]=0;auto last=prepare(fs,us,draw,charts,25.,72,next);assert(last!=next);
 assert(rf::pack(chart,last[0].get())[1].base.material_frame.tangent[0]==1.f);
 DrawView view(cache,18);assert(view.get()->scene_revision==18&&view.get()->meshes[0].normals[1]==.6f);
 assert(view.get()->meshes[0].tangents[5]==1.f&&view.get()->meshes[0].mesh_uid==42);
 assert(!DrawView(Cache{},18).get());
 auto malformed=chart;malformed.indices[0]=1;rejects([&]{rf::pack(malformed,cache[0].get());});
 malformed.vertices.pop_back();rejects([&]{rf::pack(malformed,cache[0].get());});
 // A triangle with opposing authored normals is not silently substituted.
 n[2]=-1;auto opposing=prepare(fs,us,draw,charts,25.,72,last);
 rejects([&]{rf::pack(chart,opposing[0].get());});n[2]=1;
 assert(rf::admits(false,false)&&rf::admits(true,false)&&!rf::admits(false,true)&&rf::admits(true,true));
 std::cout<<"[PASS] S185 raster vertex V2, authored/legacy packing, source lifetime, exact cache, typed ray and FINAL route policy\n";
}
