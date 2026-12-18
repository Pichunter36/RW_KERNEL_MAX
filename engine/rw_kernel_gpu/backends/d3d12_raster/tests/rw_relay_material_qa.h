#pragma once
// Isolated hardware/portable QA only: exact 1x1 white SRGB source, owner 1
// direct map, owner 2 Dynamic program. No texture file, JS math or project data.
#include "../rw_raster_backend_abi.h"
#include "../../shared/rw_relay_geometry.h"
#include "../rw_compiled_binding_layout.h"
#include <array>
#include <vector>
namespace rw_relay_qa {
// Independent indexed-only packet for a reflected cube and unbound mirror.
// This is an executable wire fixture, not a second material producer.
struct IndexedReflectionFixture {
 std::array<RwRasterMaterialInstanceV8,2> maps{};
 std::vector<uint8_t> bytes;
 rw_compiled_material::Request packet{};
 explicit IndexedReflectionFixture(const RwRasterBeautyMaterialV1& cube,bool general=false,float dielectricIor=1.5f,float coatRoughness=.8f,float coatIor=1.5f,std::array<float,3> coatColor={1.f,1.f,1.f}){
  namespace pi=rw_property_index;
  for(auto& map:maps)map=rw_material_repeat_axes::gpu_disabled();
  const auto put=[&](uint32_t v){for(uint32_t b=0;b<4u;++b)bytes.push_back(uint8_t(v>>(8u*b)));};
  const auto putf=[&](float v){uint32_t bits=0;std::memcpy(&bits,&v,4u);put(bits);};
  for(uint32_t v:{pi::abi,pi::count,2u,1u,general?12u:9u,0u,0u,0u,0u,pi::none})put(v);
  for(uint32_t id=0;id<pi::count;++id){
   uint32_t tag=1u,index=0u;
   if(id==0u||id==4u||id==8u||id==15u||id==25u||id==34u||id==35u)index=1u;
   if(id==1u)index=3u;
   if(id==2u)index=5u;
   if(id==6u)index=2u;
   if(id==5u)index=7u;
   if(id==8u)index=8u;
   if(id==21u)index=6u;
   if(general&&id==23u)index=9u;
   if(general&&id==22u)index=10u;
   if(general&&id==25u)index=11u;
   if(id==pi::normal_ts)index=4u;
   if(pi::context(id)!=pi::none){tag=4u;index=pi::context(id);}
   for(uint32_t v:{id,pi::kinds[id],tag,index})put(v);
  }
  for(float v:{0.f,0.f,0.f,0.f,1.f,0.f,0.f,0.f,cube.roughness,0.f,0.f,0.f,cube.base_color_linear[0],cube.base_color_linear[1],cube.base_color_linear[2],0.f,0.f,0.f,1.f,0.f,cube.metallic,0.f,0.f,0.f,cube.clearcoat,0.f,0.f,0.f,1.f,1.f,1.f,0.f,dielectricIor,0.f,0.f,0.f})putf(v);
  if(general)for(float v:{coatRoughness,0.f,0.f,0.f,coatColor[0],coatColor[1],coatColor[2],0.f,coatIor,0.f,0.f,0.f})putf(v);
  packet={sizeof(packet),rw_compiled_material::version,0,2,nullptr,maps.data(),1ull<<20,1ull<<20,nullptr,bytes.data(),bytes.size()};
  if(!rw_compiled_material::admit(packet))throw std::runtime_error("REFLECTION_QA_INDEXED_PACKET");
 }
 // WB37: actual exact R8 roughness source (1 or .8), projected through
 // the existing indexed carrier. Each fixture owns every borrowed byte.
 rw_typed_texture::Layout roughLayout{};
 rw_typed_texture::TextureHeader roughHeader{};
 std::array<uint8_t,1> roughPixel{};
 std::array<uint8_t,32> roughKey{},roughHash{};
 rw_compiled_material::Image roughImage{};
 std::array<rw_material_execution::Slots,2> roughSlots{};
 rw_material_execution::Instruction roughInstruction{};
 rw_material_execution::Span roughSpan{0u,1u};
 uint32_t roughSource=0u;
 rw_material_execution::Request roughExecution{};
 void bind_roughness_rate(bool dynamic,uint8_t pixel,uint32_t semantic=6u){
  namespace pi=rw_property_index;namespace ex=rw_material_execution;
  if(packet.image_count||packet.execution||(semantic!=6u&&semantic!=27u)||(semantic==6u&&pi::word(bytes.data(),4u)!=12u)||(pixel!=255u&&pixel!=153u&&pixel!=77u))throw std::runtime_error("FINAL_SURFACE_RATE_FIXTURE_SCOPE");
  const size_t records=10u,uniformStart=records+4u*pi::count;
  std::array<float,4> old{};if(!pi::uniform_value(bytes.data(),bytes.size(),0u,semantic,old)||old[0]!=float(pixel)/255.f)throw std::runtime_error("FINAL_SURFACE_RATE_FIXTURE_VALUE");
  const auto set=[&](size_t w,uint32_t v){for(uint32_t b=0;b<4u;++b)bytes[4u*w+b]=uint8_t(v>>(8u*b));};
  const auto oldIndex=pi::word(bytes.data(),records+4u*semantic+3u);const auto oldCount=pi::word(bytes.data(),4u);
  // Remove the now unused Uniform row; preserve the exact other semantic rows.
  for(uint32_t id=0;id<pi::count;++id){const size_t at=records+4u*id;
   if(id==semantic){set(at+2u,dynamic?3u:2u);set(at+3u,0u);}
   else if(pi::word(bytes.data(),at+2u)==1u&&pi::word(bytes.data(),at+3u)>oldIndex)set(at+3u,pi::word(bytes.data(),at+3u)-1u);
  }
  bytes.erase(bytes.begin()+ptrdiff_t(4u*(uniformStart+4u*oldIndex)),bytes.begin()+ptrdiff_t(4u*(uniformStart+4u*(oldIndex+1u))));
  set(4u,oldCount-1u);set(5u,dynamic?0u:1u);set(6u,dynamic?1u:0u);set(7u,1u);
  roughPixel[0]=pixel;roughKey[0]=0x79u;roughKey[1]=pixel;
  roughHash=pixel==77u?std::array<uint8_t,32>{0x08,0xf2,0x71,0x88,0x7c,0xe9,0x47,0x07,0xda,0x82,0x2d,0x52,0x63,0xba,0xe1,0x9d,0x55,0x19,0xcb,0x36,0x14,0xe0,0xda,0xed,0xc4,0xc7,0xce,0x5d,0xab,0x74,0x73,0xf1}:pixel==255u?std::array<uint8_t,32>{0xa8,0x10,0x0a,0xe6,0xaa,0x19,0x40,0xd0,0xb6,0x63,0xbb,0x31,0xcd,0x46,0x61,0x42,0xeb,0xbd,0xbd,0x51,0x87,0x13,0x1b,0x92,0xd9,0x38,0x18,0x98,0x78,0x32,0xeb,0x89}:std::array<uint8_t,32>{0xfd,0x95,0x28,0xb9,0x20,0xd6,0xd3,0x95,0x6e,0x9e,0x16,0x11,0x45,0x23,0xe1,0x88,0x9c,0x75,0x1e,0x8c,0x1e,0x04,0x01,0x82,0x11,0x6d,0x4c,0x90,0x6b,0x43,0xf5,0x58};
  if(!rw_typed_texture::plan_layout(1,1,1,1ull<<20,1ull<<20,roughLayout))throw std::runtime_error("FINAL_SURFACE_RATE_LAYOUT");
  roughHeader={rw_typed_texture::carrier_version,sizeof(roughHeader),1,3,1,1,roughLayout.count,0,roughLayout.tight_bytes,{}};
  std::copy(roughKey.begin(),roughKey.end(),roughHeader.source_identity);
  roughImage={{sizeof(rw_artifact_ffi::Request),rw_artifact_ffi::version,&roughHeader,roughLayout.mips,roughLayout.count,0,roughPixel.data(),roughPixel.size(),roughKey.data(),roughHash.data(),1ull<<20,1ull<<20,1ull<<20,1ull<<20},semantic==6u?4u:13u,0u};
  if(dynamic){
   for(auto& slot:roughSlots)slot=ex::disabled();
   if(semantic==6u)roughSlots[0].programs[2]=0u;
   roughInstruction={{ex::sample,ex::scalar,ex::none,ex::none,ex::none,0u,0u,0u},{72.f,50.f,1.f,0.f,0.f,0.f,0.f,0.f}};
   roughExecution={1u,1u,1u,2u,&roughInstruction,&roughSpan,roughSlots.data(),&roughSource};packet.execution=&roughExecution;
  }else{
   const RwRasterMaterialMapV8 map={{0u,72.f,0u,1.f,0.f,1.f,0.f,0.f,0.f,0u},50.f};if(semantic==6u)maps[0].slots[2]=map;
   const auto* p=reinterpret_cast<const uint8_t*>(&map);bytes.insert(bytes.end(),p,p+sizeof(map));
  }
  packet.images=&roughImage;packet.image_count=1u;packet.indexed=bytes.data();packet.indexed_size=bytes.size();
  if(!rw_compiled_material::admit(packet)||rw_compiled_material::property_source(packet,0u,semantic)!=(dynamic?rw_compiled_material::PropertySource::dynamic:rw_compiled_material::PropertySource::fixed))throw std::runtime_error("FINAL_SURFACE_RATE_ADMISSION");
 }
 // WB41: actual canonical Fuzz inputs; optional real R8 weight at F/D rate.
 void bind_fuzz(float weight,std::array<float,3> color,float rough,uint32_t rate=0u){
  namespace pi=rw_property_index;
  if(packet.image_count||packet.execution||rate>2u||weight<=0.f)throw std::runtime_error("FINAL_FUZZ_FIXTURE_SCOPE");
  const auto set=[&](size_t w,uint32_t v){for(uint32_t b=0;b<4u;++b)bytes[4u*w+b]=uint8_t(v>>(8u*b));};
  const auto append=[&](uint32_t id,std::array<float,4> values){const uint32_t count=pi::word(bytes.data(),4u);set(4u,count+1u);set(10u+4u*id+3u,count);for(float v:values){uint32_t bits=0;std::memcpy(&bits,&v,4u);for(uint32_t b=0;b<4u;++b)bytes.push_back(uint8_t(bits>>(8u*b)));}};
  append(27u,{weight,0.f,0.f,0.f});append(28u,{color[0],color[1],color[2],0.f});append(29u,{rough,0.f,0.f,0.f});
  packet.indexed=bytes.data();packet.indexed_size=bytes.size();if(!rw_compiled_material::admit(packet))throw std::runtime_error("FINAL_FUZZ_ADMISSION");
  if(rate)bind_roughness_rate(rate==2u,153u,27u);
 }
 // WB38: independent canonical property rows, never mutate shared defaults.
 void bind_extended_specular(float weight,std::array<float,3> tint,float diffuseRoughness){
  namespace pi=rw_property_index;
  if(packet.image_count||packet.execution||pi::word(bytes.data(),4u)!=12u)throw std::runtime_error("FINAL_EXTENDED_SURFACE_FIXTURE_SCOPE");
  const auto set=[&](size_t w,uint32_t v){for(uint32_t b=0;b<4u;++b)bytes[4u*w+b]=uint8_t(v>>(8u*b));};
  const auto append=[&](uint32_t id,std::array<float,4> values){
   const size_t count=pi::word(bytes.data(),4u);set(4u,uint32_t(count+1u));set(10u+4u*id+3u,uint32_t(count));
   for(float v:values){uint32_t bits=0;std::memcpy(&bits,&v,4u);for(uint32_t b=0;b<4u;++b)bytes.push_back(uint8_t(bits>>(8u*b)));}
  };
  // These rows are referenced elsewhere, so existing shared row remains used.
  if(weight!=1.f)append(4u,{weight,0.f,0.f,0.f});
  if(tint!=std::array<float,3>{1.f,1.f,1.f}){
   // Specular color row 7 is exclusively owned by property 5. Replace in place.
   const size_t off=10u+4u*pi::count+4u*7u;
   for(size_t i=0;i<3u;++i){uint32_t bits=0;std::memcpy(&bits,&tint[i],4u);set(off+i,bits);}
  }
  if(diffuseRoughness!=0.f)append(3u,{diffuseRoughness,0.f,0.f,0.f});
  packet.indexed=bytes.data();packet.indexed_size=bytes.size();
  if(!rw_compiled_material::admit(packet))throw std::runtime_error("FINAL_EXTENDED_SURFACE_ADMISSION");
 }
 // WB40: canonical uniform anisotropy and optional independently rotated world tangents.
 void bind_anisotropy(float baseStrength,float coatStrength,bool rotated=false,bool coatRotated=false){
  namespace pi=rw_property_index;
  if(packet.image_count||packet.execution)throw std::runtime_error("FINAL_WIDTH_FIXTURE_SCOPE");
  const auto set=[&](size_t w,uint32_t v){for(uint32_t b=0;b<4u;++b)bytes[4u*w+b]=uint8_t(v>>(8u*b));};
  const auto append=[&](uint32_t id,std::array<float,4> values){
   const size_t count=pi::word(bytes.data(),4u);set(4u,uint32_t(count+1u));set(10u+4u*id+2u,1u);set(10u+4u*id+3u,uint32_t(count));
   for(float v:values){uint32_t bits=0;std::memcpy(&bits,&v,4u);for(uint32_t b=0;b<4u;++b)bytes.push_back(uint8_t(bits>>(8u*b)));}
  };
  if(baseStrength>0.f){append(7u,{baseStrength,0.f,0.f,0.f});append(38u,rotated?std::array<float,4>{0.f,1.f,0.f,0.f}:std::array<float,4>{1.f,0.f,0.f,0.f});}
  if(coatStrength>0.f){append(24u,{coatStrength,0.f,0.f,0.f});append(40u,coatRotated?std::array<float,4>{0.f,1.f,0.f,0.f}:std::array<float,4>{1.f,0.f,0.f,0.f});}
  packet.indexed=bytes.data();packet.indexed_size=bytes.size();
  if(!rw_compiled_material::admit(packet))throw std::runtime_error("FINAL_WIDTH_FIXTURE_ADMISSION");
 }
 IndexedReflectionFixture(const IndexedReflectionFixture&)=delete;
 IndexedReflectionFixture& operator=(const IndexedReflectionFixture&)=delete;
};
struct Fixture {
 rw_relay::Model model;
 std::vector<rw_regional_material_plan::Span> spans;
 std::array<rw_regional_material_plan::InstanceRow,2> rows{};
 std::array<RwRasterBeautyMaterialV1,3> owners{};
 std::array<RwRasterMaterialInstanceV8,3> maps{};
 std::array<rw_material_execution::Slots,3> slots{};
 std::array<rw_material_execution::Instruction,3> instructions{};
 rw_material_execution::Span program{0,3};
 uint32_t source=0;
 rw_material_execution::Request execution{};
 rw_typed_texture::Layout layout{};
 rw_typed_texture::TextureHeader header{};
 const std::array<uint8_t,4> pixels{{255,255,255,255}};
 const std::array<uint8_t,32> key{{1}}; // isolated synthetic identity, not compiler CAS
 // SHA-256(ff ff ff ff), verified by the real GPU artifact admission.
 const std::array<uint8_t,32> hash{{0xad,0x95,0x13,0x1b,0xc0,0xb7,0x99,0xc0,0xb1,0xaf,0x47,0x7f,0xb1,0x4f,0xcf,0x26,0xa6,0xa9,0xf7,0x60,0x79,0xe4,0x8b,0xf0,0x90,0xac,0xb7,0xe8,0x36,0x7b,0xfd,0x0e}};
 rw_compiled_material::Image image{};
 rw_compiled_material::Request packet{};
 std::vector<uint8_t> indexed;
 explicit Fixture(uint32_t density=2):model(rw_relay::build(density)){
  const auto count=uint32_t(model.indices.size()/3),regions=uint32_t(model.regions.size());
  for(uint32_t i=0;i<2;++i){rows[i]={0,count,uint32_t(spans.size()),regions,0,0};for(const auto& region:model.regions)spans.push_back({region.first_triangle,region.triangle_count,0});}
  for(auto& owner:owners){owner.opacity=1.f;owner.roughness=.45f;owner.base_color_linear[0]=owner.base_color_linear[1]=owner.base_color_linear[2]=.35f;}
  owners[1].base_color_linear[0]=owners[1].base_color_linear[1]=owners[1].base_color_linear[2]=1.f;
  owners[2].base_color_linear[0]=owners[2].base_color_linear[2]=0.f;owners[2].base_color_linear[1]=1.f;
  for(auto& m:maps)m=rw_material_repeat_axes::gpu_disabled();
  maps[1].slots[0]={{0u,72.f,0u,1.f,0.f,1.f,0.f,0.f,0.f,0u},50.f};
  for(auto& s:slots){s=rw_material_execution::disabled();}
  slots[2].programs[0]=0u;
  namespace ex=rw_material_execution;
  instructions={{{{ex::sample,ex::color,ex::none,ex::none,ex::none,0u,0u,0u},{72.f,50.f,1.f,0.f,0.f,0.f,0.f,0.f}},{{ex::literal,ex::color,ex::none,ex::none,ex::none,ex::none,0u,0u},{0.f,1.f,0.f,0.f,0.f,0.f,0.f,0.f}},{{ex::multiply,ex::color,0u,1u,ex::none,ex::none,0u,0u},{}}}};
  execution={3,1,1,3,instructions.data(),&program,slots.data(),&source};
  if(!rw_typed_texture::plan_layout(4,1,1,1ull<<20,1ull<<20,layout))throw std::runtime_error("RELAY_QA_LAYOUT");
  header={rw_typed_texture::carrier_version,sizeof(header),4,2,1,1,layout.count,0,layout.tight_bytes,{1}};
  image={{sizeof(rw_artifact_ffi::Request),rw_artifact_ffi::version,&header,layout.mips,layout.count,0,pixels.data(),pixels.size(),key.data(),hash.data(),1ull<<20,1ull<<20,1ull<<20,1ull<<20},1u,0u};
  packet={sizeof(packet),rw_compiled_material::version,1,3,&image,maps.data(),1ull<<20,1ull<<20,&execution};
  if(!rw_compiled_material::admit(packet))throw std::runtime_error("RELAY_QA_PACKET");
 }
 // Independent wire fixture: uniform owner 0, fixed owner 1, dynamic owner 2.
 // It uses actual admitted map/program indices, not a second render path.
 void enable_indexed(const std::array<float,3>& base){
  indexed.clear();const auto put=[&](uint32_t v){for(uint32_t b=0;b<4u;++b)indexed.push_back(uint8_t(v>>(8u*b)));};
  const auto putf=[&](float v){uint32_t bits=0;std::memcpy(&bits,&v,4u);put(bits);};
  namespace pi=rw_property_index;
  const bool normal=maps[2].slots[4].v7.image_index!=pi::none;
  for(uint32_t v:{pi::abi,pi::count,3u,3u,7u,normal?2u:1u,1u,packet.image_count,0u,1u,2u})put(v);
  for(uint32_t owner=0;owner<3u;++owner)for(uint32_t id=0;id<pi::count;++id){
   uint32_t tag=1u,index=0u;
   if(id==0u||id==4u||id==8u||id==15u||id==25u||id==34u||id==35u)index=1u;
   if(id==6u)index=2u;
   if(id==5u)index=5u;
   if(id==8u)index=6u;
   if(id==pi::normal_ts){index=4u;if(owner==2u&&normal){tag=2u;index=1u;}}
   if(id==1u){if(owner==0u)index=3u;else if(owner==1u){tag=2u;index=0u;}else{tag=3u;index=0u;}}
   if(pi::context(id)!=pi::none){tag=4u;index=pi::context(id);}
   for(uint32_t v:{id,pi::kinds[id],tag,index})put(v);
  }
  for(float v:{0.f,0.f,0.f,0.f,1.f,0.f,0.f,0.f,.45f,0.f,0.f,0.f,base[0],base[1],base[2],0.f,0.f,0.f,1.f,0.f,1.f,1.f,1.f,0.f,1.5f,0.f,0.f,0.f})putf(v);
  const auto* map=reinterpret_cast<const uint8_t*>(&maps[1].slots[0]);indexed.insert(indexed.end(),map,map+sizeof(maps[1].slots[0]));
  if(normal){const auto* n=reinterpret_cast<const uint8_t*>(&maps[2].slots[4]);indexed.insert(indexed.end(),n,n+sizeof(maps[2].slots[4]));}
  packet.indexed=indexed.data();packet.indexed_size=indexed.size();if(!rw_compiled_material::admit(packet))throw std::runtime_error("RELAY_QA_INDEXED_PACKET");
 }
 void disable_indexed(){packet.indexed=nullptr;packet.indexed_size=0;indexed.clear();}
 Fixture(const Fixture&)=delete;Fixture& operator=(const Fixture&)=delete;
 RwRasterRegionalUniformV1 regional()const{return {sizeof(RwRasterRegionalUniformV1),RW_RASTER_REGIONAL_UNIFORM_ABI_V1,2,uint32_t(spans.size()),3,0,rows.data(),spans.data(),owners.data()};}
 void assign(bool a,bool b){spans[3].owner_index=a?1u:0u;spans[model.regions.size()+3].owner_index=b?2u:0u;}
};
// Real second immutable image, encoded NormalTS, and controlled permutation
// of the packet-local image namespace. No changes to authoring/material math.
struct IndexedNormalBank {
 Fixture& fixture;
 rw_typed_texture::Layout layout{};
 rw_typed_texture::TextureHeader header{};
 const std::array<uint8_t,4> pixels{{200,128,220,255}};
 const std::array<uint8_t,32> key{{2}};
 const std::array<uint8_t,32> hash{{0xc6,0x7a,0x58,0xca,0xcb,0x2d,0x99,0xb4,0xec,0xfd,0x00,0xa1,0x87,0xa3,0xd8,0xaf,0x42,0x60,0x8d,0x31,0x06,0x27,0xb1,0xac,0xa6,0x15,0xbd,0xa3,0x04,0xe0,0xc7,0x1a}};
 rw_compiled_material::Image normal{};
 std::array<rw_compiled_material::Image,2> images{};
 explicit IndexedNormalBank(Fixture& f):fixture(f){
  if(!rw_typed_texture::plan_layout(3,1,1,1ull<<20,1ull<<20,layout))throw std::runtime_error("RELAY_QA_NORMAL_LAYOUT");
  header={rw_typed_texture::carrier_version,sizeof(header),3,6,1,1,layout.count,0,layout.tight_bytes,{2}};
  normal={{sizeof(rw_artifact_ffi::Request),rw_artifact_ffi::version,&header,layout.mips,layout.count,0,pixels.data(),pixels.size(),key.data(),hash.data(),1ull<<20,1ull<<20,1ull<<20,1ull<<20},9u,0u};
 }
 void bind(bool reversed,bool indexed){
  fixture.disable_indexed();const uint32_t color=reversed?1u:0u,norm=1u-color;
  images[color]=fixture.image;images[norm]=normal;
  fixture.maps[1].slots[0].v7.image_index=color;fixture.source=color;
  fixture.maps[2].slots[4]={{norm,72.f,0u,1.f,0.f,1.f,0.f,0.f,0.f,0u},50.f};
  fixture.packet.images=images.data();fixture.packet.image_count=2u;
  if(indexed)fixture.enable_indexed({.35f,.35f,.35f});
  if(!rw_compiled_material::admit(fixture.packet))throw std::runtime_error("RELAY_QA_NORMAL_PACKET");
 }
 ~IndexedNormalBank(){fixture.disable_indexed();fixture.maps[1].slots[0].v7.image_index=0u;fixture.source=0u;fixture.maps[2].slots[4]=rw_material_repeat_axes::gpu_disabled().slots[4];fixture.packet.images=&fixture.image;fixture.packet.image_count=1u;}
 IndexedNormalBank(const IndexedNormalBank&)=delete;
 IndexedNormalBank& operator=(const IndexedNormalBank&)=delete;
};

}
