#pragma once
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <stdexcept>
#include <string>
#include <vector>
// S236 independent hardware fixture. Identical ordinary U and contextual D
// base colors; two source domains and two instances of the same original mesh.
#include "../../shared/rw_gas_execution_bank.h"
#include "../rw_authored_raster_frames.h"
#include "../rw_gas_reflection_aov.h"
namespace rw_gas_raster_qa {
struct Fixture {
 float xyz[12]={-1,-1,0,1,-1,0,1,1,0,-1,1,0};
 uint32_t indices[6]={0,1,2,0,2,3};
 RwRasterMeshV1 mesh{xyz,4,indices,6};
 RwRasterInstanceV1 instances[2]{};
 RwRasterDrawRequestV1 draw{};
 RwRasterBeautyMaterialV1 owners[3]{};
 RwRasterBeautyRequestV1 beauty{};
 rw_regional_material_plan::InstanceRow rows[2]={{0,2,0,2,0,2},{0,2,2,2,2,2}};
 rw_regional_material_plan::InstanceRow ordinary_rows[2]={{0,2,0,2,0,0},{0,2,2,2,0,0}};
 rw_regional_material_plan::Span spans[4]={{0,1,0},{1,1,1},{0,1,0},{1,1,1}};
 const char* instance_uids[2]={"qa-left","qa-right"};const char* mesh_uids[1]={"qa-original-quad"};
 // Deliberately non-default metric chart with a seam on the second triangle.
 float uv_values[12]={0,0,.002f,0,.002f,.002f, .01f,0,.012f,.002f,.01f,.002f};
 float normals[18]={};float tangents[24]={};
 uint64_t uv_uids[2]={17u,17u};
 RwAuthoredUvMeshV1 uv_mesh{0,0,17u,6,1000.f,uv_values};
 RwAuthoredFrameMeshV1 frame_mesh{0,6,17u,normals,tangents};
 RwAuthoredUvSetV1 uv_set{sizeof(uv_set),RW_AUTHORED_UV_ABI_V1,1,0,1,&uv_mesh};
 RwAuthoredFrameSetV1 frame_set{sizeof(frame_set),RW_AUTHORED_FRAME_ABI_V1,1,0,1,&frame_mesh};
 std::array<uint8_t,32> pin{{1}}; // synthetic QA pin, not a Host-authenticated identity
 std::vector<uint32_t> gas;
 std::vector<uint8_t> contextual_index,uniform_index;
 rw_material_execution::Instruction instructions[2]={{{13,3,UINT32_MAX,UINT32_MAX,UINT32_MAX,0,0,0},{}},{{13,3,UINT32_MAX,UINT32_MAX,UINT32_MAX,0,1,0},{}}};
 rw_material_execution::Span programs[2]={{0,1},{1,1}};
 rw_material_execution::Request vm{2,2,0,0,instructions,programs,nullptr,nullptr};
 RwRasterMaterialInstanceV8 ordinary_maps[3]{};
 rw_compiled_material::Request packet{},ordinary{};
 rw_typed_texture::Layout normal_layout{};
 rw_typed_texture::TextureHeader normal_header{};
 std::vector<uint8_t> normal_pixels;
 // SHA-256 of the entire tight 4x4 + 2x2 + 1x1 RGBA8 mip payload.
 uint8_t normal_key[32]={3},normal_hash[32]={0xc2,0xac,0x6f,0x98,0x4d,0xa1,0x27,0xa4,0xaf,0x07,0x57,0x6a,0xb4,0xd2,0x59,0x37,0x27,0xd0,0x4d,0x6b,0xbe,0xc8,0x87,0xe7,0xb8,0x34,0x6c,0x22,0x7a,0x08,0x16,0x56};
 rw_compiled_material::Image normal_image{};
 static uint32_t bits(float v){uint32_t u;std::memcpy(&u,&v,4);return u;}
 Fixture(){
  for(uint32_t c=0;c<6;++c){normals[3*c+2]=1.f;tangents[4*c]=1.f;tangents[4*c+3]=1.f;}
  for(uint32_t i=0;i<2;++i){auto& a=instances[i];for(uint32_t k=0;k<16;k+=5)a.model_column_major[k]=1.f;
   a.model_column_major[12]=i?1.5f:-1.5f;for(float& v:a.base_rgba)v=1.f;
   auto& m=owners[i];m.opacity=1.f;m.roughness=.45f;for(float& v:m.base_color_linear)v=.5f;ordinary_maps[i]=rw_material_repeat_axes::gpu_disabled();}
  draw.size=sizeof(draw);draw.abi_version=RW_RASTER_ABI_V1;draw.width=256;draw.height=128;draw.mode=RW_RASTER_MODE_BEAUTY;
  draw.mesh_count=1;draw.instance_count=2;draw.meshes=&mesh;draw.instances=instances;draw.scene_revision=1;
  auto* vp=draw.view_projection_column_major;vp[0]=.25f;vp[5]=.5f;vp[10]=-.1f;vp[14]=.5f;vp[15]=1.f;
  beauty.size=sizeof(beauty);beauty.abi_version=RW_RASTER_BEAUTY_ABI_V1;beauty.material_count=2;beauty.materials=owners;
  beauty.camera_position_xyz[2]=4.f;beauty.lighting_mode=1;beauty.exposure=1.f;beauty.ambient=1.f;
  // Shared original POINT index stream and separate CORNER RGBA streams.
  gas={0x47415301u,2,1,4,6,80,0,0, 0,2,0,2, 0,2,2,2, 0,6,4,0,
       0,0,0,0,0,4,0,0, 1,0,1,0,16,6,0,0, 0,0,0,0,40,4,0,0, 1,0,1,0,56,6,0,0,
       0,1,2,0,2,3};
  for(uint32_t i=0;i<2;++i){for(uint32_t k=0;k<4;++k)for(float v:{.8f,.15f,.1f,1.f})gas.push_back(bits(v));
   for(uint32_t k=0;k<6;++k)for(float v:{.1f,.65f,.2f,1.f})gas.push_back(bits(v));}
  auto index=[&](bool contextual,std::vector<uint8_t>& bytes){namespace pi=rw_property_index;
   const auto put=[&](uint32_t n){for(uint32_t j=0;j<4;++j)bytes.push_back(uint8_t(n>>(8u*j)));};
   for(uint32_t n:{pi::abi,pi::count,2u,2u,contextual?6u:8u,0u,contextual?2u:0u,0u,0u,1u})put(n);
   for(uint32_t owner=0;owner<2;++owner)for(uint32_t id=0;id<pi::count;++id){uint32_t tag=1,i=0;
    if(id==0||id==4||id==35)i=1;
    if(id==6)i=2;
    if(id==1){i=owner?7u:3u;if(contextual){tag=3;i=owner;}}
    if(id==pi::normal_ts)i=contextual?3u:4u;
    if(id==5)i=contextual?4u:5u;
    if(id==8||id==15||id==25||id==34)i=contextual?5u:6u;
    if(pi::context(id)!=pi::none){tag=4;i=pi::context(id);}
    for(uint32_t n:{id,pi::kinds[id],tag,i})put(n);
   }
   for(float v:{0.f,0.f,0.f,0.f,1.f,0.f,0.f,0.f,.45f,0.f,0.f,0.f})put(bits(v));
   if(!contextual)for(float v:{.8f,.15f,.1f,0.f})put(bits(v));
   for(float v:{0.f,0.f,1.f,0.f,1.f,1.f,1.f,0.f,1.5f,0.f,0.f,0.f})put(bits(v));
   if(!contextual)for(float v:{.1f,.65f,.2f,0.f})put(bits(v));
  };
  index(true,contextual_index);index(false,uniform_index);
  packet={sizeof(packet),rw_compiled_material::version,0,2,nullptr,nullptr,1ull<<20,1ull<<20,&vm,contextual_index.data(),contextual_index.size()};
  ordinary={sizeof(ordinary),rw_compiled_material::version,0,2,nullptr,ordinary_maps,1ull<<20,1ull<<20,nullptr,uniform_index.data(),uniform_index.size()};
  rw_gas_execution::require(rw_compiled_material::admit(ordinary)&&!rw_compiled_material::admit(packet));
 }
 // Frame-sensitive Raster smoke must use directional radiance. The
 // default ambient-only fixture is useful for color/attribute isolation but
 // cannot witness a changed Base normal on an uncoated diffuse surface.
 void enable_frame_lighting(){beauty.lighting_mode=1u;beauty.ambient=.15f;beauty.environment=0.f;beauty.key=1.5f;beauty.fill=0.f;beauty.rim=0.f;}
 Fixture(const Fixture&)=delete;Fixture& operator=(const Fixture&)=delete;
 RwRasterRegionalUniformV1 regional(bool context)const{return {sizeof(RwRasterRegionalUniformV1),RW_RASTER_REGIONAL_UNIFORM_ABI_V1,2,4,context?packet.instance_count:ordinary.instance_count,0,context?rows:ordinary_rows,spans,owners};}
 void vary_right_corner(){const size_t value_base=8u+8u+4u+32u+6u;
  // Change only right instance, CORNER owner. Nonconstant values exercise real barycentrics.
  for(uint32_t c=0;c<6;++c){const size_t p=value_base+56u+4u*c;gas[p]=bits(c%3u==0u?.9f:.15f);gas[p+1]=bits(.05f);gas[p+2]=bits(c%3u==0u?.05f:.85f);}
  pin[1]=1;++draw.scene_revision;uv_set.scene_revision=frame_set.scene_revision=draw.scene_revision;
 }
 void tilt_frame(){
  const size_t value_base=8u+8u+4u+32u+6u;
  for(uint32_t c=0;c<6;++c){const size_t p=value_base+56u+4u*c;gas[p]=bits(.1f);gas[p+1]=bits(.65f);gas[p+2]=bits(.2f);}

  for(uint32_t c=0;c<6;++c){normals[3*c+1]=.6f;normals[3*c+2]=.8f;}
  pin[2]=1;++draw.scene_revision;uv_set.scene_revision=frame_set.scene_revision=draw.scene_revision;
 }
 // Extend the same live fixture, preserving canonical Uniform deduplication.
 static void put_word(std::vector<uint8_t>& bank,size_t word,uint32_t value){
  for(uint32_t j=0;j<4;++j)bank.at(4u*word+j)=uint8_t(value>>(8u*j));
 }
 static uint32_t append_uniform(std::vector<uint8_t>& bank,const std::array<float,4>& value){
  namespace pi=rw_property_index;
  rw_gas_execution::require(pi::word(bank.data(),5)==0u); // this fixture has no Fixed descriptors
  const auto i=pi::word(bank.data(),4);put_word(bank,4,i+1u);
  for(float v:value)for(uint32_t j=0;j<4;++j)bank.push_back(uint8_t(bits(v)>>(8u*j)));
  return i;
 }
 static void set_uniform(std::vector<uint8_t>& bank,uint32_t owner,uint32_t semantic,uint32_t index){
  const size_t at=8u+rw_property_index::word(bank.data(),2u)+4u*(size_t(owner)*rw_property_index::count+semantic);
  put_word(bank,at+2u,1u);put_word(bank,at+3u,index);
 }
 // Explicit synthetic numerical witness: seam, per-instance values and sign.
 void numeric_context(){
  instances[1].model_column_major[0]=-1.f;
  for(uint32_t c=0;c<6;++c){normals[3*c+1]=.6f;normals[3*c+2]=.8f;tangents[4*c+3]=c<3?1.f:-1.f;}
  const size_t value_base=8u+8u+4u+32u+6u;
  for(uint32_t inst=0;inst<2;++inst)for(uint32_t own=0;own<2;++own)for(uint32_t k=0;k<(own?6u:4u);++k){
   const size_t p=value_base+40u*inst+16u*own+4u*k;
   gas[p]=bits(.1f+.1f*float(k));gas[p+1]=bits(.2f+.05f*float(own));gas[p+2]=bits(.15f+.04f*float(inst));gas[p+3]=bits(1.f);
  }
  advance_material_revision();
 }
 // Same affine surface field, represented independently as POINT or CORNER.
 // Both instance streams differ, both owner streams differ; no constant-color shortcut.
 void equivalent_domains(bool swapped){
  rw_gas_execution::require((packet.instance_count==2u||packet.instance_count==3u)&&gas.size()==138u&&mesh.index_count==6u);
  constexpr size_t value_base=58u;
  for(uint32_t owner=0;owner<2u;++owner)instructions[owner].meta[6]=owner^(swapped?1u:0u);
  for(uint32_t inst=0;inst<2u;++inst){uint32_t offset=40u*inst;
   for(uint32_t owner=0;owner<2u;++owner){const uint32_t domain=owner^(swapped?1u:0u),count=domain?6u:4u;
    const size_t b=20u+8u*(2u*inst+owner);gas[b+2u]=domain;gas[b+4u]=offset;gas[b+5u]=count;
    for(uint32_t k=0;k<count;++k){const auto vertex=domain?indices[k]:k;const auto at=value_base+offset+4u*k;
     gas[at]=bits(.12f+.08f*float(vertex)+.09f*float(owner));gas[at+1u]=bits(.15f+.07f*float(owner)+.03f*float(vertex));
     gas[at+2u]=bits(.18f+.13f*float(inst)+.02f*float(vertex));gas[at+3u]=bits(1.f);}
    offset+=4u*count;
   }
  }
  advance_material_revision();
 }
 void secondary_context(){
  numeric_context();reflection_scene();activate_coat(true);
  for(uint32_t owner=0;owner<2u;++owner){world_base_normal({-.8f,.6f,0.f,0.f},owner);world_coat_normal({-.8f,0.f,.6f,0.f},owner);}
 }
 void transport_cavity(){
  constexpr float h=.7071067811865475f;
  auto* a=instances[0].model_column_major;auto* b=instances[1].model_column_major;
  a[0]=h;a[2]=-h;a[8]=h;a[10]=h;a[12]=-h;
  b[0]=h;b[2]=h;b[8]=-h;b[10]=h;b[12]=h;
  advance_material_revision();
 }
 void advance_material_revision(){++draw.scene_revision;uv_set.scene_revision=frame_set.scene_revision=draw.scene_revision;++pin[3];}
 // Reflection receiver tilted 45 degrees about Y; target edge-on to camera,
 // facing the actual reflected ray. Same source mesh and MAS owner sequence.
 void reflection_scene(){
  auto* a=instances[0].model_column_major;auto* b=instances[1].model_column_major;
  const float h=.70710678118f;a[0]=h;a[2]=-h;a[8]=h;a[10]=h;
  b[0]=0.f;b[2]=-1.f;b[8]=1.f;b[10]=0.f;
  for(auto* bank:{&contextual_index,&uniform_index}){
   const auto metal=append_uniform(*bank,{.7f,0.f,0.f,0.f});
   put_word(*bank,8u+2u+4u*2u*rw_property_index::count+4u*2u,bits(.12f));
   for(uint32_t owner=0;owner<2;++owner)set_uniform(*bank,owner,2u,metal);
  }
  for(auto& owner:owners){owner.metallic=.7f;owner.roughness=.12f;}
  beauty.key=1.f;beauty.fill=.7f;beauty.rim=.5f;
  packet.indexed=contextual_index.data();packet.indexed_size=contextual_index.size();ordinary.indexed=uniform_index.data();ordinary.indexed_size=uniform_index.size();
  advance_material_revision();
 }
 void activate_coat(bool frame_witness=false){
  for(auto* bank:{&contextual_index,&uniform_index}){
   const auto weight=append_uniform(*bank,{.75f,0.f,0.f,0.f});
   const auto coat_rough=frame_witness?append_uniform(*bank,{.35f,0.f,0.f,0.f}):2u;
   const auto coat_ior=frame_witness?append_uniform(*bank,{2.5f,0.f,0.f,0.f}):(bank==&contextual_index?5u:6u);
   for(uint32_t owner=0;owner<2;++owner){set_uniform(*bank,owner,21u,weight);set_uniform(*bank,owner,22u,bank==&contextual_index?4u:5u);set_uniform(*bank,owner,23u,coat_rough);set_uniform(*bank,owner,25u,coat_ior);}
  }
  packet.indexed=contextual_index.data();packet.indexed_size=contextual_index.size();ordinary.indexed=uniform_index.data();ordinary.indexed_size=uniform_index.size();
  for(auto& owner:owners)owner.clearcoat=.75f;
  advance_material_revision();
 }
 // Duplicate only the canonical owner row for the second primitive of the
 // reflected target. The two owners still share the exact same VM program
 // and original payload; the receiver keeps its original owner and frame.
 void reflection_target_owner(bool receiver=false){
  namespace pi=rw_property_index;
  rw_gas_execution::require(packet.instance_count==2u&&ordinary.instance_count==2u&&spans[3].owner_index==1u&&gas[44]==1u);
  for(auto* bank:{&contextual_index,&uniform_index}){
   rw_gas_execution::require(pi::word(bank->data(),2u)==2u&&pi::word(bank->data(),3u)==2u);
   const size_t start=4u*(10u+4u*pi::count),end=start+16u*pi::count;
   const std::vector<uint8_t> row(bank->begin()+start,bank->begin()+end);
   bank->insert(bank->begin()+end,row.begin(),row.end());
   bank->insert(bank->begin()+40u,{2u,0u,0u,0u});
   put_word(*bank,2u,3u);put_word(*bank,3u,3u);
  }
  const uint32_t span=receiver?1u:3u,binding=receiver?28u:44u;
  rw_gas_execution::require(spans[span].owner_index==1u&&gas[binding]==1u);
  spans[span].owner_index=2u;gas[binding]=2u;owners[2]=owners[1];ordinary_maps[2]=ordinary_maps[1];
  packet.instance_count=ordinary.instance_count=3u;
  packet.indexed=contextual_index.data();packet.indexed_size=contextual_index.size();ordinary.indexed=uniform_index.data();ordinary.indexed_size=uniform_index.size();
  advance_material_revision();
 }
 void world_base_normal(const std::array<float,4>& value={.6f,0.f,.8f,0.f},uint32_t owner=1u){
  const auto direction=append_uniform(contextual_index,value);
  set_uniform(contextual_index,owner,37u,direction);packet.indexed=contextual_index.data();packet.indexed_size=contextual_index.size();
  advance_material_revision();
 }
 // One real Fixed NormalTS artifact in the canonical image bank, no legacy map.
 // Other owners keep their original neutral NormalTS row. Payload is immutable
 // for the lifetime of the synchronous hardware fixture request.
 void fixed_world_normal_map(uint32_t owner=1u){
  namespace pi=rw_property_index;
  rw_gas_execution::require(packet.image_count==0u&&pi::word(contextual_index.data(),5u)==0u&&owner<packet.instance_count);
  rw_gas_execution::require(rw_typed_texture::plan_layout(3u,4u,4u,1ull<<20,1ull<<20,normal_layout));
  normal_header={rw_typed_texture::carrier_version,sizeof(normal_header),3u,6u,4u,4u,normal_layout.count,0u,normal_layout.tight_bytes,{1}};
  rw_gas_execution::require(normal_layout.count==3u&&normal_layout.tight_bytes==84u);
  normal_pixels.resize(size_t(normal_layout.tight_bytes));
  for(size_t p=0;p<normal_pixels.size();p+=4u){normal_pixels[p]=166u;normal_pixels[p+1u]=128u;normal_pixels[p+2u]=249u;normal_pixels[p+3u]=255u;}
  normal_image={{sizeof(rw_artifact_ffi::Request),rw_artifact_ffi::version,&normal_header,normal_layout.mips,normal_layout.count,0u,normal_pixels.data(),normal_layout.tight_bytes,normal_key,normal_hash,1ull<<20,1ull<<20,1ull<<20,1ull<<20},9u,0u};
  const size_t at=8u+pi::word(contextual_index.data(),2u)+4u*(size_t(owner)*pi::count+pi::normal_ts);
  put_word(contextual_index,5u,1u);put_word(contextual_index,7u,1u);
  put_word(contextual_index,at+2u,2u);put_word(contextual_index,at+3u,0u);
  for(uint32_t n:{0u,bits(100.f),0u,bits(1.f),0u,bits(1.f),0u,0u,0u,0u,bits(100.f)})for(uint32_t j=0;j<4u;++j)contextual_index.push_back(uint8_t(n>>(8u*j)));
  packet.image_count=1u;packet.images=&normal_image;packet.indexed=contextual_index.data();packet.indexed_size=contextual_index.size();
  advance_material_revision();
 }
 static constexpr std::array<float,4> coat_witness_direction(){return {.28f,.21f,.9367497f,0.f};}
 // Activate only the isolated canonical owner, leaving the other instance's
 // original owner inactive. Must precede Fixed descriptors.
 void reflection_owner_coat(uint32_t owner){
  rw_gas_execution::require(owner==2u&&packet.instance_count==3u);
  const auto weight=append_uniform(contextual_index,{.85f,0.f,0.f,0.f});
  const auto rough=append_uniform(contextual_index,{.12f,0.f,0.f,0.f});
  const auto ior=append_uniform(contextual_index,{2.5f,0.f,0.f,0.f});
  set_uniform(contextual_index,owner,21u,weight);set_uniform(contextual_index,owner,22u,4u);
  set_uniform(contextual_index,owner,23u,rough);set_uniform(contextual_index,owner,25u,ior);
  owners[owner].clearcoat=.85f;packet.indexed=contextual_index.data();packet.indexed_size=contextual_index.size();advance_material_revision();
 }
 void world_coat_normal(const std::array<float,4>& value={.6f,0.f,.8f,0.f},uint32_t owner=1u){
  const auto direction=append_uniform(contextual_index,value);
  set_uniform(contextual_index,owner,39u,direction);packet.indexed=contextual_index.data();packet.indexed_size=contextual_index.size();
  advance_material_revision();
 }
 std::shared_ptr<const rw_gas_execution::Snapshot> capture()const{
  rw_immutable_scene_payload::Counters counters{};
  std::vector<rw_immutable_scene_payload::Mesh> geometry={rw_immutable_scene_payload::Mesh::capture(xyz,12,indices,6,nullptr,counters)};
  return rw_gas_execution::Snapshot::capture_native_indexed(gas,packet,{rows,rows+2},{spans,spans+4},geometry,{draw.scene_revision,pin},draw,{instance_uids[0],instance_uids[1]},{mesh_uids[0]});
 }
};
// Independent analytical intersection with the two known planar quads. No
// renderer, barycentric helper or GAS bank is consulted by this oracle.
struct NumericReference {uint32_t instance=0,owner=0;std::array<float,3> bary{};std::array<float,4> value{};};
inline bool numeric_reference(uint32_t x,uint32_t y,uint32_t w,uint32_t h,uint32_t channel,NumericReference& out){
 const float wx=4.f*(2.f*(float(x)+.5f)/float(w)-1.f),wy=2.f*(1.f-2.f*(float(y)+.5f)/float(h));
 out.instance=wx>0.f?1u:0u;
 const float lx=(wx-(out.instance?1.5f:-1.5f))*(out.instance?-1.f:1.f);
 if(std::abs(lx)>.90f||std::abs(wy)>.90f)return false;
 const float u=(lx+1.f)*.5f,v=(wy+1.f)*.5f;
 if(std::abs(u-v)<.04f)return false;
 out.owner=u>v?0u:1u;
 out.bary=out.owner?std::array<float,3>{{1.f-v,u,v-u}}:std::array<float,3>{{1.f-u,u-v,v}};
 const float localSign=out.owner?-1.f:1.f,mirror=out.instance?-1.f:1.f,sign=localSign*mirror;
 const float instanceId=float(out.instance+1u);
 switch(channel){
  case 0:out.value={{float(out.owner+1u),.002f*u+(out.owner?.01f:0.f),.002f*v,instanceId}};break;
  case 1:out.value={{.1f+.1f*(out.owner?3.f*out.bary[0]+4.f*out.bary[1]+5.f*out.bary[2]:out.bary[1]+2.f*out.bary[2]),.2f+.05f*float(out.owner),.15f+.04f*float(out.instance),instanceId}};break;
  case 2:out.value={{0.f,.6f,.8f,sign}};break;
  case 3:out.value={{mirror,0.f,0.f,sign}};break;
  case 4:out.value={{0.f,.8f*localSign,-.6f*localSign,sign}};break;
  default:return false;
 }
 return true;
}

// WB28: independent two-plane analytical reference. Orthographic primary
// intersects the 45-degree receiver, then travels +X to the vertical target.
// Exclude primary silhouettes, target seams and target edges.
inline bool secondary_reference(uint32_t x,uint32_t y,uint32_t w,uint32_t h,uint32_t channel,NumericReference& out){
 const double wx=4.*(2.*(double(x)+.5)/double(w)-1.),wy=2.*(1.-2.*(double(y)+.5)/double(h));
 const double lx=wx+1.5;
 if(std::abs(lx)>.60||std::abs(wy)>.90)return false;
 const float u=float((lx+1.)*.5),v=float((wy+1.)*.5);
 if(std::abs(u-v)<.04f)return false;
 out.instance=1u;out.owner=u>v?0u:1u;
 out.bary=out.owner?std::array<float,3>{{1.f-v,u,v-u}}:std::array<float,3>{{1.f-u,u-v,v}};
 const float localSign=out.owner?-1.f:1.f,sign=-localSign;
 switch(channel){
  case 0:out.value={{float(out.owner+1u),.002f*u+(out.owner?.01f:0.f),.002f*v,2.f}};break;
  case 1:out.value={{.1f+.1f*(out.owner?3.f*out.bary[0]+4.f*out.bary[1]+5.f*out.bary[2]:out.bary[1]+2.f*out.bary[2]),.2f+.05f*float(out.owner),.19f,2.f}};break;
  case 2:out.value={{-.8f,-.6f,0.f,sign}};break;
  case 3:out.value={{0.f,0.f,-1.f,sign}};break;
  case 4:out.value={{-.6f*localSign,.8f*localSign,0.f,sign}};break;
  case 5:out.value={{-.8f,.6f,0.f,float(out.owner+1u)}};break;
  case 6:out.value={{-.8f,0.f,.6f,float(out.owner+1u)}};break;
  case 7:out.value={{0.f,0.f,-1.f,float(out.owner+1u)}};break;
  case 8:out.value={{-.6f,0.f,-.8f,float(out.owner+1u)}};break;
  default:return false;
 }
 return true;
}
// WB33: an independent analytic intersection oracle for the real production
// RayQuery ray, including misses, with no shader/VM/interpolation code reuse.
struct ReflectionWitness {size_t launched=0,miss=0,empty=0,ambiguous=0;std::array<size_t,4> target{};double max_error=0.;};
inline float witness_float(uint32_t w){float f;std::memcpy(&f,&w,4u);return f;}
inline void reflection_witness_record(const uint32_t* row,uint32_t lobe,bool edited,ReflectionWitness& stats){
 const auto fail=[](){throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_ORACLE");};
 const auto v=[&](size_t i){return double(witness_float(row[i]));};
 const auto close=[&](size_t i,double expected){const double e=std::abs(v(i)-expected);stats.max_error=(std::max)(stats.max_error,e);if(e>2e-4*(1.+std::abs(expected)))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_ORACLE_FIELD:"+std::to_string(i)+";actual="+std::to_string(v(i))+";expected="+std::to_string(expected)+";instance="+std::to_string(row[0])+";primitive="+std::to_string(row[1])+";lobe="+std::to_string(lobe));};
 if(lobe>=2u)fail();
 if(row[3]==0u){for(size_t i=0;i<RW_GAS_REFLECTION_AOV_WORDS;++i)if(row[i])fail();++stats.empty;return;}
 if(row[3]!=1u&&row[3]!=3u)fail();
 ++stats.launched;for(size_t i=4;i<RW_GAS_REFLECTION_AOV_WORDS;++i)if(!std::isfinite(v(i)))fail();
 if(v(39)<=0.||v(43)<=v(39)||std::abs(v(40)*v(40)+v(41)*v(41)+v(42)*v(42)-1.)>2e-4)fail();
 const double h=std::sqrt(.5);double nearest=v(43),u=0.,w=0.;int hit=-1;bool boundary=false;
 for(int inst=0;inst<2;++inst){
  const double nx=inst?1.:h,nz=inst?0.:h,px=inst?1.5:-1.5;
  const double denom=nx*v(40)+nz*v(42);if(std::abs(denom)<1e-8)continue;
  const double t=(nx*(px-v(36))-nz*v(38))/denom;
  if(t<v(39)-.0002||t>v(43)+.0002)continue;
  const double x=v(36)+t*v(40),y=v(37)+t*v(41),z=v(38)+t*v(42);
  const double lx=inst?-z:h*(x+1.5)-h*z;
  // WB34: target is half-height; receiver still spans the full source quad.
  const double ly=inst?2.*y:y;
  if(std::abs(lx)>1.0002||std::abs(ly)>1.0002)continue;
  if(std::abs(std::abs(lx)-1.)<.0002||std::abs(std::abs(ly)-1.)<.0002||std::abs(t-v(39))<.0002||std::abs(t-v(43))<.0002||std::abs(lx-ly)<.0002)boundary=true;
  if(t>=v(39)&&t<nearest&&std::abs(lx)<=1.&&std::abs(ly)<=1.){hit=inst;nearest=t;u=(lx+1.)*.5;w=(ly+1.)*.5;}
 }
 if(row[3]==3u){for(size_t i=0;i<36u;++i)if(i!=3u&&row[i])fail();}
 if(boundary){++stats.ambiguous;return;}
 if(hit<0){if(row[3]!=3u)fail();++stats.miss;return;}
 const uint32_t prim=u>w?0u:1u,owner=hit==1&&prim==1u?2u:prim;
 if(row[3]!=1u||row[0]!=uint32_t(hit+1)||row[1]!=prim+1u||row[2]!=owner+1u)fail();
 const std::array<double,3> bary=prim?std::array<double,3>{1.-w,u,w-u}:std::array<double,3>{1.-u,u-w,w};
 for(size_t i=0;i<3u;++i){close(4+i,bary[i]);}close(7,nearest);
 close(8,.002*u+(prim?.01:0.));close(9,.002*w);close(10,.7);close(11,.12);
 double red=.1+.1*(prim?3.*bary[0]+4.*bary[1]+5.*bary[2]:bary[1]+2.*bary[2]);
 double green=.2+.05*prim,blue=.15+.04*hit;
 if(edited&&hit==1&&prim){red=.9*bary[0]+.15*(bary[1]+bary[2]);green=.05;blue=.05*bary[0]+.85*(bary[1]+bary[2]);}
 close(12,red);close(13,green);close(14,blue);close(15,.75);
 const double nx=hit?1.:h,nz=hit?0.:h,sign=(nx*v(40)+nz*v(42))>0.?-1.:1.;
 const std::array<double,3> bn=owner==2u?std::array<double,3>{-.8,.6,0.}:std::array<double,3>{sign*nx,0.,sign*nz};
 const std::array<double,3> cn=owner==2u?std::array<double,3>{-.8,0.,.6}:bn;
 const std::array<double,3> bt={hit?0.:h,0.,hit?-1.:-h};
 const std::array<double,3> ct=owner==2u?std::array<double,3>{-.6,0.,-.8}:bt;
 for(size_t i=0;i<3u;++i){close(16+i,bn[i]);close(20+i,bt[i]);close(24+i,cn[i]);close(28+i,ct[i]);close(32+i,v(36+i)+nearest*v(40+i));}
 close(19,0.);close(23,0.);close(27,(1.5/3.5)*(1.5/3.5));close(31,0.);close(35,1.);
 if(hit==1)++stats.target[lobe*2u+prim];
}
inline ReflectionWitness verify_reflection_witness(const std::vector<uint32_t>& data,uint32_t width,uint32_t height,bool edited){
 if(!rw_gas_reflection_aov::byte_count(width,height)||data.size()*sizeof(uint32_t)!=rw_gas_reflection_aov::byte_count(width,height))throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_EXTENT");
 // Report raw GPU status before any oracle exception. A zeroed buffer or
 // unevaluated hit cannot be mistaken for insufficient geometric coverage.
 size_t states[2][5]{};
 for(size_t i=0;i<data.size();i+=RW_GAS_REFLECTION_AOV_WORDS){const auto lobe=i/RW_GAS_REFLECTION_AOV_WORDS%2u;const auto state=(std::min)(data[i+3u],4u);++states[lobe][state];}
 for(uint32_t lobe=0;lobe<2u;++lobe)std::printf("[REFLECTION RAW STATUS] lobe=%u empty=%zu evaluated=%zu invalid=%zu miss=%zu unknown=%zu\n",lobe,states[lobe][0],states[lobe][1],states[lobe][2],states[lobe][3],states[lobe][4]);
 std::fflush(stdout);
 ReflectionWitness stats;for(size_t i=0;i<data.size();i+=RW_GAS_REFLECTION_AOV_WORDS)reflection_witness_record(data.data()+i,uint32_t(i/RW_GAS_REFLECTION_AOV_WORDS%2u),edited,stats);
 std::printf("[REFLECTION ACTUAL AOV] launched=%zu miss=%zu empty=%zu ambiguous=%zu base=%zu,%zu coat=%zu,%zu max=%g\n",stats.launched,stats.miss,stats.empty,stats.ambiguous,stats.target[0],stats.target[1],stats.target[2],stats.target[3],stats.max_error);std::fflush(stdout);
 if(!stats.empty||!stats.miss||*std::min_element(stats.target.begin(),stats.target.end())<16u)throw std::runtime_error("RW_GAS_PRODUCTION_REFLECTION_COVERAGE");
 return stats;
}
// WB27: independent screen-space oracle for the known planar fixture. It
// projects literal source vertices and computes barycentrics in double,
// never calling GPU geometry interpolation, bank reader or camera helpers.
struct PrimaryReference {uint32_t instance=0,owner=0;std::array<double,3> bary{};};
inline bool primary_reference(const Fixture& f,uint32_t x,uint32_t y,PrimaryReference& out){
 constexpr double vertices[4][3]={{-1,-1,0},{1,-1,0},{1,1,0},{-1,1,0}};
 constexpr uint32_t triangles[2][3]={{0,1,2},{0,2,3}};
 const double sx=2.*(double(x)+.5)/f.draw.width-1.,sy=1.-2.*(double(y)+.5)/f.draw.height;
 const float* vp=f.draw.view_projection_column_major;
 if(vp[3]!=0.f||vp[7]!=0.f||vp[11]!=0.f||vp[15]!=1.f)throw std::runtime_error("RW_GAS_PRIMARY_QA_ORTHOGRAPHIC");
 bool found=false;double nearest=2.;
 for(uint32_t inst=0;inst<2u;++inst){const auto* m=f.instances[inst].model_column_major;
  for(uint32_t own=0;own<2u;++own){double px[3]{},py[3]{},pz[3]{};
   for(uint32_t c=0;c<3u;++c){const auto& v=vertices[triangles[own][c]];double w[3]{};
    for(uint32_t k=0;k<3u;++k)w[k]=double(m[k])*v[0]+double(m[4u+k])*v[1]+double(m[8u+k])*v[2]+m[12u+k];
    px[c]=vp[0]*w[0]+vp[4]*w[1]+vp[8]*w[2]+vp[12];py[c]=vp[1]*w[0]+vp[5]*w[1]+vp[9]*w[2]+vp[13];pz[c]=vp[2]*w[0]+vp[6]*w[1]+vp[10]*w[2]+vp[14];}
   const double det=(py[1]-py[2])*(px[0]-px[2])+(px[2]-px[1])*(py[0]-py[2]);
   if(std::abs(det)<1.e-10)continue;
   const double a=((py[1]-py[2])*(sx-px[2])+(px[2]-px[1])*(sy-py[2]))/det;
   const double b=((py[2]-py[0])*(sx-px[2])+(px[0]-px[2])*(sy-py[2]))/det;const double c=1.-a-b;
   if((std::min)({a,b,c})<.06)continue;
   const double z=a*pz[0]+b*pz[1]+c*pz[2];
   if(z<0.||z>1.||z>=nearest)continue;
   nearest=z;out={inst,own,{{a,b,c}}};found=true;
  }
 }
 return found;
}
inline float half_to_float(uint16_t word){
 const unsigned e=(word>>10u)&31u,m=word&1023u;
 if(e==31u)throw std::runtime_error("RW_GAS_PRIMARY_QA_NONFINITE");
 const float value=e?std::ldexp(float(1024u+m),int(e)-25):std::ldexp(float(m),-24);
 return word&0x8000u?-value:value;
}
// WB34: diagnose a missing receiver/Coat lobe independently of the
// secondary witness. The same fenced frame exposes its actual MRT weights.
inline void verify_reflection_receiver_support(const Fixture& f,const std::vector<uint16_t>& weights,const std::vector<uint32_t>& witness){
 const size_t count=size_t(f.draw.width)*f.draw.height;
 if(weights.size()!=count*2u||witness.size()!=count*2u*RW_GAS_REFLECTION_AOV_WORDS)throw std::runtime_error("RW_GAS_REFLECTION_RECEIVER_EXTENT");
 size_t groups[2]{},weighted[4]{},launched[4]{};
 for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width;++x){PrimaryReference ref;if(!primary_reference(f,x,y,ref)||ref.instance!=0u)continue;
  ++groups[ref.owner];const size_t pixel=size_t(y)*f.draw.width+x;
  for(uint32_t lobe=0;lobe<2u;++lobe){const auto w=half_to_float(weights[2u*pixel+lobe]);const size_t g=2u*ref.owner+lobe;
   if(w>0.f&&w<=1.f)++weighted[g];
   if(witness[(2u*pixel+lobe)*RW_GAS_REFLECTION_AOV_WORDS+3u]!=0u)++launched[g];
  }
 }
 std::printf("[REFLECTION RECEIVER] owners=%zu,%zu weighted=%zu,%zu,%zu,%zu launched=%zu,%zu,%zu,%zu\n",groups[0],groups[1],weighted[0],weighted[1],weighted[2],weighted[3],launched[0],launched[1],launched[2],launched[3]);std::fflush(stdout);
 if(*std::min_element(groups,groups+2u)<32u||*std::min_element(weighted,weighted+4u)<16u||*std::min_element(launched,launched+4u)<16u)throw std::runtime_error("RW_GAS_REFLECTION_RECEIVER_COVERAGE");
}
inline std::array<float,2> upper_oct(const std::array<float,3>& n){const float d=std::abs(n[0])+std::abs(n[1])+std::abs(n[2]);return {{n[0]/d,n[1]/d}};}
struct PrimaryNumericResult {size_t groups[4]{};float maxBase=0.f,maxCoat=0.f,maxGeometry=0.f;};
inline PrimaryNumericResult verify_primary_guides(const Fixture& f,const std::vector<uint16_t>& base,const std::vector<uint16_t>& frames={},const std::vector<uint16_t>& weights={}){
 const size_t count=size_t(f.draw.width)*f.draw.height;const bool reflection=!frames.empty();
 if(base.size()!=2u*count||(reflection?(frames.size()!=4u*count||weights.size()!=2u*count):!weights.empty()))throw std::runtime_error("RW_GAS_PRIMARY_QA_ARRAY_EXTENT");
 // Inspect all half-float payloads, not just oracle pixels.
 for(const auto* values:{&base,&frames,&weights})for(auto v:*values)(void)half_to_float(v);
 PrimaryNumericResult result{};constexpr float h=.70710678118f;
 for(uint32_t y=0;y<f.draw.height;++y)for(uint32_t x=0;x<f.draw.width;++x){PrimaryReference ref;if(!primary_reference(f,x,y,ref))continue;
  if(reflection&&ref.instance!=0u)continue; // actual edge-on secondary target is not a primary guide
  const auto i=size_t(y)*f.draw.width+x;++result.groups[2u*ref.instance+ref.owner];
  const auto expected=upper_oct(ref.owner?std::array<float,3>{{.6f,0.f,.8f}}:reflection?std::array<float,3>{{h,0.f,h}}:std::array<float,3>{{0.f,.6f,.8f}});
  for(uint32_t c=0;c<2u;++c)result.maxBase=(std::max)(result.maxBase,std::abs(half_to_float(base[2u*i+c])-expected[c]));
  if(reflection){const auto coat=upper_oct(ref.owner?std::array<float,3>{{0.f,.6f,.8f}}:std::array<float,3>{{h,0.f,h}});const auto geom=upper_oct({{h,0.f,h}});
   for(uint32_t c=0;c<2u;++c){result.maxCoat=(std::max)(result.maxCoat,std::abs(half_to_float(frames[4u*i+c])-coat[c]));result.maxGeometry=(std::max)(result.maxGeometry,std::abs(half_to_float(frames[4u*i+2u+c])-geom[c]));}
   const auto wb=half_to_float(weights[2u*i]),wc=half_to_float(weights[2u*i+1u]);if(wb<0.f||wb>1.f||wc<=0.f||wc>1.f)throw std::runtime_error("RW_GAS_PRIMARY_QA_REFLECTION_WEIGHTS");
  }
 }
 const size_t required=reflection?2u:4u;
 if(*std::min_element(result.groups,result.groups+required)<32u||result.maxBase>1.e-3f||result.maxCoat>1.e-3f||result.maxGeometry>1.e-3f)throw std::runtime_error("RW_GAS_PRIMARY_QA_CPU_PARITY");
 return result;
}
// FINAL guides are AA means, not center-ray AOV. Compare affine R with
// exact half-pixel bound, and constant G/B/coverage/N with FP32 tolerance.
struct GuideNumericResult {size_t groups[4]{};size_t sky=0;float maxRed=0.f,maxConstant=0.f,maxNormal=0.f;};
inline GuideNumericResult verify_final_numeric_guides(const std::vector<float>& albedo,const std::vector<float>& normal,uint32_t w,uint32_t h,bool equivalent=false){
 if(w<128u||h<64u||albedo.size()!=size_t(w)*h*4u||normal.size()!=albedo.size())throw std::runtime_error("RW_GAS_FINAL_NUMERIC_EXTENT");
 GuideNumericResult result{};
 for(uint32_t y=0;y<h;++y)for(uint32_t x=0;x<w;++x){const size_t p=(size_t(y)*w+x)*4u;
  for(uint32_t c=0;c<4u;++c)if(!std::isfinite(albedo[p+c])||!std::isfinite(normal[p+c]))throw std::runtime_error("RW_GAS_FINAL_NUMERIC_NONFINITE");
  if(x>w/2u-8u&&x<w/2u+8u){for(uint32_t c=0;c<4u;++c)if(albedo[p+c]!=0.f||normal[p+c]!=0.f)throw std::runtime_error("RW_GAS_FINAL_NUMERIC_SKY");++result.sky;}
  NumericReference ref;if(!numeric_reference(x,y,w,h,1u,ref))continue;
  ++result.groups[2u*ref.instance+ref.owner];
  // The original fields use independent constants G/B; the two domain
  // equivalence variants use a different piecewise-linear vertex field.
  // Bound the exact mean's departure from the pixel-center value by the
  // maximum half-pixel displacement of each linear interpolant.
  const float vertex=ref.owner?2.f*ref.bary[1]+3.f*ref.bary[2]:ref.bary[1]+2.f*ref.bary[2];
  const float vertexBound=2.f/float(w)+(ref.owner?3.f:1.f)/float(h);
  const float redExpected=equivalent?.12f+.08f*vertex+.09f*float(ref.owner):ref.value[0];
  const float red=std::abs(albedo[p]-redExpected);
  const float redBound=(equivalent?.08f*vertexBound:.2f/float(w)+(ref.owner?.2f:.1f)/float(h))+2.e-4f;
  result.maxRed=(std::max)(result.maxRed,red);
  if(red>redBound)throw std::runtime_error("RW_GAS_FINAL_NUMERIC_INTERPOLATION");
  if(equivalent){
   if(std::abs(albedo[p+1u]-(.15f+.07f*float(ref.owner)+.03f*vertex))>.03f*vertexBound+2.e-4f||
      std::abs(albedo[p+2u]-(.18f+.13f*float(ref.instance)+.02f*vertex))>.02f*vertexBound+2.e-4f)throw std::runtime_error("RW_GAS_FINAL_NUMERIC_DOMAIN_RGB");
  }else for(uint32_t c=1u;c<3u;++c)result.maxConstant=(std::max)(result.maxConstant,std::abs(albedo[p+c]-ref.value[c]));
  result.maxConstant=(std::max)(result.maxConstant,std::abs(albedo[p+3u]-1.f));
  const std::array<float,4> expected=ref.owner?std::array<float,4>{{.6f,0.f,.8f,1.f}}:std::array<float,4>{{0.f,.6f,.8f,1.f}};
  for(uint32_t c=0;c<4u;++c)result.maxNormal=(std::max)(result.maxNormal,std::abs(normal[p+c]-expected[c]));
 }
 if(!result.sky||*std::min_element(result.groups,result.groups+4u)<64u||result.maxConstant>2.e-4f||result.maxNormal>2.e-4f)throw std::runtime_error("RW_GAS_FINAL_NUMERIC_CPU_PARITY");
 return result;
}
// Same target, same camera/light/settings, different representation. This is
// NOT an absolute cross-target radiance reference. No equal-empty shortcut.
inline void verify_domain_display(const std::vector<uint8_t>& before,const std::vector<uint8_t>& a,const std::vector<uint8_t>& b){
 if(a.empty()||a.size()%4u||a.size()!=b.size()||a.size()!=before.size())throw std::runtime_error("RW_GAS_DOMAIN_EXTENT");
 size_t changed=0;int maximum=0;
 for(size_t p=0;p<a.size();p+=4u){int difference=0;
  for(uint32_t c=0;c<4u;++c){maximum=(std::max)(maximum,std::abs(int(a[p+c])-int(b[p+c])));if(c<3u)difference=(std::max)(difference,std::abs(int(before[p+c])-int(a[p+c])));}
  if(difference>=4)++changed;
  for(const auto* pixels:{&a,&b})if((*pixels)[p]>240u&&(*pixels)[p+1u]<16u&&(*pixels)[p+2u]>240u)throw std::runtime_error("RW_GAS_DOMAIN_DIAGNOSTIC");
 }
 if(changed<32u||maximum>1)throw std::runtime_error("RW_GAS_DOMAIN_DISPLAY_PARITY");
 std::printf("[GAS DOMAIN DISPLAY] changed=%zu max_delta=%d\n",changed,maximum);
}
inline void verify_domain_hdr(const std::vector<float>& before,const std::vector<float>& a,const std::vector<float>& b){
 if(a.empty()||a.size()%4u||a.size()!=b.size()||a.size()!=before.size())throw std::runtime_error("RW_GAS_DOMAIN_HDR_EXTENT");
 double changed=0.;float maximum=0.f;
 for(size_t i=0;i<a.size();++i){if(!std::isfinite(a[i])||!std::isfinite(b[i])||!std::isfinite(before[i]))throw std::runtime_error("RW_GAS_DOMAIN_HDR_NONFINITE");
  const float delta=std::abs(a[i]-b[i]);maximum=(std::max)(maximum,delta);if(delta>2.e-4f*(1.f+std::abs(a[i])))throw std::runtime_error("RW_GAS_DOMAIN_HDR_PARITY");
  if(i%4u!=3u)changed+=std::abs(double(a[i])-before[i]);
 }
 if(changed<1.)throw std::runtime_error("RW_GAS_DOMAIN_HDR_INACTIVE");
 std::printf("[GAS DOMAIN HDR] change=%g max_delta=%g\n",changed,maximum);
}

}
