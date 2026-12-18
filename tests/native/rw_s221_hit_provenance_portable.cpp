#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_material_hit_provenance.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/rw_authored_material_mesh.h"
#include "../../engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_regional_surfaces.h"
#include "../../engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_optical_scene_qa.h"
#include <array>
#include <cstdlib>
#include <iostream>
#include <limits>
namespace hp=rw_material_hit_provenance;
namespace rt=rw_rt_regional_surfaces;
namespace plan=rw_regional_material_plan;
namespace uvprep=rw_authored_material_mesh;
namespace {
unsigned checks=0;
void require(bool v,const char* s){++checks;if(!v){std::cerr<<s<<'\n';std::exit(1);}}
struct Descriptor {float Transform[3][4]{};uint32_t InstanceID=0,InstanceMask=255,InstanceContributionToHitGroupIndex=0,Flags=0;uint64_t AccelerationStructure=0;};
}
int main(){
 const float xyz[]={0,0,0,100,0,0,100,100,0,0,100,0};
 const uint32_t ix[]={0,1,2,0,2,3};
 RwRasterMeshV1 meshes[]={{xyz,4,ix,6},{xyz,4,ix,3}};
 const auto base=rw_raster_autosmooth::build(xyz,4,ix,6);
 require(hp::source_corner_order(meshes[0],base),"actual auto chart source order");
 for(size_t j=0;j<6u;++j){auto bad=base;bad.indices[j]=uint32_t((j+1u)%6u);require(!hp::source_corner_order(meshes[0],bad),"derived index permutation");
  bad=base;bad.vertices[j].xyz[0]+=1.f;require(!hp::source_corner_order(meshes[0],bad),"same shape wrong source corner");
  bad=base;bad.vertices[j].uv_metric[0]+=1.f;require(!hp::source_corner_order(meshes[0],bad),"derived metric chart mismatch");
  bad=base;bad.vertices[j].normal[0]=std::numeric_limits<float>::quiet_NaN();require(!hp::source_corner_order(meshes[0],bad),"nonfinite corner normal");}
 auto bad=base;bad.face_groups[0]=0;require(!hp::source_corner_order(meshes[0],bad),"invalid group");
 bad=base;bad.material_chart_axes[0]=4;require(!hp::source_corner_order(meshes[0],bad),"invalid chart");
 const float uvs[]={0,0,1,0,1,1,0,0,1,1,0,1};
 const auto authored=uvprep::build(xyz,4,ix,6,{uvs,6,uvprep::Units::Normalized,250.f});
 require(hp::source_corner_order(meshes[0],authored.raster),"authored source geometry");
 require(hp::authored_uv_order(authored.raster,uvs,12,0.25),"authored corner exact metric conversion");
 for(size_t j=0;j<12u;++j){std::array<float,12> corrupt{};std::memcpy(corrupt.data(),uvs,sizeof(uvs));corrupt[j]+=.1f;
  require(!hp::authored_uv_order(authored.raster,corrupt.data(),corrupt.size(),.25),"same size stale UV source");}
 require(!hp::authored_uv_order(authored.raster,uvs,12,1.0),"wrong unit conversion");
 require(!hp::authored_uv_order(authored.raster,uvs,11,.25),"truncated UV");
 require(!hp::authored_uv_order(base,uvs,12,.25),"generated chart not authored");
 const unsigned sourceChecks=checks;
 RwRasterInstanceV1 instances[4]{};instances[0].mesh_index=1;instances[1].mesh_index=0;instances[2].mesh_index=1;instances[3].mesh_index=0;
 const std::vector<uint32_t> offsets{0,6};
 const auto layout=[&](size_t nf,size_t g,size_t rc,size_t bc,bool r,bool b){return hp::stream_layout(meshes,2,instances,4,offsets.data(),offsets.size(),nf,g,rc,bc,r,b);};
 for(unsigned mask=0;mask<4u;++mask)for(size_t nf=0;nf<=30u;++nf)for(size_t g=0;g<=4u;++g)for(size_t rc:{size_t(0),size_t(8),size_t(9),size_t(10)})for(size_t bc:{size_t(0),size_t(8),size_t(9),size_t(10)}){
  const bool r=(mask&1u)!=0,b=(mask&2u)!=0;
  require(layout(nf,g,rc,bc,r,b)==(nf==27&&g==3&&rc==(r?9u:0u)&&bc==(b?9u:0u)),"exact stream extent/mode");}
 for(uint32_t i=0;i<6u;++i)for(uint32_t geo=0;geo<3u;++geo)for(uint32_t prim=0;prim<4u;++prim){hp::HitAddress a{};
  const bool expected=i<4&&geo==0&&prim<(i%2u?2u:1u);
  require(hp::hit_address(meshes,2,instances,4,offsets.data(),offsets.size(),9,i,geo,prim,a)==expected,"independent hit address");
  if(expected)require(a.mesh==(i%2u?0u:1u)&&a.corner==(i%2u?0u:6u)+3u*prim&&a.primitive==prim,"correct source corner");}
 const unsigned streamChecks=checks-sourceChecks;
 RwRasterDrawRequestV1 draw{};draw.mode=RW_RASTER_MODE_BEAUTY;draw.mesh_count=2;draw.instance_count=4;draw.meshes=meshes;draw.instances=instances;
 const plan::InstanceRow rows[]={{1,1,0,1,0,0},{0,2,1,2,0,0},{1,1,3,1,0,0},{0,2,4,2,0,0}};
 const plan::Span spans[]={{0,1,0},{0,1,1},{1,1,2},{0,1,2},{0,1,0},{1,1,1}};
 RwRasterBeautyMaterialV1 owners[3]{};for(auto& o:owners){o.roughness=.5f;o.opacity=1.f;}
 RwRasterEmissionColorV1 colors[3]{};
 RwRasterRegionalV2 regional={{sizeof(RwRasterRegionalV2),RW_RASTER_REGIONAL_ABI_V2,4,6,3,0,rows,spans,owners},colors};
 std::vector<rt::Surface> ordinary(4);for(size_t i=0;i<4u;++i)ordinary[i].normalStart=offsets[instances[i].mesh_index];
 require(hp::packed_routes(draw,offsets,ordinary,static_cast<const RwRasterRegionalUniformV1*>(nullptr)),"ordinary root headers");
 auto packed=ordinary;rt::append(packed,regional,draw);
 require(hp::packed_routes(draw,offsets,packed,&regional.base),"real packed regional rows");
 for(uint32_t i=0;i<4u;++i)for(uint32_t prim=0;prim<rows[i].primitive_count;++prim){
  const auto hit=rt::resolve(packed,i,0,prim);
  const auto expected=plan::resolve(rows[i],spans,6,instances[i].mesh_index,0,rows[i].primitive_count,prim);
  require(hit.owner==expected&&hit.corner==ordinary[i].normalStart+3u*prim&&hit.material_row==packed.size()-3u+expected,"actual packed resolve vs source MAS partition");}
 for(size_t i=0;i<4u;++i){auto wrong=packed;++wrong[i].normalStart;require(!hp::packed_routes(draw,offsets,wrong,&regional.base),"wrong mesh offset");
  for(size_t k=0;k<3u;++k){wrong=packed;++wrong[i].padding[k];require(!hp::packed_routes(draw,offsets,wrong,&regional.base),"wrong header field");}
  wrong=packed;wrong[i].baseMetallic[0]+=1.f;require(!hp::packed_routes(draw,offsets,wrong,&regional.base),"wrong row extent");
  wrong=packed;wrong[i].baseMetallic[1]+=1.f;require(!hp::packed_routes(draw,offsets,wrong,&regional.base),"wrong owner extent");}
 for(size_t i=4u;i<10u;++i){auto wrong=packed;++wrong[i].normalStart;require(!hp::packed_routes(draw,offsets,wrong,&regional.base),"wrong owner row");
  for(size_t k=0;k<3u;++k){wrong=packed;++wrong[i].padding[k];require(!hp::packed_routes(draw,offsets,wrong,&regional.base),"wrong span field");}}
 auto shortened=packed;shortened.pop_back();require(!hp::packed_routes(draw,offsets,shortened,&regional.base),"truncated packed table");
 auto wrongOrdinary=ordinary;wrongOrdinary[1].roughCoat[3]=-1.f;require(!hp::packed_routes(draw,offsets,wrongOrdinary,static_cast<const RwRasterRegionalUniformV1*>(nullptr)),"ordinary not regional");
 const unsigned ownerChecks=checks-sourceChecks-streamChecks;
 for(uint64_t oldGen=0;oldGen<=4u;++oldGen)for(uint64_t nextGen=0;nextGen<=4u;++nextGen)for(uint64_t oldBytes=0;oldBytes<=4u;++oldBytes)for(uint64_t nextBytes=0;nextBytes<=4u;++nextBytes){
  const hp::StreamBinding binding{oldGen,oldBytes};require(binding.matches(nextGen,nextBytes)==(oldGen&&oldGen==nextGen&&oldBytes&&oldBytes==nextBytes),"exact per-bank generation/extent");}
 require(hp::same_records(packed,packed),"exact row cache");auto different=packed;different.back().baseMetallic[0]=.5f;require(!hp::same_records(packed,different),"same size changed material row");require(!hp::same_records(packed,shortened),"different extent");
 Descriptor descriptor{};auto& m=instances[0];for(size_t i=0;i<16u;++i)m.model_column_major[i]=float(i);m.model_column_major[0]=-2.f;
 for(size_t row=0;row<3u;++row)for(size_t col=0;col<4u;++col)descriptor.Transform[row][col]=m.model_column_major[col*4u+row];
 descriptor.AccelerationStructure=4096;
 require(hp::instance_binding(m,descriptor,0,4096),"descriptor matrix column/row bridge, mirrored basis");
 for(size_t row=0;row<3u;++row)for(size_t col=0;col<4u;++col){auto wrong=descriptor;wrong.Transform[row][col]+=1.f;require(!hp::instance_binding(m,wrong,0,4096),"wrong matrix entry");}
 require(!hp::instance_binding(m,descriptor,1,4096)&&!hp::instance_binding(m,descriptor,0,8192)&&!hp::instance_binding(m,descriptor,0,0),"wrong instance/BLAS address");
 auto wrong=descriptor;wrong.Flags=1;require(!hp::instance_binding(m,wrong,0,4096),"unexpected flags");wrong=descriptor;wrong.InstanceMask=0;require(!hp::instance_binding(m,wrong,0,4096),"unexpected mask");wrong=descriptor;wrong.InstanceContributionToHitGroupIndex=1;require(!hp::instance_binding(m,wrong,0,4096),"unexpected hit group");
 std::cout<<"[PASS] S221 native hit provenance: source="<<sourceChecks<<" stream="<<streamChecks<<" owner="<<ownerChecks<<" cache/descriptor="<<checks-sourceChecks-streamChecks-ownerChecks<<" total="<<checks<<'\n';
}
