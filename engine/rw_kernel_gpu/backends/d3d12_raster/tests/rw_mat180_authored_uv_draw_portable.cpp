#include "../rw_authored_uv_cache.h"
#include <cassert>
#include <iostream>
using namespace rw_authored_uv_cache;
using rw_material_chart::CornerV2;
static bool close(float a,float b){return std::abs(a-b)<.001f;}
template<class F> void rejects(F f){bool caught=false;try{f();}catch(const std::runtime_error&){caught=true;}assert(caught);}
int main(){
 static_assert(sizeof(CornerV2)==60&&offsetof(CornerV2,du)==36&&offsetof(CornerV2,dv)==48);
 const float xyz[]={10,20,30,110,220,330,-190,320,130};
 const uint32_t ix[]={0,1,2};float uv[]={.25f,.5f,1.75f,-.5f,-.25f,3.5f};
 RwRasterMeshV1 meshes[]={{xyz,3,ix,3},{xyz,3,ix,3}};
 RwRasterInstanceV1 instances[2]{};instances[1].mesh_index=1;const uint64_t ids[]={42,43};
 RwRasterDrawRequestV1 draw{};draw.mesh_count=2;draw.meshes=meshes;draw.instance_count=2;draw.instances=instances;draw.scene_revision=4;
 RwAuthoredUvMeshV1 record{0,0,42,3,1000,uv};RwAuthoredUvSetV1 set{sizeof(set),RW_AUTHORED_UV_ABI_V1,1,0,4,&record};
 auto dcomp=prepare(set,draw,ids,25.,96);uv[2]=9.f;
 draw.scene_revision=9;DrawView view(dcomp,9);assert(view.get()&&view.get()->scene_revision==9&&view.get()->meshes[0].corner_uv[2]==1.75f);
 auto gpu=prepare(*view.get(),draw,ids,25.,96);assert(gpu[0]&&!gpu[1]);
 assert(prepare(*view.get(),draw,ids,25.,96,gpu)==gpu);
 const auto& p=gpu[0]->prepared;const auto& v=p.raster.vertices[0];const auto& g=p.gradients[0];
 const auto c=rw_material_chart::corner_v2(v.uv_metric,3,v.material_frame,g.u_per_mm,g.v_per_mm);
 const float delta[]={-40,130,90};auto a=rw_material_chart::chart_delta(c,delta);assert(close(a[0],150)&&close(a[1],700));
 uv[2]=-.25f;draw.scene_revision=4;auto changed=prepare(set,draw,ids,25.,96);draw.scene_revision=9;
 DrawView changedView(changed,9);auto changedGpu=prepare(*changedView.get(),draw,ids,25.,96,gpu);assert(changedGpu!=gpu);
 const auto& q=changedGpu[0]->prepared;auto mirror=rw_material_chart::corner_v2(q.raster.vertices[0].uv_metric,3,q.raster.vertices[0].material_frame,q.gradients[0].u_per_mm,q.gradients[0].v_per_mm);
 assert(rw_material_chart::chart_delta(mirror,delta)[0]<0);
 const float local[]={12,34,56};for(uint32_t axis=0;axis<3;++axis){auto old=rw_material_chart::corner_v2(v.uv_metric,axis,v.material_frame);auto d=rw_material_chart::chart_delta(old,local);assert(d[0]==(axis==0?34.f:12.f)&&d[1]==(axis==2?-34.f:-56.f));assert(old.du[0]==0&&old.dv[2]==0);}
 rejects([&]{(void)rw_material_chart::corner_v2(v.uv_metric,3,v.material_frame);});
 float huge[]={std::numeric_limits<float>::max(),0,0};rejects([&]{(void)rw_material_chart::corner_v2(v.uv_metric,3,v.material_frame,huge,g.v_per_mm);});
 DrawView absent({},9);assert(!absent.get());
 std::cout<<"[PASS] S180 immutable draw view / affine corner V2 / UV-only cache invalidation / legacy axes\n";
}
