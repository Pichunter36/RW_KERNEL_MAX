#pragma once
#include "../rw_raster_backend_abi.h"
#include "../rw_compiled_binding_layout.h"
#include <array>
#include <vector>
namespace rw_optical_qa {
inline RwPbrUniformRowV1 coverage(float value){RwPbrUniformRowV1 r{};r.header[0]=0x10001u;r.header[2]=8u;r.values[35][0]=value;return r;}
inline RwPbrUniformRowV1 glass(float ior,float rough,bool thin,float red=1,float green=1,float blue=1){
 RwPbrUniformRowV1 r{};r.header[0]=0x10001u;r.header[1]=0xf75u;r.header[2]=0x18u;
 r.values[0][0]=r.values[4][0]=r.values[9][0]=r.values[11][0]=r.values[35][0]=1.f;
 for(int c=0;c<3;++c)r.values[5][c]=1.f;
 r.values[6][0]=rough;r.values[8][0]=ior;r.values[10][0]=red;r.values[10][1]=green;r.values[10][2]=blue;r.values[36][0]=thin?1.f:0.f;return r;
}
inline RwPbrUniformRowV1 subsurface(float ior,float rough,float radius,float red,float green,float blue,float g=0){
 RwPbrUniformRowV1 r=glass(ior,rough,false);r.header[1]=0x1f0375u;r.values[9][0]=0;
 for(float& x:r.values[10])x=0;
 r.values[11][0]=0;r.values[16][0]=1;r.values[17][0]=red;r.values[17][1]=green;r.values[17][2]=blue;
 r.values[18][0]=radius;r.values[19][0]=1;r.values[19][1]=.5f;r.values[19][2]=.25f;r.values[20][0]=g;return r;
}
inline RwPbrUniformRowV1 surface(float ior,float rough,float metal,float transmission,float sss){
 auto r=glass(ior,rough,false,.8f,.9f,1.f);r.header[1]=0x1f0f77u;
 r.values[1][0]=.6f;r.values[1][1]=.4f;r.values[1][2]=.2f;r.values[2][0]=metal;r.values[9][0]=transmission;
 r.values[16][0]=sss;r.values[17][0]=.8f;r.values[17][1]=.4f;r.values[17][2]=.2f;
 r.values[18][0]=2.f;r.values[19][0]=1.f;r.values[19][1]=.5f;r.values[19][2]=.25f;r.values[20][0]=.3f;return r;
}
inline void dispersion(RwPbrUniformRowV1& r,float scale,float abbe=20){r.header[1]|=0xc000u;r.values[14][0]=scale;r.values[15][0]=abbe;}
inline void film(RwPbrUniformRowV1& r,float weight,float thickness=.5f,float ior=1.4f){r.header[2]|=7u;r.values[32][0]=weight;r.values[33][0]=thickness;r.values[34][0]=ior;}
inline void scatter(RwPbrUniformRowV1& r,float red,float green,float blue,float g=0){r.header[1]|=0x3000u;r.values[12][0]=red;r.values[12][1]=green;r.values[12][2]=blue;r.values[13][0]=g;}
// Independent complete Uniform indexed wire fixture. Absent private V3 lanes
// retain explicit neutral fixture values; this is not a production resolver.
struct IndexedFixture {
 std::vector<RwRasterMaterialInstanceV8> maps;
 std::vector<uint8_t> bytes;
 rw_compiled_material::Request packet{};
 uint32_t owners=0;
 IndexedFixture(const RwPbrUniformRowV1* rows,const RwRasterBeautyMaterialV1* legacy,uint32_t n):maps(n),owners(n){
  namespace pi=rw_property_index;
  for(auto& map:maps)map=rw_material_repeat_axes::gpu_disabled();
  auto put=[&](uint32_t v){for(uint32_t b=0;b<4u;++b)bytes.push_back(uint8_t(v>>(8u*b)));};
  std::vector<std::array<float,4>> values;
  for(uint32_t v:{pi::abi,pi::count,n,n,n*(pi::count-4u),0u,0u,0u})put(v);
  for(uint32_t i=0;i<n;++i)put(i);
  for(uint32_t i=0;i<n;++i)for(uint32_t id=0;id<pi::count;++id){
   uint32_t tag=1u,index=uint32_t(values.size());
   if(pi::context(id)!=pi::none){tag=4u;index=pi::context(id);}
   else{std::array<float,4> v{};
    if(id==0u||id==4u||id==8u||id==15u||id==25u||id==34u||id==35u)v[0]=1.f;
    // Legacy opaque dielectric uses F0=.04, i.e. IOR=1.5 and white specular tint.
    // The following defaults only describe the ordinary owner (no optical profile).
    if(rows[i].header[2]==0u&&rows[i].header[1]==0u){
     if(id==5u)v[0]=v[1]=v[2]=1.f;
     if(id==8u)v[0]=1.5f;
    }
    if(id==1u)for(uint32_t c=0;c<3u;++c)v[c]=legacy[i].base_color_linear[c];
    if(id==2u)v[0]=legacy[i].metallic;
    if(id==6u)v[0]=legacy[i].roughness;
    if(id==21u)v[0]=legacy[i].clearcoat;
    if(id==pi::normal_ts)v[2]=1.f;
    if(id<pi::surface_count&&(rows[i].header[1+id/32u]&(1u<<(id%32u))))std::copy_n(rows[i].values[id],4u,v.begin());
    values.push_back(v);
   }
   for(uint32_t v:{id,pi::kinds[id],tag,index})put(v);
  }
  for(const auto& v:values)for(float x:v){uint32_t bits=0;std::memcpy(&bits,&x,4u);put(bits);}
  packet={sizeof(packet),rw_compiled_material::version,0,n,nullptr,maps.data(),1ull<<20,1ull<<20,nullptr,bytes.data(),bytes.size()};
  if(!rw_compiled_material::admit(packet))throw std::runtime_error("OPTICAL_QA_INDEXED_PACKET");
 }
 IndexedFixture(const IndexedFixture&)=delete;
 IndexedFixture& operator=(const IndexedFixture&)=delete;
 void set(uint32_t owner,uint32_t id,float value){
  namespace pi=rw_property_index;
  const size_t first=8u+owners+4u*(size_t(owner)*pi::count+id);
  if(owner>=owners||id>=pi::count||pi::word(bytes.data(),first+2u)!=1u)throw std::runtime_error("OPTICAL_QA_NOT_UNIFORM");
  const size_t offset=8u+owners+4u*owners*pi::count+4u*pi::word(bytes.data(),first+3u);
  uint32_t bits=0;std::memcpy(&bits,&value,4u);for(uint32_t b=0;b<4u;++b)bytes[4u*offset+b]=uint8_t(bits>>(8u*b));
 }
};
inline constexpr float xyz[]={-1,-1,-1,1,-1,-1,1,1,-1,-1,1,-1,-1,-1,1,1,-1,1,1,1,1,-1,1,1};
// Closed outward oriented box; original raster smoke box has opposite winding.
inline constexpr uint32_t indices[]={0,2,1,0,3,2,4,5,6,4,6,7,0,5,4,0,1,5,1,6,5,1,2,6,2,7,6,2,3,7,3,4,7,3,0,4};
}
